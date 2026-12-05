//! AGO BOT (Rust) — deshihito/BOT の Rust 移植
//!
//! 起動: `DISCORD_TOKEN` を環境変数に設定して `agobot` を実行する。
//! 移植状況は PORTING.md が正。

use poise::serenity_prelude as serenity;

use agobot::features::{Context, Data, Error};

/// Bot が応答するかどうかを返す疎通確認
#[poise::command(slash_command, prefix_command)]
async fn ping(ctx: Context<'_>) -> Result<(), Error> {
    ctx.say("pong").await?;
    Ok(())
}

/// ダイス表記メッセージへの応答（元: DiceCog の on_message リスナー）
async fn handle_dice_message(
    ctx: &serenity::Context,
    msg: &serenity::Message,
) -> Result<(), Error> {
    use agobot::logic::game::dice::{
        execute_roll, parse_dice_message, Sides, MAX_DICE_COUNT, MAX_SIDES_DIGITS,
    };
    let Some(parsed) = parse_dice_message(&msg.content) else {
        return Ok(());
    };
    if parsed.sides == Sides::Invalid {
        msg.reply(
            ctx,
            format!(
                "🎲 ダイス個数は1〜{MAX_DICE_COUNT}個、面数は1以上{MAX_SIDES_DIGITS}桁以内で指定してください。"
            ),
        )
        .await?;
        return Ok(());
    }
    // ThreadRng は Send でないため、await の前に落とす
    let out = {
        let mut rng = rand::thread_rng();
        execute_roll(&parsed, &mut rng)
    };
    let notation = format!("{}{}{}", parsed.count, parsed.operator, out.notation_sides);
    let detail = if parsed.count > 1 {
        format!("（内訳: {}）", out.rolls.join(", "))
    } else {
        String::new()
    };
    let modifier = if parsed.int8 { " int8" } else { "" };
    msg.reply(
        ctx,
        format!(
            "🎲 `{notation}{modifier}` → **{}**{detail}",
            out.display_total
        ),
    )
    .await?;
    Ok(())
}

