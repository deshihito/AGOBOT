//! 原本 web/lib/worldbox/mobs.ts の配置生成と web/lib/worldbox/combat.ts の
//! 個体状態・攻撃適用の純粋ロジック移植。
//!
//! 配置はチャンク単位で決定的（mapgen の chunkHash / biomeAt を使用し、
//! 原本 maplogic.ts の同名関数と互換）。

use std::collections::{BTreeMap, HashMap, HashSet};

use serde_json::{json, Map, Value};

use super::super::g2::mapgen::{biome_at, chunk_hash, CHUNK_SIZE};
use super::mobs_data::{mob_by_id, MobDef, MOBS};

pub const MOB_CHUNK_CAP: usize = 4;
pub const MOB_MIN_ANCHOR_DISTANCE: i64 = 5;
pub const MOB_SPAWN_EXCLUSION_RADIUS: i64 = 6;
pub const LARGE_MOB_SIZE: i64 = 4;
pub const MOB_RESPAWN_MS: i64 = 15 * 60 * 1000;
pub const MOB_RESPAWN_JITTER_MS: i64 = 10 * 60 * 1000;
pub const MOB_ATTACK_MAX_DISTANCE: i64 = 2;
pub const MOB_REPORT_LEASH: i64 = 13;
pub const BOSS_ASSIST_MIN_SIZE: i64 = 7;
pub const BOSS_ASSIST_MAX_RECIPIENTS: usize = 8;

#[derive(Clone, Debug, PartialEq)]
pub struct PlacedMob {
    pub mob_id: &'static str,
    pub x: i64,
    pub y: i64,
    pub biome: &'static str,
    pub size: i64,
}

pub fn mob_key_of(mob_id: &str, x: i64, y: i64) -> String {
    format!("{mob_id}@{x},{y}")
}

/// 原本 parseMobKey（種の実在まで検証）。
pub fn parse_mob_key(key: &str) -> Option<(String, i64, i64)> {
    let (id, rest) = key.split_once('@')?;
    if id.is_empty()
        || !id
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        return None;
    }
    let (xs, ys) = rest.split_once(',')?;
    if ys.contains(',') {
        return None;
    }
    let parse = |s: &str| -> Option<i64> {
        let t = s.strip_prefix('-').unwrap_or(s);
        if t.is_empty() || !t.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        s.parse().ok()
    };
    let x = parse(xs)?;
    let y = parse(ys)?;
    mob_by_id(id)?;
    Some((id.to_string(), x, y))
}

pub fn is_near_world_spawn(x: i64, y: i64) -> bool {
    x.abs().max(y.abs()) <= MOB_SPAWN_EXCLUSION_RADIUS
}

/// 占有範囲 (minX, minY, maxX, maxY)。アンカー中心。
pub fn mob_footprint_bounds(size: i64, x: i64, y: i64) -> (i64, i64, i64, i64) {
    let left = x - size / 2;
    let top = y - size / 2;
    (left, top, left + size - 1, top + size - 1)
}

pub fn mob_occupies_tile(size: i64, x: i64, y: i64, tx: i64, ty: i64) -> bool {
    let (min_x, min_y, max_x, max_y) = mob_footprint_bounds(size, x, y);
    tx >= min_x && tx <= max_x && ty >= min_y && ty <= max_y
}

/// プレイヤーのタイルからモブ占有範囲までのチェビシェフ距離。
pub fn mob_distance(px: i64, py: i64, size: i64, x: i64, y: i64) -> i64 {
    let (min_x, min_y, max_x, max_y) = mob_footprint_bounds(size, x, y);
    let dx = if px < min_x {
        min_x - px
    } else if px > max_x {
        px - max_x
    } else {
        0
    };
    let dy = if py < min_y {
        min_y - py
    } else if py > max_y {
        py - max_y
    } else {
        0
    };
    dx.max(dy)
}

/// 原本 resolveMobPosition（申告が占有範囲からリーシュ内なら採用）。
pub fn resolve_mob_position(
    mob_id: &'static str,
    x: i64,
    y: i64,
    size: i64,
    biome: &'static str,
    reported: Option<(f64, f64)>,
) -> PlacedMob {
    let placed = PlacedMob {
        mob_id,
        x,
        y,
        biome,
        size,
    };
    let Some((rx, ry)) = reported else {
        return placed;
    };
    if !rx.is_finite() || !ry.is_finite() {
        return placed;
    }
    let (fx, fy) = (rx.floor() as i64, ry.floor() as i64);
    if mob_distance(fx, fy, size, x, y) > MOB_REPORT_LEASH {
        return placed;
    }
    PlacedMob {
        x: fx,
        y: fy,
        ..placed
    }
}

