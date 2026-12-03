//! 小さなキー・バリュー保存（bot_kv）の保存形式と検証の純粋ロジック。
//! 元: core/support/storage.py
//!
//! 対象外: KVStore の非同期読み書き・リトライ・実ファイル入出力・遠隔 API
//! 呼び出し。ここでは保存値の照合（_value_matches）、テーブル欠落エラーの
//! 判定、未送信ジャーナル（__pending__）の解釈と書き戻し、ローカル写しの
//! セクション解釈、行の組み立てを移植する。
//!
//! Python 版との差分:
//! - 数値の == は Python と同じく Int と Num を数値として比較する
//!   （py_json_eq）。文字列キーの辞書順は保持する（Vec の組で表現）。

use super::common::{parse_json, Json};

pub const TABLE: &str = "bot_kv";
pub const DEFAULT_PATH: &str = "bot_kv.json";
pub const REMOTE_TIMEOUT: f64 = 10.0;
pub const PAGE_SIZE: i64 = 1000;
pub const RETRY_DELAY: f64 = 5.0;
pub const MAX_RETRY_DELAY: f64 = 60.0;
pub const FLUSH_TIMEOUT: f64 = 5.0;
pub const PENDING_SECTION: &str = "__pending__";

/// Python の == による Json 値の等価判定（数値は Int/Num を跨いで比較し、
/// bool は int のサブクラスとして True == 1 / False == 0 と扱う）。
pub fn py_json_eq(a: &Json, b: &Json) -> bool {
    match (a, b) {
        (Json::Int(x), Json::Num(y)) | (Json::Num(y), Json::Int(x)) => (*x as f64) == *y,
        (Json::Bool(x), Json::Int(y)) | (Json::Int(y), Json::Bool(x)) => (*x as i64) == *y,
        (Json::Bool(x), Json::Num(y)) | (Json::Num(y), Json::Bool(x)) => (*x as i64) as f64 == *y,
        (Json::Num(x), Json::Num(y)) => x == y,
        (Json::Arr(xs), Json::Arr(ys)) => {
            xs.len() == ys.len() && xs.iter().zip(ys.iter()).all(|(x, y)| py_json_eq(x, y))
        }
        (Json::Obj(xs), Json::Obj(ys)) => {
            xs.len() == ys.len()
                && xs.iter().all(|(k, v)| match b.get(k) {
                    Some(other) => py_json_eq(v, other),
                    None => false,
                })
        }
        _ => a == b,
    }
}

/// 保存値（dict か JSON 文字列）が match の全キー・値を含むか。
pub fn value_matches(value: &Json, match_: &[(String, Json)]) -> bool {
    let parsed;
    let dict = match value {
        Json::Str(text) => match parse_json(text) {
            Some(v @ Json::Obj(_)) => {
                parsed = v;
                &parsed
            }
            _ => return false,
        },
        Json::Obj(_) => value,
        _ => return false,
    };
    match_.iter().all(|(key, expected)| match dict.get(key) {
        Some(actual) => py_json_eq(actual, expected),
        None => false,
    })
}

/// テーブルが無いことを表すエラーか（旧REST API の PGRST205 / Postgres の
/// 42P01 など）。code / message は例外の属性、本文は str(error) 相当。
pub fn is_missing_table(code: &str, message: &str, body: &str) -> bool {
    let text = format!("{code} {message} {body}");
    [
        "TABLE_NOT_FOUND",
        "TABLE_NOT_ALLOWED",
        "PGRST205",
        "42P01",
        "does not exist",
        "Could not find the table",
    ]
    .iter()
    .any(|needle| text.contains(needle))
}

/// 未送信ジャーナルの 1 件分。
#[derive(Debug, Clone, PartialEq)]
pub enum PendingEntry {
    Value(Json),
    Deleted,
}

/// ファイル全体の JSON から、この namespace の未送信ジャーナルを読む
/// （KVStore._load_pending）。壊れた項目は読み飛ばす。
pub fn load_pending(file: &Json, namespace: &str) -> Vec<(String, PendingEntry)> {
    let mut pending = Vec::new();
    let raw = file
        .get(PENDING_SECTION)
        .and_then(|group| group.get(namespace));
    let items = match raw {
        Some(Json::Obj(items)) => items,
        _ => return pending,
    };
    for (key, item) in items {
        if !matches!(item, Json::Obj(_)) {
            continue;
        }
        if matches!(item.get("deleted"), Some(Json::Bool(true))) {
            pending.push((key.clone(), PendingEntry::Deleted));
        } else if let Some(value) = item.get("value") {
            pending.push((key.clone(), PendingEntry::Value(value.clone())));
        }
    }
    pending
}

