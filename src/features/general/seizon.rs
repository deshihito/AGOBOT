//! 生存確認（fujo）配線（原本: src/core/game/seizon/cog.py +
//! src/core/game/seizon/analysis.py、入口は src/core/general/entry.py の
//! dispatch_general の "fujo_*" と /fujo コマンド）。
//!
//! 原本は自前 DB API の fujo_users / fujo_activities テーブルを使うが、
//! DB API は Rust 配線に未接続。そのため状態は配線ファイル内の
//! SeizonFeature（data_file("fujo.json")、Python 版テーブルと同形式の
//! users / activities）が保持する最小ストアで代替する（TODO: DB API
//! 接続時に差し替え）。高度計算（compute_altitude 等）は cog.py 側の
//! 純関数でロジック層に未移植のため、本ファイル内に移植して置く。
//! 時間帯分析はロジック層 seizon.rs（average_hourly_profile）を使う。
//!
//! Python 版との差分:
//! - ランキング盤面・分析グラフの PNG は移植済み（フォントが無い
//!   環境ではテキストへフォールバック）。
//! - PRESENCE 検知は main.rs の PresenceUpdate フックから記録する
//!   （GUILD_PRESENCES インテントが必要）。
//! - 督促（check_duo_pester）の DM 送信は行い、失敗時は警報チャンネルへ
//!   送る原本のフォールバックを踏襲する。

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use poise::serenity_prelude as serenity;
use serenity::{
    ChannelId, ComponentInteraction, CreateEmbed, CreateInteractionResponse,
    CreateInteractionResponseMessage, CreateMessage, Message, UserId, VoiceState,
};

use super::econ::now_epoch;
use crate::features::game::data_file;
use crate::features::game::lobby::respond_ephemeral;
use crate::features::{Context, Data, Error};
use crate::logic::game::seizon::{
    average_hourly_profile, chart_layout, ActivityRecord, DetectedAt, HourlyProfile, COLOR_BAR,
    COLOR_BAR_PEAK, COLOR_BG, COLOR_FG, COLOR_GRID, COLOR_SUB,
};
use crate::logic::general::wallet::fmt_thousands;
use crate::logic::support::common::Json;
use crate::shared::json_store::{DirtyFlush, JsonStore};

const FOOTER: &str = "fujo status";

/// 高度 (m) の表示（Python 版 f"{alt:,.0f}" 相当）。
fn fmt_m(value: f64) -> String {
    fmt_thousands(value.round() as i64)
}
/// 検知の間引き間隔（Python 版 RECORD_INTERVAL = 5分）。
const RECORD_INTERVAL_SECS: f64 = 300.0;
/// 高度の半減期（時間）と計算窓（日）。
const ALTITUDE_HALF_LIFE_HOURS: f64 = 30.0;
const ALTITUDE_WINDOW_DAYS: f64 = 14.0;
const ALTITUDE_CRASH_FLOOR: f64 = 1.0;

// ---------------------------------------------------------------------------
// 高度モデル（cog.py の compute_altitude / altitude_band /
// hours_until_crash の移植。ロジック層に無いため配線内に置く）
// ---------------------------------------------------------------------------

/// シグナル種別ごとのブースト量 (m)。
pub fn altitude_boost(signal_type: &str) -> f64 {
    match signal_type.to_ascii_uppercase().as_str() {
        "VOICE" => 120.0,
        "MESSAGE" => 90.0,
        "PRESENCE" => 30.0,
        _ => 60.0,
    }
}

/// 検知1件（高度計算用）。
#[derive(Debug, Clone, PartialEq)]
pub struct AltitudeRecord {
    /// UTC エポック秒。
    pub at_secs: f64,
    pub signal_type: String,
}

/// 検知ログから now（UTC エポック秒）時点の高度 (m) を計算する純関数。
pub fn compute_altitude(records: &[AltitudeRecord], now_secs: f64) -> f64 {
    let window_start = now_secs - ALTITUDE_WINDOW_DAYS * 86_400.0;
    let mut total = 0.0;
    for record in records {
        if record.at_secs > now_secs || record.at_secs < window_start {
            continue;
        }
        let age_hours = (now_secs - record.at_secs) / 3600.0;
        total +=
            altitude_boost(&record.signal_type) * 0.5f64.powf(age_hours / ALTITUDE_HALF_LIFE_HOURS);
    }
    total
}

/// 高度帯の (状態ラベル, embed の色)。
pub fn altitude_band(altitude: f64) -> (&'static str, u32) {
    const BANDS: [(f64, &str, u32); 6] = [
        (3000.0, "成層圏", 0x3498DB),
        (1000.0, "巡航高度", 0x2ECC71),
        (300.0, "低空飛行", 0xF1C40F),
        (50.0, "降下中", 0xE67E22),
        (ALTITUDE_CRASH_FLOOR, "墜落寸前", 0xE74C3C),
        (0.0, "墜落", 0x34495E),
    ];
    for (floor, label, color) in BANDS {
        if altitude >= floor {
            return (label, color);
        }
    }
    ("墜落", 0x34495E)
}

/// このまま活動が無い場合に墜落するまでの時間。墜落済みは None。
pub fn hours_until_crash(altitude: f64) -> Option<f64> {
    if altitude < ALTITUDE_CRASH_FLOOR {
        return None;
    }
    Some(ALTITUDE_HALF_LIFE_HOURS * (altitude / ALTITUDE_CRASH_FLOOR).log2())
}

/// 称号（cog.py の calculate_title）。records は直近30日の検知。
pub fn calculate_title(records: &[AltitudeRecord]) -> &'static str {
    let total = records.len();
    if total < 5 {
        return "一般サバイバー";
    }
    let (mut msg, mut voice, mut presence) = (0usize, 0usize, 0usize);
    let mut night = 0usize;
    for record in records {
        match record.signal_type.as_str() {
            "MESSAGE" => msg += 1,
            "VOICE" => voice += 1,
            "PRESENCE" => presence += 1,
            _ => {}
        }
        // JST の時刻で 23時〜5時を夜間とする。
        let jst_hour = (((record.at_secs as i64 + 9 * 3600).rem_euclid(86_400)) / 3600) as u32;
        if !(5..23).contains(&jst_hour) {
            night += 1;
        }
    }
    let total = total as f64;
    if night as f64 / total >= 0.35 {
        "夜行性"
    } else if (msg + voice) as f64 / total <= 0.05 {
        let _ = presence;
        "永遠のROMラー"
    } else if voice as f64 / total >= 0.40 {
        "出会い厨"
    } else if msg as f64 / total >= 0.40 {
        "おしゃべりマシン"
    } else {
        "一般サバイバー"
    }
}

