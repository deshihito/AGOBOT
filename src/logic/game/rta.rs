//! RTA（Disboard bump / 各種 up リマインダー＋RTAランキング）の計算部。
//! 元: core/game/rta/common.py, core/game/rta/clock.py,
//!     core/game/rta/detect.py, core/game/rta/helpers.py, core/game/rta/types.py
//!
//! Discord 配線・スケジューラ（worker）・DB 保存は対象外。ここでは定数、
//! Snowflake 復号、Discord 時計の推定、NTP 変換、メッセージからの成功
//! イベント検知といった純粋計算だけを移植する。
//!
//! 時刻型は独自の [`DateTime`]（UTC エポック秒＋ナノ秒）。Python 版は
//! tz-aware datetime を使うが、比較・加減は絶対時刻で行われるため等価。
//! `DiscordClock` は Python 版が mono/wall の呼び出し可能オブジェクトを
//! 注入していたのに対し、Rust 版は時刻の値を引数で受け取る。

use std::collections::VecDeque;

// ---------------------------------------------------------------------------
// common.py: 定数
// ---------------------------------------------------------------------------

pub const DISBOARD_BOT_ID: u64 = 302050872383242240;
pub const DISOKU_BOT_ID: u64 = 761562078095867916;
/// 鯖ちゃんねる (discord.sabach.jp)
pub const SABACHA_BOT_ID: u64 = 1233072112139501608;
pub const TAKASUMI_BOT_ID: u64 = 981314695543783484;
pub const DICOALL_BOT_ID: u64 = 903541413298450462;
/// Discord Cafe (DCafe)
pub const DCAFE_BOT_ID: u64 = 850493201064132659;
pub const SHARKBOT_BOT_ID: u64 = 1322100616369147924;
/// DiscordServers.io (旧 Disforge)
pub const DSIO_BOT_ID: u64 = 341738423134060544;
/// DISCOM
pub const DISCOM_BOT_ID: u64 = 1454830591504814100;

/// サービスの成功メッセージから、次にコマンドが使えるようになるまでの時間（秒）。
pub fn cooldown_seconds(kind: &str) -> Option<i64> {
    Some(match kind {
        "bump" => 2 * 3600,
        "up" => 2 * 3600,
        "vote" => 2 * 3600,
        "takasumi" => 3600,
        "dicoall" => 3600,
        "dcafe" => 2 * 3600,
        "sharkbot" => 2 * 3600,
        "dsio" => 2 * 3600,
        "discom" => 45 * 60,
        _ => return None,
    })
}

/// クールダウンを数え始める時刻の種類（common.py の REMINDER_ANCHOR）。
pub const REMINDER_ANCHOR: &str = "latest";
/// 送信の何秒前にチャンネル/embed を解決しておくか。
pub const PREP_LEAD: f64 = 15.0;
/// 期限の何秒「後」に作られることを狙うか。
pub const SEND_MARGIN: f64 = 0.03;
/// 要求→作成レイテンシ推定の初期値（秒）。
pub const DEFAULT_SEND_LEAD: f64 = 0.15;
/// これより長く期限を過ぎたリマインダーは破棄する（秒）。
pub const STALE_SECONDS: i64 = 6 * 3600;
pub const MAX_SEND_ATTEMPTS: u32 = 3;
/// 恒久的失敗として扱う HTTP ステータス。
pub const PERMANENT_HTTP_STATUS: [u16; 4] = [400, 401, 403, 404];
pub const RECONCILE_SECONDS: u64 = 30;
pub const CLOCK_WINDOW: f64 = 600.0;
pub const CLOCK_MIN_SAMPLES: usize = 5;
pub const CLOCK_STALE_AFTER: f64 = 1800.0;
pub const NTP_REFRESH_SECONDS: f64 = 300.0;
pub const NTP_FRESH_SECONDS: f64 = 900.0;
pub const DISCORD_EPOCH_MS: i64 = 1420070400000;
pub const RTA_BOARD_FILENAME: &str = "rta_leaderboard.png";

/// 統合 RTA ボードのサービス表示名。
pub fn service_label(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "bump" => "bump",
        "up" => "up",
        "vote" => "鯖ちゃんねる",
        "takasumi" => "TakasumiBOT",
        "dicoall" => "Dicoall",
        "dcafe" => "Discord Cafe",
        "sharkbot" => "SharkBot",
        "dsio" => "DiscordServers.io",
        "discom" => "DISCOM",
        _ => return None,
    })
}

/// SERVICE_LABELS のキー順（RTA_SERVICE_TYPES）。
pub const RTA_SERVICE_TYPES: [&str; 9] = [
    "bump", "up", "vote", "takasumi", "dicoall", "dcafe", "sharkbot", "dsio", "discom",
];

/// 検知対象のチャンネル種別（discord.py の ChannelType 値）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChannelType {
    Text,
    News,
    PublicThread,
    PrivateThread,
    NewsThread,
    Other(i64),
}

impl ChannelType {
    /// ALLOWED_CHANNEL_TYPES に含まれるか。
    pub fn is_allowed(self) -> bool {
        matches!(
            self,
            ChannelType::Text
                | ChannelType::News
                | ChannelType::PublicThread
                | ChannelType::PrivateThread
                | ChannelType::NewsThread
        )
    }
}

// ---------------------------------------------------------------------------
// 時刻型と暦変換
// ---------------------------------------------------------------------------

/// UTC の絶対時刻（エポック秒＋ナノ秒）。Python の tz-aware datetime 相当。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct DateTime {
    pub epoch_seconds: i64,
    pub nanos: u32,
}

const NANOS_PER_SEC: i64 = 1_000_000_000;

/// (年, 月, 日) → 1970-01-01 からの日数（Howard Hinnant のアルゴリズム）。
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = y_adj.div_euclid(400);
    let yoe = y_adj.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// 1970-01-01 からの日数 → (年, 月, 日)。
