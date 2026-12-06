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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:22:0)

// UNIMPLEMENTED: import dataclasses (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:24:0)

struct PanelWarp {}

impl PanelWarp {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:29:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:30:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:31:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:32:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:33:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:34:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:35:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:36:4)
}

// UNIMPLEMENTED: function warps_from: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:76:0)

// UNIMPLEMENTED: function make_warp_button: function returns a value but has no return type annotation, and the return type cannot be determined uniquely from the return expressions (deterministic inference failed) (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:84:0)

// UNIMPLEMENTED: function build_warp_panel: parameter `bot` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:121:0)

fn main() {
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/panel_warps.py:39:0)
}