/// ファイル全体の JSON へ未送信ジャーナルを書き戻す
/// （KVStore._persist_pending）。空になった階層は取り除く。
pub fn persist_pending(file: &mut Json, namespace: &str, pending: &[(String, PendingEntry)]) {
    if !matches!(file, Json::Obj(_)) {
        *file = Json::Obj(vec![]);
    }
    let Json::Obj(top) = file else { unreachable!() };
    let mut group: Vec<(String, Json)> = top
        .iter()
        .find(|(k, _)| k == PENDING_SECTION)
        .and_then(|(_, v)| match v {
            Json::Obj(pairs) => Some(pairs.clone()),
            _ => None,
        })
        .unwrap_or_default();
    if pending.is_empty() {
        group.retain(|(k, _)| k != namespace);
    } else {
        let section = Json::Obj(
            pending
                .iter()
                .map(|(key, entry)| {
                    let item = match entry {
                        PendingEntry::Value(v) => Json::Obj(vec![("value".to_string(), v.clone())]),
                        PendingEntry::Deleted => {
                            Json::Obj(vec![("deleted".to_string(), Json::Bool(true))])
                        }
                    };
                    (key.clone(), item)
                })
                .collect(),
        );
        if let Some(slot) = group.iter_mut().find(|(k, _)| k == namespace) {
            slot.1 = section;
        } else {
            group.push((namespace.to_string(), section));
        }
    }
    if group.is_empty() {
        top.retain(|(k, _)| k != PENDING_SECTION);
    } else if let Some(slot) = top.iter_mut().find(|(k, _)| k == PENDING_SECTION) {
        slot.1 = Json::Obj(group);
    } else {
        top.push((PENDING_SECTION.to_string(), Json::Obj(group)));
    }
}

/// 未送信ジャーナルへの記録（KVStore._record_pending）。
/// リモートが設定されておらず未送信も残っていないときは記録しない。
/// 記録したら true。同じキーは元の位置のまま置き換える（dict の代入と同じ）。
pub fn record_pending(
    pending: &mut Vec<(String, PendingEntry)>,
    has_client: bool,
    key: &str,
    entry: PendingEntry,
) -> bool {
    if !has_client && pending.is_empty() {
        return false;
    }
    if let Some(slot) = pending.iter_mut().find(|(k, _)| k == key) {
        slot.1 = entry;
    } else {
        pending.push((key.to_string(), entry));
    }
    true
}

/// ローカル写しから namespace のセクションを読む（KVStore.load_local）。
pub fn load_local_section(file: &Json, namespace: &str) -> Vec<(String, Json)> {
    match file.get(namespace) {
        Some(Json::Obj(pairs)) => pairs.clone(),
        _ => Vec::new(),
    }
}

