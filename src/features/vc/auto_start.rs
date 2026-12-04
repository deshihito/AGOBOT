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
//! - Python 版は各機能の _xxx_impl を捕捉コンテキストで実行し、開始
//!   メッセージをまとめて中継する。Rust 版は状態レベルで開始し、
//!   まとめの通知を1件だけ出す。
//! - ミュージックパネルは poise コマンド文脈が必要なため、自動開始では
//!   パネル本体ではなく案内メッセージを出す。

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
    let active_owned: Vec<String> = {
        let sessions = data.vc.sessions.lock().unwrap();
        match sessions.get(&guild_id) {
            Some(session) => session
                .active_features()
                .iter()
                .map(|f| f.to_string())
                .collect(),
            None => return,
        }
    };
    let active: HashSet<&str> = active_owned.iter().map(|f| f.as_str()).collect();
    let (to_start, _skipped) = plan_auto_start(&settings, &active);
    if to_start.is_empty() {
        return;
    }
    let now = data.vc.now();
    let mut started_labels: Vec<String> = Vec::new();
    for key in &to_start {
        let ok = match key.as_str() {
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
            "music_panel" => {
                // パネル本体はコマンド文脈が必要なため案内だけ出す。
                true
            }
            "global" => {
                let Some(room) = &settings.global_room else {
                    continue;
                };
                super::globalvc::join_room(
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
                .is_ok()
            }
            _ => false,
        };
        if ok {
            data.vc
                .auto_start_notes
                .lock()
                .unwrap()
                .note(guild_id as i64, key, now);
            if let Some(label) = feature_label(key) {
                started_labels.push(label.to_string());
            }
        }
    }
    if !started_labels.is_empty() && text_channel_id != 0 {
        let _ = ChannelId::new(text_channel_id)
            .send_message(
                ctx,
                serenity::CreateMessage::new().content(format!(
                    "⚙️ 自動開始: {} を開始しました。",
                    started_labels.join("、")
                )),
            )
            .await;
    }
}

/// 読み上げの自動開始（状態レベル。元: _start_tts）。
async fn start_tts(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    channel_id: u64,
    user_id: u64,
    user_name: &str,
    text_channel_id: u64,
) -> bool {
    if super::acquire_connection(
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
    .is_err()
    {
        return false;
    }
    data.vc
        .tts
        .read_channels
        .lock()
        .unwrap()
        .insert(guild_id, text_channel_id);
    true
}

/// 文字起こしの自動開始（状態レベル。元: _start_transcribe）。
#[allow(clippy::too_many_arguments)]
async fn start_transcribe(
    ctx: &serenity::Context,
    data: &Data,
    guild_id: u64,
    channel_id: u64,
    user_id: u64,
    user_name: &str,
    text_channel_id: u64,
) -> bool {
    let env = |key: &str| std::env::var(key).ok();
    if sarashina::api_keys(&env).is_empty() {
        return false;
    }
    if super::acquire_connection(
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
    .is_err()
    {
        return false;
    }
    let send_channel = ChannelId::new(text_channel_id);
    let webhook = match super::transcription::get_or_create_webhook(ctx, send_channel).await {
        Ok(webhook) => webhook,
        Err(_) => {
            super::release_connection(ctx, data, guild_id, Some("transcribe")).await;
            return false;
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
    true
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
}
