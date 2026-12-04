//! ダッシュボード API: ギルド設定の取得/保存。
//!
//! 原本: deshihito/BOT web/app/api/dashboard/guilds/[guildId]/route.ts。
//! 認可は毎回セッション→web_sessions→Discord ギルド再取得で再検証する
//! （getDashboardContext）。レスポンス形式・ステータスは原本どおり。

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::Json;
use serde_json::{json, Map, Value};

use crate::api::respond;
use crate::auth::session::{read_cookie, read_session_info, SessionInfo, SESSION_COOKIE};
use crate::auth::web_sessions::random_hex;
use crate::dashboard::{
    load_bump_rta_settings, load_guild_registry, load_guild_settings, save_bump_rta_settings,
    save_guild_settings_object, BumpRtaSettings, DashboardContext,
};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::dashboard_core::{
    apply_reaction_roles_coupling, apply_section_values, is_snowflake, reconcile_schedules,
    sanitize_section_input, section_spec, setting_sections, unwrap_id, validate_section_guards,
    SanitizeResult, ScheduleEntry,
};
use crate::AppState;

/// 原本 getRequestSession（Cookie の ago_session を検証する）。
pub(crate) fn request_session(state: &AppState, headers: &HeaderMap) -> Option<SessionInfo> {
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    read_session_info(
        read_cookie(cookie_header, SESSION_COOKIE).as_deref(),
        state.config.session_secret(),
        unix_ms_now(),
    )
}

/// `{ errors: [...] }` 形式の 400（guilds PUT の検証エラー用、原本どおり）。
pub(crate) fn errors_json(errors: Vec<String>) -> Response {
    let mut response = (StatusCode::BAD_REQUEST, Json(json!({ "errors": errors }))).into_response();
    response
        .headers_mut()
        .insert(axum::http::header::CACHE_CONTROL, respond::NO_STORE);
    response
}

/// 原本 authorize（guilds ルート）。成功時は (文脈, 対象ギルド)。
pub(crate) async fn authorize_guild(
    state: &AppState,
    headers: &HeaderMap,
    guild_id: &str,
) -> Result<(DashboardContext, crate::weblib::dashboard_core::OAuthGuild), Response> {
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
    if !is_snowflake(guild_id) {
        return Err(respond::error_json(
            StatusCode::BAD_REQUEST,
            "サーバーIDの形式が正しくありません",
        ));
    }
    let context = state
        .dashboard
        .get_dashboard_context(state.bot_api.as_ref(), &session, unix_ms_now())
        .await;
    let Some(context) = context else {
        return Err(respond::error_json(
            StatusCode::UNAUTHORIZED,
            "セッションを確認できませんでした。再ログインしてください",
        ));
    };
    let Some(guild) = context
        .guilds
        .iter()
        .find(|item| item.id == guild_id)
        .cloned()
    else {
        return Err(respond::error_json(
            StatusCode::FORBIDDEN,
            "このサーバーの管理権限がありません",
        ));
    };
    Ok((context, guild))
}

/// GET /api/dashboard/guilds/{guildId}
pub async fn get_guild_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(guild_id): Path<String>,
) -> Response {
    let (_context, guild) = match authorize_guild(&state, &headers, &guild_id).await {
        Ok(pair) => pair,
        Err(response) => return response,
    };
    let Some(client) = state.bot_api.as_ref() else {
        return respond::error_json(StatusCode::BAD_GATEWAY, "設定を取得できませんでした");
    };
    let registry = match load_guild_registry(client).await {
        Ok(registry) => registry,
        Err(_) => {
            return respond::error_json(StatusCode::BAD_GATEWAY, "設定を取得できませんでした")
        }
    };
    if !registry.contains_key(&guild_id) {
        return respond::error_json(
            StatusCode::NOT_FOUND,
            "このサーバーにはAGOBOTが導入されていません",
        );
    }
    let all = match load_guild_settings(client, &guild_id).await {
        Ok(all) => all,
        Err(_) => {
            return respond::error_json(StatusCode::BAD_GATEWAY, "設定を取得できませんでした")
        }
    };
    let mut settings = Map::new();
    for spec in setting_sections() {
        if spec.external.as_deref() == Some("bump_rta") {
            let bump = match load_bump_rta_settings(client, &guild_id).await {
                Ok(bump) => bump,
                Err(_) => {
                    return respond::error_json(
                        StatusCode::BAD_GATEWAY,
                        "設定を取得できませんでした",
                    )
                }
            };
            settings.insert(
                spec.section.clone(),
                json!({
                    "notifications_enabled": bump.notifications_enabled,
                    "role_id": bump.role_id,
                }),
            );
            continue;
        }
        let value = match all.get(&spec.section) {
            Some(v) if v.is_object() => v.clone(),
            _ => json!({}),
        };
        settings.insert(spec.section.clone(), value);
    }
    respond::ok_json(json!({
        "guild": { "id": guild_id, "name": guild.name },
        "settings": settings,
    }))
}