/// 遠隔へ送る行の組み立て（KVStore._row）。updated_at は ISO 文字列を渡す。
pub fn make_row(namespace: &str, key: &str, value: Json, updated_at_iso: &str) -> Json {
    Json::Obj(vec![
        ("namespace".to_string(), Json::Str(namespace.to_string())),
        ("key".to_string(), Json::Str(key.to_string())),
        ("value".to_string(), value),
        (
            "updated_at".to_string(),
            Json::Str(updated_at_iso.to_string()),
        ),
    ])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn constants_match_python() {
        assert_eq!(TABLE, "bot_kv");
        assert_eq!(DEFAULT_PATH, "bot_kv.json");
        assert_eq!(REMOTE_TIMEOUT, 10.0);
        assert_eq!(PAGE_SIZE, 1000);
        assert_eq!(RETRY_DELAY, 5.0);
        assert_eq!(MAX_RETRY_DELAY, 60.0);
        assert_eq!(FLUSH_TIMEOUT, 5.0);
        assert_eq!(PENDING_SECTION, "__pending__");
    }

    #[test]
    fn value_matches_matches_python() {
        let m = |pairs: Vec<(&str, Json)>| {
            pairs
                .into_iter()
                .map(|(k, v)| (k.to_string(), v))
                .collect::<Vec<_>>()
        };
        assert!(value_matches(
            &obj(vec![("a", Json::Int(1)), ("b", Json::Int(2))]),
            &m(vec![("a", Json::Int(1))])
        ));
        assert!(!value_matches(
            &obj(vec![("a", Json::Int(1))]),
            &m(vec![("a", Json::Int(2))])
        ));
        assert!(!value_matches(
            &obj(vec![("a", Json::Int(1))]),
            &m(vec![("b", Json::Int(1))])
        ));
        assert!(value_matches(
            &Json::Str("{\"a\": 1}".into()),
            &m(vec![("a", Json::Int(1))])
        ));
        assert!(!value_matches(
            &Json::Str("{oops".into()),
            &m(vec![("a", Json::Int(1))])
        ));
        assert!(!value_matches(
            &Json::Str("[1]".into()),
            &m(vec![("a", Json::Int(1))])
        ));
        assert!(!value_matches(
            &Json::Int(42),
            &m(vec![("a", Json::Int(1))])
        ));
        assert!(value_matches(&obj(vec![("a", Json::Int(1))]), &[]));
        assert!(value_matches(
            &obj(vec![("a", obj(vec![("x", Json::Int(1))]))]),
            &m(vec![("a", obj(vec![("x", Json::Int(1))]))])
        ));
        // 数値の Int/Num 跨ぎ比較（Python の 1 == 1.0）
        assert!(value_matches(
            &obj(vec![("a", Json::Num(1.0))]),
            &m(vec![("a", Json::Int(1))])
        ));
    }

    #[test]
    fn is_missing_table_matches_python() {
        assert!(is_missing_table("", "PGRST205", "PGRST205"));
        assert!(is_missing_table("42P01", "", ""));
        assert!(is_missing_table(
            "",
            "relation \"bot_kv\" does not exist",
            "relation \"bot_kv\" does not exist"
        ));
        assert!(is_missing_table(
            "",
            "Could not find the table 'public.bot_kv'",
            ""
        ));
        assert!(is_missing_table("TABLE_NOT_FOUND", "", ""));
        assert!(!is_missing_table(
            "",
            "connection refused",
            "connection refused"
        ));
    }

    #[test]
    fn load_pending_matches_python() {
        let file = obj(vec![
            ("muted", obj(vec![("111", obj(vec![("x", Json::Int(1))]))])),
            (
                "__pending__",
                obj(vec![
                    (
                        "muted",
                        obj(vec![
                            ("111", obj(vec![("value", obj(vec![("x", Json::Int(2))]))])),
                            ("222", obj(vec![("deleted", Json::Bool(true))])),
                            ("333", obj(vec![("other", Json::Int(1))])),
                            ("444", Json::Str("junk".into())),
                            ("555", obj(vec![("value", Json::Null)])),
                        ]),
                    ),
                    (
                        "other_ns",
                        obj(vec![("9", obj(vec![("deleted", Json::Bool(true))]))]),
                    ),
                ]),
            ),
        ]);
        assert_eq!(
            load_pending(&file, "muted"),
            vec![
                (
                    "111".to_string(),
                    PendingEntry::Value(obj(vec![("x", Json::Int(2))]))
                ),
                ("222".to_string(), PendingEntry::Deleted),
                ("555".to_string(), PendingEntry::Value(Json::Null)),
            ]
        );
        assert_eq!(load_pending(&file, "missing"), vec![]);
        assert_eq!(
            load_local_section(&file, "muted"),
            vec![("111".to_string(), obj(vec![("x", Json::Int(1))]))]
        );
        assert_eq!(load_local_section(&file, "missing"), vec![]);
    }

    #[test]
    fn record_and_persist_pending_match_python() {
        // client が無く未送信も無いときは記録しない
        let mut pending: Vec<(String, PendingEntry)> = Vec::new();
        assert!(!record_pending(
            &mut pending,
            false,
            "999",
            PendingEntry::Value(Json::Int(1))
        ));
        assert!(pending.is_empty());
        // 未送信が残っていれば client が無くても最新値として更新する
        let mut pending = vec![("111".to_string(), PendingEntry::Value(Json::Int(1)))];
        assert!(record_pending(
            &mut pending,
            false,
            "999",
            PendingEntry::Value(Json::Int(2))
        ));
        assert_eq!(pending.len(), 2);
        // client があれば記録する
        let mut pending: Vec<(String, PendingEntry)> = Vec::new();
        assert!(record_pending(
            &mut pending,
            true,
            "a",
            PendingEntry::Value(obj(vec![("v", Json::Int(1))]))
        ));

        let mut file = Json::Obj(vec![]);
        persist_pending(&mut file, "fresh", &pending);
        assert_eq!(
            load_pending(&file, "fresh"),
            vec![(
                "a".to_string(),
                PendingEntry::Value(obj(vec![("v", Json::Int(1))]))
            )]
        );
        // 空にすると __pending__ ごと消える
        persist_pending(&mut file, "fresh", &[]);
        assert_eq!(file, Json::Obj(vec![]));
    }

    #[test]
    fn make_row_matches_python() {
        let row = make_row("ns", "k", Json::Int(1), "2026-01-01T00:00:00+00:00");
        assert_eq!(row.get("namespace"), Some(&Json::Str("ns".into())));
        assert_eq!(row.get("key"), Some(&Json::Str("k".into())));
        assert_eq!(row.get("value"), Some(&Json::Int(1)));
        assert!(matches!(row.get("updated_at"), Some(Json::Str(_))));
    }
}
