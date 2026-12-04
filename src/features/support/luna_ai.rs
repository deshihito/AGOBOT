//! Luna AI（常駐AI）のイベント実行部。
//! 元: core/support/server_assist/features/luna_ai.py の `on_message` 以降の
//! 常駐ランタイム（設定画面は settings.rs が担当）。
//!
//! 流れ: 対象チャンネルの発言を集め、デバウンス（3秒）→レート制御
//! （クールダウン8秒／1時間120件）→返信確率の抽選→生成→Webhook 送信。
//! 会話ターンと記憶ドキュメントは BOT 自前 API（luna_ai_turns /
//! luna_ai_memories テーブル）に保存し、未統合15件または10分のアイドルで
//! 記憶統合を回す。判定・整形はすべてロジック側の純関数を使う。
//!
//! Python 版との差分:
//! - 生成は非ストリーミング（ai_client の実行層を利用）。プロバイダー
//!   選択（LUNA_AI_PROVIDER）とモデル解決は Python 版どおり。
//! - Sarashina 経路は ai_client に無いため、このモジュールで
//!   Chat Completions を直接叩く（キーは失敗時に次のキーへ回す。
//!   Python 版のキー別クールダウン管理は簡略化）。
//! - リンク本文の抽出は簡易実装（タイトル＋タグ除去）。Python 版
//!   ai_context の抽出より粗い。
//! - 添付の PDF / DOCX 抽出は未移植のため、失敗時は本文のみで続行する
//!   （Python 版の AttachmentInputError 時の挙動に寄せる）。
//! - 同梱アイコンアセットは AGOBOT に未配置のため、Webhook アバターは
//!   カスタムアイコン URL が引けた場合だけ付く。
//! - RAG コーパスはゲームガイド＋コマンド体系の静的チャンクのみ
//!   （Python 版のアクションレジストリ由来チャンクは未移植）。

use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, ChannelType, CreateAllowedMentions, CreateAttachment, CreateWebhook, EditWebhook,
    GetMessages, Message, Webhook,
};

use crate::features::general::ai_client::{real_env, AiClients, AiFailure};
use crate::features::Data;
use crate::logic::general::ai::context as ai_context;
use crate::logic::general::ai::input as ai_input;
use crate::logic::general::ai::{self as ai_logic, Json as AiJson};
use crate::logic::support::api_client::{
    connection_error, create_client_from_env, interpret_response, ApiClient, ApiError, Query,
};
use crate::logic::support::common::{parse_json, Json as CommonJson};
use crate::logic::support::server_assist::luna_ai as luna;
use crate::logic::support::server_assist::Json as AssistJson;
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};

const SEED_HISTORY_LIMIT: u64 = 50;
const SEND_INTERVAL_SECONDS: f64 = 0.7;
const COMMAND_SYSTEM_TEXT: &str = "AGO BOT の入口は /general /vc /game /support /help の5コマンドです。各コマンドはパネルを開き、ジャンルを選んでから機能を選ぶ方式です。パネル機能は /quick で機能名から検索して直接実行することもできます。/help ではコマンドや機能の詳しい説明（ガイド）を読めます。";

fn mono() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

fn assist_obj(pairs: Vec<(&str, AssistJson)>) -> AssistJson {
    AssistJson::Obj(
        pairs
            .into_iter()
            .map(|(key, value)| (key.to_string(), value))
            .collect(),
    )
}

fn truncate_chars(text: &str, limit: usize) -> String {
    text.chars().take(limit).collect()
}

// ---------------------------------------------------------------------
// 共有状態
// ---------------------------------------------------------------------

/// Luna AI の実行時状態（Python 版のモジュール global 群）。
pub struct LunaState {
    runtimes: Mutex<HashMap<u64, Arc<LunaRuntime>>>,
    webhooks: Mutex<HashMap<u64, Webhook>>,
    icon_cache: Mutex<HashMap<String, Option<Vec<u8>>>>,
    db_client: Mutex<Option<Option<ApiClient>>>,
    transport: ReqwestTransport,
}

impl Default for LunaState {
    fn default() -> Self {
        Self::new()
    }
}

impl LunaState {
    pub fn new() -> Self {
        LunaState {
            runtimes: Mutex::new(HashMap::new()),
            webhooks: Mutex::new(HashMap::new()),
            icon_cache: Mutex::new(HashMap::new()),
            db_client: Mutex::new(None),
            transport: ReqwestTransport,
        }
    }

    fn runtime(&self, channel_id: u64, guild_id: i64) -> Arc<LunaRuntime> {
        let mut runtimes = self.runtimes.lock().unwrap();
        runtimes
            .entry(channel_id)
            .or_insert_with(|| Arc::new(LunaRuntime::new(guild_id, channel_id)))
            .clone()
    }

    /// チャンネルのメモリ内状態をリセットする（Python 版 `reset_runtime`）。
    pub fn reset_runtime(&self, channel_id: u64) -> bool {
        let runtime = self.runtimes.lock().unwrap().remove(&channel_id);
        match runtime {
            Some(runtime) => {
                runtime.cancelled.store(true, Ordering::SeqCst);
                true
            }
            None => false,
        }
    }

    /// BOT 自前 API のクライアント（Python 版 `_client()`）。
    /// 環境変数が未設定なら None（DB 無しで会話だけ続ける）。
    fn db(&self) -> Option<ApiClient> {
        let mut slot = self.db_client.lock().unwrap();
        if slot.is_none() {
            let env: Vec<(String, String)> = ["BOT_API_BASE_URL", "BOT_API_KEY", "BOT_API_TIMEOUT"]
                .iter()
                .filter_map(|key| {
                    std::env::var(key)
                        .ok()
                        .map(|value| (key.to_string(), value))
                })
                .collect();
            let resolved = match create_client_from_env(&env) {
                Ok(client) => client,
                Err(error) => {
                    tracing::warn!("Luna AI: DB API の設定を解決できませんでした: {error}");
                    None
                }
            };
            *slot = Some(resolved);
        }
        slot.clone().flatten()
    }

    /// クエリを1本実行し、応答の data を返す（Python 版 `_execute`）。
    async fn execute(&self, client: &ApiClient, query: &Query) -> Result<CommonJson, ApiError> {
        let parts = client.query_request(query);
        let mut request = HttpRequest::get(parts.url);
        request.method = "POST".to_string();
        request.headers = parts.headers;
        request.body = Some(parts.body.into_bytes());
        request.timeout = Duration::from_secs_f64(client.timeout.max(1.0));
        let response = self
            .transport
            .request(request)
            .await
            .map_err(|_| connection_error())?;
        let body = parse_json(&response.text());
        interpret_response(response.status < 400, response.status, body.as_ref())
    }

