//! 原本 lib/worldbox/fishing.ts と、その土台（mapgen.ts の fbm /
//! maplogic.ts の biomeAt・chunkHash / objects.ts の配置・ルート /
//! weather.ts）の、釣りに必要な範囲の移植。
//! ハッシュ系は JS の f64 演算＋ToInt32 意味論まで再現する（積が 2^53 を
//! 超える箇所では i64/i32 の厳密な積と下位ビットがずれるため）。
//! Math.imul ベースのもの（mulberry32 / weather）は i32 ラップで一致する。

use std::collections::HashMap;

use super::util::rand_f64;

pub const CHUNK_SIZE: i64 = 32;
pub const FISHING_SPOT_ID: &str = "fishing_spot";
/// fishing_spot の再出現間隔（objects.ts の定義）。
pub const FISHING_RESPAWN_MS: i64 = 10 * 60 * 1000;

// ---------------------------------------------------------------- rng.ts
/// mulberry32。
pub struct Mulberry32 {
    s: i32,
}

impl Mulberry32 {
    pub fn new(seed: i32) -> Self {
        Self { s: seed }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f64 {
        self.s = self.s.wrapping_add(0x6d2b79f5);
        let mut t = (self.s ^ ((self.s as u32 >> 15) as i32)).wrapping_mul(1 | self.s);
        t = (t.wrapping_add((t ^ ((t as u32 >> 7) as i32)).wrapping_mul(61 | t))) ^ t;
        ((t ^ ((t as u32 >> 14) as i32)) as u32) as f64 / 4294967296.0
    }
}

// ---------------------------------------------------------------- mapgen.ts
/// JS の `| 0`（ToInt32）: 切り捨てて 2^32 で剰余を取り、符号付きへ寄せる。
fn js_to_int32(v: f64) -> i32 {
    if !v.is_finite() {
        return 0;
    }
    let m = v.trunc().rem_euclid(4_294_967_296.0);
    let m = if m >= 2_147_483_648.0 {
        m - 4_294_967_296.0
    } else {
        m
    };
    m as i32
}

/// JS の i32 XOR（`seed ^ 0x9e3779b9` 等は符号付き 32bit で計算される）。
fn js_seed_xor(seed: i64, k: u32) -> i64 {
    (seed as i32 ^ k as i32) as i64
}

/// 整数格子点の決定的ハッシュ → [0, 1)。JS の f64 演算 + `| 0` /
/// Math.imul 意味論をそのまま再現する。
fn lattice_hash(ix: i64, iy: i64, seed: i64) -> f64 {
    let sum = ix as f64 * 374_761_393.0 + iy as f64 * 668_265_263.0 + seed as f64 * 974_634_211.0;
    let mut h = js_to_int32(sum);
    h = (h ^ (((h as u32) >> 13) as i32)).wrapping_mul(1_274_126_177);
    ((h ^ (((h as u32) >> 16) as i32)) as u32) as f64 / 4_294_967_296.0
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn value_noise(x: f64, y: f64, seed: i64) -> f64 {
    let ix = x.floor();
    let iy = y.floor();
    let fx = smooth(x - ix);
    let fy = smooth(y - iy);
    let (ix, iy) = (ix as i64, iy as i64);
    let a = lattice_hash(ix, iy, seed);
    let b = lattice_hash(ix + 1, iy, seed);
    let c = lattice_hash(ix, iy + 1, seed);
    let d = lattice_hash(ix + 1, iy + 1, seed);
    a + (b - a) * fx + (c - a) * fy + (a - b - c + d) * fx * fy
}

/// mapgen.ts の fbm。
pub fn fbm(x: f64, y: f64, seed: i64, octaves: u32) -> f64 {
    let mut sum = 0.0;
    let mut amp = 1.0;
    let mut total = 0.0;
    let mut freq = 1.0;
    for o in 0..octaves {
        sum += amp * value_noise(x * freq, y * freq, seed + (o as i64) * 101);
        total += amp;
        amp *= 0.5;
        freq *= 2.0;
    }
    sum / total
}

const SNOW_BASE_Y: f64 = 1024.0 * 0.22;
const SNOW_EDGE_AMP: f64 = 26.0;

/// mapgen.ts の snowBoundaryAt。
pub fn snow_boundary_at(seed: i64, x: i64) -> f64 {
    SNOW_BASE_Y
        + (fbm(x as f64 * 0.006, 13.7, js_seed_xor(seed, 0x53c1), 2) - 0.5) * 2.0 * SNOW_EDGE_AMP
}

// ---------------------------------------------------------------- maplogic.ts
const T_GRASS: i64 = 0;
const T_WATER: i64 = 1;
const T_SAND: i64 = 2;
const T_TREE: i64 = 3;
const T_ROCK: i64 = 4;
const T_SNOW_TREE: i64 = 7;

fn elevation_at(seed: i64, x: i64, y: i64) -> f64 {
    fbm(
        (x as f64 * 7.0) / 1024.0,
        (y as f64 * 7.0) / 1024.0,
        seed,
        4,
    )
}

fn moisture_at(seed: i64, x: i64, y: i64) -> f64 {
    fbm(
        (x as f64 * 9.5) / 1024.0 + 37.5,
        (y as f64 * 9.5) / 1024.0 + 91.25,
        js_seed_xor(seed, 0x9e3779b9),
        3,
    )
}

fn classify_biome(elevation: f64, moisture: f64, snow: bool, tile: i64) -> &'static str {
    if tile == T_WATER || elevation < 0.35 {
        return "lake";
    }
    if tile == T_SAND || elevation < 0.385 {
        return "beach";
    }
    if tile == T_ROCK || elevation > 0.745 {
        return "highland";
    }
    if snow {
        return if tile == T_SNOW_TREE {
            "snow_forest"
        } else {
            "snowfield"
        };
    }
    if tile == T_TREE {
        return if moisture > 0.68 {
            "dense_forest"
        } else {
            "forest"
        };
    }
    if moisture > 0.68 {
        return "dense_forest";
    }
    if moisture > 0.585 {
        return "forest";
    }
    if moisture < 0.30 {
        return "dryland";
    }
    if elevation < 0.45 && moisture > 0.5 {
        return "wetland";
    }
    "plains"
}

/// maplogic.ts の biomeAt。
pub fn biome_at(seed: i64, x: i64, y: i64) -> &'static str {
    let e = elevation_at(seed, x, y);
    let m = moisture_at(seed, x, y);
    let t = if e < 0.35 {
        T_WATER
    } else if e < 0.385 {
        T_SAND
    } else if e > 0.745 {
        T_ROCK
    } else if m > 0.585 {
        T_TREE
    } else {
        T_GRASS
    };
    let snow = (y as f64) < snow_boundary_at(seed, x);
    classify_biome(e, m, snow, t)
}

