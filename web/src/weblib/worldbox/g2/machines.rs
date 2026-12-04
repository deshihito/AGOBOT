//! 原本 web/lib/worldbox/machines.ts の移植（装置プログラム・遅延評価・
//! バッファ転送の純粋ロジック）。

use serde_json::{json, Map, Value};

use super::inv::Slot;
use super::items::{crop_by_id, crop_by_seed_id};
use super::tiles::TileOverride;

pub const MACHINE_ITEM_ID: &str = "auto_harvester";
pub const MACHINE_SENSOR_RADIUS: i64 = 4;
pub const MACHINE_ALERT_COOLDOWN_MS: i64 = 300_000;
pub const MACHINE_BUFFER_ALERT_THRESHOLD: i64 = 20;
pub const DEVICE_INTERVAL_CHOICES: [i64; 3] = [30, 60, 300];

/// 原本 isMachineItem。
pub fn is_machine_item(item_id: &str) -> bool {
    item_id == MACHINE_ITEM_ID
}

/// 原本 DeviceProgram。
#[derive(Debug, Clone, PartialEq)]
pub struct DeviceProgram {
    pub trigger: String,
    pub action: String,
    pub interval_sec: i64,
    pub enabled: bool,
    pub auto_store: bool,
}

impl DeviceProgram {
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("version".into(), json!(1));
        m.insert("trigger".into(), json!(self.trigger));
        m.insert("action".into(), json!(self.action));
        m.insert("intervalSec".into(), json!(self.interval_sec));
        m.insert("enabled".into(), json!(self.enabled));
        m.insert("autoStore".into(), json!(self.auto_store));
        Value::Object(m)
    }
}

/// 原本 defaultProgram。
pub fn default_program() -> DeviceProgram {
    DeviceProgram {
        trigger: "mature".to_string(),
        action: "harvest".to_string(),
        interval_sec: 60,
        enabled: true,
        auto_store: false,
    }
}

/// 原本 parseProgram。
pub fn parse_program(raw: Option<&Value>) -> DeviceProgram {
    let base = default_program();
    let Some(v) = raw.and_then(|r| r.as_object()) else {
        return base;
    };
    let trigger = match v.get("trigger").and_then(|t| t.as_str()) {
        Some(t @ ("mature" | "intruder" | "buffer_full")) => t.to_string(),
        _ => base.trigger.clone(),
    };
    let action = match v.get("action").and_then(|t| t.as_str()) {
        Some(a @ ("harvest" | "harvest_replant" | "discord_alert")) => a.to_string(),
        _ => base.action.clone(),
    };
    let interval_sec = match v.get("intervalSec").and_then(|n| n.as_f64()) {
        Some(n) if DEVICE_INTERVAL_CHOICES.contains(&(n as i64)) && n.fract() == 0.0 => n as i64,
        _ => base.interval_sec,
    };
    DeviceProgram {
        trigger,
        action,
        interval_sec,
        enabled: v.get("enabled").and_then(|e| e.as_bool()) != Some(false),
        auto_store: v.get("autoStore").and_then(|e| e.as_bool()) == Some(true),
    }
}

fn base64url_encode(bytes: &[u8]) -> String {
    use base64::Engine;
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(bytes)
}

fn base64url_decode(s: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let cleaned: String = s.chars().filter(|c| *c != '=').collect();
    base64::engine::general_purpose::URL_SAFE_NO_PAD
        .decode(cleaned.as_bytes())
        .ok()
}

/// 原本 encodeProgram。
pub fn encode_program(program: &DeviceProgram) -> String {
    let json = program.to_value().to_string();
    format!("WB1.{}", base64url_encode(json.as_bytes()))
}

/// 原本 decodeProgram。
pub fn decode_program(code: Option<&Value>) -> Option<DeviceProgram> {
    let code = code.and_then(|c| c.as_str())?;
    let rest = code.strip_prefix("WB1.")?;
    let bytes = base64url_decode(rest)?;
    let text = String::from_utf8(bytes).ok()?;
    let raw: Value = serde_json::from_str(&text).ok()?;
    if !raw.is_object() && !raw.is_array() {
        return None;
    }
    Some(parse_program(Some(&raw)))
}

/// 原本 MachineState。buffer は挿入順を保つため serde_json::Map で持つ。
#[derive(Debug, Clone, PartialEq)]
pub struct MachineState {
    pub owner_id: String,
    pub program: DeviceProgram,
    pub buffer: Map<String, Value>,
    pub last_eval_at: i64,
    pub updated_at: i64,
    pub last_alert_at: Option<i64>,
}

