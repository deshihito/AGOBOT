//! 地表の特殊オブジェクトの決定的配置（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/objects.ts。
//! ここでは配置と固体集合・再出現判定だけを担う（採取・採掘などの行為と
//! 描画は次バッチ）。

use std::collections::HashSet;

use crate::wb_mapgen::{biome_at, chunk_hash, BiomeId, CHUNK_SIZE, MAP_SEED};

/// 特殊オブジェクト定義（配置に必要な分のみ）。
#[allow(dead_code)]
pub struct SpecialObjectDef {
    pub id: &'static str,
    pub biomes: &'static [BiomeId],
    /// 1チャンクあたりの平均出現数。
    pub density: f64,
    /// 採取・開封後に再出現するまでの時間（ミリ秒）。0 は再出現しない。
    pub respawn_ms: f64,
    /// 移動の当たり判定を持つか。
    pub solid: bool,
    /// 表示名（採取メッセージ等）。
    pub name: &'static str,
    /// インタラクション種別（harvest/mine/open/enter/rest/search/fish）。
    pub interaction: &'static str,
    /// 必要な道具カテゴリ（"axe" / "pickaxe" 等、無ければ None）。
    pub tool: Option<&'static str>,
    /// 必要な道具ティア（鉱脈系）。
    pub min_tier: i64,
    /// 罠の確率（宝箱系）。
    pub trap_chance: f64,
}

const HOUR: f64 = 3600.0 * 1000.0;

