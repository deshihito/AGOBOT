//! フラッシュ暗算の Discord 配線。
//! 元: core/game/flash/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 個数・間隔・桁数を入れるモーダルを出す。ここでは `/flash`
//! スラッシュコマンドから同じモーダルを出す。開始メッセージを編集して
//! 数字を1つずつ表示し、終了後は本人がチャットに数字で回答するのを
//! 30秒待つ（受付は main.rs の Message イベントから handle_message）。
//! 結果は設定別の記録（game_records）つきで表示する。

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use rand::SeedableRng;
use serenity::{
    CreateActionRow, CreateEmbed, CreateInputText, CreateInteractionResponse, CreateMessage,
    CreateModal, InputTextStyle,
};

use crate::features::{Context, Data, Error};
use crate::logic::game::flash::{
    generate, is_answer_text, judge_answer, parse_params, validate, FlashParams,
    ANSWER_TIMEOUT_SECONDS, INVALID_PARAMS_MESSAGE, PARSE_ERROR_MESSAGE, START_DELAY_SECONDS,
};
use crate::logic::game::hub::records::format_flash_line;

use super::party::modal_field;

pub const GAME_ID: &str = "flash";
/// モーダル送信を待つ上限（Python 版 Modal の timeout なし相当の配慮）。
const MODAL_WAIT_SECONDS: u64 = 300;
/// 回答待ちのポーリング間隔（ミリ秒）。
const POLL_MS: u64 = 250;

/// 回答待ちセッション（チャンネル ID -> 共有スロット）。
/// main.rs の Message ハンドラが judge 結果を書き込み、進行側が読む。
pub struct FlashSession {
    pub owner_id: u64,
    pub total: i64,
    pub result: Arc<Mutex<Option<bool>>>,
}

/// Python の float 文字列化（1.0 -> "1.0"、1.5 -> "1.5"）。
pub fn fmt_interval(interval: f64) -> String {
    if interval == interval.trunc() && interval.is_finite() {
        format!("{interval:.1}")
    } else {
        format!("{interval}")
    }
}

/// 結果文（Python 版 play の分岐）。
pub fn result_text(correct: Option<bool>, total: i64, line: &str) -> String {
    match correct {
        Some(true) => format!("正解です！おめでとうございます！ (答え: {total}){line}"),
        Some(false) => format!("不正解です...。正解は **{total}** でした。{line}"),
        None => format!("時間切れです。正解は **{total}** でした。{line}"),
    }
}

/// 記録行（元: _record_line）。`\n` + 記録行を返す。
fn record_line(data: &Data, user_id: u64, params: &FlashParams, correct: bool) -> String {
    let recorded = data.game_records.lock().unwrap().record_flash(
        user_id as i64,
        params.count,
        params.digits,
        params.interval,
        correct,
    );
    format!(
        "\n{}",
        format_flash_line(
            &recorded.entry,
            recorded.best_updated,
            params.count,
            params.digits,
            params.interval
        )
    )
}

/// フラッシュ暗算を進行します（元: FlashMentalArithmetic.start_recruit）
#[poise::command(slash_command, rename = "flash")]
pub async fn flash(ctx: Context<'_>) -> Result<(), Error> {
    let poise::Context::Application(app_ctx) = ctx else {
        return Ok(());
    };
    let http = app_ctx.serenity_context;
    let shard = http.shard.clone();
    let author = app_ctx.interaction.user.id;
    let author_id = author.get();
    let channel_id = app_ctx.interaction.channel_id;
    let modal = CreateModal::new("flash:modal", "フラッシュ暗算").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "数字の個数（1〜20）", "count")
                .value("5")
                .max_length(2),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(
                InputTextStyle::Short,
                "表示の間隔（秒、1.0以上）",
                "interval",
            )
            .value("1.0")
            .max_length(5),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "桁数（1〜6）", "digits")
                .value("1")
                .max_length(1),
        ),
    ]);
    app_ctx
        .interaction
        .create_response(http, CreateInteractionResponse::Modal(modal))
        .await?;
    let submit = serenity::collector::ModalInteractionCollector::new(&shard)
        .author_id(author)
        .timeout(Duration::from_secs(MODAL_WAIT_SECONDS))
        .filter(|i| i.data.custom_id == "flash:modal")
        .await;
    let Some(submit) = submit else {
        return Ok(());
    };
    let raw = (
        modal_field(&submit, "count"),
        modal_field(&submit, "interval"),
        modal_field(&submit, "digits"),
    );
    let Some(parsed) = parse_params(&raw.0, &raw.1, &raw.2) else {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    serenity::CreateInteractionResponseMessage::new()
                        .content(PARSE_ERROR_MESSAGE)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    };
    let (params, valid) = validate(parsed);
    if !valid {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    serenity::CreateInteractionResponseMessage::new()
                        .content(INVALID_PARAMS_MESSAGE)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    submit
        .create_response(
            http,
            CreateInteractionResponse::Message(
                serenity::CreateInteractionResponseMessage::new().embed(
                    CreateEmbed::new().description(format!(
                        "フラッシュ暗算を開始します。\n数字の個数: {}個 / 表示間隔: {}秒 / 桁数: {}桁\nまもなく開始します...",
                        params.count, fmt_interval(params.interval), params.digits
                    )),
                ),
            ),
        )
        .await?;

    let mut display = submit.get_response(http).await?;
    let (numbers, total) = {
        let mut rng = rand::rngs::StdRng::from_entropy();
        generate(&params, &mut rng)
    };
    // 回答受付の共有スロット（登録は表示が終わってから play_sequence 内で行う）。
    let slot = Arc::new(Mutex::new(None));
    let result = play_sequence(ctx, &mut display, &numbers, &params, slot.clone()).await;
    ctx.data()
        .flash_pending
        .lock()
        .unwrap()
        .remove(&channel_id.get());
    let correct = result;
    let line = record_line(ctx.data(), author_id, &params, correct.unwrap_or(false));
    channel_id
        .send_message(
            http,
            CreateMessage::new()
                .embed(CreateEmbed::new().description(result_text(correct, total, &line))),
        )
        .await?;
    Ok(())
}

