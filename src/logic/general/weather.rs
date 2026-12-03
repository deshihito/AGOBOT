//! 天気予報（気象庁 bosai）の地域表・予報JSONパース・表示整形の純粋ロジック。
//! 元: core/general/weather/areas.py / forecast.py / render.py
//!
//! 対象外: 予報JSONの取得（forecast.fetch_forecast の HTTP）、カード画像の
//! 描画（render.py の PIL 部分。ただし日付・天気文・気温の文字列整形は
//! ここに移植した）、前回地域の保存（store.py のファイル永続化）。
//!
//! Python 版との差分:
//! - 日時は datetime の代わりに ISO 文字列のまま保持する（report_datetime /
//!   fetched_at）。パース内部で必要な日付と時刻（時）だけを取り出す。
//! - `_parse_dt` は fromisoformat の完全互換ではなく、JMA が返す
//!   `YYYY-MM-DDTHH:MM:SS+09:00` 形式（日付のみ含む）を検証できる範囲で再現。
//! - JSON の値は同梱の最小限の `Json` 型で受ける（依存追加を避けるため）。

// ---------------------------------------------------------------------
// 最小限の JSON 値とパーサ（Python の dict/list/int/float 判定の再現用）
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
            '"' => match self.parse_string()? {
                Json::Str(s) => Some(Json::Str(s)),
                _ => None,
            },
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
                                // サロゲートペア
                                if self.peek() == Some('\\') {
                                    self.pos += 1;
                                    if self.peek() == Some('u') {
                                        self.pos += 1;
                                        let lo = self.parse_hex4()?;
                                        let cp = 0x10000
                                            + (((hi - 0xD800) as u32) << 10)
                                            + (lo as u32).wrapping_sub(0xDC00);
                                        out.push(char::from_u32(cp).unwrap_or('\u{FFFD}'));
                                        continue;
                                    }
                                    return None;
                                }
                                return None;
                            }
                            out.push(char::from_u32(hi as u32).unwrap_or('\u{FFFD}'));
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u16> {
        let mut value: u16 = 0;
        for _ in 0..4 {
            let c = self.peek()?;
            self.pos += 1;
            value = value * 16 + c.to_digit(16)? as u16;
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
            if let Ok(n) = text.parse::<i64>() {
                return Some(Json::Int(n));
            }
        }
        text.parse::<f64>().ok().map(Json::Num)
    }
}

// ---------------------------------------------------------------------
// 地域表（areas.py）
// ---------------------------------------------------------------------

/// (ブロックコード, ブロック表示名, ((office コード, 表示名), ...))
/// 出典: 気象庁 bosai common/const/area.json の centers / offices（2026-11 取得）。
pub type AreaBlock = (
    &'static str,
    &'static str,
    &'static [(&'static str, &'static str)],
);

pub static BLOCKS: &[AreaBlock] = &[
    (
        "010100",
        "北海道",
        &[
            ("011000", "宗谷地方"),
            ("012000", "上川・留萌地方"),
            ("013000", "網走・北見・紋別地方"),
            ("014030", "十勝地方"),
            ("014100", "釧路・根室地方"),
            ("015000", "胆振・日高地方"),
            ("016000", "石狩・空知・後志地方"),
            ("017000", "渡島・檜山地方"),
        ],
    ),
    (
        "010200",
        "東北",
        &[
            ("020000", "青森県"),
            ("030000", "岩手県"),
            ("040000", "宮城県"),
            ("050000", "秋田県"),
            ("060000", "山形県"),
            ("070000", "福島県"),
        ],
    ),
    (
        "010300",
        "関東甲信",
        &[
            ("080000", "茨城県"),
            ("090000", "栃木県"),
            ("100000", "群馬県"),
            ("110000", "埼玉県"),
            ("120000", "千葉県"),
            ("130000", "東京都"),
            ("140000", "神奈川県"),
            ("190000", "山梨県"),
            ("200000", "長野県"),
        ],
    ),
    (
        "010400",
        "東海",
        &[
            ("210000", "岐阜県"),
            ("220000", "静岡県"),
            ("230000", "愛知県"),
            ("240000", "三重県"),
        ],
    ),
    (
        "010500",
        "北陸",
        &[
            ("150000", "新潟県"),
            ("160000", "富山県"),
            ("170000", "石川県"),
            ("180000", "福井県"),
        ],
    ),
    (
        "010600",
        "近畿",
        &[
            ("250000", "滋賀県"),
            ("260000", "京都府"),
            ("270000", "大阪府"),
            ("280000", "兵庫県"),
            ("290000", "奈良県"),
            ("300000", "和歌山県"),
        ],
    ),
    (
        "010700",
        "中国",
        &[
            ("310000", "鳥取県"),
            ("320000", "島根県"),
            ("330000", "岡山県"),
            ("340000", "広島県"),
        ],
    ),
    (
        "010800",
        "四国",
        &[
            ("360000", "徳島県"),
            ("370000", "香川県"),
            ("380000", "愛媛県"),
            ("390000", "高知県"),
        ],
    ),
    (
        "010900",
        "九州北部",
        &[
            ("350000", "山口県"),
            ("400000", "福岡県"),
            ("410000", "佐賀県"),
            ("420000", "長崎県"),
            ("430000", "熊本県"),
            ("440000", "大分県"),
        ],
    ),
    (
        "011000",
        "九州南部・奄美",
        &[
            ("450000", "宮崎県"),
            ("460040", "奄美地方"),
            ("460100", "鹿児島県（奄美地方除く）"),
        ],
    ),
    (
        "011100",
        "沖縄",
        &[
            ("471000", "沖縄本島地方"),
            ("472000", "大東島地方"),
            ("473000", "宮古島地方"),
            ("474000", "八重山地方"),
        ],
    ),
];

