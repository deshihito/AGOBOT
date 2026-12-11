//! スラッシュコマンドとプレフィックスコマンドの返信の違いを吸収する部品。
//!
//! - ``Responder``: commands.Context と discord.Interaction のどちらからでも同じ書き方で返信できる薄い包み。
//!   /music・/voice の実装関数（``_xxx_impl``）はこれを受け取る。
//!
//! 旧コマンド（/play・!rec など）から新しいコマンドへ案内する ``legacy`` デコレーターは、
//! 旧コマンドを削除したときに一緒に消した。モジュール名は import している場所が多いのでそのまま残している。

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

// import logging (mapped)

// typing import (Any, Optional) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.support.legacy"))
}

// UNIMPLEMENTED: function `is_interaction` has unannotated parameter(s): source (core/support/legacy.py:18:0)

pub const TRANSIENT_LOG_DELETE_AFTER_SECONDS: i64 = 15;

// UNIMPLEMENTED: function `_delete_message_later` has unannotated parameter(s): message (core/support/legacy.py:27:0)

// UNIMPLEMENTED: function `schedule_message_delete` has unannotated parameter(s): message (core/support/legacy.py:36:0)

// UNIMPLEMENTED: class Responder: field `source` has no usable type annotation (from the __init__ parameter) (core/support/legacy.py:45:0)

fn main() {}
