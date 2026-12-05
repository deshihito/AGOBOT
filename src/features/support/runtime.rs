//! support の常駐処理（メッセージ執行・収集・定期ドライバ）。
//! 元: core/support/ 配下の各 Cog のリスナーと tasks.loop 群
//! （bot_control / honeypot / sticky / globalchat / server_analytics /
//! person_analysis / server_setup の on_guild_join、status_updater /
//! bot_status / public_ranking / muted / daily_report / earthquake /
//! quest / sns のポーリング）。

use std::sync::Arc;
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, CreateAttachment, CreateMessage, CreateWebhook, ExecuteWebhook, GuildId, Message,
    Reaction, UserId, VoiceState,
};

use crate::features::Data;
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::earthquake;
use crate::logic::support::globalchat;
use crate::logic::support::{bot_control, honeypot, sticky};

use super::ops_state::{now_unix, SupportOpsState};
use super::{panels2, GuildSettingsStore};

// ---------------------------------------------------------------------
// メッセージ執行（main.rs の Message から呼ばれる）
// ---------------------------------------------------------------------

/// メッセージ1件に対する support 側の常駐処理。
/// Python 版の各 on_message リスナーと同じ順序で実行する
/// （terminal 入力転送 → bot_control → honeypot → sticky →
/// globalchat → 分析収集）。
pub async fn handle_message(ctx: &serenity::Context, data: &Data, msg: &Message) {
    let Some(guild_id) = msg.guild_id else {
        return;
    };
    // ターミナルへの入力転送（対象なら消費する）。
    if !msg.author.bot
        && super::ops::forward_terminal_input(
            data,
            msg.channel_id.get(),
            msg.author.id.get(),
            &msg.content,
        )
    {
        return;
    }
    let gid = guild_id.get() as i64;
    // 他ボットの発言制限（bot 著者のみ対象）。
    if msg.author.bot {
        enforce_bot_control(ctx, data, msg, gid).await;
    }
    if msg.author.bot || msg.webhook_id.is_some() {
        return;
    }
    // ハニーポット（ソフトバン）。
    handle_honeypot(ctx, data, msg, gid).await;
    // スティッキー再送。
    handle_sticky(ctx, data, msg, gid).await;
    // グローバルチャット中継。
    handle_globalchat(ctx, data, msg, guild_id).await;
    // 分析の収集（server_analytics / person_analysis）。
    record_analytics_message(ctx, data, msg, gid).await;
}

/// bot_control の執行（元: bot_fixer.py の on_message_bot_control）。
async fn enforce_bot_control(ctx: &serenity::Context, data: &Data, msg: &Message, gid: i64) {
    let store = data.guild_settings.clone();
    let section = store.get_raw_section(gid, bot_control::BOT_CONTROL_SECTION);
    let converted = super::ops_state::to_bot_control(&section);
    let entries = bot_control::normalize_settings(&converted);
    if entries.is_empty() {
        return;
    }
    let reason = {
        let mut counter = data.support_ops.bot_rate_counter.lock().unwrap();
        bot_control::plan(
            &entries,
            gid,
            msg.author.id.get() as i64,
            msg.channel_id.get() as i64,
            &mut counter,
            now_unix() as f64,
        )
    };
    if let Some(reason) = reason {
        tracing::info!(
            "bot_control によりメッセージを削除しました (reason={reason}, guild={gid}, bot={})",
            msg.author.id
        );
        let _ = msg.delete(&ctx.http).await;
    }
}

/// ハニーポットの処理（元: entry.py の _handle_honeypot_message）。
async fn handle_honeypot(ctx: &serenity::Context, data: &Data, msg: &Message, gid: i64) {
    let store = data.guild_settings.clone();
    let raw = honeypot_section(&store, gid);
    let settings = honeypot::get_honeypot_settings(&raw);
    let trigger = {
        let Some(guild) = msg.guild(&ctx.cache) else {
            return;
        };
        let Some(member) = guild.members.get(&msg.author.id) else {
            return;
        };
        let perms = member_permissions(ctx, &guild, member);
        let exempt = honeypot::ExemptPermissions {
            administrator: perms.administrator(),
            manage_guild: perms.manage_guild(),
            ban_members: perms.ban_members(),
        };
        honeypot::should_trigger(
            &settings,
            msg.channel_id.get() as i64,
            msg.author.bot,
            exempt,
        )
    };
    if !trigger {
        return;
    }
    let _ = msg.delete(&ctx.http).await;
    let reason = "ハニーポットチャンネルへの投稿";
    if guild_id_ban(ctx, guild_id_of(msg), msg.author.id, reason).await {
        let _ = guild_id_unban(ctx, guild_id_of(msg), msg.author.id).await;
        tracing::info!(
            "ハニーポットによりソフトバンを実行しました (guild={gid}, user={})",
            msg.author.id
        );
    }
}

fn guild_id_of(msg: &Message) -> GuildId {
    msg.guild_id.unwrap_or_default()
}

async fn guild_id_ban(
    ctx: &serenity::Context,
    guild_id: GuildId,
    user_id: UserId,
    reason: &str,
) -> bool {
    guild_id
        .ban_with_reason(&ctx.http, user_id, 7, reason)
        .await
        .is_ok()
}

async fn guild_id_unban(ctx: &serenity::Context, guild_id: GuildId, user_id: UserId) -> bool {
    guild_id.unban(&ctx.http, user_id).await.is_ok()
}

fn honeypot_section(
    store: &GuildSettingsStore,
    gid: i64,
) -> crate::logic::support::honeypot::HoneypotRaw {
    let section = store.get_raw_section(gid, honeypot::HONEYPOT_SECTION);
    let raw_id = |key: &str| match section.get(key) {
        Some(CommonJson::Int(n)) => crate::logic::support::honeypot::RawId::Int(*n),
        Some(CommonJson::Bool(b)) => crate::logic::support::honeypot::RawId::Bool(*b),
        Some(_) => crate::logic::support::honeypot::RawId::Other,
        None => crate::logic::support::honeypot::RawId::Missing,
    };
    crate::logic::support::honeypot::HoneypotRaw {
        channel_id: raw_id("channel_id"),
        message_id: raw_id("message_id"),
        enabled: match section.get("enabled") {
            Some(CommonJson::Bool(b)) => Some(*b),
            _ => None,
        },
    }
}

/// スティッキーの再送（元: entry.py の _resend_sticky）。
/// ギルド単位の再送ロックはスティッキー用の静的ロックで近似する。
async fn handle_sticky(ctx: &serenity::Context, data: &Data, msg: &Message, gid: i64) {
    let store = data.guild_settings.clone();
    let raw = sticky_raw(&store, gid);
    let settings = sticky::get_sticky_settings(&raw);
    if settings.channel_id != Some(msg.channel_id.get() as i64) || !sticky::should_send(&settings) {
        return;
    }
    static LOCKS: std::sync::OnceLock<
        tokio::sync::Mutex<std::collections::HashMap<i64, Arc<tokio::sync::Mutex<()>>>>,
    > = std::sync::OnceLock::new();
    let locks = LOCKS.get_or_init(|| tokio::sync::Mutex::new(std::collections::HashMap::new()));
    let lock = {
        let mut guard = locks.lock().await;
        guard
            .entry(gid)
            .or_insert_with(|| Arc::new(tokio::sync::Mutex::new(())))
            .clone()
    };
    let _held = lock.lock().await;
    // 再送中に設定が変わっていることがあるため読み直す。
    let store = data.guild_settings.clone();
    let raw = sticky_raw(&store, gid);
    let settings = sticky::get_sticky_settings(&raw);
    if settings.channel_id != Some(msg.channel_id.get() as i64) || !sticky::should_send(&settings) {
        return;
    }
    let _ = panels2::send_sticky_panel(ctx, data, gid).await;
}

pub(crate) fn sticky_raw(
    store: &GuildSettingsStore,
    gid: i64,
) -> crate::logic::support::sticky::StickyRaw {
    use crate::logic::support::sticky::RawValue;
    let section = store.get_raw_section(gid, sticky::STICKY_SECTION);
    let raw = |key: &str| match section.get(key) {
        Some(CommonJson::Int(n)) => RawValue::Int(*n),
        Some(CommonJson::Bool(b)) => RawValue::Bool(*b),
        Some(CommonJson::Str(s)) => RawValue::Str(s.clone()),
        Some(_) => RawValue::Other,
        None => RawValue::Missing,
    };
    crate::logic::support::sticky::StickyRaw {
        channel_id: raw("channel_id"),
        message_id: raw("message_id"),
        enabled: raw("enabled"),
        content: raw("content"),
    }
}

// ---------------------------------------------------------------------
// グローバルチャット中継（元: globalchat.py の GlobalChatCog.on_message）
// ---------------------------------------------------------------------

