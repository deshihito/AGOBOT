//! レベルアップ通知の設定解釈とカード描画の純粋部品。
//! 元: core/support/levelup.py（パネル UI）と、設定・計算の実体である
//! core/general/exp/levelup.py（get_levelup_settings /
//! _levelup_safe_name / levelup_xp_info）
//!
//! 対象外: パネルの View 構築、カードの Pillow 描画、フォント探索、
//! 通知の送信先決定と送信そのもの。ここでは設定の正規化・表示名の
//! サニタイズ・次レベルまでの進捗計算を移植する。

use super::common::Json;
use crate::logic::general::exp::{
    level_from_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO, VC_EXP_BASE, VC_EXP_RATIO,
};

pub const LEVELUP_SECTION: &str = "levelup_notify";

/// カード画像の寸法（原本 LEVELUP_CARD_W / LEVELUP_CARD_H）。
pub const LEVELUP_CARD_W: i64 = 1000;
pub const LEVELUP_CARD_H: i64 = 360;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LevelupSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
}

/// get_levelup_settings: 未設定時は『オン・通知先なし』。
/// channel_id は bool を除く int のときだけ通す。
pub fn get_levelup_settings(raw: &Json) -> LevelupSettings {
    let enabled = match raw.get("enabled") {
        Some(Json::Bool(b)) => *b,
        _ => true,
    };
    let channel_id = match raw.get("channel_id") {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    };
    LevelupSettings {
        enabled,
        channel_id,
    }
}

/// _levelup_safe_name: 画像に描けない文字（絵文字など）を落とす。
/// 日本語フォントが無ければ ASCII のみ。最後に前後の空白を落とす。
pub fn levelup_safe_name(name: &str, can_cjk: bool) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        let o = ch as u32;
        if o >= 0x1F000
            || (0x2190..=0x2BFF).contains(&o)
            || o == 0x200D
            || o == 0xFE0F
            || o == 0xFE0E
            || o < 0x20
        {
            continue;
        }
        if !can_cjk && o > 0x7E {
            continue;
        }
        out.push(ch);
    }
    out.trim().to_string()
}

/// levelup_xp_info: 次の general レベルまでの
/// (進捗 0..1, チャットの残りEXP, VCの残りEXP)。
/// 進捗は chat/vc 両軸のレベル内進捗の平均（上限 1.0）。
pub fn levelup_xp_info(chat_exp: i64, vc_exp: i64) -> (f64, i64, i64) {
    let (_, ccur, cneed) = level_from_exp(chat_exp, CHAT_EXP_BASE, CHAT_EXP_RATIO);
    let (_, vcur, vneed) = level_from_exp(vc_exp, VC_EXP_BASE, VC_EXP_RATIO);
    let mut frac = 0.0;
    if cneed > 0 {
        frac += ccur as f64 / cneed as f64;
    }
    if vneed > 0 {
        frac += vcur as f64 / vneed as f64;
    }
    (
        (frac / 2.0).min(1.0),
        (cneed - ccur).max(0),
        (vneed - vcur).max(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn settings_defaults() {
        // オラクル lv1〜lv4
        assert_eq!(
            get_levelup_settings(&obj(vec![
                ("enabled", Json::Bool(false)),
                ("channel_id", Json::Int(42)),
            ])),
            LevelupSettings {
                enabled: false,
                channel_id: Some(42)
            }
        );
        assert_eq!(
            get_levelup_settings(&obj(vec![])),
            LevelupSettings {
                enabled: true,
                channel_id: None
            }
        );
        // enabled が bool でない・channel_id が bool のときは既定に倒す
        assert_eq!(
            get_levelup_settings(&obj(vec![
                ("enabled", Json::Str("x".into())),
                ("channel_id", Json::Bool(true)),
            ])),
            LevelupSettings {
                enabled: true,
                channel_id: None
            }
        );
        assert_eq!(
            get_levelup_settings(&Json::Str("notdict".into())),
            LevelupSettings {
                enabled: true,
                channel_id: None
            }
        );
    }

    #[test]
    fn safe_name_filters() {
        // オラクル safe_name: 絵文字・矢印・制御文字は落ち、CJK 不可なら
        // 非 ASCII も落ちる
        assert_eq!(levelup_safe_name("ab🎉c→d\u{1}e", true), "abcde");
        assert_eq!(levelup_safe_name("あいうabc", false), "abc");
        assert_eq!(levelup_safe_name("  x  ", true), "x");
        assert_eq!(levelup_safe_name("", true), "");
    }

    #[test]
    fn xp_info_progress() {
        // オラクル xp_info（level_from_exp は general/exp の移植済み実装）
        let (frac, crem, vrem) = levelup_xp_info(0, 0);
        assert_eq!((frac, crem, vrem), (0.0, 50, 50));
        let (frac, crem, vrem) = levelup_xp_info(100, 50);
        assert!((frac - 0.4032258064516129).abs() < 1e-12);
        assert_eq!((crem, vrem), (12, 62));
        let (frac, crem, vrem) = levelup_xp_info(100000, 100000);
        assert!((frac - 0.845357833655706).abs() < 1e-12);
        assert_eq!((crem, vrem), (3198, 3198));
    }
}
