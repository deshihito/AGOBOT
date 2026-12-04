//! 広告申請 API（ユーザー側＋オーナー審査側）。
//!
//! 原本: deshihito/BOT web/app/api/dashboard/ads/route.ts、
//!       web/app/api/dashboard/ads/[id]/route.ts、
//!       web/app/api/dashboard/admin/ads/route.ts、
//!       web/app/api/dashboard/admin/ads/[id]/route.ts、
//!       web/lib/ads.ts（スクリーニング廃止・オーナー認可）。
//! スクリーニングは廃止済みで、申請は常に unavailableScreening で作られる。

use std::collections::HashSet;
use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::Response;
use serde_json::{json, Value};

use crate::api::dashboard_routes::request_session;
use crate::api::respond;
use crate::auth::web_sessions::{random_hex, PARTNER_ADS_NAMESPACE};
use crate::dashboard::{load_guild_registry, DashboardContext, GuildRegistryEntry};
use crate::db::bot_api::{iso_from_unix_ms, unix_ms_now, BotApiClient, BotApiError};
use crate::weblib::ads_core::{
    can_approve, can_create_for_guild, count_active_approved, effective_status, is_owner_user,
    new_application_id, normalize_application, normalize_invite_url, unavailable_screening,
    validate_ad_text, validate_reject_input, AdApplication, AD_GLOBAL_APPROVED_LIMIT,
};
use crate::weblib::dashboard_core::{guild_icon_url, is_snowflake};
use crate::AppState;

/// 原本: ownerDiscordId（OWNER_DISCORD_ID が数字のときだけ有効）。
fn owner_discord_id(state: &AppState) -> Option<String> {
    let raw = state.config.owner_discord_id.as_deref()?.trim();
    if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) {
        Some(raw.to_string())
    } else {
        None
    }
}

