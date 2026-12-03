//! グローバルVCのロジック部。
//!
//! 元: `core/vc/globalvc/common.py`（定数）、
//! `core/vc/globalvc/lang.py`（言語ラベル・表示フィルタ）、
//! `core/vc/globalvc/themes.py`（日替わりテーマ）、
//! `core/vc/globalvc/rooms.py`（RoomConfig・公式ルーム・権限・Webhook 名）、
//! `core/vc/globalvc/audio.py`（話者別ジッタバッファと PCM 合成）。
//!
//! 対象外: Discord への接続・中継そのもの、ルーム定義の保存（voice_restore
//! への書き込み）、watchdog ループ。MD5 は既存移植
//! `crate::logic::general::miq::deterministic::md5` を使う。
//! テーマプールと公式ルームの表は themes.py / rooms.py から機械転記した。

use std::collections::HashSet;

// ---------------------------------------------------------------- 定数
/// サンプルレート。
pub const DISCORD_SAMPLE_RATE: usize = 48_000;
/// チャンネル数。
pub const CHANNELS: usize = 2;
/// サンプル幅（バイト）。
pub const SAMPLE_WIDTH: usize = 2;
/// 1 サンプルフレームのバイト数。
pub const FRAME_SIZE: usize = CHANNELS * SAMPLE_WIDTH;
/// 1 フレームの秒数（20ms）。
pub const FRAME_DURATION: f64 = 0.02;
/// 20ms 分のバイト数。
pub const FRAME_BYTE_SIZE: usize = 3_840;
/// 話者ごとの再生バッファの上限（フレーム数、約 1 秒）。
pub const MAX_BUFFER_FRAMES: usize = 50;
/// 話し始めに溜めてから流すフレーム数。
pub const JITTER_PREFILL_FRAMES: usize = 3;
/// 端数を流しきるまでの無音秒数。
pub const TAIL_FLUSH_SECONDS: f64 = 0.08;
/// 無音が続いた話者を破棄するまでの秒数。
pub const TRACK_IDLE_SECONDS: f64 = 2.0;
/// watchdog の間隔（接続中ルームあり）。
pub const PLAYBACK_WATCHDOG_SECONDS: f64 = 2.0;
/// watchdog の間隔（接続中ルームなし）。
pub const PLAYBACK_WATCHDOG_IDLE_SECONDS: f64 = 30.0;
/// 切断された接続を一覧から外すまでの猶予（秒）。
pub const STALE_VC_GRACE_SECONDS: f64 = 15.0;
/// 「音楽」として扱う音源名（オーナーのサーバーでのみ中継）。
pub const GLOBAL_MUSIC_SOURCE_NAMES: [&str; 1] = ["music"];

/// guild_settings の GVC セクション名。
pub const GVC_SETTINGS_SECTION: &str = "gvc";
/// 言語フィルタ上書きのキー。
pub const LANG_OVERRIDE_KEY: &str = "lang_filter";

// ---------------------------------------------------------------- 言語
/// 言語コード → 表示名（lang.py の LOCALE_LABELS）。
pub const LOCALE_LABELS: [(&str, &str); 8] = [
    ("ja", "日本語"),
    ("en", "English"),
    ("zh", "中文"),
    ("ko", "한국어"),
    ("id", "Bahasa Indonesia"),
    ("th", "ไทย"),
    ("ar", "العربية"),
    ("hi", "हिन्दी"),
];

/// 言語コードの表示名。未知のコードはそのまま返す。
pub fn locale_label(code: &str) -> &str {
    LOCALE_LABELS
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, label)| *label)
        .unwrap_or(code)
}

/// そのルームを一覧に出すか（lang.py の room_visible）。
/// フィルタなし、またはルームの言語未設定なら常に出す。
pub fn room_visible(room_language: &str, filter_lang: Option<&str>) -> bool {
    match filter_lang {
        None => true,
        Some(_) if room_language.is_empty() => true,
        Some(f) => room_language == f,
    }
}

/// 一覧に出す言語を決める（lang.py の effective_filter_lang の純粋部）。
/// 上書きが "all" なら None（フィルタなし）、上書きがあればそれ、
/// 無ければサーバーの言語設定。
pub fn effective_filter_lang(lang_override: Option<&str>, server_locale: &str) -> Option<String> {
    match lang_override {
        Some("all") => None,
        Some(code) if !code.is_empty() => Some(code.to_string()),
        _ => Some(server_locale.to_string()),
    }
}

// ---------------------------------------------------------------- テーマ
/// JST の日付（テーマの区切り）。unix 秒から (年, 月, 日) を返す。
pub fn theme_day(unix_seconds: f64) -> (i64, u32, u32) {
    let jst = unix_seconds + 9.0 * 3600.0;
    let days = (jst / 86_400.0).floor() as i64;
    civil_from_days(days)
}

/// 日数（1970-01-01 起点）→ (年, 月, 日)。Howard Hinnant の算法。
fn civil_from_days(z: i64) -> (i64, u32, u32) {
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

/// (年, 月, 日) → 日数（1970-01-01 起点）。
fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let mp = if m > 2 { m - 3 } else { m + 9 } as i64;
    let doy = (153 * mp + 2) / 5 + d as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// Python の date.toordinal()（0001-01-01 = 1）。
pub fn date_ordinal(y: i64, m: u32, d: u32) -> i64 {
    days_from_civil(y, m, d) + 719_163
}

/// ルーム名から決まる安定したオフセット（themes.py の _room_offset）。
/// MD5 の先頭 4 バイトを big-endian で読む。
pub fn room_offset(room_name: &str) -> u32 {
    let digest = crate::logic::general::miq::deterministic::md5(room_name.as_bytes());
    u32::from_be_bytes([digest[0], digest[1], digest[2], digest[3]])
}

/// 言語コードに対応するテーマプール。未知の言語は日本語。
pub fn pool_for(lang: Option<&str>) -> &'static [&'static str] {
    let code = lang.unwrap_or("ja");
    THEME_POOLS
        .iter()
        .find(|(c, _)| *c == code)
        .map(|(_, pool)| *pool)
        .unwrap_or(THEME_POOLS[0].1)
}