/// maplogic.ts の chunkHash。lattice_hash と同じく f64 経由で JS と揃える。
pub fn chunk_hash(seed: i64, cx: i64, cy: i64, salt: i64) -> f64 {
    let sum = cx as f64 * 374_761_393.0
        + cy as f64 * 668_265_263.0
        + seed as f64 * 974_634_211.0
        + salt as f64 * 2_246_822_519.0;
    let mut h = js_to_int32(sum);
    h = (h ^ (((h as u32) >> 13) as i32)).wrapping_mul(1_274_126_177);
    ((h ^ (((h as u32) >> 16) as i32)) as u32) as f64 / 4_294_967_296.0
}

// ---------------------------------------------------------------- objects.ts
struct ObjectDef {
    id: &'static str,
    biomes: &'static [&'static str],
    density: f64,
    /// objects.ts の respawnMs（釣りでは fishing 側の定数を使うため未参照）。
    #[allow(dead_code)]
    respawn_ms: i64,
    loot: &'static [(&'static str, i64, i64, f64)],
    trap_chance: Option<f64>,
}

const HOUR: i64 = 3600 * 1000;

static SPECIAL_OBJECTS: &[ObjectDef] = &[
    ObjectDef {
        id: "berry_bush",
        biomes: &["plains", "forest", "dense_forest"],
        density: 0.9,
        respawn_ms: 30 * 60 * 1000,
        trap_chance: None,
        loot: &[
            ("berry", 1, 3, 1.0),
            ("apple", 1, 1, 0.25),
            ("fiber", 1, 2, 0.5),
        ],
    },
    ObjectDef {
        id: "herb_patch",
        biomes: &["plains", "forest", "wetland"],
        density: 0.8,
        respawn_ms: 20 * 60 * 1000,
        trap_chance: None,
        loot: &[("herb", 1, 3, 1.0), ("flower", 1, 2, 0.4)],
    },
    ObjectDef {
        id: "mushroom_patch",
        biomes: &["forest", "dense_forest", "wetland"],
        density: 0.7,
        respawn_ms: 40 * 60 * 1000,
        trap_chance: None,
        loot: &[("mushroom", 1, 3, 1.0)],
    },
    ObjectDef {
        id: "flower_meadow",
        biomes: &["plains", "wetland"],
        density: 0.6,
        respawn_ms: 15 * 60 * 1000,
        trap_chance: None,
        loot: &[("flower", 2, 4, 1.0), ("fiber", 1, 2, 0.5)],
    },
    ObjectDef {
        id: "beehive",
        biomes: &["forest", "dense_forest", "plains"],
        density: 0.35,
        respawn_ms: 2 * HOUR,
        trap_chance: None,
        loot: &[("honey", 1, 2, 1.0), ("beeswax", 1, 1, 0.6)],
    },
    ObjectDef {
        id: "bird_nest",
        biomes: &["forest", "snow_forest", "plains"],
        density: 0.4,
        respawn_ms: HOUR,
        trap_chance: None,
        loot: &[("egg", 1, 2, 0.9), ("feather", 1, 3, 1.0)],
    },
    ObjectDef {
        id: "copper_vein",
        biomes: &["highland", "dryland"],
        density: 0.6,
        respawn_ms: 3 * HOUR,
        trap_chance: None,
        loot: &[("copper_ore", 2, 4, 1.0), ("stone", 1, 2, 0.6)],
    },
    ObjectDef {
        id: "coal_vein",
        biomes: &["highland"],
        density: 0.55,
        respawn_ms: 3 * HOUR,
        trap_chance: None,
        loot: &[("coal", 2, 4, 1.0), ("flint", 1, 1, 0.3)],
    },
    ObjectDef {
        id: "rare_vein",
        biomes: &["highland"],
        density: 0.18,
        respawn_ms: 6 * HOUR,
        trap_chance: None,
        loot: &[
            ("gold_ore", 1, 3, 1.0),
            ("ruby", 1, 1, 0.22),
            ("sapphire", 1, 1, 0.22),
            ("emerald", 1, 1, 0.15),
            ("diamond", 1, 1, 0.1),
        ],
    },
    ObjectDef {
        id: "crystal_cluster",
        biomes: &["highland", "snowfield"],
        density: 0.22,
        respawn_ms: 6 * HOUR,
        trap_chance: None,
        loot: &[
            ("crystal_block", 1, 1, 0.5),
            ("diamond", 1, 1, 0.18),
            ("star_shard", 1, 1, 0.08),
        ],
    },
    ObjectDef {
        id: "mithril_vein",
        biomes: &[],
        density: 0.0,
        respawn_ms: 6 * HOUR,
        trap_chance: None,
        loot: &[("mithril", 1, 2, 1.0), ("diamond", 1, 1, 0.12)],
    },
    ObjectDef {
        id: "sulfur_vent",
        biomes: &["highland", "dryland"],
        density: 0.3,
        respawn_ms: 2 * HOUR,
        trap_chance: None,
        loot: &[("sulfur", 1, 3, 1.0)],
    },
    ObjectDef {
        id: "ruins_chest",
        biomes: &["plains", "forest", "dryland"],
        density: 0.12,
        respawn_ms: 0,
        trap_chance: Some(0.3),
        loot: &[
            ("ancient_coin", 1, 2, 0.9),
            ("ancient_relic", 1, 1, 0.25),
            ("gold_ingot", 1, 2, 0.5),
            ("star_map", 1, 1, 0.2),
        ],
    },
    ObjectDef {
        id: "cave_chest",
        biomes: &["highland"],
        density: 0.1,
        respawn_ms: 0,
        trap_chance: Some(0.2),
        loot: &[
            ("gold_ore", 2, 4, 0.9),
            ("emerald", 1, 1, 0.3),
            ("golden_key", 1, 1, 0.15),
        ],
    },
    ObjectDef {
        id: "dungeon_chest",
        biomes: &["dense_forest", "snowfield", "highland"],
        density: 0.07,
        respawn_ms: 0,
        trap_chance: Some(0.4),
        loot: &[
            ("ancient_relic", 1, 1, 0.5),
            ("dragon_scale", 1, 1, 0.3),
            ("ghost_tear", 1, 2, 0.4),
            ("mithril", 1, 2, 0.45),
        ],
    },
    ObjectDef {
        id: "hot_spring",
        biomes: &["highland", "snowfield", "forest"],
        density: 0.15,
        respawn_ms: 0,
        trap_chance: None,
        loot: &[("salt", 1, 2, 0.4)],
    },
    ObjectDef {
        id: "ancient_pillar",
        biomes: &["plains", "dryland", "snowfield"],
        density: 0.14,
        respawn_ms: 0,
        trap_chance: None,
        loot: &[("ancient_coin", 1, 1, 0.5), ("star_shard", 1, 1, 0.1)],
    },
    ObjectDef {
        id: "fallen_log",
        biomes: &["forest", "dense_forest", "snow_forest"],
        density: 0.5,
        respawn_ms: 4 * HOUR,
        trap_chance: None,
        loot: &[("wood", 2, 4, 1.0), ("mushroom", 1, 2, 0.45)],
    },
    ObjectDef {
        id: "fishing_spot",
        biomes: &["lake", "beach", "wetland"],
        density: 0.8,
        respawn_ms: 10 * 60 * 1000,
        trap_chance: None,
        loot: &[
            ("fish", 1, 2, 1.0),
            ("pearl", 1, 1, 0.12),
            ("salt", 1, 2, 0.3),
        ],
    },
    ObjectDef {
        id: "driftwood",
        biomes: &["beach", "lake"],
        density: 0.5,
        respawn_ms: HOUR,
        trap_chance: None,
        loot: &[("wood", 1, 3, 1.0), ("rope", 1, 1, 0.15)],
    },
];

