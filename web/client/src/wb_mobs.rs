//! WORLD BOX のモブ定義・行動・フィールド戦闘（純粋ロジック、DOM 非依存）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/mobs.ts（328 行）/
//! mob-behavior.ts（418 行）/ combat.ts（421 行）を完全移植。
//! 定義表（MOBS / MOB_SPRITE / MOB_LOCOMOTION / PATTERN_DEF /
//! MOB_PATTERNS）は原本 TS から機械抽出して生成した（手転記なし）。
//! 配置はチャンク単位で決定的。HP と死亡だけをサーバー状態として持ち、
//! 行動（移動様式・状態機械・敵対パターン）は見た目だけを担う。

use std::collections::{HashMap, HashSet};

use serde_json::Value;

use crate::wb_items::item_by_id;
use crate::wb_mapgen::{biome_at, chunk_hash, BiomeId, CHUNK_SIZE, MAP_SEED};

/** 1チャンクに置く小型〜中型モブの合計上限。 */
pub const MOB_CHUNK_CAP: usize = 4;
/** 同一チャンク内のモブのアンカー間最短距離（チェビシェフ、タイル）。 */
pub const MOB_MIN_ANCHOR_DISTANCE: i64 = 5;
/** ワールドスポーン地点からこの半径（チェビシェフ、タイル）以内にはモブを置かない。 */
pub const MOB_SPAWN_EXCLUSION_RADIUS: i64 = 6;
/** スポーン基準タイル = 原点（0,0）。 */
pub const WORLD_SPAWN_TILE: (i64, i64) = (0, 0);

/// そのタイルがワールドスポーンの除外半径内か。
pub fn is_near_world_spawn(x: i64, y: i64) -> bool {
    (x - WORLD_SPAWN_TILE.0)
        .abs()
        .max((y - WORLD_SPAWN_TILE.1).abs())
        <= MOB_SPAWN_EXCLUSION_RADIUS
}

/// モブサイズの下限・上限（マス）。
pub const MOB_SIZE_MIN: i64 = 1;
pub const MOB_SIZE_MAX: i64 = 20;
/// このサイズ以上は「大型」: 密度配置ではなくスーパーセル配置にする。
pub const LARGE_MOB_SIZE: i64 = 4;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MobSizeClass {
    Small,
    Medium,
    Large,
    Huge,
    Colossal,
}

impl MobSizeClass {
    pub fn as_str(&self) -> &'static str {
        match self {
            MobSizeClass::Small => "small",
            MobSizeClass::Medium => "medium",
            MobSizeClass::Large => "large",
            MobSizeClass::Huge => "huge",
            MobSizeClass::Colossal => "colossal",
        }
    }
}

pub struct MobSizeClassDef {
    pub id: MobSizeClass,
    pub name: &'static str,
    pub min: i64,
    pub max: i64,
}

pub static MOB_SIZE_CLASSES: &[MobSizeClassDef] = &[
    MobSizeClassDef {
        id: MobSizeClass::Small,
        name: "小型",
        min: 1,
        max: 1,
    },
    MobSizeClassDef {
        id: MobSizeClass::Medium,
        name: "中型",
        min: 2,
        max: 3,
    },
    MobSizeClassDef {
        id: MobSizeClass::Large,
        name: "大型",
        min: 4,
        max: 6,
    },
    MobSizeClassDef {
        id: MobSizeClass::Huge,
        name: "巨大",
        min: 7,
        max: 12,
    },
    MobSizeClassDef {
        id: MobSizeClass::Colossal,
        name: "超巨大",
        min: 13,
        max: 20,
    },
];

