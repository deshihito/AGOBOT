//! 抽選（giveaway）。入口は /giveaway の 1 つだけ。
//!
//! - 主催者が賞品・当選人数・期間・チャンネル・（任意）参加に必要なロール・（任意）参加費を決める。
//! - 参加はボタン。もう一度押すと参加を取り消す（参加費は返金）。
//! - 時間になると自動で抽選。主催者（またはサーバー管理権限のある人）は「管理」ボタンから
//!   今すぐ終了・再抽選・中止ができる（中止すると参加費は全員に返金）。
//! - 状態は core/support/storage.py の KVStore（bot_kv、namespace "giveaway"）に保存し、再起動後はタイマーを再開する。
//! - 参加費は /pay と同じ残高更新（WalletCog._change_balance、残高を読み直して食い違いなら再試行）で引く。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:10:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:12:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:13:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:14:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:15:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:16:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:18:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:19:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:20:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:22:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:23:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:24:0)

const NAMESPACE: &str = "giveaway";

const JOIN_PREFIX: &str = "giveaway:join:";

const MANAGE_PREFIX: &str = "giveaway:manage:";

const MAX_WINNERS: i64 = 20;

const MAX_COST: i64 = 100000;

// UNIMPLEMENTED: function draw: parameter `exclude` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:39:0)

// UNIMPLEMENTED: function build_embed: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:44:0)

// UNIMPLEMENTED: function build_view: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:67:0)

// UNIMPLEMENTED: class ManageView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:78:0)

// UNIMPLEMENTED: class GiveawayCog: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:128:0)

fn main() {
    let mut log = logging::getLogger(__name__);
    let mut MAX_MINUTES = 60 * 24 * 14;
    let mut KEEP_FINISHED_SECONDS = 7 * 24 * 3600;
    (RUNNING, ENDED, CANCELLED) = ("running", "ended", "cancelled");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/giveaway/cog.py:423:0)
}