/// 原本: authorize（ads ルート共通）。ログインとセッション再検証まで。
async fn authorize_ads(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<DashboardContext, Response> {
    let Some(session) = request_session(state, headers) else {
        return Err(respond::error_json(
            StatusCode::UNAUTHORIZED,
            "ログインが必要です",
        ));
    };
    if session.sid.is_none() {
        return Err(respond::error_json(
            StatusCode::UNAUTHORIZED,
            "再ログインが必要です",
        ));
    }
    match state
        .dashboard
        .get_dashboard_context(state.bot_api.as_ref(), &session, unix_ms_now())
        .await
    {
        Some(context) => Ok(context),
        None => Err(respond::error_json(
            StatusCode::UNAUTHORIZED,
            "セッションを確認できませんでした。再ログインしてください",
        )),
    }
}

/// 原本: authorizeOwnerRequest。オーナー未設定なら 404 で存在を隠す。
async fn authorize_owner(
    state: &AppState,
    headers: &HeaderMap,
) -> Result<DashboardContext, Response> {
    let Some(owner_id) = owner_discord_id(state) else {
        return Err(respond::error_json(StatusCode::NOT_FOUND, "見つかりません"));
    };
    let context = authorize_ads(state, headers).await?;
    if !is_owner_user(Some(&context.user.id), Some(&owner_id)) {
        return Err(respond::error_json(
            StatusCode::FORBIDDEN,
            "権限がありません",
        ));
    }
    Ok(context)
}

/// 原本: loadAllApplications（ID 昇順）。
async fn load_all_applications(client: &BotApiClient) -> Result<Vec<AdApplication>, BotApiError> {
    let raw = client.kv_list(PARTNER_ADS_NAMESPACE).await?;
    let mut apps: Vec<AdApplication> = raw
        .iter()
        .filter_map(|(key, value)| normalize_application(key, value))
        .collect();
    apps.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(apps)
}

/// 原本: loadApplication。
async fn load_application(
    client: &BotApiClient,
    id: &str,
) -> Result<Option<AdApplication>, BotApiError> {
    let raw = client.kv_get(PARTNER_ADS_NAMESPACE, id).await?;
    Ok(raw.and_then(|value| normalize_application(id, &value)))
}

/// 原本: saveApplication。
async fn save_application(client: &BotApiClient, app: &AdApplication) -> Result<(), BotApiError> {
    client
        .kv_set(PARTNER_ADS_NAMESPACE, &app.id, app.to_value())
        .await
}

/// f64 のメンバー数を JSON 数値にする（整数なら整数として出す）。
fn member_count_value(count: f64) -> Value {
    if count.fract() == 0.0 && count.abs() < 9.0e15 {
        json!(count as i64)
    } else {
        json!(count)
    }
}

/// GET /api/dashboard/ads
pub async fn get_ads(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let context = match authorize_ads(&state, &headers).await {
        Ok(context) => context,
        Err(response) => return response,
    };
    let Some(client) = state.bot_api.as_ref() else {
        return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした");
    };
    let loaded = async {
        let registry = load_guild_registry(client).await?;
        let apps = load_all_applications(client).await?;
        Ok::<_, BotApiError>((registry, apps))
    }
    .await;
    let (registry, apps) = match loaded {
        Ok(pair) => pair,
        Err(_) => {
            return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした")
        }
    };
    let manageable: Vec<(
        &crate::weblib::dashboard_core::OAuthGuild,
        &GuildRegistryEntry,
    )> = context
        .guilds
        .iter()
        .filter_map(|guild| registry.get(&guild.id).map(|entry| (guild, entry)))
        .collect();
    let guilds: Vec<Value> = manageable
        .iter()
        .map(|(guild, entry)| {
            json!({
                "id": guild.id,
                "name": if entry.name.is_empty() { guild.name.clone() } else { entry.name.clone() },
                "icon": if guild.icon.is_some() { guild.icon.clone() } else { entry.icon.clone() },
                "member_count": member_count_value(entry.member_count),
                "can_create": can_create_for_guild(&apps, &guild.id),
            })
        })
        .collect();
    let manageable_ids: HashSet<&str> = manageable.iter().map(|(g, _)| g.id.as_str()).collect();
    let applications: Vec<Value> = apps
        .iter()
        .filter(|app| manageable_ids.contains(app.guild_id.as_str()))
        .map(|app| app.to_value_with_status(&effective_status(app, None)))
        .collect();
    respond::ok_json(json!({ "guilds": guilds, "applications": applications }))
}

/// POST /api/dashboard/ads
pub async fn post_ads(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    body: axum::body::Bytes,
) -> Response {
    let context = match authorize_ads(&state, &headers).await {
        Ok(context) => context,
        Err(response) => return response,
    };
    let body_value: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => {
            return respond::error_json(
                StatusCode::BAD_REQUEST,
                "リクエストの形式が正しくありません",
            )
        }
    };
    let guild_id = body_value
        .get("guild_id")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    if !is_snowflake(&guild_id) {
        return respond::error_json(
            StatusCode::BAD_REQUEST,
            "サーバーIDの形式が正しくありません",
        );
    }
    let Some(guild) = context.guilds.iter().find(|g| g.id == guild_id).cloned() else {
        return respond::error_json(StatusCode::FORBIDDEN, "このサーバーの管理権限がありません");
    };
    let text = match validate_ad_text(body_value.get("text")) {
        Ok(text) => text,
        Err(message) => return respond::error_json(StatusCode::BAD_REQUEST, &message),
    };
    let url = match normalize_invite_url(body_value.get("url")) {
        Ok(url) => url,
        Err(message) => return respond::error_json(StatusCode::BAD_REQUEST, &message),
    };
    let Some(client) = state.bot_api.as_ref() else {
        return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした");
    };
    let loaded = async {
        let registry = load_guild_registry(client).await?;
        let apps = load_all_applications(client).await?;
        Ok::<_, BotApiError>((registry, apps))
    }
    .await;
    let (registry, apps) = match loaded {
        Ok(pair) => pair,
        Err(_) => {
            return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした")
        }
    };
    let Some(entry) = registry.get(&guild_id) else {
        return respond::error_json(
            StatusCode::NOT_FOUND,
            "このサーバーにはAGOBOTが導入されていません",
        );
    };
    if !can_create_for_guild(&apps, &guild_id) {
        return respond::error_json(
            StatusCode::CONFLICT,
            "このサーバーの申請はすでに審査中です。結果が出るまでお待ちください",
        );
    }
    let now_ms = unix_ms_now();
    let now_iso = iso_from_unix_ms(now_ms);
    let app = AdApplication {
        id: new_application_id(now_ms, &guild_id, &random_hex(4).unwrap_or_default()),
        guild_id: guild_id.clone(),
        guild_name: if entry.name.is_empty() {
            guild.name.clone()
        } else {
            entry.name.clone()
        },
        applicant_user_id: context.user.id.clone(),
        text,
        url,
        status: "pending".to_string(),
        screening: Some(unavailable_screening(&now_iso)),
        created_at: now_iso,
        reviewed_at: None,
        reviewed_by: None,
        reject_reason: None,
        reject_note: None,
        revoke_reason: None,
        expires_at: None,
    };
    match save_application(client, &app).await {
        Ok(()) => respond::json_with_status(
            StatusCode::CREATED,
            json!({ "application": app.to_value() }),
        ),
        Err(_) => respond::error_json(StatusCode::BAD_GATEWAY, "申請を保存できませんでした"),
    }
}

