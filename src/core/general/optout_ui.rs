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
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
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
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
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

pub fn __data_TOGGLES() -> &'static ((String, String), (String, String), (String, String)) {
    static DATA: std::sync::OnceLock<((String, String), (String, String), (String, String))> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            (
                crate::core::general::optout::FEATURE_COMMENTGACHA,
                "コメントガチャで掘り返さない".to_string(),
            ),
            (
                crate::core::general::optout::FEATURE_IMAKITA,
                "今北産業の要約に使わない".to_string(),
            ),
            (MIQ_KEY.to_string(), "MIQで引用しない".to_string()),
        )
    })
}

// UNIMPLEMENTED: class _OptOutToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/general/optout_ui.py:32:0)

// UNIMPLEMENTED: class OptOutSettingsView: inheritance from discord.ui.View is not supported in v1 (core/general/optout_ui.py:51:0)

fn main() {}
