//! チーム／クラン基盤 v1 のテスト（2026-11-06、残移植 Phase F）。
//!
//! - 作成（名前の重複チェック・正規化）、参加・脱退・解散（リーダー権限）
//! - 所属は1人1クランまで
//! - 貢献ポイントは所属中だけ貯まり、クラン内ランキングに反映される
//! - 作成コストは wallet CAS で支払い、失敗時は引かれない
//! - 貢献フック（採掘）で実際にポイントが付く

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:9:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:11:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:13:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:14:0)

// UNIMPLEMENTED: import core.game.clan (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:19:0)

// UNIMPLEMENTED: class StoreTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:20:0)

// UNIMPLEMENTED: class _Wallet: field `balances` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:76:0)

// UNIMPLEMENTED: class _Bot: field `_wallet` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:98:0)

// UNIMPLEMENTED: class CogTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:106:0)

// UNIMPLEMENTED: class ContributionHookTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_clan.py:146:0)

fn main() {
    sys.path.insert(
        0,
        (std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string()),
    );
    unittest::main();
}
