//! サーバー導入まわりの純粋ロジック（送信先チャンネルの決定・導入文面・
//! 再送ガード・権限チェックとレポート整形）。
//! 元: core/support/server_setup/cog.py（permission_label は
//! core/help/help/command_catalog.py、is_hidden_channel は
//! core/channel_safety.py）
//!
//! 対象外: WelcomeView の構築と送信、/setup 画面の Discord 配線、
//! welcome_stats の実集計（レジストリ参照は配線側。本文では数値を
//! 引数で受ける形に分離）。
//!
//! Python 版との差分:
//! - 日時は UNIX 秒（f64）で受ける。welcomed_at の解釈は
//!   datetime.fromisoformat の代表形式範囲。
//! - ロールの上下比較は (position, id) の組（discord.py の Role 比較）。

use super::localization::normalize_locale;

// ---------------------------------------------------------------------
// 最小限の JSON 値とパーサ（FxTwitter 応答・設定の解釈用）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Python の真値判定（None/False/0/0.0/""/[]/{} は False）。
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(n) => *n != 0,
            Json::Num(n) => *n != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(items) => !items.is_empty(),
            Json::Obj(pairs) => !pairs.is_empty(),
        }
    }
}

/// JSON テキストをパースする（失敗は None）。
pub fn parse_json(text: &str) -> Option<Json> {
    let mut parser = JsonParser {
        chars: text.chars().collect(),
        pos: 0,
    };
    parser.skip_ws();
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.chars.len() {
        return None;
    }
    Some(value)
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn skip_ws(&mut self) {
        while self.pos < self.chars.len()
            && matches!(self.chars[self.pos], ' ' | '\t' | '\n' | '\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Option<Json> {
        match self.peek()? {
            '{' => {
                self.pos += 1;
                let mut pairs = Vec::new();
                self.skip_ws();
                if self.peek() == Some('}') {
                    self.pos += 1;
                    return Some(Json::Obj(pairs));
                }
                loop {
                    self.skip_ws();
                    let key = match self.parse_value()? {
                        Json::Str(s) => s,
                        _ => return None,
                    };
                    self.skip_ws();
                    if self.peek() != Some(':') {
                        return None;
                    }
                    self.pos += 1;
                    self.skip_ws();
                    let value = self.parse_value()?;
                    pairs.push((key, value));
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        '}' => {
                            self.pos += 1;
                            return Some(Json::Obj(pairs));
                        }
                        _ => return None,
                    }
                }
            }
            '[' => {
                self.pos += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(']') {
                    self.pos += 1;
                    return Some(Json::Arr(items));
                }
                loop {
                    self.skip_ws();
                    items.push(self.parse_value()?);
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        ']' => {
                            self.pos += 1;
                            return Some(Json::Arr(items));
                        }
                        _ => return None,
                    }
                }
            }
            '"' => self.parse_string(),
            't' => self.parse_lit("true", Json::Bool(true)),
            'f' => self.parse_lit("false", Json::Bool(false)),
            'n' => self.parse_lit("null", Json::Null),
            _ => self.parse_number(),
        }
    }

    fn parse_lit(&mut self, lit: &str, value: Json) -> Option<Json> {
        for expected in lit.chars() {
            if self.peek() != Some(expected) {
                return None;
            }
            self.pos += 1;
        }
        Some(value)
    }

    fn parse_string(&mut self) -> Option<Json> {
        if self.peek() != Some('"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let c = self.peek()?;
            self.pos += 1;
            match c {
                '"' => return Some(Json::Str(out)),
                '\\' => {
                    let esc = self.peek()?;
                    self.pos += 1;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000C}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let hi = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&hi) {
                                if self.peek() == Some('\\') {
                                    self.pos += 1;
                                    if self.peek() == Some('u') {
                                        self.pos += 1;
                                        let lo = self.parse_hex4()?;
                                        let c = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                                        out.push(char::from_u32(c)?);
                                        continue;
                                    }
                                    return None;
                                }
                                return None;
                            }
                            out.push(char::from_u32(hi)?);
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u32> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let c = self.peek()?;
            self.pos += 1;
            value = value * 16 + c.to_digit(16)?;
        }
        Some(value)
    }

    fn parse_number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let mut is_float = false;
        while let Some(c) = self.peek() {
            match c {
                '0'..='9' => self.pos += 1,
                '.' | 'e' | 'E' | '+' | '-' => {
                    is_float = true;
                    self.pos += 1;
                }
                _ => break,
            }
        }
        if self.pos == start {
            return None;
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if !is_float {
            if let Ok(v) = text.parse::<i64>() {
                return Some(Json::Int(v));
            }
        }
        text.parse::<f64>().ok().map(Json::Num)
    }
}

