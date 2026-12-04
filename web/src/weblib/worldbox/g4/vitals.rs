//! 原本 web/lib/worldbox/vitals.ts の純粋ロジック移植。
//!
//! プロフィールは JSON 値で扱う（保存形式は原本 profile.ts と同一）。
//! HP・空腹は小数第3位まで保持する（精算ごとの整数化を避ける原本仕様）。

use serde_json::{json, Map, Value};

use super::super::g2::inv::max_hp_for;
use super::super::g2::items::item_by_id as item_def_by_id;
use super::super::g3::profile::remove_item;

pub const HUNGER_DRAIN_IDLE_PER_SEC: f64 = 100.0 / 14400.0;
pub const HUNGER_MOVE_MULT: f64 = 1.6;
pub const HUNGER_DASH_MULT: f64 = 2.5;
pub const ACTIVITY_SPEED_CAP: f64 = 7.0;
pub const ACTIVITY_IDLE_MAX_SPEED: f64 = 0.3;
pub const ACTIVITY_DASH_MIN_SPEED: f64 = 5.6;
pub const STARVE_HP_PER_SEC: f64 = 0.5;
pub const POISON_DAMAGE: f64 = 2.0;
pub const POISON_TICK_MS: f64 = 3000.0;
pub const POISON_DURATION_MS: i64 = 30_000;
pub const POISON_CHANCE: f64 = 0.35;
pub const MOB_DAMAGE_COOLDOWN_MS: i64 = 1000;
pub const VITAL_SETTLE_CAP_MS: i64 = 30 * 60 * 1000;
pub const DEATH_DROP_RATE: f64 = 0.5;
pub const RESPAWN_HP: f64 = 100.0;
pub const RESPAWN_HUNGER: f64 = 50.0;
pub const PVP_ATTACK_MAX_DISTANCE: f64 = 2.5;
pub const GUARD_AURA_REDUCTION: f64 = 0.3;
/// バフ持続時間。原本はカタログの最初のバフ持ちアイテムから導出する
/// （warm = stew 10分 / alert = honey_tea 5分。フォールバックと一致）。
pub const BUFF_WARM_MS: i64 = 10 * 60 * 1000;
pub const BUFF_ALERT_MS: i64 = 5 * 60 * 1000;
pub const WARM_HUNGER_MULT: f64 = 0.6;
pub const ALERT_REGEN_PER_SEC: f64 = 0.2;

pub fn poison_mob_ids(id: &str) -> bool {
    ["spider", "spider_queen", "bee", "jellyfish"].contains(&id)
}

pub fn hunger_drain_per_sec(activity: &str) -> f64 {
    match activity {
        "dash" => HUNGER_DRAIN_IDLE_PER_SEC * HUNGER_DASH_MULT,
        "move" => HUNGER_DRAIN_IDLE_PER_SEC * HUNGER_MOVE_MULT,
        _ => HUNGER_DRAIN_IDLE_PER_SEC,
    }
}

pub fn classify_activity(avg_speed: f64) -> &'static str {
    if !avg_speed.is_finite() {
        return "idle";
    }
    let s = avg_speed.clamp(0.0, ACTIVITY_SPEED_CAP);
    if s < ACTIVITY_IDLE_MAX_SPEED {
        "idle"
    } else if s < ACTIVITY_DASH_MIN_SPEED {
        "move"
    } else {
        "dash"
    }
}

/// 原本 activityForWindow。
pub fn activity_for_window(
    prev: Option<(f64, f64, &str)>,
    cur: Option<(f64, f64, &str)>,
    elapsed_sec: f64,
) -> &'static str {
    let (Some((px, py, ps)), Some((cx, cy, cs))) = (prev, cur) else {
        return "idle";
    };
    if ps != cs || elapsed_sec <= 0.0 {
        return "idle";
    }
    classify_activity(((cx - px).powi(2) + (cy - py).powi(2)).sqrt() / elapsed_sec)
}

fn num(profile: &Value, key: &str, fallback: f64) -> f64 {
    profile
        .get(key)
        .and_then(|v| v.as_f64())
        .filter(|n| n.is_finite())
        .unwrap_or(fallback)
}

fn status_list(profile: &Value) -> Vec<Value> {
    profile
        .get("status")
        .and_then(|v| v.as_array().cloned())
        .unwrap_or_default()
}