async fn event_handler(
    ctx: &serenity::Context,
    event: &serenity::FullEvent,
    _framework: poise::FrameworkContext<'_, Data, Error>,
    data: &Data,
) -> Result<(), Error> {
    match event {
        serenity::FullEvent::Message { new_message } => {
            if !new_message.author.bot {
                // ダイスは通常メッセージ監視型。失敗しても他の処理を止めない。
                let _ = handle_dice_message(ctx, new_message).await;
                // おみくじも通常メッセージ監視型（「おみくじ」を含む発言で発動）。
                // command_control のメッセージガード（バッチ BG）を通す。
                let omikuji_member = new_message
                    .guild_id
                    .and_then(|gid| ctx.cache.guild(gid))
                    .and_then(|guild| guild.members.get(&new_message.author.id).cloned());
                if agobot::features::support::guard::guard_message(
                    data,
                    new_message.guild_id.map(|gid| gid.get() as i64),
                    new_message.author.id.get(),
                    omikuji_member.as_ref(),
                    "general:omikuji",
                ) {
                    let _ =
                        agobot::features::general::omikuji::handle_message(ctx, new_message, data)
                            .await;
                }
                // ニョッキ／しりとり／フラッシュ暗算も通常メッセージ監視型（バッチ AQ）。
                let _ =
                    agobot::features::game::nyokki::handle_message(ctx, new_message, data).await;
                let _ =
                    agobot::features::game::shiritori::handle_message(ctx, new_message, data).await;
                // ワードウルフのチャレンジ判定（チャットメンション方式）。
                let _ =
                    agobot::features::game::wordwolf::handle_message(ctx, new_message, data).await;
                let _ = agobot::features::game::flash::handle_message(ctx, new_message, data).await;
                // 人狼の発言制限・議長の合図（バッチ AT）。
                let _ =
                    agobot::features::game::jinrou::handle_message(ctx, new_message, data).await;
                // NG ワードの脱落判定・TRPG の宣言収集（バッチ BE）。
                let _ =
                    agobot::features::game::ngword::handle_message(ctx, new_message, data).await;
                let _ = agobot::features::game::trpg::handle_message(ctx, new_message, data).await;
                // EXP: ギルド内メッセージでチャット EXP を付与する（バッチ AU）。
                let _ =
                    agobot::features::general::exp::handle_message(ctx, new_message, data).await;
                // MIQ: 返信して `@BOT miq` での引用生成（バッチ AW）。
                let _ =
                    agobot::features::general::miq::handle_message(ctx, new_message, data).await;
                // TTS: 読み上げ対象チャンネルの発言を自動で読み上げる（バッチ AZ）。
                agobot::features::vc::tts::handle_message(ctx, new_message, data).await;
                // 自動翻訳・今北産業・コメントガチャ・ショートカット・
                // 生存確認（fujo）の発言監視（バッチ BF）。
                let _ =
                    agobot::features::general::translation::handle_message(ctx, new_message, data)
                        .await;
                let _ = agobot::features::general::imakita::handle_message(ctx, new_message, data)
                    .await;
                let _ =
                    agobot::features::general::commentgacha::handle_message(ctx, new_message, data)
                        .await;
                let _ =
                    agobot::features::general::shortcuts::handle_message(ctx, new_message, data)
                        .await;
                agobot::features::general::seizon::handle_message(ctx, new_message, data).await;
                // 音声トリガーの再生、ランダム通話/グローバルVCの
                // テキスト中継（バッチ BH）。
                agobot::features::vc::trigger::handle_message(ctx, new_message, data).await;
                agobot::features::vc::saito::handle_message(ctx, new_message, data).await;
                agobot::features::vc::globalvc::handle_message(ctx, new_message, data).await;
                // JudgeComment: リプライ＋Bot メンション＋評価軸で
                // リプライ先を d1-omni で評価する（バッチ BI）。
                agobot::features::general::judge_comment::handle_message(ctx, data, new_message)
                    .await;
            }
            // サーバーアシストのイベント実行部（バッチ BA）。Bot 投稿への
            // 判定は各機能側で行うため、上の Bot 除外ブロックの外で呼ぶ
            // （Python 版 ServerAssistCog の on_message 相当）。
            if new_message.guild_id.is_some() {
                // RTA 系（bump 検知はサービス Bot の投稿が対象、ぬるぽは
                // 非 Bot のみ内部で判定。バッチ BE）。
                agobot::features::game::rta::handle_message(ctx, new_message, data).await;
                let _ =
                    agobot::features::support::autoreact::handle_message(ctx, data, new_message)
                        .await;
                let _ =
                    agobot::features::support::autothread::handle_message(ctx, data, new_message)
                        .await;
                let _ = agobot::features::support::automod::handle_message(ctx, data, new_message)
                    .await;
                let _ = agobot::features::support::luna_ai::handle_message(ctx, data, new_message)
                    .await;
                // support 基盤・運用系の執行と収集（バッチ BG）:
                // bot_control / ハニーポット / スティッキー /
                // グローバルチャット / 分析収集。
                agobot::features::support::runtime::handle_message(ctx, data, new_message).await;
            }
        }
        // 生存確認（fujo）のプレゼンス変化記録。
        serenity::FullEvent::PresenceUpdate { new_data } => {
            agobot::features::general::seizon::handle_presence_update(ctx, new_data, data).await;
        }
        // EXP: VC 入退室で滞在 EXP を精算する（バッチ AU）。
        // 一時VCの作成・削除も同じイベントで処理する（バッチ BA）。
        serenity::FullEvent::VoiceStateUpdate { old, new } => {
            let _ = agobot::features::general::exp::handle_voice_state_update(
                ctx,
                old.as_ref(),
                new,
                data,
            )
            .await;
            // 生存確認（fujo）の VC 滞在記録（バッチ BF）。
            agobot::features::general::seizon::handle_voice_state_update(
                ctx,
                old.as_ref(),
                new,
                data,
            )
            .await;
            agobot::features::support::tempvoice::handle_voice_state_update(
                ctx,
                data,
                old.as_ref(),
                new,
            )
            .await;
            // VC: 誰もいなくなったら自動退出する（バッチ AZ）。
            if let Some(guild_id) = new.guild_id {
                agobot::features::vc::voice::handle_voice_state_update(ctx, data, guild_id).await;
            }
            // サーバー分析の VC 滞在収集（バッチ BG）。
            agobot::features::support::runtime::handle_voice_state_update(
                data,
                new.guild_id,
                new.user_id,
                new.member
                    .as_ref()
                    .map(|member| member.user.bot)
                    .unwrap_or(false),
                old.as_ref(),
                new,
            )
            .await;
            // VC 入退室ログ（バッチ BI、元: logs.py）。
            agobot::features::support::logs::handle_voice_state_update(
                ctx,
                data,
                old.as_ref(),
                new,
            )
            .await;
        }
        // メッセージ編集ログ（バッチ BI、元: logs.py）。
        serenity::FullEvent::MessageUpdate {
            old_if_available,
            new,
            event,
        } => {
            agobot::features::support::logs::handle_message_update(
                ctx,
                data,
                old_if_available.as_ref(),
                new.as_ref(),
                event,
            )
            .await;
        }
        // タイムアウトのモデレーションログ（バッチ BI、元: logs.py）。
        serenity::FullEvent::GuildMemberUpdate {
            old_if_available,
            new,
            ..
        } => {
            agobot::features::support::logs::handle_member_update(
                ctx,
                data,
                old_if_available.as_ref(),
                new.as_ref(),
            )
            .await;
        }
        // BAN のモデレーションログ（バッチ BI、元: logs.py）。
        serenity::FullEvent::GuildBanAddition {
            guild_id,
            banned_user,
        } => {
            agobot::features::support::logs::handle_ban_addition(ctx, data, *guild_id, banned_user)
                .await;
        }
        // サーバーアシストの永続 View 相当（custom_id で振り分け）
        serenity::FullEvent::InteractionCreate { interaction } => {
            use agobot::features::support;
            match interaction {
                serenity::Interaction::Component(component) => {
                    // 復旧セッション宛てのボタン/セレクトは hub が受ける。
                    if agobot::features::game::hub::is_restored_component(data, component) {
                        agobot::features::game::hub::handle_restored_component(
                            ctx, data, component,
                        )
                        .await;
                    } else if component.data.custom_id.starts_with("jinrou:") {
                        // 人狼の永続ボタン（役職確認・フェーズヘルプ）。
                        agobot::features::game::jinrou::handle_component(ctx, data, component)
                            .await;
                    } else if component.data.custom_id.starts_with("miq_") {
                        // MIQ の永続コンポーネント（出力操作・設定パネル）。
                        agobot::features::general::miq::handle_component(ctx, data, component)
                            .await;
                    } else if component.data.custom_id.starts_with("giveaway:") {
                        // 抽選の永続ボタン（参加・管理、バッチ BE）。
                        let _ = agobot::features::game::giveaway::handle_component(
                            ctx, data, component,
                        )
                        .await;
                    } else if component.data.custom_id == "bingo:check" {
                        let _ =
                            agobot::features::game::bingo::handle_component(ctx, data, component)
                                .await;
                    } else if component.data.custom_id == "wordwolf:look" {
                        // ワードウルフのワード確認ボタン。
                        let _ = agobot::features::game::wordwolf::handle_component(
                            ctx, data, component,
                        )
                        .await;
                    } else if component.data.custom_id == "ngword:peek" {
                        let _ =
                            agobot::features::game::ngword::handle_component(ctx, data, component)
                                .await;
                    } else if component.data.custom_id.starts_with("trpg:") {
                        // TRPG の GM パネル（永続ボタン、バッチ BE）。
                        agobot::features::game::trpg::handle_component(ctx, data, component).await;
                    } else if component.data.custom_id.starts_with("zeta:") {
                        // ZetaModoki の永続ボタン（返信・再試行・削除、バッチ BE）。
                        let _ =
                            agobot::features::game::zeta::handle_component(ctx, data, component)
                                .await;
                    } else if component.data.custom_id == "whisper_button_panel" {
                        // 匿名のつぶやきパネルのボタン（バッチ BF）。
                        let _ = agobot::features::general::whisper::handle_component(
                            ctx, data, component,
                        )
                        .await;
                    } else if component.data.custom_id.starts_with("fast_html:") {
                        // fastHTML 結果の無効化ボタン（バッチ BF）。
                        agobot::features::general::fast_html::handle_component(
                            ctx, data, component,
                        )
                        .await;
                    } else if component.data.custom_id.starts_with("panel:general:") {
                        // /general パネルの状態駆動フォールバック
                        // （生存コレクタがある間はそちらが処理する）。
                        if !agobot::features::general::panel::handle_component(ctx, data, component)
                            .await
                        {
                            support::handle_component(ctx, data, component).await;
                        }
                    } else if component.data.custom_id.starts_with("panel:vc:") {
                        if !agobot::features::vc::voice::handle_component(ctx, data, component)
                            .await
                        {
                            support::handle_component(ctx, data, component).await;
                        }
                    } else if component.data.custom_id.starts_with("panel:game:") {
                        if !agobot::features::game::hub::handle_component(ctx, data, component)
                            .await
                        {
                            support::handle_component(ctx, data, component).await;
                        }
                    } else if component.data.custom_id.starts_with("panel:help:") {
                        // /help パネルのボタン/セレクト（バッチ BI）。
                        agobot::features::help::handle_component(ctx, data, component).await;
                    } else if component.data.custom_id.starts_with("saito:") {
                        // ランダム通話の参加メンバー表示ボタン（バッチ BV）。
                        let _ = agobot::features::vc::saito::handle_component(ctx, data, component)
                            .await;
                    } else {
                        support::handle_component(ctx, data, component).await;
                    }
                }
                serenity::Interaction::Modal(modal) => {
                    if modal.data.custom_id.starts_with("zeta:") {
                        let _ = agobot::features::game::zeta::handle_modal(ctx, data, modal).await;
                    } else {
                        support::handle_modal(ctx, data, modal).await;
                    }
                }
                _ => {}
            }
        }
        // Starboard（リアクション監視・元メッセージ削除時の転載削除）
        serenity::FullEvent::ReactionAdd { add_reaction } => {
            let _ = agobot::features::support::starboard::handle_reaction(ctx, data, add_reaction)
                .await;
            // サーバー分析のリアクション収集（バッチ BG）。
            agobot::features::support::runtime::handle_reaction_add(ctx, data, add_reaction).await;
        }
        serenity::FullEvent::ReactionRemove { removed_reaction } => {
            let _ =
                agobot::features::support::starboard::handle_reaction(ctx, data, removed_reaction)
                    .await;
        }
        serenity::FullEvent::MessageDelete {
            deleted_message_id,
            guild_id: Some(guild_id),
            ..
        } => {
            let _ = agobot::features::support::starboard::handle_message_delete(
                ctx,
                data,
                guild_id.get(),
                deleted_message_id.get(),
            )
            .await;
        }
        // 参加/退出メッセージ（welcome）と自動ロール・ロール復元（バッチ BA）
        serenity::FullEvent::GuildMemberAddition { new_member } => {
            let _ =
                agobot::features::support::welcome::handle_member_join(ctx, data, new_member).await;
            agobot::features::support::autorole::handle_member_join(ctx, data, new_member).await;
            agobot::features::support::stickyroles::handle_member_join(ctx, data, new_member).await;
            // サーバー分析の参加収集（バッチ BG）。
            agobot::features::support::runtime::handle_member_join(
                data,
                new_member.guild_id,
                new_member.user.bot,
            )
            .await;
            // 即抜け RTA の参加時刻記録（バッチ BE）。
            agobot::features::game::rta::on_member_join(
                data,
                new_member.guild_id.get(),
                new_member.user.id.get(),
                new_member.user.bot,
            );
        }
        serenity::FullEvent::GuildMemberRemoval {
            guild_id,
            user,
            member_data_if_available,
        } => {
            let _ = agobot::features::support::welcome::handle_member_remove(
                ctx,
                data,
                *guild_id,
                user,
                member_data_if_available.as_ref(),
            )
            .await;
            agobot::features::support::stickyroles::handle_member_remove(
                ctx,
                data,
                *guild_id,
                user,
                member_data_if_available.as_ref(),
            )
            .await;
            // 即抜け RTA の計測・告知（バッチ BE）。
            let display_name = member_data_if_available
                .as_ref()
                .and_then(|member| member.nick.clone())
                .unwrap_or_else(|| user.name.clone());
            agobot::features::game::rta::on_member_leave(
                ctx,
                data,
                guild_id.get(),
                user.id.get(),
                user.bot,
                &display_name,
            )
            .await;
            // キックのモデレーションログ（バッチ BI、元: logs.py）。
            agobot::features::support::logs::handle_member_removal(ctx, data, *guild_id, user)
                .await;
        }
        // チャンネル削除時のグロチャ連携解除（バッチ BN、元: chat.py）。
        serenity::FullEvent::ChannelDelete { channel, .. } => {
            agobot::features::vc::globalvc::handle_channel_delete(ctx, data, channel.id.get())
                .await;
        }
        // サーバー参加時の導入メッセージ（バッチ BG）。
        serenity::FullEvent::GuildCreate {
            guild,
            is_new: Some(true),
        } => {
            agobot::features::support::runtime::handle_guild_join(ctx, data, guild).await;
        }
        _ => {}
    }
    Ok(())
}

