//! サイト共通の定数と、販促計測・スナップショット検証の純粋ロジック。
//!
//! 原本: deshihito/BOT web/lib/site.ts
//! （環境変数・fetch に触れない部分のみ移植。bot_kv の読み取りは呼び出し側。）

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::parse_iso8601_ms;

/// サイトの公開オリジン（metadataBase・canonical・sitemap 等の唯一の正）。
pub const SITE_URL: &str = "https://agobot.app";

// 招待URLはポータルの Install Link として設定済みのものが唯一の正。
// パラメータ（permissions 等）を推測で変えず、ここ1か所だけに置く。
pub const BOT_INVITE_URL: &str = "https://discord.com/oauth2/authorize?client_id=1476636487784337428&permissions=4544817123422033&integration_type=0&scope=bot%20applications.commands";

pub const SUPPORT_SERVER_URL: &str = "https://discord.gg/dCAQzJUaa9";

/// 流入計測（/invite?src=）で受け付ける媒体名。これ以外は "direct" として記録する。
pub const INVITE_SOURCES: &[&str] = &[
    "topgg", "botsgg", "dclist", "dissoku", "disboard", "x", "note", "website",
];

pub const DEFAULT_INVITE_SOURCE: &str = "direct";

/// 原本: normalizeInviteSource。trim＋小文字化し、`[a-z0-9-]{1,32}` に
/// 一致して INVITE_SOURCES に含まれる場合だけ採用し、それ以外は "direct"。
pub fn normalize_invite_source(raw: Option<&str>) -> String {
    let Some(raw) = raw else {
        return DEFAULT_INVITE_SOURCE.to_string();
    };
    let src = raw.trim().to_lowercase();
    let valid_shape = !src.is_empty()
        && src.chars().count() <= 32
        && src
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-');
    if valid_shape && INVITE_SOURCES.contains(&src.as_str()) {
        src
    } else {
        DEFAULT_INVITE_SOURCE.to_string()
    }
}

/// /invite のクリック記録を置く bot_kv の名前空間。
pub const INVITE_CLICKS_NAMESPACE: &str = "invite_clicks";

/// 公開ランキングのスナップショットを置く bot_kv の名前空間とキー。
pub const PUBLIC_RANKING_NAMESPACE: &str = "public_ranking";
pub const PUBLIC_RANKING_KEY: &str = "snapshot";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankingEntry {
    pub name: String,
    pub value: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub level: Option<i64>,
}

/// RTA の記録エントリ。at は記録日時 (ISO)、service は記録したサービス。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RtaEntry {
    pub name: String,
    pub value: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub at: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub service: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RtaBoardSet {
    pub fast: Vec<RtaEntry>,
    pub slow: Vec<RtaEntry>,
}

/// サーバー対抗ランキングの1行。icon はサーバーアイコンの CDN URL。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerRankingEntry {
    pub name: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon: Option<String>,
    pub points: i64,
    pub actives: i64,
    pub messages: i64,
    pub vc_seconds: i64,
}

/// サーバー対抗ランキングの期間別ボード。キーは Discord 側の期間と一致。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ServerBoardSet {
    pub today: Vec<ServerRankingEntry>,
    pub week: Vec<ServerRankingEntry>,
    pub month: Vec<ServerRankingEntry>,
}

pub struct ServerPeriod {
    pub key: &'static str,
    pub label: &'static str,
}

pub const SERVER_PERIODS: &[ServerPeriod] = &[
    ServerPeriod {
        key: "today",
        label: "今日",
    },
    ServerPeriod {
        key: "week",
        label: "7日",
    },
    ServerPeriod {
        key: "month",
        label: "30日",
    },
];

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PublicRankingSnapshot {
    pub updated_at: String,
    pub exp: Vec<RankingEntry>,
    pub coin: Vec<RankingEntry>,
    /// bump RTA（全サーバー・速い順）。value は elapsed_ms。旧形式スナップショット用。
    pub bump: Vec<RankingEntry>,
    /// up RTA（全サーバー・速い順）。value は elapsed_ms。旧形式スナップショット用。
    pub up: Vec<RankingEntry>,
    /// bump系RTA の単一ボード（全サービスの記録を種類別エントリで pooled）。
    pub rta: RtaBoardSet,
    /// サーバー対抗ランキング（期間別）。旧スナップショットでは空になる。
    pub servers: ServerBoardSet,
}

