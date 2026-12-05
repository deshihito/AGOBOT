//! 音楽機能の純粋ロジック（URL 判定・FFmpeg フィルタ構築・ID 符号化・
//! EQ 表・再生履歴ストアと自動再生の選曲・プレイリスト保存形式・
//! Activity スナップショット・復旧スナップショットのシリアライズ）。
//! 元: core/vc/music/common.py / history.py / autoplay.py /
//! music_activity.py / playlists.py / restore.py
//!
//! 対象外: yt-dlp による取得・再生そのもの、Discord 配線、
//! 履歴ストア／復旧スナップショットの JSON ファイル読み書きそのもの
//! （保存形式へのシリアライズ・復元形式のパースまでをここで担い、
//! 実ファイル I/O は配線側の責務）、
//! Spotify/SoundCloud プレイリストの取得（URL 判定と、Spotify の
//! 曲目→キュー項目変換だけを移植。埋め込みページの取得・解析は配線側）。
//!
//! Python 版との差分:
//! - decode_full_id は 192 ビットを超える入力で上位が落ちる
//!   （Python は任意精度。実 ID は 64 ビット範囲なので通常は一致）。
//! - niconico 判定の `\d` は ASCII 数字のみ（Python は Unicode 10 進数字）。
//! - 履歴ストアの flush は「フラッシュすべきか」の判定までで、
//!   実書き込みは配線側の責務。

use std::collections::HashSet;

// ---------------------------------------------------------------- 共通定数
/// BASE62 の文字表（common.py の BASE62）。
pub const BASE62: &str = "0123456789abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ";
/// キューの上限曲数。
pub const MAX_QUEUE_SIZE: usize = 50;
/// プレイリスト読み込みの上限曲数。
pub const MAX_PLAYLIST_ITEMS: usize = 50;
/// TTS 連携時の最大文字数（common.py の MAX_TTS_CHARS）。
pub const MAX_TTS_CHARS: usize = 300;
/// 再生速度の下限。
pub const MIN_PLAYBACK_SPEED: f64 = 0.5;
/// 再生速度の上限。
pub const MAX_PLAYBACK_SPEED: f64 = 64.0;
/// 音楽パネルのタイムアウト秒。
pub const PANEL_TIMEOUT_SECONDS: u64 = 900;
/// 復旧スナップショットの定期保存間隔（秒）。
pub const SNAPSHOT_INTERVAL_SECONDS: f64 = 30.0;

/// ループモードの選択肢（LOOP_CHOICES: (表示名, 値)）。
pub const LOOP_CHOICES: [(&str, &str); 3] = [
    ("OFF", "off"),
    ("1曲を繰り返す", "track"),
    ("キュー全体を繰り返す", "queue"),
];
/// プレイリスト操作の選択肢（PLAYLIST_ACTION_CHOICES）。
pub const PLAYLIST_ACTION_CHOICES: [(&str, &str); 4] = [
    ("保存", "save"),
    ("一覧", "list"),
    ("再生", "play"),
    ("削除", "delete"),
];
/// プレイリスト範囲の選択肢（PLAYLIST_SCOPE_CHOICES）。
pub const PLAYLIST_SCOPE_CHOICES: [(&str, &str); 2] = [("自分", "me"), ("サーバー", "server")];

/// カスタム音響フィルタで許可される FFmpeg フィルタ名
/// （SAFE_CUSTOM_AUDIO_FILTERS）。
pub const SAFE_CUSTOM_AUDIO_FILTERS: [&str; 15] = [
    "acompressor",
    "aecho",
    "alimiter",
    "apulsator",
    "bass",
    "dynaudnorm",
    "equalizer",
    "extrastereo",
    "highpass",
    "lowpass",
    "loudnorm",
    "treble",
    "tremolo",
    "vibrato",
    "volume",
];

/// 通常 EQ のうち FFmpeg 側で処理するプリセット名
/// （FFMPEG_REALTIME_PRESETS のキー）。
pub const FFMPEG_REALTIME_PRESET_KEYS: [&str; 7] = [
    "bass",
    "echo",
    "hall",
    "vocal",
    "superbass",
    "live",
    "rotate",
];

/// EQ プリセット名から FFmpeg フィルタ文字列を引く。
pub fn eq_setting(key: &str) -> Option<Option<&'static str>> {
    EQ_SETTINGS.iter().find(|(k, _)| *k == key).map(|(_, v)| *v)
}

/// 通常 EQ（FFmpeg 処理）かどうか。
pub fn is_ffmpeg_realtime_preset(key: &str) -> bool {
    FFMPEG_REALTIME_PRESET_KEYS.contains(&key)
}

// ---------------------------------------------------------------- URL 判定
fn starts_with_ci(text: &str, prefix: &str) -> bool {
    text.len() >= prefix.len() && text[..prefix.len()].eq_ignore_ascii_case(prefix)
}

/// SoundCloud の URL なら "set"（プレイリスト）か "track"（単曲）。
/// 元: common.py の soundcloud_url_kind（正規表現は手続き的に再現）。
pub fn soundcloud_url_kind(value: &str) -> Option<&'static str> {
    let text = value.trim();
    // ^https?://(?:[a-z0-9-]+\.)?soundcloud\.com/ （大文字小文字を区別しない）
    let rest = if starts_with_ci(text, "https://") {
        &text[8..]
    } else if starts_with_ci(text, "http://") {
        &text[7..]
    } else {
        return None;
    };
    let matched = if starts_with_ci(rest, "soundcloud.com/") {
        true
    } else {
        // サブドメイン部 [a-z0-9-]+\.
        let dot = rest.find('.')?;
        let sub = &rest[..dot];
        !sub.is_empty()
            && sub.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')
            && starts_with_ci(&rest[dot + 1..], "soundcloud.com/")
    };
    if !matched {
        return None;
    }
    // Python: text.split("soundcloud.com", 1)[-1]（大文字小文字を区別する分割）
    let path = match text.find("soundcloud.com") {
        Some(i) => &text[i + "soundcloud.com".len()..],
        None => text,
    };
    if path.contains("/sets/") {
        Some("set")
    } else {
        Some("track")
    }
}

/// ニコニコ動画の動画 URL なら "track"。
/// 元: common.py の niconico_url_kind。
pub fn niconico_url_kind(value: &str) -> Option<&'static str> {
    let text = value.trim();
    let rest = if starts_with_ci(text, "https://") {
        &text[8..]
    } else if starts_with_ci(text, "http://") {
        &text[7..]
    } else {
        return None;
    };
    let after = if starts_with_ci(rest, "www.nicovideo.jp/watch/") {
        &rest["www.nicovideo.jp/watch/".len()..]
    } else if starts_with_ci(rest, "nico.ms/") {
        &rest["nico.ms/".len()..]
    } else {
        return None;
    };
    // ([a-z]{0,2}\d+) : 英字 0〜2 文字 + 数字 1 文字以上（正規表現の一致のみ要る）
    let chars: Vec<char> = after.chars().collect();
    let mut i = 0;
    let mut letters = 0;
    while i < chars.len() && letters < 2 && chars[i].is_ascii_alphabetic() {
        i += 1;
        letters += 1;
    }
    // 英字が 3 文字以上続く場合は {0,2} の範囲で切り直して数字に当てる
    let mut digits = 0;
    let mut j = i;
    while j < chars.len() && chars[j].is_ascii_digit() {
        j += 1;
        digits += 1;
    }
    if digits == 0 && letters > 0 {
        // 英字を 1 文字（または 0 文字）にして数字が続く形も試す
        for back in 1..=letters {
            let mut d = 0;
            let mut k = i - back;
            while k < chars.len() && chars[k].is_ascii_digit() {
                k += 1;
                d += 1;
            }
            if d > 0 {
                digits = d;
                break;
            }
        }
    }
    if digits > 0 {
        Some("track")
    } else {
        None
    }
}

/// Spotify プレイリスト URL からプレイリスト ID を取り出す。
/// 元: sources.py の _spotify_playlist_id（SPOTIFY_PLAYLIST_RE の search）。
pub fn spotify_playlist_id(value: &str) -> Option<String> {
    let text = value.trim();
    let lower = text.to_lowercase();
    let mut search_from = 0;
    while let Some(pos) = lower[search_from..].find("open.spotify.com/") {
        let host_start = search_from + pos;
        // 直前が https?:// であること
        let scheme_ok = (host_start >= 8 && &lower[host_start - 8..host_start] == "https://")
            || (host_start >= 7 && &lower[host_start - 7..host_start] == "http://");
        if scheme_ok {
            let mut rest = &text[host_start + "open.spotify.com/".len()..];
            let rest_lower = rest.to_lowercase();
            if rest_lower.starts_with("intl-") {
                if let Some(slash) = rest.find('/') {
                    rest = &rest[slash + 1..];
                } else {
                    rest = "";
                }
            }
            if rest.len() >= 9 && rest[..9].eq_ignore_ascii_case("playlist/") {
                let cap: String = rest[9..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric())
                    .collect();
                if !cap.is_empty() {
                    return Some(cap);
                }
            }
        }
        search_from = host_start + 1;
    }
    None
}

/// Spotify プレイリストの埋め込みページ URL（認証不要で曲目 JSON が
/// 取れる形式。配線側がこの URL を取得して __NEXT_DATA__ を解析する）。
pub fn spotify_embed_url(playlist_id: &str) -> String {
    format!("https://open.spotify.com/embed/playlist/{playlist_id}?utm_source=generator")
}

/// Spotify の 1 曲をキュー項目（入力, タイトル）へ変換する。
/// 元: sources.py の get_spotify_playlist_entries の変換部。
/// 入力は `ytsearch1:{曲名} {アーティスト}`、タイトルは
/// `{曲名} — {アーティスト}`（アーティストが無ければ曲名のみ）。
/// artists は ", " 連結済みの文字列。
pub fn spotify_queue_entry(name: &str, artists: &str) -> (String, String) {
    let query = format!("{name} {artists}").trim().to_string();
    let title = if artists.is_empty() {
        name.to_string()
    } else {
        format!("{name} — {artists}")
    };
    (format!("ytsearch1:{query}"), title)
}

// ---------------------------------------------------------------- FFmpeg まわり
/// 0.5〜2.0 の atempo を連結し、FFmpeg で最大 64 倍速を表現する。
/// 元: common.py の build_atempo_filters。
pub fn build_atempo_filters(speed: f64) -> Vec<String> {
    let mut remaining = speed.clamp(MIN_PLAYBACK_SPEED, MAX_PLAYBACK_SPEED);
    let mut filters = Vec::new();
    while remaining > 2.0 {
        filters.push("atempo=2.0".to_string());
        remaining /= 2.0;
    }
    filters.push(format!("atempo={remaining:.6}"));
    filters
}

