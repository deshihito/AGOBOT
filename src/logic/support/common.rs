//! サポート機能の共通基盤（定数・設定取得・共通ヘルパー）の純粋ロジック。
//! 元: core/support/common.py
//!
//! 対象外: Discord 配線（edit_interaction_message / report_callback_error /
//! Embed 生成そのもの）。vc_log_embed は表示データ（タイトル・説明・色・
//! 著者）の組み立てまでを移植した。
//!
//! Python 版との差分:
//! - 設定取得の store は「セクションの生 dict（Json）」を引数で受ける形に
//!   分離した（guild_settings ストアの実読み込みは配線側）。
//! - 文字列の strip は Rust の trim で代用（Python の strip が落とす
//!   \x1c-\x1f 等は対象外）。
//! - py_str のコンテナ表記は Python の repr ではなく JSON 形式。

// ---------------------------------------------------------------------
// 最小限の JSON 値とパーサ（設定 dict の解釈用）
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

    fn parse_value(&mut self) -> Option<Json> {
        match *self.chars.get(self.pos)? {
            '{' => {
                self.pos += 1;
                let mut pairs = Vec::new();
                self.skip_ws();
                if self.chars.get(self.pos) == Some(&'}') {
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
                    if self.chars.get(self.pos) != Some(&':') {
                        return None;
                    }
                    self.pos += 1;
                    self.skip_ws();
                    let value = self.parse_value()?;
                    pairs.push((key, value));
                    self.skip_ws();
                    match self.chars.get(self.pos) {
                        Some(',') => self.pos += 1,
                        Some('}') => {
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
                if self.chars.get(self.pos) == Some(&']') {
                    self.pos += 1;
                    return Some(Json::Arr(items));
                }
                loop {
                    self.skip_ws();
                    items.push(self.parse_value()?);
                    self.skip_ws();
                    match self.chars.get(self.pos) {
                        Some(',') => self.pos += 1,
                        Some(']') => {
                            self.pos += 1;
                            return Some(Json::Arr(items));
                        }
                        _ => return None,
                    }
                }
            }
            '"' => {
                let mut out = String::new();
                self.pos += 1;
                loop {
                    let c = *self.chars.get(self.pos)?;
                    self.pos += 1;
                    match c {
                        '"' => return Some(Json::Str(out)),
                        '\\' => {
                            let e = *self.chars.get(self.pos)?;
                            self.pos += 1;
                            match e {
                                '"' => out.push('"'),
                                '\\' => out.push('\\'),
                                '/' => out.push('/'),
                                'b' => out.push('\u{8}'),
                                'f' => out.push('\u{c}'),
                                'n' => out.push('\n'),
                                'r' => out.push('\r'),
                                't' => out.push('\t'),
                                'u' => {
                                    let hex: String =
                                        self.chars.iter().skip(self.pos).take(4).collect();
                                    self.pos += 4;
                                    let code = u32::from_str_radix(&hex, 16).ok()?;
                                    out.push(char::from_u32(code)?);
                                }
                                _ => return None,
                            }
                        }
                        _ => out.push(c),
                    }
                }
            }
            't' => {
                if self.chars[self.pos..].starts_with(&['t', 'r', 'u', 'e']) {
                    self.pos += 4;
                    Some(Json::Bool(true))
                } else {
                    None
                }
            }
            'f' => {
                if self.chars[self.pos..].starts_with(&['f', 'a', 'l', 's', 'e']) {
                    self.pos += 5;
                    Some(Json::Bool(false))
                } else {
                    None
                }
            }
            'n' => {
                if self.chars[self.pos..].starts_with(&['n', 'u', 'l', 'l']) {
                    self.pos += 4;
                    Some(Json::Null)
                } else {
                    None
                }
            }
            _ => {
                let start = self.pos;
                while self.pos < self.chars.len()
                    && matches!(
                        self.chars[self.pos],
                        '0'..='9' | '-' | '+' | '.' | 'e' | 'E'
                    )
                {
                    self.pos += 1;
                }
                if start == self.pos {
                    return None;
                }
                let text: String = self.chars[start..self.pos].iter().collect();
                if !text.contains(['.', 'e', 'E']) {
                    if let Ok(n) = text.parse::<i64>() {
                        return Some(Json::Int(n));
                    }
                }
                text.parse::<f64>().ok().map(Json::Num)
            }
        }
    }
}

/// Python の str(value)（スカラーのみ厳密。コンテナは JSON 形式で近似）。
pub fn py_str(value: &Json) -> String {
    match value {
        Json::Null => "None".to_string(),
        Json::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        Json::Int(n) => n.to_string(),
        Json::Num(n) => py_float_str(*n),
        Json::Str(s) => s.clone(),
        Json::Arr(_) | Json::Obj(_) => dump_json(value),
    }
}

/// Python の str(float) の近似（通常の範囲では一致する）。
pub fn py_float_str(value: f64) -> String {
    if value.is_nan() {
        return "nan".to_string();
    }
    if value.is_infinite() {
        return if value > 0.0 { "inf" } else { "-inf" }.to_string();
    }
    if value == value.trunc() && value.abs() < 1e16 {
        return format!("{value:.1}");
    }
    format!("{value}")
}

/// JSON を Python の json.dumps(ensure_ascii=False) 形式（", " / ": " 区切り）で出す。
pub fn dump_json(value: &Json) -> String {
    let mut out = String::new();
    dump_into(value, &mut out);
    out
}

fn dump_into(value: &Json, out: &mut String) {
    match value {
        Json::Null => out.push_str("null"),
        Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
        Json::Int(n) => out.push_str(&n.to_string()),
        Json::Num(n) => {
            if n.fract() == 0.0 && n.abs() < 1e15 {
                out.push_str(&format!("{n:.1}"));
            } else {
                out.push_str(&format!("{n}"));
            }
        }
        Json::Str(s) => dump_json_string(s, out),
        Json::Arr(items) => {
            out.push('[');
            for (i, item) in items.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dump_into(item, out);
            }
            out.push(']');
        }
        Json::Obj(pairs) => {
            out.push('{');
            for (i, (k, v)) in pairs.iter().enumerate() {
                if i > 0 {
                    out.push_str(", ");
                }
                dump_json_string(k, out);
                out.push_str(": ");
                dump_into(v, out);
            }
            out.push('}');
        }
    }
}

fn dump_json_string(s: &str, out: &mut String) {
    out.push('"');
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{8}' => out.push_str("\\b"),
            '\u{c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

/// Python の `int(str)` の部分再現（前後の空白・符号・アンダースコア区切り対応。
/// Unicode 数字と任意精度は対象外で、i64 に収まらない場合は None）。
pub fn py_parse_int(text: &str) -> Option<i64> {
    let trimmed = text.trim();
    let (sign, digits) = match trimmed.strip_prefix('-') {
        Some(rest) => (-1i64, rest),
        None => (1i64, trimmed.strip_prefix('+').unwrap_or(trimmed)),
    };
    if digits.is_empty() {
        return None;
    }
    // アンダースコアは数字と数字の間にだけ置ける。
    let mut cleaned = String::new();
    let chars: Vec<char> = digits.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == '_' {
            let prev_ok = i > 0 && chars[i - 1].is_ascii_digit();
            let next_ok = i + 1 < chars.len() && chars[i + 1].is_ascii_digit();
            if !prev_ok || !next_ok {
                return None;
            }
        } else if c.is_ascii_digit() {
            cleaned.push(*c);
        } else {
            return None;
        }
    }
    if cleaned.is_empty() {
        return None;
    }
    cleaned.parse::<i64>().ok().map(|n| n * sign)
}

/// Python の _support_int: bool でない int だけを通す。
fn support_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    }
}