/// サイズ（1〜20）からサイズ帯を返す。範囲外は None。
pub fn mob_size_class(size: i64) -> Option<MobSizeClass> {
    MOB_SIZE_CLASSES
        .iter()
        .find(|c| size >= c.min && size <= c.max)
        .map(|c| c.id)
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct FootprintBounds {
    pub min_x: i64,
    pub min_y: i64,
    pub max_x: i64,
    pub max_y: i64,
}

/// 占有範囲（アンカー中心）。size×size マスを返す。
pub fn mob_footprint_bounds(size: i64, x: i64, y: i64) -> FootprintBounds {
    let left = x - size / 2;
    let top = y - size / 2;
    FootprintBounds {
        min_x: left,
        min_y: top,
        max_x: left + size - 1,
        max_y: top + size - 1,
    }
}

/// そのタイルがモブの占有範囲内か。
pub fn mob_occupies_tile(size: i64, x: i64, y: i64, tx: i64, ty: i64) -> bool {
    let b = mob_footprint_bounds(size, x, y);
    tx >= b.min_x && tx <= b.max_x && ty >= b.min_y && ty <= b.max_y
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MobTemperament {
    Passive,
    Neutral,
    Hostile,
}

impl MobTemperament {
    pub fn as_str(&self) -> &'static str {
        match self {
            MobTemperament::Passive => "passive",
            MobTemperament::Neutral => "neutral",
            MobTemperament::Hostile => "hostile",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LootEntry {
    pub item_id: &'static str,
    pub min: i64,
    pub max: i64,
    pub chance: f64,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct MobDef {
    pub id: &'static str,
    pub name: &'static str,
    pub temperament: MobTemperament,
    /// 占有サイズ（1〜20 マス、四方）。
    pub size: i64,
    pub hp: i64,
    /// 攻撃力の目安（戦闘実装側の基礎値）。
    pub attack: i64,
    pub biomes: &'static [BiomeId],
    /// 出現時間帯: "day" | "night" | "any"。
    pub time: &'static str,
    /// 1チャンクあたりの平均出現数（size<4 のモブのみ使う）。
    pub density: f64,
    /// 大型（size>=4）の出現確率（担当スーパーセルに候補が置かれた場合）。
    pub region_chance: Option<f64>,
    /// ダンジョン系の別枠マップ専用か: "cave" | "dungeon" | "ruins"。
    pub instance_only: Option<&'static str>,
    pub loot: &'static [LootEntry],
}

pub static MOBS: &[MobDef] = &[
    MobDef {
        id: "mouse",
        name: "ネズミ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 3,
        attack: 0,
        biomes: &["plains", "forest"],
        time: "any",
        density: 0.6,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "fiber",
                min: 1,
                max: 1,
                chance: 0.5,
            },
            LootEntry {
                item_id: "string",
                min: 1,
                max: 1,
                chance: 0.3,
            },
        ],
    },
    MobDef {
        id: "chicken",
        name: "ニワトリ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 6,
        attack: 0,
        biomes: &["plains", "forest"],
        time: "day",
        density: 0.7,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "egg",
                min: 1,
                max: 1,
                chance: 0.6,
            },
            LootEntry {
                item_id: "feather",
                min: 1,
                max: 2,
                chance: 1.0,
            },
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 1,
                chance: 0.8,
            },
        ],
    },
    MobDef {
        id: "rabbit",
        name: "ウサギ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 4,
        attack: 0,
        biomes: &["plains", "forest", "snowfield"],
        time: "any",
        density: 0.6,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 1,
                chance: 0.7,
            },
            LootEntry {
                item_id: "feather",
                min: 1,
                max: 1,
                chance: 0.3,
            },
        ],
    },
    MobDef {
        id: "frog",
        name: "カエル",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 4,
        attack: 0,
        biomes: &["wetland", "lake"],
        time: "any",
        density: 0.6,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "fish",
            min: 1,
            max: 1,
            chance: 0.3,
        }],
    },
    MobDef {
        id: "crab",
        name: "カニ",
        temperament: MobTemperament::Neutral,
        size: 1,
        hp: 7,
        attack: 2,
        biomes: &["beach", "lake"],
        time: "any",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 1,
                chance: 0.9,
            },
            LootEntry {
                item_id: "fish",
                min: 1,
                max: 1,
                chance: 0.4,
            },
        ],
    },
    MobDef {
        id: "bee",
        name: "ミツバチ",
        temperament: MobTemperament::Neutral,
        size: 1,
        hp: 5,
        attack: 2,
        biomes: &["forest", "plains"],
        time: "day",
        density: 0.4,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "honey",
            min: 1,
            max: 1,
            chance: 0.7,
        }],
    },
    MobDef {
        id: "slime",
        name: "スライム",
        temperament: MobTemperament::Hostile,
        size: 1,
        hp: 10,
        attack: 3,
        biomes: &["wetland", "plains", "forest"],
        time: "any",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "slime",
                min: 1,
                max: 2,
                chance: 1.0,
            },
            LootEntry {
                item_id: "slime_core",
                min: 1,
                max: 1,
                chance: 0.2,
            },
        ],
    },
    MobDef {
        id: "cave_bat",
        name: "洞窟コウモリ",
        temperament: MobTemperament::Neutral,
        size: 1,
        hp: 6,
        attack: 2,
        biomes: &["highland"],
        time: "any",
        density: 0.4,
        region_chance: None,
        instance_only: Some("cave"),
        loot: &[
            LootEntry {
                item_id: "feather",
                min: 1,
                max: 1,
                chance: 0.5,
            },
            LootEntry {
                item_id: "sulfur",
                min: 1,
                max: 1,
                chance: 0.25,
            },
        ],
    },
    MobDef {
        id: "cat",
        name: "ネコ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 5,
        attack: 0,
        biomes: &["plains", "forest"],
        time: "any",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "string",
                min: 1,
                max: 1,
                chance: 0.4,
            },
            LootEntry {
                item_id: "fish",
                min: 1,
                max: 1,
                chance: 0.2,
            },
        ],
    },
    MobDef {
        id: "dog",
        name: "イヌ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 7,
        attack: 0,
        biomes: &["plains"],
        time: "any",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "bone",
                min: 1,
                max: 1,
                chance: 0.4,
            },
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 1,
                chance: 0.5,
            },
        ],
    },
    MobDef {
        id: "duck",
        name: "アヒル",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 5,
        attack: 0,
        biomes: &["lake", "beach"],
        time: "any",
        density: 0.6,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "feather",
                min: 1,
                max: 2,
                chance: 1.0,
            },
            LootEntry {
                item_id: "egg",
                min: 1,
                max: 1,
                chance: 0.5,
            },
        ],
    },
    MobDef {
        id: "fox",
        name: "キツネ",
        temperament: MobTemperament::Neutral,
        size: 1,
        hp: 8,
        attack: 3,
        biomes: &["forest", "dense_forest"],
        time: "any",
        density: 0.35,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 1,
                chance: 0.8,
            },
            LootEntry {
                item_id: "leather",
                min: 1,
                max: 1,
                chance: 0.5,
            },
        ],
    },
    MobDef {
        id: "tanuki",
        name: "タヌキ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 7,
        attack: 0,
        biomes: &["forest"],
        time: "any",
        density: 0.4,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 1,
                chance: 0.7,
            },
            LootEntry {
                item_id: "leather",
                min: 1,
                max: 1,
                chance: 0.4,
            },
        ],
    },
    MobDef {
        id: "bird_blue",
        name: "アオトリ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 3,
        attack: 0,
        biomes: &["forest", "plains"],
        time: "day",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "feather",
            min: 1,
            max: 2,
            chance: 1.0,
        }],
    },
    MobDef {
        id: "crow",
        name: "カラス",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 4,
        attack: 0,
        biomes: &["plains", "forest", "highland"],
        time: "day",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "feather",
            min: 1,
            max: 2,
            chance: 1.0,
        }],
    },
    MobDef {
        id: "owl",
        name: "フクロウ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 5,
        attack: 0,
        biomes: &["forest", "dense_forest"],
        time: "night",
        density: 0.35,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "feather",
            min: 1,
            max: 2,
            chance: 1.0,
        }],
    },
    MobDef {
        id: "penguin",
        name: "ペンギン",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 6,
        attack: 0,
        biomes: &["snowfield", "beach"],
        time: "any",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "feather",
                min: 1,
                max: 1,
                chance: 0.8,
            },
            LootEntry {
                item_id: "fish",
                min: 1,
                max: 1,
                chance: 0.5,
            },
        ],
    },
    MobDef {
        id: "butterfly",
        name: "チョウ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 2,
        attack: 0,
        biomes: &["plains", "forest"],
        time: "day",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "fiber",
            min: 1,
            max: 1,
            chance: 0.3,
        }],
    },
    MobDef {
        id: "ladybug",
        name: "テントウムシ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 3,
        attack: 0,
        biomes: &["plains"],
        time: "day",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "herb",
            min: 1,
            max: 1,
            chance: 0.3,
        }],
    },
    MobDef {
        id: "snail",
        name: "カタツムリ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 4,
        attack: 0,
        biomes: &["wetland", "forest"],
        time: "any",
        density: 0.4,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "slime",
            min: 1,
            max: 1,
            chance: 0.4,
        }],
    },
    MobDef {
        id: "fish_blue",
        name: "アオウオ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 4,
        attack: 0,
        biomes: &["lake"],
        time: "any",
        density: 0.6,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "fish",
            min: 1,
            max: 2,
            chance: 1.0,
        }],
    },
    MobDef {
        id: "fish_orange",
        name: "アカウオ",
        temperament: MobTemperament::Passive,
        size: 1,
        hp: 4,
        attack: 0,
        biomes: &["lake"],
        time: "any",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "fish",
                min: 1,
                max: 2,
                chance: 1.0,
            },
            LootEntry {
                item_id: "pearl",
                min: 1,
                max: 1,
                chance: 0.15,
            },
        ],
    },
    MobDef {
        id: "jellyfish",
        name: "クラゲ",
        temperament: MobTemperament::Hostile,
        size: 1,
        hp: 8,
        attack: 4,
        biomes: &["lake"],
        time: "any",
        density: 0.4,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "slime",
                min: 1,
                max: 1,
                chance: 0.6,
            },
            LootEntry {
                item_id: "fish",
                min: 1,
                max: 1,
                chance: 0.3,
            },
        ],
    },
    MobDef {
        id: "mushroom",
        name: "キノコモブ",
        temperament: MobTemperament::Neutral,
        size: 1,
        hp: 9,
        attack: 3,
        biomes: &["forest", "dense_forest"],
        time: "any",
        density: 0.35,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "mushroom",
                min: 1,
                max: 2,
                chance: 1.0,
            },
            LootEntry {
                item_id: "herb",
                min: 1,
                max: 1,
                chance: 0.4,
            },
        ],
    },
    MobDef {
        id: "pig",
        name: "ブタ",
        temperament: MobTemperament::Passive,
        size: 2,
        hp: 12,
        attack: 0,
        biomes: &["plains", "forest"],
        time: "any",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "raw_meat",
            min: 1,
            max: 3,
            chance: 1.0,
        }],
    },
    MobDef {
        id: "sheep",
        name: "ヒツジ",
        temperament: MobTemperament::Passive,
        size: 2,
        hp: 10,
        attack: 0,
        biomes: &["plains"],
        time: "day",
        density: 0.5,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "cloth",
                min: 1,
                max: 2,
                chance: 1.0,
            },
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 1,
                chance: 0.7,
            },
        ],
    },
    MobDef {
        id: "cow",
        name: "ウシ",
        temperament: MobTemperament::Passive,
        size: 2,
        hp: 14,
        attack: 0,
        biomes: &["plains"],
        time: "day",
        density: 0.4,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "milk",
                min: 1,
                max: 2,
                chance: 0.9,
            },
            LootEntry {
                item_id: "leather",
                min: 1,
                max: 2,
                chance: 1.0,
            },
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 2,
                chance: 0.8,
            },
        ],
    },
    MobDef {
        id: "deer",
        name: "シカ",
        temperament: MobTemperament::Passive,
        size: 2,
        hp: 12,
        attack: 0,
        biomes: &["plains", "forest", "dense_forest"],
        time: "day",
        density: 0.45,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 2,
                chance: 1.0,
            },
            LootEntry {
                item_id: "leather",
                min: 1,
                max: 1,
                chance: 0.7,
            },
        ],
    },
    MobDef {
        id: "horse",
        name: "ウマ",
        temperament: MobTemperament::Passive,
        size: 2,
        hp: 18,
        attack: 0,
        biomes: &["plains"],
        time: "day",
        density: 0.3,
        region_chance: None,
        instance_only: None,
        loot: &[LootEntry {
            item_id: "leather",
            min: 1,
            max: 2,
            chance: 1.0,
        }],
    },
    MobDef {
        id: "boar",
        name: "イノシシ",
        temperament: MobTemperament::Neutral,
        size: 2,
        hp: 16,
        attack: 4,
        biomes: &["forest", "dense_forest"],
        time: "any",
        density: 0.35,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "raw_meat",
                min: 2,
                max: 3,
                chance: 1.0,
            },
            LootEntry {
                item_id: "leather",
                min: 1,
                max: 1,
                chance: 0.6,
            },
        ],
    },
    MobDef {
        id: "wolf",
        name: "オオカミ",
        temperament: MobTemperament::Hostile,
        size: 2,
        hp: 18,
        attack: 6,
        biomes: &["forest", "dense_forest", "snow_forest"],
        time: "night",
        density: 0.35,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "wolf_fang",
                min: 1,
                max: 1,
                chance: 0.5,
            },
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 2,
                chance: 0.9,
            },
            LootEntry {
                item_id: "leather",
                min: 1,
                max: 1,
                chance: 0.5,
            },
        ],
    },
    MobDef {
        id: "spider",
        name: "クモ",
        temperament: MobTemperament::Hostile,
        size: 2,
        hp: 12,
        attack: 5,
        biomes: &["dense_forest"],
        time: "night",
        density: 0.3,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "string",
                min: 1,
                max: 3,
                chance: 1.0,
            },
            LootEntry {
                item_id: "silk",
                min: 1,
                max: 1,
                chance: 0.35,
            },
        ],
    },
    MobDef {
        id: "skeleton",
        name: "スケルトン",
        temperament: MobTemperament::Hostile,
        size: 2,
        hp: 20,
        attack: 7,
        biomes: &["snowfield", "highland"],
        time: "night",
        density: 0.25,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "bone",
                min: 1,
                max: 3,
                chance: 1.0,
            },
            LootEntry {
                item_id: "flint",
                min: 1,
                max: 1,
                chance: 0.3,
            },
        ],
    },
    MobDef {
        id: "ghost",
        name: "ユウレイ",
        temperament: MobTemperament::Hostile,
        size: 2,
        hp: 24,
        attack: 8,
        biomes: &["dense_forest"],
        time: "night",
        density: 0.15,
        region_chance: None,
        instance_only: Some("dungeon"),
        loot: &[
            LootEntry {
                item_id: "ghost_tear",
                min: 1,
                max: 1,
                chance: 0.45,
            },
            LootEntry {
                item_id: "star_shard",
                min: 1,
                max: 1,
                chance: 0.1,
            },
        ],
    },
    MobDef {
        id: "bear",
        name: "クマ",
        temperament: MobTemperament::Neutral,
        size: 3,
        hp: 45,
        attack: 9,
        biomes: &["forest", "dense_forest", "snow_forest"],
        time: "any",
        density: 0.2,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "raw_meat",
                min: 2,
                max: 4,
                chance: 1.0,
            },
            LootEntry {
                item_id: "leather",
                min: 1,
                max: 2,
                chance: 0.9,
            },
            LootEntry {
                item_id: "honey",
                min: 1,
                max: 1,
                chance: 0.3,
            },
        ],
    },
    MobDef {
        id: "golem",
        name: "ゴーレム",
        temperament: MobTemperament::Hostile,
        size: 3,
        hp: 60,
        attack: 10,
        biomes: &["highland"],
        time: "any",
        density: 0.18,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "stone",
                min: 3,
                max: 6,
                chance: 1.0,
            },
            LootEntry {
                item_id: "iron_ore",
                min: 1,
                max: 3,
                chance: 0.8,
            },
            LootEntry {
                item_id: "copper_ore",
                min: 1,
                max: 3,
                chance: 0.6,
            },
        ],
    },
    MobDef {
        id: "goat",
        name: "ヤギ",
        temperament: MobTemperament::Neutral,
        size: 2,
        hp: 11,
        attack: 3,
        biomes: &["plains", "highland"],
        time: "any",
        density: 0.4,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 2,
                chance: 1.0,
            },
            LootEntry {
                item_id: "leather",
                min: 1,
                max: 1,
                chance: 0.6,
            },
            LootEntry {
                item_id: "milk",
                min: 1,
                max: 1,
                chance: 0.4,
            },
        ],
    },
    MobDef {
        id: "octopus",
        name: "タコ",
        temperament: MobTemperament::Neutral,
        size: 2,
        hp: 14,
        attack: 4,
        biomes: &["lake"],
        time: "any",
        density: 0.3,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 2,
                chance: 0.9,
            },
            LootEntry {
                item_id: "fish",
                min: 1,
                max: 1,
                chance: 0.5,
            },
        ],
    },
    MobDef {
        id: "werewolf",
        name: "ワーウルフ",
        temperament: MobTemperament::Hostile,
        size: 2,
        hp: 26,
        attack: 8,
        biomes: &["forest", "dense_forest", "snow_forest"],
        time: "night",
        density: 0.2,
        region_chance: None,
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "wolf_fang",
                min: 1,
                max: 2,
                chance: 0.7,
            },
            LootEntry {
                item_id: "leather",
                min: 1,
                max: 2,
                chance: 0.8,
            },
            LootEntry {
                item_id: "raw_meat",
                min: 1,
                max: 2,
                chance: 0.9,
            },
        ],
    },
    MobDef {
        id: "treant",
        name: "トレント",
        temperament: MobTemperament::Neutral,
        size: 4,
        hp: 80,
        attack: 12,
        biomes: &["dense_forest", "forest"],
        time: "any",
        density: 0.0,
        region_chance: Some(0.35),
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "wood",
                min: 5,
                max: 10,
                chance: 1.0,
            },
            LootEntry {
                item_id: "herb",
                min: 2,
                max: 4,
                chance: 0.8,
            },
            LootEntry {
                item_id: "star_shard",
                min: 1,
                max: 1,
                chance: 0.1,
            },
        ],
    },
    MobDef {
        id: "ogre",
        name: "オーガ",
        temperament: MobTemperament::Hostile,
        size: 4,
        hp: 90,
        attack: 13,
        biomes: &["highland"],
        time: "any",
        density: 0.0,
        region_chance: Some(0.3),
        instance_only: Some("dungeon"),
        loot: &[
            LootEntry {
                item_id: "gold_ore",
                min: 2,
                max: 4,
                chance: 0.9,
            },
            LootEntry {
                item_id: "leather",
                min: 2,
                max: 3,
                chance: 1.0,
            },
        ],
    },
    MobDef {
        id: "dungeon_dragon",
        name: "ダンジョンの竜",
        temperament: MobTemperament::Hostile,
        size: 5,
        hp: 120,
        attack: 16,
        biomes: &["highland"],
        time: "any",
        density: 0.0,
        region_chance: Some(0.25),
        instance_only: Some("dungeon"),
        loot: &[
            LootEntry {
                item_id: "dragon_scale",
                min: 1,
                max: 3,
                chance: 1.0,
            },
            LootEntry {
                item_id: "ancient_relic",
                min: 1,
                max: 1,
                chance: 0.5,
            },
        ],
    },
    MobDef {
        id: "sea_serpent",
        name: "ウミヘビ",
        temperament: MobTemperament::Hostile,
        size: 6,
        hp: 110,
        attack: 14,
        biomes: &["lake"],
        time: "any",
        density: 0.0,
        region_chance: Some(0.3),
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "fish",
                min: 3,
                max: 6,
                chance: 1.0,
            },
            LootEntry {
                item_id: "pearl",
                min: 1,
                max: 3,
                chance: 0.8,
            },
            LootEntry {
                item_id: "dragon_scale",
                min: 1,
                max: 1,
                chance: 0.25,
            },
        ],
    },
    MobDef {
        id: "spider_queen",
        name: "クモの女王",
        temperament: MobTemperament::Hostile,
        size: 6,
        hp: 105,
        attack: 15,
        biomes: &["dense_forest"],
        time: "night",
        density: 0.0,
        region_chance: Some(0.3),
        instance_only: Some("dungeon"),
        loot: &[
            LootEntry {
                item_id: "silk",
                min: 3,
                max: 6,
                chance: 1.0,
            },
            LootEntry {
                item_id: "slime_core",
                min: 1,
                max: 1,
                chance: 0.3,
            },
            LootEntry {
                item_id: "ghost_tear",
                min: 1,
                max: 1,
                chance: 0.3,
            },
        ],
    },
    MobDef {
        id: "giant_golem",
        name: "巨大ゴーレム",
        temperament: MobTemperament::Hostile,
        size: 8,
        hp: 220,
        attack: 20,
        biomes: &["highland"],
        time: "any",
        density: 0.0,
        region_chance: Some(0.22),
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "stone",
                min: 10,
                max: 20,
                chance: 1.0,
            },
            LootEntry {
                item_id: "iron_ore",
                min: 4,
                max: 8,
                chance: 1.0,
            },
            LootEntry {
                item_id: "gold_ore",
                min: 2,
                max: 5,
                chance: 0.8,
            },
            LootEntry {
                item_id: "mithril",
                min: 1,
                max: 2,
                chance: 0.4,
            },
        ],
    },
    MobDef {
        id: "giant",
        name: "巨人",
        temperament: MobTemperament::Hostile,
        size: 10,
        hp: 320,
        attack: 24,
        biomes: &["plains", "highland"],
        time: "any",
        density: 0.0,
        region_chance: Some(0.18),
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "gold_ingot",
                min: 2,
                max: 4,
                chance: 0.9,
            },
            LootEntry {
                item_id: "ancient_coin",
                min: 2,
                max: 5,
                chance: 0.8,
            },
            LootEntry {
                item_id: "leather",
                min: 4,
                max: 8,
                chance: 1.0,
            },
        ],
    },
    MobDef {
        id: "ancient_turtle",
        name: "古代ガメ",
        temperament: MobTemperament::Passive,
        size: 15,
        hp: 500,
        attack: 0,
        biomes: &["lake", "beach"],
        time: "any",
        density: 0.0,
        region_chance: Some(0.2),
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "pearl",
                min: 3,
                max: 6,
                chance: 1.0,
            },
            LootEntry {
                item_id: "ancient_relic",
                min: 1,
                max: 1,
                chance: 0.4,
            },
            LootEntry {
                item_id: "fish",
                min: 5,
                max: 10,
                chance: 1.0,
            },
        ],
    },
    MobDef {
        id: "world_dragon",
        name: "ワールドドラゴン",
        temperament: MobTemperament::Hostile,
        size: 20,
        hp: 1000,
        attack: 40,
        biomes: &["highland", "snowfield"],
        time: "any",
        density: 0.0,
        region_chance: Some(0.12),
        instance_only: None,
        loot: &[
            LootEntry {
                item_id: "dragon_scale",
                min: 5,
                max: 10,
                chance: 1.0,
            },
            LootEntry {
                item_id: "mithril",
                min: 3,
                max: 6,
                chance: 1.0,
            },
            LootEntry {
                item_id: "ancient_relic",
                min: 1,
                max: 2,
                chance: 0.9,
            },
            LootEntry {
                item_id: "star_shard",
                min: 1,
                max: 3,
                chance: 0.8,
            },
        ],
    },
];

