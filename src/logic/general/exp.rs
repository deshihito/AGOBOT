//! EXP・レベルの計算（レベル曲線と付与量）。
//! 元: core/general/exp/exp.py の計算部（定数は core/general/common.py）
//!
//! 永続化（JSON ファイル保存・旧ストア引き継ぎ）とレベルアップ通知の
//! 画像生成は対象外。ここでは純粋計算のみを移植する:
//! - レベル曲線: exp_for_next / level_from_exp / general_level
//! - 付与量: チャット EXP（間隔ガード付き）と VC EXP（滞在秒の蓄積変換）
//!
//! Python 版との差分:
//! - Python の round() は banker's rounding（偶数への丸め）。62.5 → 62 に
//!   なるため、Rust の f64::round（四捨五入）ではなく py_round で再現する。
//! - レコードは dict ではなく型付き構造体 UserExp で受ける。

/// EXP 設定（core/general/common.py の定数）。
pub const CHAT_EXP_BASE: i64 = 50;
pub const CHAT_EXP_RATIO: f64 = 1.25;
pub const VC_EXP_BASE: i64 = 50;
pub const VC_EXP_RATIO: f64 = 1.25;

pub const CHAT_EXP_INTERVAL: f64 = 5.0 * 60.0;
pub const VC_EXP_INTERVAL: f64 = 5.0 * 60.0;
pub const CHAT_EXP_PER_GRANT: i64 = 5;
pub const VC_EXP_PER_GRANT: i64 = 5;
pub const VC_MAX_GAP_SECONDS: f64 = 3.0 * 60.0;
pub const HISTORY_FUTURE_TOLERANCE: f64 = 60.0;

/// Python の round()（banker's rounding: .5 は偶数側へ丸める）。
fn py_round(x: f64) -> i64 {
    if !x.is_finite() {
        return 0;
    }
    let floor = x.floor();
    let diff = x - floor;
    let rounded = if diff < 0.5 {
        floor
    } else if diff > 0.5 {
        floor + 1.0
    } else if (floor as i64).rem_euclid(2) == 0 {
        floor
    } else {
        floor + 1.0
    };
    rounded as i64
}

/// Python 版 _as_float: NaN / ±inf は default（0.0）に倒す。
fn as_float(value: f64) -> f64 {
    if value.is_finite() {
        value
    } else {
        0.0
    }
}

/// 次のレベルに必要な EXP（レベル曲線）。
pub fn exp_for_next(level: i64, base: i64, ratio: f64) -> i64 {
    let level = level.max(1);
    let need = py_round(base as f64 * ratio.powf((level - 1) as f64));
    need.max(1)
}

/// 累計 EXP から (レベル, レベル内残量, 次レベルまでの必要量) を返す。
pub fn level_from_exp(total_exp: i64, base: i64, ratio: f64) -> (i64, i64, i64) {
    let mut level: i64 = 1;
    let mut remaining = total_exp.max(0);
    loop {
        let need = exp_for_next(level, base, ratio);
        if remaining < need {
            return (level, remaining, need);
        }
        remaining -= need;
        level += 1;
        if level > 9999 {
            return (level, remaining, need);
        }
    }
}

/// チャット EXP と VC EXP のレベルの平均（general レベル）。
pub fn general_level(chat_exp: i64, vc_exp: i64) -> i64 {
    let (chat_level, _, _) = level_from_exp(chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO);
    let (vc_level, _, _) = level_from_exp(vc_exp, VC_EXP_BASE, VC_EXP_RATIO);
    ((chat_level + vc_level) / 2).max(1)
}

/// EXP レコード1人分（保存形式の型再現。フィールドは exp.py の dict キー）。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct UserExp {
    pub chat_exp: i64,
    pub vc_exp: i64,
    pub last_chat_grant: f64,
    pub vc_accum_sec: f64,
    pub vc_last_tick: f64,
}

impl UserExp {
    /// 生の値から作る。float 項目は _as_float の意味論で sanitize する。
    pub fn from_raw(
        chat_exp: i64,
        vc_exp: i64,
        last_chat_grant: f64,
        vc_accum_sec: f64,
        vc_last_tick: f64,
    ) -> Self {
        Self {
            chat_exp,
            vc_exp,
            last_chat_grant: as_float(last_chat_grant),
            vc_accum_sec: as_float(vc_accum_sec),
            vc_last_tick: as_float(vc_last_tick),
        }
    }

    /// レコードから現在の general レベルを求める（レベルアップ検知用）。
    pub fn general_level(&self) -> i64 {
        general_level(self.chat_exp, self.vc_exp)
    }

    /// チャット EXP の付与判定と加算。付与したら true。
    ///
    /// 前回付与から CHAT_EXP_INTERVAL 秒未満なら付与しない。ただし履歴が
    /// 無い（last が 0 以下）か未来すぎる場合は「履歴なし」として付与する。
    pub fn grant_chat_exp(&mut self, now: f64) -> bool {
        let last = as_float(self.last_chat_grant);
        let has_history = 0.0 < last && last <= now + HISTORY_FUTURE_TOLERANCE;
        if has_history && now - last < CHAT_EXP_INTERVAL {
            return false;
        }
        self.chat_exp += CHAT_EXP_PER_GRANT;
        self.last_chat_grant = now;
        true
    }

