//! コマンドエラーの一括処理。
//! 元: src/core/support/errorhandler/cog.py（ErrorHandler）。
//!
//! poise の FrameworkOptions.on_error から呼ばれる。分類と文面は
//! logic/support/errorhandler.rs の classify を使い、poise の
//! FrameworkError を ErrorKind へ写すのがこの配線の役目。
//!
//! Python 版との差分:
//! - コマンド/ cog 個別のエラーハンドラー優先（has_local_handler）は
//!   poise に相当機構が無いため未実装（全コマンド共通処理になる）。
//! - poise の引数不足エラーはパラメータ名を持たないため、
//!   MissingRequiredArgument の名前はコマンドの最初の必須引数で代用する。
//! - Setup / EventHandler 等のフレームワーク側エラーは利用者へ
//!   返さずログだけに残す。

use poise::serenity_prelude as serenity;
use poise::CreateReply;

use crate::features::{Data, Error};
use crate::logic::help::help::command_meta;
use crate::logic::support::errorhandler::{classify, unexpected_message, ErrorKind};

type FrameworkError<'a> = poise::FrameworkError<'a, Data, Error>;

/// serenity の Permissions から分類用の権限名を引く対応表。
fn permission_names(perms: serenity::Permissions) -> Vec<String> {
    let table: [(serenity::Permissions, &str); 17] = [
        (serenity::Permissions::ADMINISTRATOR, "administrator"),
        (serenity::Permissions::MANAGE_GUILD, "manage_guild"),
        (serenity::Permissions::MANAGE_CHANNELS, "manage_channels"),
        (serenity::Permissions::MANAGE_MESSAGES, "manage_messages"),
        (serenity::Permissions::MANAGE_ROLES, "manage_roles"),
        (serenity::Permissions::MANAGE_WEBHOOKS, "manage_webhooks"),
        (serenity::Permissions::MODERATE_MEMBERS, "moderate_members"),
        (serenity::Permissions::KICK_MEMBERS, "kick_members"),
        (serenity::Permissions::BAN_MEMBERS, "ban_members"),
        (serenity::Permissions::VIEW_CHANNEL, "view_channel"),
        (serenity::Permissions::SEND_MESSAGES, "send_messages"),
        (serenity::Permissions::EMBED_LINKS, "embed_links"),
        (serenity::Permissions::ATTACH_FILES, "attach_files"),
        (serenity::Permissions::ADD_REACTIONS, "add_reactions"),
        (
            serenity::Permissions::READ_MESSAGE_HISTORY,
            "read_message_history",
        ),
        (serenity::Permissions::CONNECT, "connect"),
        (serenity::Permissions::SPEAK, "speak"),
    ];
    table
        .iter()
        .filter(|(flag, _)| perms.contains(*flag))
        .map(|(_, name)| name.to_string())
        .collect()
}

/// エラー ID（uuid4 hex の先頭8桁相当）。
fn new_error_id() -> String {
    format!("{:08x}", rand::random::<u32>())
}

/// serenity の HTTP エラーが Unknown interaction (10062) か。
fn serenity_error_kind(error: &Error) -> ErrorKind {
    if let Some(serenity::Error::Http(serenity::HttpError::UnsuccessfulRequest(response))) =
        error.downcast_ref::<serenity::Error>()
    {
        if response.error.code == 10062 {
            return ErrorKind::NotFound(10062);
        }
    }
    ErrorKind::Other
}

/// プレフィックスコマンドの usage（command_meta 優先）。
fn prefix_usage_for(ctx: &crate::features::Context<'_>) -> Option<String> {
    let command = ctx.command();
    let qualified = command.name.clone();
    let key = format!("!{qualified}");
    let meta_usage = command_meta(&key).and_then(|entry| entry.usage);
    let signature = command
        .parameters
        .iter()
        .map(|param| {
            if param.required {
                format!("<{}>", param.name)
            } else {
                format!("[{}]", param.name)
            }
        })
        .collect::<Vec<_>>()
        .join(" ");
    Some(crate::logic::support::errorhandler::prefix_usage(
        &qualified, &signature, meta_usage, "!",
    ))
}

/// 分類結果に従って利用者へ返す。想定外はエラー ID を付けて記録する。
async fn reply_for(ctx: &crate::features::Context<'_>, kind: ErrorKind, detail: &str) {
    let usage = match ctx {
        poise::Context::Prefix(_) => prefix_usage_for(ctx),
        poise::Context::Application(_) => None,
    };
    let (message, unexpected) = classify(&kind, usage.as_deref());
    let message = if unexpected {
        let error_id = new_error_id();
        tracing::error!(
            "[{error_id}] コマンド {} でエラー: {detail}",
            ctx.command().name
        );
        Some(unexpected_message(&error_id))
    } else {
        message
    };
    if let Some(message) = message {
        let _ = ctx
            .send(CreateReply::default().content(message).ephemeral(true))
            .await;
    }
}

