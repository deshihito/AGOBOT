//! 原本 web/app/api/worldbox/instances/route.ts の移植。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Value};

use super::shared::*;
use crate::api::worldbox::{
    wb_error, wb_kv_get_string, wb_kv_set_string, wb_ok, wb_owner_key, wb_parse_body,
    wb_same_origin, wb_session, wb_user_lock,
};
use crate::weblib::worldbox::g1::save::WorldBoxState;
use crate::weblib::worldbox::g2::instances as wi;
use crate::weblib::worldbox::g2::inv::{
    add_mastery_xp, apply_poison, apply_rest, remove_item, wear_tool,
};
use crate::weblib::worldbox::g2::objects::{roll_object_loot, special_object_by_id, LootResult};
use crate::weblib::worldbox::g2::tiles::best_tool_tier;
use crate::weblib::worldbox::g2::util::Rng;
use crate::AppState;

const REACH: f64 = 2.4;
const TRAP_DAMAGE: i64 = 10;

// ---------- イベント（events.ts の必要範囲） ----------

/// limited_dungeon "stardust_ruins"（12/20〜1/5 UTC）の有効期間判定。
fn limited_dungeon_active(now: i64) -> bool {
    let days = (now.div_euclid(1000)).div_euclid(86400);
    let (_, month, day) = civil_from_days(days);
    let cur = month * 100 + day;
    let (start, end) = (1220, 105);
    if start <= end {
        cur >= start && cur <= end
    } else {
        cur >= start || cur <= end
    }
}

fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn space_of(inst: &wi::InstanceRef) -> String {
    wi::make_instance_space(&inst.kind, inst.entrance_x, inst.entrance_y, inst.layer)
}

fn is_event_dungeon_entrance(ex: i64, ey: i64) -> bool {
    ex == -9999 && ey == -9999
}

// ---------- オンライン層（instances-online.ts） ----------

async fn load_instance_state(state: &AppState, space: &str) -> wi::InstanceState {
    let raw = wb_kv_get_string(state, NS_INSTANCES, space)
        .await
        .map(Value::String);
    wi::parse_instance_state(raw.as_ref())
}

async fn store_instance_state(state: &AppState, space: &str, st: &wi::InstanceState) -> bool {
    wb_kv_set_string(state, NS_INSTANCES, space, &st.to_value().to_string()).await
}

async fn load_ruins_personal(state: &AppState, space: &str, owner_key: &str) -> wi::RuinsPersonal {
    let key = format!("{space}#{owner_key}");
    let raw = wb_kv_get_string(state, NS_INSTANCES, &key)
        .await
        .map(Value::String);
    wi::parse_ruins_personal(raw.as_ref(), &wi::week_key_of(now_ms()))
}

async fn store_ruins_personal(
    state: &AppState,
    space: &str,
    owner_key: &str,
    p: &wi::RuinsPersonal,
) -> bool {
    let key = format!("{space}#{owner_key}");
    wb_kv_set_string(state, NS_INSTANCES, &key, &p.to_value().to_string()).await
}

async fn load_dungeon_session(
    state: &AppState,
    floor1_space: &str,
    party_key: &str,
) -> Option<wi::DungeonSession> {
    let key = wi::dungeon_session_key(floor1_space, party_key);
    let raw = wb_kv_get_string(state, NS_INSTANCES, &key)
        .await
        .map(Value::String);
    wi::parse_dungeon_session(raw.as_ref(), party_key)
}

async fn store_dungeon_session(
    state: &AppState,
    floor1_space: &str,
    session: &wi::DungeonSession,
) -> bool {
    let key = wi::dungeon_session_key(floor1_space, &session.party_key);
    wb_kv_set_string(state, NS_INSTANCES, &key, &session.to_value().to_string()).await
}

async fn delete_dungeon_session(state: &AppState, floor1_space: &str, party_key: &str) -> bool {
    let key = wi::dungeon_session_key(floor1_space, party_key);
    crate::api::worldbox::wb_kv_delete(state, NS_INSTANCES, &key).await
}