pub fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719468;
    let era = z.div_euclid(146097);
    let doe = z.rem_euclid(146097);
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn is_leap_year(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap_year(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

impl DateTime {
    pub fn from_epoch_f64(ts: f64) -> DateTime {
        let secs = ts.floor() as i64;
        let nanos = ((ts - secs as f64) * NANOS_PER_SEC as f64).round() as i64;
        let (secs, nanos) = if nanos >= NANOS_PER_SEC {
            (secs + 1, nanos - NANOS_PER_SEC)
        } else {
            (secs, nanos)
        };
        DateTime {
            epoch_seconds: secs,
            nanos: nanos as u32,
        }
    }

    pub fn to_epoch_f64(self) -> f64 {
        self.epoch_seconds as f64 + self.nanos as f64 / NANOS_PER_SEC as f64
    }

    /// 暦フィールド（UTC）から作る。offset_seconds はその地域時刻の UTC オフセット。
    #[allow(clippy::too_many_arguments)]
    pub fn from_civil(
        y: i64,
        mo: u32,
        d: u32,
        h: u32,
        mi: u32,
        s: u32,
        nanos: u32,
        offset_seconds: i64,
    ) -> Option<DateTime> {
        if !(1..=12).contains(&mo) || d < 1 || d > days_in_month(y, mo) {
            return None;
        }
        if h > 23 || mi > 59 || s > 59 {
            return None;
        }
        let days = days_from_civil(y, mo, d);
        let secs = days * 86400 + h as i64 * 3600 + mi as i64 * 60 + s as i64 - offset_seconds;
        Some(DateTime {
            epoch_seconds: secs,
            nanos,
        })
    }

    /// UTC での (年, 月, 日, 時, 分, 秒)。
    pub fn to_civil_utc(self) -> (i64, u32, u32, u32, u32, u32) {
        let days = self.epoch_seconds.div_euclid(86400);
        let secs = self.epoch_seconds.rem_euclid(86400);
        let (y, mo, d) = civil_from_days(days);
        (
            y,
            mo,
            d,
            (secs / 3600) as u32,
            ((secs % 3600) / 60) as u32,
            (secs % 60) as u32,
        )
    }

    pub fn add_seconds(self, secs: i64) -> DateTime {
        DateTime {
            epoch_seconds: self.epoch_seconds + secs,
            nanos: self.nanos,
        }
    }

    /// Python の isoformat(timespec='milliseconds') 相当（UTC, "+00:00" 表記）。
    pub fn iso_millis(self) -> String {
        let (y, mo, d, h, mi, s) = self.to_civil_utc();
        format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:03}+00:00",
            y,
            mo,
            d,
            h,
            mi,
            s,
            self.nanos / 1_000_000
        )
    }
}

// ---------------------------------------------------------------------------
// helpers.py
// ---------------------------------------------------------------------------

/// Discord Snowflake ID を UTC エポック秒（ミリ秒精度）に復号する。
pub fn snowflake_ts(snowflake_id: u64) -> f64 {
    (((snowflake_id >> 22) as i64 + DISCORD_EPOCH_MS) as f64) / 1000.0
}

/// Discord Snowflake ID をその作成時刻にする。
pub fn snowflake_datetime(snowflake_id: u64) -> DateTime {
    // 整数ミリ秒で復号する（Python の datetime はマイクロ秒精度に丸められるため
    // float 経由だと誤差が出る）。
    let ms = (snowflake_id >> 22) as i64 + DISCORD_EPOCH_MS;
    DateTime {
        epoch_seconds: ms.div_euclid(1000),
        nanos: (ms.rem_euclid(1000) * 1_000_000) as u32,
    }
}

/// DB から読んだ ISO タイムスタンプを解釈する（helpers.py の _parse_dt）。
///
/// Postgres が返す 1〜5 桁の小数部や "+00" オフセットも受け付ける。
/// 解釈できなければ None。オフセットが無ければ UTC とみなす。
pub fn parse_dt(value: &str) -> Option<DateTime> {
    let raw = value.trim();
    if raw.is_empty() {
        return None;
    }
    let mut text = raw.replace('Z', "+00:00");
    // 小数部を6桁へ揃える（Python 版は正規表現で最初の ".数字" を対象にする）
    if let Some(dot) = text.find('.') {
        let rest = &text[dot + 1..];
        let digits: usize = rest.chars().take_while(|c| c.is_ascii_digit()).count();
        if digits > 0 {
            let frac = &rest[..digits];
            let mut padded = frac.to_string();
            while padded.len() < 6 {
                padded.push('0');
            }
            padded.truncate(6);
            text = format!("{}.{}{}", &text[..dot], padded, &rest[digits..]);
        }
    }
    // 末尾が ±HH（2桁）なら ":00" を補う
    let bytes = text.as_bytes();
    if bytes.len() >= 3 {
        let tail = &bytes[bytes.len() - 3..];
        if (tail[0] == b'+' || tail[0] == b'-')
            && tail[1].is_ascii_digit()
            && tail[2].is_ascii_digit()
        {
            text.push_str(":00");
        }
    }
    parse_iso8601(&text)
}

/// ISO8601 の基本形式（YYYY-MM-DD[ T]HH:MM[:SS[.ffffff]][±HH:MM[:SS]]、日付のみも可）
/// を解釈する。Python の datetime.fromisoformat に近い受け付け範囲。
fn parse_iso8601(text: &str) -> Option<DateTime> {
    let b = text.as_bytes();
    let mut i = 0usize;
    let take_digits = |b: &[u8], i: &mut usize, n: usize| -> Option<u32> {
        if *i + n > b.len() || !b[*i..*i + n].iter().all(|c| c.is_ascii_digit()) {
            return None;
        }
        let mut v: u32 = 0;
        for k in 0..n {
            v = v * 10 + (b[*i + k] - b'0') as u32;
        }
        *i += n;
        Some(v)
    };
    let year = take_digits(b, &mut i, 4)? as i64;
    if b.get(i) != Some(&b'-') {
        return None;
    }
    i += 1;
    let month = take_digits(b, &mut i, 2)?;
    if b.get(i) != Some(&b'-') {
        return None;
    }
    i += 1;
    let day = take_digits(b, &mut i, 2)?;
    if i >= b.len() {
        return DateTime::from_civil(year, month, day, 0, 0, 0, 0, 0);
    }
    if b[i] != b'T' && b[i] != b' ' {
        return None;
    }
    i += 1;
    let hour = take_digits(b, &mut i, 2)?;
    if b.get(i) != Some(&b':') {
        return None;
    }
    i += 1;
    let minute = take_digits(b, &mut i, 2)?;
    let mut second = 0u32;
    let mut nanos = 0u32;
    if b.get(i) == Some(&b':') {
        i += 1;
        second = take_digits(b, &mut i, 2)?;
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        let start = i;
        while i < b.len() && b[i].is_ascii_digit() {
            i += 1;
        }
        let frac = &text[start..i];
        if frac.is_empty() || frac.len() > 6 {
            return None;
        }
        let mut scale = 1u32;
        for _ in frac.len()..9 {
            scale *= 10;
        }
        nanos = frac.parse::<u32>().ok()? * scale;
    }
    let mut offset: i64 = 0;
    if i < b.len() {
        let sign = match b[i] {
            b'+' => 1i64,
            b'-' => -1i64,
            _ => return None,
        };
        i += 1;
        let oh = take_digits(b, &mut i, 2)? as i64;
        if b.get(i) != Some(&b':') {
            return None;
        }
        i += 1;
        let om = take_digits(b, &mut i, 2)? as i64;
        let mut os = 0i64;
        if b.get(i) == Some(&b':') {
            i += 1;
            os = take_digits(b, &mut i, 2)? as i64;
        }
        if oh > 23 || om > 59 || os > 59 {
            return None;
        }
        offset = sign * (oh * 3600 + om * 60 + os);
    }
    if i != b.len() {
        return None;
    }
    DateTime::from_civil(year, month, day, hour, minute, second, nanos, offset)
}

/// 順位の表示行（例: 「最速: サーバー内 3位 / 全サーバー 15位」）。
/// どちらか一方でも欠けたら行自体を出さない（空文字）。
pub fn rank_line(label: &str, local_rank: Option<i64>, global_rank: Option<i64>) -> String {
    match (local_rank, global_rank) {
        (Some(local), Some(global)) => {
            format!("{label}: サーバー内 **{local}位** / 全サーバー **{global}位**")
        }
        _ => String::new(),
    }
}