/// FrameworkOptions.on_error の実体。
pub async fn on_error(error: FrameworkError<'_>) {
    match error {
        FrameworkError::Command { error, ctx, .. } => {
            let kind = serenity_error_kind(&error);
            reply_for(&ctx, kind, &error.to_string()).await;
        }
        FrameworkError::CommandPanic { payload, ctx, .. } => {
            let detail = payload.unwrap_or_else(|| "panic".to_string());
            reply_for(&ctx, ErrorKind::Other, &detail).await;
        }
        FrameworkError::ArgumentParse { error, ctx, .. } => {
            let kind = if error.is::<poise::TooManyArguments>() {
                ErrorKind::TooManyArguments
            } else if error.is::<poise::MissingAttachment>() {
                ErrorKind::MissingRequiredAttachment
            } else if error.is::<poise::TooFewArguments>() {
                let param_name = ctx
                    .command()
                    .parameters
                    .iter()
                    .find(|param| param.required)
                    .map(|param| param.name.clone())
                    .unwrap_or_else(|| "引数".to_string());
                ErrorKind::MissingRequiredArgument { param_name }
            } else {
                ErrorKind::BadArgument
            };
            reply_for(&ctx, kind, &error.to_string()).await;
        }
        FrameworkError::CooldownHit {
            remaining_cooldown,
            ctx,
            ..
        } => {
            reply_for(
                &ctx,
                ErrorKind::CommandOnCooldown {
                    retry_after: remaining_cooldown.as_secs_f64(),
                },
                "cooldown",
            )
            .await;
        }
        FrameworkError::MissingBotPermissions {
            missing_permissions,
            ctx,
            ..
        } => {
            reply_for(
                &ctx,
                ErrorKind::BotMissingPermissions(permission_names(missing_permissions)),
                "missing bot permissions",
            )
            .await;
        }
        FrameworkError::MissingUserPermissions {
            missing_permissions,
            ctx,
            ..
        } => {
            let names = missing_permissions
                .map(permission_names)
                .unwrap_or_default();
            reply_for(
                &ctx,
                ErrorKind::MissingPermissions(names),
                "missing user permissions",
            )
            .await;
        }
        FrameworkError::NotAnOwner { ctx, .. } => {
            reply_for(&ctx, ErrorKind::NotOwner, "not an owner").await;
        }
        FrameworkError::GuildOnly { ctx, .. } => {
            reply_for(&ctx, ErrorKind::NoPrivateMessage, "guild only").await;
        }
        FrameworkError::DmOnly { ctx, .. } => {
            reply_for(&ctx, ErrorKind::PrivateMessageOnly, "dm only").await;
        }
        FrameworkError::NsfwOnly { ctx, .. } => {
            reply_for(&ctx, ErrorKind::CheckFailure, "nsfw only").await;
        }
        FrameworkError::CommandCheckFailed { error, ctx, .. } => match error {
            Some(error) => {
                let kind = serenity_error_kind(&error);
                reply_for(&ctx, kind, &error.to_string()).await;
            }
            None => {
                reply_for(&ctx, ErrorKind::CheckFailure, "check failed").await;
            }
        },
        FrameworkError::SubcommandRequired { ctx, .. } => {
            reply_for(&ctx, ErrorKind::UserInputError, "subcommand required").await;
        }
        FrameworkError::CommandStructureMismatch { ctx, .. } => {
            let ctx = poise::Context::Application(ctx);
            reply_for(&ctx, ErrorKind::Other, "command structure mismatch").await;
        }
        FrameworkError::UnknownCommand { .. } => {
            // 存在しないコマンドには反応しない（Python 版 CommandNotFound）。
        }
        FrameworkError::UnknownInteraction { .. } => {
            // 応答期限切れ相当。何も返さず警告だけ残す（Python 版どおり）。
            tracing::warn!("スラッシュコマンドは応答期限切れでした（Unknown interaction）");
        }
        FrameworkError::Setup { error, .. } => {
            // セットアップ失敗は内側のエラー（Discord の検証エラー等）を
            // Debug で残す。FrameworkError 自体は Data が Debug でないため
            // 丸ごと {:?} にできない。
            tracing::error!("セットアップエラー: {error:?}");
        }
        other => {
            tracing::error!("フレームワークエラー: {other}");
        }
    }
}
