//! support カテゴリの Discord 配線。
//! 元: core/support/ 配下の各 Cog。本バッチでは server_assist の
//! polls / starboard / suggestions / welcome を配線する。
//!
//! Python 版との対応:
//! - 永続 View（discord.py の bot.add_view で custom_id 固定で登録）は、
//!   poise/serenity には無いため、main.rs の event_handler から
//!   InteractionCreate を custom_id で振り分ける（`handle_component` /
//!   `handle_modal`）。custom_id は Python 版と同一。
//! - 設定は guild_settings ストア（shared の KV）に接続する
//!   （`GuildSettingsStore`）。セクション名は `assist_<key>`。
//! - 各機能のエントリ保存は KVStore の namespace
//!   （server_assist_polls 等）＋メモリキャッシュ（`EntryStore`）。
//!
//! TODO(未配線):
//! - 各機能の設定画面（AssistFeatureView 相当: チャンネル選択・
//!   トグル・パネル送信ボタン）は /support パネル側の配線待ち。
//!   パネル本体（Embed＋作成ボタン）は各機能モジュールの
//!   `panel_embed` / `panel_components` として用意してあるので、
//!   設定画面側からそのまま投稿できる。
//! - guild_settings の遠隔バックエンド（自前API）は shared KV の
//!   KvBackend 実装待ち。現在はローカルファイル（bot_kv.json）で
//!   Python 版と同じ形式・意味論で読み書きする。

pub mod polls;
pub mod starboard;
pub mod suggestions;
pub mod welcome;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use poise::serenity_prelude as serenity;
use serenity::{ComponentInteraction, ModalInteraction};

use crate::features::{Data, Error};
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::guild_settings::{
    apply_update, GuildSettingsState, UpdateEffect, NAMESPACE as GUILD_SETTINGS_NAMESPACE,
};
use crate::logic::support::server_assist::{section, CooldownMap, Json as AssistJson};
use crate::shared::kv::KvStore;

// ---------------------------------------------------------------------
// Json 型の変換（support::common::Json ⇔ server_assist::Json）
// ---------------------------------------------------------------------

/// 保存層・guild_settings ロジックの Json を server_assist ロジックの
/// Json へ変換する（形は同一なので再帰的に写すだけ）。
pub fn to_assist(value: &CommonJson) -> AssistJson {
    match value {
        CommonJson::Null => AssistJson::Null,
        CommonJson::Bool(b) => AssistJson::Bool(*b),
        CommonJson::Int(n) => AssistJson::Int(*n),
        CommonJson::Num(n) => AssistJson::Num(*n),
        CommonJson::Str(s) => AssistJson::Str(s.clone()),
        CommonJson::Arr(items) => AssistJson::Arr(items.iter().map(to_assist).collect()),
        CommonJson::Obj(pairs) => AssistJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), to_assist(v)))
                .collect(),
        ),
    }
}

/// `to_assist` の逆変換。
pub fn from_assist(value: &AssistJson) -> CommonJson {
    match value {
        AssistJson::Null => CommonJson::Null,
        AssistJson::Bool(b) => CommonJson::Bool(*b),
        AssistJson::Int(n) => CommonJson::Int(*n),
        AssistJson::Num(n) => CommonJson::Num(*n),
        AssistJson::Str(s) => CommonJson::Str(s.clone()),
        AssistJson::Arr(items) => CommonJson::Arr(items.iter().map(from_assist).collect()),
        AssistJson::Obj(pairs) => CommonJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), from_assist(v)))
                .collect(),
        ),
    }
}

/// Obj のキーを差し替える（無ければ末尾に追加）。Python の dict 代入相当。
pub fn set_field(value: &mut AssistJson, key: &str, new_value: AssistJson) {
    if let AssistJson::Obj(pairs) = value {
        if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == key) {
            slot.1 = new_value;
        } else {
            pairs.push((key.to_string(), new_value));
        }
    }
}

// ---------------------------------------------------------------------
// guild_settings ストア（Python 版 GuildSettings の配線）
// ---------------------------------------------------------------------