/// 定時投稿の「全国の天気」カードに載せる主要地点（office コード, 表示名）。
pub static MAJOR_CITIES: &[(&str, &str)] = &[
    ("016000", "札幌"),
    ("040000", "仙台"),
    ("150000", "新潟"),
    ("130000", "東京"),
    ("170000", "金沢"),
    ("230000", "名古屋"),
    ("270000", "大阪"),
    ("340000", "広島"),
    ("390000", "高知"),
    ("400000", "福岡"),
    ("460100", "鹿児島"),
    ("471000", "那覇"),
];

/// ブロック配下の (office コード, 表示名)（未知のブロックは空）。
pub fn offices_of_block(block_code: &str) -> &'static [(&'static str, &'static str)] {
    for (block, _label, offices) in BLOCKS {
        if *block == block_code {
            return offices;
        }
    }
    &[]
}

/// office コードの表示名（表に無ければ None）。
pub fn office_name(code: Option<&str>) -> Option<&'static str> {
    let code = code?;
    if code.is_empty() {
        return None;
    }
    for (_block, _label, offices) in BLOCKS {
        for (office_code, name) in *offices {
            if *office_code == code {
                return Some(name);
            }
        }
    }
    None
}

/// office コード -> ブロックコード（表に無ければ None）。
pub fn office_block(code: &str) -> Option<&'static str> {
    for (block, _label, offices) in BLOCKS {
        for (office_code, _name) in *offices {
            if *office_code == code {
                return Some(block);
            }
        }
    }
    None
}

/// ブロックコード -> 表示名（表に無ければ None）。
pub fn block_label(block_code: &str) -> Option<&'static str> {
    for (block, label, _offices) in BLOCKS {
        if *block == block_code {
            return Some(label);
        }
    }
    None
}

/// コード／名称から office コードを解決する（/quick 等の文字列指定用）。
///
/// - 6桁のコードがそのまま表にあればそれを返す。
/// - 表示名の完全一致・部分一致（前方優先）でも解決する。
/// - 解決できなければ None。
/// - 空文字列は None だが、空白のみの文字列は Python 版どおり
///   strip 後の空文字が全名称に前方一致するため先頭の office を返す。
pub fn resolve_area(query: Option<&str>) -> Option<&'static str> {
    let query = query?;
    if query.is_empty() {
        return None;
    }
    let text = query.trim();
    for (_block, _label, offices) in BLOCKS {
        for (code, _name) in *offices {
            if *code == text {
                return Some(code);
            }
        }
    }
    for (_block, _label, offices) in BLOCKS {
        for (code, name) in *offices {
            if *name == text {
                return Some(code);
            }
        }
    }
    for (_block, _label, offices) in BLOCKS {
        for (code, name) in *offices {
            if name.starts_with(text) || text.contains(name) {
                return Some(code);
            }
        }
    }
    None
}

// ---------------------------------------------------------------------
// 予報パース（forecast.py）
// ---------------------------------------------------------------------

pub const FORECAST_URL: &str = "https://www.jma.go.jp/bosai/forecast/data/forecast/{code}.json";
pub const USER_AGENT: &str = "AGOBOT/1.0 (+https://agobot.app; weather)";

/// 短期予報（今日・明日・明後日）の1日分。
#[derive(Debug, Clone, PartialEq)]
pub struct DayForecast {
    pub date: String, // YYYY-MM-DD（JST）
    pub weather_code: String,
    pub weather_text: String,
    pub pop: Option<i64>, // その日の降水確率（6時間値の最大、%）
    pub temp_min: Option<i64>,
    pub temp_max: Option<i64>,
}

/// 週間予報の1日分。
#[derive(Debug, Clone, PartialEq)]
pub struct WeeklyDay {
    pub date: String, // YYYY-MM-DD（JST）
    pub weather_code: String,
    pub pop: Option<i64>,
    pub temp_min: Option<i64>,
    pub temp_max: Option<i64>,
    pub reliability: String, // 信頼度 A/B/C（先頭日などは空）
}

/// 1つの発表官署ぶんの予報（代表区域 = 先頭の一次細分区域）。
#[derive(Debug, Clone, PartialEq)]
pub struct AreaForecast {
    pub office_code: String,
    pub area_name: String,  // 一次細分区域名（例: 東京地方）
    pub point_name: String, // 気温の代表地点名（例: 東京）
    pub publishing_office: String,
    pub report_datetime: Option<String>, // ISO 文字列（Python 版は datetime）
    pub fetched_at: String,              // ISO 文字列（Python 版は datetime）
    pub days: Vec<DayForecast>,
    pub weekly: Vec<WeeklyDay>,
}