/// その日のそのルームの自動テーマ（themes.py の theme_for）。
/// `day_ordinal` は date_ordinal の値。
pub fn theme_for(room_name: &str, day_ordinal: i64, lang: Option<&str>) -> String {
    let pool = pool_for(lang);
    if pool.is_empty() {
        return String::new();
    }
    let index = (day_ordinal + room_offset(room_name) as i64).rem_euclid(pool.len() as i64);
    pool[index as usize].to_string()
}

// ---------------------------------------------------------------- ルーム
/// 最小限の JSON 値（保存形式の解釈用）。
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

/// ルームの設定（rooms.py の RoomConfig）。
#[derive(Debug, Clone, PartialEq)]
pub struct RoomConfig {
    pub name: String,
    pub owner_id: i64,
    pub owner_guild_id: i64,
    /// 0 = 無制限。
    pub max_servers: i64,
    pub private: bool,
    pub password: String,
    pub description: String,
    pub created_at: f64,
    /// 常設ルーム（一覧の上部に固定）。
    pub permanent: bool,
    /// テーマ。"" = テーマなし。
    pub theme: String,
    /// 常設ルームの自動テーマ。
    pub theme_auto: bool,
    /// VC 参加時にテキストチャンネルも自動接続するか。
    pub text_chat: bool,
    /// ルームの言語。"" = 指定なし（全言語に表示）。
    pub language: String,
}

impl RoomConfig {
    /// 保存形式の dict へ変換する（_room_to_dict）。
    pub fn to_dict(&self) -> Json {
        Json::Obj(vec![
            ("name".into(), Json::Str(self.name.clone())),
            ("owner_id".into(), Json::Int(self.owner_id)),
            ("owner_guild_id".into(), Json::Int(self.owner_guild_id)),
            ("max_servers".into(), Json::Int(self.max_servers)),
            ("private".into(), Json::Bool(self.private)),
            ("password".into(), Json::Str(self.password.clone())),
            ("description".into(), Json::Str(self.description.clone())),
            ("created_at".into(), Json::Num(self.created_at)),
            ("permanent".into(), Json::Bool(self.permanent)),
            ("theme".into(), Json::Str(self.theme.clone())),
            ("theme_auto".into(), Json::Bool(self.theme_auto)),
            ("text_chat".into(), Json::Bool(self.text_chat)),
            ("language".into(), Json::Str(self.language.clone())),
        ])
    }

    /// 保存形式から復元する（_room_from_dict）。
    /// dict でない、name が空、数値化できない値がある場合は None。
    /// created_at が無い/偽値の場合は `now` を使う。
    pub fn from_dict(data: &Json, now: f64) -> Option<RoomConfig> {
        let Json::Obj(_) = data else { return None };
        let name = match data.get("name") {
            Some(Json::Str(s)) if !s.is_empty() => s.clone(),
            _ => return None,
        };
        Some(RoomConfig {
            name,
            owner_id: py_int_or_zero(data.get("owner_id"))?,
            owner_guild_id: py_int_or_zero(data.get("owner_guild_id"))?,
            max_servers: py_int_or_zero(data.get("max_servers"))?,
            private: data.get("private").map(|v| v.truthy()).unwrap_or(false),
            password: py_str_or_empty(data.get("password")),
            description: py_str_or_empty(data.get("description")),
            created_at: match data.get("created_at") {
                Some(v) if v.truthy() => py_float(v)?,
                _ => now,
            },
            permanent: data.get("permanent").map(|v| v.truthy()).unwrap_or(false),
            theme: py_str_or_empty(data.get("theme")),
            theme_auto: data.get("theme_auto").map(|v| v.truthy()).unwrap_or(false),
            text_chat: data.get("text_chat").map(|v| v.truthy()).unwrap_or(false),
            language: py_str_or_empty(data.get("language")),
        })
    }
}

/// Python の `int(value or 0)`。変換できない場合は None。
fn py_int_or_zero(v: Option<&Json>) -> Option<i64> {
    match v {
        None | Some(Json::Null) => Some(0),
        Some(Json::Bool(b)) => Some(*b as i64),
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(f)) => {
            if *f == 0.0 {
                Some(0)
            } else if f.is_finite() {
                Some(*f as i64)
            } else {
                None
            }
        }
        Some(Json::Str(s)) => {
            if s.is_empty() {
                Some(0)
            } else {
                s.trim().parse::<i64>().ok()
            }
        }
        Some(_) => None,
    }
}

/// Python の float(value)。
fn py_float(v: &Json) -> Option<f64> {
    match v {
        Json::Int(n) => Some(*n as f64),
        Json::Num(f) => Some(*f),
        Json::Bool(b) => Some(*b as i64 as f64),
        Json::Str(s) => s.trim().parse::<f64>().ok(),
        _ => None,
    }
}

/// Python の `str(value or "")`（文字列以外は空に落とす近似。
/// 保存データは文字列前提のため、数値等は Python の str() と異なる）。
fn py_str_or_empty(v: Option<&Json>) -> String {
    match v {
        Some(Json::Str(s)) => s.clone(),
        _ => String::new(),
    }
}

