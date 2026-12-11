//! EXP の保存条件のテスト (監査 #3: 実際に変わったときだけ保存する)。
//!
//! - VC tick: 付与ゼロの周期では _exp_save を呼ばない / 付与があれば呼ぶ
//! - VC 入退室: 付与も計測フラグの変化も無い退室では保存しない

// import json (mapped)

// import os (mapped)

// import tempfile (mapped)

// import pathlib (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_exp_save.py:12:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_exp_save.py:13:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_exp_save.py:14:0)

// project import `core.general.entry` resolved via crate::

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): GeneralCog (tests/test_exp_save.py:17:0)

// project import `core.support` resolved via crate::

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (tests/test_exp_save.py:19:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_exp_save.py:22:0)

// UNIMPLEMENTED: class _FakeChannel: field `voice_states` has no usable type annotation (from the __init__ parameter) (tests/test_exp_save.py:34:0)

// UNIMPLEMENTED: class _FakeGuild: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_exp_save.py:39:0)

// UNIMPLEMENTED: function `_make_cog` has unannotated parameter(s): guilds (tests/test_exp_save.py:49:0)

// UNIMPLEMENTED: class ExpVcTickSaveTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_exp_save.py:56:0)

// UNIMPLEMENTED: class ExpVoiceStateSaveTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_exp_save.py:114:0)

// UNIMPLEMENTED: class StoreFetchGuildSettingsTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_exp_save.py:174:0)

// UNIMPLEMENTED: class StoreFetchCompatTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_exp_save.py:220:0)

// UNIMPLEMENTED: class ExpFilePathTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_exp_save.py:242:0)

pub fn main() {
    unittest.main();
}
