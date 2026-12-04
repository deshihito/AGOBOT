//! 原本: app/api/worldbox/guild-shop/route.ts

use std::sync::Arc;

use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Map, Value};

use crate::api::worldbox::{
    wb_ok, wb_owner_key, wb_parse_body, wb_same_origin, wb_session, wb_user_lock,
};
use crate::auth::session::AuthProvider;
use crate::weblib::worldbox::g3::bridge::{build_economy_op, BuildOpInput};
use crate::weblib::worldbox::g3::guild_shop as wb_gshop;
use crate::weblib::worldbox::g3::items as wb_items;
use crate::weblib::worldbox::g3::profile as wb_profile;
use crate::weblib::worldbox::g3::shared as wb_shared;
use crate::weblib::worldbox::g3::util::now_ms;
use crate::AppState;

use super::online;
use super::utilx::{as_f64, err, err400, err403, err409, err503, field};

const BUY_RANGE: f64 = 3.5;

/// 国家設定込みの実効役職（任命大臣を含む）。原本 resolvedRole。
async fn resolved_role(state: &AppState, nations: &Value, owner_key: &str) -> Option<String> {
    let membership = nations.get("members").and_then(|m| m.get(owner_key))?;
    let nation_id = membership
        .get("nationId")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let stored = membership
        .get("role")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let nation = nations.get("nations").and_then(|n| n.get(nation_id));
    let Some(nation) = nation else {
        return Some(stored);
    };
    let settings = online::load_nation_settings(state, nation_id).await;
    let keys = wb_shared::member_keys_of(nations, nation_id);
    Some(
        wb_shared::resolve_member_role(nation, &settings, owner_key, &stored, &keys)
            .unwrap_or(stored),
    )
}

fn membership_of(nations: &Value, owner_key: &str) -> Option<(String, Value)> {
    let membership = nations.get("members")?.get(owner_key)?;
    let nation_id = membership
        .get("nationId")
        .and_then(|v| v.as_str())?
        .to_string();
    Some((nation_id, membership.clone()))
}

