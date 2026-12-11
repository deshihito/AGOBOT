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
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    let mut MISSING_SUPPORT_VALUES = std::collections::HashSet::from([
        "sticky".to_string(),
        "giveaway".to_string(),
        "auth_panel".to_string(),
        "role_panel".to_string(),
        "language".to_string(),
        "auto_react".to_string(),
        "sns_youtube".to_string(),
        "quest_notify".to_string(),
        "levelup_notify".to_string(),
        "voice_trigger".to_string(),
        "sokunuke_settings".to_string(),
    ]);
    unittest.main();
}