// ---------------------------------------------------------------------------
// helpers.py: メッセージテキスト収集とイベント時刻
// ---------------------------------------------------------------------------

/// Embed の author/footer/provider/image/thumbnail/video セクション。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmbedSection {
    pub name: Option<String>,
    pub text: Option<String>,
    pub url: Option<String>,
    pub proxy_url: Option<String>,
}

/// Embed フィールド。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct EmbedField {
    pub name: String,
    pub value: String,
}

/// 検知に必要な範囲の Embed 像。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RtaEmbed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub embed_type: Option<String>,
    pub author: Option<EmbedSection>,
    pub footer: Option<EmbedSection>,
    pub provider: Option<EmbedSection>,
    pub image: Option<EmbedSection>,
    pub thumbnail: Option<EmbedSection>,
    pub video: Option<EmbedSection>,
    pub fields: Vec<EmbedField>,
}

/// Components V2 のノード（TextDisplay の content を再帰的に辿る）。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct ComponentNode {
    pub content: Option<String>,
    pub children: Vec<ComponentNode>,
    pub components: Vec<ComponentNode>,
    pub accessory: Option<Box<ComponentNode>>,
}

/// interaction_metadata の像。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct InteractionMeta {
    /// discord.py の InteractionType 値（application_command = 2）。
    pub interaction_type: Option<i64>,
    pub user_id: Option<u64>,
    pub id: Option<u64>,
}

/// 検知に必要な範囲のメッセージ像。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RtaMessage {
    pub id: Option<u64>,
    pub in_guild: bool,
    pub channel_type: Option<ChannelType>,
    pub author_id: Option<u64>,
    pub application_id: Option<u64>,
    pub webhook_id: Option<u64>,
    pub content: String,
    pub embeds: Vec<RtaEmbed>,
    pub components: Vec<ComponentNode>,
    pub interaction_metadata: Option<InteractionMeta>,
    /// 旧 interaction.user.id（metadata が無い場合のフォールバック）。
    pub legacy_interaction_user_id: Option<u64>,
    /// 旧 interaction.id。
    pub legacy_interaction_id: Option<u64>,
    pub edited_at: Option<DateTime>,
}

