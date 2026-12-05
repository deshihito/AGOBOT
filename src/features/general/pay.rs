//! 送金配線（原本: src/core/general/wallet/cog.py の pay +
//! src/core/general/panel.py の PayModal / PayConfirmView）。
//!
//! 確認ビュー（ephemeral・本人のみ・180秒）で宛先と金額を確認してから
//! 送金する。送金本体は LocalWallet の CAS フォールバック経路
//! （原子送金 RPC は DB 依存のため未配線、TODO）。
//! 完了通知は coin_embed（コイン画像サムネイル付き Embed）で送る。
//! パネル経由の入口に加え、Python 版 WalletCog の /pay に対応する
//! スラッシュコマンドも登録する。
//!
//! TODO: 取引履歴（理由「送金」）の記録は DB 依存のため未記録。

use std::time::Duration;

use poise::serenity_prelude as serenity;
use poise::CreateReply;
use serenity::{
    ButtonStyle, ChannelId, ComponentInteraction, CreateActionRow, CreateButton, CreateInputText,
    CreateInteractionResponse, CreateInteractionResponseMessage, CreateMessage, CreateModal,
    InputTextStyle, Message, UserId,
};

use super::econ::{disable_components, wait_owner_action};
use crate::features::game::lobby::prompt_modal;
use crate::features::game::prison_block;
use crate::features::{Context, Data, Error};
use crate::logic::general::panel::{pay_confirm_text, pay_modal_precheck, pay_timeout_text};
use crate::logic::general::wallet::{
    fmt_thousands, ChangeOutcome, NEW_USER_BALANCE, PAY_MIN_AMOUNT, PAY_TO_BOT, PAY_TO_SELF,
};

const CONFIRM_TIMEOUT: Duration = Duration::from_secs(180);

/// 送金の結果（本人向け文面＋全体通知があれば）。
pub struct PayResult {
    pub ephemeral_text: String,
    pub public_text: Option<String>,
    /// 成功時の coin_embed 通知（本人向け／全体向け／コイン画像）。
    /// Python 版は完了通知をテキストでなく coin_embed で送る。
    pub success_embeds: Option<(
        serenity::CreateEmbed,
        serenity::CreateEmbed,
        Option<Vec<u8>>,
    )>,
}

/// コインのサムネイル付き Embed を作る（Python 版 coin_embed）。
/// Assets/COIN.png があれば attachment://coin.png をサムネイルにし、
/// ファイルバイト列も返す（無い環境では Embed のみ）。
pub fn coin_embed(title: &str, description: &str) -> (serenity::CreateEmbed, Option<Vec<u8>>) {
    let mut embed = serenity::CreateEmbed::new()
        .title(title)
        .description(description)
        .color(crate::logic::general::wallet::COIN_COLOR);
    match std::fs::read("Assets/COIN.png") {
        Ok(bytes) => {
            embed = embed.thumbnail(format!(
                "attachment://{}",
                crate::logic::general::wallet::COIN_FILENAME
            ));
            (embed, Some(bytes))
        }
        Err(_) => (embed, None),
    }
}

