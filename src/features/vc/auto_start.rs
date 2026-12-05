//! VC 自動開始の Discord 配線。
//! 元: core/vc/auto_start.py（on_fresh_session / plan_auto_start）と
//!     core/support の vc_auto_start 設定（guild_settings の
//!     `vc_auto_start` セクション）
//!
//! 仕組み: 新しい VC セッションが作られたとき（acquire_connection の
//! 新規作成経路）に呼ばれ、設定が ON の機能（読み上げ / 文字起こし /
//! ミュージックパネル / グローバルVC）を続けて開始する。
//!
//! 既知の差分:
//! - Python 版は各機能の _xxx_impl を捕捉コンテキスト（Responder）で
//!   実行する。Rust 版の _xxx_impl 相当（tts::start_impl 等）は poise
//!   Context が必要で、acquire_connection から呼ばれるこの経路では
//!   作れないため、各機能の実開始処理（接続リース＋読み上げ対象登録、
//!   Webhook＋文字起こしセッション＋ワーカー起動、globalvc::join_room）
//!   を serenity レベルで直接実行し、成否は原本どおり開始後に検証する。
//!   まとめ通知は原本の形式（成功行「自動開始: …」／失敗行
//!   「開始できませんでした: …（理由）」）で1件に中継する。
//! - ミュージックパネルは music 側の serenity レベルの投稿関数
//!   （post_panel_serenity、駆動ループ付き）で本体をそのまま出す。

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, GuildId};

use crate::features::Data;
use crate::logic::general::ai::sarashina;
use crate::logic::support::common::Json as CommonJson;
use crate::logic::vc::auto_start::{
    feature_label, parse_auto_start_settings, plan_auto_start, RawSetting, VC_AUTO_START_SECTION,
};
use crate::logic::vc::voice_session::is_shared_feature;

/// 設定セクション（CommonJson）をロジック側の生値へ変換する。
fn raw_settings(value: &CommonJson) -> Option<Vec<(String, RawSetting)>> {
    let CommonJson::Obj(pairs) = value else {
        return None;
    };
    Some(
        pairs
            .iter()
            .map(|(key, value)| {
                let raw = match value {
                    CommonJson::Bool(b) => RawSetting::Bool(*b),
                    CommonJson::Str(s) => RawSetting::Text(s.clone()),
                    _ => RawSetting::Other,
                };
                (key.clone(), raw)
            })
            .collect(),
    )
}

/// 1機能の開始結果（元: _run_one の (ok, reason)）。
struct StartOutcome {
    ok: bool,
    reason: Option<String>,
}

impl StartOutcome {
    fn ok() -> Self {
        Self {
            ok: true,
            reason: None,
        }
    }
    fn failed(reason: impl Into<String>) -> Self {
        Self {
            ok: false,
            reason: Some(first_line_reason(&reason.into())),
        }
    }
}

/// 失敗理由の整形（元: _run_one の `reason[:120]`、先頭行のみ）。
fn first_line_reason(text: &str) -> String {
    let line = text.trim().lines().next().unwrap_or("").trim();
    let line: String = line.chars().take(120).collect();
    if line.is_empty() {
        "開始できませんでした".to_string()
    } else {
        line
    }
}

/// まとめ通知の本文行（元: on_fresh_session の lines 組み立て）。
/// 成功があれば「自動開始: …」、失敗があれば
/// 「開始できませんでした: ラベル（理由）、…」の順で最大2行。
fn summary_lines(started: &[String], failed: &[(String, String)]) -> Vec<String> {
    let mut lines = Vec::new();
    if !started.is_empty() {
        lines.push(format!("自動開始: {}", started.join("、")));
    }
    if !failed.is_empty() {
        let parts: Vec<String> = failed
            .iter()
            .map(|(label, reason)| format!("{label}（{reason}）"))
            .collect();
        lines.push(format!("開始できませんでした: {}", parts.join("、")));
    }
    lines
}