async fn handle_globalchat(ctx: &serenity::Context, data: &Data, msg: &Message, guild_id: GuildId) {
    if msg.webhook_id.is_some() {
        return;
    }
    let connected = {
        let store = data.support_ops.globalchat.lock().unwrap();
        store.channels.contains(&(msg.channel_id.get() as i64))
    };
    if !connected {
        return;
    }
    let gid = guild_id.get() as i64;
    if msg.content.contains('@') {
        let _ = msg
            .react(
                &ctx.http,
                serenity::ReactionType::Custom {
                    animated: false,
                    id: serenity::EmojiId::new(1490986584676368535),
                    name: Some("failed".to_string()),
                },
            )
            .await;
        return;
    }
    let store = data.guild_settings.clone();
    let settings = globalchat_settings_of(&store, gid);
    let mut words: Vec<&str> = globalchat::DEFAULT_NG_WORDS.to_vec();
    words.extend(settings.ng_words.iter().map(String::as_str));
    if let Some(word) = globalchat::find_ng_word(&msg.content, &words) {
        notify_ng_sender(ctx, data, msg, word).await;
        return;
    }
    if globalchat::is_blocked_by(&settings, msg.author.id.get() as i64, gid) {
        return;
    }
    // レート制限（連投）。check は (転送可否, 残り秒, 初回か) を返す。
    let (allowed, _remaining, first) = {
        let mut store = data.support_ops.globalchat.lock().unwrap();
        store.limiter.check(msg.author.id.get() as i64, mono_now())
    };
    if !allowed {
        if first {
            let _ = msg
                .reply(
                    &ctx.http,
                    format!(
                        "{} 送信が速すぎます。少し待ってから送信してください。",
                        crate::logic::support::emojis::CROCK
                    ),
                )
                .await;
        }
        return;
    }
    // 転送先の収集（接続チャンネルのうち自ギルド以外）。
    // チャンネル→ギルドの対応はキャッシュから引く。
    let targets: Vec<(u64, u64)> = {
        let store = data.support_ops.globalchat.lock().unwrap();
        let mut found: Vec<(u64, u64)> = Vec::new();
        for channel_raw in store.channels.iter().copied() {
            let channel_id = ChannelId::new(channel_raw as u64);
            if channel_id == msg.channel_id {
                continue;
            }
            for guild_id_cached in ctx.cache.guilds() {
                if guild_id_cached == guild_id {
                    continue;
                }
                let in_guild = ctx
                    .cache
                    .guild(guild_id_cached)
                    .map(|guild| guild.channels.contains_key(&channel_id))
                    .unwrap_or(false);
                if in_guild {
                    found.push((channel_raw as u64, guild_id_cached.get()));
                    break;
                }
            }
        }
        found
    };
    if targets.is_empty() {
        return;
    }
    let source_name = msg
        .guild(&ctx.cache)
        .map(|guild| guild.name.clone())
        .unwrap_or_default();
    let username = format!("{} [{}]", msg.author.display_name(), source_name);
    let avatar = msg.author.face();
    let mut dead: Vec<i64> = Vec::new();
    for (channel_raw, target_guild_raw) in targets {
        let target_channel = ChannelId::new(channel_raw);
        // 送信先ギルドのブロック・NG 判定。
        let target_settings = globalchat_settings_of(&store, target_guild_raw as i64);
        if globalchat::is_blocked_by(&target_settings, msg.author.id.get() as i64, gid) {
            continue;
        }
        let mut target_words: Vec<&str> = globalchat::DEFAULT_NG_WORDS.to_vec();
        target_words.extend(target_settings.ng_words.iter().map(String::as_str));
        if globalchat::find_ng_word(&msg.content, &target_words).is_some() {
            continue;
        }
        // Webhook の取得（無ければ作る。権限が無ければ失敗して次へ）。
        let Ok(webhooks) = target_channel.webhooks(&ctx.http).await else {
            if target_channel.to_channel(&ctx.http).await.is_err() {
                dead.push(channel_raw as i64);
            }
            continue;
        };
        let webhook = match webhooks
            .iter()
            .find(|hook| hook.name.as_deref() == Some("GlobalChat-Webhook"))
            .cloned()
        {
            Some(hook) => hook,
            None => {
                let builder = CreateWebhook::new("GlobalChat-Webhook");
                match target_channel.create_webhook(&ctx.http, builder).await {
                    Ok(hook) => hook,
                    Err(_) => continue,
                }
            }
        };
        let builder = ExecuteWebhook::new()
            .content(&msg.content)
            .username(&username)
            .avatar_url(&avatar);
        let _ = webhook.execute(&ctx.http, false, builder).await;
    }
    if !dead.is_empty() {
        let mut store = data.support_ops.globalchat.lock().unwrap();
        for channel_raw in dead {
            store.set_connection(channel_raw, false);
        }
    }
}

fn globalchat_settings_of(store: &GuildSettingsStore, gid: i64) -> globalchat::GlobalChatSettings {
    let section = store.get_raw_section(gid, globalchat::SECTION);
    let scalars = |key: &str| -> Vec<globalchat::RawScalar> {
        match section.get(key) {
            Some(CommonJson::Arr(items)) => items
                .iter()
                .map(|item| match item {
                    CommonJson::Int(n) => globalchat::RawScalar::Int(*n),
                    CommonJson::Str(s) => globalchat::RawScalar::Str(s.clone()),
                    CommonJson::Bool(b) => globalchat::RawScalar::Bool(*b),
                    _ => globalchat::RawScalar::Other,
                })
                .collect(),
            _ => Vec::new(),
        }
    };
    globalchat::GlobalChatSettings::from_raw(
        &scalars("ng_words"),
        &scalars("blocked_users"),
        &scalars("blocked_guilds"),
    )
}

/// NG ワード検出時の送信者通知（元: _notify_sender）。
async fn notify_ng_sender(ctx: &serenity::Context, data: &Data, msg: &Message, _word: &str) {
    let _ = data;
    let text = "あなたのメッセージにはNGワードが含まれているため、グローバルチャットに送信されませんでした。";
    let dm = CreateMessage::new().content(text);
    if msg.author.direct_message(&ctx.http, dm).await.is_ok() {
        return;
    }
    let _ = msg
        .react(
            &ctx.http,
            serenity::ReactionType::Custom {
                animated: false,
                id: serenity::EmojiId::new(1490986584676368535),
                name: Some("failed".to_string()),
            },
        )
        .await;
}

// ---------------------------------------------------------------------
// 分析の収集（server_analytics / person_analysis）
// ---------------------------------------------------------------------

/// メッセージの対象ユーザー（返信先の著者＋メンション、自分と Bot を除く）。
/// 元: server_analytics/metrics.py の message_targets。
fn message_targets(msg: &Message) -> Vec<u64> {
    let mut targets: Vec<u64> = Vec::new();
    let mut push = |user: &serenity::User| {
        if user.id != msg.author.id && !user.bot && !targets.contains(&user.id.get()) {
            targets.push(user.id.get());
        }
    };
    if let Some(referenced) = &msg.referenced_message {
        push(&referenced.author);
    }
    for user in &msg.mentions {
        push(user);
    }
    targets
}

/// カスタム絵文字とユニコード絵文字の抽出（元: metrics.extract_emojis）。
fn extract_emojis(content: &str) -> Vec<String> {
    let mut found: Vec<String> = Vec::new();
    let bytes = content.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'<' {
            // <a?:name:id> のカスタム絵文字。
            let rest = &content[i..];
            let name_start = if rest.starts_with("<a:") {
                Some(3)
            } else if rest.starts_with("<:") {
                Some(2)
            } else {
                None
            };
            if let Some(offset) = name_start {
                let inner = &rest[offset..];
                if let Some(end) = inner.find('>') {
                    let body = &inner[..end];
                    if let Some((name, id)) = body.rsplit_once(':') {
                        if !name.is_empty() && id.chars().all(|c| c.is_ascii_digit()) {
                            found.push(format!(":{name}:"));
                            i += offset + end + 1;
                            continue;
                        }
                    }
                }
            }
        }
        i += 1;
    }
    for ch in content.chars() {
        let cp = ch as u32;
        let is_emoji = matches!(cp,
            0x1F300..=0x1F5FF | 0x1F600..=0x1F64F | 0x1F680..=0x1F6FF
            | 0x1F700..=0x1F77F | 0x1F780..=0x1F7FF | 0x1F800..=0x1F8FF
            | 0x1F900..=0x1F9FF | 0x1FA00..=0x1FAFF | 0x2600..=0x26FF
            | 0x2700..=0x27BF | 0x1F1E6..=0x1F1FF);
        if is_emoji {
            found.push(ch.to_string());
        }
    }
    found
}

fn analytics_enabled(store: &GuildSettingsStore, gid: i64) -> bool {
    let section = store.get_raw_section(gid, "server_analytics");
    !matches!(section.get("enabled"), Some(CommonJson::Bool(false)))
}

fn person_enabled(store: &GuildSettingsStore, gid: i64) -> bool {
    let section = store.get_raw_section(gid, "person_analysis");
    matches!(section.get("enabled"), Some(CommonJson::Bool(true)))
}

/// server_analytics と person_analysis へのメッセージ記録。
async fn record_analytics_message(_ctx: &serenity::Context, data: &Data, msg: &Message, gid: i64) {
    if !matches!(
        msg.kind,
        serenity::MessageType::Regular | serenity::MessageType::InlineReply
    ) {
        return;
    }
    let store = data.guild_settings.clone();
    let targets = message_targets(msg);
    if analytics_enabled(&store, gid) {
        let date = super::ops_state::jst_today_key(now_unix() as f64);
        let hour = super::ops_state::jst_hour(now_unix() as f64);
        let mut store_inner = data.support_ops.analytics.lock().unwrap();
        let entry = store_inner.guild_entry(gid);
        if entry.get("started_at").is_none() {
            super::ops_state::set_obj_field(
                entry,
                "started_at",
                CommonJson::Str(earthquake::isoformat_jst(now_unix())),
            );
        }
        record_day(entry, &date, |day| {
            bump(day, "messages");
            bump_user(day, "users", msg.author.id.get());
            if hour < 24 {
                if let Some(CommonJson::Arr(hours)) = super::ops_state::obj_get_mut(day, "hours") {
                    if let Some(slot) = hours.get_mut(hour) {
                        if let CommonJson::Int(n) = slot {
                            *slot = CommonJson::Int(*n + 1);
                        }
                    }
                }
            }
            for target in &targets {
                bump_user(day, "mentioned", *target);
            }
            for emoji in extract_emojis(&msg.content) {
                bump_user_str(day, "emojis", &emoji);
            }
        });
        store_inner.mark_dirty();
        store_inner.flush();
    }
    if person_enabled(&store, gid) {
        let hour = super::ops_state::jst_hour(now_unix() as f64);
        let author = msg.author.id.get().to_string();
        let mut store_inner = data.support_ops.person.lock().unwrap();
        let entry = store_inner.guild_entry(gid);
        if entry.get("started_at").is_none() {
            super::ops_state::set_obj_field(
                entry,
                "started_at",
                CommonJson::Str(earthquake::isoformat_jst(now_unix())),
            );
        }
        // 辺の記録。
        if !matches!(entry.get("edges"), Some(CommonJson::Obj(_))) {
            super::ops_state::set_obj_field(entry, "edges", CommonJson::Obj(Vec::new()));
        }
        if let Some(CommonJson::Obj(from_map)) = super::ops_state::obj_get_mut(entry, "edges") {
            if from_map.iter().all(|(k, _)| k != &author) {
                from_map.push((author.clone(), CommonJson::Obj(Vec::new())));
            }
            if let Some((_, tos)) = from_map.iter_mut().find(|(k, _)| *k == author) {
                for target in &targets {
                    super::ops_state::bump_counter(tos, &target.to_string());
                }
            }
        }
        // 時間帯ヒストグラム（相手がいなくても数える）。
        if entry.get("hours").is_none() {
            super::ops_state::set_obj_field(entry, "hours", CommonJson::Obj(Vec::new()));
        }
        if let Some(CommonJson::Obj(map)) = super::ops_state::obj_get_mut(entry, "hours") {
            if map.iter().all(|(k, _)| k != &author) {
                map.push((
                    author.clone(),
                    CommonJson::Arr(vec![CommonJson::Int(0); 24]),
                ));
            }
            if let Some((_, CommonJson::Arr(slots))) = map.iter_mut().find(|(k, _)| *k == author) {
                let current = match slots.get(hour) {
                    Some(CommonJson::Int(n)) => *n,
                    _ => 0,
                };
                if let Some(slot) = slots.get_mut(hour) {
                    *slot = CommonJson::Int(current + 1);
                }
            }
        }
        store_inner.mark_dirty();
        store_inner.flush();
    }
}

