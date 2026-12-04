//! support 基盤・運用系のコマンド配線（バッチ BG）。
//! 元: core/support/terminal/cog.py（!terminal / !guild）、
//! core/support/allstats/cog.py（!all_stats）、
//! core/support/log_viewer/cog.py（!logs）、
//! core/support/clear/cog.py（/clear）、
//! core/support/worldbox/cog.py（!wbstate）。
//!
//! Python 版との差分:
//! - 擬似ターミナルは PTY（pty モジュール）ではなくパイプ接続で
//!   代替する（出力の逐次表示・スレッド内入力・cancel は同じ）。
//!   対話プロンプトのエコー等、PTY 前提の表示は再現しない。
//! - all_stats のシステム値は psutil の代わりに /proc と std で
//!   集める（Linux 前提。取れない項目は 0/不明に倒す）。
//!   プロジェクト構成は .py ではなく .rs ファイルで数える。
//! - !logs の保持ログは tracing のリングバッファ（`LogLayer`）を
//!   main.rs で登録して貯める（Python 版 bot.log_buffer 相当）。
//! - /clear の一括削除は Discord の一括削除 API の制約（14日以内・
//!   2件以上）に従い、対象が1件だけのときは単体削除する。

use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ComponentInteraction, CreateActionRow, CreateAttachment, CreateButton,
    CreateEmbed, CreateInteractionResponse, CreateMessage, CreateModal, CreateThread, GuildId,
    InputTextStyle, ModalInteraction, UserId,
};
use tokio::io::AsyncWriteExt;

use crate::features::{Context, Data, Error};
use crate::logic::support::allstats::{
    cog_list_value, format_uptime, limit_field_value, FIELD_VALUE_LIMIT,
};
use crate::logic::support::clear::{
    purge_error_message, result_message, validate_clear, ClearChannelKind, ClearRequest,
};
use crate::logic::support::log_viewer::{error_message, plan_log_view, LogCommandError, LogPlan};
use crate::logic::support::terminal::{
    build_full_command, guild_list_messages, is_allowed_user, output_block, start_message,
    thread_name, truncate_output, GuildInfo,
};
use crate::logic::support::worldbox::build_state_lines;
use crate::shared::kv::KvStore;

use super::ops_state::TerminalSession;

// ---------------------------------------------------------------------
// ログリングバッファ用 tracing レイヤ（Python 版 bot.log_buffer 相当）
// ---------------------------------------------------------------------

/// tracing イベントを `[LEVEL]` 付きの行にしてリングバッファへ貯める。
pub struct LogLayer {
    buffer: Arc<super::ops_state::LogBuffer>,
}

impl LogLayer {
    pub fn new(buffer: Arc<super::ops_state::LogBuffer>) -> Self {
        LogLayer { buffer }
    }
}

struct MessageVisitor {
    message: String,
    fields: Vec<String>,
}

impl tracing::field::Visit for MessageVisitor {
    fn record_debug(&mut self, field: &tracing::field::Field, value: &dyn std::fmt::Debug) {
        if field.name() == "message" {
            self.message = format!("{value:?}");
        } else {
            self.fields.push(format!("{}={value:?}", field.name()));
        }
    }

    fn record_str(&mut self, field: &tracing::field::Field, value: &str) {
        if field.name() == "message" {
            self.message = value.to_string();
        } else {
            self.fields.push(format!("{}={value}", field.name()));
        }
    }
}

impl<S> tracing_subscriber::Layer<S> for LogLayer
where
    S: tracing::Subscriber,
{
    fn on_event(
        &self,
        event: &tracing::Event<'_>,
        _ctx: tracing_subscriber::layer::Context<'_, S>,
    ) {
        let meta = event.metadata();
        let mut visitor = MessageVisitor {
            message: String::new(),
            fields: Vec::new(),
        };
        event.record(&mut visitor);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs() as i64)
            .unwrap_or(0);
        let stamp = crate::logic::support::earthquake::isoformat_jst(now);
        let mut line = format!(
            "{stamp} [{}] {}: {}",
            meta.level(),
            meta.target(),
            visitor.message
        );
        if !visitor.fields.is_empty() {
            line.push_str(&format!(" ({})", visitor.fields.join(", ")));
        }
        self.buffer.push(line);
    }
}

