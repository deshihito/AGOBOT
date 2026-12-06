//! メンバーキャッシュ方針と、キャッシュに頼らないメンバー取得。
//!
//! メモリ方針（2026-11-12）:
//! - 起動時の全ギルド一括チャンク（chunk_guilds_at_startup）は行わない。
//!   チャンクすると全サーバーの全メンバーが起動直後に常駐し、Pi の
//!   メモリを圧迫する（実測で Bot プロセス約 1.3GB の主因候補）。
//! - その代わり、メンバー全件が本当に必要な機能は必要な瞬間に
//!   ``fetch_members`` で取得する（discord.py の fetch 系はキャッシュに
//!   残らないため、一時的な使用で済む）。
//! - member_cache_flags は既定（joined / voice）のままにする。
//!   joined を切ると GUILD_CREATE 由来や参加・更新イベントで得た
//!   メンバーまで落ち、プレゼンス更新の配信範囲（fujo status の
//!   PRESENCE 検知）も狭まるため、削減対象はチャンクに絞る。
//! - メッセージキャッシュは 500 件に絞る（編集・削除検知は直近分で足りる）。
//! - typing intent は on_typing を使う機能が無いため切る（受信量の削減）。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/member_access.py:18:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/member_access.py:20:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/member_access.py:21:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/member_access.py:23:0)

const MAX_MESSAGES: i64 = 500;

const MAX_RATELIMIT_TIMEOUT_SECONDS: f64 = 30.0;

// UNIMPLEMENTED: function build_intents: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/member_access.py:39:0)

fn bot_client_kwargs() -> HashMap<String, Any> {
    "commands.Bot(...) へ渡すメモリ方針込みのキーワード引数。";
    HashMap::from([
        ("intents", build_intents()),
        ("chunk_guilds_at_startup", false),
        ("max_messages", MAX_MESSAGES),
        ("max_ratelimit_timeout", MAX_RATELIMIT_TIMEOUT_SECONDS),
    ])
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/member_access.py:57:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/member_access.py:79:0)
}
