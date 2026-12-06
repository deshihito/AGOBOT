//! AI TRPG の GM 層（DeepAI Code 経由、free-only は既存ルートが担保）。
//!
//! GM は構造化 JSON だけを返し、状態変更は提案に留まる（適用は
//! session.apply_deltas のホワイトリスト検証を通る）。AI が使えない・
//! 壊れた JSON を返した場合は、パック同梱の公式台本と定型解決で
//! セッションが止まらないようにする（フォールバック）。
//! 秘密情報（NPC の secret、未開示の手がかり）は、開示条件を満たすまで
//! GM への文脈にも含めない。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:11:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:14:0)

// UNIMPLEMENTED: import core.game.trpg.packs (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:17:0)

const _PREFERRED_MODEL_HINT: &str = "claude-haiku";

const _MAX_NARRATION: i64 = 1200;

// UNIMPLEMENTED: function parse_gm_json: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:54:0)

// UNIMPLEMENTED: function _scenario_context: parameter `pack` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:74:0)

// UNIMPLEMENTED: function build_resolve_messages: parameter `session` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:113:0)

// UNIMPLEMENTED: function fallback_resolution: parameter `session` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:165:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:25:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:41:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:91:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/gm.py:182:0)
}
