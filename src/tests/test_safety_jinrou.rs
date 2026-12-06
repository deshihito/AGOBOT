//! 人狼まわりのセーフティ修正（監査 A-1/A-3/A-4/B-5/E-11/E-12）の回帰テスト。
//!
//! 対象:
//! - A-1: game_restore ストアに jinrou が登録され、保存→再読込の往復が成立する
//! - A-3: 参加上限 24 人（25 人目を断る）
//! - A-4: 除外役職セレクト分割で全 26 役職が選べる／ADV_ROLES にネット民
//! - B-5: ActionSelectView の実行者検証
//! - E-11: 開始後の参加者 force_end は投了として Elo 記録経路を呼ぶ
//! - E-12: assign_roles がモジュール global random を使わない

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:12:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:13:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:14:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:16:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:23:0)

// UNIMPLEMENTED: import game_fakes (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:24:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:26:0)

// UNIMPLEMENTED: import core.game.jinrou.entry (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:27:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:28:0)

// UNIMPLEMENTED: import core.game.jinrou (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:29:0)

// UNIMPLEMENTED: import core.game.jinrou.game (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:30:0)

// UNIMPLEMENTED: import core.game.jinrou.ratings (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:31:0)

// UNIMPLEMENTED: import core.game.jinrou.views (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:32:0)

// UNIMPLEMENTED: function _member: parameter `uid` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:37:0)

// UNIMPLEMENTED: class SnapshotRoundtripTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:44:0)

// UNIMPLEMENTED: class RecruitCapTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:94:0)

// UNIMPLEMENTED: class SetupRolesTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:129:0)

// UNIMPLEMENTED: class NightActionGuardTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:167:0)

// UNIMPLEMENTED: class ForceEndSurrenderTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:238:0)

// UNIMPLEMENTED: class AssignRolesSystemRandomTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_safety_jinrou.py:311:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    for p in (ROOT.clone(), ROOT / "tests") {
        if !sys.path.contains(&(p.to_string())) {
            sys.path.insert(0, (p.to_string()));
        }
    }
    unittest::main();
}
