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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/channel_safety.py:12:0)

const HIDDEN_CHANNEL_NAME: &str = "___hidden___";

const HIDDEN_CHANNEL_LABEL: &str = "（閲覧できないチャンネル）";

// UNIMPLEMENTED: function is_hidden_channel: parameter `channel` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/channel_safety.py:21:0)

// UNIMPLEMENTED: function channel_display_name: parameter `channel` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/channel_safety.py:29:0)

fn main() {}
