//! 経済系配線（items / workshop / market / circulation / money_panel /
//! exp）の共通ヘルパー。
//!
//! - 2種類の Json 型（support::common と circulation）の相互変換
//! - JST の日付・ISO 8601 文字列と Unix 秒の相互変換
//!   （Python 版の保存形式は JST オフセット付き ISO 文字列）
//! - パネルのコンポーネント待ち（本人のみ操作可）の共通処理
//!
//! Python 版との差分:
//! - 各ストアの保存は DirtyFlush（20件/60秒）でなく変更のたびに flush
//!   する（LocalWallet と同じ方針）。ファイル形式自体は Python 版と同一。

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use poise::futures_util::StreamExt;
use poise::serenity_prelude as serenity;
use serenity::{ComponentInteraction, Message};

use crate::features::Error;
use crate::logic::general::circulation::Json as CircJson;
use crate::logic::support::common::Json as SupportJson;

/// 現在時刻（Unix 秒、f64）。Python 版 time.time() 相当。
pub fn now_epoch() -> f64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0)
}

/// 現在時刻（Unix 秒、整数）。
pub fn now_secs() -> i64 {
    now_epoch() as i64
}

// ---------------------------------------------------------------------------
// Json 型の相互変換（形は同一なので再帰的に写すだけ）
// ---------------------------------------------------------------------------

pub fn circ_from_support(value: &SupportJson) -> CircJson {
    match value {
        SupportJson::Null => CircJson::Null,
        SupportJson::Bool(b) => CircJson::Bool(*b),
        SupportJson::Int(n) => CircJson::Int(*n),
        SupportJson::Num(n) => CircJson::Num(*n),
        SupportJson::Str(s) => CircJson::Str(s.clone()),
        SupportJson::Arr(items) => CircJson::Arr(items.iter().map(circ_from_support).collect()),
        SupportJson::Obj(pairs) => CircJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), circ_from_support(v)))
                .collect(),
        ),
    }
}

pub fn support_from_circ(value: &CircJson) -> SupportJson {
    match value {
        CircJson::Null => SupportJson::Null,
        CircJson::Bool(b) => SupportJson::Bool(*b),
        CircJson::Int(n) => SupportJson::Int(*n),
        CircJson::Num(n) => SupportJson::Num(*n),
        CircJson::Str(s) => SupportJson::Str(s.clone()),
        CircJson::Arr(items) => SupportJson::Arr(items.iter().map(support_from_circ).collect()),
        CircJson::Obj(pairs) => SupportJson::Obj(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), support_from_circ(v)))
                .collect(),
        ),
    }
}

// ---------------------------------------------------------------------------
// JST 日付・ISO 8601（Python 版 datetime.isoformat / fromisoformat 相当）
// ---------------------------------------------------------------------------

/// 日数（1970-01-01 起算）→ (年, 月, 日)。Howard Hinnant の civil 変換。
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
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

/// (年, 月, 日) → 日数（1970-01-01 起算）。civil_from_days の逆。
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = y_adj.div_euclid(400);
    let yoe = y_adj.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// JST での日番号（JST の暦日を 1970-01-01 起算の日数で表したもの）。
pub fn jst_day_number(epoch_secs: f64) -> i64 {
    (epoch_secs as i64 + 9 * 3600).div_euclid(86_400)
}

/// JST の今日を "YYYY-MM-DD" で返す。
pub fn jst_date_string(epoch_secs: f64) -> String {
    let (y, m, d) = civil_from_days(jst_day_number(epoch_secs));
    format!("{y:04}-{m:02}-{d:02}")
}