pub struct RtaService {
    pub key: &'static str,
    pub label: &'static str,
}

/// bump系RTA のサービス一覧（キーと表示名）。エントリのラベル表示用。
pub const RTA_SERVICES: &[RtaService] = &[
    RtaService {
        key: "bump",
        label: "bump",
    },
    RtaService {
        key: "up",
        label: "up",
    },
    RtaService {
        key: "vote",
        label: "鯖ちゃんねる",
    },
    RtaService {
        key: "takasumi",
        label: "TakasumiBOT",
    },
    RtaService {
        key: "dicoall",
        label: "Dicoall",
    },
    RtaService {
        key: "dcafe",
        label: "Discord Cafe",
    },
    RtaService {
        key: "sharkbot",
        label: "SharkBot",
    },
    RtaService {
        key: "dsio",
        label: "DiscordServers.io",
    },
    RtaService {
        key: "discom",
        label: "DISCOM",
    },
];

/// 原本: RTA_SERVICE_LABELS（key → label の引き）。
pub fn rta_service_label(key: &str) -> Option<&'static str> {
    RTA_SERVICES.iter().find(|s| s.key == key).map(|s| s.label)
}

fn finite_number(raw: Option<&Value>) -> Option<f64> {
    match raw {
        Some(Value::Number(n)) => n.as_f64().filter(|v| v.is_finite()),
        _ => None,
    }
}

fn trunc_i64(v: f64) -> i64 {
    v.trunc() as i64
}

fn clean_count(raw: Option<&Value>) -> i64 {
    match finite_number(raw) {
        Some(v) => trunc_i64(v.max(0.0)),
        None => 0,
    }
}

fn clean_optional_count(raw: Option<&Value>) -> Option<i64> {
    finite_number(raw).map(|v| trunc_i64(v.max(0.0)))
}

fn clean_iso_string(raw: Option<&Value>) -> Option<String> {
    match raw {
        Some(Value::String(s)) if !s.is_empty() && parse_iso8601_ms(s).is_some() => Some(s.clone()),
        _ => None,
    }
}

fn name_of(record: &serde_json::Map<String, Value>) -> String {
    match record.get("name") {
        Some(Value::String(s)) => s.clone(),
        _ => String::new(),
    }
}

fn clean_entries(raw: Option<&Value>, with_level: bool) -> Vec<RankingEntry> {
    let Some(Value::Array(items)) = raw else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for item in items {
        let Some(record) = item.as_object() else {
            continue;
        };
        let Some(value) = finite_number(record.get("value")) else {
            continue;
        };
        let mut entry = RankingEntry {
            name: name_of(record),
            value: trunc_i64(value),
            level: None,
        };
        if with_level {
            if let Some(level) = finite_number(record.get("level")) {
                entry.level = Some(trunc_i64(level));
            }
        }
        entries.push(entry);
    }
    entries
}

fn clean_rta_entries(raw: Option<&Value>) -> Vec<RtaEntry> {
    let Some(Value::Array(items)) = raw else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for item in items {
        let Some(record) = item.as_object() else {
            continue;
        };
        let Some(value) = finite_number(record.get("value")) else {
            continue;
        };
        let mut entry = RtaEntry {
            name: name_of(record),
            value: trunc_i64(value),
            at: None,
            service: None,
        };
        if let Some(Value::String(at)) = record.get("at") {
            if !at.is_empty() {
                entry.at = Some(at.clone());
            }
        }
        if let Some(Value::String(service)) = record.get("service") {
            if !service.is_empty() {
                entry.service = Some(service.clone());
            }
        }
        entries.push(entry);
    }
    entries
}