struct GuildSettingsInner {
    kv: KvStore,
    state: GuildSettingsState,
}

/// guild_settings の保存層。Python 版 `GuildSettings` と同じ意味論:
/// - `get_section` はメモリ上の写しから返す（`ensure_loaded` で鮮度管理）。
/// - `update_section` は保存先の最新を読み直してから変更だけを重ねる
///   （ロジック側 `apply_update`）。
///
/// Rust の shared KV は同期実装のため Mutex で包む。
pub struct GuildSettingsStore {
    inner: Mutex<GuildSettingsInner>,
}

impl Default for GuildSettingsStore {
    fn default() -> Self {
        Self::new()
    }
}

impl GuildSettingsStore {
    pub fn new() -> Self {
        Self::with_kv(KvStore::new(GUILD_SETTINGS_NAMESPACE))
    }

    pub fn with_kv(kv: KvStore) -> Self {
        let local = kv.load_local();
        let state = GuildSettingsState::new(&CommonJson::Obj(local.into_iter().collect()));
        GuildSettingsStore {
            inner: Mutex::new(GuildSettingsInner { kv, state }),
        }
    }

    /// 鮮度が切れていれば保存先から読み直す（Python 版 ensure_loaded）。
    /// 失敗しても手元の控えで続ける。
    pub fn ensure_loaded(&self, now: f64) {
        let mut inner = self.inner.lock().unwrap();
        if inner.state.is_fresh(now) {
            return;
        }
        match inner.kv.load_all() {
            Ok(map) => {
                let value = CommonJson::Obj(map.into_iter().collect());
                inner.state.note_loaded(Some(&value), now);
            }
            Err(error) => {
                tracing::warn!(
                    "サーバー設定を読み直せませんでした（ローカルの控えで続けます）: {error}"
                );
                inner.state.note_loaded(None, now);
            }
        }
    }

    /// セクション名をそのまま使う設定取得（general 側のセクション用。
    /// Python 版 guild_settings ストアの get(guild_id, section) 相当で、
    /// levelup_notify のように assist_ 接頭辞を持たないセクションを読む）。
    pub fn get_raw_section(&self, guild_id: i64, section_name: &str) -> CommonJson {
        let inner = self.inner.lock().unwrap();
        inner.state.get(guild_id, section_name)
    }

    /// 機能キー（polls 等）の設定セクションを server_assist 用 Json で返す。
    pub fn get_section(&self, guild_id: i64, key: &str) -> AssistJson {
        let inner = self.inner.lock().unwrap();
        to_assist(&inner.state.get(guild_id, &section(key)))
    }

    /// 機能キーの設定セクションへ変更を重ねて保存する。
    /// values の None は項目の削除（Python 版 update の None 渡し）。
    /// 戻り値は保存後のセクション（server_assist 用 Json）。
    pub fn update_section(
        &self,
        guild_id: i64,
        key: &str,
        values: &[(String, Option<CommonJson>)],
        now: f64,
    ) -> AssistJson {
        self.ensure_loaded(now);
        let mut inner = self.inner.lock().unwrap();
        let guild_key = guild_id.to_string();
        // 保存先の最新を読み直す。読めなければ手元の写しで続ける
        // （Python 版 _read_latest）。
        let latest = match inner.kv.load_one(&guild_key) {
            Ok(Some(value @ CommonJson::Obj(_))) => value,
            Ok(_) => CommonJson::Obj(Vec::new()),
            Err(_) => inner
                .state
                .data
                .get(&guild_key)
                .cloned()
                .unwrap_or(CommonJson::Obj(Vec::new())),
        };
        let (effect, section_json) = apply_update(&latest, &section(key), values);
        match &effect {
            UpdateEffect::SetGuild(guild) => {
                set_common_field(&mut inner.state.data, &guild_key, guild.clone());
            }
            UpdateEffect::DeleteGuild => {
                if let CommonJson::Obj(pairs) = &mut inner.state.data {
                    pairs.retain(|(k, _)| k != &guild_key);
                }
            }
        }
        let result = match effect {
            UpdateEffect::SetGuild(guild) => inner.kv.set(&guild_key, guild),
            UpdateEffect::DeleteGuild => inner.kv.delete(&guild_key),
        };
        if let Err(error) = result {
            tracing::error!("サーバー設定を保存できませんでした: {error}");
        }
        to_assist(&section_json)
    }
}

