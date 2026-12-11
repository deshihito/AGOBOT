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

pub struct PanelWarp {}
impl PanelWarp {
    // UNIMPLEMENTED: class variable `from_root` without a value is unsupported (core/panel_warps.py:29:4)
    // UNIMPLEMENTED: class variable `from_genre` without a value is unsupported (core/panel_warps.py:30:4)
    // UNIMPLEMENTED: class variable `to_root` without a value is unsupported (core/panel_warps.py:31:4)
    // UNIMPLEMENTED: class variable `to_genre` without a value is unsupported (core/panel_warps.py:32:4)
    // UNIMPLEMENTED: class variable `label` without a value is unsupported (core/panel_warps.py:33:4)
    pub const landing: &'static str = "panel";
    pub const scope: &'static str = "genre";
    fn __classvar_anchor() -> Option<String> {
        static DATA: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
        DATA.get_or_init(|| ()).clone()
    }
}

pub fn warps_from(root: String, genre: Option<String>, scope: String) -> Vec<PanelWarp> {
    PANEL_WARPS
        .into_iter()
        .filter(|warp| warp.from_root == root && warp.from_genre == genre && warp.scope == scope)
        .map(|warp| warp)
        .collect::<Vec<_>>()
}

// UNIMPLEMENTED: return type of `make_warp_button` cannot be determined uniquely from its return statements (core/panel_warps.py:84:0)

// UNIMPLEMENTED: function `build_warp_panel` has unannotated parameter(s): bot (core/panel_warps.py:121:0)

pub fn main() {
    let mut PANEL_WARPS: Vec<PanelWarp> = (
        PanelWarp::new(
            "support",
            "boardnotify",
            "general",
            "boardnotify_rta",
            "RTAランキングへ移動",
        ),
        PanelWarp::new(
            "general",
            "boardnotify_rta",
            "support",
            "boardnotify",
            "boardNotifyへ移動",
        ),
        PanelWarp::new("support", "notices", "general", "exp", "EXP・レベルへ移動"),
        PanelWarp::new(
            "general",
            "exp",
            "support",
            "notices",
            "レベルアップ通知へ移動",
        ),
        PanelWarp::new(
            "vc",
            "trigger",
            "support",
            "notices",
            "音声トリガー設定へ移動",
        ),
        PanelWarp::new("support", "notices", "vc", "trigger", "音声トリガーへ移動"),
        PanelWarp::new("vc", (), "support", "notices", "VC自動参加設定へ移動"),
        PanelWarp::new("support", "notices", "vc", (), "VCパネルへ移動"),
        PanelWarp::new(
            "support",
            "notices",
            "vc",
            "gvc_rooms",
            "グローバルVCへ移動",
        ),
        PanelWarp::new(
            "vc",
            "gvc_rooms",
            "support",
            "notices",
            "グローバルチャット設定へ移動",
        ),
        PanelWarp::new(
            "general",
            "money",
            "general",
            "boardnotify_rta",
            "RTAランキングへ移動",
        ),
        PanelWarp::new(
            "general",
            "boardnotify_rta",
            "general",
            "money",
            "マネーへ移動",
        ),
        PanelWarp::new(
            "game",
            (),
            "general",
            "boardnotify_rta",
            "RTAランキングへ移動",
        ),
        PanelWarp::new("general", "boardnotify_rta", "game", (), "ゲームへ移動"),
    );
}