pub fn mob_by_id(id: &str) -> Option<&'static MobDef> {
    MOBS.iter().find(|m| m.id == id)
}

pub fn validate_mobs() -> Vec<String> {
    let mut errors = Vec::new();
    for mob in MOBS {
        if !(MOB_SIZE_MIN..=MOB_SIZE_MAX).contains(&mob.size) {
            errors.push(format!("{}: size out of range {}", mob.id, mob.size));
        }
        if mob.size >= LARGE_MOB_SIZE {
            match mob.region_chance {
                Some(rc) if rc > 0.0 && rc <= 1.0 => {}
                _ => errors.push(format!("{}: large mob needs regionChance", mob.id)),
            }
            if mob.density != 0.0 {
                errors.push(format!(
                    "{}: large mob must use region placement (density 0)",
                    mob.id
                ));
            }
        }
        for entry in mob.loot {
            if item_by_id(entry.item_id).is_none() {
                errors.push(format!("{}: unknown loot item {}", mob.id, entry.item_id));
            }
        }
    }
    errors
}

#[derive(Clone, PartialEq, Debug)]
pub struct PlacedMob {
    pub mob_id: String,
    pub x: i64,
    pub y: i64,
    pub biome: BiomeId,
    pub size: i64,
}

/// チャンク内のモブ出現を決定的に返す（地表・小型〜中型のみ）。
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
        if frac > 0.0 && chunk_hash(seed, cx, cy, def.id.len() as i64 * 271 + 13) < frac {
            count += 1;
        }
        for i in 0..count {
            let salt = def.id.as_bytes()[0] as i64 * 733 + def.id.len() as i64 * 29 + i * 613;
            let lx = (chunk_hash(seed, cx, cy, salt) * CHUNK_SIZE as f64).floor() as i64;
            let ly = (chunk_hash(seed, cx, cy, salt + 197) * CHUNK_SIZE as f64).floor() as i64;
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
            candidates.push(PlacedMob {
                mob_id: def.id.to_string(),
                x,
                y,
                biome,
                size: def.size,
            });
        }
    }
    // 種横断の間引き: 決定的順序で走査し、スポーン除外・最短距離・上限を満たすものだけ採用。
    let mut ordered = candidates;
    ordered.sort_by(|a, b| {
        let ka = chunk_hash(
            seed,
            a.x,
            a.y,
            a.mob_id.len() as i64 * 131 + a.mob_id.as_bytes()[0] as i64,
        );
        let kb = chunk_hash(
            seed,
            b.x,
            b.y,
            b.mob_id.len() as i64 * 131 + b.mob_id.as_bytes()[0] as i64,
        );
        ka.partial_cmp(&kb)
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.y.cmp(&b.y))
            .then(a.x.cmp(&b.x))
            .then(a.mob_id.cmp(&b.mob_id))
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

fn mob_floor_div(a: i64, b: i64) -> i64 {
    (a as f64 / b as f64).floor() as i64
}

/// 大型モブ（size>=4、地表分）の配置。スーパーセル方式:
/// セル一辺は size*2 チャンクで、その種の候補はセルに最大1体だけ。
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
        let cell_x = mob_floor_div(cx, cell_chunks);
        let cell_y = mob_floor_div(cy, cell_chunks);
        let cand_cx = cell_x * cell_chunks
            + (chunk_hash(seed, cell_x, cell_y, def.id.len() as i64 * 31 + 7) * cell_chunks as f64)
                .floor() as i64;
        let cand_cy = cell_y * cell_chunks
            + (chunk_hash(seed, cell_x, cell_y, def.id.len() as i64 * 47 + 13) * cell_chunks as f64)
                .floor() as i64;
        if cand_cx != cx || cand_cy != cy {
            continue;
        }
        if chunk_hash(seed, cx, cy, def.id.len() as i64 * 59 + 3)
            >= def.region_chance.unwrap_or(0.0)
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
            mob_id: def.id.to_string(),
            x,
            y,
            biome,
            size: def.size,
        }];
    }
    Vec::new()
}

// ---------------------------------------------------------------- 行動（mob-behavior）
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Locomotion {
    Walk,
    Hop,
    Flutter,
    Swim,
    Slither,
    Crawl,
}

impl Locomotion {
    pub fn as_str(&self) -> &'static str {
        match self {
            Locomotion::Walk => "walk",
            Locomotion::Hop => "hop",
            Locomotion::Flutter => "flutter",
            Locomotion::Swim => "swim",
            Locomotion::Slither => "slither",
            Locomotion::Crawl => "crawl",
        }
    }
}

/// 全種の移動様式。スプライトは1枚絵のまま、変形と移動の仕方で表現する。
pub fn locomotion_table() -> &'static [(&'static str, Locomotion)] {
    MOB_LOCOMOTION
}

pub fn locomotion_for(mob_id: &str) -> Locomotion {
    MOB_LOCOMOTION
        .iter()
        .find(|(id, _)| *id == mob_id)
        .map(|(_, l)| *l)
        .unwrap_or(Locomotion::Walk)
}

/// locomotion ごとの基本速度係数。
pub fn locomotion_speed(loco: Locomotion) -> f64 {
    match loco {
        Locomotion::Walk => 1.0,
        Locomotion::Hop => 0.9,
        Locomotion::Flutter => 1.15,
        Locomotion::Swim => 0.95,
        Locomotion::Slither => 1.05,
        Locomotion::Crawl => 0.55,
    }
}

