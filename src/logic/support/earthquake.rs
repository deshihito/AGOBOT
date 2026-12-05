//! P2P地震情報 API（v2）の地震情報（code 551）のパースと整形。
//! 元: core/support/earthquake/feed.py
//!
//! 原本どおり純粋関数のみ（HTTP も Discord も触らない）。投稿判定
//! （plan_posts）と既読状態の間引き（prune_state）まで含む。
//! 描画（render）と配信（cog）は対象外。
//!
//! Python 版との差分:
//! - 日時は datetime の代わりに Unix 秒（i64）で扱う。JST は UTC+9 固定。
//!   isoformat 文字列は JST の "+09:00" 付き形式で再現する。
//! - JSON の値は同梱の最小限の `Json` 型で受ける（依存追加を避けるため）。
//! - prune_state でオフセット無しの ISO 文字列は比較不能として残す
//!   （Python 版は naive datetime との減算で例外になる箇所）。
//! - pref/addr 等の文字列化は Python の `str(x or "")` を再現するが、
//!   数値の文字列表現は整数値の場合は整数表記に寄せる。

use std::collections::BTreeMap;

/// JST は UTC+9 固定（夏時間なし）。
pub const JST_OFFSET_SECONDS: i64 = 9 * 3600;

/// P2P地震情報 REST API（地震情報の履歴）。
pub const HISTORY_URL: &str = "https://api.p2pquake.net/v2/history?codes=551&limit=10";

/// 気象庁の地震情報ページ（投稿の「詳細」リンク先）。
pub const JMA_QUAKE_URL: &str = "https://www.jma.go.jp/bosai/map.html#contents=earthquake_map";

/// 震度値（×10表記）を表示ラベルにする。不明値は「不明」。
pub fn scale_label(scale: i64) -> &'static str {
    match scale {
        10 => "1",
        20 => "2",
        30 => "3",
        40 => "4",
        45 => "5弱",
        50 => "5強",
        55 => "6弱",
        60 => "6強",
        70 => "7",
        _ => "不明",
    }
}

/// しきい値として選べる震度（小さい順）。
pub const SCALE_CHOICES: [i64; 9] = [10, 20, 30, 40, 45, 50, 55, 60, 70];

/// 震度値の公式色。未知の値は震度1の色に倒す。
pub fn scale_color(scale: i64) -> (u8, u8, u8) {
    match scale {
        70 => (180, 0, 104),
        60 => (165, 0, 33),
        55 => (255, 40, 0),
        50 => (255, 153, 0),
        45 => (255, 230, 0),
        40 => (250, 230, 150),
        30 => (0, 65, 255),
        20 => (0, 170, 255),
        _ => (242, 242, 255),
    }
}

/// 明るい背景色の震度ではバッジの文字を濃色にする。
pub fn scale_dark_text(scale: i64) -> bool {
    matches!(scale, 10 | 40 | 45 | 50)
}

/// 津波区分の日本語文。未知・空なら空文字（表示しない）。
pub fn tsunami_text(value: &str) -> &'static str {
    match value {
        "None" => "この地震による津波の心配はありません。",
        "Checking" => "津波の有無については調査中です。",
        "NonEffective" => "若干の海面変動が予想されますが、被害の心配はありません。",
        "Watch" => "津波注意報が発表されています。",
        "Warning" => "津波警報が発表されています。",
        _ => "",
    }
}

/// 報の詳しさ。未知の種別は 0。
pub fn report_level(issue_type: &str) -> i64 {
    match issue_type {
        "ScalePrompt" => 1,
        "Destination" => 1,
        "ScaleAndDestination" => 2,
        "DetailScale" => 3,
        _ => 0,
    }
}

/// 投稿対象にする報の最低レベル。
pub const POST_LEVEL: i64 = 2;

// ---------------------------------------------------------------------
// 最小限の JSON 値（Python の dict/list 判定の再現用）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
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

    pub fn as_obj(&self) -> Option<&Vec<(String, Json)>> {
        match self {
            Json::Obj(pairs) => Some(pairs),
            _ => None,
        }
    }

    /// Python の数値判定: bool は数値ではない。
    pub fn as_number(&self) -> Option<f64> {
        match self {
            Json::Num(n) => Some(*n),
            _ => None,
        }
    }

    /// Python の bool(x) 相当。
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Num(n) => *n != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(a) => !a.is_empty(),
            Json::Obj(o) => !o.is_empty(),
        }
    }
}

