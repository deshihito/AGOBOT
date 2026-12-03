//! アクションの利用履歴（ユーザ個人単位の「よく使う／最近使った」）。
//! 元: core/general/action_usage.py
//!
//! 集計範囲はギルド×ユーザの個人単位のみ。保存先ストアの読み書きは
//! 対象外で、生データ（JSON）の掃除・記録の計算・並び替えだけを
//! 移植する。
//! - recent: 新しい順・重複なし・最大 MAX_RECENT 件の action id
//! - counts: レジストリ登録済み action id だけの利用回数

use crate::logic::general::quick::ActionSpec;
use crate::logic::support::data_paths::Json;

/// guild_settings のセクション名（原本 SECTION）。
pub const SECTION: &str = "action_usage";
/// recent の最大件数（原本 MAX_RECENT）。
pub const MAX_RECENT: usize = 10;

/// 掃除済みのユーザー1人分の利用履歴。
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UserUsage {
    pub recent: Vec<String>,
    /// (action id, 利用回数)。挿入順を保持する。
    pub counts: Vec<(String, i64)>,
}

fn json_int(value: &Json) -> Option<i64> {
    match value {
        Json::Int(n) => Some(*n),
        // Python の isinstance(True, int) は True で int(True) == 1。
        Json::Bool(b) => Some(*b as i64),
        // 文字列は isdigit() のときだけ int 化される（"-4" は不可）。
        Json::Str(text) if !text.is_empty() && text.chars().all(|c| c.is_ascii_digit()) => {
            text.parse::<i64>().ok()
        }
        _ => None,
    }
}

/// ユーザー1人分の生エントリを掃除する（Python 版 _for_user）。
/// エントリが dict でなければ空。recent が文字列の場合は Python 版が
/// 文字列を反復して1文字ずつ拾うため、その挙動も再現する。
/// counts が真値でない値（None/空）の場合は空として扱う。
pub fn clean_user_entry(entry: Option<&Json>) -> UserUsage {
    let Some(Json::Object(_)) = entry else {
        return UserUsage::default();
    };
    let entry = entry.unwrap();
    let recent: Vec<String> = match entry.get("recent") {
        Some(Json::Array(items)) => items
            .iter()
            .filter_map(|item| match item {
                Json::Str(text) => Some(text.clone()),
                _ => None,
            })
            .collect(),
        Some(Json::Str(text)) => text.chars().map(|c| c.to_string()).collect(),
        _ => Vec::new(),
    };
    let mut counts: Vec<(String, i64)> = Vec::new();
    if let Some(Json::Object(pairs)) = entry.get("counts") {
        for (key, value) in pairs {
            if let Some(count) = json_int(value) {
                counts.push((key.clone(), count));
            }
        }
    }
    UserUsage { recent, counts }
}

/// ストア全体（ギルド分）の生データからユーザー分を引く。
/// 全体が dict でなければ空（Python 版 _all / _for_user）。
pub fn user_usage(data: &Json, user_id: i64) -> UserUsage {
    let key = user_id.to_string();
    clean_user_entry(data.get(&key))
}

/// 利用を1回分記録した後のストア全体を返す（Python 版 record の
/// 計算部）。レジストリに無い action id は保持しないため None
/// （＝保存しない）。is_registered はレジストリ引きの結果。
pub fn apply_record(
    data: &Json,
    user_id: i64,
    action_id: &str,
    is_registered: bool,
) -> Option<Json> {
    if !is_registered {
        return None;
    }
    let mut entry = user_usage(data, user_id);
    let mut recent: Vec<String> = entry
        .recent
        .iter()
        .filter(|id| id.as_str() != action_id)
        .cloned()
        .collect();
    recent.insert(0, action_id.to_string());
    recent.truncate(MAX_RECENT);
    entry.recent = recent;
    match entry.counts.iter_mut().find(|(id, _)| id == action_id) {
        Some((_, count)) => *count += 1,
        None => entry.counts.push((action_id.to_string(), 1)),
    }
    let entry_json = Json::Object(vec![
        (
            "recent".to_string(),
            Json::Array(
                entry
                    .recent
                    .iter()
                    .map(|id| Json::Str(id.clone()))
                    .collect(),
            ),
        ),
        (
            "counts".to_string(),
            Json::Object(
                entry
                    .counts
                    .iter()
                    .map(|(id, count)| (id.clone(), Json::Int(*count)))
                    .collect(),
            ),
        ),
    ]);
    let mut pairs: Vec<(String, Json)> = match data {
        Json::Object(pairs) => pairs.clone(),
        _ => Vec::new(),
    };
    let key = user_id.to_string();
    match pairs.iter_mut().find(|(k, _)| k == &key) {
        Some((_, slot)) => *slot = entry_json,
        None => pairs.push((key, entry_json)),
    }
    Some(Json::Object(pairs))
}

