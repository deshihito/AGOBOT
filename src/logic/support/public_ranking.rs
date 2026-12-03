//! 公開ランキング（Web /ranking）用スナップショットの純粋ロジック。
//! 元: core/support/public_ranking/snapshot.py の _as_int / _rta_entries /
//! best_rta_rows / pool_rta_boards / _rta_board_entries /
//! _server_board_entries / build_snapshot（cog.py は配線のみ）
//!
//! 対象外: collect_snapshot / write_snapshot（DB・表示名解決・KV 保存）。
//! 戻り値に ID 類は一切含めない（Python 版のプライバシー境界と同じ）。
//!
//! Python 版との差分:
//! - now は ISO8601 文字列で受ける。
//! - 名前表・ギルド情報は (id, 値) の列で受ける。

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

pub const NAMESPACE: &str = "public_ranking";
pub const SNAPSHOT_KEY: &str = "snapshot";
pub const TOP_N: usize = 50;

/// Web 公開する RTA のサービス種別（core/game/rta/common.py の
/// RTA_SERVICE_TYPES と同じ並び・同じキー）。
pub const RTA_SERVICE_TYPES: [&str; 9] = [
    "bump", "up", "vote", "takasumi", "dicoall", "dcafe", "sharkbot", "dsio", "discom",
];

/// サーバー対抗ランキングの期間キー。
pub const SERVER_PERIODS: [&str; 3] = ["today", "week", "month"];

/// Python の int() 文字列解釈（前後空白・符号・アンダースコア区切り）。
fn py_int_str(text: &str) -> Option<i64> {
    let t = text.trim();
    if t.is_empty() {
        return None;
    }
    let (sign, digits) = match t.strip_prefix('-') {
        Some(rest) => (-1i64, rest),
        None => (1i64, t.strip_prefix('+').unwrap_or(t)),
    };
    if digits.is_empty() {
        return None;
    }
    let mut value: i64 = 0;
    let mut prev_underscore = true;
    let mut any_digit = false;
    for ch in digits.chars() {
        match ch {
            '_' => {
                if prev_underscore {
                    return None;
                }
                prev_underscore = true;
            }
            '0'..='9' => {
                value = value
                    .checked_mul(10)?
                    .checked_add((ch as i64) - ('0' as i64))?;
                prev_underscore = false;
                any_digit = true;
            }
            _ => return None,
        }
    }
    if prev_underscore || !any_digit {
        return None;
    }
    Some(sign * value)
}

/// int(value)（失敗時は 0）。bot_status の _as_count と違い丸めない。
pub fn as_int(value: Option<&Json>) -> i64 {
    match value {
        Some(Json::Bool(b)) => {
            if *b {
                1
            } else {
                0
            }
        }
        Some(Json::Int(v)) => *v,
        Some(Json::Num(v)) => {
            if v.is_finite() {
                *v as i64
            } else {
                0
            }
        }
        Some(Json::Str(s)) => py_int_str(s).unwrap_or(0),
        _ => 0,
    }
}

fn row_int(row: &Json, key: &str) -> i64 {
    as_int(row.get(key))
}

fn row_completed_at(row: &Json) -> Option<String> {
    match row.get("completed_at") {
        Some(Json::Str(s)) => Some(s.clone()),
        _ => None,
    }
}

fn name_of(names: &[(i64, String)], user_id: i64) -> String {
    names
        .iter()
        .find(|(uid, _)| *uid == user_id)
        .map(|(_, name)| name.clone())
        .unwrap_or_default()
}

fn entry_obj(pairs: Vec<(&str, Json)>) -> Json {
    Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
}

/// RTA の行（user_id / elapsed_ms）を速い順の公開エントリにする。
pub fn rta_entries(rows: &[Json], names: &[(i64, String)]) -> Json {
    let mut ordered: Vec<&Json> = rows.iter().collect();
    ordered.sort_by_key(|r| (row_int(r, "elapsed_ms"), row_int(r, "user_id")));
    Json::Arr(
        ordered
            .into_iter()
            .take(TOP_N)
            .map(|r| {
                entry_obj(vec![
                    ("name", Json::Str(name_of(names, row_int(r, "user_id")))),
                    ("value", Json::Int(row_int(r, "elapsed_ms"))),
                ])
            })
            .collect(),
    )
}