fn bump(day: &mut CommonJson, key: &str) {
    let current = match day.get(key) {
        Some(CommonJson::Int(n)) => *n,
        _ => 0,
    };
    super::ops_state::set_obj_field(day, key, CommonJson::Int(current + 1));
}

fn bump_user(day: &mut CommonJson, key: &str, user_id: u64) {
    bump_user_str(day, key, &user_id.to_string());
}

fn bump_user_str(day: &mut CommonJson, key: &str, name: &str) {
    if !matches!(day.get(key), Some(CommonJson::Obj(_))) {
        super::ops_state::set_obj_field(day, key, CommonJson::Obj(Vec::new()));
    }
    if let Some(map) = super::ops_state::obj_get_mut(day, key) {
        super::ops_state::bump_counter(map, name);
    }
}

/// 日エントリへ記録する（{"days": {date: {...}}} 形式、保持35日）。
fn record_day(entry: &mut CommonJson, date: &str, f: impl FnOnce(&mut CommonJson)) {
    if !matches!(entry.get("days"), Some(CommonJson::Obj(_))) {
        super::ops_state::set_obj_field(entry, "days", CommonJson::Obj(Vec::new()));
    }
    // 保持期間を超えた日の掃除（35日）。
    if let Some(CommonJson::Obj(pairs)) = super::ops_state::obj_get_mut(entry, "days") {
        let cutoff = {
            let parts: Vec<i64> = date
                .split('-')
                .filter_map(|part| part.parse().ok())
                .collect();
            let today = if parts.len() == 3 {
                crate::logic::support::server_analytics::Date {
                    year: parts[0] as i32,
                    month: parts[1] as u32,
                    day: parts[2] as u32,
                }
            } else {
                crate::logic::support::server_analytics::Date {
                    year: 1970,
                    month: 1,
                    day: 1,
                }
            };
            today.add_days(-35).iso_key()
        };
        pairs.retain(|(key, _)| key.as_str() >= cutoff.as_str());
        if pairs.iter().all(|(k, _)| k != date) {
            pairs.push((date.to_string(), default_day()));
        }
        if let Some((_, day)) = pairs.iter_mut().find(|(k, _)| k == date) {
            f(day);
        }
    }
}

fn default_day() -> CommonJson {
    CommonJson::Obj(vec![
        ("messages".to_string(), CommonJson::Int(0)),
        ("users".to_string(), CommonJson::Obj(Vec::new())),
        ("vc_seconds".to_string(), CommonJson::Obj(Vec::new())),
        ("emojis".to_string(), CommonJson::Obj(Vec::new())),
        ("reacted".to_string(), CommonJson::Obj(Vec::new())),
        ("mentioned".to_string(), CommonJson::Obj(Vec::new())),
        ("new_members".to_string(), CommonJson::Int(0)),
        (
            "hours".to_string(),
            CommonJson::Arr(vec![CommonJson::Int(0); 24]),
        ),
    ])
}

// ---------------------------------------------------------------------
// リアクション / メンバー / VC の収集
// ---------------------------------------------------------------------

/// リアクション追加の収集（元: server_analytics の on_reaction_add）。
pub async fn handle_reaction_add(ctx: &serenity::Context, data: &Data, reaction: &Reaction) {
    let Some(guild_id) = reaction.guild_id else {
        return;
    };
    let Some(user_id) = reaction.user_id else {
        return;
    };
    let gid = guild_id.get() as i64;
    let store = data.guild_settings.clone();
    if !analytics_enabled(&store, gid) {
        return;
    }
    // リアクションした人と著者の bot 判定のためメッセージを取得する。
    let Ok(message) = reaction
        .channel_id
        .message(&ctx.http, reaction.message_id)
        .await
    else {
        return;
    };
    if message.author.bot || message.author.id == user_id {
        return;
    }
    if let Some(member) = reaction.member.as_ref() {
        if member.user.bot {
            return;
        }
    }
    let date = super::ops_state::jst_today_key(now_unix() as f64);
    let mut store_inner = data.support_ops.analytics.lock().unwrap();
    let entry = store_inner.guild_entry(gid);
    record_day(entry, &date, |day| {
        bump_user(day, "reacted", message.author.id.get());
    });
    store_inner.mark_dirty();
    store_inner.flush();
}

/// メンバー参加の収集（元: server_analytics の on_member_join）。
pub async fn handle_member_join(data: &Data, guild_id: GuildId, is_bot: bool) {
    if is_bot {
        return;
    }
    let gid = guild_id.get() as i64;
    let store = data.guild_settings.clone();
    if !analytics_enabled(&store, gid) {
        return;
    }
    let date = super::ops_state::jst_today_key(now_unix() as f64);
    let mut store_inner = data.support_ops.analytics.lock().unwrap();
    let entry = store_inner.guild_entry(gid);
    record_day(entry, &date, |day| {
        bump(day, "new_members");
    });
    store_inner.mark_dirty();
    store_inner.flush();
}

/// VC 滞在の収集（元: server_analytics の on_voice_state_update）。
pub async fn handle_voice_state_update(
    data: &Data,
    guild_id: Option<GuildId>,
    user_id: UserId,
    is_bot: bool,
    old: Option<&VoiceState>,
    new: &VoiceState,
) {
    if is_bot {
        return;
    }
    let Some(guild_id) = guild_id.or(new.guild_id) else {
        return;
    };
    let gid = guild_id.get() as i64;
    let key = (gid, user_id.get() as i64);
    let old_channel = old.and_then(|state| state.channel_id);
    let new_channel = new.channel_id;
    match (old_channel, new_channel) {
        (None, Some(_)) => {
            let mut joined = data.support_ops.vc_joined.lock().unwrap();
            joined.insert(key, now_unix() as f64);
        }
        (Some(_), None) => {
            let started = {
                let mut joined = data.support_ops.vc_joined.lock().unwrap();
                joined.remove(&key)
            };
            let Some(started) = started else {
                return;
            };
            let seconds = (now_unix() as f64 - started) as i64;
            if seconds <= 0 {
                return;
            }
            let store = data.guild_settings.clone();
            if !analytics_enabled(&store, gid) {
                return;
            }
            let date = super::ops_state::jst_today_key(now_unix() as f64);
            let mut store_inner = data.support_ops.analytics.lock().unwrap();
            let entry = store_inner.guild_entry(gid);
            record_day(entry, &date, |day| {
                if !matches!(day.get("vc_seconds"), Some(CommonJson::Obj(_))) {
                    super::ops_state::set_obj_field(day, "vc_seconds", CommonJson::Obj(Vec::new()));
                }
                if let Some(map) = super::ops_state::obj_get_mut(day, "vc_seconds") {
                    let uid = user_id.get().to_string();
                    let current = match map.get(&uid) {
                        Some(CommonJson::Int(n)) => *n,
                        _ => 0,
                    };
                    super::ops_state::set_obj_field(map, &uid, CommonJson::Int(current + seconds));
                }
            });
            store_inner.mark_dirty();
            store_inner.flush();
        }
        _ => {}
    }
}

// ---------------------------------------------------------------------
// サーバー参加時の導入メッセージ（元: server_setup の on_guild_join）
// ---------------------------------------------------------------------

/// 新規参加ギルドへの導入メッセージ送信。
pub async fn handle_guild_join(ctx: &serenity::Context, data: &Data, guild: &serenity::Guild) {
    use crate::logic::support::server_setup;
    let gid = guild.id.get() as i64;
    let store = data.guild_settings.clone();
    let onboarding = store.get_raw_section(gid, "onboarding");
    let onboarding_json = super::ops_state::to_server_setup(&onboarding);
    if server_setup::welcomed_recently(Some(&onboarding_json), now_unix() as f64) {
        return;
    }
    // 送信先チャンネルの候補（テキスト系、位置順）。
    let me_id = ctx.cache.current_user().id;
    let mut channels: Vec<&serenity::GuildChannel> = guild
        .channels
        .values()
        .filter(|channel| {
            matches!(
                channel.kind,
                serenity::ChannelType::Text | serenity::ChannelType::News
            )
        })
        .collect();
    channels.sort_by_key(|channel| (channel.position, channel.id.get()));
    let to_info = |channel: &serenity::GuildChannel| server_setup::ChannelInfo {
        id: channel.id.get() as i64,
        position: channel.position as i64,
        name: Some(channel.name.clone()),
        perms: channel_perms_for(guild, channel, me_id),
    };
    let system = guild.system_channel_id.map(|id| {
        let channel = guild.channels.get(&id);
        server_setup::ChannelInfo {
            id: id.get() as i64,
            position: channel.map(|c| c.position as i64).unwrap_or(0),
            name: channel.map(|c| c.name.clone()),
            perms: channel
                .map(|c| channel_perms_for(guild, c, me_id))
                .unwrap_or_default(),
        }
    });
    let infos: Vec<server_setup::ChannelInfo> = channels.iter().map(|c| to_info(c)).collect();
    let Some(channel_id_raw) = server_setup::pick_welcome_channel_v2(system.as_ref(), &infos, true)
    else {
        tracing::info!("あいさつを送れるチャンネルがありません: guild={gid}");
        return;
    };
    let channel_id = ChannelId::new(channel_id_raw as u64);
    let (embed, components) = panels2::welcome_message(data, gid, true);
    let builder = CreateMessage::new().embed(embed).components(components);
    let Ok(message) = channel_id.send_message(&ctx.http, builder).await else {
        tracing::warn!("あいさつを送れませんでした: guild={gid}");
        return;
    };
    let now = now_unix();
    let mono = mono_now();
    store.update_raw_section(
        gid,
        "onboarding",
        &[
            (
                "welcome_message_id".to_string(),
                Some(CommonJson::Int(message.id.get() as i64)),
            ),
            (
                "channel_id".to_string(),
                Some(CommonJson::Int(channel_id_raw)),
            ),
            (
                "welcomed_at".to_string(),
                Some(CommonJson::Str(earthquake::isoformat_jst(now))),
            ),
            ("version".to_string(), Some(CommonJson::Int(2))),
        ],
        mono,
    );
    // localization 側のパネルメッセージ ID も更新する。
    store.update_raw_section(
        gid,
        "localization",
        &[(
            "panel_message_id".to_string(),
            Some(CommonJson::Int(message.id.get() as i64)),
        )],
        mono,
    );
}

