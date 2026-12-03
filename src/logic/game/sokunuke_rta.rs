//! 即抜けRTAの記録集計ロジック。
//! 元: core/game/sokunuke_rta/cog.py（モジュールレベルの純関数群）
//!
//! Discord 配線（入退室リスナー・ボード描画・設定パネル）と VC 自動参加の
//! 判定は対象外。ここでは設定値の解釈、滞在時間の整形、記録の集計
//! （サーバー横断の最速/最遅・順位）だけを移植する。
//!
//! Python 版は guild_settings の dict を緩く解釈する（数値化できない
//! elapsed や欠けた user_id を読み飛ばす）。Rust 版はその解釈を境界で
//! 行った型付きモデルで受ける: 読み飛ばされるべき値は None として保持し、
//! 集計側の振る舞いは Python 版と一致させる。

use std::collections::HashMap;

/// 計測対象にする滞在時間の上限（1日）。これを超えた退出は記録しない。
pub const LIMIT_SECONDS: f64 = 24.0 * 3600.0;
/// 保存先セクション名。
pub const SECTION: &str = "sokunuke_rta";
pub const BOARD_FILENAME: &str = "sokunuke_leaderboard.png";
/// ボードのアクセント色 (RGB)。
pub const ACCENT: (u8, u8, u8) = (234, 88, 12);
/// 保持する記録の最大件数（Python 版は records[-1000:]）。
pub const RECORDS_CAP: usize = 1000;

/// sokunuke_rta セクションの設定（型付き）。
/// Python 版の緩い解釈: 真偽値でない値は「未設定」として扱われ、
/// notify_channel_id は数値化できなければ None になる。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SokuSettings {
    pub measurement_enabled: Option<bool>,
    pub vc_auto_join_enabled: Option<bool>,
    pub notify_channel_id: Option<i64>,
    pub records: Vec<SokuRecord>,
}

impl SokuSettings {
    /// 真偽値の設定を読む。未設定なら既定の true（_enabled）。
    /// Python 版は未知のキーでも None → true を返すため、未知のキーも true。
    pub fn enabled(&self, key: &str) -> bool {
        match key {
            "measurement_enabled" => self.measurement_enabled.unwrap_or(true),
            "vc_auto_join_enabled" => self.vc_auto_join_enabled.unwrap_or(true),
            _ => true,
        }
    }
}

/// 記録1件（保存 JSON の行に対応）。
/// user_id は Python 版が str() 化して扱うため文字列で保持する。
#[derive(Debug, Clone, PartialEq)]
pub struct SokuRecord {
    pub user_id: Option<String>,
    /// float() 化できなかった行は None（集計で読み飛ばす）。
    pub elapsed: Option<f64>,
}

/// 記録行の elapsed を取り出す（_elapsed_or_none）。
pub fn elapsed_or_none(row: &SokuRecord) -> Option<f64> {
    row.elapsed
}

/// 滞在時間の整形（_duration）: 「H時間M分S秒」。負は 0 に丸め、
/// 小数部は切り捨てる（Python の int() と同じ）。
pub fn duration(seconds: f64) -> String {
    let total = (seconds as i64).max(0);
    format!(
        "{}時間{}分{}秒",
        total / 3600,
        (total % 3600) / 60,
        total % 60
    )
}

/// 集計済みの記録1件。
#[derive(Debug, Clone, PartialEq)]
pub struct BestRecord {
    pub user_id: String,
    pub elapsed: f64,
}

fn collect_global(
    all_records: &HashMap<String, Vec<SokuRecord>>,
    slowest: bool,
) -> Vec<BestRecord> {
    let mut best: HashMap<String, f64> = HashMap::new();
    for records in all_records.values() {
        for row in records {
            let (Some(user_id), Some(elapsed)) = (&row.user_id, row.elapsed) else {
                continue;
            };
            match best.get(user_id) {
                None => {
                    best.insert(user_id.clone(), elapsed);
                }
                Some(&current) => {
                    if (!slowest && elapsed < current) || (slowest && elapsed > current) {
                        best.insert(user_id.clone(), elapsed);
                    }
                }
            }
        }
    }
    let mut rows: Vec<BestRecord> = best
        .into_iter()
        .map(|(user_id, elapsed)| BestRecord { user_id, elapsed })
        .collect();
    if slowest {
        rows.sort_by(|a, b| b.elapsed.total_cmp(&a.elapsed));
    } else {
        rows.sort_by(|a, b| a.elapsed.total_cmp(&b.elapsed));
    }
    rows
}

/// 全サーバー分の記録から、ユーザーごとの最速記録を速い順に返す
/// （_global_best_records）。
pub fn global_best_records(all_records: &HashMap<String, Vec<SokuRecord>>) -> Vec<BestRecord> {
    collect_global(all_records, false)
}