/// 気象庁の天気コード（3桁）を大分類に寄せる。
///
/// 1xx=晴れ系 / 2xx=くもり系 / 3xx=雨系 / 4xx=雪系。先頭桁が
/// その日の主たる天気を表す（313「雨のち晴れ」等も雨系に寄せる）。
pub fn weather_kind(weather_code: Option<&str>) -> &'static str {
    let code = weather_code.unwrap_or("").trim();
    match code.chars().next() {
        Some('1') => "sunny",
        Some('2') => "cloudy",
        Some('3') => "rain",
        Some('4') => "snow",
        _ => "unknown",
    }
}

/// Python 版 `_to_int`（int(float(value))、変換できなければ None）。
fn to_int(value: Option<&Json>) -> Option<i64> {
    match value {
        None | Some(Json::Null) => None,
        Some(Json::Bool(b)) => Some(*b as i64),
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        Some(Json::Str(s)) => {
            if s.is_empty() {
                None
            } else {
                s.parse::<f64>().ok().map(|n| n as i64)
            }
        }
        Some(Json::Arr(_)) | Some(Json::Obj(_)) => None,
    }
}

fn date_of(iso: &str) -> String {
    iso.chars().take(10).collect()
}

/// ISO 文字列から (日付, 時) を取り出す。解釈できなければ None。
/// Python 版 `_parse_dt`（datetime.fromisoformat）の近似:
/// 日付のみは 0 時として扱う。
fn parse_dt_parts(iso: &Json) -> Option<(String, u32)> {
    let text = iso.as_str()?;
    let date = date_of(text);
    let bytes: Vec<char> = text.chars().collect();
    // YYYY-MM-DD の形を検証する
    let d: Vec<&str> = date.split('-').collect();
    if d.len() != 3 {
        return None;
    }
    let year: i64 = d[0].parse().ok()?;
    let month: u32 = d[1].parse().ok()?;
    let day: u32 = d[2].parse().ok()?;
    if !(1..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    if bytes.len() == 10 {
        return Some((date, 0));
    }
    if bytes.len() < 13 || (bytes[10] != 'T' && bytes[10] != ' ') {
        return None;
    }
    let hour: String = bytes[11..13].iter().collect();
    let hour: u32 = hour.parse().ok()?;
    if hour > 23 {
        return None;
    }
    Some((date, hour))
}

fn series_with<'a>(report: &'a Json, key: &str) -> Option<&'a Json> {
    let series_list = report.get("timeSeries")?.as_arr()?;
    for series in series_list {
        let areas = series.get("areas").and_then(|a| a.as_arr());
        if let Some(areas) = areas {
            if let Some(first) = areas.first() {
                if first.get(key).is_some() {
                    return Some(series);
                }
            }
        }
    }
    None
}

fn area_by_code<'a>(series: Option<&'a Json>, code: &str) -> Option<&'a Json> {
    let series = series?;
    let areas = series.get("areas")?.as_arr()?;
    for area in areas {
        let area_code = area
            .get("area")
            .and_then(|a| a.get("code"))
            .and_then(|c| c.as_str())
            .unwrap_or("");
        if area_code == code {
            return Some(area);
        }
    }
    None
}

/// 短期の気温系列（地点別）を {日付: (min, max)} に畳む。
///
/// 気象庁の temps 系列は 00時/09時 の時刻定義で並ぶが、00時枠は
/// 「その日の最低気温」ではない。そのため当日ぶんは 09時枠を最高とし
/// 最低は出さない（None）。明日は 00時枠=最低 / 09時枠=最高。
fn daily_temps(
    series: Option<&Json>,
    today: Option<&str>,
) -> Vec<(String, Option<i64>, Option<i64>)> {
    let mut result: Vec<(String, Option<i64>, Option<i64>)> = Vec::new();
    let series = match series {
        Some(s) => s,
        None => return result,
    };
    let areas = match series.get("areas").and_then(|a| a.as_arr()) {
        Some(a) if !a.is_empty() => a,
        _ => return result,
    };
    let temps = areas[0].get("temps").and_then(|t| t.as_arr());
    let temps: &[Json] = temps.map(|v| v.as_slice()).unwrap_or(&[]);
    let defines = series.get("timeDefines").and_then(|t| t.as_arr());
    let defines: &[Json] = defines.map(|v| v.as_slice()).unwrap_or(&[]);
    for (iso, value) in defines.iter().zip(temps.iter()) {
        let (date, hour) = match iso
            .as_str()
            .and_then(|s| parse_dt_parts(&Json::Str(s.to_string())))
        {
            Some(parts) => parts,
            None => continue,
        };
        let temp = match to_int(Some(value)) {
            Some(t) => t,
            None => continue,
        };
        let idx = match result.iter().position(|(d, _, _)| *d == date) {
            Some(i) => i,
            None => {
                result.push((date.clone(), None, None));
                result.len() - 1
            }
        };
        if Some(date.as_str()) == today {
            // 当日: 09時枠が最高。00時枠は最低には使わず最高の候補としてだけ見る。
            let slot = &mut result[idx];
            slot.2 = Some(match slot.2 {
                None => temp,
                Some(cur) => cur.max(temp),
            });
            slot.1 = None;
        } else if hour == 0 {
            result[idx].1 = Some(temp);
        } else if hour == 9 {
            result[idx].2 = Some(temp);
        }
    }
    result
}

