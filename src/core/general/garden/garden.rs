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

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:13:0)

// UNIMPLEMENTED: import copy (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:15:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:17:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:19:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:20:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:21:0)

// UNIMPLEMENTED: import dataclasses (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:22:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:24:0)

// UNIMPLEMENTED: import core.store_flush (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:26:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:27:0)

const POT_COUNT: i64 = 3;

const PRUNE_FORM_POINTS: f64 = 10.0;

const WATER_FORM_POINTS: f64 = 2.0;

const FORM_PASSIVE_PER_DAY: f64 = 1.0;

const STAGE_SEED: &str = "seed";

const STAGE_SPROUT: &str = "sprout";

const STAGE_GROWING: &str = "growing";

const STAGE_MATURE: &str = "mature";

const FLUSH_EVERY_EVENTS: i64 = 20;

const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

const _RECORD_KEYS: (&str, &str, &str, &str, &str) = ("grass_harvests", "tree_fruits", "waterings", "prunings", "planted");

// UNIMPLEMENTED: function new_plant: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:121:0)

fn mature_seconds(plant: HashMap<String, Any>) -> f64 {
    (SPECIES[(plant["species"]) as usize]["mature_seconds"] as f64)
}

fn effective_growth(plant: HashMap<String, Any>, now: i64) -> f64 {
    "現時点の実効成長秒（確定分＋前回確定からの経過）。";
    let mut elapsed = std::cmp::max(0, (now as i64) - (plant["updated_at"] as i64));
    (plant["growth"] as f64) + elapsed
}

fn stage_of(plant: HashMap<String, Any>, now: i64) -> String {
    "現在の成長段階キー（seed / sprout / growing / mature）。";
    let mut growth = effective_growth(plant, now);
    let mut cap = mature_seconds(plant);
    if growth >= cap {
        return STAGE_MATURE.to_string();
    }
    let mut ratio = if cap > 0.0 { growth / cap } else { 1.0 };
    for (threshold, stage) in _STAGE_THRESHOLDS {
        if ratio >= threshold {
            return stage;
        }
    }
    STAGE_SEED.to_string()
}

fn stage_label(plant: HashMap<String, Any>, now: i64) -> String {
    let mut stage = stage_of(plant, now);
    if stage == STAGE_MATURE && plant["species"] == "bonsai" {
        return "成木".to_string();
    }
    _STAGE_LABELS[(stage) as usize]
}

fn settle_plant(plant: HashMap<String, Any>, now: i64) -> bool {
    "成長を now 時点で確定させ、成熟・結実の時刻を materialize する。\n\n    戻り値は「レコードが変化したか」。表示だけなら呼ばなくてもよいが、\n    成熟した瞬間の時刻（木の実の起点）を正しく残すため、操作時と\n    パネル表示時に通す。\n    ";
    let mut changed = false;
    now = (now as i64);
    let mut old_growth = (plant["growth"] as f64);
    let mut old_updated = (plant["updated_at"] as i64);
    let mut growth = old_growth + std::cmp::max(0, now - old_updated);
    let mut cap = mature_seconds(plant);
    if plant.get(&"matured_at").cloned() == () && growth >= cap {
        if old_growth >= cap {
            plant.insert("matured_at", old_updated);
        } else {
            plant.insert("matured_at", old_updated + (cap - old_growth as i64));
        }
        changed = true;
        if plant["species"] == "tree" && plant.get(&"fruit_ready_at").cloned() == () {
            plant.insert("fruit_ready_at", plant["matured_at"]);
        }
    }
    if growth != old_growth || old_updated != now {
        plant.insert("growth", growth);
        plant.insert("updated_at", now);
        changed = true;
    }
    changed
}

fn seconds_to_next_stage(plant: HashMap<String, Any>, now: i64) -> Option<i64> {
    "次の段階まであと何秒か。成熟済みは None。";
    let mut growth = effective_growth(plant, now);
    let mut cap = mature_seconds(plant);
    if growth >= cap {
        return None;
    }
    let mut ratio = if cap > 0.0 { growth / cap } else { 1.0 };
    for threshold in (0.12, 0.45, 1.0) {
        if ratio < threshold {
            return Some(std::cmp::max(0, (threshold * cap - growth as i64)));
        }
    }
    None
}

fn can_water(plant: HashMap<String, Any>, now: i64) -> bool {
    "水やり可能か（クールダウン明け、かつ水やりに意味がある状態）。";
    let mut last = plant.get(&"last_watered_at").cloned();
    if last != () && (now as i64) - (last as i64) < WATER_COOLDOWN_SECONDS {
        return false;
    }
    if stage_of(plant, now) == STAGE_MATURE && plant["species"] != "bonsai" {
        return false;
    }
    true
}

fn water_cooldown_left(plant: HashMap<String, Any>, now: i64) -> i64 {
    let mut last = plant.get(&"last_watered_at").cloned();
    if last == () {
        return 0;
    }
    std::cmp::max(0, WATER_COOLDOWN_SECONDS - (now as i64) - (last as i64))
}