/// 公式の常設ルームのうち、まだ無いものを作る（ensure_official_rooms）。
/// 既にある名前（公式・ユーザー作成を問わず）は変更しない。
/// 戻り値は作ったルーム（created_at は `now`）。
pub fn ensure_official_rooms(existing_names: &HashSet<String>, now: f64) -> Vec<RoomConfig> {
    let mut created = Vec::new();
    for (code, theme_name, theme_desc, free_name, free_desc) in OFFICIAL_ROOMS {
        for (name, desc, auto) in [
            (theme_name, theme_desc, true),
            (free_name, free_desc, false),
        ] {
            if existing_names.contains(name) {
                continue;
            }
            created.push(RoomConfig {
                name: name.to_string(),
                owner_id: 0,
                owner_guild_id: 0,
                max_servers: 0,
                private: false,
                password: String::new(),
                description: desc.to_string(),
                created_at: now,
                permanent: true,
                theme: String::new(),
                theme_auto: auto,
                text_chat: false,
                language: code.to_string(),
            });
        }
    }
    created
}

/// 自動テーマの常設ルームへその日のテーマを割り当てる
/// （rotate_room_themes）。テーマが変わったルーム名を返す。
pub fn rotate_room_themes(rooms: &mut [RoomConfig], day_ordinal: i64) -> Vec<String> {
    let mut changed = Vec::new();
    for room in rooms.iter_mut() {
        if !room.permanent || !room.theme_auto {
            continue;
        }
        let lang = if room.language.is_empty() {
            "ja"
        } else {
            &room.language
        };
        let theme = theme_for(&room.name, day_ordinal, Some(lang));
        if !theme.is_empty() && theme != room.theme {
            room.theme = theme;
            changed.push(room.name.clone());
        }
    }
    changed
}

/// ルームを消せるか（_can_delete_room）。
/// 作成者本人か、ルームを作ったサーバーでサーバー管理権限を持つ人だけ。
/// `guild` は (ギルド ID, manage_guild 権限)。
pub fn can_delete_room(room: &RoomConfig, user_id: i64, guild: Option<(u64, bool)>) -> bool {
    if user_id == room.owner_id {
        return true;
    }
    let Some((guild_id, manage_guild)) = guild else {
        return false;
    };
    if guild_id as i64 != room.owner_guild_id {
        return false;
    }
    manage_guild
}

/// Webhook の username に使えない語を似た文字へ置換する
/// （_safe_webhook_username）。80 文字で切り、前後の空白を落とし、
/// 空なら "unknown"。
pub fn safe_webhook_username(name: &str) -> String {
    let mut result = name.to_string();
    for (word, ch, repl) in [("discord", 'i', 'і'), ("clyde", 'y', 'у')] {
        result = replace_banned_word(&result, word, ch, repl);
    }
    let truncated: String = result.chars().take(80).collect();
    let trimmed = truncated.trim();
    if trimmed.is_empty() {
        "unknown".to_string()
    } else {
        trimmed.to_string()
    }
}