/// 全サーバー分の記録から、ユーザーごとの最遅記録を遅い順に返す
/// （_global_worst_records）。
pub fn global_worst_records(all_records: &HashMap<String, Vec<SokuRecord>>) -> Vec<BestRecord> {
    collect_global(all_records, true)
}

/// elapsed がランキング rows（最速=昇順/最遅=降順の記録列）に入る順位
/// （_rank_of）。自分より上位の記録の件数 + 1。同タイムは同じ順位に数える。
pub fn rank_of(elapsed: f64, rows: &[SokuRecord], slowest: bool) -> i64 {
    let mut rank = 1i64;
    for row in rows {
        if let Some(value) = elapsed_or_none(row) {
            if (!slowest && value < elapsed) || (slowest && value > elapsed) {
                rank += 1;
            }
        }
    }
    rank
}

/// BestRecord の列に対する rank_of。
pub fn rank_of_records(elapsed: f64, rows: &[BestRecord], slowest: bool) -> i64 {
    let mut rank = 1i64;
    for row in rows {
        if (!slowest && row.elapsed < elapsed) || (slowest && row.elapsed > elapsed) {
            rank += 1;
        }
    }
    rank
}

/// 退出時の計測判定（on_member_remove の判定部）。
/// 経過が負または LIMIT 超過なら記録しない（None）。
pub fn measure_on_leave(joined_epoch: f64, now_epoch: f64) -> Option<f64> {
    let elapsed = now_epoch - joined_epoch;
    if elapsed < 0.0 || elapsed > LIMIT_SECONDS {
        return None;
    }
    Some(elapsed)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn row(user_id: Option<&str>, elapsed: Option<f64>) -> SokuRecord {
        SokuRecord {
            user_id: user_id.map(|s| s.to_string()),
            elapsed,
        }
    }

    #[test]
    fn duration_oracle() {
        // Python 実測
        assert_eq!(duration(3661.9), "1時間1分1秒");
        assert_eq!(duration(0.0), "0時間0分0秒");
        assert_eq!(duration(-5.0), "0時間0分0秒");
        assert_eq!(duration(90061.0), "25時間1分1秒");
    }

    #[test]
    fn enabled_defaults() {
        let s = SokuSettings {
            measurement_enabled: Some(false),
            ..Default::default()
        };
        assert!(!s.enabled("measurement_enabled"));
        assert!(s.enabled("vc_auto_join_enabled")); // 欠落は true
        assert!(s.enabled("unknown_key")); // Python 版も未知キーは true
        assert_eq!(s.notify_channel_id, None);
        let s = SokuSettings {
            notify_channel_id: Some(123),
            ..Default::default()
        };
        assert_eq!(s.notify_channel_id, Some(123));
    }

    #[test]
    fn global_records_oracle() {
        // Python 実測の入力と出力（壊れた行は読み飛ばされる）
        let all: HashMap<String, Vec<SokuRecord>> = HashMap::from([
            (
                "1".to_string(),
                vec![row(Some("10"), Some(100.0)), row(Some("11"), Some(50.0))],
            ),
            (
                "2".to_string(),
                vec![
                    row(Some("10"), Some(80.0)),
                    row(Some("12"), None),
                    row(None, Some(5.0)),
                ],
            ),
        ]);
        assert_eq!(
            global_best_records(&all),
            vec![
                BestRecord {
                    user_id: "11".into(),
                    elapsed: 50.0
                },
                BestRecord {
                    user_id: "10".into(),
                    elapsed: 80.0
                },
            ]
        );
        assert_eq!(
            global_worst_records(&all),
            vec![
                BestRecord {
                    user_id: "10".into(),
                    elapsed: 100.0
                },
                BestRecord {
                    user_id: "11".into(),
                    elapsed: 50.0
                },
            ]
        );
    }

    #[test]
    fn rank_of_oracle() {
        // Python 実測
        let rows = vec![
            row(Some("a"), Some(50.0)),
            row(Some("b"), Some(80.0)),
            row(Some("c"), Some(80.0)),
            row(Some("d"), Some(120.0)),
            row(Some("e"), None),
        ];
        assert_eq!(rank_of(80.0, &rows, false), 2);
        assert_eq!(rank_of(80.0, &rows, true), 2);
        assert_eq!(rank_of(10.0, &rows, false), 1);
        assert_eq!(rank_of(200.0, &rows, false), 5);
        assert_eq!(rank_of(200.0, &rows, true), 1);
    }

    #[test]
    fn measure_window() {
        assert_eq!(measure_on_leave(1000.0, 1060.0), Some(60.0));
        assert_eq!(measure_on_leave(1000.0, 999.0), None);
        assert_eq!(measure_on_leave(0.0, LIMIT_SECONDS), Some(LIMIT_SECONDS));
        assert_eq!(measure_on_leave(0.0, LIMIT_SECONDS + 1.0), None);
    }
}