/// 整列済みのイベント行から、ユーザーごとの代表記録を先着で取る
/// （整列順を維持）。戻り値は行オブジェクトの列。
pub fn best_rta_rows(event_rows: &[Json], limit: usize) -> Vec<Json> {
    let mut picked: Vec<Json> = Vec::new();
    let mut seen: Vec<i64> = Vec::new();
    for row in event_rows {
        let user_id = row_int(row, "user_id");
        if user_id == 0 || seen.contains(&user_id) {
            continue;
        }
        seen.push(user_id);
        picked.push(entry_obj(vec![
            ("user_id", Json::Int(user_id)),
            ("elapsed_ms", Json::Int(row_int(row, "elapsed_ms"))),
            (
                "completed_at",
                row_completed_at(row).map(Json::Str).unwrap_or(Json::Null),
            ),
        ]));
        if picked.len() >= limit {
            break;
        }
    }
    picked
}

/// サービス別の代表記録を潰さずに単一ボードへ pooled する。
/// boards は (サービス, 行列) の列（Python の dict 挿入順に相当）。
pub fn pool_rta_boards(boards: &[(String, Vec<Json>)], slowest: bool, limit: usize) -> Vec<Json> {
    let mut pooled: Vec<Json> = Vec::new();
    for (service, rows) in boards {
        for row in rows {
            let user_id = row_int(row, "user_id");
            if user_id == 0 {
                continue;
            }
            pooled.push(entry_obj(vec![
                ("user_id", Json::Int(user_id)),
                ("elapsed_ms", Json::Int(row_int(row, "elapsed_ms"))),
                (
                    "completed_at",
                    row_completed_at(row).map(Json::Str).unwrap_or(Json::Null),
                ),
                ("service", Json::Str(service.clone())),
            ]));
        }
    }
    pooled.sort_by(|a, b| {
        let ea = row_int(a, "elapsed_ms");
        let eb = row_int(b, "elapsed_ms");
        let ka = if slowest { -ea } else { ea };
        let kb = if slowest { -eb } else { eb };
        ka.cmp(&kb)
            .then_with(|| {
                row_completed_at(a)
                    .unwrap_or_default()
                    .cmp(&row_completed_at(b).unwrap_or_default())
            })
            .then_with(|| row_int(a, "user_id").cmp(&row_int(b, "user_id")))
    });
    pooled.truncate(limit);
    pooled
}

/// 代表記録の行を、日時・サービスつきの公開エントリにする（順序維持）。
pub fn rta_board_entries(rows: &[Json], names: &[(i64, String)], default_service: &str) -> Json {
    Json::Arr(
        rows.iter()
            .map(|row| {
                let service = match row.get("service") {
                    Some(v) if v.truthy() => match v {
                        Json::Str(s) => s.clone(),
                        Json::Int(n) => n.to_string(),
                        Json::Bool(b) => b.to_string(),
                        _ => default_service.to_string(),
                    },
                    _ => default_service.to_string(),
                };
                entry_obj(vec![
                    ("name", Json::Str(name_of(names, row_int(row, "user_id")))),
                    ("value", Json::Int(row_int(row, "elapsed_ms"))),
                    (
                        "at",
                        row_completed_at(row).map(Json::Str).unwrap_or(Json::Null),
                    ),
                    ("service", Json::Str(service)),
                ])
            })
            .collect(),
    )
}

/// サーバー対抗の行を公開エントリにする（ID は出さない）。
/// guild_info は (guild_id, {"name", "icon"}) の列。名前が取れない
/// ギルドは落とす。上位 TOP_N 件に絞ってから落とす（Python 版の順序）。
pub fn server_board_entries(rows: &[Json], guild_info: &[(i64, Json)]) -> Json {
    let mut entries = Vec::new();
    for row in rows.iter().take(TOP_N) {
        let guild_id = row_int(row, "guild_id");
        let info = guild_info
            .iter()
            .find(|(gid, _)| *gid == guild_id)
            .map(|(_, v)| v);
        let name = match info.and_then(|i| i.get("name")) {
            Some(Json::Str(s)) => s.clone(),
            Some(Json::Int(n)) => n.to_string(),
            _ => String::new(),
        };
        if name.is_empty() {
            continue;
        }
        let icon = match info.and_then(|i| i.get("icon")) {
            Some(Json::Str(s)) if !s.is_empty() => Json::Str(s.clone()),
            _ => Json::Null,
        };
        entries.push(entry_obj(vec![
            ("name", Json::Str(name)),
            ("icon", icon),
            ("points", Json::Int(row_int(row, "points"))),
            ("actives", Json::Int(row_int(row, "actives"))),
            ("messages", Json::Int(row_int(row, "messages"))),
            ("vc_seconds", Json::Int(row_int(row, "vc_seconds"))),
        ]));
    }
    Json::Arr(entries)
}