// ---------------------------------------------------------------------------
// 状態ストア（fujo_users / fujo_activities の最小代替）
// ---------------------------------------------------------------------------

/// 登録ユーザー1人分（fujo_users の行相当）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SeizonUser {
    pub streak_count: i64,
    /// JST の暦日 "YYYY-MM-DD"。
    pub last_streak_date: Option<String>,
    pub is_frozen: bool,
    pub last_pester_level: i64,
    pub panic_days: Option<i64>,
    pub panic_message: Option<String>,
    pub panic_channel_id: Option<u64>,
    /// UTC エポック秒。
    pub last_panic_at: Option<f64>,
}

/// 検知ログ1件（fujo_activities の行相当）。
#[derive(Debug, Clone, PartialEq)]
pub struct SeizonActivity {
    pub user_id: u64,
    /// UTC エポック秒。
    pub at_secs: f64,
    pub signal_type: String,
    pub status: String,
}

/// 生存確認の状態ストア（ファイル: fujo.json）。
pub struct SeizonFeature {
    file: JsonStore,
    pub users: BTreeMap<String, SeizonUser>,
    pub activities: Vec<SeizonActivity>,
    /// ユーザーごとの最終記録時刻（間引き用、メモリのみ）。
    last_record: BTreeMap<u64, f64>,
    /// 直前に観測したプレゼンス状態（変化検出用、メモリのみ）。
    /// serenity の PresenceUpdate には旧状態が含まれないため自前で持つ。
    last_presence: BTreeMap<u64, String>,
}

fn json_i64(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Int(v)) => *v,
        Some(Json::Num(v)) => *v as i64,
        Some(Json::Bool(b)) => *b as i64,
        _ => 0,
    }
}

fn json_f64(value: Option<&Json>) -> Option<f64> {
    match value {
        Some(Json::Int(v)) => Some(*v as f64),
        Some(Json::Num(v)) => Some(*v),
        _ => None,
    }
}

