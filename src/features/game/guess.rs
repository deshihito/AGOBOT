//! 数字当ての Discord 配線。
//! 元: core/game/guess/cog.py
//!
//! Python 版は /game ハブから `start_recruit(interaction)` が呼ばれ、
//! 賭け額と数字を入れるモーダル（GuessModal）を出す。ここでは
//! `/guess` スラッシュコマンドから同じモーダルを出す。
//! 勝ちは賭け額の 2.8 倍、負けは 1.5 倍を残高へ反映する（計算は
//! logic::game::guess）。結果は通算成績（game_records）つきで表示する。
//!
//! TODO(実バックエンド):
//! - 残高の実ストアは Supabase `users` テーブル（config.db_api）。
//!   現在は features::game::wallet::LocalWallet で代替し、guess 専用の
//!   CAS 反映（_apply_delta 相当）もそちらに置いた。
//! - 取引履歴（transaction_history）への記録は DB 配線時に追加する。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ActionRowComponent, ComponentInteraction, CreateActionRow, CreateEmbed, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateModal, InputTextStyle,
    ModalInteraction,
};

use crate::features::{Context, Data, Error};
use crate::logic::game::guess::{
    max_bet, max_loss, resolve_guess, LOSS_MULTIPLIER, WIN_MULTIPLIER,
};
use crate::logic::game::hub::records::format_guess_stats;
use crate::logic::general::wallet::{fmt_signed_thousands, fmt_thousands};

pub const GAME_ID: &str = "guess";
/// モーダル送信を待つ上限（Python 版 Modal の timeout なし相当の配慮）。
const MODAL_WAIT_SECONDS: u64 = 300;

/// モーダル入力のパース（Python 版 int(str.strip())）。
/// 全角数字は Python の int() が受けるため半角へ寄せてから読む。
pub fn parse_modal_inputs(bet: &str, choice: &str) -> Option<(i64, i64)> {
    Some((parse_py_int(bet)?, parse_py_int(choice)?))
}

fn parse_py_int(text: &str) -> Option<i64> {
    let normalized: String = text
        .trim()
        .chars()
        .map(|c| match c {
            '０'..='９' => char::from_u32(c as u32 - '０' as u32 + '0' as u32).unwrap_or(c),
            _ => c,
        })
        .collect();
    normalized.parse::<i64>().ok()
}

/// 結果パネルの本文（Python 版 play の lines 組み立て）。
pub fn result_text(
    choice: i64,
    answer: i64,
    won: bool,
    actual_delta: i64,
    new_balance: i64,
    stats_line: Option<&str>,
) -> String {
    let mut lines = vec![
        format!("選択した数字: **{choice}**"),
        format!("正解の数字: **{answer}**"),
        String::new(),
        if won {
            "正解です。".to_string()
        } else {
            "不正解です。".to_string()
        },
        format!(
            "結果: {} | 変動 **{} ago**",
            if won { "勝ち" } else { "負け" },
            fmt_signed_thousands(actual_delta)
        ),
        format!("残高: **{} ago**", fmt_thousands(new_balance)),
    ];
    if let Some(stats) = stats_line {
        lines.push(String::new());
        lines.push("あなたの通算成績:".to_string());
        lines.push(stats.to_string());
    }
    lines.push(format!(
        "（勝利時は賭け額の{WIN_MULTIPLIER}倍、敗北時は{LOSS_MULTIPLIER}倍を反映）"
    ));
    lines.join("\n")
}

/// 数字当てのフォームを出します（元: Guess.start_recruit）
#[poise::command(slash_command, rename = "guess")]
pub async fn guess(ctx: Context<'_>) -> Result<(), Error> {
    let poise::Context::Application(app_ctx) = ctx else {
        return Ok(());
    };
    let http = app_ctx.serenity_context;
    let shard = http.shard.clone();
    let author_id = app_ctx.interaction.user.id;
    app_ctx
        .interaction
        .create_response(http, CreateInteractionResponse::Modal(guess_modal()))
        .await?;

    let submit = serenity::collector::ModalInteractionCollector::new(&shard)
        .author_id(author_id)
        .timeout(Duration::from_secs(MODAL_WAIT_SECONDS))
        .filter(|i| i.data.custom_id == "guess:modal")
        .await;
    let Some(submit) = submit else {
        return Ok(());
    };
    let (bet_raw, choice_raw) = modal_values(&submit);
    let Some((bet, choice)) = parse_modal_inputs(&bet_raw, &choice_raw) else {
        respond_ephemeral(
            http,
            &submit,
            "賭け額と数字は半角の整数で入力してください。",
        )
        .await?;
        return Ok(());
    };
    play(http, &submit, app_ctx.data(), bet, choice).await
}

/// 数字当ての入力モーダル（Python 版 GuessModal）。
fn guess_modal() -> CreateModal {
    CreateModal::new("guess:modal", "数字当て").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "賭け額（1以上の整数）", "bet")
                .max_length(12),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "数字（1・2・3 のどれか）", "choice")
                .max_length(1),
        ),
    ])
}

