//! コメントガチャの設定検証・候補判定・メンション無力化・掘り返し先
//! 解決の純粋ロジック。
//! 元: core/general/commentgacha/settings.py / cog.py
//!
//! 対象外: 履歴取得と webhook 再投稿（cog.py の Discord 配線）、
//! オプトアウト状態の取得（core/general/optout の参照は判定材料として
//! 引数で受ける）、GuildSettings ストアの読み書き。
//!
//! Python 版との差分:
//! - 設定の生値は同梱の最小限の `Json` 型で受ける（依存追加を避けるため）。
//! - メンション正規表現の `\d` は ASCII 数字のみ対象にする
//!   （Python 版は Unicode 数字も受理する）。
//! - 抽選そのもの（履歴の窓取得）は Discord 配線だが、ID 範囲の下限計算・
//!   ピボット抽選・窓からの候補選択は純関数としてここに置く。

use rand::Rng;
use std::collections::HashMap;

// ---------------------------------------------------------------------
// 最小限の JSON 値（Python の dict/list/int/float 判定の再現用）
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
}

// ---------------------------------------------------------------------
// サーバー単位設定（settings.py）
// ---------------------------------------------------------------------

pub const SECTION: &str = "commentgacha";

/// 発動チャンネル単位のクールダウンのプリセット（秒）。
pub const COOLDOWN_PRESETS: [i64; 7] = [0, 1, 5, 10, 30, 60, 300];
pub const DEFAULT_COOLDOWN_SECONDS: i64 = 1;
pub const MAX_BLOCKED_CHANNELS: usize = 25;

/// プリセットの表示ラベル（settings.COOLDOWN_LABELS）。
pub fn cooldown_label(seconds: i64) -> Option<&'static str> {
    match seconds {
        0 => Some("なし"),
        1 => Some("1秒"),
        5 => Some("5秒"),
        10 => Some("10秒"),
        30 => Some("30秒"),
        60 => Some("60秒"),
        300 => Some("5分"),
        _ => None,
    }
}

/// 検証済み設定（settings.DEFAULTS / normalize_settings の戻り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct CommentGachaSettings {
    pub enabled: bool,
    pub cooldown_seconds: i64,
    pub blocked_source_channel_ids: Vec<i64>,
    pub blocked_trigger_channel_ids: Vec<i64>,
}

impl Default for CommentGachaSettings {
    fn default() -> Self {
        CommentGachaSettings {
            enabled: true,
            cooldown_seconds: DEFAULT_COOLDOWN_SECONDS,
            blocked_source_channel_ids: Vec::new(),
            blocked_trigger_channel_ids: Vec::new(),
        }
    }
}

/// settings._clean_channel_ids: 整数IDだけを重複なしで最大25件まで残す。
fn clean_channel_ids(value: Option<&Json>) -> Vec<i64> {
    let mut result: Vec<i64> = Vec::new();
    if let Some(Json::Arr(items)) = value {
        for item in items {
            if let Json::Int(n) = item {
                if !result.contains(n) {
                    result.push(*n);
                }
                if result.len() >= MAX_BLOCKED_CHANNELS {
                    break;
                }
            }
        }
    }
    result
}

/// settings.normalize_settings: 保存済みの生 dict を検証済み設定に整える
/// （壊れた値は既定に倒す）。raw が dict でなければ既定値。
pub fn normalize_settings(raw: Option<&Json>) -> CommentGachaSettings {
    let raw = match raw {
        Some(obj @ Json::Obj(_)) => Some(obj),
        _ => None,
    };
    let enabled = match raw.and_then(|r| r.get("enabled")) {
        Some(Json::Bool(b)) => *b,
        _ => true,
    };
    // Python 版は `cooldown not in COOLDOWN_PRESETS` で判定するため、
    // 30.0 のような整数値の float もプリセット一致として通る。
    let cooldown = match raw.and_then(|r| r.get("cooldown_seconds")) {
        Some(Json::Int(n)) if COOLDOWN_PRESETS.contains(n) => *n,
        Some(Json::Num(f)) if f.fract() == 0.0 && COOLDOWN_PRESETS.contains(&(*f as i64)) => {
            *f as i64
        }
        _ => DEFAULT_COOLDOWN_SECONDS,
    };
    CommentGachaSettings {
        enabled,
        cooldown_seconds: cooldown,
        blocked_source_channel_ids: clean_channel_ids(
            raw.and_then(|r| r.get("blocked_source_channel_ids")),
        ),
        blocked_trigger_channel_ids: clean_channel_ids(
            raw.and_then(|r| r.get("blocked_trigger_channel_ids")),
        ),
    }
}