/// グローバル登録の対象（Python 版 main.py の tree と一致させる）。
/// Python 版の公開スラッシュはハブ6本＋メッセージコンテキスト2本のみで、
/// 個別機能はハブのパネルから辿る（スラッシュとしては公開しない）。
/// 個別機能の poise コマンドはプレフィックス実行専用として残す。
const GLOBAL_COMMAND_NAMES: [&str; 8] = [
    "game",
    "general",
    "help",
    "quick",
    "support",
    "vc",
    "引用画像にする",
    "meme画像にする",
];

/// 登録対象だけを抜き出して CreateCommand 群を作る。コンテキストメニュー
/// コマンドは階層のどこにあっても拾う（poise 本家 create_application_commands
/// と同じ方針）。integration_types は Python 版の登録値 [Guild, User] に
/// 合わせる（未指定だと Guild のみに狭まる）。
fn global_command_builders(
    commands: &[poise::Command<Data, Error>],
) -> Vec<serenity::CreateCommand> {
    fn collect(commands: &[poise::Command<Data, Error>], out: &mut Vec<serenity::CreateCommand>) {
        for cmd in commands {
            if GLOBAL_COMMAND_NAMES.contains(&cmd.name.as_str()) {
                if let Some(builder) = cmd.create_as_slash_command() {
                    out.push(builder.integration_types(vec![
                        serenity::model::application::InstallationContext::Guild,
                        serenity::model::application::InstallationContext::User,
                    ]));
                }
            }
            if let Some(cm_name) = &cmd.context_menu_name {
                if GLOBAL_COMMAND_NAMES.contains(&cm_name.as_str()) {
                    if let Some(builder) = cmd.create_as_context_menu_command() {
                        out.push(builder.integration_types(vec![
                            serenity::model::application::InstallationContext::Guild,
                            serenity::model::application::InstallationContext::User,
                        ]));
                    }
                }
            }
            collect(&cmd.subcommands, out);
        }
    }
    let mut out = Vec::new();
    collect(commands, &mut out);
    out
}