/// 原本 dungeonGateSatisfied（roles.ts partyGateSatisfied を含む）。
async fn dungeon_gate_satisfied(state: &AppState, members: &[String], floor: i64) -> bool {
    if floor < 2 {
        return true;
    }
    let mut ranks: Vec<i64> = Vec::new();
    for member in members {
        let profile = load_profile(state, member).await;
        let role = profile
            .get("role")
            .and_then(|r| r.as_str())
            .unwrap_or("free")
            .to_string();
        ranks.push(crate::weblib::worldbox::g2::inv::mastery_rank_of(
            &profile, &role,
        ));
    }
    if floor >= 4 {
        ranks.iter().any(|&r| r >= 3)
    } else {
        ranks.iter().any(|&r| r >= 2)
    }
}

// ---------- 共通 ----------

async fn actor_pos(state: &AppState, owner_key: &str, space: &str) -> Option<(f64, f64)> {
    let now = now_ms();
    let entries = list_presence(state).await;
    let self_id = presence_id_for(owner_key);
    if let Some(e) = entries
        .iter()
        .find(|e| e.get("id").and_then(|v| v.as_str()) == Some(self_id.as_str()))
    {
        let e_space = e.get("space").and_then(|v| v.as_str()).unwrap_or("");
        let ts = e.get("ts").and_then(|v| v.as_i64()).unwrap_or(0);
        if e_space == space && now - ts <= 15_000 {
            return Some((
                e.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                e.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
            ));
        }
    }
    let saved = load_save(state, owner_key).await?;
    if saved.space == space {
        return Some((saved.x, saved.y));
    }
    None
}

fn near(pos: (f64, f64), x: i64, y: i64) -> bool {
    let dx = pos.0 - (x as f64 + 0.5);
    let dy = pos.1 - (y as f64 + 0.5);
    (dx * dx + dy * dy).sqrt() <= REACH
}

fn loot_gained_value(loot: &LootResult) -> Value {
    let mut m = serde_json::Map::new();
    let mut keys: Vec<&String> = loot.gained.keys().collect();
    keys.sort();
    // 原本は Object.entries の挿入順。Rust 側はソート順で代替する。
    for k in keys {
        m.insert(k.clone(), json!(loot.gained[k]));
    }
    Value::Object(m)
}

fn add_loot(profile: &Value, loot: &LootResult) -> Value {
    let mut next = profile.clone();
    for (item_id, count) in &loot.gained {
        next = crate::weblib::worldbox::g2::inv::add_item(&next, item_id, *count);
    }
    next
}

fn with_hp(profile: &Value, hp: f64) -> Value {
    let mut next = profile.clone();
    if let Some(o) = next.as_object_mut() {
        o.insert("hp".into(), json!(hp));
    }
    next
}

fn hp_of(profile: &Value) -> f64 {
    profile.get("hp").and_then(|v| v.as_f64()).unwrap_or(100.0)
}

// ---------- GET ----------

pub async fn get_instances(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "instances_unavailable");
    }
    let space_raw = q.get("space").cloned().unwrap_or_default();
    let Some(inst) = wi::parse_instance_space(&space_raw) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_space");
    };
    let owner_key = wb_owner_key(&session);
    let now = now_ms();

    match inst.kind.as_str() {
        "ruins" => {
            if is_event_dungeon_entrance(inst.entrance_x, inst.entrance_y)
                && !limited_dungeon_active(now)
            {
                return wb_error(StatusCode::CONFLICT, "event_inactive");
            }
            let personal = load_ruins_personal(&state, &space_of(&inst), &owner_key).await;
            wb_ok(json!({
                "chests": personal.chests,
                "traps": personal.traps,
                "doors": personal.doors,
                "summons": personal.summons,
                "completed": personal.completed,
            }))
        }
        "dungeon" => {
            let floor1 = wi::make_instance_space("dungeon", inst.entrance_x, inst.entrance_y, 0);
            let party_key = load_party_key(&state, &owner_key).await;
            let Some(ds) = load_dungeon_session(&state, &floor1, &party_key).await else {
                return wb_error(StatusCode::NOT_FOUND, "no_session");
            };
            let prefix = format!("{owner_key}:");
            let mut my_chests = serde_json::Map::new();
            for (k, v) in &ds.chests {
                if let Some(rest) = k.strip_prefix(&prefix) {
                    my_chests.insert(rest.to_string(), json!(*v));
                }
            }
            let (gate2, gate_boss) = tokio::join!(
                dungeon_gate_satisfied(&state, &ds.members, 2),
                dungeon_gate_satisfied(&state, &ds.members, 4),
            );
            wb_ok(json!({
                "chests": my_chests,
                "doors": ds.doors,
                "floorBossDead": ds.floor_boss_dead,
                "bossDead": ds.boss_dead,
                "size": ds.size,
                "gateFloor2": gate2,
                "gateBoss": gate_boss,
            }))
        }
        _ => {
            let st = load_instance_state(&state, &space_of(&inst)).await;
            wb_ok(json!({
                "veins": st.veins,
                "chest": st.chest,
            }))
        }
    }
}