/// ファイル・ネットワーク入力を許す FFmpeg フィルタを拒否する。
/// 元: common.py の is_safe_custom_audio_filter。
pub fn is_safe_custom_audio_filter(filter_text: &str) -> bool {
    if filter_text.is_empty()
        || filter_text
            .chars()
            .any(|c| matches!(c, '\n' | '\r' | ';' | '|'))
    {
        return false;
    }
    for part in filter_text.split(',') {
        let name = part.split('=').next().unwrap_or("").trim();
        if !SAFE_CUSTOM_AUDIO_FILTERS.contains(&name) {
            return false;
        }
    }
    true
}

/// yt-dlp が使った安全な HTTP ヘッダーを FFmpeg へ引き継ぐ文字列にする。
/// 元: common.py の build_ffmpeg_headers。
pub fn build_ffmpeg_headers(headers: &[(&str, &str)]) -> String {
    let mut lines = Vec::new();
    for (name, value) in headers {
        if name.is_empty() || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            continue;
        }
        let safe_value: String = value.chars().filter(|c| *c != '\r' && *c != '\n').collect();
        lines.push(format!("{name}: {safe_value}"));
    }
    let mut out = lines.join("\r\n");
    if !lines.is_empty() {
        out.push_str("\r\n");
    }
    out
}

/// 操作者がボットの接続中 VC のメンバーかどうか。
/// 元: common.py の is_same_voice_channel（メンバー一覧が取れる場合は
/// それを正とし、取れない場合は操作者の参加中チャンネルと比べる）。
pub fn is_same_voice_channel(
    user_id: Option<u64>,
    vc_channel_id: Option<u64>,
    member_ids: Option<&[u64]>,
    user_voice_channel_id: Option<u64>,
) -> bool {
    let (Some(uid), Some(vc_ch)) = (user_id, vc_channel_id) else {
        return false;
    };
    if let Some(members) = member_ids {
        return members.contains(&uid);
    }
    user_voice_channel_id == Some(vc_ch)
}

// ---------------------------------------------------------------- 62 進 ID
/// サーバー・チャンネル・メッセージの 3 つの ID を 1 つの 62 進数に統合。
/// 元: common.py の encode_full_id。
pub fn encode_full_id(guild_id: u64, channel_id: u64, message_id: u64) -> String {
    let mut limbs = [message_id, channel_id, guild_id];
    if limbs.iter().all(|&x| x == 0) {
        return "0".to_string();
    }
    let mut digits = Vec::new();
    while limbs.iter().any(|&x| x != 0) {
        let mut rem: u128 = 0;
        for i in (0..3).rev() {
            let cur = (rem << 64) | limbs[i] as u128;
            limbs[i] = (cur / 62) as u64;
            rem = cur % 62;
        }
        digits.push(BASE62.as_bytes()[rem as usize]);
    }
    digits.reverse();
    String::from_utf8(digits).expect("base62 digits are ascii")
}

/// 62 進数からギルド ID, チャンネル ID, メッセージ ID を復元。
/// 元: common.py の decode_full_id。不正な文字では None
/// （Python は ValueError）。
pub fn decode_full_id(b62_id: &str) -> Option<(u64, u64, u64)> {
    let mut limbs = [0u64; 3];
    for c in b62_id.chars() {
        let v = BASE62.find(c)? as u128;
        let mut carry = v;
        for limb in limbs.iter_mut() {
            let cur = *limb as u128 * 62 + carry;
            *limb = cur as u64;
            carry = cur >> 64;
        }
    }
    Some((limbs[2], limbs[1], limbs[0]))
}

// ---------------------------------------------------------------- 検索表示
/// 検索結果の長さ表示（search.py の duration 整形）。
/// 0 は「不明」。Python の divmod（負数でも床除算）に合わせる。
pub fn format_search_duration(duration_sec: i64) -> String {
    if duration_sec == 0 {
        return "不明".to_string();
    }
    let m = duration_sec.div_euclid(60);
    let s = duration_sec.rem_euclid(60);
    format!("{m}:{s:02}")
}

/// 検索結果セレクトのラベル（100 文字を超えたら 97 文字 + "..."）。
pub fn search_option_label(index: usize, title: &str) -> String {
    let label = format!("{}. {title}", index + 1);
    if label.chars().count() > 100 {
        let truncated: String = label.chars().take(97).collect();
        format!("{truncated}...")
    } else {
        label
    }
}
/// EQ プリセット（common.py の EQ_SETTINGS を機械転記）。
pub const EQ_SETTINGS: [(&str, Option<&str>); 11] = [
    ("flat", None),
    ("wfs", Some("wfs")),
    ("bass", Some("bass=g=10,dynaudnorm")),
    ("echo", Some("aecho=0.8:0.8:200:0.4")),
    ("hall", Some("extrastereo=m=2.5")),
    ("vocal", Some("firequalizer=gain_entry='entry(100, -5); entry(1000, 5); entry(4000, 5); entry(8000, 0)'")),
    ("superbass", Some("firequalizer=gain_entry='entry(31, 15); entry(62, 10); entry(125, 5)'")),
    ("live", Some("aecho=0.8:0.88:60:0.4,lowpass=f=15000,surround,extrastereo=m=1.5")),
    ("rotate", Some("apulsator=hz=0.125:amount=1")),
    ("reverb", Some("afir")),
    ("spatial", Some("asplit=2[main][hrir_dummy];[hrir_dummy]pan=4c|c0=c0|c1=c1|c2=c0|c3=c1[hrirs];[main][hrirs]headphone=map=FL|FR:hrir=multich:type=freq")),
];

// ---------------------------------------------------------------- 最小 JSON
/// 最小限の JSON 値（保存形式の解釈・生成用）。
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
    /// Python の真値判定。
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(n) => *n != 0,
            Json::Num(n) => *n != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(a) => !a.is_empty(),
            Json::Obj(o) => !o.is_empty(),
        }
    }
}

fn json_str(value: Option<&str>) -> Json {
    match value {
        Some(s) => Json::Str(s.to_string()),
        None => Json::Null,
    }
}

// ---------------------------------------------------------------- 履歴ストア
/// 履歴の肥大化防止の上限（history.py）。
pub const MAX_RECENT_PER_USER: usize = 200;
/// ユーザーごとの曲集計の上限。
pub const MAX_TRACKS_PER_USER: usize = 200;
/// 履歴を持つユーザーの上限。
pub const MAX_USERS: usize = 10_000;
/// 選曲時に 1 ユーザーから候補として見る上位曲数。
pub const HISTORY_TOP_PER_USER: usize = 25;

/// 人のリクエストが無いまま自動補充を続ける上限（autoplay.py）。
pub const MAX_CONSECUTIVE_AUTO: i64 = 10;
/// 関連曲取得の上限。
pub const RELATED_LIMIT: usize = 25;

/// キュー要素（入力, b62_id, is_yt）から履歴キーを作る。
/// 元: history.py の track_key。
pub fn track_key(source_input: Option<&str>, b62_id: Option<&str>, _is_yt: bool) -> String {
    if let Some(id) = b62_id {
        if !id.is_empty() {
            return format!("att:{id}");
        }
    }
    let text = source_input.unwrap_or("").trim();
    format!("src:{text}")
}

/// 入力からソース種別を大まかに判定する。
/// 元: history.py の source_kind。
pub fn source_kind(source_input: Option<&str>, b62_id: Option<&str>, is_yt: bool) -> &'static str {
    if let Some(id) = b62_id {
        if !id.is_empty() {
            return "file";
        }
    }
    let text = source_input.unwrap_or("").to_lowercase();
    if text.contains("soundcloud.com") {
        return "soundcloud";
    }
    if text.contains("nicovideo") || text.contains("nico.ms") {
        return "niconico";
    }
    if text.contains("spotify.com") {
        return "spotify";
    }
    if is_yt
        || text.contains("youtube.com")
        || text.contains("youtu.be")
        || text.starts_with("ytsearch")
    {
        return "youtube";
    }
    if text.starts_with("http://") || text.starts_with("https://") {
        return "other";
    }
    if is_yt {
        "youtube"
    } else {
        "other"
    }
}

/// 曲ごとの集計（history.py の tracks の 1 要素）。
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryTrack {
    pub key: String,
    pub input: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub source: String,
    pub is_yt: bool,
    pub b62_id: Option<String>,
    pub count: i64,
    pub completed: i64,
    pub skipped: i64,
    pub first_played: f64,
    pub last_played: f64,
}

/// 直近再生リストの 1 要素。
#[derive(Debug, Clone, PartialEq)]
pub struct RecentEntry {
    pub key: String,
    pub title: Option<String>,
    pub at: f64,
}

#[derive(Debug, Clone, Default)]
struct HistoryUser {
    recent: Vec<RecentEntry>,
    tracks: Vec<HistoryTrack>, // 挿入順（Python の dict 順）
}

/// ユーザーごとの再生履歴（メモリ上の意味論）。
/// 元: history.py の MusicHistoryStore（ファイル読み書きは対象外）。
#[derive(Debug, Default)]
pub struct MusicHistoryStore {
    users: Vec<(String, HistoryUser)>, // 挿入順
    /// flush() が必要になった回数（DirtyFlushMixin の判定結果）。
    pub flush_requests: u32,
    dirty: u32,
    last_flush: f64,
}

impl MusicHistoryStore {
    pub fn new(now: f64) -> Self {
        MusicHistoryStore {
            users: Vec::new(),
            flush_requests: 0,
            dirty: 0,
            last_flush: now,
        }
    }

    fn mark_dirty(&mut self, now: f64) {
        self.dirty += 1;
        if self.dirty >= 5 || now - self.last_flush >= 10.0 {
            self.dirty = 0;
            self.last_flush = now;
            self.flush_requests += 1;
        }
    }