fn special_object_by_id(id: &str) -> Option<&'static ObjectDef> {
    SPECIAL_OBJECTS.iter().find(|o| o.id == id)
}

pub struct PlacedObject {
    pub object_id: &'static str,
    pub x: i64,
    pub y: i64,
}

/// objects.ts の objectsForChunk。
pub fn objects_for_chunk(seed: i64, cx: i64, cy: i64) -> Vec<PlacedObject> {
    let mut out = Vec::new();
    let mut used: Vec<(i64, i64)> = Vec::new();
    for def in SPECIAL_OBJECTS {
        if def.density <= 0.0 {
            continue;
        }
        let whole = def.density.floor() as i64;
        let frac = def.density - whole as f64;
        let mut count = whole;
        if frac > 0.0 && chunk_hash(seed, cx, cy, (def.id.len() as i64) * 131 + 7) < frac {
            count += 1;
        }
        for i in 0..count {
            let first_char = def.id.chars().next().unwrap_or('\0') as i64;
            let salt = first_char * 1000 + (def.id.len() as i64) * 17 + i * 977;
            let lx = (chunk_hash(seed, cx, cy, salt) * CHUNK_SIZE as f64).floor() as i64;
            let ly = (chunk_hash(seed, cx, cy, salt + 331) * CHUNK_SIZE as f64).floor() as i64;
            let x = cx * CHUNK_SIZE + lx;
            let y = cy * CHUNK_SIZE + ly;
            if used.contains(&(x, y)) {
                continue;
            }
            let biome = biome_at(seed, x, y);
            if !def.biomes.contains(&biome) {
                continue;
            }
            used.push((x, y));
            out.push(PlacedObject {
                object_id: def.id,
                x,
                y,
            });
        }
    }
    out
}