fn apply_water(plant: HashMap<String, Any>, now: i64) -> bool {
    "水やりを適用する（成長ブースト＋盆栽は樹形値）。不可なら False。";
    if !can_water(plant, now) {
        return false;
    }
    let mut was_mature = stage_of(plant, now) == STAGE_MATURE;
    settle_plant(plant, now);
    plant.insert("growth", (plant["growth"] as f64) + WATER_BOOST_SECONDS);
    plant.insert("last_watered_at", (now as i64));
    if plant["species"] == "bonsai" && was_mature {
        plant.insert("form", (plant["form"] as f64) + WATER_FORM_POINTS);
    }
    settle_plant(plant, now);
    true
}

fn form_points(plant: HashMap<String, Any>, now: i64) -> f64 {
    "盆栽の樹形値（確定分＋成木後の経過成長ぶん）。盆栽以外は 0。";
    if plant["species"] != "bonsai" {
        return 0.0;
    }
    let mut points = (plant["form"] as f64);
    let mut growth = effective_growth(plant, now);
    let mut beyond = growth - mature_seconds(plant);
    if beyond > 0.0 {
        points += beyond / 86400.0 * FORM_PASSIVE_PER_DAY;
    }
    points
}

fn form_band(points: f64) -> (String, Option<f64>) {
    "樹形値の帯ラベルと、次の帯までの残りポイント（最上位は None）。";
    for (index, (threshold, label)) in enumerate(BONSAI_FORM_BANDS) {
        if points >= threshold {
            if index == 0 {
                return (label, None);
            }
            return (label, Some(BONSAI_FORM_BANDS[(index - 1) as usize][0] - points));
        }
    }
    (BONSAI_FORM_BANDS[(-1) as usize][1], Some(BONSAI_FORM_BANDS[(-2) as usize][0] - points))
}

fn can_prune(plant: HashMap<String, Any>, now: i64) -> bool {
    "剪定可能か（盆栽が成木後、クールダウン明け）。";
    if plant["species"] != "bonsai" {
        return false;
    }
    if stage_of(plant, now) != STAGE_MATURE {
        return false;
    }
    let mut last = plant.get(&"last_prune_at").cloned();
    last == () || (now as i64) - (last as i64) >= PRUNE_COOLDOWN_SECONDS
}

fn prune_cooldown_left(plant: HashMap<String, Any>, now: i64) -> i64 {
    let mut last = plant.get(&"last_prune_at").cloned();
    if last == () {
        return 0;
    }
    std::cmp::max(0, PRUNE_COOLDOWN_SECONDS - (now as i64) - (last as i64))
}

fn apply_prune(plant: HashMap<String, Any>, now: i64) -> bool {
    if !can_prune(plant, now) {
        return false;
    }
    settle_plant(plant, now);
    plant.insert("form", (plant["form"] as f64) + PRUNE_FORM_POINTS);
    plant.insert("last_prune_at", (now as i64));
    true
}

fn _implied_matured_at(plant: HashMap<String, Any>, now: i64) -> Option<i64> {
    "成熟時刻（確定値が無ければ成長の経過から逆算した推定値）。";
    if plant.get(&"matured_at").cloned() != () {
        return Some((plant["matured_at"] as i64));
    }
    let mut cap = mature_seconds(plant);
    if effective_growth(plant, now) < cap {
        return None;
    }
    let mut growth = (plant["growth"] as f64);
    let mut updated = (plant["updated_at"] as i64);
    if growth >= cap {
        return Some(updated);
    }
    Some(updated + (cap - growth as i64))
}

fn _fruit_ready_at(plant: HashMap<String, Any>, now: i64) -> Option<i64> {
    "実がなる時刻。確定値が無ければ成熟時刻（最初の実は成熟と同時）。";
    if plant.get(&"fruit_ready_at").cloned() != () {
        return Some((plant["fruit_ready_at"] as i64));
    }
    _implied_matured_at(plant, now)
}

fn fruit_ready(plant: HashMap<String, Any>, now: i64) -> bool {
    "木に実がなっているか。";
    if plant["species"] != "tree" {
        return false;
    }
    let mut ready_at = _fruit_ready_at(plant, now);
    ready_at != () && (now as i64) >= ready_at
}

fn fruit_in_seconds(plant: HashMap<String, Any>, now: i64) -> Option<i64> {
    "次の実まであと何秒か。未成熟・実がなっている場合は None。";
    if plant["species"] != "tree" || fruit_ready(plant, now) {
        return None;
    }
    let mut ready_at = _fruit_ready_at(plant, now);
    if ready_at == () {
        return None;
    }
    Some(std::cmp::max(0, ready_at - (now as i64)))
}

fn apply_pick_fruit(plant: HashMap<String, Any>, now: i64) -> bool {
    "実を取る。次の実は周期後。取れなければ False。";
    settle_plant(plant, now);
    if !fruit_ready(plant, now) {
        return false;
    }
    let mut cycle = (SPECIES["tree"]["fruit_cycle_seconds"] as i64);
    plant.insert("fruit_ready_at", (now as i64) + cycle);
    true
}