/// メッセージ本文と Embed の各部からテキストを集める（_collect_embed_text）。
pub fn collect_embed_text(message: &RtaMessage) -> String {
    let mut parts: Vec<&str> = vec![&message.content];
    for embed in &message.embeds {
        for v in [
            &embed.title,
            &embed.description,
            &embed.url,
            &embed.embed_type,
        ]
        .into_iter()
        .flatten()
        {
            if !v.is_empty() {
                parts.push(v);
            }
        }
        for section in [
            &embed.author,
            &embed.footer,
            &embed.provider,
            &embed.image,
            &embed.thumbnail,
            &embed.video,
        ]
        .into_iter()
        .flatten()
        {
            for v in [
                &section.name,
                &section.text,
                &section.url,
                &section.proxy_url,
            ]
            .into_iter()
            .flatten()
            {
                if !v.is_empty() {
                    parts.push(v);
                }
            }
        }
        for field in &embed.fields {
            if !field.name.is_empty() {
                parts.push(&field.name);
            }
            if !field.value.is_empty() {
                parts.push(&field.value);
            }
        }
    }
    parts
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn walk_component(component: &ComponentNode, depth: usize, parts: &mut Vec<String>) {
    if depth > 6 {
        return;
    }
    if let Some(content) = &component.content {
        if !content.is_empty() {
            parts.push(content.clone());
        }
    }
    for child in component.children.iter().chain(component.components.iter()) {
        walk_component(child, depth + 1, parts);
    }
    if let Some(accessory) = &component.accessory {
        walk_component(accessory, depth + 1, parts);
    }
}

/// Components V2 の TextDisplay content を再帰的に集める（_collect_component_text）。
pub fn collect_component_text(message: &RtaMessage) -> String {
    let mut parts = Vec::new();
    for top in &message.components {
        walk_component(top, 0, &mut parts);
    }
    parts.join(" ")
}

/// Embed と Components V2 の両方から集めた全文（_collect_message_text）。
pub fn collect_message_text(message: &RtaMessage) -> String {
    let embed_text = collect_embed_text(message);
    let component_text = collect_component_text(message);
    [embed_text, component_text]
        .into_iter()
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Embed かコンポーネントを持つか（_has_rich_content）。
pub fn has_rich_content(message: &RtaMessage) -> bool {
    !message.embeds.is_empty() || !message.components.is_empty()
}

/// interaction の Snowflake ID（metadata 優先、旧 interaction へフォールバック）。
pub fn interaction_id(message: &RtaMessage) -> Option<u64> {
    message
        .interaction_metadata
        .and_then(|m| m.id)
        .or(message.legacy_interaction_id)
}

/// クールダウンを数え始める時刻（_event_time）。Snowflake を復号できなければ None。
pub fn event_time(message: &RtaMessage) -> Option<DateTime> {
    let created = snowflake_datetime(message.id?);
    if REMINDER_ANCHOR == "interaction" {
        if let Some(iid) = interaction_id(message) {
            return Some(snowflake_datetime(iid));
        }
        return Some(created);
    }
    if REMINDER_ANCHOR == "latest" {
        if let Some(edited) = message.edited_at {
            return Some(created.max(edited));
        }
    }
    Some(created)
}

/// ログ用のタイミング要約（_timing_summary）。例外時は "timing=unavailable"。
pub fn timing_summary(message: &RtaMessage) -> String {
    let Some(id) = message.id else {
        return "timing=unavailable".to_string();
    };
    let created = snowflake_datetime(id);
    let mut parts = vec![format!("created={}", created.iso_millis())];
    if let Some(edited) = message.edited_at {
        let diff = edited.to_epoch_f64() - created.to_epoch_f64();
        parts.push(format!("edit_after={diff:+.3}s"));
    }
    if let Some(iid) = interaction_id(message) {
        let diff = created.to_epoch_f64() - snowflake_datetime(iid).to_epoch_f64();
        parts.push(format!("response_delay={diff:+.3}s"));
    }
    parts.join(" ")
}

// ---------------------------------------------------------------------------
// detect.py: 次回可能時刻の読み取りと成功イベント検知
// ---------------------------------------------------------------------------

const JST_OFFSET_SECONDS: i64 = 9 * 3600;

/// テキストから次回可能時刻を読む。読めなければ None（_next_time_from_text）。
///
/// 対応形式: Discordタイムスタンプ <t:...> / ISO8601 / YYYY/MM/DD HH:MM
/// （JSTとして解釈）。イベント時刻より後・24時間以内だけを採用する。
pub fn next_time_from_text(text: &str, event_at: DateTime) -> Option<DateTime> {
    let candidate = discord_timestamp_candidate(text).or_else(|| date_match_candidate(text));
    match candidate {
        Some(candidate) if event_at < candidate && candidate <= event_at.add_seconds(24 * 3600) => {
            Some(candidate)
        }
        _ => None,
    }
}

/// `<t:(\d+)` の最初の一致を UTC 時刻にする。
fn discord_timestamp_candidate(text: &str) -> Option<DateTime> {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    while i + 3 <= bytes.len() {
        if &bytes[i..i + 3] == b"<t:" {
            let start = i + 3;
            let mut end = start;
            while end < bytes.len() && bytes[end].is_ascii_digit() {
                end += 1;
            }
            if end > start {
                if let Ok(ts) = text[start..end].parse::<i64>() {
                    // Python の datetime.fromtimestamp が扱える範囲に限る
                    if (0..=253_402_300_799).contains(&ts) {
                        return Some(DateTime::from_epoch_f64(ts as f64));
                    }
                    return None;
                }
            }
        }
        i += 1;
    }
    None
}

/// `\d{4}[-/]\d{1,2}[-/]\d{1,2}[ T]\d{1,2}:\d{2}(:\d{2})?` の最初の一致を解釈する。
fn date_match_candidate(text: &str) -> Option<DateTime> {
    let bytes = text.as_bytes();
    for start in 0..bytes.len() {
        if let Some((raw, _)) = match_date_at(bytes, start) {
            // Python 版はまず _parse_dt を試し、ダメなら strptime（JST）で読む
            if let Some(dt) = parse_dt(&raw) {
                return Some(dt);
            }
            return strptime_jst(&raw);
        }
    }
    None
}

/// start 位置で日付パターンに一致すれば (一致文字列, 終端位置) を返す。
fn match_date_at(b: &[u8], start: usize) -> Option<(String, usize)> {
    let mut i = start;
    let digits = |b: &[u8], i: &mut usize, min: usize, max: usize| -> Option<u32> {
        let mut v: u32 = 0;
        let mut n = 0;
        while *i < b.len() && b[*i].is_ascii_digit() && n < max {
            v = v * 10 + (b[*i] - b'0') as u32;
            *i += 1;
            n += 1;
        }
        if n < min {
            return None;
        }
        Some(v)
    };
    digits(b, &mut i, 4, 4)?;
    if i >= b.len() || (b[i] != b'-' && b[i] != b'/') {
        return None;
    }
    i += 1;
    // \d{1,2} は貪欲だが、後続が合わなければ1桁へ後退する（正規表現の後退を再現）
    for take2 in [true, false] {
        let save = i;
        let mut j = i;
        let month = if take2 {
            digits(b, &mut j, 2, 2)
        } else {
            digits(b, &mut j, 1, 1)
        };
        if month.is_none() {
            i = save;
            continue;
        }
        if j < b.len() && (b[j] == b'-' || b[j] == b'/') {
            let mut k = j + 1;
            if let Some((_, end)) = match_day_and_time(b, start, &mut k) {
                return Some((String::from_utf8_lossy(&b[start..end]).into_owned(), end));
            }
        }
        i = save;
    }
    None
}

fn match_day_and_time(b: &[u8], _start: usize, i: &mut usize) -> Option<((), usize)> {
    let digits = |b: &[u8], i: &mut usize, min: usize, max: usize| -> Option<u32> {
        let mut v: u32 = 0;
        let mut n = 0;
        while *i < b.len() && b[*i].is_ascii_digit() && n < max {
            v = v * 10 + (b[*i] - b'0') as u32;
            *i += 1;
            n += 1;
        }
        if n < min {
            None
        } else {
            Some(v)
        }
    };
    for take2 in [true, false] {
        let save = *i;
        let day = if take2 {
            digits(b, i, 2, 2)
        } else {
            digits(b, i, 1, 1)
        };
        if day.is_none() {
            *i = save;
            continue;
        }
        if *i < b.len() && (b[*i] == b' ' || b[*i] == b'T') {
            let mut j = *i + 1;
            if match_time(b, &mut j).is_some() {
                return Some(((), j));
            }
        }
        *i = save;
    }
    None
}

fn match_time(b: &[u8], i: &mut usize) -> Option<()> {
    let digits = |b: &[u8], i: &mut usize, min: usize, max: usize| -> Option<u32> {
        let mut v: u32 = 0;
        let mut n = 0;
        while *i < b.len() && b[*i].is_ascii_digit() && n < max {
            v = v * 10 + (b[*i] - b'0') as u32;
            *i += 1;
            n += 1;
        }
        if n < min {
            None
        } else {
            Some(v)
        }
    };
    for take2 in [true, false] {
        let save = *i;
        let hour = if take2 {
            digits(b, i, 2, 2)
        } else {
            digits(b, i, 1, 1)
        };
        if hour.is_none() {
            *i = save;
            continue;
        }
        if *i < b.len() && b[*i] == b':' {
            let mut j = *i + 1;
            if digits(b, &mut j, 2, 2).is_some() {
                // (?::\d{2})? — 秒があれば取り込む
                if j < b.len() && b[j] == b':' {
                    let mut k = j + 1;
                    if digits(b, &mut k, 2, 2).is_some() {
                        *i = k;
                        return Some(());
                    }
                }
                *i = j;
                return Some(());
            }
        }
        *i = save;
    }
    None
}

/// strptime("%Y-%m-%d %H:%M[:%S]") 相当を JST として解釈する。
fn strptime_jst(raw: &str) -> Option<DateTime> {
    let normalized = raw.replace('/', "-").replace('T', " ");
    let (date_part, time_part) = normalized.split_once(' ')?;
    let d: Vec<&str> = date_part.split('-').collect();
    let t: Vec<&str> = time_part.split(':').collect();
    if d.len() != 3 || (t.len() != 2 && t.len() != 3) {
        return None;
    }
    let year: i64 = d[0].parse().ok()?;
    let month: u32 = d[1].parse().ok()?;
    let day: u32 = d[2].parse().ok()?;
    let hour: u32 = t[0].parse().ok()?;
    let minute: u32 = t[1].parse().ok()?;
    let second: u32 = if t.len() == 3 { t[2].parse().ok()? } else { 0 };
    DateTime::from_civil(
        year,
        month,
        day,
        hour,
        minute,
        second,
        0,
        JST_OFFSET_SECONDS,
    )
}

/// 鯖ちゃんねるの成功Embedの第1フィールドから次回可能時刻を読む（_sabacha_next_time）。
pub fn sabacha_next_time(embeds: &[RtaEmbed], event_at: DateTime) -> Option<DateTime> {
    for embed in embeds {
        if embed.fields.is_empty() {
            continue;
        }
        let field = &embed.fields[0];
        let text = format!("{} {}", field.name, field.value);
        return next_time_from_text(&text, event_at);
    }
    None
}

/// 名前が name_part を含むフィールドから次回可能時刻を読む（_named_field_next_time）。
pub fn named_field_next_time(
    embeds: &[RtaEmbed],
    event_at: DateTime,
    name_part: &str,
) -> Option<DateTime> {
    for embed in embeds {
        for field in &embed.fields {
            if !field.name.contains(name_part) {
                continue;
            }
            let text = format!("{} {}", field.name, field.value);
            return next_time_from_text(&text, event_at);
        }
    }
    None
}

/// 検知された成功イベント。
#[derive(Debug, Clone, PartialEq)]
pub struct DetectedEvent {
    pub kind: &'static str,
    pub user_id: Option<u64>,
    pub event_at: DateTime,
    /// サービス自身が次回可能時刻を示した場合のみ Some（それ以外は呼び出し側が
    /// COOLDOWN を足す）。
    pub due_at: Option<DateTime>,
}

/// 公式サービスの成功 Embed を検知する（detect_event）。
/// 該当しなければ None。Python 版のログ出力は副作用のため省略している。
pub fn detect_event(message: &RtaMessage) -> Option<DetectedEvent> {
    if !message.in_guild {
        return None;
    }
    match message.channel_type {
        Some(ct) if ct.is_allowed() => {}
        _ => return None,
    }
    let author_id = message.author_id;
    // Components V2 で応答するサービスは Embed を持たないため、一次ゲートは
    // Embed / コンポーネントのどちらかで判定する。
    if author_id != Some(DISBOARD_BOT_ID)
        && author_id != Some(DISOKU_BOT_ID)
        && !has_rich_content(message)
    {
        return None;
    }

    let text = collect_message_text(message);
    let folded = text.to_lowercase();
    let embeds = &message.embeds;
    let disoku_signature = embeds.iter().any(|embed| {
        embed.title.as_deref() == Some("ディス速 | Discordサーバー・友達募集・ボット掲示板")
            && embed.url.as_deref() == Some("https://dissoku.net/ja")
            && embed
                .fields
                .iter()
                .any(|field| field.name.contains("をアップしたよ"))
    });
    let mut app_id_set: Vec<u64> = Vec::new();
    for v in [author_id, message.application_id, message.webhook_id]
        .into_iter()
        .flatten()
    {
        if !app_id_set.contains(&v) {
            app_id_set.push(v);
        }
    }
    let has_app = |id: u64| app_id_set.contains(&id);
    let is_disoku = has_app(DISOKU_BOT_ID) && disoku_signature;
    let is_disboard = author_id == Some(DISBOARD_BOT_ID);
    let is_sabacha = has_app(SABACHA_BOT_ID)
        && (embeds.iter().any(|embed| {
            embed
                .footer
                .as_ref()
                .and_then(|f| f.text.as_deref())
                .unwrap_or("")
                .contains("voted")
        }) || folded.contains("voted"));
    let is_takasumi = has_app(TAKASUMI_BOT_ID)
        && text.contains("UPしました")
        && text.contains("表示順位が更新されました");
    let is_dicoall = has_app(DICOALL_BOT_ID)
        && text.contains("サーバーがリストの最上段に更新されました")
        && text.contains("サーバーリストのトップに正常に表示されています");
    let is_dcafe = has_app(DCAFE_BOT_ID)
        && text.contains("Discord Cafe")
        && text.contains("サーバーの表示順位を上げました");
    let is_sharkbot = has_app(SHARKBOT_BOT_ID)
        && text.contains("サーバーをUpしました")
        && text.contains("2時間後に再度Upできます");
    let is_dsio = has_app(DSIO_BOT_ID)
        && embeds
            .iter()
            .any(|embed| embed.title.as_deref() == Some("Server Bumped!"))
        && folded.contains("has been successfully bumped on");
    let is_discom = has_app(DISCOM_BOT_ID)
        && embeds
            .iter()
            .any(|embed| embed.title.as_deref() == Some("Discomサーバー掲示板"))
        && text.contains("UPが成功しました");
    if !(is_disboard
        || is_disoku
        || is_sabacha
        || is_takasumi
        || is_dicoall
        || is_dcafe
        || is_sharkbot
        || is_dsio
        || is_discom)
    {
        return None;
    }

    let kind: &'static str = if is_sabacha {
        "vote"
    } else if is_takasumi {
        "takasumi"
    } else if is_dicoall {
        "dicoall"
    } else if is_dcafe {
        "dcafe"
    } else if is_sharkbot {
        "sharkbot"
    } else if is_dsio {
        "dsio"
    } else if is_discom {
        "discom"
    } else if is_disboard {
        if !text.contains("表示順をアップしたよ") && !folded.contains("bump done") {
            return None;
        }
        "bump"
    } else {
        if ![
            "アップしたよ",
            "をアップ",
            "アップしました",
            "アップ完了",
            "up done",
            "bump done",
        ]
        .iter()
        .any(|phrase| folded.contains(phrase))
        {
            return None;
        }
        "up"
    };

    if let Some(meta) = &message.interaction_metadata {
        if let Some(t) = meta.interaction_type {
            if t != 2 {
                // application_command 以外は対象外
                return None;
            }
        }
    }
    let user_id = message
        .interaction_metadata
        .and_then(|m| m.user_id)
        .or(message.legacy_interaction_user_id);
    let event_at = event_time(message)?;
    let due_at = if kind == "vote" {
        sabacha_next_time(embeds, event_at)
    } else if kind == "dicoall" {
        named_field_next_time(embeds, event_at, "次回の更新可能時間")
    } else {
        None
    };
    Some(DetectedEvent {
        kind,
        user_id,
        event_at,
        due_at,
    })
}

// ---------------------------------------------------------------------------
// clock.py: DiscordClock / _BoundedSet / NTP 変換
// ---------------------------------------------------------------------------

/// 挿入順つき集合。上限を超えたら古いものから忘れる（_BoundedSet）。
#[derive(Debug, Clone)]
pub struct BoundedSet<T: PartialEq> {
    limit: usize,
    items: VecDeque<T>,
}

impl<T: PartialEq> BoundedSet<T> {
    pub fn new(limit: usize) -> Self {
        BoundedSet {
            limit,
            items: VecDeque::new(),
        }
    }

    pub fn add(&mut self, item: T) {
        if let Some(pos) = self.items.iter().position(|x| *x == item) {
            self.items.remove(pos);
        }
        self.items.push_back(item);
        while self.items.len() > self.limit {
            self.items.pop_front();
        }
    }

    pub fn contains(&self, item: &T) -> bool {
        self.items.iter().any(|x| x == item)
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
}

/// DiscordClock の推定ソース。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClockSource {
    Gateway,
    Ntp,
    GatewayWeak,
    System,
}

impl ClockSource {
    pub fn as_str(self) -> &'static str {
        match self {
            ClockSource::Gateway => "gateway",
            ClockSource::Ntp => "ntp",
            ClockSource::GatewayWeak => "gateway-weak",
            ClockSource::System => "system",
        }
    }
}