    /// DB 操作を失敗しても例外を外へ出さない形で包む（Python 版 `_db_call`）。
    async fn db_rows(&self, action: &str, query: Query) -> Option<Vec<CommonJson>> {
        let client = self.db()?;
        match self.execute(&client, &query).await {
            Ok(CommonJson::Arr(rows)) => Some(rows),
            Ok(_) => Some(Vec::new()),
            Err(error) => {
                if crate::logic::support::api_client::is_connection_error(&error) {
                    tracing::warn!("Luna AI: DB API に接続できません（{action}）");
                } else {
                    tracing::error!(
                        "Luna AI: DB 操作に失敗しました（{action}）: {}",
                        error.message
                    );
                }
                None
            }
        }
    }

    async fn db_write(&self, action: &str, query: Query) -> bool {
        let client = match self.db() {
            Some(client) => client,
            None => return false,
        };
        match self.execute(&client, &query).await {
            Ok(_) => true,
            Err(error) => {
                tracing::warn!(
                    "Luna AI: DB 操作に失敗しました（{action}）: {}",
                    error.message
                );
                false
            }
        }
    }

    // ------------------------------------------------------------ ターン保存

    async fn append_turn(&self, channel_id: i64, guild_id: i64, turn: &AssistJson) -> bool {
        let author_id = match turn.get("author_id") {
            Some(AssistJson::Int(value)) => CommonJson::Int(*value),
            _ => CommonJson::Null,
        };
        let values = CommonJson::Obj(vec![
            ("channel_id".to_string(), CommonJson::Int(channel_id)),
            ("guild_id".to_string(), CommonJson::Int(guild_id)),
            (
                "author_name".to_string(),
                CommonJson::Str(
                    turn.get("author_name")
                        .map(|value| match value {
                            AssistJson::Str(text) => text.clone(),
                            _ => "不明".to_string(),
                        })
                        .unwrap_or_else(|| "不明".to_string()),
                ),
            ),
            ("author_id".to_string(), author_id),
            (
                "is_luna".to_string(),
                CommonJson::Bool(matches!(turn.get("is_luna"), Some(AssistJson::Bool(true)))),
            ),
            (
                "content".to_string(),
                CommonJson::Str(truncate_chars(
                    turn.get("content")
                        .and_then(|value| match value {
                            AssistJson::Str(text) => Some(text.as_str()),
                            _ => None,
                        })
                        .unwrap_or(""),
                    luna::TURN_MAX_CHARS,
                )),
            ),
        ]);
        let query = Query::new("luna_ai_turns").insert(values);
        self.db_write("ターン保存", query).await
    }

    async fn load_recent_turns(&self, channel_id: i64, limit: i64) -> Option<Vec<AssistJson>> {
        let query = Query::new("luna_ai_turns")
            .select("id, author_name, author_id, is_luna, content")
            .eq("channel_id", CommonJson::Int(channel_id))
            .order("id", true)
            .limit(limit);
        let rows = self.db_rows("直近ターン取得", query).await?;
        Some(rows.iter().rev().map(super::to_assist).collect())
    }

    async fn load_unintegrated(&self, channel_id: i64) -> Option<Vec<AssistJson>> {
        let query = Query::new("luna_ai_turns")
            .select("id, author_name, author_id, is_luna, content")
            .eq("channel_id", CommonJson::Int(channel_id))
            .eq("integrated", CommonJson::Bool(false))
            .order("id", false)
            .limit(500);
        let rows = self.db_rows("未統合ターン取得", query).await?;
        Some(rows.iter().map(super::to_assist).collect())
    }

    async fn count_unintegrated(&self, channel_id: i64) -> Option<i64> {
        let query = Query::new("luna_ai_turns")
            .select("id")
            .eq("channel_id", CommonJson::Int(channel_id))
            .eq("integrated", CommonJson::Bool(false))
            .limit(luna::MEMORY_INTEGRATE_TURNS + 1);
        let rows = self.db_rows("未統合件数確認", query).await?;
        Some(rows.len() as i64)
    }

    async fn has_any_turns(&self, channel_id: i64) -> Option<bool> {
        let query = Query::new("luna_ai_turns")
            .select("id")
            .eq("channel_id", CommonJson::Int(channel_id))
            .limit(1);
        let rows = self.db_rows("種確認", query).await?;
        Some(!rows.is_empty())
    }

    // ------------------------------------------------------------ 記憶保存

    async fn load_memory(&self, guild_id: i64, key: &str) -> Option<String> {
        let query = Query::new("luna_ai_memories")
            .select("memory_text")
            .eq("guild_id", CommonJson::Int(guild_id))
            .eq("persona_key", CommonJson::Str(key.to_string()));
        let rows = self.db_rows("記憶取得", query).await?;
        let text = rows.first().and_then(|row| match row.get("memory_text") {
            Some(CommonJson::Str(text)) => Some(text.clone()),
            _ => None,
        });
        Some(text.unwrap_or_default())
    }

    async fn save_memory(&self, guild_id: i64, key: &str, memory_text: &str) -> bool {
        let values = CommonJson::Obj(vec![
            ("guild_id".to_string(), CommonJson::Int(guild_id)),
            ("persona_key".to_string(), CommonJson::Str(key.to_string())),
            (
                "memory_text".to_string(),
                CommonJson::Str(truncate_chars(memory_text, luna::MEMORY_MAX_CHARS)),
            ),
            (
                "updated_at".to_string(),
                CommonJson::Str(serenity::Timestamp::now().to_string()),
            ),
        ]);
        let query = Query::new("luna_ai_memories").upsert(values, Some("guild_id,persona_key"));
        self.db_write("記憶保存", query).await
    }

    async fn delete_memory(&self, guild_id: i64, key: &str) -> bool {
        let query = Query::new("luna_ai_memories")
            .delete()
            .eq("guild_id", CommonJson::Int(guild_id))
            .eq("persona_key", CommonJson::Str(key.to_string()));
        self.db_write("記憶削除", query).await
    }

    async fn clear_turns(&self, channel_id: i64) -> bool {
        let query = Query::new("luna_ai_turns")
            .delete()
            .eq("channel_id", CommonJson::Int(channel_id));
        self.db_write("会話リセット", query).await
    }

    async fn mark_integrated_and_prune(&self, channel_id: i64, up_to_id: i64) -> bool {
        let update = Query::new("luna_ai_turns")
            .update(CommonJson::Obj(vec![(
                "integrated".to_string(),
                CommonJson::Bool(true),
            )]))
            .eq("channel_id", CommonJson::Int(channel_id))
            .eq("integrated", CommonJson::Bool(false))
            .lte("id", CommonJson::Int(up_to_id));
        if !self.db_write("統合済み化と剪定", update).await {
            return false;
        }
        let query = Query::new("luna_ai_turns")
            .select("id")
            .eq("channel_id", CommonJson::Int(channel_id))
            .order("id", true)
            .limit(luna::RECENT_TURNS_CONTEXT as i64);
        let Some(rows) = self.db_rows("統合済み化と剪定", query).await else {
            return false;
        };
        let ids: Vec<AssistJson> = rows
            .iter()
            .filter_map(|row| match row.get("id") {
                Some(CommonJson::Int(value)) => Some(AssistJson::Int(*value)),
                Some(CommonJson::Num(value)) => Some(AssistJson::Num(*value)),
                _ => None,
            })
            .collect();
        if let Some(keep_from) = luna::prune_keep_from_id(&ids) {
            let delete = Query::new("luna_ai_turns")
                .delete()
                .eq("channel_id", CommonJson::Int(channel_id))
                .eq("integrated", CommonJson::Bool(true))
                .lt("id", CommonJson::Int(keep_from));
            self.db_write("統合済み化と剪定", delete).await;
        }
        true
    }
}