/// 6時間ごとの降水確率を {日付: 最大値} に畳む（対象区域ぶん）。
fn daily_pops(series: Option<&Json>, area_code: &str) -> Vec<(String, i64)> {
    let mut result: Vec<(String, i64)> = Vec::new();
    let area = match area_by_code(series, area_code) {
        Some(a) => a,
        None => return result,
    };
    let series = series.unwrap();
    let pops = area.get("pops").and_then(|p| p.as_arr());
    let pops: &[Json] = pops.map(|v| v.as_slice()).unwrap_or(&[]);
    let defines = series.get("timeDefines").and_then(|t| t.as_arr());
    let defines: &[Json] = defines.map(|v| v.as_slice()).unwrap_or(&[]);
    for (iso, value) in defines.iter().zip(pops.iter()) {
        let pop = match to_int(Some(value)) {
            Some(p) => p,
            None => continue,
        };
        let date = date_of(iso.as_str().unwrap_or(""));
        match result.iter_mut().find(|(d, _)| *d == date) {
            Some(slot) => slot.1 = slot.1.max(pop),
            None => result.push((date, pop)),
        }
    }
    result
}

fn lookup<'a, V>(pairs: &'a [(String, V)], key: &str) -> Option<&'a V> {
    pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

/// 予報JSON（2レポートのリスト）を AreaForecast に変換する。
///
/// 構造が想定と違う場合は Err（Python 版 WeatherFetchError の文言）。
/// 代表区域は短期予報の先頭の一次細分区域、気温は先頭の地点を使う。
pub fn parse_forecast(
    payload: &Json,
    office_code: &str,
    fetched_at: &str,
) -> Result<AreaForecast, String> {
    let reports = match payload.as_arr() {
        Some(r) if !r.is_empty() => r,
        _ => return Err("予報データの形式が想定と異なります".to_string()),
    };
    let empty_obj = Json::Obj(Vec::new());
    let short = match &reports[0] {
        Json::Obj(_) => &reports[0],
        _ => &empty_obj,
    };
    let weather_series = series_with(short, "weatherCodes");
    let weather_series = match weather_series {
        Some(s)
            if s.get("areas")
                .and_then(|a| a.as_arr())
                .map(|a| !a.is_empty())
                .unwrap_or(false) =>
        {
            s
        }
        _ => return Err("予報データに天気系列がありません".to_string()),
    };
    let head = &weather_series
        .get("areas")
        .and_then(|a| a.as_arr())
        .unwrap()[0];
    let area_info = head.get("area");
    let area_code = area_info
        .and_then(|a| a.get("code"))
        .and_then(|c| c.as_str())
        .unwrap_or("")
        .to_string();
    let area_name = area_info
        .and_then(|a| a.get("name"))
        .and_then(|n| n.as_str())
        .unwrap_or("")
        .to_string();

    let pops = daily_pops(series_with(short, "pops"), &area_code);
    let temps_series = series_with(short, "temps");
    // 短期予報の先頭日が「今日」。daily_temps は当日ぶんの最低を出さない。
    let defines: &[Json] = weather_series
        .get("timeDefines")
        .and_then(|t| t.as_arr())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let today: Option<String> = defines.first().and_then(|d| d.as_str()).map(date_of);
    let temps = daily_temps(temps_series, today.as_deref());
    let mut point_name = String::new();
    if let Some(ts) = temps_series {
        if let Some(areas) = ts.get("areas").and_then(|a| a.as_arr()) {
            if let Some(first) = areas.first() {
                point_name = first
                    .get("area")
                    .and_then(|a| a.get("name"))
                    .and_then(|n| n.as_str())
                    .unwrap_or("")
                    .to_string();
            }
        }
    }

    let mut weekly: Vec<WeeklyDay> = Vec::new();
    if reports.len() > 1 {
        if let Json::Obj(_) = reports[1] {
            weekly = parse_weekly(&reports[1], &area_code);
        }
    }
    let weekly_by_date: Vec<(String, &WeeklyDay)> =
        weekly.iter().map(|d| (d.date.clone(), d)).collect();

    let codes: &[Json] = head
        .get("weatherCodes")
        .and_then(|c| c.as_arr())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let texts: &[Json] = head
        .get("weathers")
        .and_then(|t| t.as_arr())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let mut days: Vec<DayForecast> = Vec::new();
    for (index, iso) in defines.iter().enumerate() {
        let date = date_of(iso.as_str().unwrap_or(""));
        let (slot_min, slot_max) = match temps.iter().find(|(d, _, _)| *d == date) {
            Some((_, min, max)) => (*min, *max),
            None => (None, None),
        };
        // 短期の気温・降水系列は明後日ぶんが無い。欠けた要素は同日付の
        // 週間予報で補う。ただし当日ぶんの最低は週間予報からも補わない。
        let fill = lookup(&weekly_by_date, &date).copied();
        let mut temp_min = match slot_min {
            Some(v) => Some(v),
            None => {
                if Some(date.as_str()) == today.as_deref() {
                    None
                } else {
                    fill.and_then(|f| f.temp_min)
                }
            }
        };
        let temp_max = match slot_max {
            Some(v) => Some(v),
            None => fill.and_then(|f| f.temp_max),
        };
        // 最低>最高は表示としてあり得ないので最低側を落とす。
        if let (Some(mn), Some(mx)) = (temp_min, temp_max) {
            if mn > mx {
                temp_min = None;
            }
        }
        let pop = match lookup(&pops, &date) {
            Some(p) => Some(*p),
            None => fill.and_then(|f| f.pop),
        };
        days.push(DayForecast {
            date,
            weather_code: codes
                .get(index)
                .and_then(|c| c.as_str())
                .unwrap_or("")
                .to_string(),
            weather_text: texts
                .get(index)
                .and_then(|t| t.as_str())
                .unwrap_or("")
                .to_string(),
            pop,
            temp_min,
            temp_max,
        });
    }

    Ok(AreaForecast {
        office_code: office_code.to_string(),
        area_name,
        point_name,
        publishing_office: short
            .get("publishingOffice")
            .and_then(|p| p.as_str())
            .unwrap_or("")
            .to_string(),
        report_datetime: short
            .get("reportDatetime")
            .and_then(|d| d.as_str())
            .filter(|s| parse_dt_parts(&Json::Str(s.to_string())).is_some())
            .map(|s| s.to_string()),
        fetched_at: fetched_at.to_string(),
        days,
        weekly,
    })
}