/// fishing.ts の fishingSpotAt（魚影があれば true）。
pub fn fishing_spot_at(seed: i64, x: i64, y: i64) -> bool {
    let cx = x.div_euclid(CHUNK_SIZE);
    let cy = y.div_euclid(CHUNK_SIZE);
    objects_for_chunk(seed, cx, cy)
        .iter()
        .any(|o| o.object_id == FISHING_SPOT_ID && o.x == x && o.y == y)
}

/// fishing.ts の fishingReady。
pub fn fishing_ready(caught_at: Option<i64>, now: i64) -> bool {
    match caught_at {
        None => true,
        Some(at) => now - at >= FISHING_RESPAWN_MS,
    }
}

/// fishing.ts の fishingNonce。
pub fn fishing_nonce(_caught_at: Option<i64>, now: i64) -> i64 {
    now.div_euclid(FISHING_RESPAWN_MS)
}

/// objects.ts の lootForObjectAt。戻り値: 獲得マップ（定義が無ければ None）。
pub fn loot_for_object_at(
    seed: i64,
    object_id: &str,
    x: i64,
    y: i64,
    nonce: i64,
) -> Option<HashMap<String, i64>> {
    let def = special_object_by_id(object_id)?;
    let mut h = (seed as i32)
        ^ ((x as i32).wrapping_add(101)).wrapping_mul(374761393)
        ^ ((y as i32).wrapping_add(57)).wrapping_mul(668265263)
        ^ ((nonce as i32).wrapping_add(1)).wrapping_mul(2246822519u32 as i32);
    h = (h ^ ((h as u32 >> 13) as i32)).wrapping_mul(1274126177);
    let seed2 = (h ^ ((h as u32 >> 16) as i32)) as u32;
    let mut rng = Mulberry32::new(seed2 as i32);
    let mut gained: HashMap<String, i64> = HashMap::new();
    for (item_id, min, max, chance) in def.loot {
        if rng.next() >= *chance {
            continue;
        }
        let count = min + (rng.next() * ((max - min + 1) as f64)).floor() as i64;
        if count > 0 {
            *gained.entry(item_id.to_string()).or_insert(0) += count;
        }
    }
    // 罠抽選（釣りでは使わないが原本 rollObjectLoot の消費順を保つ）
    if let Some(trap) = def.trap_chance {
        let _ = rng.next() < trap;
    }
    Some(gained)
}

