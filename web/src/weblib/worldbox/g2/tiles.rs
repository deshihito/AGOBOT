//! 原本 web/lib/worldbox/tiles.ts の移植（タイル上書きの純粋ロジック）。
//! 地形の真値は mapgen の world タイル源（原本の worldTileSource() 相当）。

use std::collections::HashMap;

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::inv::{add_item, best_tool_item, count_item, remove_item, wear_tool};
use super::items::{item_by_id, ItemDef};
use super::mapgen::{
    tile_ivs_at, world_tile_at, T_DIRT, T_GRASS, T_ROCK, T_SNOW, T_SNOW_TREE, T_TREE, T_WATER,
    WORLD_COORD_LIMIT,
};
use super::util::season_growth_mult;

pub const TREE_REGROW_MS: i64 = 6 * 3600 * 1000;
pub const ROCK_REGROW_MS: i64 = 3 * 3600 * 1000;
pub const CHOP_WOOD_COUNT: i64 = 2;
pub const CHOP_WOOD_BAREHAND: i64 = 1;
pub const MINE_STONE_COUNT: i64 = 2;
pub const TERRAIN_ROCK_HP: i64 = 60;
pub const TERRAIN_TREE_HP: i64 = 30;

pub const HARD_BLOCK_DURABILITY: i64 = 50;
pub const DEFAULT_BLOCK_HP: i64 = 10;
pub const BLOCK_MINE_DAMAGE: [i64; 5] = [6, 10, 16, 25, 40];
pub const FORTIFY_HP_STEP: i64 = 10;
pub const FORTIFY_COST: i64 = 100;
pub const FORTIFY_MAX_BONUS: i64 = 100;
pub const SIGN_TEXT_MAX: usize = 40;
pub const PLANTABLE_DECO_ID: &str = "flower";

/// 原本 fertilityGrowthFactor。
pub fn fertility_growth_factor(fertility: i64) -> f64 {
    let f = fertility.clamp(0, 100) as f64;
    1.0 - (f - 50.0) / 200.0
}

/// 原本 fertilityBonusYield。
pub fn fertility_bonus_yield(fertility: i64) -> i64 {
    if fertility >= 85 {
        2
    } else if fertility >= 65 {
        1
    } else {
        0
    }
}

/// 原本 purityBonusStone。
pub fn purity_bonus_stone(purity: i64) -> i64 {
    if purity >= 70 {
        1
    } else {
        0
    }
}

/// 原本 purityBonusCoal。
pub fn purity_bonus_coal(purity: i64) -> i64 {
    if purity >= 85 {
        1
    } else {
        0
    }
}