// ---------------------------------------------------------------------
// ランタイム
// ---------------------------------------------------------------------

/// チャンネル常駐の実行時状態（Python 版 `_Runtime`）。
pub struct LunaRuntime {
    guild_id: i64,
    channel_id: u64,
    pending: Mutex<Vec<Message>>,
    append_handles: Mutex<Vec<tokio::task::JoinHandle<()>>>,
    last_message_at: Mutex<Option<f64>>,
    last_turn_at: Mutex<Option<f64>>,
    last_reply_at: Mutex<Option<f64>>,
    reply_times: Mutex<Vec<f64>>,
    worker_running: AtomicBool,
    cancelled: AtomicBool,
    idle_gen: AtomicU64,
    seeded: AtomicBool,
}

impl LunaRuntime {
    fn new(guild_id: i64, channel_id: u64) -> Self {
        LunaRuntime {
            guild_id,
            channel_id,
            pending: Mutex::new(Vec::new()),
            append_handles: Mutex::new(Vec::new()),
            last_message_at: Mutex::new(None),
            last_turn_at: Mutex::new(None),
            last_reply_at: Mutex::new(None),
            reply_times: Mutex::new(Vec::new()),
            worker_running: AtomicBool::new(false),
            cancelled: AtomicBool::new(false),
            idle_gen: AtomicU64::new(0),
            seeded: AtomicBool::new(false),
        }
    }
}

/// ワーカーが要る共有物一式。
#[derive(Clone)]
struct WorkerCtx {
    http: serenity::Context,
    guild_settings: Arc<super::GuildSettingsStore>,
    clients: Arc<AiClients>,
    luna: Arc<LunaState>,
}

impl WorkerCtx {
    fn from_data(ctx: &serenity::Context, data: &Data) -> Self {
        WorkerCtx {
            http: ctx.clone(),
            guild_settings: data.guild_settings.clone(),
            clients: data.ai.clients.clone(),
            luna: data.assist.luna.clone(),
        }
    }

    fn settings(&self, guild_id: i64) -> (luna::LunaSettings, AssistJson) {
        let raw = self.guild_settings.get_section(guild_id, luna::KEY);
        let custom = raw.get("custom").cloned().unwrap_or(AssistJson::Null);
        (luna::normalize_settings(&raw), custom)
    }
}

// ---------------------------------------------------------------------
// ターン変換
// ---------------------------------------------------------------------

/// 発言者表示名（グローバル表示名→ユーザー名）。
fn display_name_of(user: &serenity::User) -> String {
    user.global_name
        .clone()
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| user.name.clone())
}

/// `ai_context._message_text`: 本文＋埋め込み要約＋添付名を1行に畳む。
fn message_text(msg: &Message) -> String {
    let mut parts: Vec<String> = vec![msg.content.clone()];
    for embed in &msg.embeds {
        let title = embed.title.clone().unwrap_or_default();
        let description = embed.description.clone().unwrap_or_default();
        let joined = format!("{title} {description}").trim().to_string();
        if !joined.is_empty() {
            parts.push(joined);
        }
    }
    if !msg.attachments.is_empty() {
        let names: Vec<&str> = msg
            .attachments
            .iter()
            .take(5)
            .map(|attachment| attachment.filename.as_str())
            .collect();
        parts.push(format!("（添付: {}）", names.join(", ")));
    }
    let joined = parts
        .into_iter()
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    ai_context::sanitize(joined.replace('\n', " ").trim())
}

/// 返信先を表す接頭辞（Python 版 `_reply_prefix`）。
fn reply_prefix(msg: &Message) -> String {
    let Some(referenced) = &msg.referenced_message else {
        return String::new();
    };
    let raw = display_name_of(&referenced.author);
    if raw.trim().is_empty() {
        return String::new();
    }
    let name = luna::sanitize_speaker_name(&ai_context::sanitize(&raw));
    let snippet = truncate_chars(&message_text(referenced), 60)
        .trim()
        .to_string();
    if snippet.is_empty() {
        format!("（{name}への返信）")
    } else {
        format!("（{name}「{snippet}」への返信）")
    }
}

/// Discord メッセージを保存用ターンに変換する（Python 版 `message_to_turn`）。
pub fn message_to_turn(msg: &Message) -> Option<AssistJson> {
    let text = message_text(msg);
    if text.is_empty() {
        return None;
    }
    let name = luna::sanitize_speaker_name(&ai_context::sanitize(&display_name_of(&msg.author)));
    let is_luna = name == luna::PERSONA_NAME && (msg.webhook_id.is_some() || msg.author.bot);
    let prefix = reply_prefix(msg);
    let content = truncate_chars(&format!("{prefix}{text}"), luna::TURN_MAX_CHARS);
    Some(assist_obj(vec![
        ("author_name", AssistJson::Str(name)),
        ("author_id", AssistJson::Int(msg.author.id.get() as i64)),
        ("is_luna", AssistJson::Bool(is_luna)),
        ("content", AssistJson::Str(content)),
    ]))
}

// ---------------------------------------------------------------------
// 発火とワーカー
// ---------------------------------------------------------------------

/// メッセージ監視（Python 版 `on_message`）。
pub async fn handle_message(ctx: &serenity::Context, data: &Data, msg: &Message) {
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    data.guild_settings.ensure_loaded(data.monotonic_now());
    let wctx = WorkerCtx::from_data(ctx, data);
    let (current, _) = wctx.settings(guild_id.get() as i64);
    let kind = luna::classify_message(
        current.enabled,
        current.channel_id,
        msg.channel_id.get() as i64,
        msg.author.bot,
        msg.webhook_id.is_some(),
        &msg.content,
        !msg.attachments.is_empty(),
    );
    if kind != "trigger" {
        return;
    }
    let channel_id = msg.channel_id.get();
    let runtime = wctx.luna.runtime(channel_id, guild_id.get() as i64);
    runtime.pending.lock().unwrap().push(msg.clone());
    let now = mono();
    *runtime.last_message_at.lock().unwrap() = Some(now);
    *runtime.last_turn_at.lock().unwrap() = Some(now);
    // ターン保存は背景で行い、終わったハンドルは次回に掃除する。
    if let Some(turn) = message_to_turn(msg) {
        let luna_state = wctx.luna.clone();
        let gid = guild_id.get() as i64;
        let handle = tokio::spawn(async move {
            luna_state.append_turn(channel_id as i64, gid, &turn).await;
        });
        let mut handles = runtime.append_handles.lock().unwrap();
        handles.retain(|handle| !handle.is_finished());
        handles.push(handle);
    }
    touch_idle_timer(&wctx, &runtime);
    if !runtime.worker_running.swap(true, Ordering::SeqCst) {
        let wctx2 = wctx.clone();
        let runtime2 = runtime.clone();
        tokio::spawn(async move {
            worker(wctx2, runtime2).await;
        });
    }
}

