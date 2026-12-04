//! ルートテスト用のモック基盤（dashboard / ads テストで共用）。
//!
//! Bot API の /v1/query をメモリ上の KV＋bump_rta_settings テーブルで再現し、
//! Discord のギルド一覧エンドポイントも固定 JSON で返す。実接続はしない。

use std::collections::HashMap;
use std::sync::{Arc, Mutex as StdMutex};

use axum::body::Body;
use axum::http::{Method, Request, StatusCode};
use axum::Router;
use serde_json::{json, Value};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tower::ServiceExt;

use crate::auth::session::{create_session, AuthProvider, DiscordUser};
use crate::config::Config;
use crate::dashboard::DashboardService;
use crate::db::bot_api::BotApiClient;
use crate::AppState;

pub const SECRET: &str = "test-secret";
/// セッション ID は原本仕様で64桁 hex。
pub const SID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub const OWNER_SID: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";
pub const GUILD_ID: &str = "111111111111111111";
pub const OTHER_GUILD_ID: &str = "222222222222222222";
pub const USER_ID: &str = "424242424242424242";
pub const OWNER_ID: &str = "999999999999999999";

/// モック Bot API の保持状態。
#[derive(Default)]
pub struct MockState {
    pub kv: StdMutex<HashMap<(String, String), Value>>,
    pub bump_rows: StdMutex<Vec<Value>>,
}

impl MockState {
    pub fn kv_put(&self, namespace: &str, key: &str, value: Value) {
        self.kv
            .lock()
            .unwrap()
            .insert((namespace.to_string(), key.to_string()), value);
    }

    pub fn kv_get(&self, namespace: &str, key: &str) -> Option<Value> {
        self.kv
            .lock()
            .unwrap()
            .get(&(namespace.to_string(), key.to_string()))
            .cloned()
    }
}

/// HTTP リクエストを1件読み、ボディ文字列を返す。
async fn read_body(socket: &mut tokio::net::TcpStream) -> Option<String> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 16384];
    let header_end = loop {
        let n = socket.read(&mut chunk).await.ok()?;
        if n == 0 {
            return None;
        }
        buf.extend_from_slice(&chunk[..n]);
        if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            break pos + 4;
        }
    };
    let headers = String::from_utf8_lossy(&buf[..header_end]).to_lowercase();
    let content_length: usize = headers
        .lines()
        .find_map(|l| l.strip_prefix("content-length:"))
        .and_then(|v| v.trim().parse().ok())
        .unwrap_or(0);
    while buf.len() < header_end + content_length {
        let n = socket.read(&mut chunk).await.ok()?;
        if n == 0 {
            break;
        }
        buf.extend_from_slice(&chunk[..n]);
    }
    Some(
        String::from_utf8_lossy(
            &buf[header_end..header_end + content_length.min(buf.len() - header_end)],
        )
        .to_string(),
    )
}

async fn respond_json(socket: &mut tokio::net::TcpStream, body: &str) {
    let response = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{}",
        body.len(),
        body
    );
    socket.write_all(response.as_bytes()).await.ok();
}

fn filter_value<'a>(body: &'a Value, column: &str) -> Option<&'a Value> {
    body.get("filters")?
        .as_array()?
        .iter()
        .find(|f| f.get("column").and_then(|v| v.as_str()) == Some(column))
        .and_then(|f| f.get("value"))
}

/// /v1/query の1リクエストをモック状態で処理し、応答 JSON を返す。
fn handle_query(state: &MockState, body: &Value) -> Value {
    let table = body.get("table").and_then(|v| v.as_str()).unwrap_or("");
    let action = body.get("action").and_then(|v| v.as_str()).unwrap_or("");
    match (table, action) {
        ("bot_kv", "select") => {
            let namespace = filter_value(body, "namespace")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let key_filter = filter_value(body, "key").and_then(|v| v.as_str());
            let kv = state.kv.lock().unwrap();
            let mut rows: Vec<Value> = kv
                .iter()
                .filter(|((ns, key), _)| ns == &namespace && key_filter.is_none_or(|k| k == key))
                .map(|((_, key), value)| json!({ "key": key, "value": value }))
                .collect();
            rows.sort_by(|a, b| a["key"].as_str().cmp(&b["key"].as_str()));
            json!({ "data": rows })
        }
        ("bot_kv", "upsert") => {
            let values = body.get("values").cloned().unwrap_or(Value::Null);
            let namespace = values
                .get("namespace")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let key = values
                .get("key")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let value = values.get("value").cloned().unwrap_or(Value::Null);
            state.kv_put(&namespace, &key, value);
            json!({ "data": [] })
        }
        ("bot_kv", "delete") => {
            let namespace = filter_value(body, "namespace")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let key = filter_value(body, "key")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            state.kv.lock().unwrap().remove(&(namespace, key));
            json!({ "data": [] })
        }
        ("bump_rta_settings", "select") => {
            let guild_id = filter_value(body, "guild_id").cloned();
            let rows = state.bump_rows.lock().unwrap();
            let data: Vec<Value> = rows
                .iter()
                .filter(|row| guild_id.as_ref() == row.get("guild_id"))
                .cloned()
                .collect();
            json!({ "data": data })
        }
        ("bump_rta_settings", "upsert") => {
            let values = body.get("values").cloned().unwrap_or(Value::Null);
            let guild_id = values.get("guild_id").cloned();
            let mut rows = state.bump_rows.lock().unwrap();
            rows.retain(|row| row.get("guild_id") != guild_id.as_ref());
            rows.push(values);
            json!({ "data": [] })
        }
        _ => json!({ "data": [] }),
    }
}