// ---------------------------------------------------------------------
// 抽選の純粋ロジック（cog.py）
// ---------------------------------------------------------------------

pub const TRIGGER_PHRASE: &str = "コメントガチャ";
pub const WEBHOOK_NAME: &str = "AGOBOT-CommentGacha";
/// チャンネル単位のクールダウンの既定値（settings の既定と同じ）。
pub const COOLDOWN_SECONDS: i64 = DEFAULT_COOLDOWN_SECONDS;
/// ランダムIDの直後から候補を探す範囲と、候補が無い場合の引き直し回数。
pub const DRAW_WINDOW: usize = 50;
pub const DRAW_ATTEMPTS: usize = 3;
/// discord.MessageType.default / reply の値。
pub const MESSAGE_TYPE_DEFAULT: i64 = 0;
pub const MESSAGE_TYPE_REPLY: i64 = 19;

const ZERO_WIDTH: &str = "\u{200B}";

/// ガチャ候補の判定材料（Discord の Message から配線側が抜き出す）。
#[derive(Debug, Clone)]
pub struct CandidateMessage {
    pub id: u64,
    /// 投稿者（None は投稿者なし）。(ユーザーID, Bot か)
    pub author: Option<(u64, bool)>,
    pub webhook_id: Option<u64>,
    /// MessageType の値。属性が無い場合は None（Python 版は素通し）。
    pub message_type: Option<i64>,
    pub content: String,
    pub has_attachments: bool,
}

/// cog._eligible: ガチャの候補になる発言か。
/// Bot/webhook・空発言・システム発言・トリガー語を含む発言は除く。
/// `opted_out` はオプトアウト判定（core/general/optout の参照結果）。
pub fn is_eligible(
    message: &CandidateMessage,
    exclude_id: u64,
    opted_out: impl Fn(u64) -> bool,
) -> bool {
    if message.id == exclude_id {
        return false;
    }
    let (author_id, author_bot) = match message.author {
        Some(a) => a,
        None => return false,
    };
    if author_bot {
        return false;
    }
    if opted_out(author_id) {
        return false;
    }
    if message.webhook_id.is_some() {
        return false;
    }
    if let Some(t) = message.message_type {
        if t != MESSAGE_TYPE_DEFAULT && t != MESSAGE_TYPE_REPLY {
            return false;
        }
    }
    if message.content.contains(TRIGGER_PHRASE) {
        return false;
    }
    !message.content.trim().is_empty() || message.has_attachments
}

/// 抽選範囲の下限（チャンネルID＝作成時刻の snowflake。最新IDを超えたら最新ID）。
pub fn draw_floor(channel_id: u64, latest_id: u64) -> u64 {
    if channel_id > latest_id {
        latest_id
    } else {
        channel_id
    }
}

/// ピボット抽選（Python 版 random.randint(floor, latest_id): 両端含む）。
pub fn pick_pivot(floor: u64, latest_id: u64, rng: &mut impl Rng) -> u64 {
    rng.gen_range(floor..=latest_id)
}

/// 窓の中から1件選ぶ（Python 版 random.choice: 空なら None）。
pub fn choose_from_window<'a, T>(window: &'a [T], rng: &mut impl Rng) -> Option<&'a T> {
    if window.is_empty() {
        None
    } else {
        Some(&window[rng.gen_range(0..window.len())])
    }
}

/// クールダウンで発動を止めるか（cog.on_message の判定）。
/// last_drawn が無い（未発動）場合は止めない。
pub fn cooldown_blocks(last_drawn: Option<f64>, now: f64, cooldown_seconds: i64) -> bool {
    if cooldown_seconds <= 0 {
        return false;
    }
    match last_drawn {
        Some(last) => now - last < cooldown_seconds as f64,
        None => false,
    }
}

