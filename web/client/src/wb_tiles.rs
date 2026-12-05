//! タイル上書きのモデル（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/tiles.ts の TileOverride 解釈と
//! サーバー web/src/weblib/worldbox/g2/tiles.rs の JSON 形式。
//! 取得・保持（窓マージ）は worldbox.rs 側、ここは解釈だけを持つ。

use std::collections::HashMap;

use serde_json::Value;

use crate::wb_items::{item_by_id, placed_block_solid, ToolKind};
use crate::wb_mapgen::{
    tile_ivs_at, world_tile_at, TileIvs, T_DIRT, T_GRASS, T_ROCK, T_SAND, T_SNOW, T_SNOW_TREE,
    T_TREE, T_WATER,
};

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

// ---------------------------------------------------------------- タイルビューと行為判定
// tiles.ts の tileView / actionForTile / blockHpFraction / fortBonus。

/// 要塞化1回で上乗せする最大 HP。
pub const FORTIFY_HP_STEP: i64 = 10;
/// 要塞化1回の価格（コイン）。
pub const FORTIFY_COST: i64 = 100;
/// 要塞化で上乗せできる最大 HP の上限。
pub const FORTIFY_MAX_BONUS: i64 = 100;
/// 耐久が未定義の設置物（家具など）の最大 HP。
pub const DEFAULT_BLOCK_HP: i64 = 10;

/// そのブロックの要塞化ボーナス（上限で丸める）。
pub fn fort_bonus(block: &PlacedBlock) -> i64 {
    let Some(f) = block.fort else { return 0 };
    if !f.is_finite() || f <= 0.0 {
        return 0;
    }
    (f.floor() as i64).min(FORTIFY_MAX_BONUS)
}

/// 設置ブロックの最大 HP（= アイテムの耐久。未定義は既定値）＋要塞化。
pub fn block_max_hp_for(block: &PlacedBlock) -> i64 {
    let Some(def) = item_by_id(&block.item_id) else {
        return DEFAULT_BLOCK_HP;
    };
    def.durability.unwrap_or(DEFAULT_BLOCK_HP) + fort_bonus(block)
}

/// 設置ブロックの残り HP 割合（1 = 無傷）。hp 未設定の旧データは満タン。
pub fn block_hp_fraction(block: &PlacedBlock) -> f64 {
    if item_by_id(&block.item_id).is_none() {
        return 1.0;
    }
    let max = block_max_hp_for(block);
    if max <= 0 {
        return 1.0;
    }
    let hp = block.hp.unwrap_or(max as f64);
    (hp / max as f64).clamp(0.0, 1.0)
}

/// ビュー側の設置ブロック情報。
#[derive(Debug, Clone, PartialEq)]
pub struct BlockView {
    pub item_id: String,
    pub mine: bool,
    pub hp_frac: f64,
    pub gate_open: Option<bool>,
    pub gate_access: Option<String>,
    pub sign_text: Option<String>,
    pub display: Option<String>,
    pub fort: i64,
}

/// ビュー側の作物情報。
#[derive(Debug, Clone, PartialEq)]
pub struct CropView {
    pub crop_id: String,
    pub stage: i64,
    pub ready: bool,
}

/// クライアント描画・行為判定用のタイルビュー。
#[derive(Debug, Clone, PartialEq)]
pub struct TileView {
    pub x: i64,
    pub y: i64,
    pub tile: i64,
    pub farmland: bool,
    pub stump: bool,
    pub crop: Option<CropView>,
    pub block: Option<BlockView>,
    pub hp_frac: f64,
    pub ivs: TileIvs,
    pub mine: bool,
}

/// タイルビューを作る。self_id はサーバーが返した自分の ID
/// （原本 WorldBoxClient は tileView の後に block.mine を selfId で再判定する）。
pub fn tile_view(
    overrides: &HashMap<String, TileOverride>,
    x: i64,
    y: i64,
    now: f64,
    self_id: Option<&str>,
) -> TileView {
    let ov = overrides.get(&tile_key(x, y));
    let active = if is_override_active(ov, now) {
        ov
    } else {
        None
    };
    let eff = effective_tile(overrides, x, y, now);
    let crop = active
        .and_then(|o| o.crop.clone())
        .flatten()
        .map(|c| CropView {
            ready: now >= c.ready_at,
            stage: crop_stage(&c, now),
            crop_id: c.crop_id.clone(),
        });
    let block = active.and_then(|o| o.block.as_ref()).map(|b| BlockView {
        item_id: b.item_id.clone(),
        mine: self_id.map(|s| s == b.owner_id).unwrap_or(false),
        hp_frac: block_hp_fraction(b),
        gate_open: active.and_then(|o| o.gate_open),
        gate_access: active.and_then(|o| o.gate_access.clone()),
        sign_text: active.and_then(|o| o.sign_text.clone()),
        display: active.and_then(|o| o.display.clone()),
        fort: fort_bonus(b),
    });
    TileView {
        x,
        y,
        tile: eff,
        hp_frac: active.map(|o| terrain_hp_fraction(o, eff)).unwrap_or(1.0),
        ivs: tile_ivs_at(x, y),
        farmland: active.map(|o| o.farmland == Some(true)).unwrap_or(false),
        stump: active.map(|o| o.stump == Some(true)).unwrap_or(false),
        crop,
        block,
        mine: match (self_id, active) {
            (Some(s), Some(o)) => o.owner_id.as_deref() == Some(s),
            _ => false,
        },
    }
}

