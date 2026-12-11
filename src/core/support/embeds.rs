//! embed 構築の共通ヘルパー。
//!
//! 文言の単一置き場である core/support/messages.py とは役割を分け、こちらは
//! embed の様式（色などの構造）だけを持つ。各機能で複製されていた
//! 白基調の embed 工場 `we()` をここに集約した。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/embeds.py:10:0)

pub const WHITE: i64 = 16777215;

// UNIMPLEMENTED: function we: return type annotation has no Rust equivalent in v1 (core/support/embeds.py:15:0)

fn main() {}
