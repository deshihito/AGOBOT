//! 原本 web/lib/worldbox/objects.ts の移植（特殊オブジェクト定義・決定的配置・
//! ルート・再出現）。

use std::collections::HashMap;

use serde_json::Value;

use super::mapgen::{biome_at, chunk_hash, CHUNK_SIZE};
use super::util::Rng;

pub struct LootEntry {
    pub item_id: &'static str,
    pub min: i64,
    pub max: i64,
    pub chance: f64,
}

pub struct SpecialObjectDef {
    pub id: &'static str,
    pub interaction: &'static str,
    pub biomes: &'static [&'static str],
    pub density: f64,
    pub respawn_ms: i64,
    pub solid: bool,
    pub tool: Option<&'static str>,
    pub min_tier: Option<i64>,
    pub trap_chance: Option<f64>,
    pub heal: Option<i64>,
    pub loot: &'static [LootEntry],
}

const HOUR: i64 = 3600 * 1000;

macro_rules! loot {
    ($id:literal, $min:literal, $max:literal, $chance:literal) => {
        LootEntry {
            item_id: $id,
            min: $min,
            max: $max,
            chance: $chance,
        }
    };
}

pub static SPECIAL_OBJECTS: &[SpecialObjectDef] = &[
    SpecialObjectDef {
        id: "berry_bush",
        interaction: "harvest",
        biomes: &["plains", "forest", "dense_forest"],
        density: 0.9,
        respawn_ms: 30 * 60 * 1000,
        solid: false,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[
            loot!("berry", 1, 3, 1.0),
            loot!("apple", 1, 1, 0.25),
            loot!("fiber", 1, 2, 0.5),
        ],
    },
    SpecialObjectDef {
        id: "herb_patch",
        interaction: "harvest",
        biomes: &["plains", "forest", "wetland"],
        density: 0.8,
        respawn_ms: 20 * 60 * 1000,
        solid: false,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("herb", 1, 3, 1.0), loot!("flower", 1, 2, 0.4)],
    },
    SpecialObjectDef {
        id: "mushroom_patch",
        interaction: "harvest",
        biomes: &["forest", "dense_forest", "wetland"],
        density: 0.7,
        respawn_ms: 40 * 60 * 1000,
        solid: false,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("mushroom", 1, 3, 1.0)],
    },
    SpecialObjectDef {
        id: "flower_meadow",
        interaction: "harvest",
        biomes: &["plains", "wetland"],
        density: 0.6,
        respawn_ms: 15 * 60 * 1000,
        solid: false,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("flower", 2, 4, 1.0), loot!("fiber", 1, 2, 0.5)],
    },
    SpecialObjectDef {
        id: "beehive",
        interaction: "harvest",
        biomes: &["forest", "dense_forest", "plains"],
        density: 0.35,
        respawn_ms: 2 * HOUR,
        solid: true,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("honey", 1, 2, 1.0), loot!("beeswax", 1, 1, 0.6)],
    },
    SpecialObjectDef {
        id: "bird_nest",
        interaction: "harvest",
        biomes: &["forest", "snow_forest", "plains"],
        density: 0.4,
        respawn_ms: HOUR,
        solid: false,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("egg", 1, 2, 0.9), loot!("feather", 1, 3, 1.0)],
    },
    SpecialObjectDef {
        id: "copper_vein",
        interaction: "mine",
        biomes: &["highland", "dryland"],
        density: 0.6,
        respawn_ms: 3 * HOUR,
        solid: true,
        tool: Some("pickaxe"),
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("copper_ore", 2, 4, 1.0), loot!("stone", 1, 2, 0.6)],
    },
    SpecialObjectDef {
        id: "coal_vein",
        interaction: "mine",
        biomes: &["highland"],
        density: 0.55,
        respawn_ms: 3 * HOUR,
        solid: true,
        tool: Some("pickaxe"),
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("coal", 2, 4, 1.0), loot!("flint", 1, 1, 0.3)],
    },
    SpecialObjectDef {
        id: "rare_vein",
        interaction: "mine",
        biomes: &["highland"],
        density: 0.18,
        respawn_ms: 6 * HOUR,
        solid: true,
        tool: Some("pickaxe"),
        min_tier: Some(2),
        trap_chance: None,
        heal: None,
        loot: &[
            loot!("gold_ore", 1, 3, 1.0),
            loot!("ruby", 1, 1, 0.22),
            loot!("sapphire", 1, 1, 0.22),
            loot!("emerald", 1, 1, 0.15),
            loot!("diamond", 1, 1, 0.1),
        ],
    },
    SpecialObjectDef {
        id: "crystal_cluster",
        interaction: "mine",
        biomes: &["highland", "snowfield"],
        density: 0.22,
        respawn_ms: 6 * HOUR,
        solid: true,
        tool: Some("pickaxe"),
        min_tier: Some(2),
        trap_chance: None,
        heal: None,
        loot: &[
            loot!("crystal_block", 1, 1, 0.5),
            loot!("diamond", 1, 1, 0.18),
            loot!("star_shard", 1, 1, 0.08),
        ],
    },
    SpecialObjectDef {
        id: "mithril_vein",
        interaction: "mine",
        biomes: &[],
        density: 0.0,
        respawn_ms: 6 * HOUR,
        solid: true,
        tool: Some("pickaxe"),
        min_tier: Some(3),
        trap_chance: None,
        heal: None,
        loot: &[loot!("mithril", 1, 2, 1.0), loot!("diamond", 1, 1, 0.12)],
    },
    SpecialObjectDef {
        id: "sulfur_vent",
        interaction: "harvest",
        biomes: &["highland", "dryland"],
        density: 0.3,
        respawn_ms: 2 * HOUR,
        solid: false,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("sulfur", 1, 3, 1.0)],
    },
    SpecialObjectDef {
        id: "ruins_chest",
        interaction: "open",
        biomes: &["plains", "forest", "dryland"],
        density: 0.12,
        respawn_ms: 0,
        solid: true,
        tool: None,
        min_tier: None,
        trap_chance: Some(0.3),
        heal: None,
        loot: &[
            loot!("ancient_coin", 1, 2, 0.9),
            loot!("ancient_relic", 1, 1, 0.25),
            loot!("gold_ingot", 1, 2, 0.5),
            loot!("star_map", 1, 1, 0.2),
        ],
    },
    SpecialObjectDef {
        id: "cave_chest",
        interaction: "open",
        biomes: &["highland"],
        density: 0.1,
        respawn_ms: 0,
        solid: true,
        tool: None,
        min_tier: None,
        trap_chance: Some(0.2),
        heal: None,
        loot: &[
            loot!("gold_ore", 2, 4, 0.9),
            loot!("emerald", 1, 1, 0.3),
            loot!("golden_key", 1, 1, 0.15),
        ],
    },
    SpecialObjectDef {
        id: "dungeon_chest",
        interaction: "open",
        biomes: &["dense_forest", "snowfield", "highland"],
        density: 0.07,
        respawn_ms: 0,
        solid: true,
        tool: None,
        min_tier: None,
        trap_chance: Some(0.4),
        heal: None,
        loot: &[
            loot!("ancient_relic", 1, 1, 0.5),
            loot!("dragon_scale", 1, 1, 0.3),
            loot!("ghost_tear", 1, 2, 0.4),
            loot!("mithril", 1, 2, 0.45),
        ],
    },
    SpecialObjectDef {
        id: "hot_spring",
        interaction: "rest",
        biomes: &["highland", "snowfield", "forest"],
        density: 0.15,
        respawn_ms: 0,
        solid: false,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: Some(50),
        loot: &[loot!("salt", 1, 2, 0.4)],
    },
    SpecialObjectDef {
        id: "ancient_pillar",
        interaction: "search",
        biomes: &["plains", "dryland", "snowfield"],
        density: 0.14,
        respawn_ms: 0,
        solid: true,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[
            loot!("ancient_coin", 1, 1, 0.5),
            loot!("star_shard", 1, 1, 0.1),
        ],
    },
    SpecialObjectDef {
        id: "fallen_log",
        interaction: "search",
        biomes: &["forest", "dense_forest", "snow_forest"],
        density: 0.5,
        respawn_ms: 4 * HOUR,
        solid: true,
        tool: Some("axe"),
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("wood", 2, 4, 1.0), loot!("mushroom", 1, 2, 0.45)],
    },
    SpecialObjectDef {
        id: "fishing_spot",
        interaction: "fish",
        biomes: &["lake", "beach", "wetland"],
        density: 0.8,
        respawn_ms: 10 * 60 * 1000,
        solid: false,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[
            loot!("fish", 1, 2, 1.0),
            loot!("pearl", 1, 1, 0.12),
            loot!("salt", 1, 2, 0.3),
        ],
    },
    SpecialObjectDef {
        id: "driftwood",
        interaction: "search",
        biomes: &["beach", "lake"],
        density: 0.5,
        respawn_ms: HOUR,
        solid: false,
        tool: None,
        min_tier: None,
        trap_chance: None,
        heal: None,
        loot: &[loot!("wood", 1, 3, 1.0), loot!("rope", 1, 1, 0.15)],
    },
];