/// アイドル記憶統合のタイマーを張り直す（Python 版 `_touch_idle_timer`）。
fn touch_idle_timer(wctx: &WorkerCtx, runtime: &Arc<LunaRuntime>) {
    let generation = runtime.idle_gen.fetch_add(1, Ordering::SeqCst) + 1;
    let wctx = wctx.clone();
    let runtime = runtime.clone();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs_f64(luna::MEMORY_IDLE_SECONDS)).await;
        if runtime.cancelled.load(Ordering::SeqCst)
            || runtime.idle_gen.load(Ordering::SeqCst) != generation
        {
            return;
        }
        if wctx.luna.db().is_none() {
            return;
        }
        let idle = runtime
            .last_turn_at
            .lock()
            .unwrap()
            .map(|last| mono() - last);
        if let Some(count) = wctx
            .luna
            .count_unintegrated(runtime.channel_id as i64)
            .await
        {
            if luna::integration_due(
                count,
                idle,
                luna::MEMORY_INTEGRATE_TURNS,
                luna::MEMORY_IDLE_SECONDS,
            ) {
                integrate_memory(&wctx, &runtime).await;
            }
        }
    });
}

/// 応答ワーカー（Python 版 `_worker`）。
async fn worker(wctx: WorkerCtx, runtime: Arc<LunaRuntime>) {
    let result = worker_loop(&wctx, &runtime).await;
    if let Err(error) = result {
        tracing::error!(
            "Luna AI の応答ワーカーでエラーが発生しました: channel={}: {error}",
            runtime.channel_id
        );
    }
    runtime.worker_running.store(false, Ordering::SeqCst);
}

async fn worker_loop(wctx: &WorkerCtx, runtime: &Arc<LunaRuntime>) -> Result<(), String> {
    loop {
        if runtime.cancelled.load(Ordering::SeqCst) {
            return Ok(());
        }
        // デバウンス: 最後の発言から DEBOUNCE_SECONDS 経つまで待つ。
        loop {
            let last = *runtime.last_message_at.lock().unwrap();
            if luna::debounce_due(last, mono(), luna::DEBOUNCE_SECONDS) {
                break;
            }
            let remaining = luna::DEBOUNCE_SECONDS - (mono() - last.unwrap_or(0.0));
            let wait = remaining.clamp(0.05, luna::DEBOUNCE_SECONDS);
            tokio::time::sleep(Duration::from_secs_f64(wait)).await;
            if runtime.cancelled.load(Ordering::SeqCst) {
                return Ok(());
            }
        }
        let (state, wait) = {
            let reply_times = runtime.reply_times.lock().unwrap().clone();
            luna::gate_state(
                *runtime.last_reply_at.lock().unwrap(),
                &reply_times,
                mono(),
                luna::COOLDOWN_SECONDS,
                luna::MAX_REPLIES_PER_HOUR,
                luna::RATE_WINDOW_SECONDS,
            )
        };
        match state {
            luna::GateState::Cap => {
                runtime.pending.lock().unwrap().clear();
                return Ok(());
            }
            luna::GateState::Cooldown => {
                tokio::time::sleep(Duration::from_secs_f64(wait.min(luna::COOLDOWN_SECONDS))).await;
                continue;
            }
            luna::GateState::Ok => {}
        }
        let batch: Vec<Message> = {
            let mut pending = runtime.pending.lock().unwrap();
            std::mem::take(&mut *pending)
        };
        // 確率抽選はバッチごとに1回だけ。外れてもターンは記録済み。
        let (current, _) = wctx.settings(runtime.guild_id);
        let draw = {
            use rand::Rng;
            rand::thread_rng().gen::<f64>()
        };
        if luna::roll_reply(&AssistJson::Int(current.reply_probability), draw) {
            let now = mono();
            *runtime.last_reply_at.lock().unwrap() = Some(now);
            let mut times = runtime.reply_times.lock().unwrap().clone();
            times = luna::prune_reply_times(&times, now, luna::RATE_WINDOW_SECONDS);
            times.push(now);
            *runtime.reply_times.lock().unwrap() = times;
            generate_and_send(wctx, runtime, &batch).await;
        }
        if wctx.luna.db().is_some() {
            if let Some(count) = wctx
                .luna
                .count_unintegrated(runtime.channel_id as i64)
                .await
            {
                if luna::integration_due(
                    count,
                    None,
                    luna::MEMORY_INTEGRATE_TURNS,
                    luna::MEMORY_IDLE_SECONDS,
                ) {
                    integrate_memory(wctx, runtime).await;
                }
            }
        }
        if runtime.pending.lock().unwrap().is_empty() {
            return Ok(());
        }
    }
}

// ---------------------------------------------------------------------
// 記憶統合
// ---------------------------------------------------------------------

/// 記憶統合（Python 版 `_integrate_memory`）。
async fn integrate_memory(wctx: &WorkerCtx, runtime: &Arc<LunaRuntime>) {
    let channel_id = runtime.channel_id as i64;
    let Some(turns) = wctx.luna.load_unintegrated(channel_id).await else {
        return;
    };
    if turns.is_empty() {
        return;
    }
    let (_, custom) = wctx.settings(runtime.guild_id);
    let key = luna::persona_key(&custom);
    let memory_text = wctx
        .luna
        .load_memory(runtime.guild_id, &key)
        .await
        .unwrap_or_default();
    let prompt = luna::build_integration_prompt(&memory_text, &turns);
    let provider = luna::provider_name(real_env("LUNA_AI_PROVIDER").as_deref());
    let model = luna::integration_model_name(
        provider,
        real_env("LUNA_AI_INTEGRATION_MODEL").as_deref(),
        real_env("LUNA_AI_MODEL").as_deref(),
    );
    let messages = vec![
        ai_logic::obj(vec![
            ("role", AiJson::Str("system".to_string())),
            (
                "content",
                AiJson::Str(luna::INTEGRATION_SYSTEM_PROMPT.to_string()),
            ),
        ]),
        ai_logic::obj(vec![
            ("role", AiJson::Str("user".to_string())),
            ("content", AiJson::Str(prompt)),
        ]),
    ];
    let Ok(new_memory) = chat_text(&wctx.clients, provider, &model, &messages, 4000).await else {
        // 429（全キー）を含め、失敗時はターンを未統合のまま次回へ回す。
        tracing::warn!("Luna AI の記憶統合に失敗しました: channel={channel_id}");
        return;
    };
    let new_memory = strip_code_fence(new_memory.trim());
    if new_memory.is_empty() {
        return;
    }
    if !wctx
        .luna
        .save_memory(runtime.guild_id, &key, &new_memory)
        .await
    {
        return;
    }
    let up_to = turns
        .iter()
        .filter_map(|turn| match turn.get("id") {
            Some(AssistJson::Int(value)) => Some(*value),
            _ => None,
        })
        .max()
        .unwrap_or(0);
    wctx.luna.mark_integrated_and_prune(channel_id, up_to).await;
}

