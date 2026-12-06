//! スラッシュコマンドとプレフィックスコマンドの返信の違いを吸収する部品。
//!
//! - ``Responder``: commands.Context と discord.Interaction のどちらからでも同じ書き方で返信できる薄い包み。
//!   /music・/voice の実装関数（``_xxx_impl``）はこれを受け取る。
//!
//! 旧コマンド（/play・!rec など）から新しいコマンドへ案内する ``legacy`` デコレーターは、
//! 旧コマンドを削除したときに一緒に消した。モジュール名は import している場所が多いのでそのまま残している。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/legacy.py:9:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/support/legacy.py:11:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/legacy.py:12:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/legacy.py:13:0)

// UNIMPLEMENTED: function is_interaction: parameter `source` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/legacy.py:18:0)

const TRANSIENT_LOG_DELETE_AFTER_SECONDS: i64 = 15;

fn schedule_message_delete(message: Any, delay: f64) {
    "``delay`` 秒後にメッセージを消すタスクを予約する。\n\n    discord.py の ``Webhook.send``（interaction.followup）は ``delete_after``\n    引数に対応していないため、followup 経由の自動削除はこちらで行う。\n    ";
    asyncio::ensure_future(_delete_message_later(message, delay));
}

// UNIMPLEMENTED: class Responder: field `source` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/support/legacy.py:45:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/legacy.py:27:0)
}
