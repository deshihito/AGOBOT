//! 原本 web/lib/worldbox/containers.ts の移植（収納コンテナの純粋ロジック）。

use serde_json::{json, Map, Value};

use super::inv::{inv_of, Slot, HOTBAR_SLOTS, STACK_MAX, STORAGE_SLOTS};
use super::items::item_by_id;

/// 原本 CONTAINER_DEFS（アイテム ID → 容量）。
pub fn container_capacity(item_id: &str) -> i64 {
    match item_id {
        "crate" => 8,
        "barrel" => 10,
        "chest_box" => 15,
        "storage_chest" => 20,
        _ => 0,
    }
}

/// 原本 isContainerItem。
pub fn is_container_item(item_id: &str) -> bool {
    container_capacity(item_id) > 0
}

/// 原本 ContainerState。
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerState {
    pub owner_id: String,
    pub slots: Vec<Slot>,
    pub access: Option<String>,
}

impl ContainerState {
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("ownerId".into(), json!(self.owner_id));
        m.insert(
            "slots".into(),
            Value::Array(
                self.slots
                    .iter()
                    .map(|s| match s {
                        Some((id, count)) => json!({ "id": id, "count": count }),
                        None => Value::Null,
                    })
                    .collect(),
            ),
        );
        if let Some(a) = &self.access {
            if a == "union" || a == "owner" {
                m.insert("access".into(), json!(a));
            }
        }
        Value::Object(m)
    }
}

/// 原本 emptyContainer。
pub fn empty_container(owner_id: &str, item_id: &str) -> ContainerState {
    ContainerState {
        owner_id: owner_id.to_string(),
        slots: vec![None; container_capacity(item_id).max(0) as usize],
        access: None,
    }
}

/// 原本 containerIsEmpty。
pub fn container_is_empty(state: Option<&ContainerState>) -> bool {
    match state {
        None => true,
        Some(s) => s.slots.iter().all(|s| s.is_none()),
    }
}

fn clamp_container_int(v: Option<&Value>, min: i64, max: i64, fallback: i64) -> i64 {
    match v.and_then(|v| v.as_f64()) {
        Some(n) if n.is_finite() => (n.floor() as i64).clamp(min, max),
        _ => fallback,
    }
}

fn parse_container_slot(raw: &Value) -> Slot {
    let v = raw.as_object()?;
    let id = v.get("id").and_then(|i| i.as_str())?;
    item_by_id(id)?;
    let n = clamp_container_int(v.get("count"), 1, STACK_MAX, 0);
    if n > 0 {
        Some((id.to_string(), n))
    } else {
        None
    }
}

/// 原本 parseContainerState。
pub fn parse_container_state(raw: Option<&Value>, item_id: &str) -> Option<ContainerState> {
    let capacity = container_capacity(item_id);
    if capacity == 0 {
        return None;
    }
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
    let slots_raw = v.get("slots")?.as_array()?;
    let mut slots: Vec<Slot> = vec![None; capacity as usize];
    for (i, s) in slots_raw.iter().take(capacity as usize).enumerate() {
        slots[i] = parse_container_slot(s);
    }
    let mut out = ContainerState {
        owner_id: owner.to_string(),
        slots,
        access: None,
    };
    if let Some(a @ ("union" | "owner")) = v.get("access").and_then(|a| a.as_str()) {
        out.access = Some(a.to_string());
    }
    Some(out)
}

/// 原本 serializeContainerState。
pub fn serialize_container_state(state: &ContainerState) -> String {
    state.to_value().to_string()
}

/// 原本 ContainerSlotRef。
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerSlotRef {
    pub side: String,
    pub index: usize,
}

/// 原本 parseContainerSlotRef。
pub fn parse_container_slot_ref(raw: Option<&Value>, capacity: usize) -> Option<ContainerSlotRef> {
    let v = raw?.as_object()?;
    let side = v.get("side").and_then(|s| s.as_str())?;
    if side != "profile_hotbar" && side != "profile_storage" && side != "container" {
        return None;
    }
    let index_n = v.get("index").and_then(|i| i.as_f64())?;
    if !index_n.is_finite() {
        return None;
    }
    let index = index_n.floor() as i64;
    let max = match side {
        "profile_hotbar" => HOTBAR_SLOTS as i64,
        "profile_storage" => STORAGE_SLOTS as i64,
        _ => capacity as i64,
    };
    if index < 0 || index >= max {
        return None;
    }
    Some(ContainerSlotRef {
        side: side.to_string(),
        index: index as usize,
    })
}

fn normalize_slots(slots: &[Slot], size: usize) -> Vec<Slot> {
    let mut out: Vec<Slot> = vec![None; size];
    for (i, s) in slots.iter().take(size).enumerate() {
        out[i] = s.clone();
    }
    out
}

fn container_slot_total(slots: &[Slot], item_id: &str) -> i64 {
    slots
        .iter()
        .filter_map(|s| s.as_ref())
        .filter(|(id, _)| id == item_id)
        .map(|(_, n)| *n)
        .sum()
}

/// 原本 moveContainerSlot の戻り値。
pub struct MovedContainer {
    pub profile: Value,
    pub container: ContainerState,
}

