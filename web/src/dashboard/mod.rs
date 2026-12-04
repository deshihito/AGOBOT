//! ダッシュボードのサーバー側処理。
//!
//! 原本: deshihito/BOT web/lib/dashboard.ts（セッションレコード、ギルド権限の
//! 再検証、設定の読み書き）。アクセストークンは bot_kv の web_sessions
//! 名前空間だけに置き、クライアントへ出さない。
//! セッションレコードの読み書き自体は auth::web_sessions にある。

use std::collections::{BTreeMap, HashMap};
use std::sync::Mutex;
use std::time::Duration;

use serde_json::{json, Map, Value};

use crate::auth::session::SessionInfo;
use crate::auth::web_sessions::load_web_session;
use crate::db::bot_api::{BotApiClient, BotApiError, BotApiFilter};
use crate::weblib::dashboard_core::{
    manageable_guilds, merge_guild_settings, normalize_oauth_guild, OAuthGuild,
};

pub use crate::auth::web_sessions::{
    GUILD_REGISTRY_NAMESPACE, GUILD_SETTINGS_NAMESPACE, WEB_SESSIONS_NAMESPACE,
};

const GUILD_CACHE_MS: i64 = 30 * 1000;
const DISCORD_GUILDS_URL: &str = "https://discord.com/api/v10/users/@me/guilds";
const BUMP_RTA_TABLE: &str = "bump_rta_settings";

/// 原本: DashboardContext の user。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DashboardUser {
    pub id: String,
    pub username: String,
    pub avatar: Option<String>,
}

/// 原本: DashboardContext。
#[derive(Debug, Clone, PartialEq)]
pub struct DashboardContext {
    pub user: DashboardUser,
    /// ログイン中ユーザーが管理できるギルド（Discordから再取得した最新状態）。
    pub guilds: Vec<OAuthGuild>,
    /// 権限で絞り込む前の参加ギルド総数（空表示の切り分け用）。
    pub total_guilds: usize,
}

struct CachedGuilds {
    at_ms: i64,
    guilds: Vec<OAuthGuild>,
    total_guilds: usize,
}

/// ダッシュボード文脈の生成サービス（ギルド一覧の30秒キャッシュを持つ）。
/// テストでは Discord のギルド一覧 URL をモックへ向けられる。
pub struct DashboardService {
    cache: Mutex<HashMap<String, CachedGuilds>>,
    guilds_url: String,
    http: reqwest::Client,
}

impl Default for DashboardService {
    fn default() -> Self {
        Self::new(DISCORD_GUILDS_URL)
    }
}

impl DashboardService {
    pub fn new(guilds_url: &str) -> Self {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_default();
        Self {
            cache: Mutex::new(HashMap::new()),
            guilds_url: guilds_url.to_string(),
            http,
        }
    }

    /// 原本: fetchDiscordGuilds。失敗したら None。
    async fn fetch_discord_guilds(&self, access_token: &str) -> Option<Vec<OAuthGuild>> {
        let response = match self
            .http
            .get(&self.guilds_url)
            .header(
                reqwest::header::AUTHORIZATION,
                format!("Bearer {access_token}"),
            )
            .send()
            .await
        {
            Ok(response) => response,
            Err(error) => {
                tracing::error!("[Dashboard] Discord ギルド一覧の取得に失敗しました: {error}");
                return None;
            }
        };
        if !response.status().is_success() {
            tracing::error!(
                "[Dashboard] Discord ギルド一覧がエラー応答でした status={}",
                response.status()
            );
            return None;
        }
        let data: Value = match response.json().await {
            Ok(data) => data,
            Err(error) => {
                tracing::error!(
                    "[Dashboard] Discord ギルド一覧の応答を解釈できませんでした: {error}"
                );
                return None;
            }
        };
        let Some(items) = data.as_array() else {
            tracing::error!("[Dashboard] Discord ギルド一覧の応答が配列ではありませんでした");
            return None;
        };
        let mut guilds = Vec::new();
        let mut dropped = 0usize;
        for item in items {
            match normalize_oauth_guild(item) {
                Some(guild) => guilds.push(guild),
                None => dropped += 1,
            }
        }
        if dropped > 0 {
            tracing::error!(
                "[Dashboard] Discord ギルド一覧の {} 件中 {dropped} 件を形式不一致で除外しました",
                items.len()
            );
        }
        Some(guilds)
    }