/// 原本 terrainMaxHp。
pub fn terrain_max_hp(tile: i64) -> i64 {
    if tile == T_ROCK {
        TERRAIN_ROCK_HP
    } else if tile == T_TREE || tile == T_SNOW_TREE {
        TERRAIN_TREE_HP
    } else {
        0
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CropState {
    #[serde(rename = "cropId")]
    pub crop_id: String,
    #[serde(rename = "plantedAt")]
    pub planted_at: i64,
    #[serde(rename = "readyAt")]
    pub ready_at: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlacedBlock {
    #[serde(rename = "itemId")]
    pub item_id: String,
    #[serde(rename = "ownerId")]
    pub owner_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hp: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fort: Option<i64>,
}

/// 原本 TileOverride。crop は「未作付けの明示 null」を区別するため二重 Option。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileOverride {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tile: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub farmland: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none", default)]
    pub crop: Option<Option<CropState>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub stump: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub block: Option<PlacedBlock>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hp: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub deco: Option<String>,
    #[serde(rename = "gateOpen", skip_serializing_if = "Option::is_none")]
    pub gate_open: Option<bool>,
    #[serde(rename = "gateAccess", skip_serializing_if = "Option::is_none")]
    pub gate_access: Option<String>,
    #[serde(rename = "signText", skip_serializing_if = "Option::is_none")]
    pub sign_text: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display: Option<String>,
    #[serde(rename = "ownerId")]
    pub owner_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub until: Option<i64>,
}

impl TileOverride {
    pub fn new(owner_id: &str) -> Self {
        Self {
            tile: None,
            farmland: None,
            crop: None,
            stump: None,
            block: None,
            hp: None,
            deco: None,
            gate_open: None,
            gate_access: None,
            sign_text: None,
            display: None,
            owner_id: owner_id.to_string(),
            until: None,
        }
    }

    pub fn to_value(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

pub type TileOverridesMap = HashMap<String, TileOverride>;

/// 原本 tileKey。
pub fn tile_key(x: i64, y: i64) -> String {
    format!("{x},{y}")
}

/// 原本 parseTileKey。
pub fn parse_tile_key(key: &str) -> Option<(i64, i64)> {
    let (a, b) = key.split_once(',')?;
    if b.contains(',') {
        return None;
    }
    let valid = |s: &str| {
        let t = s.strip_prefix('-').unwrap_or(s);
        !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
    };
    if !valid(a) || !valid(b) {
        return None;
    }
    let x: i64 = a.parse().ok()?;
    let y: i64 = b.parse().ok()?;
    if x.abs() > WORLD_COORD_LIMIT || y.abs() > WORLD_COORD_LIMIT {
        return None;
    }
    Some((x, y))
}

/// 原本 isOverrideActive。
pub fn is_override_active(ov: Option<&TileOverride>, now: i64) -> bool {
    match ov {
        None => false,
        Some(ov) => ov.until.is_none() || ov.until.unwrap() > now,
    }
}

/// 原本 effectiveTile（ワールドタイル源）。
pub fn effective_tile(overrides: &TileOverridesMap, x: i64, y: i64, now: i64) -> i64 {
    let ov = overrides.get(&tile_key(x, y));
    if is_override_active(ov, now) {
        if let Some(t) = ov.and_then(|o| o.tile) {
            return t;
        }
    }
    world_tile_at(x, y)
}

/// 原本 cropStage。
pub fn crop_stage(crop: &CropState, now: i64) -> i64 {
    if now >= crop.ready_at {
        return 2;
    }
    let span = (crop.ready_at - crop.planted_at).max(1) as f64;
    if (now - crop.planted_at) as f64 / span < 0.5 {
        0
    } else {
        1
    }
}

/// 原本 fortBonus。
pub fn fort_bonus(block: &PlacedBlock) -> i64 {
    match block.fort {
        Some(f) if f > 0 => f.min(FORTIFY_MAX_BONUS),
        _ => 0,
    }
}

/// 原本 blockMaxHp。
pub fn block_max_hp(def: &ItemDef) -> i64 {
    def.durability.unwrap_or(DEFAULT_BLOCK_HP)
}

/// 原本 blockMaxHpFor。
pub fn block_max_hp_for(block: &PlacedBlock, def: &ItemDef) -> i64 {
    block_max_hp(def) + fort_bonus(block)
}

/// 原本 blockHpFraction。
pub fn block_hp_fraction(block: &PlacedBlock) -> f64 {
    let Some(def) = item_by_id(&block.item_id) else {
        return 1.0;
    };
    let max = block_max_hp_for(block, def);
    if max <= 0 {
        return 1.0;
    }
    let hp = block.hp.unwrap_or(max);
    (hp as f64 / max as f64).clamp(0.0, 1.0)
}

/// 原本 terrainHpFraction。
pub fn terrain_hp_fraction(ov: Option<&TileOverride>, tile: i64) -> f64 {
    let max = terrain_max_hp(tile);
    if max <= 0 {
        return 1.0;
    }
    let hp = ov.and_then(|o| o.hp).unwrap_or(max);
    (hp as f64 / max as f64).clamp(0.0, 1.0)
}

/// 原本 presenceIdFor は api 側 shared にある（循環回避のためここでは引数で受ける）。
/// 原本 tileView（self_id は presenceIdFor(ownerKey) を呼び出し側で計算して渡す）。
pub fn tile_view(
    overrides: &TileOverridesMap,
    x: i64,
    y: i64,
    now: i64,
    self_id: Option<&str>,
) -> Value {
    let ov = overrides.get(&tile_key(x, y));
    let active = if is_override_active(ov, now) {
        ov
    } else {
        None
    };
    let crop = active.and_then(|o| o.crop.clone()).flatten();
    let eff_tile = effective_tile(overrides, x, y, now);
    let ivs = tile_ivs_at(x, y);
    let block = active.and_then(|o| o.block.as_ref()).map(|b| {
        let mut m = Map::new();
        m.insert("itemId".into(), json!(b.item_id));
        m.insert(
            "mine".into(),
            json!(self_id.is_some() && self_id == Some(b.owner_id.as_str())),
        );
        m.insert("hpFrac".into(), json!(block_hp_fraction(b)));
        m.insert("fort".into(), json!(fort_bonus(b)));
        if let Some(g) = active.and_then(|o| o.gate_open) {
            m.insert("gateOpen".into(), json!(g));
        }
        if let Some(g) = active.and_then(|o| o.gate_access.as_ref()) {
            m.insert("gateAccess".into(), json!(g));
        }
        if let Some(s) = active.and_then(|o| o.sign_text.as_ref()) {
            if !s.is_empty() {
                m.insert("signText".into(), json!(s));
            }
        }
        if let Some(d) = active.and_then(|o| o.display.as_ref()) {
            if !d.is_empty() {
                m.insert("display".into(), json!(d));
            }
        }
        Value::Object(m)
    });
    json!({
        "x": x,
        "y": y,
        "tile": eff_tile,
        "hpFrac": terrain_hp_fraction(active, eff_tile),
        "ivs": { "fertility": ivs.fertility, "purity": ivs.purity, "altitude": ivs.altitude },
        "farmland": active.map(|o| o.farmland == Some(true)).unwrap_or(false),
        "stump": active.map(|o| o.stump == Some(true)).unwrap_or(false),
        "crop": crop.map(|c| json!({
            "cropId": c.crop_id,
            "stage": crop_stage(&c, now),
            "ready": now >= c.ready_at,
        })),
        "block": block,
        "mine": self_id.is_some() && active.map(|o| Some(o.owner_id.as_str()) == self_id).unwrap_or(false),
    })
}

fn view_after(
    current: Option<&TileOverride>,
    key: &str,
    next: Option<&TileOverride>,
    x: i64,
    y: i64,
    now: i64,
    self_id: &str,
) -> Value {
    let mut map = TileOverridesMap::new();
    if let Some(c) = current {
        map.insert(key.to_string(), c.clone());
    }
    if let Some(n) = next {
        map.insert(key.to_string(), n.clone());
    } else {
        map.remove(key);
    }
    tile_view(&map, x, y, now, Some(self_id))
}

// ---------------------------------------------------------------- 検証・適用
/// 原本 hasTool。
pub fn has_tool(profile: &Value, kind: &str) -> bool {
    super::items::ITEMS
        .iter()
        .any(|i| i.tool == Some(kind) && count_item(profile, i.id) > 0)
}

/// 原本 bestToolTier。
pub fn best_tool_tier(profile: &Value, kind: &str) -> i64 {
    let Some(best) = best_tool_item(profile, kind) else {
        return 0;
    };
    best.tier.unwrap_or(0)
        + profile
            .get("enhance")
            .and_then(|e| e.get(best.id))
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
}

/// 原本 blockMineTool。
pub fn block_mine_tool(def: &ItemDef) -> Option<&'static str> {
    if def.durability.unwrap_or(0) < HARD_BLOCK_DURABILITY {
        return None;
    }
    Some(def.mine_tool.unwrap_or("pickaxe"))
}

/// 原本 blockMineDamage。
pub fn block_mine_damage(profile: &Value, def: &ItemDef) -> i64 {
    let tool = block_mine_tool(def);
    let tier = match tool {
        Some(t) => best_tool_tier(profile, t),
        None => best_tool_tier(profile, "axe").max(best_tool_tier(profile, "pickaxe")),
    };
    BLOCK_MINE_DAMAGE[tier.clamp(0, BLOCK_MINE_DAMAGE.len() as i64 - 1) as usize]
}

pub const FLOOR_ITEM_IDS: [&str; 6] = [
    "path_block",
    "ice_block",
    "honey_block",
    "slime_block",
    "bridge_block",
    "rail",
];

/// 原本 isFloorItem。
pub fn is_floor_item(item_id: &str) -> bool {
    FLOOR_ITEM_IDS.contains(&item_id)
}

/// 原本 isGateItem。
pub fn is_gate_item(item_id: &str) -> bool {
    item_id == "wooden_gate"
}

/// 原本 isFlowerPotItem。
pub fn is_flower_pot_item(item_id: &str) -> bool {
    item_id == "planter" || item_id == "flower_pot"
}

/// 原本 isSignItem。
pub fn is_sign_item(item_id: &str) -> bool {
    item_id == "sign_board"
}

/// 原本 isShelfItem。
pub fn is_shelf_item(item_id: &str) -> bool {
    item_id == "item_shelf"
}

/// 原本 isWellItem。
pub fn is_well_item(item_id: &str) -> bool {
    item_id == "well"
}

/// 原本 sanitizeSignText。
pub fn sanitize_sign_text(raw: Option<&str>) -> String {
    let Some(raw) = raw else { return String::new() };
    raw.chars()
        .map(|c| {
            if (c as u32) < 0x20 || c as u32 == 0x7f {
                ' '
            } else {
                c
            }
        })
        .collect::<String>()
        .trim()
        .chars()
        .take(SIGN_TEXT_MAX)
        .collect()
}

/// 原本 TileActionResult の成功側。
pub struct TileActionOk {
    pub override_: Option<TileOverride>,
    pub profile: Value,
    pub view: Value,
    pub gained: Map<String, Value>,
    pub broke: Option<String>,
}

/// 原本 TileActionResult。
pub enum TileActionResult {
    Ok(Box<TileActionOk>),
    Err(String),
}

fn err(msg: &str) -> TileActionResult {
    TileActionResult::Err(msg.to_string())
}

fn checked_tile(x_raw: Option<f64>, y_raw: Option<f64>) -> Option<(i64, i64)> {
    let (x, y) = (x_raw?, y_raw?);
    if !x.is_finite() || !y.is_finite() {
        return None;
    }
    let x = x.floor() as i64;
    let y = y.floor() as i64;
    if x.abs() > WORLD_COORD_LIMIT || y.abs() > WORLD_COORD_LIMIT {
        return None;
    }
    Some((x, y))
}

fn fnum(v: Option<&Value>) -> Option<f64> {
    v.and_then(|v| v.as_f64())
}

/// 座標引数は原本の unknown のため、数値以外は None として受ける。
pub fn raw_coord(v: Option<&Value>) -> Option<f64> {
    fnum(v)
}

struct Done<'a> {
    current: Option<&'a TileOverride>,
    key: String,
    x: i64,
    y: i64,
    now: i64,
    self_id: &'a str,
}

impl Done<'_> {
    fn done(
        &self,
        override_: Option<TileOverride>,
        profile: Value,
        gained: Map<String, Value>,
        broke: Option<String>,
    ) -> TileActionResult {
        let view = view_after(
            self.current,
            &self.key,
            override_.as_ref(),
            self.x,
            self.y,
            self.now,
            self.self_id,
        );
        TileActionResult::Ok(Box::new(TileActionOk {
            override_,
            profile,
            view,
            gained,
            broke,
        }))
    }
}

fn gained_map(entries: &[(&str, i64)]) -> Map<String, Value> {
    let mut m = Map::new();
    for (k, v) in entries {
        m.insert(k.to_string(), json!(v));
    }
    m
}

/// 原本 applyTileAction の opts。
#[derive(Default, Clone, Copy)]
pub struct TileActionOpts {
    pub supply_connected: bool,
    pub growth_mult: Option<f64>,
}

/// 原本 applyTileAction（chop / mine / till / plant / harvest）。
#[allow(clippy::too_many_arguments)]
pub fn apply_tile_action(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    action: Option<&str>,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    seed_id_raw: Option<&Value>,
    now: i64,
    opts: TileActionOpts,
) -> TileActionResult {
    let action = match action {
        Some(a @ ("chop" | "mine" | "till" | "plant" | "harvest")) => a,
        _ => return err("invalid_action"),
    };
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let key = tile_key(x, y);
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    let base = world_tile_at(x, y);
    let eff = active.and_then(|a| a.tile).unwrap_or(base);
    let done_ctx = Done {
        current,
        key: key.clone(),
        x,
        y,
        now,
        self_id,
    };
    match action {
        "chop" => {
            if eff != T_TREE && eff != T_SNOW_TREE {
                return err("tile_blocked");
            }
            let axe = best_tool_item(profile, "axe");
            let dmg = BLOCK_MINE_DAMAGE[best_tool_tier(profile, "axe")
                .clamp(0, BLOCK_MINE_DAMAGE.len() as i64 - 1)
                as usize];
            let worn = if axe.is_some() {
                let w = wear_tool(profile, "axe");
                (w.profile, w.broke_item_id)
            } else {
                (profile.clone(), None)
            };
            let hp_now = active
                .and_then(|a| a.hp)
                .unwrap_or(TERRAIN_TREE_HP)
                .min(TERRAIN_TREE_HP);
            if hp_now - dmg > 0 {
                let mut next = active
                    .cloned()
                    .unwrap_or_else(|| TileOverride::new(self_id));
                next.hp = Some(hp_now - dmg);
                next.owner_id = self_id.to_string();
                return done_ctx.done(Some(next), worn.0, Map::new(), worn.1);
            }
            let count = if axe.is_some() {
                CHOP_WOOD_COUNT
            } else {
                CHOP_WOOD_BAREHAND
            };
            let mut next = TileOverride::new(self_id);
            next.tile = Some(if eff == T_SNOW_TREE { T_SNOW } else { T_GRASS });
            next.stump = Some(true);
            next.until = Some(now + TREE_REGROW_MS);
            done_ctx.done(
                Some(next),
                add_item(&worn.0, "wood", count),
                gained_map(&[("wood", count)]),
                worn.1,
            )
        }
        "mine" => {
            if eff != T_ROCK {
                return err("tile_blocked");
            }
            if !has_tool(profile, "pickaxe") {
                return err("tool_required");
            }
            let dmg = BLOCK_MINE_DAMAGE[best_tool_tier(profile, "pickaxe")
                .clamp(0, BLOCK_MINE_DAMAGE.len() as i64 - 1)
                as usize];
            let worn = wear_tool(profile, "pickaxe");
            let hp_now = active
                .and_then(|a| a.hp)
                .unwrap_or(TERRAIN_ROCK_HP)
                .min(TERRAIN_ROCK_HP);
            if hp_now - dmg > 0 {
                let mut next = active
                    .cloned()
                    .unwrap_or_else(|| TileOverride::new(self_id));
                next.hp = Some(hp_now - dmg);
                next.owner_id = self_id.to_string();
                return done_ctx.done(Some(next), worn.profile, Map::new(), worn.broke_item_id);
            }
            let mut next = TileOverride::new(self_id);
            next.tile = Some(T_DIRT);
            next.until = Some(now + ROCK_REGROW_MS);
            let ivs = tile_ivs_at(x, y);
            let stone_count = MINE_STONE_COUNT
                + purity_bonus_stone(ivs.purity)
                + if opts.supply_connected { 1 } else { 0 };
            let coal_count = purity_bonus_coal(ivs.purity);
            let mut next_profile = add_item(&worn.profile, "stone", stone_count);
            let mut gained = gained_map(&[("stone", stone_count)]);
            if coal_count > 0 {
                next_profile = add_item(&next_profile, "coal", coal_count);
                gained.insert("coal".into(), json!(coal_count));
            }
            done_ctx.done(Some(next), next_profile, gained, worn.broke_item_id)
        }
        "till" => {
            if eff != T_GRASS && eff != T_DIRT {
                return err("tile_blocked");
            }
            if active.map(|a| a.farmland == Some(true)).unwrap_or(false) {
                return err("tile_blocked");
            }
            if active.map(|a| a.crop.is_some()).unwrap_or(false) {
                return err("tile_blocked");
            }
            if active.map(|a| a.block.is_some()).unwrap_or(false) {
                return err("tile_blocked");
            }
            if !has_tool(profile, "hoe") {
                return err("tool_required");
            }
            let worn = wear_tool(profile, "hoe");
            let mut next = TileOverride::new(self_id);
            if let Some(t) = active.and_then(|a| a.tile) {
                next.tile = Some(t);
            }
            next.farmland = Some(true);
            next.crop = Some(None);
            done_ctx.done(Some(next), worn.profile, Map::new(), worn.broke_item_id)
        }
        "plant" => {
            let farmland = active.map(|a| a.farmland == Some(true)).unwrap_or(false);
            let has_crop = active
                .map(|a| matches!(a.crop, Some(Some(_))))
                .unwrap_or(false);
            if !farmland || has_crop {
                return err("tile_blocked");
            }
            let seed_id = seed_id_raw.and_then(|v| v.as_str());
            let Some(crop_def) = seed_id.and_then(super::items::crop_by_seed_id) else {
                return err("unknown_seed");
            };
            let Some(removed) = remove_item(profile, crop_def.seed_id, 1) else {
                return err("not_enough_items");
            };
            let active = active.unwrap();
            let mut next = active.clone();
            next.farmland = Some(true);
            next.crop = Some(Some(CropState {
                crop_id: crop_def.id.to_string(),
                planted_at: now,
                ready_at: now
                    + (crop_def.growth_minutes
                        * 60_000.0
                        * season_growth_mult(crop_def.season, now)
                        * fertility_growth_factor(tile_ivs_at(x, y).fertility)
                        * opts.growth_mult.unwrap_or(1.0))
                    .round() as i64,
            }));
            next.owner_id = self_id.to_string();
            done_ctx.done(Some(next), removed, Map::new(), None)
        }
        "harvest" => {
            let crop = active.and_then(|a| a.crop.clone()).flatten();
            let Some(crop) = crop else {
                return err("no_crop");
            };
            if let Some(a) = active {
                if a.owner_id != self_id {
                    return err("not_owner");
                }
            }
            if now < crop.ready_at {
                return err("not_ready");
            }
            let Some(crop_def) = super::items::crop_by_id(&crop.crop_id) else {
                return err("no_crop");
            };
            let active = active.unwrap();
            let mut next = active.clone();
            next.farmland = Some(true);
            next.crop = Some(None);
            next.owner_id = self_id.to_string();
            let total = crop_def.produce_count
                + fertility_bonus_yield(tile_ivs_at(x, y).fertility)
                + if opts.supply_connected { 1 } else { 0 };
            done_ctx.done(
                Some(next),
                add_item(profile, crop_def.produce_id, total),
                gained_map(&[(crop_def.produce_id, total)]),
                None,
            )
        }
        _ => unreachable!(),
    }
}

/// 原本 applyPlaceBlock。
#[allow(clippy::too_many_arguments)]
pub fn apply_place_block(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    item_id_raw: Option<&Value>,
    now: i64,
    on_capital: bool,
) -> TileActionResult {
    let held = item_id_raw.and_then(|v| v.as_str()).and_then(item_by_id);
    let def = held.and_then(|h| match h.places_block {
        Some(pb) => item_by_id(pb),
        None => Some(h),
    });
    let (Some(held), Some(def)) = (held, def) else {
        return err("unknown_block");
    };
    if def.category != "block" && !def.facility {
        return err("unknown_block");
    }
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let key = tile_key(x, y);
    if on_capital {
        return err("on_capital");
    }
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    if active.map(|a| a.block.is_some()).unwrap_or(false) {
        return err("tile_blocked");
    }
    if active.map(|a| a.crop.is_some()).unwrap_or(false) {
        return err("tile_blocked");
    }
    if active.map(|a| a.farmland == Some(true)).unwrap_or(false) {
        return err("tile_blocked");
    }
    if active.map(|a| a.stump == Some(true)).unwrap_or(false) {
        return err("tile_blocked");
    }
    let eff = active
        .and_then(|a| a.tile)
        .unwrap_or_else(|| world_tile_at(x, y));
    let placeable = [T_GRASS, T_DIRT, super::mapgen::T_SAND, T_SNOW].contains(&eff)
        || (def.id == "bridge_block" && eff == T_WATER);
    if !placeable {
        return err("tile_blocked");
    }
    let Some(removed) = remove_item(profile, held.id, 1) else {
        return err("not_enough_items");
    };
    let mut next = active
        .cloned()
        .unwrap_or_else(|| TileOverride::new(self_id));
    next.block = Some(PlacedBlock {
        item_id: def.id.to_string(),
        owner_id: self_id.to_string(),
        hp: Some(block_max_hp(def)),
        fort: None,
    });
    next.owner_id = self_id.to_string();
    let done_ctx = Done {
        current,
        key,
        x,
        y,
        now,
        self_id,
    };
    done_ctx.done(Some(next), removed, Map::new(), None)
}

/// 原本 applyMineBlock の ctx。
#[derive(Default, Clone, Copy)]
pub struct MineBlockContext {
    pub war_break_allowed: bool,
    pub container_break_allowed: bool,
}

/// 原本 applyMineBlock。
#[allow(clippy::too_many_arguments)]
pub fn apply_mine_block(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    now: i64,
    ctx: MineBlockContext,
) -> TileActionResult {
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let key = tile_key(x, y);
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    let (Some(active), Some(block)) = (active, active.and_then(|a| a.block.clone())) else {
        return err("no_block");
    };
    if block.owner_id != self_id && !ctx.war_break_allowed && !ctx.container_break_allowed {
        return err("not_owner");
    }
    let Some(def) = item_by_id(&block.item_id) else {
        return err("no_block");
    };
    let tool = block_mine_tool(def);
    if let Some(t) = tool {
        if !has_tool(profile, t) {
            return err("tool_required");
        }
    }
    let wear_kind: Option<&str> = match tool {
        Some(t) => Some(t),
        None => {
            if best_tool_item(profile, "axe").is_some()
                || best_tool_item(profile, "pickaxe").is_some()
            {
                Some(
                    if best_tool_tier(profile, "axe") >= best_tool_tier(profile, "pickaxe") {
                        "axe"
                    } else {
                        "pickaxe"
                    },
                )
            } else {
                None
            }
        }
    };
    let worn = match wear_kind {
        Some(k) => {
            let w = wear_tool(profile, k);
            (w.profile, w.broke_item_id)
        }
        None => (profile.clone(), None),
    };
    let max_hp = block_max_hp_for(&block, def);
    let hp_now = block.hp.unwrap_or(max_hp).min(max_hp);
    let hp_next = hp_now - block_mine_damage(profile, def);
    let done_ctx = Done {
        current,
        key,
        x,
        y,
        now,
        self_id,
    };
    if hp_next > 0 {
        let mut next = active.clone();
        let mut b = block.clone();
        b.hp = Some(hp_next);
        next.block = Some(b);
        next.owner_id = self_id.to_string();
        return done_ctx.done(Some(next), worn.0, Map::new(), worn.1);
    }
    let mut rest = active.clone();
    rest.block = None;
    rest.deco = None;
    rest.sign_text = None;
    rest.display = None;
    rest.gate_open = None;
    rest.gate_access = None;
    rest.owner_id = self_id.to_string();
    let empty = rest.tile.is_none()
        && rest.farmland != Some(true)
        && rest.crop.is_none()
        && rest.stump != Some(true)
        && rest.until.is_none();
    let next = if empty { None } else { Some(rest) };
    done_ctx.done(
        next,
        add_item(&worn.0, def.id, 1),
        gained_map(&[(def.id, 1)]),
        worn.1,
    )
}

/// 原本 applyDrawWater。
pub fn apply_draw_water(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    now: i64,
) -> TileActionResult {
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let key = tile_key(x, y);
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    let well = active
        .and_then(|a| a.block.as_ref())
        .map(|b| is_well_item(&b.item_id))
        .unwrap_or(false);
    if !well {
        return err("no_block");
    }
    let Some(removed) = remove_item(profile, "bucket", 1) else {
        return err("not_enough_items");
    };
    let done_ctx = Done {
        current,
        key,
        x,
        y,
        now,
        self_id,
    };
    done_ctx.done(
        Some(active.unwrap().clone()),
        add_item(&removed, "water_bucket", 1),
        gained_map(&[("water_bucket", 1)]),
        None,
    )
}

/// 原本 applySetSign。
#[allow(clippy::too_many_arguments)]
pub fn apply_set_sign(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    text_raw: Option<&Value>,
    now: i64,
) -> TileActionResult {
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let key = tile_key(x, y);
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    let sign = active
        .and_then(|a| a.block.as_ref())
        .map(|b| is_sign_item(&b.item_id))
        .unwrap_or(false);
    if !sign {
        return err("no_block");
    }
    let active = active.unwrap();
    if active.block.as_ref().unwrap().owner_id != self_id {
        return err("not_owner");
    }
    let text = sanitize_sign_text(text_raw.and_then(|v| v.as_str()));
    let mut next = active.clone();
    next.sign_text = if text.is_empty() { None } else { Some(text) };
    let done_ctx = Done {
        current,
        key,
        x,
        y,
        now,
        self_id,
    };
    done_ctx.done(Some(next), profile.clone(), Map::new(), None)
}

/// 原本 applyDisplayAction。
#[allow(clippy::too_many_arguments)]
pub fn apply_display_action(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    action: &str,
    item_id_raw: Option<&Value>,
    now: i64,
) -> TileActionResult {
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let key = tile_key(x, y);
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    let shelf = active
        .and_then(|a| a.block.as_ref())
        .map(|b| is_shelf_item(&b.item_id))
        .unwrap_or(false);
    if !shelf {
        return err("no_block");
    }
    let active = active.unwrap();
    if active.block.as_ref().unwrap().owner_id != self_id {
        return err("not_owner");
    }
    let done_ctx = Done {
        current,
        key,
        x,
        y,
        now,
        self_id,
    };
    if action == "set_display" {
        if active.display.is_some() {
            return err("tile_blocked");
        }
        let Some(def) = item_id_raw.and_then(|v| v.as_str()).and_then(item_by_id) else {
            return err("unknown_block");
        };
        let Some(removed) = remove_item(profile, def.id, 1) else {
            return err("not_enough_items");
        };
        let mut next = active.clone();
        next.display = Some(def.id.to_string());
        return done_ctx.done(Some(next), removed, Map::new(), None);
    }
    let Some(shown) = active.display.clone() else {
        return err("tile_blocked");
    };
    let mut next = active.clone();
    next.display = None;
    done_ctx.done(
        Some(next),
        add_item(profile, &shown, 1),
        gained_map(&[(shown.as_str(), 1)]),
        None,
    )
}

/// 原本 applyFlowerAction。
#[allow(clippy::too_many_arguments)]
pub fn apply_flower_action(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    action: &str,
    now: i64,
) -> TileActionResult {
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let key = tile_key(x, y);
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    let (Some(active), Some(block)) = (active, active.and_then(|a| a.block.clone())) else {
        return err("no_block");
    };
    if !is_flower_pot_item(&block.item_id) {
        return err("no_block");
    }
    if block.owner_id != self_id {
        return err("not_owner");
    }
    let done_ctx = Done {
        current,
        key,
        x,
        y,
        now,
        self_id,
    };
    if action == "plant_flower" {
        if active.deco.is_some() {
            return err("tile_blocked");
        }
        let Some(removed) = remove_item(profile, PLANTABLE_DECO_ID, 1) else {
            return err("not_enough_items");
        };
        let mut next = active.clone();
        next.deco = Some(PLANTABLE_DECO_ID.to_string());
        return done_ctx.done(Some(next), removed, Map::new(), None);
    }
    if active.deco.is_none() {
        return err("tile_blocked");
    }
    let mut next = active.clone();
    next.deco = None;
    done_ctx.done(
        Some(next),
        add_item(profile, PLANTABLE_DECO_ID, 1),
        gained_map(&[(PLANTABLE_DECO_ID, 1)]),
        None,
    )
}

/// 原本 applyFortify。
pub fn apply_fortify(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    now: i64,
) -> TileActionResult {
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let key = tile_key(x, y);
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    let (Some(active), Some(block)) = (active, active.and_then(|a| a.block.clone())) else {
        return err("no_block");
    };
    if block.owner_id != self_id {
        return err("not_owner");
    }
    let Some(def) = item_by_id(&block.item_id) else {
        return err("no_block");
    };
    let bonus = fort_bonus(&block);
    if bonus >= FORTIFY_MAX_BONUS {
        return err("fortify_max");
    }
    let step = FORTIFY_HP_STEP.min(FORTIFY_MAX_BONUS - bonus);
    let max_before = block_max_hp_for(&block, def);
    let hp_now = block.hp.unwrap_or(max_before).min(max_before);
    let mut next = active.clone();
    let mut b = block.clone();
    b.fort = Some(bonus + step);
    b.hp = Some(hp_now + step);
    next.block = Some(b);
    let done_ctx = Done {
        current,
        key,
        x,
        y,
        now,
        self_id,
    };
    done_ctx.done(Some(next), profile.clone(), Map::new(), None)
}

/// 原本 applyToggleGate。
#[allow(clippy::too_many_arguments)]
pub fn apply_toggle_gate(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    now: i64,
    gate_allowed: bool,
) -> TileActionResult {
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let key = tile_key(x, y);
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    let gate = active
        .and_then(|a| a.block.as_ref())
        .map(|b| is_gate_item(&b.item_id))
        .unwrap_or(false);
    if !gate {
        return err("no_block");
    }
    if !gate_allowed {
        return err("not_allowed");
    }
    let active = active.unwrap();
    let mut next = active.clone();
    next.gate_open = Some(active.gate_open != Some(true));
    let done_ctx = Done {
        current,
        key,
        x,
        y,
        now,
        self_id,
    };
    done_ctx.done(Some(next), profile.clone(), Map::new(), None)
}

/// 原本 applySetGateAccess。
#[allow(clippy::too_many_arguments)]
pub fn apply_set_gate_access(
    current: Option<&TileOverride>,
    profile: &Value,
    self_id: &str,
    x_raw: Option<&Value>,
    y_raw: Option<&Value>,
    access_raw: Option<&Value>,
    now: i64,
) -> TileActionResult {
    let Some((x, y)) = checked_tile(raw_coord(x_raw), raw_coord(y_raw)) else {
        return err("invalid_tile");
    };
    let access = access_raw.and_then(|v| v.as_str());
    if !matches!(access, Some("public") | Some("union") | Some("owner")) {
        return err("invalid_request");
    }
    let key = tile_key(x, y);
    let active = if is_override_active(current, now) {
        current
    } else {
        None
    };
    let gate = active
        .and_then(|a| a.block.as_ref())
        .map(|b| is_gate_item(&b.item_id))
        .unwrap_or(false);
    if !gate {
        return err("no_block");
    }
    let active = active.unwrap();
    if active.block.as_ref().unwrap().owner_id != self_id {
        return err("not_owner");
    }
    let mut next = active.clone();
    next.gate_access = if access == Some("public") {
        None
    } else {
        Some(access.unwrap().to_string())
    };
    let done_ctx = Done {
        current,
        key,
        x,
        y,
        now,
        self_id,
    };
    done_ctx.done(Some(next), profile.clone(), Map::new(), None)
}

// ---------------------------------------------------------------- 保存形式
fn parse_crop_state(raw: &Value) -> Option<CropState> {
    let v = raw.as_object()?;
    let def = super::items::crop_by_id(v.get("cropId")?.as_str()?)?;
    let planted = v.get("plantedAt").and_then(|n| n.as_f64())?;
    let ready = v.get("readyAt").and_then(|n| n.as_f64())?;
    if !planted.is_finite() || !ready.is_finite() {
        return None;
    }
    Some(CropState {
        crop_id: def.id.to_string(),
        planted_at: planted as i64,
        ready_at: ready as i64,
    })
}

fn parse_placed_block(raw: &Value) -> Option<PlacedBlock> {
    let v = raw.as_object()?;
    let def = item_by_id(v.get("itemId")?.as_str()?)?;
    if def.category != "block" && !def.facility {
        return None;
    }
    let owner = v.get("ownerId")?.as_str()?;
    if owner.is_empty() {
        return None;
    }
    let mut out = PlacedBlock {
        item_id: def.id.to_string(),
        owner_id: owner.to_string(),
        hp: None,
        fort: None,
    };
    if let Some(hp) = v.get("hp").and_then(|n| n.as_f64()) {
        if hp.is_finite() && hp > 0.0 {
            out.hp = Some(hp.floor() as i64);
        }
    }
    if let Some(f) = v.get("fort").and_then(|n| n.as_f64()) {
        if f.is_finite() && f > 0.0 {
            out.fort = Some((f.floor() as i64).min(FORTIFY_MAX_BONUS));
        }
    }
    Some(out)
}

/// 原本 parseTileOverride。
pub fn parse_tile_override(raw: Option<&Value>) -> Option<TileOverride> {
    let data: Value = match raw {
        Some(Value::String(s)) => serde_json::from_str(s).ok()?,
        Some(other) => other.clone(),
        None => return None,
    };
    let v = data.as_object()?;
    let owner = v.get("ownerId")?.as_str()?;
    if owner.is_empty() {
        return None;
    }
    let mut out = TileOverride::new(owner);
    if let Some(t) = v.get("tile").and_then(|n| n.as_f64()) {
        if t.is_finite() && (0.0..=T_SNOW_TREE as f64).contains(&t) {
            out.tile = Some(t.floor() as i64);
        }
    }
    if v.get("farmland") == Some(&json!(true)) {
        out.farmland = Some(true);
    }
    if v.get("stump") == Some(&json!(true)) {
        out.stump = Some(true);
    }
    if let Some(b) = v.get("block") {
        if !b.is_null() {
            if let Some(block) = parse_placed_block(b) {
                out.block = Some(block);
            }
        }
    }
    match v.get("crop") {
        Some(Value::Null) => out.crop = Some(None),
        Some(c) => {
            if let Some(crop) = parse_crop_state(c) {
                out.crop = Some(Some(crop));
            }
        }
        None => {}
    }
    if v.get("deco").and_then(|d| d.as_str()) == Some("flower") {
        out.deco = Some("flower".to_string());
    }
    if v.get("gateOpen") == Some(&json!(true)) {
        out.gate_open = Some(true);
    }
    if let Some(g @ ("union" | "owner")) = v.get("gateAccess").and_then(|g| g.as_str()) {
        out.gate_access = Some(g.to_string());
    }
    if let Some(s) = v.get("signText").and_then(|s| s.as_str()) {
        let text = sanitize_sign_text(Some(s));
        if !text.is_empty() {
            out.sign_text = Some(text);
        }
    }
    if let Some(d) = v.get("display").and_then(|d| d.as_str()) {
        if item_by_id(d).is_some() {
            out.display = Some(d.to_string());
        }
    }
    if let Some(hp) = v.get("hp").and_then(|n| n.as_f64()) {
        if hp.is_finite() && hp > 0.0 {
            out.hp = Some(hp.floor() as i64);
        }
    }
    if let Some(u) = v.get("until").and_then(|n| n.as_f64()) {
        if u.is_finite() {
            out.until = Some(u as i64);
        }
    }
    Some(out)
}

/// 原本 parseTileOverrides。
pub fn parse_tile_overrides(rows: &[(String, Value)]) -> TileOverridesMap {
    let mut out = TileOverridesMap::new();
    for (key, raw) in rows {
        if parse_tile_key(key).is_none() {
            continue;
        }
        if let Some(ov) = parse_tile_override(Some(raw)) {
            out.insert(key.clone(), ov);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weblib::worldbox::g2::inv::parse_profile;

    #[test]
    fn tile_key_roundtrip() {
        assert_eq!(tile_key(-3, 12), "-3,12");
        assert_eq!(parse_tile_key("-3,12"), Some((-3, 12)));
        assert_eq!(parse_tile_key("a,b"), None);
    }

    #[test]
    fn chop_without_axe() {
        // 木タイルを探す（雪原帯より南: y が小さいと雪木になる）
        let mut found = None;
        for y in 300..3000 {
            for x in 0..500 {
                if world_tile_at(x, y) == T_TREE {
                    found = Some((x, y));
                    break;
                }
            }
            if found.is_some() {
                break;
            }
        }
        let (x, y) = found.expect("tree tile");
        let profile = parse_profile(None);
        let r = apply_tile_action(
            None,
            &profile,
            "selfid",
            Some("chop"),
            Some(&json!(x)),
            Some(&json!(y)),
            None,
            1000,
            TileActionOpts::default(),
        );
        match r {
            TileActionResult::Ok(ok) => {
                // 素手ダメージ6 < 樹木HP30 なので1回では倒れない
                assert_eq!(ok.override_.as_ref().unwrap().hp, Some(24));
            }
            TileActionResult::Err(e) => panic!("unexpected err {e}"),
        }
    }
}