// ---------- POST ----------

pub async fn post_instances(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: axum::body::Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return wb_error(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return wb_error(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if !enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "instances_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let space_raw = body_json
        .get("space")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let Some(inst) = wi::parse_instance_space(&space_raw) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_space");
    };
    let owner_key = wb_owner_key(&session);
    let _guard = wb_user_lock(&format!("instance:{}", space_of(&inst))).await;
    let action = body_json
        .get("action")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let fields = body_json.as_object().cloned().unwrap_or_default();

    match inst.kind.as_str() {
        "cave" => post_cave(&state, &session, &owner_key, &inst, &action, &fields).await,
        "ruins" => post_ruins(&state, &session, &owner_key, &inst, &action, &fields).await,
        "dungeon" => post_dungeon(&state, &session, &owner_key, &inst, &action, &fields).await,
        _ => wb_error(StatusCode::BAD_REQUEST, "invalid_request"),
    }
}

async fn post_cave(
    state: &AppState,
    _session: &crate::auth::session::SessionInfo,
    owner_key: &str,
    inst: &wi::InstanceRef,
    action: &str,
    _fields: &serde_json::Map<String, Value>,
) -> Response {
    let space = space_of(inst);
    let now = now_ms();
    let cave = wi::build_cave_layer(
        crate::weblib::worldbox::g2::mapgen::MAP_SEED as i64,
        inst.entrance_x,
        inst.entrance_y,
        inst.layer,
    );
    match action {
        "onsen" => {
            let _g = wb_user_lock(owner_key).await;
            let onsen = &cave.onsen;
            if onsen.is_empty() {
                return wb_error(StatusCode::CONFLICT, "not_at_onsen");
            }
            let Some(pos) = actor_pos(state, owner_key, &space).await else {
                return wb_error(StatusCode::CONFLICT, "not_at_onsen");
            };
            let on_onsen = onsen
                .iter()
                .any(|(ox, oy)| (pos.0.floor() as i64) == *ox && (pos.1.floor() as i64) == *oy);
            if !on_onsen {
                return wb_error(StatusCode::CONFLICT, "not_at_onsen");
            }
            let profile = load_profile(state, owner_key).await;
            let rested = apply_rest(
                &profile,
                Some((cave.portal.0 as f64 + 0.5, cave.portal.1 as f64 + 0.5)),
                now,
            );
            if !store_profile(state, owner_key, &rested).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "profile_unavailable");
            }
            if let Some(prev) = load_save(state, owner_key).await {
                let save = WorldBoxState {
                    space: prev.space.clone(),
                    x: prev.x,
                    y: prev.y,
                    world_return: Some(crate::weblib::worldbox::g1::save::Pos {
                        x: cave.portal.0 as f64 + 0.5,
                        y: cave.portal.1 as f64 + 0.5,
                    }),
                };
                store_save(state, owner_key, &save, None).await;
            }
            wb_ok(json!({
                "ok": true,
                "hp": rested.get("hp").cloned().unwrap_or(json!(100)),
                "hunger": rested.get("hunger").cloned().unwrap_or(json!(100)),
                "profile": rested,
            }))
        }
        "mine" => {
            let vein_key = _fields
                .get("veinKey")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let Some(vein) = cave.veins.iter().find(|v| v.key == vein_key) else {
                return wb_error(StatusCode::NOT_FOUND, "no_vein");
            };
            let Some(pos) = actor_pos(state, owner_key, &space).await else {
                return wb_error(StatusCode::CONFLICT, "too_far");
            };
            if !near(pos, vein.x, vein.y) {
                return wb_error(StatusCode::CONFLICT, "too_far");
            }
            let Some(def) = special_object_by_id(&vein.object_id) else {
                return wb_error(StatusCode::NOT_FOUND, "no_vein");
            };
            let _g = wb_user_lock(owner_key).await;
            let mut st = load_instance_state(state, &space).await;
            let taken_at = st.veins.get(&vein.key).copied().unwrap_or(0);
            if taken_at > 0 && now - taken_at < def.respawn_ms {
                return wb_error(StatusCode::CONFLICT, "depleted");
            }
            let profile = load_profile(state, owner_key).await;
            let tier = best_tool_tier(&profile, "pickaxe");
            if tier <= 0 {
                return wb_error(StatusCode::CONFLICT, "needs_pickaxe");
            }
            if tier < def.min_tier.unwrap_or(0) {
                return wb_error(StatusCode::CONFLICT, "pickaxe_tier");
            }
            let seed =
                (now as u32) ^ (vein.x as u32).wrapping_mul(131) ^ (vein.y as u32).wrapping_mul(17);
            let mut rng = Rng::new(seed);
            let mut loot = roll_object_loot(def, &mut rng);
            let role = profile.get("role").and_then(|r| r.as_str()).unwrap_or("");
            let mut next = profile.clone();
            if role == "miner" && rand_f64() < 0.3 {
                let mut bonus_rng = Rng::new((now as u32) ^ 0x5eed);
                let bonus = roll_object_loot(def, &mut bonus_rng);
                for (k, v) in bonus.gained {
                    *loot.gained.entry(k).or_insert(0) += v;
                }
                next = add_mastery_xp(
                    &next,
                    "miner",
                    if def.min_tier.unwrap_or(0) >= 2 { 4 } else { 1 },
                );
            }
            next = add_loot(&next, &loot);
            let worn = wear_tool(&next, "pickaxe");
            next = worn.profile;
            st.veins.insert(vein.key.clone(), now);
            if !store_instance_state(state, &space, &st).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            if !store_profile(state, owner_key, &next).await {
                st.veins.remove(&vein.key);
                if taken_at > 0 {
                    st.veins.insert(vein.key.clone(), taken_at);
                }
                let _ = store_instance_state(state, &space, &st).await;
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "profile_unavailable");
            }
            let mut resp = json!({
                "ok": true,
                "gained": loot_gained_value(&loot),
                "profile": next,
            });
            if let Some(b) = &worn.broke_item_id {
                resp.as_object_mut()
                    .unwrap()
                    .insert("broke".into(), json!(b));
            }
            wb_ok(resp)
        }
        "open_chest" => {
            let Some(chest) = &cave.chest else {
                return wb_error(StatusCode::NOT_FOUND, "no_chest");
            };
            let (chest_x, chest_y) = *chest;
            let Some(pos) = actor_pos(state, owner_key, &space).await else {
                return wb_error(StatusCode::CONFLICT, "too_far");
            };
            if !near(pos, chest_x, chest_y) {
                return wb_error(StatusCode::CONFLICT, "too_far");
            }
            let _g = wb_user_lock(owner_key).await;
            let mut st = load_instance_state(state, &space).await;
            if st.chest > 0 && now - st.chest < wi::CAVE_CHEST_RESPAWN_MS {
                return wb_error(StatusCode::CONFLICT, "depleted");
            }
            let Some(def) = special_object_by_id("cave_chest") else {
                return wb_error(StatusCode::NOT_FOUND, "no_chest");
            };
            let profile = load_profile(state, owner_key).await;
            let seed = (now as u32) ^ (chest_x as u32).wrapping_mul(71) ^ (chest_y as u32);
            let mut rng = Rng::new(seed);
            let loot = roll_object_loot(def, &mut rng);
            let mut trapped = loot.trapped;
            let role = profile.get("role").and_then(|r| r.as_str()).unwrap_or("");
            if trapped && role == "scout" && rng.next_f64() < 0.5 {
                trapped = false;
            }
            let mut next = add_loot(&profile, &loot);
            if trapped {
                next = with_hp(&next, (hp_of(&next) - TRAP_DAMAGE as f64).max(0.0));
            }
            let prev_chest = st.chest;
            st.chest = now;
            if !store_instance_state(state, &space, &st).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            if !store_profile(state, owner_key, &next).await {
                st.chest = prev_chest;
                let _ = store_instance_state(state, &space, &st).await;
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "profile_unavailable");
            }
            wb_ok(json!({
                "ok": true,
                "gained": loot_gained_value(&loot),
                "trapped": trapped,
                "profile": next,
            }))
        }
        _ => wb_error(StatusCode::BAD_REQUEST, "invalid_request"),
    }
}

