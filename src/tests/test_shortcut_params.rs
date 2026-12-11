//! ショートカット v2（params プリセット）のテスト。
//!
//! - core/shortcuts の v2 保存と旧形式（action.options）との互換
//! - params の ParamSpec 検証（正常系・未知キー・型違い・範囲外・choices 外）
//! - レジストリの vc ParamSpec が dispatch_voice_action の実在引数と一致すること
//! - GeneralCog.execute_shortcut が vc にはフィルタ済み params を、game には
//!   params（旧 options と等価）を渡し、general / support は従来どおり呼ぶこと

// UNIMPLEMENTED: import `inspect` has no Rust mapping (tests/test_shortcut_params.py:10:0)

// import sys (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_shortcut_params.py:12:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_shortcut_params.py:13:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_shortcut_params.py:15:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): GeneralCog (tests/test_shortcut_params.py:21:0)

// project import `core.general` resolved via crate::

// project import `core.general` resolved via crate::

pub use crate::core::general::action_registry::ParamSpec;

// UNIMPLEMENTED: class MemoryStore: field `data` has no usable type annotation (from the __init__ parameter) (tests/test_shortcut_params.py:27:0)

// UNIMPLEMENTED: class ShortcutStorageV2Test: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_shortcut_params.py:41:0)

// UNIMPLEMENTED: class EffectiveParamsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_shortcut_params.py:96:0)

// UNIMPLEMENTED: class ValidateParamsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_shortcut_params.py:115:0)

// UNIMPLEMENTED: class VcParamSpecConsistencyTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_shortcut_params.py:152:0)

// UNIMPLEMENTED: function `_message` has unannotated parameter(s): user_id (tests/test_shortcut_params.py:203:0)

// UNIMPLEMENTED: function `_cog` has unannotated parameter(s): cogs_by_name (tests/test_shortcut_params.py:213:0)

// UNIMPLEMENTED: class ExecuteShortcutParamsTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_shortcut_params.py:221:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    unittest.main();
}