// ---------------------------------------------------------------------
// 日時パース（fromisoformat の代表形式）
// ---------------------------------------------------------------------

fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y_adj = if m <= 2 { y - 1 } else { y };
    let era = if y_adj >= 0 { y_adj } else { y_adj - 399 } / 400;
    let yoe = y_adj - era * 400;
    let mp = if m > 2 { m - 3 } else { m + 9 };
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

fn is_leap(y: i64) -> bool {
    (y % 4 == 0 && y % 100 != 0) || y % 400 == 0
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if is_leap(y) {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

/// ISO8601 を UNIX 秒（f64）にする。オフセット無しは UTC として扱う
/// （_welcomed_recently の Python 側の動き）。
fn parse_iso8601_f64(text: &str) -> Option<f64> {
    let text = text.replace('Z', "+00:00");
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let read_digits = |bytes: &[u8], i: &mut usize, max: usize| -> Option<(i64, usize)> {
        let mut value: i64 = 0;
        let mut count = 0usize;
        while *i < bytes.len() && bytes[*i].is_ascii_digit() && count < max {
            value = value * 10 + (bytes[*i] - b'0') as i64;
            *i += 1;
            count += 1;
        }
        if count == 0 {
            None
        } else {
            Some((value, count))
        }
    };
    let (year, yc) = read_digits(bytes, &mut i, 4)?;
    if yc != 4 || bytes.get(i) != Some(&b'-') {
        return None;
    }
    i += 1;
    let (month, mc) = read_digits(bytes, &mut i, 2)?;
    if mc != 2 || bytes.get(i) != Some(&b'-') {
        return None;
    }
    i += 1;
    let (day, dc) = read_digits(bytes, &mut i, 2)?;
    if dc != 2 || !(1..=12).contains(&month) || !(1..=days_in_month(year, month)).contains(&day) {
        return None;
    }
    let mut hour = 0i64;
    let mut minute = 0i64;
    let mut second = 0i64;
    let mut frac = 0.0f64;
    if i < bytes.len() {
        i += 1;
        let (h, hc) = read_digits(bytes, &mut i, 2)?;
        if hc != 2 || bytes.get(i) != Some(&b':') {
            return None;
        }
        i += 1;
        let (mi, mic) = read_digits(bytes, &mut i, 2)?;
        if mic != 2 {
            return None;
        }
        hour = h;
        minute = mi;
        if bytes.get(i) == Some(&b':') {
            i += 1;
            let (s, sc) = read_digits(bytes, &mut i, 2)?;
            if sc != 2 {
                return None;
            }
            second = s;
            if bytes.get(i) == Some(&b'.') || bytes.get(i) == Some(&b',') {
                i += 1;
                let start = i;
                while i < bytes.len() && bytes[i].is_ascii_digit() {
                    i += 1;
                }
                if i == start {
                    return None;
                }
                let digits: String = text[start..i].to_string();
                frac = format!("0.{digits}").parse::<f64>().ok()?;
            }
        }
        if hour > 23 || minute > 59 || second > 60 {
            return None;
        }
    }
    let mut offset = 0i64;
    if i < bytes.len() {
        let sign = match bytes[i] {
            b'+' => 1i64,
            b'-' => -1i64,
            _ => return None,
        };
        i += 1;
        let rest = &text[i..];
        let (oh, om, os_) = if let Some(colon) = rest.find(':') {
            let oh: i64 = rest[..colon].parse().ok()?;
            let tail = &rest[colon + 1..];
            let (om, os_) = if let Some(c2) = tail.find(':') {
                (
                    tail[..c2].parse::<i64>().ok()?,
                    tail[c2 + 1..].parse::<i64>().ok()?,
                )
            } else {
                (tail.parse::<i64>().ok()?, 0)
            };
            (oh, om, os_)
        } else if rest.len() == 4 {
            (
                rest[..2].parse::<i64>().ok()?,
                rest[2..].parse::<i64>().ok()?,
                0,
            )
        } else if rest.len() == 2 {
            (rest.parse::<i64>().ok()?, 0, 0)
        } else {
            return None;
        };
        offset = sign * (oh * 3600 + om * 60 + os_);
    }
    let days = days_from_civil(year, month, day);
    Some(days as f64 * 86400.0 + (hour * 3600 + minute * 60 + second) as f64 + frac - offset as f64)
}

// ---------------------------------------------------------------------
// 定数
// ---------------------------------------------------------------------

pub const EMBED_COLOR: u32 = 0x5865F2;
pub const FIELD_VALUE_LIMIT: usize = 1024;
pub const ONBOARDING_SECTION: &str = "onboarding";
pub const WELCOME_VERSION: i64 = 2;
/// WELCOME_RESEND_GUARD（10分）の秒数。
pub const WELCOME_RESEND_GUARD_SECONDS: f64 = 600.0;
pub const SITE_URL: &str = "https://agobot.app";
pub const SUPPORT_SERVER_URL: &str = "https://discord.gg/dCAQzJUaa9";
pub const HIDDEN_CHANNEL_NAME: &str = "___hidden___";
/// core/support/emojis.py の FAILED / SUCCESS。
pub const FAILED: &str = "<:failed:1490986584676368535>";
pub const SUCCESS: &str = "<:success:1490985168100659322>";

/// welcome:* ボタンのうち、ルートパネルを開くもの（ボタン名 -> (root, 案内用コマンド名)）。
pub const WELCOME_PANELS: [(&str, &str, &str); 4] = [
    ("game", "game", "/game"),
    ("music", "vc", "/vc"),
    ("help", "help", "/help"),
    ("support", "support", "/support"),
];

/// core/help/help/command_catalog.py の PERMISSION_LABELS。
pub fn permission_label(name: &str) -> &str {
    match name {
        "administrator" => "管理者",
        "manage_guild" => "サーバー管理",
        "manage_channels" => "チャンネルの管理",
        "manage_messages" => "メッセージの管理",
        "manage_roles" => "ロールの管理",
        "manage_webhooks" => "ウェブフックの管理",
        "moderate_members" => "メンバーをタイムアウト",
        "kick_members" => "メンバーをキック",
        "ban_members" => "メンバーをBAN",
        "view_channel" => "チャンネルを見る",
        "send_messages" => "メッセージの送信",
        "embed_links" => "埋め込みリンク",
        "attach_files" => "ファイルの添付",
        "add_reactions" => "リアクションの追加",
        "read_message_history" => "メッセージ履歴を読む",
        "connect" => "ボイスチャンネルに接続",
        "speak" => "ボイスチャンネルで発言",
        "owner" => "Bot の持ち主",
        "bot_admin" => "Bot の管理者",
        _ => name,
    }
}

// ---------------------------------------------------------------------
// チャンネル一覧テキストと送信先決定
// ---------------------------------------------------------------------

/// チャンネルメンションの列挙をフィールド上限に収まる形で返す。
pub fn channel_list_text(channel_ids: &[i64], limit: usize) -> String {
    if channel_ids.is_empty() {
        return "なし".to_string();
    }
    let mut shown: Vec<i64> = Vec::new();
    let mut best: Option<String> = None;
    for cid in channel_ids {
        shown.push(*cid);
        let remaining = channel_ids.len() - shown.len();
        let suffix = if remaining > 0 {
            format!(" …他{remaining}件")
        } else {
            String::new()
        };
        let candidate = format!(
            "{}{}",
            shown
                .iter()
                .map(|c| format!("<#{c}>"))
                .collect::<Vec<_>>()
                .join(" "),
            suffix
        );
        if candidate.chars().count() > limit {
            break;
        }
        best = Some(candidate);
    }
    best.unwrap_or_else(|| format!("{}件のチャンネル", channel_ids.len()))
}

/// 権限フラグ一式（対象チャンネルに対する Bot の権限）。
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Perms {
    pub view_channel: bool,
    pub send_messages: bool,
    pub embed_links: bool,
    pub manage_roles: bool,
    pub manage_channels: bool,
    pub manage_messages: bool,
    pub manage_webhooks: bool,
    pub add_reactions: bool,
    pub connect: bool,
    pub speak: bool,
}

impl Perms {
    pub fn get(&self, name: &str) -> bool {
        match name {
            "view_channel" => self.view_channel,
            "send_messages" => self.send_messages,
            "embed_links" => self.embed_links,
            "manage_roles" => self.manage_roles,
            "manage_channels" => self.manage_channels,
            "manage_messages" => self.manage_messages,
            "manage_webhooks" => self.manage_webhooks,
            "add_reactions" => self.add_reactions,
            "connect" => self.connect,
            "speak" => self.speak,
            _ => false,
        }
    }
}

/// チャンネルの部分モデル（名前は隠し判定用）。
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelInfo {
    pub id: i64,
    pub position: i64,
    pub name: Option<String>,
    pub perms: Perms,
}

/// core/channel_safety.py の is_hidden_channel。
pub fn is_hidden_channel(channel: &ChannelInfo) -> bool {
    channel.name.as_deref() == Some(HIDDEN_CHANNEL_NAME)
}

pub fn can_post(channel: Option<&ChannelInfo>, me_present: bool) -> bool {
    let channel = match channel {
        Some(c) if me_present => c,
        _ => return false,
    };
    if is_hidden_channel(channel) {
        return false;
    }
    channel.perms.view_channel && channel.perms.send_messages && channel.perms.embed_links
}

pub fn can_post_v2(channel: Option<&ChannelInfo>, me_present: bool) -> bool {
    let channel = match channel {
        Some(c) if me_present => c,
        _ => return false,
    };
    if is_hidden_channel(channel) {
        return false;
    }
    channel.perms.view_channel && channel.perms.send_messages
}

fn pick_channel(
    system_channel: Option<&ChannelInfo>,
    text_channels: &[ChannelInfo],
    me_present: bool,
    v2: bool,
) -> Option<i64> {
    let check = if v2 { can_post_v2 } else { can_post };
    if check(system_channel, me_present) {
        return system_channel.map(|c| c.id);
    }
    let mut sorted: Vec<&ChannelInfo> = text_channels.iter().collect();
    sorted.sort_by_key(|c| (c.position, c.id));
    for channel in sorted {
        if check(Some(channel), me_present) {
            return Some(channel.id);
        }
    }
    None
}

/// システムチャンネル → 上から順のテキストチャンネルのうち、Bot が
/// 書き込める最初のもの。なければ None。
pub fn pick_welcome_channel(
    system_channel: Option<&ChannelInfo>,
    text_channels: &[ChannelInfo],
    me_present: bool,
) -> Option<i64> {
    pick_channel(system_channel, text_channels, me_present, false)
}

pub fn pick_welcome_channel_v2(
    system_channel: Option<&ChannelInfo>,
    text_channels: &[ChannelInfo],
    me_present: bool,
) -> Option<i64> {
    pick_channel(system_channel, text_channels, me_present, true)
}

// ---------------------------------------------------------------------
// 導入メッセージの文面
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct WelcomeTexts {
    pub title: String,
    pub catchphrase: String,
    pub stats: String,
    pub body: String,
    pub missing_permissions: String,
    pub footer: String,
    /// (キー, ラベル) の並び: game/money/music/help/support/permissions/site/dashboard/support_server
    pub labels: Vec<(String, String)>,
    pub placeholder: String,
    /// (キー, 説明): ja/en/other
    pub locale_descriptions: Vec<(String, String)>,
}

impl WelcomeTexts {
    pub fn label(&self, key: &str) -> Option<&str> {
        self.labels
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    pub fn locale_description(&self, key: &str) -> Option<&str> {
        self.locale_descriptions
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }
}

/// _welcome_texts: 導入メッセージの確定文（ja / en の2版のみ）。
pub fn welcome_texts(locale: &str) -> WelcomeTexts {
    if normalize_locale(locale) == "en" {
        return WelcomeTexts {
            title: "## 👋 Thanks for adding {bot_name}!".to_string(),
            catchphrase: "One bot for everything you want to do.".to_string(),
            stats: "-# {commands} commands · {actions} features · {games} games".to_string(),
            body: "Just pick from buttons and panels — no setup required to start.\nReach your favorite features instantly with /quick, and manage server settings from the web dashboard too.".to_string(),
            missing_permissions: format!("-# {FAILED} Some permissions are missing. See \"Check permissions\" for details."),
            footer: format!("-# [Terms]({SITE_URL}/terms) ・ [Privacy]({SITE_URL}/privacy) ・ Run /help if you get stuck"),
            labels: [
                ("game", "Games"),
                ("money", "Money"),
                ("music", "Music"),
                ("help", "How to use"),
                ("support", "Server settings"),
                ("permissions", "Check permissions"),
                ("site", "Official site"),
                ("dashboard", "Web dashboard"),
                ("support_server", "Support server"),
            ]
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
            placeholder: "🌐 Language / 言語".to_string(),
            locale_descriptions: [
                ("ja", "Default (Japanese)"),
                ("en", "Some screens in English"),
                ("other", "Coming soon (shown in Japanese)"),
            ]
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect(),
        };
    }
    WelcomeTexts {
        title: "## 👋 {bot_name} を追加してくれてありがとう！".to_string(),
        catchphrase: "使いたいこと、全部このボットでいい。".to_string(),
        stats: "-# コマンド{commands}つ ・ 機能{actions} ・ ゲーム{games}種".to_string(),
        body: "操作はボタンとパネルで選ぶだけ。設定なしでも使い始められます。\nよく使う機能は /quick からすぐ呼び出せて、サーバーの設定は Webダッシュボードからもできます。".to_string(),
        missing_permissions: format!("-# {FAILED} 不足している権限があります。「権限チェック」で詳細が見られます"),
        footer: format!("-# [利用規約]({SITE_URL}/terms) ・ [プライバシーポリシー]({SITE_URL}/privacy) ・ 困ったときは /help"),
        labels: [
            ("game", "ゲーム"),
            ("money", "マネー"),
            ("music", "音楽"),
            ("help", "使い方"),
            ("support", "サーバー設定"),
            ("permissions", "権限チェック"),
            ("site", "公式サイト"),
            ("dashboard", "Webで設定"),
            ("support_server", "サポートサーバー"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect(),
        placeholder: "🌐 言語 / Language".to_string(),
        locale_descriptions: [
            ("ja", "標準"),
            ("en", "一部の表示が英語になります"),
            ("other", "準備中（表示は日本語）"),
        ]
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect(),
    }
}

/// ダッシュボードの URL（WelcomeView のリンク先）。
pub fn dashboard_url(guild_id: Option<i64>) -> String {
    match guild_id {
        Some(gid) => format!("{SITE_URL}/dashboard/{gid}"),
        None => format!("{SITE_URL}/dashboard"),
    }
}

/// 直近（WELCOME_RESEND_GUARD 以内）に送っていれば True（再送ガード）。
/// now は UNIX 秒。
pub fn welcomed_recently(onboarding: Option<&Json>, now: f64) -> bool {
    let raw = onboarding.and_then(|o| o.get("welcomed_at"));
    let text = match raw {
        Some(Json::Str(s)) => s,
        _ => return false,
    };
    let welcomed_at = match parse_iso8601_f64(text) {
        Some(v) => v,
        None => return false,
    };
    now - welcomed_at < WELCOME_RESEND_GUARD_SECONDS
}

// ---------------------------------------------------------------------
// 権限チェック
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Default)]
pub struct CheckResult {
    pub label: String,
    /// 不足権限（日本語ラベル済み）
    pub missing: Vec<String>,
    pub notes: Vec<String>,
    pub skipped: bool,
}

fn missing_names(perms: &Perms, names: &[&str]) -> Vec<String> {
    names
        .iter()
        .filter(|name| !perms.get(name))
        .map(|name| name.to_string())
        .collect()
}

fn channel_missing(channel: &ChannelInfo, names: &[&str]) -> Vec<String> {
    let mut missing = missing_names(&channel.perms, names);
    if is_hidden_channel(channel)
        && names.contains(&"view_channel")
        && !missing.iter().any(|m| m == "view_channel")
    {
        missing.push("view_channel".to_string());
    }
    missing
}

fn to_labels(names: Vec<String>) -> Vec<String> {
    names
        .iter()
        .map(|n| permission_label(n).to_string())
        .collect()
}

/// 認証まわりのチェック入力。
#[derive(Debug, Clone, PartialEq)]
pub struct AuthCheck {
    pub enabled: bool,
    /// 付けるロール（未設定なら None）
    pub role: Option<RoleCheck>,
    /// 自己紹介チャンネル（未設定/見つからないなら None）
    pub intro_channel: Option<ChannelInfo>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoleCheck {
    pub id: i64,
    pub position: i64,
    pub name: String,
    /// Bot の最上位ロールの (position, id)
    pub me_top_position: i64,
    pub me_top_id: i64,
}

/// check_permissions: 機能ごとに、Bot に足りない権限を調べる。
/// global_channels は解決済み（見つかったものだけ）のチャンネル列。
pub fn check_permissions(
    base_channel: &ChannelInfo,
    guild_perms: &Perms,
    auth: &AuthCheck,
    global_channels: &[ChannelInfo],
    mute_supported: bool,
) -> Vec<CheckResult> {
    let mut results = Vec::new();
    let mut add = |label: &str, missing: Vec<String>, notes: Vec<String>, skipped: bool| {
        results.push(CheckResult {
            label: label.to_string(),
            missing: to_labels(missing),
            notes,
            skipped,
        });
    };
    add(
        "基本（このチャンネル）",
        missing_names(
            &base_channel.perms,
            &["view_channel", "send_messages", "embed_links"],
        ),
        vec![],
        false,
    );
    // 認証
    if !auth.enabled {
        add(
            "認証",
            vec![],
            vec!["フォームは停止中です".to_string()],
            true,
        );
    } else if auth.role.is_none() {
        add(
            "認証",
            vec![],
            vec!["付けるロールが未設定です".to_string()],
            true,
        );
    } else {
        let role = auth.role.as_ref().unwrap();
        let mut missing = missing_names(guild_perms, &["manage_roles"]);
        let mut notes = Vec::new();
        if (role.position, role.id) >= (role.me_top_position, role.me_top_id) {
            notes.push(format!(
                "Bot のロールを「{}」より上に移動してください",
                role.name
            ));
        }
        match &auth.intro_channel {
            None => {
                notes.push("自己紹介チャンネルが未設定です（自己紹介は投稿されません）".to_string())
            }
            Some(intro) => {
                for name in channel_missing(intro, &["view_channel", "manage_webhooks"]) {
                    if !missing.contains(&name) {
                        missing.push(name);
                    }
                }
            }
        }
        add("認証", missing, notes, false);
    }
    // グローバルチャット
    if global_channels.is_empty() {
        add(
            "グローバルチャット",
            vec![],
            vec!["つないでいるチャンネルはありません".to_string()],
            true,
        );
    } else {
        let mut missing: Vec<String> = Vec::new();
        for channel in global_channels {
            for name in channel_missing(
                channel,
                &["view_channel", "manage_webhooks", "add_reactions"],
            ) {
                if !missing.contains(&name) {
                    missing.push(name);
                }
            }
        }
        add("グローバルチャット", missing, vec![], false);
    }
    // ミュート
    if mute_supported {
        add(
            "ミュート（/support）",
            missing_names(guild_perms, &["manage_roles", "manage_channels"]),
            vec![],
            false,
        );
    }
    add(
        "ボイス・音楽",
        missing_names(guild_perms, &["connect", "speak"]),
        vec![],
        false,
    );
    results
}

/// check_onboarding_permissions: 導入時点専用の軽量権限チェック。
pub fn check_onboarding_permissions(
    base_channel: &ChannelInfo,
    guild_perms: &Perms,
) -> Vec<CheckResult> {
    let entries: [(&str, Vec<String>); 6] = [
        (
            "基本（このチャンネル）",
            missing_names(&base_channel.perms, &["view_channel", "send_messages"]),
        ),
        (
            "メッセージの管理（削除ログ・自動翻訳）",
            missing_names(guild_perms, &["manage_messages"]),
        ),
        (
            "ウェブフックの管理（グローバルチャット・自動翻訳）",
            missing_names(guild_perms, &["manage_webhooks"]),
        ),
        (
            "ロールの管理（認証・ミュート・ロールショップ）",
            missing_names(guild_perms, &["manage_roles"]),
        ),
        (
            "チャンネルの管理",
            missing_names(guild_perms, &["manage_channels"]),
        ),
        (
            "ボイス・音楽",
            missing_names(guild_perms, &["connect", "speak"]),
        ),
    ];
    entries
        .into_iter()
        .map(|(label, missing)| CheckResult {
            label: label.to_string(),
            missing: to_labels(missing),
            notes: vec![],
            skipped: false,
        })
        .collect()
}

pub fn has_missing_permissions(results: &[CheckResult]) -> bool {
    results.iter().any(|r| !r.missing.is_empty())
}

pub fn format_permission_report(results: &[CheckResult]) -> String {
    let mut lines = Vec::new();
    for r in results {
        if r.skipped {
            lines.push(format!(
                "➖ **{}**: 確認していません（{}）",
                r.label,
                r.notes.join("・")
            ));
        } else if !r.missing.is_empty() || !r.notes.is_empty() {
            let mut parts: Vec<String> = Vec::new();
            if !r.missing.is_empty() {
                parts.push(format!("足りない権限: {}", r.missing.join("、")));
            }
            parts.extend(r.notes.iter().cloned());
            lines.push(format!("{FAILED} **{}**: {}", r.label, parts.join(" / ")));
        } else {
            lines.push(format!("{SUCCESS} **{}**: OK", r.label));
        }
    }
    lines.join("\n")
}

pub fn format_onboarding_report(results: &[CheckResult]) -> String {
    format!(
        "{}\n\n足りない権限は「サーバー設定 → ロール」で Bot のロールに付けてください",
        format_permission_report(results)
    )
}

// ---------------------------------------------------------------------
// テスト（期待値は Python 原本を AST 抽出して実行したオラクル）
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn j(text: &str) -> Json {
        parse_json(text).unwrap()
    }

    fn perms(view: bool, send: bool, embed: bool) -> Perms {
        Perms {
            view_channel: view,
            send_messages: send,
            embed_links: embed,
            ..Default::default()
        }
    }

    fn channel(id: i64, position: i64, p: Perms) -> ChannelInfo {
        ChannelInfo {
            id,
            position,
            name: Some("ch".into()),
            perms: p,
        }
    }

    #[test]
    fn channel_list_cases() {
        assert_eq!(channel_list_text(&[], 1024), "なし");
        assert_eq!(channel_list_text(&[123], 1024), "<#123>");
        let ids: Vec<i64> = (1..30).collect();
        let text = channel_list_text(&ids, 1024);
        assert_eq!(text.chars().count(), 164);
        assert!(text.ends_with("<#29>"));
        assert_eq!(channel_list_text(&[1, 2, 3], 20), "<#1> <#2> <#3>");
        assert_eq!(
            channel_list_text(&[123456789012345678], 10),
            "1件のチャンネル"
        );
    }

    #[test]
    fn pick_channel_cases() {
        let sys = channel(9, 0, perms(false, false, false));
        let t1 = channel(3, 2, perms(true, true, true));
        let t2 = channel(2, 1, perms(true, true, true));
        let t3 = channel(4, 0, perms(true, true, false));
        let channels = [t1, t2, t3];
        // position 順で t3 は embed 不可なので t2
        assert_eq!(pick_welcome_channel(Some(&sys), &channels, true), Some(2));
        // V2 は embed 不要なので t3
        assert_eq!(
            pick_welcome_channel_v2(Some(&sys), &channels, true),
            Some(4)
        );
        let sys_ok = channel(9, 0, perms(true, true, true));
        assert_eq!(
            pick_welcome_channel(Some(&sys_ok), &channels, true),
            Some(9)
        );
        assert_eq!(pick_welcome_channel(None, &[], true), None);
        assert_eq!(pick_welcome_channel(Some(&sys_ok), &channels, false), None);
        assert!(!can_post(
            Some(&channel(1, 0, perms(true, true, false))),
            true
        ));
        assert!(can_post_v2(
            Some(&channel(1, 0, perms(true, true, false))),
            true
        ));
    }

    #[test]
    fn welcome_texts_cases() {
        let en = welcome_texts("en-US");
        assert_eq!(en.title, "## 👋 Thanks for adding {bot_name}!");
        assert_eq!(en.label("game"), Some("Games"));
        assert_eq!(
            en.locale_description("other"),
            Some("Coming soon (shown in Japanese)")
        );
        let ja = welcome_texts("fr");
        assert_eq!(ja.title, "## 👋 {bot_name} を追加してくれてありがとう！");
        assert_eq!(ja.label("dashboard"), Some("Webで設定"));
        assert_eq!(dashboard_url(Some(42)), "https://agobot.app/dashboard/42");
        assert_eq!(dashboard_url(None), "https://agobot.app/dashboard");
    }

    #[test]
    fn welcomed_recently_cases() {
        // 2026-06-01T12:00:00Z = 1780315200
        let now = 1780315200.0;
        assert!(welcomed_recently(
            Some(&j(r#"{"welcomed_at": "2026-06-01T11:55:00+00:00"}"#)),
            now
        ));
        assert!(!welcomed_recently(
            Some(&j(r#"{"welcomed_at": "2026-06-01T11:49:59+00:00"}"#)),
            now
        ));
        // ちょうど10分前はガード外（< 判定）
        assert!(!welcomed_recently(
            Some(&j(r#"{"welcomed_at": "2026-06-01T11:50:00+00:00"}"#)),
            now
        ));
        // オフセット無しは UTC 扱い
        assert!(welcomed_recently(
            Some(&j(r#"{"welcomed_at": "2026-06-01T11:55:00"}"#)),
            now
        ));
        assert!(!welcomed_recently(
            Some(&j(r#"{"welcomed_at": "garbage"}"#)),
            now
        ));
        assert!(!welcomed_recently(Some(&j("{}")), now));
        assert!(!welcomed_recently(Some(&j(r#"{"welcomed_at": 123}"#)), now));
        assert!(!welcomed_recently(None, now));
    }

    #[test]
    fn check_permissions_min() {
        let base = channel(1, 0, perms(true, true, false));
        let guild_perms = Perms {
            manage_roles: true,
            ..Default::default()
        };
        let auth = AuthCheck {
            enabled: true,
            role: None,
            intro_channel: None,
        };
        let results = check_permissions(&base, &guild_perms, &auth, &[], true);
        assert_eq!(results.len(), 5);
        assert_eq!(results[0].missing, ["埋め込みリンク"]);
        assert!(results[1].skipped);
        assert_eq!(results[1].notes, ["付けるロールが未設定です"]);
        assert!(results[2].skipped);
        assert_eq!(results[3].missing, ["チャンネルの管理"]);
        assert_eq!(
            results[4].missing,
            ["ボイスチャンネルに接続", "ボイスチャンネルで発言"]
        );
        let report = format_permission_report(&results);
        assert!(report.contains(&format!(
            "{FAILED} **基本（このチャンネル）**: 足りない権限: 埋め込みリンク"
        )));
        assert!(report.contains("➖ **認証**: 確認していません（付けるロールが未設定です）"));
        assert!(has_missing_permissions(&results));
    }

    #[test]
    fn check_permissions_full() {
        let base = channel(1, 0, perms(true, true, false));
        let guild_perms = Perms::default();
        let intro = channel(50, 0, perms(true, false, false));
        let gc = channel(
            60,
            0,
            Perms {
                view_channel: true,
                manage_webhooks: true,
                ..Default::default()
            },
        );
        let auth = AuthCheck {
            enabled: true,
            role: Some(RoleCheck {
                id: 77,
                position: 5,
                name: "認証済み".into(),
                me_top_position: 10,
                me_top_id: 2000,
            }),
            intro_channel: Some(intro),
        };
        let results = check_permissions(&base, &guild_perms, &auth, &[gc], true);
        assert_eq!(results[1].missing, ["ロールの管理", "ウェブフックの管理"]);
        assert_eq!(results[2].missing, ["リアクションの追加"]);
        assert_eq!(results[3].missing, ["ロールの管理", "チャンネルの管理"]);
        // 認証が停止中なら skipped
        let auth_off = AuthCheck {
            enabled: false,
            role: None,
            intro_channel: None,
        };
        let results = check_permissions(&base, &guild_perms, &auth_off, &[], true);
        assert!(results[1].skipped);
        assert_eq!(results[1].notes, ["フォームは停止中です"]);
        // 隠しチャンネルは view_channel が常に不足扱い
        let hidden = ChannelInfo {
            id: 70,
            position: 0,
            name: Some("___hidden___".into()),
            perms: Perms {
                view_channel: true,
                manage_webhooks: true,
                add_reactions: true,
                ..Default::default()
            },
        };
        let results = check_permissions(&base, &guild_perms, &auth_off, &[hidden], true);
        assert_eq!(results[2].missing, ["チャンネルを見る"]);
    }

    #[test]
    fn onboarding_cases() {
        let base = channel(1, 0, perms(true, true, false));
        let guild_perms = Perms::default();
        let results = check_onboarding_permissions(&base, &guild_perms);
        assert_eq!(results.len(), 6);
        assert!(results[0].missing.is_empty());
        assert_eq!(results[1].missing, ["メッセージの管理"]);
        assert_eq!(results[5].label, "ボイス・音楽");
        let report = format_onboarding_report(&results);
        assert!(report
            .ends_with("足りない権限は「サーバー設定 → ロール」で Bot のロールに付けてください"));
    }
}