// ---------------------------------------------------------------------
// !terminal / !guild（core/support/terminal/cog.py）
// ---------------------------------------------------------------------

/// 擬似ターミナルの入口パネル（許可ユーザーのみ）。
#[poise::command(prefix_command)]
pub async fn terminal(ctx: Context<'_>) -> Result<(), Error> {
    if !is_allowed_user(ctx.author().id.get()) {
        return Ok(());
    }
    let embed = CreateEmbed::new()
        .title("ラズパイ 擬似ターミナル (対話対応)")
        .description(
            "実行モードを選択してボタンを押してください。\n\
             • **BOTディレクトリ (venv)**: `~/BOT` へ移動し `venv` を有効化して実行\n\
             • **ノーマルターミナル**: 事前処理なしでそのまま実行\n\n\
             実行時に作成されるスレッド内で入力応答が可能です。",
        )
        .color(0x3498DB);
    let components = vec![CreateActionRow::Buttons(vec![
        CreateButton::new("terminal_send_button_venv")
            .label("BOTディレクトリ (venv)")
            .style(ButtonStyle::Primary),
        CreateButton::new("terminal_send_button_normal")
            .label("ノーマルターミナル")
            .style(ButtonStyle::Secondary),
    ])];
    ctx.send(
        poise::CreateReply::default()
            .embed(embed)
            .components(components),
    )
    .await?;
    Ok(())
}

/// Bot が入っているサーバーの一覧（許可ユーザーのみ）。
#[poise::command(prefix_command)]
pub async fn guild(ctx: Context<'_>) -> Result<(), Error> {
    if !is_allowed_user(ctx.author().id.get()) {
        return Ok(());
    }
    let guilds: Vec<GuildInfo> = ctx
        .serenity_context()
        .cache
        .guilds()
        .iter()
        .filter_map(|guild_id| {
            ctx.serenity_context()
                .cache
                .guild(*guild_id)
                .map(|guild| GuildInfo {
                    name: guild.name.clone(),
                    member_count: Some(guild.member_count as i64),
                    id: guild_id.get(),
                })
        })
        .collect();
    for chunk in guild_list_messages(&guilds, 1900) {
        ctx.channel_id()
            .send_message(ctx.http(), CreateMessage::new().content(chunk))
            .await?;
    }
    Ok(())
}

const TERMINAL_MODAL_VENV: &str = "terminal:modal:venv";
const TERMINAL_MODAL_NORMAL: &str = "terminal:modal:normal";

/// ターミナルのモード選択ボタン。
pub async fn handle_terminal_component(
    ctx: &serenity::Context,
    interaction: &ComponentInteraction,
) -> Result<(), Error> {
    if !is_allowed_user(interaction.user.id.get()) {
        return super::respond_ephemeral(ctx, interaction, "実行権限がありません。").await;
    }
    let normal = interaction.data.custom_id == "terminal_send_button_normal";
    let modal = CreateModal::new(
        if normal {
            TERMINAL_MODAL_NORMAL
        } else {
            TERMINAL_MODAL_VENV
        },
        "対話ターミナル実行",
    )
    .components(vec![CreateActionRow::InputText(
        serenity::CreateInputText::new(InputTextStyle::Paragraph, "実行コマンド", "command")
            .placeholder("sudo certbot や python main.py など")
            .required(true),
    )]);
    interaction
        .create_response(ctx, CreateInteractionResponse::Modal(modal))
        .await?;
    Ok(())
}

