//! 植物栽培の中核（種類定義・成長計算・保存）。
//!
//! パン経済のような売買は一切なく、植えるのも収穫も無料の「純粋な育成枠」。
//! 成長は実時間の経過で進むが、バックグラウンドタスクは持たず、参照・操作の
//! たびに「前回確定した時刻からの経過」で遅延計算する（Pi の負荷配慮）。
//! 放置しても植物は枯れない（成長が止まるだけ）。
//!
//! 成長計算はすべて時刻（UNIX秒）を引数に取る純粋関数で、単体テストから
//! 時刻を注入できる。保存は data/garden.json（環境変数 GARDEN_DATA_PATH で
//! 変更可）に、メモリ主体＋バッチフラッシュ＋原子差し替え（items と同じ流儀）。

use std::collections::HashMap;

use std::path::PathBuf;

#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
}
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

// UNIMPLEMENTED: import `copy` has no Rust mapping (core/general/garden/garden.py:15:0)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import threading (mapped)

// import time (mapped)

// import dataclasses (mapped)

// import pathlib (mapped)

// typing import (Any, Callable) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.garden.garden"))
}

pub const POT_COUNT: i64 = 3;

pub fn __data_WATER_BOOST_SECONDS() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 2 * 3600)
}

pub fn __data_WATER_COOLDOWN_SECONDS() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 4 * 3600)
}

pub fn __data_PRUNE_COOLDOWN_SECONDS() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 24 * 3600)
}

pub const PRUNE_FORM_POINTS: f64 = 10.0;

pub const WATER_FORM_POINTS: f64 = 2.0;

pub const FORM_PASSIVE_PER_DAY: f64 = 1.0;

pub fn __data_SPECIES() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ "grass": serde_json::json!({ "name": "草", "mature_seconds": 12 * 3600 }), "tree": serde_json::json!({ "name": "木", "mature_seconds": 4 * 24 * 3600, "fruit_cycle_seconds": 24 * 3600 }), "bonsai": serde_json::json!({ "name": "盆栽", "mature_seconds": 7 * 24 * 3600 }) }))
}

pub const STAGE_SEED: &str = "seed";

pub const STAGE_SPROUT: &str = "sprout";

pub const STAGE_GROWING: &str = "growing";

pub const STAGE_MATURE: &str = "mature";

pub fn __data__STAGE_LABELS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::json!({ STAGE_SEED: "種", STAGE_SPROUT: "芽", STAGE_GROWING: "成長中", STAGE_MATURE: "成熟" }))
}

pub fn __data_BONSAI_TRAITS() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| ("直幹", "斜幹", "曲幹", "懸崖"))
}

pub fn __data_BONSAI_FORM_BANDS() -> &'static Vec<(f64, String)> {
    static DATA: std::sync::OnceLock<Vec<(f64, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            (100.0, "国宝級"),
            (60.0, "逸品"),
            (30.0, "名品"),
            (10.0, "佳作"),
            (0.0, "若木"),
        )
    })
}

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub const _RECORD_KEYS: (&str, &str, &str, &str, &str) = (
    "grass_harvests",
    "tree_fruits",
    "waterings",
    "prunings",
    "planted",
);

// UNIMPLEMENTED: function `new_plant` has unannotated parameter(s): rng (core/general/garden/garden.py:121:0)

// UNIMPLEMENTED: function `mature_seconds` has unannotated parameter(s): plant (core/general/garden/garden.py:140:0)

// UNIMPLEMENTED: function `effective_growth` has unannotated parameter(s): plant (core/general/garden/garden.py:144:0)

// UNIMPLEMENTED: function `stage_of` has unannotated parameter(s): plant (core/general/garden/garden.py:150:0)

// UNIMPLEMENTED: function `stage_label` has unannotated parameter(s): plant (core/general/garden/garden.py:163:0)

// UNIMPLEMENTED: function `settle_plant` has unannotated parameter(s): plant (core/general/garden/garden.py:170:0)

// UNIMPLEMENTED: function `seconds_to_next_stage` has unannotated parameter(s): plant (core/general/garden/garden.py:201:0)

// UNIMPLEMENTED: function `can_water` has unannotated parameter(s): plant (core/general/garden/garden.py:214:0)

// UNIMPLEMENTED: function `water_cooldown_left` has unannotated parameter(s): plant (core/general/garden/garden.py:226:0)

// UNIMPLEMENTED: function `apply_water` has unannotated parameter(s): plant (core/general/garden/garden.py:233:0)

// UNIMPLEMENTED: function `form_points` has unannotated parameter(s): plant (core/general/garden/garden.py:247:0)

pub fn form_band(points: f64) -> (String, Option<f64>) {
    for (index, (threshold, label)) in __data_BONSAI_FORM_BANDS()
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        if points >= threshold {
            if index == 0 {
                return (label, None);
            }
            return (
                label,
                (__xlate_index(&__data_BONSAI_FORM_BANDS(), index - 1 as i64)).0 - points,
            );
        }
    }
    (
        (__xlate_index(&__data_BONSAI_FORM_BANDS(), -1 as i64)).1,
        (__xlate_index(&__data_BONSAI_FORM_BANDS(), -2 as i64)).0 - points,
    )
}

// UNIMPLEMENTED: function `can_prune` has unannotated parameter(s): plant (core/general/garden/garden.py:269:0)