/// コードフェンス除去（Python 版の正規表現 `^```[a-zA-Z]*\n|\n```$` 相当）。
fn strip_code_fence(text: &str) -> String {
    let mut text = text;
    if let Some(rest) = text.strip_prefix("```") {
        if let Some(newline) = rest.find('\n') {
            let tag = &rest[..newline];
            if tag.chars().all(|c| c.is_ascii_alphabetic()) {
                text = &rest[newline + 1..];
            }
        }
    }
    let text = text.trim_end();
    let text = text.strip_suffix("\n```").unwrap_or(text);
    text.trim().to_string()
}

/// 初回だけチャンネルの直近履歴を種ターンとして取り込む
/// （Python 版 `_seed_if_needed`）。
async fn seed_if_needed(wctx: &WorkerCtx, runtime: &Arc<LunaRuntime>) {
    if runtime.seeded.swap(true, Ordering::SeqCst) {
        return;
    }
    let channel_id = runtime.channel_id as i64;
    if wctx.luna.has_any_turns(channel_id).await == Some(true) {
        return;
    }
    let channel = ChannelId::new(runtime.channel_id);
    let messages = match channel
        .messages(
            &wctx.http,
            GetMessages::new().limit(SEED_HISTORY_LIMIT as u8),
        )
        .await
    {
        Ok(messages) => messages,
        Err(error) => {
            tracing::warn!(
                "Luna AI: 種取り込み用の履歴を取得できませんでした: channel={}: {error}",
                runtime.channel_id
            );
            return;
        }
    };
    for msg in messages.iter().rev() {
        if msg.author.bot && display_name_of(&msg.author) != luna::PERSONA_NAME {
            continue;
        }
        if let Some(turn) = message_to_turn(msg) {
            wctx.luna
                .append_turn(channel_id, runtime.guild_id, &turn)
                .await;
        }
    }
}

// ---------------------------------------------------------------------
// 生成と送信
// ---------------------------------------------------------------------

/// 生成して Webhook で返す（Python 版 `_generate_and_send`）。
async fn generate_and_send(wctx: &WorkerCtx, runtime: &Arc<LunaRuntime>, batch: &[Message]) {
    let channel_id = ChannelId::new(runtime.channel_id);
    let loading = channel_id.say(&wctx.http, luna::LOADING_TEXT).await.ok();
    generate_inner(wctx, runtime, batch).await;
    if let Some(loading) = loading {
        let _ = loading.delete(&wctx.http).await;
    }
}

async fn generate_inner(wctx: &WorkerCtx, runtime: &Arc<LunaRuntime>, batch: &[Message]) {
    let channel_id = runtime.channel_id as i64;
    let prompt_text = batch
        .iter()
        .map(|message| message.content.as_str())
        .collect::<Vec<_>>()
        .join("\n")
        .trim()
        .to_string();
    // ターン保存の完了を待ってから文脈を読む。
    {
        let handles: Vec<_> = {
            let mut stored = runtime.append_handles.lock().unwrap();
            std::mem::take(&mut *stored)
        };
        for handle in handles {
            let _ = handle.await;
        }
    }
    let (_, custom) = wctx.settings(runtime.guild_id);
    let persona = luna::effective_persona(&custom);
    let mut memory_text = String::new();
    let mut turns: Vec<AssistJson> = Vec::new();
    if wctx.luna.db().is_some() {
        seed_if_needed(wctx, runtime).await;
        memory_text = wctx
            .luna
            .load_memory(runtime.guild_id, &persona.key)
            .await
            .unwrap_or_default();
        if let Some(loaded) = wctx
            .luna
            .load_recent_turns(channel_id, luna::RECENT_TURNS_CONTEXT as i64)
            .await
        {
            turns = loaded;
        }
    }
    let mut context_text = luna::build_context_text(
        &memory_text,
        &turns,
        luna::RECENT_TURNS_CONTEXT as i64,
        &persona.name,
    );
    if context_text.is_empty() {
        let fallback: Vec<AssistJson> = batch.iter().filter_map(message_to_turn).collect();
        context_text = luna::build_context_text(
            "",
            &fallback,
            luna::RECENT_TURNS_CONTEXT as i64,
            &persona.name,
        );
    }
    let rag_text = luna::search_rag(&prompt_text, luna::RAG_BUDGET_CHARS, rag_corpus());
    let mut link_text = String::new();
    let urls = ai_context::extract_urls(&prompt_text);
    if !urls.is_empty() {
        let taken: Vec<String> = urls.into_iter().take(ai_context::MAX_LINKS).collect();
        let links = fetch_links(&wctx.clients, &taken).await;
        link_text = luna::link_blocks(&links);
    }
    let mut web_text = String::new();
    if let Some(query) = luna::search_query_for(&prompt_text) {
        if let Ok(results) = wctx
            .clients
            .web_retrieve(&query, luna::SEARCH_MAX_RESULTS as i64)
            .await
        {
            let converted: Vec<AssistJson> = results.iter().map(ai_to_assist).collect();
            web_text = luna::search_blocks(&converted, luna::SEARCH_BUDGET_CHARS);
        }
    }
    let has_sources = !(rag_text.is_empty() && link_text.is_empty() && web_text.is_empty());
    let mut sections: Vec<String> = Vec::new();
    if !context_text.is_empty() {
        sections.push(context_text);
    }
    if !rag_text.is_empty() {
        sections.push(format!("\n{rag_text}"));
    }
    if !link_text.is_empty() {
        sections.push(link_text);
    }
    if !web_text.is_empty() {
        sections.push(format!("\n{web_text}"));
    }
    sections.push("直近の会話の流れ（誰が誰に何を言ったか）を踏まえて、最後の発言に続けて、Lunaとして自然に返信して".to_string());
    let user_prompt = sections.join("\n\n");
    let provider = luna::provider_name(real_env("LUNA_AI_PROVIDER").as_deref());
    let model = luna::model_name(provider, real_env("LUNA_AI_MODEL").as_deref());
    let user_content = build_user_content(wctx, provider, &model, &user_prompt, batch).await;
    let system =
        luna::build_system_prompt(&persona.system_prompt, has_sources, ai_context::SYSTEM_HINT);
    let messages = vec![
        ai_logic::obj(vec![
            ("role", AiJson::Str("system".to_string())),
            ("content", AiJson::Str(system)),
        ]),
        ai_logic::obj(vec![
            ("role", AiJson::Str("user".to_string())),
            ("content", user_content),
        ]),
    ];
    let reply = match chat_text(&wctx.clients, provider, &model, &messages, 800).await {
        Ok(reply) => reply,
        Err(error) => {
            // 失敗時はチャンネルにエラー文を出さず見送る。
            tracing::warn!("Luna AI の生成に失敗しました: channel={channel_id}: {error:?}");
            return;
        }
    };
    if reply.trim().is_empty() {
        return;
    }
    let avatar = resolve_avatar_bytes(wctx, &persona).await;
    if let Err(error) = send_reply(wctx, runtime, &reply, &persona, avatar).await {
        tracing::warn!("Luna AI の送信に失敗しました: channel={channel_id}: {error}");
        return;
    }
    if wctx.luna.db().is_some() {
        let luna_turn = assist_obj(vec![
            ("author_name", AssistJson::Str(persona.name.clone())),
            ("is_luna", AssistJson::Bool(true)),
            ("content", AssistJson::Str(reply.trim().to_string())),
        ]);
        wctx.luna
            .append_turn(channel_id, runtime.guild_id, &luna_turn)
            .await;
        *runtime.last_turn_at.lock().unwrap() = Some(mono());
        touch_idle_timer(wctx, runtime);
    }
}

