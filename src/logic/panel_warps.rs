//! ルートパネル間のジャンルワープ（関連ジャンルへの移動ボタン）の
//! 宣言的対応表（元: core/panel_warps.py）。
//!
//! 各ルートパネル（general / vc / game / support）は、自分のジャンルに
//! 対応するワープがあればパネル末尾に「◯◯へ移動」ボタンを自動配置する。
//! 着地は対象ルートのパネルを対象ジャンルで開く（landing = "panel"）。
//!
//! - `from_genre` / `to_genre` は各ルートの実ジャンルキー。ジャンルで
//!   なくルートのハブ全体が起点/着地の場合は None。
//! - scope = "genre": ジャンルパネルにボタンを出すワープ。
//! - scope = "action": 特定アクション（anchor）に紐づくワープ。
//!   ジャンルパネルには出さない。support の notices ジャンルは
//!   「ジャンル単位でワープ1本まで」（levelup の general:exp 行き）と
//!   いう制約があるため、notices 起点の残りは action スコープで宣言
//!   だけする。

/// ワープ1件（Python 版 PanelWarp）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PanelWarp {
    pub from_root: &'static str,
    pub from_genre: Option<&'static str>,
    pub to_root: &'static str,
    pub to_genre: Option<&'static str>,
    pub label: &'static str,
    /// "genre" | "action"。
    pub scope: &'static str,
    /// scope = "action" のときの起点アクション値。
    pub anchor: Option<&'static str>,
}

const fn genre_warp(
    from_root: &'static str,
    from_genre: Option<&'static str>,
    to_root: &'static str,
    to_genre: Option<&'static str>,
    label: &'static str,
    anchor: Option<&'static str>,
) -> PanelWarp {
    PanelWarp {
        from_root,
        from_genre,
        to_root,
        to_genre,
        label,
        scope: "genre",
        anchor,
    }
}

const fn action_warp(
    from_root: &'static str,
    from_genre: Option<&'static str>,
    to_root: &'static str,
    to_genre: Option<&'static str>,
    label: &'static str,
    anchor: &'static str,
) -> PanelWarp {
    PanelWarp {
        from_root,
        from_genre,
        to_root,
        to_genre,
        label,
        scope: "action",
        anchor: Some(anchor),
    }
}

/// ワープ対応表（Python 版 PANEL_WARPS と同順・同内容）。
pub const PANEL_WARPS: &[PanelWarp] = &[
    // general:boardnotify_rta ⇔ support:boardnotify
    // （旧 support:rta は boardnotify へ吸収したため rta 行きは1本に統合）
    genre_warp(
        "support",
        Some("boardnotify"),
        "general",
        Some("boardnotify_rta"),
        "RTAランキングへ移動",
        None,
    ),
    genre_warp(
        "general",
        Some("boardnotify_rta"),
        "support",
        Some("boardnotify"),
        "boardNotifyへ移動",
        None,
    ),
    // support:notices(levelup) ⇔ general:exp
    genre_warp(
        "support",
        Some("notices"),
        "general",
        Some("exp"),
        "EXP・レベルへ移動",
        Some("levelup_notify"),
    ),
    genre_warp(
        "general",
        Some("exp"),
        "support",
        Some("notices"),
        "レベルアップ通知へ移動",
        Some("levelup_notify"),
    ),
    // vc:trigger ⇔ support:notices（voice_trigger）
    genre_warp(
        "vc",
        Some("trigger"),
        "support",
        Some("notices"),
        "音声トリガー設定へ移動",
        Some("voice_trigger"),
    ),
    action_warp(
        "support",
        Some("notices"),
        "vc",
        Some("trigger"),
        "音声トリガーへ移動",
        "voice_trigger",
    ),
    // vc ハブ ⇔ support:notices（vc_auto_start）
    genre_warp(
        "vc",
        None,
        "support",
        Some("notices"),
        "VC自動参加設定へ移動",
        Some("vc_auto_start"),
    ),
    action_warp(
        "support",
        Some("notices"),
        "vc",
        None,
        "VCパネルへ移動",
        "vc_auto_start",
    ),
    // support:notices(globalchat) ⇔ vc:gvc_rooms
    action_warp(
        "support",
        Some("notices"),
        "vc",
        Some("gvc_rooms"),
        "グローバルVCへ移動",
        "globalchat",
    ),
    genre_warp(
        "vc",
        Some("gvc_rooms"),
        "support",
        Some("notices"),
        "グローバルチャット設定へ移動",
        Some("globalchat"),
    ),
    // general:money ⇔ general:boardnotify_rta
    genre_warp(
        "general",
        Some("money"),
        "general",
        Some("boardnotify_rta"),
        "RTAランキングへ移動",
        None,
    ),
    genre_warp(
        "general",
        Some("boardnotify_rta"),
        "general",
        Some("money"),
        "マネーへ移動",
        None,
    ),
    // game ハブ（今月のゲーム王）⇔ general:boardnotify_rta
    genre_warp(
        "game",
        None,
        "general",
        Some("boardnotify_rta"),
        "RTAランキングへ移動",
        Some("monthly_king"),
    ),
    genre_warp(
        "general",
        Some("boardnotify_rta"),
        "game",
        None,
        "ゲームへ移動",
        Some("monthly_king"),
    ),
];

