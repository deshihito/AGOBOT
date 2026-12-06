//! ショートカット v2（params プリセット）のテスト。
//!
//! - core/shortcuts の v2 保存と旧形式（action.options）との互換
//! - params の ParamSpec 検証（正常系・未知キー・型違い・範囲外・choices 外）
//! - レジストリの vc ParamSpec が dispatch_voice_action の実在引数と一致すること
//! - GeneralCog.execute_shortcut が vc にはフィルタ済み params を、game には
//!   params（旧 options と等価）を渡し、general / support は従来どおり呼ぶこと

// UNIMPLEMENTED: import inspect (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:10:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:12:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:13:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:15:0)

// UNIMPLEMENTED: import cogs.general (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:21:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:22:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:23:0)

// UNIMPLEMENTED: import core.general.action_registry (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:24:0)

// UNIMPLEMENTED: class MemoryStore: field `data` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:27:0)

// UNIMPLEMENTED: class ShortcutStorageV2Test: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:41:0)

// UNIMPLEMENTED: class EffectiveParamsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:96:0)

// UNIMPLEMENTED: class ValidateParamsTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:115:0)

// UNIMPLEMENTED: class VcParamSpecConsistencyTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:152:0)

// UNIMPLEMENTED: function _message: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:203:0)

// UNIMPLEMENTED: function _cog: parameter `cogs_by_name` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:213:0)

// UNIMPLEMENTED: class ExecuteShortcutParamsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_shortcut_params.py:221:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
