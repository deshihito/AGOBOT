//! 原本 web/lib/worldbox/warp.ts の移植（ユニオンポーター・帰還の純粋ロジック）。

use serde_json::Value;

use super::mapgen::{is_solid_map_tile, WORLD_COORD_LIMIT};
use super::util::find_free_near_world;

pub const PORTER_PLACE_RANGE: i64 = 8;
pub const HOME_WARP_COMBAT_COOLDOWN_MS: i64 = 15_000;
pub const HOME_WARP_COOLDOWN_MS: i64 = 60_000;

/// 原本 UnionPorter。
#[derive(Debug, Clone, PartialEq)]
pub struct UnionPorter {
    pub x: i64,
    pub y: i64,
    pub by: String,
    pub at: i64,
}

impl UnionPorter {
    pub fn to_value(&self) -> Value {
        serde_json::json!({
            "x": self.x,
            "y": self.y,
            "by": self.by,
            "at": self.at,
        })
    }
}

/// 原本 parsePorter。
pub fn parse_porter(raw: Option<&Value>) -> Option<UnionPorter> {
    let data: Value = match raw {
        Some(Value::String(s)) => serde_json::from_str(s).ok()?,
        Some(other) => other.clone(),
        None => return None,
    };
    let v = data.as_object()?;
    let x = v.get("x").and_then(|n| n.as_f64())?;
    let y = v.get("y").and_then(|n| n.as_f64())?;
    if x.fract() != 0.0 || y.fract() != 0.0 {
        return None;
    }
    if x.abs() > WORLD_COORD_LIMIT as f64 || y.abs() > WORLD_COORD_LIMIT as f64 {
        return None;
    }
    let by = v.get("by").and_then(|b| b.as_str())?;
    if by.is_empty() {
        return None;
    }
    let at = v.get("at").and_then(|n| n.as_f64())?;
    if !at.is_finite() || at <= 0.0 {
        return None;
    }
    Some(UnionPorter {
        x: x as i64,
        y: y as i64,
        by: by.to_string(),
        at: at.floor() as i64,
    })
}

/// 原本 porterInRange。
pub fn porter_in_range(from_x: i64, from_y: i64, tx: i64, ty: i64) -> bool {
    (tx - from_x).abs().max((ty - from_y).abs()) <= PORTER_PLACE_RANGE
}

/// 原本 porterTileError。
pub fn porter_tile_error(tile_id: i64, has_block: bool) -> Option<&'static str> {
    if has_block {
        return Some("blocked_tile");
    }
    if is_solid_map_tile(tile_id) {
        return Some("blocked_tile");
    }
    None
}

/// 原本 porterDestination（ワールドタイル源、swim: true）。
pub fn porter_destination(porter: &UnionPorter) -> (f64, f64) {
    find_free_near_world(porter.x as f64 + 0.5, porter.y as f64 + 0.5, true)
}

/// 原本 homeDestination（ワールドタイル源、swim: true）。
pub fn home_destination(respawn_x: f64, respawn_y: f64) -> (f64, f64) {
    find_free_near_world(respawn_x, respawn_y, true)
}