    /// Cookieのセッションから、権限再検証済みのダッシュボード文脈を作る。
    /// 失敗したら None。原本: getDashboardContext。
    pub async fn get_dashboard_context(
        &self,
        bot_api: Option<&BotApiClient>,
        session: &SessionInfo,
        now_ms: i64,
    ) -> Option<DashboardContext> {
        let sid = session.sid.as_deref()?;
        // Bot API 未設定なら原本は kvGet が投げて loadWebSession が null を返す。
        let client = bot_api?;
        let record = load_web_session(client, sid, now_ms).await?;
        if record.user_id != session.id {
            tracing::error!(
                "[Dashboard] セッションレコードのユーザーと Cookie のユーザーが一致しません"
            );
            return None;
        }
        let user = DashboardUser {
            id: session.id.clone(),
            username: session.username.clone(),
            avatar: session.avatar.clone().or(record.avatar.clone()),
        };
        if let Ok(cache) = self.cache.lock() {
            if let Some(cached) = cache.get(sid) {
                if now_ms - cached.at_ms < GUILD_CACHE_MS {
                    return Some(DashboardContext {
                        user,
                        guilds: cached.guilds.clone(),
                        total_guilds: cached.total_guilds,
                    });
                }
            }
        }
        let all = self.fetch_discord_guilds(&record.access_token).await?;
        let total_guilds = all.len();
        let guilds = manageable_guilds(all);
        if guilds.is_empty() {
            tracing::error!(
                "[Dashboard] 管理できるギルドが0件でした（参加ギルド {total_guilds} 件）"
            );
        }
        if let Ok(mut cache) = self.cache.lock() {
            cache.insert(
                sid.to_string(),
                CachedGuilds {
                    at_ms: now_ms,
                    guilds: guilds.clone(),
                    total_guilds,
                },
            );
        }
        Some(DashboardContext {
            user,
            guilds,
            total_guilds,
        })
    }
}

// ---------------------------------------------------------------- レジストリ

/// 原本: GuildRegistryEntry。
#[derive(Debug, Clone, PartialEq)]
pub struct GuildRegistryEntry {
    pub name: String,
    pub member_count: f64,
    pub icon: Option<String>,
    pub updated_at: Option<String>,
}

/// 原本: loadGuildRegistry。
pub async fn load_guild_registry(
    client: &BotApiClient,
) -> Result<BTreeMap<String, GuildRegistryEntry>, BotApiError> {
    let raw = client.kv_list(GUILD_REGISTRY_NAMESPACE).await?;
    let mut registry = BTreeMap::new();
    for (guild_id, value) in raw {
        let Some(entry) = value.as_object() else {
            continue;
        };
        registry.insert(
            guild_id,
            GuildRegistryEntry {
                name: entry
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string(),
                member_count: entry
                    .get("member_count")
                    .and_then(|v| v.as_f64())
                    .unwrap_or(0.0),
                icon: entry
                    .get("icon")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
                updated_at: entry
                    .get("updated_at")
                    .and_then(|v| v.as_str())
                    .map(str::to_string),
            },
        );
    }
    Ok(registry)
}

/// 原本: GuildStructure（セレクタ用のサーバー構造スナップショット）。
#[derive(Debug, Clone, PartialEq)]
pub struct GuildStructure {
    pub channels: Vec<(String, String, f64)>,
    pub roles: Vec<(String, String)>,
    pub bots: Vec<(String, String)>,
    pub updated_at: Option<String>,
}

fn string_list(value: Option<&Value>) -> Vec<&Map<String, Value>> {
    match value.and_then(|v| v.as_array()) {
        Some(arr) => arr.iter().filter_map(|item| item.as_object()).collect(),
        None => Vec::new(),
    }
}