/// 文字数を数える（Python の len はコードポイント数）。
fn char_len(text: &str) -> usize {
    text.chars().count()
}

/// 先頭から n 文字を取る（Python のスライス）。
fn take_chars(text: &str, n: usize) -> String {
    text.chars().take(n).collect()
}

// ---------------------------------------------------------------------
// セクション名・定数
// ---------------------------------------------------------------------

pub const THINKING_SECTION: &str = "thinking_reaction";
pub const BINJOU_SECTION: &str = "binjou";
pub const VC_LOG_SECTION: &str = "vc_log";
pub const MESSAGE_LOG_SECTION: &str = "message_log";
pub const MODERATION_LOG_SECTION: &str = "moderation_log";
pub const STICKY_SECTION: &str = "sticky";
pub const AUTH_SECTION: &str = "auth";
pub const ROLE_PANEL_SECTION: &str = "role_panel";
pub const HONEYPOT_SECTION: &str = "honeypot";
pub const AUTO_REACT_SECTION: &str = "auto_react";
pub const COMMENTGACHA_SECTION: &str = "commentgacha";
pub const VOICE_TRIGGER_SETTINGS_SECTION: &str = "voice_trigger";

pub const AUTH_MODE_SIMPLE: &str = "simple";
pub const AUTH_MODE_FORM: &str = "form";
pub const AUTH_MAX_QUESTIONS: usize = 5;
pub const ROLE_PANEL_MAX_ROLES: usize = 25;

/// binjou の thinking はアプリ絵文字ではなく通常の 🤔 を使う。
pub const THINKING_EMOJI_NAME: &str = "🤔";

/// BINJOU_DEFAULTS。
pub const BINJOU_DEFAULTS: &[(&str, bool)] = &[("thinking", true), ("thumbsup", true)];

/// サポートアクションの正リスト（名前, 値）。原本 SUPPORT_ACTIONS と同順。
pub const SUPPORT_ACTIONS: &[(&str, &str)] = &[
    ("Muted", "muted"),
    ("Muted設定", "muted_settings"),
    ("匿名つぶやきパネル", "whisper"),
    ("Stickyパネル", "sticky"),
    ("メッセージ削除", "clear"),
    ("一括ロール付与・剥奪", "role_bulk"),
    ("DISBOARD", "bumprta_bump"),
    ("ディス速", "bumprta_up"),
    ("鯖ちゃんねる", "bumprta_vote"),
    ("TakasumiBOT", "bumprta_takasumi"),
    ("Dicoall", "bumprta_dicoall"),
    ("Discord Cafe", "bumprta_dcafe"),
    ("SharkBot", "bumprta_sharkbot"),
    ("DiscordServers.io", "bumprta_dsio"),
    ("DISCOM", "bumprta_discom"),
    ("boardNotify設定（共通）", "bumprta_settings"),
    ("絵文字便乗設定（binjou）", "binjou"),
    ("カスタム便乗ルール", "binjou_custom"),
    ("抽選（giveaway）", "giveaway"),
    ("VC入退室履歴", "vc_log"),
    ("メッセージ編集履歴", "message_log"),
    ("モデレート履歴（TO/KICK/BAN）", "moderation_log"),
    ("ハニーポット", "honeypot"),
    ("チケットツール", "ticket"),
    ("チケット種別", "ticket_types"),
    ("チケット記録（トランスクリプト）", "ticket_transcript"),
    ("チケット担当アサイン", "ticket_assign"),
    ("認証パネル作成", "auth_panel"),
    ("認証フォーム質問編集", "auth_questions"),
    ("ロールパネル作成", "role_panel"),
    ("言語設定", "language"),
    ("グローバルチャット", "globalchat"),
    ("グローバルチャット モデレーション", "globalchat_mod"),
    ("WORLD BOX連携", "worldbox_link"),
    ("Auto react設定", "auto_react"),
    ("コメントガチャ", "commentgacha"),
    ("YouTube通知", "sns_youtube"),
    ("X通知", "sns_x"),
    ("GitHub通知", "sns_github"),
    ("RSS通知", "sns_rss"),
    ("YouTubeライブ通知", "sns_youtube_live"),
    ("地震情報", "earthquake"),
    ("ニュース通知", "news_notify"),
    ("Quest通知（Discord Orbs）", "quest_notify"),
    ("Quest手動投稿", "quest_manual"),
    ("レベルアップ通知（EXP）", "levelup_notify"),
    ("レベルアップカードテーマ", "levelup_card_theme"),
    ("参加・退出メッセージ", "assist_welcome"),
    ("退出メッセージ", "assist_goodbye"),
    ("自動ロール", "assist_autorole"),
    ("Starboard", "assist_starboard"),
    ("レベル報酬", "assist_leveling"),
    ("一時VC", "assist_tempvoice"),
    ("一時VC操作パネル", "tempvoice_panel"),
    ("提案箱", "assist_suggestions"),
    ("AutoMod", "assist_automod"),
    ("投票", "assist_polls"),
    ("サーバーログ", "assist_serverlog"),
    ("自動スレッド", "assist_autothread"),
    ("サーバースタッツ", "assist_stats"),
    ("埋め込みビルダー", "assist_embed"),
    ("埋め込みテンプレート管理", "assist_embed_templates"),
    ("Webhookビルダー", "assist_webhook"),
    ("タイマー告知", "assist_timed"),
    ("一回限りリマインダー", "assist_reminder"),
    ("警告", "assist_warnings"),
    ("警告エスカレーション", "assist_warning_escalation"),
    ("招待トラッカー", "assist_invites"),
    ("自動リアクション", "assist_autoreact"),
    ("イベント", "assist_events"),
    ("公式イベント連携", "assist_events_link"),
    ("リアクションロール", "assist_reactionroles"),
    ("ロール復元", "assist_stickyroles"),
    ("カスタム返信", "assist_customreplies"),
    ("常駐しりとり", "assist_shiritori_resident"),
    ("Luna AI", "assist_luna_ai"),
    ("応募フォーム", "assist_applications"),
    ("応募審査", "assist_application_review"),
    ("音声トリガーのサーバー設定", "voice_trigger"),
    ("VC参加時の自動開始", "vc_auto_start"),
    ("BOT fixer", "bot_fixer"),
    ("他ボット制限（BOT fixer）", "bot_fixer_bots"),
    ("コマンドレート制限（BOT fixer）", "bot_fixer_rates"),
    ("即抜けRTA設定", "sokunuke_settings"),
    ("人物分析", "person_analysis"),
    ("サーバー分析", "server_analytics"),
];