/// Python の `str(x or "")` 相当: 偽値なら空文字、それ以外は文字列化。
fn str_or_empty(value: Option<&Json>) -> String {
    let Some(value) = value else {
        return String::new();
    };
    if !value.truthy() {
        return String::new();
    }
    match value {
        Json::Str(s) => s.clone(),
        Json::Bool(_) => "True".to_string(),
        Json::Num(n) => {
            if n.fract() == 0.0 && n.abs() < 1e16 {
                format!("{}", *n as i64)
            } else {
                format!("{n}")
            }
        }
        _ => String::new(),
    }
}

// ---------------------------------------------------------------------
// 日時（JST 固定の civil 変換）
// ---------------------------------------------------------------------

/// Howard Hinnant の days-from-civil。
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = if y >= 0 { y } else { y - 399 } / 400;
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146097 + doe - 719468
}

/// days-from-civil の逆変換 (year, month, day)。
fn civil_from_days(z: i64) -> (i64, i64, i64) {
    let z = z + 719468;
    let era = if z >= 0 { z } else { z - 146096 } / 146097;
    let doe = z - era * 146097;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (if m <= 2 { y + 1 } else { y }, m, d)
}

fn days_in_month(y: i64, m: i64) -> i64 {
    match m {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 {
                29
            } else {
                28
            }
        }
        _ => 0,
    }
}

fn parse_fixed_digits(text: &str, count: usize) -> Option<i64> {
    if text.len() == count && text.bytes().all(|b| b.is_ascii_digit()) {
        text.parse().ok()
    } else {
        None
    }
}

/// (年月日, 時分秒) の妥当性を Python の datetime 生成と同様に検証する。
fn valid_civil(y: i64, mo: i64, d: i64, h: i64, mi: i64, s: i64) -> bool {
    (1..=12).contains(&mo)
        && d >= 1
        && d <= days_in_month(y, mo)
        && (0..24).contains(&h)
        && (0..60).contains(&mi)
        && (0..60).contains(&s)
}

/// P2P の日時文字列（"2026/11/10 06:16:00"、JST）を Unix 秒にする。
pub fn parse_jst(value: &Json) -> Option<i64> {
    let Json::Str(text) = value else {
        return None;
    };
    parse_jst_str(text)
}

/// `parse_jst` の文字列版。秒あり・秒なしの両形式を受ける。
pub fn parse_jst_str(text: &str) -> Option<i64> {
    let mut parts = text.split(' ');
    let date = parts.next()?;
    let time = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    let d: Vec<&str> = date.split('/').collect();
    let t: Vec<&str> = time.split(':').collect();
    if d.len() != 3 || (t.len() != 2 && t.len() != 3) {
        return None;
    }
    let y = parse_fixed_digits(d[0], 4)?;
    let mo = parse_fixed_digits(d[1], 2)?;
    let day = parse_fixed_digits(d[2], 2)?;
    let h = parse_fixed_digits(t[0], 2)?;
    let mi = parse_fixed_digits(t[1], 2)?;
    let s = if t.len() == 3 {
        parse_fixed_digits(t[2], 2)?
    } else {
        0
    };
    if !valid_civil(y, mo, day, h, mi, s) {
        return None;
    }
    Some(days_from_civil(y, mo, day) * 86400 + h * 3600 + mi * 60 + s - JST_OFFSET_SECONDS)
}

/// Unix 秒を JST の isoformat 文字列（"2026-11-10T06:25:00+09:00"）にする。
pub fn isoformat_jst(epoch: i64) -> String {
    let local = epoch + JST_OFFSET_SECONDS;
    let (days, secs) = (local.div_euclid(86400), local.rem_euclid(86400));
    let (y, mo, d) = civil_from_days(days);
    format!(
        "{y:04}-{mo:02}-{d:02}T{:02}:{:02}:{:02}+09:00",
        secs / 3600,
        (secs % 3600) / 60,
        secs % 60
    )
}

