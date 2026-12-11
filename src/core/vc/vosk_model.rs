//! 文字起こし・カラオケで使う Vosk の音声認識モデルの確認。
//!
//! モデル（`model` フォルダ）が無いときは、VC に入る前にわかりやすく断るために使う。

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

pub use crate::core::support::emojis::FAILED;

// import asyncio (mapped)

// import logging (mapped)

// import os (mapped)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.vc.vosk_model"))
}

// UNIMPLEMENTED: function `ensure_model` has unannotated parameter(s): holder, model_cls (core/vc/vosk_model.py:21:0)

pub fn main() {
    let mut MODEL_MISSING_MESSAGE = FAILED + " 音声認識モデルが入っていません。Bot のフォルダに Vosk の日本語モデル（`model` フォルダ）を置いてから、もう一度試してください。";
    let mut VOSK_MISSING_MESSAGE = FAILED + " 音声認識ライブラリ（vosk）が入っていません。";
    let mut MODEL_LOAD_FAILED_MESSAGE = FAILED
        + " 音声認識モデルを読み込めませんでした。`model` フォルダの中身を確認してください。";
}
