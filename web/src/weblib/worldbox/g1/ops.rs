//! 原本 web/lib/worldbox/ops.ts の移植（運用基盤・純粋ロジック）。
//!
//! タイル上書き（TileOverride）は g2 担当の tiles.ts の型だが、ジャーナルは
//! 値を素通しするため serde_json::Value のまま保持する（形式は不変）。

use serde_json::Value;

use super::mapgen::WORLD_COORD_LIMIT;
use super::presence::slice_utf16;

#[derive(Debug, Clone, PartialEq)]
pub struct TileJournalEntry {
    pub key: String,
    /// 変更前の上書き（無ければ JSON null）。
    pub prev: Value,
    /// 変更後の上書き（無ければ JSON null）。
    pub next: Value,
    pub actor: String,
    pub at: i64,
}

impl TileJournalEntry {
    pub fn to_json(&self) -> Value {
        serde_json::json!({
            "key": self.key,
            "prev": self.prev,
            "next": self.next,
            "actor": self.actor,
            "at": self.at,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ReportEntry {
    pub id: String,
    pub reporter: String,
    pub text: String,
    pub x: Option<i64>,
    pub y: Option<i64>,
    pub at: i64,
}

impl ReportEntry {
    pub fn to_json(&self) -> Value {
        let mut map = serde_json::Map::new();
        map.insert("id".into(), serde_json::json!(self.id));
        map.insert("reporter".into(), serde_json::json!(self.reporter));
        map.insert("text".into(), serde_json::json!(self.text));
        if let Some(x) = self.x {
            map.insert("x".into(), serde_json::json!(x));
        }
        if let Some(y) = self.y {
            map.insert("y".into(), serde_json::json!(y));
        }
        map.insert("at".into(), serde_json::json!(self.at));
        Value::Object(map)
    }
}

pub const JOURNAL_DAILY_CAP: usize = 500;
pub const REPORTS_CAP: usize = 200;

fn as_data(raw: &Value) -> Option<Value> {
    match raw {
        Value::String(s) => serde_json::from_str(s).ok(),
        other => Some(other.clone()),
    }
}

fn tail<T>(mut v: Vec<T>, cap: usize) -> Vec<T> {
    if v.len() > cap {
        v.drain(..v.len() - cap);
    }
    v
}

/// 原本 parseJournal。
pub fn parse_journal(raw: &Value) -> Vec<TileJournalEntry> {
    let Some(data) = as_data(raw) else {
        return Vec::new();
    };
    let Some(list) = data.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for v in list {
        if !v.is_object() {
            continue;
        }
        let (Some(key), Some(actor), Some(at)) = (
            v.get("key").and_then(|x| x.as_str()),
            v.get("actor").and_then(|x| x.as_str()),
            v.get("at").and_then(|x| x.as_f64()),
        ) else {
            continue;
        };
        if !at.is_finite() {
            continue;
        }
        out.push(TileJournalEntry {
            key: key.to_string(),
            prev: v.get("prev").cloned().unwrap_or(Value::Null),
            next: v.get("next").cloned().unwrap_or(Value::Null),
            actor: actor.to_string(),
            at: at.floor() as i64,
        });
    }
    tail(out, JOURNAL_DAILY_CAP)
}

/// 原本 appendJournal。
pub fn append_journal(
    entries: &[TileJournalEntry],
    entry: TileJournalEntry,
) -> Vec<TileJournalEntry> {
    let mut out = entries.to_vec();
    out.push(entry);
    tail(out, JOURNAL_DAILY_CAP)
}

/// 巻き戻し先の状態: 時刻 toAt の時点でそのタイルがどうだったか。
/// 外側 None = 履歴に無い（undefined）、内側 None 相当は Value::Null。
pub fn state_at_time(entries: &[TileJournalEntry], key: &str, to_at: i64) -> Option<Value> {
    let mine: Vec<&TileJournalEntry> = entries.iter().filter(|e| e.key == key).collect();
    if mine.is_empty() {
        return None;
    }
    let mut state = &mine[0].prev;
    for e in &mine {
        if e.at > to_at {
            break;
        }
        state = &e.next;
    }
    Some(state.clone())
}

/// 原本 parseReports。
pub fn parse_reports(raw: &Value) -> Vec<ReportEntry> {
    let Some(data) = as_data(raw) else {
        return Vec::new();
    };
    let Some(list) = data.as_array() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for v in list {
        if !v.is_object() {
            continue;
        }
        let (Some(id), Some(reporter), Some(text), Some(at)) = (
            v.get("id").and_then(|x| x.as_str()),
            v.get("reporter").and_then(|x| x.as_str()),
            v.get("text").and_then(|x| x.as_str()),
            v.get("at").and_then(|x| x.as_f64()),
        ) else {
            continue;
        };
        if !at.is_finite() {
            continue;
        }
        let coord = |k: &str| {
            v.get(k)
                .and_then(|x| x.as_f64())
                .filter(|n| n.is_finite())
                .map(|n| n.floor() as i64)
        };
        out.push(ReportEntry {
            id: id.to_string(),
            reporter: reporter.to_string(),
            text: slice_utf16(text, 300),
            x: coord("x"),
            y: coord("y"),
            at: at.floor() as i64,
        });
    }
    tail(out, REPORTS_CAP)
}

/// 原本 tiles.ts の parseTileKey（ops ルートが必要とする範囲のみ複製）。
pub fn parse_tile_key(key: &str) -> Option<(i64, i64)> {
    let (x, y) = key.split_once(',')?;
    let parse = |s: &str| -> Option<i64> {
        let digits = s.strip_prefix('-').unwrap_or(s);
        if digits.is_empty() || !digits.chars().all(|c| c.is_ascii_digit()) {
            return None;
        }
        s.parse::<i64>().ok()
    };
    let x = parse(x)?;
    let y = parse(y)?;
    if (x as f64).abs() > WORLD_COORD_LIMIT || (y as f64).abs() > WORLD_COORD_LIMIT {
        return None;
    }
    Some((x, y))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn state_at_time_walks_journal() {
        let entries = parse_journal(&json!([
            { "key": "1,2", "prev": null, "next": { "tile": 5 }, "actor": "a", "at": 100 },
            { "key": "1,2", "prev": { "tile": 5 }, "next": null, "actor": "a", "at": 200 },
            { "key": "9,9", "prev": null, "next": null, "actor": "a", "at": 150 },
        ]));
        assert_eq!(state_at_time(&entries, "1,2", 50), Some(Value::Null));
        assert_eq!(
            state_at_time(&entries, "1,2", 150),
            Some(json!({ "tile": 5 }))
        );
        assert_eq!(state_at_time(&entries, "1,2", 250), Some(Value::Null));
        assert_eq!(state_at_time(&entries, "3,3", 250), None);
    }

    #[test]
    fn tile_key_parsing() {
        assert_eq!(parse_tile_key("-3,10"), Some((-3, 10)));
        assert_eq!(parse_tile_key("1,2,3"), None);
        assert_eq!(parse_tile_key("a,b"), None);
        assert_eq!(parse_tile_key("1000001,0"), None);
    }
}