/// ISO 8601 文字列（オフセット付き）を Unix 秒にする。
/// オフセット無し・解釈不能なら None。
pub fn parse_iso8601(text: &str) -> Option<i64> {
    let (main, offset_secs) = if let Some(stripped) = text.strip_suffix('Z') {
        (stripped, 0)
    } else if text.len() > 6 {
        let tail = &text[text.len() - 6..];
        let sign = tail.as_bytes()[0];
        if (sign == b'+' || sign == b'-') && tail.as_bytes()[3] == b':' {
            let oh = parse_fixed_digits(&tail[1..3], 2)?;
            let om = parse_fixed_digits(&tail[4..6], 2)?;
            let value = oh * 3600 + om * 60;
            (
                &text[..text.len() - 6],
                if sign == b'-' { -value } else { value },
            )
        } else {
            (text, i64::MIN)
        }
    } else {
        (text, i64::MIN)
    };
    if offset_secs == i64::MIN {
        return None;
    }
    let (date, time) = main.split_once(['T', ' '])?;
    let d: Vec<&str> = date.split('-').collect();
    if d.len() != 3 {
        return None;
    }
    let (time_main, _frac) = match time.split_once('.') {
        Some((head, _)) => (head, ()),
        None => (time, ()),
    };
    let t: Vec<&str> = time_main.split(':').collect();
    if t.len() != 3 {
        return None;
    }
    let y = parse_fixed_digits(d[0], 4)?;
    let mo = parse_fixed_digits(d[1], 2)?;
    let day = parse_fixed_digits(d[2], 2)?;
    let h = parse_fixed_digits(t[0], 2)?;
    let mi = parse_fixed_digits(t[1], 2)?;
    let s = parse_fixed_digits(t[2], 2)?;
    if !valid_civil(y, mo, day, h, mi, s) {
        return None;
    }
    Some(days_from_civil(y, mo, day) * 86400 + h * 3600 + mi * 60 + s - offset_secs)
}

// ---------------------------------------------------------------------
// イベント型とパース
// ---------------------------------------------------------------------

/// 震度観測点（または地域）1件。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuakePoint {
    pub pref: String,
    pub addr: String,
    pub scale: i64,
    pub is_area: bool,
}

/// 1報分の地震情報。同じ地震の続報は key が共通する。
#[derive(Debug, Clone, PartialEq)]
pub struct QuakeEvent {
    /// earthquake.time の文字列（発生時刻）。
    pub key: String,
    pub occurred_at: Option<i64>,
    pub issue_time: Option<i64>,
    pub issue_type: String,
    pub hypocenter_name: String,
    /// None = 震源情報なし（P2P では -1）。
    pub magnitude: Option<f64>,
    /// None = 震源情報なし。0 は「ごく浅い」。
    pub depth_km: Option<i64>,
    /// -1 = 最大震度不明。
    pub max_scale: i64,
    pub domestic_tsunami: String,
    pub points: Vec<QuakePoint>,
}

impl QuakeEvent {
    pub fn level(&self) -> i64 {
        report_level(&self.issue_type)
    }
}

/// P2P の履歴レコード1件を QuakeEvent にする。対象外は None。
pub fn parse_report(item: &Json) -> Option<QuakeEvent> {
    if item.as_obj().is_none() || item.get("code").and_then(Json::as_number) != Some(551.0) {
        return None;
    }
    let quake = item.get("earthquake")?;
    quake.as_obj()?;
    let key = match quake.get("time") {
        Some(Json::Str(s)) if !s.is_empty() => s.clone(),
        _ => return None,
    };
    let empty_obj = Json::Obj(Vec::new());
    let issue = match item.get("issue") {
        Some(obj @ Json::Obj(_)) => obj,
        _ => &empty_obj,
    };
    let hypo = match quake.get("hypocenter") {
        Some(obj @ Json::Obj(_)) => obj,
        _ => &empty_obj,
    };

    let magnitude = hypo
        .get("magnitude")
        .and_then(Json::as_number)
        .filter(|m| *m >= 0.0);
    let depth_km = hypo
        .get("depth")
        .and_then(Json::as_number)
        .filter(|d| *d >= 0.0)
        .map(|d| d as i64);
    let max_scale = quake
        .get("maxScale")
        .and_then(Json::as_number)
        .map(|s| s as i64)
        .unwrap_or(-1);

    let mut points = Vec::new();
    if let Some(Json::Arr(raw_points)) = item.get("points") {
        for raw in raw_points {
            if raw.as_obj().is_none() {
                continue;
            }
            let Some(scale) = raw.get("scale").and_then(Json::as_number) else {
                continue;
            };
            points.push(QuakePoint {
                pref: str_or_empty(raw.get("pref")),
                addr: str_or_empty(raw.get("addr")),
                scale: scale as i64,
                is_area: raw.get("isArea").map(Json::truthy).unwrap_or(false),
            });
        }
    }

    Some(QuakeEvent {
        occurred_at: quake.get("time").and_then(parse_jst),
        issue_time: issue.get("time").and_then(parse_jst),
        issue_type: str_or_empty(issue.get("type")),
        hypocenter_name: str_or_empty(hypo.get("name")),
        magnitude,
        depth_km,
        max_scale,
        domestic_tsunami: str_or_empty(quake.get("domesticTsunami")),
        points,
        key,
    })
}