/// グローバルコマンドの一括登録。Discord の Entry Point コマンド
/// （アクティビティ起動用、type=4）を持つアプリでは、一括更新にその
/// コマンドを含めないと Discord が 50240 で更新全体を拒否する
/// （Python 版 main.py の sync_application_commands も既存の Entry Point
/// を保持してから bulk upsert していた）。既存コマンドを取得し、
/// Entry Point があれば同内容で含める。戻り値は登録した件数。
async fn put_global_commands(
    http: &serenity::Http,
    mut builders: Vec<serenity::CreateCommand>,
) -> Result<usize, serenity::Error> {
    if let Ok(existing) = serenity::model::application::Command::get_global_commands(http).await {
        for cmd in &existing {
            if cmd.kind == serenity::model::application::CommandType::PrimaryEntryPoint {
                let mut builder = serenity::builder::CreateCommand::new(cmd.name.clone())
                    .kind(cmd.kind)
                    .description(cmd.description.clone());
                if let Some(handler) = cmd.handler {
                    builder = builder.handler(handler);
                }
                if !cmd.integration_types.is_empty() {
                    builder = builder.integration_types(cmd.integration_types.clone());
                }
                if let Some(contexts) = &cmd.contexts {
                    builder = builder.contexts(contexts.clone());
                }
                builders.push(builder);
            }
        }
    }
    let count = builders.len();
    serenity::model::application::Command::set_global_commands(http, builders).await?;
    Ok(count)
}