/// ジャンル定義（id, ラベル, 説明）。原本 SUPPORT_GENRES（dict の挿入順）。
pub const SUPPORT_GENRES: &[(&str, &str, &str)] = &[
    ("moderation", "モデレーション", ""),
    ("roles", "ロール・認証", ""),
    ("logs", "履歴・ログ", ""),
    ("automation", "自動化", ""),
    ("notices", "通知", ""),
    ("boardnotify", "boardNotify", ""),
    ("sns", "SNS通知", ""),
    ("analysis", "分析", ""),
];

/// 旧ジャンル名 → 現行ジャンル名。原本 SUPPORT_GENRE_ALIASES。
pub const SUPPORT_GENRE_ALIASES: &[(&str, &str)] = &[
    ("server", "roles"),
    ("notify", "automation"),
    ("bumprta", "boardnotify"),
    ("sokunuke", "boardnotify"),
    ("rta", "boardnotify"),
    ("language", "automation"),
    ("event", "moderation"),
    ("assist", "automation"),
];

/// ジャンル別アクション（ラベル, 値）。原本 SUPPORT_ACTIONS_BY_GENRE と同順。
pub const SUPPORT_ACTIONS_BY_GENRE: &[(&str, &[(&str, &str)])] = &[
    (
        "moderation",
        &[
            ("Muted", "muted"),
            ("Muted設定", "muted_settings"),
            ("匿名つぶやきパネル", "whisper"),
            ("Stickyパネル", "sticky"),
            ("メッセージ削除", "clear"),
            ("ハニーポット", "honeypot"),
            ("チケットツール", "ticket"),
            ("チケット種別", "ticket_types"),
            ("チケット記録（トランスクリプト）", "ticket_transcript"),
            ("チケット担当アサイン", "ticket_assign"),
            ("抽選（giveaway）", "giveaway"),
            ("BOT fixer", "bot_fixer"),
            ("他ボット制限（BOT fixer）", "bot_fixer_bots"),
            ("コマンドレート制限（BOT fixer）", "bot_fixer_rates"),
            ("AutoMod", "assist_automod"),
            ("警告", "assist_warnings"),
            ("応募フォーム", "assist_applications"),
        ],
    ),
    (
        "roles",
        &[
            ("一括ロール付与・剥奪", "role_bulk"),
            ("認証パネル作成", "auth_panel"),
            ("認証フォーム質問編集", "auth_questions"),
            ("ロールパネル作成", "role_panel"),
            ("自動ロール", "assist_autorole"),
            ("レベル報酬", "assist_leveling"),
            ("リアクションロール", "assist_reactionroles"),
            ("ロール復元", "assist_stickyroles"),
        ],
    ),
    (
        "logs",
        &[
            ("VC入退室履歴", "vc_log"),
            ("メッセージ編集履歴", "message_log"),
            ("モデレート履歴（TO/KICK/BAN）", "moderation_log"),
            ("サーバーログ", "assist_serverlog"),
            ("招待トラッカー", "assist_invites"),
        ],
    ),
    (
        "automation",
        &[
            ("参加・退出メッセージ", "assist_welcome"),
            ("退出メッセージ", "assist_goodbye"),
            ("Starboard", "assist_starboard"),
            ("一時VC", "assist_tempvoice"),
            ("一時VC操作パネル", "tempvoice_panel"),
            ("提案箱", "assist_suggestions"),
            ("投票", "assist_polls"),
            ("自動スレッド", "assist_autothread"),
            ("サーバースタッツ", "assist_stats"),
            ("埋め込みビルダー", "assist_embed"),
            ("埋め込みテンプレート管理", "assist_embed_templates"),
            ("Webhookビルダー", "assist_webhook"),
            ("タイマー告知", "assist_timed"),
            ("一回限りリマインダー", "assist_reminder"),
            ("自動リアクション", "assist_autoreact"),
            ("コメントガチャ", "commentgacha"),
            ("イベント", "assist_events"),
            ("公式イベント連携", "assist_events_link"),
            ("カスタム返信", "assist_customreplies"),
            ("常駐しりとり", "assist_shiritori_resident"),
            ("Luna AI", "assist_luna_ai"),
            ("警告エスカレーション", "assist_warning_escalation"),
            ("応募審査", "assist_application_review"),
        ],
    ),
    (
        "notices",
        &[
            ("絵文字便乗設定（binjou）", "binjou"),
            ("カスタム便乗ルール", "binjou_custom"),
            ("Auto react設定", "auto_react"),
            ("レベルアップ通知（EXP）", "levelup_notify"),
            ("レベルアップカードテーマ", "levelup_card_theme"),
            ("音声トリガーのサーバー設定", "voice_trigger"),
            ("Quest通知（Discord Orbs）", "quest_notify"),
            ("Quest手動投稿", "quest_manual"),
            ("地震情報", "earthquake"),
            ("ニュース通知", "news_notify"),
            ("言語設定", "language"),
            ("グローバルチャット", "globalchat"),
            ("グローバルチャット モデレーション", "globalchat_mod"),
            ("WORLD BOX連携", "worldbox_link"),
            ("VC参加時の自動開始", "vc_auto_start"),
        ],
    ),
    (
        "boardnotify",
        &[
            ("DISBOARD", "bumprta_bump"),
            ("ディス速", "bumprta_up"),
            ("鯖ちゃんねる", "bumprta_vote"),
            ("TakasumiBOT", "bumprta_takasumi"),
            ("Dicoall", "bumprta_dicoall"),
            ("Discord Cafe", "bumprta_dcafe"),
            ("SharkBot", "bumprta_sharkbot"),
            ("DiscordServers.io", "bumprta_dsio"),
            ("DISCOM", "bumprta_discom"),
            ("boardNotify設定（共通）", "bumprta_settings"),
            ("即抜けRTA設定", "sokunuke_settings"),
        ],
    ),
    (
        "sns",
        &[
            ("YouTube通知", "sns_youtube"),
            ("X通知", "sns_x"),
            ("GitHub通知", "sns_github"),
            ("RSS通知", "sns_rss"),
            ("YouTubeライブ通知", "sns_youtube_live"),
        ],
    ),
    (
        "analysis",
        &[
            ("人物分析", "person_analysis"),
            ("サーバー分析", "server_analytics"),
        ],
    ),
];