/// PATCH /api/dashboard/ads/{id}
pub async fn patch_ad(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> Response {
    let context = match authorize_ads(&state, &headers).await {
        Ok(context) => context,
        Err(response) => return response,
    };
    let body_value: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => {
            return respond::error_json(
                StatusCode::BAD_REQUEST,
                "リクエストの形式が正しくありません",
            )
        }
    };
    let text = match validate_ad_text(body_value.get("text")) {
        Ok(text) => text,
        Err(message) => return respond::error_json(StatusCode::BAD_REQUEST, &message),
    };
    let url = match normalize_invite_url(body_value.get("url")) {
        Ok(url) => url,
        Err(message) => return respond::error_json(StatusCode::BAD_REQUEST, &message),
    };
    let Some(client) = state.bot_api.as_ref() else {
        return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした");
    };
    let loaded = async {
        let app = load_application(client, &id).await?;
        let registry = load_guild_registry(client).await?;
        Ok::<_, BotApiError>((app, registry))
    }
    .await;
    let (app, registry) = match loaded {
        Ok(pair) => pair,
        Err(_) => {
            return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした")
        }
    };
    let Some(app) = app else {
        return respond::error_json(StatusCode::NOT_FOUND, "申請が見つかりません");
    };
    if !registry.contains_key(&app.guild_id) {
        return respond::error_json(
            StatusCode::NOT_FOUND,
            "このサーバーにはAGOBOTが導入されていません",
        );
    }
    if !context.guilds.iter().any(|g| g.id == app.guild_id) {
        return respond::error_json(StatusCode::FORBIDDEN, "このサーバーの管理権限がありません");
    }
    if app.applicant_user_id != context.user.id {
        return respond::error_json(StatusCode::FORBIDDEN, "編集できるのは申請者本人だけです");
    }
    if app.status != "pending" {
        return respond::error_json(
            StatusCode::CONFLICT,
            "審査中（pending）の申請だけ編集できます",
        );
    }
    let mut updated = app.clone();
    updated.text = text;
    updated.url = url;
    updated.screening = Some(unavailable_screening(&iso_from_unix_ms(unix_ms_now())));
    match save_application(client, &updated).await {
        Ok(()) => respond::ok_json(json!({ "application": updated.to_value() })),
        Err(_) => respond::error_json(StatusCode::BAD_GATEWAY, "申請を保存できませんでした"),
    }
}

/// admin 側の表示用に guild 情報を付けた申請 JSON（原本: withGuild）。
fn with_guild(
    app: &AdApplication,
    status: &str,
    registry: &std::collections::BTreeMap<String, GuildRegistryEntry>,
) -> Value {
    let mut value = app.to_value_with_status(status);
    let guild = match registry.get(&app.guild_id) {
        Some(entry) => json!({
            "name": if entry.name.is_empty() { app.guild_name.clone() } else { entry.name.clone() },
            "icon_url": guild_icon_url(&app.guild_id, entry.icon.as_deref()),
            "member_count": member_count_value(entry.member_count),
            "installed": true,
        }),
        None => json!({
            "name": app.guild_name,
            "icon_url": Value::Null,
            "member_count": Value::Null,
            "installed": false,
        }),
    };
    if let Some(obj) = value.as_object_mut() {
        obj.insert("guild".to_string(), guild);
    }
    value
}

/// GET /api/dashboard/admin/ads
pub async fn get_admin_ads(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if let Err(response) = authorize_owner(&state, &headers).await {
        return response;
    }
    let Some(client) = state.bot_api.as_ref() else {
        return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした");
    };
    let loaded = async {
        let apps = load_all_applications(client).await?;
        let registry = load_guild_registry(client).await?;
        Ok::<_, BotApiError>((apps, registry))
    }
    .await;
    let (apps, registry) = match loaded {
        Ok(pair) => pair,
        Err(_) => {
            return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした")
        }
    };
    let registry_ids: HashSet<String> = registry.keys().cloned().collect();
    let pending: Vec<Value> = apps
        .iter()
        .filter(|app| app.status == "pending")
        .map(|app| with_guild(app, &effective_status(app, Some(&registry_ids)), &registry))
        .collect();
    let approved: Vec<Value> = apps
        .iter()
        .filter(|app| app.status == "approved")
        .map(|app| (app, effective_status(app, Some(&registry_ids))))
        .filter(|(_, status)| status == "approved")
        .map(|(app, status)| with_guild(app, &status, &registry))
        .collect();
    respond::ok_json(json!({
        "pending": pending,
        "approved": approved,
        "approved_count": count_active_approved(&apps, Some(&registry_ids)),
        "approved_limit": AD_GLOBAL_APPROVED_LIMIT,
    }))
}

