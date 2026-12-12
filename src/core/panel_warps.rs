//! ルートパネル間のジャンルワープ（関連ジャンルへの移動ボタン）の宣言的対応表。
//!
//! 各ルートパネル（/general /vc /game /support）は、自分のジャンルに
//! 対応するワープがあればパネル末尾に「◯◯へ移動」ボタンを自動配置する。
//! 着地は対象ルートのパネルを対象ジャンルで開く（landing="panel"）。
//!
//! 対応表の書き方:
//! - ``from_genre`` / ``to_genre`` は各ルートの実ジャンルキーを使う
//!   （general: core/general/common.py の GENERAL_GENRES、vc: core/vc/common.py
//!   の VOICE_GENRES、support: core/support/common.py の SUPPORT_GENRES、
//!   game: core/game/hub/cog.py の GAME_GENRES）。
//! - ジャンルでなくルートのハブ全体が起点/着地の場合は ``None`` を使う
//!   （game ハブはジャンル未選択が既定で、今月のゲーム王ボタンもハブにある。
//!   vc ハブも同様にジャンル未選択で開ける）。
//! - ``scope="genre"``: ジャンルパネルにボタンを出すワープ。
//! - ``scope="action"``: 特定アクション（``anchor``）に紐づくワープ。
//!   ジャンルパネルには出さない。support の notices ジャンルは
//!   「ジャンル単位でワープ1本まで」（levelup の general:exp 行き）という
//!   制約があるため、notices 起点の残りは action スコープで宣言だけする。

// from __future__ import annotations (compile-time only)

// import dataclasses (mapped)

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PanelWarp {
    pub from_root: String,
    pub from_genre: Option<String>,
    pub to_root: String,
    pub to_genre: Option<String>,
    pub label: String,
    pub landing: String,
    pub scope: String,
    pub anchor: Option<String>,
}
impl std::fmt::Display for PanelWarp {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "PanelWarp(")?;
        write!(
            __f,
            "from_root='{}'",
            self.from_root.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "from_genre={:?}", self.from_genre)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "to_root='{}'",
            self.to_root.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "to_genre={:?}", self.to_genre)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "label='{}'",
            self.label.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "landing='{}'",
            self.landing.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "scope='{}'",
            self.scope.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "anchor={:?}", self.anchor)?;
        write!(__f, ")")
    }
}
impl PanelWarp {
    pub fn __xlate_placeholder() -> Self {
        Self {
            from_root: String::new(),
            from_genre: None,
            to_root: String::new(),
            to_genre: None,
            label: String::new(),
            landing: String::new(),
            scope: String::new(),
            anchor: None,
        }
    }
    pub fn new(
        from_root: String,
        from_genre: Option<String>,
        to_root: String,
        to_genre: Option<String>,
        label: String,
        landing: String,
        scope: String,
        anchor: Option<String>,
    ) -> Self {
        Self {
            from_root,
            from_genre,
            to_root,
            to_genre,
            label,
            landing,
            scope,
            anchor,
        }
    }
}

pub fn warps_from(root: String, genre: Option<String>, scope: String) -> Vec<PanelWarp> {
    PANEL_WARPS
        .iter()
        .filter(|warp| {
            (**warp).from_root == root && (**warp).from_genre == genre && (**warp).scope == scope
        })
        .map(|warp| (*warp).clone())
        .collect::<Vec<_>>()
}

// UNIMPLEMENTED: return type of `make_warp_button` cannot be determined uniquely from its return statements (core/panel_warps.py:84:0)

// UNIMPLEMENTED: function `build_warp_panel` has unannotated parameter(s): bot (core/panel_warps.py:121:0)

pub fn main() {
    let mut PANEL_WARPS: Vec<PanelWarp> = (
        PanelWarp::new(
            "support".to_string(),
            Some("boardnotify".to_string()),
            "general".to_string(),
            Some("boardnotify_rta".to_string()),
            "RTAランキングへ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            { None },
        ),
        PanelWarp::new(
            "general".to_string(),
            Some("boardnotify_rta".to_string()),
            "support".to_string(),
            Some("boardnotify".to_string()),
            "boardNotifyへ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            { None },
        ),
        PanelWarp::new(
            "support".to_string(),
            Some("notices".to_string()),
            "general".to_string(),
            Some("exp".to_string()),
            "EXP・レベルへ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            Some("levelup_notify".to_string()),
        ),
        PanelWarp::new(
            "general".to_string(),
            Some("exp".to_string()),
            "support".to_string(),
            Some("notices".to_string()),
            "レベルアップ通知へ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            Some("levelup_notify".to_string()),
        ),
        PanelWarp::new(
            "vc".to_string(),
            Some("trigger".to_string()),
            "support".to_string(),
            Some("notices".to_string()),
            "音声トリガー設定へ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            Some("voice_trigger".to_string()),
        ),
        PanelWarp::new(
            "support".to_string(),
            Some("notices".to_string()),
            "vc".to_string(),
            Some("trigger".to_string()),
            "音声トリガーへ移動".to_string(),
            "panel".to_string(),
            "action".to_string(),
            Some("voice_trigger".to_string()),
        ),
        PanelWarp::new(
            "vc".to_string(),
            { None },
            "support".to_string(),
            Some("notices".to_string()),
            "VC自動参加設定へ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            Some("vc_auto_start".to_string()),
        ),
        PanelWarp::new(
            "support".to_string(),
            Some("notices".to_string()),
            "vc".to_string(),
            { None },
            "VCパネルへ移動".to_string(),
            "panel".to_string(),
            "action".to_string(),
            Some("vc_auto_start".to_string()),
        ),
        PanelWarp::new(
            "support".to_string(),
            Some("notices".to_string()),
            "vc".to_string(),
            Some("gvc_rooms".to_string()),
            "グローバルVCへ移動".to_string(),
            "panel".to_string(),
            "action".to_string(),
            Some("globalchat".to_string()),
        ),
        PanelWarp::new(
            "vc".to_string(),
            Some("gvc_rooms".to_string()),
            "support".to_string(),
            Some("notices".to_string()),
            "グローバルチャット設定へ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            Some("globalchat".to_string()),
        ),
        PanelWarp::new(
            "general".to_string(),
            Some("money".to_string()),
            "general".to_string(),
            Some("boardnotify_rta".to_string()),
            "RTAランキングへ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            { None },
        ),
        PanelWarp::new(
            "general".to_string(),
            Some("boardnotify_rta".to_string()),
            "general".to_string(),
            Some("money".to_string()),
            "マネーへ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            { None },
        ),
        PanelWarp::new(
            "game".to_string(),
            { None },
            "general".to_string(),
            Some("boardnotify_rta".to_string()),
            "RTAランキングへ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            Some("monthly_king".to_string()),
        ),
        PanelWarp::new(
            "general".to_string(),
            Some("boardnotify_rta".to_string()),
            "game".to_string(),
            { None },
            "ゲームへ移動".to_string(),
            "panel".to_string(),
            "genre".to_string(),
            Some("monthly_king".to_string()),
        ),
    );
}