/// タップで起きる行為（原本 TileContextAction）。
#[derive(Debug, Clone, PartialEq)]
pub enum TileContextAction {
    Act {
        action: &'static str,
        seed_id: Option<String>,
        item_id: Option<String>,
    },
    PlantPicker,
}

/// 選択中の枠（道具 or 種 or ブロック）とタイルの状態から行為を決める。
/// 優先順: 収穫 → ブロック（門/採掘）→ 作付け → ブロック設置 → 道具行為。
pub fn action_for_tile(
    view: &TileView,
    tool: Option<ToolKind>,
    seed_id: Option<&str>,
    block_id: Option<&str>,
) -> Option<TileContextAction> {
    let act = |action: &'static str| {
        Some(TileContextAction::Act {
            action,
            seed_id: None,
            item_id: None,
        })
    };
    if view.crop.as_ref().map(|c| c.ready).unwrap_or(false) {
        return act("harvest");
    }
    if let Some(block) = &view.block {
        let mining_tool = matches!(tool, Some(ToolKind::Axe) | Some(ToolKind::Pickaxe));
        if crate::wb_items::is_gate_item(&block.item_id) && !(block.mine && mining_tool) {
            return act("toggle_gate");
        }
        if block.mine && mining_tool {
            return act("mine_block");
        }
        return None;
    }
    if view.farmland && view.crop.is_none() {
        if let Some(seed) = seed_id {
            return Some(TileContextAction::Act {
                action: "plant",
                seed_id: Some(seed.to_string()),
                item_id: None,
            });
        }
        return Some(TileContextAction::PlantPicker);
    }
    if view.crop.is_some() {
        return None;
    }
    if let Some(bid) = block_id {
        if !view.farmland && !view.stump {
            let placeable = matches!(view.tile, T_GRASS | T_DIRT | T_SAND | T_SNOW)
                || (bid == "bridge_block" && view.tile == T_WATER);
            if placeable {
                return Some(TileContextAction::Act {
                    action: "place_block",
                    seed_id: None,
                    item_id: Some(bid.to_string()),
                });
            }
        }
    }
    if view.tile == T_TREE || view.tile == T_SNOW_TREE {
        return act("chop");
    }
    let tool = tool?;
    if view.tile == T_ROCK && tool == ToolKind::Pickaxe {
        return act("mine");
    }
    if (view.tile == T_GRASS || view.tile == T_DIRT) && !view.farmland && tool == ToolKind::Hoe {
        return act("till");
    }
    None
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
    fn tile_view_and_actions() {
        let mut map = HashMap::new();
        // 自分の畑＋収穫可能な作物。
        map.insert(
            tile_key(5, 5),
            TileOverride {
                farmland: Some(true),
                crop: Some(Some(CropState {
                    crop_id: "wheat".into(),
                    planted_at: 0.0,
                    ready_at: 1000.0,
                })),
                owner_id: Some("me".into()),
                ..Default::default()
            },
        );
        let v = tile_view(&map, 5, 5, 2000.0, Some("me"));
        assert!(v.farmland && v.mine);
        assert!(v.crop.as_ref().unwrap().ready);
        assert_eq!(
            action_for_tile(&v, None, None, None),
            Some(TileContextAction::Act {
                action: "harvest",
                seed_id: None,
                item_id: None
            })
        );
        // 未成熟なら何もしない。
        let v2 = tile_view(&map, 5, 5, 500.0, Some("me"));
        assert_eq!(action_for_tile(&v2, None, None, None), None);
        // 自分のブロックは採掘道具でのみ掘れる。剣では掘らない。
        map.insert(
            tile_key(6, 5),
            TileOverride {
                block: Some(PlacedBlock {
                    item_id: "wooden_chest".into(),
                    owner_id: "me".into(),
                    hp: None,
                    fort: Some(25.0),
                }),
                ..Default::default()
            },
        );
        let v3 = tile_view(&map, 6, 5, 0.0, Some("me"));
        assert_eq!(v3.block.as_ref().unwrap().fort, 25);
        assert_eq!(
            action_for_tile(&v3, Some(ToolKind::Pickaxe), None, None),
            Some(TileContextAction::Act {
                action: "mine_block",
                seed_id: None,
                item_id: None
            })
        );
        assert_eq!(
            action_for_tile(&v3, Some(ToolKind::Sword), None, None),
            None
        );
        // 他人のブロックは触れない。
        let v4 = tile_view(&map, 6, 5, 0.0, Some("other"));
        assert_eq!(
            action_for_tile(&v4, Some(ToolKind::Pickaxe), None, None),
            None
        );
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