/// チャンネルでの Bot の権限（上書き適用）。
fn channel_perms_for(
    guild: &serenity::Guild,
    channel: &serenity::GuildChannel,
    me_id: UserId,
) -> crate::logic::support::server_setup::Perms {
    let Some(member) = guild.members.get(&me_id) else {
        return Default::default();
    };
    let permissions = guild.user_permissions_in(channel, member);
    panels2::perms_from_serenity(permissions)
}

/// メンバーのギルド権限（ロール合算。Member::permissions の deprecated 回避）。
fn member_permissions(
    _ctx: &serenity::Context,
    guild: &serenity::Guild,
    member: &serenity::Member,
) -> serenity::Permissions {
    if guild.owner_id == member.user.id {
        return serenity::Permissions::all();
    }
    let mut permissions = guild
        .roles
        .get(&serenity::RoleId::new(guild.id.get()))
        .map(|role| role.permissions)
        .unwrap_or_default();
    for role_id in &member.roles {
        if let Some(role) = guild.roles.get(role_id) {
            permissions |= role.permissions;
        }
    }
    if permissions.administrator() {
        return serenity::Permissions::all();
    }
    permissions
}

// ---------------------------------------------------------------------
// 定期ドライバ（元: 各 Cog の tasks.loop）
// ---------------------------------------------------------------------

/// 日報の購読トグル（/general マネーパネルのボタンから使う想定）。
/// 戻り値はトグル後の購読状態。
/// TODO: general パネル側のボタン接続（general:daily_report）は
/// general パネルの配線側でこの関数を呼ぶ形に差し替えること。
pub fn toggle_daily_report(data: &Data, user_id: u64) -> bool {
    let mut store = data.support_ops.daily_report.lock().unwrap();
    let next = crate::logic::support::daily_report::toggle(&mut store.state, &user_id.to_string());
    store.flush();
    next
}

/// 全ドライバを起動する（main.rs の setup から1回呼ぶ）。
/// Data 全体は Arc 化できないため、各ドライバには必要な Arc 部品だけを渡す。
pub fn spawn_drivers(ctx: serenity::Context, data: &Data) {
    let ops = data.support_ops.clone();
    let settings = data.guild_settings.clone();
    spawn_status_updater(ctx.clone(), ops.clone());
    spawn_bot_status(ctx.clone(), ops.clone());
    spawn_public_ranking(ctx.clone(), data.exp.clone(), settings.clone());
    spawn_muted_expiry(ctx.clone(), ops.clone());
    spawn_daily_report(
        ctx.clone(),
        ops.clone(),
        data.wallet.clone(),
        data.market.clone(),
        data.items.clone(),
        data.workshop.clone(),
    );
    spawn_earthquake(ctx.clone(), ops.clone(), settings.clone());
    spawn_quest(ctx.clone(), ops.clone(), settings.clone());
    spawn_sns(ctx, settings);
}

/// ステータス表示の更新（元: status_updater.py、10分ごと）。
fn spawn_status_updater(ctx: serenity::Context, ops: Arc<SupportOpsState>) {
    use crate::logic::support::status_updater as logic;
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(600));
        interval.tick().await;
        loop {
            interval.tick().await;
            let guild_refs: Vec<(i64, i64, String)> = ctx
                .cache
                .guilds()
                .iter()
                .filter_map(|guild_id| {
                    ctx.cache.guild(*guild_id).map(|guild| {
                        (
                            guild.id.get() as i64,
                            guild.member_count as i64,
                            guild.name.clone(),
                        )
                    })
                })
                .collect();
            let guilds: Vec<(i64, i64, &str)> = guild_refs
                .iter()
                .map(|(id, count, name)| (*id, *count, name.as_str()))
                .collect();
            let guild_count = guilds.len();
            let (count, guild_name) = logic::resolve_count("total", None, &guilds);
            let text = logic::build_status_text(
                "メンバー数: {count}人",
                count,
                guild_name.as_deref(),
                guild_count,
            );
            let (kind, _custom) = logic::resolve_activity_kind(logic::STATUS_MODE);
            let last = ops.status_last_text.lock().unwrap().clone();
            if logic::should_skip_update(false, last.as_deref(), &text) {
                continue;
            }
            let activity = match kind {
                logic::ActivityKind::Playing => serenity::ActivityData::playing(&text),
                logic::ActivityKind::Listening => serenity::ActivityData::listening(&text),
                logic::ActivityKind::Watching => serenity::ActivityData::watching(&text),
                logic::ActivityKind::Competing => serenity::ActivityData::competing(&text),
                logic::ActivityKind::Custom => serenity::ActivityData::custom(&text),
            };
            ctx.set_activity(Some(activity));
            *ops.status_last_text.lock().unwrap() = Some(text);
        }
    });
}

/// 起動時刻（bot_status の started_at 用）。
fn started_at_iso() -> String {
    use std::sync::OnceLock;
    static STARTED: OnceLock<f64> = OnceLock::new();
    let started = *STARTED.get_or_init(|| now_unix() as f64);
    earthquake::isoformat_jst(started as i64)
}

/// /proc/self/status から RSS（MB）を読む。
fn process_rss_mb() -> Option<f64> {
    let text = std::fs::read_to_string("/proc/self/status").ok()?;
    for line in text.lines() {
        if let Some(rest) = line.strip_prefix("VmRSS:") {
            let kb: f64 = rest.trim().trim_end_matches("kB").trim().parse().ok()?;
            return Some(kb / 1024.0);
        }
    }
    None
}

/// bot_status スナップショットの書き出し（元: bot_status.py、5分ごと）。
fn spawn_bot_status(ctx: serenity::Context, ops: Arc<SupportOpsState>) {
    use crate::logic::support::bot_status as logic;
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(60)).await;
        let store = super::EntryStore::new(logic::NAMESPACE);
        let mut interval = tokio::time::interval(Duration::from_secs(300));
        loop {
            interval.tick().await;
            let guild_count = ctx.cache.guilds().len() as i64;
            let mut member_count: i64 = 0;
            let mut cached_users: std::collections::HashSet<u64> = std::collections::HashSet::new();
            for guild_id in ctx.cache.guilds() {
                if let Some(guild) = ctx.cache.guild(guild_id) {
                    member_count += guild.member_count as i64;
                    for user_id in guild.members.keys() {
                        cached_users.insert(user_id.get());
                    }
                }
            }
            let now_text = earthquake::isoformat_jst(now_unix());
            let to_bs = |value: CommonJson| super::ops_state::to_bot_status(&value);
            let rss_json = process_rss_mb().map(|mb| to_bs(CommonJson::Num(mb)));
            let snapshot = logic::build_snapshot(
                Some(&to_bs(CommonJson::Int(guild_count))),
                Some(&to_bs(CommonJson::Int(member_count))),
                None,
                Some(&started_at_iso()),
                &now_text,
                rss_json.as_ref(),
                Some(&to_bs(CommonJson::Int(member_count))),
                Some(&to_bs(CommonJson::Int(cached_users.len() as i64))),
            );
            // 時間別コマンド数の集計（usage から）。
            let cmd_hours = {
                let usage = ops.usage.lock().unwrap();
                let pairs: Vec<(String, logic::Json)> = usage
                    .data
                    .hourly
                    .iter()
                    .map(|(hour, bucket)| {
                        (
                            hour.clone(),
                            logic::Json::Int(bucket.commands + bucket.actions),
                        )
                    })
                    .collect();
                logic::Json::Obj(pairs)
            };
            let previous = store
                .get("history")
                .map(|value| super::ops_state::to_bot_status(&value));
            let history = logic::build_history(
                previous.as_ref(),
                &snapshot,
                Some(&cmd_hours),
                now_unix() as f64,
            );
            store.put("snapshot", super::ops_state::from_bot_status(&snapshot));
            store.put("history", super::ops_state::from_bot_status(&history));
        }
    });
}

/// 公開ランキングの書き出し（元: public_ranking.py、1時間ごと）。
/// データ源は DB API の代わりにローカルの EXP / ウォレットを使う
/// （bump/up/rta とサーバーボードは DB 前提のため空で出す。既知の差分）。
fn spawn_public_ranking(
    ctx: serenity::Context,
    exp_feature: Arc<std::sync::Mutex<crate::features::general::exp::ExpFeature>>,
    settings: Arc<GuildSettingsStore>,
) {
    use crate::logic::support::public_ranking as logic;
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(120)).await;
        let store = super::EntryStore::new(logic::NAMESPACE);
        let mut interval = tokio::time::interval(Duration::from_secs(3600));
        loop {
            interval.tick().await;
            sync_guild_registry(&ctx);
            let Some(snapshot) = collect_public_ranking(&ctx, &exp_feature, &settings).await else {
                // コイン取得の失敗時はこの周期の書き出し自体を
                // スキップする（元: cog が例外を握って次回周期で
                // 再試行する）。
                continue;
            };
            store.put("snapshot", super::ops_state::from_public_ranking(&snapshot));
        }
    });
}