/// POST /api/dashboard/admin/ads/{id}
pub async fn post_admin_ad(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
    body: axum::body::Bytes,
) -> Response {
    let context = match authorize_owner(&state, &headers).await {
        Ok(context) => context,
        Err(response) => return response,
    };
    let body_value: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => {
            return respond::error_json(
                StatusCode::BAD_REQUEST,
                "リクエストの形式が正しくありません",
            )
        }
    };
    let action = body_value
        .get("action")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    if !["approve", "reject", "revoke"].contains(&action) {
        return respond::error_json(StatusCode::BAD_REQUEST, "操作が正しくありません");
    }
    let Some(client) = state.bot_api.as_ref() else {
        return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした");
    };
    let loaded = async {
        let app = load_application(client, &id).await?;
        let apps = load_all_applications(client).await?;
        let registry = load_guild_registry(client).await?;
        Ok::<_, BotApiError>((app, apps, registry))
    }
    .await;
    let (app, apps, registry) = match loaded {
        Ok(triple) => triple,
        Err(_) => {
            return respond::error_json(StatusCode::BAD_GATEWAY, "申請情報を取得できませんでした")
        }
    };
    let Some(app) = app else {
        return respond::error_json(StatusCode::NOT_FOUND, "申請が見つかりません");
    };
    let registry_ids: HashSet<String> = registry.keys().cloned().collect();
    let now_iso = iso_from_unix_ms(unix_ms_now());
    let mut updated = app.clone();
    updated.reviewed_at = Some(now_iso);
    updated.reviewed_by = Some(context.user.id.clone());
    match action {
        "approve" => {
            if app.status != "pending" {
                return respond::error_json(
                    StatusCode::CONFLICT,
                    "審査中（pending）の申請だけ承認できます",
                );
            }
            if !registry.contains_key(&app.guild_id) {
                return respond::error_json(
                    StatusCode::CONFLICT,
                    "対象サーバーにAGOBOTが導入されていないため承認できません",
                );
            }
            if !can_approve(&apps, Some(&registry_ids)) {
                return respond::error_json(
                    StatusCode::CONFLICT,
                    format!("掲載中の広告が全体上限（{AD_GLOBAL_APPROVED_LIMIT}件）に達しています")
                        .as_str(),
                );
            }
            updated.status = "approved".to_string();
            updated.expires_at = None;
            updated.reject_reason = None;
            updated.reject_note = None;
            updated.revoke_reason = None;
        }
        "reject" => {
            if app.status != "pending" {
                return respond::error_json(
                    StatusCode::CONFLICT,
                    "審査中（pending）の申請だけ却下できます",
                );
            }
            let (reason, note) = match validate_reject_input(
                body_value.get("reject_reason"),
                body_value.get("reject_note"),
            ) {
                Ok(pair) => pair,
                Err(message) => return respond::error_json(StatusCode::BAD_REQUEST, &message),
            };
            updated.status = "rejected".to_string();
            updated.reject_reason = Some(reason);
            updated.reject_note = note;
            updated.revoke_reason = None;
        }
        _ => {
            // revoke
            if effective_status(&app, Some(&registry_ids)) != "approved" {
                return respond::error_json(StatusCode::CONFLICT, "掲載中の広告だけ停止できます");
            }
            updated.status = "revoked".to_string();
            updated.revoke_reason = Some("manual".to_string());
        }
    }
    match save_application(client, &updated).await {
        Ok(()) => respond::ok_json(json!({ "application": updated.to_value() })),
        Err(_) => respond::error_json(StatusCode::BAD_GATEWAY, "審査結果を保存できませんでした"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::test_support::*;
    use axum::http::Method;

    const ADS: &str = "/api/dashboard/ads";
    const ADMIN: &str = "/api/dashboard/admin/ads";

    fn create_body() -> Value {
        json!({
            "guild_id": GUILD_ID,
            "text": "楽しい雑談サーバーです",
            "url": "discord.gg/test-server",
        })
    }

    #[tokio::test]
    async fn ads_create_duplicate_and_list() {
        let (app, _state, cookie) = logged_in_app(None).await;
        // 未ログインは 401。
        let (status, value) = call(app.clone(), Method::GET, ADS, None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(value["error"], json!("ログインが必要です"));
        // 申請作成 → 201。
        let (status, value) = call(
            app.clone(),
            Method::POST,
            ADS,
            Some(&cookie),
            Some(create_body()),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let application = &value["application"];
        assert_eq!(application["status"], json!("pending"));
        assert_eq!(application["url"], json!("https://discord.gg/test-server"));
        assert_eq!(application["screening"]["status"], json!("unavailable"));
        let id = application["id"].as_str().unwrap().to_string();
        // 同ギルドの2件目は 409。
        let (status, value) = call(
            app.clone(),
            Method::POST,
            ADS,
            Some(&cookie),
            Some(create_body()),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        assert_eq!(
            value["error"],
            json!("このサーバーの申請はすでに審査中です。結果が出るまでお待ちください")
        );
        // 一覧: ギルドは can_create=false、申請が1件見える。
        let (status, value) = call(app.clone(), Method::GET, ADS, Some(&cookie), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["guilds"][0]["can_create"], json!(false));
        assert_eq!(value["guilds"][0]["member_count"], json!(123));
        assert_eq!(value["applications"].as_array().unwrap().len(), 1);
        // 本人が pending を編集できる。
        let (status, value) = call(
            app,
            Method::PATCH,
            &format!("{ADS}/{id}"),
            Some(&cookie),
            Some(json!({ "text": "編集後の紹介文", "url": "discord.gg/test-server" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["application"]["text"], json!("編集後の紹介文"));
    }

    #[tokio::test]
    async fn ads_validation_errors() {
        let (app, _state, cookie) = logged_in_app(None).await;
        // URL を含む紹介文は 400。
        let (status, value) = call(
            app.clone(),
            Method::POST,
            ADS,
            Some(&cookie),
            Some(json!({
                "guild_id": GUILD_ID,
                "text": "see https://example.com",
                "url": "discord.gg/test-server",
            })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            value["error"],
            json!("紹介文にURLは書けません（リンク先は招待リンクで指定してください）")
        );
        // 管理していないギルドは 403。
        let (status, value) = call(
            app,
            Method::POST,
            ADS,
            Some(&cookie),
            Some(json!({
                "guild_id": OTHER_GUILD_ID,
                "text": "紹介文",
                "url": "discord.gg/test-server",
            })),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(value["error"], json!("このサーバーの管理権限がありません"));
    }

    #[tokio::test]
    async fn admin_flow_and_owner_gate() {
        // オーナー未設定なら管理 API は 404 で存在を隠す。
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(app, Method::GET, ADMIN, Some(&cookie), None).await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(value["error"], json!("見つかりません"));

        // オーナー設定ありで申請→承認→停止まで。
        let (app, state, cookie) = logged_in_app(Some(OWNER_ID)).await;
        seed_session(&state, OWNER_SID, OWNER_ID);
        let owner_cookie = session_cookie(OWNER_ID, Some(OWNER_SID));
        let (status, value) = call(
            app.clone(),
            Method::POST,
            ADS,
            Some(&cookie),
            Some(create_body()),
        )
        .await;
        assert_eq!(status, StatusCode::CREATED);
        let id = value["application"]["id"].as_str().unwrap().to_string();
        // 一般ユーザーは管理 API を使えない。
        let (status, value) = call(app.clone(), Method::GET, ADMIN, Some(&cookie), None).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(value["error"], json!("権限がありません"));
        // オーナーの一覧に pending が出る。
        let (status, value) =
            call(app.clone(), Method::GET, ADMIN, Some(&owner_cookie), None).await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["pending"].as_array().unwrap().len(), 1);
        assert_eq!(value["pending"][0]["guild"]["installed"], json!(true));
        assert_eq!(value["approved_count"], json!(0));
        assert_eq!(value["approved_limit"], json!(20));
        // 承認。
        let (status, value) = call(
            app.clone(),
            Method::POST,
            &format!("{ADMIN}/{id}"),
            Some(&owner_cookie),
            Some(json!({ "action": "approve" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["application"]["status"], json!("approved"));
        assert_eq!(value["application"]["reviewed_by"], json!(OWNER_ID));
        // 二重承認は 409。
        let (status, _value) = call(
            app.clone(),
            Method::POST,
            &format!("{ADMIN}/{id}"),
            Some(&owner_cookie),
            Some(json!({ "action": "approve" })),
        )
        .await;
        assert_eq!(status, StatusCode::CONFLICT);
        // 停止。
        let (status, value) = call(
            app,
            Method::POST,
            &format!("{ADMIN}/{id}"),
            Some(&owner_cookie),
            Some(json!({ "action": "revoke" })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value["application"]["status"], json!("revoked"));
        assert_eq!(value["application"]["revoke_reason"], json!("manual"));
    }
}
