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
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/panel_warps.py:29:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/panel_warps.py:30:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/panel_warps.py:31:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/panel_warps.py:32:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/panel_warps.py:33:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/panel_warps.py:34:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/panel_warps.py:35:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/panel_warps.py:36:4)
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/panel_warps.py:76:0)

// UNIMPLEMENTED: return type of `make_warp_button` cannot be determined uniquely from its return statements (core/panel_warps.py:84:0)

// UNIMPLEMENTED: function `build_warp_panel` has unannotated parameter(s): bot (core/panel_warps.py:121:0)

pub fn main() {
    // UNIMPLEMENTED: annotated assignment `PANEL_WARPS` has an unsupported type annotation (core/panel_warps.py:39:0)
}