pub const SPECIAL_OBJECTS: &[SpecialObjectDef] = &[
    SpecialObjectDef {
        id: "berry_bush",
        biomes: &["plains", "forest", "dense_forest"],
        density: 0.9,
        respawn_ms: 30.0 * 60.0 * 1000.0,
        solid: false,
        name: "木の実の茂み",
        interaction: "harvest",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "herb_patch",
        biomes: &["plains", "forest", "wetland"],
        density: 0.8,
        respawn_ms: 20.0 * 60.0 * 1000.0,
        solid: false,
        name: "薬草の群生",
        interaction: "harvest",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "mushroom_patch",
        biomes: &["forest", "dense_forest", "wetland"],
        density: 0.7,
        respawn_ms: 40.0 * 60.0 * 1000.0,
        solid: false,
        name: "キノコの群生",
        interaction: "harvest",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "flower_meadow",
        biomes: &["plains", "wetland"],
        density: 0.6,
        respawn_ms: 15.0 * 60.0 * 1000.0,
        solid: false,
        name: "花畑",
        interaction: "harvest",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "beehive",
        biomes: &["forest", "dense_forest", "plains"],
        density: 0.35,
        respawn_ms: 2.0 * HOUR,
        solid: true,
        name: "ミツバチの巣",
        interaction: "harvest",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "bird_nest",
        biomes: &["forest", "snow_forest", "plains"],
        density: 0.4,
        respawn_ms: 1.0 * HOUR,
        solid: false,
        name: "鳥の巣",
        interaction: "harvest",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "copper_vein",
        biomes: &["highland", "dryland"],
        density: 0.6,
        respawn_ms: 3.0 * HOUR,
        solid: true,
        name: "銅の鉱脈",
        interaction: "mine",
        tool: Some("pickaxe"),
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "coal_vein",
        biomes: &["highland"],
        density: 0.55,
        respawn_ms: 3.0 * HOUR,
        solid: true,
        name: "石炭の鉱脈",
        interaction: "mine",
        tool: Some("pickaxe"),
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "rare_vein",
        biomes: &["highland"],
        density: 0.18,
        respawn_ms: 6.0 * HOUR,
        solid: true,
        name: "希少な鉱脈",
        interaction: "mine",
        tool: Some("pickaxe"),
        min_tier: 2,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "crystal_cluster",
        biomes: &["highland", "snowfield"],
        density: 0.22,
        respawn_ms: 6.0 * HOUR,
        solid: true,
        name: "水晶のクラスター",
        interaction: "mine",
        tool: Some("pickaxe"),
        min_tier: 2,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "mithril_vein",
        biomes: &[],
        density: 0.0,
        respawn_ms: 6.0 * HOUR,
        solid: true,
        name: "ミスリルの鉱脈",
        interaction: "mine",
        tool: Some("pickaxe"),
        min_tier: 3,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "sulfur_vent",
        biomes: &["highland", "dryland"],
        density: 0.3,
        respawn_ms: 2.0 * HOUR,
        solid: false,
        name: "硫黄の噴気",
        interaction: "harvest",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "ruins_chest",
        biomes: &["plains", "forest", "dryland"],
        density: 0.12,
        respawn_ms: 0.0,
        solid: true,
        name: "遺跡の宝箱",
        interaction: "open",
        tool: None,
        min_tier: 0,
        trap_chance: 0.3,
    },
    SpecialObjectDef {
        id: "cave_chest",
        biomes: &["highland"],
        density: 0.1,
        respawn_ms: 0.0,
        solid: true,
        name: "洞窟の宝箱",
        interaction: "open",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "dungeon_chest",
        biomes: &["dense_forest", "snowfield", "highland"],
        density: 0.07,
        respawn_ms: 0.0,
        solid: true,
        name: "ダンジョンの宝箱",
        interaction: "open",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "hot_spring",
        biomes: &["highland", "snowfield", "forest"],
        density: 0.15,
        respawn_ms: 0.0,
        solid: false,
        name: "温泉",
        interaction: "rest",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "ancient_pillar",
        biomes: &["plains", "dryland", "snowfield"],
        density: 0.14,
        respawn_ms: 0.0,
        solid: true,
        name: "古代の石柱",
        interaction: "search",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "fallen_log",
        biomes: &["forest", "dense_forest", "snow_forest"],
        density: 0.5,
        respawn_ms: 4.0 * HOUR,
        solid: true,
        name: "倒木",
        interaction: "search",
        tool: Some("axe"),
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "fishing_spot",
        biomes: &["lake", "beach", "wetland"],
        density: 0.8,
        respawn_ms: 10.0 * 60.0 * 1000.0,
        solid: false,
        name: "魚影",
        interaction: "fish",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
    SpecialObjectDef {
        id: "driftwood",
        biomes: &["beach", "lake"],
        density: 0.5,
        respawn_ms: 1.0 * HOUR,
        solid: false,
        name: "流木",
        interaction: "search",
        tool: None,
        min_tier: 0,
        trap_chance: 0.0,
    },
];

pub fn special_object_by_id(id: &str) -> Option<&'static SpecialObjectDef> {
    SPECIAL_OBJECTS.iter().find(|o| o.id == id)
}

/// 配置済みオブジェクト。
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedObject {
    pub object_id: &'static str,
    pub x: i64,
    pub y: i64,
    pub biome: BiomeId,
}