// ---------------------------------------------------------------------
// メンション無力化（cog._neutralize_mentions）
// ---------------------------------------------------------------------

/// `<@123>` / `<@!123>`（ユーザー）または `<@&123>`（ロール）の開始位置を
/// 走査し、(置換後の文字列, 次の走査位置) を返すヘルパ。
/// kind: 'u' = ユーザー, 'r' = ロール。
fn scan_mention(text: &[char], start: usize, role: bool) -> Option<(u64, usize)> {
    // text[start] == '<' の前提
    let mut i = start + 1;
    if text.get(i) != Some(&'@') {
        return None;
    }
    i += 1;
    if role {
        if text.get(i) != Some(&'&') {
            return None;
        }
        i += 1;
    } else if text.get(i) == Some(&'!') {
        i += 1;
    }
    let digits_start = i;
    while text.get(i).map(|c| c.is_ascii_digit()).unwrap_or(false) {
        i += 1;
    }
    if i == digits_start || text.get(i) != Some(&'>') {
        return None;
    }
    let digits: String = text[digits_start..i].iter().collect();
    digits.parse::<u64>().ok().map(|id| (id, i + 1))
}

/// 正規表現置換の走査を再現する: 一致しなければ1文字進む。
fn sub_mentions(content: &str, role: bool, names: &HashMap<u64, String>) -> String {
    let chars: Vec<char> = content.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' {
            if let Some((id, next)) = scan_mention(&chars, i, role) {
                match names.get(&id) {
                    Some(name) => {
                        out.push('@');
                        out.push_str(name);
                    }
                    None => {
                        out.push_str(if role { "<@&" } else { "<@" });
                        out.push_str(ZERO_WIDTH);
                        out.push_str(&id.to_string());
                        out.push('>');
                    }
                }
                i = next;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// cog._neutralize_mentions: 再投稿でメンションが飛ばないよう無力化する。
/// ユーザー/ロールは名前が引ければ @名前 のプレーンテキストに、
/// 引けなければゼロ幅スペースを挟んで生テキスト化する。
/// チャンネルメンション（<#id>）はそのまま残す。
pub fn neutralize_mentions(
    content: &str,
    user_names: &HashMap<u64, String>,
    role_names: &HashMap<u64, String>,
) -> String {
    if content.is_empty() {
        return content.to_string();
    }
    let after_users = sub_mentions(content, false, user_names);
    let after_roles = sub_mentions(&after_users, true, role_names);
    after_roles
        .replace("@everyone", &format!("@{ZERO_WIDTH}everyone"))
        .replace("@here", &format!("@{ZERO_WIDTH}here"))
}

// ---------------------------------------------------------------------
// 掘り返し先の解決（cog._resolve_source_channel）
// ---------------------------------------------------------------------

/// 掘り返し先の解決結果。
#[derive(Debug, Clone, PartialEq)]
pub enum SourceResolution {
    /// 指定なし: 発動したチャンネル自身
    TriggerChannel,
    /// 解決できたチャンネルID
    Channel(u64),
    /// 指定があったのに解決できない: 何もしない
    Unresolved,
}

/// 末尾の `#名前` を取り出す（正規表現 `#([^\s#]+)\s*$` の再現）。
fn trailing_channel_name(tail: &str) -> Option<String> {
    let trimmed = tail.trim_end();
    let hash = trimmed.rfind('#')?;
    let name = &trimmed[hash + 1..];
    if name.is_empty() || name.chars().any(|c| c.is_whitespace() || c == '#') {
        return None;
    }
    Some(name.to_string())
}

/// cog._resolve_source_channel の解決ロジック。
///
/// 引数: `channel_mentions` は発言のチャンネルメンション（ID の列、
/// 発言順）、`guild_channels` はギルド内チャンネルの (ID, 名前)
/// （テキスト＋スレッド）。トリガー語より後ろにあるチャンネル
/// メンションを優先し、無ければ末尾の #名前 をチャンネル名と照合する。
pub fn resolve_source_channel(
    content: &str,
    channel_mentions: &[u64],
    guild_channels: &[(u64, String)],
) -> SourceResolution {
    let tail: &str = match content.find(TRIGGER_PHRASE) {
        Some(at) => &content[at + TRIGGER_PHRASE.len()..],
        None => "",
    };
    for mentioned_id in channel_mentions {
        if tail.contains(&format!("<#{mentioned_id}>")) {
            return SourceResolution::Channel(*mentioned_id);
        }
    }
    let name = match trailing_channel_name(tail) {
        Some(n) => n,
        None => return SourceResolution::TriggerChannel,
    };
    for (id, channel_name) in guild_channels {
        if *channel_name == name {
            return SourceResolution::Channel(*id);
        }
    }
    SourceResolution::Unresolved
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn normalize_settings_oracle() {
        // Python 原本（settings.normalize_settings）の実行結果
        let defaults = CommentGachaSettings::default();
        assert_eq!(normalize_settings(None), defaults);
        assert_eq!(normalize_settings(Some(&obj(vec![]))), defaults);
        let full = normalize_settings(Some(&obj(vec![
            ("enabled", Json::Bool(false)),
            ("cooldown_seconds", Json::Int(30)),
            (
                "blocked_source_channel_ids",
                Json::Arr(vec![
                    Json::Int(5),
                    Json::Int(3),
                    Json::Int(5),
                    Json::Bool(true),
                    Json::Str("7".into()),
                    Json::Int(9),
                ]),
            ),
            (
                "blocked_trigger_channel_ids",
                Json::Arr((0..30).map(Json::Int).collect()),
            ),
        ])));
        assert_eq!(
            full,
            CommentGachaSettings {
                enabled: false,
                cooldown_seconds: 30,
                blocked_source_channel_ids: vec![5, 3, 9],
                blocked_trigger_channel_ids: (0..25).collect(),
            }
        );
        let bad_cd = normalize_settings(Some(&obj(vec![("cooldown_seconds", Json::Int(7))])));
        assert_eq!(bad_cd.cooldown_seconds, 1);
        let bool_cd = normalize_settings(Some(&obj(vec![("cooldown_seconds", Json::Bool(true))])));
        assert_eq!(bool_cd.cooldown_seconds, 1);
        let float_cd = normalize_settings(Some(&obj(vec![("cooldown_seconds", Json::Num(30.0))])));
        assert_eq!(float_cd.cooldown_seconds, 30);
        let enabled_str =
            normalize_settings(Some(&obj(vec![("enabled", Json::Str("yes".into()))])));
        assert!(enabled_str.enabled);
        let ids_not_list = normalize_settings(Some(&obj(vec![(
            "blocked_source_channel_ids",
            Json::Int(42),
        )])));
        assert!(ids_not_list.blocked_source_channel_ids.is_empty());
        assert_eq!(COOLDOWN_PRESETS, [0, 1, 5, 10, 30, 60, 300]);
        assert_eq!(cooldown_label(300), Some("5分"));
        assert_eq!(cooldown_label(7), None);
    }

    fn msg() -> CandidateMessage {
        CandidateMessage {
            id: 1,
            author: Some((10, false)),
            webhook_id: None,
            message_type: Some(MESSAGE_TYPE_DEFAULT),
            content: "こんにちは".to_string(),
            has_attachments: false,
        }
    }

    #[test]
    fn is_eligible_oracle() {
        // Python 原本（cog._eligible、オプトアウトは ID 999 のみ）の実行結果
        let opted = |uid: u64| uid == 999;
        assert!(is_eligible(&msg(), 42, opted));
        let mut m = msg();
        m.id = 42;
        assert!(!is_eligible(&m, 42, opted));
        let mut m = msg();
        m.author = Some((10, true));
        assert!(!is_eligible(&m, 42, opted));
        let mut m = msg();
        m.author = Some((999, false));
        assert!(!is_eligible(&m, 42, opted));
        let mut m = msg();
        m.webhook_id = Some(555);
        assert!(!is_eligible(&m, 42, opted));
        let mut m = msg();
        m.message_type = Some(7);
        assert!(!is_eligible(&m, 42, opted));
        let mut m = msg();
        m.message_type = Some(MESSAGE_TYPE_REPLY);
        assert!(is_eligible(&m, 42, opted));
        let mut m = msg();
        m.message_type = None;
        assert!(is_eligible(&m, 42, opted));
        let mut m = msg();
        m.content = "コメントガチャ！".to_string();
        assert!(!is_eligible(&m, 42, opted));
        let mut m = msg();
        m.content = "   ".to_string();
        assert!(!is_eligible(&m, 42, opted));
        let mut m = msg();
        m.content = String::new();
        m.has_attachments = true;
        assert!(is_eligible(&m, 42, opted));
        let mut m = msg();
        m.author = None;
        assert!(!is_eligible(&m, 42, opted));
    }

    #[test]
    fn neutralize_mentions_oracle() {
        // Python 原本（cog._neutralize_mentions）の実行結果
        let users: HashMap<u64, String> = [(123, "たろう".to_string())].into_iter().collect();
        let roles: HashMap<u64, String> = [(456, "管理者".to_string())].into_iter().collect();
        let zw = "\u{200B}";
        assert_eq!(
            neutralize_mentions("<@123> と <@!123>", &users, &roles),
            "@たろう と @たろう"
        );
        assert_eq!(
            neutralize_mentions("<@777> へ", &users, &roles),
            format!("<@{zw}777> へ")
        );
        assert_eq!(
            neutralize_mentions("<@&456> 見て", &users, &roles),
            "@管理者 見て"
        );
        assert_eq!(
            neutralize_mentions("<@&888>", &users, &roles),
            format!("<@&{zw}888>")
        );
        assert_eq!(
            neutralize_mentions("@everyone と @here", &users, &roles),
            format!("@{zw}everyone と @{zw}here")
        );
        assert_eq!(
            neutralize_mentions("<#999> はそのまま", &users, &roles),
            "<#999> はそのまま"
        );
        assert_eq!(neutralize_mentions("", &users, &roles), "");
        assert_eq!(
            neutralize_mentions("<@777> @everyone <@123>", &users, &roles),
            format!("<@{zw}777> @{zw}everyone @たろう")
        );
    }

    #[test]
    fn resolve_source_channel_oracle() {
        // Python 原本（cog._resolve_source_channel）の実行結果
        let channels: Vec<(u64, String)> = vec![
            (1, "メイン".to_string()),
            (2, "サブ".to_string()),
            (3, "スレ".to_string()),
        ];
        let r =
            |content: &str, mentions: &[u64]| resolve_source_channel(content, mentions, &channels);
        assert_eq!(r("コメントガチャ", &[]), SourceResolution::TriggerChannel);
        assert_eq!(r("コメントガチャ <#2>", &[2]), SourceResolution::Channel(2));
        assert_eq!(
            r("<#2> コメントガチャ", &[2]),
            SourceResolution::TriggerChannel
        );
        assert_eq!(r("コメントガチャ#サブ", &[]), SourceResolution::Channel(2));
        assert_eq!(
            r("コメントガチャ #スレ ", &[]),
            SourceResolution::Channel(3)
        );
        assert_eq!(r("コメントガチャ#不明", &[]), SourceResolution::Unresolved);
        assert_eq!(r("普通の発言", &[]), SourceResolution::TriggerChannel);
        assert_eq!(
            r("コメントガチャ#サブ <#2>", &[2]),
            SourceResolution::Channel(2)
        );
    }

    #[test]
    fn draw_helpers() {
        assert_eq!(draw_floor(100, 50), 50);
        assert_eq!(draw_floor(10, 50), 10);
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        for _ in 0..100 {
            let pivot = pick_pivot(10, 20, &mut rng);
            assert!((10..=20).contains(&pivot));
        }
        let window = vec![1, 2, 3];
        assert!(choose_from_window(&window, &mut rng).is_some());
        let empty: Vec<i32> = vec![];
        assert_eq!(choose_from_window(&empty, &mut rng), None);
        assert!(!cooldown_blocks(None, 100.0, 1));
        assert!(cooldown_blocks(Some(99.5), 100.0, 1));
        assert!(!cooldown_blocks(Some(98.0), 100.0, 1));
        assert!(!cooldown_blocks(Some(99.5), 100.0, 0));
    }
}