/// 種ごとの速度上書き（超低速など）。
pub fn mob_speed_mul(mob_id: &str) -> f64 {
    if mob_id == "snail" {
        0.35
    } else {
        1.0
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct LocomotionPose {
    pub bob: f64,
    pub squash_y: f64,
    pub tilt: f64,
    pub sway: f64,
}

/// 描画用の姿勢（純粋関数）: bob（タイル単位の上下）、squashY（縦つぶれ率）、
/// tilt（ラジアン）、sway（タイル単位の横揺れ）。
pub fn locomotion_pose(loco: Locomotion, phase: f64, moving: bool) -> LocomotionPose {
    let s = phase.sin();
    let c = phase.cos();
    if !moving {
        // 静止時も呼吸だけはする（flutter は羽ばたきを止めない）
        return match loco {
            Locomotion::Flutter => LocomotionPose {
                bob: 0.05 + 0.03 * s,
                squash_y: 1.0,
                tilt: 0.04 * s,
                sway: 0.0,
            },
            Locomotion::Swim => LocomotionPose {
                bob: 0.02 * s,
                squash_y: 1.0,
                tilt: 0.03 * s,
                sway: 0.02 * c,
            },
            _ => LocomotionPose {
                bob: 0.008 * s,
                squash_y: 1.0,
                tilt: 0.0,
                sway: 0.0,
            },
        };
    }
    match loco {
        Locomotion::Hop => {
            let jump = phase.sin().abs();
            LocomotionPose {
                bob: jump * 0.16,
                squash_y: 1.0 - 0.18 * (1.0 - jump * 3.0).max(0.0),
                tilt: 0.0,
                sway: 0.0,
            }
        }
        Locomotion::Flutter => LocomotionPose {
            bob: 0.10 + 0.06 * s,
            squash_y: 1.0,
            tilt: 0.10 * s,
            sway: 0.03 * c,
        },
        Locomotion::Swim => LocomotionPose {
            bob: 0.03 * s,
            squash_y: 1.0,
            tilt: 0.06 * s,
            sway: 0.05 * c,
        },
        Locomotion::Slither => LocomotionPose {
            bob: 0.01,
            squash_y: 1.0,
            tilt: 0.05 * s,
            sway: 0.10 * s,
        },
        Locomotion::Crawl => LocomotionPose {
            bob: 0.012 * s.abs(),
            squash_y: 1.0 - 0.05 * s.abs(),
            tilt: 0.0,
            sway: 0.015 * c,
        },
        Locomotion::Walk => LocomotionPose {
            bob: s.abs() * 0.045,
            squash_y: 1.0 - 0.04 * c.abs(),
            tilt: 0.02 * s,
            sway: 0.0,
        },
    }
}

pub static MOB_LOCOMOTION: &[(&str, Locomotion)] = &[
    ("mouse", Locomotion::Crawl),
    ("chicken", Locomotion::Walk),
    ("rabbit", Locomotion::Hop),
    ("frog", Locomotion::Hop),
    ("crab", Locomotion::Crawl),
    ("bee", Locomotion::Flutter),
    ("slime", Locomotion::Hop),
    ("cave_bat", Locomotion::Flutter),
    ("pig", Locomotion::Walk),
    ("sheep", Locomotion::Walk),
    ("cow", Locomotion::Walk),
    ("deer", Locomotion::Walk),
    ("horse", Locomotion::Walk),
    ("boar", Locomotion::Walk),
    ("wolf", Locomotion::Walk),
    ("spider", Locomotion::Crawl),
    ("skeleton", Locomotion::Walk),
    ("ghost", Locomotion::Flutter),
    ("bear", Locomotion::Walk),
    ("golem", Locomotion::Walk),
    ("treant", Locomotion::Walk),
    ("ogre", Locomotion::Walk),
    ("dungeon_dragon", Locomotion::Flutter),
    ("sea_serpent", Locomotion::Slither),
    ("spider_queen", Locomotion::Crawl),
    ("giant_golem", Locomotion::Walk),
    ("giant", Locomotion::Walk),
    ("ancient_turtle", Locomotion::Swim),
    ("world_dragon", Locomotion::Flutter),
    ("cat", Locomotion::Walk),
    ("dog", Locomotion::Walk),
    ("duck", Locomotion::Swim),
    ("goat", Locomotion::Walk),
    ("fox", Locomotion::Walk),
    ("tanuki", Locomotion::Walk),
    ("bird_blue", Locomotion::Flutter),
    ("crow", Locomotion::Flutter),
    ("owl", Locomotion::Flutter),
    ("penguin", Locomotion::Walk),
    ("butterfly", Locomotion::Flutter),
    ("ladybug", Locomotion::Crawl),
    ("snail", Locomotion::Crawl),
    ("fish_blue", Locomotion::Swim),
    ("fish_orange", Locomotion::Swim),
    ("jellyfish", Locomotion::Swim),
    ("octopus", Locomotion::Swim),
    ("mushroom", Locomotion::Hop),
    ("werewolf", Locomotion::Walk),
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum TelegraphShape {
    Circle,
    Line,
    Cone,
    Ring,
    None,
}

/// dash = strike 中に本体が目標点まで高速移動する。
/// projectile/burst = 本体は動かず見た目だけ。teleport = 本体が目標近くへ再出現する。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum PatternKind {
    Dash,
    Projectile,
    Burst,
    Teleport,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub struct PatternDef {
    pub windup_ms: f64,
    pub strike_ms: f64,
    pub recover_ms: f64,
    pub cooldown_ms: f64,
    /// 発動できるプレイヤーまでの距離（タイル）。
    pub range: f64,
    pub telegraph: TelegraphShape,
    /// 予兆・効果の半径/長さ（タイル）。
    pub radius: f64,
    pub kind: PatternKind,
}

pub fn pattern_def(id: &str) -> Option<&'static PatternDef> {
    PATTERN_DEFS.iter().find(|(k, _)| *k == id).map(|(_, v)| v)
}

/// 種ごとのパターン表。敵対は無条件、中立は provoked（被弾）時にだけ使う。
pub fn patterns_for(def: &MobDef) -> &'static [&'static str] {
    MOB_PATTERNS
        .iter()
        .find(|(id, _)| *id == def.id)
        .map(|(_, v)| *v)
        .unwrap_or(&[])
}

/// ボス級: 大型（size>=4）の敵対＋トレント。複数パターンと豪華演出の対象。
pub fn is_boss_mob(def: &MobDef) -> bool {
    def.size >= 4 && (def.temperament == MobTemperament::Hostile || def.id == "treant")
}

/// パターン表の整合チェック（テスト用）。
pub fn validate_mob_behavior(mobs: &[MobDef]) -> Vec<String> {
    let mut errors = Vec::new();
    let ids: HashSet<&str> = mobs.iter().map(|m| m.id).collect();
    for (id, _) in MOB_LOCOMOTION {
        if !ids.contains(id) {
            errors.push(format!("locomotion for unknown mob {id}"));
        }
    }
    for m in mobs {
        if !MOB_LOCOMOTION.iter().any(|(id, _)| *id == m.id) {
            errors.push(format!("{}: no locomotion", m.id));
        }
    }
    for (id, pats) in MOB_PATTERNS {
        if !ids.contains(id) {
            errors.push(format!("patterns for unknown mob {id}"));
        }
        for p in *pats {
            if pattern_def(p).is_none() {
                errors.push(format!("{id}: unknown pattern {p}"));
            }
        }
    }
    for m in mobs {
        let pats = patterns_for(m);
        if m.temperament == MobTemperament::Hostile && pats.is_empty() {
            errors.push(format!("{}: hostile without pattern", m.id));
        }
        if is_boss_mob(m) && pats.len() < 3 {
            errors.push(format!("{}: boss needs >=3 patterns", m.id));
        }
    }
    errors
}

pub static PATTERN_DEFS: &[(&str, PatternDef)] = &[
    (
        "lunge_bite",
        PatternDef {
            windup_ms: 420.0,
            strike_ms: 260.0,
            recover_ms: 650.0,
            cooldown_ms: 2400.0,
            range: 3.4,
            telegraph: TelegraphShape::Line,
            radius: 3.2,
            kind: PatternKind::Dash,
        },
    ),
    (
        "hop_strike",
        PatternDef {
            windup_ms: 380.0,
            strike_ms: 340.0,
            recover_ms: 600.0,
            cooldown_ms: 2200.0,
            range: 3.0,
            telegraph: TelegraphShape::Circle,
            radius: 1.6,
            kind: PatternKind::Dash,
        },
    ),
    (
        "swoop",
        PatternDef {
            windup_ms: 400.0,
            strike_ms: 300.0,
            recover_ms: 700.0,
            cooldown_ms: 2600.0,
            range: 4.2,
            telegraph: TelegraphShape::Line,
            radius: 4.0,
            kind: PatternKind::Dash,
        },
    ),
    (
        "sting_dart",
        PatternDef {
            windup_ms: 300.0,
            strike_ms: 220.0,
            recover_ms: 550.0,
            cooldown_ms: 2000.0,
            range: 3.2,
            telegraph: TelegraphShape::Line,
            radius: 3.0,
            kind: PatternKind::Dash,
        },
    ),
    (
        "bone_throw",
        PatternDef {
            windup_ms: 450.0,
            strike_ms: 200.0,
            recover_ms: 600.0,
            cooldown_ms: 2600.0,
            range: 6.5,
            telegraph: TelegraphShape::None,
            radius: 0.7,
            kind: PatternKind::Projectile,
        },
    ),
    (
        "phase_strike",
        PatternDef {
            windup_ms: 500.0,
            strike_ms: 240.0,
            recover_ms: 800.0,
            cooldown_ms: 3400.0,
            range: 5.5,
            telegraph: TelegraphShape::Circle,
            radius: 1.4,
            kind: PatternKind::Teleport,
        },
    ),
    (
        "web_shot",
        PatternDef {
            windup_ms: 450.0,
            strike_ms: 200.0,
            recover_ms: 650.0,
            cooldown_ms: 2800.0,
            range: 5.5,
            telegraph: TelegraphShape::None,
            radius: 1.2,
            kind: PatternKind::Projectile,
        },
    ),
    (
        "claw_snap",
        PatternDef {
            windup_ms: 320.0,
            strike_ms: 200.0,
            recover_ms: 550.0,
            cooldown_ms: 2000.0,
            range: 2.4,
            telegraph: TelegraphShape::Line,
            radius: 2.2,
            kind: PatternKind::Dash,
        },
    ),
    (
        "charge_line",
        PatternDef {
            windup_ms: 550.0,
            strike_ms: 420.0,
            recover_ms: 900.0,
            cooldown_ms: 3200.0,
            range: 5.0,
            telegraph: TelegraphShape::Line,
            radius: 5.2,
            kind: PatternKind::Dash,
        },
    ),
    (
        "swipe",
        PatternDef {
            windup_ms: 400.0,
            strike_ms: 220.0,
            recover_ms: 650.0,
            cooldown_ms: 2400.0,
            range: 2.2,
            telegraph: TelegraphShape::Cone,
            radius: 2.0,
            kind: PatternKind::Burst,
        },
    ),
    (
        "slam",
        PatternDef {
            windup_ms: 520.0,
            strike_ms: 200.0,
            recover_ms: 800.0,
            cooldown_ms: 3000.0,
            range: 2.4,
            telegraph: TelegraphShape::Circle,
            radius: 1.8,
            kind: PatternKind::Burst,
        },
    ),
    (
        "club_slam",
        PatternDef {
            windup_ms: 700.0,
            strike_ms: 240.0,
            recover_ms: 1000.0,
            cooldown_ms: 3600.0,
            range: 3.2,
            telegraph: TelegraphShape::Circle,
            radius: 2.8,
            kind: PatternKind::Burst,
        },
    ),
    (
        "roar",
        PatternDef {
            windup_ms: 600.0,
            strike_ms: 300.0,
            recover_ms: 800.0,
            cooldown_ms: 6000.0,
            range: 6.0,
            telegraph: TelegraphShape::Ring,
            radius: 3.4,
            kind: PatternKind::Burst,
        },
    ),
    (
        "breath_cone",
        PatternDef {
            windup_ms: 650.0,
            strike_ms: 700.0,
            recover_ms: 900.0,
            cooldown_ms: 4200.0,
            range: 6.5,
            telegraph: TelegraphShape::Cone,
            radius: 5.0,
            kind: PatternKind::Burst,
        },
    ),
    (
        "tail_sweep",
        PatternDef {
            windup_ms: 550.0,
            strike_ms: 260.0,
            recover_ms: 850.0,
            cooldown_ms: 3400.0,
            range: 3.4,
            telegraph: TelegraphShape::Ring,
            radius: 3.0,
            kind: PatternKind::Burst,
        },
    ),
    (
        "dive_resurface",
        PatternDef {
            windup_ms: 450.0,
            strike_ms: 300.0,
            recover_ms: 800.0,
            cooldown_ms: 4000.0,
            range: 6.0,
            telegraph: TelegraphShape::Circle,
            radius: 1.8,
            kind: PatternKind::Teleport,
        },
    ),
    (
        "leap_strike",
        PatternDef {
            windup_ms: 550.0,
            strike_ms: 420.0,
            recover_ms: 900.0,
            cooldown_ms: 3600.0,
            range: 5.0,
            telegraph: TelegraphShape::Circle,
            radius: 2.0,
            kind: PatternKind::Dash,
        },
    ),
    (
        "slam_big",
        PatternDef {
            windup_ms: 750.0,
            strike_ms: 260.0,
            recover_ms: 1100.0,
            cooldown_ms: 4000.0,
            range: 3.6,
            telegraph: TelegraphShape::Circle,
            radius: 3.2,
            kind: PatternKind::Burst,
        },
    ),
    (
        "shard_burst",
        PatternDef {
            windup_ms: 500.0,
            strike_ms: 300.0,
            recover_ms: 800.0,
            cooldown_ms: 3800.0,
            range: 6.0,
            telegraph: TelegraphShape::Ring,
            radius: 3.6,
            kind: PatternKind::Burst,
        },
    ),
    (
        "rock_throw",
        PatternDef {
            windup_ms: 600.0,
            strike_ms: 260.0,
            recover_ms: 850.0,
            cooldown_ms: 3600.0,
            range: 7.0,
            telegraph: TelegraphShape::Circle,
            radius: 1.8,
            kind: PatternKind::Projectile,
        },
    ),
    (
        "gust",
        PatternDef {
            windup_ms: 550.0,
            strike_ms: 400.0,
            recover_ms: 800.0,
            cooldown_ms: 4200.0,
            range: 6.0,
            telegraph: TelegraphShape::Cone,
            radius: 4.6,
            kind: PatternKind::Burst,
        },
    ),
    (
        "dive_charge",
        PatternDef {
            windup_ms: 650.0,
            strike_ms: 480.0,
            recover_ms: 1000.0,
            cooldown_ms: 4600.0,
            range: 7.5,
            telegraph: TelegraphShape::Line,
            radius: 7.0,
            kind: PatternKind::Dash,
        },
    ),
    (
        "root_strike",
        PatternDef {
            windup_ms: 600.0,
            strike_ms: 300.0,
            recover_ms: 850.0,
            cooldown_ms: 3600.0,
            range: 5.5,
            telegraph: TelegraphShape::Circle,
            radius: 2.0,
            kind: PatternKind::Burst,
        },
    ),
    (
        "leaf_burst",
        PatternDef {
            windup_ms: 450.0,
            strike_ms: 300.0,
            recover_ms: 700.0,
            cooldown_ms: 3200.0,
            range: 5.5,
            telegraph: TelegraphShape::Ring,
            radius: 3.0,
            kind: PatternKind::Burst,
        },
    ),
];

pub static MOB_PATTERNS: &[(&str, &[&str])] = &[
    ("wolf", &["lunge_bite"]),
    ("werewolf", &["lunge_bite", "swipe"]),
    ("spider", &["web_shot", "lunge_bite"]),
    ("fox", &["lunge_bite"]),
    ("slime", &["hop_strike"]),
    ("cave_bat", &["swoop"]),
    ("bee", &["sting_dart"]),
    ("skeleton", &["bone_throw", "lunge_bite"]),
    ("ghost", &["phase_strike"]),
    ("crab", &["claw_snap"]),
    ("boar", &["charge_line"]),
    ("golem", &["charge_line", "slam"]),
    ("bear", &["swipe", "slam"]),
    ("jellyfish", &["sting_dart"]),
    ("mushroom", &["hop_strike"]),
    ("goat", &["charge_line"]),
    ("octopus", &["swipe"]),
    ("ogre", &["club_slam", "charge_line", "roar"]),
    (
        "dungeon_dragon",
        &["breath_cone", "lunge_bite", "tail_sweep"],
    ),
    (
        "sea_serpent",
        &["lunge_bite", "tail_sweep", "dive_resurface"],
    ),
    ("spider_queen", &["web_shot", "leap_strike", "lunge_bite"]),
    ("giant_golem", &["slam_big", "charge_line", "shard_burst"]),
    ("giant", &["slam_big", "rock_throw", "charge_line"]),
    (
        "world_dragon",
        &["breath_cone", "tail_sweep", "gust", "dive_charge"],
    ),
    ("treant", &["root_strike", "leaf_burst", "slam"]),
];

// ---------------------------------------------------------------- 戦闘（combat）
/// 倒したモブが同じアンカーに再出現するまでの基本時間（15分）。
pub const MOB_RESPAWN_MS: f64 = 15.0 * 60.0 * 1000.0;
/// 個体キーから決定的に加算する追加遅延の上限（0〜10分。同時復活の分散）。
pub const MOB_RESPAWN_JITTER_MS: f64 = 10.0 * 60.0 * 1000.0;

/// 個体キー（"mobId@x,y"）から決定的に 0〜MOB_RESPAWN_JITTER_MS の追加遅延を返す。
pub fn mob_respawn_delay_ms(key: &str) -> f64 {
    let mut h: i64 = 2166136261;
    for b in key.encode_utf16() {
        h ^= b as i64;
        h = (h as i32).wrapping_mul(16777619) as i64;
    }
    ((h as u32) as f64) % (MOB_RESPAWN_JITTER_MS + 1.0)
}

/// モブの素材スプライト（実体は web/public/img/worldbox/mobs/）。
pub fn mob_sprite(id: &str) -> Option<&'static str> {
    MOB_SPRITES.iter().find(|(k, _)| *k == id).map(|(_, v)| *v)
}