pub fn is_poisoned(profile: &Value, now: i64) -> bool {
    status_list(profile).iter().any(|e| {
        e.get("kind").and_then(|v| v.as_str()) == Some("poison")
            && e.get("until").and_then(|v| v.as_f64()).unwrap_or(0.0) > now as f64
    })
}

pub fn apply_poison(profile: &Value, now: i64) -> Value {
    let until = now + POISON_DURATION_MS;
    let mut status: Vec<Value> = status_list(profile)
        .into_iter()
        .filter(|e| e.get("kind").and_then(|v| v.as_str()) != Some("poison"))
        .collect();
    status.push(json!({ "kind": "poison", "until": until }));
    let mut out = profile.clone();
    out["status"] = json!(status);
    out
}

fn buff_duration_ms(kind: &str) -> i64 {
    if kind == "warm" {
        BUFF_WARM_MS
    } else {
        BUFF_ALERT_MS
    }
}

fn buff_active_sec(profile: &Value, kind: &str, now: i64) -> f64 {
    let vital_at = num(profile, "vitalAt", 0.0);
    let Some(e) = status_list(profile)
        .iter()
        .find(|x| x.get("kind").and_then(|v| v.as_str()) == Some(kind))
        .cloned()
    else {
        return 0.0;
    };
    let until = e.get("until").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let start = vital_at.max(until - buff_duration_ms(kind) as f64);
    ((until.min(now as f64) - start).max(0.0)) / 1000.0
}

fn buff_window_sec(profile: &Value, kind: &str, window_end: f64) -> Option<(f64, f64)> {
    let vital_at = num(profile, "vitalAt", 0.0);
    let e = status_list(profile)
        .iter()
        .find(|x| x.get("kind").and_then(|v| v.as_str()) == Some(kind))
        .cloned()?;
    let until = e.get("until").and_then(|v| v.as_f64()).unwrap_or(0.0);
    let start = vital_at.max(until - buff_duration_ms(kind) as f64);
    let end = until.min(window_end);
    if end <= start {
        return None;
    }
    Some(((start - vital_at) / 1000.0, (end - vital_at) / 1000.0))
}

fn seconds_until_hunger_empty(
    amount: f64,
    rate: f64,
    warm_win: Option<(f64, f64)>,
    elapsed_sec: f64,
) -> f64 {
    let segments: Vec<(f64, f64, f64)> = match warm_win {
        Some((s, e)) => vec![
            (0.0, s, 1.0),
            (s, e, WARM_HUNGER_MULT),
            (e, elapsed_sec, 1.0),
        ],
        None => vec![(0.0, elapsed_sec, 1.0)],
    };
    let mut remaining = amount;
    for (from, to, mult) in segments {
        let seg_rate = rate * mult;
        let seg_drain = seg_rate * (to - from);
        if remaining > seg_drain {
            remaining -= seg_drain;
            continue;
        }
        return from + remaining / seg_rate;
    }
    elapsed_sec
}

/// 数値を JSON 化する。整数値は整数として書く（プロフィールの保存形式）。
fn jnum(v: f64) -> Value {
    if v.is_finite() && v.fract() == 0.0 && v.abs() < 9_007_199_254_740_992.0 {
        json!(v as i64)
    } else {
        json!(v)
    }
}