/// 最近使った action id を新しい順（重複なし・最大10件）で返す
/// （Python 版 recent_for）。
pub fn recent_for(data: &Json, user_id: i64) -> Vec<String> {
    user_usage(data, user_id)
        .recent
        .into_iter()
        .take(MAX_RECENT)
        .collect()
}

/// (action id, 利用回数) を回数の多い順に返す（Python 版
/// frequent_for。同数は id 順で安定させる）。
pub fn frequent_for(data: &Json, user_id: i64) -> Vec<(String, i64)> {
    let mut counts = user_usage(data, user_id).counts;
    counts.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    counts
}

/// パネルの「よく使う／最近」用に、そのルートの ActionSpec を並べて
/// 返す（Python 版 history_panel_specs）。対象は surfaces に "panel"
/// を含むアクションだけ。よく使う上位を先に並べ、残りを最近順で
/// 補い、最大 limit 件にする。
pub fn history_panel_specs(
    data: &Json,
    user_id: i64,
    root: &str,
    limit: usize,
    specs: &[ActionSpec],
) -> Vec<ActionSpec> {
    let frequent = frequent_for(data, user_id);
    let recent = recent_for(data, user_id);
    let lookup = |action_id: &str| specs.iter().find(|spec| spec.id == action_id);
    let mut ordered: Vec<ActionSpec> = Vec::new();
    let push_if_allowed = |action_id: &str, ordered: &mut Vec<ActionSpec>| {
        if ordered.iter().any(|spec| spec.id == action_id) {
            return;
        }
        if let Some(spec) = lookup(action_id) {
            if spec.root == root && spec.has_surface("panel") {
                ordered.push(spec.clone());
            }
        }
    };
    for (action_id, _) in &frequent {
        push_if_allowed(action_id, &mut ordered);
    }
    for action_id in &recent {
        push_if_allowed(action_id, &mut ordered);
    }
    ordered.into_iter().take(limit).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Object(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    fn s(text: &str) -> Json {
        Json::Str(text.to_string())
    }

    #[test]
    fn clean_user_entry_matches_python() {
        // オラクル（原本実行）で採取した掃除ケース。
        let data = obj(vec![
            (
                "123",
                obj(vec![
                    (
                        "recent",
                        Json::Array(vec![s("a:b"), Json::Int(5), s("c:d"), Json::Null]),
                    ),
                    (
                        "counts",
                        obj(vec![
                            ("a:b", Json::Int(3)),
                            ("c:d", s("7")),
                            ("e:f", Json::Float(2.5)),
                            ("g:h", Json::Bool(true)),
                            ("i:j", s("-4")),
                            ("k:l", s("x")),
                        ]),
                    ),
                ]),
            ),
            ("999", s("junk")),
            ("555", obj(vec![("recent", s("notalist"))])),
        ]);
        let usage = user_usage(&data, 123);
        assert_eq!(usage.recent, vec!["a:b".to_string(), "c:d".to_string()]);
        assert_eq!(
            usage.counts,
            vec![
                ("a:b".to_string(), 3),
                ("c:d".to_string(), 7),
                ("g:h".to_string(), 1), // bool は int として 1
            ]
        );
        // dict でないエントリ・未登録ユーザーは空。
        assert_eq!(user_usage(&data, 999), UserUsage::default());
        assert_eq!(user_usage(&data, 777), UserUsage::default());
        // recent が文字列なら1文字ずつ（Python 版の反復の癖）。
        assert_eq!(
            user_usage(&data, 555).recent,
            vec!["n", "o", "t", "a", "l", "i", "s", "t"]
                .into_iter()
                .map(str::to_string)
                .collect::<Vec<_>>()
        );
    }

    #[test]
    fn frequent_sort_matches_python() {
        // オラクル: 回数降順、同数は id 順。
        let data = obj(vec![(
            "1",
            obj(vec![(
                "counts",
                obj(vec![
                    ("b", Json::Int(2)),
                    ("a", Json::Int(2)),
                    ("c", Json::Int(5)),
                ]),
            )]),
        )]);
        assert_eq!(
            frequent_for(&data, 1),
            vec![
                ("c".to_string(), 5),
                ("a".to_string(), 2),
                ("b".to_string(), 2),
            ]
        );
    }

    #[test]
    fn record_moves_to_front_and_counts() {
        let data = obj(vec![(
            "1",
            obj(vec![
                ("recent", Json::Array(vec![s("x"), s("a"), s("y")])),
                ("counts", obj(vec![("a", Json::Int(2))])),
            ]),
        )]);
        // 未登録 id は記録しない。
        assert_eq!(apply_record(&data, 1, "a", false), None);
        let updated = apply_record(&data, 1, "a", true).unwrap();
        let usage = user_usage(&updated, 1);
        assert_eq!(
            usage.recent,
            vec!["a".to_string(), "x".to_string(), "y".to_string()]
        );
        assert_eq!(usage.counts, vec![("a".to_string(), 3)]);
        // 新規ユーザーはエントリが作られる。
        let updated = apply_record(&data, 2, "z", true).unwrap();
        assert_eq!(user_usage(&updated, 2).recent, vec!["z".to_string()]);
        // recent は10件で切れる。
        let many: Vec<Json> = (0..12).map(|i| s(&format!("id{i}"))).collect();
        let data = obj(vec![("1", obj(vec![("recent", Json::Array(many))]))]);
        let updated = apply_record(&data, 1, "new", true).unwrap();
        assert_eq!(user_usage(&updated, 1).recent.len(), MAX_RECENT);
        assert_eq!(recent_for(&updated, 1)[0], "new");
    }

    fn spec(id: &str, _root: &str, surfaces: &[&str]) -> ActionSpec {
        let (r, v) = id.split_once(':').unwrap();
        ActionSpec {
            id: id.to_string(),
            root: r.to_string(),
            value: v.to_string(),
            label: id.to_string(),
            genre: String::new(),
            genre_label: String::new(),
            description: String::new(),
            keywords: Vec::new(),
            params: Vec::new(),
            permission: None,
            risk: "safe".to_string(),
            surfaces: surfaces.iter().map(|s| s.to_string()).collect(),
        }
    }

    #[test]
    fn history_panel_specs_order_and_filter() {
        let specs = vec![
            spec("general:a", "general", &["panel"]),
            spec("general:b", "general", &["panel"]),
            spec("general:c", "general", &["palette"]), // panel を含まない
            spec("game:d", "game", &["panel"]),         // ルート違い
        ];
        let data = obj(vec![(
            "1",
            obj(vec![
                (
                    "recent",
                    Json::Array(vec![
                        s("general:b"),
                        s("general:a"),
                        s("general:c"),
                        s("game:d"),
                    ]),
                ),
                (
                    "counts",
                    obj(vec![
                        ("general:a", Json::Int(9)),
                        ("general:b", Json::Int(1)),
                    ]),
                ),
            ]),
        )]);
        let result = history_panel_specs(&data, 1, "general", 10, &specs);
        // frequent（a が回数上位）→ recent（b）の順で、panel かつ同ルートのみ。
        assert_eq!(
            result.iter().map(|sp| sp.id.as_str()).collect::<Vec<_>>(),
            vec!["general:a", "general:b"]
        );
        // limit で切れる。
        assert_eq!(history_panel_specs(&data, 1, "general", 1, &specs).len(), 1);
        // 履歴が空なら空。
        assert!(history_panel_specs(&obj(vec![]), 9, "general", 10, &specs).is_empty());
    }
}