fn json_text(value: Option<&Json>) -> Option<String> {
    match value {
        Some(Json::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

impl SeizonFeature {
    pub fn load_default() -> Self {
        Self::load_from(data_file("fujo.json"))
    }

    pub fn load_from(path: PathBuf) -> Self {
        let file = JsonStore::load_with(path, DirtyFlush::new(1, Duration::from_secs(0)));
        let mut users = BTreeMap::new();
        let mut activities = Vec::new();
        if let Some(Json::Obj(rows)) = file.state().get("users") {
            for (uid, row) in rows {
                users.insert(
                    uid.clone(),
                    SeizonUser {
                        streak_count: json_i64(row.get("streak_count")),
                        last_streak_date: json_text(row.get("last_streak_date")),
                        is_frozen: matches!(row.get("is_frozen"), Some(Json::Bool(true))),
                        last_pester_level: json_i64(row.get("last_pester_level")),
                        panic_days: match row.get("panic_days") {
                            Some(Json::Int(v)) => Some(*v),
                            Some(Json::Num(v)) => Some(*v as i64),
                            _ => None,
                        },
                        panic_message: json_text(row.get("panic_message")),
                        panic_channel_id: match row.get("panic_channel_id") {
                            Some(Json::Int(v)) if *v > 0 => Some(*v as u64),
                            _ => None,
                        },
                        last_panic_at: json_f64(row.get("last_panic_at")),
                    },
                );
            }
        }
        if let Some(Json::Arr(rows)) = file.state().get("activities") {
            for row in rows {
                let Some(user_id) = json_f64(row.get("user_id")).map(|v| v as u64) else {
                    continue;
                };
                let Some(at_secs) = json_f64(row.get("detected_at")) else {
                    continue;
                };
                activities.push(SeizonActivity {
                    user_id,
                    at_secs,
                    signal_type: json_text(row.get("signal_type")).unwrap_or_default(),
                    status: json_text(row.get("status")).unwrap_or_default(),
                });
            }
        }
        Self {
            file,
            users,
            activities,
            last_record: BTreeMap::new(),
            last_presence: BTreeMap::new(),
        }
    }

    pub fn sync(&mut self) {
        let users: Vec<(String, Json)> = self
            .users
            .iter()
            .map(|(uid, user)| {
                let mut pairs = vec![
                    ("streak_count".to_string(), Json::Int(user.streak_count)),
                    ("is_frozen".to_string(), Json::Bool(user.is_frozen)),
                    (
                        "last_pester_level".to_string(),
                        Json::Int(user.last_pester_level),
                    ),
                ];
                if let Some(date) = &user.last_streak_date {
                    pairs.push(("last_streak_date".to_string(), Json::Str(date.clone())));
                }
                if let Some(days) = user.panic_days {
                    pairs.push(("panic_days".to_string(), Json::Int(days)));
                }
                if let Some(message) = &user.panic_message {
                    pairs.push(("panic_message".to_string(), Json::Str(message.clone())));
                }
                if let Some(channel) = user.panic_channel_id {
                    pairs.push(("panic_channel_id".to_string(), Json::Int(channel as i64)));
                }
                if let Some(at) = user.last_panic_at {
                    pairs.push(("last_panic_at".to_string(), Json::Num(at)));
                }
                (uid.clone(), Json::Obj(pairs))
            })
            .collect();
        let activities: Vec<Json> = self
            .activities
            .iter()
            .map(|activity| {
                Json::Obj(vec![
                    ("user_id".to_string(), Json::Int(activity.user_id as i64)),
                    ("detected_at".to_string(), Json::Num(activity.at_secs)),
                    (
                        "signal_type".to_string(),
                        Json::Str(activity.signal_type.clone()),
                    ),
                    ("status".to_string(), Json::Str(activity.status.clone())),
                ])
            })
            .collect();
        self.file.update(|slot| {
            *slot = Json::Obj(vec![
                ("users".to_string(), Json::Obj(users)),
                ("activities".to_string(), Json::Arr(activities)),
            ])
        });
        self.file.flush();
    }

    pub fn is_registered(&self, user_id: u64) -> bool {
        self.users.contains_key(&user_id.to_string())
    }

    /// 最新の検知（無ければ None）。
    pub fn latest_activity(&self, user_id: u64) -> Option<&SeizonActivity> {
        self.activities
            .iter()
            .filter(|a| a.user_id == user_id)
            .max_by(|a, b| a.at_secs.total_cmp(&b.at_secs))
    }

    /// since（UTC エポック秒）以降の検知を AltitudeRecord で返す。
    pub fn records_since(&self, user_id: u64, since_secs: f64) -> Vec<AltitudeRecord> {
        self.activities
            .iter()
            .filter(|a| a.user_id == user_id && a.at_secs >= since_secs)
            .map(|a| AltitudeRecord {
                at_secs: a.at_secs,
                signal_type: a.signal_type.clone(),
            })
            .collect()
    }

    /// 検知を記録する（登録者のみ・5分間引き・ストリーク更新）。
    /// 記録したら true。
    pub fn record_activity(
        &mut self,
        user_id: u64,
        signal_type: &str,
        status: &str,
        now_secs: f64,
    ) -> bool {
        if !self.is_registered(user_id) {
            return false;
        }
        if let Some(last) = self.last_record.get(&user_id) {
            if now_secs - last < RECORD_INTERVAL_SECS {
                return false;
            }
        }
        self.last_record.insert(user_id, now_secs);
        self.activities.push(SeizonActivity {
            user_id,
            at_secs: now_secs,
            signal_type: signal_type.to_string(),
            status: status.to_string(),
        });
        // 古い検知は保持期間（分析窓+高度窓より長めの40日）で落とす。
        let cutoff = now_secs - 40.0 * 86_400.0;
        self.activities.retain(|a| a.at_secs >= cutoff);
        // ストリーク更新（JST 暦日ベース、フリーズは1日分の空白を許す）。
        let today = super::econ::jst_day_number(now_secs);
        let user = self.users.entry(user_id.to_string()).or_default();
        let last_day = user.last_streak_date.as_deref().and_then(|text| {
            let (y, rest) = text.split_once('-')?;
            let (m, d) = rest.split_once('-')?;
            Some(super::econ::days_from_civil(
                y.parse().ok()?,
                m.parse().ok()?,
                d.parse().ok()?,
            ))
        });
        if last_day != Some(today) {
            let new_streak = match last_day {
                None => 1,
                Some(day) if day == today - 1 => user.streak_count + 1,
                Some(day) if user.is_frozen && day == today - 2 => user.streak_count + 1,
                _ => 1,
            };
            user.streak_count = new_streak;
            user.last_streak_date = Some(super::econ::date_string_from_day(today));
            user.is_frozen = false;
        }
        if user.last_pester_level != 0 {
            user.last_pester_level = 0;
        }
        self.sync();
        true
    }
}

// ---------------------------------------------------------------------------
// 表示
// ---------------------------------------------------------------------------

fn simple_embed(title: &str, description: &str, color: u32) -> CreateEmbed {
    CreateEmbed::new()
        .title(title)
        .description(description)
        .color(color)
        .footer(serenity::CreateEmbedFooter::new(FOOTER))
}

/// 生存ステータス Embed（cog.py の status_embed_for 相当）。
pub fn status_embed(feature: &SeizonFeature, target_id: u64, now_secs: f64) -> Option<CreateEmbed> {
    if !feature.is_registered(target_id) {
        return None;
    }
    let latest = feature.latest_activity(target_id)?;
    let user = feature.users.get(&target_id.to_string());
    let streak = user.map(|u| u.streak_count).unwrap_or(0);
    let is_frozen = user.map(|u| u.is_frozen).unwrap_or(false);
    let hours_passed = ((now_secs - latest.at_secs) / 3600.0).max(0.0);
    let (label, color) = if hours_passed < 12.0 {
        ("良好", 0x2ECC71)
    } else if hours_passed < 48.0 {
        ("注意", 0xF1C40F)
    } else if hours_passed < 168.0 {
        ("警戒", 0xE67E22)
    } else if hours_passed < 720.0 {
        ("霊体化", 0x9B59B6)
    } else {
        ("化石化", 0x34495E)
    };
    let zombie_rate = ((hours_passed / (7.0 * 24.0) * 100.0) as i64).min(100);
    let survival_rate = 100 - zombie_rate;
    let filled = (survival_rate / 10) as usize;
    let bar = format!(
        "[{}{}] {}%",
        "█".repeat(filled),
        "░".repeat(10 - filled),
        survival_rate
    );
    let records = feature.records_since(target_id, now_secs - 30.0 * 86_400.0);
    let title = calculate_title(&records);
    Some(
CreateEmbed::new()
.title(format!("生存ステータス - <@{target_id}>"))
.description(format!(
"**判定**: {label}\n**称号**: {title}\n**連続生存日数**: {streak} 日{}\n**最終アクティブ**: <t:{}:R>（<t:{}:F>）\n**生存確率**: `{bar}`\n**ゾンビ化率**: {zombie_rate}%\n**最後の検知**: {}",
if is_frozen { "（フリーズ中）"} else { ""},
latest.at_secs as i64,
latest.at_secs as i64,
latest.signal_type,
))
.color(color)
.footer(serenity::CreateEmbedFooter::new(FOOTER)),
)
}

/// 現在の高度 Embed（cog.py の hindo 相当）。
pub fn hindo_embed(feature: &SeizonFeature, target_id: u64, now_secs: f64) -> Option<CreateEmbed> {
    if !feature.is_registered(target_id) {
        return None;
    }
    let records = feature.records_since(target_id, now_secs - ALTITUDE_WINDOW_DAYS * 86_400.0);
    let altitude = compute_altitude(&records, now_secs);
    let altitude_24h_ago = compute_altitude(&records, now_secs - 24.0 * 3600.0);
    let (label, color) = altitude_band(altitude);
    let diff = altitude - altitude_24h_ago;
    let trend = if altitude_24h_ago <= 0.0 && altitude > 0.0 {
        "離陸しました 🛫".to_string()
    } else if diff > 1.0 {
        format!("上昇中 📈（24 時間で +{} m）", fmt_m(diff))
    } else if diff < -1.0 {
        format!("下降中 📉（24 時間で {} m）", fmt_m(diff))
    } else {
        "ほぼ水平飛行".to_string()
    };
    let fall_text = match hours_until_crash(altitude) {
        None => "墜落しています。何か活動が検知されれば再浮上できます。".to_string(),
        Some(until) if until >= 48.0 => {
            format!(
                "このまま活動がなくても、墜落まで約 {:.1} 日あります。",
                until / 24.0
            )
        }
        Some(until) => format!("このまま活動がないと、約 {until:.0} 時間で墜落します。"),
    };
    let latest = feature.latest_activity(target_id);
    let latest_text = match latest {
        Some(activity) => format!(
            "<t:{}:R>（{}）",
            activity.at_secs as i64, activity.signal_type
        ),
        None => "-".to_string(),
    };
    Some(
CreateEmbed::new()
.title(format!("現在の高度 - <@{target_id}>"))
.description(format!(
"**現在の高度**: **{} m**\n**状態**: {label}\n**高度の動き（24 時間）**: {trend}\n**墜落まで**: {fall_text}\n**最終検知**: {latest_text}",
                fmt_m(altitude)
            ))
.color(color)
.footer(serenity::CreateEmbedFooter::new(
"fujo status（高度は検知のたびに上がり、時間とともに下がります）",
)),
)
}

// ---------------------------------------------------------------------------
// パネル入口（dispatch 値: fujo_*）
// ---------------------------------------------------------------------------

async fn respond_embed(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    embed: CreateEmbed,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// Embed＋画像ファイルで応答する（盤面・グラフ用）。
async fn respond_embed_with_file(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    embed: CreateEmbed,
    bytes: Vec<u8>,
    filename: &str,
) -> Result<(), Error> {
    interaction
        .create_response(
            http,
            CreateInteractionResponse::Message(
                CreateInteractionResponseMessage::new()
                    .embed(embed)
                    .add_file(serenity::CreateAttachment::bytes(
                        bytes,
                        filename.to_string(),
                    ))
                    .ephemeral(true),
            ),
        )
        .await?;
    Ok(())
}

/// /general パネルからの入口。value は panel の dispatch 値そのまま
/// （"fujo_register" 等）。entry.py は接頭辞を外して fujo(interaction,
/// action, None, "active", None, None) へ渡す。
pub async fn open_panel(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    owner: u64,
) -> Result<(), Error> {
    // dispatch 値は呼び出し側（panel）が value で分岐してから本関数を
    // 呼ぶ前提のため、ここでは open_panel_for に委譲する。
    let _ = (ctx, data, interaction, owner);
    Ok(())
}

/// dispatch 値を受けて fujo アクションを実行する本体。
pub async fn open_panel_for(
    ctx: &Context<'_>,
    data: &Data,
    interaction: &ComponentInteraction,
    owner: u64,
    value: &str,
) -> Result<(), Error> {
    let http = ctx.serenity_context();
    let action = value.strip_prefix("fujo_").unwrap_or(value);
    let now = now_epoch();
    match action {
        "register" => {
            let (embed, recorded) = {
                let mut feature = data.seizon.lock().unwrap();
                if feature.is_registered(owner) {
                    feature.users.remove(&owner.to_string());
                    feature.activities.retain(|a| a.user_id != owner);
                    feature.sync();
                    (
                        simple_embed(
                            "追跡解除",
                            "fujo statusの追跡を解除しました。これまでの記録と設定も消えました。",
                            0xE74C3C,
                        ),
                        false,
                    )
                } else {
                    feature
                        .users
                        .insert(owner.to_string(), SeizonUser::default());
                    feature.sync();
                    (
simple_embed(
"追跡開始",
"fujo statusの追跡を始めました。発言・通話・オンライン状態から生存を記録します。\nもう一度実行すると解除できます。",
0x2ECC71,
),
true,
)
                }
            };
            respond_embed(http, interaction, embed).await?;
            if recorded {
                let mut feature = data.seizon.lock().unwrap();
                feature.record_activity(owner, "COMMAND", "online", now);
            }
            Ok(())
        }
        "status" => {
            let embed = {
                let feature = data.seizon.lock().unwrap();
                status_embed(&feature, owner, now)
            };
            match embed {
                Some(embed) => respond_embed(http, interaction, embed).await,
                None => {
                    respond_ephemeral(
                        http,
                        interaction,
                        "先に追跡登録をしてください（パネルの「追跡登録・解除」）。",
                    )
                    .await
                }
            }
        }
        "hindo" => {
            let embed = {
                let feature = data.seizon.lock().unwrap();
                hindo_embed(&feature, owner, now)
            };
            match embed {
                Some(embed) => respond_embed(http, interaction, embed).await,
                None => {
                    respond_ephemeral(
                        http,
                        interaction,
                        "先に追跡登録をしてください（パネルの「追跡登録・解除」）。",
                    )
                    .await
                }
            }
        }
        "analysis" => {
            let profile = {
                let feature = data.seizon.lock().unwrap();
                let records: Vec<ActivityRecord> = feature
                    .activities
                    .iter()
                    .filter(|a| a.user_id == owner)
                    .map(|a| ActivityRecord {
                        detected_at: Some(DetectedAt::EpochMicros(
                            (a.at_secs * 1_000_000.0) as i64,
                        )),
                    })
                    .collect();
                average_hourly_profile(&records, (now * 1_000_000.0) as i64)
            };
            match profile {
                None => {
                    let embed = simple_embed(
                        "fujo分析",
                        "まだデータが少ないため、時間帯の傾向は出せません。検知が数日分たまると、どの時間帯によく検知されるかを1日平均で見られるようになります。",
                        0x95A5A6,
                    );
                    respond_embed(http, interaction, embed).await
                }
                Some(profile) => {
                    let peak_avg = profile.averages[profile.peak_hour];
                    let body = format!(
                        "直近30日のうち検知のあった{}日分の、時間帯ごとの1日あたり平均検知回数です（今日の分は含みません）。\n最も活動的な時間帯は **{}時台**（1日平均 {peak_avg:.1} 回）です。",
                        profile.days, profile.peak_hour,
                    );
                    let display_name = interaction
                        .member
                        .as_ref()
                        .and_then(|member| member.nick.clone())
                        .unwrap_or_else(|| interaction.user.name.clone());
                    match render_hourly_chart_png(&profile, &format!("fujo分析 - {display_name}"))
                    {
                        Some(png) => {
                            let embed = simple_embed("fujo分析", &body, 0x2ECC71)
                                .image("attachment://fujo_analysis.png");
                            respond_embed_with_file(
                                http,
                                interaction,
                                embed,
                                png,
                                "fujo_analysis.png",
                            )
                            .await
                        }
                        None => {
                            // フォントが無い環境では数値テキストで代替する。
                            let bars: Vec<String> = (0..24)
                                .map(|hour| format!("{hour}時: {:.1}回", profile.averages[hour]))
                                .collect();
                            let embed = simple_embed(
                                "fujo分析",
                                &format!("{body}\n\n{}", bars.join("\n")),
                                0x2ECC71,
                            );
                            respond_embed(http, interaction, embed).await
                        }
                    }
                }
            }
        }
        "ranking" => {
            let (embed, png) =
                ranking_board_response(http, data, interaction.guild_id.map(|g| g.get()), now)
                    .await;
            match png {
                Some(bytes) => {
                    respond_embed_with_file(http, interaction, embed, bytes, "fujo_leaderboard.png")
                        .await
                }
                None => respond_embed(http, interaction, embed).await,
            }
        }
        "freeze" => {
            // ガードを await の前に落とすため、更新はブロック内で済ませる。
            let registered = {
                let mut feature = data.seizon.lock().unwrap();
                if feature.is_registered(owner) {
                    if let Some(user) = feature.users.get_mut(&owner.to_string()) {
                        user.is_frozen = true;
                    }
                    feature.sync();
                    true
                } else {
                    false
                }
            };
            if !registered {
                return respond_ephemeral(
                    http,
                    interaction,
                    "先に追跡登録をしてください（パネルの「追跡登録・解除」）。",
                )
                .await;
            }
            respond_embed(
                http,
                interaction,
                simple_embed(
                    "ストリークフリーズ",
                    "1 日分の保護をかけました。1 日まるごと姿を見せなくても、連続生存日数は途切れません。\n次に検知されたときに保護は使い切りになります。",
                    0x3498DB,
                ),
            )
            .await
        }
        "panic_disable" => {
            let registered = {
                let mut feature = data.seizon.lock().unwrap();
                if feature.is_registered(owner) {
                    if let Some(user) = feature.users.get_mut(&owner.to_string()) {
                        user.panic_days = None;
                        user.panic_message = None;
                        user.panic_channel_id = None;
                        user.last_panic_at = None;
                    }
                    feature.sync();
                    true
                } else {
                    false
                }
            };
            if !registered {
                return respond_ephemeral(
                    http,
                    interaction,
                    "先に追跡登録をしてください（パネルの「追跡登録・解除」）。",
                )
                .await;
            }
            respond_embed(
                http,
                interaction,
                simple_embed("警報解除", "失踪警報の設定を解除しました。", 0x95A5A6),
            )
            .await
        }
        // "panic_set" は days / message の引数が必要で、パネル dispatch
        // （entry.py）からは渡らないため原本でも到達しない。
        _ => respond_ephemeral(http, interaction, "指定された操作は利用できません。").await,
    }
}

/// 高度ランキング Embed（テキスト版、TOP5）。
/// guild_id がある場合はそのギルドのメンバーに絞るのが原本だが、
/// 現在の高度1位（活動ボード用、Python 版 FujoSurvival.altitude_top）。
/// 母集団は登録者 ∩ member_ids（None なら登録者全体）、計算は
/// compute_altitude で窓内の記録から行う。(user_id, 高度, 高度帯ラベル)。
pub fn altitude_top(
    feature: &SeizonFeature,
    member_ids: Option<&std::collections::HashSet<u64>>,
    now_secs: f64,
) -> Option<(u64, f64, &'static str)> {
    let since = now_secs - ALTITUDE_WINDOW_DAYS * 86_400.0;
    let mut by_user: BTreeMap<u64, Vec<AltitudeRecord>> = BTreeMap::new();
    for activity in &feature.activities {
        if activity.at_secs < since {
            continue;
        }
        if !feature.users.contains_key(&activity.user_id.to_string()) {
            continue;
        }
        if let Some(members) = member_ids {
            if !members.contains(&activity.user_id) {
                continue;
            }
        }
        by_user
            .entry(activity.user_id)
            .or_default()
            .push(AltitudeRecord {
                at_secs: activity.at_secs,
                signal_type: activity.signal_type.clone(),
            });
    }
    let mut best: Option<(u64, f64)> = None;
    for (uid, records) in by_user {
        let altitude = compute_altitude(&records, now_secs);
        if best.map(|(_, top)| altitude > top).unwrap_or(true) {
            best = Some((uid, altitude));
        }
    }
    best.map(|(uid, altitude)| (uid, altitude, altitude_band(altitude).0))
}

/// 高度の表示文字列（Python 版 f"{altitude:,.0f}"）。
pub fn format_altitude(altitude: f64) -> String {
    fmt_m(altitude)
}

/// メンバー全件取得は配線側の都合で省略し登録者全体で集計する（差分）。
pub fn ranking_embed(
    feature: &SeizonFeature,
    _guild_id: Option<u64>,
    now_secs: f64,
) -> CreateEmbed {
    let since = now_secs - ALTITUDE_WINDOW_DAYS * 86_400.0;
    let mut by_user: BTreeMap<u64, Vec<AltitudeRecord>> = BTreeMap::new();
    for activity in &feature.activities {
        if activity.at_secs >= since {
            by_user
                .entry(activity.user_id)
                .or_default()
                .push(AltitudeRecord {
                    at_secs: activity.at_secs,
                    signal_type: activity.signal_type.clone(),
                });
        }
    }
    let mut scored: Vec<(u64, f64)> = by_user
        .into_iter()
        .map(|(uid, records)| (uid, compute_altitude(&records, now_secs)))
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    if scored.is_empty() {
        return simple_embed(
            "高度ランキング TOP5",
            "まだ誰も離陸していません。",
            0x2ECC71,
        );
    }
    let lines: Vec<String> = scored
        .iter()
        .take(5)
        .enumerate()
        .map(|(index, (uid, altitude))| {
            let (label, _) = altitude_band(*altitude);
            format!(
                "{}. <@{}> — {} m（{}）",
                index + 1,
                uid,
                fmt_m(*altitude),
                label
            )
        })
        .collect();
    simple_embed("高度ランキング TOP5", &lines.join("\n"), 0x2ECC71)
}

/// 時間帯グラフ PNG（Python 版 analysis.render_hourly_chart の移植）。
/// フォントが無ければ None。
pub fn render_hourly_chart_png(profile: &HourlyProfile, title: &str) -> Option<Vec<u8>> {
    use crate::shared::image::{
        draw_filled_rect_box, draw_line, draw_text, new_canvas, rgba, to_png_bytes,
    };
    let font = crate::features::game::board::load_board_font()?;
    let layout = chart_layout(profile);
    let mut img = new_canvas(layout.width, layout.height, COLOR_BG);
    let fg = rgba(COLOR_FG);
    let sub = rgba(COLOR_SUB);
    let grid = rgba(COLOR_GRID);
    let base_y = layout.base_y as i32;
    let margin_left = 64;
    let width = layout.width as i32;
    draw_text(&mut img, margin_left, 16, title, &font, 30.0, fg);
    draw_text(
        &mut img,
        margin_left,
        58,
        &layout.subtitle,
        &font,
        17.0,
        sub,
    );
    // 横グリッド 0 / 半分 / 最大と Y 軸ラベル。
    let plot_h = base_y - 112;
    for frac in [0.0f64, 0.5, 1.0] {
        let y = base_y - (plot_h as f64 * frac) as i32;
        draw_line(&mut img, margin_left, y, width - 20, y, grid, 1);
        let label = format!("{:.1}", layout.y_max * frac);
        let label_w = font.text_width(&label, 17.0) as i32;
        draw_text(
            &mut img,
            margin_left - 10 - label_w,
            y - 9,
            &label,
            &font,
            17.0,
            sub,
        );
    }
    draw_text(&mut img, 8, 112 - 26, "回/日", &font, 17.0, sub);
    for bar in &layout.bars {
        if bar.height > 0.0 {
            let color = rgba(if bar.is_peak {
                COLOR_BAR_PEAK
            } else {
                COLOR_BAR
            });
            draw_filled_rect_box(
                &mut img,
                bar.x0 as i32,
                base_y - bar.height as i32,
                bar.x1 as i32,
                base_y,
                color,
            );
            if let Some(value) = &bar.value_label {
                let value_w = font.text_width(value, 17.0);
                let vx = bar.x0 + ((bar.x1 - bar.x0) - value_w as f64) / 2.0;
                draw_text(
                    &mut img,
                    vx as i32,
                    base_y - bar.height as i32 - 22,
                    value,
                    &font,
                    17.0,
                    fg,
                );
            }
        }
        let hour_label = bar.hour.to_string();
        let label_w = font.text_width(&hour_label, 20.0);
        let slot = (width - margin_left - 20) as f64 / 24.0;
        let hx = margin_left as f64 + slot * bar.hour as f64 + (slot - label_w as f64) / 2.0;
        draw_text(
            &mut img,
            hx as i32,
            base_y + 8,
            &hour_label,
            &font,
            20.0,
            sub,
        );
    }
    draw_text(
        &mut img,
        width - 20 - 30,
        base_y + 30,
        "時",
        &font,
        17.0,
        sub,
    );
    Some(to_png_bytes(&img))
}

/// 高度ランキングの盤面つき応答（Python 版 ranking の active 分岐）。
/// 盤面 PNG を作れたら (Embed, Some(PNG))、無ければテキスト Embed。
pub async fn ranking_board_response(
    http: &serenity::Context,
    data: &Data,
    guild_id: Option<u64>,
    now_secs: f64,
) -> (CreateEmbed, Option<Vec<u8>>) {
    let scored = {
        let feature = data.seizon.lock().unwrap();
        scored_altitudes(&feature, now_secs)
    };
    if scored.is_empty() {
        return (
            simple_embed(
                "高度ランキング TOP5",
                "まだ誰も離陸していません。",
                0x2ECC71,
            ),
            None,
        );
    }
    let Some(font) = crate::features::game::board::load_board_font() else {
        let feature = data.seizon.lock().unwrap();
        return (ranking_embed(&feature, guild_id, now_secs), None);
    };
    let top: Vec<(u64, f64)> = scored.into_iter().take(5).collect();
    let ids: Vec<u64> = top.iter().map(|(uid, _)| *uid).collect();
    let mut names: std::collections::HashMap<u64, String> = std::collections::HashMap::new();
    for uid in &ids {
        let raw = match UserId::new(*uid).to_user(http).await {
            Ok(user) => user.global_name.clone().unwrap_or(user.name),
            Err(_) => String::new(),
        };
        names.insert(
            *uid,
            crate::shared::leaderboard::board_safe_name(&font, &raw, "ユーザー"),
        );
    }
    let avatars = crate::shared::leaderboard::fetch_avatar_bytes(http, &ids).await;
    let board_rows: Vec<crate::shared::leaderboard::BoardRow> = top
        .iter()
        .map(|(uid, altitude)| {
            crate::shared::leaderboard::BoardRow::new(
                names.get(uid).cloned().unwrap_or_default(),
                format!("{} m", fmt_m(*altitude)),
            )
            .with_user(*uid)
            .with_sub(altitude_band(*altitude).0)
        })
        .collect();
    let png = crate::shared::leaderboard::render_leaderboard_png(
        &font,
        "高度ランキング",
        &[(None, board_rows)],
        (22, 163, 74),
        "TOP5",
        true,
        None,
        &avatars,
        "まだ記録がありません。",
        "fujo-altitude",
    );
    if png.is_empty() {
        let feature = data.seizon.lock().unwrap();
        return (ranking_embed(&feature, guild_id, now_secs), None);
    }
    let embed = simple_embed("高度ランキング TOP5", "", 0x2ECC71)
        .image("attachment://fujo_leaderboard.png");
    (embed, Some(png))
}

/// 高度の集計（ranking_embed と盤面版で共用）。
fn scored_altitudes(feature: &SeizonFeature, now_secs: f64) -> Vec<(u64, f64)> {
    let since = now_secs - ALTITUDE_WINDOW_DAYS * 86_400.0;
    let mut by_user: BTreeMap<u64, Vec<AltitudeRecord>> = BTreeMap::new();
    for activity in &feature.activities {
        if activity.at_secs >= since {
            by_user
                .entry(activity.user_id)
                .or_default()
                .push(AltitudeRecord {
                    at_secs: activity.at_secs,
                    signal_type: activity.signal_type.clone(),
                });
        }
    }
    let mut scored: Vec<(u64, f64)> = by_user
        .into_iter()
        .map(|(uid, records)| (uid, compute_altitude(&records, now_secs)))
        .collect();
    scored.sort_by(|a, b| b.1.total_cmp(&a.1));
    scored
}

// ---------------------------------------------------------------------------
// 検知フック（main.rs の Message / VoiceState フックから呼ぶ想定）
// ---------------------------------------------------------------------------

/// メッセージ検知（原本 on_message）。登録者以外はストアを触らない。
pub async fn handle_message(_ctx: &serenity::Context, msg: &Message, data: &Data) {
    if msg.author.bot || msg.guild_id.is_none() {
        return;
    }
    let mut feature = data.seizon.lock().unwrap();
    feature.record_activity(msg.author.id.get(), "MESSAGE", "unknown", now_epoch());
}

/// VC 参加検知（原本 on_voice_state_update、参加時のみ）。
pub async fn handle_voice_state_update(
    _ctx: &serenity::Context,
    _old: Option<&VoiceState>,
    new: &VoiceState,
    data: &Data,
) {
    if new.channel_id.is_none() {
        return;
    }
    if new.member.as_ref().map(|m| m.user.bot).unwrap_or(false) {
        return;
    }
    let mut feature = data.seizon.lock().unwrap();
    feature.record_activity(new.user_id.get(), "VOICE", "online", now_epoch());
}

/// プレゼンス変化検知（原本 on_presence_update）。
/// Bot・オフラインへの変化・ステータス不変の更新は記録しない。
pub async fn handle_presence_update(
    ctx: &serenity::Context,
    new: &serenity::Presence,
    data: &Data,
) {
    use serenity::OnlineStatus;
    if new.status == OnlineStatus::Offline {
        return;
    }
    let user_id = new.user.id;
    if ctx
        .cache
        .user(user_id)
        .map(|user| user.bot)
        .unwrap_or(false)
    {
        return;
    }
    let status = match new.status {
        OnlineStatus::Online => "online",
        OnlineStatus::Idle => "idle",
        OnlineStatus::DoNotDisturb => "dnd",
        OnlineStatus::Invisible => "invisible",
        _ => "offline",
    };
    let mut feature = data.seizon.lock().unwrap();
    // 状態が変わっていない更新（アクティビティ変更など）は記録しない。
    if feature
        .last_presence
        .get(&user_id.get())
        .map(String::as_str)
        == Some(status)
    {
        return;
    }
    feature
        .last_presence
        .insert(user_id.get(), status.to_string());
    feature.record_activity(user_id.get(), "PRESENCE", status, now_epoch());
}

// ---------------------------------------------------------------------------
// 定期チェック（原本 tasks.loop: 失踪警報 30分 / 生存督促 1時間）
// ---------------------------------------------------------------------------

/// 失踪警報チェック1回分（原本 check_panic_alerts）。
pub async fn check_panic_alerts(ctx: &serenity::Context, seizon: &Arc<Mutex<SeizonFeature>>) {
    let now = now_epoch();
    let mut alerts: Vec<(u64, i64, String, u64)> = Vec::new();
    {
        let feature = seizon.lock().unwrap();
        for (uid, user) in &feature.users {
            let Some(days) = user.panic_days else {
                continue;
            };
            let Ok(uid_num) = uid.parse::<u64>() else {
                continue;
            };
            let Some(latest) = feature.latest_activity(uid_num) else {
                continue;
            };
            if now - latest.at_secs < days as f64 * 86_400.0 {
                continue;
            }
            if let Some(last_panic) = user.last_panic_at {
                if last_panic >= latest.at_secs {
                    continue;
                }
            }
            let Some(channel_id) = user.panic_channel_id else {
                continue;
            };
            alerts.push((
                uid_num,
                days,
                user.panic_message.clone().unwrap_or_default(),
                channel_id,
            ));
        }
    }
    for (uid, days, message, channel_id) in alerts {
        let embed = CreateEmbed::new()
            .title("失踪警報")
            .description(format!("<@{uid}> の反応が {days} 日以上途絶えています。"))
            .field(
                "残されたメッセージ",
                format!(
                    "> {}",
                    if message.is_empty() {
                        "（なし）".to_string()
                    } else {
                        message
                    }
                ),
                false,
            )
            .color(0xC0392B)
            .footer(serenity::CreateEmbedFooter::new(
                "fujo status - Emergency Alert",
            ));
        let sent = ChannelId::new(channel_id)
            .send_message(
                ctx,
                CreateMessage::new()
                    .content(format!("<@{uid}>"))
                    .embed(embed)
                    .allowed_mentions(
                        serenity::CreateAllowedMentions::new().users(vec![UserId::new(uid)]),
                    ),
            )
            .await;
        if sent.is_ok() {
            let mut feature = seizon.lock().unwrap();
            if let Some(user) = feature.users.get_mut(&uid.to_string()) {
                user.last_panic_at = Some(now);
            }
            feature.sync();
        }
    }
}

/// 生存督促チェック1回分（原本 check_duo_pester）。
pub async fn check_duo_pester(ctx: &serenity::Context, seizon: &Arc<Mutex<SeizonFeature>>) {
    let now = now_epoch();
    let mut targets: Vec<(u64, i64, String, u32, Option<u64>)> = Vec::new();
    {
        let feature = seizon.lock().unwrap();
        for (uid, user) in &feature.users {
            let Ok(uid_num) = uid.parse::<u64>() else {
                continue;
            };
            let Some(latest) = feature.latest_activity(uid_num) else {
                continue;
            };
            let hours = (now - latest.at_secs) / 3600.0;
            let (level, text, color) = if hours >= 72.0 {
                (
                    3,
                    "あなたの存在がログから消えかけています。何か発言してください。",
                    0x9B59B6,
                )
            } else if hours >= 48.0 {
                (
                    2,
                    "このままだと連続生存日数がリセットされます。生存報告をお願いします。",
                    0xE67E22,
                )
            } else if hours >= 24.0 {
                (
                    1,
                    "今日はまだ生存が確認できていません。寂しいです。",
                    0xF1C40F,
                )
            } else {
                continue;
            };
            if level <= user.last_pester_level {
                continue;
            }
            targets.push((
                uid_num,
                level,
                text.to_string(),
                color,
                user.panic_channel_id,
            ));
        }
    }
    for (uid, level, text, color, fallback_channel) in targets {
        let embed = CreateEmbed::new()
            .title("生存督促")
            .description(text)
            .color(color)
            .footer(serenity::CreateEmbedFooter::new(
                "fujo status - Duo Protocol",
            ));
        let mut sent = false;
        if let Ok(user) = UserId::new(uid).to_user(ctx).await {
            if user
                .dm(ctx, CreateMessage::new().embed(embed.clone()))
                .await
                .is_ok()
            {
                sent = true;
            }
        }
        if !sent {
            if let Some(channel_id) = fallback_channel {
                let _ = ChannelId::new(channel_id)
                    .send_message(
                        ctx,
                        CreateMessage::new()
                            .content(format!("<@{uid}>"))
                            .embed(embed),
                    )
                    .await;
            }
        }
        let mut feature = seizon.lock().unwrap();
        if let Some(user) = feature.users.get_mut(&uid.to_string()) {
            user.last_pester_level = level;
        }
        feature.sync();
    }
}

/// 定期チェックのループを開始する（原本 tasks.loop 相当）。
/// main.rs の setup から呼ぶ想定。
pub fn spawn_checks(ctx: serenity::Context, seizon: Arc<Mutex<SeizonFeature>>) {
    let panic_ctx = ctx.clone();
    let panic_seizon = Arc::clone(&seizon);
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(30 * 60)).await;
            check_panic_alerts(&panic_ctx, &panic_seizon).await;
        }
    });
    tokio::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_secs(60 * 60)).await;
            check_duo_pester(&ctx, &seizon).await;
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hourly_chart_png_dimensions_when_font_available() {
        let mut averages = [0.0f64; 24];
        averages[3] = 2.0;
        averages[15] = 1.0;
        let profile = HourlyProfile {
            averages,
            days: 5,
            total: 15,
            peak_hour: 3,
            window_start: crate::logic::game::seizon::Date {
                year: 2026,
                month: 11,
                day: 1,
            },
            window_end: crate::logic::game::seizon::Date {
                year: 2026,
                month: 11,
                day: 30,
            },
        };
        if let Some(png) = render_hourly_chart_png(&profile, "fujo分析 - test") {
            let img = image::load_from_memory(&png).expect("png");
            assert_eq!((img.width(), img.height()), (960, 520));
        }
    }

    fn feature() -> (SeizonFeature, PathBuf) {
        let path =
            std::env::temp_dir().join(format!("agobot-fujo-test-{}.json", std::process::id()));
        let _ = std::fs::remove_file(&path);
        (SeizonFeature::load_from(path.clone()), path)
    }

    #[test]
    fn altitude_matches_python_model() {
        // 検知直後はブーストそのまま、半減期30時間で半分になる。
        let records = vec![AltitudeRecord {
            at_secs: 1_000_000.0,
            signal_type: "VOICE".to_string(),
        }];
        assert_eq!(compute_altitude(&records, 1_000_000.0), 120.0);
        let later = compute_altitude(&records, 1_000_000.0 + 30.0 * 3600.0);
        assert!((later - 60.0).abs() < 1e-9);
        // 窓（14日）より古い記録と未来の記録は無視。
        assert_eq!(
            compute_altitude(&records, 1_000_000.0 + 15.0 * 86_400.0),
            0.0
        );
        assert_eq!(compute_altitude(&records, 999_999.0), 0.0);
        assert_eq!(altitude_band(3000.0).0, "成層圏");
        assert_eq!(altitude_band(0.5).0, "墜落");
        assert_eq!(hours_until_crash(0.5), None);
        assert!((hours_until_crash(2.0).unwrap() - 30.0).abs() < 1e-9);
    }

    #[test]
    fn record_throttling_and_streak() {
        let (mut feature, path) = feature();
        let now = 1_700_000_000.0;
        // 未登録者は記録しない。
        assert!(!feature.record_activity(42, "MESSAGE", "online", now));
        feature.users.insert(42.to_string(), SeizonUser::default());
        assert!(feature.record_activity(42, "MESSAGE", "online", now));
        // 5分以内の再検知は間引く。
        assert!(!feature.record_activity(42, "MESSAGE", "online", now + 60.0));
        assert!(feature.record_activity(42, "VOICE", "online", now + 400.0));
        assert_eq!(feature.users["42"].streak_count, 1);
        // 翌日（JST）の検知でストリークが伸びる。
        assert!(feature.record_activity(42, "MESSAGE", "online", now + 86_400.0));
        assert_eq!(feature.users["42"].streak_count, 2);
        // 永続化の往復。
        let reloaded = SeizonFeature::load_from(path.clone());
        assert_eq!(reloaded.users["42"].streak_count, 2);
        assert_eq!(reloaded.activities.len(), 3);
        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn title_rules() {
        let base = 1_700_000_000.0;
        let voice_heavy: Vec<AltitudeRecord> = (0..10)
            .map(|i| AltitudeRecord {
                at_secs: base + i as f64 * 3600.0,
                signal_type: "VOICE".to_string(),
            })
            .collect();
        assert_eq!(calculate_title(&voice_heavy), "出会い厨");
        assert_eq!(calculate_title(&voice_heavy[..3]), "一般サバイバー");
    }
}
