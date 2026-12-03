//! ビルド状態 API。
//!
//! 原本: web/app/api/build-status/route.ts（GET /api/build-status）
//!       web/lib/build-status-server.ts（ファイル読み込み）
//!       web/lib/build-status.ts（parseBuildStatus の純粋ロジック）
//! デプロイスクリプトが書いた JSON をリクエストごとに読み直し、
//! `{ status: <検証済み状態 or null> }` を no-store で返す。
//! ファイルが無い・壊れている場合は原本どおり null。

use std::path::Path;

use serde::Serialize;
use serde_json::{Map, Value};

/// 原本の BuildState。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum BuildState {
    Building,
    Deployed,
    Failed,
}

/// 原本の BuildPr。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildPr {
    pub number: i64,
    pub title: String,
}

/// 原本の BuildStatus。
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct BuildStatus {
    pub state: BuildState,
    pub commit: String,
    pub prs: Vec<BuildPr>,
    pub started_at: String,
    pub finished_at: Option<String>,
    pub updated_at: String,
}

/// 原本 cleanIso の近似。Date.parse は緩いため、ここでは ISO 8601 らしい
/// `YYYY-MM-DD`（＋任意の時刻部）だけを通す。通常の書き手
/// （deploy/write_build_status.py）の出力はこの範囲に収まる。
fn clean_iso(raw: &Value) -> Option<String> {
    let text = raw.as_str()?;
    if is_iso_datetime(text) {
        Some(text.to_string())
    } else {
        None
    }
}

fn is_iso_datetime(text: &str) -> bool {
    let bytes = text.as_bytes();
    // YYYY-MM-DD
    if bytes.len() < 10 {
        return false;
    }
    let digit = |i: usize| bytes[i].is_ascii_digit();
    if !(digit(0)
        && digit(1)
        && digit(2)
        && digit(3)
        && bytes[4] == b'-'
        && digit(5)
        && digit(6)
        && bytes[7] == b'-'
        && digit(8)
        && digit(9))
    {
        return false;
    }
    let month: u32 = text[5..7].parse().unwrap_or(0);
    let day: u32 = text[8..10].parse().unwrap_or(0);
    if !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return false;
    }
    if bytes.len() == 10 {
        return true;
    }
    // 時刻部: 'T' または空白 + HH:MM（以降は元の文字列のまま受理する）
    if bytes[10] != b'T' && bytes[10] != b' ' {
        return false;
    }
    let time = &text[11..];
    let mut parts = time.split(':');
    let hour = parts.next().unwrap_or("");
    let minute = parts.next().unwrap_or("");
    hour.len() == 2
        && hour.bytes().all(|b| b.is_ascii_digit())
        && minute.len() >= 2
        && minute.as_bytes()[..2].iter().all(|b| b.is_ascii_digit())
}

/// 原本 cleanPrs。数値でない・0以下・重複は落とし、title は文字列でなければ ""。
fn clean_prs(raw: &Value) -> Vec<BuildPr> {
    let mut prs = Vec::new();
    let Some(items) = raw.as_array() else {
        return prs;
    };
    for item in items {
        let Some(record) = item.as_object() else {
            continue;
        };
        let Some(number_value) = record.get("number") else {
            continue;
        };
        let Some(number_f) = number_value.as_f64() else {
            continue;
        };
        if !number_f.is_finite() {
            continue;
        }
        let number = number_f.trunc() as i64;
        if number <= 0 || prs.iter().any(|pr: &BuildPr| pr.number == number) {
            continue;
        }
        let title = record
            .get("title")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_string();
        prs.push(BuildPr { number, title });
    }
    prs
}

/// 原本 parseBuildStatus。壊れていれば None。
pub fn parse_build_status(raw: &Value) -> Option<BuildStatus> {
    let record: &Map<String, Value> = raw.as_object()?;
    let state = match record.get("state").and_then(Value::as_str) {
        Some("building") => BuildState::Building,
        Some("deployed") => BuildState::Deployed,
        Some("failed") => BuildState::Failed,
        _ => return None,
    };
    let started_at = clean_iso(record.get("started_at")?)?;
    let updated_at = clean_iso(record.get("updated_at")?)?;
    let commit = match record.get("commit").and_then(Value::as_str) {
        Some(sha) if is_full_sha(sha) => sha.to_string(),
        _ => String::new(),
    };
    Some(BuildStatus {
        state,
        commit,
        prs: record.get("prs").map(clean_prs).unwrap_or_default(),
        started_at,
        finished_at: record.get("finished_at").and_then(clean_iso),
        updated_at,
    })
}

fn is_full_sha(text: &str) -> bool {
    text.len() == 40
        && text
            .bytes()
            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
}

/// 原本 loadBuildStatus。ファイルが無い・読めない・壊れている場合は None。
pub fn load_build_status(path: &Path) -> Option<BuildStatus> {
    let text = std::fs::read_to_string(path).ok()?;
    let raw: Value = serde_json::from_str(&text).ok()?;
    parse_build_status(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn valid_raw() -> Value {
        json!({
            "state": "deployed",
            "commit": "0123456789abcdef0123456789abcdef01234567",
            "prs": [
                { "number": 12, "title": "feat: x" },
                { "number": 12, "title": "dup" },
                { "number": -3, "title": "negative" },
                { "number": 7.9, "title": 42 }
            ],
            "started_at": "2026-12-04T01:00:00+09:00",
            "finished_at": "2026-12-04T01:05:00+09:00",
            "updated_at": "2026-12-04T01:05:00+09:00"
        })
    }

    #[test]
    fn parses_valid_status_and_cleans_prs() {
        let status = parse_build_status(&valid_raw()).unwrap();
        assert_eq!(status.state, BuildState::Deployed);
        assert_eq!(status.commit.len(), 40);
        assert_eq!(
            status.prs,
            vec![
                BuildPr {
                    number: 12,
                    title: "feat: x".into()
                },
                BuildPr {
                    number: 7,
                    title: String::new()
                },
            ]
        );
        assert_eq!(
            status.finished_at.as_deref(),
            Some("2026-12-04T01:05:00+09:00")
        );
    }

    #[test]
    fn rejects_unknown_state_and_bad_dates() {
        let mut raw = valid_raw();
        raw["state"] = json!("unknown");
        assert_eq!(parse_build_status(&raw), None);

        let mut raw = valid_raw();
        raw["started_at"] = json!("not a date");
        assert_eq!(parse_build_status(&raw), None);
    }

    #[test]
    fn bad_commit_becomes_empty_string() {
        let mut raw = valid_raw();
        raw["commit"] = json!("deadbeef");
        let status = parse_build_status(&raw).unwrap();
        assert_eq!(status.commit, "");
    }

    #[test]
    fn missing_file_is_none() {
        assert_eq!(
            load_build_status(Path::new("/nonexistent/build-status.json")),
            None
        );
    }
}