fn set_common_field(value: &mut CommonJson, key: &str, new_value: CommonJson) {
    if let CommonJson::Obj(pairs) = value {
        if let Some(slot) = pairs.iter_mut().find(|(k, _)| k == key) {
            slot.1 = new_value;
        } else {
            pairs.push((key.to_string(), new_value));
        }
    }
}

// ---------------------------------------------------------------------
// エントリ保存（KVStore namespace ＋メモリキャッシュ）
// ---------------------------------------------------------------------

struct EntryInner {
    kv: KvStore,
    cache: Option<HashMap<String, CommonJson>>,
}

/// 機能ごとのエントリ保存。Python 版の `_entries`（KVStore）＋
/// `_cache`（load_all のメモリ写し）と同じ分担。
pub struct EntryStore {
    inner: Mutex<EntryInner>,
}

impl EntryStore {
    pub fn new(namespace: &str) -> Self {
        Self::with_kv(KvStore::new(namespace))
    }

    pub fn with_kv(kv: KvStore) -> Self {
        EntryStore {
            inner: Mutex::new(EntryInner { kv, cache: None }),
        }
    }

    fn ensure_cache(inner: &mut EntryInner) -> &mut HashMap<String, CommonJson> {
        if inner.cache.is_none() {
            let map = match inner.kv.load_all() {
                Ok(map) => map.into_iter().collect(),
                Err(error) => {
                    tracing::error!("エントリを読み込めませんでした: {error}");
                    HashMap::new()
                }
            };
            inner.cache = Some(map);
        }
        inner.cache.as_mut().expect("cache")
    }

    pub fn get(&self, key: &str) -> Option<CommonJson> {
        let mut inner = self.inner.lock().unwrap();
        Self::ensure_cache(&mut inner).get(key).cloned()
    }

    /// 保存する（Python 版 KVStore.set の wait=True 相当）。
    pub fn put(&self, key: &str, value: CommonJson) {
        let mut inner = self.inner.lock().unwrap();
        Self::ensure_cache(&mut inner).insert(key.to_string(), value.clone());
        if let Err(error) = inner.kv.set(key, value) {
            tracing::error!("エントリを保存できませんでした: {error}");
        }
    }

    /// 保存する（wait=False 相当。polls の投票保存が使う）。
    pub fn put_deferred(&self, key: &str, value: CommonJson) {
        let mut inner = self.inner.lock().unwrap();
        Self::ensure_cache(&mut inner).insert(key.to_string(), value.clone());
        if let Err(error) = inner.kv.set_deferred(key, value) {
            tracing::error!("エントリを保存できませんでした: {error}");
        }
    }

    pub fn remove(&self, key: &str) -> Option<CommonJson> {
        let mut inner = self.inner.lock().unwrap();
        let removed = Self::ensure_cache(&mut inner).remove(key);
        if removed.is_some() {
            if let Err(error) = inner.kv.delete(key) {
                tracing::error!("エントリを削除できませんでした: {error}");
            }
        }
        removed
    }
}

// ---------------------------------------------------------------------
// server_assist 配線の共有状態
// ---------------------------------------------------------------------

/// server_assist 配線側の状態（エントリ保存・クールダウン・ロック）。
/// Python 版は各 feature モジュールのグローバル変数に持っていたもの。
pub struct AssistState {
    pub polls_entries: EntryStore,
    pub suggestions_entries: EntryStore,
    pub starboard_entries: EntryStore,
    /// 投票作成クールダウン（(guild_id, user_id) → 最終作成時刻）。
    pub poll_create_cooldowns: Mutex<CooldownMap<(i64, i64)>>,
    /// 投票クールダウン（(message_id, user_id)）。
    pub poll_vote_cooldowns: Mutex<CooldownMap<(i64, i64)>>,
    /// 投票の表示更新クールダウン（message_id）。
    pub poll_refresh_cooldowns: Mutex<CooldownMap<i64>>,
    locks: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
}