struct PlantStatus {
}

impl PlantStatus {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:346:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:348:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:349:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:350:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:351:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:352:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:353:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:354:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:355:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:356:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:357:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:358:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:359:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:360:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:361:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:362:4)
}

fn plant_status(plant: HashMap<String, Any>, now: i64) -> PlantStatus {
    "植物レコードから表示用ステータスを組み立てる（純粋・無副作用）。";
    let mut species = plant["species"];
    let mut points = form_points(plant, now);
    (band, to_next) = if species == "bonsai" { form_band(points) } else { ((), ()) };
    PlantStatus::new()
}

// UNIMPLEMENTED: function format_duration: parameter `seconds` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:389:0)

fn default_path() -> Path {
    let mut override = os::getenv("GARDEN_DATA_PATH") || "".strip();
    if override {
        return std::path::PathBuf::from(override);
    }
    data_paths.data_path("garden.json")
}

fn _empty_records() -> HashMap<String, i64> {
    unimplemented!()
}

fn _empty_user() -> HashMap<String, Any> {
    HashMap::from([("pots", vec![()] * POT_COUNT), ("records", _empty_records())])
}

fn _clean_plant(raw: Any) -> Option<HashMap<String, Any>> {
    "保存データの植物レコードを検証して正規化する。不正なら None（空き鉢）。";
    if !isinstance(raw, dict) {
        return None;
    }
    let mut species = raw.get("species");
    if !SPECIES.contains(&species) {
        return None;
    }
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:432:4)
    let mut plant = HashMap::from([("species", species), ("planted_at", (raw.get("planted_at") || 0 as i64)), ("growth", (raw.get("growth") || 0.0 as f64)), ("updated_at", (raw.get("updated_at") || raw.get("planted_at") || 0 as i64)), ("last_watered_at", raw.get("last_watered_at")), ("matured_at", raw.get("matured_at")), ("fruit_ready_at", raw.get("fruit_ready_at")), ("trait", ()), ("form", (raw.get("form") || 0.0 as f64)), ("last_prune_at", raw.get("last_prune_at"))]);
    if species == "bonsai" {
        plant["trait"] = if BONSAI_TRAITS.contains(&raw.get("trait")) { raw.get("trait") } else { BONSAI_TRAITS[0] };
    }
    for key in ("last_watered_at", "matured_at", "fruit_ready_at", "last_prune_at") {
        if plant[key.as_str().unwrap()].is_null() != true {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:451:12)
            plant[key] = (plant[key.as_str().unwrap()] as i64);
        }
    }
    Some(plant)
}

fn _clean_user(raw: Any) -> HashMap<String, Any> {
    let mut user = _empty_user();
    if !isinstance(raw, dict) {
        return user;
    }
    let mut pots = raw.get("pots");
    if isinstance(pots, list) {
        let mut cleaned = pots[unimplemented!()].iter().map(|p| _clean_plant(*p)).collect();
        cleaned += vec![()] * POT_COUNT - (cleaned.len() as i64);
        user.insert("pots", cleaned);
    }
    let mut records = raw.get("records");
    if isinstance(records, dict) {
        for key in _RECORD_KEYS {
            // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:470:12)
            user["records"][(key) as usize] = std::cmp::max(0, (records.get(key) || 0 as i64));
        }
    }
    user
}

fn _clean_state(raw: Any) -> HashMap<String, Any> {
    let mut state: HashMap<String, Any> = HashMap::from([("version", 1), ("users", HashMap::new())]);
    if isinstance(raw, dict) && isinstance(raw.get("users"), dict) {
        for (user_id, entry) in raw["users"].items() {
            state["users"][((user_id.to_string())) as usize] = _clean_user(entry);
        }
    }
    state
}

// UNIMPLEMENTED: class GardenStore: inheritance from DirtyFlushMixin is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:485:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut WATER_BOOST_SECONDS = 2 * 3600;
    let mut WATER_COOLDOWN_SECONDS = 4 * 3600;
    let mut PRUNE_COOLDOWN_SECONDS = 24 * 3600;
    let mut SPECIES: HashMap<String, HashMap<String, Any>> = HashMap::from([("grass", HashMap::from([("name", "草"), ("mature_seconds", 12 * 3600)])), ("tree", HashMap::from([("name", "木"), ("mature_seconds", 4 * 24 * 3600), ("fruit_cycle_seconds", 24 * 3600)])), ("bonsai", HashMap::from([("name", "盆栽"), ("mature_seconds", 7 * 24 * 3600)]))]);
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:78:0)
    let mut _STAGE_LABELS = HashMap::from([(STAGE_SEED, "種"), (STAGE_SPROUT, "芽"), (STAGE_GROWING, "成長中"), (STAGE_MATURE, "成熟")]);
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:91:0)
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/garden/garden.py:94:0)
    let mut _DEFAULT_PATH = default_path();
}
