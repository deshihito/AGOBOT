//! カスタム返信の純粋ロジック。
//! 元: core/support/server_assist/features/customreplies.py
//!
//! 返信ルールの正規化（重複トリガーの排除）、トリガーのマッチ判定、
//! 選択記法つき返信文の候補抽出を移植する。実送信・リアクション付与・
//! ロール付与、設定の実保存は対象外。
//!
//! Python 版との差分:
//! - ID は Python 版が uuid を内部生成するため、呼び出し側が生成した
//!   ID を `generated_id` として渡す（既存 ID が falsy のときだけ使う）。
//! - `_trigger_key` の casefold は to_lowercase で近似する
//!   （ß→ss 等の casefold 固有の変換は行わない）。
//! - `choose_response` の乱数選択は、候補のインデックスを決める関数を
//!   注入する形にした。行分割は `\n` のみ（Python の splitlines は
//!   `\r` 等でも割るが、候補抽出の結果は通常の入力では一致する）。

use super::{py_str, setting_bool, truncate_chars, Json};

pub const KEY: &str = "customreplies";
pub const LABEL: &str = "カスタム返信";
pub const DESCRIPTION: &str = "言葉に反応して、Botが返信・リアクション・ロール付与をします。";
pub const ORDER: u32 = 140;

pub const MAX_REPLIES: usize = 25;
pub const COOLDOWN_SECONDS: f64 = 3.0;
/// 部分一致トリガーとして有効な最短の長さ（正規化後）。
pub const MIN_CONTAINS_TRIGGER_LENGTH: usize = 2;

/// マッチ方式。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchMode {
    Exact,
    Contains,
}

/// 正規化済みの返信ルール（`_normalize` の結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomReply {
    pub id: String,
    pub trigger: String,
    pub response: String,
    pub role_id: Option<i64>,
    pub mode: MatchMode,
    pub reaction: Option<String>,
}

/// `_normalize`: 1件の返信ルールを正規化する。
/// trigger / response が空なら None。trigger は100文字、response は
/// 1500文字、reaction は32文字まで。
pub fn normalize_reply(raw: &Json, generated_id: &str) -> Option<CustomReply> {
    if !matches!(raw, Json::Obj(_)) {
        return None;
    }
    let text_of = |key: &str| -> String {
        match raw.get(key) {
            Some(v) if v.truthy() => py_str(v),
            _ => String::new(),
        }
    };
    let trigger = text_of("trigger").trim().to_string();
    let response = text_of("response").trim().to_string();
    if trigger.is_empty() || response.is_empty() {
        return None;
    }
    let id = match raw.get("id") {
        Some(v) if v.truthy() => py_str(v),
        _ => generated_id.to_string(),
    };
    let reaction = truncate_chars(text_of("reaction").trim(), 32);
    Some(CustomReply {
        id,
        trigger: truncate_chars(&trigger, 100),
        response: truncate_chars(&response, 1500),
        role_id: raw.get("role_id").and_then(|v| v.as_int()),
        mode: if raw.get("match").and_then(|v| v.as_str()) == Some("contains") {
            MatchMode::Contains
        } else {
            MatchMode::Exact
        },
        reaction: if reaction.is_empty() {
            None
        } else {
            Some(reaction)
        },
    })
}

