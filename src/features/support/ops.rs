//! support 基盤・運用系のコマンド配線（バッチ BG）。
//! 元: core/support/terminal/cog.py（!terminal / !guild）、
//! core/support/allstats/cog.py（!all_stats）、
//! core/support/log_viewer/cog.py（!logs）、
//! core/support/clear/cog.py（/clear）、
//! core/support/worldbox/cog.py（!wbstate）。
//!
//! Python 版との差分:
//! - 擬似ターミナルは PTY（openpty）で接続する（Python 版と同じ。
//!   出力の送出タイミングも 0.2 秒ポーリング＋無データ時に送出の
//!   原本規則どおり）。
//! - all_stats のシステム値は psutil と同じ定義で /proc・statvfs・
//!   uname から集める（CPU は 0.5 秒間隔の2回読み差分、メモリ使用量は
//!   total-free-buffers-cached、ディスクは statvfs、Bot プロセスの
//!   CPU 使用率は前回計測からの差分）。プロジェクト構成は原本どおり
//!   .py ファイルで数える。バージョン行だけは実行系が違うため
//!   Rust 表記に読み替える（読み込み済みモジュール名も同様）。
//! - !logs の保持ログは tracing のリングバッファ（`LogLayer`）を
//!   main.rs で登録して貯める（Python 版 bot.log_buffer 相当）。
//! - /clear の一括削除は Discord の一括削除 API の制約（14日以内・
//!   2件以上）に従い、対象が1件だけのときは単体削除する。

use std::sync::Arc;
use std::time::Duration;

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
use poise::serenity_prelude as serenity;
use serenity::{
    ButtonStyle, ChannelId, ComponentInteraction, CreateActionRow, CreateAttachment, CreateButton,
    CreateEmbed, CreateInteractionResponse, CreateMessage, CreateModal, CreateThread, GuildId,
    InputTextStyle, ModalInteraction, UserId,
};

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

/// PTY の master 側（Python 版 pty.openpty + os.set_blocking(False)）。
/// 戻り値: (master, slave) の raw fd。失敗時は -1。
fn open_pty_pair() -> (i32, i32) {
    let mut master: libc::c_int = -1;
    let mut slave: libc::c_int = -1;
    let rc = unsafe {
        libc::openpty(
            &mut master,
            &mut slave,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
        )
    };
    if rc != 0 {
        return (-1, -1);
    }
    unsafe {
        let flags = libc::fcntl(master, libc::F_GETFL);
        libc::fcntl(master, libc::F_SETFL, flags | libc::O_NONBLOCK);
    }
    (master, slave)
}

