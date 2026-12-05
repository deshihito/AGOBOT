//! タイル上書きのモデル（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/tiles.ts の TileOverride 解釈と
//! サーバー web/src/weblib/worldbox/g2/tiles.rs の JSON 形式。
//! 取得・保持（窓マージ）は worldbox.rs 側、ここは解釈だけを持つ。

use std::collections::HashMap;

use serde_json::Value;

use crate::wb_items::placed_block_solid;
use crate::wb_mapgen::{world_tile_at, T_ROCK, T_SNOW_TREE, T_TREE};

/// 作物の状態。
#[derive(Debug, Clone, PartialEq)]
pub struct CropState {
    pub crop_id: String,
    pub planted_at: f64,
    pub ready_at: f64,
}

/// 設置されたブロック/施設。
#[derive(Debug, Clone, PartialEq)]
pub struct PlacedBlock {
    pub item_id: String,
    pub owner_id: String,
    pub hp: Option<f64>,
    pub fort: Option<f64>,
}

/// 1タイルの上書き。無い項目は「地形どおり・素の状態」。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TileOverride {
    pub tile: Option<i64>,
    pub farmland: Option<bool>,
    /// 二重 Option: None = 未設定、Some(None) = 「畑だが未作付け」の明示。
    pub crop: Option<Option<CropState>>,
    pub stump: Option<bool>,
    pub block: Option<PlacedBlock>,
    pub hp: Option<f64>,
    pub deco: Option<String>,
    pub gate_open: Option<bool>,
    pub gate_access: Option<String>,
    pub sign_text: Option<String>,
    pub display: Option<String>,
    pub owner_id: Option<String>,
    pub until: Option<f64>,
}

/// "x,y" キー。
pub fn tile_key(x: i64, y: i64) -> String {
    format!("{x},{y}")
}

fn num(v: Option<&Value>) -> Option<f64> {
    v.and_then(|x| x.as_f64()).filter(|n| n.is_finite())
}

fn text(v: Option<&Value>) -> Option<String> {
    v.and_then(|x| x.as_str()).map(|s| s.to_string())
}

/// JSON → TileOverride（サーバーの形式。未知の項目は無視する）。
pub fn parse_override(raw: &Value) -> TileOverride {
    let get = |k: &str| raw.get(k);
    let crop = match get("crop") {
        None => None,
        Some(Value::Null) => Some(None),
        Some(c) => Some(Some(CropState {
            crop_id: text(c.get("cropId")).unwrap_or_default(),
            planted_at: num(c.get("plantedAt")).unwrap_or(0.0),
            ready_at: num(c.get("readyAt")).unwrap_or(0.0),
        })),
    };
    let block = get("block").and_then(|b| {
        let item_id = text(b.get("itemId"))?;
        Some(PlacedBlock {
            item_id,
            owner_id: text(b.get("ownerId")).unwrap_or_default(),
            hp: num(b.get("hp")),
            fort: num(b.get("fort")),
        })
    });
    TileOverride {
        tile: get("tile").and_then(|v| v.as_i64()),
        farmland: get("farmland").and_then(|v| v.as_bool()),
        crop,
        stump: get("stump").and_then(|v| v.as_bool()),
        block,
        hp: num(get("hp")),
        deco: text(get("deco")),
        gate_open: get("gateOpen").and_then(|v| v.as_bool()),
        gate_access: text(get("gateAccess")),
        sign_text: text(get("signText")),
        display: text(get("display")),
        owner_id: text(get("ownerId")),
        until: num(get("until")),
    }
}

/// 上書きがまだ効いているか（until を過ぎたら地形に戻る）。
pub fn is_override_active(ov: Option<&TileOverride>, now: f64) -> bool {
    match ov {
        None => false,
        Some(ov) => ov.until.map(|u| u > now).unwrap_or(true),
    }
}

/// そのタイルの実効地形（上書き優先、失効・未設定なら生成地形）。
pub fn effective_tile(overrides: &HashMap<String, TileOverride>, x: i64, y: i64, now: f64) -> i64 {
    let ov = overrides.get(&tile_key(x, y));
    if is_override_active(ov, now) {
        if let Some(t) = ov.and_then(|o| o.tile) {
            return t;
        }
    }
    world_tile_at(x, y)
}

/// 作物の成長段階 0=芽 1=若葉 2=収穫可。
pub fn crop_stage(crop: &CropState, now: f64) -> i64 {
    if now >= crop.ready_at {
        return 2;
    }
    let span = (crop.ready_at - crop.planted_at).max(1.0);
    if (now - crop.planted_at) / span < 0.5 {
        0
    } else {
        1
    }
}

/// 地形の最大 HP（HP 制の対象でなければ 0）。
pub fn terrain_max_hp(tile: i64) -> f64 {
    if tile == T_ROCK {
        60.0
    } else if tile == T_TREE || tile == T_SNOW_TREE {
        30.0
    } else {
        0.0
    }
}