// UNIMPLEMENTED: function `prune_cooldown_left` has unannotated parameter(s): plant (core/general/garden/garden.py:279:0)

// UNIMPLEMENTED: function `apply_prune` has unannotated parameter(s): plant (core/general/garden/garden.py:286:0)

// UNIMPLEMENTED: function `_implied_matured_at` has unannotated parameter(s): plant (core/general/garden/garden.py:295:0)

// UNIMPLEMENTED: function `_fruit_ready_at` has unannotated parameter(s): plant (core/general/garden/garden.py:309:0)

// UNIMPLEMENTED: function `fruit_ready` has unannotated parameter(s): plant (core/general/garden/garden.py:316:0)

// UNIMPLEMENTED: function `fruit_in_seconds` has unannotated parameter(s): plant (core/general/garden/garden.py:324:0)

// UNIMPLEMENTED: function `apply_pick_fruit` has unannotated parameter(s): plant (core/general/garden/garden.py:334:0)

#[derive(Clone, Debug, PartialEq)]
pub struct PlantStatus {
    pub species: String,
    pub species_name: String,
    pub stage: String,
    pub stage_label: String,
    pub seconds_to_next_stage: Option<i64>,
    pub can_water: bool,
    pub water_cooldown_left: i64,
    pub fruit_ready: bool,
    pub fruit_in_seconds: Option<i64>,
    pub form_points: f64,
    pub form_band: Option<String>,
    pub points_to_next_band: Option<f64>,
    pub can_prune: bool,
    pub prune_cooldown_left: i64,
    pub r#trait: Option<String>,
}
impl std::fmt::Display for PlantStatus {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "PlantStatus(")?;
        write!(
            __f,
            "species='{}'",
            self.species.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "species_name='{}'",
            self.species_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "stage='{}'",
            self.stage.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "stage_label='{}'",
            self.stage_label.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "seconds_to_next_stage={:?}",
            self.seconds_to_next_stage
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "can_water={}",
            if self.can_water { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "water_cooldown_left={}", self.water_cooldown_left)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "fruit_ready={}",
            if self.fruit_ready { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "fruit_in_seconds={:?}", self.fruit_in_seconds)?;
        write!(__f, ", ")?;
        write!(__f, "form_points={}", __xlate_fmt_f64(self.form_points))?;
        write!(__f, ", ")?;
        write!(__f, "form_band={:?}", self.form_band)?;
        write!(__f, ", ")?;
        write!(__f, "points_to_next_band={:?}", self.points_to_next_band)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "can_prune={}",
            if self.can_prune { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "prune_cooldown_left={}", self.prune_cooldown_left)?;
        write!(__f, ", ")?;
        write!(__f, "trait={:?}", self.r#trait)?;
        write!(__f, ")")
    }
}
impl PlantStatus {
    pub fn new(
        species: String,
        species_name: String,
        stage: String,
        stage_label: String,
        seconds_to_next_stage: Option<i64>,
        can_water: bool,
        water_cooldown_left: i64,
        fruit_ready: bool,
        fruit_in_seconds: Option<i64>,
        form_points: f64,
        form_band: Option<String>,
        points_to_next_band: Option<f64>,
        can_prune: bool,
        prune_cooldown_left: i64,
        r#trait: Option<String>,
    ) -> Self {
        Self {
            species,
            species_name,
            stage,
            stage_label,
            seconds_to_next_stage,
            can_water,
            water_cooldown_left,
            fruit_ready,
            fruit_in_seconds,
            form_points,
            form_band,
            points_to_next_band,
            can_prune,
            prune_cooldown_left,
            r#trait,
        }
    }
}

// UNIMPLEMENTED: function `plant_status` has unannotated parameter(s): plant (core/general/garden/garden.py:365:0)

// UNIMPLEMENTED: function `format_duration` has unannotated parameter(s): seconds (core/general/garden/garden.py:389:0)

pub fn default_path() -> PathBuf {
    let mut r#override = {
        let __v = (std::env::var(&"GARDEN_DATA_PATH").ok()).clone();
        if __v.is_some() {
            __v
        } else {
            ""
        }
    }
    .strip();
    if r#override {
        return std::path::PathBuf::from(r#override);
    }
    crate::core::support::data_paths::data_path("garden.json".to_string())
}

pub fn _empty_records() -> HashMap<String, i64> {
    _RECORD_KEYS
        .into_iter()
        .map(|key| (key, 0))
        .collect::<std::collections::HashMap<_, _>>()
}

// UNIMPLEMENTED: function _empty_user: return type annotation has no Rust equivalent in v1 (core/general/garden/garden.py:421:0)

// UNIMPLEMENTED: function `_clean_plant` has unannotated parameter(s): raw (core/general/garden/garden.py:425:0)

// UNIMPLEMENTED: function `_clean_user` has unannotated parameter(s): raw (core/general/garden/garden.py:458:0)

// UNIMPLEMENTED: function `_clean_state` has unannotated parameter(s): raw (core/general/garden/garden.py:477:0)

// UNIMPLEMENTED: class GardenStore: inheritance from DirtyFlushMixin is not supported in v1 (core/general/garden/garden.py:485:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _STAGE_THRESHOLDS: Vec<(f64, String)> = (
            (0.45, STAGE_GROWING),
            (0.12, STAGE_SPROUT),
            (0.0, STAGE_SEED),
        );
        let mut _DEFAULT_PATH = default_path();
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