/// ハブの「募集する」からの開始（モーダルはボタンの応答で開く）。
pub async fn start_from_hub(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    data: &Data,
) -> Result<(), Error> {
    let shard = http.shard.clone();
    let author_id = interaction.user.id;
    interaction
        .create_response(http, CreateInteractionResponse::Modal(guess_modal()))
        .await?;
    let submit = serenity::collector::ModalInteractionCollector::new(&shard)
        .author_id(author_id)
        .timeout(Duration::from_secs(MODAL_WAIT_SECONDS))
        .filter(|i| i.data.custom_id == "guess:modal")
        .await;
    let Some(submit) = submit else {
        return Ok(());
    };
    let (bet_raw, choice_raw) = modal_values(&submit);
    let Some((bet, choice)) = parse_modal_inputs(&bet_raw, &choice_raw) else {
        respond_ephemeral(
            http,
            &submit,
            "賭け額と数字は半角の整数で入力してください。",
        )
        .await?;
        return Ok(());
    };
    play(http, &submit, data, bet, choice).await
}

/// モーダルの送信値（custom_id "bet" / "choice"）を取り出す。
fn modal_values(submit: &ModalInteraction) -> (String, String) {
    let mut bet = String::new();
    let mut choice = String::new();
    for row in &submit.data.components {
        for component in &row.components {
            if let ActionRowComponent::InputText(input) = component {
                match input.custom_id.as_str() {
                    "bet" => bet = input.value.clone().unwrap_or_default(),
                    "choice" => choice = input.value.clone().unwrap_or_default(),
                    _ => {}
                }
            }
        }
    }
    (bet, choice)
}

/// モーダル送信への ephemeral 応答。
async fn respond_ephemeral(
    http: &serenity::Context,
    interaction: &ModalInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(content)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// 数字当て本体（元: Guess.play）。
async fn play(
    http: &serenity::Context,
    interaction: &ModalInteraction,
    data: &Data,
    bet: i64,
    choice: i64,
) -> Result<(), Error> {
    let user_id = interaction.user.id.get();
    if bet <= 0 {
        return respond_ephemeral(http, interaction, "賭け額は1以上で指定してください。").await;
    }
    if !(1..=3).contains(&choice) {
        return respond_ephemeral(http, interaction, "数字は1・2・3から選んでください。").await;
    }
    let balance = data.wallet.get_or_create_balance(user_id);
    // ゲームを始める前に、負けても残高が足りるかを確かめる。
    if balance <= 0 {
        return respond_ephemeral(
            http,
            interaction,
            &format!(
                "残高が {} ago のため、賭けられません。",
                fmt_thousands(balance)
            ),
        )
        .await;
    }
    if bet > balance || max_loss(bet) > balance {
        return respond_ephemeral(
            http,
            interaction,
            &format!(
                "残高が足りません。負けると賭け額の{LOSS_MULTIPLIER}倍が引かれるため、現在の残高 {} ago で賭けられるのは {} ago までです。",
                fmt_thousands(balance),
                fmt_thousands(max_bet(balance))
            ),
        )
        .await;
    }

    let answer = {
        let mut rng = rand::thread_rng();
        rand::Rng::gen_range(&mut rng, 1..=3_i64)
    };
    let (won, delta) = match resolve_guess(bet, choice, answer) {
        Ok(pair) => pair,
        Err(_) => return Ok(()), // 検証済みのため到達しない
    };
    let Some((actual_delta, new_balance)) = data.wallet.apply_guess_delta(user_id, delta) else {
        // 結果は残高に反映していないので、このゲームはなかったことになる。
        return respond_ephemeral(
            http,
            interaction,
            "残高を更新できなかったため、このゲームは無効になりました。時間を置いて再度お試しください。",
        )
        .await;
    };

    let stats_line = {
        let mut records = data.game_records.lock().unwrap();
        let entry = records.record_guess(user_id as i64, bet, won, actual_delta);
        format_guess_stats(&entry)
    };
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new().embed(
                    CreateEmbed::new()
                        .title("数字当て | 結果")
                        .description(result_text(
                            choice,
                            answer,
                            won,
                            actual_delta,
                            new_balance,
                            Some(&stats_line),
                        )),
                ),
            ),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_inputs() {
        assert_eq!(parse_modal_inputs("100", "2"), Some((100, 2)));
        assert_eq!(parse_modal_inputs(" 100 ", " 3 "), Some((100, 3)));
        // Python の int() は全角数字も受ける。
        assert_eq!(parse_modal_inputs("１００", "２"), Some((100, 2)));
        assert_eq!(parse_modal_inputs("abc", "2"), None);
        assert_eq!(parse_modal_inputs("10.5", "2"), None);
        assert_eq!(parse_modal_inputs("", "2"), None);
        assert_eq!(parse_modal_inputs("-50", "1"), Some((-50, 1)));
    }

    #[test]
    fn result_text_win_and_loss() {
        let text = result_text(2, 2, true, 280, 1280, Some("通算 1勝0敗"));
        assert!(text.contains("選択した数字: **2**"));
        assert!(text.contains("正解の数字: **2**"));
        assert!(text.contains("正解です。"));
        assert!(text.contains("結果: 勝ち | 変動 **+280 ago**"));
        assert!(text.contains("残高: **1,280 ago**"));
        assert!(text.contains("あなたの通算成績:\n通算 1勝0敗"));
        assert!(text.ends_with("（勝利時は賭け額の2.8倍、敗北時は1.5倍を反映）"));

        let text = result_text(1, 3, false, -150, 850, None);
        assert!(text.contains("不正解です。"));
        assert!(text.contains("結果: 負け | 変動 **-150 ago**"));
        assert!(!text.contains("通算成績"));
    }
}
