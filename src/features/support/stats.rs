//! サーバースタッツの定期更新ドライバ。
//! 元: core/support/server_assist/features/stats.py の `start_tasks` /
//! `_runner` / `update_stats`（設定画面と「今すぐ更新」は settings.rs）。
//!
//! 10分間隔で全ギルドを回り、メンバー数・オンライン数・ブースト数を
//! 設定された VC 名へ反映する。改名の間隔管理（10分未満は見送り、
//! 試行自体を先に記録、429 を踏んだら1時間止める）は Python 版どおり。
//!
//! Python 版との差分:
//! - ギルド・メンバー・プレゼンスは serenity のキャッシュから取る
//!   （Python 版は discord.py のキャッシュ相当）。
//! - 編集のタイムアウト（20秒）は tokio::time::timeout で再現する。

use std::collections::BTreeMap;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use poise::serenity_prelude as serenity;
use serenity::{ChannelId, EditChannel, GuildId};

use super::GuildSettingsStore;
use crate::logic::support::common::Json as CommonJson;
use crate::logic::support::server_assist::stats::{self, StatsSettings};

fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// 定期ドライバを起動する（Python 版 `start_tasks`）。
/// main.rs の setup から1回だけ呼ぶ。
pub fn spawn_driver(ctx: serenity::Context, guild_settings: Arc<GuildSettingsStore>) {
    tokio::spawn(async move {
        loop {
            run_all(&ctx, &guild_settings).await;
            tokio::time::sleep(Duration::from_secs(stats::INTERVAL_SECONDS)).await;
        }
    });
}

async fn run_all(ctx: &serenity::Context, guild_settings: &GuildSettingsStore) {
    guild_settings.ensure_loaded(now_epoch());
    for guild_id in ctx.cache.guilds() {
        let current =
            stats::settings(&guild_settings.get_section(guild_id.get() as i64, stats::KEY));
        if current.enabled {
            update_stats(ctx, guild_settings, guild_id, &current, false).await;
        }
    }
}

/// 改名記録を設定ストアへ保存する（Python 版 `_record_renames`）。
/// 失敗しても改名は続行する。
fn record_renames(
    guild_settings: &GuildSettingsStore,
    guild_id: i64,
    renames: &BTreeMap<i64, f64>,
    now: f64,
) {
    let pruned = stats::prune_renames(renames, now);
    let obj = CommonJson::Obj(
        pruned
            .into_iter()
            .map(|(key, ts)| (key, CommonJson::Num(ts)))
            .collect(),
    );
    guild_settings.update_section(
        guild_id,
        stats::KEY,
        &[("last_rename_channels".to_string(), Some(obj))],
        now,
    );
}

/// 1ギルド分のスタッツ反映（Python 版 `update_stats`）。
pub async fn update_stats(
    ctx: &serenity::Context,
    guild_settings: &GuildSettingsStore,
    guild_id: GuildId,
    current: &StatsSettings,
    force: bool,
) {
    if !current.enabled {
        return;
    }
    let gid = guild_id.get() as i64;
    let (counts, channel_names) = {
        let Some(guild) = ctx.cache.guild(guild_id) else {
            return;
        };
        let snapshots: Vec<stats::MemberSnapshot> = guild
            .members
            .values()
            .map(|member| {
                let offline = guild
                    .presences
                    .get(&member.user.id)
                    .map(|presence| presence.status == serenity::OnlineStatus::Offline)
                    .unwrap_or(true);
                stats::MemberSnapshot {
                    bot: member.user.bot,
                    offline,
                }
            })
            .collect();
        let counts = stats::counts(
            Some(guild.member_count as i64),
            &snapshots,
            guild.premium_subscription_count.unwrap_or(0) as i64,
        );
        let names: Vec<(i64, Option<String>)> = [
            current.member_channel_id,
            current.online_channel_id,
            current.boost_channel_id,
        ]
        .iter()
        .map(|channel_id| {
            let name = channel_id.and_then(|id| {
                guild
                    .channels
                    .get(&ChannelId::new(id as u64))
                    .map(|channel| channel.name.clone())
            });
            (channel_id.unwrap_or(0), name)
        })
        .collect();
        (counts, names)
    };
    let raw = guild_settings.get_section(gid, stats::KEY);
    let mut renames = stats::last_renames_by_channel(&raw);
    let targets: [(&str, Option<i64>, i64); 3] = [
        ("member", current.member_channel_id, counts.0),
        ("online", current.online_channel_id, counts.1),
        ("boost", current.boost_channel_id, counts.2),
    ];
    for (index, (kind, channel_id, count)) in targets.iter().enumerate() {
        let Some(channel_id) = channel_id else {
            continue;
        };
        let Some(label) = stats::label_for(kind) else {
            continue;
        };
        let current_name = channel_names.get(index).and_then(|(_, name)| name.clone());
        // キャッシュにチャンネルが無い場合は対象外（Python 版 get_channel）。
        if channel_names
            .get(index)
            .map(|(_, name)| name.is_none())
            .unwrap_or(true)
            && current_name.is_none()
        {
            continue;
        }
        let desired = stats::channel_name(label, *count);
        let last = renames.get(channel_id).copied().unwrap_or(0.0);
        let now = now_epoch();
        if !stats::should_attempt_rename(current_name.as_deref(), &desired, last, now, force) {
            continue;
        }
        // 試行自体を先に記録する（失敗・429でも間隔は空ける）。
        renames.insert(*channel_id, now);
        record_renames(guild_settings, gid, &renames, now);
        let edit = ChannelId::new(*channel_id as u64).edit(ctx, EditChannel::new().name(desired));
        match tokio::time::timeout(Duration::from_secs(stats::EDIT_TIMEOUT_SECONDS), edit).await {
            Ok(Ok(_)) => {}
            Ok(Err(error)) if is_rate_limited(&error) => {
                // 上限に当たったチャンネルは1時間止める（サーキットブレーカ）。
                tracing::warn!(
                    "サーバースタッツの改名がレートリミットに当たったため、このチャンネルの改名を1時間止めます: guild={gid} channel={channel_id}"
                );
                let blocked_at = now_epoch();
                renames.insert(*channel_id, stats::rate_limit_blocked_until(blocked_at));
                record_renames(guild_settings, gid, &renames, blocked_at);
            }
            Ok(Err(error)) => {
                tracing::debug!("サーバースタッツを更新できませんでした: guild={gid} channel={channel_id}: {error}");
            }
            Err(_) => {
                tracing::debug!("サーバースタッツの更新がタイムアウトしました: guild={gid} channel={channel_id}");
            }
        }
    }
}

fn is_rate_limited(error: &serenity::Error) -> bool {
    match error {
        serenity::Error::Http(http_error) => {
            matches!(http_error.status_code(), Some(code) if code.as_u16() == 429)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_is_ten_minutes() {
        assert_eq!(stats::INTERVAL_SECONDS, 600);
    }

    #[test]
    fn rename_gate_uses_logic() {
        // 名前が一致していれば force でも試行しない（settings.rs の
        // 簡易版と違い、定期ドライバは Python 版の判定をそのまま使う）。
        assert!(!stats::should_attempt_rename(
            Some("メンバー: 3"),
            "メンバー: 3",
            0.0,
            100.0,
            true
        ));
    }
}