/// 原本 specialObjectById。
pub fn special_object_by_id(id: &str) -> Option<&'static SpecialObjectDef> {
    SPECIAL_OBJECTS.iter().find(|o| o.id == id)
}

#[derive(Debug, Clone, PartialEq)]
pub struct PlacedObject {
    pub object_id: &'static str,
    pub x: i64,
    pub y: i64,
    pub biome: &'static str,
}

/// 原本 objectsForChunk。
pub fn objects_for_chunk(seed: i64, cx: i64, cy: i64) -> Vec<PlacedObject> {
    let mut out = Vec::new();
    let mut used: std::collections::HashSet<String> = std::collections::HashSet::new();
    for def in SPECIAL_OBJECTS {
        if def.density <= 0.0 {
            continue;
        }
        let whole = def.density.floor() as i64;
        let frac = def.density - whole as f64;
        let mut count = whole;
        if frac > 0.0 && chunk_hash(seed, cx, cy, def.id.len() as i64 * 131 + 7) < frac {
            count += 1;
        }
        for i in 0..count {
            let salt =
                def.id.chars().next().unwrap() as i64 * 1000 + def.id.len() as i64 * 17 + i * 977;
            let lx = (chunk_hash(seed, cx, cy, salt) * CHUNK_SIZE as f64).floor() as i64;
            let ly = (chunk_hash(seed, cx, cy, salt + 331) * CHUNK_SIZE as f64).floor() as i64;
            let x = cx * CHUNK_SIZE + lx;
            let y = cy * CHUNK_SIZE + ly;
            let key = format!("{x},{y}");
            if used.contains(&key) {
                continue;
            }
            let biome = biome_at(seed, x, y);
            if !def.biomes.contains(&biome) {
                continue;
            }
            used.insert(key);
            out.push(PlacedObject {
                object_id: def.id,
                x,
                y,
                biome,
            });
        }
    }
    out
}