/// `_trigger_key`: 空白を畳んで小文字化した比較キー。
pub fn trigger_key(value: &str) -> String {
    value
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// カスタム返信の設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CustomRepliesSettings {
    pub enabled: bool,
    pub replies: Vec<CustomReply>,
    pub min_role_id: Option<i64>,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// 同じ (トリガー, マッチ方式) の重複は最初の1件だけを有効にし、
/// 最大25件まで。`id_gen` は ID を持たないルールへの採番用。
pub fn settings(raw: &Json, id_gen: &mut dyn FnMut() -> String) -> CustomRepliesSettings {
    let mut replies: Vec<CustomReply> = Vec::new();
    let mut seen: Vec<(String, MatchMode)> = Vec::new();
    if let Some(Json::Arr(items)) = raw.get("replies") {
        for item in items {
            let generated = id_gen();
            let normalized = match normalize_reply(item, &generated) {
                Some(r) => r,
                None => continue,
            };
            let key = (trigger_key(&normalized.trigger), normalized.mode);
            if seen.contains(&key) {
                continue;
            }
            seen.push(key);
            replies.push(normalized);
        }
    }
    replies.truncate(MAX_REPLIES);
    CustomRepliesSettings {
        enabled: setting_bool(raw, "enabled"),
        replies,
        min_role_id: raw.get("min_role_id").and_then(|v| v.as_int()),
    }
}

/// `match_reply`: 発言にマッチするルールを探す。
/// 完全一致を先に評価し、無ければ部分一致（長いトリガー優先）。
/// 部分一致は正規化後2文字未満のトリガーを対象にしない。
pub fn match_reply<'a>(replies: &'a [CustomReply], content: &str) -> Option<&'a CustomReply> {
    let text = trigger_key(content);
    if text.is_empty() {
        return None;
    }
    for reply in replies {
        if reply.mode == MatchMode::Exact && trigger_key(&reply.trigger) == text {
            return Some(reply);
        }
    }
    let mut best: Option<&CustomReply> = None;
    let mut best_len = 0;
    for reply in replies {
        if reply.mode != MatchMode::Contains {
            continue;
        }
        let key = trigger_key(&reply.trigger);
        let key_len = key.chars().count();
        if key_len >= MIN_CONTAINS_TRIGGER_LENGTH
            && text.contains(&key)
            && (best.is_none() || key_len > best_len)
        {
            best = Some(reply);
            best_len = key_len;
        }
    }
    best
}

/// `choose_response` の候補抽出: `:` で始まる行がある場合だけ候補を返す。
/// 候補は各行（先頭の `:` は除く）で、空行は含めない。
/// 記法が無ければ None（全文がそのまま返信になる）。
pub fn response_candidates(response: &str) -> Option<Vec<String>> {
    let lines: Vec<&str> = response.split('\n').collect();
    if !lines.iter().any(|line| line.starts_with(':')) {
        return None;
    }
    let candidates: Vec<String> = lines
        .iter()
        .filter(|line| line.starts_with(':') || !line.trim().is_empty())
        .map(|line| line.strip_prefix(':').unwrap_or(line).to_string())
        .collect();
    Some(candidates)
}

/// `choose_response`: 選択記法がある返信から候補を1つ選ぶ。
/// `pick` は候補数を受けて選ぶインデックスを返す。
pub fn choose_response(response: &str, pick: &mut dyn FnMut(usize) -> usize) -> String {
    match response_candidates(response) {
        None => response.to_string(),
        Some(candidates) => {
            if candidates.is_empty() {
                response.to_string()
            } else {
                let index = pick(candidates.len()) % candidates.len();
                candidates[index].clone()
            }
        }
    }
}