/// チャンク内の特殊オブジェクト配置を決定的に返す（objectsForChunk）。
pub fn objects_for_chunk(seed: i64, cx: i64, cy: i64) -> Vec<PlacedObject> {
    let mut out = Vec::new();
    let mut used: HashSet<(i64, i64)> = HashSet::new();
    for def in SPECIAL_OBJECTS {
        if def.density <= 0.0 {
            continue;
        }
        let whole = def.density.floor();
        let frac = def.density - whole;
        let mut count = whole as i64;
        if frac > 0.0 && chunk_hash(seed, cx, cy, def.id.len() as i64 * 131 + 7) < frac {
            count += 1;
        }
        for i in 0..count {
            let salt = def.id.as_bytes()[0] as i64 * 1000 + def.id.len() as i64 * 17 + i * 977;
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
            used.insert((x, y));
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

/// 採取後に再出現しているか。respawnMs=0 の一回きりは常に false。
pub fn object_respawned(def: &SpecialObjectDef, harvested_at: Option<f64>, now: f64) -> bool {
    let Some(at) = harvested_at else {
        return true;
    };
    if def.respawn_ms <= 0.0 {
        return false;
    }
    now - at >= def.respawn_ms
}

/// 範囲内の固体オブジェクトのタイルキー集合（移動衝突判定用）。
pub fn surface_solid_tiles_in_rect(
    seed: i64,
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
) -> HashSet<String> {
    let mut out = HashSet::new();
    let cx0 = x0.div_euclid(CHUNK_SIZE);
    let cx1 = x1.div_euclid(CHUNK_SIZE);
    let cy0 = y0.div_euclid(CHUNK_SIZE);
    let cy1 = y1.div_euclid(CHUNK_SIZE);
    for cy in cy0..=cy1 {
        for cx in cx0..=cx1 {
            for o in objects_for_chunk(seed, cx, cy) {
                if o.x < x0 || o.x > x1 || o.y < y0 || o.y > y1 {
                    continue;
                }
                if special_object_by_id(o.object_id)
                    .map(|d| d.solid)
                    .unwrap_or(false)
                {
                    out.insert(format!("{},{}", o.x, o.y));
                }
            }
        }
    }
    out
}

/// 既定シードでの固体集合。
pub fn surface_solid_tiles(x0: i64, y0: i64, x1: i64, y1: i64) -> HashSet<String> {
    surface_solid_tiles_in_rect(MAP_SEED, x0, y0, x1, y1)
}

/// 指定タイルにある地表オブジェクト（surfaceObjectAt 相当）。
pub fn surface_object_at(seed: i64, x: i64, y: i64) -> Option<PlacedObject> {
    let cx = x.div_euclid(CHUNK_SIZE);
    let cy = y.div_euclid(CHUNK_SIZE);
    objects_for_chunk(seed, cx, cy)
        .into_iter()
        .find(|o| o.x == x && o.y == y)
}

/// 釣りスポット判定（fishingSpotAt 相当）。
pub fn fishing_spot_at(seed: i64, x: i64, y: i64) -> bool {
    surface_object_at(seed, x, y)
        .map(|o| o.object_id == "fishing_spot")
        .unwrap_or(false)
}

/// 釣りスポットの再出現判定（fishingReady 相当）。
pub fn fishing_ready(caught_at: Option<f64>, now: f64) -> bool {
    let def = special_object_by_id("fishing_spot").unwrap();
    object_respawned(def, caught_at, now)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ORACLE_SEED: i64 = 20240607;

    #[test]
    fn chunk_placement_matches_oracle() {
        let list = objects_for_chunk(ORACLE_SEED, 33, 30);
        let got: Vec<(&str, i64, i64)> = list.iter().map(|o| (o.object_id, o.x, o.y)).collect();
        assert_eq!(
            got,
            vec![
                ("berry_bush", 1076, 967),
                ("mushroom_patch", 1075, 983),
                ("fallen_log", 1083, 965),
            ]
        );
        let list = objects_for_chunk(ORACLE_SEED, 32, 32);
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].object_id, "fishing_spot");
        assert_eq!((list[0].x, list[0].y), (1029, 1026));
    }

    #[test]
    fn solid_rect_matches_oracle() {
        let mut got: Vec<String> = surface_solid_tiles_in_rect(ORACLE_SEED, 0, 0, 127, 127)
            .into_iter()
            .collect();
        got.sort();
        assert_eq!(got.len(), 10);
        assert_eq!(got[0], "103,42");
        assert_eq!(got[1], "110,27");
    }

    #[test]
    fn respawn_rules() {
        let bush = special_object_by_id("berry_bush").unwrap();
        assert!(object_respawned(bush, None, 0.0));
        assert!(!object_respawned(bush, Some(0.0), 1000.0));
        assert!(object_respawned(bush, Some(0.0), 30.0 * 60.0 * 1000.0));
        let chest = special_object_by_id("ruins_chest").unwrap();
        assert!(!object_respawned(chest, Some(0.0), 1e12));
    }
}