async fn post_ruins(
    state: &AppState,
    session: &crate::auth::session::SessionInfo,
    owner_key: &str,
    inst: &wi::InstanceRef,
    action: &str,
    fields: &serde_json::Map<String, Value>,
) -> Response {
    let space = space_of(inst);
    let now = now_ms();
    let ruins = wi::build_ruins(
        crate::weblib::worldbox::g2::mapgen::MAP_SEED as i64,
        inst.entrance_x,
        inst.entrance_y,
    );
    let _g = wb_user_lock(owner_key).await;
    let profile = load_profile(state, owner_key).await;
    let role = profile
        .get("role")
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .to_string();
    match action {
        "open_door" => {
            let door_idx = fields.get("doorIdx").and_then(|v| v.as_i64());
            let Some(door) = ruins.doors.iter().find(|d| Some(d.idx) == door_idx) else {
                return wb_error(StatusCode::NOT_FOUND, "no_door");
            };
            let mut personal = load_ruins_personal(state, &space, owner_key).await;
            let dkey = door.idx.to_string();
            if personal.doors.get(&dkey) == Some(&true) {
                return wb_ok(json!({ "ok": true, "already": true }));
            }
            let Some(pos) = actor_pos(state, owner_key, &space).await else {
                return wb_error(StatusCode::CONFLICT, "too_far");
            };
            if !near(pos, door.x, door.y) {
                return wb_error(StatusCode::CONFLICT, "too_far");
            }
            let Some(next) = remove_item(&profile, "golden_key", 1) else {
                return wb_error(StatusCode::CONFLICT, "needs_golden_key");
            };
            personal.doors.insert(dkey.clone(), true);
            if !store_ruins_personal(state, &space, owner_key, &personal).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            if !store_profile(state, owner_key, &next).await {
                personal.doors.remove(&dkey);
                let _ = store_ruins_personal(state, &space, owner_key, &personal).await;
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "profile_unavailable");
            }
            wb_ok(json!({
                "ok": true,
                "profile": next,
                "doors": personal.doors,
            }))
        }
        "trap" => {
            let trap_idx = fields.get("trapIdx").and_then(|v| v.as_i64());
            let Some(trap) = ruins.traps.iter().find(|t| Some(t.idx) == trap_idx) else {
                return wb_error(StatusCode::NOT_FOUND, "no_trap");
            };
            let mut personal = load_ruins_personal(state, &space, owner_key).await;
            let tkey = trap.idx.to_string();
            if personal.traps.get(&tkey) == Some(&true) {
                return wb_ok(json!({ "ok": true, "already": true }));
            }
            let Some(pos) = actor_pos(state, owner_key, &space).await else {
                return wb_error(StatusCode::CONFLICT, "too_far");
            };
            if !near(pos, trap.x, trap.y) {
                return wb_error(StatusCode::CONFLICT, "too_far");
            }
            let mut next = profile.clone();
            let mut profile_changed = false;
            if role == "scout" {
                next = add_mastery_xp(&next, "scout", 3);
                profile_changed = true;
            }
            let mut teleport: Option<(f64, f64)> = None;
            match trap.kind.as_str() {
                "damage" => {
                    next = with_hp(&next, (hp_of(&next) - 12.0).max(0.0));
                    profile_changed = true;
                }
                "poison" => {
                    next = apply_poison(&next, now);
                    profile_changed = true;
                }
                "alarm" => {
                    let mut spawned: Vec<Value> = Vec::new();
                    for c in &ruins.room_centers {
                        for cand in [(c.0 + 1, c.1), (c.0, c.1)] {
                            let dx = (cand.0 - trap.x) as f64;
                            let dy = (cand.1 - trap.y) as f64;
                            if (dx * dx + dy * dy).sqrt() <= 8.0 {
                                spawned.push(json!({
                                    "mobId": "slime",
                                    "x": cand.0,
                                    "y": cand.1,
                                }));
                            }
                        }
                    }
                    spawned.truncate(2);
                    if spawned.is_empty() {
                        spawned = vec![
                            json!({ "mobId": "slime", "x": trap.x + 1, "y": trap.y }),
                            json!({ "mobId": "slime", "x": trap.x - 1, "y": trap.y }),
                        ];
                    }
                    personal.summons.extend(spawned);
                }
                "teleport" => {
                    let far: Vec<&(i64, i64)> = ruins
                        .room_centers
                        .iter()
                        .filter(|c| {
                            let dx = (c.0 - trap.x) as f64;
                            let dy = (c.1 - trap.y) as f64;
                            (dx * dx + dy * dy).sqrt() > 6.0
                        })
                        .collect();
                    let target = if far.is_empty() {
                        ruins.portal
                    } else {
                        let idx = (rand_f64() * far.len() as f64).floor() as usize % far.len();
                        *far[idx]
                    };
                    teleport = Some((target.0 as f64 + 0.5, target.1 as f64 + 0.5));
                }
                _ => {}
            }
            personal.traps.insert(tkey.clone(), true);
            let summons_snapshot = personal.summons.clone();
            if !store_ruins_personal(state, &space, owner_key, &personal).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            if profile_changed && !store_profile(state, owner_key, &next).await {
                personal.traps.remove(&tkey);
                personal.summons = summons_snapshot;
                let _ = store_ruins_personal(state, &space, owner_key, &personal).await;
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "profile_unavailable");
            }
            if let Some((tx, ty)) = teleport {
                let prev = load_save(state, owner_key).await;
                let save = WorldBoxState {
                    space: space.clone(),
                    x: tx,
                    y: ty,
                    world_return: prev.and_then(|p| p.world_return),
                };
                store_save(state, owner_key, &save, Some(now)).await;
                let name = {
                    let u = session.username.trim();
                    if u.is_empty() {
                        "プレイヤー"
                    } else {
                        u
                    }
                };
                put_presence(state, owner_key, name, tx, ty, &space, now, Some(now)).await;
            }
            wb_ok(json!({
                "ok": true,
                "kind": trap.kind,
                "teleport": teleport.map(|(x, y)| json!({ "x": x, "y": y })),
                "summons": personal.summons,
                "profile": next,
            }))
        }
        "open_chest" => {
            let chest_idx = fields.get("chestIdx").and_then(|v| v.as_i64());
            let Some(chest) = ruins.chests.iter().find(|c| Some(c.idx) == chest_idx) else {
                return wb_error(StatusCode::NOT_FOUND, "no_chest");
            };
            let mut personal = load_ruins_personal(state, &space, owner_key).await;
            let ckey = chest.idx.to_string();
            if personal.chests.get(&ckey) == Some(&true) {
                return wb_error(StatusCode::CONFLICT, "depleted");
            }
            let Some(pos) = actor_pos(state, owner_key, &space).await else {
                return wb_error(StatusCode::CONFLICT, "too_far");
            };
            if !near(pos, chest.x, chest.y) {
                return wb_error(StatusCode::CONFLICT, "too_far");
            }
            if chest.requires_key {
                if let Some(first_door) = ruins.doors.first() {
                    if personal.doors.get(&first_door.idx.to_string()) != Some(&true) {
                        return wb_error(StatusCode::CONFLICT, "needs_golden_key");
                    }
                }
            }
            let Some(def) = special_object_by_id("ruins_chest") else {
                return wb_error(StatusCode::NOT_FOUND, "no_chest");
            };
            let seed = (now as u32)
                ^ (chest.x as u32).wrapping_mul(131)
                ^ (chest.y as u32).wrapping_mul(17);
            let mut rng = Rng::new(seed);
            let loot = if chest.main {
                let mut gained: HashMap<String, i64> = HashMap::new();
                for e in wi::RUINS_MAIN_CHEST_LOOT {
                    if rng.next_f64() < e.chance {
                        let count =
                            e.min + (rng.next_f64() * (e.max - e.min + 1) as f64).floor() as i64;
                        *gained.entry(e.item_id.to_string()).or_insert(0) += count;
                    }
                }
                LootResult {
                    gained,
                    trapped: false,
                }
            } else {
                roll_object_loot(def, &mut rng)
            };
            let mut trapped = loot.trapped;
            if trapped && role == "scout" && rng.next_f64() < 0.5 {
                trapped = false;
            }
            let mut next = add_loot(&profile, &loot);
            if trapped {
                next = with_hp(&next, (hp_of(&next) - TRAP_DAMAGE as f64).max(0.0));
            }
            if role == "scout" {
                next = add_mastery_xp(&next, "scout", 4);
            }
            let completed_now = chest.main && !personal.completed;
            let prev_completed = personal.completed;
            personal.chests.insert(ckey.clone(), true);
            if completed_now {
                personal.completed = true;
            }
            if !store_ruins_personal(state, &space, owner_key, &personal).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            if !store_profile(state, owner_key, &next).await {
                personal.chests.remove(&ckey);
                personal.completed = prev_completed;
                let _ = store_ruins_personal(state, &space, owner_key, &personal).await;
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "profile_unavailable");
            }
            if completed_now && session.provider.as_str() == "discord" && enabled(state) {
                let op_id = wi::ruins_complete_op_id(inst.entrance_x, inst.entrance_y, &session.id);
                if let Some(op) = crate::weblib::worldbox::g3::bridge::build_economy_op(
                    &crate::weblib::worldbox::g3::bridge::BuildOpInput {
                        kind: "earn",
                        user_key: owner_key,
                        discord_id: &json!(session.id),
                        amount: &json!(wi::RUINS_COMPLETE_EARN),
                        reason: &json!("ruins_complete"),
                        to_discord_id: None,
                        from_discord_id: None,
                        payout: None,
                        prepaid: None,
                    },
                    &op_id,
                    now,
                ) {
                    let _ = enqueue_economy_op_once(state, &op).await;
                }
            }
            wb_ok(json!({
                "ok": true,
                "gained": loot_gained_value(&loot),
                "trapped": trapped,
                "completed": completed_now,
                "profile": next,
                "chests": personal.chests,
            }))
        }
        _ => wb_error(StatusCode::BAD_REQUEST, "invalid_request"),
    }
}