/// (root, genre) を起点とするワープ。既定はジャンルパネル表示用
/// （scope = "genre"）。
pub fn warps_from(root: &str, genre: Option<&str>) -> Vec<&'static PanelWarp> {
    warps_from_scope(root, genre, "genre")
}

/// scope を指定して (root, genre) 起点のワープを引く。
pub fn warps_from_scope(root: &str, genre: Option<&str>, scope: &str) -> Vec<&'static PanelWarp> {
    PANEL_WARPS
        .iter()
        .filter(|warp| warp.from_root == root && warp.from_genre == genre && warp.scope == scope)
        .collect()
}

/// ワープボタンの custom_id（Python 版 make_warp_button /
/// SupportWarpButton と同じ固定形 `panel:<root>:warp_<to_root>_<genre|hub>`）。
pub fn warp_custom_id(from_root: &str, warp: &PanelWarp) -> String {
    format!(
        "panel:{from_root}:warp_{}_{}",
        warp.to_root,
        warp.to_genre.unwrap_or("hub")
    )
}

/// ワープ custom_id の中身（`warp_<to_root>_<to_genre|hub>`）を解釈する。
/// 戻り値は (to_root, to_genre)。ジャンルキーはアンダースコアを含み
/// 得るため、既知ルート接頭辞で分割する。
pub fn parse_warp_target(rest: &str) -> Option<(&str, Option<&str>)> {
    let body = rest.strip_prefix("warp_")?;
    for root in ["general", "support", "vc", "game", "help"] {
        if let Some(genre) = body.strip_prefix(&format!("{root}_")) {
            return Some((root, if genre == "hub" { None } else { Some(genre) }));
        }
    }
    None
}

/// (from_root, from_genre, to_root, to_genre) からワープ定義を引く
/// （custom_id 経由の着地で、押されたボタンに対応する定義を特定する）。
pub fn find_warp(
    from_root: &str,
    from_genre: Option<&str>,
    to_root: &str,
    to_genre: Option<&str>,
) -> Option<&'static PanelWarp> {
    PANEL_WARPS.iter().find(|warp| {
        warp.from_root == from_root
            && warp.from_genre == from_genre
            && warp.to_root == to_root
            && warp.to_genre == to_genre
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn table_matches_python() {
        assert_eq!(PANEL_WARPS.len(), 14);
        // support boardnotify は genre スコープ1本だけ。
        let support_boardnotify = warps_from("support", Some("boardnotify"));
        assert_eq!(support_boardnotify.len(), 1);
        assert_eq!(support_boardnotify[0].to_root, "general");
        assert_eq!(support_boardnotify[0].to_genre, Some("boardnotify_rta"));
        // support notices の genre スコープは levelup の1本だけ。
        let notices = warps_from("support", Some("notices"));
        assert_eq!(notices.len(), 1);
        assert_eq!(notices[0].to_genre, Some("exp"));
        // notices の action スコープは2本（voice_trigger / vc_auto_start /
        // globalchat のうち vc 行き）。
        let notices_actions = warps_from_scope("support", Some("notices"), "action");
        assert_eq!(notices_actions.len(), 3);
        // general boardnotify_rta からは3本出る
        // （support boardnotify / general money / game ハブ）。
        let rta = warps_from("general", Some("boardnotify_rta"));
        assert_eq!(rta.len(), 3);
        // vc ハブ（genre なし）。
        let vc_hub = warps_from("vc", None);
        assert_eq!(vc_hub.len(), 1);
        assert_eq!(vc_hub[0].to_root, "support");
    }

    #[test]
    fn custom_id_round_trip() {
        let warp = warps_from("general", Some("money"))[0];
        let id = warp_custom_id("general", warp);
        assert_eq!(id, "panel:general:warp_general_boardnotify_rta");
        let rest = id.strip_prefix("panel:general:").unwrap();
        assert_eq!(
            parse_warp_target(rest),
            Some(("general", Some("boardnotify_rta")))
        );
        let hub = warps_from("game", None)[0];
        let id = warp_custom_id("game", hub);
        assert_eq!(id, "panel:game:warp_general_boardnotify_rta");
        // hub 着地。
        let vc = &PANEL_WARPS[7];
        let id = warp_custom_id("support", vc);
        assert_eq!(id, "panel:support:warp_vc_hub");
        assert_eq!(
            parse_warp_target(id.strip_prefix("panel:support:").unwrap()),
            Some(("vc", None))
        );
    }
}