/// 素材が無い種の明示フォールバック。全種に素材が揃ったため空。
pub const MOB_SPRITE_FALLBACK: &[&str] = &[];

/// スプライト指定の整合チェック（テスト用）。
pub fn validate_mob_sprites() -> Vec<String> {
    let mut errors = Vec::new();
    for (id, _) in MOB_SPRITES {
        if mob_by_id(id).is_none() {
            errors.push(format!("sprite for unknown mob {id}"));
        }
    }
    for id in MOB_SPRITE_FALLBACK {
        if mob_by_id(id).is_none() {
            errors.push(format!("fallback for unknown mob {id}"));
        }
        if mob_sprite(id).is_some() {
            errors.push(format!("{id}: in both sprite and fallback"));
        }
    }
    errors
}

/// そのモブが素材スプライトか明示フォールバックのどちらかを持つか。
pub fn mob_has_visual(id: &str) -> bool {
    mob_sprite(id).is_some() || MOB_SPRITE_FALLBACK.contains(&id)
}

/// 攻撃が届く距離（プレイヤーのタイルからモブ占有範囲までのチェビシェフ距離）。
pub const MOB_ATTACK_RANGE: i64 = 2;
/// サーバー側の距離検証の上限（タイル行為と同じ 2）。
pub const MOB_ATTACK_MAX_DISTANCE: i64 = 2;
/// クライアントが申告するモブの現在タイルを、アンカーからこの距離までなら
/// 距離検証の実位置として採用する上限。
pub const MOB_REPORT_LEASH: i64 = 13;

pub static MOB_SPRITES: &[(&str, &str)] = &[
    ("chicken", "/img/worldbox/mobs/chicken.png"),
    ("rabbit", "/img/worldbox/mobs/rabbit.png"),
    ("frog", "/img/worldbox/mobs/frog.png"),
    ("crab", "/img/worldbox/mobs/crab.png"),
    ("bee", "/img/worldbox/mobs/bee.png"),
    ("mouse", "/img/worldbox/mobs/mouse.png"),
    ("slime", "/img/worldbox/mobs/slime.png"),
    ("cave_bat", "/img/worldbox/mobs/bat.png"),
    ("pig", "/img/worldbox/mobs/pig.png"),
    ("sheep", "/img/worldbox/mobs/sheep.png"),
    ("cow", "/img/worldbox/mobs/cow.png"),
    ("deer", "/img/worldbox/mobs/deer.png"),
    ("horse", "/img/worldbox/mobs/horse.png"),
    ("boar", "/img/worldbox/mobs/boar.png"),
    ("wolf", "/img/worldbox/mobs/wolf.png"),
    ("spider", "/img/worldbox/mobs/spider.png"),
    ("skeleton", "/img/worldbox/mobs/skeleton.png"),
    ("ghost", "/img/worldbox/mobs/ghost.png"),
    ("bear", "/img/worldbox/mobs/bear.png"),
    ("golem", "/img/worldbox/mobs/golem.png"),
    ("treant", "/img/worldbox/mobs/treant.png"),
    ("dungeon_dragon", "/img/worldbox/mobs/dragon.png"),
    ("sea_serpent", "/img/worldbox/mobs/serpent.png"),
    ("spider_queen", "/img/worldbox/mobs/spider.png"),
    ("giant_golem", "/img/worldbox/mobs/golem.png"),
    ("ancient_turtle", "/img/worldbox/mobs/turtle.png"),
    ("world_dragon", "/img/worldbox/mobs/dragon.png"),
    ("cat", "/img/worldbox/mobs/cat.png"),
    ("dog", "/img/worldbox/mobs/dog.png"),
    ("duck", "/img/worldbox/mobs/duck.png"),
    ("goat", "/img/worldbox/mobs/goat.png"),
    ("fox", "/img/worldbox/mobs/fox.png"),
    ("tanuki", "/img/worldbox/mobs/tanuki.png"),
    ("bird_blue", "/img/worldbox/mobs/bird_blue.png"),
    ("crow", "/img/worldbox/mobs/crow.png"),
    ("owl", "/img/worldbox/mobs/owl.png"),
    ("penguin", "/img/worldbox/mobs/penguin.png"),
    ("butterfly", "/img/worldbox/mobs/butterfly.png"),
    ("ladybug", "/img/worldbox/mobs/ladybug.png"),
    ("snail", "/img/worldbox/mobs/snail.png"),
    ("fish_blue", "/img/worldbox/mobs/fish_blue.png"),
    ("fish_orange", "/img/worldbox/mobs/fish_orange.png"),
    ("jellyfish", "/img/worldbox/mobs/jellyfish.png"),
    ("octopus", "/img/worldbox/mobs/octopus.png"),
    ("mushroom", "/img/worldbox/mobs/mushroom_mob.png"),
    ("werewolf", "/img/worldbox/mobs/werewolf.png"),
    ("ogre", "/img/worldbox/mobs/ogre.png"),
    ("giant", "/img/worldbox/mobs/giant.png"),
];