/// 公開ランキングのスナップショットを実データから集計する
/// （元: snapshot.collect_snapshot）。コイン取得に失敗した場合は
/// None（この周期は書き出さない）。
async fn collect_public_ranking(
    ctx: &serenity::Context,
    exp_feature: &Arc<std::sync::Mutex<crate::features::general::exp::ExpFeature>>,
    settings: &Arc<GuildSettingsStore>,
) -> Option<crate::logic::support::public_ranking::Json> {
    use crate::logic::support::public_ranking as logic;
    // EXP 行（全体合算、ローカル EXP）。
    let exp_rows: Vec<logic::Json> = {
        let exp = exp_feature.lock().unwrap();
        crate::features::general::exp::build_rows(&exp, "general", None)
            .iter()
            .map(|row| {
                logic::Json::Obj(vec![
                    ("user_id".to_string(), logic::Json::Int(row.user_id as i64)),
                    ("value".to_string(), logic::Json::Int(row.value)),
                    (
                        "general_level".to_string(),
                        logic::Json::Int(row.general_level),
                    ),
                ])
            })
            .collect()
    };
    // コイン行と RTA ボード。原本は DB（BOT 自前 API 経由で users /
    // bump_rta_events を取得する。同期クライアントのため
    // spawn_blocking へ逃がす（Python 版の to_thread 相当）。
    // API 未設定時は保存層のフォールバック方針に合わせてローカル
    // 記録（ウォレットファイル＋data/rta.json）から組む。
    let remote = tokio::task::spawn_blocking(fetch_remote_ranking)
        .await
        .unwrap_or(RemoteRanking::Failed);
    let (coin_rows, rta_boards) = match remote {
        RemoteRanking::Ok(remote) => (remote.coin_rows, remote.rta_boards),
        RemoteRanking::Failed => return None,
        RemoteRanking::NoClient => local_ranking_rows(),
    };
    // サーバーボード（データ源はローカルの server_analytics 日次集計）。
    let (server_boards, guild_info) = collect_server_boards(ctx, settings);
    // 名前解決の対象を原本と同じ順（EXP→コイン→RTA）で集める。
    let mut user_ids: Vec<i64> = Vec::new();
    let mut push_id = |user_id: i64| {
        if user_id != 0 && !user_ids.contains(&user_id) {
            user_ids.push(user_id);
        }
    };
    for row in exp_rows.iter().take(logic::TOP_N) {
        push_id(logic::as_int(row.get("user_id")));
    }
    for row in &coin_rows {
        push_id(logic::as_int(row.get("user_id")));
    }
    for service in logic::RTA_SERVICE_TYPES {
        for key in ["fast", "slow"] {
            if let Some(logic::Json::Arr(rows)) =
                rta_boards.get(service).and_then(|board| board.get(key))
            {
                for row in rows {
                    push_id(logic::as_int(row.get("user_id")));
                }
            }
        }
    }
    drop(push_id);
    let names = resolve_ranking_names(ctx, &user_ids).await;
    // updated_at は UTC の isoformat（原本どおり）。
    let now_text = crate::shared::bot_api::utc_now_iso();
    Some(logic::build_snapshot(
        &exp_rows,
        &coin_rows,
        &names,
        &now_text,
        &[],
        &[],
        Some(&rta_boards),
        Some(&server_boards),
        &guild_info,
    ))
}

/// DB API からの取得結果（コイン行＋RTA ボード）。
struct RemoteRankingData {
    coin_rows: Vec<crate::logic::support::public_ranking::Json>,
    rta_boards: crate::logic::support::public_ranking::Json,
}

enum RemoteRanking {
    /// API 未設定（ローカル記録へフォールバックする）。
    NoClient,
    /// コイン取得に失敗（この周期は書き出さない）。
    Failed,
    Ok(RemoteRankingData),
}

/// コイン行と RTA ボードを BOT 自前 API から同期取得する
/// （元: collect_snapshot の _fetch_coins / _fetch_rta_board）。
fn fetch_remote_ranking() -> RemoteRanking {
    use crate::logic::support::public_ranking as logic;
    use crate::shared::bot_api::{BotApiOrder, QueryAction, QueryBody};
    let Some(client) = crate::shared::bot_api::shared_client() else {
        return RemoteRanking::NoClient;
    };
    // コイン行: users テーブルを balance 降順・上位 TOP_N 件。
    let mut body = QueryBody::new("users", QueryAction::Select);
    body.columns = Some("user_id, balance".to_string());
    body.order = vec![BotApiOrder::new("balance", true)];
    body.limit = Some(logic::TOP_N as u64);
    let coin_rows = match client.query(&body) {
        Ok(rows) => rows
            .iter()
            .map(super::ops_state::to_public_ranking)
            .collect(),
        Err(_) => return RemoteRanking::Failed,
    };
    // RTA ボード: サービス×fast/slow。ボード単位の失敗は空で続行する。
    let mut boards: Vec<(String, logic::Json)> = Vec::new();
    for service in logic::RTA_SERVICE_TYPES {
        let mut entry: Vec<(String, logic::Json)> = Vec::new();
        for (key, slowest) in [("fast", false), ("slow", true)] {
            let rows = fetch_rta_board(&client, service, slowest).unwrap_or_default();
            entry.push((key.to_string(), logic::Json::Arr(rows)));
        }
        boards.push((service.to_string(), logic::Json::Obj(entry)));
    }
    RemoteRanking::Ok(RemoteRankingData {
        coin_rows,
        rta_boards: logic::Json::Obj(boards),
    })
}

/// RTA 1ボード分を取得する（元: _fetch_rta_board）。
/// elapsed の方向に1000件×最大3ページ走査し、ユーザーごとの
/// 代表記録（最初の1件）を TOP_N 人ぶん拾う。
fn fetch_rta_board(
    client: &Arc<crate::shared::bot_api::BotApiClient>,
    event_type: &str,
    slowest: bool,
) -> Option<Vec<crate::logic::support::public_ranking::Json>> {
    use crate::logic::support::public_ranking as logic;
    use crate::shared::bot_api::{BotApiFilter, BotApiOrder, QueryAction, QueryBody};
    const PAGE_SIZE: u64 = 1000;
    let mut events: Vec<logic::Json> = Vec::new();
    let mut picked: Vec<logic::Json> = Vec::new();
    for page in 0..3u64 {
        let mut body = QueryBody::new("bump_rta_events", QueryAction::Select);
        body.columns = Some("user_id, elapsed_ms, completed_at".to_string());
        body.filters = vec![BotApiFilter::eq(
            "event_type",
            CommonJson::Str(event_type.to_string()),
        )];
        body.order = vec![
            BotApiOrder::new("elapsed_ms", slowest),
            BotApiOrder::new("completed_at", false),
        ];
        body.limit = Some(PAGE_SIZE);
        body.offset = Some(page * PAGE_SIZE);
        let rows = client.query(&body).ok()?;
        let fetched = rows.len() as u64;
        events.extend(rows.iter().map(super::ops_state::to_public_ranking));
        picked = logic::best_rta_rows(&events, logic::TOP_N);
        if picked.len() >= logic::TOP_N || fetched < PAGE_SIZE {
            break;
        }
    }
    Some(picked)
}

/// API 未設定時のローカル行: コインはウォレットファイルの全残高、
/// RTA は data/rta.json の蓄積記録（RtaFeature と同じファイル）を
/// kind 別に整列して代表記録化する。
fn local_ranking_rows() -> (
    Vec<crate::logic::support::public_ranking::Json>,
    crate::logic::support::public_ranking::Json,
) {
    use crate::logic::support::public_ranking as logic;
    let coin_rows: Vec<logic::Json> = {
        let path = crate::features::game::data_file("wallet_local.json");
        let mut rows = Vec::new();
        if let Some(CommonJson::Obj(pairs)) = crate::shared::json_store::read_json_file(&path) {
            for (user_id, value) in pairs {
                if let (Ok(uid), CommonJson::Int(balance)) = (user_id.parse::<i64>(), value) {
                    rows.push(logic::Json::Obj(vec![
                        ("user_id".to_string(), logic::Json::Int(uid)),
                        ("balance".to_string(), logic::Json::Int(balance)),
                    ]));
                }
            }
        }
        rows
    };
    // (user_id, elapsed_ms, at) を kind 別に集める。
    let mut by_kind: std::collections::HashMap<String, Vec<(i64, i64, i64)>> =
        std::collections::HashMap::new();
    let rta_path = std::path::PathBuf::from("data/rta.json");
    if let Some(root) = crate::shared::json_store::read_json_file(&rta_path) {
        if let Some(CommonJson::Arr(records)) = root.get("records") {
            for record in records {
                let Some(CommonJson::Str(kind)) = record.get("kind") else {
                    continue;
                };
                by_kind.entry(kind.clone()).or_default().push((
                    common_json_i64(record.get("user_id")),
                    common_json_i64(record.get("elapsed_ms")),
                    common_json_i64(record.get("at")),
                ));
            }
        }
    }
    let mut boards: Vec<(String, logic::Json)> = Vec::new();
    for service in logic::RTA_SERVICE_TYPES {
        let records = by_kind.get(service).cloned().unwrap_or_default();
        let mut entry: Vec<(String, logic::Json)> = Vec::new();
        for (key, slowest) in [("fast", false), ("slow", true)] {
            let mut sorted = records.clone();
            sorted.sort_by(|a, b| {
                let elapsed = if slowest {
                    b.1.cmp(&a.1)
                } else {
                    a.1.cmp(&b.1)
                };
                elapsed
                    .then_with(|| a.2.cmp(&b.2))
                    .then_with(|| a.0.cmp(&b.0))
            });
            let rows: Vec<logic::Json> = sorted
                .iter()
                .map(|(user_id, elapsed_ms, at)| {
                    logic::Json::Obj(vec![
                        ("user_id".to_string(), logic::Json::Int(*user_id)),
                        ("elapsed_ms".to_string(), logic::Json::Int(*elapsed_ms)),
                        (
                            "completed_at".to_string(),
                            logic::Json::Str(utc_iso_from_epoch(*at)),
                        ),
                    ])
                })
                .collect();
            entry.push((
                key.to_string(),
                logic::Json::Arr(logic::best_rta_rows(&rows, logic::TOP_N)),
            ));
        }
        boards.push((service.to_string(), logic::Json::Obj(entry)));
    }
    (coin_rows, logic::Json::Obj(boards))
}