fn id_len_salt(id: &str, mul: i64, add: i64) -> i64 {
    (id.chars().count() as i64) * mul + add
}

fn first_char_code(id: &str) -> i64 {
    id.chars().next().map(|c| c as i64).unwrap_or(0)
}

/// 原本 mobsForChunk（地表・小型〜中型のみ）。
pub fn mobs_for_chunk(seed: i64, cx: i64, cy: i64, is_night: bool) -> Vec<PlacedMob> {
    let mut candidates: Vec<PlacedMob> = Vec::new();
    let mut used: HashSet<(i64, i64)> = HashSet::new();
    for def in MOBS {
        if def.instance_only.is_some() || def.density <= 0.0 || def.size >= LARGE_MOB_SIZE {
            continue;
        }
        if def.time == "day" && is_night {
            continue;
        }
        if def.time == "night" && !is_night {
            continue;
        }
        let whole = def.density.floor() as i64;
        let frac = def.density - whole as f64;
        let mut count = whole;
        if frac > 0.0 && chunk_hash(seed, cx, cy, id_len_salt(def.id, 271, 13)) < frac {
            count += 1;
        }
        for i in 0..count {
            let salt =
                first_char_code(def.id) * 733 + (def.id.chars().count() as i64) * 29 + i * 613;
            let lx = (chunk_hash(seed, cx, cy, salt) * CHUNK_SIZE as f64).floor() as i64;
            let ly = (chunk_hash(seed, cx, cy, salt + 197) * CHUNK_SIZE as f64).floor() as i64;
            let x = cx * CHUNK_SIZE + lx;
            let y = cy * CHUNK_SIZE + ly;
            if !used.insert((x, y)) {
                continue;
            }
            let biome = biome_at(seed, x, y);
            if !def.biomes.contains(&biome) {
                continue;
            }
            candidates.push(PlacedMob {
                mob_id: def.id,
                x,
                y,
                biome,
                size: def.size,
            });
        }
    }
    // 種横断の間引き（決定的順序で走査）
    let mut ordered = candidates;
    ordered.sort_by(|a, b| {
        let ka = chunk_hash(
            seed,
            a.x,
            a.y,
            (a.mob_id.chars().count() as i64) * 131 + first_char_code(a.mob_id),
        );
        let kb = chunk_hash(
            seed,
            b.x,
            b.y,
            (b.mob_id.chars().count() as i64) * 131 + first_char_code(b.mob_id),
        );
        ka.partial_cmp(&kb)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.y.cmp(&b.y))
            .then(a.x.cmp(&b.x))
            .then(a.mob_id.cmp(b.mob_id))
    });
    let mut out: Vec<PlacedMob> = Vec::new();
    for cand in ordered {
        if out.len() >= MOB_CHUNK_CAP {
            break;
        }
        if is_near_world_spawn(cand.x, cand.y) {
            continue;
        }
        let too_close = out.iter().any(|m: &PlacedMob| {
            (m.x - cand.x).abs().max((m.y - cand.y).abs()) < MOB_MIN_ANCHOR_DISTANCE
        });
        if too_close {
            continue;
        }
        out.push(cand);
    }
    out
}

/// 原本 largeMobsForChunk（スーパーセル方式、最大1体）。
pub fn large_mobs_for_chunk(seed: i64, cx: i64, cy: i64, is_night: bool) -> Vec<PlacedMob> {
    for def in MOBS {
        if def.instance_only.is_some() || def.size < LARGE_MOB_SIZE {
            continue;
        }
        if def.time == "day" && is_night {
            continue;
        }
        if def.time == "night" && !is_night {
            continue;
        }
        let cell_chunks = def.size * 2;
        let cell_x = cx.div_euclid(cell_chunks);
        let cell_y = cy.div_euclid(cell_chunks);
        let cand_cx = cell_x * cell_chunks
            + (chunk_hash(seed, cell_x, cell_y, id_len_salt(def.id, 31, 7)) * cell_chunks as f64)
                .floor() as i64;
        let cand_cy = cell_y * cell_chunks
            + (chunk_hash(seed, cell_x, cell_y, id_len_salt(def.id, 47, 13)) * cell_chunks as f64)
                .floor() as i64;
        if cand_cx != cx || cand_cy != cy {
            continue;
        }
        if chunk_hash(seed, cx, cy, id_len_salt(def.id, 59, 3)) >= def.region_chance.unwrap_or(0.0)
        {
            continue;
        }
        let x = cx * CHUNK_SIZE + CHUNK_SIZE / 2;
        let y = cy * CHUNK_SIZE + CHUNK_SIZE / 2;
        if is_near_world_spawn(x, y) {
            continue;
        }
        let biome = biome_at(seed, x, y);
        if !def.biomes.contains(&biome) {
            continue;
        }
        return vec![PlacedMob {
            mob_id: def.id,
            x,
            y,
            biome,
            size: def.size,
        }];
    }
    Vec::new()
}