/// 履歴レスポンス全体をパースする（新しい順を維持）。
pub fn parse_history(payload: &Json) -> Vec<QuakeEvent> {
    match payload {
        Json::Arr(items) => items.iter().filter_map(parse_report).collect(),
        _ => Vec::new(),
    }
}

/// 地震ごとに最も詳しい1報へ畳む（同レベルなら発表が新しい方）。
/// 戻り値は初出順のイベント列。
pub fn best_reports(events: &[QuakeEvent]) -> Vec<QuakeEvent> {
    let mut best: Vec<QuakeEvent> = Vec::new();
    for event in events {
        match best.iter_mut().find(|e| e.key == event.key) {
            None => best.push(event.clone()),
            Some(current) => {
                let newer_same_level = event.level() == current.level()
                    && event.issue_time.unwrap_or(i64::MIN)
                        >= current.issue_time.unwrap_or(i64::MIN);
                if event.level() > current.level() || newer_same_level {
                    *current = event.clone();
                }
            }
        }
    }
    best
}

/// 既読状態1件（Python 版 state の値）。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PostState {
    pub level: i64,
    pub posted: bool,
    pub issue_time: String,
}

/// 投稿すべき地震と、更新後の既読状態を返す純粋関数。
///
/// 投稿条件は「震度・震源に関する情報 以降の報が初めて届いたこと」
/// 「最大震度が判明していること」「発表から fresh_window 以内である
/// こと」の全てを満たす場合。baseline=true（起動後の初回ポーリング）
/// では投稿せず、現在の報のレベルだけを既読として取り込む。
#[allow(clippy::too_many_arguments)]
pub fn plan_posts(
    events: &[QuakeEvent],
    state: &BTreeMap<String, PostState>,
    now: i64,
    baseline: bool,
    fresh_window_seconds: i64,
) -> (Vec<QuakeEvent>, BTreeMap<String, PostState>) {
    let best = best_reports(events);
    let mut new_state: BTreeMap<String, PostState> = state.clone();
    let mut posts: Vec<QuakeEvent> = Vec::new();
    let mut ordered = best;
    ordered.sort_by_key(|e| e.occurred_at.unwrap_or(i64::MIN));
    for event in ordered {
        let prev = new_state.get(&event.key).cloned().unwrap_or_default();
        let fresh = match event.issue_time {
            Some(issue) => now - issue <= fresh_window_seconds && issue <= now + 60,
            None => false,
        };
        let should_post = !baseline
            && !prev.posted
            && event.level() >= POST_LEVEL
            && prev.level < POST_LEVEL
            && event.max_scale > 0
            && fresh;
        let mut posted = prev.posted;
        if should_post {
            posts.push(event.clone());
            posted = true;
        }
        new_state.insert(
            event.key.clone(),
            PostState {
                level: prev.level.max(event.level()),
                posted,
                issue_time: match event.issue_time {
                    Some(issue) => isoformat_jst(issue),
                    None => prev.issue_time.clone(),
                },
            },
        );
    }
    (posts, new_state)
}