/// ターミナルのコマンド入力モーダル送信。
pub async fn handle_terminal_modal(
    ctx: &serenity::Context,
    data: &Data,
    interaction: &ModalInteraction,
) -> Result<(), Error> {
    if !is_allowed_user(interaction.user.id.get()) {
        return super::respond_ephemeral_modal(ctx, interaction, "実行権限がありません。").await;
    }
    let normal = interaction.data.custom_id == TERMINAL_MODAL_NORMAL;
    let cmd = super::modal_value(interaction, "command");
    super::defer_modal(ctx, interaction, false).await?;
    let thread = interaction
        .channel_id
        .create_thread(
            ctx,
            CreateThread::new(thread_name(&cmd, normal))
                .auto_archive_duration(serenity::AutoArchiveDuration::OneHour),
        )
        .await?;
    super::followup_modal(
        ctx,
        interaction,
        &format!("スレッドを作成しました: <#{}>", thread.id.get()),
        false,
    )
    .await?;
    spawn_terminal(
        ctx.clone(),
        data,
        thread.id,
        interaction.user.id.get(),
        cmd,
        normal,
    );
    Ok(())
}

fn target_dir() -> String {
    if let Ok(dir) = std::env::var("AGOBOT_TERMINAL_DIR") {
        return dir;
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| "~".to_string());
    format!("{home}/BOT")
}

/// 子プロセスの出力ストリームを文字列片として流す。
fn pump_output<R>(mut reader: R, tx: tokio::sync::mpsc::Sender<String>)
where
    R: tokio::io::AsyncRead + Unpin + Send + 'static,
{
    use tokio::io::AsyncReadExt;
    tokio::spawn(async move {
        let mut chunk = [0u8; 1024];
        loop {
            match reader.read(&mut chunk).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    let text = String::from_utf8_lossy(&chunk[..n]).into_owned();
                    if tx.send(text).await.is_err() {
                        break;
                    }
                }
            }
        }
    });
}

/// ターミナルセッションを実行する（パイプ接続の対話ターミナル）。
fn spawn_terminal(
    ctx: serenity::Context,
    data: &Data,
    thread_id: ChannelId,
    owner_id: u64,
    cmd: String,
    normal: bool,
) {
    let full = build_full_command(&target_dir(), &cmd, normal);
    let (tx, mut rx) = tokio::sync::mpsc::channel::<String>(32);
    data.support_ops.terminal.lock().unwrap().insert(
        thread_id.get(),
        TerminalSession {
            owner_id,
            input: tx,
        },
    );
    let ops = data.support_ops.clone();
    tokio::spawn(async move {
        let _ = thread_id
            .send_message(
                &ctx,
                CreateMessage::new().content(start_message(&cmd, normal)),
            )
            .await;
        let spawned = tokio::process::Command::new("/bin/bash")
            .arg("-c")
            .arg(&full)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn();
        let mut child = match spawned {
            Ok(child) => child,
            Err(error) => {
                let _ = thread_id
                    .send_message(
                        &ctx,
                        CreateMessage::new()
                            .content(format!("実行を開始できませんでした: {error}")),
                    )
                    .await;
                ops.terminal.lock().unwrap().remove(&thread_id.get());
                return;
            }
        };
        let mut stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let stderr = child.stderr.take();
        let output_ctx = ctx.clone();
        let output_thread = thread_id;
        let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<String>(64);
        if let Some(stdout) = stdout {
            pump_output(stdout, out_tx.clone());
        }
        if let Some(stderr) = stderr {
            pump_output(stderr, out_tx.clone());
        }
        drop(out_tx);
        let reader = tokio::spawn(async move {
            let mut buffer = String::new();
            let mut last_flush = tokio::time::Instant::now();
            loop {
                tokio::select! {
                    piece = out_rx.recv() => {
                        match piece {
                            Some(text) => {
                                buffer.push_str(&text);
                                if buffer.chars().count() > 1900 {
                                    let text = std::mem::take(&mut buffer);
                                    let _ = output_thread
                                        .send_message(
                                            &output_ctx,
                                            CreateMessage::new()
                                                .content(output_block(&truncate_output(&text))),
                                        )
                                        .await;
                                    last_flush = tokio::time::Instant::now();
                                }
                            }
                            None => break,
                        }
                    }
                    _ = tokio::time::sleep(Duration::from_millis(400)) => {
                        if !buffer.is_empty() && last_flush.elapsed() >= Duration::from_millis(400) {
                            let text = std::mem::take(&mut buffer);
                            let _ = output_thread
                                .send_message(&output_ctx, CreateMessage::new().content(output_block(&truncate_output(&text))))
                                .await;
                            last_flush = tokio::time::Instant::now();
                        }
                    }
                }
            }
            if !buffer.trim().is_empty() {
                let _ = output_thread
                    .send_message(
                        &output_ctx,
                        CreateMessage::new().content(output_block(&truncate_output(&buffer))),
                    )
                    .await;
            }
        });
        let mut killed = false;
        loop {
            tokio::select! {
                input = rx.recv() => {
                    match input {
                        Some(text) => {
                            if crate::logic::support::terminal::is_cancel_input(&text) {
                                let _ = child.kill().await;
                                let _ = thread_id
                                    .send_message(&ctx, CreateMessage::new().content("プロセスの実行を強制終了しました。"))
                                    .await;
                                killed = true;
                                break;
                            }
                            if let Some(stdin) = stdin.as_mut() {
                                let _ = stdin.write_all(format!("{text}\n").as_bytes()).await;
                                let _ = stdin.flush().await;
                            }
                        }
                        None => break,
                    }
                }
                status = child.wait() => {
                    let _ = status;
                    break;
                }
            }
        }
        if !killed {
            let _ = child.wait().await;
        }
        reader.abort();
        ops.terminal.lock().unwrap().remove(&thread_id.get());
        let _ = thread_id
            .send_message(&ctx, CreateMessage::new().content("処理が終了しました。"))
            .await;
    });
}

