//! 原本: app/api/worldbox/profile/route.ts

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Map, Value};

use crate::api::worldbox::{
    wb_json, wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::auth::session::{AuthProvider, SessionInfo};
use crate::weblib::worldbox::g3::board as wb_board;
use crate::weblib::worldbox::g3::bridge::{build_economy_op, BuildOpInput};
use crate::weblib::worldbox::g3::economy as wb_economy;
use crate::weblib::worldbox::g3::items as wb_items;
use crate::weblib::worldbox::g3::profile as wb_profile;
use crate::weblib::worldbox::g3::shops as wb_shops;
use crate::weblib::worldbox::g3::util::{now_ms, rand_f64, random_uuid};
use crate::AppState;

use super::online;
use super::utilx::{err, err400, err403, err409, err503, field};

const BAD_REQUEST_ERRORS: [&str; 6] = [
    "invalid_request",
    "invalid_action",
    "unknown_item",
    "unknown_recipe",
    "invalid_count",
    "self_target",
];
const TENT_MAX_TIER: i64 = 2;
const TENT_PRICES: [i64; 3] = [0, 3000, 10000];

/// 原本 errorResponse: BAD_REQUEST_ERRORS は 400、それ以外は 409。
fn error_response(code: &str) -> Response {
    if BAD_REQUEST_ERRORS.contains(&code) {
        err400(code)
    } else {
        err409(code)
    }
}

fn economy_failed_with_op_error(op_error: Value) -> Response {
    wb_json(
        StatusCode::CONFLICT,
        json!({ "error": "economy_failed", "opError": op_error }),
    )
}

struct Ctx {
    state: Arc<AppState>,
    session: SessionInfo,
    owner_key: String,
    current: Value,
}

impl Ctx {
    fn discord_id(&self) -> Option<String> {
        if self.session.provider == AuthProvider::Discord {
            Some(self.session.id.clone())
        } else {
            None
        }
    }

    /// コインが動くアクションの前段ゲート。
    fn coin_gate(&self) -> Result<String, Response> {
        let Some(discord_id) = self.discord_id() else {
            return Err(err403("discord_required"));
        };
        if self.state.bot_api.is_none() {
            return Err(err503("economy_unavailable"));
        }
        Ok(discord_id)
    }

    async fn station_gate(&self, station: &str, error: &str) -> Option<Response> {
        if online::load_my_lobby_station(&self.state, &self.owner_key)
            .await
            .as_deref()
            == Some(station)
        {
            None
        } else {
            Some(err409(error))
        }
    }

    async fn work_gate(&self, kind: &str) -> Option<Response> {
        if online::load_my_lobby_station(&self.state, &self.owner_key)
            .await
            .as_deref()
            == Some("smith")
        {
            return None;
        }
        let kinds = online::load_my_world_station_kinds(&self.state, &self.owner_key).await;
        if kinds.contains(&kind) {
            None
        } else {
            Some(err409("not_at_workbench"))
        }
    }

    async fn shop_gate(&self) -> Option<Response> {
        let station = online::load_my_lobby_station(&self.state, &self.owner_key).await;
        match station.as_deref() {
            Some("shop") | Some("smith") => None,
            _ => Some(err409("not_at_shop")),
        }
    }

    async fn sell_gate(&self) -> Option<Response> {
        let station = online::load_my_lobby_station(&self.state, &self.owner_key).await;
        match station.as_deref() {
            Some("shop") | Some("smith") | Some("sell") => None,
            _ => Some(err409("not_at_shop")),
        }
    }

    /// 原本 saveAndReturn。
    async fn save_and_return(
        &self,
        result: Result<Value, &'static str>,
        extra: Map<String, Value>,
    ) -> Response {
        let profile = match result {
            Ok(p) => p,
            Err(code) => return error_response(code),
        };
        if !online::store_profile(&self.state, &self.owner_key, &profile).await {
            return err503("store_failed");
        }
        let mut out = Map::new();
        out.insert("profile".to_string(), profile);
        out.extend(extra);
        wb_ok(Value::Object(out))
    }

    /// 原本 saveWithCoin。
    async fn save_with_coin(
        &self,
        result: Result<wb_economy::CoinTransition, &'static str>,
        discord_id: &str,
        extra: Map<String, Value>,
    ) -> Response {
        let transition = match result {
            Ok(t) => t,
            Err(code) => return error_response(code),
        };
        if !online::store_profile(&self.state, &self.owner_key, &transition.profile).await {
            return err503("store_failed");
        }
        if let Some(coin) = &transition.coin {
            let op = build_economy_op(
                &BuildOpInput {
                    kind: coin.kind,
                    user_key: &self.owner_key,
                    discord_id: &json!(discord_id),
                    amount: &json!(coin.amount),
                    reason: &json!(coin.reason),
                    to_discord_id: None,
                    from_discord_id: None,
                    payout: None,
                    prepaid: None,
                },
                &random_uuid(),
                now_ms(),
            );
            let Some(op) = op else {
                let _ = online::store_profile(&self.state, &self.owner_key, &self.current).await;
                return err503("economy_failed");
            };
            let op_id = op
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let settled = match online::submit_economy_op(&self.state, &op).await {
                online::SubmitResult::Unavailable => {
                    let _ =
                        online::store_profile(&self.state, &self.owner_key, &self.current).await;
                    return err503("economy_failed");
                }
                online::SubmitResult::Pending(_) => {
                    online::wait_for_op_done(&self.state, &self.owner_key, &op_id, None).await
                }
                online::SubmitResult::Done(done) => Some(done),
                online::SubmitResult::Failed(failed) => Some(failed),
            };
            if let Some(settled) = &settled {
                let status = settled.get("status").and_then(|v| v.as_str()).unwrap_or("");
                if status == "failed" {
                    let _ =
                        online::store_profile(&self.state, &self.owner_key, &self.current).await;
                    let op_error = settled.get("error").cloned().unwrap_or(Value::Null);
                    return economy_failed_with_op_error(op_error);
                }
                if status != "pending" {
                    let balance = online::read_user_balance(&self.state, discord_id).await;
                    let mut out = Map::new();
                    out.insert("profile".to_string(), transition.profile.clone());
                    out.extend(extra);
                    out.insert("opStatus".to_string(), json!(status));
                    if let Some(balance) = balance {
                        out.insert("balance".to_string(), json!(balance));
                    }
                    return wb_ok(Value::Object(out));
                }
            }
        }
        let mut out = Map::new();
        out.insert("profile".to_string(), transition.profile);
        out.extend(extra);
        wb_ok(Value::Object(out))
    }
}

pub async fn get_profile(state: State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if state.bot_api.is_none() {
        return err503("profile_unavailable");
    }
    let profile = online::load_profile(&state, &wb_owner_key(&session)).await;
    wb_ok(json!({ "profile": profile, "loggedIn": true }))
}

pub async fn post_profile(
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
        return err503("profile_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    // 同一ユーザーのリクエストを直列化する
    let _guard = wb_user_lock(&owner_key).await;
    let Some(parsed) = wb_parse_body(&body) else {
        return err400("invalid_request");
    };
    let current = online::load_profile(&state, &owner_key).await;
    let ctx = Ctx {
        state: state.0.clone(),
        session,
        owner_key,
        current,
    };
    handle_action(&ctx, &parsed).await
}

async fn handle_action(ctx: &Ctx, data: &Value) -> Response {
    let action = field(data, "action").as_str().unwrap_or("");
    match action {
        "buy" => buy(ctx, data).await,
        "expand_tent" => expand_tent(ctx).await,
        "sell" => {
            let discord_id = match ctx.coin_gate() {
                Ok(d) => d,
                Err(r) => return r,
            };
            if let Some(r) = ctx.sell_gate().await {
                return r;
            }
            ctx.save_with_coin(
                wb_economy::sell_item(&ctx.current, field(data, "itemId"), data.get("count")),
                &discord_id,
                Map::new(),
            )
            .await
        }
        "swap" => {
            let swapped = wb_profile::swap_slots(
                &ctx.current,
                field(data, "hotbarIndex"),
                field(data, "storageIndex"),
            );
            match swapped {
                Some(p) => ctx.save_and_return(Ok(p), Map::new()).await,
                None => error_response("invalid_action"),
            }
        }
        "move" => {
            let moved = wb_profile::move_slot(&ctx.current, field(data, "from"), field(data, "to"));
            match moved {
                Some(p) => ctx.save_and_return(Ok(p), Map::new()).await,
                None => error_response("invalid_action"),
            }
        }
        "drop" => drop(ctx, data).await,
        "eat" => eat(ctx, data).await,
        "set_title" => set_title(ctx, data).await,
        "enhance" => enhance(ctx, data).await,
        "craft" => craft(ctx, data).await,
        "work" => error_response("work_disabled"),
        "token_buy" => token_buy(ctx, data).await,
        "token_sell" => token_sell(ctx, data).await,
        "token_convert" => token_convert(ctx).await,
        "steal" => steal(ctx, data).await,
        _ => err400("invalid_action"),
    }
}

async fn buy(ctx: &Ctx, data: &Value) -> Response {
    let discord_id = match ctx.coin_gate() {
        Ok(d) => d,
        Err(r) => return r,
    };
    if let Some(r) = ctx.shop_gate().await {
        return r;
    }
    let my_genre = online::load_my_lobby_shop_genre(&ctx.state, &ctx.owner_key).await;
    if let Some(code) = wb_shops::check_buy_genre(my_genre.as_deref(), field(data, "itemId")) {
        return err409(code);
    }
    if let Some(code) = wb_shops::check_buy_sold(field(data, "itemId")) {
        return err409(code);
    }
    let day_key = wb_shops::shop_day_key_of(now_ms());
    if let Some(code) =
        wb_shops::check_daily_stock(my_genre.as_deref(), field(data, "itemId"), &day_key)
    {
        return err409(code);
    }
    let Some(balance) = online::read_user_balance(&ctx.state, &discord_id).await else {
        return err503("economy_unavailable");
    };
    let item_def = wb_items::item_by_id(field(data, "itemId"));
    let unit_price = match (my_genre.as_ref(), item_def) {
        (Some(_), Some(def)) => Some(wb_shops::daily_price_for(def, &day_key) as f64),
        _ => None,
    };
    ctx.save_with_coin(
        wb_economy::buy_item(
            &ctx.current,
            field(data, "itemId"),
            data.get("count"),
            balance,
            unit_price,
        ),
        &discord_id,
        Map::new(),
    )
    .await
}

async fn expand_tent(ctx: &Ctx) -> Response {
    let discord_id = match ctx.coin_gate() {
        Ok(d) => d,
        Err(r) => return r,
    };
    let tier = ctx
        .current
        .get("tentTier")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    let next_tier = tier + 1;
    if next_tier > TENT_MAX_TIER {
        return err409("max_tier");
    }
    let price = TENT_PRICES[next_tier as usize];
    let Some(balance) = online::read_user_balance(&ctx.state, &discord_id).await else {
        return err503("economy_unavailable");
    };
    if balance < price {
        return err409("insufficient_balance");
    }
    let op_id = format!("tent-expand-{discord_id}-{next_tier}");
    if let Some(existing) = online::find_economy_op(&ctx.state, &ctx.owner_key, &op_id).await {
        if existing.get("status").and_then(|v| v.as_str()) == Some("failed") {
            // 終端した失敗オプと台帳を消してから積み直す
            let _ = online::delete_economy_op(&ctx.state, &op_id).await;
            let _ = online::delete_economy_op_ledger(&ctx.state, &op_id).await;
        }
    }
    let op = build_economy_op(
        &BuildOpInput {
            kind: "spend",
            user_key: &ctx.owner_key,
            discord_id: &json!(discord_id),
            amount: &json!(price),
            reason: &json!("tent_expand"),
            to_discord_id: None,
            from_discord_id: None,
            payout: None,
            prepaid: None,
        },
        &op_id,
        now_ms(),
    );
    let Some(op) = op else {
        return err503("economy_failed");
    };
    let settled = match online::submit_economy_op(&ctx.state, &op).await {
        online::SubmitResult::Unavailable => return err503("economy_failed"),
        online::SubmitResult::Pending(_) => {
            online::wait_for_op_done(&ctx.state, &ctx.owner_key, &op_id, None).await
        }
        online::SubmitResult::Done(done) => Some(done),
        online::SubmitResult::Failed(failed) => Some(failed),
    };
    if let Some(settled) = &settled {
        if settled.get("status").and_then(|v| v.as_str()) == Some("failed") {
            let op_error = settled.get("error").cloned().unwrap_or(Value::Null);
            return economy_failed_with_op_error(op_error);
        }
    }
    let mut next = ctx.current.clone();
    if let Some(obj) = next.as_object_mut() {
        obj.insert("tentTier".to_string(), json!(next_tier));
    }
    ctx.save_and_return(Ok(next), Map::new()).await
}

async fn drop(ctx: &Ctx, data: &Value) -> Response {
    let Some((space, tx, ty)) = online::load_my_position(&ctx.state, &ctx.owner_key).await else {
        return err409("position_unknown");
    };
    let result = wb_economy::drop_item(&ctx.current, field(data, "itemId"), data.get("count"));
    let (profile, item_id, count) = match result {
        Ok(v) => v,
        Err(code) => return error_response(code),
    };
    if !online::store_profile(&ctx.state, &ctx.owner_key, &profile).await {
        return err503("store_failed");
    }
    let drop_entry = json!({
        "id": random_uuid(),
        "itemId": item_id,
        "count": count,
        "x": tx,
        "y": ty,
        "at": now_ms(),
    });
    if !online::add_ground_item_drop(&ctx.state, &space, drop_entry).await {
        let _ = online::store_profile(&ctx.state, &ctx.owner_key, &ctx.current).await;
        return err503("store_failed");
    }
    wb_ok(json!({
        "profile": profile,
        "dropped": { "itemId": item_id, "count": count },
        "space": space,
    }))
}

async fn eat(ctx: &Ctx, data: &Value) -> Response {
    let result = wb_economy::eat_item(&ctx.current, field(data, "itemId"), now_ms());
    match result {
        Err(code) => error_response(code),
        Ok((transition, item)) => {
            let item_name = item
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mut extra = Map::new();
            extra.insert("itemName".to_string(), json!(item_name));
            let heal = item.get("heal").and_then(|v| v.as_f64()).unwrap_or(0.0);
            if ctx.current.get("role").and_then(|v| v.as_str()) == Some("medic") && heal != 0.0 {
                let with_xp = add_mastery_xp(&transition.profile, "medic", 2);
                return ctx.save_and_return(Ok(with_xp), extra).await;
            }
            ctx.save_and_return(Ok(transition.profile), extra).await
        }
    }
}

/// roles.ts の addMasteryXp（medic の食事経験値用に必要な範囲）。
fn add_mastery_xp(profile: &Value, role: &str, amount: i64) -> Value {
    if role == "free" || amount <= 0 {
        return profile.clone();
    }
    let mut next = profile.clone();
    let current_xp = next
        .get("mastery")
        .and_then(|m| m.get(role))
        .and_then(|r| r.get("xp"))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    if let Some(obj) = next.as_object_mut() {
        let mastery = obj
            .entry("mastery".to_string())
            .or_insert_with(|| json!({}));
        if let Some(mastery_obj) = mastery.as_object_mut() {
            mastery_obj.insert(role.to_string(), json!({ "xp": current_xp + amount }));
        }
    }
    next
}

async fn set_title(ctx: &Ctx, data: &Value) -> Response {
    let Some(title_raw) = data.get("title") else {
        return error_response("invalid_request");
    };
    if !title_raw.is_string() {
        return error_response("invalid_request");
    }
    let wanted = wb_board::sanitize_player_title(title_raw);
    if wanted.is_empty() {
        let mut next = ctx.current.clone();
        if let Some(obj) = next.as_object_mut() {
            obj.remove("title");
        }
        return ctx.save_and_return(Ok(next), Map::new()).await;
    }
    if !wb_board::is_title_unlocked(&ctx.current, &wanted) {
        return err409("title_locked");
    }
    let mut next = ctx.current.clone();
    if let Some(obj) = next.as_object_mut() {
        obj.insert("title".to_string(), json!(wanted));
    }
    ctx.save_and_return(Ok(next), Map::new()).await
}

async fn enhance(ctx: &Ctx, data: &Value) -> Response {
    let discord_id = match ctx.coin_gate() {
        Ok(d) => d,
        Err(r) => return r,
    };
    if let Some(r) = ctx.work_gate("enhance").await {
        return r;
    }
    let def = wb_items::item_by_id(field(data, "itemId"));
    let Some(def) = def else {
        return error_response("unknown_item");
    };
    let is_tool = def
        .get("tool")
        .and_then(|v| v.as_str())
        .is_some_and(|s| !s.is_empty());
    if !is_tool {
        return error_response("unknown_item");
    }
    let def_id = def.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let owned = ctx
        .current
        .get("items")
        .and_then(|i| i.get(def_id))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    if owned <= 0 {
        return error_response("not_enough_items");
    }
    let level = ctx
        .current
        .get("enhance")
        .and_then(|e| e.get(def_id))
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    if level >= wb_profile::ENHANCE_MAX_LEVEL {
        return err409("max_level");
    }
    let tier = def.get("tier").and_then(|v| v.as_i64()).unwrap_or(1);
    let (material_id, material_count) = wb_profile::enhance_material(tier);
    if wb_profile::count_item(&ctx.current, material_id) < material_count {
        return error_response("not_enough_items");
    }
    let cost = wb_profile::ENHANCE_BASE_COST * (level + 1);
    let Some(balance) = online::read_user_balance(&ctx.state, &discord_id).await else {
        return err503("economy_unavailable");
    };
    if balance < cost {
        return err409("insufficient_balance");
    }
    let Some(removed) = wb_profile::remove_item(&ctx.current, material_id, material_count) else {
        return error_response("not_enough_items");
    };
    let mut enhanced = removed;
    if let Some(obj) = enhanced.as_object_mut() {
        let mut enhance_map = obj
            .get("enhance")
            .and_then(|v| v.as_object())
            .cloned()
            .unwrap_or_default();
        enhance_map.insert(def_id.to_string(), json!(level + 1));
        obj.insert("enhance".to_string(), Value::Object(enhance_map));
    }
    let enhanced = wb_profile::bump_profile_stat(&enhanced, "enhances", 1);
    let resp = ctx
        .save_with_coin(
            Ok(wb_economy::CoinTransition {
                profile: enhanced.clone(),
                coin: Some(wb_economy::CoinMovement {
                    kind: "spend",
                    amount: cost,
                    reason: "tool_enhance".to_string(),
                }),
            }),
            &discord_id,
            Map::new(),
        )
        .await;
    if resp.status() == StatusCode::OK {
        dispatch_effects(ctx, None, 0, enhanced);
    }
    resp
}

fn craft_stat_key(kind: &str) -> &'static str {
    match kind {
        "smelt" => "smelts",
        "cook" => "cooks",
        "weave" => "weaves",
        _ => "crafts",
    }
}

fn with_discovery(profile: &Value, recipe_id: &str) -> Value {
    let found = profile
        .get("discoveredRecipes")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    if found.iter().any(|r| r.as_str() == Some(recipe_id)) {
        return profile.clone();
    }
    let mut next = profile.clone();
    if let Some(obj) = next.as_object_mut() {
        let mut list = found;
        list.push(json!(recipe_id));
        obj.insert("discoveredRecipes".to_string(), Value::Array(list));
    }
    next
}

fn dispatch_effects(ctx: &Ctx, goal_kind: Option<&'static str>, goal_delta: i64, after: Value) {
    let actor_name = {
        let n = ctx.session.username.trim();
        if n.is_empty() {
            "冒険者".to_string()
        } else {
            n.to_string()
        }
    };
    online::dispatch_progress_effects(
        ctx.state.clone(),
        ctx.owner_key.clone(),
        actor_name,
        ctx.current.clone(),
        after,
        goal_kind,
        goal_delta,
        now_ms(),
    );
}

async fn craft(ctx: &Ctx, data: &Value) -> Response {
    let recipe = wb_items::recipe_by_id(field(data, "recipeId"));
    let kind_for_gate = recipe
        .map(wb_items::recipe_kind)
        .unwrap_or_else(|| "craft".to_string());
    if let Some(r) = ctx.work_gate(&kind_for_gate).await {
        return r;
    }
    let inputs = data.get("inputs");
    if let Some(inputs) = inputs.filter(|v| !v.is_null()) {
        let mut rng = rand_f64;
        let result = wb_economy::craft_from_inputs(&ctx.current, inputs, &mut rng);
        let out = match result {
            Ok(o) => o,
            Err(code) => return ctx.save_and_return(Err(code), Map::new()).await,
        };
        let with_found = match (&out.matched, &out.recipe) {
            (true, Some(recipe)) => {
                let rid = recipe.get("id").and_then(|v| v.as_str()).unwrap_or("");
                with_discovery(&out.profile, rid)
            }
            _ => out.profile.clone(),
        };
        let kind = match (&out.matched, &out.recipe) {
            (true, Some(recipe)) => wb_items::recipe_kind(recipe),
            _ => "craft".to_string(),
        };
        let next = wb_profile::bump_profile_stat(&with_found, craft_stat_key(&kind), 1);
        let mut extra = Map::new();
        extra.insert("craftedId".to_string(), json!(out.result_id));
        extra.insert(
            "rareId".to_string(),
            out.rare
                .as_ref()
                .and_then(|r| r.get("id"))
                .cloned()
                .unwrap_or(Value::Null),
        );
        extra.insert("hint".to_string(), json!(out.hint));
        extra.insert("matched".to_string(), json!(out.matched));
        let resp = ctx.save_and_return(Ok(next.clone()), extra).await;
        if resp.status() == StatusCode::OK {
            dispatch_effects(ctx, Some("craft"), 1, next);
        }
        return resp;
    }
    let mut rng = rand_f64;
    let result = wb_economy::craft_item(&ctx.current, field(data, "recipeId"), &mut rng);
    let (transition, recipe, rare) = match result {
        Ok(v) => v,
        Err(code) => return ctx.save_and_return(Err(code), Map::new()).await,
    };
    let recipe_id = recipe.get("id").and_then(|v| v.as_str()).unwrap_or("");
    let discovered = with_discovery(&transition.profile, recipe_id);
    let next = wb_profile::bump_profile_stat(
        &discovered,
        craft_stat_key(&wb_items::recipe_kind(&recipe)),
        1,
    );
    let mut extra = Map::new();
    extra.insert(
        "craftedId".to_string(),
        recipe.get("output").cloned().unwrap_or(Value::Null),
    );
    extra.insert(
        "rareId".to_string(),
        rare.as_ref()
            .and_then(|r| r.get("id"))
            .cloned()
            .unwrap_or(Value::Null),
    );
    extra.insert("hint".to_string(), json!("exact"));
    extra.insert("matched".to_string(), json!(true));
    let resp = ctx.save_and_return(Ok(next.clone()), extra).await;
    if resp.status() == StatusCode::OK {
        dispatch_effects(ctx, Some("craft"), 1, next);
    }
    resp
}

/// token_buy / token_sell 共通の市場オプ提出〜待機。
async fn submit_token_op(ctx: &Ctx, op: Value) -> Result<Value, Response> {
    let op_id = op
        .get("id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if !online::submit_market_op(&ctx.state, &op).await {
        return Err(err503("economy_unavailable"));
    }
    let done = online::wait_for_market_op(&ctx.state, &op_id).await;
    let Some(done) = done else {
        return Err(err503("economy_unavailable"));
    };
    let status = done.get("status").and_then(|v| v.as_str()).unwrap_or("");
    if status == "failed" {
        let message = done
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("取引できませんでした");
        return Err(wb_json(
            StatusCode::CONFLICT,
            json!({ "error": "market_trade_failed", "message": message }),
        ));
    }
    if status != "done" {
        return Err(err409("trade_pending"));
    }
    Ok(done)
}

fn token_response(done: &Value, profile: Value) -> Response {
    let mut out = Map::new();
    out.insert("ok".to_string(), json!(true));
    out.insert("profile".to_string(), profile);
    if let Some(result) = done.get("result").and_then(|v| v.as_object()) {
        for (k, v) in result {
            out.insert(k.clone(), v.clone());
        }
    }
    wb_ok(Value::Object(out))
}

async fn token_buy(ctx: &Ctx, data: &Value) -> Response {
    let discord_id = match ctx.coin_gate() {
        Ok(d) => d,
        Err(r) => return r,
    };
    if let Some(r) = ctx.station_gate("exchange", "not_at_exchange").await {
        return r;
    }
    let aga = field(data, "agaAmount").as_f64();
    let aga_amount = aga.map(|n| n.floor() as i64).unwrap_or(i64::MIN);
    if aga.is_none() || !(1..=1_000_000).contains(&aga_amount) {
        return error_response("invalid_amount");
    }
    let op = json!({
        "id": random_uuid(), "kind": "buy", "userId": discord_id, "amountAga": aga_amount,
    });
    match submit_token_op(ctx, op).await {
        Ok(done) => token_response(&done, ctx.current.clone()),
        Err(r) => r,
    }
}

async fn token_sell(ctx: &Ctx, data: &Value) -> Response {
    let discord_id = match ctx.coin_gate() {
        Ok(d) => d,
        Err(r) => return r,
    };
    if let Some(r) = ctx.station_gate("exchange", "not_at_exchange").await {
        return r;
    }
    let token_amount = field(data, "tokenAmount").as_f64();
    match token_amount {
        Some(n) if n > 0.0 && n <= 1_000_000.0 => {}
        _ => return error_response("invalid_amount"),
    }
    let op = json!({
        "id": random_uuid(), "kind": "sell", "userId": discord_id,
        "tokenAmount": token_amount.unwrap(),
    });
    match submit_token_op(ctx, op).await {
        Ok(done) => token_response(&done, ctx.current.clone()),
        Err(r) => r,
    }
}

async fn token_convert(ctx: &Ctx) -> Response {
    let discord_id = match ctx.coin_gate() {
        Ok(d) => d,
        Err(r) => return r,
    };
    if let Some(r) = ctx.station_gate("exchange", "not_at_exchange").await {
        return r;
    }
    let mut working = ctx.current.clone();
    let mut nonce = working
        .get("tokenConvertNonce")
        .and_then(|v| v.as_str())
        .map(str::to_string);
    let mut count = working
        .get("tokenConvertCount")
        .and_then(|v| v.as_i64())
        .unwrap_or(0);
    if nonce.is_none() {
        count = working
            .get("items")
            .and_then(|i| i.get("ago_token"))
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        if count <= 0 {
            return error_response("not_enough_items");
        }
        let new_nonce = random_uuid();
        if let Some(obj) = working.as_object_mut() {
            obj.insert("tokenConvertNonce".to_string(), json!(new_nonce));
            obj.insert("tokenConvertCount".to_string(), json!(count));
        }
        let _ = online::store_profile(&ctx.state, &ctx.owner_key, &working).await;
        nonce = Some(new_nonce);
    }
    let nonce = nonce.unwrap();
    let op = json!({
        "id": nonce, "kind": "convert", "userId": discord_id, "count": count,
    });
    let mut done = online::load_market_op(&ctx.state, &nonce).await;
    if done.is_none() {
        if !online::submit_market_op(&ctx.state, &op).await {
            return err503("economy_unavailable");
        }
        done = online::wait_for_market_op(&ctx.state, &nonce).await;
    } else if matches!(
        done.as_ref()
            .and_then(|d| d.get("status"))
            .and_then(|v| v.as_str()),
        Some("pending") | Some("processing")
    ) {
        done = online::wait_for_market_op(&ctx.state, &nonce).await;
    }
    let Some(done) = done else {
        return err503("economy_unavailable");
    };
    let status = done.get("status").and_then(|v| v.as_str()).unwrap_or("");
    if status == "failed" {
        let mut cleared = working.clone();
        if let Some(obj) = cleared.as_object_mut() {
            obj.remove("tokenConvertNonce");
            obj.remove("tokenConvertCount");
        }
        let _ = online::store_profile(&ctx.state, &ctx.owner_key, &cleared).await;
        let message = done
            .get("error")
            .and_then(|v| v.as_str())
            .unwrap_or("変換できませんでした");
        return wb_json(
            StatusCode::CONFLICT,
            json!({ "error": "market_trade_failed", "message": message }),
        );
    }
    if status != "done" {
        return err409("trade_pending");
    }
    let removed = wb_profile::remove_item(&working, "ago_token", count).unwrap_or(working.clone());
    let mut final_profile = removed;
    if let Some(obj) = final_profile.as_object_mut() {
        obj.remove("tokenConvertNonce");
        obj.remove("tokenConvertCount");
    }
    let _ = online::store_profile(&ctx.state, &ctx.owner_key, &final_profile).await;
    token_response(&done, final_profile)
}

async fn steal(ctx: &Ctx, data: &Value) -> Response {
    let discord_id = match ctx.coin_gate() {
        Ok(d) => d,
        Err(r) => return r,
    };
    let Some(target_id) = field(data, "targetId").as_str() else {
        return error_response("invalid_action");
    };
    if ctx.state.bot_api.is_none() {
        return error_response("invalid_action");
    }
    let Some(target_key) = online::find_presence_owner_key(&ctx.state, target_id).await else {
        return error_response("target_protected");
    };
    if target_key == ctx.owner_key {
        return error_response("self_target");
    }
    let Some(victim_id) = target_key.strip_prefix("discord:").map(str::to_string) else {
        return error_response("target_protected");
    };
    let target = online::load_profile(&ctx.state, &target_key).await;
    let actor_coins = online::read_user_balance(&ctx.state, &discord_id).await;
    let target_coins = online::read_user_balance(&ctx.state, &victim_id).await;
    let (Some(actor_coins), Some(target_coins)) = (actor_coins, target_coins) else {
        return err503("economy_unavailable");
    };
    let mut rng = rand_f64;
    let result = wb_economy::resolve_steal(
        &ctx.current,
        &target,
        now_ms(),
        &mut rng,
        actor_coins,
        target_coins,
    );
    let out = match result {
        Ok(o) => o,
        Err(code) => return error_response(code),
    };
    if !online::store_profile(&ctx.state, &ctx.owner_key, &out.actor).await {
        return err503("store_failed");
    }
    if !online::store_profile(&ctx.state, &target_key, &out.target).await {
        let _ = online::store_profile(&ctx.state, &ctx.owner_key, &ctx.current).await;
        return err503("store_failed");
    }
    async fn rollback(ctx: &Ctx, target_key: &str, target: &Value) {
        let _ = online::store_profile(&ctx.state, &ctx.owner_key, &ctx.current).await;
        let _ = online::store_profile(&ctx.state, target_key, target).await;
    }
    // コインの移動: 成功は steal オプ、失敗は罰金の spend オプ
    let op = if out.success {
        build_economy_op(
            &BuildOpInput {
                kind: "steal",
                user_key: &ctx.owner_key,
                discord_id: &json!(discord_id),
                amount: &json!(out.amount),
                reason: &json!("steal"),
                to_discord_id: None,
                from_discord_id: Some(&json!(victim_id)),
                payout: None,
                prepaid: None,
            },
            &random_uuid(),
            now_ms(),
        )
    } else if let Some(coin) = &out.coin {
        build_economy_op(
            &BuildOpInput {
                kind: coin.kind,
                user_key: &ctx.owner_key,
                discord_id: &json!(discord_id),
                amount: &json!(coin.amount),
                reason: &json!(coin.reason),
                to_discord_id: None,
                from_discord_id: None,
                payout: None,
                prepaid: None,
            },
            &random_uuid(),
            now_ms(),
        )
    } else {
        None
    };
    let mut applied_amount: Option<i64> = None;
    if let Some(op) = op {
        let op_id = op
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let settled = match online::submit_economy_op(&ctx.state, &op).await {
            online::SubmitResult::Unavailable => {
                rollback(ctx, &target_key, &target).await;
                return err503("economy_failed");
            }
            online::SubmitResult::Pending(_) => {
                online::wait_for_op_done(&ctx.state, &ctx.owner_key, &op_id, None).await
            }
            online::SubmitResult::Done(done) => Some(done),
            online::SubmitResult::Failed(failed) => Some(failed),
        };
        if let Some(settled) = &settled {
            match settled.get("status").and_then(|v| v.as_str()) {
                Some("failed") => {
                    rollback(ctx, &target_key, &target).await;
                    let op_error = settled.get("error").cloned().unwrap_or(Value::Null);
                    return economy_failed_with_op_error(op_error);
                }
                Some("done") => {
                    applied_amount = settled.get("appliedAmount").and_then(|v| v.as_i64());
                }
                _ => {}
            }
        }
    }
    let balance = online::read_user_balance(&ctx.state, &discord_id).await;
    let mut out_json = json!({
        "profile": out.actor,
        "success": out.success,
        "amount": applied_amount.unwrap_or(out.amount),
    });
    if let Some(balance) = balance {
        out_json
            .as_object_mut()
            .unwrap()
            .insert("balance".to_string(), json!(balance));
    }
    wb_ok(out_json)
}