impl Default for AssistState {
    fn default() -> Self {
        Self::new()
    }
}

impl AssistState {
    pub fn new() -> Self {
        AssistState {
            polls_entries: EntryStore::new("server_assist_polls"),
            suggestions_entries: EntryStore::new("server_assist_suggestions"),
            starboard_entries: EntryStore::new("server_assist_starboard"),
            poll_create_cooldowns: Mutex::new(CooldownMap::new()),
            poll_vote_cooldowns: Mutex::new(CooldownMap::new()),
            poll_refresh_cooldowns: Mutex::new(CooldownMap::new()),
            locks: Mutex::new(HashMap::new()),
        }
    }

    /// キー別の非同期ロック（Python 版の `_locks` / `_lock_for`）。
    /// 同じ投票・同じ元メッセージへの同時処理を1本に並べる。
    pub fn lock_for(&self, key: &str) -> Arc<tokio::sync::Mutex<()>> {
        self.locks
            .lock()
            .unwrap()
            .entry(key.to_string())
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    }
}

// ---------------------------------------------------------------------
// インタラクションの振り分け（永続 View の代替）
// ---------------------------------------------------------------------

/// 表示名（ニックネーム → グローバル表示名 → ユーザー名）。
/// Python 版 `member.display_name or member.name` 相当。
pub fn display_name(user: &serenity::User, member: Option<&serenity::Member>) -> String {
    if let Some(member) = member {
        if let Some(nick) = &member.nick {
            if !nick.is_empty() {
                return nick.clone();
            }
        }
    }
    user.global_name
        .clone()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| user.name.clone())
}

