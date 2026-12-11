//! オプトアウト設定パネル（general:optout_settings の着地先）。
//!
//! 自分の発言を「対象にしない」ための個人設定を1画面に集約する:
//! - コメントガチャで掘り返さない（core/general/optout.py）
//! - 今北産業の要約に使わない（同上）
//! - MIQで引用しない（保存先は既存の MIQ 設定 prefs の refuse が正。
//!   このパネルは同じ値を読み書きするだけで、二重管理しない）
//!
//! 操作は開いた本人のみ。保存先の失敗は followup で知らせる。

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

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/general/optout_ui.py:16:0)

// project import `core.general` resolved via crate::

// UNIMPLEMENTED: project import `core.general.miq.miq` has unresolved symbol(s): miq_get_prefs, miq_save_prefs (core/general/optout_ui.py:19:0)

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2 (core/general/optout_ui.py:20:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.general")))
}

pub const MIQ_KEY: &str = "miq";

// UNIMPLEMENTED: class _OptOutToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/general/optout_ui.py:32:0)

// UNIMPLEMENTED: class OptOutSettingsView: inheritance from discord.ui.View is not supported in v1 (core/general/optout_ui.py:51:0)

pub fn main() {
    let mut TOGGLES = (
        (
            crate::core::general::optout::FEATURE_COMMENTGACHA,
            "コメントガチャで掘り返さない",
        ),
        (
            crate::core::general::optout::FEATURE_IMAKITA,
            "今北産業の要約に使わない",
        ),
        (MIQ_KEY, "MIQで引用しない"),
    );
}
