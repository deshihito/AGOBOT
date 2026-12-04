//! 原本 web/lib/worldbox/rails.ts の移植（線路の連結成分・首都接続・
//! ワープ検証）。呼び出し側が有効な上書きだけに絞ったマップを渡す前提で、
//! ここでは block.itemId === "rail" だけを見る。

use std::collections::{HashMap, HashSet};

use super::tiles::TileOverride;

pub const RAIL_ITEM_ID: &str = "rail";
pub const RAIL_STOPS_LIMIT: usize = 30;

const DIRS4: [(i64, i64); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

pub fn parse_key(key: &str) -> Option<(i64, i64)> {
    let (a, b) = key.split_once(',')?;
    let valid = |s: &str| {
        let t = s.strip_prefix('-').unwrap_or(s);
        !t.is_empty() && t.chars().all(|c| c.is_ascii_digit())
    };
    if !valid(a) || !valid(b) || b.contains(',') {
        return None;
    }
    Some((a.parse().ok()?, b.parse().ok()?))
}

/// 原本 railKeysOf。
pub fn rail_keys_of(overrides: &HashMap<String, TileOverride>) -> HashSet<String> {
    overrides
        .iter()
        .filter(|(_, ov)| ov.block.as_ref().map(|b| b.item_id.as_str()) == Some(RAIL_ITEM_ID))
        .map(|(k, _)| k.clone())
        .collect()
}

/// 原本 isRailAt。
pub fn is_rail_at(overrides: &HashMap<String, TileOverride>, x: i64, y: i64) -> bool {
    overrides
        .get(&format!("{x},{y}"))
        .and_then(|ov| ov.block.as_ref())
        .map(|b| b.item_id == RAIL_ITEM_ID)
        .unwrap_or(false)
}

/// 原本 railComponent。JS の Set 挿入順（pop ベースの DFS 順）を Vec で再現。
pub fn rail_component(overrides: &HashMap<String, TileOverride>, start_key: &str) -> Vec<String> {
    let rails = rail_keys_of(overrides);
    let mut component: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    if !rails.contains(start_key) {
        return component;
    }
    let mut stack: Vec<String> = vec![start_key.to_string()];
    seen.insert(start_key.to_string());
    component.push(start_key.to_string());
    while let Some(key) = stack.pop() {
        let Some(pos) = parse_key(&key) else { continue };
        for (dx, dy) in DIRS4 {
            let nk = format!("{},{}", pos.0 + dx, pos.1 + dy);
            if rails.contains(&nk) && !seen.contains(&nk) {
                seen.insert(nk.clone());
                component.push(nk.clone());
                stack.push(nk);
            }
        }
    }
    component
}

/// 原本 componentTouchesCapital。
pub fn component_touches_capital(component: &[String], capital: (i64, i64)) -> bool {
    component.iter().any(|key| {
        parse_key(key)
            .map(|pos| (pos.0 - capital.0).abs().max((pos.1 - capital.1).abs()) <= 1)
            .unwrap_or(false)
    })
}

/// 原本 isSupplyConnected。
pub fn is_supply_connected(
    overrides: &HashMap<String, TileOverride>,
    capital: (i64, i64),
    x: i64,
    y: i64,
) -> bool {
    for dy in -1..=1 {
        for dx in -1..=1 {
            if dx == 0 && dy == 0 {
                continue;
            }
            if !is_rail_at(overrides, x + dx, y + dy) {
                continue;
            }
            let component = rail_component(overrides, &format!("{},{}", x + dx, y + dy));
            if component_touches_capital(&component, capital) {
                return true;
            }
        }
    }
    false
}

/// 原本 RailStop。
#[derive(Debug, Clone, PartialEq)]
pub struct RailStop {
    pub x: i64,
    pub y: i64,
    pub capital: bool,
}

/// 原本 railStops。
pub fn rail_stops(
    overrides: &HashMap<String, TileOverride>,
    from_key: &str,
    capital: Option<(i64, i64)>,
) -> Vec<RailStop> {
    let Some(from) = parse_key(from_key) else {
        return Vec::new();
    };
    let component = rail_component(overrides, from_key);
    let mut stops: Vec<RailStop> = Vec::new();
    for key in &component {
        if key == from_key {
            continue;
        }
        let Some(pos) = parse_key(key) else { continue };
        stops.push(RailStop {
            x: pos.0,
            y: pos.1,
            capital: capital
                .map(|c| (pos.0 - c.0).abs().max((pos.1 - c.1).abs()) <= 1)
                .unwrap_or(false),
        });
    }
    stops.sort_by_key(|s| (s.x - from.0).abs() + (s.y - from.1).abs());
    stops.truncate(RAIL_STOPS_LIMIT);
    stops
}

/// 原本 railRideError。
pub fn rail_ride_error(
    overrides: &HashMap<String, TileOverride>,
    from_key: &str,
    to_key: &str,
) -> Option<&'static str> {
    let from_ok = parse_key(from_key)
        .map(|(x, y)| is_rail_at(overrides, x, y))
        .unwrap_or(false);
    let to_ok = parse_key(to_key)
        .map(|(x, y)| is_rail_at(overrides, x, y))
        .unwrap_or(false);
    if !from_ok || !to_ok {
        return Some("not_on_rail");
    }
    if from_key == to_key {
        return None;
    }
    let component = rail_component(overrides, from_key);
    if component.iter().any(|k| k == to_key) {
        None
    } else {
        Some("not_connected")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weblib::worldbox::g2::tiles::{PlacedBlock, TileOverride};

    fn rail_override() -> TileOverride {
        let mut o = TileOverride::new("p1");
        o.block = Some(PlacedBlock {
            item_id: "rail".to_string(),
            owner_id: "p1".to_string(),
            hp: None,
            fort: None,
        });
        o
    }

    #[test]
    fn component_and_stops() {
        let mut map = HashMap::new();
        for x in 0..3 {
            map.insert(format!("{x},0"), rail_override());
        }
        let comp = rail_component(&map, "0,0");
        assert_eq!(comp.len(), 3);
        let stops = rail_stops(&map, "0,0", None);
        assert_eq!(stops.len(), 2);
        assert_eq!(stops[0].x, 1);
        assert_eq!(rail_ride_error(&map, "0,0", "2,0"), None);
        assert_eq!(rail_ride_error(&map, "0,0", "9,9"), Some("not_on_rail"));
    }
}