    /// VC EXP の付与判定と加算。1回でも付与したら true。
    ///
    /// 前回 tick からの経過（最大 VC_MAX_GAP_SECONDS でキャップ）を
    /// vc_accum_sec に貯め、VC_EXP_INTERVAL 秒ごとに VC_EXP_PER_GRANT を付与する。
    /// 履歴が無い／未来すぎる場合は tick だけ打って付与しない。
    pub fn grant_vc_exp(&mut self, now: f64) -> bool {
        let last = as_float(self.vc_last_tick);
        if last <= 0.0 || last > now + HISTORY_FUTURE_TOLERANCE {
            self.vc_last_tick = now;
            return false;
        }
        let delta = (now - last).clamp(0.0, VC_MAX_GAP_SECONDS);
        let mut accum = as_float(self.vc_accum_sec) + delta;
        self.vc_last_tick = now;
        let mut granted = false;
        while accum >= VC_EXP_INTERVAL {
            accum -= VC_EXP_INTERVAL;
            self.vc_exp += VC_EXP_PER_GRANT;
            granted = true;
        }
        self.vc_accum_sec = accum;
        granted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exp_for_next_matches_python_oracle() {
        // Python 原本 exp_for_next(level, 50, 1.25) の実行結果。
        let expected = [
            (0, 50),
            (1, 50),
            (2, 62),
            (3, 78),
            (4, 98),
            (5, 122),
            (10, 373),
            (20, 3469),
        ];
        for (level, need) in expected {
            assert_eq!(exp_for_next(level, 50, 1.25), need, "level={level}");
        }
        // 62.5 は偶数側の 62 へ丸める（Python round の banker's rounding）。
        // 四捨五入だと 63 になるため、ここが py_round の要。
        assert_eq!(py_round(62.5), 62);
        assert_eq!(py_round(37.5), 38);
        assert_eq!(exp_for_next(2, 25, 1.5), 38);
    }

    #[test]
    fn level_from_exp_matches_python_oracle() {
        // Python 原本 level_from_exp(total, 50, 1.25) の実行結果。
        let expected = [
            (0, (1, 0, 50)),
            (49, (1, 49, 50)),
            (50, (2, 0, 62)),
            (51, (2, 1, 62)),
            (112, (3, 0, 78)),
            (113, (3, 1, 78)),
            (200, (4, 10, 98)),
            (1000, (9, 8, 298)),
            (123456, (29, 20258, 25849)),
        ];
        for (total, want) in expected {
            assert_eq!(level_from_exp(total, 50, 1.25), want, "total={total}");
        }
        // 負の累計は 0 扱い。
        assert_eq!(level_from_exp(-100, 50, 1.25), (1, 0, 50));
    }

    #[test]
    fn general_level_matches_python_oracle() {
        assert_eq!(general_level(200, 0), 2);
        assert_eq!(general_level(0, 0), 1);
        assert_eq!(general_level(1000, 300), 7);
    }

    #[test]
    fn grant_chat_exp_matches_python_oracle() {
        let mut user = UserExp::default();
        assert!(user.grant_chat_exp(1000.0));
        assert_eq!(user.chat_exp, 5);
        assert_eq!(user.last_chat_grant, 1000.0);
        // 間隔内（100秒後）は付与しない。
        assert!(!user.grant_chat_exp(1100.0));
        assert_eq!(user.chat_exp, 5);
        // ちょうど間隔（300秒後）で付与する。
        assert!(user.grant_chat_exp(1300.0));
        assert_eq!(user.chat_exp, 10);

        // 未来すぎる履歴は「履歴なし」として付与する。
        let mut future = UserExp {
            last_chat_grant: 5000.0,
            ..UserExp::default()
        };
        assert!(future.grant_chat_exp(1000.0));
        assert_eq!(future.chat_exp, 5);
        assert_eq!(future.last_chat_grant, 1000.0);
    }

    #[test]
    fn grant_vc_exp_matches_python_oracle() {
        let mut user = UserExp::default();
        // 初回 tick は打つだけ。
        assert!(!user.grant_vc_exp(1000.0));
        assert_eq!(user.vc_last_tick, 1000.0);
        // 120秒滞在 → 蓄積のみ。
        assert!(!user.grant_vc_exp(1120.0));
        assert_eq!(user.vc_accum_sec, 120.0);
        // 次 tick は経過 480秒 → キャップ 180秒。120+180=300 で 1 回付与。
        assert!(user.grant_vc_exp(1600.0));
        assert_eq!(user.vc_exp, 5);
        assert_eq!(user.vc_accum_sec, 0.0);
        // 大きな空白は tick 更新と 180 秒分の蓄積だけ。
        assert!(!user.grant_vc_exp(100000.0));
        assert_eq!(user.vc_accum_sec, 180.0);

        // 蓄積 250 + キャップ 180 = 430 → 1 回付与して 130 残る。
        let mut multi = UserExp::from_raw(0, 10, 0.0, 250.0, 900.0);
        assert!(multi.grant_vc_exp(2000.0));
        assert_eq!(multi.vc_exp, 15);
        assert_eq!(multi.vc_accum_sec, 130.0);
    }

    #[test]
    fn from_raw_sanitizes_non_finite() {
        let user = UserExp::from_raw(1, 2, f64::NAN, f64::INFINITY, 3.0);
        assert_eq!(user.last_chat_grant, 0.0);
        assert_eq!(user.vc_accum_sec, 0.0);
        assert_eq!(user.vc_last_tick, 3.0);
        assert_eq!(user.general_level(), 1);
    }
}