/// 地形（岩・木）の残り HP 割合。hp 未設定・対象外は 1。
pub fn terrain_hp_fraction(ov: &TileOverride, tile: i64) -> f64 {
    let max = terrain_max_hp(tile);
    if max <= 0.0 {
        return 1.0;
    }
    let hp = ov.hp.unwrap_or(max);
    (hp / max).clamp(0.0, 1.0)
}

/// そのタイルの設置ブロックが移動の固体か（原本 syncBlockBlocked の規則:
/// placedBlockSolid、または門が開いていないとき）。
pub fn override_block_solid(ov: &TileOverride) -> bool {
    let Some(block) = &ov.block else {
        return false;
    };
    if placed_block_solid(&block.item_id) {
        return true;
    }
    crate::wb_items::is_gate_item(&block.item_id) && ov.gate_open != Some(true)
}

/// 窓マージ（原本 refreshTiles: 窓内の既存キーを削除してから応答をマージ）。
pub fn merge_window(
    overrides: &mut HashMap<String, TileOverride>,
    x0: i64,
    y0: i64,
    x1: i64,
    y1: i64,
    incoming: &HashMap<String, TileOverride>,
) {
    overrides.retain(|k, _| {
        let mut parts = k.split(',');
        let kx = parts.next().and_then(|s| s.parse::<i64>().ok());
        let ky = parts.next().and_then(|s| s.parse::<i64>().ok());
        match (kx, ky) {
            (Some(kx), Some(ky)) => !(kx >= x0 && kx <= x1 && ky >= y0 && ky <= y1),
            _ => true,
        }
    });
    for (k, v) in incoming {
        overrides.insert(k.clone(), v.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn parse_and_activity() {
        let ov = parse_override(&json!({
            "tile": 0, "farmland": true, "crop": null, "ownerId": "u1", "until": 5000.0
        }));
        assert_eq!(ov.tile, Some(0));
        assert_eq!(ov.crop, Some(None));
        assert!(is_override_active(Some(&ov), 4000.0));
        assert!(!is_override_active(Some(&ov), 5000.0));
        assert!(!is_override_active(None, 0.0));
    }

    #[test]
    fn crop_stages() {
        let c = CropState {
            crop_id: "wheat".into(),
            planted_at: 1000.0,
            ready_at: 3000.0,
        };
        assert_eq!(crop_stage(&c, 1500.0), 0);
        assert_eq!(crop_stage(&c, 2500.0), 1);
        assert_eq!(crop_stage(&c, 3000.0), 2);
    }

    #[test]
    fn effective_tile_prefers_override() {
        let mut map = HashMap::new();
        map.insert(
            tile_key(512, 512),
            TileOverride {
                tile: Some(3),
                ..Default::default()
            },
        );
        assert_eq!(effective_tile(&map, 512, 512, 0.0), 3);
        // (512,512) の生成地形は草（オラクル）。
        assert_eq!(effective_tile(&HashMap::new(), 512, 512, 0.0), 0);
    }

    #[test]
    fn gate_open_passes() {
        let mut ov = TileOverride {
            block: Some(PlacedBlock {
                item_id: "wooden_gate".into(),
                owner_id: "u".into(),
                hp: None,
                fort: None,
            }),
            ..Default::default()
        };
        // 門は placedBlockSolid では非固体だが、閉じていれば固体（原本
        // syncBlockBlocked の第2分岐）。開けば通過できる。
        assert!(override_block_solid(&ov));
        ov.gate_open = Some(true);
        assert!(!override_block_solid(&ov));
        ov.block = Some(PlacedBlock {
            item_id: "stone_block".into(),
            owner_id: "u".into(),
            hp: None,
            fort: None,
        });
        assert!(override_block_solid(&ov));
    }

    #[test]
    fn window_merge_replaces_inside_only() {
        let mut map = HashMap::new();
        map.insert(tile_key(10, 10), TileOverride::default());
        map.insert(tile_key(500, 500), TileOverride::default());
        let mut incoming = HashMap::new();
        incoming.insert(
            tile_key(11, 10),
            TileOverride {
                stump: Some(true),
                ..Default::default()
            },
        );
        merge_window(&mut map, 0, 0, 127, 127, &incoming);
        assert!(!map.contains_key(&tile_key(10, 10)));
        assert!(map.contains_key(&tile_key(11, 10)));
        assert!(map.contains_key(&tile_key(500, 500)));
    }

    #[test]
    fn terrain_hp() {
        let ov = TileOverride {
            hp: Some(30.0),
            ..Default::default()
        };
        assert_eq!(terrain_hp_fraction(&ov, T_ROCK), 0.5);
        assert_eq!(terrain_hp_fraction(&ov, 0), 1.0);
        assert_eq!(terrain_hp_fraction(&TileOverride::default(), T_ROCK), 1.0);
    }
}
