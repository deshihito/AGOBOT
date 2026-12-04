//! 「今北産業」の Discord 配線。
//! 元: src/core/general/imakita/cog.py（ImakitaSummaryCog）
//!
//! トリガー発言を見たら、そのチャンネルの直近履歴を集めて Groq
//! （モデルはロジック側 MODEL = "openai/gpt-oss-20b"）で要約し、
//! トリガー発言へ返信する。
//!
//! 既知の差分 / TODO:
//! - BOT fixer のコマンド制限（command_control.guard_message、
//!   アクション general:imakita）は、ロジック側 command_control の
//!   モード判定（mode_blocks）だけを配線した。レート制限と管理者
//!   バイパスは guard の配線待ち（omikuji.rs と同じ未配線領域）。
//! - クールダウンとチャンネル別ロックは原本では Cog インスタンスの
//!   dict。Data にフィールドが無いためプロセス内 static で保持する
//!   （whisper.rs と同方針。Data 化は親の統合時に判断）。
//! - AI 呼び出しは data.ai の実行層（AiClients の transport）を使い、
//!   Groq Chat Completions を MODEL 指定で直接叩く。ai_client の
//!   groq_chat はモデル固定（llama-3.3-70b-versatile）のため使わない。
//! - オプトアウト判定は共有 KV（optout_preferences）を都度開いて読む
//!   （原本 optout.is_opted_out）。

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{GetMessages, Message};

use super::ai_client::{from_serde, real_env};
use crate::features::{Data, Error};
use crate::logic::general::ai::{self as ai_logic, Json as AiJson};
use crate::logic::general::imakita as logic;
use crate::logic::general::optout::{self, RawFlag, FEATURE_IMAKITA, OPTOUT_NAMESPACE};
use crate::logic::support::command_control::{self, COMMAND_CONTROL_SECTION, IMAKITA_ACTION_ID};
use crate::logic::support::common::Json;
use crate::logic::support::localization::{normalize_locale, LANGUAGE_SECTION};
use crate::shared::http::HttpRequest;
use crate::shared::kv::KvStore;

/// チャンネル別状態（原本 _last_summary / _locks）。
struct ChannelState {
    last_summary: Mutex<HashMap<u64, f64>>,
    locks: Mutex<HashMap<u64, Arc<tokio::sync::Mutex<()>>>>,
}

fn channel_state() -> &'static ChannelState {
    static STATE: OnceLock<ChannelState> = OnceLock::new();
    STATE.get_or_init(|| ChannelState {
        last_summary: Mutex::new(HashMap::new()),
        locks: Mutex::new(HashMap::new()),
    })
}

fn channel_lock(channel_id: u64) -> Arc<tokio::sync::Mutex<()>> {
    channel_state()
        .locks
        .lock()
        .unwrap()
        .entry(channel_id)
        .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
        .clone()
}

/// そのギルドの localization 言語（原本 guild_locale）。
fn guild_locale(data: &Data, guild_id: i64) -> &'static str {
    let raw = data
        .guild_settings
        .get_raw_section(guild_id, LANGUAGE_SECTION);
    match raw.get("locale") {
        Some(Json::Str(text)) => normalize_locale(text),
        _ => normalize_locale(""),
    }
}

/// BOT fixer のモード制限で止められるか（レート/管理者は未配線）。
fn guard_blocks(data: &Data, guild_id: i64, action_id: &str) -> bool {
    let raw = data
        .guild_settings
        .get_raw_section(guild_id, COMMAND_CONTROL_SECTION);
    let settings = command_control::normalize_settings(&raw);
    command_control::mode_blocks(&settings, action_id)
}

/// ユーザーが feature をオプトアウトしているか（原本 optout.is_opted_out）。
fn opted_out(user_id: u64, feature: &str) -> bool {
    let store = KvStore::new(OPTOUT_NAMESPACE);
    let map = store.load_local();
    let Some(raw) = map.get(&user_id.to_string()) else {
        return false;
    };
    let flags: Vec<(String, RawFlag)> = match raw {
        Json::Obj(pairs) => pairs
            .iter()
            .map(|(key, value)| {
                let flag = match value {
                    Json::Bool(true) => RawFlag::True,
                    Json::Bool(false) => RawFlag::False,
                    _ => RawFlag::Other,
                };
                (key.clone(), flag)
            })
            .collect(),
        _ => Vec::new(),
    };
    optout::is_opted_out(Some(user_id as i64), feature, &flags)
}

/// トリガー発言へ返信する（原本 _reply。失敗はログのみ）。
async fn reply(ctx: &serenity::Context, message: &Message, text: &str) {
    if let Err(error) = message.reply(ctx, text).await {
        tracing::error!("今北産業 response could not be sent: {error}");
    }
}