/// 添付つきユーザー本文を作る（Python 版 `_build_user_content`）。
async fn build_user_content(
    wctx: &WorkerCtx,
    provider: &str,
    model: &str,
    prompt: &str,
    batch: &[Message],
) -> AiJson {
    let mut serenity_attachments: Vec<&serenity::Attachment> = Vec::new();
    for message in batch {
        serenity_attachments.extend(message.attachments.iter());
        if let Some(referenced) = &message.referenced_message {
            serenity_attachments.extend(referenced.attachments.iter());
        }
    }
    if serenity_attachments.is_empty() {
        return AiJson::Str(prompt.to_string());
    }
    let mut attachments: Vec<ai_input::Attachment> = Vec::new();
    for attachment in &serenity_attachments {
        let data = match wctx.clients.download_bytes(&attachment.url).await {
            Ok(data) => data,
            Err(_) => return AiJson::Str(prompt.to_string()),
        };
        attachments.push(ai_input::Attachment {
            filename: attachment.filename.clone(),
            content_type: attachment.content_type.clone(),
            size: attachment.size as i64,
            data,
        });
    }
    let has_images = ai_input::has_image_attachment(&attachments);
    if has_images {
        let supported = match provider {
            "deepai" => match wctx.clients.deepai_fetch_models().await {
                Ok(models) => {
                    crate::logic::general::ai::deepai_code::supports_images(&models, model)
                }
                Err(_) => false,
            },
            _ => false,
        };
        if !supported {
            return AiJson::Str(format!(
                "{prompt}\n（画像が添付された。ただし Luna は画像そのものを見ることはできない）"
            ));
        }
    }
    match ai_input::build_user_content(
        prompt,
        &attachments,
        true,
        &|_| Err("PDFの抽出は未対応です".to_string()),
        &|_| Err("DOCXの抽出は未対応です".to_string()),
    ) {
        Ok(ai_input::UserContent::Text(text)) => AiJson::Str(text),
        Ok(ai_input::UserContent::Parts(parts)) => AiJson::Arr(parts),
        Err(_) => AiJson::Str(prompt.to_string()),
    }
}

/// プロバイダー別の生成（Python 版 `_chat_text`）。
async fn chat_text(
    clients: &AiClients,
    provider: &str,
    model: &str,
    messages: &[AiJson],
    max_tokens: i64,
) -> Result<String, AiFailure> {
    match provider {
        "deepai" => {
            let data = clients
                .deepai_chat_completion(
                    model,
                    messages,
                    max_tokens,
                    None,
                    None,
                    Some(Duration::from_secs(120)),
                )
                .await?;
            let content = data
                .get("choices")
                .and_then(|choices| choices.as_arr())
                .and_then(|items| items.first())
                .and_then(|choice| choice.get("message"))
                .and_then(|message| message.get("content"))
                .and_then(|content| match content {
                    AiJson::Str(text) => Some(text.clone()),
                    _ => None,
                });
            content.ok_or(AiFailure::Failed)
        }
        "kiosapi" => {
            let answer = clients
                .router_chat_with_model("kiosapi", model, messages, None, max_tokens)
                .await?;
            Ok(answer.text)
        }
        "sarashina" => sarashina_chat(clients, model, messages, max_tokens).await,
        _ => Err(AiFailure::Failed),
    }
}

/// reasoning_effort を送ってよい思考モデル（Python 版
/// `SARASHINA_THINKING_MODELS`。非思考モデルに送ると 400 になる）。
const SARASHINA_THINKING_MODELS: [&str; 1] = ["sarashina3.2-mini-thinking"];
/// 思考モデルでは思考トークンも上限に含まれるため、Sarashina 思考経路の
/// 予算の下限として広げる（Python 版 `SARASHINA_MIN_COMPLETION_TOKENS`）。
const SARASHINA_MIN_COMPLETION_TOKENS: i64 = 4000;
/// 返信速度優先で思考レベルは low に固定（Python 版 `SARASHINA_REASONING_EFFORT`）。
const SARASHINA_REASONING_EFFORT: &str = "low";

/// Sarashina Chat Completions（Python 版 `_sarashina_chat_stream` の
/// 非ストリーミング版）。429 のときは次のキーへ回す。
async fn sarashina_chat(
    clients: &AiClients,
    model: &str,
    messages: &[AiJson],
    max_tokens: i64,
) -> Result<String, AiFailure> {
    use crate::logic::general::ai::sarashina;
    let keys = sarashina::api_keys(&real_env);
    if keys.is_empty() {
        return Err(AiFailure::Failed);
    }
    let base = sarashina::base_url(&real_env);
    let mut payload = serde_json::json!({
    "model": model,
    "messages": messages.iter().map(crate::features::general::ai_client::to_serde).collect::<Vec<_>>(),
    "stream": false,
    "max_completion_tokens": max_tokens,
    });
    if SARASHINA_THINKING_MODELS.contains(&model) {
        let budget = max_tokens.max(SARASHINA_MIN_COMPLETION_TOKENS);
        payload["max_completion_tokens"] = serde_json::json!(budget);
        payload["reasoning_effort"] = serde_json::json!(SARASHINA_REASONING_EFFORT);
    }
    for key in &keys {
        let request = HttpRequest::post_json(format!("{base}/chat/completions"), &payload)
            .with_header("Authorization", format!("Bearer {key}"))
            .timeout(Duration::from_secs(120));
        let response = clients
            .transport_request(request)
            .await
            .map_err(|_| AiFailure::Failed)?;
        if response.status == 429 {
            continue;
        }
        if response.status >= 400 {
            return Err(AiFailure::Failed);
        }
        let parsed = response.json().ok_or(AiFailure::Failed)?;
        let content = parsed
            .get("choices")
            .and_then(|choices| choices.as_array())
            .and_then(|items| items.first())
            .and_then(|choice| choice.get("message"))
            .and_then(|message| message.get("content"))
            .and_then(|content| content.as_str())
            .map(|text| text.trim().to_string());
        return content.ok_or(AiFailure::Failed);
    }
    Err(AiFailure::Failed)
}