/// 新規セッション作成時の自動開始（元: on_fresh_session）。
/// acquire_connection から呼ばれる。失敗しても呼び出し側は止めない。
/// 開始した機能がさらに acquire_connection を呼ぶため、再帰を避けて
/// 戻り値を Box 化している。
#[allow(clippy::too_many_arguments)]
pub fn on_fresh_session<'a>(
    ctx: &'a serenity::Context,
    data: &'a Data,
    guild_id: u64,
    channel_id: u64,
    user_id: u64,
    user_name: &'a str,
    text_channel_id: u64,
) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()> + Send + 'a>> {
    Box::pin(on_fresh_session_inner(
        ctx,
        data,
        guild_id,
        channel_id,
        user_id,
        user_name,
        text_channel_id,
    ))
}

#[allow(clippy::too_many_arguments)]
async fn on_fresh_session_inner(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    channel_id: u64,
    user_id: u64,
    user_name: &str,
    text_channel_id: u64,
) {
    let raw = data
        .guild_settings
        .get_raw_section(guild_id as i64, VC_AUTO_START_SECTION);
    let settings = parse_auto_start_settings(raw_settings(&raw).as_deref());
    if !settings.tts && !settings.transcribe && !settings.music_panel && !settings.global {
        return;
    }
    let (session_feature, active_owned): (String, Vec<String>) = {
        let sessions = data.vc.sessions.lock().unwrap();
        match sessions.get(&guild_id) {
            Some(session) => (
                session.feature.clone(),
                session
                    .active_features()
                    .iter()
                    .map(|f| f.to_string())
                    .collect(),
            ),
            None => return,
        }
    };
    // 排他機能のセッションでは共有機能を開始できない（原本どおり）。
    if !is_shared_feature(&session_feature) {
        return;
    }
    // VC に人がいなければ開始しない（原本どおり）。ギルドがキャッシュに
    // 無い場合は判定できないため、そのまま進める。
    if let Some(guild) = ctx.cache.guild(GuildId::new(guild_id)) {
        let has_human = guild.voice_states.values().any(|vs| {
            vs.channel_id == Some(ChannelId::new(channel_id))
                && vs.member.as_ref().map(|m| !m.user.bot).unwrap_or(false)
        });
        if !has_human {
            return;
        }
    }
    let active: HashSet<&str> = active_owned.iter().map(|f| f.as_str()).collect();
    let (to_start, skipped) = plan_auto_start(&settings, &active);
    if to_start.is_empty() && skipped.is_empty() {
        return;
    }
    let now = data.vc.now();
    // 結果は (キー, 成功, 理由) で集め、最後に原本形式でまとめて中継する。
    let mut results: Vec<(String, bool, Option<String>)> = Vec::new();
    for (key, reason) in &skipped {
        results.push((key.clone(), false, Some(reason.clone())));
    }
    for key in &to_start {
        // 自前で開始・表示まで済んでいる機能は二重に開始しない
        // （元: _run_one の _consume_self_started）。
        let self_started =
            data.vc
                .auto_start_notes
                .lock()
                .unwrap()
                .consume(guild_id as i64, key, now);
        let outcome = if self_started {
            StartOutcome::ok()
        } else {
            match key.as_str() {
                "tts" => {
                    start_tts(
                        ctx,
                        data,
                        guild_id,
                        channel_id,
                        user_id,
                        user_name,
                        text_channel_id,
                    )
                    .await
                }
                "transcribe" => {
                    start_transcribe(
                        ctx,
                        data,
                        guild_id,
                        channel_id,
                        user_id,
                        user_name,
                        text_channel_id,
                    )
                    .await
                }
                "music_panel" => start_music_panel(ctx, data, guild_id, text_channel_id).await,
                "global" => {
                    let Some(room) = &settings.global_room else {
                        continue;
                    };
                    match super::globalvc::join_room(
                        ctx,
                        data,
                        guild_id,
                        channel_id,
                        text_channel_id,
                        room,
                        settings.global_password.as_deref(),
                        user_id,
                        user_name,
                    )
                    .await
                    {
                        Ok(_) => {
                            // 原本 _start_global と同じく、セッションに
                            // global が付いているかで成否を検証する。
                            let joined = data
                                .vc
                                .sessions
                                .lock()
                                .unwrap()
                                .get(&guild_id)
                                .map(|s| s.active_features().contains(&"global"))
                                .unwrap_or(false);
                            if joined {
                                StartOutcome::ok()
                            } else {
                                StartOutcome::failed("開始できませんでした")
                            }
                        }
                        Err(message) => StartOutcome::failed(message),
                    }
                }
                _ => StartOutcome::failed("開始できませんでした"),
            }
        };
        results.push((key.clone(), outcome.ok, outcome.reason));
    }
    let started: Vec<String> = results
        .iter()
        .filter(|(_, ok, _)| *ok)
        .filter_map(|(key, _, _)| feature_label(key).map(str::to_string))
        .collect();
    let failed: Vec<(String, String)> = results
        .iter()
        .filter(|(_, ok, _)| !*ok)
        .filter_map(|(key, _, reason)| {
            feature_label(key).map(|label| {
                (
                    label.to_string(),
                    reason
                        .clone()
                        .unwrap_or_else(|| "開始できませんでした".to_string()),
                )
            })
        })
        .collect();
    let lines = summary_lines(&started, &failed);
    if !lines.is_empty() && text_channel_id != 0 {
        // まとめ通知は平文ではなく Embed で送る（原本 as_embed_v2(we())）。
        let _ = ChannelId::new(text_channel_id)
            .send_message(
                ctx,
                serenity::CreateMessage::new().embed(
                    serenity::CreateEmbed::new()
                        .description(lines.join("\n"))
                        .color(0xFFFFFF),
                ),
            )
            .await;
    }
}

