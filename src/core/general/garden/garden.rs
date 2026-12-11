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

pub const POT_COUNT: i64 = 3;

pub const PRUNE_FORM_POINTS: f64 = 10.0;

pub const WATER_FORM_POINTS: f64 = 2.0;

pub const FORM_PASSIVE_PER_DAY: f64 = 1.0;

pub const STAGE_SEED: &str = "seed";

pub const STAGE_SPROUT: &str = "sprout";

pub const STAGE_GROWING: &str = "growing";

pub const STAGE_MATURE: &str = "mature";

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
    for (index, (threshold, label)) in BONSAI_FORM_BANDS
        .into_iter()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        if points >= threshold {
            if index == 0 {
                return (label, ());
            }
            return (
                label,
                BONSAI_FORM_BANDS[index - 1 as usize][0 as usize] - points,
            );
        }
    }
    (
        BONSAI_FORM_BANDS[-1 as usize][1 as usize],
        BONSAI_FORM_BANDS[-2 as usize][0 as usize] - points,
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

pub struct PlantStatus {}
impl PlantStatus {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:348:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:349:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:350:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:351:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:352:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:353:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:354:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:355:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:356:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:357:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:358:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:359:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:360:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:361:4)
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (core/general/garden/garden.py:362:4)
}

// UNIMPLEMENTED: function `plant_status` has unannotated parameter(s): plant (core/general/garden/garden.py:365:0)

// UNIMPLEMENTED: function `format_duration` has unannotated parameter(s): seconds (core/general/garden/garden.py:389:0)

pub fn default_path() -> Path {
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
    let mut logger = __XlateLogger::new("core.general.garden.garden");
    let mut WATER_BOOST_SECONDS = 2 * 3600;
    let mut WATER_COOLDOWN_SECONDS = 4 * 3600;
    let mut PRUNE_COOLDOWN_SECONDS = 24 * 3600;
    // UNIMPLEMENTED: annotated assignment `SPECIES` has an unsupported type annotation (core/general/garden/garden.py:57:0)
    // UNIMPLEMENTED: annotated assignment `_STAGE_THRESHOLDS` has an unsupported type annotation (core/general/garden/garden.py:78:0)
    let mut _STAGE_LABELS = HashMap::from([
        (STAGE_SEED.to_string(), "種"),
        (STAGE_SPROUT.to_string(), "芽"),
        (STAGE_GROWING.to_string(), "成長中"),
        (STAGE_MATURE.to_string(), "成熟"),
    ]);
    // UNIMPLEMENTED: annotated assignment `BONSAI_TRAITS` has an unsupported type annotation (core/general/garden/garden.py:91:0)
    // UNIMPLEMENTED: annotated assignment `BONSAI_FORM_BANDS` has an unsupported type annotation (core/general/garden/garden.py:94:0)
    let mut _DEFAULT_PATH = default_path();
}