/// モック Bot API サーバーを起動し、ベース URL と状態を返す。
pub async fn spawn_bot_api() -> (String, Arc<MockState>) {
    let state = Arc::new(MockState::default());
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let server_state = state.clone();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let state = server_state.clone();
            tokio::spawn(async move {
                let Some(body) = read_body(&mut socket).await else {
                    return;
                };
                let parsed: Value = serde_json::from_str(&body).unwrap_or(Value::Null);
                let response = handle_query(&state, &parsed);
                respond_json(&mut socket, &response.to_string()).await;
            });
        }
    });
    (format!("http://{addr}"), state)
}

/// Discord のギルド一覧モック（固定 JSON を返す）。
pub async fn spawn_guilds(guilds: Value) -> String {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let payload = guilds.to_string();
    tokio::spawn(async move {
        loop {
            let Ok((mut socket, _)) = listener.accept().await else {
                break;
            };
            let payload = payload.clone();
            tokio::spawn(async move {
                let _ = read_body(&mut socket).await;
                respond_json(&mut socket, &payload).await;
            });
        }
    });
    format!("http://{addr}/users/@me/guilds")
}

/// テスト用アプリ（AppState を直接組む）。
pub fn build_app(bot_base: &str, guilds_url: &str, owner_id: Option<&str>) -> Router {
    let mut pairs: Vec<(&str, &str)> = vec![
        ("BOT_API_BASE_URL", bot_base),
        ("BOT_API_KEY", "test-key"),
        ("DISCORD_SESSION_SECRET", SECRET),
        ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
    ];
    if let Some(owner) = owner_id {
        pairs.push(("OWNER_DISCORD_ID", owner));
    }
    let config = Config::from_pairs(pairs);
    let bot_api = BotApiClient::from_config(&config);
    let rooms = Arc::new(crate::rooms::RoomStores::new(bot_api.clone()));
    let state = Arc::new(AppState {
        config,
        bot_api,
        dashboard: DashboardService::new(guilds_url),
        rooms,
    });
    Router::new()
        .nest("/api", crate::api::api_router())
        .with_state(state)
}

/// セッション Cookie ヘッダ値（ago_session=...）。
pub fn session_cookie(user_id: &str, sid: Option<&str>) -> String {
    let user = DiscordUser {
        id: user_id.to_string(),
        username: "tester".to_string(),
        avatar: Some(None),
        provider: Some(AuthProvider::Discord),
    };
    let now = crate::db::bot_api::unix_ms_now();
    let token = create_session(&user, sid, SECRET, now).unwrap();
    format!("ago_session={token}")
}

/// web_sessions レコードをモック KV へ直接入れる。
pub fn seed_session(state: &MockState, sid: &str, user_id: &str) {
    let now = crate::db::bot_api::unix_ms_now();
    state.kv_put(
        "web_sessions",
        sid,
        json!({
            "user_id": user_id,
            "username": "tester",
            "access_token": "mock-token",
            "expires_at": now + 3_600_000_i64,
            "avatar": null,
        }),
    );
}

/// レジストリへ対象ギルドを入れる。
pub fn seed_registry(state: &MockState) {
    state.kv_put(
        "guild_registry",
        GUILD_ID,
        json!({ "name": "テスト鯖", "member_count": 123, "icon": null }),
    );
}

/// 管理可能ギルド1件の Discord 応答。
pub fn manageable_guilds_json() -> Value {
    json!([{
        "id": GUILD_ID,
        "name": "テスト鯖",
        "icon": null,
        "owner": false,
        "permissions": "32",
    }])
}

/// リクエストを投げて (ステータス, JSON) を返す。
pub async fn call(
    app: Router,
    method: Method,
    path: &str,
    cookie: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(path);
    if let Some(cookie) = cookie {
        builder = builder.header("cookie", cookie);
    }
    let request = match body {
        Some(value) => builder
            .header("content-type", "application/json")
            .body(Body::from(value.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let response = app.oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .unwrap();
    let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
    (status, value)
}

/// ログイン済み（sid 付き）アプリ一式を準備する。
pub async fn logged_in_app(owner_id: Option<&str>) -> (Router, Arc<MockState>, String) {
    let (base, state) = spawn_bot_api().await;
    seed_session(&state, SID, USER_ID);
    seed_registry(&state);
    let guilds_url = spawn_guilds(manageable_guilds_json()).await;
    let app = build_app(&base, &guilds_url, owner_id);
    let cookie = session_cookie(USER_ID, Some(SID));
    (app, state, cookie)
}

#[tokio::test]
async fn context_resolution_with_mocks() {
    let (base, state) = spawn_bot_api().await;
    seed_session(&state, SID, USER_ID);
    let guilds_url = spawn_guilds(manageable_guilds_json()).await;
    let config = Config::from_pairs([
        ("BOT_API_BASE_URL", base.as_str()),
        ("BOT_API_KEY", "test-key"),
        ("DISCORD_SESSION_SECRET", SECRET),
    ]);
    let client = BotApiClient::from_config(&config).unwrap();
    let now = crate::db::bot_api::unix_ms_now();
    let record = crate::auth::web_sessions::load_web_session(&client, SID, now).await;
    assert!(record.is_some(), "web session record not loaded");
    let cookie = session_cookie(USER_ID, Some(SID));
    let token = cookie.strip_prefix("ago_session=").unwrap();
    let session = crate::auth::session::read_session_info(Some(token), SECRET, now);
    assert!(session.is_some(), "session cookie not readable");
    let session = session.unwrap();
    assert_eq!(session.sid.as_deref(), Some(SID));
    let service = DashboardService::new(&guilds_url);
    let context = service
        .get_dashboard_context(Some(&client), &session, now)
        .await;
    assert!(context.is_some(), "dashboard context is None");
    assert_eq!(context.unwrap().guilds.len(), 1);
}
