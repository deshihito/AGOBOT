//! JudgeComment の配線（リプライ＋Bot メンションで文章を評価）。
//! 元: src/core/general/judge_comment/cog.py（JudgeCommentCog.on_message）。
//!
//! main.rs の MessageCreate から呼ばれる。条件は Python 版どおり:
//! Bot 以外の発言で、リプライであり、Bot へのメンションを含み、
//! 本文に評価軸（難解/知能/キチガイ/大喜利）のいずれかを含むこと。
//! 評価は d1-omni（DEFAULT_D1_ENDPOINT）へ POST する。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::Message;

use crate::features::Data;
use crate::logic::general::d1_test::DEFAULT_D1_ENDPOINT;
use crate::logic::general::judge_comment as logic;
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};

/// メッセージイベントの入口。条件に合わなければ何もしない。
pub async fn handle_message(ctx: &serenity::Context, _data: &Data, msg: &Message) {
    if msg.author.bot {
        return;
    }
    let Some(reference) = &msg.message_reference else {
        return;
    };
    let Some(reference_id) = reference.message_id else {
        return;
    };
    let bot_id = ctx.cache.current_user().id;
    if !msg.mentions.iter().any(|user| user.id == bot_id) {
        return;
    }
    let Some(option) = logic::select_option(&msg.content) else {
        return;
    };
    let Ok(referenced) = msg.channel_id.message(ctx, reference_id).await else {
        return;
    };
    let target_text = referenced.content.clone();
    if target_text.is_empty() {
        let _ = msg.reply(ctx, logic::NO_TEXT_MESSAGE).await;
        return;
    }
    let payload: serde_json::Value =
        serde_json::from_str(&logic::build_payload(&target_text, option))
            .unwrap_or(serde_json::Value::Null);
    let request =
        HttpRequest::post_json(DEFAULT_D1_ENDPOINT, &payload).timeout(Duration::from_secs(10));
    let transport = ReqwestTransport;
    match transport.request(request).await {
        Ok(response) => {
            let score = response
                .json()
                .and_then(|value| value.get("answers")?.get("eval")?.get("score")?.as_f64());
            match logic::interpret_response(response.status, score) {
                Ok(points) => {
                    let _ = msg
                        .reply(ctx, logic::result_message(option.name, points))
                        .await;
                }
                Err(message) => {
                    let _ = msg.reply(ctx, message).await;
                }
            }
        }
        Err(_) => {
            let _ = msg.reply(ctx, logic::COMMS_ERROR_MESSAGE).await;
        }
    }
}
