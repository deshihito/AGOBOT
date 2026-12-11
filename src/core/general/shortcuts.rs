//! ショートカット管理の UI と実行。元 cogs/general.py から分割。

use std::collections::HashMap;

use serde_json::Value;

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/shortcuts.py:5:0)

// UNIMPLEMENTED: project import `miq.miq` has unresolved symbol(s): is_miq_trigger (core/general/shortcuts.py:6:0)

// UNIMPLEMENTED: function `shortcut_vc_params` has unannotated parameter(s): params (core/general/shortcuts.py:8:0)

// UNIMPLEMENTED: class ShortcutNameModal: inheritance from discord.ui.Modal is not supported in v1 (core/general/shortcuts.py:28:0)

// UNIMPLEMENTED: class ShortcutParamSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/shortcuts.py:63:0)

// UNIMPLEMENTED: class ShortcutParamModal: inheritance from discord.ui.Modal is not supported in v1 (core/general/shortcuts.py:95:0)

// UNIMPLEMENTED: class ShortcutParamInputButton: inheritance from discord.ui.Button is not supported in v1 (core/general/shortcuts.py:144:0)

// UNIMPLEMENTED: class ShortcutParamsCommitButton: inheritance from discord.ui.Button is not supported in v1 (core/general/shortcuts.py:153:0)

// UNIMPLEMENTED: class ShortcutParamsSkipButton: inheritance from discord.ui.Button is not supported in v1 (core/general/shortcuts.py:164:0)

// UNIMPLEMENTED: class ShortcutParamsView: inheritance from discord.ui.View is not supported in v1 (core/general/shortcuts.py:176:0)

// UNIMPLEMENTED: class ShortcutRootSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/shortcuts.py:228:0)

// UNIMPLEMENTED: class ShortcutRootPanel: inheritance from discord.ui.View is not supported in v1 (core/general/shortcuts.py:248:0)

// UNIMPLEMENTED: class ShortcutCommitButton: inheritance from discord.ui.Button is not supported in v1 (core/general/shortcuts.py:282:0)

// UNIMPLEMENTED: function `begin_shortcut_registration` has unannotated parameter(s): interaction, panel (core/general/shortcuts.py:295:0)

// UNIMPLEMENTED: class RegisterShortcutButton: inheritance from discord.ui.Button is not supported in v1 (core/general/shortcuts.py:316:0)

// UNIMPLEMENTED: class ShortcutManageSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/shortcuts.py:334:0)

// UNIMPLEMENTED: class ShortcutManagerView: inheritance from discord.ui.View is not supported in v1 (core/general/shortcuts.py:365:0)

pub struct _MessageResponse {}
impl _MessageResponse {
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): source (core/general/shortcuts.py:404:4)
    // UNIMPLEMENTED: return type of `is_done` cannot be determined uniquely from its return statements (core/general/shortcuts.py:407:4)
    pub async fn defer(&self, kwargs: HashMap<String, Value>) {
        self.done = true;
    }
    // UNIMPLEMENTED: function `send_message` has unannotated parameter(s): content (core/general/shortcuts.py:413:4)
    // UNIMPLEMENTED: function `send_modal` has unannotated parameter(s): modal (core/general/shortcuts.py:419:4)
}

// UNIMPLEMENTED: class _MessageFollowup: field `source` has no usable type annotation (from the __init__ parameter) (core/general/shortcuts.py:424:0)

// UNIMPLEMENTED: class ShortcutMessageInteraction: field `client` has no usable type annotation (from the __init__ parameter) (core/general/shortcuts.py:434:0)

pub struct ShortcutsMixin {}
impl ShortcutsMixin {
    // UNIMPLEMENTED: function `execute_shortcut` has unannotated parameter(s): message, item, invoker (core/general/shortcuts.py:451:4)
}

// UNIMPLEMENTED: project import `panel` has unresolved symbol(s): GeneralPanel (core/general/shortcuts.py:499:0)

// UNIMPLEMENTED: project import `core.general.entry` has unresolved symbol(s): SHORTCUT_ROOTS (core/general/shortcuts.py:500:0)

fn main() {}