/// objects.ts の parseObjectStates。
pub fn parse_object_states(entries: &[(String, serde_json::Value)]) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    for (key, raw) in entries {
        // /^-?\d+,-?\d+$/
        let valid = {
            let parts: Vec<&str> = key.split(',').collect();
            parts.len() == 2
                && parts.iter().all(|p| {
                    let t = p.strip_prefix('-').unwrap_or(p);
                    !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
                })
        };
        if !valid {
            continue;
        }
        let n = match raw {
            serde_json::Value::Number(num) => num.as_f64(),
            serde_json::Value::String(s) => s.parse::<f64>().ok(),
            _ => None,
        };
        if let Some(n) = n.filter(|n| n.is_finite() && *n > 0.0) {
            out.insert(key.clone(), n as i64);
        }
    }
    out
}

// ---------------------------------------------------------------- weather.ts
pub const WEATHER_PERIOD_SEC: i64 = 360;

/// weather.ts の weatherAt。
pub fn weather_at(unix_sec: i64) -> &'static str {
    let idx = unix_sec.div_euclid(WEATHER_PERIOD_SEC);
    let mut h = idx as i32;
    h = (h ^ ((h as u32 >> 15) as i32)).wrapping_mul(2246822519u32 as i32);
    h ^= (h as u32 >> 13) as i32;
    h = h.wrapping_mul(3266489917u32 as i32);
    h ^= (h as u32 >> 16) as i32;
    if (h as u32) as f64 / 4294967296.0 < 0.35 {
        "rain"
    } else {
        "clear"
    }
}

/// weather.ts の rollRainFishingBonus（Math.random は乱数源で代替）。
pub fn roll_rain_fishing_bonus(weather: &str) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    if weather != "rain" {
        return out;
    }
    if rand_f64() >= 0.25 {
        return out;
    }
    if rand_f64() < 0.15 {
        out.insert("pearl".to_string(), 1);
    } else {
        out.insert("raw_fish".to_string(), 1);
    }
    out
}