/// サーバー対抗ボードの集計（元: _collect_server_boards）。
/// Bot が在籍するギルドのみに絞り、オプトアウトは build_rows 側で
/// 除外する。guild_info は行の上位 TOP_N 件分だけキャッシュから引く。
fn collect_server_boards(
    ctx: &serenity::Context,
    settings: &Arc<GuildSettingsStore>,
) -> (
    crate::logic::support::public_ranking::Json,
    Vec<(i64, crate::logic::support::public_ranking::Json)>,
) {
    use crate::features::general::server_ranking as sr;
    use crate::logic::support::public_ranking as logic;
    let in_guild: std::collections::HashSet<String> = ctx
        .cache
        .guilds()
        .iter()
        .map(|g| g.get().to_string())
        .collect();
    let snapshots: Vec<(String, crate::logic::general::server_ranking::GuildSnapshot)> =
        sr::load_snapshots()
            .into_iter()
            .filter(|(gid, _)| in_guild.contains(gid))
            .collect();
    let opted_out: Vec<String> = settings
        .all_raw_sections("server_analytics")
        .into_iter()
        .filter(|(_, section)| {
            matches!(section.get("ranking_optout"), Some(CommonJson::Bool(true)))
        })
        .map(|(gid, _)| gid)
        .collect();
    let today = sr::today_jst();
    let mut boards: Vec<(String, logic::Json)> = Vec::new();
    let mut period_rows: Vec<Vec<crate::logic::general::server_ranking::RankingRow>> = Vec::new();
    for period in logic::SERVER_PERIODS {
        let rows = crate::logic::general::server_ranking::build_rows(
            &snapshots, period, today, &opted_out,
        );
        boards.push((
            period.to_string(),
            logic::Json::Arr(
                rows.iter()
                    .map(|row| {
                        logic::Json::Obj(vec![
                            ("guild_id".to_string(), logic::Json::Int(row.guild_id)),
                            ("points".to_string(), logic::Json::Int(row.points)),
                            ("actives".to_string(), logic::Json::Int(row.actives)),
                            ("messages".to_string(), logic::Json::Int(row.messages)),
                            ("vc_seconds".to_string(), logic::Json::Int(row.vc_seconds)),
                        ])
                    })
                    .collect(),
            ),
        ));
        period_rows.push(rows);
    }
    let mut guild_info: Vec<(i64, logic::Json)> = Vec::new();
    for rows in &period_rows {
        for row in rows.iter().take(logic::TOP_N) {
            if guild_info.iter().any(|(gid, _)| *gid == row.guild_id) {
                continue;
            }
            let Some(guild) = ctx.cache.guild(GuildId::new(row.guild_id as u64)) else {
                continue;
            };
            let icon = guild
                .icon_url()
                .map(logic::Json::Str)
                .unwrap_or(logic::Json::Null);
            guild_info.push((
                row.guild_id,
                logic::Json::Obj(vec![
                    ("name".to_string(), logic::Json::Str(guild.name.clone())),
                    ("icon".to_string(), icon),
                ]),
            ));
        }
    }
    (logic::Json::Obj(boards), guild_info)
}

/// CommonJson から整数を取り出す（数値・数値文字列のみ、失敗時は 0）。
fn common_json_i64(value: Option<&CommonJson>) -> i64 {
    match value {
        Some(CommonJson::Int(n)) => *n,
        Some(CommonJson::Num(n)) => *n as i64,
        Some(CommonJson::Str(s)) => s.trim().parse().unwrap_or(0),
        _ => 0,
    }
}

/// 名前解決用モジュールキャッシュ（元: user_names の _CACHE、TTL 1時間）。
static RANKING_NAME_CACHE: std::sync::Mutex<
    Option<std::collections::HashMap<i64, (String, std::time::Instant)>>,
> = std::sync::Mutex::new(None);

fn ranking_name_cache_get(user_id: i64) -> Option<String> {
    let guard = RANKING_NAME_CACHE.lock().unwrap();
    let (name, saved_at) = guard.as_ref()?.get(&user_id)?;
    if saved_at.elapsed() <= Duration::from_secs(3600) {
        Some(name.clone())
    } else {
        None
    }
}

fn ranking_name_cache_put(user_id: i64, name: &str) {
    if name.is_empty() {
        return;
    }
    let mut guard = RANKING_NAME_CACHE.lock().unwrap();
    guard
        .get_or_insert_with(std::collections::HashMap::new)
        .insert(user_id, (name.to_string(), std::time::Instant::now()));
}

/// 名前が一切解決できない場合の統一フォールバック表記
/// （元: user_names.fallback_name）。
fn fallback_ranking_name(user_id: i64) -> String {
    let text = user_id.to_string();
    let tail = &text[text.len().saturating_sub(4)..];
    format!("ユーザー(…{tail:0>4})")
}

/// 表示名の一括解決（元: user_names.resolve_display_names）。
/// モジュールキャッシュ → serenity キャッシュ（global_name 優先）→
/// fetch（未解決分を最大25件）→ フォールバック表記。
async fn resolve_ranking_names(ctx: &serenity::Context, user_ids: &[i64]) -> Vec<(i64, String)> {
    let mut resolved: Vec<(i64, String)> = Vec::new();
    let mut pending: Vec<i64> = Vec::new();
    for &user_id in user_ids {
        if let Some(name) = ranking_name_cache_get(user_id) {
            resolved.push((user_id, name));
            continue;
        }
        if let Some(user) = ctx.cache.user(UserId::new(user_id as u64)) {
            let name = user
                .global_name
                .clone()
                .unwrap_or_else(|| user.name.clone());
            ranking_name_cache_put(user_id, &name);
            resolved.push((user_id, name));
            continue;
        }
        pending.push(user_id);
    }
    let mut fetched: std::collections::HashMap<i64, String> = std::collections::HashMap::new();
    for &user_id in pending.iter().take(25) {
        if let Ok(user) = UserId::new(user_id as u64).to_user(&ctx.http).await {
            let name = user
                .global_name
                .clone()
                .unwrap_or_else(|| user.name.clone());
            ranking_name_cache_put(user_id, &name);
            fetched.insert(user_id, name);
        }
    }
    for &user_id in &pending {
        let name = fetched
            .get(&user_id)
            .cloned()
            .unwrap_or_else(|| fallback_ranking_name(user_id));
        resolved.push((user_id, name));
    }
    resolved
}

/// エポック秒 → UTC の ISO8601（秒精度・+00:00）。
/// ローカル RTA 記録の completed_at 表記用。
fn utc_iso_from_epoch(secs: i64) -> String {
    let days = secs.div_euclid(86_400);
    let rem = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days_utc(days);
    format!(
        "{year:04}-{month:02}-{day:02}T{:02}:{:02}:{:02}+00:00",
        rem / 3600,
        (rem % 3600) / 60,
        rem % 60
    )
}