fn parse_weekly(report: &Json, area_code: &str) -> Vec<WeeklyDay> {
    let weather_series = series_with(report, "weatherCodes");
    let temps_series = series_with(report, "tempsMin");
    let weather_area = match area_by_code(weather_series, area_code) {
        Some(a) => a,
        None => return Vec::new(),
    };
    let weather_series = weather_series.unwrap();
    let temps_area = temps_series
        .and_then(|ts| ts.get("areas"))
        .and_then(|a| a.as_arr())
        .and_then(|a| a.first());
    let codes: &[Json] = weather_area
        .get("weatherCodes")
        .and_then(|c| c.as_arr())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let pops: &[Json] = weather_area
        .get("pops")
        .and_then(|p| p.as_arr())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let reliabilities: &[Json] = weather_area
        .get("reliabilities")
        .and_then(|r| r.as_arr())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let temps_min: &[Json] = temps_area
        .and_then(|t| t.get("tempsMin"))
        .and_then(|t| t.as_arr())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let temps_max: &[Json] = temps_area
        .and_then(|t| t.get("tempsMax"))
        .and_then(|t| t.as_arr())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let defines: &[Json] = weather_series
        .get("timeDefines")
        .and_then(|t| t.as_arr())
        .map(|v| v.as_slice())
        .unwrap_or(&[]);
    let mut result = Vec::new();
    for (index, iso) in defines.iter().enumerate() {
        result.push(WeeklyDay {
            date: date_of(iso.as_str().unwrap_or("")),
            weather_code: codes
                .get(index)
                .and_then(|c| c.as_str())
                .unwrap_or("")
                .to_string(),
            pop: to_int(pops.get(index)),
            temp_min: to_int(temps_min.get(index)),
            temp_max: to_int(temps_max.get(index)),
            reliability: reliabilities
                .get(index)
                .and_then(|r| r.as_str())
                .unwrap_or("")
                .to_string(),
        });
    }
    result
}

// ---------------------------------------------------------------------
// 表示整形（render.py の文字列ヘルパ。画像描画自体は対象外）
// ---------------------------------------------------------------------

pub const WEEKDAYS: [&str; 7] = ["月", "火", "水", "木", "金", "土", "日"];
/// render.py の色定数（leaderboard_image の MUTE と _temp_text の色）。
pub const TEMP_MAX_COLOR: (u8, u8, u8) = (211, 47, 47);
pub const TEMP_MIN_COLOR: (u8, u8, u8) = (41, 101, 185);
pub const MUTE_COLOR: (u8, u8, u8) = (107, 114, 130);

/// 気温表示の色種別（render._temp_text の戻り値の色に対応）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum TempPart {
    Max,
    Mute,
    Min,
}

impl TempPart {
    pub fn color(self) -> (u8, u8, u8) {
        match self {
            TempPart::Max => TEMP_MAX_COLOR,
            TempPart::Mute => MUTE_COLOR,
            TempPart::Min => TEMP_MIN_COLOR,
        }
    }
}

/// render._temp_text: (最高, 最低) から表示部品列を作る。
pub fn temp_text(temp_max: Option<i64>, temp_min: Option<i64>) -> Vec<(String, TempPart)> {
    let mut parts = Vec::new();
    if let Some(mx) = temp_max {
        parts.push((format!("{mx}°"), TempPart::Max));
    }
    if temp_max.is_some() && temp_min.is_some() {
        parts.push((" / ".to_string(), TempPart::Mute));
    }
    if let Some(mn) = temp_min {
        parts.push((format!("{mn}°"), TempPart::Min));
    }
    parts
}