impl MachineState {
    pub fn to_value(&self) -> Value {
        let mut m = Map::new();
        m.insert("ownerId".into(), json!(self.owner_id));
        m.insert("program".into(), self.program.to_value());
        m.insert("buffer".into(), Value::Object(self.buffer.clone()));
        m.insert("lastEvalAt".into(), json!(self.last_eval_at));
        m.insert("updatedAt".into(), json!(self.updated_at));
        if let Some(at) = self.last_alert_at {
            m.insert("lastAlertAt".into(), json!(at));
        }
        Value::Object(m)
    }

    pub fn buffer_get(&self, item_id: &str) -> i64 {
        self.buffer
            .get(item_id)
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
    }

    pub fn buffer_set(&mut self, item_id: &str, count: i64) {
        if count > 0 {
            self.buffer.insert(item_id.to_string(), json!(count));
        } else {
            self.buffer.remove(item_id);
        }
    }
}

/// 原本 parseMachineState。
pub fn parse_machine_state(raw: Option<&Value>) -> Option<MachineState> {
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
    let mut buffer = Map::new();
    if let Some(b) = v.get("buffer").and_then(|b| b.as_object()) {
        for (item_id, count) in b {
            if let Some(n) = count.as_f64() {
                if n.is_finite() && n > 0.0 {
                    buffer.insert(item_id.clone(), json!(n.floor() as i64));
                }
            }
        }
    }
    let num_or0 = |key: &str| -> i64 {
        v.get(key)
            .and_then(|n| n.as_f64())
            .filter(|n| n.is_finite())
            .map(|n| n as i64)
            .unwrap_or(0)
    };
    let mut state = MachineState {
        owner_id: owner.to_string(),
        program: parse_program(v.get("program")),
        buffer,
        last_eval_at: num_or0("lastEvalAt"),
        updated_at: num_or0("updatedAt"),
        last_alert_at: None,
    };
    if let Some(at) = v.get("lastAlertAt").and_then(|n| n.as_f64()) {
        if at.is_finite() && at > 0.0 {
            state.last_alert_at = Some(at as i64);
        }
    }
    Some(state)
}

/// 原本 serializeMachineState（machines-online の JSON.stringify 相当）。
pub fn serialize_machine_state(state: &MachineState) -> String {
    state.to_value().to_string()
}

/// 原本 machineBufferCount。
pub fn machine_buffer_count(state: &MachineState) -> i64 {
    state.buffer.values().map(|v| v.as_i64().unwrap_or(0)).sum()
}

/// 原本 depositSeedToBuffer。
pub fn deposit_seed_to_buffer(
    state: &MachineState,
    seed_id: Option<&Value>,
    count_raw: Option<&Value>,
    now: i64,
) -> Option<MachineState> {
    let seed = seed_id.and_then(|s| s.as_str())?;
    crop_by_seed_id(seed)?;
    let count_n = count_raw.and_then(|c| c.as_f64())?;
    if !count_n.is_finite() {
        return None;
    }
    let count = count_n.floor() as i64;
    if count <= 0 || count > 99 {
        return None;
    }
    let mut next = state.clone();
    let cur = next.buffer_get(seed);
    next.buffer_set(seed, cur + count);
    next.updated_at = now;
    Some(next)
}

/// 原本 transferItemsToSlots の戻り値。
pub struct TransferResult {
    pub slots: Vec<Slot>,
    pub buffer: Map<String, Value>,
    pub moved: i64,
}

/// 原本 transferItemsToSlots。
pub fn transfer_items_to_slots(
    slots_in: &[Slot],
    buffer_in: &Map<String, Value>,
    stack_max: i64,
) -> TransferResult {
    let mut slots: Vec<Slot> = slots_in.to_vec();
    let mut buffer: Map<String, Value> = buffer_in.clone();
    let mut moved = 0i64;
    let keys: Vec<String> = buffer.keys().cloned().collect();
    for item_id in keys {
        if crop_by_seed_id(&item_id).is_some() {
            continue;
        }
        let count_raw = buffer.get(&item_id).and_then(|v| v.as_f64()).unwrap_or(0.0);
        let mut remain = count_raw.floor() as i64;
        if remain <= 0 {
            buffer.remove(&item_id);
            continue;
        }
        for s in slots.iter_mut() {
            if remain <= 0 {
                break;
            }
            let Some((id, n)) = s else { continue };
            if *id != item_id || *n >= stack_max {
                continue;
            }
            let take = remain.min(stack_max - *n);
            *n += take;
            remain -= take;
            moved += take;
        }
        for s in slots.iter_mut() {
            if remain <= 0 {
                break;
            }
            if s.is_some() {
                continue;
            }
            let take = remain.min(stack_max);
            *s = Some((item_id.clone(), take));
            remain -= take;
            moved += take;
        }
        if remain > 0 {
            buffer.insert(item_id, json!(remain));
        } else {
            buffer.remove(&item_id);
        }
    }
    TransferResult {
        slots,
        buffer,
        moved,
    }
}