/// ターミナルスレッドへの発言をセッションへ転送する（runtime から呼ぶ）。
/// 転送したら true。
pub fn forward_terminal_input(data: &Data, channel_id: u64, author_id: u64, content: &str) -> bool {
    let sessions = data.support_ops.terminal.lock().unwrap();
    let Some(session) = sessions.get(&channel_id) else {
        return false;
    };
    if session.owner_id != author_id && !is_allowed_user(author_id) {
        return false;
    }
    let _ = session.input.try_send(content.trim().to_string());
    true
}

// ---------------------------------------------------------------------
// !all_stats（core/support/allstats/cog.py）
// ---------------------------------------------------------------------

fn read_proc_stat() -> (f64, i64) {
    // (CPU 使用率の目安, コア数)。使用率は /proc/stat の2回読み差分が
    // 必要なため、ここでは負荷平均から倒す簡易値を返す代わりに
    // loadavg / コア数 を使う（Python 版 psutil.cpu_percent とは
    // 測定方法が違う近似）。
    let cores = std::thread::available_parallelism()
        .map(|n| n.get() as i64)
        .unwrap_or(0);
    let load = std::fs::read_to_string("/proc/loadavg")
        .ok()
        .and_then(|text| text.split_whitespace().next()?.parse::<f64>().ok())
        .unwrap_or(0.0);
    let percent = if cores > 0 {
        (load / cores as f64 * 100.0).min(100.0)
    } else {
        0.0
    };
    (percent, cores)
}

fn read_meminfo() -> (f64, f64, f64) {
    // (総量 GB, 使用 GB, 使用率 %)
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let mut total = 0f64;
    let mut available = 0f64;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("MemTotal:") {
            total = rest
                .trim()
                .trim_end_matches("kB")
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0);
        }
        if let Some(rest) = line.strip_prefix("MemAvailable:") {
            available = rest
                .trim()
                .trim_end_matches("kB")
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0);
        }
    }
    let used = (total - available).max(0.0);
    let percent = if total > 0.0 {
        used / total * 100.0
    } else {
        0.0
    };
    (
        total / 1_048_576.0,
        used / 1_048_576.0,
        (percent * 10.0).round() / 10.0,
    )
}