/// 日数（1970-01-01 起点）から年月日を求める（Howard Hinnant の変換）。
fn civil_from_days_utc(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

/// guild_registry の同期（元: guild_registry.sync_all）。
fn sync_guild_registry(ctx: &serenity::Context) {
    use crate::logic::support::guild_registry as logic;
    let store = super::EntryStore::new(logic::NAMESPACE);
    let now_text = earthquake::isoformat_jst(now_unix());
    for guild_id in ctx.cache.guilds() {
        let Some(guild) = ctx.cache.guild(guild_id) else {
            continue;
        };
        let input = logic::GuildStructureInput {
            channels: guild
                .channels
                .values()
                .map(|channel| logic::ChannelInfo {
                    id: channel.id.get() as i64,
                    name: channel.name.clone(),
                    channel_type: channel_type_num(channel.kind),
                    position: channel.position as i64,
                })
                .collect(),
            roles: guild
                .roles
                .values()
                .map(|role| logic::RoleInfo {
                    id: role.id.get() as i64,
                    name: role.name.clone(),
                    position: role.position as i64,
                })
                .collect(),
            members: guild
                .members
                .values()
                .map(|member| logic::MemberInfo {
                    id: member.user.id.get() as i64,
                    name: member
                        .nick
                        .clone()
                        .unwrap_or_else(|| member.user.name.clone()),
                    bot: member.user.bot,
                })
                .collect(),
            me: guild
                .members
                .get(&ctx.cache.current_user().id)
                .map(|member| logic::MemberInfo {
                    id: member.user.id.get() as i64,
                    name: member.user.name.clone(),
                    bot: member.user.bot,
                }),
        };
        let icon_string = guild.icon.map(|hash| hash.to_string());
        let value = logic::build_guild_value(
            &guild.name,
            guild.member_count as i64,
            icon_string.as_deref(),
            &now_text,
            &input,
        );
        let structure = &value.structure;
        let json = CommonJson::Obj(vec![
            ("name".to_string(), CommonJson::Str(value.name.clone())),
            (
                "member_count".to_string(),
                CommonJson::Int(value.member_count),
            ),
            (
                "icon".to_string(),
                match &value.icon {
                    Some(icon) => CommonJson::Str(icon.clone()),
                    None => CommonJson::Null,
                },
            ),
            (
                "updated_at".to_string(),
                CommonJson::Str(value.updated_at.clone()),
            ),
            (
                "channels".to_string(),
                CommonJson::Arr(
                    structure
                        .channels
                        .iter()
                        .map(|channel| {
                            CommonJson::Obj(vec![
                                ("id".to_string(), CommonJson::Str(channel.id.clone())),
                                ("name".to_string(), CommonJson::Str(channel.name.clone())),
                                ("type".to_string(), CommonJson::Int(channel.channel_type)),
                                ("position".to_string(), CommonJson::Int(channel.position)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "roles".to_string(),
                CommonJson::Arr(
                    structure
                        .roles
                        .iter()
                        .map(|role| {
                            CommonJson::Obj(vec![
                                ("id".to_string(), CommonJson::Str(role.id.clone())),
                                ("name".to_string(), CommonJson::Str(role.name.clone())),
                                ("position".to_string(), CommonJson::Int(role.position)),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "bots".to_string(),
                CommonJson::Arr(
                    structure
                        .bots
                        .iter()
                        .map(|bot| {
                            CommonJson::Obj(vec![
                                ("id".to_string(), CommonJson::Str(bot.id.clone())),
                                ("name".to_string(), CommonJson::Str(bot.name.clone())),
                            ])
                        })
                        .collect(),
                ),
            ),
            (
                "bot".to_string(),
                match &structure.bot {
                    Some(bot) => CommonJson::Obj(vec![
                        ("id".to_string(), CommonJson::Str(bot.id.clone())),
                        ("name".to_string(), CommonJson::Str(bot.name.clone())),
                    ]),
                    None => CommonJson::Null,
                },
            ),
        ]);
        store.put(&guild_id.get().to_string(), json);
    }
}

/// ミュート期限切れの自動解除（元: muted の tasks.loop、1分ごと）。
fn spawn_muted_expiry(ctx: serenity::Context, ops: Arc<SupportOpsState>) {
    use crate::logic::support::muted as logic;
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        interval.tick().await;
        loop {
            interval.tick().await;
            let expired = {
                let state = ops.muted_state.lock().unwrap();
                logic::expired_tasks(&state, now_unix() as f64)
            };
            for (gid, uid) in expired {
                let guild_id = GuildId::new(gid as u64);
                let user_id = UserId::new(uid as u64);
                // "Muted" ロールを外す。
                let role_id = {
                    let cache = &ctx.cache;
                    cache.guild(guild_id).and_then(|guild| {
                        guild
                            .roles
                            .values()
                            .find(|role| role.name == "Muted")
                            .map(|role| role.id)
                    })
                };
                let mut remove_record = true;
                if let Some(role_id) = role_id {
                    match guild_id.member(&ctx.http, user_id).await {
                        Ok(member) => {
                            if member.roles.contains(&role_id) {
                                if let Err(error) = member.remove_role(&ctx.http, role_id).await {
                                    if matches!(error, serenity::Error::Http(_)) {
                                        remove_record = false;
                                    }
                                }
                            }
                        }
                        Err(serenity::Error::Http(error)) => {
                            // 404（メンバー不在）は記録を消す。それ以外は次回再試行。
                            if !matches!(error.status_code(), Some(serenity::StatusCode::NOT_FOUND))
                            {
                                remove_record = false;
                            }
                        }
                        Err(_) => {
                            remove_record = false;
                        }
                    }
                }
                if remove_record {
                    let mut state = ops.muted_state.lock().unwrap();
                    state.tasks.retain(|(key, _)| *key != (gid, uid));
                    drop(state);
                    ops.save_muted_guild(gid);
                }
            }
        }
    });
}

/// 日報の送信（元: daily_report.py、1分ごと・JST 21時以降）。
/// ステータスは collect_status と同じ部品（ウォレット・市場・
/// items・workshop）から組み立てる。
fn spawn_daily_report(
    ctx: serenity::Context,
    ops: Arc<SupportOpsState>,
    wallet: Arc<crate::features::game::wallet::LocalWallet>,
    market: Arc<std::sync::Mutex<crate::features::general::market::MarketFeature>>,
    items: Arc<std::sync::Mutex<crate::features::general::items::ItemsFeature>>,
    workshop: Arc<std::sync::Mutex<crate::features::general::workshop::WorkshopFeature>>,
) {
    use crate::logic::support::daily_report as logic;
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(60));
        interval.tick().await;
        loop {
            interval.tick().await;
            let due: Vec<String> = {
                let store = ops.daily_report.lock().unwrap();
                logic::due_users(&store.state, now_unix() as f64)
            };
            for user_text in due {
                let Ok(user_id) = user_text.parse::<u64>() else {
                    continue;
                };
                let balance = wallet
                    .balance(user_id)
                    .unwrap_or(crate::logic::general::wallet::NEW_USER_BALANCE);
                let (rate, tokens) = {
                    let market = market.lock().unwrap();
                    (Some(market.rate()), market.token_balance(user_id))
                };
                let now = now_unix();
                let uid = user_id.to_string();
                let (items_total, items_kinds, boxes, haste) = {
                    let mut items = items.lock().unwrap();
                    let inventory = items.inventory(&uid, now);
                    let total: i64 = inventory.values().sum();
                    let kinds = inventory.len() as i64;
                    let boxes = inventory.get("treasure_box").copied().unwrap_or(0);
                    let haste = items.has_effect(
                        &uid,
                        crate::logic::general::items::WORKSHOP_HASTE_EFFECT,
                        now,
                    );
                    (total, kinds, boxes, haste)
                };
                let (machines, pending_cycles, commissions_ready) = {
                    let time_scale = if haste { 2.0 } else { 1.0 };
                    let mut workshop = workshop.lock().unwrap();
                    let machines = workshop.machines(&uid).len() as i64;
                    let pending = workshop.total_pending(&uid, now, time_scale);
                    let ready = workshop
                        .commissions(&uid)
                        .iter()
                        .filter(|(_, _, ready_at)| *ready_at <= now)
                        .count() as i64;
                    (machines, pending, ready)
                };
                let status_json = daily_status_json(
                    balance,
                    rate,
                    tokens,
                    items_total,
                    items_kinds,
                    boxes,
                    machines,
                    pending_cycles,
                    commissions_ready,
                );
                let lines = logic::build_report_lines(&status_json, now_unix() as f64);
                let text = lines.join("\n");
                let user = UserId::new(user_id);
                let dm = CreateMessage::new().content(text);
                if user.direct_message(&ctx.http, dm).await.is_ok() {
                    let mut store = ops.daily_report.lock().unwrap();
                    logic::mark_sent(&mut store.state, &user_text, now_unix() as f64);
                    store.flush();
                }
            }
        }
    });
}

/// 日報ロジックの読む dict 形式（collect_status の日報分）。
#[allow(clippy::too_many_arguments)]
fn daily_status_json(
    balance: i64,
    rate: Option<f64>,
    tokens: f64,
    items_total: i64,
    items_kinds: i64,
    boxes: i64,
    machines: i64,
    pending_cycles: i64,
    commissions_ready: i64,
) -> crate::logic::support::daily_report::Json {
    use crate::logic::support::daily_report::Json;
    Json::Obj(vec![
        ("balance".to_string(), Json::Int(balance)),
        (
            "rate".to_string(),
            match rate {
                Some(rate) => Json::Num(rate),
                None => Json::Null,
            },
        ),
        ("tokens".to_string(), Json::Num(tokens)),
        ("items_total".to_string(), Json::Int(items_total)),
        ("items_kinds".to_string(), Json::Int(items_kinds)),
        ("boxes".to_string(), Json::Int(boxes)),
        ("machines".to_string(), Json::Int(machines)),
        ("pending_cycles".to_string(), Json::Int(pending_cycles)),
        (
            "commissions_ready".to_string(),
            Json::Int(commissions_ready),
        ),
    ])
}

/// 地震情報のポーリング（元: earthquake.py、30秒ごと）。
/// 投稿は Components V2（EarthquakePostView）で、震度バッジ画像を
/// 添付する。地図画像は原本 v1 でも常に None（安定参照できる公式
/// 静的画像 URL が無いため未実装が仕様）で、差分ではない。
fn spawn_earthquake(
    ctx: serenity::Context,
    ops: Arc<SupportOpsState>,
    settings: Arc<GuildSettingsStore>,
) {
    tokio::spawn(async move {
        let transport = crate::shared::http::ReqwestTransport;
        let mut interval = tokio::time::interval(Duration::from_secs(30));
        interval.tick().await;
        loop {
            interval.tick().await;
            poll_earthquake(&ctx, &ops, &settings, &transport).await;
        }
    });
}

async fn poll_earthquake(
    ctx: &serenity::Context,
    ops: &SupportOpsState,
    settings: &GuildSettingsStore,
    transport: &crate::shared::http::ReqwestTransport,
) {
    use crate::shared::http::HttpTransport;
    let request = crate::shared::http::HttpRequest::get(earthquake::HISTORY_URL);
    let Ok(response) = transport.request(request).await else {
        return;
    };
    if response.status != 200 {
        return;
    }
    let Some(payload) = response.json() else {
        return;
    };
    let ai_json = crate::features::general::ai_client::from_serde(&payload);
    let common = super::ops_state::from_ai_json(&ai_json);
    let events = earthquake::parse_history(&super::ops_state::to_quake(&common));
    if events.is_empty() {
        return;
    }
    let (baseline, snapshot) = {
        let store = ops.earthquake.lock().unwrap();
        (!store.baseline_done, store.posted.clone())
    };
    let now = now_unix();
    let (posts, next_state) = earthquake::plan_posts(&events, &snapshot, now, baseline, 15 * 60);
    {
        let mut store = ops.earthquake.lock().unwrap();
        store.posted = next_state;
        store.baseline_done = true;
        store.save();
    }
    if posts.is_empty() || baseline {
        return;
    }
    let sections = settings.all_raw_sections("earthquake");
    for post in &posts {
        // バッジは投稿ごとに1回だけ描く（Python 版は to_thread で描画）。
        let badge = earthquake_badge_png(post.max_scale);
        let data = earthquake_post_data(post, badge.is_some());
        for (_gid_text, section) in &sections {
            let enabled = matches!(section.get("enabled"), Some(CommonJson::Bool(true)));
            let channel_id = match section.get("channel_id") {
                Some(CommonJson::Int(n)) => *n,
                _ => 0,
            };
            let min_scale = match section.get("min_scale") {
                Some(CommonJson::Int(n)) => *n,
                _ => 30,
            };
            if !enabled || channel_id <= 0 {
                continue;
            }
            // 最小震度の判定は event.max_scale（Python 版 _deliver）。
            if post.max_scale < min_scale {
                continue;
            }
            let channel = ChannelId::new(channel_id as u64);
            let _ = match &badge {
                Some(png) => {
                    let files = vec![CreateAttachment::bytes(png.clone(), "earthquake_badge.png")];
                    crate::shared::cv2::send_message_with_files(&ctx.http, channel, &data, files)
                        .await
                }
                None => crate::shared::cv2::send_message(&ctx.http, channel, &data).await,
            };
        }
    }
}

/// 震度バッジ PNG（badge.render_badge_png: 480×480 を震度色で塗り、
/// 「最大震度」56pt と震度ラベル 250/190pt を中央に描く）。
/// フォントが読めない場合は None（バッジなしで投稿する）。
fn earthquake_badge_png(max_scale: i64) -> Option<Vec<u8>> {
    let font = crate::features::game::board::load_board_font()?;
    let color = earthquake::scale_color(max_scale);
    let mut img = crate::shared::image::new_canvas(480, 480, color);
    let dark = earthquake::scale_dark_text(max_scale);
    let ink = if dark { (27, 31, 42) } else { (255, 255, 255) };
    let sub_ink = if dark { (90, 96, 110) } else { (235, 238, 245) };
    draw_badge_text(&mut img, &font, 240, 84, "最大震度", 56.0, sub_ink);
    let label = earthquake::scale_label(max_scale);
    let label_size = if label.chars().count() <= 1 {
        250.0
    } else {
        190.0
    };
    draw_badge_text(&mut img, &font, 240, 168, label, label_size, ink);
    Some(crate::shared::image::to_png_bytes(&img))
}

/// 横中央そろえでテキストを描く（badge._centered 相当）。
fn draw_badge_text(
    img: &mut image::RgbaImage,
    font: &crate::shared::image::TextFont,
    cx: i32,
    y: i32,
    text: &str,
    size: f32,
    color: (u8, u8, u8),
) {
    let width = font.text_width(text, size);
    let x = cx - (width / 2.0).round() as i32;
    crate::shared::image::draw_text(
        img,
        x,
        y,
        text,
        font,
        size,
        crate::shared::image::rgba(color),
    );
}

/// 地震情報の投稿ペイロード（render.EarthquakePostView）。
/// Container（accent=震度色）の中に、本文 TextDisplay、バッジの
/// MediaGallery、地域 TextDisplay、Separator、出典、JMA リンク
/// ボタンの順で並べる。
fn earthquake_post_data(event: &earthquake::QuakeEvent, badge: bool) -> serde_json::Value {
    let (r, g, b) = earthquake::scale_color(event.max_scale);
    let accent = ((r as u32) << 16) | ((g as u32) << 8) | b as u32;
    let mut children: Vec<serde_json::Value> = Vec::new();
    children.push(serde_json::json!({
        "type": 10,
        "content": earthquake::post_lines(event).join("\n"),
    }));
    if badge {
        children.push(serde_json::json!({
            "type": 12,
            "items": [{ "media": { "url": "attachment://earthquake_badge.png" } }],
        }));
    }
    let areas = earthquake::areas_text(event);
    if !areas.is_empty() {
        children.push(serde_json::json!({ "type": 10, "content": areas }));
    }
    children.push(serde_json::json!({ "type": 14, "divider": true, "spacing": 1 }));
    children.push(serde_json::json!({
        "type": 10,
        "content": "-# 出典: 気象庁の発表（P2P地震情報を経由して取得）",
    }));
    children.push(serde_json::json!({
        "type": 1,
        "components": [{
            "type": 2,
            "style": 5,
            "label": "気象庁の地震情報ページ",
            "url": earthquake::JMA_QUAKE_URL,
        }],
    }));
    serde_json::json!({
        "flags": crate::shared::cv2::IS_COMPONENTS_V2,
        "components": [{
            "type": 17,
            "accent_color": accent,
            "components": children,
        }],
        "allowed_mentions": { "parse": [] },
    })
}

/// Discord Quest のポーリング（元: quest.py、900秒ごと）。
fn spawn_quest(
    ctx: serenity::Context,
    ops: Arc<SupportOpsState>,
    settings: Arc<GuildSettingsStore>,
) {
    tokio::spawn(async move {
        let transport = crate::shared::http::ReqwestTransport;
        let mut interval = tokio::time::interval(Duration::from_secs(
            crate::logic::support::quest::QUEST_POLL_SECONDS as u64,
        ));
        interval.tick().await;
        loop {
            interval.tick().await;
            poll_quest(&ctx, &ops, &settings, &transport).await;
        }
    });
}

/// ドライバ用の単調時計（Data::monotonic_now と同じ時間軸）。
fn mono_now() -> f64 {
    use std::sync::OnceLock;
    static START: OnceLock<std::time::Instant> = OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}

/// HTTP でバイト列を取得する（200 のときだけ Some）。
async fn fetch_bytes(
    transport: &crate::shared::http::ReqwestTransport,
    url: &str,
) -> Option<Vec<u8>> {
    use crate::shared::http::HttpTransport;
    let request = crate::shared::http::HttpRequest::get(url);
    let response = transport.request(request).await.ok()?;
    if response.status != 200 {
        return None;
    }
    Some(response.body.clone())
}

async fn poll_quest(
    ctx: &serenity::Context,
    ops: &SupportOpsState,
    settings: &GuildSettingsStore,
    transport: &crate::shared::http::ReqwestTransport,
) {
    use crate::logic::support::quest as logic;
    let sections = settings.all_raw_sections(logic::QUEST_SECTION);
    if sections.is_empty() {
        return;
    }
    let (feed, regions_payload) = tokio::join!(
        fetch_bytes(transport, "https://api.discordquest.com/api/quests"),
        fetch_bytes(transport, "https://api.discordquest.com/api/regions"),
    );
    let Some(feed) = feed else {
        let mut failures = ops.quest_failures.lock().unwrap();
        *failures += 1;
        return;
    };
    let items = logic::parse_quest_feed(&feed).unwrap_or_default();
    let regions = regions_payload
        .as_deref()
        .and_then(|bytes| logic::parse_quest_regions(bytes).ok())
        .unwrap_or_default();
    let countries = logic::quest_language_countries(Some("ja"));
    *ops.quest_failures.lock().unwrap() = 0;
    for (gid_text, _section) in &sections {
        let Ok(gid) = gid_text.parse::<i64>() else {
            continue;
        };
        let quest_settings = panels2::quest_settings_store(settings, gid);
        if !quest_settings.enabled || quest_settings.channel_id.is_none() {
            continue;
        }
        let poll_items: Vec<logic::PollItem> = items
            .iter()
            .map(|item| logic::PollItem {
                item,
                ends_epoch: None,
            })
            .collect();
        let plan = logic::plan_poll(
            &quest_settings.seen,
            quest_settings.primed,
            &poll_items,
            &regions,
            &countries,
            quest_settings.orbs_only,
            now_unix() as f64,
        );
        match plan {
            logic::PollPlan::NoItems => {}
            logic::PollPlan::Primed { seen } => {
                let mut next = quest_settings.clone();
                next.seen = seen;
                next.primed = true;
                panels2::save_quest_settings_store(settings, mono_now(), gid, &next);
            }
            logic::PollPlan::NoFresh { seen_update } => {
                if let Some(seen) = seen_update {
                    let mut next = quest_settings.clone();
                    next.seen = seen;
                    panels2::save_quest_settings_store(settings, mono_now(), gid, &next);
                }
            }
            logic::PollPlan::Send { to_send, base_keep } => {
                let mut sent_ids: Vec<String> = Vec::new();
                for item in &to_send {
                    if panels2::send_quest_item(ctx, &quest_settings, item)
                        .await
                        .is_ok()
                    {
                        sent_ids.push(item.id.clone());
                    }
                }
                let mut next = quest_settings.clone();
                next.seen = logic::finalize_seen(&base_keep, &sent_ids);
                next.primed = true;
                panels2::save_quest_settings_store(settings, mono_now(), gid, &next);
            }
        }
    }
}

/// SNS のポーリング（元: sns.py、既定300秒ごと）。
fn spawn_sns(ctx: serenity::Context, settings: Arc<GuildSettingsStore>) {
    tokio::spawn(async move {
        let seconds: u64 = std::env::var("SNS_POLL_SECONDS")
            .ok()
            .and_then(|value| value.parse().ok())
            .map(|value: u64| value.max(60))
            .unwrap_or(300);
        let transport = crate::shared::http::ReqwestTransport;
        let mut interval = tokio::time::interval(Duration::from_secs(seconds));
        interval.tick().await;
        loop {
            interval.tick().await;
            poll_sns(&ctx, &settings, &transport).await;
        }
    });
}

async fn poll_sns(
    ctx: &serenity::Context,
    settings: &GuildSettingsStore,
    transport: &crate::shared::http::ReqwestTransport,
) {
    use crate::logic::support::sns as logic;
    let sections = settings.all_raw_sections(logic::SNS_SECTION);
    for (gid_text, _section) in &sections {
        let Ok(gid) = gid_text.parse::<i64>() else {
            continue;
        };
        let mut sns_settings = panels2::sns_settings_store(settings, gid);
        if !sns_settings.enabled || sns_settings.channel_id.is_none() {
            continue;
        }
        let channel_id = ChannelId::new(sns_settings.channel_id.unwrap_or(0) as u64);
        let mut changed = false;
        for sub in sns_settings.subs.iter_mut() {
            match panels2::sns_poll_items(transport, sub).await {
                Ok(items) => {
                    let (fresh, next_seen) = logic::plan_poll(
                        &sub.seen,
                        &items,
                        &sub.platform,
                        sns_settings.live_enabled,
                        sns_settings.uploads_enabled,
                    );
                    // 送信に成功した分だけ seen へ追加する。失敗したら
                    // そこで止め、残りは未読のまま次回巡回で再送する
                    // （Python 版 _sns_poll_guild と同じ）。
                    let mut sent_ids: Vec<String> = Vec::new();
                    let mut send_error = false;
                    for item in &fresh {
                        if sent_ids.len() >= logic::SNS_MAX_SEND_PER_CYCLE {
                            break;
                        }
                        let role_id = if item.live && sns_settings.live_role_id.is_some() {
                            sns_settings.live_role_id
                        } else {
                            sns_settings.role_id
                        };
                        let message = panels2::sns_notification(sub, item, role_id);
                        match crate::shared::cv2::send_message(&ctx.http, channel_id, &message)
                            .await
                        {
                            Ok(_) => sent_ids.push(item.id.clone()),
                            Err(_) => {
                                send_error = true;
                                break;
                            }
                        }
                    }
                    sub.seen = logic::append_sent_seen(&next_seen, &sent_ids);
                    if send_error {
                        sub.error = Some(
                            "通知メッセージの送信に失敗しました。Botの権限を確認してください。"
                                .to_string(),
                        );
                    } else if sub.error.is_some() {
                        sub.error = None;
                    }
                    changed = true;
                }
                Err(error) => {
                    if sub.error.as_deref() != Some(error.as_str()) {
                        sub.error = Some(error);
                        changed = true;
                    }
                }
            }
        }
        if changed {
            panels2::save_sns_settings_store(settings, mono_now(), gid, &sns_settings);
        }
    }
}

/// ChannelType の数値（discord.py の ChannelType.value 相当）。
fn channel_type_num(kind: serenity::ChannelType) -> i64 {
    use serenity::ChannelType as Ct;
    match kind {
        Ct::Text => 0,
        Ct::Private => 1,
        Ct::Voice => 2,
        Ct::Category => 4,
        Ct::News => 5,
        Ct::NewsThread => 10,
        Ct::PublicThread => 11,
        Ct::PrivateThread => 12,
        Ct::Stage => 13,
        Ct::Directory => 14,
        Ct::Forum => 15,
        _ => 0,
    }
}