/// DiscordClock の snapshot() の結果。
#[derive(Debug, Clone, PartialEq)]
pub struct ClockSnapshot {
    pub source: ClockSource,
    pub local_minus_discord: Option<f64>,
    pub ntp_local_minus_true: Option<f64>,
    pub samples: usize,
}

/// Discord の時計（Snowflake に刻まれる時計）の推定（DiscordClock）。
///
/// ライブなゲートウェイメッセージは `key = monotonic - snowflake_time` を
/// 与える。key は真のオフセットにそのメッセージの配送遅延を加えたもの
/// なので、スライディングウィンドウの最小値が最小遅延のオフセットになる。
/// フォールバックは NTP → 弱いゲートウェイ推定 → システム時計の順。
///
/// Python 版は mono/wall の呼び出し可能オブジェクトを注入していたが、
/// Rust 版は各メソッドに単調時計 mono と壁時計 wall の値を渡す。
#[derive(Debug, Clone)]
pub struct DiscordClock {
    window: f64,
    min_samples: usize,
    stale_after: f64,
    ntp_fresh: f64,
    min_deque: VecDeque<(f64, f64)>,
    recent: VecDeque<f64>,
    ntp_true: Option<f64>,
    ntp_mono: f64,
}

impl Default for DiscordClock {
    fn default() -> Self {
        Self::new()
    }
}