fn clean_rta_board(
    raw: Option<&Value>,
    legacy_bump: &[RankingEntry],
    legacy_up: &[RankingEntry],
) -> RtaBoardSet {
    let empty = serde_json::Map::new();
    let source = match raw {
        Some(Value::Object(map)) => map,
        _ => &empty,
    };
    // 現行形式: rta 自体が {fast, slow} の単一ボード
    if source.get("fast").is_some_and(|v| v.is_array())
        || source.get("slow").is_some_and(|v| v.is_array())
    {
        return RtaBoardSet {
            fast: clean_rta_entries(source.get("fast")),
            slow: clean_rta_entries(source.get("slow")),
        };
    }
    // 移行期の旧形式（サービス別＋総合の Record）: 総合ボードを流用する
    if let Some(all) = source.get("all").and_then(|v| v.as_object()) {
        return RtaBoardSet {
            fast: clean_rta_entries(all.get("fast")),
            slow: clean_rta_entries(all.get("slow")),
        };
    }
    // rta キーなしの旧形式: bump / up の最速をサービス名タグつきで寄せる
    if source.is_empty() {
        let mut fast: Vec<RtaEntry> = legacy_bump
            .iter()
            .map(|e| RtaEntry {
                name: e.name.clone(),
                value: e.value,
                at: None,
                service: Some("bump".to_string()),
            })
            .chain(legacy_up.iter().map(|e| RtaEntry {
                name: e.name.clone(),
                value: e.value,
                at: None,
                service: Some("up".to_string()),
            }))
            .collect();
        fast.sort_by_key(|e| e.value);
        return RtaBoardSet {
            fast,
            slow: Vec::new(),
        };
    }
    RtaBoardSet {
        fast: Vec::new(),
        slow: Vec::new(),
    }
}

fn clean_server_entries(raw: Option<&Value>) -> Vec<ServerRankingEntry> {
    let Some(Value::Array(items)) = raw else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for item in items {
        let Some(record) = item.as_object() else {
            continue;
        };
        let Some(points) = finite_number(record.get("points")) else {
            continue;
        };
        let mut entry = ServerRankingEntry {
            name: name_of(record),
            icon: None,
            points: trunc_i64(points),
            actives: clean_count(record.get("actives")),
            messages: clean_count(record.get("messages")),
            vc_seconds: clean_count(record.get("vc_seconds")),
        };
        if let Some(Value::String(icon)) = record.get("icon") {
            if !icon.is_empty() {
                entry.icon = Some(icon.clone());
            }
        }
        entries.push(entry);
    }
    entries
}

fn clean_server_boards(raw: Option<&Value>) -> ServerBoardSet {
    let empty = serde_json::Map::new();
    let source = match raw {
        Some(Value::Object(map)) => map,
        _ => &empty,
    };
    ServerBoardSet {
        today: clean_server_entries(source.get("today")),
        week: clean_server_entries(source.get("week")),
        month: clean_server_entries(source.get("month")),
    }
}

/// Bot が書いた生スナップショットを、表示に使える形へ検証して寄せる。
/// 原本: parseRankingSnapshot。
pub fn parse_ranking_snapshot(raw: &Value) -> Option<PublicRankingSnapshot> {
    let record = raw.as_object()?;
    let updated_at = match record.get("updated_at") {
        Some(Value::String(s)) if !s.is_empty() => s.clone(),
        _ => return None,
    };
    let bump = clean_entries(record.get("bump"), false);
    let up = clean_entries(record.get("up"), false);
    Some(PublicRankingSnapshot {
        updated_at,
        exp: clean_entries(record.get("exp"), true),
        coin: clean_entries(record.get("coin"), false),
        rta: clean_rta_board(record.get("rta"), &bump, &up),
        servers: clean_server_boards(record.get("servers")),
        bump,
        up,
    })
}

/// Bot の稼働スナップショットを置く bot_kv の名前空間とキー。
pub const BOT_STATUS_NAMESPACE: &str = "bot_status";
pub const BOT_STATUS_KEY: &str = "snapshot";

