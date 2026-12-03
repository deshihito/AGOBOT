//! サーバーごとの保存済み設定（GuildSettings）の純粋ロジック。
//! 元: core/support/guild_settings.py
//!
//! 対象外: KVStore の非同期読み書きそのもの。ここではメモリ上の写しの
//! 掃除（_clean）・鮮度判定・get/all_sections の解釈・update の合成規則
//! （最新への重ね合わせ、None=削除、空セクション/空ギルドの除去）と、
//! autoplay / weather / news の設定解釈を移植する。
//!
//! Python 版との差分:
//! - 時刻は monotonic 秒を呼び出し側が渡す。
//! - update の非同期ロックと読み直しは配線側の責務。ここでは「読み直した
//!   最新ギルド値 + 変更分 → 書き戻す値と返り値」を純関数で表す。

use super::common::Json;

pub const NAMESPACE: &str = "guild_settings";

/// 外部（Web ダッシュボード等）の書き換えを取り込む間隔（秒）。
pub const RELOAD_INTERVAL: f64 = 60.0;

fn obj_get<'a>(value: &'a Json, key: &str) -> Option<&'a Json> {
    value.get(key)
}

fn as_bool(value: Option<&Json>) -> Option<bool> {
    match value {
        Some(Json::Bool(b)) => Some(*b),
        _ => None,
    }
}

/// Python の isinstance(v, int): bool も int として通る（True=1）。
fn as_py_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Bool(b)) => Some(*b as i64),
        _ => None,
    }
}

fn as_nonempty_str(value: Option<&Json>) -> Option<&str> {
    match value {
        Some(Json::Str(s)) if !s.is_empty() => Some(s),
        _ => None,
    }
}

/// _clean: ギルド単位の値が dict のものだけ残す。
pub fn clean_data(data: &Json) -> Json {
    match data {
        Json::Obj(pairs) => Json::Obj(
            pairs
                .iter()
                .filter(|(_, v)| matches!(v, Json::Obj(_)))
                .cloned()
                .collect(),
        ),
        _ => Json::Obj(Vec::new()),
    }
}

/// メモリ上の写しの状態（Python 版 GuildSettings の _data/_loaded/_loaded_at）。
#[derive(Debug, Clone, PartialEq)]
pub struct GuildSettingsState {
    /// {guild_id: {section: {...}}}（掃除済み）。
    pub data: Json,
    pub loaded: bool,
    pub loaded_at: Option<f64>,
    pub reload_interval: f64,
}

impl GuildSettingsState {
    /// ローカルの控えから初期化する（Python 版 __init__）。
    pub fn new(local: &Json) -> Self {
        GuildSettingsState {
            data: clean_data(local),
            loaded: false,
            loaded_at: None,
            reload_interval: RELOAD_INTERVAL,
        }
    }

    /// _is_fresh: 読み直し済みで、間隔内なら True。
    pub fn is_fresh(&self, now: f64) -> bool {
        match (self.loaded, self.loaded_at) {
            (true, Some(at)) => now - at < self.reload_interval,
            _ => false,
        }
    }

    /// ensure_loaded の読み直し結果を反映する。remote が None（読み直し
    /// 失敗）のときは手元の控えのまま、loaded フラグだけ進める。
    pub fn note_loaded(&mut self, remote: Option<&Json>, now: f64) {
        if let Some(remote) = remote {
            self.data = clean_data(remote);
        }
        self.loaded = true;
        self.loaded_at = Some(now);
    }

    /// get: 設定の写しを返す（未設定なら空の dict）。
    pub fn get(&self, guild_id: i64, section: &str) -> Json {
        let key = guild_id.to_string();
        match self.data.get(&key).and_then(|g| g.get(section)) {
            Some(value) => value.clone(),
            None => Json::Obj(Vec::new()),
        }
    }

    /// all_sections: 全サーバー分の1セクションを {guild_id: 設定} で返す。
    /// セクション値が dict のギルドだけが対象。
    pub fn all_sections(&self, section: &str) -> Vec<(String, Json)> {
        let mut out = Vec::new();
        if let Json::Obj(guilds) = &self.data {
            for (guild_id, sections) in guilds {
                if let Some(value) = sections.get(section) {
                    if matches!(value, Json::Obj(_)) {
                        out.push((guild_id.clone(), value.clone()));
                    }
                }
            }
        }
        out
    }
}

