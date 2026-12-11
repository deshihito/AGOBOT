// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_support.py:2:0)

// import datetime (mapped)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_support.py:4:0)

// UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): ActivityLogSettingsView, AUTO_REACT_SECTION, AutoReactSettingsView, BINJOU_SECTION, EmojiBinjouView, MESSAGE_LOG_SECTION, MODERATION_LOG_SECTION, RoleBulkView, RoleTargetSelect, SupportCog, SUPPORT_ACTIONS, SUPPORT_ACTIONS_BY_GENRE, THINKING_EMOJI, THINKING_SECTION, VC_LOG_SECTION, get_activity_log_settings, get_binjou_settings, get_vc_log_settings (tests/test_support.py:6:0)

pub struct FakeRole {
    pub id: i64,
    pub mention: String,
}
impl FakeRole {
    pub fn new(role_id: i64) -> Self {
        Self {
            id: role_id,
            mention: format!("<@&{}>", role_id),
        }
    }
    // UNIMPLEMENTED: function `__eq__` has unannotated parameter(s): other (tests/test_support.py:19:4)
    // UNIMPLEMENTED: function `__ge__` has unannotated parameter(s): other (tests/test_support.py:21:4)
    pub fn is_default(&self) -> bool {
        self.id == 0
    }
    pub const managed: bool = false;
}

// UNIMPLEMENTED: function `role_guild` has unannotated parameter(s): members (tests/test_support.py:28:0)

// UNIMPLEMENTED: class FakeMember: field `id` has no usable type annotation (from the __init__ parameter) (tests/test_support.py:38:0)

// UNIMPLEMENTED: class SupportRoleBulkTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support.py:55:0)

// UNIMPLEMENTED: class SupportThinkingReactionTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support.py:134:0)

// UNIMPLEMENTED: class SupportAutoReactTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support.py:256:0)

// UNIMPLEMENTED: class SupportVCLogTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support.py:283:0)

// UNIMPLEMENTED: class SupportActivityLogTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_support.py:337:0)

pub fn main() {
    unittest.main();
}