impl DiscordClock {
    pub fn new() -> Self {
        Self::with_params(
            CLOCK_WINDOW,
            CLOCK_MIN_SAMPLES,
            CLOCK_STALE_AFTER,
            NTP_FRESH_SECONDS,
        )
    }

    pub fn with_params(window: f64, min_samples: usize, stale_after: f64, ntp_fresh: f64) -> Self {
        DiscordClock {
            window,
            min_samples,
            stale_after,
            ntp_fresh,
            min_deque: VecDeque::new(),
            recent: VecDeque::new(),
            ntp_true: None,
            ntp_mono: 0.0,
        }
    }

    /// ライブなゲートウェイメッセージを記録する（on_message からのみ呼ぶ）。
    pub fn observe(&mut self, snowflake_ts: f64, mono_now: f64) {
        let key = mono_now - snowflake_ts;
        while let Some(&(_, last_key)) = self.min_deque.back() {
            if last_key >= key {
                self.min_deque.pop_back();
            } else {
                break;
            }
        }
        self.min_deque.push_back((mono_now, key));
        while let Some(&(front_m, _)) = self.min_deque.front() {
            if mono_now - front_m > self.window {
                self.min_deque.pop_front();
            } else {
                break;
            }
        }
        self.recent.push_back(mono_now);
        while self.recent.len() > self.min_samples {
            self.recent.pop_front();
        }
    }

    /// offset_seconds は真の UTC からローカル壁時計を引いたもの。
    pub fn set_ntp(&mut self, offset_seconds: f64, wall_now: f64, mono_now: f64) {
        self.ntp_true = Some(wall_now + offset_seconds);
        self.ntp_mono = mono_now;
    }

    fn source_at(&self, m: f64) -> ClockSource {
        if !self.min_deque.is_empty() {
            let fresh =
                m - self.recent.back().copied().unwrap_or(f64::NEG_INFINITY) <= self.stale_after;
            if fresh
                && self.recent.len() >= self.min_samples
                && m - self.recent.front().copied().unwrap_or(f64::INFINITY) <= self.window
            {
                return ClockSource::Gateway;
            }
        }
        if let Some(_ntp_true) = self.ntp_true {
            if m - self.ntp_mono <= self.ntp_fresh {
                return ClockSource::Ntp;
            }
        }
        if !self.min_deque.is_empty()
            && m - self.recent.back().copied().unwrap_or(f64::NEG_INFINITY) <= self.stale_after
        {
            return ClockSource::GatewayWeak;
        }
        ClockSource::System
    }

    fn estimate(&self, source: ClockSource, m: f64, wall_now: f64) -> f64 {
        match source {
            ClockSource::Gateway | ClockSource::GatewayWeak => {
                m - self.min_deque.front().map(|&(_, k)| k).unwrap_or(0.0)
            }
            ClockSource::Ntp => self.ntp_true.unwrap_or(wall_now) + (m - self.ntp_mono),
            ClockSource::System => wall_now,
        }
    }

    pub fn source(&self, mono_now: f64) -> ClockSource {
        self.source_at(mono_now)
    }

    pub fn now(&self, mono_now: f64, wall_now: f64) -> f64 {
        self.estimate(self.source_at(mono_now), mono_now, wall_now)
    }

    pub fn now_and_source(&self, mono_now: f64, wall_now: f64) -> (f64, ClockSource) {
        let source = self.source_at(mono_now);
        (self.estimate(source, mono_now, wall_now), source)
    }

    pub fn snapshot(&self, mono_now: f64, wall_now: f64) -> ClockSnapshot {
        let source = self.source_at(mono_now);
        let estimate = self.estimate(source, mono_now, wall_now);
        let ntp_diff = self
            .ntp_true
            .map(|ntp_true| wall_now - (ntp_true + (mono_now - self.ntp_mono)));
        ClockSnapshot {
            source,
            local_minus_discord: if source == ClockSource::System {
                None
            } else {
                Some(wall_now - estimate)
            },
            ntp_local_minus_true: ntp_diff,
            samples: self.recent.len(),
        }
    }
}

const NTP_EPOCH_OFFSET: i64 = 2208988800;

/// Unix 時刻を NTP タイムスタンプのバイト列（秒＋小数部の big-endian u32×2）にする。
pub fn unix_to_ntp_bytes(ts: f64) -> [u8; 8] {
    let ts = ts + NTP_EPOCH_OFFSET as f64;
    let seconds = ts as i64; // Python の int() と同じ 0 方向への切り捨て
    let fraction = ((ts - seconds as f64) * (1u64 << 32) as f64) as u64;
    let mut out = [0u8; 8];
    out[..4].copy_from_slice(&(seconds as u32).to_be_bytes());
    out[4..].copy_from_slice(&(fraction as u32).to_be_bytes());
    out
}

/// NTP タイムスタンプのバイト列を Unix 時刻にする。
pub fn ntp_bytes_to_unix(raw: &[u8; 8]) -> f64 {
    let seconds = u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]) as i64;
    let fraction = u32::from_be_bytes([raw[4], raw[5], raw[6], raw[7]]) as f64;
    (seconds - NTP_EPOCH_OFFSET) as f64 + fraction / (1u64 << 32) as f64
}

/// 4つのタイムスタンプによる NTP の標準計算。offset はサーバー − ローカル。
/// 戻り値は (offset, delay)。
pub fn ntp_offset_and_delay(t1: f64, t2: f64, t3: f64, t4: f64) -> (f64, f64) {
    (((t2 - t1) + (t3 - t4)) / 2.0, (t4 - t1) - (t3 - t2))
}

// ---------------------------------------------------------------------------
// types.py
// ---------------------------------------------------------------------------

/// リマインダー1件（types.py の _Reminder）。
#[derive(Debug, Clone, PartialEq)]
pub struct Reminder {
    pub message_id: String,
    pub guild_id: u64,
    pub channel_id: u64,
    pub user_id: Option<u64>,
    pub kind: String,
    /// Discord 時計のエポック秒。
    pub due_ts: f64,
    /// 拾った時点で既に期限を過ぎていたか（再起動後など）。
    pub overdue: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dt(y: i64, mo: u32, d: u32, h: u32, mi: u32, s: u32) -> DateTime {
        DateTime::from_civil(y, mo, d, h, mi, s, 0, 0).unwrap()
    }

    #[test]
    fn cooldown_table() {
        assert_eq!(cooldown_seconds("bump"), Some(7200));
        assert_eq!(cooldown_seconds("takasumi"), Some(3600));
        assert_eq!(cooldown_seconds("dicoall"), Some(3600));
        assert_eq!(cooldown_seconds("discom"), Some(2700));
        assert_eq!(cooldown_seconds("unknown"), None);
        assert_eq!(service_label("vote"), Some("鯖ちゃんねる"));
        assert_eq!(RTA_SERVICE_TYPES.len(), 9);
    }