/// update の書き戻し先（kv.set / kv.delete のどちらになるか）。
#[derive(Debug, Clone, PartialEq)]
pub enum UpdateEffect {
    /// ギルド値を保存する。
    SetGuild(Json),
    /// ギルド値が空になったので削除する。
    DeleteGuild,
}

/// update の合成規則: 最新のギルド値に変更だけを重ねる。
///
/// - values の値が None の項目は削除する（Python 版の None 渡し）。
/// - セクションが空になったらセクション自体を外す。
/// - 戻り値は (書き戻すギルド値の有無と内容, 呼び出し側へ返すセクション写し)。
pub fn apply_update(
    latest: &Json,
    section: &str,
    values: &[(String, Option<Json>)],
) -> (UpdateEffect, Json) {
    let mut guild: Vec<(String, Json)> = match latest {
        Json::Obj(pairs) => pairs.clone(),
        _ => Vec::new(),
    };
    let mut current: Vec<(String, Json)> = match guild
        .iter()
        .find(|(k, _)| k == section)
        .map(|(_, v)| v.clone())
    {
        Some(Json::Obj(pairs)) => pairs,
        _ => Vec::new(),
    };
    for (name, value) in values {
        match value {
            None => current.retain(|(k, _)| k != name),
            Some(v) => {
                if let Some(slot) = current.iter_mut().find(|(k, _)| k == name) {
                    slot.1 = v.clone();
                } else {
                    current.push((name.clone(), v.clone()));
                }
            }
        }
    }
    let result = Json::Obj(current.clone());
    if current.is_empty() {
        guild.retain(|(k, _)| k != section);
    } else if let Some(slot) = guild.iter_mut().find(|(k, _)| k == section) {
        slot.1 = result.clone();
    } else {
        guild.push((section.to_string(), result.clone()));
    }
    if guild.is_empty() {
        (UpdateEffect::DeleteGuild, result)
    } else {
        (UpdateEffect::SetGuild(Json::Obj(guild)), result)
    }
}

// ---------------------------------------------------------------- 代打ち
pub const AUTOPLAY_SECTION: &str = "autoplay";
pub const AUTOPLAY_DEFAULT_ENABLED: bool = true;

/// autoplay_enabled: 既定はオン。enabled が bool のときだけ保存値を使う。
/// raw は autoplay セクションの値（store.get の戻り）。
/// guild_id が None の経路は呼び出し側で AUTOPLAY_DEFAULT_ENABLED を使う。
pub fn autoplay_enabled(raw: &Json) -> bool {
    as_bool(obj_get(raw, "enabled")).unwrap_or(AUTOPLAY_DEFAULT_ENABLED)
}

// ---------------------------------------------------------------- 天気
pub const WEATHER_SECTION: &str = "weather";

#[derive(Debug, Clone, PartialEq, Default)]
pub struct WeatherSettings {
    pub default_area: Option<String>,
    pub post_enabled: bool,
    /// Python 版は isinstance(int) 判定のため bool も 1/0 として通る。
    pub post_channel_id: Option<i64>,
    pub post_time: Option<String>,
    pub posted_date: Option<String>,
}

/// weather_settings: 既定値で補った天気設定。
pub fn weather_settings(raw: &Json) -> WeatherSettings {
    WeatherSettings {
        default_area: as_nonempty_str(obj_get(raw, "default_area")).map(str::to_string),
        post_enabled: as_bool(obj_get(raw, "post_enabled")).unwrap_or(false),
        post_channel_id: as_py_int(obj_get(raw, "post_channel_id")),
        post_time: as_nonempty_str(obj_get(raw, "post_time")).map(str::to_string),
        posted_date: as_nonempty_str(obj_get(raw, "posted_date")).map(str::to_string),
    }
}

/// "HH:MM" を (時, 分) に読む。Python 版は int(part) の例外を握って None。
/// int() が通す前後の空白は trim で寄せる（空白入りの保存値は通常無い）。
fn parse_post_time(text: &str) -> Option<(u32, u32)> {
    let mut parts = text.split(':');
    let hour: i64 = parts.next()?.trim().parse().ok()?;
    let minute: i64 = parts.next()?.trim().parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((hour as u32, minute as u32))
}