fn round3(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// 原本 stepVitals。戻り値 (精算後プロフィール, died)。
pub fn step_vitals(profile: &Value, now: i64, activity: &str) -> (Value, bool) {
    let vital_at = num(profile, "vitalAt", 0.0) as i64;
    let hp0 = num(profile, "hp", 100.0);
    if vital_at <= 0 || now <= vital_at {
        let mut out = profile.clone();
        out["vitalAt"] = json!(now);
        return (out, hp0 <= 0.0);
    }
    let elapsed_ms = (now - vital_at).min(VITAL_SETTLE_CAP_MS);
    let elapsed_sec = elapsed_ms as f64 / 1000.0;
    let window_end = vital_at as f64 + elapsed_ms as f64;
    let hunger_before = num(profile, "hunger", 100.0);
    let mut hunger = hunger_before;
    let mut hp = hp0;
    let rate = hunger_drain_per_sec(activity);
    let warm_win = buff_window_sec(profile, "warm", window_end);
    let warm_sec = warm_win.map(|(s, e)| e - s).unwrap_or(0.0);
    let drain_sec = elapsed_sec - warm_sec + warm_sec * WARM_HUNGER_MULT;
    hunger = (hunger - rate * drain_sec).max(0.0);
    let mut starve_sec = 0.0;
    if hunger_before <= 0.0 {
        starve_sec = elapsed_sec;
    } else if hunger <= 0.0 {
        starve_sec =
            elapsed_sec - seconds_until_hunger_empty(hunger_before, rate, warm_win, elapsed_sec);
    }
    hp -= STARVE_HP_PER_SEC * starve_sec;
    let alert_sec = buff_active_sec(profile, "alert", now);
    if alert_sec > 0.0 && hunger_before > 50.0 {
        hp = (hp + ALERT_REGEN_PER_SEC * alert_sec).min(max_hp_for(profile));
    }
    let mut status: Vec<Value> = Vec::new();
    for e in status_list(profile) {
        if e.get("kind").and_then(|v| v.as_str()) == Some("poison") {
            let until = e.get("until").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let poison_start = (vital_at as f64).max(until - POISON_DURATION_MS as f64);
            let active_ms = (until.min(now as f64) - poison_start).max(0.0);
            hp -= POISON_DAMAGE * (active_ms / POISON_TICK_MS);
            if until > now as f64 {
                status.push(e);
            }
        } else {
            status.push(e);
        }
    }
    let hp = round3(hp.max(0.0));
    let mut out = profile.clone();
    out["hunger"] = jnum(round3(hunger));
    out["hp"] = jnum(round3(hp));
    out["status"] = json!(status);
    out["vitalAt"] = json!(now);
    (out, hp <= 0.0)
}

pub struct DamageOutcome {
    pub profile: Value,
    pub applied: bool,
    pub died: bool,
    pub poisoned: bool,
    pub damage: i64,
}

/// 被弾の共通前段: 精算後にスポーン保護/クールダウン/死亡済みなら
/// None を返し、died の意味は呼び出し側の分岐に合わせる。
/// 戻り値: Ok(適用可能な精算後プロフィール) / Err((精算後, died))。
fn settle_damage_base(profile: &Value, now: i64) -> Result<Value, (Value, bool)> {
    let (settled, _) = step_vitals(profile, now, "idle");
    // スポーン保護中は died=false で返す（原本の各関数の分岐どおり）
    if num(&settled, "spawnProtectedUntil", 0.0) > now as f64 {
        return Err((settled, false));
    }
    if now - (num(&settled, "lastDamageAt", 0.0) as i64) < MOB_DAMAGE_COOLDOWN_MS
        || num(&settled, "hp", 100.0) <= 0.0
    {
        let died = num(&settled, "hp", 100.0) <= 0.0;
        return Err((settled, died));
    }
    Ok(settled)
}

/// 原本 applyMobDamage。
pub fn apply_mob_damage(
    profile: &Value,
    mob_id: &str,
    attack: f64,
    now: i64,
    rng: &mut dyn FnMut() -> f64,
) -> DamageOutcome {
    let base = match settle_damage_base(profile, now) {
        Ok(b) => b,
        Err((settled, died)) => {
            return DamageOutcome {
                profile: settled,
                applied: false,
                died,
                poisoned: false,
                damage: 0,
            };
        }
    };
    let dmg = (attack.floor() as i64).max(0);
    let mut next = base;
    let hp = num(&next, "hp", 100.0);
    next["hp"] = jnum((hp - dmg as f64).max(0.0));
    next["lastDamageAt"] = json!(now);
    let mut poisoned = false;
    if num(&next, "hp", 0.0) > 0.0 && poison_mob_ids(mob_id) && rng() < POISON_CHANCE {
        next = apply_poison(&next, now);
        poisoned = true;
    }
    let died = num(&next, "hp", 0.0) <= 0.0;
    DamageOutcome {
        profile: next,
        applied: true,
        died,
        poisoned,
        damage: dmg,
    }
}

/// 原本 applyPvpDamage。
pub fn apply_pvp_damage(profile: &Value, attack: f64, now: i64) -> DamageOutcome {
    let base = match settle_damage_base(profile, now) {
        Ok(b) => b,
        Err((settled, died)) => {
            return DamageOutcome {
                profile: settled,
                applied: false,
                died,
                poisoned: false,
                damage: 0,
            };
        }
    };
    let damage = (attack.floor() as i64).max(0);
    let mut next = base;
    let hp = num(&next, "hp", 100.0);
    next["hp"] = jnum((hp - damage as f64).max(0.0));
    next["lastDamageAt"] = json!(now);
    let died = num(&next, "hp", 0.0) <= 0.0;
    DamageOutcome {
        profile: next,
        applied: true,
        died,
        poisoned: false,
        damage,
    }
}

/// 原本 applyHazardDamage。
pub fn apply_hazard_damage(profile: &Value, amount: i64, now: i64) -> DamageOutcome {
    let base = match settle_damage_base(profile, now) {
        Ok(b) => b,
        Err((settled, died)) => {
            return DamageOutcome {
                profile: settled,
                applied: false,
                died,
                poisoned: false,
                damage: 0,
            };
        }
    };
    let dmg = amount.max(0);
    let mut next = base;
    let hp = num(&next, "hp", 100.0);
    next["hp"] = jnum((hp - dmg as f64).max(0.0));
    next["lastDamageAt"] = json!(now);
    let died = num(&next, "hp", 0.0) <= 0.0;
    DamageOutcome {
        profile: next,
        applied: true,
        died,
        poisoned: false,
        damage: dmg,
    }
}

pub fn hazard_damage_for(item_id: Option<&str>) -> i64 {
    match item_id {
        Some("cactus_block") => 4,
        Some("magma_block") => 10,
        _ => 0,
    }
}

/// 原本 pvpSpaceAllowed。
pub fn pvp_space_allowed(space: &str) -> bool {
    if space == "world" {
        return true;
    }
    // /^(cave|ruins):-?\d+,-?\d+:\d+$/
    let Some((kind, rest)) = space.split_once(':') else {
        return false;
    };
    if kind != "cave" && kind != "ruins" {
        return false;
    }
    let Some((coords, layer)) = rest.rsplit_once(':') else {
        return false;
    };
    let digits = |s: &str, allow_neg: bool| -> bool {
        let t = if allow_neg {
            s.strip_prefix('-').unwrap_or(s)
        } else {
            s
        };
        !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
    };
    let Some((xs, ys)) = coords.split_once(',') else {
        return false;
    };
    digits(xs, true) && digits(ys, true) && digits(layer, false)
}

/// 原本 applyDeath。戻り値 (プロフィール, dropped)。
pub fn apply_death(profile: &Value, now: i64) -> (Value, Map<String, Value>) {
    let mut dropped = Map::new();
    let mut next = profile.clone();
    let items: Vec<(String, i64)> = profile
        .get("items")
        .and_then(|v| v.as_object())
        .map(|o| {
            o.iter()
                .filter_map(|(k, v)| v.as_i64().map(|n| (k.clone(), n)))
                .collect()
        })
        .unwrap_or_default();
    for (item_id, count) in items {
        let Some(def) = item_def_by_id(&item_id) else {
            continue;
        };
        if def.category == "tool" {
            continue;
        }
        let drop = (count as f64 * DEATH_DROP_RATE).floor() as i64;
        if drop <= 0 {
            continue;
        }
        if let Some(removed) = remove_item(&next, &item_id, drop) {
            next = removed;
            dropped.insert(item_id, json!(drop));
        }
    }
    let hunger = num(&next, "hunger", 100.0);
    let deaths = next.get("deaths").and_then(|v| v.as_f64()).unwrap_or(0.0) as i64;
    if let Some(obj) = next.as_object_mut() {
        obj.insert("hp".into(), jnum(RESPAWN_HP));
        obj.insert("hunger".into(), jnum(hunger.max(RESPAWN_HUNGER)));
        obj.insert("status".into(), json!([]));
        obj.insert("vitalAt".into(), json!(now));
        obj.remove("vitalX");
        obj.remove("vitalY");
        obj.remove("vitalSpace");
        obj.insert("lastDamageAt".into(), json!(now));
        obj.insert("deaths".into(), json!(deaths + 1));
    }
    (next, dropped)
}

/// 原本 resolveRespawnPoint。戻り値 (point {x, y}, source)。
pub fn resolve_respawn_point(
    profile: &Value,
    union_mark: Option<(f64, f64)>,
    fallback: (f64, f64),
) -> ((f64, f64), &'static str) {
    let point_of = |key: &str| -> Option<(f64, f64)> {
        let p = profile.get(key)?;
        if p.is_null() {
            return None;
        }
        Some((
            p.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
            p.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
        ))
    };
    if let Some(p) = point_of("respawn") {
        return (p, "bed");
    }
    if let Some(p) = point_of("restPoint") {
        return (p, "rest");
    }
    if let Some(m) = union_mark {
        return (m, "mark");
    }
    (fallback, "spawn")
}

/// 原本 setBedRespawn。
pub fn set_bed_respawn(profile: &Value, bed_x: i64, bed_y: i64) -> Value {
    let mut out = profile.clone();
    out["respawn"] = json!({ "x": bed_x as f64 + 0.5, "y": bed_y as f64 + 0.5 });
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> Value {
        json!({
            "hp": 100, "hunger": 100, "status": [], "vitalAt": 0,
            "lastDamageAt": 0, "deaths": 0, "items": {}, "role": "free",
            "spawnProtectedUntil": 0,
        })
    }

    #[test]
    fn classify() {
        assert_eq!(classify_activity(0.1), "idle");
        assert_eq!(classify_activity(3.0), "move");
        assert_eq!(classify_activity(6.0), "dash");
        assert_eq!(classify_activity(100.0), "dash");
        assert_eq!(classify_activity(f64::NAN), "idle");
    }

    #[test]
    fn settle_hunger_and_starve() {
        let mut p = profile();
        p["vitalAt"] = json!(1_000_000);
        // 4時間放置で空腹が尽き、飢えダメージが入る（キャップ30分なので
        // 30分ぶんだけ進む: 空腹は 100 - 100/14400*1800 = 87.5）
        let (out, died) = step_vitals(&p, 1_000_000 + 1_800_000, "idle");
        assert!(!died);
        assert_eq!(out["hunger"], json!(87.5));
        assert_eq!(out["hp"], json!(100));
    }

    #[test]
    fn poison_ticks_proportionally() {
        let mut p = profile();
        p["vitalAt"] = json!(1_000_000);
        p = apply_poison(&p, 1_000_000);
        // 3秒経過で POISON_DAMAGE 1tick ぶん
        let (out, _) = step_vitals(&p, 1_003_000, "idle");
        assert_eq!(out["hp"], json!(98));
        assert!(is_poisoned(&out, 1_003_000));
        // 期限切れ後は掃除される
        let (out2, _) = step_vitals(&p, 1_031_000, "idle");
        assert_eq!(out2["status"], json!([]));
    }

    #[test]
    fn mob_damage_cooldown_and_poison() {
        let p = profile();
        let mut rng = || 0.0; // 毒が必ず付く
        let out = apply_mob_damage(&p, "spider", 10.0, 500_000, &mut rng);
        assert!(out.applied);
        assert!(out.poisoned);
        assert_eq!(out.profile["hp"], json!(90));
        // 直後の被弾はクールダウンで無効
        let mut rng2 = || 0.0;
        let out2 = apply_mob_damage(&out.profile, "spider", 10.0, 500_500, &mut rng2);
        assert!(!out2.applied);
    }

    #[test]
    fn death_drops_half_non_tools() {
        let mut p = profile();
        p["items"] = json!({ "wood": 10, "wood_sword": 1 });
        let (next, dropped) = apply_death(&p, 123);
        // wood は素材（tool でない）→ 半分の5を落とす
        assert_eq!(dropped.get("wood"), Some(&json!(5)));
        assert_eq!(next["hp"], json!(100));
        assert_eq!(next["deaths"], json!(1));
        assert_eq!(next["status"], json!([]));
    }

    #[test]
    fn pvp_space_rules() {
        assert!(pvp_space_allowed("world"));
        assert!(pvp_space_allowed("cave:10,-3:2"));
        assert!(pvp_space_allowed("ruins:0,0:1"));
        assert!(!pvp_space_allowed("dungeon:0,0:1"));
        assert!(!pvp_space_allowed("lobby"));
        assert!(!pvp_space_allowed("cave:0,0"));
    }

    #[test]
    fn respawn_priority() {
        let mut p = profile();
        p["restPoint"] = json!({ "x": 3.5, "y": 4.5 });
        let (pt, src) = resolve_respawn_point(&p, Some((9.5, 9.5)), (0.5, 0.5));
        assert_eq!((pt, src), ((3.5, 4.5), "rest"));
        p["respawn"] = json!({ "x": 1.5, "y": 2.5 });
        let (pt, src) = resolve_respawn_point(&p, Some((9.5, 9.5)), (0.5, 0.5));
        assert_eq!((pt, src), ((1.5, 2.5), "bed"));
    }
}