/// YYYY-MM-DD を (年, 月, 日) にする。strptime("%Y-%m-%d") 相当の検証付き。
fn parse_ymd(date_text: &str) -> Option<(i64, u32, u32)> {
    let parts: Vec<&str> = date_text.split('-').collect();
    if parts.len() != 3 {
        return None;
    }
    // strptime は年4桁・月日1〜2桁を受理する
    if parts[0].len() != 4
        || parts[1].is_empty()
        || parts[1].len() > 2
        || parts[2].is_empty()
        || parts[2].len() > 2
    {
        return None;
    }
    let year: i64 = parts[0].parse().ok()?;
    let month: u32 = parts[1].parse().ok()?;
    let day: u32 = parts[2].parse().ok()?;
    if !(1..=12).contains(&month) {
        return None;
    }
    let leap = (year % 4 == 0 && year % 100 != 0) || year % 400 == 0;
    let days_in_month = [
        31,
        if leap { 29 } else { 28 },
        31,
        30,
        31,
        30,
        31,
        31,
        30,
        31,
        30,
        31,
    ];
    if day < 1 || day > days_in_month[(month - 1) as usize] {
        return None;
    }
    Some((year, month, day))
}

/// Howard Hinnant の days-from-civil（1970-01-01 = 0）。
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = ((month + 9) % 12) as i64;
    let doy = (153 * mp + 2) / 5 + day as i64 - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// render._weekday: 日付文字列の曜日（月〜日）。解釈できなければ空。
pub fn weekday(date_text: &str) -> &'static str {
    match parse_ymd(date_text) {
        Some((y, m, d)) => {
            // 1970-01-01 は木曜日（weekday()=3）
            let idx = (days_from_civil(y, m, d) + 3).rem_euclid(7);
            WEEKDAYS[idx as usize]
        }
        None => "",
    }
}

/// render._md: 日付文字列を "M/D" にする。解釈できなければ原文のまま。
pub fn md(date_text: &str) -> String {
    match parse_ymd(date_text) {
        Some((_y, m, d)) => format!("{m}/{d}"),
        None => date_text.to_string(),
    }
}