/// 集計済みの行と表示名から公開スナップショットを作る。
/// rta_boards は {サービス: {"fast": 行列, "slow": 行列}} の JSON、
/// server_boards は {期間: 行列} の JSON。now は ISO8601 文字列。
#[allow(clippy::too_many_arguments)]
pub fn build_snapshot(
    exp_rows: &[Json],
    coin_rows: &[Json],
    names: &[(i64, String)],
    now: &str,
    bump_rows: &[Json],
    up_rows: &[Json],
    rta_boards: Option<&Json>,
    server_boards: Option<&Json>,
    server_guild_info: &[(i64, Json)],
) -> Json {
    let exp_entries: Vec<Json> = exp_rows
        .iter()
        .take(TOP_N)
        .map(|row| {
            entry_obj(vec![
                ("name", Json::Str(name_of(names, row_int(row, "user_id")))),
                ("value", Json::Int(row_int(row, "value"))),
                ("level", Json::Int(row_int(row, "general_level"))),
            ])
        })
        .collect();
    let mut coins: Vec<&Json> = coin_rows.iter().collect();
    coins.sort_by_key(|r| (-row_int(r, "balance"), row_int(r, "user_id")));
    let coin_entries: Vec<Json> = coins
        .into_iter()
        .take(TOP_N)
        .map(|row| {
            entry_obj(vec![
                ("name", Json::Str(name_of(names, row_int(row, "user_id")))),
                ("value", Json::Int(row_int(row, "balance"))),
            ])
        })
        .collect();

    let (rta_fast, rta_slow, legacy_bump, legacy_up): (Json, Json, Json, Json) =
        if let Some(boards) = rta_boards {
            let mut fast_by_service: Vec<(String, Vec<Json>)> = Vec::new();
            let mut slow_by_service: Vec<(String, Vec<Json>)> = Vec::new();
            for service in RTA_SERVICE_TYPES {
                let board = boards.get(service);
                let take = |key: &str| -> Vec<Json> {
                    match board.and_then(|b| b.get(key)) {
                        Some(Json::Arr(rows)) => rows.clone(),
                        _ => Vec::new(),
                    }
                };
                fast_by_service.push((service.to_string(), take("fast")));
                slow_by_service.push((service.to_string(), take("slow")));
            }
            let fast =
                rta_board_entries(&pool_rta_boards(&fast_by_service, false, TOP_N), names, "");
            let slow =
                rta_board_entries(&pool_rta_boards(&slow_by_service, true, TOP_N), names, "");
            let bump_src = fast_by_service
                .iter()
                .find(|(s, _)| s == "bump")
                .map(|(_, rows)| rows.clone())
                .unwrap_or_default();
            let up_src = fast_by_service
                .iter()
                .find(|(s, _)| s == "up")
                .map(|(_, rows)| rows.clone())
                .unwrap_or_default();
            (
                fast,
                slow,
                rta_entries(&bump_src, names),
                rta_entries(&up_src, names),
            )
        } else {
            (
                Json::Arr(vec![]),
                Json::Arr(vec![]),
                rta_entries(bump_rows, names),
                rta_entries(up_rows, names),
            )
        };

    let servers = Json::Obj(
        SERVER_PERIODS
            .iter()
            .map(|period| {
                let rows: Vec<Json> = match server_boards.and_then(|b| b.get(period)) {
                    Some(Json::Arr(rows)) => rows.clone(),
                    _ => Vec::new(),
                };
                (
                    period.to_string(),
                    server_board_entries(&rows, server_guild_info),
                )
            })
            .collect(),
    );

    entry_obj(vec![
        ("updated_at", Json::Str(now.to_string())),
        ("exp", Json::Arr(exp_entries)),
        ("coin", Json::Arr(coin_entries)),
        ("bump", legacy_bump),
        ("up", legacy_up),
        (
            "rta",
            entry_obj(vec![("fast", rta_fast), ("slow", rta_slow)]),
        ),
        ("servers", servers),
    ])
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

    fn ja(text: &str) -> Vec<Json> {
        match j(text) {
            Json::Arr(rows) => rows,
            _ => panic!(),
        }
    }

    fn names() -> Vec<(i64, String)> {
        vec![
            (1, "Alice".to_string()),
            (2, "Bob".to_string()),
            (3, "Carol".to_string()),
            (4, "Dave".to_string()),
        ]
    }

    #[test]
    fn as_int_cases() {
        // オラクル: [5,"42","x",None,3.9,True] -> [5,42,0,0,3,1]
        let cases: Vec<(Json, i64)> = vec![
            (Json::Int(5), 5),
            (Json::Str("42".into()), 42),
            (Json::Str("x".into()), 0),
            (Json::Null, 0),
            (Json::Num(3.9), 3),
            (Json::Bool(true), 1),
        ];
        for (value, expected) in cases {
            assert_eq!(as_int(Some(&value)), expected);
        }
        // 負数はそのまま（bot_status と違う）
        assert_eq!(as_int(Some(&Json::Int(-5))), -5);
    }

    #[test]
    fn rta_entries_cases() {
        let rows = ja(
            r#"[{"user_id": 2, "elapsed_ms": 3000}, {"user_id": 1, "elapsed_ms": 2500}, {"user_id": 3, "elapsed_ms": 2500}, {"user_id": 99, "elapsed_ms": 100}]"#,
        );
        assert_eq!(
            rta_entries(&rows, &names()),
            j(
                r#"[{"name": "", "value": 100}, {"name": "Alice", "value": 2500}, {"name": "Carol", "value": 2500}, {"name": "Bob", "value": 3000}]"#
            )
        );
    }

    #[test]
    fn best_rows_cases() {
        let rows = ja(
            r#"[{"user_id": 1, "elapsed_ms": 5000, "completed_at": "2026-01-01T00:00:00Z"}, {"user_id": 1, "elapsed_ms": 4500, "completed_at": "2026-01-03T00:00:00Z"}, {"user_id": 2, "elapsed_ms": 4000, "completed_at": "2026-01-02T00:00:00Z"}, {"user_id": 0, "elapsed_ms": 1, "completed_at": null}, {"user_id": 3, "elapsed_ms": 6000, "completed_at": 123}]"#,
        );
        assert_eq!(
            Json::Arr(best_rta_rows(&rows, TOP_N)),
            j(
                r#"[{"user_id": 1, "elapsed_ms": 5000, "completed_at": "2026-01-01T00:00:00Z"}, {"user_id": 2, "elapsed_ms": 4000, "completed_at": "2026-01-02T00:00:00Z"}, {"user_id": 3, "elapsed_ms": 6000, "completed_at": null}]"#
            )
        );
        assert_eq!(best_rta_rows(&rows, 2).len(), 2);
    }

    #[test]
    fn pool_cases() {
        let boards: Vec<(String, Vec<Json>)> = vec![
            (
                "bump".to_string(),
                ja(
                    r#"[{"user_id": 1, "elapsed_ms": 5000, "completed_at": "2026-01-01T00:00:00Z"}, {"user_id": 2, "elapsed_ms": 3000, "completed_at": "2026-01-01T01:00:00Z"}]"#,
                ),
            ),
            (
                "up".to_string(),
                ja(
                    r#"[{"user_id": 1, "elapsed_ms": 2000, "completed_at": "2026-01-01T02:00:00Z"}]"#,
                ),
            ),
        ];
        let fast = pool_rta_boards(&boards, false, TOP_N);
        assert_eq!(
            Json::Arr(fast.clone()),
            j(
                r#"[{"user_id": 1, "elapsed_ms": 2000, "completed_at": "2026-01-01T02:00:00Z", "service": "up"}, {"user_id": 2, "elapsed_ms": 3000, "completed_at": "2026-01-01T01:00:00Z", "service": "bump"}, {"user_id": 1, "elapsed_ms": 5000, "completed_at": "2026-01-01T00:00:00Z", "service": "bump"}]"#
            )
        );
        let slow = pool_rta_boards(&boards, true, TOP_N);
        assert_eq!(
            Json::Arr(slow),
            j(
                r#"[{"user_id": 1, "elapsed_ms": 5000, "completed_at": "2026-01-01T00:00:00Z", "service": "bump"}, {"user_id": 2, "elapsed_ms": 3000, "completed_at": "2026-01-01T01:00:00Z", "service": "bump"}, {"user_id": 1, "elapsed_ms": 2000, "completed_at": "2026-01-01T02:00:00Z", "service": "up"}]"#
            )
        );
        assert_eq!(
            rta_board_entries(&fast, &names(), ""),
            j(
                r#"[{"name": "Alice", "value": 2000, "at": "2026-01-01T02:00:00Z", "service": "up"}, {"name": "Bob", "value": 3000, "at": "2026-01-01T01:00:00Z", "service": "bump"}, {"name": "Alice", "value": 5000, "at": "2026-01-01T00:00:00Z", "service": "bump"}]"#
            )
        );
    }

    #[test]
    fn server_entries_cases() {
        let rows = ja(
            r#"[{"guild_id": 10, "points": 100, "actives": 5, "messages": 200, "vc_seconds": 3600}, {"guild_id": 20, "points": 50, "actives": 3, "messages": 90, "vc_seconds": 60}, {"guild_id": 30, "points": 10, "actives": 1, "messages": 1, "vc_seconds": 1}]"#,
        );
        let info: Vec<(i64, Json)> = vec![
            (10, j(r#"{"name": "GuildA", "icon": "https://icon/a"}"#)),
            (30, j(r#"{"name": "GuildC", "icon": ""}"#)),
        ];
        assert_eq!(
            server_board_entries(&rows, &info),
            j(
                r#"[{"name": "GuildA", "icon": "https://icon/a", "points": 100, "actives": 5, "messages": 200, "vc_seconds": 3600}, {"name": "GuildC", "icon": null, "points": 10, "actives": 1, "messages": 1, "vc_seconds": 1}]"#
            )
        );
    }

    #[test]
    fn snapshot_cases() {
        let exp_rows = ja(
            r#"[{"user_id": 1, "value": 900, "general_level": 12}, {"user_id": 2, "value": 800, "general_level": 11}]"#,
        );
        let coin_rows = ja(
            r#"[{"user_id": 1, "balance": 500}, {"user_id": 3, "balance": 900}, {"user_id": 2, "balance": 500}, {"user_id": 4, "balance": -5}]"#,
        );
        let boards = j(
            r#"{"bump": {"fast": [{"user_id": 1, "elapsed_ms": 5000, "completed_at": "2026-01-01T00:00:00Z"}], "slow": [{"user_id": 2, "elapsed_ms": 9000, "completed_at": "2026-01-02T00:00:00Z"}]}}"#,
        );
        let server_boards = j(
            r#"{"today": [{"guild_id": 10, "points": 100, "actives": 5, "messages": 200, "vc_seconds": 3600}], "month": []}"#,
        );
        let info: Vec<(i64, Json)> =
            vec![(10, j(r#"{"name": "GuildA", "icon": "https://icon/a"}"#))];
        let snap = build_snapshot(
            &exp_rows,
            &coin_rows,
            &names(),
            "2026-06-01T00:00:00+00:00",
            &[],
            &[],
            Some(&boards),
            Some(&server_boards),
            &info,
        );
        assert_eq!(
            snap,
            j(
                r#"{"updated_at": "2026-06-01T00:00:00+00:00", "exp": [{"name": "Alice", "value": 900, "level": 12}, {"name": "Bob", "value": 800, "level": 11}], "coin": [{"name": "Carol", "value": 900}, {"name": "Alice", "value": 500}, {"name": "Bob", "value": 500}, {"name": "Dave", "value": -5}], "bump": [{"name": "Alice", "value": 5000}], "up": [], "rta": {"fast": [{"name": "Alice", "value": 5000, "at": "2026-01-01T00:00:00Z", "service": "bump"}], "slow": [{"name": "Bob", "value": 9000, "at": "2026-01-02T00:00:00Z", "service": "bump"}]}, "servers": {"today": [{"name": "GuildA", "icon": "https://icon/a", "points": 100, "actives": 5, "messages": 200, "vc_seconds": 3600}], "week": [], "month": []}}"#
            )
        );
        // 旧形式（rta_boards 無し）
        let bump_rows = ja(
            r#"[{"user_id": 2, "elapsed_ms": 3000}, {"user_id": 1, "elapsed_ms": 2500}, {"user_id": 3, "elapsed_ms": 2500}, {"user_id": 99, "elapsed_ms": 100}]"#,
        );
        let snap = build_snapshot(
            &exp_rows,
            &coin_rows,
            &names(),
            "2026-06-01T00:00:00+00:00",
            &bump_rows,
            &[],
            None,
            None,
            &[],
        );
        assert_eq!(
            snap.get("bump"),
            Some(&j(
                r#"[{"name": "", "value": 100}, {"name": "Alice", "value": 2500}, {"name": "Carol", "value": 2500}, {"name": "Bob", "value": 3000}]"#
            ))
        );
        assert_eq!(snap.get("rta"), Some(&j(r#"{"fast": [], "slow": []}"#)));
        assert_eq!(
            snap.get("servers"),
            Some(&j(r#"{"today": [], "week": [], "month": []}"#))
        );
    }
}