    #[test]
    fn snowflake_decode_oracle() {
        // Python 実測: _snowflake_ts(175928847299117063) == 1462015105.796
        assert!((snowflake_ts(175928847299117063) - 1462015105.796).abs() < 1e-9);
        let decoded = snowflake_datetime(175928847299117063);
        assert_eq!(decoded.to_civil_utc(), (2016, 4, 30, 11, 18, 25));
        assert_eq!(decoded.nanos, 796_000_000);
        // Python 実測: snowflake 1320705325686587408 → 2024-12-23T10:51:27.162Z
        let decoded = snowflake_datetime(1320705325686587408);
        assert_eq!(decoded.to_civil_utc(), (2024, 12, 23, 10, 51, 27));
        assert_eq!(decoded.nanos, 162_000_000);
    }

    #[test]
    fn parse_dt_oracle() {
        // Python 実測の各ケース
        let parsed = parse_dt("2026-01-02 03:04:05.123+00").unwrap();
        assert_eq!(parsed.to_civil_utc(), (2026, 1, 2, 3, 4, 5));
        assert_eq!(parsed.nanos, 123_000_000);
        assert_eq!(
            parse_dt("2026-01-02T03:04:05Z"),
            Some(dt(2026, 1, 2, 3, 4, 5))
        );
        // オフセットなしは UTC とみなす
        assert_eq!(
            parse_dt("2026-01-02 03:04:05"),
            Some(dt(2026, 1, 2, 3, 4, 5))
        );
        // 7桁の小数部は6桁へ切り詰め、+09:00 は UTC へ換算される
        let parsed = parse_dt("2026-01-02T03:04:05.1234567+09:00").unwrap();
        assert_eq!(parsed.nanos, 123_456_000);
        assert_eq!(parsed.to_civil_utc(), (2026, 1, 1, 18, 4, 5));
        assert_eq!(parse_dt("hello"), None);
        assert_eq!(parse_dt(""), None);
    }

    #[test]
    fn rank_line_oracle() {
        assert_eq!(
            rank_line("最速", Some(3), Some(15)),
            "最速: サーバー内 **3位** / 全サーバー **15位**"
        );
        assert_eq!(rank_line("最速", None, Some(15)), "");
        assert_eq!(rank_line("最速", Some(3), None), "");
    }

    #[test]
    fn collect_text_includes_all_embed_parts() {
        let mut embed = RtaEmbed {
            title: Some("タイトル".into()),
            description: Some("説明".into()),
            url: Some("https://example.com".into()),
            footer: Some(EmbedSection {
                text: Some("フッター".into()),
                ..Default::default()
            }),
            fields: vec![EmbedField {
                name: "名前".into(),
                value: "値".into(),
            }],
            ..Default::default()
        };
        let msg = RtaMessage {
            content: "本文".into(),
            embeds: vec![std::mem::take(&mut embed)],
            ..Default::default()
        };
        assert_eq!(
            collect_embed_text(&msg),
            "本文 タイトル 説明 https://example.com フッター 名前 値"
        );
        assert!(has_rich_content(&msg));
    }

    #[test]
    fn collect_component_text_recursion() {
        let leaf = ComponentNode {
            content: Some("深いテキスト".into()),
            ..Default::default()
        };
        let mid = ComponentNode {
            children: vec![leaf],
            accessory: Some(Box::new(ComponentNode {
                content: Some("付属".into()),
                ..Default::default()
            })),
            ..Default::default()
        };
        let msg = RtaMessage {
            components: vec![mid],
            ..Default::default()
        };
        assert_eq!(collect_component_text(&msg), "深いテキスト 付属");
        assert_eq!(collect_message_text(&msg), "深いテキスト 付属");
    }

    fn base_msg(author_id: u64) -> RtaMessage {
        RtaMessage {
            id: Some(1320705325686587408),
            in_guild: true,
            channel_type: Some(ChannelType::Text),
            author_id: Some(author_id),
            interaction_metadata: Some(InteractionMeta {
                interaction_type: Some(2),
                user_id: Some(4242),
                id: Some(1320705325686587408),
            }),
            ..Default::default()
        }
    }

    fn embed_with(description: &str) -> RtaEmbed {
        RtaEmbed {
            description: Some(description.into()),
            ..Default::default()
        }
    }

    #[test]
    fn detect_disboard_bump() {
        let mut msg = base_msg(DISBOARD_BOT_ID);
        msg.embeds = vec![embed_with("表示順をアップしたよ！")];
        let event = detect_event(&msg).unwrap();
        assert_eq!(event.kind, "bump");
        assert_eq!(event.user_id, Some(4242));
        assert_eq!(event.event_at.to_civil_utc(), (2024, 12, 23, 10, 51, 27));
        assert_eq!(event.due_at, None);
        // 成功文が無ければ検知しない
        msg.embeds = vec![embed_with("何か別の文")];
        assert_eq!(detect_event(&msg), None);
    }

    #[test]
    fn detect_each_service() {
        let mut msg = base_msg(TAKASUMI_BOT_ID);
        msg.embeds = vec![embed_with("UPしました。表示順位が更新されました")];
        assert_eq!(detect_event(&msg).unwrap().kind, "takasumi");

        let mut msg = base_msg(SHARKBOT_BOT_ID);
        msg.embeds = vec![embed_with("サーバーをUpしました！2時間後に再度Upできます")];
        assert_eq!(detect_event(&msg).unwrap().kind, "sharkbot");

        let mut msg = base_msg(DSIO_BOT_ID);
        msg.embeds = vec![RtaEmbed {
            title: Some("Server Bumped!".into()),
            description: Some(
                "Your server has been successfully bumped on DiscordServers.io".into(),
            ),
            ..Default::default()
        }];
        assert_eq!(detect_event(&msg).unwrap().kind, "dsio");

        let mut msg = base_msg(DISCOM_BOT_ID);
        msg.embeds = vec![RtaEmbed {
            title: Some("Discomサーバー掲示板".into()),
            description: Some("UPが成功しました".into()),
            ..Default::default()
        }];
        assert_eq!(detect_event(&msg).unwrap().kind, "discom");

        let mut msg = base_msg(DCAFE_BOT_ID);
        msg.embeds = vec![embed_with("Discord Cafe でサーバーの表示順位を上げました")];
        assert_eq!(detect_event(&msg).unwrap().kind, "dcafe");
    }

    #[test]
    fn detect_disoku_signature() {
        let mut msg = base_msg(DISOKU_BOT_ID);
        msg.embeds = vec![RtaEmbed {
            title: Some("ディス速 | Discordサーバー・友達募集・ボット掲示板".into()),
            url: Some("https://dissoku.net/ja".into()),
            description: Some("テストサーバーをアップしたよ!".into()),
            fields: vec![EmbedField {
                name: "テストサーバーをアップしたよ!".into(),
                value: "x".into(),
            }],
            ..Default::default()
        }];
        assert_eq!(detect_event(&msg).unwrap().kind, "up");
        // 署名（タイトル）が違えば検知しない
        msg.embeds[0].title = Some("別のタイトル".into());
        assert_eq!(detect_event(&msg), None);
    }

