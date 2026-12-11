//! アクションレジストリ（core/action_registry）の整合性テスト。
//!
//! - 全アクション id が一意で、既存の正リスト（GENERAL_ACTIONS / SUPPORT_ACTIONS /
//!   GAME_ORDER）と一致すること
//! - SHORTCUT_ROOTS がレジストリから生成され、従来 SHORTCUT_ROOTS に欠落していた
//!   /support の15件がショートカット候補に含まれること
//! - AI tools 候補で BLOCKED 相当が除外され、従来許可分が残ること
//! - ParamSpec / ActionSpec の整合性検証が効くこと
//! を確かめる。

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_action_registry.py:13:0)

// import pathlib (mapped)

// project import `core.general` resolved via crate::

pub use crate::core::general::action_registry::ActionRegistry;
pub use crate::core::general::action_registry::ActionSpec;
pub use crate::core::general::action_registry::ParamSpec;

// UNIMPLEMENTED: class RegistryConsistencyTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_action_registry.py:35:0)

// UNIMPLEMENTED: class ShortcutRootsGenerationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_action_registry.py:96:0)

// UNIMPLEMENTED: function `_action_candidates` has unannotated parameter(s): registry (tests/test_action_registry.py:159:0)

// UNIMPLEMENTED: class AICandidatesTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_action_registry.py:183:0)

// UNIMPLEMENTED: class ConfirmTierTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_action_registry.py:223:0)

// UNIMPLEMENTED: class SpecValidationTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_action_registry.py:293:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        sys.path.insert(0, format!("{}", ROOT));
    }
    let mut MISSING_SUPPORT_VALUES = todo!("UNIMPLEMENTED: expression Set is not supported in v1");
    unittest.main();
}