/// PUT /api/dashboard/guilds/{guildId}
pub async fn put_guild_settings(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(guild_id): Path<String>,
    body: axum::body::Bytes,
) -> Response {
    let (_context, _guild) = match authorize_guild(&state, &headers, &guild_id).await {
        Ok(pair) => pair,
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
    let Some(body_obj) = body_value.as_object() else {
        return respond::error_json(
            StatusCode::BAD_REQUEST,
            "リクエストの形式が正しくありません",
        );
    };
    let spec = body_obj
        .get("section")
        .and_then(|v| v.as_str())
        .and_then(section_spec);
    let Some(spec) = spec else {
        return respond::error_json(StatusCode::BAD_REQUEST, "扱えない設定です");
    };
    let sanitized =
        match sanitize_section_input(&spec, body_obj.get("values").unwrap_or(&Value::Null)) {
            SanitizeResult::Ok(values) => values,
            SanitizeResult::Err(errors) => return errors_json(errors),
        };

    let Some(client) = state.bot_api.as_ref() else {
        return respond::error_json(StatusCode::BAD_GATEWAY, "保存できませんでした");
    };
    let registry = match load_guild_registry(client).await {
        Ok(registry) => registry,
        Err(_) => return respond::error_json(StatusCode::BAD_GATEWAY, "保存できませんでした"),
    };
    if !registry.contains_key(&guild_id) {
        return respond::error_json(
            StatusCode::NOT_FOUND,
            "このサーバーにはAGOBOTが導入されていません",
        );
    }
    if spec.external.as_deref() == Some("bump_rta") {
        let settings = BumpRtaSettings {
            notifications_enabled: sanitized.get("notifications_enabled")
                != Some(&Value::Bool(false)),
            role_id: {
                let id = unwrap_id(sanitized.get("role_id").unwrap_or(&Value::Null));
                if id.is_empty() {
                    None
                } else {
                    Some(id)
                }
            },
        };
        return match save_bump_rta_settings(client, &guild_id, &settings).await {
            Ok(()) => respond::ok_json(json!({ "ok": true })),
            Err(_) => respond::error_json(StatusCode::BAD_GATEWAY, "保存できませんでした"),
        };
    }

    let current = match load_guild_settings(client, &guild_id).await {
        Ok(current) => current,
        Err(_) => return respond::error_json(StatusCode::BAD_GATEWAY, "保存できませんでした"),
    };
    let mut section_values = sanitized;
    if spec.section == "assist_reactionroles" {
        section_values = apply_reaction_roles_coupling(&section_values, current.get(&spec.section));
    }
    if spec.section == "assist_timed" {
        if let Some(schedules) = section_values
            .get("schedules")
            .and_then(|v| v.as_array())
            .cloned()
        {
            let entries: Vec<ScheduleEntry> = schedules
                .iter()
                .filter_map(|item| {
                    Some(ScheduleEntry {
                        time: item.get("time")?.as_str()?.to_string(),
                        message: item.get("message")?.as_str()?.to_string(),
                    })
                })
                .collect();
            let existing = current
                .get(&spec.section)
                .and_then(|v| v.as_object())
                .and_then(|o| o.get("schedules"));
            let reconciled =
                reconcile_schedules(&entries, existing, || random_hex(4).unwrap_or_default());
            section_values.insert("schedules".to_string(), Value::Array(reconciled));
        }
    }
    let current_value = Value::Object(current);
    let merged = apply_section_values(Some(&current_value), &spec, &section_values);
    let guard_errors =
        validate_section_guards(&spec, merged.as_ref().and_then(|v| v.get(&spec.section)));
    if !guard_errors.is_empty() {
        return errors_json(guard_errors);
    }
    match save_guild_settings_object(client, &guild_id, merged).await {
        Ok(()) => respond::ok_json(json!({ "ok": true })),
        Err(_) => respond::error_json(StatusCode::BAD_GATEWAY, "保存できませんでした"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::test_support::*;
    use axum::http::Method;

    fn guilds_path(guild_id: &str) -> String {
        format!("/api/dashboard/guilds/{guild_id}")
    }

    #[tokio::test]
    async fn get_requires_login_and_valid_session() {
        let (app, _state, cookie) = logged_in_app(None).await;
        // Cookie 無し → 401 ログインが必要です。
        let (status, value) =
            call(app.clone(), Method::GET, &guilds_path(GUILD_ID), None, None).await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(value["error"], json!("ログインが必要です"));
        // sid 無しセッション → 401 再ログインが必要です。
        let no_sid = session_cookie(USER_ID, None);
        let (status, value) = call(
            app.clone(),
            Method::GET,
            &guilds_path(GUILD_ID),
            Some(&no_sid),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::UNAUTHORIZED);
        assert_eq!(value["error"], json!("再ログインが必要です"));
        // 形式不正な ID → 400（セッション検証より先）。
        let (status, value) = call(
            app.clone(),
            Method::GET,
            "/api/dashboard/guilds/abc",
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("サーバーIDの形式が正しくありません"));
        // 管理していないギルド → 403。
        let (status, value) = call(
            app,
            Method::GET,
            &guilds_path(OTHER_GUILD_ID),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        assert_eq!(value["error"], json!("このサーバーの管理権限がありません"));
    }

    #[tokio::test]
    async fn get_returns_all_sections_with_defaults() {
        let (app, _state, cookie) = logged_in_app(None).await;
        let (status, value) = call(
            app,
            Method::GET,
            &guilds_path(GUILD_ID),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            value["guild"],
            json!({ "id": GUILD_ID, "name": "テスト鯖" })
        );
        let settings = value["settings"].as_object().unwrap();
        assert_eq!(settings.len(), 28);
        // bump_rta は外部保存の既定値（通知オン・ロールなし）。
        assert_eq!(
            settings["bump_rta"],
            json!({ "notifications_enabled": true, "role_id": null })
        );
        assert_eq!(settings["command_control"], json!({}));
    }

    #[tokio::test]
    async fn put_roundtrip_and_validation() {
        let (app, state, cookie) = logged_in_app(None).await;
        // 正常保存。
        let (status, value) = call(
            app.clone(),
            Method::PUT,
            &guilds_path(GUILD_ID),
            Some(&cookie),
            Some(json!({ "section": "assist_tempvoice", "values": { "user_limit": "10" } })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(value, json!({ "ok": true }));
        let stored = state.kv_get("guild_settings", GUILD_ID).unwrap();
        assert_eq!(stored["assist_tempvoice"]["user_limit"], json!(10));
        // 未知セクション → 400。
        let (status, value) = call(
            app.clone(),
            Method::PUT,
            &guilds_path(GUILD_ID),
            Some(&cookie),
            Some(json!({ "section": "nope", "values": {} })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(value["error"], json!("扱えない設定です"));
        // 検証エラー → 400 { errors }。
        let (status, value) = call(
            app.clone(),
            Method::PUT,
            &guilds_path(GUILD_ID),
            Some(&cookie),
            Some(json!({ "section": "assist_tempvoice", "values": { "user_limit": "abc" } })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(
            value["errors"],
            json!(["既定の人数上限（0で無制限）: 整数で入力してください"])
        );
        // bump_rta は外部テーブルへ保存される。
        let (status, _value) = call(
            app,
            Method::PUT,
            &guilds_path(GUILD_ID),
            Some(&cookie),
            Some(json!({
                "section": "bump_rta",
                "values": { "notifications_enabled": false, "role_id": "123456789012345678" }
            })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let rows = state.bump_rows.lock().unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0]["notifications_enabled"], json!(false));
        assert_eq!(rows[0]["role_id"], json!("123456789012345678"));
    }

    #[tokio::test]
    async fn get_404_when_not_installed() {
        let (base, state) = spawn_bot_api().await;
        seed_session(&state, SID, USER_ID);
        // registry は空（未導入）。
        let guilds_url = spawn_guilds(manageable_guilds_json()).await;
        let app = build_app(&base, &guilds_url, None);
        let cookie = session_cookie(USER_ID, Some(SID));
        let (status, value) = call(
            app,
            Method::GET,
            &guilds_path(GUILD_ID),
            Some(&cookie),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);
        assert_eq!(
            value["error"],
            json!("このサーバーにはAGOBOTが導入されていません")
        );
    }
}