async fn post_dungeon(
    state: &AppState,
    _session: &crate::auth::session::SessionInfo,
    owner_key: &str,
    inst: &wi::InstanceRef,
    action: &str,
    fields: &serde_json::Map<String, Value>,
) -> Response {
    let space = space_of(inst);
    let now = now_ms();
    let floor_data = wi::build_dungeon_floor(
        crate::weblib::worldbox::g2::mapgen::MAP_SEED as i64,
        inst.entrance_x,
        inst.entrance_y,
        inst.layer,
    );
    let layer = floor_data.floor - 1;
    let party_key = load_party_key(state, owner_key).await;
    let floor1 = wi::make_instance_space("dungeon", inst.entrance_x, inst.entrance_y, 0);
    // withSessionLock
    let session_lock_key = if space == floor1 {
        None
    } else {
        Some(format!("instance:{floor1}"))
    };
    let _sg = match &session_lock_key {
        Some(k) => Some(wb_user_lock(k).await),
        None => None,
    };
    let Some(mut ds) = load_dungeon_session(state, &floor1, &party_key).await else {
        return wb_error(StatusCode::CONFLICT, "no_session");
    };
    if !ds.members.iter().any(|m| m == owner_key) {
        return wb_error(StatusCode::CONFLICT, "no_session");
    }
    if action != "leave" && !dungeon_gate_satisfied(state, &ds.members, layer + 1).await {
        return wb_error(StatusCode::CONFLICT, "gate_locked");
    }
    if action == "leave" {
        if !ds.departed.iter().any(|d| d == owner_key) {
            ds.departed.push(owner_key.to_string());
        }
        if wi::dungeon_session_closed(&ds) {
            delete_dungeon_session(state, &floor1, &party_key).await;
        } else {
            store_dungeon_session(state, &floor1, &ds).await;
        }
        return wb_ok(json!({ "ok": true }));
    }

    let _g = wb_user_lock(owner_key).await;
    if !enabled(state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "instances_unavailable");
    }
    let profile = load_profile(state, owner_key).await;
    let role = profile
        .get("role")
        .and_then(|r| r.as_str())
        .unwrap_or("")
        .to_string();

    match action {
        "open_door" => {
            let door_idx = fields.get("doorIdx").and_then(|v| v.as_i64());
            let Some(door) = floor_data.doors.iter().find(|d| Some(d.idx) == door_idx) else {
                return wb_error(StatusCode::BAD_REQUEST, "unknown_door");
            };
            let Some(pos) = actor_pos(state, owner_key, &space).await else {
                return wb_error(StatusCode::CONFLICT, "too_far");
            };
            if !near(pos, door.x, door.y) {
                return wb_error(StatusCode::CONFLICT, "too_far");
            }
            let door_key = format!("{layer}:{}", door.idx);
            if ds.doors.get(&door_key) == Some(&true) {
                return wb_ok(json!({ "ok": true, "already": true }));
            }
            let Some(next) = remove_item(&profile, "dungeon_key", 1) else {
                return wb_error(StatusCode::CONFLICT, "no_key");
            };
            let snapshot = ds.clone();
            ds.doors.insert(door_key, true);
            if !store_dungeon_session(state, &floor1, &ds).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            if !store_profile(state, owner_key, &next).await {
                let _ = store_dungeon_session(state, &floor1, &snapshot).await;
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            wb_ok(json!({ "ok": true, "profile": next }))
        }
        "open_chest" => {
            let chest_idx = fields.get("chestIdx").and_then(|v| v.as_i64());
            let Some(chest) = floor_data.chests.iter().find(|c| Some(c.idx) == chest_idx) else {
                return wb_error(StatusCode::BAD_REQUEST, "unknown_chest");
            };
            let Some(pos) = actor_pos(state, owner_key, &space).await else {
                return wb_error(StatusCode::CONFLICT, "too_far");
            };
            if !near(pos, chest.x, chest.y) {
                return wb_error(StatusCode::CONFLICT, "too_far");
            }
            if chest.boss_chest && !ds.boss_dead {
                return wb_error(StatusCode::CONFLICT, "boss_alive");
            }
            let claim_key = format!("{owner_key}:{layer}:{}", chest.idx);
            if ds.chests.contains_key(&claim_key) {
                return wb_error(StatusCode::CONFLICT, "already_opened");
            }
            let Some(def) = special_object_by_id("dungeon_chest") else {
                return wb_error(StatusCode::NOT_FOUND, "no_chest");
            };
            let seed = (now as u32)
                ^ (chest.x as u32).wrapping_mul(131)
                ^ (chest.y as u32).wrapping_mul(17)
                ^ (layer as u32).wrapping_mul(7);
            let mut rng = Rng::new(seed);
            let loot = roll_object_loot(def, &mut rng);
            let mut trapped = if chest.boss_chest {
                false
            } else {
                loot.trapped
            };
            if trapped && role == "scout" && rng.next_f64() < 0.5 {
                trapped = false;
            }
            let mut next = add_loot(&profile, &loot);
            if trapped {
                next = with_hp(&next, (hp_of(&next) - TRAP_DAMAGE as f64).max(0.0));
            }
            if !store_profile(state, owner_key, &next).await {
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            ds.chests.insert(claim_key, now);
            if !store_dungeon_session(state, &floor1, &ds).await {
                let _ = store_profile(state, owner_key, &profile).await;
                return wb_error(StatusCode::SERVICE_UNAVAILABLE, "store_failed");
            }
            wb_ok(json!({
                "ok": true,
                "gained": loot_gained_value(&loot),
                "trapped": trapped,
                "profile": next,
            }))
        }
        _ => wb_error(StatusCode::BAD_REQUEST, "invalid_request"),
    }
}
