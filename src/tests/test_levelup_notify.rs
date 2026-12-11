//! レベルアップ通知の送信先設定 (guild_settings "levelup_notify") のテスト。
//!
//! 仕様 (3状態):
//! - 未設定: オン扱いで、EXPが入った場所 (発言したチャンネル/いたVC) へ通知する。
//! - カスタムチャンネル設定時: そのチャンネルにのみ通知する。
//! - オフ (enabled=False): 一切通知しない。
//! - 指定チャンネルが削除済み/投稿不可なら、現行の送信先へフォールバックし、
//!   警告ログを残す (無言で行き先が変わらないようにする)。
//!
//! 送信経路は core/general/exp/levelup.py の _notify_levelup に集約されており、
//! チャットEXP / VC退室 / VC tick の3経路すべてがこれを通る。設定パネルは
//! core/support/levelup.py の LevelUpNotifyPanel (/support レベルアップ通知)。

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_levelup_notify.py:15:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_levelup_notify.py:16:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_levelup_notify.py:17:0)

// project import `cogs.support` resolved via crate::

// project import `core.general.exp.levelup` resolved via crate::

// project import `core.support.levelup` resolved via crate::

pub use crate::core::general::exp::levelup::LevelUpMixin;
pub use crate::core::general::exp::levelup::LEVELUP_SECTION;
// UNIMPLEMENTED: project import `core.general.exp.levelup` has unresolved symbol(s): get_levelup_settings (tests/test_levelup_notify.py:22:0)

// UNIMPLEMENTED: project import `core.support.levelup` has unresolved symbol(s): LevelUpChannelSelect, LevelUpNotifyPanel, LevelUpResetChannelButton, LevelUpToggleButton (tests/test_levelup_notify.py:23:0)

pub const GUILD_ID: i64 = 100;

// UNIMPLEMENTED: class FakeStore: field `sections` has no usable type annotation (from the __init__ parameter) (tests/test_levelup_notify.py:33:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_levelup_notify.py:53:0)

// UNIMPLEMENTED: function `fake_guild` has unannotated parameter(s): channels (tests/test_levelup_notify.py:68:0)

// UNIMPLEMENTED: return type of `fake_user` cannot be determined uniquely from its return statements (tests/test_levelup_notify.py:77:0)

// UNIMPLEMENTED: function `store_with` has unannotated parameter(s): raw (tests/test_levelup_notify.py:81:0)

// UNIMPLEMENTED: class GetLevelupSettingsTests: inheritance from unittest.TestCase is not supported in v1 (tests/test_levelup_notify.py:85:0)

// UNIMPLEMENTED: class NotifyLevelupRoutingTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_levelup_notify.py:107:0)

// UNIMPLEMENTED: return type of `fake_panel_interaction` cannot be determined uniquely from its return statements (tests/test_levelup_notify.py:183:0)

// UNIMPLEMENTED: class LevelUpPanelTests: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_levelup_notify.py:199:0)

pub fn main() {
    unittest.main();
}