/// weather_post_due: 定時投稿すべきなら投稿先チャンネル ID。
/// today は "YYYY-MM-DD"、(hour, minute) は JST の現在時刻。
pub fn weather_post_due(raw: &Json, today: &str, hour: u32, minute: u32) -> Option<i64> {
    let settings = weather_settings(raw);
    if !settings.post_enabled {
        return None;
    }
    let channel_id = settings.post_channel_id?;
    let post_time = settings.post_time.as_deref()?;
    if settings.posted_date.as_deref() == Some(today) {
        return None;
    }
    let (post_hour, post_minute) = parse_post_time(post_time)?;
    if (hour, minute) < (post_hour, post_minute) {
        return None;
    }
    Some(channel_id)
}

// ---------------------------------------------------------------- ニュース
pub const NEWS_SECTION: &str = "news";
pub const NEWS_SEEN_LIMIT: usize = 60;
pub const MAX_CUSTOM_FEEDS: usize = 3;

#[derive(Debug, Clone, PartialEq)]
pub struct CustomFeed {
    pub name: String,
    pub url: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NewsSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub feeds: Vec<String>,
    pub seen: Vec<String>,
    pub custom_feeds: Vec<CustomFeed>,
    pub custom_seen: Vec<String>,
    pub custom_seeded: Vec<String>,
}