/// 数字を1つずつ表示し、回答を待つ。戻り値は正解なら Some(true)、
/// 不正解なら Some(false)、時間切れなら None。
async fn play_sequence(
    ctx: Context<'_>,
    display: &mut serenity::Message,
    numbers: &[i64],
    params: &FlashParams,
    slot: Arc<Mutex<Option<bool>>>,
) -> Option<bool> {
    let http = ctx.serenity_context();
    tokio::time::sleep(Duration::from_secs_f64(START_DELAY_SECONDS)).await;
    for number in numbers {
        let _ = display
            .edit(
                http,
                serenity::EditMessage::new()
                    .embed(CreateEmbed::new().description(format!("# {number}"))),
            )
            .await;
        tokio::time::sleep(Duration::from_secs_f64(params.interval)).await;
    }
    let _ = display
        .edit(
            http,
            serenity::EditMessage::new()
                .embed(CreateEmbed::new().description("終了！答えをチャットに送信してください。")),
        )
        .await;
    // 回答受付を登録する（main.rs の Message ハンドラが拾う）。
    {
        let mut pending = ctx.data().flash_pending.lock().unwrap();
        pending.insert(
            display.channel_id.get(),
            FlashSession {
                owner_id: ctx.author().id.get(),
                total: numbers.iter().sum(),
                result: slot.clone(),
            },
        );
    }
    let polls = (ANSWER_TIMEOUT_SECONDS * 1000.0 / POLL_MS as f64) as u64;
    for _ in 0..polls {
        if let Some(result) = *slot.lock().unwrap() {
            return Some(result);
        }
        tokio::time::sleep(Duration::from_millis(POLL_MS)).await;
    }
    *slot.lock().unwrap()
}

/// チャット回答の受付（元: play 内の wait_for("message") チェック）。
/// main.rs の Message イベントから呼ばれる。
pub async fn handle_message(
    ctx: &serenity::Context,
    msg: &serenity::Message,
    data: &Data,
) -> Result<(), Error> {
    let _ = ctx;
    if !is_answer_text(&msg.content) {
        return Ok(());
    }
    let pending = data.flash_pending.lock().unwrap();
    let Some(session) = pending.get(&msg.channel_id.get()) else {
        return Ok(());
    };
    if session.owner_id != msg.author.id.get() {
        return Ok(());
    }
    if let Some(judged) = judge_answer(&msg.content, session.total) {
        let mut slot = session.result.lock().unwrap();
        if slot.is_none() {
            *slot = Some(judged);
        }
    }
    Ok(())
}

/// Data 側の型エイリアス（features/mod.rs から参照する）。
pub type FlashPending = Mutex<HashMap<u64, FlashSession>>;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn result_text_variants() {
        assert_eq!(
            result_text(Some(true), 42, "\nline"),
            "正解です！おめでとうございます！ (答え: 42)\nline"
        );
        assert_eq!(
            result_text(Some(false), 42, ""),
            "不正解です...。正解は **42** でした。"
        );
        assert_eq!(
            result_text(None, 42, ""),
            "時間切れです。正解は **42** でした。"
        );
    }
}