/// PTY 読み取りスレッド（Python 版 read_output 相当）: 0.2 秒ポーリング
/// で master を読み、データが無いポーリングでバッファを送出する
/// （空白だけのバッファは送らない）。プロセス終了＋データ無しで
/// ループを抜け、子プロセスを回収してからチャンネルを閉じる。
fn pty_reader_loop(
    master: std::fs::File,
    child: std::sync::Arc<std::sync::Mutex<std::process::Child>>,
    out_tx: tokio::sync::mpsc::Sender<String>,
) {
    use std::io::Read;
    let mut reader = &master;
    let mut buffer = String::new();
    let mut chunk = [0u8; 1024];
    loop {
        let data = match reader.read(&mut chunk) {
            Ok(0) => None,
            Ok(n) => Some(String::from_utf8_lossy(&chunk[..n]).into_owned()),
            Err(_) => None, // WouldBlock / EIO は「データ無し」として扱う
        };
        let has_data = data.is_some();
        if let Some(text) = data {
            buffer.push_str(&text);
        }
        if !buffer.is_empty() && !has_data {
            let text = std::mem::take(&mut buffer);
            if !text.trim().is_empty() && out_tx.blocking_send(text).is_err() {
                break;
            }
        }
        let exited = child
            .lock()
            .map(|mut child| child.try_wait().map(|s| s.is_some()).unwrap_or(false))
            .unwrap_or(false);
        if exited && !has_data {
            break;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    if let Ok(mut child) = child.lock() {
        let _ = child.wait();
    }
}

/// ターミナルセッションを実行する（PTY 接続の対話ターミナル。
/// Python 版 run_interactive_terminal と同じ: PTY のエコー・
/// プロンプト表示を含め、端末前提の対話がそのまま動く）。
fn spawn_terminal(
    ctx: serenity::Context,
    data: &Data,
    thread_id: ChannelId,
    owner_id: u64,
    cmd: String,
    normal: bool,
) {
    use std::os::unix::io::FromRawFd;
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
        let (master_fd, slave_fd) = open_pty_pair();
        if master_fd < 0 {
            let _ = thread_id
                .send_message(
                    &ctx,
                    CreateMessage::new().content("PTYを開けませんでした。"),
                )
                .await;
            ops.terminal.lock().unwrap().remove(&thread_id.get());
            return;
        }
        let spawned = unsafe {
            let stdin = std::process::Stdio::from_raw_fd(libc::dup(slave_fd));
            let stdout = std::process::Stdio::from_raw_fd(libc::dup(slave_fd));
            let stderr = std::process::Stdio::from_raw_fd(slave_fd);
            std::process::Command::new("/bin/bash")
                .arg("-c")
                .arg(&full)
                .stdin(stdin)
                .stdout(stdout)
                .stderr(stderr)
                .spawn()
        };
        let child = match spawned {
            Ok(child) => std::sync::Arc::new(std::sync::Mutex::new(child)),
            Err(error) => {
                unsafe { libc::close(master_fd) };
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
        let master = std::sync::Arc::new(unsafe { std::fs::File::from_raw_fd(master_fd) });
        let (out_tx, mut out_rx) = tokio::sync::mpsc::channel::<String>(64);
        match master.try_clone() {
            Ok(reader_file) => {
                let child = child.clone();
                std::thread::spawn(move || pty_reader_loop(reader_file, child, out_tx));
            }
            // 複製できない場合は読み取りスレッドなし（チャンネルが
            // すぐ閉じて終了処理へ進む）。
            Err(_) => drop(out_tx),
        }
        let _ = thread_id
            .send_message(
                &ctx,
                CreateMessage::new().content(start_message(&cmd, normal)),
            )
            .await;
        let mut writer_alive = true;
        loop {
            tokio::select! {
                piece = out_rx.recv() => {
                    match piece {
                        Some(text) => {
                            let _ = thread_id
                                .send_message(
                                    &ctx,
                                    CreateMessage::new()
                                        .content(output_block(&truncate_output(&text))),
                                )
                                .await;
                        }
                        // 読み取りスレッド終了 = プロセス終了。
                        None => break,
                    }
                }
                input = rx.recv() => {
                    match input {
                        Some(text) => {
                            if crate::logic::support::terminal::is_cancel_input(&text) {
                                if let Ok(mut child) = child.lock() {
                                    let _ = child.kill();
                                }
                                let _ = thread_id
                                    .send_message(&ctx, CreateMessage::new().content("プロセスの実行を強制終了しました。"))
                                    .await;
                                // 終了は読み取りスレッド側のチャンネル
                                // クローズで検出する（Python 版は wait 後に
                                // タスクを畳む）。
                                continue;
                            }
                            if writer_alive {
                                use std::io::Write;
                                let mut file = &*master;
                                if file.write_all(format!("{text}\n").as_bytes()).is_err() {
                                    writer_alive = false;
                                }
                            }
                        }
                        // 入力チャンネルが閉じてもプロセスは走らせ続ける
                        // （Python 版のリスナーはセッション終了まで生きる）。
                        None => break,
                    }
                }
            }
        }
        // Python 版: process.wait() の後に 0.5 秒待ってから畳む。
        tokio::time::sleep(Duration::from_millis(500)).await;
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

/// Python の float 表示（round 済み値を str() した形）。末尾の 0 は
/// 落とすが小数第1位は残す（42.0 → "42.0"、3.70 → "3.7"、3.75 → "3.75"）。
fn py_float(value: f64, digits: usize) -> String {
    let text = format!("{value:.digits$}");
    if let Some(dot) = text.find('.') {
        let trimmed = text.trim_end_matches('0');
        if trimmed.len() <= dot + 1 {
            return format!("{}.0", &text[..dot]);
        }
        return trimmed.to_string();
    }
    text
}

/// /proc/stat の cpu 行 → (合計, idle+iowait)。psutil の cpu_times 相当。
fn parse_cpu_times(text: &str) -> Option<(u64, u64)> {
    let line = text.lines().find(|l| l.starts_with("cpu "))?;
    let fields: Vec<u64> = line[3..]
        .split_whitespace()
        .filter_map(|part| part.parse().ok())
        .collect();
    if fields.len() < 5 {
        return None;
    }
    let total: u64 = fields.iter().take(10).sum();
    Some((total, fields[3] + fields[4]))
}

/// 2回の cpu サンプル間の使用率（psutil.cpu_percent(interval=0.5) 相当）。
fn cpu_percent_between(before: (u64, u64), after: (u64, u64)) -> f64 {
    let total = after.0 as f64 - before.0 as f64;
    if total <= 0.0 {
        return 0.0;
    }
    let idle = after.1 as f64 - before.1 as f64;
    ((100.0 * (1.0 - idle / total) * 10.0).round() / 10.0).max(0.0)
}

fn read_meminfo() -> (f64, f64, f64) {
    // (総量 GB, 使用 GB, 使用率 %) — psutil.virtual_memory 相当。
    // used = total - free - buffers - cached（cached は SReclaimable
    // 込み）、percent = (total - available) / total * 100。
    let text = std::fs::read_to_string("/proc/meminfo").unwrap_or_default();
    let field = |name: &str| -> f64 {
        for line in text.lines() {
            if let Some(rest) = line.strip_prefix(name) {
                return rest
                    .trim()
                    .trim_end_matches("kB")
                    .trim()
                    .parse::<f64>()
                    .unwrap_or(0.0);
            }
        }
        0.0
    };
    let total = field("MemTotal:");
    let free = field("MemFree:");
    let available = field("MemAvailable:");
    let buffers = field("Buffers:");
    let cached = field("Cached:") + field("SReclaimable:");
    let used = (total - free - buffers - cached).max(0.0);
    let percent = if total > 0.0 {
        (total - available) / total * 100.0
    } else {
        0.0
    };
    (total / 1_048_576.0, used / 1_048_576.0, percent)
}

fn read_disk() -> (f64, f64, f64) {
    // (総量 GB, 空き GB, 使用率 %) — psutil.disk_usage("/") 相当。
    // statvfs: total=f_blocks、free=f_bavail、used=f_blocks-f_bfree、
    // percent=used/(used+free)。
    let total;
    let free;
    let used;
    unsafe {
        let path = std::ffi::CString::new("/").unwrap();
        let mut st: libc::statvfs = std::mem::zeroed();
        if libc::statvfs(path.as_ptr(), &mut st) != 0 {
            return (0.0, 0.0, 0.0);
        }
        let frsize = st.f_frsize as f64;
        total = st.f_blocks as f64 * frsize;
        free = st.f_bavail as f64 * frsize;
        used = (st.f_blocks as f64 - st.f_bfree as f64) * frsize;
    }
    let percent = if used + free > 0.0 {
        used / (used + free) * 100.0
    } else {
        0.0
    };
    (total / 1_073_741_824.0, free / 1_073_741_824.0, percent)
}

/// 自プロセスの累計 CPU 時間（秒）。/proc/self/stat の utime+stime。
fn process_cpu_seconds() -> f64 {
    let text = std::fs::read_to_string("/proc/self/stat").unwrap_or_default();
    // comm は括弧内に空白を含みうるため、最後の ')' 以降を数える。
    let after = text.rsplit(')').next().unwrap_or("");
    let fields: Vec<&str> = after.split_whitespace().collect();
    // fields[0]=state（全体の3番目）なので utime(14番目)=fields[11]、
    // stime(15番目)=fields[12]。
    let ticks = |index: usize| {
        fields
            .get(index)
            .and_then(|value| value.parse::<f64>().ok())
            .unwrap_or(0.0)
    };
    let hz = unsafe { libc::sysconf(libc::_SC_CLK_TCK) } as f64;
    (ticks(11) + ticks(12)) / if hz > 0.0 { hz } else { 100.0 }
}

/// psutil.Process().cpu_percent(interval=None) 相当: 初回は 0.0、
/// 以降は前回計測からの CPU 時間増分 ÷ 実時間増分 × 100（コア数で
/// 割らないため 100% を超えうる）。
fn process_cpu_percent() -> f64 {
    static LAST: std::sync::Mutex<Option<(f64, std::time::Instant)>> = std::sync::Mutex::new(None);
    let ticks = process_cpu_seconds();
    let now = std::time::Instant::now();
    let mut last = LAST.lock().unwrap();
    let percent = match *last {
        Some((prev_ticks, prev_at)) => {
            let dt = now.duration_since(prev_at).as_secs_f64();
            if dt > 0.0 {
                ((ticks - prev_ticks) / dt * 100.0 * 10.0).round() / 10.0
            } else {
                0.0
            }
        }
        None => 0.0,
    };
    *last = Some((ticks, now));
    percent.max(0.0)
}

/// platform.system() + platform.release() 相当（uname）。
fn os_name_release() -> String {
    unsafe {
        let mut uts: libc::utsname = std::mem::zeroed();
        if libc::uname(&mut uts) == 0 {
            let text = |field: &[libc::c_char]| {
                std::ffi::CStr::from_ptr(field.as_ptr())
                    .to_string_lossy()
                    .into_owned()
            };
            return format!("{} {}", text(&uts.sysname), text(&uts.release));
        }
    }
    String::new()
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

/// カレントディレクトリ以下を走査して logic 側のツリーモデルを作る
/// （Python 版 _get_py_file_tree の入力側）。表示の絞り込み・並び替え・
/// 省略は logic::support::allstats::py_file_tree が原本どおりに行う。
/// 走査コスト抑制のため、非表示ディレクトリと巨大なビルド成果物
/// （target）には降りない（表示結果は変わらない範囲の実用上の prune）。
fn fs_tree_entries(
    dir: &std::path::Path,
    depth: usize,
) -> Vec<crate::logic::support::allstats::TreeEntry> {
    use crate::logic::support::allstats::TreeEntry;
    if depth > 16 {
        return Vec::new();
    }
    let Ok(read) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for entry in read.flatten() {
        let name = entry.file_name().to_string_lossy().to_string();
        let path = entry.path();
        let is_dir = path.is_dir();
        let pruned = name.starts_with('.')
            || matches!(
                name.as_str(),
                "target" | ".venv" | "venv" | "__pycache__" | ".pytest_cache" | "env"
            );
        let children = if is_dir && !pruned {
            fs_tree_entries(&path, depth + 1)
        } else {
            Vec::new()
        };
        out.push(TreeEntry {
            name,
            is_dir,
            children,
        });
    }
    out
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
    // psutil.cpu_percent(interval=0.5) 相当: 0.5 秒間隔の2回読み差分。
    let cpu_before = std::fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|text| parse_cpu_times(&text));
    tokio::time::sleep(Duration::from_millis(500)).await;
    let cpu_after = std::fs::read_to_string("/proc/stat")
        .ok()
        .and_then(|text| parse_cpu_times(&text));
    let cpu_percent = match (cpu_before, cpu_after) {
        (Some(before), Some(after)) => cpu_percent_between(before, after),
        _ => 0.0,
    };
    let cpu_count = std::thread::available_parallelism()
        .map(|n| n.get() as i64)
        .unwrap_or(0);
    let (mem_total, mem_used, mem_percent) = read_meminfo();
    let (disk_total, disk_free, disk_percent) = read_disk();
    let bot_mem = (process_rss_mb() * 100.0).round() / 100.0;
    let bot_cpu = process_cpu_percent();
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
    let os = os_name_release();
    // 経済プール（Python 版 CirculationCog.economy_store.snapshot() 相当）。
    let pool = data.gambling.lock().unwrap().pool_snapshot();
    let pool_value = format!(
        "**採掘プール:** `{} AGO`\n**国庫:** `{} AGO`\n**還流累計:** `{} AGO`\n**国庫からの還流累計:** `{} AGO`\n**バンクロール支払累計:** `{} AGO`",
        crate::logic::general::wallet::fmt_thousands(pool.pool),
        crate::logic::general::wallet::fmt_thousands(pool.treasury),
        crate::logic::general::wallet::fmt_thousands(pool.total_recycled),
        crate::logic::general::wallet::fmt_thousands(pool.total_released),
        crate::logic::general::wallet::fmt_thousands(pool.total_house_paid),
    );
    let embed = CreateEmbed::new()
        .title("システム＆Bot総合ステータス")
        .color(0x3498DB)
        .timestamp(serenity::Timestamp::now())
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
                "**OS:** `{os}`\n**CPU使用率:** `{}%` ({cpu_count} Cores)\n**RAM:** `{} GB / {} GB` ({}%)\n**Disk:** `{} GB 空き / {} GB` ({}%)",
                py_float(cpu_percent, 1),
                py_float(mem_used, 2),
                py_float(mem_total, 2),
                py_float(mem_percent, 1),
                py_float(disk_free, 2),
                py_float(disk_total, 2),
                py_float(disk_percent, 1),
            ),
            true,
        )
        .field(
            "Botプロセス (単体)",
            format!(
                "**メモリ使用量:** `{} MB`\n**CPU使用率:** `{}%`",
                py_float(bot_mem, 2),
                py_float(bot_cpu, 1),
            ),
            true,
        )
        .field("Discord接続規模", limit_field_value(&scale_value, FIELD_VALUE_LIMIT), false)
        .field("経済プール", pool_value, false)
        .field("最新Gitコミット", limit_field_value(&git_info(), FIELD_VALUE_LIMIT), false)
        .field(
            "プロジェクト .py ファイル構成",
            limit_field_value(
                &crate::logic::support::allstats::py_file_tree(&fs_tree_entries(
                    std::path::Path::new("."),
                    0,
                )),
                FIELD_VALUE_LIMIT,
            ),
            false,
        )
        .footer(
            serenity::CreateEmbedFooter::new(format!("Requested by {}", ctx.author().name))
                .icon_url(ctx.author().face()),
        );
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
        let _ = read_meminfo();
        let _ = read_disk();
        let _ = process_rss_mb();
        let _ = process_cpu_seconds();
        let _ = os_name_release();
    }

    #[test]
    fn py_float_matches_python_str() {
        assert_eq!(py_float(42.0, 1), "42.0");
        assert_eq!(py_float(42.3, 1), "42.3");
        assert_eq!(py_float(3.7, 2), "3.7");
        assert_eq!(py_float(3.75, 2), "3.75");
        assert_eq!(py_float(0.0, 2), "0.0");
        assert_eq!(py_float(100.0, 1), "100.0");
    }

    #[test]
    fn cpu_percent_uses_idle_and_iowait() {
        // user nice system idle iowait irq softirq steal guest guest_nice
        let before = parse_cpu_times("cpu  100 0 100 800 0 0 0 0 0 0\n").unwrap();
        let after = parse_cpu_times("cpu  200 0 200 1600 100 0 0 0 0 0\n").unwrap();
        // total Δ=1100、idle+iowait Δ=900 → busy 200/1100 = 18.2%
        assert_eq!(cpu_percent_between(before, after), 18.2);
        assert_eq!(cpu_percent_between(after, after), 0.0);
        assert!(parse_cpu_times("cpu0 1 2 3\n").is_none());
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