/// 距離検証に使うモブの実位置を決める。申告タイル（現在タイル）が
/// アンカーの占有範囲から MOB_REPORT_LEASH 以内なら申告を採用し、
/// それ以外（未申告・不正・リーシュ外）はアンカーを返す。
pub fn resolve_mob_position(placed: &PlacedMob, reported: Option<(f64, f64)>) -> PlacedMob {
    let Some((rx, ry)) = reported else {
        return placed.clone();
    };
    if !rx.is_finite() || !ry.is_finite() {
        return placed.clone();
    }
    let (rx, ry) = (rx.floor() as i64, ry.floor() as i64);
    let probe = PlacedMob {
        mob_id: placed.mob_id.clone(),
        x: rx,
        y: ry,
        biome: placed.biome,
        size: placed.size,
    };
    if mob_distance(rx, ry, placed) > MOB_REPORT_LEASH {
        return placed.clone();
    }
    let _ = probe;
    PlacedMob {
        mob_id: placed.mob_id.clone(),
        x: rx,
        y: ry,
        biome: placed.biome,
        size: placed.size,
    }
}

/// 個体キー: "mobId@x,y"（アンカー＝中心タイル）。
pub fn mob_key_of(mob_id: &str, x: i64, y: i64) -> String {
    format!("{mob_id}@{x},{y}")
}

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
    let parse = |s: &str| -> Option<i64> {
        let digits = s.strip_prefix('-').unwrap_or(s);
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        s.parse::<i64>().ok()
    };
    let x = parse(xs)?;
    let y = parse(ys)?;
    mob_by_id(id)?;
    Some((id.to_string(), x, y))
}

/// 共闘報酬・討伐速報の対象となるフィールドボスの最小サイズ（7 = 巨大・超巨大）。
pub const BOSS_ASSIST_MIN_SIZE: i64 = 7;
/// 共闘報酬の受け取り上限人数（倒した本人を除く）。
pub const BOSS_ASSIST_MAX_RECIPIENTS: usize = 8;

/// サーバーに保存する個体状態。未保存 = 満タンで生存。
#[derive(Clone, PartialEq, Debug, Default)]
pub struct MobState {
    pub hp: i64,
    /// 死亡中の再出現時刻（ms）。これを過ぎたら満タンで復活。
    pub dead_until: Option<f64>,
    /// 凍結中の解除時刻（ms）。アイスランスで付く。
    pub frozen_until: Option<f64>,
    /// ボスへの累積与ダメージ（ownerKey → dmg）。討伐・復活時に消える。
    pub dmg: Option<HashMap<String, i64>>,
}

fn parse_mob_dmg(raw: Option<&Value>) -> Option<HashMap<String, i64>> {
    let obj = raw.and_then(|v| v.as_object())?;
    let mut out = HashMap::new();
    let mut count = 0;
    for (k, v) in obj {
        if k.is_empty() || k.chars().count() > 64 {
            continue;
        }
        if let Some(n) = v.as_f64().filter(|n| n.is_finite() && *n > 0.0) {
            out.insert(k.clone(), n.floor() as i64);
            count += 1;
            if count >= 32 {
                break;
            }
        }
    }
    if count > 0 {
        Some(out)
    } else {
        None
    }
}

pub fn parse_mob_state(raw: &Value) -> Option<MobState> {
    let v: Value = match raw {
        Value::String(s) => serde_json::from_str(s).ok()?,
        other => other.clone(),
    };
    let obj = v.as_object()?;
    let hp = obj
        .get("hp")
        .and_then(|h| h.as_f64())
        .filter(|n| n.is_finite())?;
    let mut st = MobState {
        hp: (hp.floor() as i64).max(0),
        dead_until: None,
        frozen_until: None,
        dmg: None,
    };
    if let Some(d) = obj
        .get("deadUntil")
        .and_then(|h| h.as_f64())
        .filter(|n| n.is_finite())
    {
        st.dead_until = Some(d);
    }
    if let Some(f) = obj
        .get("frozenUntil")
        .and_then(|h| h.as_f64())
        .filter(|n| n.is_finite())
    {
        st.frozen_until = Some(f);
    }
    let dmg = parse_mob_dmg(obj.get("dmg"));
    if let Some(dmg) = dmg {
        if st.dead_until.is_none() {
            st.dmg = Some(dmg);
        }
    }
    Some(st)
}

pub fn parse_mob_states(raw: &Value) -> HashMap<String, MobState> {
    let mut out = HashMap::new();
    let Some(obj) = raw.as_object() else {
        return out;
    };
    for (k, v) in obj {
        // インスタンス内は "空間ID|mobId@x,y" の前置キーを許す
        let base_key = match k.rfind('|') {
            Some(i) => &k[i + 1..],
            None => k.as_str(),
        };
        if parse_mob_key(base_key).is_none() {
            continue;
        }
        if let Some(st) = parse_mob_state(v) {
            out.insert(k.clone(), st);
        }
    }
    out
}

/// 状態から見た現在 HP と生存。deadUntil を過ぎた死亡状態は満タン復活として扱う。
pub fn mob_hp_now(def: &MobDef, state: Option<&MobState>, now: f64) -> (i64, bool) {
    let Some(state) = state else {
        return (def.hp, true);
    };
    if let Some(dead_until) = state.dead_until {
        if now < dead_until {
            return (0, false);
        }
        return (def.hp, true);
    }
    (state.hp.clamp(0, def.hp), state.hp > 0)
}