/// `_has_min_role`: 最小ロール条件を満たすか（管理者は常時可）。
pub fn has_min_role(
    administrator: bool,
    manage_guild: bool,
    author_role_ids: &[i64],
    min_role_id: i64,
) -> bool {
    if administrator || manage_guild {
        return true;
    }
    author_role_ids.contains(&min_role_id)
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    fn reply(trigger: &str, response: &str, mode: MatchMode) -> CustomReply {
        CustomReply {
            id: "x".into(),
            trigger: trigger.into(),
            response: response.into(),
            role_id: None,
            mode,
            reaction: None,
        }
    }

    #[test]
    fn settings_matches_oracle() {
        let raw = obj(vec![
            ("enabled", Json::Bool(true)),
            ("min_role_id", Json::Int(55)),
            (
                "replies",
                Json::Arr(vec![
                    obj(vec![
                        ("id", Json::Str("a1".into())),
                        ("trigger", Json::Str(" hello ".into())),
                        ("response", Json::Str("hi!".into())),
                        ("match", Json::Str("exact".into())),
                    ]),
                    obj(vec![
                        ("trigger", Json::Str("hello".into())),
                        ("response", Json::Str("dup exact".into())),
                        ("match", Json::Str("exact".into())),
                    ]),
                    obj(vec![
                        ("trigger", Json::Str("hello".into())),
                        ("response", Json::Str("contains one".into())),
                        ("match", Json::Str("contains".into())),
                    ]),
                    obj(vec![
                        ("trigger", Json::Str("".into())),
                        ("response", Json::Str("x".into())),
                    ]),
                    obj(vec![("trigger", Json::Str("x".into()))]),
                    Json::Str("notdict".into()),
                    obj(vec![
                        ("id", Json::Int(7)),
                        ("trigger", Json::Str("word".into())),
                        ("response", Json::Str("resp".into())),
                        ("role_id", Json::Int(9)),
                        ("reaction", Json::Str("👍".into())),
                        ("match", Json::Str("weird".into())),
                    ]),
                    obj(vec![
                        ("trigger", Json::Str(format!("long {}", "x".repeat(200)))),
                        ("response", Json::Str("y".repeat(2000))),
                    ]),
                ]),
            ),
        ]);
        let mut counter = 0;
        let mut gen = move || {
            counter += 1;
            format!("gen{}", counter)
        };
        let s = settings(&raw, &mut gen);
        assert!(s.enabled);
        assert_eq!(s.min_role_id, Some(55));
        assert_eq!(s.replies.len(), 4);
        assert_eq!(s.replies[0].id, "a1");
        assert_eq!(s.replies[0].trigger, "hello");
        // 重複した exact は落ち、contains は共存できる
        assert_eq!(s.replies[1].response, "contains one");
        assert_eq!(s.replies[1].mode, MatchMode::Contains);
        assert_eq!(s.replies[1].id, "gen3");
        // 数値 ID は文字列化、未知の match は exact
        assert_eq!(s.replies[2].id, "7");
        assert_eq!(s.replies[2].role_id, Some(9));
        assert_eq!(s.replies[2].reaction.as_deref(), Some("👍"));
        assert_eq!(s.replies[2].mode, MatchMode::Exact);
        // 長さ制限
        assert_eq!(s.replies[3].trigger.chars().count(), 100);
        assert_eq!(s.replies[3].response.chars().count(), 1500);
    }

    #[test]
    fn match_reply_matches_oracle() {
        let replies = vec![
            reply("hello", "exact!", MatchMode::Exact),
            reply("hell", "contains short", MatchMode::Contains),
            reply("hello world", "contains long", MatchMode::Contains),
            reply("x", "one char contains", MatchMode::Contains),
        ];
        assert_eq!(
            match_reply(&replies, "  Hello ").map(|r| r.response.as_str()),
            Some("exact!")
        );
        assert_eq!(
            match_reply(&replies, "say hello world please").map(|r| r.response.as_str()),
            Some("contains long")
        );
        assert_eq!(
            match_reply(&replies, "hell yeah").map(|r| r.response.as_str()),
            Some("contains short")
        );
        assert_eq!(match_reply(&replies, "x ray"), None);
        assert_eq!(match_reply(&replies, "unrelated"), None);
        assert_eq!(match_reply(&replies, "   "), None);
        assert_eq!(trigger_key("  HeLLo \t World\n"), "hello world");
    }

    #[test]
    fn choose_response_candidates() {
        assert_eq!(response_candidates("line1\nline2"), None);
        assert_eq!(
            response_candidates(":a\n:b\nplain"),
            Some(vec!["a".to_string(), "b".to_string(), "plain".to_string()])
        );
        assert_eq!(response_candidates(":only"), Some(vec!["only".to_string()]));
        // 空行は候補に入らない
        assert_eq!(
            response_candidates(":a\n\n:b"),
            Some(vec!["a".to_string(), "b".to_string()])
        );
        assert_eq!(choose_response("line1\nline2", &mut |_| 0), "line1\nline2");
        assert_eq!(choose_response(":a\n:b\nplain", &mut |_| 1), "b");
        assert_eq!(choose_response(":a\n:b\nplain", &mut |_| 5), "plain");
    }

    #[test]
    fn has_min_role_rules() {
        assert!(has_min_role(true, false, &[], 5));
        assert!(has_min_role(false, true, &[], 5));
        assert!(has_min_role(false, false, &[1, 5], 5));
        assert!(!has_min_role(false, false, &[1], 5));
    }
}