/// 原本 moveContainerSlot。
pub fn move_container_slot(
    profile: &Value,
    container: &ContainerState,
    from_raw: Option<&Value>,
    to_raw: Option<&Value>,
) -> Option<MovedContainer> {
    let capacity = container.slots.len();
    let from = parse_container_slot_ref(from_raw, capacity)?;
    let to = parse_container_slot_ref(to_raw, capacity)?;
    let unchanged = || MovedContainer {
        profile: profile.clone(),
        container: container.clone(),
    };
    if from.side == to.side && from.index == to.index {
        return Some(unchanged());
    }
    let (hotbar0, storage0, _) = inv_of(profile);
    let mut hotbar = normalize_slots(&hotbar0, HOTBAR_SLOTS);
    let mut storage = normalize_slots(&storage0, STORAGE_SLOTS);
    let mut cslots = normalize_slots(&container.slots, capacity);
    let get =
        |side: &str, hotbar: &[Slot], storage: &[Slot], cslots: &[Slot], index: usize| -> Slot {
            match side {
                "profile_hotbar" => hotbar[index].clone(),
                "profile_storage" => storage[index].clone(),
                _ => cslots[index].clone(),
            }
        };
    let src = get(&from.side, &hotbar, &storage, &cslots, from.index);
    let Some(src) = src else {
        return Some(unchanged());
    };
    let dst = get(&to.side, &hotbar, &storage, &cslots, to.index);
    let mut touched: Vec<String> = vec![src.0.clone()];
    if let Some(d) = &dst {
        if !touched.contains(&d.0) {
            touched.push(d.0.clone());
        }
    }
    let mut before: Vec<(String, i64)> = Vec::new();
    for id in &touched {
        before.push((
            id.clone(),
            container_slot_total(&hotbar, id) + container_slot_total(&storage, id),
        ));
    }
    let set = |side: &str,
               hotbar: &mut Vec<Slot>,
               storage: &mut Vec<Slot>,
               cslots: &mut Vec<Slot>,
               index: usize,
               v: Slot| {
        match side {
            "profile_hotbar" => hotbar[index] = v,
            "profile_storage" => storage[index] = v,
            _ => cslots[index] = v,
        }
    };
    match &dst {
        Some(d) if d.0 != src.0 => {
            set(
                &to.side,
                &mut hotbar,
                &mut storage,
                &mut cslots,
                to.index,
                Some(src.clone()),
            );
            set(
                &from.side,
                &mut hotbar,
                &mut storage,
                &mut cslots,
                from.index,
                Some(d.clone()),
            );
        }
        Some(d) => {
            let moved = (STACK_MAX - d.1).min(src.1);
            if moved <= 0 {
                return Some(unchanged());
            }
            set(
                &to.side,
                &mut hotbar,
                &mut storage,
                &mut cslots,
                to.index,
                Some((d.0.clone(), d.1 + moved)),
            );
            let rest = src.1 - moved;
            set(
                &from.side,
                &mut hotbar,
                &mut storage,
                &mut cslots,
                from.index,
                if rest > 0 {
                    Some((src.0.clone(), rest))
                } else {
                    None
                },
            );
        }
        None => {
            set(
                &to.side,
                &mut hotbar,
                &mut storage,
                &mut cslots,
                to.index,
                Some(src.clone()),
            );
            set(
                &from.side,
                &mut hotbar,
                &mut storage,
                &mut cslots,
                from.index,
                None,
            );
        }
    }
    let mut items = profile
        .get("items")
        .and_then(|v| v.as_object().cloned())
        .unwrap_or_default();
    for (id, before_n) in &before {
        let after = container_slot_total(&hotbar, id) + container_slot_total(&storage, id);
        let base = items
            .get(id)
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
            .max(*before_n);
        let next = base + (after - before_n);
        if next > 0 {
            items.insert(id.clone(), json!(next));
        } else {
            items.remove(id);
        }
    }
    let mut next_profile = profile.as_object().cloned().unwrap_or_default();
    next_profile.insert(
        "hotbar".into(),
        Value::Array(
            hotbar
                .iter()
                .map(|s| match s {
                    Some((id, count)) => json!({ "id": id, "count": count }),
                    None => Value::Null,
                })
                .collect(),
        ),
    );
    next_profile.insert(
        "storage".into(),
        Value::Array(
            storage
                .iter()
                .map(|s| match s {
                    Some((id, count)) => json!({ "id": id, "count": count }),
                    None => Value::Null,
                })
                .collect(),
        ),
    );
    next_profile.insert("items".into(), Value::Object(items));
    Some(MovedContainer {
        profile: Value::Object(next_profile),
        container: ContainerState {
            owner_id: container.owner_id.clone(),
            slots: cslots,
            access: container.access.clone(),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weblib::worldbox::g2::inv::parse_profile;

    #[test]
    fn capacity_and_parse() {
        assert_eq!(container_capacity("barrel"), 10);
        assert_eq!(container_capacity("rock"), 0);
        let raw = json!({ "ownerId": "abc", "slots": [{ "id": "wood", "count": 3 }] });
        let st = parse_container_state(Some(&raw), "crate").unwrap();
        assert_eq!(st.slots.len(), 8);
        assert_eq!(st.slots[0], Some(("wood".to_string(), 3)));
    }

    #[test]
    fn move_slot_between_profile_and_container() {
        let profile = parse_profile(None);
        let profile = crate::weblib::worldbox::g2::inv::add_item(&profile, "wood", 5);
        let container = empty_container("owner", "crate");
        let moved = move_container_slot(
            &profile,
            &container,
            Some(&json!({ "side": "profile_hotbar", "index": 0 })),
            Some(&json!({ "side": "container", "index": 0 })),
        )
        .unwrap();
        assert_eq!(moved.container.slots[0], Some(("wood".to_string(), 5)));
    }
}
