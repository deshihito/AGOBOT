//! WORLD BOX API（原本 web/app/api/worldbox/ 配下の route.ts 41本）の共通基盤。
//!
//! 原本の各ルートは Next.js の route.ts で、認証は lib/auth の
//! getRequestSession、保存は lib/worldbox/*-online.ts（bot_kv 経由）、
//! 直列化は lib/worldbox/user-lock.ts の withUserLock を使う。
//! ここではその共通部を Rust 側で1か所に寄せる:
//! - セッション取得（dashboard_routes::request_session を再利用）
//! - 所有者キー（auth::session::session_owner_key）
//! - bot_kv の文字列/JSON 出し入れ（原本 *-online.ts の try/catch→null/false
//!   の流儀に合わせ、失敗は None/false に倒す）
//! - キー単位の直列化ロック（user-lock.ts 相当。プロセス内グローバル）
//! - レスポンス（worldbox ルートの NO_STORE は "no-store, max-age=0"）
//!
//! ルート本体は担当グループごとに g1〜g4 へ分けてある:
//! - g1: gate / save / presence / events / metrics / realtime-token / chat / ops
//! - g2: tiles / objects / containers / ground-items / machines / rails /
//!   warp / plaza / instances
//! - g3: economy / exchange / trade / stalls / guild-shop / profile /
//!   fishing / board / requests
//! - g4: nations / nation-settings / union-settings / union-goals / roles /
//!   party / war / pvp / arena / tournament / casino / casino-tournament /
//!   racing / mobs / vitals

pub mod g1;
pub mod g2;
pub mod g3;
pub mod g4;

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex, OnceLock};

use axum::http::{header, HeaderMap, HeaderValue, StatusCode, Uri};
use axum::response::{IntoResponse, Response};
use axum::Router;
use serde_json::{json, Value};

use crate::api::dashboard_routes::request_session;
use crate::api::request::request_url;
use crate::auth::session::{public_origin, session_owner_key, SessionInfo};
use crate::db::bot_api::BotApiClient;
use crate::AppState;

/// worldbox ルートの NO_STORE（原本 route.ts 群の `"no-store, max-age=0"`）。
pub const WB_NO_STORE: HeaderValue = HeaderValue::from_static("no-store, max-age=0");

/// 成功レスポンス（JSON ＋ worldbox の NO_STORE）。
pub fn wb_ok(value: Value) -> Response {
    let mut response = axum::Json(value).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, WB_NO_STORE);
    response
}

/// ステータス指定の成功レスポンス。
pub fn wb_json(status: StatusCode, value: Value) -> Response {
    let mut response = (status, axum::Json(value)).into_response();
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, WB_NO_STORE);
    response
}

/// エラーレスポンス。原本の `{ error: message }` 形式。
pub fn wb_error(status: StatusCode, message: &str) -> Response {
    wb_json(status, json!({ "error": message }))
}

/// 原本 getRequestSession。Cookie の ago_session を検証して返す。
pub fn wb_session(state: &AppState, headers: &HeaderMap) -> Option<SessionInfo> {
    request_session(state, headers)
}

/// 原本 sessionOwnerKey（"discord:<id>" 等）。
pub fn wb_owner_key(session: &SessionInfo) -> String {
    session_owner_key(session.provider, &session.id)
}

/// Bot API クライアント（未設定なら None＝原本 isBotApiConfigured() false）。
pub fn wb_bot_api(state: &AppState) -> Option<&BotApiClient> {
    state.bot_api.as_ref()
}

/// kvGet の文字列版（原本 *-online.ts の流儀: 失敗・未設定は None）。
/// bot_kv の値は JSON 文字列として保存されているものと、値そのものが
/// 文字列でないものが混在するため、文字列でなければ JSON 表現を返す。
pub async fn wb_kv_get_string(state: &AppState, namespace: &str, key: &str) -> Option<String> {
    let client = wb_bot_api(state)?;
    match client.kv_get(namespace, key).await {
        Ok(Some(Value::String(s))) => Some(s),
        Ok(Some(other)) => Some(other.to_string()),
        _ => None,
    }
}

/// kvGet の JSON 版（文字列値は JSON として解釈を試みる）。
pub async fn wb_kv_get_json(state: &AppState, namespace: &str, key: &str) -> Option<Value> {
    let client = wb_bot_api(state)?;
    match client.kv_get(namespace, key).await {
        Ok(Some(Value::String(s))) => Some(serde_json::from_str(&s).unwrap_or(Value::String(s))),
        Ok(Some(other)) => Some(other),
        _ => None,
    }
}

/// kvSet の文字列版（成功で true）。
pub async fn wb_kv_set_string(state: &AppState, namespace: &str, key: &str, value: &str) -> bool {
    let Some(client) = wb_bot_api(state) else {
        return false;
    };
    client
        .kv_set(namespace, key, Value::String(value.to_string()))
        .await
        .is_ok()
}

/// kvSet の JSON 版（値は JSON 文字列化して保存する。原本 *-online.ts の
/// `JSON.stringify(...)` を kvSet する流儀に合わせる）。
pub async fn wb_kv_set_json(state: &AppState, namespace: &str, key: &str, value: &Value) -> bool {
    wb_kv_set_string(state, namespace, key, &value.to_string()).await
}

/// kvDelete（成功で true）。
pub async fn wb_kv_delete(state: &AppState, namespace: &str, key: &str) -> bool {
    let Some(client) = wb_bot_api(state) else {
        return false;
    };
    client.kv_delete(namespace, key).await.is_ok()
}

/// kvList（失敗・未設定は空）。
pub async fn wb_kv_list(state: &AppState, namespace: &str) -> Vec<(String, Value)> {
    let Some(client) = wb_bot_api(state) else {
        return Vec::new();
    };
    client.kv_list(namespace).await.unwrap_or_default()
}

// ------------------------------------------------------------ user-lock

static WB_LOCKS: OnceLock<StdMutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>> = OnceLock::new();

/// 原本 lib/worldbox/user-lock.ts の withUserLock 相当のガード取得。
/// 同じ key のガードは直列化される。使い終わったら drop する。
pub async fn wb_user_lock(key: &str) -> tokio::sync::OwnedMutexGuard<()> {
    let mutex = {
        let map = WB_LOCKS.get_or_init(|| StdMutex::new(HashMap::new()));
        let mut guard = map.lock().unwrap();
        guard
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    };
    mutex.lock_owned().await
}

// ------------------------------------------------------------ request 補助

/// 原本 save ルート等の sameOrigin（Origin が無いか publicOrigin と一致）。
pub fn wb_same_origin(state: &AppState, headers: &HeaderMap, uri: &Uri) -> bool {
    let Some(origin) = headers.get("origin").and_then(|v| v.to_str().ok()) else {
        return true;
    };
    let url = request_url(headers, uri);
    origin == public_origin(state.config.discord_redirect_uri.as_deref(), &url)
}

/// JSON ボディの解釈（失敗は None＝原本 request.json() の throw 相当）。
pub fn wb_parse_body(bytes: &[u8]) -> Option<Value> {
    serde_json::from_slice(bytes).ok()
}

/// worldbox 全ルートをまとめた Router（api/mod.rs から nest される）。
pub fn worldbox_router() -> Router<Arc<AppState>> {
    Router::new()
        .merge(g1::routes())
        .merge(g2::routes())
        .merge(g3::routes())
        .merge(g4::routes())
        .fallback(|| async { crate::api::respond::api_not_found() })
}