    /// 保存済み JSON（{"users": {...}} 形式）から読み込む。
    /// 元: MusicHistoryStore._load のクリーニング規則。
    pub fn from_json(raw: &Json, now: f64) -> Self {
        let mut store = MusicHistoryStore::new(now);
        let Some(users) = raw.get("users") else {
            return store;
        };
        let Json::Obj(pairs) = users else {
            return store;
        };
        for (user_id, entry) in pairs {
            let Json::Obj(_) = entry else { continue };
            let recent = match entry.get("recent") {
                Some(Json::Arr(items)) => items
                    .iter()
                    .map(|item| RecentEntry {
                        key: match item.get("key") {
                            Some(Json::Str(s)) => s.clone(),
                            _ => String::new(),
                        },
                        title: match item.get("title") {
                            Some(Json::Str(s)) => Some(s.clone()),
                            _ => None,
                        },
                        at: match item.get("at") {
                            Some(Json::Int(n)) => *n as f64,
                            Some(Json::Num(n)) => *n,
                            _ => 0.0,
                        },
                    })
                    .collect(),
                _ => Vec::new(),
            };
            let tracks = match entry.get("tracks") {
                Some(Json::Obj(track_pairs)) => track_pairs
                    .iter()
                    .map(|(key, t)| HistoryTrack {
                        key: key.clone(),
                        input: match t.get("input") {
                            Some(Json::Str(s)) => Some(s.clone()),
                            _ => None,
                        },
                        title: match t.get("title") {
                            Some(Json::Str(s)) => Some(s.clone()),
                            _ => None,
                        },
                        artist: match t.get("artist") {
                            Some(Json::Str(s)) => Some(s.clone()),
                            _ => None,
                        },
                        source: match t.get("source") {
                            Some(Json::Str(s)) => s.clone(),
                            _ => "other".to_string(),
                        },
                        is_yt: t.get("is_yt").map(|v| v.truthy()).unwrap_or(false),
                        b62_id: match t.get("b62_id") {
                            Some(Json::Str(s)) => Some(s.clone()),
                            _ => None,
                        },
                        count: json_i64(t.get("count")),
                        completed: json_i64(t.get("completed")),
                        skipped: json_i64(t.get("skipped")),
                        first_played: json_f64(t.get("first_played")),
                        last_played: json_f64(t.get("last_played")),
                    })
                    .collect(),
                _ => Vec::new(),
            };
            store
                .users
                .push((user_id.clone(), HistoryUser { recent, tracks }));
        }
        store
    }