/// 原本 MachineEvalResult。
pub struct MachineEvalResult {
    pub state: MachineState,
    pub changed: Vec<(String, TileOverride)>,
    pub harvested: i64,
    pub replanted: i64,
    pub alert_triggered: bool,
    pub evaluated: bool,
}

/// 原本 evaluateMachine。neighbors は挿入順（ルート側で dy/dx 順に構築）。
pub fn evaluate_machine(
    state: &MachineState,
    neighbors: &[(String, TileOverride)],
    now: i64,
    growth_duration_ms: &dyn Fn(&str, &str) -> i64,
) -> MachineEvalResult {
    let unchanged = |state: &MachineState| MachineEvalResult {
        state: state.clone(),
        changed: Vec::new(),
        harvested: 0,
        replanted: 0,
        alert_triggered: false,
        evaluated: false,
    };
    if !state.program.enabled {
        return unchanged(state);
    }
    if now - state.last_eval_at < state.program.interval_sec * 1000 {
        return unchanged(state);
    }
    let mut buffer = state.buffer.clone();
    let mut changed: Vec<(String, TileOverride)> = Vec::new();
    let mut harvested = 0i64;
    let mut replanted = 0i64;
    if state.program.trigger == "mature"
        && (state.program.action == "harvest" || state.program.action == "harvest_replant")
    {
        for (key, ov) in neighbors {
            let Some(Some(crop_state)) = &ov.crop else {
                continue;
            };
            if ov.owner_id != state.owner_id {
                continue;
            }
            if crop_state.ready_at > now {
                continue;
            }
            let Some(crop) = crop_by_id(&crop_state.crop_id) else {
                continue;
            };
            let cur = buffer
                .get(crop.produce_id)
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            buffer.insert(crop.produce_id.to_string(), json!(cur + crop.produce_count));
            harvested += crop.produce_count;
            let seed_have = buffer
                .get(crop.seed_id)
                .and_then(|v| v.as_i64())
                .unwrap_or(0);
            if state.program.action == "harvest_replant" && seed_have >= 1 {
                let left = seed_have - 1;
                if left > 0 {
                    buffer.insert(crop.seed_id.to_string(), json!(left));
                } else {
                    buffer.remove(crop.seed_id);
                }
                let duration = growth_duration_ms(crop.id, key);
                let mut next = ov.clone();
                next.crop = Some(Some(crate::weblib::worldbox::g2::tiles::CropState {
                    crop_id: crop.id.to_string(),
                    planted_at: now,
                    ready_at: now + duration,
                }));
                changed.push((key.clone(), next));
                replanted += 1;
            } else {
                let mut next = ov.clone();
                next.crop = Some(None);
                changed.push((key.clone(), next));
            }
        }
    }
    let mut next_state = state.clone();
    next_state.buffer = buffer;
    next_state.last_eval_at = now;
    next_state.updated_at = now;
    let alert_triggered = state.program.trigger == "buffer_full"
        && state.program.action == "discord_alert"
        && machine_buffer_count(&next_state) >= MACHINE_BUFFER_ALERT_THRESHOLD
        && now - state.last_alert_at.unwrap_or(0) >= MACHINE_ALERT_COOLDOWN_MS;
    MachineEvalResult {
        state: next_state,
        changed,
        harvested,
        replanted,
        alert_triggered,
        evaluated: true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn program_roundtrip() {
        let p = default_program();
        let code = encode_program(&p);
        assert!(code.starts_with("WB1."));
        let back = decode_program(Some(&json!(code))).unwrap();
        assert_eq!(back, p);
        assert!(decode_program(Some(&json!("nope"))).is_none());
    }

    #[test]
    fn parse_state_defaults() {
        let raw = json!({ "ownerId": "p1", "buffer": { "wheat": 3 } });
        let st = parse_machine_state(Some(&raw)).unwrap();
        assert_eq!(st.program.interval_sec, 60);
        assert_eq!(machine_buffer_count(&st), 3);
    }
}
