//! 原本 web/lib/worldbox/ground-items.ts の移植（地面ドロップの純粋ロジック）。

use serde_json::{json, Value};

pub const GROUND_ITEMS_CAP: usize = 200;
pub const GROUND_ITEM_TTL_MS: i64 = 24 * 60 * 60 * 1000;
pub const GROUND_PICKUP_RANGE: i64 = 2;

/// 原本 GroundItem。
#[derive(Debug, Clone, PartialEq)]
pub struct GroundItem {
    pub id: String,
    pub item_id: String,
    pub count: i64,
    pub x: i64,
    pub y: i64,
    pub at: i64,
}

impl GroundItem {
    pub fn to_value(&self) -> Value {
        json!({
            "id": self.id,
            "itemId": self.item_id,
            "count": self.count,
            "x": self.x,
            "y": self.y,
            "at": self.at,
        })
    }
}

/// 原本 parseGroundItem。
pub fn parse_ground_item(raw: &Value) -> Option<GroundItem> {
    let v = raw.as_object()?;
    let id = v.get("id")?.as_str()?;
    if id.is_empty() || id.chars().count() > 64 {
        return None;
    }
    let item_id = v.get("itemId")?.as_str()?;
    if item_id.is_empty() {
        return None;
    }
    let count = v.get("count")?.as_f64()?;
    let x = v.get("x")?.as_f64()?;
    let y = v.get("y")?.as_f64()?;
    let at = v.get("at")?.as_f64()?;
    if !count.is_finite() || !x.is_finite() || !y.is_finite() || !at.is_finite() {
        return None;
    }
    let c = count.floor() as i64;
    if c < 1 {
        return None;
    }
    Some(GroundItem {
        id: id.to_string(),
        item_id: item_id.to_string(),
        count: c,
        x: x.floor() as i64,
        y: y.floor() as i64,
        at: at.floor() as i64,
    })
}

/// 原本 parseGroundItems（保存値は { items: [...] } の包み）。
pub fn parse_ground_items(raw: Option<&Value>) -> Vec<GroundItem> {
    let Some(v) = raw.and_then(|r| r.as_object()) else {
        return Vec::new();
    };
    let Some(arr) = v.get("items").and_then(|i| i.as_array()) else {
        return Vec::new();
    };
    arr.iter().filter_map(parse_ground_item).collect()
}

/// 原本 serializeGroundItems。
pub fn serialize_ground_items(items: &[GroundItem]) -> Value {
    json!({ "items": items.iter().map(|i| i.to_value()).collect::<Vec<_>>() })
}

/// 原本 pruneGroundItems。
pub fn prune_ground_items(items: &[GroundItem], now: i64) -> Vec<GroundItem> {
    items
        .iter()
        .filter(|i| now - i.at < GROUND_ITEM_TTL_MS)
        .cloned()
        .collect()
}

/// 原本 addGroundItem。
pub fn add_ground_item(items: &[GroundItem], item: GroundItem, now: i64) -> Vec<GroundItem> {
    let mut next = prune_ground_items(items, now);
    next.push(item);
    if next.len() > GROUND_ITEMS_CAP {
        next = next.split_off(next.len() - GROUND_ITEMS_CAP);
    }
    next
}

/// 原本 takeGroundItem。
pub fn take_ground_item(items: &[GroundItem], id: &str) -> Option<(GroundItem, Vec<GroundItem>)> {
    let idx = items.iter().position(|i| i.id == id)?;
    let mut rest = items.to_vec();
    let item = rest.remove(idx);
    Some((item, rest))
}

/// 原本 canPickupAt。
pub fn can_pickup_at(item: &GroundItem, px: i64, py: i64) -> bool {
    (item.x - px).abs().max((item.y - py).abs()) <= GROUND_PICKUP_RANGE
}