/// 範囲内のモブ配置をすべて返す（通常配置＋大型のスーパーセル配置）。
pub fn visible_mobs(
    seed: i64,
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    is_night: bool,
) -> Vec<PlacedMob> {
    let mut out = Vec::new();
    let cx0 = (x0 as f64 / CHUNK_SIZE as f64).floor() as i64;
    let cy0 = (y0 as f64 / CHUNK_SIZE as f64).floor() as i64;
    let cx1 = (x1 as f64 / CHUNK_SIZE as f64).floor() as i64;
    let cy1 = (y1 as f64 / CHUNK_SIZE as f64).floor() as i64;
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

/// そのアンカーにその種が実在するか（配置の再計算で検証する）。
pub fn mob_exists_at(seed: i64, mob_id: &str, x: i64, y: i64, is_night: bool) -> bool {
    let cx = (x as f64 / CHUNK_SIZE as f64).floor() as i64;
    let cy = (y as f64 / CHUNK_SIZE as f64).floor() as i64;
    let hit = |m: &PlacedMob| m.mob_id == mob_id && m.x == x && m.y == y;
    mobs_for_chunk(seed, cx, cy, is_night).iter().any(hit)
        || large_mobs_for_chunk(seed, cx, cy, is_night).iter().any(hit)
}

/// プレイヤーのタイルからモブ占有範囲までのチェビシェフ距離（範囲内なら 0）。
pub fn mob_distance(px: i64, py: i64, placed: &PlacedMob) -> i64 {
    let b = mob_footprint_bounds(placed.size, placed.x, placed.y);
    let dx = if px < b.min_x {
        b.min_x - px
    } else if px > b.max_x {
        px - b.max_x
    } else {
        0
    };
    let dy = if py < b.min_y {
        b.min_y - py
    } else if py > b.max_y {
        py - b.max_y
    } else {
        0
    };
    dx.max(dy)
}

/// 剣を振ったときの攻撃対象を決める（照準方式でなく範囲方式）。
/// プレイヤーから攻撃範囲内にいる候補のうち、タップしたマスを含むものを
/// 最優先し、次にタップ位置に近いもの、最後にプレイヤーに近いものを選ぶ。
pub fn attack_target(
    px: i64,
    py: i64,
    tx: i64,
    ty: i64,
    candidates: &[PlacedMob],
) -> Option<&PlacedMob> {
    let mut best: Option<&PlacedMob> = None;
    let mut best_rank: Option<(i64, i64, i64)> = None;
    for m in candidates {
        let dist_p = mob_distance(px, py, m);
        if dist_p > MOB_ATTACK_RANGE {
            continue;
        }
        let on_tap = if mob_occupies_tile(m.size, m.x, m.y, tx, ty) {
            0
        } else {
            1
        };
        let rank = (on_tap, mob_distance(tx, ty, m), dist_p);
        if best_rank.map(|b| rank < b).unwrap_or(true) {
            best = Some(m);
            best_rank = Some(rank);
        }
    }
    best
}

#[derive(Clone, PartialEq, Debug)]
pub struct MobAttackResult {
    pub state: MobState,
    pub hp: i64,
    pub dead: bool,
    /// 倒したときに落ちたアイテム（itemId → 個数）。
    pub gained: HashMap<String, i64>,
    /// ボス共闘時の貢献者キー（倒した本人を除く、与ダメージ順）。
    pub assisters: Vec<String>,
}

/// フィールドボス共闘の貢献報酬を抽選する（通常ドロップの半分規模、最低1個）。
pub fn roll_boss_assist_loot(def: &MobDef, rng: &mut dyn FnMut() -> f64) -> HashMap<String, i64> {
    let mut gained: HashMap<String, i64> = HashMap::new();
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

/// 攻撃を1回適用する。乱数は注入する（ドロップ抽選）。
/// 死亡済みなら Err("mob_dead")。
pub fn apply_mob_attack(
    def: &MobDef,
    state: Option<&MobState>,
    power: f64,
    now: f64,
    rng: &mut dyn FnMut() -> f64,
    mob_key: Option<&str>,
    attacker_key: Option<&str>,
) -> Result<MobAttackResult, &'static str> {
    let (cur_hp, alive) = mob_hp_now(def, state, now);
    if !alive {
        return Err("mob_dead");
    }
    let dmg_done = cur_hp.min((power.floor() as i64).max(1));
    let hp = (cur_hp - dmg_done).max(0);
    let mut next_dmg: Option<HashMap<String, i64>> = None;
    if def.size >= BOSS_ASSIST_MIN_SIZE {
        if let Some(attacker) = attacker_key {
            let prev_dmg = match state {
                Some(st) if st.dead_until.map(|d| now >= d).unwrap_or(false) => None,
                Some(st) => st.dmg.clone(),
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
        return Ok(MobAttackResult {
            state: MobState {
                hp,
                dead_until: None,
                frozen_until: state.and_then(|s| s.frozen_until),
                dmg: next_dmg,
            },
            hp,
            dead: false,
            gained: HashMap::new(),
            assisters: Vec::new(),
        });
    }
    let mut gained: HashMap<String, i64> = HashMap::new();
    for entry in def.loot {
        if rng() >= entry.chance {
            continue;
        }
        let n = entry.min + (rng() * (entry.max - entry.min + 1) as f64).floor() as i64;
        if n > 0 {
            *gained.entry(entry.item_id.to_string()).or_insert(0) += n;
        }
    }
    let assisters: Vec<String> = match (&next_dmg, attacker_key) {
        (Some(dmg), attacker) => {
            let mut entries: Vec<(&String, &i64)> = dmg
                .iter()
                .filter(|(k, v)| Some(k.as_str()) != attacker && **v > 0)
                .collect();
            entries.sort_by_key(|e| std::cmp::Reverse(*e.1));
            entries
                .into_iter()
                .take(BOSS_ASSIST_MAX_RECIPIENTS)
                .map(|(k, _)| k.clone())
                .collect()
        }
        _ => Vec::new(),
    };
    // 再出現は基本15分＋個体キー決定的な追加遅延（0〜10分）で同時復活を分散する。
    let delay = mob_key.map(mob_respawn_delay_ms).unwrap_or(0.0);
    Ok(MobAttackResult {
        state: MobState {
            hp: 0,
            dead_until: Some(now + MOB_RESPAWN_MS + delay),
            frozen_until: None,
            dmg: None,
        },
        hp: 0,
        dead: true,
        gained,
        assisters,
    })
}

/// 指定アンカー（中心タイル）における占有タイルキー一覧（"x,y"）。
pub fn mob_footprint_tiles(size: i64, tx: i64, ty: i64) -> Vec<String> {
    let b = mob_footprint_bounds(size, tx, ty);
    let mut tiles = Vec::new();
    for y in b.min_y..=b.max_y {
        for x in b.min_x..=b.max_x {
            tiles.push(format!("{x},{y}"));
        }
    }
    tiles
}

/// モブ群の占有タイル集合（プレイヤー移動の BlockedTiles へ合成する用）。
/// 引数の x, y は「現在の中心タイル」（モブは動くためアンカーではなく現在位置）。
pub fn mob_blocked_tiles(mobs: &[(i64, i64, i64)]) -> HashSet<String> {
    let mut out = HashSet::new();
    for (size, x, y) in mobs {
        for key in mob_footprint_tiles(*size, *x, *y) {
            out.insert(key);
        }
    }
    out
}

/// 敵対モブ接触時のノックバック先（タイル中心座標）。
pub fn knockback_target(placed: &PlacedMob, player: (f64, f64), distance: f64) -> (f64, f64) {
    let cx = placed.x as f64 + 0.5;
    let cy = placed.y as f64 + 0.5;
    let mut dx = player.0 - cx;
    let mut dy = player.1 - cy;
    let len = (dx * dx + dy * dy).sqrt();
    if len < 0.001 {
        dx = 0.0;
        dy = 1.0;
    } else {
        dx /= len;
        dy /= len;
    }
    let mut d = distance;
    let mut tx = player.0 + dx * d;
    let mut ty = player.1 + dy * d;
    while mob_occupies_tile(
        placed.size,
        placed.x,
        placed.y,
        tx.floor() as i64,
        ty.floor() as i64,
    ) && d < (placed.size + 2) as f64
    {
        d += 0.5;
        tx = player.0 + dx * d;
        ty = player.1 + dy * d;
    }
    (tx, ty)
}

// ---------------------------------------------------------------- 状態機械
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum MobMode {
    Idle,
    Wander,
    Alert,
    Chase,
    Windup,
    Strike,
    Recover,
    Flee,
    Return,
}

#[derive(Clone, PartialEq, Debug)]
pub struct MobBehaviorState {
    pub mode: MobMode,
    /// このモードが終わる時刻（ms）。
    pub until: f64,
    pub pattern: Option<&'static str>,
    pub pattern_index: usize,
    pub cooldowns: HashMap<String, f64>,
    /// 現在の移動目標（タイル座標、中心基準）。
    pub tx: f64,
    pub ty: f64,
    /// strike の向き（予兆・投射物用）。
    pub dir_x: f64,
    pub dir_y: f64,
    pub enraged: bool,
    /// 凍結し始めた時刻（ms、行動時計基準）。0 は凍結していない。
    pub frozen_since: f64,
}

pub fn create_behavior_state(x: f64, y: f64) -> MobBehaviorState {
    MobBehaviorState {
        mode: MobMode::Idle,
        until: 0.0,
        pattern: None,
        pattern_index: 0,
        cooldowns: HashMap::new(),
        tx: x,
        ty: y,
        dir_x: 1.0,
        dir_y: 0.0,
        enraged: false,
        frozen_since: 0.0,
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct BehaviorEvent {
    pub kind: &'static str, // "telegraph" | "strike" | "enrage"
    pub pattern: Option<&'static str>,
    pub x: f64,
    pub y: f64,
    pub dir_x: f64,
    pub dir_y: f64,
}

pub struct BehaviorInput<'a> {
    pub def: &'a MobDef,
    pub now: f64,
    pub pos: (f64, f64),
    pub anchor: (f64, f64),
    pub player: Option<(f64, f64)>,
    /// 被弾直後などで逃走中か（非敵対用）。
    pub fleeing: bool,
    /// 中立が挑発されているか（被弾後しばらく true）。
    pub provoked: bool,
    /// 凍結中か（アイスランス）。true の間は状態機械を進めない。
    pub frozen: bool,
    pub hp_frac: f64,
    pub rng: &'a mut dyn FnMut() -> f64,
}

pub struct BehaviorOutput {
    pub state: MobBehaviorState,
    pub target: (f64, f64),
    /// タイル/秒。0 は静止。
    pub speed: f64,
    pub teleport: Option<(f64, f64)>,
    pub events: Vec<BehaviorEvent>,
}

pub const AGGRO_RANGE: f64 = 5.0;
pub const BOSS_AGGRO_RANGE: f64 = 7.0;
pub const LEASH_DISTANCE: f64 = 11.0;

fn dist(a: (f64, f64), b: (f64, f64)) -> f64 {
    (a.0 - b.0).hypot(a.1 - b.1)
}

/// 大型ほど遅い（占有が広いぶん圧迫感は速度でなく予兆と演出で出す）。
pub fn size_speed_factor(size: i64) -> f64 {
    (1.0 - ((size - 1).max(0) as f64) * 0.045).max(0.4)
}

pub fn mob_base_speed(def: &MobDef) -> f64 {
    let loco = locomotion_speed(locomotion_for(def.id)) * mob_speed_mul(def.id);
    loco * size_speed_factor(def.size)
}

pub fn step_mob_behavior(prev: &MobBehaviorState, input: BehaviorInput) -> BehaviorOutput {
    let def = input.def;
    let now = input.now;
    let pos = input.pos;
    let anchor = input.anchor;
    let player = input.player;
    let mut st = prev.clone();
    let mut events: Vec<BehaviorEvent> = Vec::new();
    let mut teleport: Option<(f64, f64)> = None;
    let boss = is_boss_mob(def);
    let hostile_active = def.temperament == MobTemperament::Hostile
        || (def.temperament == MobTemperament::Neutral && input.provoked);
    let aggro_range = if boss { BOSS_AGGRO_RANGE } else { AGGRO_RANGE };
    let dist_player = player.map(|p| dist(pos, p)).unwrap_or(f64::INFINITY);
    let dist_anchor = dist(pos, anchor);

    // 凍結ゲート: 凍結中は追跡・予兆・突進を含む一切の行動を止める。
    if input.frozen {
        if st.frozen_since == 0.0 {
            st.frozen_since = now;
        }
        return BehaviorOutput {
            state: st,
            target: pos,
            speed: 0.0,
            teleport: None,
            events: Vec::new(),
        };
    }
    if st.frozen_since != 0.0 {
        let shift = (now - st.frozen_since).max(0.0);
        st.frozen_since = 0.0;
        if shift > 0.0 {
            st.until += shift;
            for v in st.cooldowns.values_mut() {
                *v += shift;
            }
        }
    }

    // 怒り（ボス級・HP30%未満）: パターン間隔を縮める
    if boss && !st.enraged && input.hp_frac < 0.3 {
        st.enraged = true;
        events.push(BehaviorEvent {
            kind: "enrage",
            pattern: None,
            x: pos.0,
            y: pos.1,
            dir_x: st.dir_x,
            dir_y: st.dir_y,
        });
    }
    let cd_scale = if st.enraged { 0.6 } else { 1.0 };
    let base = mob_base_speed(def);

    // リーシュ: アンカーから離れすぎたら帰還（strike 中は除く）
    if st.mode != MobMode::Return
        && st.mode != MobMode::Strike
        && dist_anchor > LEASH_DISTANCE + def.size as f64
    {
        st.mode = MobMode::Return;
        st.pattern = None;
        st.until = now + 4000.0;
    }

    macro_rules! out {
        ($target:expr, $speed:expr) => {{
            let target = $target;
            let speed = $speed;
            BehaviorOutput {
                state: st,
                target,
                speed,
                teleport,
                events,
            }
        }};
    }

    match st.mode {
        MobMode::Return => {
            if dist_anchor < 1.2 || now > st.until {
                st.mode = MobMode::Idle;
                st.until = now + 600.0;
                return out!(anchor, 0.0);
            }
            out!(anchor, base * 1.9)
        }
        MobMode::Flee => {
            if !input.fleeing || player.is_none() {
                st.mode = MobMode::Wander;
                st.until = now + 500.0;
                return out!(pos, 0.0);
            }
            let p = player.unwrap();
            let dx = pos.0 - p.0;
            let dy = pos.1 - p.1;
            let len = (dx * dx + dy * dy).sqrt().max(1e-9);
            let len = if len == 0.0 { 1.0 } else { len };
            out!(
                (anchor.0 + (dx / len) * 2.5, anchor.1 + (dy / len) * 2.5),
                base * 3.0
            )
        }
        MobMode::Windup => {
            if now < st.until {
                return out!(pos, 0.0);
            }
            // strike 開始
            let pat = st.pattern;
            st.mode = MobMode::Strike;
            st.until = now
                + pat
                    .and_then(pattern_def)
                    .map(|pd| pd.strike_ms)
                    .unwrap_or(200.0);
            if let Some(pat) = pat {
                let pd = pattern_def(pat).unwrap();
                st.cooldowns
                    .insert(pat.to_string(), now + pd.cooldown_ms * cd_scale);
                events.push(BehaviorEvent {
                    kind: "strike",
                    pattern: Some(pat),
                    x: pos.0,
                    y: pos.1,
                    dir_x: st.dir_x,
                    dir_y: st.dir_y,
                });
                if pd.kind == PatternKind::Teleport {
                    if let Some(p) = player {
                        // プレイヤーの少し手前に再出現（本体が来るので接触判定は正直）
                        teleport = Some((p.0 - st.dir_x * 1.1, p.1 - st.dir_y * 1.1));
                        return out!(teleport.unwrap(), 0.0);
                    }
                }
                if pd.kind == PatternKind::Dash {
                    return out!((st.tx, st.ty), base * 7.5);
                }
            }
            out!(pos, 0.0)
        }
        MobMode::Strike => {
            if now < st.until {
                if let Some(pat) = st.pattern {
                    if pattern_def(pat).map(|pd| pd.kind) == Some(PatternKind::Dash) {
                        return out!((st.tx, st.ty), base * 7.5);
                    }
                }
                return out!(pos, 0.0);
            }
            st.mode = MobMode::Recover;
            st.until = now
                + st.pattern
                    .and_then(pattern_def)
                    .map(|pd| pd.recover_ms * cd_scale)
                    .unwrap_or(500.0);
            out!(pos, 0.0)
        }
        MobMode::Recover => {
            if now < st.until {
                return out!(pos, base * 0.25);
            }
            st.pattern = None;
            st.mode = if hostile_active && player.is_some() && dist_player <= aggro_range + 1.5 {
                MobMode::Chase
            } else {
                MobMode::Idle
            };
            st.until = now + 300.0;
            out!(pos, 0.0)
        }
        MobMode::Alert => {
            if now < st.until {
                return out!(pos, 0.0);
            }
            st.mode = MobMode::Chase;
            st.until = now + 300.0;
            out!(player.unwrap_or(pos), base * 2.0)
        }
        MobMode::Chase => {
            if !hostile_active || player.is_none() || dist_player > aggro_range + 2.5 {
                st.mode = MobMode::Return;
                st.until = now + 4000.0;
                return out!(anchor, base * 1.9);
            }
            let p = player.unwrap();
            // パターン選択: クールダウン明けのものを巡回順に探す
            let pats = patterns_for(def);
            let mut chosen = false;
            for i in 0..pats.len() {
                let idx = (st.pattern_index + i) % pats.len();
                let pat = pats[idx];
                let pd = pattern_def(pat).unwrap();
                if st.cooldowns.get(pat).copied().unwrap_or(0.0) > now {
                    continue;
                }
                if dist_player > pd.range {
                    continue;
                }
                st.pattern = Some(pat);
                st.pattern_index = idx + 1;
                let dx = p.0 - pos.0;
                let dy = p.1 - pos.1;
                let len0 = (dx * dx + dy * dy).sqrt();
                let len = if len0 == 0.0 { 1.0 } else { len0 };
                st.dir_x = dx / len;
                st.dir_y = dy / len;
                st.tx = p.0;
                st.ty = p.1;
                st.mode = MobMode::Windup;
                st.until = now + pd.windup_ms * cd_scale;
                events.push(BehaviorEvent {
                    kind: "telegraph",
                    pattern: Some(pat),
                    x: pos.0,
                    y: pos.1,
                    dir_x: st.dir_x,
                    dir_y: st.dir_y,
                });
                chosen = true;
                break;
            }
            if chosen {
                return out!(pos, 0.0);
            }
            // 投射物型しか持たない/クールダウン中は間合いを保つ種（skeleton は少し離れる）
            let keep_away = def.id == "skeleton" && dist_player < 3.0;
            if keep_away {
                let dx = pos.0 - p.0;
                let dy = pos.1 - p.1;
                let len0 = (dx * dx + dy * dy).sqrt();
                let len = if len0 == 0.0 { 1.0 } else { len0 };
                return out!((pos.0 + dx / len * 2.0, pos.1 + dy / len * 2.0), base * 1.6);
            }
            out!(p, base * 2.0)
        }
        MobMode::Idle | MobMode::Wander => {
            if input.fleeing && !hostile_active {
                if let Some(p) = player {
                    st.mode = MobMode::Flee;
                    let dx = pos.0 - p.0;
                    let dy = pos.1 - p.1;
                    let len0 = (dx * dx + dy * dy).sqrt();
                    let len = if len0 == 0.0 { 1.0 } else { len0 };
                    return out!(
                        (anchor.0 + (dx / len) * 2.5, anchor.1 + (dy / len) * 2.5),
                        base * 3.0
                    );
                }
            }
            if hostile_active && player.is_some() && dist_player <= aggro_range {
                st.mode = MobMode::Alert;
                st.until = now + if boss { 450.0 } else { 300.0 };
                return out!(pos, 0.0);
            }
            if now >= st.until {
                if st.mode == MobMode::Idle {
                    st.mode = MobMode::Wander;
                    let rng = input.rng;
                    let ang = rng() * std::f64::consts::PI * 2.0;
                    let rad = rng() * 1.3;
                    st.tx = anchor.0 + ang.cos() * rad;
                    st.ty = anchor.1 + ang.sin() * rad;
                    st.until = now + 2600.0;
                } else {
                    st.mode = MobMode::Idle;
                    let rng = input.rng;
                    st.until = now + 1200.0 + rng() * 1800.0;
                    return out!(pos, 0.0);
                }
            }
            if st.mode == MobMode::Wander {
                return out!((st.tx, st.ty), base * 0.95);
            }
            out!(pos, 0.0)
        }
    }
}

/// 既定シード（MAP_SEED）での配置ショートカット。
pub fn visible_mobs_default(x0: i64, y0: i64, x1: i64, y1: i64, is_night: bool) -> Vec<PlacedMob> {
    visible_mobs(MAP_SEED, x0, y0, x1, y1, is_night)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn catalog_validation() {
        assert_eq!(MOBS.len(), 48);
        assert!(validate_mobs().is_empty(), "{:?}", validate_mobs());
        assert!(
            validate_mob_behavior(MOBS).is_empty(),
            "{:?}",
            validate_mob_behavior(MOBS)
        );
        assert!(
            validate_mob_sprites().is_empty(),
            "{:?}",
            validate_mob_sprites()
        );
        for m in MOBS {
            assert!(mob_has_visual(m.id), "{}", m.id);
        }
    }

    #[test]
    fn size_class_and_footprint() {
        assert_eq!(mob_size_class(1), Some(MobSizeClass::Small));
        assert_eq!(mob_size_class(3), Some(MobSizeClass::Medium));
        assert_eq!(mob_size_class(20), Some(MobSizeClass::Colossal));
        let b = mob_footprint_bounds(3, 10, 10);
        assert_eq!((b.min_x, b.min_y, b.max_x, b.max_y), (9, 9, 11, 11));
        assert!(mob_occupies_tile(3, 10, 10, 11, 11));
        assert!(!mob_occupies_tile(3, 10, 10, 12, 10));
    }

    #[test]
    fn chunk_placement_deterministic() {
        let a = mobs_for_chunk(MAP_SEED, 3, -2, false);
        let b = mobs_for_chunk(MAP_SEED, 3, -2, false);
        assert_eq!(a, b);
        assert!(a.len() <= MOB_CHUNK_CAP);
        for m in &a {
            assert!(!is_near_world_spawn(m.x, m.y));
            let def = mob_by_id(&m.mob_id).unwrap();
            assert!(def.biomes.contains(&m.biome));
            assert!(def.size < LARGE_MOB_SIZE);
        }
        // 夜は昼専用が出ない。
        for m in mobs_for_chunk(MAP_SEED, 5, 5, true) {
            assert_ne!(mob_by_id(&m.mob_id).unwrap().time, "day");
        }
    }

    #[test]
    fn key_roundtrip_and_respawn() {
        let k = mob_key_of("wolf", -3, 7);
        assert_eq!(k, "wolf@-3,7");
        assert_eq!(parse_mob_key(&k), Some(("wolf".to_string(), -3, 7)));
        assert_eq!(parse_mob_key("wolf@x,7"), None);
        assert_eq!(parse_mob_key("nope@1,2"), None);
        let d1 = mob_respawn_delay_ms("wolf@-3,7");
        assert_eq!(d1, mob_respawn_delay_ms("wolf@-3,7"));
        assert!((0.0..=MOB_RESPAWN_JITTER_MS).contains(&d1));
    }

    #[test]
    fn hp_now_and_attack() {
        let slime = mob_by_id("slime").unwrap();
        assert_eq!(mob_hp_now(slime, None, 0.0), (10, true));
        let mut rng = || 0.0f64;
        let r =
            apply_mob_attack(slime, None, 8.0, 1000.0, &mut rng, Some("slime@1,1"), None).unwrap();
        assert_eq!(r.hp, 2);
        assert!(!r.dead);
        let r2 = apply_mob_attack(
            slime,
            Some(&r.state),
            8.0,
            2000.0,
            &mut rng,
            Some("slime@1,1"),
            None,
        )
        .unwrap();
        assert!(r2.dead);
        assert_eq!(r2.gained.get("slime"), Some(&1)); // rng=0 → min 個数
        assert!(
            apply_mob_attack(slime, Some(&r2.state), 8.0, 3000.0, &mut rng, None, None).is_err()
        );
        // 復活時刻を過ぎれば満タン。
        assert_eq!(
            mob_hp_now(
                slime,
                Some(&r2.state),
                2000.0 + MOB_RESPAWN_MS + MOB_RESPAWN_JITTER_MS + 1.0
            ),
            (10, true)
        );
    }

    #[test]
    fn behavior_wander_and_chase() {
        let slime = mob_by_id("slime").unwrap();
        let mut n = 0.0f64;
        let mut rng = move || {
            n += 0.13;
            n.fract()
        };
        let st = create_behavior_state(10.5, 10.5);
        let out = step_mob_behavior(
            &st,
            BehaviorInput {
                def: slime,
                now: 100.0,
                pos: (10.5, 10.5),
                anchor: (10.5, 10.5),
                player: Some((30.0, 30.0)),
                fleeing: false,
                provoked: false,
                frozen: false,
                hp_frac: 1.0,
                rng: &mut rng,
            },
        );
        // 遠くのプレイヤーには反応せず wander へ。
        assert_eq!(out.state.mode, MobMode::Wander);
        // 近づくと alert → chase。
        let st2 = create_behavior_state(10.5, 10.5);
        let out2 = step_mob_behavior(
            &st2,
            BehaviorInput {
                def: slime,
                now: 100.0,
                pos: (10.5, 10.5),
                anchor: (10.5, 10.5),
                player: Some((12.0, 10.5)),
                fleeing: false,
                provoked: false,
                frozen: false,
                hp_frac: 1.0,
                rng: &mut rng,
            },
        );
        assert_eq!(out2.state.mode, MobMode::Alert);
        // 凍結中は進まない。
        let out3 = step_mob_behavior(
            &out2.state,
            BehaviorInput {
                def: slime,
                now: 200.0,
                pos: (10.5, 10.5),
                anchor: (10.5, 10.5),
                player: Some((12.0, 10.5)),
                fleeing: false,
                provoked: false,
                frozen: true,
                hp_frac: 1.0,
                rng: &mut rng,
            },
        );
        assert_eq!(out3.speed, 0.0);
        assert_eq!(out3.state.mode, MobMode::Alert);
    }
}