    #[test]
    fn detect_sabacha_and_dicoall_due_times() {
        let event_at = dt(2024, 12, 23, 10, 51, 27);
        let due = event_at.add_seconds(3600);
        let due_ts = due.epoch_seconds;
        let mut msg = base_msg(SABACHA_BOT_ID);
        msg.embeds = vec![RtaEmbed {
            footer: Some(EmbedSection {
                text: Some("voted by x".into()),
                ..Default::default()
            }),
            fields: vec![EmbedField {
                name: "次回".into(),
                value: format!("<t:{due_ts}:R>"),
            }],
            ..Default::default()
        }];
        let event = detect_event(&msg).unwrap();
        assert_eq!(event.kind, "vote");
        assert_eq!(event.due_at, Some(due));

        let mut msg = base_msg(DICOALL_BOT_ID);
        msg.embeds = vec![RtaEmbed {
            description: Some(
                "サーバーがリストの最上段に更新されました。サーバーリストのトップに正常に表示されています"
                    .into(),
            ),
            fields: vec![EmbedField {
                name: "次回の更新可能時間".into(),
                value: format!("<t:{due_ts}:F>"),
            }],
            ..Default::default()
        }];
        let event = detect_event(&msg).unwrap();
        assert_eq!(event.kind, "dicoall");
        assert_eq!(event.due_at, Some(due));
    }

    #[test]
    fn detect_gates() {
        let mut msg = base_msg(DISBOARD_BOT_ID);
        msg.embeds = vec![embed_with("表示順をアップしたよ")];
        // ギルド外は対象外
        msg.in_guild = false;
        assert_eq!(detect_event(&msg), None);
        msg.in_guild = true;
        // 許可されていないチャンネル種別は対象外（voice = Other）
        msg.channel_type = Some(ChannelType::Other(2));
        assert_eq!(detect_event(&msg), None);
        msg.channel_type = Some(ChannelType::Text);
        // 未知の Bot は対象外
        msg.author_id = Some(999999);
        assert_eq!(detect_event(&msg), None);
        // ユーザー不明でも検知はする（user_id = None）
        let mut msg = base_msg(DISBOARD_BOT_ID);
        msg.embeds = vec![embed_with("表示順をアップしたよ")];
        msg.interaction_metadata = None;
        let event = detect_event(&msg).unwrap();
        assert_eq!(event.user_id, None);
    }

    #[test]
    fn next_time_from_text_oracle() {
        let base = dt(2026, 1, 1, 0, 0, 0);
        // ISO形式（UTCとして解釈）
        assert_eq!(
            next_time_from_text("次は 2026-01-01T02:00:00 のあと", base),
            Some(dt(2026, 1, 1, 2, 0, 0))
        );
        // スラッシュ形式は JST として解釈（11:30 JST = 02:30 UTC）
        assert_eq!(
            next_time_from_text("次回 2026/01/01 11:30", base),
            Some(dt(2026, 1, 1, 2, 30, 0))
        );
        // 過去・24時間超は採用しない
        assert_eq!(next_time_from_text("次回 2025/12/31 11:30", base), None);
        assert_eq!(next_time_from_text("次回 2026/01/03 11:30", base), None);
        assert_eq!(next_time_from_text("時刻なし", base), None);
        // Discord タイムスタンプ
        let ts = base.add_seconds(7200).epoch_seconds;
        assert_eq!(
            next_time_from_text(&format!("あと <t:{ts}:R> です"), base),
            Some(base.add_seconds(7200))
        );
    }

    #[test]
    fn clock_gateway_estimate_oracle() {
        // Python 実測: mono=1000..1004 に snowflake_ts=900,900.5,... を観測すると
        // source=gateway, now=904.0（最小 key=100 を引く）
        let mut clock = DiscordClock::new();
        assert_eq!(clock.source(1000.0), ClockSource::System);
        assert_eq!(clock.now(1000.0, 5000.0), 5000.0);
        for i in 0..5 {
            let m = 1000.0 + i as f64;
            clock.observe(900.0 + i as f64 * 0.5, m);
        }
        assert_eq!(clock.source(1004.0), ClockSource::Gateway);
        assert_eq!(clock.now(1004.0, 5000.0), 904.0);
        let snap = clock.snapshot(1004.0, 5000.0);
        assert_eq!(snap.source, ClockSource::Gateway);
        assert_eq!(snap.local_minus_discord, Some(4096.0));
        assert_eq!(snap.samples, 5);
    }

    #[test]
    fn clock_fallbacks() {
        let mut clock = DiscordClock::new();
        clock.observe(900.0, 1000.0);
        // サンプル不足の間は弱い推定
        assert_eq!(clock.source(1000.0), ClockSource::GatewayWeak);
        clock.set_ntp(2.5, 5000.0, 1000.0);
        // NTP が新鮮な間は NTP を優先する
        assert_eq!(clock.source(1000.0), ClockSource::Ntp);
        assert_eq!(clock.now(1000.0, 5000.0), 5002.5);
        // NTP が古くなり、ゲートウェイサンプルも古くなればシステム時計
        assert_eq!(clock.source(1000.0 + 2000.0), ClockSource::System);
    }

    #[test]
    fn bounded_set_eviction() {
        // Python 実測: limit=3 に 1,2,3,4,2,5 を入れると {2,4,5} が残る
        let mut set = BoundedSet::new(3);
        for x in [1, 2, 3, 4, 2, 5] {
            set.add(x);
        }
        assert!(!set.contains(&1));
        assert!(set.contains(&2));
        assert!(!set.contains(&3));
        assert!(set.contains(&4));
        assert!(set.contains(&5));
        assert_eq!(set.len(), 3);
    }

    #[test]
    fn ntp_conversions_oracle() {
        // Python 実測: _unix_to_ntp_bytes(1700000000.5) == e8fe6f8080000000
        assert_eq!(
            unix_to_ntp_bytes(1700000000.5),
            [0xe8, 0xfe, 0x6f, 0x80, 0x80, 0x00, 0x00, 0x00]
        );
        // Python 実測: pack(3900000000, 2**31) → 1691011200.5
        let raw: [u8; 8] = [0xe8, 0x75, 0x47, 0x00, 0x80, 0x00, 0x00, 0x00];
        assert!((ntp_bytes_to_unix(&raw) - 1691011200.5).abs() < 1e-9);
        // Python 実測: (100,105,106,103) → offset 4.0, delay 2.0
        assert_eq!(ntp_offset_and_delay(100.0, 105.0, 106.0, 103.0), (4.0, 2.0));
        // 往復
        let bytes = unix_to_ntp_bytes(1700000000.5);
        assert!((ntp_bytes_to_unix(&bytes) - 1700000000.5).abs() < 1e-9);
    }

    #[test]
    fn timing_summary_format() {
        let msg = base_msg(DISBOARD_BOT_ID);
        let summary = timing_summary(&msg);
        assert!(summary.starts_with("created=2024-12-23T10:51:27.162+00:00"));
        assert!(summary.contains("response_delay=+0.000s"));
        let mut msg = base_msg(DISBOARD_BOT_ID);
        msg.id = None;
        assert_eq!(timing_summary(&msg), "timing=unavailable");
    }
}