/// ジャンル id から (ラベル, 説明) を引く。
pub fn support_genre(genre: &str) -> Option<(&'static str, &'static str)> {
    SUPPORT_GENRES
        .iter()
        .find(|(id, _, _)| *id == genre)
        .map(|(_, label, description)| (*label, *description))
}

/// ジャンルのアクション一覧（ラベル, 値）。
pub fn support_actions_by_genre(genre: &str) -> Option<&'static [(&'static str, &'static str)]> {
    SUPPORT_ACTIONS_BY_GENRE
        .iter()
        .find(|(id, _)| *id == genre)
        .map(|(_, items)| *items)
}

/// 旧ジャンル名を現行ジャンル名へ解決する（エイリアスに無ければそのまま）。
pub fn resolve_support_genre(genre: &str) -> &str {
    SUPPORT_GENRE_ALIASES
        .iter()
        .find(|(from, _)| *from == genre)
        .map(|(_, to)| *to)
        .unwrap_or(genre)
}

/// アクション値が属する現行ジャンル（旧ショートカットの再導出用）。
pub fn support_genre_for_action(value: &str) -> Option<&'static str> {
    for (genre, items) in SUPPORT_ACTIONS_BY_GENRE {
        if items.iter().any(|(_, v)| *v == value) {
            return Some(genre);
        }
    }
    None
}

/// アクション値から (ラベル, 値) を引く（無ければ None）。
pub fn support_action(value: &str) -> Option<(&'static str, &'static str)> {
    SUPPORT_ACTIONS.iter().find(|(_, v)| *v == value).copied()
}

// ---------------------------------------------------------------------
// 認証フォーム
// ---------------------------------------------------------------------

/// 認証フォームの質問（掃除済み）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthQuestion {
    pub label: String,
    pub placeholder: String,
    pub max_length: i64,
    pub style: String,
    pub required: bool,
}

/// AUTH_DEFAULT_QUESTIONS。
pub fn auth_default_questions() -> Vec<AuthQuestion> {
    vec![AuthQuestion {
        label: "あだ名はなんですか？(20文字以内)".to_string(),
        placeholder: "20文字以内で入力".to_string(),
        max_length: 20,
        style: "short".to_string(),
        required: true,
    }]
}

/// 保存値から質問リストを掃除する（Python 版 normalize_auth_questions）。
pub fn normalize_auth_questions(value: &Json) -> Vec<AuthQuestion> {
    let items = match value {
        Json::Arr(items) => items,
        _ => return Vec::new(),
    };
    let mut result = Vec::new();
    for item in items.iter().take(AUTH_MAX_QUESTIONS) {
        let obj = match item {
            Json::Obj(_) => item,
            _ => continue,
        };
        let label = match obj.get("label") {
            Some(v) if v.truthy() => py_str(v),
            _ => String::new(),
        };
        let label = label.trim().to_string();
        if label.is_empty() {
            continue;
        }
        let placeholder = match obj.get("placeholder") {
            Some(v) if v.truthy() => py_str(v),
            _ => String::new(),
        };
        let placeholder = placeholder.trim().to_string();
        let mut max_length = support_int(obj.get("max_length")).unwrap_or(0);
        if max_length == 0 {
            max_length = 200;
        }
        max_length = max_length.clamp(1, 1000);
        let style_raw = match obj.get("style") {
            Some(v) if v.truthy() => py_str(v),
            _ => "short".to_string(),
        };
        let style_raw = style_raw.trim().to_lowercase();
        let style = if ["paragraph", "long", "長い"].contains(&style_raw.as_str()) {
            "paragraph"
        } else {
            "short"
        };
        let required = match obj.get("required") {
            None => true,
            Some(Json::Bool(b)) => *b,
            Some(_) => true,
        };
        result.push(AuthQuestion {
            label: take_chars(&label, 45),
            placeholder: take_chars(&placeholder, 100),
            max_length,
            style: style.to_string(),
            required,
        });
    }
    result
}

/// 認証パネル設定（掃除済み）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuthSettings {
    pub enabled: bool,
    pub mode: String,
    pub role_id: Option<i64>,
    pub intro_channel_id: Option<i64>,
    pub panel_channel_id: Option<i64>,
    pub questions: Vec<AuthQuestion>,
}

