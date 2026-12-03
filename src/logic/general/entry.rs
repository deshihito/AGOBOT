//! 汎用機能（/general）の GeneralCog 本体のロジック部。
//! 元: core/general/entry.py
//!
//! GeneralCog 本体（dispatch_general の各 cog への委譲・EXP リスナー等）
//! は Discord 配線そのもののため対象外とし、ここでは次を移植する:
//! - RTA_BOARD_PRESETS（旧 bump/up 個別ボード ID の互換プリセット）
//! - RankingsView.TARGETS（ランキング集約ビューの対象一覧）
//!
//! SHORTCUT_ROOTS はレジストリからの生成物で、
//! action_registry::build_shortcut_roots が正。

/// boardNotify RTA 統合ボードの初期状態プリセット。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RtaBoardPreset {
    /// "global" のときだけ全体スコープ。それ以外はローカル。
    pub scope: Option<&'static str>,
    /// 最遅ランキングにするか。
    pub slowest: bool,
}

/// 旧 bump/up 個別ボード8件の ID 互換プリセット。ボードは全サービス
/// 一括の統合ランキングになったため、サービス指定は引き継がず、
/// スコープと最速/最遅の方向だけを引き継ぐ。
pub const RTA_BOARD_PRESETS: &[(&str, RtaBoardPreset)] = &[
    (
        "bump_leaderboard",
        RtaBoardPreset {
            scope: None,
            slowest: false,
        },
    ),
    (
        "up_leaderboard",
        RtaBoardPreset {
            scope: None,
            slowest: false,
        },
    ),
    (
        "bump_global_leaderboard",
        RtaBoardPreset {
            scope: Some("global"),
            slowest: false,
        },
    ),
    (
        "up_global_leaderboard",
        RtaBoardPreset {
            scope: Some("global"),
            slowest: false,
        },
    ),
    (
        "bump_slowest",
        RtaBoardPreset {
            scope: None,
            slowest: true,
        },
    ),
    (
        "up_slowest",
        RtaBoardPreset {
            scope: None,
            slowest: true,
        },
    ),
    (
        "bump_global_slowest",
        RtaBoardPreset {
            scope: Some("global"),
            slowest: true,
        },
    ),
    (
        "up_global_slowest",
        RtaBoardPreset {
            scope: Some("global"),
            slowest: true,
        },
    ),
];

/// dispatch 値が RTA 統合ボード（または旧 ID 互換）かどうか。
pub fn is_rta_board_value(value: &str) -> bool {
    value == "rta_board" || RTA_BOARD_PRESETS.iter().any(|(key, _)| *key == value)
}

/// dispatch 値に対応するプリセット。`rta_board` 自体と未知の値は
/// 既定（ローカル・最速）を返す（Python 版の `.get(value, {})`）。
pub fn rta_board_preset(value: &str) -> RtaBoardPreset {
    RTA_BOARD_PRESETS
        .iter()
        .find(|(key, _)| *key == value)
        .map(|(_, preset)| *preset)
        .unwrap_or_default()
}

/// ランキング集約ビュー（RankingsView）の対象: (ラベル, dispatch 値)。
/// ゲーム別ランキングは /game の各ゲーム詳細にあるため含めない。
pub const RANKINGS_TARGETS: &[(&str, &str)] = &[
    ("コイン保有", "coin_leaderboard"),
    ("総合資産", "asset_leaderboard"),
    ("boardNotify RTA", "rta_board"),
    ("即抜けRTA", "sokunuke_board"),
    ("ぬるぽRTA", "nurupo_board"),
    ("fujo status", "fujo_ranking"),
    ("EXP", "exp_ranking"),
    ("サーバー対抗", "server_ranking"),
];

/// ランキングビューの説明文。
pub fn rankings_description() -> &'static str {
    "見たいランキングを選んでください。\nゲーム別ランキングは /game の各ゲーム詳細にあります。"
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rta_presets() {
        assert_eq!(RTA_BOARD_PRESETS.len(), 8);
        assert_eq!(
            rta_board_preset("bump_global_slowest"),
            RtaBoardPreset {
                scope: Some("global"),
                slowest: true
            }
        );
        assert_eq!(
            rta_board_preset("up_leaderboard"),
            RtaBoardPreset {
                scope: None,
                slowest: false
            }
        );
        // rta_board 自体は既定プリセット。
        assert_eq!(rta_board_preset("rta_board"), RtaBoardPreset::default());
        assert!(is_rta_board_value("rta_board"));
        assert!(is_rta_board_value("bump_slowest"));
        assert!(!is_rta_board_value("sokunuke_board"));
    }

    #[test]
    fn rankings_targets() {
        assert_eq!(RANKINGS_TARGETS.len(), 8);
        assert_eq!(RANKINGS_TARGETS[0], ("コイン保有", "coin_leaderboard"));
        assert_eq!(RANKINGS_TARGETS[7], ("サーバー対抗", "server_ranking"));
        assert!(rankings_description().contains("ゲーム別ランキングは /game"));
    }
}