/// 日番号 → "YYYY-MM-DD"。
pub fn date_string_from_day(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// "YYYY-MM-DD" → 日番号。不正な形式は None。
pub fn day_from_date_string(text: &str) -> Option<i64> {
    let (y, rest) = text.split_once('-')?;
    let (m, d) = rest.split_once('-')?;
    let y: i64 = y.parse().ok()?;
    let m: u32 = m.parse().ok()?;
    let d: u32 = d.parse().ok()?;
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    Some(days_from_civil(y, m, d))
}

/// Unix 秒 → JST の ISO 8601 文字列（Python 版 datetime.isoformat 相当、
/// マイクロ秒は切り捨て。Python 版はマイクロ秒が 0 でない場合だけ付く）。
pub fn iso_from_epoch(epoch_secs: f64) -> String {
    let jst = epoch_secs as i64 + 9 * 3600;
    let days = jst.div_euclid(86_400);
    let secs = jst.rem_euclid(86_400);
    let (y, m, d) = civil_from_days(days);
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}+09:00",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// ISO 8601 文字列 → Unix 秒（circulation 側のパーサを流用）。
pub fn epoch_from_iso(text: &str) -> Option<f64> {
    crate::logic::general::circulation::parse_iso_datetime_epoch(text)
}

// ---------------------------------------------------------------------------
// パネル共通
// ---------------------------------------------------------------------------

/// パネルのボタン/セレクトを1件待つ。本人以外の操作には ephemeral で
/// 案内して待ち続ける（Python 版 interaction_check の代替）。
/// タイムアウトで None。
pub async fn wait_owner_action(
    http: &serenity::Context,
    shard: &serenity::ShardMessenger,
    message: &Message,
    owner_id: u64,
    timeout: Duration,
) -> Option<ComponentInteraction> {
    let mut stream = message
        .await_component_interactions(shard)
        .timeout(timeout)
        .stream();
    while let Some(interaction) = stream.next().await {
        if interaction.user.id.get() != owner_id {
            let _ = crate::features::game::lobby::respond_ephemeral(
                http,
                &interaction,
                "これは他の人のパネルです。",
            )
            .await;
            continue;
        }
        return Some(interaction);
    }
    None
}

/// Components V2 パネルのタイムアウト時にボタンを無効化する
/// （Python 版 LayoutView の timeout 時無効化に相当）。CV2 メッセージは
/// V1 編集で剥がせないため、同じ体裁のまま無効化して送り直す。
pub async fn disable_panel_v2(
    http: &serenity::Context,
    message: &Message,
    embed: &serenity::CreateEmbed,
    components: &[serenity::CreateActionRow],
) {
    let _ = crate::shared::cv2::edit_message(
        &http.http,
        message.channel_id,
        message.id,
        &crate::shared::cv2::panel_edit_data_disabled_buttons(embed, components),
    )
    .await;
}

/// パネルのタイムアウト時にコンポーネントを外す（Python 版 View の
/// timeout 時の無効化に相当）。失敗しても無視する。
/// Message::edit は &mut を要求するため、チャンネル経由の編集で代用する。
pub async fn disable_components(http: &serenity::Context, message: &Message) {
    let _ = message
        .channel_id
        .edit_message(
            http,
            message.id,
            serenity::EditMessage::new().components(Vec::new()),
        )
        .await;
}

/// 結果文を followup で送る（パネルの直接実行ボタンの結果表示用）。
pub async fn followup_text(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_followup(
            http,
            serenity::CreateInteractionResponseFollowup::new().content(content),
        )
        .await?;
    Ok(())
}

/// 結果文を followup で送る（ephemeral 版。逮捕・脱獄など本人だけに返す結果用）。
pub async fn followup_text_ephemeral(
    http: &serenity::Context,
    interaction: &ComponentInteraction,
    content: &str,
) -> Result<(), Error> {
    interaction
        .create_followup(
            http,
            serenity::CreateInteractionResponseFollowup::new()
                .content(content)
                .ephemeral(true),
        )
        .await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jst_date_and_iso_round_trip() {
        // 2026-12-04T03:00:00Z = JST 2026-12-04 12:00
        let epoch = days_from_civil(2026, 12, 4) as f64 * 86_400.0 + 3.0 * 3600.0;
        assert_eq!(jst_date_string(epoch), "2026-12-04");
        assert_eq!(iso_from_epoch(epoch), "2026-12-04T12:00:00+09:00");
        assert_eq!(epoch_from_iso("2026-12-04T12:00:00+09:00"), Some(epoch));
        // JST 日付境界: UTC 15:00 が JST の翌日 00:00。
        let boundary = days_from_civil(2026, 12, 4) as f64 * 86_400.0 + 15.0 * 3600.0;
        assert_eq!(jst_date_string(boundary), "2026-12-05");
        assert_eq!(jst_day_number(boundary), days_from_civil(2026, 12, 5));
    }

    #[test]
    fn day_string_round_trip() {
        for day in [0, 19_000, 20_797] {
            let text = date_string_from_day(day);
            assert_eq!(day_from_date_string(&text), Some(day), "{text}");
        }
        assert_eq!(day_from_date_string("2026-13-01"), None);
        assert_eq!(day_from_date_string("not-a-date"), None);
    }

    #[test]
    fn json_conversion_round_trip() {
        let value = SupportJson::Obj(vec![
            ("a".into(), SupportJson::Int(3)),
            (
                "b".into(),
                SupportJson::Arr(vec![SupportJson::Str("x".into()), SupportJson::Null]),
            ),
        ]);
        let circ = circ_from_support(&value);
        assert_eq!(support_from_circ(&circ), value);
    }
}