/// 原本 visibleMobs。
pub fn visible_mobs(
    seed: i64,
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    is_night: bool,
) -> Vec<PlacedMob> {
    let mut out = Vec::new();
    let cx0 = x0.div_euclid(CHUNK_SIZE);
    let cy0 = y0.div_euclid(CHUNK_SIZE);
    let cx1 = x1.div_euclid(CHUNK_SIZE);
    let cy1 = y1.div_euclid(CHUNK_SIZE);
    for cy in cy0..=cy1 {
        for cx in cx0..=cx1 {
            for m in mobs_for_chunk(seed, cx, cy, is_night) {
                if m.x >= x0 && m.x <= x1 && m.y >= y0 && m.y <= y1 {
                    out.push(m);
                }
            }
            for m in large_mobs_for_chunk(seed, cx, cy, is_night) {
                if m.x >= x0 && m.x <= x1 && m.y >= y0 && m.y <= y1 {
                    out.push(m);
                }
            }
        }
    }
    out
}

/// 原本 mobExistsAt。
pub fn mob_exists_at(seed: i64, mob_id: &str, x: i64, y: i64, is_night: bool) -> bool {
    let cx = x.div_euclid(CHUNK_SIZE);
    let cy = y.div_euclid(CHUNK_SIZE);
    let hit = |m: &PlacedMob| m.mob_id == mob_id && m.x == x && m.y == y;
    mobs_for_chunk(seed, cx, cy, is_night).iter().any(hit)
        || large_mobs_for_chunk(seed, cx, cy, is_night).iter().any(hit)
}

// ---------------------------------------------------------------- combat.ts

/// 個体キーから決定的な再出現追加遅延（FNV-1a、UTF-16 単位）。
pub fn mob_respawn_delay_ms(key: &str) -> i64 {
    let mut h: u32 = 2166136261;
    for unit in key.encode_utf16() {
        h ^= unit as u32;
        h = h.wrapping_mul(16777619);
    }
    (h as i64) % (MOB_RESPAWN_JITTER_MS + 1)
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MobState {
    pub hp: i64,
    pub dead_until: Option<i64>,
    pub frozen_until: Option<i64>,
    pub dmg: Option<BTreeMap<String, i64>>,
}

impl MobState {
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("hp".into(), json!(self.hp));
        if let Some(d) = self.dead_until {
            m.insert("deadUntil".into(), json!(d));
        }
        if let Some(f) = self.frozen_until {
            m.insert("frozenUntil".into(), json!(f));
        }
        if let Some(dmg) = &self.dmg {
            m.insert(
                "dmg".into(),
                Value::Object(dmg.iter().map(|(k, v)| (k.clone(), json!(v))).collect()),
            );
        }
        Value::Object(m)
    }
}

fn parse_mob_dmg(raw: Option<&Value>) -> Option<BTreeMap<String, i64>> {
    let obj = raw?.as_object()?;
    let mut out = BTreeMap::new();
    let mut count = 0;
    for (k, v) in obj {
        if k.is_empty() || k.chars().count() > 64 {
            continue;
        }
        let Some(n) = v.as_f64() else { continue };
        if !n.is_finite() || n <= 0.0 {
            continue;
        }
        out.insert(k.clone(), n.floor() as i64);
        count += 1;
        if count >= 32 {
            break;
        }
    }
    if count > 0 {
        Some(out)
    } else {
        None
    }
}

/// 原本 parseMobState。
pub fn parse_mob_state(raw: Option<&Value>) -> Option<MobState> {
    let mut v = raw?.clone();
    if let Value::String(s) = &v {
        v = serde_json::from_str(s).ok()?;
    }
    let o = v.as_object()?;
    let hp_raw = o.get("hp")?.as_f64()?;
    if !hp_raw.is_finite() {
        return None;
    }
    let mut st = MobState {
        hp: (hp_raw.floor() as i64).max(0),
        ..Default::default()
    };
    if let Some(d) = o.get("deadUntil").and_then(|v| v.as_f64()) {
        if d.is_finite() {
            st.dead_until = Some(d as i64);
        }
    }
    if let Some(f) = o.get("frozenUntil").and_then(|v| v.as_f64()) {
        if f.is_finite() {
            st.frozen_until = Some(f as i64);
        }
    }
    let dmg = parse_mob_dmg(o.get("dmg"));
    if dmg.is_some() && st.dead_until.is_none() {
        st.dmg = dmg;
    }
    Some(st)
}

