//! 実測 HRTF（頭部伝達関数）の読み込み。
//!
//! 立体音響（spatial.py）が使う HRIR テーブルを、リポジトリ同梱の
//! KEMAR 実測データ（assets/hrtf/kemar_hrir_48k.npz）から構築する。
//! 読み込みに失敗した場合は None を返し、呼び出し側が簡易モデルへ
//! フォールバックする（このモジュールは numpy 以外に依存しない）。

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

// import pathlib (mapped)

pub use crate::core::paths::shared_asset_path;

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/hrtf.py:14:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_music")))
}

pub fn __data__ELEVATION_TO_Y() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ -30: -4.0, 0: 0.0, 30: 4.0 }))
}

pub fn __global__cache() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn load_hrtf_tables() {
    if __global__cache().lock().unwrap().clone().is_some() {
        return {
            let __v = (__global__cache().lock().unwrap().clone()).clone();
            if __v {
                __v
            } else {
                ()
            }
        };
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_cache) escape into enclosing scope (core/vc/music/hrtf.py:34:4)
    {
        let __v = (__global__cache().lock().unwrap().clone()).clone();
        if __v {
            __v
        } else {
            ()
        }
    }
}

pub fn main() {
    let mut _HRTF_PATH =
        shared_asset_path(vec!["hrtf".to_string(), "kemar_hrir_48k.npz".to_string()]);
}