/// 原本 rollObjectLoot の戻り値。
pub struct LootResult {
    pub gained: HashMap<String, i64>,
    pub trapped: bool,
}

/// 原本 rollObjectLoot。
pub fn roll_object_loot(def: &SpecialObjectDef, rng: &mut Rng) -> LootResult {
    let mut gained: HashMap<String, i64> = HashMap::new();
    for entry in def.loot {
        if rng.next_f64() >= entry.chance {
            continue;
        }
        let count =
            entry.min + (rng.next_f64() * (entry.max - entry.min + 1) as f64).floor() as i64;
        if count > 0 {
            *gained.entry(entry.item_id.to_string()).or_insert(0) += count;
        }
    }
    let trapped = def.trap_chance.map(|c| rng.next_f64() < c).unwrap_or(false);
    LootResult { gained, trapped }
}

/// 原本 objectRespawned。
pub fn object_respawned(def: &SpecialObjectDef, harvested_at: Option<i64>, now: i64) -> bool {
    let Some(at) = harvested_at else { return true };
    if def.respawn_ms <= 0 {
        return false;
    }
    now - at >= def.respawn_ms
}

/// 原本 surfaceObjectAt。
pub fn surface_object_at(seed: i64, x: i64, y: i64) -> Option<PlacedObject> {
    let cx = (x as f64 / CHUNK_SIZE as f64).floor() as i64;
    let cy = (y as f64 / CHUNK_SIZE as f64).floor() as i64;
    objects_for_chunk(seed, cx, cy)
        .into_iter()
        .find(|o| o.x == x && o.y == y)
}

/// 原本 parseObjectStates。
pub fn parse_object_states(rows: &[(String, Value)]) -> HashMap<String, i64> {
    let mut out = HashMap::new();
    for (key, raw) in rows {
        let valid = {
            let Some((a, b)) = key.split_once(',') else {
                continue;
            };
            let ok = |s: &str| {
                let t = s.strip_prefix('-').unwrap_or(s);
                !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
            };
            ok(a) && ok(b) && !b.contains(',')
        };
        if !valid {
            continue;
        }
        let n = match raw {
            Value::Number(n) => n.as_f64(),
            Value::String(s) => s.parse::<f64>().ok(),
            _ => None,
        };
        if let Some(n) = n {
            if n.is_finite() && n > 0.0 {
                out.insert(key.clone(), n as i64);
            }
        }
    }
    out
}

/// gained を JSON オブジェクト（挿入順は原本のロール順）へ変換する補助。
pub fn gained_to_value(gained: &HashMap<String, i64>, def: &SpecialObjectDef) -> Value {
    let mut m = serde_json::Map::new();
    for entry in def.loot {
        if let Some(n) = gained.get(entry.item_id) {
            m.insert(entry.item_id.to_string(), serde_json::json!(n));
        }
    }
    // 定義外のキーがあれば後ろに足す
    for (k, n) in gained {
        if !m.contains_key(k) {
            m.insert(k.clone(), serde_json::json!(n));
        }
    }
    Value::Object(m)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weblib::worldbox::g2::mapgen::MAP_SEED;

    #[test]
    fn surface_object_deterministic() {
        let a = objects_for_chunk(MAP_SEED as i64, 0, 0);
        let b = objects_for_chunk(MAP_SEED as i64, 0, 0);
        assert_eq!(a, b);
        if let Some(o) = a.first() {
            let found = surface_object_at(MAP_SEED as i64, o.x, o.y);
            assert!(found.is_some());
        }
    }

    /// 原本 TS（objects.ts）を Node で実行したオラクル値（id, x, y の列）。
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
            let got: Vec<(&str, i64, i64)> = objects_for_chunk(MAP_SEED as i64, cx, cy)
                .iter()
                .map(|o| (o.object_id, o.x, o.y))
                .collect();
            assert_eq!(got, want, "objectsForChunk({cx},{cy})");
        }
    }
}
