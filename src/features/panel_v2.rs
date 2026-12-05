//! パネル送信の共通ヘルパー（Components V2 化の集約点）。
//! 元: core/support/panel_v2.py（as_panel_v2 / edit_panel_v2）と
//! core/game/hub/game_v2.py（GamePanelView）。
//!
//! 変換そのものは [`crate::shared::cv2`] が担い、ここは poise の
//! Context から初期応答を出す入口だけを提供する。プレフィックス
//! コマンド（インタラクションが無い）では従来の V1 送信に倒す
//! （Python 版のパネルは全てインタラクション起点のため対象外）。

use poise::serenity_prelude as serenity;
use serenity::{ComponentInteraction, CreateActionRow, CreateAttachment, CreateEmbed, Message};

use crate::shared::cv2;

use super::{Context, Error};

/// スラッシュコマンドの初期応答としてパネルを出す
/// （PanelLayoutView 形、interaction.response.send_message(view=...) 相当）。
/// 戻り値はパネルのメッセージ（コレクタの対象にする）。
pub async fn send_panel_initial(
    ctx: Context<'_>,
    embed: CreateEmbed,
    rows: Vec<CreateActionRow>,
    ephemeral: bool,
) -> Result<Message, Error> {
    match ctx {
        poise::Context::Application(app) => {
            let message = cv2::respond_initial(
                &app.serenity_context.http,
                app.interaction,
                &cv2::panel_data(&embed, &rows),
                ephemeral,
            )
            .await?;
            Ok(message)
        }
        poise::Context::Prefix(_) => {
            let reply = poise::CreateReply::default()
                .embed(embed)
                .components(rows)
                .ephemeral(ephemeral);
            let handle = ctx.send(reply).await?;
            Ok(handle.message().await?.into_owned())
        }
    }
}

/// スラッシュコマンドの初期応答としてパネルをファイル付きで出す
/// （PanelLayoutView 形、ステータス画像の同梱用）。プレフィックス文脈では
/// 従来の V1 送信＋添付に倒す。
pub async fn send_panel_initial_with_files(
    ctx: Context<'_>,
    embed: CreateEmbed,
    rows: Vec<CreateActionRow>,
    ephemeral: bool,
    files: Vec<CreateAttachment>,
) -> Result<Message, Error> {
    match ctx {
        poise::Context::Application(app) => {
            let message = cv2::respond_initial_with_files(
                &app.serenity_context.http,
                app.interaction,
                &cv2::panel_data(&embed, &rows),
                ephemeral,
                files,
            )
            .await?;
            Ok(message)
        }
        poise::Context::Prefix(_) => {
            let mut reply = poise::CreateReply::default()
                .embed(embed)
                .components(rows)
                .ephemeral(ephemeral);
            for file in files {
                reply = reply.attachment(file);
            }
            let handle = ctx.send(reply).await?;
            Ok(handle.message().await?.into_owned())
        }
    }
}

/// コンポーネント操作への応答としてパネルを ephemeral で出し、
/// そのメッセージを返す（PanelLayoutView 形）。他パネルからの
/// 着地・復旧・welcome の共通入口（バッチ BT）。
pub async fn respond_panel_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    embed: &CreateEmbed,
    rows: &[CreateActionRow],
) -> Option<Message> {
    cv2::respond_message(&http.http, interaction, &cv2::panel_data(embed, rows), true)
        .await
        .ok()?;
    interaction.get_response(http).await.ok()
}

/// コンポーネント操作への応答としてゲームパネルを ephemeral で出し、
/// そのメッセージを返す（GamePanelView 形、バッチ BT）。
pub async fn respond_game_panel_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    embed: &CreateEmbed,
    rows: &[CreateActionRow],
) -> Option<Message> {
    cv2::respond_message(&http.http, interaction, &cv2::game_data(embed, rows), true)
        .await
        .ok()?;
    interaction.get_response(http).await.ok()
}

/// スラッシュコマンドの初期応答としてゲームパネルを出す
/// （GamePanelView 形）。
pub async fn send_game_panel_initial(
    ctx: Context<'_>,
    embed: CreateEmbed,
    rows: Vec<CreateActionRow>,
    ephemeral: bool,
) -> Result<Message, Error> {
    match ctx {
        poise::Context::Application(app) => {
            let message = cv2::respond_initial(
                &app.serenity_context.http,
                app.interaction,
                &cv2::game_data(&embed, &rows),
                ephemeral,
            )
            .await?;
            Ok(message)
        }
        poise::Context::Prefix(_) => {
            let reply = poise::CreateReply::default()
                .embed(embed)
                .components(rows)
                .ephemeral(ephemeral);
            let handle = ctx.send(reply).await?;
            Ok(handle.message().await?.into_owned())
        }
    }
}
