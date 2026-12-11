//! AI TRPG のテーマパック（世界観の差分）と、パックごとの公式シナリオ台本。
//!
//! コアシステム（system.py）は全テーマ共通。パックは職業・技能差分・任意
//! ルール・語り口だけを持ち、追加はこのファイルへのデータ追加で完結する。
//! 各パックには手書きの公式シナリオを1本ずつ同梱し、AI 生成が使えない
//! 場合のフォールバック台本も兼ねる。

// from __future__ import annotations (compile-time only)

pub const PACK_ORDER: &[&str] = &["modern_mystery", "modern_horror", "fantasy"];

// UNIMPLEMENTED: function get_pack: return type annotation has no Rust equivalent in v1 (core/game/trpg/packs.py:115:0)

pub fn main() {
    // UNIMPLEMENTED: annotated assignment `PACKS` has an unsupported type annotation (core/game/trpg/packs.py:11:0)
}
