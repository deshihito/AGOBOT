//! 隠しチャンネル（Bot が閲覧できないチャンネル）への安全対策ヘルパー。
//!
//! 2026-11-16 から Discord は、Bot が閲覧できないチャンネルを
//! 名前 ``___hidden___`` で届けるようになる。保証されるのは
//! チャンネル ID・種類・位置・親チャンネルだけで、名前・トピック・
//! 権限上書きなどのフィールドは信頼できない。
//!
//! このモジュールは「そのチャンネルは隠しチャンネルか」の判定と、
//! 表示用の安全な名前だけを提供する。隠しチャンネルの名前に依存する
//! 処理は置かず、判定はセンチネル名との一致だけで行う。

// from __future__ import annotations (compile-time only)

pub const HIDDEN_CHANNEL_NAME: &str = "___hidden___";

pub const HIDDEN_CHANNEL_LABEL: &str = "（閲覧できないチャンネル）";

// UNIMPLEMENTED: function `is_hidden_channel` has unannotated parameter(s): channel (core/channel_safety.py:21:0)

// UNIMPLEMENTED: function `channel_display_name` has unannotated parameter(s): channel (core/channel_safety.py:29:0)

fn main() {}