/// 原本 parseMobStates（インスタンスキーは "|" 以降の基本キーで検証）。
pub fn parse_mob_states(rows: &[(String, Value)]) -> HashMap<String, MobState> {
    let mut out = HashMap::new();
    for (k, v) in rows {
        let base = match k.rfind('|') {
            Some(idx) => &k[idx + 1..],
            None => k.as_str(),
        };
        if parse_mob_key(base).is_none() {
            continue;
        }
        if let Some(st) = parse_mob_state(Some(v)) {
            out.insert(k.clone(), st);
        }
    }
    out
}

/// 原本 mobHpNow。戻り値 (hp, alive)。
pub fn mob_hp_now(def: &MobDef, state: Option<&MobState>, now: i64) -> (i64, bool) {
    let Some(state) = state else {
        return (def.hp, true);
    };
    if let Some(dead_until) = state.dead_until {
        if now < dead_until {
            return (0, false);
        }
        return (def.hp, true);
    }
    (state.hp.min(def.hp).max(0), state.hp > 0)
}

pub struct MobAttackOutcome {
    pub state: MobState,
    pub hp: i64,
    pub dead: bool,
    pub gained: BTreeMap<String, i64>,
    pub assisters: Vec<String>,
}

/// 原本 applyMobAttack。死んでいる個体は Err("mob_dead")。
pub fn apply_mob_attack(
    def: &MobDef,
    state: Option<&MobState>,
    power: f64,
    now: i64,
    rng: &mut dyn FnMut() -> f64,
    mob_key: Option<&str>,
    attacker_key: Option<&str>,
) -> Result<MobAttackOutcome, &'static str> {
    let (cur_hp, alive) = mob_hp_now(def, state, now);
    if !alive {
        return Err("mob_dead");
    }
    let dmg_done = cur_hp.min((power.floor() as i64).max(1));
    let hp = (cur_hp - dmg_done).max(0);
    let mut next_dmg: Option<BTreeMap<String, i64>> = None;
    if def.size >= BOSS_ASSIST_MIN_SIZE {
        if let Some(attacker) = attacker_key {
            let prev_dmg = match state {
                Some(s) if s.dead_until.is_some() && now >= s.dead_until.unwrap_or(0) => None,
                Some(s) => s.dmg.clone(),
                None => None,
            };
            let mut merged = prev_dmg.unwrap_or_default();
            *merged.entry(attacker.to_string()).or_insert(0) += dmg_done;
            let mut entries: Vec<(String, i64)> = merged.into_iter().collect();
            entries.sort_by_key(|e| std::cmp::Reverse(e.1));
            entries.truncate(32);
            if !entries.is_empty() {
                next_dmg = Some(entries.into_iter().collect());
            }
        }
    }
    if hp > 0 {
        return Ok(MobAttackOutcome {
            state: MobState {
                hp,
                dmg: next_dmg,
                ..Default::default()
            },
            hp,
            dead: false,
            gained: BTreeMap::new(),
            assisters: Vec::new(),
        });
    }
    let mut gained: BTreeMap<String, i64> = BTreeMap::new();
    for entry in def.loot {
        if rng() >= entry.chance {
            continue;
        }
        let n = entry.min + (rng() * (entry.max - entry.min + 1) as f64).floor() as i64;
        if n > 0 {
            *gained.entry(entry.item_id.to_string()).or_insert(0) += n;
        }
    }
    let assisters: Vec<String> = match &next_dmg {
        Some(dmg) => {
            let mut rows: Vec<(&String, &i64)> = dmg
                .iter()
                .filter(|(k, v)| Some(k.as_str()) != attacker_key && **v > 0)
                .collect();
            rows.sort_by(|a, b| b.1.cmp(a.1));
            rows.into_iter()
                .take(BOSS_ASSIST_MAX_RECIPIENTS)
                .map(|(k, _)| k.clone())
                .collect()
        }
        None => Vec::new(),
    };
    let delay = mob_key.map(mob_respawn_delay_ms).unwrap_or(0);
    Ok(MobAttackOutcome {
        state: MobState {
            hp: 0,
            dead_until: Some(now + MOB_RESPAWN_MS + delay),
            ..Default::default()
        },
        hp: 0,
        dead: true,
        gained,
        assisters,
    })
}

