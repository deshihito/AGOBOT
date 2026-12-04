//! チャンネルのムード分析の Discord 配線。
//! 元: core/general/mood/cog.py
//!
//! Python 版はプレフィックスコマンド `!mood`。そのチャンネルの過去21日・
//! 最大1000件の発言を集め、Groq（llama-3.3-70b-versatile）に要約させる。
//!
//! Groq 呼び出しはバッチ AY で `shared/http` 基盤の上に接続済み
//! （groq SDK の Chat Completions を HTTP で直接呼ぶ）。失敗時は
//! Python 版の例外時と同じ ERROR_MESSAGE を返す。

use poise::serenity_prelude as serenity;
use serenity::{GetMessages, MessageId};

use crate::features::general::ai_client::AiClients;
use crate::features::{Context, Error};
use crate::logic::general::mood::{
    build_prompt, chunk_response, collect_targets, ERROR_MESSAGE, HISTORY_DAYS, HISTORY_LIMIT,
    NO_MESSAGES_MESSAGE, START_MESSAGE,
};

/// Discord のスノーフレーク epoch（ミリ秒）。
const DISCORD_EPOCH_MS: u64 = 1_420_070_400_000;

/// 指定ミリ秒時点を表すスノーフレーク（その時刻以降の最小 ID）。
pub fn snowflake_at_ms(ms: u64) -> u64 {
    ms.saturating_sub(DISCORD_EPOCH_MS) << 22
}

/// 現在時刻から `days` 日前を指す MessageId（履歴の `after` 指定用）。
fn message_id_days_ago(days: u32) -> MessageId {
    let now_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);
    let then_ms = now_ms.saturating_sub(days as u64 * 86_400_000);
    MessageId::new(snowflake_at_ms(then_ms))
}

/// 分析本体（Python 版の Groq chat.completions.create）。
/// キー未設定・通信失敗・応答不正は None（= エラー扱い）。
async fn analyze(clients: &AiClients, prompt: &str) -> Option<String> {
    clients.groq_chat(prompt).await
}

/// チャンネルの発言履歴を新しい順に最大 HISTORY_LIMIT 件まで集める。
/// Discord の履歴 API は1回100件までのためページングする
/// （Python 版 discord.py の history は自動でページングする）。
async fn fetch_history(ctx: Context<'_>, after: MessageId) -> Result<Vec<(bool, String)>, Error> {
    let channel_id = ctx.channel_id();
    let http = ctx.serenity_context();
    let mut out: Vec<(bool, String)> = Vec::new();
    let mut before: Option<MessageId> = None;
    while out.len() < HISTORY_LIMIT {
        let mut builder = GetMessages::new().after(after).limit(100);
        if let Some(b) = before {
            builder = builder.before(b);
        }
        let page = channel_id.messages(http, builder).await?;
        if page.is_empty() {
            break;
        }
        before = page.last().map(|m| m.id);
        for message in page {
            out.push((message.author.bot, message.content));
            if out.len() >= HISTORY_LIMIT {
                break;
            }
        }
    }
    Ok(out)
}

/// チャンネルの過去3週間の雰囲気を分析します
#[poise::command(prefix_command, rename = "mood")]
pub async fn mood(ctx: Context<'_>) -> Result<(), Error> {
    ctx.say(START_MESSAGE).await?;

    let raw = fetch_history(ctx, message_id_days_ago(HISTORY_DAYS)).await?;
    let pairs: Vec<(bool, &str)> = raw
        .iter()
        .map(|(bot, content)| (*bot, content.as_str()))
        .collect();
    // Python 版は ctx.prefix（この Bot では "!"）で始まる発言を除外する
    let targets = collect_targets(pairs, "!");
    if targets.is_empty() {
        ctx.say(NO_MESSAGES_MESSAGE).await?;
        return Ok(());
    }

    let prompt = build_prompt(&targets);
    match analyze(&ctx.data().ai.clients, &prompt).await {
        Some(text) => {
            for chunk in chunk_response(&text) {
                ctx.say(chunk).await?;
            }
        }
        None => {
            ctx.say(ERROR_MESSAGE).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn snowflake_at_epoch_is_zero() {
        assert_eq!(snowflake_at_ms(DISCORD_EPOCH_MS), 0);
        assert_eq!(snowflake_at_ms(0), 0);
    }

    #[test]
    fn snowflake_grows_with_time() {
        let a = snowflake_at_ms(DISCORD_EPOCH_MS + 86_400_000);
        let b = snowflake_at_ms(DISCORD_EPOCH_MS + 2 * 86_400_000);
        assert!(a > 0 && b > a);
    }
}