/// 原本: loadGuildStructure。
pub async fn load_guild_structure(
    client: &BotApiClient,
    guild_id: &str,
) -> Result<Option<GuildStructure>, BotApiError> {
    let raw = client.kv_get(GUILD_REGISTRY_NAMESPACE, guild_id).await?;
    let Some(entry) = raw.as_ref().and_then(|v| v.as_object()) else {
        return Ok(None);
    };
    let channels: Vec<(String, String, f64)> = string_list(entry.get("channels"))
        .into_iter()
        .filter_map(|c| {
            let id = c.get("id")?.as_str()?;
            let name = c.get("name")?.as_str()?;
            let ty = c.get("type").and_then(|v| v.as_f64()).unwrap_or(0.0);
            Some((id.to_string(), name.to_string(), ty))
        })
        .collect();
    let roles: Vec<(String, String)> = string_list(entry.get("roles"))
        .into_iter()
        .filter_map(|r| {
            Some((
                r.get("id")?.as_str()?.to_string(),
                r.get("name")?.as_str()?.to_string(),
            ))
        })
        .collect();
    let bots: Vec<(String, String)> = string_list(entry.get("bots"))
        .into_iter()
        .filter_map(|b| {
            Some((
                b.get("id")?.as_str()?.to_string(),
                b.get("name")?.as_str()?.to_string(),
            ))
        })
        .collect();
    if channels.is_empty() && roles.is_empty() {
        return Ok(None);
    }
    Ok(Some(GuildStructure {
        channels,
        roles,
        bots,
        updated_at: entry
            .get("updated_at")
            .and_then(|v| v.as_str())
            .map(str::to_string),
    }))
}

// ---------------------------------------------------------------- ギルド設定

/// 原本: loadGuildSettings（オブジェクトでなければ空）。
pub async fn load_guild_settings(
    client: &BotApiClient,
    guild_id: &str,
) -> Result<Map<String, Value>, BotApiError> {
    let raw = client.kv_get(GUILD_SETTINGS_NAMESPACE, guild_id).await?;
    match raw {
        Some(Value::Object(map)) => Ok(map),
        _ => Ok(Map::new()),
    }
}

/// マージ済みのギルド設定全体を保存する（None なら行を消す）。
/// 原本: saveGuildSettingsObject。
pub async fn save_guild_settings_object(
    client: &BotApiClient,
    guild_id: &str,
    merged: Option<Value>,
) -> Result<(), BotApiError> {
    match merged {
        None => client.kv_delete(GUILD_SETTINGS_NAMESPACE, guild_id).await,
        Some(value) => {
            client
                .kv_set(GUILD_SETTINGS_NAMESPACE, guild_id, value)
                .await
        }
    }
}

/// Bot の GuildSettings.update と同じ意味で1セクションを保存する。
/// 原本: saveGuildSection。
pub async fn save_guild_section(
    client: &BotApiClient,
    guild_id: &str,
    section: &str,
    values: &Map<String, Value>,
) -> Result<(), BotApiError> {
    let current = load_guild_settings(client, guild_id).await?;
    let merged = merge_guild_settings(Some(&Value::Object(current)), section, values);
    save_guild_settings_object(client, guild_id, merged).await
}

// ---------------------------------------------------------------- bump RTA

/// 原本: BumpRtaSettings。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BumpRtaSettings {
    pub notifications_enabled: bool,
    pub role_id: Option<String>,
}

/// 原本: loadBumpRtaSettings。
pub async fn load_bump_rta_settings(
    client: &BotApiClient,
    guild_id: &str,
) -> Result<BumpRtaSettings, BotApiError> {
    let rows = client
        .table_select(
            BUMP_RTA_TABLE,
            "notifications_enabled,role_id",
            vec![BotApiFilter::eq("guild_id", json!(guild_id))],
            1,
        )
        .await?;
    let Some(row) = rows.first() else {
        return Ok(BumpRtaSettings {
            notifications_enabled: true,
            role_id: None,
        });
    };
    let role_id = match row.get("role_id") {
        Some(Value::String(s)) if !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit()) => {
            Some(s.clone())
        }
        _ => None,
    };
    Ok(BumpRtaSettings {
        notifications_enabled: row.get("notifications_enabled") != Some(&Value::Bool(false)),
        role_id,
    })
}

/// 原本: saveBumpRtaSettings。
pub async fn save_bump_rta_settings(
    client: &BotApiClient,
    guild_id: &str,
    settings: &BumpRtaSettings,
) -> Result<(), BotApiError> {
    client
        .table_upsert(
            BUMP_RTA_TABLE,
            json!({
                "guild_id": guild_id,
                "notifications_enabled": settings.notifications_enabled,
                "role_id": settings.role_id,
            }),
            "guild_id",
        )
        .await
}