/// ミュージックパネルの自動開始（元: _start_music_panel）。
///
/// music のパネル本体を serenity レベルで投稿し（駆動ループ付き）、
/// 原本どおり「パネル参照（panel_message）が立ったか」で成否を検証する。
async fn start_music_panel(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    text_channel_id: u64,
) -> StartOutcome {
    if text_channel_id == 0 {
        return StartOutcome::failed("開始できませんでした");
    }
    match super::music::post_panel_serenity(ctx, data, guild_id, text_channel_id).await {
        Ok(_) => {
            let posted = data
                .vc
                .music_guild(guild_id)
                .lock()
                .unwrap()
                .panel_ref
                .is_some();
            if posted {
                StartOutcome::ok()
            } else {
                StartOutcome::failed("開始できませんでした")
            }
        }
        Err(error) => StartOutcome::failed(format!("{error}")),
    }
}

/// 読み上げの自動開始（元: _start_tts）。
/// tts::start_impl は poise Context が必要なため、実開始処理
/// （接続リースの確保＋読み上げ対象チャンネルの登録）を直接行い、
/// 原本どおり「読み上げ対象に登録されたか」で成否を検証する。
#[allow(clippy::too_many_arguments)]
async fn start_tts(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    channel_id: u64,
    user_id: u64,
    user_name: &str,
    text_channel_id: u64,
) -> StartOutcome {
    if let Err(message) = super::acquire_connection(
        ctx,
        data,
        guild_id,
        channel_id,
        "tts",
        user_id,
        user_name,
        text_channel_id,
    )
    .await
    {
        return StartOutcome::failed(message);
    }
    data.vc
        .tts
        .read_channels
        .lock()
        .unwrap()
        .insert(guild_id, text_channel_id);
    let registered = data
        .vc
        .tts
        .read_channels
        .lock()
        .unwrap()
        .contains_key(&guild_id);
    if registered {
        StartOutcome::ok()
    } else {
        StartOutcome::failed("開始できませんでした")
    }
}