/// render._clean_weather_text: 気象庁の天気文（全角空白区切り）を表示用に整える。
pub fn clean_weather_text(text: Option<&str>) -> String {
    let text = text.unwrap_or("");
    let mut out = String::new();
    let mut in_ws = false;
    for c in text.chars() {
        if c.is_whitespace() || c == '\u{3000}' {
            if !in_ws {
                out.push(' ');
                in_ws = true;
            }
        } else {
            out.push(c);
            in_ws = false;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    // ---- areas ----

    #[test]
    fn resolve_area_oracle() {
        // Python 原本（areas.resolve_area）の実行結果
        assert_eq!(resolve_area(Some("130000")), Some("130000"));
        assert_eq!(resolve_area(Some("東京都")), Some("130000"));
        assert_eq!(resolve_area(Some("東京")), Some("130000"));
        assert_eq!(resolve_area(Some("大阪府")), Some("270000"));
        assert_eq!(resolve_area(Some("大阪")), Some("270000"));
        assert_eq!(
            resolve_area(Some("鹿児島県（奄美地方除く）")),
            Some("460100")
        );
        assert_eq!(resolve_area(Some("奄美地方")), Some("460040"));
        assert_eq!(resolve_area(Some("沖縄本島地方")), Some("471000"));
        assert_eq!(resolve_area(Some("那覇")), None);
        assert_eq!(resolve_area(Some("存在しない")), None);
        assert_eq!(resolve_area(Some("")), None);
        assert_eq!(resolve_area(None), None);
        assert_eq!(resolve_area(Some(" 130000 ")), Some("130000"));
        assert_eq!(resolve_area(Some("北海道")), None);
        assert_eq!(resolve_area(Some("宗谷地方")), Some("011000"));
        // 空白のみは strip 後の空文字が全名称に前方一致する Python の癖
        assert_eq!(resolve_area(Some(" ")), Some("011000"));
    }

    #[test]
    fn office_tables_oracle() {
        assert_eq!(office_name(Some("130000")), Some("東京都"));
        assert_eq!(office_name(Some("460040")), Some("奄美地方"));
        assert_eq!(office_name(Some("999999")), None);
        assert_eq!(office_name(None), None);
        assert_eq!(office_name(Some("")), None);
        assert_eq!(offices_of_block("010300").len(), 9);
        assert_eq!(offices_of_block("011100").len(), 4);
        assert!(offices_of_block("999999").is_empty());
        assert_eq!(office_block("130000"), Some("010300"));
        assert_eq!(block_label("010300"), Some("関東甲信"));
        assert_eq!(MAJOR_CITIES.len(), 12);
        assert_eq!(MAJOR_CITIES[3], ("130000", "東京"));
        let total: usize = BLOCKS.iter().map(|(_, _, o)| o.len()).sum();
        assert_eq!(total, 58);
    }

    #[test]
    fn weather_kind_oracle() {
        assert_eq!(weather_kind(Some("100")), "sunny");
        assert_eq!(weather_kind(Some("200")), "cloudy");
        assert_eq!(weather_kind(Some("313")), "rain");
        assert_eq!(weather_kind(Some("400")), "snow");
        assert_eq!(weather_kind(Some("050")), "unknown");
        assert_eq!(weather_kind(Some("")), "unknown");
        assert_eq!(weather_kind(None), "unknown");
        assert_eq!(weather_kind(Some(" 300 ")), "rain");
    }

    #[test]
    fn to_int_oracle() {
        assert_eq!(to_int(Some(&Json::Str("13".into()))), Some(13));
        assert_eq!(to_int(Some(&Json::Str("13.9".into()))), Some(13));
        assert_eq!(to_int(Some(&Json::Str("".into()))), None);
        assert_eq!(to_int(None), None);
        assert_eq!(to_int(Some(&Json::Str("abc".into()))), None);
        assert_eq!(to_int(Some(&Json::Int(7))), Some(7));
        assert_eq!(to_int(Some(&Json::Num(7.9))), Some(7));
        assert_eq!(to_int(Some(&Json::Str("-3".into()))), Some(-3));
        assert_eq!(to_int(Some(&Json::Bool(true))), Some(1));
        assert_eq!(to_int(Some(&Json::Bool(false))), Some(0));
    }

    const FIXTURE_SHORT: &str = r#"{
      "publishingOffice": "気象庁",
      "reportDatetime": "2026-11-10T11:00:00+09:00",
      "timeSeries": [
        {"timeDefines": ["2026-11-10T05:00:00+09:00", "2026-11-11T05:00:00+09:00", "2026-11-12T05:00:00+09:00"],
         "areas": [
           {"area": {"name": "東京地方", "code": "130010"}, "weatherCodes": ["100", "200", "300"], "weathers": ["晴れ", "くもり", "雨"]},
           {"area": {"name": "伊豆諸島北部", "code": "130020"}, "weatherCodes": ["101", "201", "301"], "weathers": ["晴れ時々くもり", "くもり時々晴れ", "雨時々くもり"]}
         ]},
        {"timeDefines": ["2026-11-10T00:00:00+09:00", "2026-11-10T06:00:00+09:00", "2026-11-10T12:00:00+09:00", "2026-11-10T18:00:00+09:00", "2026-11-11T00:00:00+09:00", "2026-11-11T06:00:00+09:00", "2026-11-11T12:00:00+09:00", "2026-11-11T18:00:00+09:00"],
         "areas": [
           {"area": {"name": "東京地方", "code": "130010"}, "pops": ["10", "20", "30", "0", "40", "50", "20", "10"]},
           {"area": {"name": "伊豆諸島北部", "code": "130020"}, "pops": ["90", "90", "90", "90", "90", "90", "90", "90"]}
         ]},
        {"timeDefines": ["2026-11-10T00:00:00+09:00", "2026-11-10T09:00:00+09:00", "2026-11-11T00:00:00+09:00", "2026-11-11T09:00:00+09:00"],
         "areas": [{"area": {"name": "東京", "code": "44132"}, "temps": ["13", "17", "8", "15"]}]}
      ]
    }"#;

    const FIXTURE_WEEKLY: &str = r#"{
      "publishingOffice": "気象庁",
      "reportDatetime": "2026-11-10T11:00:00+09:00",
      "timeSeries": [
        {"timeDefines": ["2026-11-10T00:00:00+09:00", "2026-11-11T00:00:00+09:00", "2026-11-12T00:00:00+09:00", "2026-11-13T00:00:00+09:00", "2026-11-14T00:00:00+09:00", "2026-11-15T00:00:00+09:00", "2026-11-16T00:00:00+09:00"],
         "areas": [{"area": {"name": "東京地方", "code": "130010"}, "weatherCodes": ["100", "200", "300", "110", "210", "310", "410"], "pops": ["10", "20", "30", "0", "10", "20", "30"], "reliabilities": ["", "", "A", "B", "C", "A", "B"]}]},
        {"timeDefines": ["2026-11-10T00:00:00+09:00", "2026-11-11T00:00:00+09:00", "2026-11-12T00:00:00+09:00", "2026-11-13T00:00:00+09:00", "2026-11-14T00:00:00+09:00", "2026-11-15T00:00:00+09:00", "2026-11-16T00:00:00+09:00"],
         "areas": [{"area": {"name": "東京", "code": "44132"}, "tempsMin": ["13", "9", "7", "6", "8", "9", "10"], "tempsMax": ["17", "16", "14", "15", "16", "17", "18"]}]}
      ]
    }"#;

    fn fixture_payload(short: &str, weekly: Option<&str>) -> Json {
        let mut text = format!("[{short}");
        if let Some(w) = weekly {
            text.push(',');
            text.push_str(w);
        }
        text.push(']');
        parse_json(&text).unwrap()
    }

    #[test]
    fn parse_forecast_oracle() {
        let payload = fixture_payload(FIXTURE_SHORT, Some(FIXTURE_WEEKLY));
        let fc = parse_forecast(&payload, "130000", "2026-11-10T12:00:00+09:00").unwrap();
        assert_eq!(fc.office_code, "130000");
        assert_eq!(fc.area_name, "東京地方");
        assert_eq!(fc.point_name, "東京");
        assert_eq!(fc.publishing_office, "気象庁");
        assert_eq!(
            fc.report_datetime.as_deref(),
            Some("2026-11-10T11:00:00+09:00")
        );
        // Python 原本の実行結果（当日は最低なし・明後日は週間で補完）
        assert_eq!(
            fc.days,
            vec![
                DayForecast {
                    date: "2026-11-10".into(),
                    weather_code: "100".into(),
                    weather_text: "晴れ".into(),
                    pop: Some(30),
                    temp_min: None,
                    temp_max: Some(17)
                },
                DayForecast {
                    date: "2026-11-11".into(),
                    weather_code: "200".into(),
                    weather_text: "くもり".into(),
                    pop: Some(50),
                    temp_min: Some(8),
                    temp_max: Some(15)
                },
                DayForecast {
                    date: "2026-11-12".into(),
                    weather_code: "300".into(),
                    weather_text: "雨".into(),
                    pop: Some(30),
                    temp_min: Some(7),
                    temp_max: Some(14)
                },
            ]
        );
        assert_eq!(fc.weekly.len(), 7);
        assert_eq!(
            fc.weekly[0],
            WeeklyDay {
                date: "2026-11-10".into(),
                weather_code: "100".into(),
                pop: Some(10),
                temp_min: Some(13),
                temp_max: Some(17),
                reliability: "".into()
            }
        );
        assert_eq!(fc.weekly[2].reliability, "A");
        assert_eq!(
            fc.weekly[6],
            WeeklyDay {
                date: "2026-11-16".into(),
                weather_code: "410".into(),
                pop: Some(30),
                temp_min: Some(10),
                temp_max: Some(18),
                reliability: "B".into()
            }
        );
    }

    #[test]
    fn parse_forecast_hachijo_case() {
        // 当日 00時枠(18) > 09時枠(17) → max=18・min=None（Python 実測）
        let short = FIXTURE_SHORT.replace(
            "\"13\", \"17\", \"8\", \"15\"",
            "\"18\", \"17\", \"8\", \"15\"",
        );
        let payload = fixture_payload(&short, Some(FIXTURE_WEEKLY));
        let fc = parse_forecast(&payload, "130000", "2026-11-10T12:00:00+09:00").unwrap();
        assert_eq!(fc.days[0].temp_max, Some(18));
        assert_eq!(fc.days[0].temp_min, None);
        assert_eq!(fc.days[1].temp_min, Some(8));
    }

    #[test]
    fn parse_forecast_no_weekly_and_errors() {
        let payload = fixture_payload(FIXTURE_SHORT, None);
        let fc = parse_forecast(&payload, "130000", "2026-11-10T12:00:00+09:00").unwrap();
        assert!(fc.weekly.is_empty());
        assert_eq!(fc.days[2].temp_min, None);
        assert_eq!(fc.days[2].temp_max, None);
        assert_eq!(fc.days[2].pop, None);

        let not_list = parse_json(r#"{"a": 1}"#).unwrap();
        assert_eq!(
            parse_forecast(&not_list, "130000", "x"),
            Err("予報データの形式が想定と異なります".to_string())
        );
        let empty = parse_json("[]").unwrap();
        assert_eq!(
            parse_forecast(&empty, "130000", "x"),
            Err("予報データの形式が想定と異なります".to_string())
        );
        let no_weather = parse_json(r#"[{"timeSeries": []}]"#).unwrap();
        assert_eq!(
            parse_forecast(&no_weather, "130000", "x"),
            Err("予報データに天気系列がありません".to_string())
        );
        let short_not_dict = parse_json(r#"["x"]"#).unwrap();
        assert_eq!(
            parse_forecast(&short_not_dict, "130000", "x"),
            Err("予報データに天気系列がありません".to_string())
        );
    }

    #[test]
    fn render_helpers_oracle() {
        assert_eq!(weekday("2026-11-10"), "火");
        assert_eq!(weekday("2026-11-15"), "日");
        assert_eq!(weekday("bad"), "");
        assert_eq!(weekday(""), "");
        assert_eq!(md("2026-11-10"), "11/10");
        assert_eq!(md("2026-01-05"), "1/5");
        assert_eq!(md("bad"), "bad");
        assert_eq!(md(""), "");
        assert_eq!(
            clean_weather_text(Some("晴れ　時々　くもり")),
            "晴れ 時々 くもり"
        );
        assert_eq!(clean_weather_text(Some("  雨  ")), "雨");
        assert_eq!(clean_weather_text(Some("")), "");
        assert_eq!(clean_weather_text(None), "");
        assert_eq!(
            temp_text(Some(17), Some(9)),
            vec![
                ("17°".to_string(), TempPart::Max),
                (" / ".to_string(), TempPart::Mute),
                ("9°".to_string(), TempPart::Min)
            ]
        );
        assert_eq!(
            temp_text(Some(17), None),
            vec![("17°".to_string(), TempPart::Max)]
        );
        assert_eq!(
            temp_text(None, Some(9)),
            vec![("9°".to_string(), TempPart::Min)]
        );
        assert_eq!(temp_text(None, None), vec![]);
        assert_eq!(TempPart::Max.color(), (211, 47, 47));
        assert_eq!(TempPart::Min.color(), (41, 101, 185));
        assert_eq!(TempPart::Mute.color(), (107, 114, 130));
    }
}