/// Bot の書き出し周期は5分。その3周期分までを「新鮮（稼働中）」とみなす。
pub const BOT_STATUS_FRESH_MS: i64 = 15 * 60 * 1000;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotStatusSnapshot {
    pub updated_at: String,
    pub started_at: Option<String>,
    pub guild_count: i64,
    pub member_count: i64,
    pub latency_ms: Option<i64>,
}

/// Bot が書いた生スナップショットを、表示に使える形へ検証して寄せる。
/// 原本: parseBotStatusSnapshot。
pub fn parse_bot_status_snapshot(raw: &Value) -> Option<BotStatusSnapshot> {
    let record = raw.as_object()?;
    let updated_at = clean_iso_string(record.get("updated_at"))?;
    Some(BotStatusSnapshot {
        updated_at,
        started_at: clean_iso_string(record.get("started_at")),
        guild_count: clean_count(record.get("guild_count")),
        member_count: clean_count(record.get("member_count")),
        latency_ms: clean_optional_count(record.get("latency_ms")),
    })
}

/// Bot の履歴ドキュメント（稼働率・推移グラフ用）を置く bot_kv のキー。
pub const BOT_STATUS_HISTORY_KEY: &str = "history";

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotStatusDay {
    pub date: String,
    pub samples: i64,
    pub guilds: i64,
    pub users: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotStatusHourCount {
    pub hour: String,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BotStatusHistory {
    pub days: Vec<BotStatusDay>,
    #[serde(rename = "cmdHours")]
    pub cmd_hours: Vec<BotStatusHourCount>,
}

/// `^\d{4}-\d{2}-\d{2}$` の判定（原本の BOT_STATUS_DATE_RE）。
fn is_date_key(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b.iter().enumerate().all(|(i, c)| {
            if i == 4 || i == 7 {
                *c == b'-'
            } else {
                c.is_ascii_digit()
            }
        })
}

/// `^\d{4}-\d{2}-\d{2}T\d{2}$` の判定（原本の BOT_STATUS_HOUR_RE）。
fn is_hour_key(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 13
        && b.iter().enumerate().all(|(i, c)| match i {
            4 | 7 => *c == b'-',
            10 => *c == b'T',
            _ => c.is_ascii_digit(),
        })
}

/// Bot が書いた生の履歴を、表示に使える形へ検証して寄せる。
/// 原本: parseBotStatusHistory。
pub fn parse_bot_status_history(raw: &Value) -> Option<BotStatusHistory> {
    let record = raw.as_object()?;
    let mut days = Vec::new();
    if let Some(days_map) = record.get("days").and_then(|v| v.as_object()) {
        for (date, value) in days_map {
            if !is_date_key(date) {
                continue;
            }
            let Some(entry) = value.as_object() else {
                continue;
            };
            days.push(BotStatusDay {
                date: date.clone(),
                samples: clean_count(entry.get("samples")),
                guilds: clean_count(entry.get("guilds")),
                users: clean_count(entry.get("users")),
            });
        }
    }
    days.sort_by(|a, b| a.date.cmp(&b.date));
    let mut cmd_hours = Vec::new();
    if let Some(hours_map) = record.get("cmd_hours").and_then(|v| v.as_object()) {
        for (hour, value) in hours_map {
            if !is_hour_key(hour) {
                continue;
            }
            cmd_hours.push(BotStatusHourCount {
                hour: hour.clone(),
                count: clean_count(Some(value)),
            });
        }
    }
    cmd_hours.sort_by(|a, b| a.hour.cmp(&b.hour));
    if days.is_empty() && cmd_hours.is_empty() {
        return None;
    }
    Some(BotStatusHistory { days, cmd_hours })
}

/// スナップショットが新鮮（Bot が生きている証拠として扱える）かどうか。
/// 原本: isBotStatusFresh。now_ms は Unix ミリ秒。
pub fn is_bot_status_fresh(snapshot: &BotStatusSnapshot, now_ms: i64) -> bool {
    match parse_iso8601_ms(&snapshot.updated_at) {
        Some(updated_ms) => now_ms - updated_ms <= BOT_STATUS_FRESH_MS,
        None => false,
    }
}

/// 共通レイアウトの導線定義（ヘッダー／フッターの唯一の正）。
/// 規則: 公開ページへの入り口は共通レイアウト内の1か所だけに置く。
/// 同じ行き先を複数か所に置く場合は名称を完全に一致させる（現状は外部の
/// サポートサーバーだけが、ヘッダーの補助導線とフッターのサポート群に同名で載る）。
/// ヘッダー主導線＝探索、ヘッダー補助導線＝運用・支援、フッター＝補完、と役割で分ける。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SiteLink {
    pub href: &'static str,
    pub label: &'static str,
    pub external: bool,
}

const fn link(href: &'static str, label: &'static str) -> SiteLink {
    SiteLink {
        href,
        label,
        external: false,
    }
}

const fn external_link(href: &'static str, label: &'static str) -> SiteLink {
    SiteLink {
        href,
        label,
        external: true,
    }
}

/// ヘッダー主導線（探索系）。左の塊に固定する。
pub const PRIMARY_NAV: &[SiteLink] = &[
    link("/features", "機能紹介"),
    link("/commands", "コマンド"),
    link("/games", "ゲーム"),
    link("/ranking", "ランキング"),
];

/// ヘッダー補助導線（運用・支援系）。主導線とは別の塊に分け、右に固定する。
pub const UTILITY_NAV: &[SiteLink] = &[
    external_link(SUPPORT_SERVER_URL, "サポートサーバー"),
    link("/dashboard", "ダッシュボード"),
];

pub struct FooterGroup {
    pub label: &'static str,
    pub links: &'static [SiteLink],
}

/// フッター（補完専用）。主導線の複写は置かず、役割ごとの群に分ける。
pub const FOOTER_GROUPS: &[FooterGroup] = &[
    FooterGroup {
        label: "サポート",
        links: &[
            external_link(SUPPORT_SERVER_URL, "サポートサーバー"),
            link("/faq", "よくある質問"),
            link("/status", "ステータス"),
        ],
    },
    FooterGroup {
        label: "サイト情報",
        links: &[link("/about", "運営者情報"), link("/credits", "クレジット")],
    },
    FooterGroup {
        label: "ポリシー",
        links: &[
            link("/terms", "利用規約"),
            link("/privacy", "プライバシーポリシー"),
        ],
    },
    FooterGroup {
        label: "テスト公開",
        links: &[external_link(
            "https://takasumi-worldbox-test.vercel.app/games/worldbox",
            "TAKASUMI WORLD BOX",
        )],
    },
];

/// 現在地判定。配下のページ（/commands/… など）でも親の導線を現在地とする。
/// 原本: isNavActive。
pub fn is_nav_active(pathname: &str, href: &str) -> bool {
    pathname == href || pathname.starts_with(&format!("{href}/"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn invite_source_normalization() {
        assert_eq!(normalize_invite_source(None), "direct");
        assert_eq!(normalize_invite_source(Some("topgg")), "topgg");
        assert_eq!(normalize_invite_source(Some(" TopGG ")), "topgg");
        assert_eq!(normalize_invite_source(Some("unknown")), "direct");
        assert_eq!(normalize_invite_source(Some("bad source!")), "direct");
        assert_eq!(normalize_invite_source(Some("")), "direct");
        assert_eq!(
            normalize_invite_source(Some("aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa")),
            "direct"
        );
    }

    #[test]
    fn ranking_snapshot_current_format() {
        let raw = json!({
            "updated_at": "2026-12-01T00:00:00+09:00",
            "exp": [{ "name": "a", "value": 123.9, "level": 4.7 }, { "name": "b", "value": "x" }],
            "coin": [{ "name": "c", "value": 50 }],
            "rta": { "fast": [{ "name": "s", "value": 1000, "service": "bump", "at": "2026-12-01" }], "slow": [] },
            "servers": { "today": [{ "name": "srv", "points": 10.5, "actives": 3, "messages": -2, "vc_seconds": 60, "icon": "https://x" }] }
        });
        let snap = parse_ranking_snapshot(&raw).unwrap();
        assert_eq!(snap.exp.len(), 1);
        assert_eq!(snap.exp[0].value, 123);
        assert_eq!(snap.exp[0].level, Some(4));
        assert_eq!(snap.coin[0].value, 50);
        assert_eq!(snap.rta.fast[0].service.as_deref(), Some("bump"));
        assert_eq!(snap.servers.today[0].points, 10);
        assert_eq!(snap.servers.today[0].messages, 0);
        assert_eq!(snap.servers.today[0].icon.as_deref(), Some("https://x"));
        assert!(snap.servers.week.is_empty());
    }

    #[test]
    fn ranking_snapshot_legacy_rta_fallback() {
        let raw = json!({
            "updated_at": "2026-12-01T00:00:00+09:00",
            "bump": [{ "name": "b1", "value": 300 }, { "name": "b2", "value": 100 }],
            "up": [{ "name": "u1", "value": 200 }]
        });
        let snap = parse_ranking_snapshot(&raw).unwrap();
        let fast: Vec<(&str, i64, Option<&str>)> = snap
            .rta
            .fast
            .iter()
            .map(|e| (e.name.as_str(), e.value, e.service.as_deref()))
            .collect();
        assert_eq!(
            fast,
            vec![
                ("b2", 100, Some("bump")),
                ("u1", 200, Some("up")),
                ("b1", 300, Some("bump"))
            ]
        );
        assert!(snap.rta.slow.is_empty());
        assert_eq!(parse_ranking_snapshot(&json!({ "exp": [] })), None);
        assert_eq!(parse_ranking_snapshot(&json!([])), None);
    }

    #[test]
    fn bot_status_snapshot_and_freshness() {
        let raw = json!({
            "updated_at": "2026-12-01T00:00:00Z",
            "started_at": "2026-11-30T00:00:00Z",
            "guild_count": 42.9,
            "member_count": -3,
            "latency_ms": 123.4
        });
        let snap = parse_bot_status_snapshot(&raw).unwrap();
        assert_eq!(snap.guild_count, 42);
        assert_eq!(snap.member_count, 0);
        assert_eq!(snap.latency_ms, Some(123));
        let updated = parse_iso8601_ms(&snap.updated_at).unwrap();
        assert!(is_bot_status_fresh(&snap, updated + BOT_STATUS_FRESH_MS));
        assert!(!is_bot_status_fresh(
            &snap,
            updated + BOT_STATUS_FRESH_MS + 1
        ));
        assert_eq!(
            parse_bot_status_snapshot(&json!({ "updated_at": "garbage" })),
            None
        );
    }

    #[test]
    fn bot_status_history_cleaning() {
        let raw = json!({
            "days": {
                "2026-12-02": { "samples": 10, "guilds": 5, "users": 100 },
                "2026-12-01": { "samples": 8.9, "guilds": 5, "users": 90 },
                "bad-key": { "samples": 1 },
                "2026-12-03": "nope"
            },
            "cmd_hours": { "2026-12-01T13": 7, "2026-12-01T09": 3.9, "xx": 1 }
        });
        let history = parse_bot_status_history(&raw).unwrap();
        assert_eq!(history.days.len(), 2);
        assert_eq!(history.days[0].date, "2026-12-01");
        assert_eq!(history.days[0].samples, 8);
        assert_eq!(history.cmd_hours.len(), 2);
        assert_eq!(history.cmd_hours[0].hour, "2026-12-01T09");
        assert_eq!(history.cmd_hours[0].count, 3);
        assert_eq!(parse_bot_status_history(&json!({})), None);
    }

    #[test]
    fn nav_active() {
        assert!(is_nav_active("/commands", "/commands"));
        assert!(is_nav_active("/commands/slash", "/commands"));
        assert!(!is_nav_active("/commands2", "/commands"));
        assert!(!is_nav_active("/", "/commands"));
    }
}