/// 文字起こしの自動開始（元: _start_transcribe）。
/// transcription::start_impl は poise Context が必要なため、実開始処理
/// （接続リース＋Webhook＋セッション登録＋ワーカー起動）を直接行い、
/// 原本どおり「セッションが登録されたか」で成否を検証する。
#[allow(clippy::too_many_arguments)]
async fn start_transcribe(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    channel_id: u64,
    user_id: u64,
    user_name: &str,
    text_channel_id: u64,
) -> StartOutcome {
    let env = |key: &str| std::env::var(key).ok();
    if sarashina::api_keys(&env).is_empty() {
        // transcription::start_impl がキー無し時に返す文面と同じ。
        return StartOutcome::failed("この機能は現在利用できません。");
    }
    if let Err(message) = super::acquire_connection(
        ctx,
        data,
        guild_id,
        channel_id,
        "transcribe",
        user_id,
        user_name,
        text_channel_id,
    )
    .await
    {
        return StartOutcome::failed(message);
    }
    let send_channel = ChannelId::new(text_channel_id);
    let webhook = match super::transcription::get_or_create_webhook(ctx, send_channel).await {
        Ok(webhook) => webhook,
        Err(error) => {
            super::release_connection(ctx, data, guild_id, Some("transcribe")).await;
            return StartOutcome::failed(format!("{error}"));
        }
    };
    let mut names = HashMap::new();
    let mut avatars = HashMap::new();
    if let Some(guild) = ctx.cache.guild(GuildId::new(guild_id)) {
        for (member_id, voice_state) in &guild.voice_states {
            if voice_state.channel_id == Some(ChannelId::new(channel_id)) {
                if let Some(member) = &voice_state.member {
                    names.insert(member_id.get(), member.display_name().to_string());
                    avatars.insert(
                        member_id.get(),
                        Some(
                            member
                                .user
                                .avatar_url()
                                .unwrap_or_else(|| member.user.default_avatar_url()),
                        ),
                    );
                }
            }
        }
    }
    let generation = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0);
    let session = Arc::new(super::transcription::TranscriptionSession {
        buffers: std::sync::Mutex::new(HashMap::new()),
        names: std::sync::Mutex::new(names),
        avatars: std::sync::Mutex::new(avatars),
        target_channel_id: text_channel_id,
        webhook,
        notice_sent: std::sync::Mutex::new(false),
        generation,
    });
    data.vc
        .transcription
        .lock()
        .unwrap()
        .insert(guild_id, session);
    tokio::spawn(super::transcription::worker(
        ctx.clone(),
        data.vc.clone(),
        guild_id,
        generation,
    ));
    let registered = data
        .vc
        .transcription
        .lock()
        .unwrap()
        .contains_key(&guild_id);
    if registered {
        StartOutcome::ok()
    } else {
        StartOutcome::failed("開始できませんでした")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_settings_conversion() {
        let value = CommonJson::Obj(vec![
            ("tts".into(), CommonJson::Bool(true)),
            ("global_room".into(), CommonJson::Str("雑談".into())),
            ("other".into(), CommonJson::Int(3)),
        ]);
        let raw = raw_settings(&value).unwrap();
        let settings = parse_auto_start_settings(Some(&raw));
        assert!(settings.tts);
        assert_eq!(settings.global_room.as_deref(), Some("雑談"));
        assert_eq!(raw[2].1, RawSetting::Other);
        assert!(raw_settings(&CommonJson::Null).is_none());
    }

    #[test]
    fn summary_lines_follow_python_format() {
        // 原本 on_fresh_session の lines 組み立て。
        assert!(summary_lines(&[], &[]).is_empty());
        assert_eq!(
            summary_lines(&["読み上げ".into(), "文字起こし".into()], &[]),
            ["自動開始: 読み上げ、文字起こし"]
        );
        assert_eq!(
            summary_lines(
                &["読み上げ".into()],
                &[("グローバルVC".into(), "ルーム名が未設定".into(),)],
            ),
            [
                "自動開始: 読み上げ",
                "開始できませんでした: グローバルVC（ルーム名が未設定）",
            ]
        );
        assert_eq!(
            summary_lines(&[], &[("ミュージックパネル".into(), "理由".into())]),
            ["開始できませんでした: ミュージックパネル（理由）"]
        );
    }

    #[test]
    fn reason_is_first_line_and_truncated() {
        // 原本 _run_one: 捕捉した開始メッセージの先頭行、最大120字。
        assert_eq!(first_line_reason("1行目\n2行目"), "1行目");
        assert_eq!(first_line_reason("  前後空白  \n次"), "前後空白");
        assert_eq!(first_line_reason(""), "開始できませんでした");
        let long = "あ".repeat(200);
        assert_eq!(first_line_reason(&long).chars().count(), 120);
    }
}
