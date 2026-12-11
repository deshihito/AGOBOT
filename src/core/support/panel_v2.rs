//! Components V2で既存のセレクト系パネルを表示する補助。

#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        if lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// UNIMPLEMENTED: import `inspect` has no Rust mapping (core/support/panel_v2.py:5:0)

// import logging (mapped)

// UNIMPLEMENTED: import `traceback` has no Rust mapping (core/support/panel_v2.py:7:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/panel_v2.py:9:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.panel_v2"))
}

pub const __all__: &[&str] = &[
    "embed_text",
    "embed_media_gallery",
    "build_rows",
    "PanelLayoutView",
    "EmbedLayoutView",
    "as_embed_v2",
    "edit_panel_v2",
    "edit_message_v2",
    "as_panel_v2",
];

pub const TEXT_DISPLAY_LIMIT: i64 = 4000;

pub const TRUNCATION_MARKER: &str = "-# ⚠️ 表示が長いため、一部が省略されました";

// UNIMPLEMENTED: function `embed_text` has unannotated parameter(s): embed (core/support/panel_v2.py:29:0)

// UNIMPLEMENTED: function `embed_media_gallery` has unannotated parameter(s): embed (core/support/panel_v2.py:61:0)

// UNIMPLEMENTED: function `build_rows` has unannotated parameter(s): items (core/support/panel_v2.py:84:0)

pub struct _Completed {}
impl _Completed {
    pub fn __await__(&self) {
        return;
        // UNIMPLEMENTED: expression Yield is not supported in v1 (core/support/panel_v2.py:128:8)
    }
}

// UNIMPLEMENTED: class PanelLayoutView: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/panel_v2.py:131:0)

// UNIMPLEMENTED: class EmbedLayoutView: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/panel_v2.py:310:0)

// UNIMPLEMENTED: function `as_embed_v2` has unannotated parameter(s): embed (core/support/panel_v2.py:331:0)

// UNIMPLEMENTED: function `edit_panel_v2` has unannotated parameter(s): interaction, view, files (core/support/panel_v2.py:335:0)

// UNIMPLEMENTED: function `edit_message_v2` has unannotated parameter(s): message, view, files (core/support/panel_v2.py:363:0)

// UNIMPLEMENTED: function `as_panel_v2` has unannotated parameter(s): panel (core/support/panel_v2.py:370:0)

// UNIMPLEMENTED: function `track_panel_message` has unannotated parameter(s): panel, message (core/support/panel_v2.py:374:0)

// UNIMPLEMENTED: function `track_panel_from_interaction` has unannotated parameter(s): panel, interaction (core/support/panel_v2.py:384:0)

// UNIMPLEMENTED: function `wrap_panel_view` has unannotated parameter(s): view (core/support/panel_v2.py:403:0)

// UNIMPLEMENTED: function `edit_panel_view` has unannotated parameter(s): interaction, view, button (core/support/panel_v2.py:409:0)

// UNIMPLEMENTED: function `edit_panel_with_files` has unannotated parameter(s): interaction, view, button (core/support/panel_v2.py:423:0)

fn main() {}