fn clean_str_list(value: Option<&Json>, limit: Option<usize>, keep_head: bool) -> Vec<String> {
    let mut out: Vec<String> = match value {
        Some(Json::Arr(items)) => items
            .iter()
            .filter_map(|item| match item {
                Json::Str(s) if !s.is_empty() => Some(s.clone()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    };
    if let Some(limit) = limit {
        if out.len() > limit {
            if keep_head {
                out.truncate(limit);
            } else {
                out = out.split_off(out.len() - limit);
            }
        }
    }
    out
}

/// news_settings: 既定値で補ったニュース通知設定。
pub fn news_settings(raw: &Json) -> NewsSettings {
    let feeds_clean = clean_str_list(obj_get(raw, "feeds"), None, true);
    let feeds = if feeds_clean.is_empty() {
        vec!["top".to_string()]
    } else {
        feeds_clean
    };
    let mut custom_feeds = Vec::new();
    if let Some(Json::Arr(entries)) = obj_get(raw, "custom_feeds") {
        for entry in entries {
            let (Some(name), Some(url)) = (entry.get("name"), entry.get("url")) else {
                continue;
            };
            let (Json::Str(name), Json::Str(url)) = (name, url) else {
                continue;
            };
            let name = name.trim();
            if name.is_empty() || !(url.starts_with("https://") || url.starts_with("http://")) {
                continue;
            }
            custom_feeds.push(CustomFeed {
                name: name.chars().take(50).collect(),
                url: url.trim().chars().take(500).collect(),
            });
            if custom_feeds.len() >= MAX_CUSTOM_FEEDS {
                break;
            }
        }
    }
    NewsSettings {
        enabled: as_bool(obj_get(raw, "enabled")).unwrap_or(false),
        channel_id: as_py_int(obj_get(raw, "channel_id")),
        feeds,
        seen: clean_str_list(obj_get(raw, "seen"), Some(NEWS_SEEN_LIMIT), false),
        custom_feeds,
        custom_seen: clean_str_list(obj_get(raw, "custom_seen"), Some(NEWS_SEEN_LIMIT), false),
        custom_seeded: clean_str_list(obj_get(raw, "custom_seeded"), Some(MAX_CUSTOM_FEEDS), true),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    fn s(v: &str) -> Json {
        Json::Str(v.to_string())
    }

    #[test]
    fn clean_drops_non_dict_guilds() {
        // オラクル: {"1": {"a": {}}, "2": "x", 3: {"b": {}}, "4": None}
        // → dict の値だけが残る（キーは文字列化されるが Json では文字列前提）
        let data = obj(vec![
            ("1", obj(vec![("a", obj(vec![]))])),
            ("2", s("x")),
            ("3", obj(vec![("b", obj(vec![]))])),
            ("4", Json::Null),
        ]);
        let cleaned = clean_data(&data);
        assert_eq!(
            cleaned,
            obj(vec![
                ("1", obj(vec![("a", obj(vec![]))])),
                ("3", obj(vec![("b", obj(vec![]))])),
            ])
        );
        assert_eq!(clean_data(&Json::Null), obj(vec![]));
    }

    #[test]
    fn freshness_window() {
        let mut state = GuildSettingsState::new(&Json::Null);
        assert!(!state.is_fresh(0.0));
        state.note_loaded(None, 100.0);
        assert!(state.is_fresh(100.0));
        assert!(state.is_fresh(159.9));
        assert!(!state.is_fresh(160.0));
    }

    #[test]
    fn update_merges_onto_latest() {
        // オラクル update_seq: ローカルの古い写しではなく、保存先の最新
        // （Web 側が書き換えた値）の上に重なる
        let mut state = GuildSettingsState::new(&Json::Null);
        let (effect, result) = apply_update(
            &Json::Null,
            "auth",
            &[("role_id".into(), Some(Json::Int(123)))],
        );
        assert_eq!(result, obj(vec![("role_id", Json::Int(123))]));
        assert_eq!(
            effect,
            UpdateEffect::SetGuild(obj(vec![("auth", obj(vec![("role_id", Json::Int(123))]))]))
        );
        state.data = obj(vec![(
            "10",
            obj(vec![("auth", obj(vec![("role_id", Json::Int(123))]))]),
        )]);

        let latest = obj(vec![
            (
                "auth",
                obj(vec![("role_id", Json::Int(999)), ("extra", s("web"))]),
            ),
            ("other", obj(vec![("x", Json::Int(1))])),
        ]);
        let (_, result) = apply_update(
            &latest,
            "auth",
            &[("enabled".into(), Some(Json::Bool(true)))],
        );
        assert_eq!(
            result,
            obj(vec![
                ("role_id", Json::Int(999)),
                ("extra", s("web")),
                ("enabled", Json::Bool(true)),
            ])
        );
        // None を渡すと項目が消える（latest はギルド全体の形で渡す）
        let latest2 = obj(vec![
            ("auth", result.clone()),
            ("other", obj(vec![("x", Json::Int(1))])),
        ]);
        let (_, result) = apply_update(&latest2, "auth", &[("role_id".into(), None)]);
        assert_eq!(
            result,
            obj(vec![("extra", s("web")), ("enabled", Json::Bool(true))])
        );
        // セクションが空になるとギルドから外れ、他セクションは残る
        let (effect, result) = apply_update(
            &latest,
            "auth",
            &[("role_id".into(), None), ("extra".into(), None)],
        );
        assert_eq!(result, obj(vec![]));
        assert_eq!(
            effect,
            UpdateEffect::SetGuild(obj(vec![("other", obj(vec![("x", Json::Int(1))]))]))
        );
        // ギルド全体が空なら削除
        let (effect, _) = apply_update(&obj(vec![]), "auth", &[("x".into(), None)]);
        assert_eq!(effect, UpdateEffect::DeleteGuild);
    }

    #[test]
    fn get_and_all_sections() {
        let state = GuildSettingsState::new(&obj(vec![
            (
                "10",
                obj(vec![
                    ("auth", obj(vec![("role_id", Json::Int(1))])),
                    ("other", obj(vec![("x", Json::Int(1))])),
                ]),
            ),
            ("11", obj(vec![("other", s("not-a-dict"))])),
        ]));
        assert_eq!(state.get(10, "auth"), obj(vec![("role_id", Json::Int(1))]));
        assert_eq!(state.get(10, "missing"), obj(vec![]));
        assert_eq!(state.get(99, "auth"), obj(vec![]));
        // all_sections は dict のセクションだけ
        assert_eq!(
            state.all_sections("other"),
            vec![("10".to_string(), obj(vec![("x", Json::Int(1))]))]
        );
    }

    #[test]
    fn autoplay_defaults_on() {
        // オラクル: 未設定/壊れた値は既定オン、bool の false だけが効く
        assert!(autoplay_enabled(&obj(vec![])));
        assert!(!autoplay_enabled(&obj(vec![(
            "enabled",
            Json::Bool(false)
        )])));
        assert!(autoplay_enabled(&obj(vec![("enabled", s("yes"))])));
        assert!(autoplay_enabled(&Json::Null));
    }

    #[test]
    fn weather_settings_cleaning() {
        // オラクル weather_1 / weather_2（post_channel_id の bool は
        // isinstance(int) で通って 1 になる）
        let raw = obj(vec![
            ("default_area", s("130000")),
            ("post_enabled", Json::Bool(true)),
            ("post_channel_id", Json::Int(555)),
            ("post_time", s("07:30")),
            ("posted_date", s("2026-12-01")),
            ("junk", Json::Int(1)),
        ]);
        assert_eq!(
            weather_settings(&raw),
            WeatherSettings {
                default_area: Some("130000".into()),
                post_enabled: true,
                post_channel_id: Some(555),
                post_time: Some("07:30".into()),
                posted_date: Some("2026-12-01".into()),
            }
        );
        let raw2 = obj(vec![
            ("default_area", s("")),
            ("post_enabled", s("yes")),
            ("post_channel_id", Json::Bool(true)),
        ]);
        assert_eq!(
            weather_settings(&raw2),
            WeatherSettings {
                default_area: None,
                post_enabled: false,
                post_channel_id: Some(1),
                post_time: None,
                posted_date: None,
            }
        );
    }

    #[test]
    fn weather_post_due_cases() {
        // オラクル due_*: 07:29 は不可、07:30 ちょうど・23:59 は可、
        // 投稿済みの日は不可
        let raw = obj(vec![
            ("post_enabled", Json::Bool(true)),
            ("post_channel_id", Json::Int(555)),
            ("post_time", s("07:30")),
            ("posted_date", s("2026-12-01")),
        ]);
        assert_eq!(weather_post_due(&raw, "2026-12-02", 7, 29), None);
        assert_eq!(weather_post_due(&raw, "2026-12-02", 7, 30), Some(555));
        assert_eq!(weather_post_due(&raw, "2026-12-02", 23, 59), Some(555));
        assert_eq!(weather_post_due(&raw, "2026-12-01", 8, 0), None);
        // 壊れた時刻・無効設定は不可
        let bad = obj(vec![
            ("post_enabled", Json::Bool(true)),
            ("post_channel_id", Json::Int(555)),
            ("post_time", s("7時半")),
        ]);
        assert_eq!(weather_post_due(&bad, "2026-12-02", 8, 0), None);
        assert_eq!(weather_post_due(&obj(vec![]), "2026-12-02", 8, 0), None);
    }

    #[test]
    fn news_settings_cleaning() {
        // オラクル news_1: feeds の空文字・数値は落ち、seen は末尾60件、
        // custom_feeds は検証を通った3件（名前は trim+50字、URL は500字）
        let seen: Vec<Json> = (0..70).map(|i| s(&format!("L{i}"))).collect();
        let raw = obj(vec![
            ("enabled", Json::Bool(true)),
            ("channel_id", Json::Int(777)),
            (
                "feeds",
                Json::Arr(vec![s("top"), s(""), s("sports"), Json::Int(3)]),
            ),
            ("seen", Json::Arr(seen)),
            (
                "custom_feeds",
                Json::Arr(vec![
                    obj(vec![
                        ("name", s("  My Feed  ")),
                        ("url", s("https://example.com/rss")),
                    ]),
                    obj(vec![("name", s("")), ("url", s("https://x.example.com"))]),
                    obj(vec![("name", s("Bad")), ("url", s("ftp://example.com"))]),
                    obj(vec![
                        ("name", s("B")),
                        (
                            "url",
                            s(&format!("http://b.example.com/{}", "a".repeat(600))),
                        ),
                    ]),
                    obj(vec![("name", s("C")), ("url", s("https://c.example.com"))]),
                    s("notdict"),
                ]),
            ),
            ("custom_seen", Json::Arr(vec![s("a"), s("b"), Json::Int(5)])),
            (
                "custom_seeded",
                Json::Arr(vec![s("u1"), s("u2"), s("u3"), s("u4")]),
            ),
        ]);
        let settings = news_settings(&raw);
        assert!(settings.enabled);
        assert_eq!(settings.channel_id, Some(777));
        assert_eq!(
            settings.feeds,
            vec!["top".to_string(), "sports".to_string()]
        );
        assert_eq!(settings.seen.len(), 60);
        assert_eq!(settings.seen[0], "L10");
        assert_eq!(settings.seen[59], "L69");
        assert_eq!(settings.custom_feeds.len(), 3);
        assert_eq!(settings.custom_feeds[0].name, "My Feed");
        assert_eq!(settings.custom_feeds[1].url.chars().count(), 500);
        assert_eq!(settings.custom_feeds[2].name, "C");
        assert_eq!(settings.custom_seen, vec!["a".to_string(), "b".to_string()]);
        assert_eq!(
            settings.custom_seeded,
            vec!["u1".to_string(), "u2".to_string(), "u3".to_string()]
        );
        // 既定値（オラクル news_2）
        let defaults = news_settings(&Json::Null);
        assert!(!defaults.enabled);
        assert_eq!(defaults.feeds, vec!["top".to_string()]);
        assert!(defaults.seen.is_empty() && defaults.custom_feeds.is_empty());
    }
}