#[cfg(test)]
mod oracle_tests {
    use super::*;

    const SEED: i64 = 20251115;

    /// 原本 TS（mapgen.ts / maplogic.ts / objects.ts）を Node で実行した
    /// オラクル値。サーバー側の他の複製（g1/g2 mapgen）と同一の値。
    #[test]
    fn fbm_and_snow_boundary_match_oracle() {
        let fb: &[(f64, f64, i64, u32, f64)] = &[
            (1.5, 2.5, SEED, 4, 0.2901697305807223),
            (100.25, -50.75, SEED, 3, 0.4152281832839435),
            (0.1, 0.2, -1627228078, 3, 0.6970757634259227),
            (-777.75, 333.25, SEED, 2, 0.47766968866517345),
        ];
        for &(x, y, s, o, want) in fb {
            let got = fbm(x, y, s, o);
            assert!(
                (got - want).abs() < 1e-12,
                "fbm({x},{y},{s},{o}) = {got}, want {want}"
            );
        }
        let snow: &[(i64, f64)] = &[
            (0, 223.97598898714782),
            (100, 223.89206167801666),
            (256, 237.7523193598717),
            (512, 212.85543995710884),
            (768, 241.56669335455365),
            (1023, 225.74975765344607),
            (-500, 228.56397797104964),
            (3000, 219.36577166427668),
        ];
        for &(x, want) in snow {
            let got = snow_boundary_at(SEED, x);
            assert!(
                (got - want).abs() < 1e-9,
                "snowBoundaryAt({x}) = {got}, want {want}"
            );
        }
    }

    #[test]
    fn chunk_hash_and_biome_match_oracle() {
        let ch: &[(i64, i64, i64, f64)] = &[
            (0, 0, 11, 0.3089338813442737),
            (0, 0, 37, 0.6009425872471184),
            (1, -1, 23, 0.18133846926502883),
            (-3, 5, 41, 0.6168922102078795),
            (11, -16, 53, 0.008310543140396476),
            (100, 200, 7, 0.29364331625401974),
            (-1000, 999, 977, 0.12188978702761233),
        ];
        for &(cx, cy, salt, want) in ch {
            let got = chunk_hash(SEED, cx, cy, salt);
            assert!(
                (got - want).abs() < 1e-12,
                "chunkHash({cx},{cy},{salt}) = {got}, want {want}"
            );
        }
        let biomes: &[((i64, i64), &str)] = &[
            ((0, 0), "beach"),
            ((100, 100), "snowfield"),
            ((512, 480), "beach"),
            ((-300, 700), "dryland"),
            ((5000, -5000), "snowfield"),
            ((361, -508), "snowfield"),
            ((44, -459), "beach"),
            ((282, -207), "beach"),
        ];
        for &((x, y), want) in biomes {
            assert_eq!(biome_at(SEED, x, y), want, "biomeAt({x},{y})");
        }
    }

    #[test]
    #[allow(clippy::type_complexity)]
    fn objects_for_chunk_matches_oracle() {
        let cases: &[((i64, i64), &[(&str, i64, i64)])] = &[
            ((0, 0), &[("fishing_spot", 12, 3), ("driftwood", 14, 24)]),
            ((1, 0), &[("fishing_spot", 45, 12), ("driftwood", 52, 10)]),
            ((-1, 2), &[("fishing_spot", -30, 78)]),
            ((4, -3), &[]),
            (
                (10, 10),
                &[
                    ("berry_bush", 335, 341),
                    ("flower_meadow", 329, 334),
                    ("beehive", 323, 345),
                    ("ancient_pillar", 350, 336),
                ],
            ),
        ];
        for &((cx, cy), want) in cases {
            let got: Vec<(&str, i64, i64)> = objects_for_chunk(SEED, cx, cy)
                .iter()
                .map(|o| (o.object_id, o.x, o.y))
                .collect();
            assert_eq!(got, want, "objectsForChunk({cx},{cy})");
        }
    }
}
