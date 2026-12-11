//! AI TRPG のセッション状態（コードが正を持つ、Discord 非依存）。
//!
//! 状態は全て素の dict で JSON 化でき、game_restore にそのまま載る。
//! LLM はここにある事実（HP・判定結果・開示済み情報）を覆せない。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/game/trpg/session.py:9:0)

// import random (mapped)

// project import `core.game.trpg` resolved via crate::

pub const MAX_PLAYERS: i64 = 4;

// UNIMPLEMENTED: class TrpgSession: field `channel_id` has no usable type annotation (from the __init__ parameter) (core/game/trpg/session.py:17:0)

fn main() {}
