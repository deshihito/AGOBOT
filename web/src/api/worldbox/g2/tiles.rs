//! 原本 web/app/api/worldbox/tiles/route.ts の移植。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Query, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Map, Value};

use super::shared::*;
use crate::api::worldbox::{
    wb_error, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::weblib::worldbox::g2::containers::{container_is_empty, is_container_item};
use crate::weblib::worldbox::g2::inv::bump_profile_stat;
use crate::weblib::worldbox::g2::machines::{is_machine_item, machine_buffer_count};
use crate::weblib::worldbox::g2::rails::is_supply_connected;
use crate::weblib::worldbox::g2::tiles as wt;
use crate::weblib::worldbox::g2::util::{
    can_access_scope, parse_access_scope, weather_growth_mult, AccessContext,
};
use crate::AppState;

const MAX_RECT_SPAN: i64 = 128;
const MAX_ACTION_DISTANCE: i64 = 2;

fn error_status(error: &str) -> StatusCode {
    match error {
        "not_owner" | "not_allowed" => StatusCode::FORBIDDEN,
        "invalid_action" | "invalid_request" | "invalid_tile" | "unknown_seed"
        | "unknown_block" => StatusCode::BAD_REQUEST,
        _ => StatusCode::CONFLICT,
    }
}

fn int_param(raw: Option<&String>, fallback: i64) -> i64 {
    let Some(raw) = raw else { return fallback };
    if raw.trim().is_empty() {
        return fallback;
    }
    let Ok(n) = raw.parse::<f64>() else {
        return fallback;
    };
    if !n.is_finite() {
        return fallback;
    }
    (n.floor() as i64).clamp(-1_000_000, 1_000_000)
}

pub async fn get_tiles(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> Response {
    if !enabled(&state) {
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "tiles_unavailable");
    }
    let session = wb_session(&state, &headers);
    let x0 = int_param(q.get("x0"), 0);
    let y0 = int_param(q.get("y0"), 0);
    let x1 = int_param(q.get("x1"), x0)
        .max(x0)
        .min(x0 + MAX_RECT_SPAN - 1);
    let y1 = int_param(q.get("y1"), y0)
        .max(y0)
        .min(y0 + MAX_RECT_SPAN - 1);
    let all = load_tile_overrides(&state).await;
    let now = now_ms();
    let mut overrides = Map::new();
    for (key, ov) in &all {
        let Some((x, y)) = wt::parse_tile_key(key) else {
            continue;
        };
        if x < x0 || x > x1 || y < y0 || y > y1 {
            continue;
        }
        if !wt::is_override_active(Some(ov), now) {
            continue;
        }
        overrides.insert(key.clone(), ov.to_value());
    }
    let (logged_in, self_id) = match &session {
        Some(s) => (true, json!(presence_id_for(&wb_owner_key(s)))),
        None => (false, Value::Null),
    };
    wb_ok(json!({
        "overrides": overrides,
        "loggedIn": logged_in,
        "selfId": self_id,
    }))
}

/// 要塞化の価格徴収（原本 chargeFortifyFee）。
async fn charge_fortify_fee(
    state: &AppState,
    owner_key: &str,
    provider_is_discord: bool,
    discord_id: &str,
) -> Result<(), (String, StatusCode)> {
    if !provider_is_discord || !enabled(state) {
        return Err((
            "economy_unavailable".into(),
            StatusCode::SERVICE_UNAVAILABLE,
        ));
    }
    let balance = read_user_balance(state, discord_id).await;
    let Some(balance) = balance else {
        return Err((
            "economy_unavailable".into(),
            StatusCode::SERVICE_UNAVAILABLE,
        ));
    };
    if balance < wt::FORTIFY_COST {
        return Err(("insufficient_coins".into(), StatusCode::CONFLICT));
    }
    let op = crate::weblib::worldbox::g3::bridge::build_economy_op(
        &crate::weblib::worldbox::g3::bridge::BuildOpInput {
            kind: "spend",
            user_key: owner_key,
            discord_id: &json!(discord_id),
            amount: &json!(wt::FORTIFY_COST),
            reason: &json!("fortify_block"),
            to_discord_id: None,
            from_discord_id: None,
            payout: None,
            prepaid: None,
        },
        &random_uuid(),
        now_ms(),
    );
    let Some(op) = op else {
        return Err(("fee_failed".into(), StatusCode::CONFLICT));
    };
    match submit_economy_op(state, &op).await {
        SubmitResult::Unavailable => Err((
            "economy_unavailable".into(),
            StatusCode::SERVICE_UNAVAILABLE,
        )),
        SubmitResult::Done(_) => Ok(()),
        SubmitResult::Failed(_) => Err(("fee_failed".into(), StatusCode::CONFLICT)),
        SubmitResult::Pending(op) => {
            let op_id = op
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let done = wait_for_op_done(state, owner_key, &op_id, None).await;
            match done
                .as_ref()
                .and_then(|o| o.get("status"))
                .and_then(|s| s.as_str())
            {
                Some("done") => Ok(()),
                Some("failed") => Err(("fee_failed".into(), StatusCode::CONFLICT)),
                _ => Err(("fee_pending".into(), StatusCode::CONFLICT)),
            }
        }
    }
}

pub async fn post_tiles(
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
        return wb_error(StatusCode::SERVICE_UNAVAILABLE, "tiles_unavailable");
    }
    let Some(body_json) = wb_parse_body(&body) else {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    };
    let fields = body_json.as_object().cloned().unwrap_or_default();
    let get = |k: &str| fields.get(k);
    let owner_key = wb_owner_key(&session);
    if load_frozen(&state).await {
        return wb_error(StatusCode::from_u16(423).unwrap(), "world_frozen");
    }
    let x_num = get("x").and_then(|v| v.as_f64());
    let y_num = get("y").and_then(|v| v.as_f64());
    if (get("x").map(|v| v.is_number()).unwrap_or(false)
        && x_num.map(|n| !n.is_finite()).unwrap_or(false))
        || (get("y").map(|v| v.is_number()).unwrap_or(false)
            && y_num.map(|n| !n.is_finite()).unwrap_or(false))
    {
        return wb_error(StatusCode::BAD_REQUEST, "invalid_request");
    }
    if let (Some(x), Some(y)) = (x_num, y_num) {
        let Some(pos) = actor_pos_in_space(&state, &owner_key, "world").await else {
            return wb_error(StatusCode::CONFLICT, "position_unknown");
        };
        let dist = (pos.0.floor() as i64 - x.floor() as i64)
            .abs()
            .max((pos.1.floor() as i64 - y.floor() as i64).abs());
        if dist > MAX_ACTION_DISTANCE {
            return wb_error(StatusCode::CONFLICT, "too_far");
        }
    }
    let tx = x_num.map(|n| n.floor() as i64).unwrap_or(-1);
    let ty = y_num.map(|n| n.floor() as i64).unwrap_or(-1);
    let has_coord = x_num.is_some() && y_num.is_some();
    let action = get("action")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string());

    let _tile_guard = wb_user_lock(&format!("tile:{tx},{ty}")).await;
    let _user_guard = wb_user_lock(&owner_key).await;

    let current = if has_coord {
        load_tile_override(&state, tx, ty).await
    } else {
        None
    };
    let profile = load_profile(&state, &owner_key).await;
    let self_id = presence_id_for(&owner_key);
    let now = now_ms();
    let mut mined_container_item: Option<String> = None;
    let mut mined_machine = false;

    let result: wt::TileActionResult = match action.as_deref() {
        Some("place_block") => {
            let nations = load_nations_state(&state).await;
            let on_capital = has_coord && nations.nations.values().any(|n| n.capital == (tx, ty));
            wt::apply_place_block(
                current.as_ref(),
                &profile,
                &self_id,
                get("x"),
                get("y"),
                get("itemId"),
                now,
                on_capital,
            )
        }
        Some("mine_block") => {
            let now_ms_v = now;
            let active_block = current
                .as_ref()
                .filter(|o| wt::is_override_active(Some(*o), now_ms_v))
                .and_then(|o| o.block.clone());
            let block_item_id = active_block.as_ref().map(|b| b.item_id.clone());
            let mut container_state: Option<
                crate::weblib::worldbox::g2::containers::ContainerState,
            > = None;
            if let Some(bid) = &block_item_id {
                if is_container_item(bid) {
                    container_state = load_container(&state, "world", tx, ty, bid).await;
                    if container_state
                        .as_ref()
                        .map(|s| !container_is_empty(Some(s)))
                        .unwrap_or(false)
                    {
                        return wb_error(StatusCode::CONFLICT, "not_empty");
                    }
                    mined_container_item = Some(bid.clone());
                }
                if is_machine_item(bid) {
                    let machine_state = load_machine(&state, tx, ty).await;
                    if machine_state
                        .as_ref()
                        .map(|m| machine_buffer_count(m) > 0)
                        .unwrap_or(false)
                    {
                        return wb_error(StatusCode::CONFLICT, "not_empty");
                    }
                    mined_machine = true;
                }
                if bid == "market_stall" {
                    if let Some(count) = load_stall_count(&state, tx, ty).await {
                        if count > 0 {
                            return wb_error(StatusCode::CONFLICT, "not_empty");
                        }
                    }
                }
            }
            let container_access =
                parse_access_scope(container_state.as_ref().and_then(|s| s.access.as_deref()));
            let need_nation_lookup = active_block
                .as_ref()
                .map(|b| b.owner_id != self_id && container_access != "owner")
                .unwrap_or(false);
            let mut war_break_allowed = false;
            let mut container_break_allowed = block_item_id
                .as_ref()
                .map(|bid| is_container_item(bid) && container_access == "public")
                .unwrap_or(false);
            if let Some(ab) = &active_block {
                if ab.owner_id != self_id {
                    let (wars, nations) = tokio::join!(
                        async {
                            if need_nation_lookup {
                                load_war_state(&state).await
                            } else {
                                Vec::new()
                            }
                        },
                        load_nations_state(&state),
                    );
                    let mine_nation = nations.members.get(&owner_key);
                    let owner_nation_id = nation_id_for_presence_id(&nations, &ab.owner_id);
                    let defender = owner_nation_id
                        .as_ref()
                        .and_then(|id| nations.nations.get(id));
                    war_break_allowed = match (mine_nation, defender, &owner_nation_id) {
                        (Some(mine), Some(def), Some(oid)) => {
                            can_break_others_block(&wars, mine, oid, tx, ty, def.capital, now)
                        }
                        _ => false,
                    };
                    if block_item_id
                        .as_ref()
                        .map(|bid| is_container_item(bid))
                        .unwrap_or(false)
                        && container_access != "public"
                    {
                        container_break_allowed = can_access_scope(
                            container_access,
                            &AccessContext {
                                actor_id: &self_id,
                                owner_id: &ab.owner_id,
                                actor_nation_id: mine_nation.map(|s| s.as_str()),
                                owner_nation_id: owner_nation_id.as_deref(),
                            },
                        );
                    }
                }
            }
            wt::apply_mine_block(
                current.as_ref(),
                &profile,
                &self_id,
                get("x"),
                get("y"),
                now,
                wt::MineBlockContext {
                    war_break_allowed,
                    container_break_allowed,
                },
            )
        }
        Some("set_sign") => wt::apply_set_sign(
            current.as_ref(),
            &profile,
            &self_id,
            get("x"),
            get("y"),
            get("text"),
            now,
        ),
        Some("set_display") | Some("clear_display") => wt::apply_display_action(
            current.as_ref(),
            &profile,
            &self_id,
            get("x"),
            get("y"),
            action.as_deref().unwrap_or(""),
            get("itemId"),
            now,
        ),
        Some("draw_water") => wt::apply_draw_water(
            current.as_ref(),
            &profile,
            &self_id,
            get("x"),
            get("y"),
            now,
        ),
        Some("plant_flower") | Some("remove_flower") => wt::apply_flower_action(
            current.as_ref(),
            &profile,
            &self_id,
            get("x"),
            get("y"),
            action.as_deref().unwrap_or(""),
            now,
        ),
        Some("toggle_gate") => {
            let mut gate_allowed = true;
            if let Some(cur) = &current {
                if wt::is_override_active(Some(cur), now) {
                    if let Some(block) = &cur.block {
                        if wt::is_gate_item(&block.item_id) {
                            let scope = parse_access_scope(cur.gate_access.as_deref());
                            if scope != "public" {
                                let nations = load_nations_state(&state).await;
                                gate_allowed = can_access_scope(
                                    scope,
                                    &AccessContext {
                                        actor_id: &self_id,
                                        owner_id: &block.owner_id,
                                        actor_nation_id: nations
                                            .members
                                            .get(&owner_key)
                                            .map(|s| s.as_str()),
                                        owner_nation_id: nation_id_for_presence_id(
                                            &nations,
                                            &block.owner_id,
                                        )
                                        .as_deref(),
                                    },
                                );
                            }
                        }
                    }
                }
            }
            wt::apply_toggle_gate(
                current.as_ref(),
                &profile,
                &self_id,
                get("x"),
                get("y"),
                now,
                gate_allowed,
            )
        }
        Some("set_gate_access") => wt::apply_set_gate_access(
            current.as_ref(),
            &profile,
            &self_id,
            get("x"),
            get("y"),
            get("access"),
            now,
        ),
        Some("fortify") => {
            let r = wt::apply_fortify(
                current.as_ref(),
                &profile,
                &self_id,
                get("x"),
                get("y"),
                now,
            );
            if matches!(r, wt::TileActionResult::Ok(_)) {
                let provider_is_discord = session.provider.as_str() == "discord";
                if let Err((e, status)) =
                    charge_fortify_fee(&state, &owner_key, provider_is_discord, &session.id).await
                {
                    return wb_error(status, &e);
                }
            }
            r
        }
        _ => {
            let mut supply_connected = false;
            if action.as_deref() == Some("harvest") || action.as_deref() == Some("mine") {
                let (all, nations) =
                    tokio::join!(load_tile_overrides(&state), load_nations_state(&state),);
                if let Some(my_nation) = nations.members.get(&owner_key) {
                    if let Some(nation) = nations.nations.get(my_nation) {
                        let active = active_overrides(&all, now);
                        supply_connected = is_supply_connected(&active, nation.capital, tx, ty);
                    }
                }
            }
            wt::apply_tile_action(
                current.as_ref(),
                &profile,
                &self_id,
                action.as_deref(),
                get("x"),
                get("y"),
                get("seedId"),
                now,
                wt::TileActionOpts {
                    supply_connected,
                    growth_mult: Some(weather_growth_mult(now / 1000)),
                },
            )
        }
    };

    let ok = match result {
        wt::TileActionResult::Ok(ok) => ok,
        wt::TileActionResult::Err(e) => {
            let status = error_status(&e);
            return wb_error(status, &e);
        }
    };

    let mut next_profile = ok.profile.clone();
    match action.as_deref() {
        Some("chop") => {
            if ok.gained.get("wood").and_then(|v| v.as_i64()).unwrap_or(0) > 0 {
                next_profile = bump_profile_stat(&next_profile, "chops", 1);
            }
        }
        Some("mine") => {
            if ok.gained.get("stone").and_then(|v| v.as_i64()).unwrap_or(0) > 0 {
                next_profile = bump_profile_stat(&next_profile, "mines", 1);
            }
        }
        Some("harvest") => {
            if !ok.gained.is_empty() {
                next_profile = bump_profile_stat(&next_profile, "harvests", 1);
            }
        }
        Some("place_block") => {
            next_profile = bump_profile_stat(&next_profile, "places", 1);
        }
        Some("fortify") => {
            next_profile = bump_profile_stat(&next_profile, "fortifies", 1);
        }
        _ => {}
    }

    if !store_tile_override(&state, tx, ty, ok.override_.as_ref()).await {
        return wb_error(StatusCode::INTERNAL_SERVER_ERROR, "tiles_failed");
    }
    if !store_profile(&state, &owner_key, &next_profile).await {
        let _ = store_tile_override(&state, tx, ty, current.as_ref()).await;
        return wb_error(StatusCode::INTERNAL_SERVER_ERROR, "tiles_failed");
    }
    append_tile_journal(
        &state,
        &wt::tile_key(tx, ty),
        current.as_ref().map(|o| o.to_value()),
        ok.override_.as_ref().map(|o| o.to_value()),
        &owner_key,
        now_ms(),
    )
    .await;
    if action.as_deref() == Some("place_block") {
        bump_metric(&state, "blocksPlaced", 1, now_ms()).await;
        record_first_step(&state, &owner_key, "place", now_ms()).await;
    }
    if matches!(
        action.as_deref(),
        Some("chop") | Some("mine") | Some("harvest")
    ) {
        bump_metric(&state, "harvests", 1, now_ms()).await;
        record_first_step(&state, &owner_key, "gather", now_ms()).await;
    }
    // dispatchProgressEffects（progress-online: 実績・ギルド目標）は
    // g1/g4 担当 lib のため本バッチでは未接続（既知の差分）。
    let block_broken = action.as_deref() == Some("mine_block")
        && ok
            .override_
            .as_ref()
            .map(|o| o.block.is_none())
            .unwrap_or(true);
    if mined_container_item.is_some() && block_broken {
        let _ = store_container(&state, "world", tx, ty, None).await;
    }
    if mined_machine && block_broken {
        delete_machine(&state, tx, ty).await;
    }
    let mut resp = Map::new();
    resp.insert("ok".into(), json!(true));
    resp.insert("tile".into(), ok.view.clone());
    resp.insert(
        "override".into(),
        ok.override_
            .as_ref()
            .map(|o| o.to_value())
            .unwrap_or(Value::Null),
    );
    resp.insert("key".into(), json!(wt::tile_key(tx, ty)));
    resp.insert("profile".into(), next_profile);
    resp.insert("gained".into(), Value::Object(ok.gained.clone()));
    if let Some(broke) = &ok.broke {
        resp.insert("broke".into(), json!(broke));
    }
    wb_ok(Value::Object(resp))
}