/// 生 dict（store のセクション）から認証設定を読む。
pub fn get_auth_settings(raw: Option<&Json>) -> AuthSettings {
    let raw = match raw {
        Some(obj @ Json::Obj(_)) => Some(obj),
        _ => None,
    };
    let get = |key: &str| raw.and_then(|obj| obj.get(key));
    let enabled = match get("enabled") {
        Some(Json::Bool(b)) => *b,
        _ => true,
    };
    let mode = match get("mode") {
        Some(Json::Str(s)) if s == AUTH_MODE_SIMPLE || s == AUTH_MODE_FORM => s.clone(),
        _ => AUTH_MODE_FORM.to_string(),
    };
    let questions = match get("questions") {
        None => normalize_auth_questions(&Json::Arr(vec![auth_questions_to_json()])),
        Some(value) => normalize_auth_questions(value),
    };
    AuthSettings {
        enabled,
        mode,
        role_id: support_int(get("role_id")),
        intro_channel_id: support_int(get("intro_channel_id")),
        panel_channel_id: support_int(get("panel_channel_id")),
        questions,
    }
}

fn auth_questions_to_json() -> Json {
    Json::Obj(vec![
        (
            "label".to_string(),
            Json::Str("あだ名はなんですか？(20文字以内)".to_string()),
        ),
        (
            "placeholder".to_string(),
            Json::Str("20文字以内で入力".to_string()),
        ),
        ("max_length".to_string(), Json::Int(20)),
        ("style".to_string(), Json::Str("short".to_string())),
        ("required".to_string(), Json::Bool(true)),
    ])
}

// ---------------------------------------------------------------------
// ロールパネル / Sticky / 各種ログ設定
// ---------------------------------------------------------------------

/// ロールパネル設定（掃除済み）。未設定時はオン・送信先なし・ロールなし。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RolePanelSettings {
    pub enabled: bool,
    pub panel_channel_id: Option<i64>,
    pub roles: Vec<i64>,
}

pub fn get_role_panel_settings(raw: Option<&Json>) -> RolePanelSettings {
    let raw = match raw {
        Some(obj @ Json::Obj(_)) => Some(obj),
        _ => None,
    };
    let get = |key: &str| raw.and_then(|obj| obj.get(key));
    let enabled = match get("enabled") {
        Some(Json::Bool(b)) => *b,
        _ => true,
    };
    let mut roles: Vec<i64> = Vec::new();
    if let Some(Json::Arr(items)) = get("roles") {
        for value in items {
            let role_id = match support_int(Some(value)) {
                Some(n) => n,
                None => continue,
            };
            if roles.contains(&role_id) {
                continue;
            }
            roles.push(role_id);
            if roles.len() >= ROLE_PANEL_MAX_ROLES {
                break;
            }
        }
    }
    RolePanelSettings {
        enabled,
        panel_channel_id: support_int(get("panel_channel_id")),
        roles,
    }
}

/// Sticky パネル設定（掃除済み）。未設定時はオフ・送信先なし・文言なし。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StickySettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub message_id: Option<i64>,
    pub content: String,
}

pub fn get_sticky_settings(raw: Option<&Json>) -> StickySettings {
    let raw = match raw {
        Some(obj @ Json::Obj(_)) => Some(obj),
        _ => None,
    };
    let get = |key: &str| raw.and_then(|obj| obj.get(key));
    StickySettings {
        enabled: matches!(get("enabled"), Some(Json::Bool(true))),
        channel_id: support_int(get("channel_id")),
        message_id: support_int(get("message_id")),
        content: match get("content") {
            Some(Json::Str(s)) => s.clone(),
            _ => String::new(),
        },
    }
}

/// VC 入退室ログ設定（掃除済み）。未設定時はオフ・送信先なし。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChannelLogSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
}

pub fn get_vc_log_settings(raw: Option<&Json>) -> ChannelLogSettings {
    let raw = match raw {
        Some(obj @ Json::Obj(_)) => Some(obj),
        _ => None,
    };
    let get = |key: &str| raw.and_then(|obj| obj.get(key));
    ChannelLogSettings {
        enabled: matches!(get("enabled"), Some(Json::Bool(true))),
        channel_id: support_int(get("channel_id")),
    }
}

/// 活動ログ設定（掃除済み）。モデレーション履歴のときだけ個別フラグを持つ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityLogSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub timeout_enabled: Option<bool>,
    pub kick_enabled: Option<bool>,
    pub ban_enabled: Option<bool>,
}

/// メッセージ・モデレート履歴の共通設定。section には MESSAGE_LOG_SECTION /
/// MODERATION_LOG_SECTION を渡す。未設定時はオフ。
pub fn get_activity_log_settings(raw: Option<&Json>, section: &str) -> ActivityLogSettings {
    let raw = match raw {
        Some(obj @ Json::Obj(_)) => Some(obj),
        _ => None,
    };
    let get = |key: &str| raw.and_then(|obj| obj.get(key));
    let mut settings = ActivityLogSettings {
        enabled: matches!(get("enabled"), Some(Json::Bool(true))),
        channel_id: support_int(get("channel_id")),
        timeout_enabled: None,
        kick_enabled: None,
        ban_enabled: None,
    };
    if section == MODERATION_LOG_SECTION {
        let flag = |key: &str| match get(key) {
            Some(Json::Bool(b)) => *b,
            _ => false,
        };
        settings.timeout_enabled = Some(flag("timeout_enabled"));
        settings.kick_enabled = Some(flag("kick_enabled"));
        settings.ban_enabled = Some(flag("ban_enabled"));
    }
    settings
}

/// 音声トリガー設定（掃除済み）。未設定時は管理者のみ操作可能。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceTriggerSettings {
    pub permission: String,
}

pub fn get_voice_trigger_settings(raw: Option<&Json>) -> VoiceTriggerSettings {
    let raw = match raw {
        Some(obj @ Json::Obj(_)) => Some(obj),
        _ => None,
    };
    let permission = match raw.and_then(|obj| obj.get("permission")) {
        Some(Json::Str(s)) if s == "admin" || s == "everyone" => s.clone(),
        _ => "admin".to_string(),
    };
    VoiceTriggerSettings { permission }
}

// ---------------------------------------------------------------------
// 権限・ロール判定
// ---------------------------------------------------------------------

/// 権限フラグ（discord.Permissions の部分集合）。
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GuildPerms {
    pub manage_guild: bool,
    pub administrator: bool,
    pub manage_roles: bool,
}

/// 設定パネルの操作権限（サーバー管理 or 管理者）。
pub fn can_manage_guild(perms: Option<&GuildPerms>) -> bool {
    match perms {
        Some(p) => p.manage_guild || p.administrator,
        None => false,
    }
}