/// 送金本体（Python 版 WalletCog.pay の CAS フォールバック経路）。
pub fn execute_pay(
    data: &Data,
    sender_id: u64,
    receiver_id: u64,
    receiver_is_bot: bool,
    amount: i64,
) -> PayResult {
    let fail = |text: String| PayResult {
        ephemeral_text: text,
        public_text: None,
        success_embeds: None,
    };
    if let Some(blocked) = prison_block(data, sender_id) {
        return fail(blocked);
    }
    if amount <= 0 {
        return fail(PAY_MIN_AMOUNT.to_string());
    }
    if receiver_id == sender_id {
        return fail(PAY_TO_SELF.to_string());
    }
    if receiver_is_bot {
        return fail(PAY_TO_BOT.to_string());
    }
    let wallet = &data.wallet;
    let debit = match wallet.change_balance(sender_id, -amount, true) {
        ChangeOutcome::Insufficient => {
            return fail("残高が不足しているため、送金できません。".to_string());
        }
        ChangeOutcome::Failed => {
            return fail(
                "送金処理中にエラーが発生しました。残高は変わっていません。時間を置いて再度お試しください。"
                    .to_string(),
            );
        }
        ChangeOutcome::Updated(balance) => balance,
    };
    match wallet.change_balance_with(receiver_id, amount, false, Some(NEW_USER_BALANCE)) {
        ChangeOutcome::Updated(_) => {}
        _ => {
            return match wallet.change_balance(sender_id, amount, false) {
                ChangeOutcome::Updated(_) => fail(
                    "送金処理中にエラーが発生したため、送金を取り消しました。残高は元に戻っています。"
                        .to_string(),
                ),
                _ => fail(format!(
                    "送金に失敗し、{} AGO の返金もできませんでした。お手数ですが管理者に連絡してください（記録は残してあります）。",
                    fmt_thousands(amount)
                )),
            };
        }
    }
    // 完了通知は Python 版どおり coin_embed（本人向けは残高フィールド付き）。
    let (mine, file) = coin_embed(
        "送金しました",
        &format!(
            "<@{receiver_id}> に **{} AGO** を送りました。",
            fmt_thousands(amount)
        ),
    );
    let mine = mine.field(
        "あなたの残高",
        format!("{} AGO", fmt_thousands(debit)),
        true,
    );
    let (public, _file2) = coin_embed(
        "送金完了",
        &format!(
            "<@{sender_id}> さんが <@{receiver_id}> に **{} AGO** コインを送金しました。",
            fmt_thousands(amount)
        ),
    );
    PayResult {
        ephemeral_text: format!(
            "送金しました\n<@{receiver_id}> に **{} AGO** を送りました。\nあなたの残高: {} AGO",
            fmt_thousands(amount),
            fmt_thousands(debit),
        ),
        public_text: Some(format!(
            "送金完了\n<@{sender_id}> さんが <@{receiver_id}> に **{} AGO** コインを送金しました。",
            fmt_thousands(amount)
        )),
        success_embeds: Some((mine, public, file)),
    }
}

fn confirm_components() -> Vec<CreateActionRow> {
    vec![CreateActionRow::Buttons(vec![
        CreateButton::new("pay:confirm")
            .label("送金する")
            .style(ButtonStyle::Primary),
        CreateButton::new("pay:cancel")
            .label("キャンセル")
            .style(ButtonStyle::Secondary),
    ])]
}

/// 確認メッセージ（ephemeral で投稿済み）を操作する。
#[allow(clippy::too_many_arguments)]
pub async fn drive_pay_confirm(
    ctx: &Context<'_>,
    data: &Data,
    mut message: Message,
    channel_id: ChannelId,
    sender_id: u64,
    receiver_id: u64,
    receiver_is_bot: bool,
    amount: i64,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let Some(interaction) =
        wait_owner_action(http, &shard, &message, sender_id, CONFIRM_TIMEOUT).await
    else {
        let _ = message
            .edit(
                http,
                serenity::EditMessage::new()
                    .content(pay_timeout_text())
                    .components(Vec::new()),
            )
            .await;
        return Ok(());
    };
    match interaction.data.custom_id.as_str() {
        "pay:confirm" => {
            interaction
                .create_response(
                    http,
                    CreateInteractionResponse::Defer(
                        CreateInteractionResponseMessage::new().ephemeral(true),
                    ),
                )
                .await?;
            let result = execute_pay(data, sender_id, receiver_id, receiver_is_bot, amount);
            if let Some((mine, public, file)) = result.success_embeds {
                // Python 版どおり完了通知は coin_embed で送る
                // （本人向けは ephemeral followup、全体向けは公開投稿）。
                let mut followup = serenity::CreateInteractionResponseFollowup::new()
                    .embed(mine)
                    .ephemeral(true);
                if let Some(bytes) = &file {
                    followup = followup.add_file(serenity::CreateAttachment::bytes(
                        bytes.clone(),
                        crate::logic::general::wallet::COIN_FILENAME,
                    ));
                }
                let _ = interaction.create_followup(http, followup).await;
                let mut public_message = CreateMessage::new().embed(public);
                if let Some(bytes) = &file {
                    public_message = public_message.add_file(serenity::CreateAttachment::bytes(
                        bytes.clone(),
                        crate::logic::general::wallet::COIN_FILENAME,
                    ));
                }
                let _ = channel_id.send_message(http, public_message).await;
            } else {
                interaction
                    .edit_response(
                        http,
                        serenity::EditInteractionResponse::new().content(result.ephemeral_text),
                    )
                    .await?;
                if let Some(public) = result.public_text {
                    let _ = channel_id.say(http, public).await;
                }
            }
            disable_components(http, &message).await;
        }
        _ => {
            interaction
                .create_response(
                    http,
                    CreateInteractionResponse::UpdateMessage(
                        CreateInteractionResponseMessage::new()
                            .content("送金をキャンセルしました。")
                            .components(Vec::new()),
                    ),
                )
                .await?;
        }
    }
    Ok(())
}

