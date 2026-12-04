//! 原本: app/api/worldbox/fishing/route.ts

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Map, Value};

use crate::api::worldbox::{
    wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::weblib::worldbox::g3::fishing as wb_fishing;
use crate::weblib::worldbox::g3::profile as wb_profile;
use crate::weblib::worldbox::g3::shared as wb_shared;
use crate::weblib::worldbox::g3::util::now_ms;
use crate::AppState;

use super::online;
use super::utilx::{err, err400, err409, err503, field, query_param};

const MAX_ACTION_DISTANCE: i64 = 2;
const MAX_RECT_SPAN: i64 = 128;

pub async fn get_fishing(state: State<Arc<AppState>>, headers: HeaderMap, uri: Uri) -> Response {
    let Some(_session) = wb_session(&state, &headers) else {
        return err(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if state.bot_api.is_none() {
        return err503("fishing_unavailable");
    }
    let parse_num = |key: &str| -> Option<i64> {
        let v = query_param(uri.query(), key)?;
        if v.trim().is_empty() {
            return None;
        }
        let n = v.parse::<f64>().ok()?;
        if !n.is_finite() {
            return None;
        }
        Some(n.floor() as i64)
    };
    let (Some(x0), Some(y0), Some(x1), Some(y1)) = (
        parse_num("x0"),
        parse_num("y0"),
        parse_num("x1"),
        parse_num("y1"),
    ) else {
        return err400("invalid_rect");
    };
    if x0.abs() > wb_shared::WORLD_COORD_LIMIT || y0.abs() > wb_shared::WORLD_COORD_LIMIT {
        return err400("invalid_rect");
    }
    if x1 < x0 || y1 < y0 || x1 - x0 > MAX_RECT_SPAN || y1 - y0 > MAX_RECT_SPAN {
        return err400("invalid_rect");
    }
    let all = online::load_all_caught_at(&state).await;
    let mut caught = Map::new();
    for (key, at) in &all {
        let Some((kx, ky)) = key
            .split_once(',')
            .and_then(|(a, b)| Some((a.parse::<i64>().ok()?, b.parse::<i64>().ok()?)))
        else {
            continue;
        };
        if kx >= x0 && kx <= x1 && ky >= y0 && ky <= y1 {
            caught.insert(key.clone(), json!(at));
        }
    }
    wb_ok(json!({ "caught": caught }))
}

pub async fn post_fishing(
    state: State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: axum::body::Bytes,
) -> Response {
    if !wb_same_origin(&state, &headers, &uri) {
        return err(StatusCode::FORBIDDEN, "forbidden");
    }
    let Some(session) = wb_session(&state, &headers) else {
        return err(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if state.bot_api.is_none() {
        return err503("fishing_unavailable");
    }
    let Some(parsed) = wb_parse_body(&body) else {
        return err400("invalid_request");
    };
    let coord = |key: &str| -> Option<i64> {
        let n = field(&parsed, key).as_f64()?;
        if !n.is_finite() {
            return None;
        }
        Some(n.floor() as i64)
    };
    let (Some(x), Some(y)) = (coord("x"), coord("y")) else {
        return err400("invalid_coord");
    };
    if x.abs() > wb_shared::WORLD_COORD_LIMIT || y.abs() > wb_shared::WORLD_COORD_LIMIT {
        return err400("invalid_coord");
    }
    let owner_key = wb_owner_key(&session);
    if !wb_fishing::fishing_spot_at(wb_shared::MAP_SEED, x, y) {
        return err(StatusCode::NOT_FOUND, "no_spot");
    }
    let _tile_guard = wb_user_lock(&format!("fishing:{x},{y}")).await;
    let _user_guard = wb_user_lock(&owner_key).await;
    let profile = online::load_profile(&state, &owner_key).await;
    if wb_profile::count_item(&profile, "fishing_rod") <= 0 {
        return err409("tool_required");
    }
    // 隣接検証（プレゼンス → セーブ）
    let self_id = wb_shared::presence_id_for(&owner_key);
    let now = now_ms();
    let mut pos: Option<(f64, f64)> = None;
    let entries = online::list_presence(&state).await;
    for entry in &entries {
        if entry.get("id").and_then(|v| v.as_str()) == Some(self_id.as_str())
            && entry.get("space").and_then(|v| v.as_str()) == Some("world")
            && now - entry.get("ts").and_then(|v| v.as_i64()).unwrap_or(0) <= 15_000
        {
            pos = Some((
                entry.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                entry.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
            ));
            break;
        }
    }
    if pos.is_none() {
        if let Some(saved) = wb_shared::parse_save(
            online::load_worldbox_save(&state, &owner_key)
                .await
                .as_deref(),
        ) {
            if saved.get("space").and_then(|v| v.as_str()) == Some("world") {
                pos = Some((
                    saved.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                    saved.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
                ));
            }
        }
    }
    let Some((px, py)) = pos else {
        return err409("position_unknown");
    };
    let dx = (px.floor() as i64 - x).abs();
    let dy = (py.floor() as i64 - y).abs();
    if dx.max(dy) > MAX_ACTION_DISTANCE {
        return err409("too_far");
    }
    let caught_at = online::load_caught_at(&state, x, y).await;
    if !wb_fishing::fishing_ready(caught_at, now) {
        return err409("not_respawned");
    }
    let Some(loot) = wb_fishing::loot_for_object_at(
        wb_shared::MAP_SEED,
        "fishing_spot",
        x,
        y,
        wb_fishing::fishing_nonce(caught_at, now),
    ) else {
        return err(StatusCode::NOT_FOUND, "no_spot");
    };
    let weather = wb_fishing::weather_at(now / 1000);
    let bonus = wb_fishing::roll_rain_fishing_bonus(weather);
    let mut gained: HashMap<String, i64> = loot;
    for (item_id, count) in &bonus {
        *gained.entry(item_id.clone()).or_insert(0) += count;
    }
    let mut next = profile.clone();
    for (item_id, count) in &gained {
        next = wb_profile::add_item(&next, item_id, *count);
    }
    next = wb_profile::bump_profile_stat(&next, "fishes", 1);
    if !online::store_profile(&state, &owner_key, &next).await {
        return err503("store_failed");
    }
    if !online::store_caught_at(&state, x, y, now).await {
        let _ = online::store_profile(&state, &owner_key, &profile).await;
        return err503("store_failed");
    }
    let actor_name = {
        let n = session.username.trim();
        if n.is_empty() {
            "冒険者".to_string()
        } else {
            n.to_string()
        }
    };
    online::dispatch_progress_effects(
        state.0.clone(),
        owner_key.clone(),
        actor_name,
        profile.clone(),
        next.clone(),
        Some("gather"),
        1,
        now,
    );
    let gained_json: Map<String, Value> = gained.into_iter().map(|(k, v)| (k, json!(v))).collect();
    let mut out = json!({
        "ok": true,
        "gained": gained_json,
        "profile": next,
        "weather": weather,
    });
    if !bonus.is_empty() {
        out.as_object_mut()
            .unwrap()
            .insert("rainBonus".to_string(), json!(true));
    }
    wb_ok(out)
}