/// 発表から keep を過ぎた既読状態を落とす。
pub fn prune_state(
    state: &BTreeMap<String, PostState>,
    now: i64,
    keep_seconds: i64,
) -> BTreeMap<String, PostState> {
    state
        .iter()
        .filter(|(_, value)| {
            if value.issue_time.is_empty() {
                return true;
            }
            match parse_iso8601(&value.issue_time) {
                Some(when) => now - when <= keep_seconds,
                None => true,
            }
        })
        .map(|(k, v)| (k.clone(), v.clone()))
        .collect()
}

/// 観測点を震度の高い順に (震度, 代表地名リスト, 総件数) へまとめる。
///
/// 地域名（is_area）の報では地域名をそのまま使う。観測点の報では、
/// 最大震度の段だけ地点名（市区町村＋地点）を出し、それ以外は
/// 都道府県名に丸めて一覧性を優先する。各地名は重複を除く。
pub fn group_points(points: &[QuakePoint], max_names: usize) -> Vec<(i64, Vec<String>, usize)> {
    let mut by_scale: BTreeMap<i64, Vec<&QuakePoint>> = BTreeMap::new();
    for point in points {
        by_scale.entry(point.scale).or_default().push(point);
    }
    let Some(&top_scale) = by_scale.keys().next_back() else {
        return Vec::new();
    };
    let mut groups = Vec::new();
    for (scale, members) in by_scale.iter().rev() {
        let mut names: Vec<String> = Vec::new();
        for point in members {
            let name = if point.is_area || *scale == top_scale {
                if point.addr.is_empty() {
                    point.pref.clone()
                } else {
                    point.addr.clone()
                }
            } else if point.pref.is_empty() {
                point.addr.clone()
            } else {
                point.pref.clone()
            };
            if !name.is_empty() && !names.contains(&name) {
                names.push(name);
            }
        }
        let total = names.len();
        groups.push((*scale, names.into_iter().take(max_names).collect(), total));
    }
    groups
}

/// 発生時刻の表示（render._occurred_text）。時刻が無ければ event.key。
pub fn occurred_text(event: &QuakeEvent) -> String {
    let Some(epoch) = event.occurred_at else {
        return event.key.clone();
    };
    let iso = isoformat_jst(epoch);
    let field = |range: std::ops::Range<usize>| {
        iso.get(range)
            .and_then(|part| part.parse::<i64>().ok())
            .unwrap_or(0)
    };
    format!(
        "{}月{}日 {}時{:02}分ごろ",
        field(5..7),
        field(8..10),
        field(11..13),
        field(14..16)
    )
}

/// 投稿の本文ブロック（render.post_lines）。
pub fn post_lines(event: &QuakeEvent) -> Vec<String> {
    let mut lines = vec![
        "## 地震情報".to_string(),
        format!(
            "最大震度 **{}** の地震がありました。",
            scale_label(event.max_scale)
        ),
        format!("発生時刻: {}", occurred_text(event)),
    ];
    if !event.hypocenter_name.is_empty() {
        lines.push(format!("震源: {}", event.hypocenter_name));
    }
    lines.push(format!(
        "規模: {} ／ 深さ: {}",
        format_magnitude(event.magnitude),
        format_depth(event.depth_km)
    ));
    let tsunami = tsunami_text(&event.domestic_tsunami);
    if !tsunami.is_empty() {
        lines.push(tsunami.to_string());
    }
    lines
}

/// 震度別の観測地域ブロック（render.areas_text）。2000字で切り詰める。
pub fn areas_text(event: &QuakeEvent) -> String {
    let groups = group_points(&event.points, 10);
    if groups.is_empty() {
        return String::new();
    }
    let mut parts: Vec<String> = Vec::new();
    for (scale, names, total) in &groups {
        let mut text = format!("**震度{}** {}", scale_label(*scale), names.join("、"));
        let rest = total - names.len();
        if rest > 0 {
            text.push_str(&format!(" ほか{rest}件"));
        }
        parts.push(text);
    }
    let text = parts.join("\n");
    if text.chars().count() > 2000 {
        let truncated: String = text.chars().take(1999).collect();
        return format!("{truncated}…");
    }
    text
}

pub fn format_magnitude(magnitude: Option<f64>) -> String {
    match magnitude {
        None => "―".to_string(),
        Some(m) => format!("M{m:.1}"),
    }
}

