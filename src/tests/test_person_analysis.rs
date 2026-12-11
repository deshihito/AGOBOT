//! 人物分析（交流グラフ）の収集・計算・描画・登録のテスト。
//!
//! 収集は本文を見ず、返信先とメンション先の関係だけを数えること、
//! OFF ギルド・Bot・DM・webhook を記録しないことを固定する。
//! 計算は既知の小グラフ（スター／パス／2成分）で順序を固定する。

// import sys (mapped)

// import tempfile (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_person_analysis.py:10:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_person_analysis.py:11:0)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_person_analysis.py:14:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_person_analysis.py:20:0)

// project import `core.support.person_analysis` resolved via crate::

// project import `core.support.person_analysis` resolved via crate::

// UNIMPLEMENTED: project import `core.support.person_analysis.cog` has unresolved symbol(s): PersonAnalysisCog, PersonAnalysisView, message_targets (tests/test_person_analysis.py:24:0)

// UNIMPLEMENTED: function `make_user` has unannotated parameter(s): user_id, bot (tests/test_person_analysis.py:33:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_person_analysis.py:37:0)

// UNIMPLEMENTED: class MessageTargetsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:56:0)

// UNIMPLEMENTED: class StoreRecordTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:84:0)

// UNIMPLEMENTED: class _FakeSettingsStore: field `_enabled` has no usable type annotation (from the __init__ parameter) (tests/test_person_analysis.py:122:0)

// UNIMPLEMENTED: class ListenerTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_person_analysis.py:133:0)

// UNIMPLEMENTED: class MetricsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:167:0)

// UNIMPLEMENTED: class RenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:223:0)

// UNIMPLEMENTED: class RegistrationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_person_analysis.py:250:0)

// UNIMPLEMENTED: class DispatchTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_person_analysis.py:278:0)

// UNIMPLEMENTED: class ViewTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_person_analysis.py:314:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    let mut UTC_10AM = datetime(2026, 11, 9, 10, 0);
    unittest.main();
}