fn read_disk() -> (f64, f64, f64) {
    // (総量 GB, 空き GB, 使用率 %) — statvfs を df の出力で代替する。
    let output = std::process::Command::new("df")
        .arg("--output=size,avail,pcent")
        .arg("/")
        .output();
    if let Ok(output) = output {
        let text = String::from_utf8_lossy(&output.stdout);
        if let Some(line) = text.lines().nth(1) {
            let parts: Vec<&str> = line.split_whitespace().collect();
            if parts.len() == 3 {
                let size = parts[0].parse::<f64>().unwrap_or(0.0) / 1_048_576.0;
                let avail = parts[1].parse::<f64>().unwrap_or(0.0) / 1_048_576.0;
                let percent = parts[2].trim_end_matches('%').parse::<f64>().unwrap_or(0.0);
                return (size, avail, percent);
            }
        }
    }
    (0.0, 0.0, 0.0)
}

fn process_rss_mb() -> f64 {
    let text = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb = rest
                .trim()
                .trim_end_matches("kB")
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0);
            return kb / 1024.0;
        }
    }
    0.0
}

fn git_info() -> String {
    let hash = std::process::Command::new("git")
        .args(["rev-parse", "--short", "HEAD"])
        .output();
    let msg = std::process::Command::new("git")
        .args(["log", "-1", "--pretty=%s"])
        .output();
    match (hash, msg) {
        (Ok(h), Ok(m)) if h.status.success() && m.status.success() => format!(
            "`{}`: {}",
            String::from_utf8_lossy(&h.stdout).trim(),
            String::from_utf8_lossy(&m.stdout).trim()
        ),
        _ => "Git情報が取得できませんでした".to_string(),
    }
}

fn rs_file_tree() -> String {
    // Python 版 _get_py_file_tree の .rs 版（同じ木表記・950字で省略）。
    fn has_rs_descendant(path: &std::path::Path) -> bool {
        let Ok(entries) = std::fs::read_dir(path) else {
            return false;
        };
        for entry in entries.flatten() {
            let p = entry.path();
            if p.is_dir() {
                if has_rs_descendant(&p) {
                    return true;
                }
            } else if entry.file_name().to_string_lossy().ends_with(".rs") {
                return true;
            }
        }
        false
    }
    fn build(dir: &std::path::Path, prefix: &str, lines: &mut Vec<String>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        let mut entries: Vec<_> = entries.flatten().collect();
        entries.sort_by_key(|e| {
            let p = e.path();
            (!p.is_dir(), e.file_name())
        });
        let filtered: Vec<_> = entries
            .into_iter()
            .filter(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.starts_with('.') || name == "target" {
                    return false;
                }
                let p = e.path();
                if p.is_dir() {
                    has_rs_descendant(&p)
                } else {
                    name.ends_with(".rs")
                }
            })
            .collect();
        let count = filtered.len();
        for (idx, entry) in filtered.into_iter().enumerate() {
            let is_last = idx == count - 1;
            let connector = if is_last { "└── " } else { "├── " };
            let name = entry.file_name().to_string_lossy().to_string();
            let p = entry.path();
            if p.is_dir() {
                lines.push(format!("{prefix}{connector}{name}/"));
                let new_prefix = format!("{prefix}{}", if is_last { "    " } else { "│   " });
                build(&p, &new_prefix, lines);
            } else {
                lines.push(format!("{prefix}{connector}{name}"));
            }
        }
    }
    let mut lines = Vec::new();
    build(std::path::Path::new("src"), "", &mut lines);
    let mut text = lines.join("\n");
    if text.chars().count() > 950 {
        text = format!(
            "{}\n... (省略されました)",
            text.chars().take(900).collect::<String>()
        );
    }
    if text.is_empty() {
        "`.rs` ファイルが見つかりません".to_string()
    } else {
        format!("```\n{text}\n```")
    }
}

