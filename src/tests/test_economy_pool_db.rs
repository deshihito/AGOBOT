//! EconomyPoolStore の Postgres バックエンド（コイン API 直接化 第2段）。
//!
//! フェイクの db_api クライアントで SQL 関数（docs/sql/economy_pool.sql）の
//! 意味論を再現し、次を検証する:
//! - 初回利用時に JSON の現在値が economy_pool_seed で DB へ移行される
//! - pay_house / add_loss / pay / refund / refund_house が DB を正として動き、
//!   JSON ファイルは書き換わらない
//! - RPC が使えない環境では従来の JSON 経路へフォールバックする
//! - 週次還流などの出口系は DB 行への CAS で適用される
//! - snapshot は他経路（Web 直接適用）の変更を取り込む

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_economy_pool_db.py:18:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_economy_pool_db.py:21:0)

// project import `config` resolved via crate::

// project import `core.general.circulation` resolved via crate::

// UNIMPLEMENTED: project import `core.general.circulation.economy_pool` has unresolved symbol(s): EconomyPoolStore (tests/test_economy_pool_db.py:25:0)

pub const _STATE_KEYS: (&str, &str, &str, &str, &str, &str, &str, &str, &str) = (
    "pool",
    "treasury",
    "total_recycled",
    "total_paid",
    "total_released",
    "total_boosted",
    "lottery_boost_pending",
    "total_house_paid",
    "last_release_date",
);

// UNIMPLEMENTED: class _Response: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_economy_pool_db.py:36:0)

// UNIMPLEMENTED: class _RpcCall: field `_client` has no usable type annotation (from the __init__ parameter) (tests/test_economy_pool_db.py:41:0)

// UNIMPLEMENTED: class _TableQuery: field `_client` has no usable type annotation (from the __init__ parameter) (tests/test_economy_pool_db.py:51:0)

// UNIMPLEMENTED: class _FakeDbClient: field `fail_rpc` has no usable type annotation (from the __init__ parameter) (tests/test_economy_pool_db.py:85:0)

// UNIMPLEMENTED: class EconomyPoolDbTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_economy_pool_db.py:162:0)

pub fn main() {
    let mut JST = timezone(timedelta());
    unittest.main();
}