/// 認証パネル・ロールパネルの設定操作権限。既定: 管理者権限のみ。
pub fn can_manage_support_panel(perms: Option<&GuildPerms>) -> bool {
    match perms {
        Some(p) => p.administrator,
        None => false,
    }
}

pub fn can_manage_auth_panel(perms: Option<&GuildPerms>) -> bool {
    can_manage_support_panel(perms)
}

pub fn can_manage_role_panel(perms: Option<&GuildPerms>) -> bool {
    can_manage_support_panel(perms)
}

/// ロールの情報（assignable_role_error の入力）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoleInfo {
    pub is_default: bool,
    pub managed: bool,
    pub position: i64,
}

/// Bot 自身の情報（assignable_role_error の入力）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MeInfo {
    pub manage_roles: bool,
    pub top_role_position: i64,
}

/// ロールを付与/剥奪できない理由（可能なら None）。action は「付与」が既定。
pub fn assignable_role_error(
    me: Option<&MeInfo>,
    role: Option<&RoleInfo>,
    action: &str,
) -> Option<String> {
    let role = match role {
        None => return Some("対象ロールが見つかりません。".to_string()),
        Some(r) => r,
    };
    if role.is_default {
        return Some("@everyone ロールは使用できません。".to_string());
    }
    if role.managed {
        return Some("連携サービスが管理するロールは使用できません。".to_string());
    }
    let me = match me {
        Some(m) if m.manage_roles => m,
        _ => return Some("Botに「ロールの管理」権限がありません。".to_string()),
    };
    if role.position >= me.top_role_position {
        return Some(format!(
            "Botより上位、または同順位のロールは{action}できません。"
        ));
    }
    None
}

// ---------------------------------------------------------------------
// 表示ヘルパー
// ---------------------------------------------------------------------

/// 値を limit 文字に丸める（Python 版 self_clip）。text が None / 空文字の
/// ときは「(内容なし)」になる（Python の `value or "(内容なし)"`）。
pub fn self_clip(text: Option<&str>, limit: usize) -> String {
    let text = match text {
        Some(s) if !s.is_empty() => s,
        _ => "(内容なし)",
    };
    if char_len(text) <= limit {
        return text.to_string();
    }
    let keep = limit.saturating_sub(1);
    format!("{}…", take_chars(text, keep))
}

/// ユーザーの表示（メンション＋ID）。user が None のときは「不明」。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserLike {
    pub mention: Option<String>,
    pub name: Option<String>,
    /// str(user) の結果（mention / name が共に無い場合の fallback）。
    pub repr: String,
    /// id 属性（無い場合は None → 「不明」）。
    pub id: Option<i64>,
}

pub fn mention_with_id(user: Option<&UserLike>) -> String {
    let user = match user {
        None => return "不明".to_string(),
        Some(u) => u,
    };
    let mention = user
        .mention
        .as_ref()
        .filter(|s| !s.is_empty())
        .or_else(|| user.name.as_ref().filter(|s| !s.is_empty()))
        .cloned()
        .unwrap_or_else(|| user.repr.clone());
    let id = match user.id {
        Some(n) => n.to_string(),
        None => "不明".to_string(),
    };
    format!("{mention} (`{id}`)")
}

/// discord.utils.escape_markdown の再現（対象: \ ` * _ ~ | # [ ）。
pub fn escape_markdown(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars() {
        if matches!(c, '\\' | '`' | '*' | '_' | '~' | '|' | '#' | '[') {
            out.push('\\');
        }
        out.push(c);
    }
    out
}

/// VC 入退室ログ Embed の表示データ。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VcLogEmbed {
    pub title: String,
    pub description: String,
    pub color: u32,
    pub author_name: String,
    pub author_icon_url: Option<String>,
}

/// vc_log_embed の表示組み立て（timestamp は配線側）。
pub fn vc_log_embed_parts(
    member_mention: &str,
    member_display_name: &str,
    avatar_url: Option<&str>,
    channel_name: &str,
    joined: bool,
) -> VcLogEmbed {
    let action = if joined {
        "入室しました"
    } else {
        "退室しました"
    };
    let prep = if joined { "に" } else { "から" };
    VcLogEmbed {
        title: if joined { "VC入室" } else { "VC退室" }.to_string(),
        description: format!(
            "{member_mention} が **{}** {prep}{action}。",
            escape_markdown(channel_name)
        ),
        color: if joined { 0x2ECC71 } else { 0xE74C3C },
        author_name: member_display_name.to_string(),
        author_icon_url: avatar_url.map(str::to_string),
    }
}