/// コンポーネント操作への ephemeral テキスト応答。
pub async fn respond_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            serenity::CreateInteractionResponse::Message(
                serenity::CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// 永続 View のコンポーネント操作の振り分け（custom_id は Python 版と同一）。
pub async fn handle_component(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ComponentInteraction,
) {
    let result = match interaction.data.custom_id.as_str() {
        "assist:poll:create" => polls::handle_create_component(ctx, data, interaction).await,
        "assist:poll:vote" => {
            let values: Vec<String> = match &interaction.data.kind {
                serenity::ComponentInteractionDataKind::StringSelect { values } => values.clone(),
                _ => Vec::new(),
            };
            polls::handle_vote(ctx, data, interaction, &values).await
        }
        "assist:poll:close" => polls::handle_close(ctx, data, interaction).await,
        "assist:poll:refresh" => polls::handle_refresh(ctx, data, interaction).await,
        "assist:suggestion:create" => {
            suggestions::handle_create_component(ctx, data, interaction).await
        }
        "assist:suggestion:up" => suggestions::handle_vote(ctx, data, interaction, "up").await,
        "assist:suggestion:down" => suggestions::handle_vote(ctx, data, interaction, "down").await,
        _ => Ok(()),
    };
    if let Err(error) = result {
        tracing::error!(
            "server_assist のコンポーネント処理に失敗しました ({}): {error}",
            interaction.data.custom_id
        );
    }
}

/// モーダル送信の振り分け。
pub async fn handle_modal(ctx: &serenity::Context, data: &Data, interaction: &ModalInteraction) {
    let result = match interaction.data.custom_id.as_str() {
        "assist:poll:create_modal" => polls::handle_create_submit(ctx, data, interaction).await,
        "assist:suggestion:create_modal" => {
            suggestions::handle_create_submit(ctx, data, interaction).await
        }
        _ => Ok(()),
    };
    if let Err(error) = result {
        tracing::error!(
            "server_assist のモーダル処理に失敗しました ({}): {error}",
            interaction.data.custom_id
        );
    }
}

/// モーダルの入力値を custom_id で引く。
pub fn modal_value(interaction: &ModalInteraction, custom_id: &str) -> String {
    for row in &interaction.data.components {
        for component in &row.components {
            if let serenity::ActionRowComponent::InputText(input) = component {
                if input.custom_id == custom_id {
                    return input.value.clone().unwrap_or_default();
                }
            }
        }
    }
    String::new()
}

/// HTTP エラーが 404（Not Found）かどうか。
pub fn is_not_found(error: &serenity::Error) -> bool {
    match error {
        serenity::Error::Http(http_error) => {
            matches!(http_error.status_code(), Some(code) if code.as_u16() == 404)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::logic::support::common::Json as C;
    use crate::logic::support::server_assist::Json as A;
    use crate::shared::kv::{KvOptions, MemoryBackend};
    use std::sync::Arc;

    #[test]
    fn json_conversion_roundtrip() {
        let value = C::Obj(vec![
            ("int".into(), C::Int(42)),
            ("bool".into(), C::Bool(true)),
            ("num".into(), C::Num(1.5)),
            ("str".into(), C::Str("x".into())),
            ("null".into(), C::Null),
            (
                "arr".into(),
                C::Arr(vec![
                    C::Int(1),
                    C::Obj(vec![("k".into(), C::Str("v".into()))]),
                ]),
            ),
        ]);
        let assist = to_assist(&value);
        assert_eq!(
            assist.get("arr"),
            Some(&A::Arr(vec![
                A::Int(1),
                A::Obj(vec![("k".into(), A::Str("v".into()))])
            ]))
        );
        assert_eq!(from_assist(&assist), value);
    }

    #[test]
    fn set_field_replaces_and_appends() {
        let mut value = A::Obj(vec![("a".into(), A::Int(1))]);
        set_field(&mut value, "a", A::Int(2));
        set_field(&mut value, "b", A::Str("x".into()));
        assert_eq!(value.get("a"), Some(&A::Int(2)));
        assert_eq!(value.get("b"), Some(&A::Str("x".into())));
    }

    fn unique_dir(label: &str) -> std::path::PathBuf {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = std::env::temp_dir().join(format!(
            "agobot-wiring3-{label}-{}-{nanos}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn temp_kv(namespace: &str, label: &str) -> KvStore {
        KvStore::with_options(
            namespace,
            KvOptions {
                backend: Some(Arc::new(MemoryBackend::new())),
                path: Some(unique_dir(label).join("bot_kv.json")),
                remote_only: false,
            },
        )
    }

    fn temp_store() -> GuildSettingsStore {
        GuildSettingsStore::with_kv(temp_kv(GUILD_SETTINGS_NAMESPACE, "settings"))
    }

    #[test]
    fn guild_settings_update_and_get() {
        let store = temp_store();
        // 未設定なら空のセクション
        assert_eq!(store.get_section(111, "polls"), A::Obj(Vec::new()));
        let section = store.update_section(
            111,
            "polls",
            &[
                ("enabled".into(), Some(C::Bool(true))),
                ("channel_id".into(), Some(C::Int(555))),
            ],
            1000.0,
        );
        assert_eq!(section.get("enabled"), Some(&A::Bool(true)));
        assert_eq!(
            store.get_section(111, "polls").get("channel_id"),
            Some(&A::Int(555))
        );
        // None は項目の削除
        let section = store.update_section(111, "polls", &[("channel_id".into(), None)], 1001.0);
        assert_eq!(section.get("channel_id"), None);
        assert_eq!(section.get("enabled"), Some(&A::Bool(true)));
        // 他ギルド・他セクションには影響しない
        assert_eq!(store.get_section(222, "polls"), A::Obj(Vec::new()));
        assert_eq!(store.get_section(111, "welcome"), A::Obj(Vec::new()));
    }

    #[test]
    fn entry_store_roundtrip() {
        let store = EntryStore::with_kv(temp_kv("server_assist_test_wiring3", "entry"));
        let key = "k1".to_string();
        assert_eq!(store.get(&key), None);
        store.put(&key, C::Obj(vec![("v".into(), C::Int(1))]));
        assert_eq!(store.get(&key), Some(C::Obj(vec![("v".into(), C::Int(1))])));
        assert_eq!(
            store.remove(&key),
            Some(C::Obj(vec![("v".into(), C::Int(1))]))
        );
        assert_eq!(store.get(&key), None);
    }
}