/// 大小無視で word を探し、一致部分の中の ch / ch.upper() を
/// repl / repl.upper() へ置換する（re.sub の IGNORECASE 相当、ASCII 範囲）。
fn replace_banned_word(text: &str, word: &str, ch: char, repl: char) -> String {
    let chars: Vec<char> = text.chars().collect();
    let wchars: Vec<char> = word.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    let mut i = 0;
    while i < chars.len() {
        if i + wchars.len() <= chars.len()
            && chars[i..i + wchars.len()]
                .iter()
                .zip(wchars.iter())
                .all(|(a, b)| a.eq_ignore_ascii_case(b))
        {
            for k in 0..wchars.len() {
                let c = chars[i + k];
                if c == ch {
                    out.push(repl);
                } else if c == ch.to_ascii_uppercase() {
                    out.push(repl.to_uppercase().next().unwrap_or(repl));
                } else {
                    out.push(c);
                }
            }
            i += wchars.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out.into_iter().collect()
}

/// watchdog の見回り間隔（_watchdog_interval_seconds）。
/// 接続中のクライアントがある間だけ短くする。
pub fn watchdog_interval_seconds(room_client_counts: &[usize]) -> f64 {
    if room_client_counts.iter().any(|&n| n > 0) {
        PLAYBACK_WATCHDOG_SECONDS
    } else {
        PLAYBACK_WATCHDOG_IDLE_SECONDS
    }
}

// ---------------------------------------------------------------- 音声
/// 16bit PCM フレームを足し合わせて 1 本にする（audio.py の
/// mix_pcm_frames）。int32 で加算し ±32767 へクリップ。
/// フレームが無ければ無音（3840 バイト）、1 本ならそのまま。
pub fn mix_pcm_frames(frames: &[&[u8]]) -> Vec<u8> {
    if frames.is_empty() {
        return vec![0; FRAME_BYTE_SIZE];
    }
    if frames.len() == 1 {
        return frames[0].to_vec();
    }
    let len = frames.iter().map(|f| f.len() / 2).min().unwrap_or(0);
    let mut out = Vec::with_capacity(len * 2);
    for i in 0..len {
        let mut acc: i32 = 0;
        for f in frames {
            acc += i16::from_le_bytes([f[i * 2], f[i * 2 + 1]]) as i32;
        }
        let clipped = acc.clamp(-32768, 32767) as i16;
        out.extend_from_slice(&clipped.to_le_bytes());
    }
    out
}

struct Track {
    buf: Vec<u8>,
    started: bool,
    last_write: f64,
}

/// 他サーバーから届いた音声を再生するソースのバッファ部
/// （audio.py の GlobalAudioSource）。時刻は引数で注入する。
pub struct GlobalAudioSource {
    tracks: Vec<(u64, Track)>,
}

impl Default for GlobalAudioSource {
    fn default() -> Self {
        Self::new()
    }
}

impl GlobalAudioSource {
    pub fn new() -> Self {
        GlobalAudioSource { tracks: Vec::new() }
    }

    /// 話者数。
    pub fn track_count(&self) -> usize {
        self.tracks.len()
    }

    /// 話者のバッファ長（バイト）。
    pub fn buffered_len(&self, user_id: u64) -> usize {
        self.tracks
            .iter()
            .find(|(id, _)| *id == user_id)
            .map(|(_, t)| t.buf.len())
            .unwrap_or(0)
    }

    /// PCM を話者のバッファへ積む（write_pcm）。
    /// 上限（MAX_BUFFER_FRAMES フレーム）を超えたら古い分から捨てる。
    pub fn write_pcm(&mut self, pcm: &[u8], user_id: u64, now: f64) {
        let idx = match self.tracks.iter().position(|(id, _)| *id == user_id) {
            Some(i) => i,
            None => {
                self.tracks.push((
                    user_id,
                    Track {
                        buf: Vec::new(),
                        started: false,
                        last_write: now,
                    },
                ));
                self.tracks.len() - 1
            }
        };
        let track = &mut self.tracks[idx].1;
        track.buf.extend_from_slice(pcm);
        track.last_write = now;
        let overflow = track.buf.len() as isize - (MAX_BUFFER_FRAMES * FRAME_BYTE_SIZE) as isize;
        if overflow > 0 {
            let drop = (overflow - overflow % FRAME_SIZE as isize) as usize;
            track.buf.drain(..drop);
        }
    }

    /// 溜まった古い音を捨てる（discard_stale）。
    /// max_age を超えて書かれていない話者は破棄し、それ以外は
    /// keep_frames フレーム分だけ残す。
    pub fn discard_stale(&mut self, now: f64, max_age: f64, keep_frames: usize) {
        let mut i = 0;
        while i < self.tracks.len() {
            let track = &mut self.tracks[i].1;
            if now - track.last_write > max_age {
                self.tracks.remove(i);
                continue;
            }
            let extra = track.buf.len() as isize - (keep_frames * FRAME_BYTE_SIZE) as isize;
            if extra > 0 {
                let drop = (extra - extra % FRAME_SIZE as isize) as usize;
                track.buf.drain(..drop);
            }
            i += 1;
        }
    }

    /// 20ms 分の合成フレームを読む（read）。
    pub fn read(&mut self, now: f64) -> Vec<u8> {
        let prefill = JITTER_PREFILL_FRAMES * FRAME_BYTE_SIZE;
        let mut frames: Vec<Vec<u8>> = Vec::new();
        let mut i = 0;
        while i < self.tracks.len() {
            let mut remove = false;
            {
                let track = &mut self.tracks[i].1;
                let size = track.buf.len();
                if !track.started {
                    // 話し始めは少し溜めてから流す。端数しか来ていなくても、
                    // 続きが来なければ流しきる
                    if size >= prefill || (size > 0 && now - track.last_write >= TAIL_FLUSH_SECONDS)
                    {
                        track.started = true;
                    } else if size == 0 && now - track.last_write >= TRACK_IDLE_SECONDS {
                        remove = true;
                    } else {
                        i += 1;
                        continue;
                    }
                }
                if !remove {
                    if size >= FRAME_BYTE_SIZE {
                        let frame: Vec<u8> = track.buf.drain(..FRAME_BYTE_SIZE).collect();
                        frames.push(frame);
                    } else if size > 0 {
                        let mut frame = std::mem::take(&mut track.buf);
                        frame.resize(FRAME_BYTE_SIZE, 0);
                        frames.push(frame);
                        track.started = false;
                    } else {
                        track.started = false;
                    }
                }
            }
            if remove {
                self.tracks.remove(i);
            } else {
                i += 1;
            }
        }
        let refs: Vec<&[u8]> = frames.iter().map(|f| f.as_slice()).collect();
        mix_pcm_frames(&refs)
    }
}
/// 言語ごとのテーマプール（themes.py の THEME_POOLS を機械転記）。
pub const THEME_POOLS: [(&str, &[&str]); 8] = [
    (
        "ja",
        &[
            "好きな食べ物",
            "最近ハマっていること",
            "旅行の思い出",
            "子供の頃の夢",
            "おすすめの映画・ドラマ",
            "休日の過ごし方",
            "最近買ってよかったもの",
            "好きな音楽",
            "地元自慢",
            "今週の小さな幸せ",
            "もし宝くじが当たったら",
            "好きなゲーム",
            "最近気になったニュース",
            "得意料理・好きな料理",
            "会ってみたい有名人",
            "今年の目標",
            "好きな季節とその理由",
            "懐かしい遊び",
            "最近笑ったこと",
            "おすすめの本・漫画",
            "好きな動物・ペットの話",
            "行ってみたい場所",
            "学生時代の思い出",
            "最近見た夢",
            "好きなアニメ",
            "無人島に持っていくなら",
            "最近挑戦したこと",
            "好きな飲み物",
            "自分へのご褒美",
            "懐かしい番組・アニメ",
            "好きな匂い・音",
            "タイムマシンで行きたい時代",
            "好きなスポーツ",
            "よく見る動画・配信",
            "給食の思い出",
            "最近のやらかし",
            "おすすめのお店",
            "好きな色・ファッション",
            "宝物・大事なもの",
            "もし一日だけ何でもできたら",
        ],
    ),
    (
        "en",
        &[
            "Favorite foods",
            "What you're into lately",
            "Travel memories",
            "Childhood dreams",
            "Movie & show recommendations",
            "How you spend your days off",
            "Best recent purchases",
            "Favorite music",
            "Brag about your hometown",
            "A small happiness from this week",
            "If you won the lottery",
            "Favorite games",
            "News that caught your eye",
            "Your signature dish / favorite food to cook",
            "A celebrity you'd like to meet",
            "Your goals for this year",
            "Favorite season, and why",
            "Nostalgic games from childhood",
            "Something that made you laugh recently",
            "Book & manga recommendations",
            "Favorite animals / pet stories",
            "Places you'd love to visit",
            "School-day memories",
            "A dream you had recently",
            "Favorite anime",
            "What you'd take to a deserted island",
            "Something you tried recently",
            "Favorite drinks",
            "Treats you give yourself",
            "Nostalgic TV shows & anime",
            "Favorite smells & sounds",
            "Which era you'd visit with a time machine",
            "Favorite sports",
            "Videos & streams you watch a lot",
            "School lunch memories",
            "A recent blunder",
            "Shop & restaurant recommendations",
            "Favorite colors & fashion",
            "Treasures & things you cherish",
            "If you could do anything for one day",
        ],
    ),
    (
        "zh",
        &[
            "喜欢的食物",
            "最近沉迷的事情",
            "旅行的回忆",
            "小时候的梦想",
            "推荐的电影·电视剧",
            "休息日怎么过",
            "最近买了很满意的东西",
            "喜欢的音乐",
            "家乡自豪",
            "本周的小幸福",
            "如果中了彩票",
            "喜欢的游戏",
            "最近在意的新闻",
            "拿手菜·喜欢的料理",
            "想见的名人",
            "今年的目标",
            "喜欢的季节和理由",
            "怀念的童年游戏",
            "最近笑过的事情",
            "推荐的书·漫画",
            "喜欢的动物·宠物的话题",
            "想去的地方",
            "学生时代的回忆",
            "最近做过的梦",
            "喜欢的动画",
            "去无人岛要带的东西",
            "最近挑战的事情",
            "喜欢的饮品",
            "给自己的奖励",
            "怀念的节目·动画",
            "喜欢的气味·声音",
            "坐时光机想去的时代",
            "喜欢的运动",
            "常看的视频·直播",
            "学校午餐的回忆",
            "最近的糗事",
            "推荐的店铺",
            "喜欢的颜色·时尚",
            "宝贝·珍视的东西",
            "如果有一天可以做任何事",
        ],
    ),
    (
        "ko",
        &[
            "좋아하는 음식",
            "요즘 빠져 있는 것",
            "여행 추억",
            "어릴 적 꿈",
            "추천 영화·드라마",
            "휴일 보내는 법",
            "최근 잘 산 물건",
            "좋아하는 음악",
            "우리 동네 자랑",
            "이번 주의 작은 행복",
            "복권에 당첨된다면",
            "좋아하는 게임",
            "최근 눈에 띈 뉴스",
            "자신 있는 요리·좋아하는 요리",
            "만나고 싶은 유명인",
            "올해의 목표",
            "좋아하는 계절과 그 이유",
            "그리운 어린 시절 놀이",
            "최근 웃었던 일",
            "추천 책·만화",
            "좋아하는 동물·반려동물 이야기",
            "가보고 싶은 곳",
            "학창 시절 추억",
            "최근 꾼 꿈",
            "좋아하는 애니메이션",
            "무인도에 가져갈 것",
            "최근 도전한 것",
            "좋아하는 음료",
            "나를 위한 선물",
            "그리운 방송·애니메이션",
            "좋아하는 향기·소리",
            "타임머신으로 가고 싶은 시대",
            "좋아하는 스포츠",
            "자주 보는 영상·방송",
            "급식 추억",
            "최근의 실수",
            "추천 가게",
            "좋아하는 색·패션",
            "보물·소중한 것",
            "하루만 뭐든 할 수 있다면",
        ],
    ),
    (
        "id",
        &[
            "Makanan favorit",
            "Yang lagi kamu tekuni akhir-akhir ini",
            "Kenangan perjalanan",
            "Impian masa kecil",
            "Rekomendasi film & drama",
            "Cara menghabiskan hari libur",
            "Barang terbaik yang dibeli belakangan ini",
            "Musik favorit",
            "Banggakan kampung halamanmu",
            "Kebahagiaan kecil minggu ini",
            "Kalau menang lotre",
            "Game favorit",
            "Berita yang menarik perhatianmu belakangan ini",
            "Masakan andalan / masakan favorit",
            "Selebriti yang ingin kamu temui",
            "Target tahun ini",
            "Musim favorit dan alasannya",
            "Permainan masa kecil yang bikin nostalgia",
            "Hal yang membuatmu tertawa belakangan ini",
            "Rekomendasi buku & manga",
            "Hewan favorit / cerita hewan peliharaan",
            "Tempat yang ingin dikunjungi",
            "Kenangan masa sekolah",
            "Mimpi yang kamu alami belakangan ini",
            "Anime favorit",
            "Barang yang akan dibawa ke pulau terpencil",
            "Hal baru yang kamu coba belakangan ini",
            "Minuman favorit",
            "Hadiah untuk diri sendiri",
            "Acara TV & anime nostalgia",
            "Aroma & suara favorit",
            "Era yang ingin dikunjungi dengan mesin waktu",
            "Olahraga favorit",
            "Video & siaran yang sering kamu tonton",
            "Kenangan makan siang di sekolah",
            "Kecerobohan belakangan ini",
            "Rekomendasi toko & restoran",
            "Warna & fashion favorit",
            "Harta berharga / barang kesayangan",
            "Kalau bisa melakukan apa saja selama sehari",
        ],
    ),
    (
        "th",
        &[
            "อาหารที่ชอบ",
            "สิ่งที่กำลังอินในช่วงนี้",
            "ความทรงจำการท่องเที่ยว",
            "ความฝันตอนเด็ก",
            "หนัง·ซีรีส์แนะนำ",
            "วิธีใช้วันหยุด",
            "ของที่ซื้อแล้วประทับใจช่วงนี้",
            "เพลงที่ชอบ",
            "อวดบ้านเกิด",
            "ความสุขเล็ก ๆ ในสัปดาห์นี้",
            "ถ้าถูกลอตเตอรี่",
            "เกมที่ชอบ",
            "ข่าวที่สนใจช่วงนี้",
            "เมนูถนัด·อาหารที่ชอบ",
            "คนดังที่อยากเจอ",
            "เป้าหมายปีนี้",
            "ฤดูที่ชอบและเหตุผล",
            "การละเล่นในความทรงจำ",
            "เรื่องที่ทำให้หัวเราะช่วงนี้",
            "หนังสือ·มังงะแนะนำ",
            "สัตว์ที่ชอบ·เรื่องสัตว์เลี้ยง",
            "สถานที่ที่อยากไป",
            "ความทรงจำสมัยเรียน",
            "ฝันที่เห็นช่วงนี้",
            "อนิเมะที่ชอบ",
            "ของที่จะพาไปเกาะร้าง",
            "สิ่งที่ท้าทายช่วงนี้",
            "เครื่องดื่มที่ชอบ",
            "รางวัลให้ตัวเอง",
            "รายการ·อนิเมะในความทรงจำ",
            "กลิ่น·เสียงที่ชอบ",
            "ยุคที่อยากไปด้วยไทม์แมชชีน",
            "กีฬาที่ชอบ",
            "วิดีโอ·ไลฟ์ที่ดูบ่อย",
            "ความทรงจำอาหารกลางวันโรงเรียน",
            "เรื่องพลาด ๆ ช่วงนี้",
            "ร้านแนะนำ",
            "สี·แฟชั่นที่ชอบ",
            "สมบัติ·ของสำคัญ",
            "ถ้ามีหนึ่งวันทำอะไรก็ได้",
        ],
    ),
    (
        "ar",
        &[
            "الأطعمة المفضلة",
            "ما أنت مهتم به مؤخرًا",
            "ذكريات السفر",
            "أحلام الطفولة",
            "أفلام ومسلسلات موصى بها",
            "كيف تقضي أيام العطلة",
            "أفضل ما اشتريته مؤخرًا",
            "الموسيقى المفضلة",
            "افتخر بمسقط رأسك",
            "سعادة صغيرة من هذا الأسبوع",
            "لو فزت باليانصيب",
            "الألعاب المفضلة",
            "أخبار لفتت انتباهك مؤخرًا",
            "طبقك المميز / طعامك المفضل",
            "مشهور تود مقابلته",
            "أهدافك لهذا العام",
            "فصلك المفضل ولماذا",
            "ألعاب طفولة تبعث الحنين",
            "شيء أضحكك مؤخرًا",
            "كتب ومانغا موصى بها",
            "حيواناتك المفضلة / قصص الحيوانات الأليفة",
            "أماكن تود زيارتها",
            "ذكريات أيام الدراسة",
            "حلم رأيته مؤخرًا",
            "الأنمي المفضل",
            "ما ستأخذه إلى جزيرة مهجورة",
            "شيء جربته مؤخرًا",
            "المشروبات المفضلة",
            "مكافآت تمنحها لنفسك",
            "برامج وأنمي من الماضي",
            "روائح وأصوات مفضلة",
            "العصر الذي ستزوره بآلة الزمن",
            "الرياضات المفضلة",
            "فيديوهات وبثوث تشاهدها كثيرًا",
            "ذكريات غداء المدرسة",
            "خطأ وقعت فيه مؤخرًا",
            "متاجر ومطاعم موصى بها",
            "ألوان وأزياء مفضلة",
            "كنوزك وأغراضك العزيزة",
            "لو استطعت فعل أي شيء ليوم واحد",
        ],
    ),
    (
        "hi",
        &[
            "पसंदीदा खाना",
            "आजकल आप किसमें डूबे हैं",
            "यात्रा की यादें",
            "बचपन के सपने",
            "सुझावित फ़िल्में और शो",
            "छुट्टी कैसे बिताते हैं",
            "हाल की सबसे अच्छी खरीदारी",
            "पसंदीदा संगीत",
            "अपने गृहनगर की शान",
            "इस हफ़्ते की छोटी-सी ख़ुशी",
            "अगर लॉटरी लग जाए तो",
            "पसंदीदा गेम",
            "हाल की सुर्खियाँ जो ध्यान खींच गईं",
            "आपकी खास डिश / पसंदीदा खाना",
            "जिस सेलिब्रिटी से मिलना चाहेंगे",
            "इस साल के लक्ष्य",
            "पसंदीदा मौसम और उसकी वजह",
            "बचपन के पुराने खेल",
            "हाल में हँसी दिलाने वाली बात",
            "सुझावित किताबें और मांगा",
            "पसंदीदा जानवर / पालतू की कहानियाँ",
            "जगहें जहाँ जाना चाहेंगे",
            "स्कूल के दिनों की यादें",
            "हाल में देखा सपना",
            "पसंदीदा एनीमे",
            "वीरान द्वीप पर क्या ले जाएँगे",
            "हाल में आज़माई नई चीज़",
            "पसंदीदा पेय",
            "खुद को दिया गया इनाम",
            "पुराने टीवी शो और एनीमे",
            "पसंदीदा खुशबू और आवाज़ें",
            "टाइम मशीन से किस युग में जाएँगे",
            "पसंदीदा खेल",
            "अक्सर देखे जाने वाले वीडियो और स्ट्रीम",
            "स्कूल के लंच की यादें",
            "हाल की कोई गड़बड़",
            "सुझावित दुकानें और रेस्तराँ",
            "पसंदीदा रंग और फ़ैशन",
            "ख़ज़ाना और प्रिय चीज़ें",
            "अगर एक दिन कुछ भी कर सकें तो",
        ],
    ),
];

/// 公式の常設ルーム（rooms.py の OFFICIAL_ROOMS を機械転記）。
/// 値: (テーマ部屋の名前, テーマ部屋の説明, フリー部屋の名前, フリー部屋の説明)
pub const OFFICIAL_ROOMS: [(&str, &str, &str, &str, &str); 8] = [
    (
        "ja",
        "日本語・日替わりテーマ",
        "毎日テーマが変わる常設ルームです。テーマに沿って雑談しましょう。",
        "日本語・フリー雑談",
        "テーマなしの自由な常設ルームです。",
    ),
    (
        "en",
        "English - Daily Theme",
        "A permanent room with a new theme every day.",
        "English - Free Chat",
        "A permanent room with no theme. Chat about anything.",
    ),
    (
        "zh",
        "中文 - 每日主题",
        "每天更换主题的常设房间。",
        "中文 - 自由聊天",
        "没有主题的自由常设房间。",
    ),
    (
        "ko",
        "한국어 - 오늘의 테마",
        "매일 테마가 바뀌는 상설 방입니다.",
        "한국어 - 자유 채팅",
        "테마 없는 자유로운 상설 방입니다.",
    ),
    (
        "id",
        "Bahasa Indonesia - Tema Harian",
        "Ruang permanen dengan tema baru setiap hari.",
        "Bahasa Indonesia - Obrolan Bebas",
        "Ruang permanen tanpa tema. Bebas mengobrol apa saja.",
    ),
    (
        "th",
        "ไทย - ธีมประจำวัน",
        "ห้องถาวรที่เปลี่ยนธีมทุกวัน",
        "ไทย - ห้องคุยอิสระ",
        "ห้องถาวรไม่มีธีม คุยได้ทุกเรื่อง",
    ),
    (
        "ar",
        "العربية - موضوع اليوم",
        "غرفة دائمة بموضوع جديد كل يوم.",
        "العربية - دردشة حرة",
        "غرفة دائمة بدون موضوع. دردش بحرية.",
    ),
    (
        "hi",
        "हिन्दी - दैनिक थीम",
        "हर दिन नई थीम वाला स्थायी रूम।",
        "हिन्दी - फ्री चैट",
        "बिना थीम का स्थायी रूम। किसी भी विषय पर बात करें।",
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn theme_cases() {
        // Python 原本のオラクル
        for pool in THEME_POOLS {
            assert_eq!(pool.1.len(), 40);
        }
        assert_eq!(room_offset("日本語・日替わりテーマ"), 2336198409);
        let cases = [
            (
                "日本語・日替わりテーマ",
                (2026, 12, 4),
                Some("ja"),
                "子供の頃の夢",
            ),
            (
                "日本語・日替わりテーマ",
                (2026, 12, 5),
                Some("ja"),
                "おすすめの映画・ドラマ",
            ),
            (
                "English - Daily Theme",
                (2026, 12, 4),
                Some("en"),
                "Favorite season, and why",
            ),
            (
                "日本語・日替わりテーマ",
                (2026, 12, 4),
                Some("en"),
                "Childhood dreams",
            ),
            ("x", (2025, 1, 1), Some("fr"), "行ってみたい場所"),
        ];
        for (room, (y, m, d), lang, want) in cases {
            assert_eq!(theme_for(room, date_ordinal(y, m, d), lang), want, "{room}");
        }
        // 2026-12-04 15:00 UTC = JST 2026-12-05 00:00
        let ts = 1796396400.0; // 2026-12-04T15:00:00Z
        assert_eq!(theme_day(ts), (2026, 12, 5));
        assert_eq!(pool_for(Some("fr")), pool_for(Some("ja")));
        assert_eq!(pool_for(None), pool_for(Some("ja")));
    }

    #[test]
    fn lang_cases() {
        // Python 原本のオラクル
        assert_eq!(locale_label("ja"), "日本語");
        assert_eq!(locale_label("en"), "English");
        assert_eq!(locale_label("xx"), "xx");
        assert!(room_visible("ja", None));
        assert!(room_visible("", Some("ja")));
        assert!(room_visible("ja", Some("ja")));
        assert!(!room_visible("en", Some("ja")));
        assert_eq!(effective_filter_lang(Some("all"), "ja"), None);
        assert_eq!(
            effective_filter_lang(Some("en"), "ja"),
            Some("en".to_string())
        );
        assert_eq!(effective_filter_lang(None, "ko"), Some("ko".to_string()));
        assert_eq!(
            effective_filter_lang(Some(""), "ja"),
            Some("ja".to_string())
        );
    }

    #[test]
    fn room_dict_roundtrip() {
        // Python 原本のオラクル
        let room = RoomConfig {
            name: "テスト".to_string(),
            owner_id: 5,
            owner_guild_id: 6,
            max_servers: 3,
            private: true,
            password: "pw".to_string(),
            description: "説明".to_string(),
            created_at: 123.5,
            permanent: true,
            theme: "話題".to_string(),
            theme_auto: true,
            text_chat: true,
            language: "ja".to_string(),
        };
        let dict = room.to_dict();
        let back = RoomConfig::from_dict(&dict, 999.0).expect("roundtrip");
        assert_eq!(back, room);
        // 不正な入力は None
        assert!(RoomConfig::from_dict(&Json::Null, 0.0).is_none());
        assert!(RoomConfig::from_dict(&Json::Obj(vec![]), 0.0).is_none());
        let empty_name = Json::Obj(vec![("name".into(), Json::Str(String::new()))]);
        assert!(RoomConfig::from_dict(&empty_name, 0.0).is_none());
        let bad_owner = Json::Obj(vec![
            ("name".into(), Json::Str("ok".into())),
            ("owner_id".into(), Json::Str("zz".into())),
        ]);
        assert!(RoomConfig::from_dict(&bad_owner, 0.0).is_none());
        // 部分的な dict は既定値で埋まる
        let partial = Json::Obj(vec![("name".into(), Json::Str("ok".into()))]);
        let room = RoomConfig::from_dict(&partial, 777.0).expect("partial");
        assert_eq!(room.owner_id, 0);
        assert_eq!(room.created_at, 777.0);
        assert!(!room.private);
        assert_eq!(room.language, "");
    }

    #[test]
    fn official_rooms_flow() {
        // Python 原本のオラクル（16 件作成、2 回目は 0 件）
        let created = ensure_official_rooms(&HashSet::new(), 100.0);
        assert_eq!(created.len(), 16);
        let names: HashSet<String> = created.iter().map(|r| r.name.clone()).collect();
        assert_eq!(ensure_official_rooms(&names, 100.0).len(), 0);
        let theme_room = created
            .iter()
            .find(|r| r.name == "日本語・日替わりテーマ")
            .unwrap();
        assert!(theme_room.permanent);
        assert!(theme_room.theme_auto);
        assert_eq!(theme_room.language, "ja");
        let free_room = created
            .iter()
            .find(|r| r.name == "日本語・フリー雑談")
            .unwrap();
        assert!(!free_room.theme_auto);
        // テーマ回転: 自動テーマの常設ルームだけ変わる
        let mut rooms = created.clone();
        let changed = rotate_room_themes(&mut rooms, date_ordinal(2026, 12, 4));
        assert_eq!(changed.len(), 8);
        assert!(changed.contains(&"日本語・日替わりテーマ".to_string()));
        let room = rooms
            .iter()
            .find(|r| r.name == "日本語・日替わりテーマ")
            .unwrap();
        assert_eq!(room.theme, "子供の頃の夢");
        // 同じ日にもう一度回しても変わらない
        assert!(rotate_room_themes(&mut rooms, date_ordinal(2026, 12, 4)).is_empty());
    }

    #[test]
    fn permissions_and_names() {
        let room = RoomConfig {
            name: "r".to_string(),
            owner_id: 5,
            owner_guild_id: 6,
            max_servers: 0,
            private: false,
            password: String::new(),
            description: String::new(),
            created_at: 0.0,
            permanent: false,
            theme: String::new(),
            theme_auto: false,
            text_chat: false,
            language: String::new(),
        };
        assert!(can_delete_room(&room, 5, None));
        assert!(!can_delete_room(&room, 7, None));
        assert!(can_delete_room(&room, 7, Some((6, true))));
        assert!(!can_delete_room(&room, 7, Some((6, false))));
        assert!(!can_delete_room(&room, 7, Some((99, true))));
        assert_eq!(safe_webhook_username("discord user"), "dіscord user");
        assert_eq!(safe_webhook_username("CLYDE"), "CLУDE");
        assert_eq!(safe_webhook_username("  hello  "), "hello");
        assert_eq!(safe_webhook_username("   "), "unknown");
        assert_eq!(watchdog_interval_seconds(&[]), 30.0);
        assert_eq!(watchdog_interval_seconds(&[0, 0]), 30.0);
        assert_eq!(watchdog_interval_seconds(&[0, 2]), 2.0);
    }

    fn frame_with(samples: &[i16]) -> Vec<u8> {
        let mut out = vec![0u8; FRAME_BYTE_SIZE];
        for (i, s) in samples.iter().enumerate() {
            out[i * 2..i * 2 + 2].copy_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn mix_cases() {
        // Python 原本のオラクル
        assert_eq!(mix_pcm_frames(&[]), vec![0u8; 3840]);
        let a = frame_with(&[1000, -2000, 30000]);
        let b = frame_with(&[1000, -2000, 10000]);
        let mixed = mix_pcm_frames(&[&a, &b]);
        assert_eq!(mixed.len(), 3840);
        let head: Vec<i16> = (0..3)
            .map(|i| i16::from_le_bytes([mixed[i * 2], mixed[i * 2 + 1]]))
            .collect();
        assert_eq!(head, [2000, -4000, 32767]);
        assert_eq!(mix_pcm_frames(&[&a]), a);
    }

    #[test]
    fn audio_source_flow() {
        let frame = frame_with(&[500; 8]);
        let mut src = GlobalAudioSource::new();
        // 何も無ければ無音
        assert_eq!(src.read(0.0), vec![0u8; 3840]);
        // 1 フレームだけでは prefill (3) に足りず、まだ流れない
        src.write_pcm(&frame, 42, 0.0);
        assert_eq!(src.read(0.01), vec![0u8; 3840]);
        // 3 フレーム溜まると流れ始める
        src.write_pcm(&frame, 42, 0.01);
        src.write_pcm(&frame, 42, 0.02);
        let out = src.read(0.03);
        assert_eq!(out[0..2], 500i16.to_le_bytes());
        assert_eq!(src.buffered_len(42), 2 * 3840);
        // 端数は TAIL_FLUSH (0.08 秒) 経過後にゼロ埋めで流れる
        let mut src2 = GlobalAudioSource::new();
        src2.write_pcm(&frame[..1000], 7, 0.0);
        assert_eq!(src2.read(0.01), vec![0u8; 3840]);
        let flushed = src2.read(0.09);
        assert_eq!(flushed.len(), 3840);
        assert_eq!(flushed[0..2], 500i16.to_le_bytes());
        assert_eq!(src2.buffered_len(7), 0);
        // 上限を超えたら古い分から捨てる（50 フレーム = 192000 バイト）
        let mut src3 = GlobalAudioSource::new();
        let big = vec![0u8; 60 * 3840];
        src3.write_pcm(&big, 9, 0.0);
        assert_eq!(src3.buffered_len(9), 192000);
        // discard_stale: 新しい書き込みは keep_frames (5) 分 = 19200 に削る
        src3.discard_stale(0.1, 0.5, 5);
        assert_eq!(src3.buffered_len(9), 19200);
        // 古い話者は破棄される
        src3.discard_stale(10.0, 0.5, 5);
        assert_eq!(src3.track_count(), 0);
    }
}