async fn register_global_commands(
    ctx: &serenity::Context,
    commands: &[poise::Command<Data, Error>],
) -> Result<usize, serenity::Error> {
    put_global_commands(&ctx.http, global_command_builders(commands)).await
}

/// フレームワークへ渡す全コマンド（登録対象の選別は global_command_builders）。
fn all_commands() -> Vec<poise::Command<Data, Error>> {
    let mut commands = vec![ping(), sync_commands()];
    commands.extend(agobot::features::general::commands());
    commands.extend(agobot::features::game::commands());
    commands.extend(agobot::features::support::commands());
    commands.extend(agobot::features::vc::commands());
    commands.extend(agobot::features::help::commands());
    commands
}

/// スラッシュコマンドの手動同期（元: main.py の !sync、管理者のみ）
#[poise::command(prefix_command, rename = "sync")]
async fn sync_commands(ctx: Context<'_>) -> Result<(), Error> {
    let admins = std::env::var("BOT_ADMIN_IDS").unwrap_or_default();
    let me = ctx.author().id.get().to_string();
    if !admins.split(',').any(|id| id.trim() == me) {
        return Ok(());
    }
    match register_global_commands(ctx.serenity_context(), &ctx.framework().options().commands)
        .await
    {
        Ok(n) => {
            ctx.say(format!("✅ {n} 個のスラッシュコマンドを同期しました！"))
                .await?;
        }
        Err(e) => {
            ctx.say(format!("❌ 同期失敗: {e}")).await?;
        }
    }
    Ok(())
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    {
        use tracing_subscriber::layer::SubscriberExt;
        use tracing_subscriber::util::SubscriberInitExt;
        let _ = tracing_subscriber::registry()
            .with(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
            )
            .with(tracing_subscriber::fmt::layer())
            .with(agobot::features::support::ops::LogLayer::new(
                agobot::features::support::ops_state::shared_log_buffer(),
            ))
            .try_init();
    }
    let token = std::env::var("DISCORD_TOKEN").expect("DISCORD_TOKEN is required");
    let intents = serenity::GatewayIntents::non_privileged()
        | serenity::GatewayIntents::MESSAGE_CONTENT
        | serenity::GatewayIntents::GUILD_VOICE_STATES
        // プレゼンス変化（生存確認の PRESENCE 検知）に必要。特権インテント
        // のため Discord 開発者ポータル側で Presence Intent の有効化も必要。
        | serenity::GatewayIntents::GUILD_PRESENCES
        // 参加/退出メッセージ（welcome）に必要。Discord 開発者ポータル側で
        // Server Members Intent の有効化も必要。
        | serenity::GatewayIntents::GUILD_MEMBERS;

    let framework = poise::Framework::builder()
        .options(poise::FrameworkOptions {
            commands: all_commands(),
            // Python 版 config.PREFIX = "!"（プレフィックスコマンド用）
            prefix_options: poise::PrefixFrameworkOptions {
                prefix: Some("!".into()),
                ..Default::default()
            },
            event_handler: |ctx, event, framework, data| {
                Box::pin(event_handler(ctx, event, framework, data))
            },
            // コマンドエラーの一括処理（バッチ BI、元: errorhandler）。
            on_error: |error| Box::pin(agobot::features::support::errorhandler::on_error(error)),
            ..Default::default()
        })
        .setup(|ctx, ready, framework| {
            Box::pin(async move {
                tracing::info!("logged in as {}", ready.user.name);
                // グローバル登録はバックグラウンドで行う（Discord 側の
                // レート制限等で応答が遅くても setup を止めない）。
                // 失敗しても Bot は止めない（Python 版も sync は手動で、
                // 失敗時はログだけで稼働継続していた）。
                {
                    let http = ctx.http.clone();
                    let builders = global_command_builders(&framework.options().commands);
                    tokio::spawn(async move {
                        match put_global_commands(&http, builders).await {
                            Ok(n) => {
                                tracing::info!("グローバルコマンドを登録しました（{n}件）");
                            }
                            Err(e) => {
                                tracing::error!(
                                    "グローバルコマンド登録に失敗（稼働は継続）: {e:?}"
                                );
                            }
                        }
                    });
                }
                let data = Data::new();
                // /help のカタログを登録コマンドから組み立てる（バッチ BI）。
                agobot::features::help::install_catalog(&data, &framework.options().commands);
                // 再起動で止まっていた対局の復旧（元: game_restore）。
                agobot::features::game::hub::restore_on_startup(ctx, &data).await;
                // 抽選の再スケジュールと TRPG セッション復旧（バッチ BE）。
                agobot::features::game::giveaway::resume(ctx.clone(), &data);
                agobot::features::game::trpg::restore_sessions(ctx, &data).await;
                // VC 各機能の再起動復旧（バッチ BR、元: voice_restore /
                // vc_feature_restore / 各 restore.py）。人が残っている
                // VC のセッションだけを通知なしで再開する。
                agobot::features::vc::music::restore_music_after_restart(ctx, &data).await;
                agobot::features::vc::globalvc::restore_after_restart(ctx, &data).await;
                agobot::features::vc::transcription::restore_after_restart(ctx, &data).await;
                agobot::features::vc::rec::restore_after_restart(ctx, &data).await;
                agobot::features::vc::karaoke::restore_after_restart(ctx, &data).await;
                agobot::features::vc::voicechanger::restore_after_restart(ctx, &data).await;
                agobot::features::vc::echo::restore_after_restart(ctx, &data).await;
                // ラジオのスーパーバイザー（全ギルド走査、バッチ BR）。
                agobot::features::vc::radio::spawn_supervisor(ctx.clone(), &data);
                // 音楽スナップショットの30秒定期保存（元: restore.py の
                // 定期保存ループ相当、バッチ BR）。
                {
                    let vc = data.vc.clone();
                    tokio::spawn(async move {
                        let mut timer = tokio::time::interval(std::time::Duration::from_secs(30));
                        loop {
                            timer.tick().await;
                            agobot::features::vc::music::save_all_music_snapshots(&vc);
                        }
                    });
                }
                // 経済系の定期処理（バッチ AU）: 市場の価格 tick と
                // EXP の VC tick（Python 版の tasks.loop 相当）。
                agobot::features::general::market::spawn_tick(data.market.clone());
                // ロールショップの期限切れ剥奪（起動時＋10分ごと）。
                agobot::features::general::role_shop::spawn_sweep(
                    ctx.clone(),
                    data.role_shop.clone(),
                );
                agobot::features::general::exp::spawn_vc_tick(
                    ctx.clone(),
                    data.exp.clone(),
                    data.guild_settings.clone(),
                );
                // サーバースタッツの定期更新（10分間隔、バッチ BA）。
                agobot::features::support::stats::spawn_driver(
                    ctx.clone(),
                    data.guild_settings.clone(),
                );
                // 天気の定期投稿・ニュース通知ポーリング・背景透過の結果
                // ポーリング・生存確認（fujo）の定期チェック（バッチ BF）。
                agobot::features::general::weather::spawn_tasks(
                    ctx.clone(),
                    data.weather.clone(),
                    data.guild_settings.clone(),
                );
                agobot::features::general::news::spawn_tasks(
                    ctx.clone(),
                    data.news.clone(),
                    data.guild_settings.clone(),
                );
                agobot::features::general::bg_cutout::spawn_result_poll(ctx.clone());
                agobot::features::general::seizon::spawn_checks(ctx.clone(), data.seizon.clone());
                // support 基盤・運用系の定期ドライバ（バッチ BG）。
                agobot::features::support::runtime::spawn_drivers(ctx.clone(), &data);
                Ok(data)
            })
        })
        .build();

    // Songbird（音声実行部、バッチ AZ）。録音・文字起こしのため
    // 受信音声を復号する設定で登録する。
    use songbird::SerenityInit;
    let songbird_config =
        songbird::Config::default().decode_mode(songbird::driver::DecodeMode::Decode);
    let client = serenity::ClientBuilder::new(token, intents)
        .framework(framework)
        .register_songbird_from_config(songbird_config)
        .await;
    client.unwrap().start().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    /// グローバル登録のペイロードが Python 版本番の登録内容（ハブ6本＋
    /// コンテキスト2本、説明文・引数まで）と一致することの回帰ガード。
    /// 2026-12-06 の本番切り替えで、個別機能まで一括登録してしまう差分と
    /// ハブ説明文の開発メモ混入が見つかったため固定する。
    #[test]
    fn global_registration_matches_python_production() {
        let builders = super::global_command_builders(&super::all_commands());
        let json = serde_json::to_value(&builders).unwrap();
        let arr = json.as_array().unwrap();
        let mut names: Vec<&str> = arr.iter().map(|c| c["name"].as_str().unwrap()).collect();
        names.sort();
        assert_eq!(
            names,
            vec![
                "game",
                "general",
                "help",
                "meme画像にする",
                "quick",
                "support",
                "vc",
                "引用画像にする",
            ]
        );
        let by_name = |n: &str| arr.iter().find(|c| c["name"] == n).unwrap();
        let expected_desc = [
            ("game", "ゲームの操作パネルを表示します"),
            ("general", "一般機能の操作パネルを表示します"),
            ("help", "コマンドの一覧と使い方を表示します"),
            ("quick", "全機能から検索して直接実行します"),
            ("support", "サポート機能の操作パネルを表示します"),
            ("vc", "音楽・ボイス機能の操作パネルを表示します"),
        ];
        for (name, desc) in expected_desc {
            let c = by_name(name);
            assert_eq!(c["description"], desc, "{name} の説明文");
            assert_eq!(c["integration_types"], serde_json::json!([0, 1]), "{name}");
        }
        // /general は引数なし、/quick は action 必須+補完、/help は command 任意+補完。
        assert!(by_name("general")
            .get("options")
            .map(|o| o.as_array().unwrap().is_empty())
            .unwrap_or(true));
        let quick_opts = by_name("quick")["options"].as_array().unwrap();
        assert_eq!(quick_opts.len(), 1);
        assert_eq!(quick_opts[0]["name"], "action");
        assert_eq!(quick_opts[0]["required"], true);
        assert_eq!(quick_opts[0]["autocomplete"], true);
        let help_opts = by_name("help")["options"].as_array().unwrap();
        assert_eq!(help_opts.len(), 1);
        assert_eq!(help_opts[0]["name"], "command");
        assert_eq!(help_opts[0]["autocomplete"], true);
        // /support は guild_only（contexts=[0]）。
        assert_eq!(by_name("support")["contexts"], serde_json::json!([0]));
    }
}