fn pay_modal() -> CreateModal {
    CreateModal::new("pay:modal", "コインを送金").components(vec![
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "送金先のユーザーID", "receiver_id")
                .max_length(20)
                .required(true),
        ),
        CreateActionRow::InputText(
            CreateInputText::new(InputTextStyle::Short, "送金するAGO", "amount")
                .max_length(9)
                .required(true),
        ),
    ])
}

/// 送金モーダルを開き、確認ビューまで進める（マネーパネル用）。
pub async fn open_pay_modal(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let shard = ctx.serenity_context().shard.clone();
    let sender_id = interaction.user.id.get();
    let channel_id = interaction.channel_id;
    let Some(submit) = prompt_modal(
        http,
        &shard,
        interaction,
        pay_modal(),
        "pay:modal",
        sender_id,
        CONFIRM_TIMEOUT,
    )
    .await
    else {
        return Ok(());
    };
    let receiver_raw = crate::features::support::modal_value(&submit, "receiver_id");
    let amount_raw = crate::features::support::modal_value(&submit, "amount");
    let parsed = (|| {
        let receiver_id: u64 = receiver_raw.trim().parse().ok()?;
        let amount: i64 = amount_raw.trim().parse().ok()?;
        Some((receiver_id, amount))
    })();
    let invalid = || {
        CreateInteractionResponse::Message(
            CreateInteractionResponseMessage::new()
                .content("ユーザーIDまたは数量が正しくありません。")
                .ephemeral(true),
        )
    };
    let Some((receiver_id, amount)) = parsed else {
        submit.create_response(http, invalid()).await?;
        return Ok(());
    };
    let Ok(receiver) = UserId::new(receiver_id).to_user(http).await else {
        submit.create_response(http, invalid()).await?;
        return Ok(());
    };
    let receiver_name = receiver
        .global_name
        .clone()
        .unwrap_or_else(|| receiver.name.clone());
    if let Some(error) = pay_modal_precheck(amount, receiver_id == sender_id, receiver.bot) {
        submit
            .create_response(
                http,
                CreateInteractionResponse::Message(
                    CreateInteractionResponseMessage::new()
                        .content(error)
                        .ephemeral(true),
                ),
            )
            .await?;
        return Ok(());
    }
    let mention = format!("<@{receiver_id}>");
    let text = pay_confirm_text(&receiver_name, Some(&mention), amount);
    submit
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .content(text)
                    .components(confirm_components())
                    .ephemeral(true),
            ),
        )
        .await?;
    if let Ok(message) = submit.get_response(http).await {
        drive_pay_confirm(
            ctx,
            data,
            message,
            channel_id,
            sender_id,
            receiver_id,
            receiver.bot,
            amount,
        )
        .await?;
    }
    Ok(())
}

/// /pay: コインを送金する（Python 版 WalletCog.pay の入口）。
#[poise::command(slash_command)]
pub async fn pay(
    ctx: Context<'_>,
    #[description = "送金先"] receiver: serenity::User,
    #[description = "送金するAGO"] amount: i64,
) -> Result<(), Error> {
    let sender_id = ctx.author().id.get();
    let receiver_id = receiver.id.get();
    let receiver_name = receiver
        .global_name
        .clone()
        .unwrap_or_else(|| receiver.name.clone());
    let mention = format!("<@{receiver_id}>");
    let text = pay_confirm_text(&receiver_name, Some(&mention), amount);
    let reply = ctx
        .send(
            CreateReply::default()
                .content(text)
                .components(confirm_components())
                .ephemeral(true),
        )
        .await?;
    let message = reply.message().await?.into_owned();
    drive_pay_confirm(
        &ctx,
        ctx.data(),
        message,
        ctx.channel_id(),
        sender_id,
        receiver_id,
        receiver.bot,
        amount,
    )
    .await
}
