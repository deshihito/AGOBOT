//! 実測 HRTF（頭部伝達関数）の読み込み。
//!
//! 立体音響（spatial.py）が使う HRIR テーブルを、リポジトリ同梱の
//! KEMAR 実測データ（assets/hrtf/kemar_hrir_48k.npz）から構築する。
//! 読み込みに失敗した場合は None を返し、呼び出し側が簡易モデルへ
//! フォールバックする（このモジュールは numpy 以外に依存しない）。

use std::collections::HashMap;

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
}

// from __future__ import annotations (compile-time only)

// import logging (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: project import `core.paths` has unresolved symbol(s): shared_asset_path (core/vc/music/hrtf.py:12:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/hrtf.py:14:0)

pub fn load_hrtf_tables() -> bool {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/vc/music/hrtf.py:31:4)
    if _cache.is_some() {
        return _cache || ();
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_cache) escape into enclosing scope (core/vc/music/hrtf.py:34:4)
    _cache || ()
}

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_music"));
    let mut _HRTF_PATH = shared_asset_path("hrtf", "kemar_hrir_48k.npz");
    let mut _ELEVATION_TO_Y = HashMap::from([(-30, -4.0), (0, 0.0), (30, 4.0)]);
    let mut _cache = ();
}