/// リンク本文の取得（Python 版 ai_context.fetch_links の簡易版）。
async fn fetch_links(clients: &AiClients, urls: &[String]) -> Vec<luna::LinkInfo> {
    let mut links = Vec::new();
    for url in urls {
        let mut info = luna::LinkInfo {
            url: url.clone(),
            final_url: None,
            title: None,
            text: String::new(),
            error: None,
        };
        if let Err(message) = ai_context::check_url(url) {
            info.error = Some(message);
            links.push(info);
            continue;
        }
        let request = HttpRequest::get(url.clone()).timeout(Duration::from_secs(15));
        match clients.transport_request(request).await {
            Ok(response) if response.status < 400 => {
                let body = response.text();
                let content_type = response.header("Content-Type").unwrap_or("").to_lowercase();
                if content_type.contains("html") {
                    info.title = extract_html_title(&body);
                    info.text = truncate_chars(&strip_html(&body), 4000);
                } else {
                    info.text = truncate_chars(body.trim(), 4000);
                }
            }
            Ok(response) => {
                info.error = Some(format!("HTTP {}", response.status));
            }
            Err(error) => {
                info.error = Some(error.message);
            }
        }
        links.push(info);
    }
    links
}

fn extract_html_title(html: &str) -> Option<String> {
    let lower = html.to_lowercase();
    let start = lower.find("<title>")? + "<title>".len();
    let end = lower[start..].find("</title>")? + start;
    let title = html[start..end].trim();
    if title.is_empty() {
        None
    } else {
        Some(title.to_string())
    }
}

/// タグ除去の簡易テキスト化（script/style の中身は落とす）。
fn strip_html(html: &str) -> String {
    let mut out = String::new();
    let chars = html.chars();
    let mut in_tag = false;
    let mut tag_name = String::new();
    let mut skip_depth = 0usize;
    for c in chars {
        if in_tag {
            if c == '>' {
                in_tag = false;
                let name = tag_name.trim().to_lowercase();
                if name == "script" || name == "style" {
                    skip_depth += 1;
                } else if name == "/script" || name == "/style" {
                    skip_depth = skip_depth.saturating_sub(1);
                }
                tag_name.clear();
            } else {
                tag_name.push(c);
            }
            continue;
        }
        if c == '<' {
            in_tag = true;
            continue;
        }
        if skip_depth == 0 {
            out.push(c);
        }
    }
    out.split_whitespace().collect::<Vec<_>>().join(" ")
}

// ---------------------------------------------------------------------
// Webhook 送信
// ---------------------------------------------------------------------

/// カスタムアイコンのバイト列解決（Python 版 `_resolve_avatar_bytes`）。
/// 同梱アイコンは AGOBOT に未配置のため、URL が引けない場合は None。
async fn resolve_avatar_bytes(
    wctx: &WorkerCtx,
    persona: &luna::EffectivePersona,
) -> Option<Vec<u8>> {
    let url = persona.icon_url.as_ref()?;
    {
        let cache = wctx.luna.icon_cache.lock().unwrap();
        if let Some(cached) = cache.get(url) {
            return cached.clone();
        }
    }
    let fetched = match wctx.clients.download_bytes(url).await {
        Ok(data) if !data.is_empty() && data.len() <= 2 * 1024 * 1024 => Some(data),
        _ => {
            tracing::warn!("Luna AI: カスタムアイコンを取得できませんでした: {url}");
            None
        }
    };
    wctx.luna
        .icon_cache
        .lock()
        .unwrap()
        .insert(url.clone(), fetched.clone());
    fetched
}

/// Webhook を名前で引く／無ければ作る（Python 版 `_get_or_create_webhook`）。
async fn get_or_create_webhook(
    wctx: &WorkerCtx,
    parent_id: ChannelId,
    avatar: Option<&[u8]>,
) -> Result<Webhook, String> {
    {
        let cache = wctx.luna.webhooks.lock().unwrap();
        if let Some(webhook) = cache.get(&(parent_id.get())) {
            return Ok(webhook.clone());
        }
    }
    let webhooks = parent_id
        .webhooks(&wctx.http)
        .await
        .map_err(|error| error.to_string())?;
    let mut webhook = webhooks
        .into_iter()
        .find(|candidate| candidate.name.as_deref() == Some(luna::WEBHOOK_NAME));
    if let Some(found) = &mut webhook {
        if found.avatar.is_none() {
            if let Some(bytes) = avatar {
                let attachment = CreateAttachment::bytes(bytes.to_vec(), "avatar.png");
                let _ = found
                    .edit(&wctx.http, EditWebhook::new().avatar(&attachment))
                    .await;
            }
        }
    }
    let webhook = match webhook {
        Some(webhook) => webhook,
        None => {
            let mut builder = CreateWebhook::new(luna::WEBHOOK_NAME);
            let attachment;
            if let Some(bytes) = avatar {
                attachment = CreateAttachment::bytes(bytes.to_vec(), "avatar.png");
                builder = builder.avatar(&attachment);
            }
            parent_id
                .create_webhook(&wctx.http, builder)
                .await
                .map_err(|error| error.to_string())?
        }
    };
    wctx.luna
        .webhooks
        .lock()
        .unwrap()
        .insert(parent_id.get(), webhook.clone());
    Ok(webhook)
}