/// 原本 view: 全区画と出品（売り手の生キーは出さない）。
fn shop_view(shop_state: &Value, nations: &Value, viewer_key: &str) -> Map<String, Value> {
    let plots: Vec<Value> = shop_state
        .get("plots")
        .and_then(|v| v.as_array())
        .map(|plots| {
            plots
                .iter()
                .map(|plot| {
                    if plot.is_null() {
                        return Value::Null;
                    }
                    let guild_id = plot.get("guildId").and_then(|v| v.as_str()).unwrap_or("");
                    let guild_name = nations
                        .get("nations")
                        .and_then(|n| n.get(guild_id))
                        .and_then(|n| n.get("name"))
                        .and_then(|v| v.as_str())
                        .unwrap_or(guild_id);
                    let listings: Vec<Value> = plot
                        .get("listings")
                        .and_then(|v| v.as_array())
                        .map(|listings| {
                            listings
                                .iter()
                                .map(|l| {
                                    let item_id =
                                        l.get("itemId").and_then(|v| v.as_str()).unwrap_or("");
                                    let name = wb_items::item_by_id_str(item_id)
                                        .and_then(|d| d.get("name"))
                                        .and_then(|v| v.as_str())
                                        .unwrap_or(item_id);
                                    json!({
                                        "id": l.get("id").cloned().unwrap_or(Value::Null),
                                        "itemId": item_id,
                                        "name": name,
                                        "available": wb_gshop::listing_available(l),
                                        "price": l.get("price").cloned().unwrap_or(json!(0)),
                                        "mine": l.get("sellerKey").and_then(|v| v.as_str())
                                            == Some(viewer_key),
                                    })
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    json!({
                        "idx": plot.get("idx").cloned().unwrap_or(Value::Null),
                        "guildId": guild_id,
                        "guildName": guild_name,
                        "listings": listings,
                    })
                })
                .collect()
        })
        .unwrap_or_default();
    let mut out = Map::new();
    out.insert("plots".to_string(), Value::Array(plots));
    out.insert("plotFee".to_string(), json!(wb_gshop::GUILD_PLOT_FEE));
    out
}

/// 完売した出品を取り除いた状態（原本 respond の prune）。
fn pruned(shop_state: &Value) -> Value {
    let mut next = shop_state.clone();
    if let Some(plots) = next.get_mut("plots").and_then(|v| v.as_array_mut()) {
        for plot in plots.iter_mut() {
            if plot.is_null() {
                continue;
            }
            if let Some(listings) = plot.get_mut("listings").and_then(|v| v.as_array_mut()) {
                listings.retain(|l| wb_gshop::listing_available(l) > 0);
            }
        }
    }
    next
}

enum Rollback {
    None,
    Profile { key: String, profile: Value },
    Sellers(Vec<(String, Value)>),
}

/// 原本 respond: prune → 保存（失敗時はロールバック）→ レスポンス。
#[allow(clippy::too_many_arguments)]
async fn respond(
    state: &AppState,
    next: &Value,
    nations: &Value,
    viewer_key: &str,
    my_guild: Option<&str>,
    my_role: Option<&str>,
    rollback: Rollback,
    after_store: Option<(String, String, String)>, // (guildId, body, eventId)
) -> Response {
    let pruned_state = pruned(next);
    if !online::store_guild_shop_state(state, &pruned_state).await {
        match rollback {
            Rollback::Profile { key, profile } => {
                let _guard = wb_user_lock(&key).await;
                let _ = online::store_profile(state, &key, &profile).await;
            }
            Rollback::Sellers(list) => {
                for (key, profile) in &list {
                    let _guard = wb_user_lock(key).await;
                    let _ = online::store_profile(state, key, profile).await;
                }
            }
            Rollback::None => {}
        }
        return err503("store_failed");
    }
    if let Some((guild_id, body, event_id)) = after_store {
        let _ = online::enqueue_union_discord_event(
            state,
            Some(&guild_id),
            "ギルドショップ",
            &body,
            Some(event_id),
        )
        .await;
    }
    let mut out = shop_view(&pruned_state, nations, viewer_key);
    let mut ordered = Map::new();
    ordered.insert("ok".to_string(), json!(true));
    ordered.append(&mut out);
    ordered.insert(
        "myGuildId".to_string(),
        my_guild.map(|g| json!(g)).unwrap_or(Value::Null),
    );
    ordered.insert(
        "myRole".to_string(),
        my_role.map(|r| json!(r)).unwrap_or(Value::Null),
    );
    wb_ok(Value::Object(ordered))
}

/// ロビー位置（プレゼンス → セーブ、ロビーのみ）。原本 lobbyPosition。
async fn lobby_position(state: &AppState, owner_key: &str) -> Option<(f64, f64)> {
    let self_id = wb_shared::presence_id_for(owner_key);
    let now = now_ms();
    let entries = online::list_presence(state).await;
    for entry in &entries {
        if entry.get("id").and_then(|v| v.as_str()) == Some(self_id.as_str())
            && entry.get("space").and_then(|v| v.as_str()) == Some("lobby")
            && now - entry.get("ts").and_then(|v| v.as_i64()).unwrap_or(0) <= 15_000
        {
            return Some((
                entry.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
                entry.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
            ));
        }
    }
    let saved = wb_shared::parse_save(
        online::load_worldbox_save(state, owner_key)
            .await
            .as_deref(),
    )?;
    if saved.get("space").and_then(|v| v.as_str()) == Some("lobby") {
        return Some((
            saved.get("x").and_then(|v| v.as_f64()).unwrap_or(0.0),
            saved.get("y").and_then(|v| v.as_f64()).unwrap_or(0.0),
        ));
    }
    None
}

/// 自分の pending spend 合計（残高チェック用）。
async fn pending_spend(state: &AppState, owner_key: &str) -> i64 {
    online::load_my_economy_ops(state, owner_key)
        .await
        .iter()
        .filter(|o| {
            o.get("status").and_then(|v| v.as_str()) == Some("pending")
                && o.get("kind").and_then(|v| v.as_str()) == Some("spend")
        })
        .map(|o| o.get("amount").and_then(|v| v.as_i64()).unwrap_or(0))
        .sum()
}

pub async fn get_guild_shop(state: State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let Some(session) = wb_session(&state, &headers) else {
        return err(StatusCode::UNAUTHORIZED, "unauthorized");
    };
    if state.bot_api.is_none() {
        return err503("guild_shop_unavailable");
    }
    let owner_key = wb_owner_key(&session);
    let shop_state = online::load_guild_shop_state(&state).await;
    let nations = online::load_nations_state(&state).await;
    let my_guild = membership_of(&nations, &owner_key).map(|(g, _)| g);
    let my_role = resolved_role(&state, &nations, &owner_key).await;
    let mut out = shop_view(&shop_state, &nations, &owner_key);
    out.insert(
        "myGuildId".to_string(),
        my_guild.map(|g| json!(g)).unwrap_or(Value::Null),
    );
    out.insert(
        "myRole".to_string(),
        my_role.map(|r| json!(r)).unwrap_or(Value::Null),
    );
    wb_ok(Value::Object(out))
}

pub async fn post_guild_shop(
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
        return err503("guild_shop_unavailable");
    }
    if session.provider != AuthProvider::Discord {
        return err403("discord_required");
    }
    let discord_id = session.id.clone();
    let Some(parsed) = wb_parse_body(&body) else {
        return err400("invalid_request");
    };
    let owner_key = wb_owner_key(&session);
    let _guard = wb_user_lock("guild-shop:state").await;
    let shop_state = online::load_guild_shop_state(&state).await;
    let nations = online::load_nations_state(&state).await;
    let my_guild = membership_of(&nations, &owner_key).map(|(g, _)| g);
    let my_role = resolved_role(&state, &nations, &owner_key).await;
    let is_leader = my_role.as_deref() == Some("king") || my_role.as_deref() == Some("minister");
    let action = field(&parsed, "action").as_str().unwrap_or("");
    let now = now_ms();

    match action {
        "register" => {
            let Some(guild_id) = &my_guild else {
                return err403("leader_only");
            };
            if !is_leader {
                return err403("leader_only");
            }
            let idx = as_f64(field(&parsed, "plotIdx"))
                .map(|n| n.floor() as i64)
                .unwrap_or(-1);
            if idx < 0 || idx >= wb_gshop::GUILD_PLOT_COUNT as i64 {
                return err400("invalid_plot");
            }
            let plots = shop_state
                .get("plots")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            if plots.get(idx as usize).is_some_and(|p| !p.is_null()) {
                return err409("plot_taken");
            }
            if wb_gshop::plot_of_guild(&shop_state, guild_id).is_some() {
                return err409("already_has_plot");
            }
            let balance = online::read_user_balance(&state, &discord_id).await;
            let pending = pending_spend(&state, &owner_key).await;
            if balance.is_none() || balance.unwrap() - pending < wb_gshop::GUILD_PLOT_FEE {
                return err409("insufficient_balance");
            }
            let fee_seq = shop_state
                .get("feeSeq")
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
                + 1;
            let op = build_economy_op(
                &BuildOpInput {
                    kind: "spend",
                    user_key: &owner_key,
                    discord_id: &json!(discord_id),
                    amount: &json!(wb_gshop::GUILD_PLOT_FEE),
                    reason: &json!("guild_plot_fee"),
                    to_discord_id: None,
                    from_discord_id: None,
                    payout: None,
                    prepaid: None,
                },
                &format!("gshop-fee-{discord_id}-{fee_seq}"),
                now,
            );
            let enqueued = match op {
                Some(op) => online::enqueue_economy_op_once(&state, &op).await,
                None => false,
            };
            if !enqueued {
                return err503("economy_failed");
            }
            let mut next = shop_state.clone();
            if let Some(obj) = next.as_object_mut() {
                let mut new_plots = plots;
                new_plots[idx as usize] =
                    json!({ "idx": idx, "guildId": guild_id, "listings": [] });
                obj.insert("plots".to_string(), Value::Array(new_plots));
                obj.insert("feeSeq".to_string(), json!(fee_seq));
            }
            respond(
                &state,
                &next,
                &nations,
                &owner_key,
                my_guild.as_deref(),
                my_role.as_deref(),
                Rollback::None,
                None,
            )
            .await
        }
        "unregister" => {
            let Some(guild_id) = &my_guild else {
                return err403("leader_only");
            };
            if !is_leader {
                return err403("leader_only");
            }
            let Some(plot) = wb_gshop::plot_of_guild(&shop_state, guild_id).cloned() else {
                return err409("no_plot");
            };
            // 残っている出品は各売り手へ返却する
            let mut restored: Vec<(String, Value)> = Vec::new();
            let listings = plot
                .get("listings")
                .and_then(|v| v.as_array())
                .cloned()
                .unwrap_or_default();
            for listing in &listings {
                let left = wb_gshop::listing_available(listing);
                if left <= 0 {
                    continue;
                }
                let seller_key = listing
                    .get("sellerKey")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let item_id = listing
                    .get("itemId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let prev = {
                    let _seller_guard = wb_user_lock(&seller_key).await;
                    let seller_profile = online::load_profile(&state, &seller_key).await;
                    let added = wb_profile::add_item(&seller_profile, &item_id, left);
                    if online::store_profile(&state, &seller_key, &added).await {
                        Some(seller_profile)
                    } else {
                        None
                    }
                };
                let Some(prev) = prev else {
                    // 途中まで戻した分を巻き戻す
                    for (key, profile) in &restored {
                        let _g = wb_user_lock(key).await;
                        let _ = online::store_profile(&state, key, profile).await;
                    }
                    return err503("store_failed");
                };
                restored.push((seller_key, prev));
            }
            let plot_idx = plot.get("idx").and_then(|v| v.as_i64()).unwrap_or(0);
            let mut next = shop_state.clone();
            if let Some(plots) = next.get_mut("plots").and_then(|v| v.as_array_mut()) {
                if let Some(slot) = plots.get_mut(plot_idx as usize) {
                    *slot = Value::Null;
                }
            }
            respond(
                &state,
                &next,
                &nations,
                &owner_key,
                my_guild.as_deref(),
                my_role.as_deref(),
                Rollback::Sellers(restored),
                None,
            )
            .await
        }
        "list" => {
            let Some(guild_id) = &my_guild else {
                return err409("no_union");
            };
            let Some(plot) = wb_gshop::plot_of_guild(&shop_state, guild_id).cloned() else {
                return err409("no_plot");
            };
            let available_count = plot
                .get("listings")
                .and_then(|v| v.as_array())
                .map(|listings| {
                    listings
                        .iter()
                        .filter(|l| wb_gshop::listing_available(l) > 0)
                        .count()
                })
                .unwrap_or(0);
            if available_count >= wb_gshop::GUILD_LISTING_MAX {
                return err409("too_many_listings");
            }
            let item_id = field(&parsed, "itemId").as_str().unwrap_or("");
            let def = wb_items::item_by_id_str(item_id);
            let count = as_f64(field(&parsed, "count"))
                .map(|n| n.floor() as i64)
                .unwrap_or(0);
            let price = as_f64(field(&parsed, "price"))
                .map(|n| n.floor() as i64)
                .unwrap_or(0);
            if def.is_none() || count <= 0 || count > 999 || price <= 0 || price > 1_000_000 {
                return err400("invalid_listing");
            }
            let _user_guard = wb_user_lock(&owner_key).await;
            let profile = online::load_profile(&state, &owner_key).await;
            if wb_profile::count_item(&profile, item_id) < count {
                return err409("not_enough_items");
            }
            let Some(removed) = wb_profile::remove_item(&profile, item_id, count) else {
                return err409("not_enough_items");
            };
            if !online::store_profile(&state, &owner_key, &removed).await {
                return err503("store_failed");
            }
            let seq = shop_state
                .get("listingSeq")
                .and_then(|v| v.as_i64())
                .unwrap_or(0)
                + 1;
            let listing = json!({
                "id": format!("l{seq}"), "sellerKey": owner_key, "itemId": item_id,
                "count": count, "sold": 0, "price": price,
            });
            let plot_idx = plot.get("idx").and_then(|v| v.as_i64()).unwrap_or(0);
            let mut next = shop_state.clone();
            if let Some(plots) = next.get_mut("plots").and_then(|v| v.as_array_mut()) {
                if let Some(slot) = plots.get_mut(plot_idx as usize) {
                    if let Some(listings) = slot.get_mut("listings").and_then(|v| v.as_array_mut())
                    {
                        listings.push(listing);
                    }
                }
            }
            if let Some(obj) = next.as_object_mut() {
                obj.insert("listingSeq".to_string(), json!(seq));
            }
            respond(
                &state,
                &next,
                &nations,
                &owner_key,
                my_guild.as_deref(),
                my_role.as_deref(),
                Rollback::Profile {
                    key: owner_key.clone(),
                    profile,
                },
                None,
            )
            .await
        }
        "unlist" => {
            let listing_id = field(&parsed, "listingId").as_str().unwrap_or("");
            let Some((plot, listing)) = wb_gshop::find_listing(&shop_state, listing_id) else {
                return err(StatusCode::NOT_FOUND, "no_listing");
            };
            let plot = plot.clone();
            let listing = listing.clone();
            let seller_key = listing
                .get("sellerKey")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let mine = seller_key == owner_key;
            let leader_of_plot =
                my_guild.as_deref() == plot.get("guildId").and_then(|v| v.as_str()) && is_leader;
            if !mine && !leader_of_plot {
                return err403("not_seller");
            }
            let left = wb_gshop::listing_available(&listing);
            let mut prev_seller: Option<(String, Value)> = None;
            if left > 0 {
                let item_id = listing
                    .get("itemId")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                let prev = {
                    let _seller_guard = wb_user_lock(&seller_key).await;
                    let seller_profile = online::load_profile(&state, &seller_key).await;
                    let added = wb_profile::add_item(&seller_profile, &item_id, left);
                    if online::store_profile(&state, &seller_key, &added).await {
                        Some(seller_profile)
                    } else {
                        None
                    }
                };
                let Some(prev) = prev else {
                    return err503("store_failed");
                };
                prev_seller = Some((seller_key.clone(), prev));
            }
            let listing_id_owned = listing
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let plot_idx = plot.get("idx").and_then(|v| v.as_i64()).unwrap_or(0);
            let mut next = shop_state.clone();
            if let Some(plots) = next.get_mut("plots").and_then(|v| v.as_array_mut()) {
                if let Some(slot) = plots.get_mut(plot_idx as usize) {
                    if let Some(listings) = slot.get_mut("listings").and_then(|v| v.as_array_mut())
                    {
                        listings.retain(|l| {
                            l.get("id").and_then(|v| v.as_str()) != Some(listing_id_owned.as_str())
                        });
                    }
                }
            }
            let rollback = match prev_seller {
                Some((key, profile)) => Rollback::Profile { key, profile },
                None => Rollback::None,
            };
            respond(
                &state,
                &next,
                &nations,
                &owner_key,
                my_guild.as_deref(),
                my_role.as_deref(),
                rollback,
                None,
            )
            .await
        }
        "buy" => {
            let listing_id = field(&parsed, "listingId").as_str().unwrap_or("");
            let Some((plot, listing)) = wb_gshop::find_listing(&shop_state, listing_id) else {
                return err(StatusCode::NOT_FOUND, "no_listing");
            };
            let plot = plot.clone();
            let listing = listing.clone();
            let count = as_f64(field(&parsed, "count"))
                .map(|n| n.floor() as i64)
                .unwrap_or(1);
            if count <= 0 || count > wb_gshop::listing_available(&listing) {
                return err409("not_enough_stock");
            }
            let seller_key = listing
                .get("sellerKey")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if seller_key == owner_key {
                return err409("own_listing");
            }
            let Some((px, py)) = lobby_position(&state, &owner_key).await else {
                return err409("position_unknown");
            };
            let plot_idx = plot.get("idx").and_then(|v| v.as_i64()).unwrap_or(0) as usize;
            let anchor = wb_gshop::GUILD_PLOT_ANCHORS[plot_idx];
            let dist = ((px - (anchor.0 as f64 + 0.5)).powi(2)
                + (py - (anchor.1 as f64 + 0.5)).powi(2))
            .sqrt();
            if dist > BUY_RANGE {
                return err409("too_far");
            }
            let price = listing.get("price").and_then(|v| v.as_i64()).unwrap_or(0);
            let cost = price * count;
            let balance = online::read_user_balance(&state, &discord_id).await;
            let pending = pending_spend(&state, &owner_key).await;
            if balance.is_none() || balance.unwrap() - pending < cost {
                return err409("insufficient_balance");
            }
            let sold = listing.get("sold").and_then(|v| v.as_i64()).unwrap_or(0);
            let new_sold = sold + count;
            let listing_id_owned = listing
                .get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let buy_op = build_economy_op(
                &BuildOpInput {
                    kind: "spend",
                    user_key: &owner_key,
                    discord_id: &json!(discord_id),
                    amount: &json!(cost),
                    reason: &json!("guild_shop_buy"),
                    to_discord_id: None,
                    from_discord_id: None,
                    payout: None,
                    prepaid: None,
                },
                &format!("gshop-buy-{listing_id_owned}-{new_sold}"),
                now,
            );
            let Some(buy_op) = buy_op else {
                return err503("economy_failed");
            };
            match online::submit_economy_op(&state, &buy_op).await {
                online::SubmitResult::Unavailable => return err503("economy_failed"),
                online::SubmitResult::Failed(_) => return err409("economy_failed"),
                _ => {}
            }
            // 売り手への入金（税率を差し引いた額）と税の国庫計上
            let plot_guild = plot
                .get("guildId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let plot_settings = online::load_nation_settings(&state, &plot_guild).await;
            let tax_rate = wb_shared::tax_rate_of(&plot_settings);
            if let Some(seller_discord) = seller_key.strip_prefix("discord:") {
                let proceeds = wb_gshop::seller_proceeds(price, count, tax_rate);
                let sale_op = build_economy_op(
                    &BuildOpInput {
                        kind: "earn",
                        user_key: &seller_key,
                        discord_id: &json!(seller_discord),
                        amount: &json!(proceeds),
                        reason: &json!("guild_shop_sale"),
                        to_discord_id: None,
                        from_discord_id: None,
                        payout: None,
                        prepaid: None,
                    },
                    &format!("gshop-sale-{listing_id_owned}-{new_sold}"),
                    now,
                );
                if let Some(sale_op) = sale_op {
                    let _ = online::enqueue_economy_op_once(&state, &sale_op).await;
                }
            }
            let tax = wb_gshop::sale_tax_amount(price, count, tax_rate);
            if tax > 0 {
                let _ = online::update_nation_settings(&state, &plot_guild, |cur| {
                    let mut next = cur.clone();
                    if let Some(obj) = next.as_object_mut() {
                        let collected = obj
                            .get("taxCollected")
                            .and_then(|v| v.as_i64())
                            .unwrap_or(0);
                        let treasury = obj.get("treasury").and_then(|v| v.as_i64()).unwrap_or(0);
                        obj.insert("taxCollected".to_string(), json!(collected + tax));
                        obj.insert("treasury".to_string(), json!(treasury + tax));
                    }
                    Some(next)
                })
                .await;
            }
            let _user_guard = wb_user_lock(&owner_key).await;
            let profile = online::load_profile(&state, &owner_key).await;
            let item_id = listing
                .get("itemId")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let added = wb_profile::add_item(&profile, &item_id, count);
            let _ = online::store_profile(&state, &owner_key, &added).await;
            online::bump_metric(&state, "guildShopVolume", cost, now).await;
            let mut next = shop_state.clone();
            if let Some(plots) = next.get_mut("plots").and_then(|v| v.as_array_mut()) {
                if let Some(slot) = plots.get_mut(plot_idx) {
                    if let Some(listings) = slot.get_mut("listings").and_then(|v| v.as_array_mut())
                    {
                        for l in listings.iter_mut() {
                            if l.get("id").and_then(|v| v.as_str())
                                == Some(listing_id_owned.as_str())
                            {
                                if let Some(obj) = l.as_object_mut() {
                                    obj.insert("sold".to_string(), json!(new_sold));
                                }
                            }
                        }
                    }
                }
            }
            let item_name = wb_items::item_by_id_str(&item_id)
                .and_then(|d| d.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or(&item_id)
                .to_string();
            respond(
                &state,
                &next,
                &nations,
                &owner_key,
                my_guild.as_deref(),
                my_role.as_deref(),
                Rollback::Profile {
                    key: owner_key.clone(),
                    profile,
                },
                Some((
                    plot_guild,
                    format!("{item_name} ×{count} が {cost}コインで購入されました"),
                    format!("gshop-buy-{listing_id_owned}-{new_sold}"),
                )),
            )
            .await
        }
        _ => err400("invalid_action"),
    }
}