/// システム＆Bot 総合ステータス（許可ユーザーのみ）。
#[poise::command(prefix_command, aliases("stats", "spec"))]
pub async fn all_stats(ctx: Context<'_>) -> Result<(), Error> {
    if !is_allowed_user(ctx.author().id.get()) {
        ctx.say("❌ このコマンドは許可されたユーザーのみ使用できます。")
            .await?;
        return Ok(());
    }
    let data = ctx.data();
    let uptime = format_uptime(data.started_at.elapsed().as_secs() as i64);
    let (cpu_percent, cpu_count) = read_proc_stat();
    let (mem_total, mem_used, mem_percent) = read_meminfo();
    let (disk_total, disk_free, disk_percent) = read_disk();
    let bot_mem = (process_rss_mb() * 100.0).round() / 100.0;
    let (guild_count, user_count) = {
        let cache = &ctx.serenity_context().cache;
        let ids: Vec<GuildId> = cache.guilds().to_vec();
        let mut users = 0i64;
        for id in &ids {
            if let Some(guild) = cache.guild(*id) {
                users += guild.member_count as i64;
            }
        }
        (ids.len(), users)
    };
    let cog_names: Vec<String> = vec![
        "general".to_string(),
        "game".to_string(),
        "support".to_string(),
        "vc".to_string(),
        "help".to_string(),
    ];
    let scale_head = format!(
        "**参加サーバー数:** `{guild_count}`\n**アクセスユーザー数:** `{user_count}`\n**読み込み済みモジュール ({}件):** ",
        cog_names.len()
    );
    let scale_value = cog_list_value(&scale_head, &cog_names);
    let os = format!(
        "{} {}",
        std::env::consts::OS,
        std::fs::read_to_string("/proc/sys/kernel/osrelease")
            .map(|s| s.trim().to_string())
            .unwrap_or_default()
    );
    let embed = CreateEmbed::new()
        .title("システム＆Bot総合ステータス")
        .color(0x3498DB)
        .field(
            "Bot状態",
            format!(
                "**Ping:** `{} ms`\n**稼働時間:** `{uptime}`\n**Rust:** `AGOBOT (serenity)`",
                ctx.ping().await.as_millis()
            ),
            false,
        )
        .field(
            "サーバースペック (全体)",
            format!(
                "**OS:** `{os}`\n**CPU使用率:** `{cpu_percent:.1}%` ({cpu_count} Cores)\n**RAM:** `{mem_used:.2} GB / {mem_total:.2} GB` ({mem_percent}%)\n**Disk:** `{disk_free:.2} GB 空き / {disk_total:.2} GB` ({disk_percent}%)"
            ),
            true,
        )
        .field(
            "Botプロセス (単体)",
            format!("**メモリ使用量:** `{bot_mem:.2} MB`"),
            true,
        )
        .field("Discord接続規模", limit_field_value(&scale_value, FIELD_VALUE_LIMIT), false)
        .field("最新Gitコミット", limit_field_value(&git_info(), FIELD_VALUE_LIMIT), false)
        .field(
            "プロジェクト .rs ファイル構成",
            limit_field_value(&rs_file_tree(), FIELD_VALUE_LIMIT),
            false,
        )
        .footer(serenity::CreateEmbedFooter::new(format!(
            "Requested by {}",
            ctx.author().name
        )));
    ctx.send(poise::CreateReply::default().embed(embed)).await?;
    Ok(())
}

// ---------------------------------------------------------------------
// !logs（core/support/log_viewer/cog.py）
// ---------------------------------------------------------------------

