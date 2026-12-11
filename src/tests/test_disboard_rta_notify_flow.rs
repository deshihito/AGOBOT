//! 全7サービスの通知フロー通し回帰テスト。
//!
//! ユーザー報告 (2026-11-08): Dicoall 等の新サービスで「RTA記録」embed と
//! リマインダーの「〜 できます」embed が投稿されない。
//!
//! 既存の検知テスト (test_disboard_rta_new_services.py 等) は detect_event のみを
//! 対象にしていたため、検知→リマインダー登録→発火→完了記録→RTA embed 投稿の
//! 通し経路はどのサービスについても検証されていなかった。本ファイルは実キャプ
//! チャ (2026-10-29 / 2026-11-05) と同じ形状のメッセージを使い、実エントリポイ
//! ント on_message 経由で全7種をパラメタライズして検証する。
//!
//! フェイクは実物の discord.py Message が持つ属性だけを持たせる (余分な属性を
//! 持たせると実物の欠陥を見逃すため)。

// import asyncio (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_disboard_rta_notify_flow.py:16:0)

// import datetime (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_disboard_rta_notify_flow.py:18:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_disboard_rta_notify_flow.py:20:0)

// UNIMPLEMENTED: project import `core.game.rta.entry` has unresolved symbol(s): BumpRta (tests/test_disboard_rta_notify_flow.py:21:0)

// UNIMPLEMENTED: project import `core.game.rta.helpers` has unresolved symbol(s): _snowflake_ts (tests/test_disboard_rta_notify_flow.py:22:0)

pub const DISCORD_EPOCH_MS: i64 = 1420070400000;

pub const GUILD_ID: i64 = 999;

pub const CHANNEL_ID: i64 = 555;

pub const USER_ID: i64 = 777;

pub const BOT_IDS: &[(&str, i64)] = &[
    ("bump", 302050872383242240),
    ("up", 761562078095867916),
    ("vote", 1233072112139501608),
    ("takasumi", 981314695543783484),
    ("dicoall", 903541413298450462),
    ("dcafe", 850493201064132659),
    ("sharkbot", 1322100616369147924),
];

// UNIMPLEMENTED: function `_snowflake` has unannotated parameter(s): dt (tests/test_disboard_rta_notify_flow.py:40:0)

// UNIMPLEMENTED: function `_embed` has unannotated parameter(s): title, description, url, footer, fields (tests/test_disboard_rta_notify_flow.py:44:0)

// UNIMPLEMENTED: function `_service_message` has unannotated parameter(s): kind, at, channel (tests/test_disboard_rta_notify_flow.py:55:0)

// UNIMPLEMENTED: class FakeTable: field `_db` has no usable type annotation (from the __init__ parameter) (tests/test_disboard_rta_notify_flow.py:108:0)

// UNIMPLEMENTED: class FakeDB: field `tables` has no usable type annotation (from the __init__ parameter) (tests/test_disboard_rta_notify_flow.py:212:0)

// UNIMPLEMENTED: class FakeChannel: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_disboard_rta_notify_flow.py:231:0)

// UNIMPLEMENTED: class ForbiddenChannel: inheritance from FakeChannel is not supported in v1 (tests/test_disboard_rta_notify_flow.py:247:0)

// UNIMPLEMENTED: class NotifyFlowTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_disboard_rta_notify_flow.py:253:0)

// UNIMPLEMENTED: class ReconcileRestoreTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_disboard_rta_notify_flow.py:326:0)

// UNIMPLEMENTED: class SendFailureVisibilityTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_disboard_rta_notify_flow.py:374:0)

pub fn main() {
    unittest.main();
}