/// 原本 rollBossAssistLoot。
pub fn roll_boss_assist_loot(def: &MobDef, rng: &mut dyn FnMut() -> f64) -> BTreeMap<String, i64> {
    let mut gained: BTreeMap<String, i64> = BTreeMap::new();
    for entry in def.loot {
        if rng() >= entry.chance * 0.5 {
            continue;
        }
        let rolled = entry.min + (rng() * (entry.max - entry.min + 1) as f64).floor() as i64;
        let n = (rolled as f64 * 0.5).floor() as i64;
        let n = n.max(1);
        *gained.entry(entry.item_id.to_string()).or_insert(0) += n;
    }
    if gained.is_empty() && !def.loot.is_empty() {
        gained.insert(def.loot[0].item_id.to_string(), 1);
    }
    gained
}

#[cfg(test)]
mod tests {
    use super::*;

    const SEED: i64 = 20251115;

    #[test]
    fn chunk_placement_deterministic_and_capped() {
        let a = mobs_for_chunk(SEED, 3, -2, false);
        let b = mobs_for_chunk(SEED, 3, -2, false);
        assert_eq!(a, b);
        assert!(a.len() <= MOB_CHUNK_CAP);
        for m in &a {
            assert!(!is_near_world_spawn(m.x, m.y));
            assert!(m.size < LARGE_MOB_SIZE);
        }
        // アンカー間距離
        for (i, m) in a.iter().enumerate() {
            for n in &a[i + 1..] {
                assert!((m.x - n.x).abs().max((m.y - n.y).abs()) >= MOB_MIN_ANCHOR_DISTANCE);
            }
        }
    }

    #[test]
    fn spawn_exclusion_at_origin() {
        for night in [false, true] {
            assert!(visible_mobs(SEED, -6, -6, 6, 6, night).is_empty());
        }
    }

    #[test]
    fn exists_at_matches_visible() {
        let vis = visible_mobs(SEED, 100, 100, 220, 220, false);
        for m in &vis {
            assert!(mob_exists_at(SEED, m.mob_id, m.x, m.y, false));
        }
        assert!(
            !mob_exists_at(SEED, "slime", 101, 101, false)
                || vis
                    .iter()
                    .any(|m| m.mob_id == "slime" && m.x == 101 && m.y == 101)
        );
    }

    #[test]
    fn footprint_and_distance() {
        // size 4 の占有はアンカー中心 4x4
        assert_eq!(mob_footprint_bounds(4, 10, 10), (8, 8, 11, 11));
        assert_eq!(mob_distance(8, 8, 4, 10, 10), 0);
        assert_eq!(mob_distance(6, 10, 4, 10, 10), 2);
        assert_eq!(mob_distance(5, 10, 4, 10, 10), 3);
    }

    #[test]
    fn attack_kills_and_drops() {
        let def = mob_by_id("mouse").unwrap();
        let mut rng = || 0.0; // 全抽選ヒット・最小個数
        let out = apply_mob_attack(
            def,
            None,
            8.0,
            1000,
            &mut rng,
            Some("mouse@40,40"),
            Some("discord:1"),
        )
        .unwrap();
        assert!(out.dead);
        assert_eq!(out.state.hp, 0);
        assert!(out.state.dead_until.unwrap() > 1000);
        assert_eq!(out.gained.get("fiber"), Some(&1));
        // 死んだ個体は殴れない
        let mut rng2 = || 0.0;
        assert!(apply_mob_attack(def, Some(&out.state), 8.0, 1000, &mut rng2, None, None).is_err());
        // 復活後は満タン
        let (hp, alive) = mob_hp_now(def, Some(&out.state), out.state.dead_until.unwrap());
        assert_eq!((hp, alive), (def.hp, true));
    }

    #[test]
    fn state_parse_drops_dmg_when_dead() {
        let st = parse_mob_state(Some(
            &json!({ "hp": 0, "deadUntil": 5000, "dmg": { "a": 3 } }),
        ))
        .unwrap();
        assert_eq!(st.dead_until, Some(5000));
        assert!(st.dmg.is_none());
        let st2 = parse_mob_state(Some(&json!({ "hp": 5, "dmg": { "a": 3 } }))).unwrap();
        assert_eq!(st2.dmg.unwrap().get("a"), Some(&3));
    }
}