    /// 再生開始を 1 件記録する。元: record_play。
    #[allow(clippy::too_many_arguments)]
    pub fn record_play(
        &mut self,
        user_id: i64,
        key: &str,
        source_input: Option<&str>,
        title: Option<&str>,
        artist: Option<&str>,
        source: &str,
        is_yt: bool,
        b62_id: Option<&str>,
        at: f64,
    ) {
        if user_id == 0 || key.is_empty() {
            return;
        }
        let uid = user_id.to_string();
        let pos = match self.users.iter().position(|(k, _)| *k == uid) {
            Some(p) => p,
            None => {
                self.users.push((uid.clone(), HistoryUser::default()));
                self.users.len() - 1
            }
        };
        let entry = &mut self.users[pos].1;
        let tpos = entry.tracks.iter().position(|t| t.key == key);
        let tpos = match tpos {
            Some(p) => p,
            None => {
                entry.tracks.push(HistoryTrack {
                    key: key.to_string(),
                    input: source_input.map(str::to_string),
                    title: title.map(str::to_string),
                    artist: artist.map(str::to_string),
                    source: source.to_string(),
                    is_yt,
                    b62_id: b62_id.map(str::to_string),
                    count: 0,
                    completed: 0,
                    skipped: 0,
                    first_played: at,
                    last_played: at,
                });
                entry.tracks.len() - 1
            }
        };
        let track = &mut entry.tracks[tpos];
        track.count += 1;
        track.last_played = at;
        if let Some(t) = title {
            if !t.is_empty() {
                track.title = Some(t.to_string());
            }
        }
        if let Some(a) = artist {
            if !a.is_empty() {
                track.artist = Some(a.to_string());
            }
        }
        if let Some(s) = source_input {
            if !s.is_empty() {
                track.input = Some(s.to_string());
            }
        }
        entry.recent.push(RecentEntry {
            key: key.to_string(),
            title: title.map(str::to_string),
            at,
        });
        if entry.recent.len() > MAX_RECENT_PER_USER {
            let excess = entry.recent.len() - MAX_RECENT_PER_USER;
            entry.recent.drain(..excess);
        }
        if entry.tracks.len() > MAX_TRACKS_PER_USER {
            // 最も長く再生されていない曲から間引く（安定ソート）。
            let excess = entry.tracks.len() - MAX_TRACKS_PER_USER;
            let mut order: Vec<usize> = (0..entry.tracks.len()).collect();
            order.sort_by(|&a, &b| {
                entry.tracks[a]
                    .last_played
                    .partial_cmp(&entry.tracks[b].last_played)
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut remove: Vec<bool> = vec![false; entry.tracks.len()];
            for &idx in order.iter().take(excess) {
                remove[idx] = true;
            }
            let mut kept = Vec::new();
            for (i, t) in entry.tracks.drain(..).enumerate() {
                if !remove[i] {
                    kept.push(t);
                }
            }
            entry.tracks = kept;
        }
        if self.users.len() > MAX_USERS {
            let excess = self.users.len() - MAX_USERS;
            let mut last_active: Vec<f64> = self
                .users
                .iter()
                .map(|(_, u)| {
                    u.tracks
                        .iter()
                        .map(|t| t.last_played)
                        .fold(0.0f64, f64::max)
                })
                .collect();
            // 安定ソートで古い順に excess 件を落とす
            let mut order: Vec<usize> = (0..self.users.len()).collect();
            order.sort_by(|&a, &b| {
                last_active[a]
                    .partial_cmp(&last_active[b])
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            let mut remove = vec![false; self.users.len()];
            for &idx in order.iter().take(excess) {
                remove[idx] = true;
            }
            let mut kept = Vec::new();
            for (i, u) in self.users.drain(..).enumerate() {
                if !remove[i] {
                    kept.push(u);
                }
            }
            self.users = kept;
            last_active.clear();
        }
        self.mark_dirty(at);
    }

    /// 再生の終わり方を記録する。元: record_outcome。
    pub fn record_outcome(&mut self, user_id: i64, key: &str, completed: bool, now: f64) {
        if user_id == 0 || key.is_empty() {
            return;
        }
        let uid = user_id.to_string();
        let Some((_, entry)) = self.users.iter_mut().find(|(k, _)| *k == uid) else {
            return;
        };
        let Some(track) = entry.tracks.iter_mut().find(|t| t.key == key) else {
            return;
        };
        if completed {
            track.completed += 1;
        } else {
            track.skipped += 1;
        }
        self.mark_dirty(now);
    }

    /// そのユーザーの曲集計を再生回数の多い順に返す。
    /// 元: user_tracks（安定ソート）。
    pub fn user_tracks(&self, user_id: i64) -> Vec<HistoryTrack> {
        let uid = user_id.to_string();
        let Some((_, entry)) = self.users.iter().find(|(k, _)| *k == uid) else {
            return Vec::new();
        };
        let mut tracks = entry.tracks.clone();
        tracks.sort_by(|a, b| {
            b.count.cmp(&a.count).then_with(|| {
                b.last_played
                    .partial_cmp(&a.last_played)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });
        tracks
    }

    /// 全ユーザーの集計を曲キー単位に合算して返す。元: all_tracks。
    pub fn all_tracks(&self) -> Vec<HistoryTrack> {
        let mut merged: Vec<HistoryTrack> = Vec::new();
        for (_, entry) in &self.users {
            for track in &entry.tracks {
                let pos = merged.iter().position(|t| t.key == track.key);
                let pos = match pos {
                    Some(p) => p,
                    None => {
                        let mut slot = track.clone();
                        slot.count = 0;
                        merged.push(slot);
                        merged.len() - 1
                    }
                };
                let slot = &mut merged[pos];
                slot.count += track.count;
                if track.last_played > slot.last_played {
                    slot.last_played = track.last_played;
                    if let Some(t) = &track.title {
                        if !t.is_empty() {
                            slot.title = Some(t.clone());
                        }
                    }
                }
            }
        }
        merged.sort_by(|a, b| {
            b.count.cmp(&a.count).then_with(|| {
                b.last_played
                    .partial_cmp(&a.last_played)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
        });
        merged
    }

    /// 保存形式（{"users": {...}}）へ変換する。元: MusicHistoryStore.flush が
    /// 書く payload（`{"users": self._data}`）の形そのまま。
    /// tracks は dict（キー＝履歴キー）、recent は list。
    pub fn to_json(&self) -> Json {
        let users = self
            .users
            .iter()
            .map(|(user_id, entry)| {
                let recent = entry
                    .recent
                    .iter()
                    .map(|item| {
                        Json::Obj(vec![
                            ("key".into(), Json::Str(item.key.clone())),
                            ("title".into(), json_str(item.title.as_deref())),
                            ("at".into(), Json::Num(item.at)),
                        ])
                    })
                    .collect();
                let tracks = entry
                    .tracks
                    .iter()
                    .map(|track| {
                        (
                            track.key.clone(),
                            Json::Obj(vec![
                                ("input".into(), json_str(track.input.as_deref())),
                                ("title".into(), json_str(track.title.as_deref())),
                                ("artist".into(), json_str(track.artist.as_deref())),
                                ("source".into(), Json::Str(track.source.clone())),
                                ("is_yt".into(), Json::Bool(track.is_yt)),
                                ("b62_id".into(), json_str(track.b62_id.as_deref())),
                                ("count".into(), Json::Int(track.count)),
                                ("completed".into(), Json::Int(track.completed)),
                                ("skipped".into(), Json::Int(track.skipped)),
                                ("first_played".into(), Json::Num(track.first_played)),
                                ("last_played".into(), Json::Num(track.last_played)),
                            ]),
                        )
                    })
                    .collect();
                (
                    user_id.clone(),
                    Json::Obj(vec![
                        ("recent".into(), Json::Arr(recent)),
                        ("tracks".into(), Json::Obj(tracks)),
                    ]),
                )
            })
            .collect();
        Json::Obj(vec![("users".into(), Json::Obj(users))])
    }

    /// そのユーザーの履歴をすべて消す。消えたら true。元: clear_user。
    pub fn clear_user(&mut self, user_id: i64, now: f64) -> bool {
        let uid = user_id.to_string();
        let Some(pos) = self.users.iter().position(|(k, _)| *k == uid) else {
            return false;
        };
        self.users.remove(pos);
        self.mark_dirty(now);
        true
    }
}

fn json_i64(v: Option<&Json>) -> i64 {
    match v {
        Some(Json::Int(n)) => *n,
        Some(Json::Num(n)) => *n as i64,
        Some(Json::Bool(b)) => *b as i64,
        _ => 0,
    }
}

fn json_f64(v: Option<&Json>) -> f64 {
    match v {
        Some(Json::Int(n)) => *n as f64,
        Some(Json::Num(n)) => *n,
        _ => 0.0,
    }
}

// ---------------------------------------------------------------- 自動再生の選曲
/// select_autoplay_candidate が使う乱数（Python の random.Random 相当）。
pub trait AutoplayRng {
    /// 0..n の一様乱数（rng.randrange）。
    fn randrange(&mut self, n: usize) -> usize;
    /// 0.0..1.0 の一様乱数（rng.random）。
    fn random(&mut self) -> f64;
}

/// 選曲候補（history.py の _as_candidate の形）。
#[derive(Debug, Clone, PartialEq)]
pub struct AutoplayCandidate {
    pub key: String,
    pub input: Option<String>,
    pub title: Option<String>,
    pub artist: Option<String>,
    pub source: Option<String>,
    pub is_yt: bool,
    pub b62_id: Option<String>,
    pub count: i64,
    pub user_id: Option<i64>,
}

fn as_candidate(track: &HistoryTrack, user_id: Option<i64>) -> AutoplayCandidate {
    AutoplayCandidate {
        key: track.key.clone(),
        input: track.input.clone(),
        title: track.title.clone(),
        artist: track.artist.clone(),
        source: Some(track.source.clone()),
        is_yt: track.is_yt,
        b62_id: track.b62_id.clone(),
        count: track.count,
        user_id,
    }
}

/// count を重みにした抽選。重みが全て 0 以下なら一様抽選に落とす。
/// 元: history.py の _weighted_pick（rng.choices の bisect 意味論）。
fn weighted_pick<'a>(
    items: &'a [HistoryTrack],
    rng: &mut dyn AutoplayRng,
) -> Option<&'a HistoryTrack> {
    if items.is_empty() {
        return None;
    }
    let weights: Vec<i64> = items.iter().map(|t| t.count.max(0)).collect();
    let total: i64 = weights.iter().sum();
    if total <= 0 {
        return Some(&items[rng.randrange(items.len())]);
    }
    let pick = rng.random() * total as f64;
    let mut cum = 0i64;
    let mut index = items.len() - 1;
    for (i, w) in weights.iter().enumerate() {
        cum += w;
        if (cum as f64) > pick {
            index = i;
            break;
        }
    }
    // bisect_right: cum <= pick の個数が添字。上の走査は cum > pick の最初の位置
    // ＝ cum <= pick の個数と一致する。
    Some(&items[index])
}

/// 自動補充の 1 曲を選ぶ純粋関数。
/// 元: history.py の select_autoplay_candidate。
/// 優先順は (1) その場にいるユーザーの履歴 (2) 関連曲 (3) 全体集計。
/// 戻り値の種別は "history" / "related" / "global"。
pub fn select_autoplay_candidate(
    histories: &[(i64, Vec<HistoryTrack>)],
    related: &[HistoryTrack],
    global_pool: &[HistoryTrack],
    exclude_keys: &HashSet<String>,
    rng: &mut dyn AutoplayRng,
    last_user_id: Option<i64>,
) -> Option<(AutoplayCandidate, &'static str)> {
    let mut user_ids: Vec<i64> = histories
        .iter()
        .filter(|(_, tracks)| !tracks.is_empty())
        .map(|(uid, _)| *uid)
        .collect();
    user_ids.sort_unstable();
    user_ids.dedup();
    if !user_ids.is_empty() {
        let order: Vec<i64> = match last_user_id {
            Some(last) if user_ids.contains(&last) => {
                let start = user_ids.iter().position(|u| *u == last).unwrap() + 1;
                let start = start % user_ids.len();
                user_ids[start..]
                    .iter()
                    .chain(user_ids[..start].iter())
                    .copied()
                    .collect()
            }
            _ => user_ids.clone(),
        };
        for user_id in order {
            let tracks = &histories
                .iter()
                .find(|(uid, _)| *uid == user_id)
                .expect("user id from histories")
                .1;
            let eligible: Vec<&HistoryTrack> = tracks
                .iter()
                .take(HISTORY_TOP_PER_USER)
                .filter(|t| {
                    !exclude_keys.contains(&t.key)
                        && t.input.as_deref().map(|s| !s.is_empty()).unwrap_or(false)
                })
                .collect();
            if eligible.is_empty() {
                continue;
            }
            let eligible_owned: Vec<HistoryTrack> = eligible.iter().map(|t| (*t).clone()).collect();
            if let Some(picked) = weighted_pick(&eligible_owned, rng) {
                return Some((as_candidate(picked, Some(user_id)), "history"));
            }
        }
    }
    for track in related {
        if exclude_keys.contains(&track.key) {
            continue;
        }
        if track
            .input
            .as_deref()
            .map(|s| !s.is_empty())
            .unwrap_or(false)
        {
            return Some((as_candidate(track, None), "related"));
        }
    }
    let eligible_global: Vec<HistoryTrack> = global_pool
        .iter()
        .filter(|t| {
            !exclude_keys.contains(&t.key)
                && t.input.as_deref().map(|s| !s.is_empty()).unwrap_or(false)
        })
        .cloned()
        .collect();
    if let Some(picked) = weighted_pick(&eligible_global, rng) {
        return Some((as_candidate(picked, None), "global"));
    }
    None
}

/// YouTube URL から動画 ID を取り出す（autoplay.py の youtube_video_id）。
/// 正規表現 `(?:watch\?v=|youtu\.be/|/shorts/)([A-Za-z0-9_-]{6,})` の search。
pub fn youtube_video_id(url: Option<&str>) -> Option<String> {
    let text = url.unwrap_or("");
    let needles = ["watch?v=", "youtu.be/", "/shorts/"];
    let bytes = text.as_bytes();
    let mut pos = 0;
    while pos < bytes.len() {
        for needle in needles {
            if text[pos..].starts_with(needle) {
                let cap: String = text[pos + needle.len()..]
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_')
                    .collect();
                if cap.chars().count() >= 6 {
                    return Some(cap);
                }
            }
        }
        pos += text[pos..]
            .chars()
            .next()
            .map(|c| c.len_utf8())
            .unwrap_or(1);
    }
    None
}

// ---------------------------------------------------------------- Activity
/// 再生中の曲（stream_url, title, duration, b62_id, is_yt）の 5 タプル。
pub type ActivityTrack = (
    Option<String>,
    Option<String>,
    Option<f64>,
    Option<String>,
    bool,
);

/// Activity スナップショットの入力（music_activity.py が読む state の形）。
#[derive(Debug, Clone, Default)]
pub struct ActivityState {
    /// (stream_url, title, duration, b62_id, is_yt) の 5 タプル。
    pub current_track: Option<ActivityTrack>,
    pub current_yt_page_url: Option<String>,
    pub speed: Option<f64>,
    pub elapsed_offset: Option<f64>,
    pub start_time: Option<f64>,
    pub is_paused: bool,
}

/// Activity へ返すスナップショット。
#[derive(Debug, Clone, PartialEq)]
pub struct ActivitySnapshot {
    pub status: String,
    pub server_time: f64,
    pub title: Option<String>,
    pub video_id: Option<String>,
    pub position_seconds: Option<f64>,
    pub duration_seconds: Option<f64>,
    pub playback_rate: Option<f64>,
}

fn finite_number(value: Option<f64>, fallback: f64) -> f64 {
    match value {
        Some(v) if v.is_finite() => v,
        _ => fallback,
    }
}

/// Python の round(x, 3)（銀行丸め）。
fn round3(x: f64) -> f64 {
    (x * 1000.0).round_ties_even() / 1000.0
}

fn is_video_id(s: &str) -> bool {
    s.chars().count() == 11
        && s.chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

fn url_decode(s: &str) -> String {
    let mut out = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'+' => {
                out.push(' ');
                i += 1;
            }
            b'%' if i + 2 < bytes.len() => {
                let hex = &s[i + 1..i + 3];
                match u8::from_str_radix(hex, 16) {
                    Ok(b) => {
                        out.push(b as char);
                        i += 3;
                    }
                    Err(_) => {
                        out.push('%');
                        i += 1;
                    }
                }
            }
            b => {
                // UTF-8 の継続バイトも含め 1 バイトずつ写す（入力は &str で正当）
                out.push(b as char);
                i += 1;
            }
        }
    }
    out
}

/// 対応するページ URL から検証済み YouTube 動画 ID を返す。
/// 元: music_activity.py の extract_youtube_video_id。
pub fn extract_youtube_video_id(url: Option<&str>) -> Option<String> {
    let url = url?;
    if url.chars().count() > 2048 {
        return None;
    }
    let scheme_end = url.find("://")?;
    let scheme = url[..scheme_end].to_lowercase();
    if scheme != "http" && scheme != "https" {
        return None;
    }
    let rest = &url[scheme_end + 3..];
    let host_end = rest
        .find(|c| ['/', '?', '#'].contains(&c))
        .unwrap_or(rest.len());
    let host = rest[..host_end].to_lowercase();
    let host = host.trim_end_matches('.');
    let after_host = &rest[host_end..];
    let (path, query) = {
        let (p, q) = match after_host.find('?') {
            Some(i) => (&after_host[..i], &after_host[i + 1..]),
            None => (after_host, ""),
        };
        let q = q.split('#').next().unwrap_or("");
        let p = p.split('#').next().unwrap_or("");
        (p, q)
    };
    let candidate: Option<String> = if host == "youtu.be" {
        let trimmed = path.trim_matches('/');
        Some(trimmed.split('/').next().unwrap_or("").to_string())
    } else if host == "youtube.com" || host.ends_with(".youtube.com") {
        let mut v: Option<String> = None;
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, val) = match pair.split_once('=') {
                Some((k, val)) => (k, val),
                None => continue, // parse_qs は値なしキーを捨てる
            };
            if url_decode(k) == "v" && !val.is_empty() {
                v = Some(url_decode(val));
                break;
            }
        }
        match v {
            Some(v) => Some(v),
            None => {
                let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
                if parts.len() >= 2 && ["embed", "shorts", "live", "v"].contains(&parts[0]) {
                    Some(parts[1].to_string())
                } else {
                    None
                }
            }
        }
    } else if host == "youtube-nocookie.com" || host.ends_with(".youtube-nocookie.com") {
        let parts: Vec<&str> = path.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() >= 2 && parts[0] == "embed" {
            Some(parts[1].to_string())
        } else {
            None
        }
    } else {
        None
    };
    candidate.filter(|c| is_video_id(c))
}

/// Bot 状態を Activity 用の最小スナップショットへ射影する。
/// 元: music_activity.py の build_music_activity_snapshot。
pub fn build_music_activity_snapshot(
    state: &ActivityState,
    is_playing: bool,
    now: Option<f64>,
    wall_now: f64,
) -> ActivitySnapshot {
    let server_time = match now {
        Some(n) => finite_number(Some(n), wall_now),
        None => wall_now,
    };
    let mut result = ActivitySnapshot {
        status: "idle".to_string(),
        server_time: round3(server_time),
        title: None,
        video_id: None,
        position_seconds: None,
        duration_seconds: None,
        playback_rate: None,
    };
    let Some(track) = &state.current_track else {
        return result;
    };
    let title_raw = track.1.clone().unwrap_or_default();
    let title: String = title_raw
        .replace(['\r', '\n'], " ")
        .trim()
        .chars()
        .take(200)
        .collect();
    if !track.4 {
        result.status = "unsupported".to_string();
        result.title = Some(title);
        return result;
    }
    let Some(video_id) = extract_youtube_video_id(state.current_yt_page_url.as_deref()) else {
        result.status = "unsupported".to_string();
        result.title = Some(title);
        return result;
    };
    let mut speed = finite_number(state.speed.or(Some(1.0)), 1.0);
    if !(0.25..=4.0).contains(&speed) {
        speed = 1.0;
    }
    let mut position = finite_number(state.elapsed_offset, 0.0).max(0.0);
    let status = if state.is_paused {
        "paused"
    } else if is_playing {
        "playing"
    } else {
        "loading"
    };
    if status == "playing" {
        let started_at = finite_number(state.start_time, server_time);
        if started_at > 0.0 {
            position += (server_time - started_at).max(0.0) * speed;
        }
    }
    let duration = finite_number(track.2, 0.0).max(0.0);
    if duration > 0.0 {
        position = position.min(duration);
    }
    result.status = status.to_string();
    result.video_id = Some(video_id);
    result.title = Some(title);
    result.position_seconds = Some(round3(position));
    result.duration_seconds = Some(round3(duration));
    result.playback_rate = Some(round3(speed));
    result
}

// ---------------------------------------------------------------- プレイリスト
/// キュー要素（入力, タイトル, b62_id, is_yt）。
#[derive(Debug, Clone, PartialEq)]
pub struct QueueItem {
    pub input: String,
    pub title: String,
    pub b62_id: Option<String>,
    pub is_yt: bool,
}

/// 再生中の曲（ストリーム URL, タイトル, 長さ, b62_id, is_yt）。
#[derive(Debug, Clone, PartialEq)]
pub struct CurrentTrack {
    pub stream_url: String,
    pub title: String,
    pub duration: Option<f64>,
    pub b62_id: Option<String>,
    pub is_yt: bool,
}

/// 保存されるプレイリストの 1 曲。
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistTrack {
    pub input: String,
    pub title: Option<String>,
    pub attachment_id: Option<String>,
    pub is_youtube: bool,
}

fn truthy_str(value: Option<&str>) -> Option<&str> {
    value.filter(|s| !s.is_empty())
}

/// 現在曲と待機キューを、再解析可能な入力だけで保存する形にする。
/// 元: playlists.py の _serialize_personal_playlist。
pub fn serialize_personal_playlist(
    current: Option<&CurrentTrack>,
    current_yt_page_url: Option<&str>,
    queue: &[QueueItem],
) -> Vec<PlaylistTrack> {
    let mut tracks = Vec::new();
    if let Some(cur) = current {
        let source_input = if cur.is_yt {
            current_yt_page_url
        } else {
            truthy_str(cur.b62_id.as_deref()).or(Some(cur.stream_url.as_str()))
        };
        if let Some(src) = truthy_str(source_input) {
            tracks.push(PlaylistTrack {
                input: src.to_string(),
                title: Some(cur.title.clone()),
                attachment_id: cur.b62_id.clone(),
                is_youtube: cur.is_yt,
            });
        }
    }
    for item in queue {
        let input = if item.is_yt {
            item.input.clone()
        } else {
            truthy_str(item.b62_id.as_deref())
                .unwrap_or(&item.input)
                .to_string()
        };
        tracks.push(PlaylistTrack {
            input,
            title: Some(item.title.clone()),
            attachment_id: item.b62_id.clone(),
            is_youtube: item.is_yt,
        });
    }
    tracks
}

/// サーバー共有プレイリストの保存要素。
#[derive(Debug, Clone, PartialEq)]
pub enum ServerPlaylistEntry {
    /// 旧形式の添付 ID（文字列のまま保持）。
    Attachment(String),
    Track(PlaylistTrack),
}

/// サーバー共有プレイリストの保存キー。
pub fn server_playlist_key(guild_id: u64, name: &str) -> String {
    format!("{guild_id}:{name}")
}

/// 現在曲とキューをサーバー共有プレイリスト用に集める。
/// 元: playlists.py の _server_playlist_ids。
pub fn server_playlist_ids(
    current: Option<&CurrentTrack>,
    current_yt_page_url: Option<&str>,
    queue: &[QueueItem],
) -> Vec<ServerPlaylistEntry> {
    let mut entries = Vec::new();
    let mut add = |source_input: &str,
                   title: &str,
                   reference: Option<&str>,
                   is_yt: bool,
                   is_current: bool| {
        let source = if is_yt && is_current {
            current_yt_page_url
        } else {
            Some(source_input)
        };
        let source = truthy_str(source).or(truthy_str(reference));
        let Some(source) = source else { return };
        let is_http_ref = reference
            .map(|r| r.starts_with("http://") || r.starts_with("https://"))
            .unwrap_or(false);
        if !is_yt && !is_http_ref {
            if let Some(r) = reference {
                entries.push(ServerPlaylistEntry::Attachment(r.to_string()));
                return;
            }
        }
        entries.push(ServerPlaylistEntry::Track(PlaylistTrack {
            input: source.to_string(),
            title: Some(title.to_string()),
            attachment_id: reference.map(str::to_string),
            is_youtube: is_yt,
        }));
    };
    if let Some(cur) = current {
        add(
            &cur.stream_url,
            &cur.title,
            cur.b62_id.as_deref(),
            cur.is_yt,
            true,
        );
    }
    for item in queue {
        add(
            &item.input,
            &item.title,
            item.b62_id.as_deref(),
            item.is_yt,
            false,
        );
    }
    entries
}

/// プレイリスト名欄の入力をトークン列に割る
/// （_play_server_playlist の name.replace(',', ' ').split()）。
pub fn split_playlist_name_tokens(name: &str) -> Vec<String> {
    name.replace(',', " ")
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

/// JSON/名前から得たトークン列を再生用トラック列へ変換する。
/// 元: _play_server_playlist の変換部。
pub fn playlist_tokens_to_tracks(tokens: &[Json]) -> Vec<PlaylistTrack> {
    let mut tracks = Vec::new();
    for token in tokens {
        match token {
            Json::Obj(_) => {
                tracks.push(PlaylistTrack {
                    input: match token.get("input") {
                        Some(Json::Str(s)) => s.clone(),
                        _ => String::new(),
                    },
                    title: match token.get("title") {
                        Some(Json::Str(s)) => Some(s.clone()),
                        _ => None,
                    },
                    attachment_id: match token.get("attachment_id") {
                        Some(Json::Str(s)) => Some(s.clone()),
                        _ => None,
                    },
                    is_youtube: token.get("is_youtube").map(|v| v.truthy()).unwrap_or(false),
                });
            }
            Json::Str(s) if !s.is_empty() => {
                tracks.push(PlaylistTrack {
                    input: s.clone(),
                    title: None,
                    attachment_id: Some(s.clone()),
                    is_youtube: false,
                });
            }
            _ => {}
        }
    }
    tracks
}

// ---------------------------------------------------------------- 復旧スナップショット
/// セッション情報（voice_channel_id, text_channel_id, user_id, user_name）。
pub type MusicSessionInfo = (Option<u64>, Option<u64>, Option<u64>, Option<String>);

/// 復旧スナップショットの入力（restore.py の _serialize_music_state が
/// 読む state の形）。時刻は呼び出し側が渡す。
#[derive(Debug, Clone, Default)]
pub struct MusicStateView {
    pub queue: Vec<QueueItem>,
    pub current: Option<CurrentTrack>,
    pub current_yt_page_url: Option<String>,
    pub is_paused: bool,
    pub start_time: Option<f64>,
    pub speed: f64,
    pub elapsed_offset: f64,
    pub autoplay_enabled: bool,
    pub volume: f64,
    pub eq: String,
    pub custom_eq_filter: Option<String>,
    pub loop_mode: String,
    pub shuffle_enabled: bool,
    /// (チャンネル ID, メッセージ ID)。
    pub panel: Option<(u64, u64)>,
    /// (voice_channel_id, text_channel_id, user_id, user_name)。
    pub session: Option<MusicSessionInfo>,
}

/// 再生状態を復旧スナップショット用 JSON へ変換する。
/// 復旧対象が無ければ None。元: restore.py の _serialize_music_state。
pub fn serialize_music_state(state: &MusicStateView, now: f64) -> Option<Json> {
    let queue_items: Vec<Json> = state
        .queue
        .iter()
        .map(|item| {
            Json::Arr(vec![
                Json::Str(item.input.clone()),
                Json::Str(item.title.clone()),
                json_str(item.b62_id.as_deref()),
                Json::Bool(item.is_yt),
            ])
        })
        .collect();
    let mut current_json = Json::Null;
    if let Some(cur) = &state.current {
        let mut elapsed = state.elapsed_offset;
        if !state.is_paused {
            if let Some(start) = state.start_time {
                let speed = if state.speed == 0.0 { 1.0 } else { state.speed };
                elapsed += (now - start).max(0.0) * speed;
            }
        }
        if let Some(d) = cur.duration {
            if d != 0.0 {
                elapsed = elapsed.min(d);
            }
        }
        current_json = Json::Obj(vec![
            ("filename".into(), Json::Str(cur.title.clone())),
            (
                "duration".into(),
                match cur.duration {
                    Some(d) => Json::Num(d),
                    None => Json::Null,
                },
            ),
            ("b62_id".into(), json_str(cur.b62_id.as_deref())),
            ("is_yt".into(), Json::Bool(cur.is_yt)),
            (
                "page_url".into(),
                json_str(state.current_yt_page_url.as_deref()),
            ),
            (
                "stream_url".into(),
                if cur.is_yt {
                    Json::Null
                } else {
                    Json::Str(cur.stream_url.clone())
                },
            ),
            ("elapsed".into(), Json::Num(elapsed.max(0.0))),
        ]);
    }
    if state.current.is_none() && queue_items.is_empty() && !state.autoplay_enabled {
        return None;
    }
    let (vc_id, tc_id, user_id, user_name) = match &state.session {
        Some((a, b, c, d)) => (*a, *b, *c, d.clone()),
        None => (None, None, None, None),
    };
    let panel_json = match state.panel {
        Some((channel_id, message_id)) => Json::Obj(vec![
            ("channel_id".into(), Json::Int(channel_id as i64)),
            ("message_id".into(), Json::Int(message_id as i64)),
        ]),
        None => Json::Null,
    };
    Some(Json::Obj(vec![
        (
            "voice_channel_id".into(),
            vc_id.map(|v| Json::Int(v as i64)).unwrap_or(Json::Null),
        ),
        (
            "text_channel_id".into(),
            tc_id.map(|v| Json::Int(v as i64)).unwrap_or(Json::Null),
        ),
        (
            "user_id".into(),
            user_id.map(|v| Json::Int(v as i64)).unwrap_or(Json::Null),
        ),
        ("user_name".into(), json_str(user_name.as_deref())),
        ("queue".into(), Json::Arr(queue_items)),
        ("current".into(), current_json),
        ("is_paused".into(), Json::Bool(state.is_paused)),
        ("volume".into(), Json::Num(state.volume)),
        ("speed".into(), Json::Num(state.speed)),
        ("eq".into(), Json::Str(state.eq.clone())),
        (
            "custom_eq_filter".into(),
            json_str(state.custom_eq_filter.as_deref()),
        ),
        ("loop_mode".into(), Json::Str(state.loop_mode.clone())),
        ("shuffle_enabled".into(), Json::Bool(state.shuffle_enabled)),
        (
            "autoplay_enabled".into(),
            Json::Bool(state.autoplay_enabled),
        ),
        ("panel".into(), panel_json),
        ("saved_at".into(), Json::Num(now)),
    ]))
}

/// 復旧スナップショットの「再生中だった曲」（current の dict 形式）。
#[derive(Debug, Clone, PartialEq)]
pub struct RestoredCurrent {
    pub filename: Option<String>,
    pub duration: Option<f64>,
    pub b62_id: Option<String>,
    pub is_yt: bool,
    pub page_url: Option<String>,
    pub stream_url: Option<String>,
    pub elapsed: f64,
}

/// パース済みの復旧スナップショット（restore.py の _restore_guild_music が
/// 読む snapshot dict の形）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RestoredMusicState {
    pub voice_channel_id: Option<u64>,
    pub text_channel_id: Option<u64>,
    pub user_id: Option<u64>,
    pub user_name: Option<String>,
    pub queue: Vec<QueueItem>,
    pub current: Option<RestoredCurrent>,
    pub is_paused: bool,
    pub volume: Option<f64>,
    pub speed: Option<f64>,
    pub eq: Option<String>,
    pub custom_eq_filter: Option<String>,
    pub loop_mode: Option<String>,
    pub shuffle_enabled: bool,
    pub autoplay_enabled: bool,
    /// (チャンネル ID, メッセージ ID)。
    pub panel: Option<(u64, u64)>,
}

fn json_u64(v: Option<&Json>) -> Option<u64> {
    match v {
        Some(Json::Int(n)) if *n >= 0 => Some(*n as u64),
        Some(Json::Num(n)) if *n >= 0.0 => Some(*n as u64),
        _ => None,
    }
}

fn json_opt_str(v: Option<&Json>) -> Option<String> {
    match v {
        Some(Json::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

fn json_opt_f64(v: Option<&Json>) -> Option<f64> {
    match v {
        Some(Json::Int(n)) => Some(*n as f64),
        Some(Json::Num(n)) => Some(*n),
        _ => None,
    }
}

/// 保存済みスナップショット JSON を復旧用にパースする。
/// 元: restore.py の _restore_guild_music / _restore_current_track が
/// snapshot から読む部分。壊れたキュー要素は Python 版と同じく読み飛ばす。
/// dict でない入力は None。
pub fn deserialize_music_state(raw: &Json) -> Option<RestoredMusicState> {
    let Json::Obj(_) = raw else { return None };
    let mut queue = Vec::new();
    if let Some(Json::Arr(items)) = raw.get("queue") {
        for item in items {
            let Json::Arr(parts) = item else { continue };
            if parts.len() != 4 {
                continue;
            }
            let (input, title) = match (&parts[0], &parts[1]) {
                (Json::Str(i), Json::Str(t)) => (i.clone(), t.clone()),
                _ => continue,
            };
            queue.push(QueueItem {
                input,
                title,
                b62_id: json_opt_str(parts.get(2)),
                is_yt: parts[3].truthy(),
            });
        }
    }
    let current = match raw.get("current") {
        Some(Json::Obj(_)) => {
            let cur = raw.get("current").expect("checked obj");
            Some(RestoredCurrent {
                filename: json_opt_str(cur.get("filename")),
                duration: json_opt_f64(cur.get("duration")),
                b62_id: json_opt_str(cur.get("b62_id")),
                is_yt: cur.get("is_yt").map(|v| v.truthy()).unwrap_or(false),
                page_url: json_opt_str(cur.get("page_url")),
                stream_url: json_opt_str(cur.get("stream_url")),
                elapsed: json_opt_f64(cur.get("elapsed")).unwrap_or(0.0).max(0.0),
            })
        }
        _ => None,
    };
    let panel = match raw.get("panel") {
        Some(Json::Obj(_)) => {
            let panel = raw.get("panel").expect("checked obj");
            match (
                json_u64(panel.get("channel_id")),
                json_u64(panel.get("message_id")),
            ) {
                (Some(c), Some(m)) => Some((c, m)),
                _ => None,
            }
        }
        _ => None,
    };
    Some(RestoredMusicState {
        voice_channel_id: json_u64(raw.get("voice_channel_id")),
        text_channel_id: json_u64(raw.get("text_channel_id")),
        user_id: json_u64(raw.get("user_id")),
        user_name: json_opt_str(raw.get("user_name")),
        queue,
        current,
        is_paused: raw.get("is_paused").map(|v| v.truthy()).unwrap_or(false),
        volume: json_opt_f64(raw.get("volume")),
        speed: json_opt_f64(raw.get("speed")),
        eq: json_opt_str(raw.get("eq")),
        custom_eq_filter: json_opt_str(raw.get("custom_eq_filter")),
        loop_mode: json_opt_str(raw.get("loop_mode")),
        shuffle_enabled: raw
            .get("shuffle_enabled")
            .map(|v| v.truthy())
            .unwrap_or(false),
        autoplay_enabled: raw
            .get("autoplay_enabled")
            .map(|v| v.truthy())
            .unwrap_or(false),
        panel,
    })
}

// ---------------------------------------------------------------- テスト
#[cfg(test)]
mod tests {
    use super::*;

    struct ScriptRng {
        randoms: std::collections::VecDeque<f64>,
        ranges: std::collections::VecDeque<usize>,
    }
    impl AutoplayRng for ScriptRng {
        fn randrange(&mut self, _n: usize) -> usize {
            self.ranges.pop_front().unwrap_or(0)
        }
        fn random(&mut self) -> f64 {
            self.randoms.pop_front().unwrap_or(0.0)
        }
    }

    #[test]
    fn url_kinds() {
        // Python 原本のオラクル（soundcloud_url_kind / niconico_url_kind）
        let sc = [
            ("https://soundcloud.com/artist/track", Some("track")),
            ("https://soundcloud.com/artist/sets/mix", Some("set")),
            ("https://m.soundcloud.com/a/b", Some("track")),
            ("https://example.com/x", None),
            ("  https://soundcloud.com/a/sets/b  ", Some("set")),
            ("", None),
        ];
        for (u, want) in sc {
            assert_eq!(soundcloud_url_kind(u), want, "{u}");
        }
        let nico = [
            ("https://www.nicovideo.jp/watch/sm12345", Some("track")),
            ("https://nico.ms/so9876", Some("track")),
            ("https://www.nicovideo.jp/watch/123", Some("track")),
            ("https://example.com/watch/sm1", None),
            ("", None),
        ];
        for (u, want) in nico {
            assert_eq!(niconico_url_kind(u), want, "{u}");
        }
        assert_eq!(
            spotify_playlist_id(
                "https://open.spotify.com/intl-ja/playlist/37i9dQZF1DXcBWIGoYBM5M?si=x"
            ),
            Some("37i9dQZF1DXcBWIGoYBM5M".to_string())
        );
        assert_eq!(
            spotify_playlist_id("https://example.com/playlist/abc"),
            None
        );
    }

    #[test]
    fn atempo_and_filter_safety() {
        let cases: [(f64, &[&str]); 10] = [
            (0.5, &["atempo=0.500000"]),
            (1.0, &["atempo=1.000000"]),
            (1.5, &["atempo=1.500000"]),
            (2.0, &["atempo=2.000000"]),
            (3.0, &["atempo=2.0", "atempo=1.500000"]),
            (4.0, &["atempo=2.0", "atempo=2.000000"]),
            (
                64.0,
                &[
                    "atempo=2.0",
                    "atempo=2.0",
                    "atempo=2.0",
                    "atempo=2.0",
                    "atempo=2.0",
                    "atempo=2.000000",
                ],
            ),
            (
                100.0,
                &[
                    "atempo=2.0",
                    "atempo=2.0",
                    "atempo=2.0",
                    "atempo=2.0",
                    "atempo=2.0",
                    "atempo=2.000000",
                ],
            ),
            (0.1, &["atempo=0.500000"]),
            (0.75, &["atempo=0.750000"]),
        ];
        for (speed, want) in cases {
            assert_eq!(build_atempo_filters(speed), want, "{speed}");
        }
        let safe = [
            ("bass=g=10", true),
            ("bass,volume=2", true),
            ("foo=1", false),
            ("bass;volume", false),
            ("bass|volume", false),
            ("", false),
            (" bass = g=5 ", true),
            ("aecho=0.8:0.8:200:0.4, loudnorm", true),
            ("volume", true),
            ("BASS", false),
        ];
        for (text, want) in safe {
            assert_eq!(is_safe_custom_audio_filter(text), want, "{text}");
        }
    }

    #[test]
    fn ffmpeg_headers_and_full_id() {
        assert_eq!(
            build_ffmpeg_headers(&[
                ("User-Agent", "Mozilla/5.0"),
                ("Bad Name", "x"),
                ("Referer", "https://e.com/\r\nInjected: y"),
            ]),
            "User-Agent: Mozilla/5.0\r\nReferer: https://e.com/Injected: y\r\n"
        );
        assert_eq!(build_ffmpeg_headers(&[]), "");
        let cases: [((u64, u64, u64), &str); 4] = [
            (
                (123456789012345678, 234567890123456789, 345678901234567890),
                "193v8CIe7m5Elu1VqMLy4t8Vc1hTRF5g",
            ),
            ((0, 0, 0), "0"),
            ((1, 2, 3), "7N42dgm5tFMs79HWVjAgIH"),
            (
                (
                    1152921504606846975,
                    1152921504606846975,
                    1152921504606846975,
                ),
                "aHzvoBeLOyD0y4gkByREbCFVtcNrAxav",
            ),
        ];
        for ((g, c, m), enc) in cases {
            assert_eq!(encode_full_id(g, c, m), enc);
            assert_eq!(decode_full_id(enc), Some((g, c, m)));
        }
        assert_eq!(decode_full_id("bad!chars"), None);
        assert_eq!(decode_full_id(""), Some((0, 0, 0)));
    }

    #[test]
    fn eq_tables() {
        assert_eq!(eq_setting("flat"), Some(None));
        assert_eq!(eq_setting("bass"), Some(Some("bass=g=10,dynaudnorm")));
        assert_eq!(eq_setting("nope"), None);
        assert!(is_ffmpeg_realtime_preset("bass"));
        assert!(!is_ffmpeg_realtime_preset("spatial"));
    }

    #[test]
    fn history_store_flow() {
        // Python 原本のオラクル（record_play / record_outcome / user_tracks / all_tracks）
        let mut store = MusicHistoryStore::new(0.0);
        store.record_play(
            111,
            "src:a",
            Some("a"),
            Some("Song A"),
            Some("Art"),
            "youtube",
            true,
            None,
            1000.0,
        );
        store.record_play(
            111,
            "src:a",
            Some("a"),
            Some("Song A2"),
            None,
            "other",
            false,
            None,
            2000.0,
        );
        store.record_play(
            111,
            "src:b",
            Some("b"),
            Some("Song B"),
            None,
            "soundcloud",
            false,
            None,
            1500.0,
        );
        store.record_play(
            222,
            "src:a",
            Some("a"),
            Some("Song A"),
            None,
            "youtube",
            true,
            None,
            3000.0,
        );
        store.record_outcome(111, "src:a", true, 3000.0);
        store.record_outcome(111, "src:a", false, 3000.0);
        store.record_outcome(999, "src:a", true, 3000.0);
        let tracks = store.user_tracks(111);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].key, "src:a");
        assert_eq!(tracks[0].count, 2);
        assert_eq!(tracks[0].completed, 1);
        assert_eq!(tracks[0].skipped, 1);
        assert_eq!(tracks[0].title.as_deref(), Some("Song A2"));
        assert_eq!(tracks[0].first_played, 1000.0);
        assert_eq!(tracks[0].last_played, 2000.0);
        assert_eq!(tracks[1].key, "src:b");
        let all = store.all_tracks();
        assert_eq!(all[0].key, "src:a");
        assert_eq!(all[0].count, 3);
        assert_eq!(all[0].title.as_deref(), Some("Song A"));
        assert_eq!(all[0].last_played, 3000.0);
        assert!(store.clear_user(222, 4000.0));
        assert!(!store.clear_user(222, 4000.0));
        // キーと種別
        assert_eq!(
            track_key(Some("https://youtu.be/x"), None, true),
            "src:https://youtu.be/x"
        );
        assert_eq!(track_key(None, Some("abc123"), false), "att:abc123");
        assert_eq!(track_key(Some(""), None, false), "src:");
        assert_eq!(track_key(Some("  spaced  "), None, false), "src:spaced");
        let kinds = [
            (
                Some("https://soundcloud.com/a/b"),
                None,
                false,
                "soundcloud",
            ),
            (Some("https://nico.ms/sm1"), None, false, "niconico"),
            (
                Some("https://open.spotify.com/track/x"),
                None,
                false,
                "spotify",
            ),
            (Some("ytsearch:foo"), None, false, "youtube"),
            (Some("some query"), None, true, "youtube"),
            (Some("some query"), None, false, "other"),
            (Some("https://example.com/a.mp3"), None, false, "other"),
            (None, Some("b62"), true, "file"),
            (None, None, false, "other"),
        ];
        for (input, b62, is_yt, want) in kinds {
            assert_eq!(source_kind(input, b62, is_yt), want);
        }
    }

    #[test]
    fn autoplay_selection() {
        let mut store = MusicHistoryStore::new(0.0);
        store.record_play(
            111,
            "src:a",
            Some("a"),
            Some("Song A"),
            Some("Art"),
            "youtube",
            true,
            None,
            1000.0,
        );
        store.record_play(
            111,
            "src:a",
            Some("a"),
            Some("Song A2"),
            None,
            "other",
            false,
            None,
            2000.0,
        );
        store.record_play(
            111,
            "src:b",
            Some("b"),
            Some("Song B"),
            None,
            "soundcloud",
            false,
            None,
            1500.0,
        );
        let histories = vec![
            (111, store.user_tracks(111)),
            (
                222,
                vec![HistoryTrack {
                    key: "src:z".into(),
                    input: Some("z".into()),
                    title: Some("Z".into()),
                    artist: None,
                    source: "youtube".into(),
                    is_yt: true,
                    b62_id: None,
                    count: 5,
                    completed: 0,
                    skipped: 0,
                    first_played: 0.0,
                    last_played: 0.0,
                }],
            ),
        ];
        let mut exclude = HashSet::new();
        exclude.insert("src:b".to_string());
        let mut rng = ScriptRng {
            randoms: [0.5].into_iter().collect(),
            ranges: Default::default(),
        };
        let (picked, kind) =
            select_autoplay_candidate(&histories, &[], &[], &exclude, &mut rng, None)
                .expect("candidate");
        assert_eq!(kind, "history");
        assert_eq!(picked.key, "src:a");
        assert_eq!(picked.user_id, Some(111));
        assert_eq!(picked.count, 2);
        // related フォールバック
        let related = vec![HistoryTrack {
            key: "rel:1".into(),
            input: Some("r1".into()),
            title: Some("R1".into()),
            artist: None,
            source: "other".into(),
            is_yt: false,
            b62_id: None,
            count: 0,
            completed: 0,
            skipped: 0,
            first_played: 0.0,
            last_played: 0.0,
        }];
        let mut rng2 = ScriptRng {
            randoms: Default::default(),
            ranges: Default::default(),
        };
        let (picked, kind) =
            select_autoplay_candidate(&[], &related, &[], &HashSet::new(), &mut rng2, None)
                .expect("related");
        assert_eq!(kind, "related");
        assert_eq!(picked.key, "rel:1");
        // global は重み 0 なら一様抽選
        let global = vec![HistoryTrack {
            count: 0,
            ..related[0].clone()
        }];
        let mut rng3 = ScriptRng {
            randoms: Default::default(),
            ranges: [0].into_iter().collect(),
        };
        let (picked, kind) =
            select_autoplay_candidate(&[], &[], &global, &HashSet::new(), &mut rng3, None)
                .expect("global");
        assert_eq!(kind, "global");
        assert_eq!(picked.key, "rel:1");
        assert!(
            select_autoplay_candidate(&[], &[], &[], &HashSet::new(), &mut rng3, None).is_none()
        );
        // youtube_video_id
        assert_eq!(
            youtube_video_id(Some("https://www.youtube.com/watch?v=ABCDEFGHIJK")).as_deref(),
            Some("ABCDEFGHIJK")
        );
        assert_eq!(
            youtube_video_id(Some("https://youtu.be/xyz-123_ab")).as_deref(),
            Some("xyz-123_ab")
        );
        assert_eq!(
            youtube_video_id(Some("https://www.youtube.com/shorts/abcDEF123_-")).as_deref(),
            Some("abcDEF123_-")
        );
        assert_eq!(youtube_video_id(Some("https://example.com/")), None);
        assert_eq!(youtube_video_id(None), None);
    }

    #[test]
    fn activity_snapshot_cases() {
        let urls = [
            (
                "https://www.youtube.com/watch?v=ABCDEFGHIJK",
                Some("ABCDEFGHIJK"),
            ),
            ("https://youtu.be/ABCDEFGHIJK?t=3", Some("ABCDEFGHIJK")),
            (
                "https://www.youtube.com/shorts/ABCDEFGHIJK",
                Some("ABCDEFGHIJK"),
            ),
            (
                "https://youtube-nocookie.com/embed/ABCDEFGHIJK",
                Some("ABCDEFGHIJK"),
            ),
            ("https://example.com/watch?v=ABCDEFGHIJK", None),
            ("https://www.youtube.com/watch?v=short", None),
            (
                "https://m.youtube.com/watch?v=ABCDEFGHIJK&x=1",
                Some("ABCDEFGHIJK"),
            ),
            ("not a url", None),
        ];
        for (u, want) in urls {
            assert_eq!(extract_youtube_video_id(Some(u)).as_deref(), want, "{u}");
        }
        assert_eq!(extract_youtube_video_id(None), None);
        let state = ActivityState {
            current_track: Some((
                Some("https://stream/x".into()),
                Some("My\nTitle".into()),
                Some(180.0),
                None,
                true,
            )),
            current_yt_page_url: Some("https://www.youtube.com/watch?v=ABCDEFGHIJK".into()),
            speed: Some(1.5),
            elapsed_offset: Some(10.0),
            start_time: Some(900.0),
            is_paused: false,
        };
        let snap = build_music_activity_snapshot(&state, true, Some(1000.0), 0.0);
        assert_eq!(snap.status, "playing");
        assert_eq!(snap.title.as_deref(), Some("My Title"));
        assert_eq!(snap.position_seconds, Some(160.0));
        assert_eq!(snap.duration_seconds, Some(180.0));
        assert_eq!(snap.playback_rate, Some(1.5));
        let paused = ActivityState {
            is_paused: true,
            ..state.clone()
        };
        let snap2 = build_music_activity_snapshot(&paused, true, Some(1000.0), 0.0);
        assert_eq!(snap2.status, "paused");
        assert_eq!(snap2.position_seconds, Some(10.0));
        let empty =
            build_music_activity_snapshot(&ActivityState::default(), false, Some(1000.0), 0.0);
        assert_eq!(empty.status, "idle");
        let unsupported = ActivityState {
            current_track: Some((Some("u".into()), Some("T".into()), Some(0.0), None, false)),
            ..state.clone()
        };
        let snap4 = build_music_activity_snapshot(&unsupported, true, Some(1000.0), 0.0);
        assert_eq!(snap4.status, "unsupported");
        assert_eq!(snap4.title.as_deref(), Some("T"));
        assert_eq!(snap4.video_id, None);
    }

    #[test]
    fn playlist_serialization() {
        let current = CurrentTrack {
            stream_url: "https://stream/x".into(),
            title: "Cur".into(),
            duration: Some(120.0),
            b62_id: None,
            is_yt: true,
        };
        let queue = vec![
            QueueItem {
                input: "in1".into(),
                title: "Q1".into(),
                b62_id: Some("id1".into()),
                is_yt: false,
            },
            QueueItem {
                input: "in2".into(),
                title: "Q2".into(),
                b62_id: None,
                is_yt: true,
            },
        ];
        let tracks =
            serialize_personal_playlist(Some(&current), Some("https://youtu.be/x"), &queue);
        assert_eq!(tracks.len(), 3);
        assert_eq!(tracks[0].input, "https://youtu.be/x");
        assert_eq!(tracks[1].input, "id1");
        assert_eq!(tracks[2].input, "in2");
        let ids = server_playlist_ids(Some(&current), Some("https://youtu.be/x"), &queue);
        assert_eq!(ids.len(), 3);
        assert!(
            matches!(&ids[0], ServerPlaylistEntry::Track(t) if t.input == "https://youtu.be/x")
        );
        assert!(matches!(&ids[1], ServerPlaylistEntry::Attachment(a) if a == "id1"));
        assert_eq!(server_playlist_key(42, "mix"), "42:mix");
        assert_eq!(
            split_playlist_name_tokens("a,b  c\td"),
            ["a", "b", "c", "d"]
        );
        let tokens = vec![
            Json::Str("tok1".into()),
            Json::Str(String::new()),
            Json::Obj(vec![
                ("input".into(), Json::Str("in".into())),
                ("is_youtube".into(), Json::Bool(true)),
            ]),
        ];
        let tracks = playlist_tokens_to_tracks(&tokens);
        assert_eq!(tracks.len(), 2);
        assert_eq!(tracks[0].attachment_id.as_deref(), Some("tok1"));
        assert!(tracks[1].is_youtube);
    }

    #[test]
    fn music_state_serialization() {
        let view = MusicStateView {
            queue: vec![QueueItem {
                input: "in".into(),
                title: "Q".into(),
                b62_id: None,
                is_yt: true,
            }],
            current: Some(CurrentTrack {
                stream_url: "https://stream/x".into(),
                title: "Cur".into(),
                duration: Some(100.0),
                b62_id: None,
                is_yt: true,
            }),
            current_yt_page_url: Some("https://youtu.be/x".into()),
            is_paused: false,
            start_time: Some(900.0),
            speed: 2.0,
            elapsed_offset: 10.0,
            autoplay_enabled: false,
            volume: 0.8,
            eq: "flat".into(),
            custom_eq_filter: None,
            loop_mode: "off".into(),
            shuffle_enabled: false,
            panel: Some((111, 222)),
            session: Some((Some(333), Some(444), Some(555), Some("user".into()))),
        };
        let snap = serialize_music_state(&view, 950.0).expect("snapshot");
        let current = snap.get("current").expect("current");
        // elapsed = 10 + (950-900)*2 = 110 → duration 100 で clamp
        assert_eq!(current.get("elapsed"), Some(&Json::Num(100.0)));
        assert_eq!(current.get("stream_url"), Some(&Json::Null));
        assert_eq!(
            current.get("page_url"),
            Some(&Json::Str("https://youtu.be/x".into()))
        );
        assert_eq!(snap.get("voice_channel_id"), Some(&Json::Int(333)));
        assert!(serialize_music_state(&MusicStateView::default(), 0.0).is_none());
    }

    #[test]
    fn history_to_json_roundtrip() {
        // 保存形式（history.py の {"users": {...}}）へ変換して読み戻せる。
        let mut store = MusicHistoryStore::new(0.0);
        store.record_play(
            111,
            "src:a",
            Some("a"),
            Some("Song A"),
            Some("Art"),
            "youtube",
            true,
            None,
            1000.0,
        );
        store.record_play(
            111,
            "src:b",
            Some("b"),
            Some("Song B"),
            None,
            "soundcloud",
            false,
            Some("id9"),
            1500.0,
        );
        store.record_outcome(111, "src:a", true, 2000.0);
        let json = store.to_json();
        let users = json.get("users").expect("users");
        let entry = users.get("111").expect("user entry");
        let tracks = entry.get("tracks").expect("tracks");
        let a = tracks.get("src:a").expect("track a");
        assert_eq!(a.get("count"), Some(&Json::Int(1)));
        assert_eq!(a.get("completed"), Some(&Json::Int(1)));
        assert_eq!(a.get("artist"), Some(&Json::Str("Art".into())));
        let b = tracks.get("src:b").expect("track b");
        assert_eq!(b.get("b62_id"), Some(&Json::Str("id9".into())));
        let recent = entry.get("recent").expect("recent");
        let Json::Arr(recent_items) = recent else {
            panic!("recent is list")
        };
        assert_eq!(recent_items.len(), 2);
        assert_eq!(recent_items[0].get("key"), Some(&Json::Str("src:a".into())));
        // 読み戻しで集計が一致する（tracks は HashMap 由来で順序不定の
        // ため、キーで引いて照合する）。
        let restored = MusicHistoryStore::from_json(&json, 0.0);
        let tracks = restored.user_tracks(111);
        assert_eq!(tracks.len(), 2);
        let a = tracks.iter().find(|t| t.key == "src:a").expect("track a");
        assert_eq!(a.completed, 1);
        let b = tracks.iter().find(|t| t.key == "src:b").expect("track b");
        assert_eq!(b.b62_id.as_deref(), Some("id9"));
    }

    #[test]
    fn spotify_queue_entry_conversion() {
        // sources.py の変換: input は ytsearch1:{name} {artists}、
        // title は "{name} — {artists}"。
        let (input, title) = spotify_queue_entry("Song", "Artist A, Artist B");
        assert_eq!(input, "ytsearch1:Song Artist A, Artist B");
        assert_eq!(title, "Song — Artist A, Artist B");
        let (input, title) = spotify_queue_entry("Solo", "");
        assert_eq!(input, "ytsearch1:Solo");
        assert_eq!(title, "Solo");
        assert_eq!(
            spotify_embed_url("37i9dQZF1DXcBWIGoYBM5M"),
            "https://open.spotify.com/embed/playlist/37i9dQZF1DXcBWIGoYBM5M?utm_source=generator"
        );
    }

    #[test]
    fn music_state_deserialize_roundtrip() {
        let view = MusicStateView {
            queue: vec![
                QueueItem {
                    input: "in".into(),
                    title: "Q".into(),
                    b62_id: None,
                    is_yt: true,
                },
                QueueItem {
                    input: "in2".into(),
                    title: "Q2".into(),
                    b62_id: Some("bid".into()),
                    is_yt: false,
                },
            ],
            current: Some(CurrentTrack {
                stream_url: "https://stream/x".into(),
                title: "Cur".into(),
                duration: Some(100.0),
                b62_id: None,
                is_yt: false,
            }),
            current_yt_page_url: None,
            is_paused: true,
            start_time: None,
            speed: 1.5,
            elapsed_offset: 42.0,
            autoplay_enabled: true,
            volume: 0.8,
            eq: "bass".into(),
            custom_eq_filter: None,
            loop_mode: "queue".into(),
            shuffle_enabled: true,
            panel: Some((111, 222)),
            session: Some((Some(333), Some(444), Some(555), Some("user".into()))),
        };
        let snap = serialize_music_state(&view, 950.0).expect("snapshot");
        let restored = deserialize_music_state(&snap).expect("restored");
        assert_eq!(restored.voice_channel_id, Some(333));
        assert_eq!(restored.text_channel_id, Some(444));
        assert_eq!(restored.user_id, Some(555));
        assert_eq!(restored.user_name.as_deref(), Some("user"));
        assert_eq!(restored.queue.len(), 2);
        assert_eq!(restored.queue[1].b62_id.as_deref(), Some("bid"));
        let current = restored.current.expect("current");
        assert_eq!(current.filename.as_deref(), Some("Cur"));
        assert_eq!(current.stream_url.as_deref(), Some("https://stream/x"));
        assert_eq!(current.elapsed, 42.0);
        assert!(restored.is_paused);
        assert_eq!(restored.loop_mode.as_deref(), Some("queue"));
        assert!(restored.shuffle_enabled);
        assert!(restored.autoplay_enabled);
        assert_eq!(restored.panel, Some((111, 222)));
        assert!(deserialize_music_state(&Json::Null).is_none());
    }

    #[test]
    fn misc_helpers() {
        assert_eq!(format_search_duration(0), "不明");
        assert_eq!(format_search_duration(65), "1:05");
        assert_eq!(format_search_duration(600), "10:00");
        assert_eq!(search_option_label(0, "abc"), "1. abc");
        let long = search_option_label(9, &"x".repeat(120));
        assert_eq!(long.chars().count(), 100);
        assert!(long.ends_with("..."));
        assert!(is_same_voice_channel(
            Some(1),
            Some(10),
            Some(&[1, 2]),
            None
        ));
        assert!(!is_same_voice_channel(
            Some(3),
            Some(10),
            Some(&[1, 2]),
            None
        ));
        assert!(is_same_voice_channel(Some(1), Some(10), None, Some(10)));
        assert!(!is_same_voice_channel(None, Some(10), None, Some(10)));
        assert!(!is_same_voice_channel(Some(1), None, None, None));
    }
}