/// Groq へ要約を依頼する（原本 client.chat.completions.create）。
/// キー未設定・失敗時は None。
async fn summarize(data: &Data, history: &str) -> Option<String> {
    let key = real_env("GROQ_API_KEY")
        .map(|value| value.trim().to_string())
        .unwrap_or_default();
    if key.is_empty() {
        tracing::warn!("今北産業 summary skipped: GROQ_API_KEY is not configured");
        return None;
    }
    let payload = ai_logic::obj(vec![
        ("model", AiJson::Str(logic::MODEL.to_string())),
        (
            "messages",
            AiJson::Arr(vec![
                ai_logic::obj(vec![
                    ("role", AiJson::Str("system".to_string())),
                    ("content", AiJson::Str(logic::SYSTEM_PROMPT.to_string())),
                ]),
                ai_logic::obj(vec![
                    ("role", AiJson::Str("user".to_string())),
                    ("content", AiJson::Str(logic::user_prompt(history))),
                ]),
            ]),
        ),
        ("max_completion_tokens", AiJson::Int(220)),
        ("reasoning_effort", AiJson::Str("low".to_string())),
    ]);
    let req = HttpRequest::post_json(
        "https://api.groq.com/openai/v1/chat/completions",
        &super::ai_client::to_serde(&payload),
    )
    .with_header("Authorization", format!("Bearer {key}"))
    .timeout(Duration::from_secs(20));
    let response = data.ai.clients.transport_request(req).await.ok()?;
    if response.status >= 400 {
        tracing::warn!(
            "今北産業 summary API request failed: model={} status={}",
            logic::MODEL,
            response.status
        );
        return None;
    }
    let data_json = from_serde(&response.json()?);
    crate::logic::general::ai::provider_router::extract_answer_text(&data_json).ok()
}

/// HTTP エラーが 403（Forbidden）か。
fn is_forbidden(error: &serenity::Error) -> bool {
    match error {
        serenity::Error::Http(http_error) => {
            matches!(http_error.status_code(), Some(code) if code.as_u16() == 403)
        }
        _ => false,
    }
}

/// Message フック（原本 ImakitaSummaryCog.on_message）。
/// main.rs の Message イベントから呼ぶ想定。
pub async fn handle_message(
    ctx: &serenity::Context,
    message: &Message,
    data: &Data,
) -> Result<(), Error> {
    if message.author.bot {
        return Ok(());
    }
    if !logic::is_trigger(&message.content) {
        return Ok(());
    }
    if let Some(guild_id) = message.guild_id {
        if guard_blocks(data, guild_id.get() as i64, IMAKITA_ACTION_ID) {
            return Ok(());
        }
        // 要約プロンプトと返信は日本語固定のため、日本語ギルドでのみ実行。
        if guild_locale(data, guild_id.get() as i64) != "ja" {
            return Ok(());
        }
    }
    let channel_id = message.channel_id.get();
    let lock = channel_lock(channel_id);
    // 原本はロック取得済みなら即 return（待たない）。
    let Ok(_guard) = lock.try_lock() else {
        return Ok(());
    };
    let now = data.monotonic_now();
    {
        let last = channel_state().last_summary.lock().unwrap();
        if !logic::cooldown_ready(last.get(&channel_id).copied(), now) {
            return Ok(());
        }
    }
    channel_state()
        .last_summary
        .lock()
        .unwrap()
        .insert(channel_id, now);

    // 履歴取得（新しい順、原本 history(limit=HISTORY_LIMIT)）。
    let fetched = message
        .channel_id
        .messages(ctx, GetMessages::new().limit(logic::HISTORY_LIMIT as u8))
        .await;
    let messages = match fetched {
        Ok(messages) => messages,
        Err(error) if is_forbidden(&error) => {
            tracing::warn!("今北産業 summary could not read channel history: channel={channel_id}");
            reply(ctx, message, logic::HISTORY_FORBIDDEN_MESSAGE).await;
            return Ok(());
        }
        Err(error) => {
            tracing::error!("今北産業 summary failed to retrieve channel history: {error}");
            reply(ctx, message, logic::FAILURE_MESSAGE).await;
            return Ok(());
        }
    };
    let items: Vec<logic::HistoryMessage> = messages
        .iter()
        .map(|item| logic::HistoryMessage {
            id: item.id.get(),
            author_bot: item.author.bot,
            opted_out: opted_out(item.author.id.get(), FEATURE_IMAKITA),
            content: item.content.clone(),
            author_label: item
                .member
                .as_ref()
                .and_then(|member| member.nick.clone())
                .unwrap_or_else(|| item.author.display_name().to_string()),
        })
        .collect();
    let collected = logic::collect_history(items.iter(), message.id.get());
    let Some(history) = logic::build_history_text(&collected) else {
        reply(ctx, message, logic::NO_HISTORY_MESSAGE).await;
        return Ok(());
    };
    match summarize(data, &history).await {
        Some(raw) => match logic::format_summary(&raw) {
            Some(response) => reply(ctx, message, &response).await,
            None => reply(ctx, message, logic::FAILURE_MESSAGE).await,
        },
        None => reply(ctx, message, logic::FAILURE_MESSAGE).await,
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn constants_match_logic() {
        assert_eq!(IMAKITA_ACTION_ID, "general:imakita");
        assert_eq!(logic::MODEL, "openai/gpt-oss-20b");
        assert!(logic::is_trigger("今北産業をお願い"));
        assert!(!logic::cooldown_ready(Some(100.0), 105.0));
        assert!(logic::cooldown_ready(Some(100.0), 110.0));
    }

    #[test]
    fn optout_missing_user_is_false() {
        // 未保存ユーザーは対象外にならない（原本の既定）。
        assert!(!opted_out(u64::MAX - 1, FEATURE_IMAKITA));
    }
}