pub fn format_depth(depth_km: Option<i64>) -> String {
    match depth_km {
        None => "―".to_string(),
        Some(0) => "ごく浅い".to_string(),
        Some(km) => format!("{km}km"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn s(text: &str) -> Json {
        Json::Str(text.to_string())
    }

    fn sample_payload() -> Json {
        Json::Arr(vec![
            obj(vec![
                ("code", Json::Num(551.0)),
                (
                    "issue",
                    obj(vec![
                        ("time", s("2026/11/10 06:20:00")),
                        ("type", s("ScalePrompt")),
                    ]),
                ),
                (
                    "earthquake",
                    obj(vec![
                        ("time", s("2026/11/10 06:16:00")),
                        (
                            "hypocenter",
                            obj(vec![
                                ("name", s("茨城県南部")),
                                ("magnitude", Json::Num(-1.0)),
                                ("depth", Json::Num(-1.0)),
                            ]),
                        ),
                        ("maxScale", Json::Num(30.0)),
                        ("domesticTsunami", s("None")),
                    ]),
                ),
                (
                    "points",
                    Json::Arr(vec![obj(vec![
                        ("pref", s("茨城県")),
                        ("addr", s("水戸市")),
                        ("scale", Json::Num(30.0)),
                        ("isArea", Json::Bool(false)),
                    ])]),
                ),
            ]),
            obj(vec![
                ("code", Json::Num(551.0)),
                (
                    "issue",
                    obj(vec![
                        ("time", s("2026/11/10 06:25:00")),
                        ("type", s("ScaleAndDestination")),
                    ]),
                ),
                (
                    "earthquake",
                    obj(vec![
                        ("time", s("2026/11/10 06:16:00")),
                        (
                            "hypocenter",
                            obj(vec![
                                ("name", s("茨城県南部")),
                                ("magnitude", Json::Num(5.2)),
                                ("depth", Json::Num(50.0)),
                            ]),
                        ),
                        ("maxScale", Json::Num(45.0)),
                        ("domesticTsunami", s("Checking")),
                    ]),
                ),
                (
                    "points",
                    Json::Arr(vec![
                        obj(vec![
                            ("pref", s("茨城県")),
                            ("addr", s("水戸市")),
                            ("scale", Json::Num(45.0)),
                            ("isArea", Json::Bool(false)),
                        ]),
                        obj(vec![
                            ("pref", s("茨城県")),
                            ("addr", s("つくば市")),
                            ("scale", Json::Num(40.0)),
                            ("isArea", Json::Bool(false)),
                        ]),
                        obj(vec![
                            ("pref", s("千葉県")),
                            ("addr", s("千葉市")),
                            ("scale", Json::Num(40.0)),
                            ("isArea", Json::Bool(false)),
                        ]),
                        obj(vec![
                            ("pref", s("東京都")),
                            ("addr", s("東京千代田区")),
                            ("scale", Json::Num(30.0)),
                            ("isArea", Json::Bool(true)),
                        ]),
                    ]),
                ),
            ]),
            // code 552 は対象外
            obj(vec![
                ("code", Json::Num(552.0)),
                ("earthquake", obj(vec![("time", s("2026/11/10 06:16:00"))])),
            ]),
            obj(vec![
                ("code", Json::Num(551.0)),
                (
                    "issue",
                    obj(vec![
                        ("time", s("2026/11/10 06:30:00")),
                        ("type", s("DetailScale")),
                    ]),
                ),
                (
                    "earthquake",
                    obj(vec![
                        ("time", s("2026/11/09 22:00:00")),
                        (
                            "hypocenter",
                            obj(vec![
                                ("name", s("")),
                                ("magnitude", Json::Num(4.0)),
                                ("depth", Json::Num(0.0)),
                            ]),
                        ),
                        ("maxScale", Json::Num(20.0)),
                        ("domesticTsunami", s("Unknown")),
                    ]),
                ),
                ("points", Json::Arr(vec![])),
            ]),
        ])
    }

    // 以下、期待値は Python 原本（feed.py）を実行して取得したオラクル。
    #[test]
    fn parse_history_oracle() {
        let events = parse_history(&sample_payload());
        assert_eq!(events.len(), 3);
        let e = &events[0];
        assert_eq!(e.key, "2026/11/10 06:16:00");
        assert_eq!(e.level(), 1);
        assert_eq!(e.magnitude, None);
        assert_eq!(e.depth_km, None);
        assert_eq!(e.max_scale, 30);
        assert_eq!(e.domestic_tsunami, "None");
        assert_eq!(e.hypocenter_name, "茨城県南部");
        assert_eq!(
            isoformat_jst(e.occurred_at.unwrap()),
            "2026-11-10T06:16:00+09:00"
        );
        assert_eq!(
            isoformat_jst(e.issue_time.unwrap()),
            "2026-11-10T06:20:00+09:00"
        );
        assert_eq!(
            e.points,
            vec![QuakePoint {
                pref: "茨城県".into(),
                addr: "水戸市".into(),
                scale: 30,
                is_area: false
            }]
        );
        let e = &events[1];
        assert_eq!(e.level(), 2);
        assert_eq!(e.magnitude, Some(5.2));
        assert_eq!(e.depth_km, Some(50));
        assert_eq!(e.max_scale, 45);
        assert_eq!(e.points.len(), 4);
        let e = &events[2];
        assert_eq!(e.key, "2026/11/09 22:00:00");
        assert_eq!(e.level(), 3);
        assert_eq!(e.magnitude, Some(4.0));
        assert_eq!(e.depth_km, Some(0));
        assert_eq!(e.hypocenter_name, "");
        // 対象外レコード
        assert!(parse_report(&obj(vec![("code", Json::Num(551.0))])).is_none());
        assert_eq!(parse_history(&Json::Null), Vec::<QuakeEvent>::new());
    }

    #[test]
    fn post_lines_and_areas_oracle() {
        let events = parse_history(&sample_payload());
        let e = &events[1];
        // render.post_lines: 見出し・最大震度・発生時刻・震源・規模/深さ。
        let lines = post_lines(e);
        assert_eq!(lines[0], "## 地震情報");
        assert_eq!(lines[1], "最大震度 **5弱** の地震がありました。");
        assert_eq!(lines[2], "発生時刻: 11月10日 6時16分ごろ");
        assert!(lines.iter().any(|line| line == "規模: M5.2 ／ 深さ: 50km"));
        // render.areas_text: 震度グループごとに「、」連結＋ほかN件。
        let areas = areas_text(e);
        assert!(areas.starts_with("**震度5弱**"), "areas: {areas}");
        // 発生時刻が無い場合は key をそのまま出す。
        let mut no_time = e.clone();
        no_time.occurred_at = None;
        assert_eq!(occurred_text(&no_time), no_time.key);
    }

    #[test]
    fn best_reports_oracle() {
        let events = parse_history(&sample_payload());
        let best = best_reports(&events);
        assert_eq!(best.len(), 2);
        let by_key: std::collections::HashMap<&str, &str> = best
            .iter()
            .map(|e| (e.key.as_str(), e.issue_type.as_str()))
            .collect();
        assert_eq!(by_key["2026/11/10 06:16:00"], "ScaleAndDestination");
        assert_eq!(by_key["2026/11/09 22:00:00"], "DetailScale");
    }

    #[test]
    fn labels_colors_texts_oracle() {
        assert_eq!(scale_label(10), "1");
        assert_eq!(scale_label(45), "5弱");
        assert_eq!(scale_label(70), "7");
        assert_eq!(scale_label(-1), "不明");
        assert_eq!(scale_label(99), "不明");
        assert_eq!(scale_color(70), (180, 0, 104));
        assert_eq!(scale_color(10), (242, 242, 255));
        assert_eq!(scale_color(99), (242, 242, 255));
        assert!(scale_dark_text(45));
        assert!(!scale_dark_text(70));
        assert_eq!(
            tsunami_text("None"),
            "この地震による津波の心配はありません。"
        );
        assert_eq!(tsunami_text("Watch"), "津波注意報が発表されています。");
        assert_eq!(tsunami_text("Bogus"), "");
        assert_eq!(tsunami_text(""), "");
        assert_eq!(format_magnitude(None), "―");
        assert_eq!(format_magnitude(Some(5.25)), "M5.2");
        assert_eq!(format_magnitude(Some(5.0)), "M5.0");
        assert_eq!(format_depth(None), "―");
        assert_eq!(format_depth(Some(0)), "ごく浅い");
        assert_eq!(format_depth(Some(50)), "50km");
    }

    #[test]
    fn group_points_oracle() {
        let events = parse_history(&sample_payload());
        let groups = group_points(&events[1].points, 10);
        assert_eq!(
            groups,
            vec![
                (45, vec!["水戸市".to_string()], 1),
                (40, vec!["茨城県".to_string(), "千葉県".to_string()], 2),
                (30, vec!["東京千代田区".to_string()], 1),
            ]
        );
        assert_eq!(
            group_points(&[], 10),
            Vec::<(i64, Vec<String>, usize)>::new()
        );
    }

    fn jst_epoch(text: &str) -> i64 {
        parse_jst_str(text).unwrap()
    }

    #[test]
    fn plan_posts_oracle() {
        let events = parse_history(&sample_payload());
        let now = jst_epoch("2026/11/10 06:26:00");
        let (posts, state) = plan_posts(&events, &BTreeMap::new(), now, false, 15 * 60);
        assert_eq!(posts.len(), 1);
        assert_eq!(posts[0].key, "2026/11/10 06:16:00");
        assert_eq!(
            state["2026/11/10 06:16:00"],
            PostState {
                level: 2,
                posted: true,
                issue_time: "2026-11-10T06:25:00+09:00".into()
            }
        );
        assert_eq!(
            state["2026/11/09 22:00:00"],
            PostState {
                level: 3,
                posted: false,
                issue_time: "2026-11-10T06:30:00+09:00".into()
            }
        );
        // baseline では投稿しない
        let (posts, state) = plan_posts(&events, &BTreeMap::new(), now, true, 15 * 60);
        assert!(posts.is_empty());
        assert!(!state["2026/11/10 06:16:00"].posted);
        assert_eq!(state["2026/11/10 06:16:00"].level, 2);
        // 2回目は投稿済みなので流れない
        let (posts2, state2) = plan_posts(
            &events,
            &state,
            jst_epoch("2026/11/10 06:28:00"),
            false,
            15 * 60,
        );
        assert!(posts2.is_empty());
        assert_eq!(state2, state);
        // 鮮度切れ（15分超）は投稿しない
        let (posts, _) = plan_posts(
            &events,
            &BTreeMap::new(),
            jst_epoch("2026/11/10 07:00:00"),
            false,
            15 * 60,
        );
        assert!(posts.is_empty());
    }

    #[test]
    fn prune_state_oracle() {
        let mut state = BTreeMap::new();
        state.insert(
            "k1".to_string(),
            PostState {
                level: 2,
                posted: true,
                issue_time: "2026-11-08T06:00:00+09:00".into(),
            },
        );
        state.insert(
            "k2".to_string(),
            PostState {
                level: 2,
                posted: true,
                issue_time: "2026-11-10T06:00:00+09:00".into(),
            },
        );
        state.insert(
            "k4".to_string(),
            PostState {
                level: 1,
                posted: false,
                issue_time: "".into(),
            },
        );
        let now = jst_epoch("2026/11/10 06:26:00");
        let pruned = prune_state(&state, now, 48 * 3600);
        assert!(!pruned.contains_key("k1"));
        assert!(pruned.contains_key("k2"));
        assert!(pruned.contains_key("k4"));
    }

    #[test]
    fn datetime_roundtrip() {
        assert_eq!(
            isoformat_jst(jst_epoch("2026/11/10 06:16:00")),
            "2026-11-10T06:16:00+09:00"
        );
        assert_eq!(
            parse_jst_str("2026/11/10 06:16"),
            Some(jst_epoch("2026/11/10 06:16:00"))
        );
        assert_eq!(parse_jst_str("2026/02/29 00:00:00"), None);
        assert!(parse_jst_str("2024/02/29 00:00:00").is_some());
        assert_eq!(parse_jst_str("garbage"), None);
        assert_eq!(
            parse_iso8601("2026-11-10T06:25:00+09:00"),
            Some(jst_epoch("2026/11/10 06:25:00"))
        );
        assert_eq!(parse_iso8601("2026-11-10T06:25:00"), None);
    }
}