/// 返信を Webhook で送る（Python 版 `_send_reply`）。
async fn send_reply(
    wctx: &WorkerCtx,
    runtime: &Arc<LunaRuntime>,
    text: &str,
    persona: &luna::EffectivePersona,
    avatar: Option<Vec<u8>>,
) -> Result<(), String> {
    let channel_id = ChannelId::new(runtime.channel_id);
    let channel = channel_id
        .to_channel(&wctx.http)
        .await
        .map_err(|error| error.to_string())?;
    let guild_channel = channel
        .guild()
        .ok_or("テキストチャンネルを取得できませんでした。")?;
    let (parent_id, thread_id) = match guild_channel.kind {
        ChannelType::PublicThread | ChannelType::PrivateThread | ChannelType::NewsThread => {
            let parent = guild_channel
                .parent_id
                .ok_or("Webhookの親テキストチャンネルを取得できませんでした。")?;
            (parent, Some(channel_id))
        }
        _ => (channel_id, None),
    };
    let mut webhook = get_or_create_webhook(wctx, parent_id, avatar.as_deref()).await?;
    let icon_url = persona
        .icon_url
        .clone()
        .or_else(|| real_env("LUNA_AI_ICON_URL").filter(|value| !value.trim().is_empty()));
    let parts = luna::split_response(&luna::sanitize_output(text), luna::MAX_SEND_PARTS, 2000);
    for (index, part) in parts.iter().enumerate() {
        if index > 0 {
            tokio::time::sleep(Duration::from_secs_f64(SEND_INTERVAL_SECONDS)).await;
        }
        let mut builder = serenity::ExecuteWebhook::new()
            .content(part)
            .username(persona.name.clone())
            .allowed_mentions(CreateAllowedMentions::new());
        if let Some(url) = &icon_url {
            builder = builder.avatar_url(url.clone());
        }
        if let Some(thread) = thread_id {
            builder = builder.in_thread(thread);
        }
        match webhook.execute(&wctx.http, true, builder.clone()).await {
            Ok(_) => {}
            Err(error) if super::is_not_found(&error) => {
                // Webhook が消されていたら取り直して1回だけ再送する。
                wctx.luna.webhooks.lock().unwrap().remove(&parent_id.get());
                webhook = get_or_create_webhook(wctx, parent_id, avatar.as_deref()).await?;
                webhook
                    .execute(&wctx.http, true, builder)
                    .await
                    .map_err(|error| error.to_string())?;
            }
            Err(error) => return Err(error.to_string()),
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// パネルからのリセット（settings.rs が呼ぶ）
// ---------------------------------------------------------------------

/// 人格の記憶ドキュメントだけを消す（Python 版 `clear_persona_memory`）。
pub async fn clear_persona_memory(data: &Data, guild_id: i64) {
    let raw = data.guild_settings.get_section(guild_id, luna::KEY);
    let custom = raw.get("custom").cloned().unwrap_or(AssistJson::Null);
    let key = luna::persona_key(&custom);
    data.assist.luna.delete_memory(guild_id, &key).await;
}

/// 会話リセット: 部屋のターンと現在の人格の記憶を消す
/// （Python 版 `reset_conversation`）。
pub async fn reset_conversation(data: &Data, guild_id: i64, channel_id: i64) {
    data.assist.luna.reset_runtime(channel_id as u64);
    data.assist.luna.clear_turns(channel_id).await;
    clear_persona_memory(data, guild_id).await;
}

// ---------------------------------------------------------------------
// RAG コーパス
// ---------------------------------------------------------------------

/// RAG コーパス（Python 版 `build_rag_corpus` のガイド＋体系分）。
fn rag_corpus() -> &'static Vec<AssistJson> {
    static CORPUS: OnceLock<Vec<AssistJson>> = OnceLock::new();
    CORPUS.get_or_init(|| {
        let mut chunks: Vec<AssistJson> = Vec::new();
        for guide in crate::features::game::hub_guides::GAME_GUIDES {
            if !guide.summary.is_empty() {
                chunks.push(assist_obj(vec![
                    ("title", AssistJson::Str(guide.name.to_string())),
                    (
                        "text",
                        AssistJson::Str(format!(
                            "{}: {}（人数: {} / 所要時間: {}）",
                            guide.name, guide.summary, guide.players, guide.duration
                        )),
                    ),
                    (
                        "keys",
                        AssistJson::Arr(vec![
                            AssistJson::Str(guide.name.to_string()),
                            AssistJson::Str(guide.id.to_string()),
                        ]),
                    ),
                    ("source", AssistJson::Str("guide".to_string())),
                ]));
            }
            for (heading, body) in split_sections(guide.guide) {
                chunks.push(assist_obj(vec![
                    (
                        "title",
                        AssistJson::Str(format!("{}｜{}", guide.name, heading)),
                    ),
                    (
                        "text",
                        AssistJson::Str(format!("{}の{}\n{}", guide.name, heading, body)),
                    ),
                    (
                        "keys",
                        AssistJson::Arr(vec![
                            AssistJson::Str(guide.name.to_string()),
                            AssistJson::Str(guide.id.to_string()),
                        ]),
                    ),
                    ("source", AssistJson::Str("guide".to_string())),
                ]));
            }
        }
        chunks.push(assist_obj(vec![
            ("title", AssistJson::Str("コマンド体系".to_string())),
            ("text", AssistJson::Str(COMMAND_SYSTEM_TEXT.to_string())),
            (
                "keys",
                AssistJson::Arr(
                    [
                        "/general",
                        "/vc",
                        "/game",
                        "/support",
                        "/help",
                        "/quick",
                        "コマンド",
                    ]
                    .iter()
                    .map(|key| AssistJson::Str(key.to_string()))
                    .collect(),
                ),
            ),
            ("source", AssistJson::Str("system".to_string())),
        ]));
        chunks
    })
}

/// ガイド文を節に割る（Python 版 `_split_sections`）。
fn split_sections(guide: &str) -> Vec<(String, String)> {
    let mut sections: Vec<(String, String)> = Vec::new();
    let mut heading = "概要".to_string();
    let mut body: Vec<&str> = Vec::new();
    for line in guide.lines() {
        if let Some(rest) = line.strip_prefix("## ") {
            if !body.is_empty() {
                sections.push((heading.clone(), body.join("\n").trim().to_string()));
            }
            heading = {
                let trimmed = rest.trim();
                if trimmed.is_empty() {
                    "概要".to_string()
                } else {
                    trimmed.to_string()
                }
            };
            body = Vec::new();
        } else {
            body.push(line);
        }
    }
    if !body.is_empty() {
        sections.push((heading, body.join("\n").trim().to_string()));
    }
    sections
        .into_iter()
        .filter(|(_, text)| !text.is_empty())
        .collect()
}

/// ai 側 Json から server_assist 側 Json へ（serde 経由）。
fn ai_to_assist(value: &AiJson) -> AssistJson {
    let serde_value = crate::features::general::ai_client::to_serde(value);
    serde_to_assist(&serde_value)
}

fn serde_to_assist(value: &serde_json::Value) -> AssistJson {
    match value {
        serde_json::Value::Null => AssistJson::Null,
        serde_json::Value::Bool(b) => AssistJson::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                AssistJson::Int(i)
            } else {
                AssistJson::Num(n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(s) => AssistJson::Str(s.clone()),
        serde_json::Value::Array(items) => {
            AssistJson::Arr(items.iter().map(serde_to_assist).collect())
        }
        serde_json::Value::Object(map) => AssistJson::Obj(
            map.iter()
                .map(|(key, value)| (key.clone(), serde_to_assist(value)))
                .collect(),
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn code_fence_stripping() {
        assert_eq!(strip_code_fence("```markdown\n記憶本文\n```"), "記憶本文");
        assert_eq!(strip_code_fence("```\n記憶本文\n```"), "記憶本文");
        assert_eq!(strip_code_fence("そのまま"), "そのまま");
        assert_eq!(strip_code_fence(" \n"), "");
    }

    #[test]
    fn sections_split_like_python() {
        let guide = "導入\n## ルール\n本文1\n本文2\n## その他\n別本文";
        let sections = split_sections(guide);
        assert_eq!(
            sections,
            vec![
                ("概要".to_string(), "導入".to_string()),
                ("ルール".to_string(), "本文1\n本文2".to_string()),
                ("その他".to_string(), "別本文".to_string()),
            ]
        );
        assert!(split_sections("").is_empty());
    }

    #[test]
    fn corpus_has_system_chunk() {
        let corpus = rag_corpus();
        assert!(corpus
            .iter()
            .any(|chunk| chunk.get("title") == Some(&AssistJson::Str("コマンド体系".to_string()))));
        assert!(corpus.len() > 10);
    }

    #[test]
    fn html_stripping() {
        assert_eq!(strip_html("<p>hello <b>world</b></p>"), "hello world");
        assert_eq!(strip_html("<script>var x = 1;</script>本文"), "本文");
        assert_eq!(
            extract_html_title("<title> 例 </title>").as_deref(),
            Some("例")
        );
    }
}