/// 保持ログの表示（許可ユーザーのみ）。`!logs [行数] [重要度]`
#[poise::command(prefix_command)]
pub async fn logs(
    ctx: Context<'_>,
    first: Option<String>,
    second: Option<String>,
) -> Result<(), Error> {
    if !crate::logic::support::log_viewer::is_log_allowed(ctx.author().id.get()) {
        ctx.say(error_message(LogCommandError::CheckFailure))
            .await?;
        return Ok(());
    }
    let mut line_count: i64 = crate::logic::support::log_viewer::DEFAULT_LINE_COUNT;
    let mut level: Option<String> = second;
    if let Some(first) = first {
        match first.parse::<i64>() {
            Ok(n) => line_count = n,
            Err(_) => {
                // 第1引数が数字でなければ重要度として扱う（Python 版は
                // 型変換エラーで BadArgument になるが、利便のため
                // `!logs ERROR` も受ける）。
                if level.is_none() {
                    level = Some(first);
                } else {
                    ctx.say(error_message(LogCommandError::BadArgument)).await?;
                    return Ok(());
                }
            }
        }
    }
    let lines = ctx.data().support_ops.log_buffer.snapshot();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let timestamp = {
        // ファイル名用 "%Y%m%d_%H%M%S"（JST）。
        let iso = crate::logic::support::earthquake::isoformat_jst(now as i64);
        iso.chars()
            .filter(|c| c.is_ascii_digit())
            .collect::<String>()
            .chars()
            .take(14)
            .collect::<String>()
    };
    match plan_log_view(&lines, line_count, level.as_deref(), &timestamp) {
        LogPlan::Message(text) => {
            ctx.say(text).await?;
        }
        LogPlan::Inline {
            content,
            all_filename,
            all_text,
        } => {
            ctx.send(
                poise::CreateReply::default()
                    .content(content)
                    .attachment(CreateAttachment::bytes(all_text, all_filename)),
            )
            .await?;
        }
        LogPlan::AllFileOnly {
            message,
            all_filename,
            all_text,
        } => {
            ctx.send(
                poise::CreateReply::default()
                    .content(message)
                    .attachment(CreateAttachment::bytes(all_text, all_filename)),
            )
            .await?;
        }
        LogPlan::BothFiles {
            message,
            all_filename,
            all_text,
            requested_filename,
            requested_text,
        } => {
            ctx.send(
                poise::CreateReply::default()
                    .content(message)
                    .attachment(CreateAttachment::bytes(all_text, all_filename))
                    .attachment(CreateAttachment::bytes(requested_text, requested_filename)),
            )
            .await?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// /clear（core/support/clear/cog.py）
// ---------------------------------------------------------------------

/// チャンネルのメッセージを一括削除する共通部（/clear と
/// /support の削除モーダルの両方から使う）。
/// 戻り値は削除件数。権限不足は Err(true)、その他は Err(false)。
pub async fn purge_channel(
    http: &serenity::Context,
    channel_id: ChannelId,
    guild_id: Option<GuildId>,
    amount: i64,
    member_id: Option<UserId>,
) -> Result<usize, bool> {
    let request = ClearRequest {
        in_guild: guild_id.is_some(),
        user_manage_messages: true,
        amount: Some(amount),
        channel: ClearChannelKind::Text,
        bot_manage_messages: true,
        bot_read_message_history: true,
    };
    if validate_clear(&request).is_err() {
        return Err(false);
    }
    let messages = channel_id
        .messages(http, serenity::GetMessages::new().limit(amount as u8))
        .await
        .map_err(|_| false)?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let targets: Vec<serenity::MessageId> = messages
        .iter()
        .filter(|m| member_id.is_none_or(|uid| m.author.id == uid))
        // 一括削除できるのは14日以内のメッセージだけ。
        .filter(|m| now as i64 - m.timestamp.unix_timestamp() < 14 * 24 * 3600)
        .map(|m| m.id)
        .collect();
    let mut deleted = 0usize;
    for chunk in targets.chunks(100) {
        if chunk.len() == 1 {
            channel_id
                .delete_message(http, chunk[0])
                .await
                .map_err(|_| false)?;
            deleted += 1;
        } else {
            channel_id
                .delete_messages(http, chunk.to_vec())
                .await
                .map_err(|_| false)?;
            deleted += chunk.len();
        }
    }
    Ok(deleted)
}

/// メッセージの一括削除（メッセージ管理権限が必要）。
#[poise::command(slash_command, guild_only)]
pub async fn clear(
    ctx: Context<'_>,
    #[min = 1]
    #[max = 100]
    amount: i64,
    member: Option<serenity::Member>,
) -> Result<(), Error> {
    let perms = crate::features::support::support_permissions(ctx.author_member().await.as_deref());
    if !perms.manage_messages {
        ctx.say("このコマンドを使うには「メッセージの管理」権限が必要です。")
            .await?;
        return Ok(());
    }
    ctx.defer().await?;
    match purge_channel(
        ctx.serenity_context(),
        ctx.channel_id(),
        ctx.guild_id(),
        amount,
        member.as_ref().map(|m| m.user.id),
    )
    .await
    {
        Ok(deleted) => {
            let name = member
                .as_ref()
                .map(|m| m.nick.clone().unwrap_or_else(|| m.user.name.clone()));
            ctx.say(result_message(name.as_deref(), deleted)).await?;
        }
        Err(forbidden) => {
            ctx.say(purge_error_message(forbidden)).await?;
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------
// !wbstate（core/support/worldbox/cog.py）
// ---------------------------------------------------------------------

/// WORLD BOX のプレイヤー状態表示（許可ユーザーのみ、隠しコマンド）。
#[poise::command(prefix_command, hide_in_help)]
pub async fn wbstate(ctx: Context<'_>, user_id: Option<String>) -> Result<(), Error> {
    if !is_allowed_user(ctx.author().id.get()) {
        return Ok(());
    }
    let raw = user_id.unwrap_or_default();
    let uid: String = raw
        .trim()
        .trim_matches(|c| c == '<' || c == '@' || c == '!' || c == '>')
        .to_string();
    if uid.is_empty() || !uid.chars().all(|c| c.is_ascii_digit()) {
        ctx.say("使い方: `!wbstate <ユーザーID>`").await?;
        return Ok(());
    }
    let owner_key = format!("discord:{uid}");
    let load = |namespace: &str, key: &str| {
        let mut store = KvStore::new(namespace);
        store.load_one(key).ok().flatten()
    };
    use crate::logic::support::worldbox as wb;
    let profile = load(wb::PROFILES_NS, &owner_key);
    let presence = load(wb::PRESENCE_NS, &owner_key);
    let save = load(wb::SAVE_NS, &owner_key);
    let balance = uid
        .parse::<u64>()
        .ok()
        .and_then(|id| ctx.data().wallet.balance(id));
    let members = load(wb::NATIONS_NS, "members");
    let nations = load(wb::NATIONS_NS, "nations");
    let mut nation_name = None;
    let mut nation_role = None;
    if let Some(membership) = members.as_ref().and_then(|m| m.get(&owner_key)) {
        nation_role = match membership.get("role") {
            Some(crate::logic::support::common::Json::Str(s)) => Some(s.clone()),
            _ => Some(String::new()),
        };
        let nation_id = match membership.get("nationId") {
            Some(crate::logic::support::common::Json::Str(s)) => s.clone(),
            Some(crate::logic::support::common::Json::Int(n)) => n.to_string(),
            _ => String::new(),
        };
        if let Some(nation) = nations.as_ref().and_then(|n| n.get(&nation_id)) {
            if let Some(crate::logic::support::common::Json::Str(name)) = nation.get("name") {
                nation_name = Some(name.clone());
            }
        }
    }
    let lines = build_state_lines(
        &uid,
        balance,
        profile.as_ref(),
        presence.as_ref(),
        save.as_ref(),
        nation_name.as_deref(),
        nation_role.as_deref(),
    );
    ctx.say(lines.join("\n")).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proc_readers_do_not_panic() {
        let _ = read_proc_stat();
        let _ = read_meminfo();
        let _ = process_rss_mb();
    }

    #[test]
    fn clear_request_validation() {
        let request = ClearRequest {
            in_guild: true,
            user_manage_messages: true,
            amount: Some(crate::logic::support::clear::MAX_CLEAR + 1),
            channel: ClearChannelKind::Text,
            bot_manage_messages: true,
            bot_read_message_history: true,
        };
        assert!(validate_clear(&request).is_err());
    }
}