// ---------------------------------------------------------------------
// テスト（期待値は Python 原本を実行したオラクルから採取）
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn support_actions_table_matches_python() {
        assert_eq!(SUPPORT_ACTIONS.len(), 86);
        assert_eq!(SUPPORT_ACTIONS[0], ("Muted", "muted"));
        assert_eq!(
            support_action("bot_fixer"),
            Some(("BOT fixer", "bot_fixer"))
        );
        assert_eq!(support_action("no_such"), None);
        assert_eq!(SUPPORT_GENRES.len(), 8);
        assert_eq!(support_genre("sns"), Some(("SNS通知", "")));
        assert_eq!(support_genre("moderation"), Some(("モデレーション", "")));
    }

    #[test]
    fn genre_for_action_matches_python() {
        assert_eq!(support_genre_for_action("muted"), Some("moderation"));
        assert_eq!(
            support_genre_for_action("assist_welcome"),
            Some("automation")
        );
        assert_eq!(support_genre_for_action("sns_x"), Some("sns"));
        assert_eq!(
            support_genre_for_action("person_analysis"),
            Some("analysis")
        );
        assert_eq!(
            support_genre_for_action("bumprta_bump"),
            Some("boardnotify")
        );
        assert_eq!(support_genre_for_action("worldbox_link"), Some("notices"));
        assert_eq!(
            support_genre_for_action("assist_automod"),
            Some("moderation")
        );
        assert_eq!(support_genre_for_action("no_such_action"), None);
        assert_eq!(resolve_support_genre("assist"), "automation");
        assert_eq!(resolve_support_genre("rta"), "boardnotify");
        assert_eq!(resolve_support_genre("moderation"), "moderation");
        // ジャンル別の件数（Python の SUPPORT_ACTIONS_BY_GENRE と一致）
        assert_eq!(support_actions_by_genre("moderation").unwrap().len(), 17);
        assert_eq!(support_actions_by_genre("automation").unwrap().len(), 23);
        assert_eq!(support_actions_by_genre("notices").unwrap().len(), 15);
        assert_eq!(support_actions_by_genre("boardnotify").unwrap().len(), 11);
        assert_eq!(support_actions_by_genre("sns").unwrap().len(), 5);
        assert_eq!(support_actions_by_genre("analysis").unwrap().len(), 2);
    }

    #[test]
    fn normalize_auth_questions_matches_python() {
        assert_eq!(normalize_auth_questions(&Json::Str("x".into())), vec![]);
        assert_eq!(normalize_auth_questions(&Json::Arr(vec![])), vec![]);
        assert_eq!(
            normalize_auth_questions(&Json::Arr(vec![obj(vec![
                (
                    "label",
                    Json::Str("あだ名はなんですか？(20文字以内)".into())
                ),
                ("placeholder", Json::Str("20文字以内で入力".into())),
                ("max_length", Json::Int(20)),
                ("style", Json::Str("short".into())),
                ("required", Json::Bool(true)),
            ])])),
            auth_default_questions()
        );

        let mixed = normalize_auth_questions(&Json::Arr(vec![
            obj(vec![
                ("label", Json::Str("  名前は？ ".into())),
                ("placeholder", Json::Str(" 入力 ".into())),
                ("max_length", Json::Int(5000)),
                ("style", Json::Str("LONG".into())),
                ("required", Json::Str("yes".into())),
            ]),
            obj(vec![
                ("label", Json::Str(String::new())),
                ("placeholder", Json::Str("x".into())),
            ]),
            Json::Str("not-a-dict".into()),
            obj(vec![
                ("label", Json::Str("あ".repeat(60))),
                ("max_length", Json::Int(0)),
                ("style", Json::Str("paragraph".into())),
                ("required", Json::Bool(false)),
            ]),
            obj(vec![("label", Json::Str("q5".into()))]),
            obj(vec![("label", Json::Str("q6".into()))]),
            obj(vec![("label", Json::Str("q7-over".into()))]),
        ]));
        assert_eq!(mixed.len(), 3);
        assert_eq!(
            mixed[0],
            AuthQuestion {
                label: "名前は？".into(),
                placeholder: "入力".into(),
                max_length: 1000,
                style: "paragraph".into(),
                required: true,
            }
        );
        assert_eq!(mixed[1].label, "あ".repeat(45));
        assert_eq!(mixed[1].max_length, 200);
        assert_eq!(mixed[1].style, "paragraph");
        assert!(!mixed[1].required);
        assert_eq!(
            mixed[2],
            AuthQuestion {
                label: "q5".into(),
                placeholder: String::new(),
                max_length: 200,
                style: "short".into(),
                required: true,
            }
        );
        // max_length が文字列なら既定 200
        let str_max = normalize_auth_questions(&Json::Arr(vec![obj(vec![
            ("label", Json::Str("a".into())),
            ("max_length", Json::Str("30".into())),
        ])]));
        assert_eq!(str_max[0].max_length, 200);
        // style の日本語指定
        let jp = normalize_auth_questions(&Json::Arr(vec![obj(vec![
            ("label", Json::Str("a".into())),
            ("style", Json::Str("長い".into())),
        ])]));
        assert_eq!(jp[0].style, "paragraph");
    }

    #[test]
    fn get_auth_settings_matches_python() {
        let raw = obj(vec![
            ("enabled", Json::Bool(false)),
            ("mode", Json::Str("weird".into())),
            ("role_id", Json::Int(111)),
            ("intro_channel_id", Json::Bool(true)),
            ("panel_channel_id", Json::Str("222".into())),
            (
                "questions",
                Json::Arr(vec![obj(vec![
                    ("label", Json::Str("Q".into())),
                    ("max_length", Json::Int(10)),
                ])]),
            ),
        ]);
        let s = get_auth_settings(Some(&raw));
        assert!(!s.enabled);
        assert_eq!(s.mode, "form");
        assert_eq!(s.role_id, Some(111));
        assert_eq!(s.intro_channel_id, None);
        assert_eq!(s.panel_channel_id, None);
        assert_eq!(
            s.questions,
            vec![AuthQuestion {
                label: "Q".into(),
                placeholder: String::new(),
                max_length: 10,
                style: "short".into(),
                required: true,
            }]
        );
        let empty = get_auth_settings(None);
        assert!(empty.enabled);
        assert_eq!(empty.mode, "form");
        assert_eq!(empty.questions, auth_default_questions());
    }

    #[test]
    fn get_role_panel_settings_matches_python() {
        let mut roles = vec![
            Json::Int(5),
            Json::Int(5),
            Json::Bool(true),
            Json::Str("7".into()),
            Json::Int(8),
        ];
        roles.extend((100..140).map(Json::Int));
        let raw = obj(vec![
            ("enabled", Json::Str("yes".into())),
            ("panel_channel_id", Json::Int(999)),
            ("roles", Json::Arr(roles)),
        ]);
        let s = get_role_panel_settings(Some(&raw));
        assert!(s.enabled);
        assert_eq!(s.panel_channel_id, Some(999));
        let mut expected = vec![5, 8];
        expected.extend(100..123);
        assert_eq!(s.roles, expected);
        assert_eq!(s.roles.len(), 25);
        let empty = get_role_panel_settings(None);
        assert!(empty.enabled);
        assert_eq!(empty.roles, Vec::<i64>::new());
    }

    #[test]
    fn get_log_settings_matches_python() {
        let raw = obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(42)),
            ("message_id", Json::Bool(false)),
            ("content", Json::Int(123)),
        ]);
        let sticky = get_sticky_settings(Some(&raw));
        assert!(sticky.enabled);
        assert_eq!(sticky.channel_id, Some(42));
        assert_eq!(sticky.message_id, None);
        assert_eq!(sticky.content, "");
        assert!(!get_sticky_settings(None).enabled);

        let vc_raw = obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Str("x".into())),
        ]);
        let vc = get_vc_log_settings(Some(&vc_raw));
        assert!(vc.enabled);
        assert_eq!(vc.channel_id, None);
        assert!(!get_vc_log_settings(None).enabled);

        let msg = get_activity_log_settings(Some(&obj(vec![])), MESSAGE_LOG_SECTION);
        assert!(!msg.enabled);
        assert_eq!(msg.timeout_enabled, None);

        let mod_raw = obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(7)),
            ("timeout_enabled", Json::Bool(true)),
            ("kick_enabled", Json::Int(1)),
            ("ban_enabled", Json::Bool(false)),
        ]);
        let moderation = get_activity_log_settings(Some(&mod_raw), MODERATION_LOG_SECTION);
        assert!(moderation.enabled);
        assert_eq!(moderation.channel_id, Some(7));
        assert_eq!(moderation.timeout_enabled, Some(true));
        assert_eq!(moderation.kick_enabled, Some(false));
        assert_eq!(moderation.ban_enabled, Some(false));

        let vt = get_voice_trigger_settings(Some(&obj(vec![(
            "permission",
            Json::Str("everyone".into()),
        )])));
        assert_eq!(vt.permission, "everyone");
        assert_eq!(get_voice_trigger_settings(None).permission, "admin");
    }

    #[test]
    fn self_clip_matches_python() {
        assert_eq!(self_clip(None, 1024), "(内容なし)");
        assert_eq!(self_clip(Some(""), 1024), "(内容なし)");
        assert_eq!(self_clip(Some("abc"), 1024), "abc");
        assert_eq!(self_clip(Some("aaaaaaaaaa"), 10), "aaaaaaaaaa");
        assert_eq!(self_clip(Some("aaaaaaaaaaa"), 10), "aaaaaaaaa…");
        assert_eq!(
            self_clip(Some(&"a".repeat(2000)), 1024).chars().count(),
            1024
        );
    }

    #[test]
    fn assignable_role_error_matches_python() {
        let me_ok = MeInfo {
            manage_roles: true,
            top_role_position: 10,
        };
        let role = |position, is_default, managed| RoleInfo {
            is_default,
            managed,
            position,
        };
        assert_eq!(
            assignable_role_error(Some(&me_ok), None, "付与"),
            Some("対象ロールが見つかりません。".to_string())
        );
        assert_eq!(
            assignable_role_error(Some(&me_ok), Some(&role(1, true, false)), "付与"),
            Some("@everyone ロールは使用できません。".to_string())
        );
        assert_eq!(
            assignable_role_error(Some(&me_ok), Some(&role(1, false, true)), "付与"),
            Some("連携サービスが管理するロールは使用できません。".to_string())
        );
        let me_no_perm = MeInfo {
            manage_roles: false,
            top_role_position: 10,
        };
        assert_eq!(
            assignable_role_error(Some(&me_no_perm), Some(&role(1, false, false)), "付与"),
            Some("Botに「ロールの管理」権限がありません。".to_string())
        );
        assert_eq!(
            assignable_role_error(None, Some(&role(1, false, false)), "付与"),
            Some("Botに「ロールの管理」権限がありません。".to_string())
        );
        assert_eq!(
            assignable_role_error(Some(&me_ok), Some(&role(10, false, false)), "付与"),
            Some("Botより上位、または同順位のロールは付与できません。".to_string())
        );
        assert_eq!(
            assignable_role_error(Some(&me_ok), Some(&role(11, false, false)), "剥奪"),
            Some("Botより上位、または同順位のロールは剥奪できません。".to_string())
        );
        assert_eq!(
            assignable_role_error(Some(&me_ok), Some(&role(9, false, false)), "付与"),
            None
        );
    }

    #[test]
    fn can_manage_matches_python() {
        let manage = GuildPerms {
            manage_guild: true,
            administrator: false,
            manage_roles: false,
        };
        let admin = GuildPerms {
            manage_guild: false,
            administrator: true,
            manage_roles: false,
        };
        let none = GuildPerms::default();
        assert!(can_manage_guild(Some(&manage)));
        assert!(can_manage_guild(Some(&admin)));
        assert!(!can_manage_guild(Some(&none)));
        assert!(!can_manage_guild(None));
        assert!(can_manage_support_panel(Some(&admin)));
        assert!(!can_manage_support_panel(Some(&manage)));
        assert!(can_manage_auth_panel(Some(&admin)));
        assert!(can_manage_role_panel(Some(&admin)));
    }

    #[test]
    fn mention_with_id_matches_python() {
        assert_eq!(mention_with_id(None), "不明");
        let user = UserLike {
            mention: Some("<@42>".into()),
            name: Some("n".into()),
            repr: "n".into(),
            id: Some(42),
        };
        assert_eq!(mention_with_id(Some(&user)), "<@42> (`42`)");
        let no_mention = UserLike {
            mention: None,
            name: Some("名前".into()),
            repr: "名前".into(),
            id: Some(7),
        };
        assert_eq!(mention_with_id(Some(&no_mention)), "名前 (`7`)");
        let no_id = UserLike {
            mention: Some("<@1>".into()),
            name: None,
            repr: "x".into(),
            id: None,
        };
        assert_eq!(mention_with_id(Some(&no_id)), "<@1> (`不明`)");
    }

    #[test]
    fn vc_log_embed_parts_match_python_layout() {
        let joined = vc_log_embed_parts("<@1>", "太郎", Some("https://x/a.png"), "雑談", true);
        assert_eq!(joined.title, "VC入室");
        assert_eq!(joined.description, "<@1> が **雑談** に入室しました。");
        assert_eq!(joined.color, 0x2ECC71);
        assert_eq!(joined.author_icon_url.as_deref(), Some("https://x/a.png"));
        let left = vc_log_embed_parts("<@1>", "太郎", None, "a*b", false);
        assert_eq!(left.title, "VC退室");
        assert_eq!(left.description, "<@1> が **a\\*b** から退室しました。");
        assert_eq!(left.color, 0xE74C3C);
    }

    #[test]
    fn py_parse_int_matches_python() {
        assert_eq!(py_parse_int("10"), Some(10));
        assert_eq!(py_parse_int("  -3 "), Some(-3));
        assert_eq!(py_parse_int("+5"), Some(5));
        assert_eq!(py_parse_int("1_0"), Some(10));
        assert_eq!(py_parse_int("1__0"), None);
        assert_eq!(py_parse_int("_10"), None);
        assert_eq!(py_parse_int("10_"), None);
        assert_eq!(py_parse_int("1.5"), None);
        assert_eq!(py_parse_int(""), None);
        assert_eq!(py_parse_int("abc"), None);
    }
}
