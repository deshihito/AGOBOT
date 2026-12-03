//! 元: core/general/ai/cog.py の純粋関数部
//!
//! 保存済みモデル設定の解決と、履歴読み込み判定（モデル応答のパース）。
//! Discord のコマンド実行は対象外。

use super::{deepai_code, parse_json_str, provider_router, py_int, Json};

/// 履歴自動読み込みの既定件数。
pub const HISTORY_AUTO_DEFAULT: i64 = 10;
/// 履歴自動読み込みの上限件数。
pub const HISTORY_AUTO_MAX: i64 = 50;
/// 履歴判定モデルのタイムアウト秒。
pub const HISTORY_JUDGE_TIMEOUT: i64 = 30;

/// 履歴判定モデルへ渡す指示文。
pub const HISTORY_JUDGE_PROMPT: &str = "あなたはDiscord Botの前処理です。ユーザーの依頼に答えるために、このチャンネルの直近の会話履歴が必要かだけを判定してください。\n必要な例: 「さっきの」「これ」「上の」「この会話」「要約して」「続き」「他の人の発言への返答」など、依頼文だけでは内容が特定できない場合。\n不要な例: 一般知識の質問、依頼文だけで完結する翻訳・計算・文章作成など。\n出力は次の形式のJSONのみ（説明文やコードフェンスは付けない）: {\"history\": true, \"count\": 5〜50の整数} または {\"history\": false}";

/// 保存済みモデル設定を解決する。
/// 接頭辞付きと自動切替 (ai/auto) はそのまま使う。接頭辞なしの値は
/// 旧プロバイダーのモデル ID なので、DeepAI Code の既定モデルへ倒す。
pub fn resolve_preferred(saved: Option<&str>, env: super::Env<'_>) -> String {
    let preferred = saved.unwrap_or("").trim();
    if preferred.is_empty() {
        return deepai_code::default_prefixed_model(env);
    }
    if preferred == provider_router::AUTO_MODEL || preferred.contains("::") {
        return preferred.to_string();
    }
    deepai_code::default_prefixed_model(env)
}

/// テキスト中の最初の完結した {...} を JSON として読む。読めなければ None。
/// 波括弧の対応を数えて切り出す（文字列内の波括弧は数えない）。
pub fn first_json_object(text: &str) -> Option<Json> {
    let bytes = text.as_bytes();
    let mut start = text.find('{')?;
    loop {
        let mut depth: i64 = 0;
        let mut in_string = false;
        let mut escaped = false;
        let mut end: Option<usize> = None;
        let mut index = start;
        while index < bytes.len() {
            let char_byte = bytes[index];
            if in_string {
                if escaped {
                    escaped = false;
                } else if char_byte == b'\\' {
                    escaped = true;
                } else if char_byte == b'"' {
                    in_string = false;
                }
                index += 1;
                continue;
            }
            match char_byte {
                b'"' => in_string = true,
                b'{' => depth += 1,
                b'}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = Some(index);
                        break;
                    }
                }
                _ => {}
            }
            index += 1;
        }
        let end = end?;
        match parse_json_str(&text[start..=end]) {
            Some(value) => {
                return if value.as_obj().is_some() {
                    Some(value)
                } else {
                    None
                };
            }
            None => {
                start = text[start + 1..].find('{').map(|i| start + 1 + i)?;
            }
        }
    }
}

/// JSONの真偽値に加え、"true" のような文字列表記も受理する。
pub fn as_bool(value: Option<&Json>) -> Option<bool> {
    match value {
        Some(Json::Bool(b)) => Some(*b),
        Some(Json::Str(s)) => {
            let lowered = s.trim().to_lowercase();
            match lowered.as_str() {
                "true" | "yes" | "on" | "1" => Some(true),
                "false" | "no" | "off" | "0" => Some(false),
                _ => None,
            }
        }
        Some(Json::Int(n)) => Some(*n != 0),
        Some(Json::Num(n)) => Some(*n != 0.0),
        _ => None,
    }
}

/// `"history": true` 系の正規表現救済パターンに一致するか。
/// 原本: `"history"\s*:\s*(?:"true"|true|1)(?![\w.])`（大文字小文字を区別しない）。
fn history_true_re(text: &str) -> bool {
    let lowered = text.to_lowercase();
    let needle = "\"history\"";
    let mut search_from = 0;
    while let Some(found) = lowered[search_from..].find(needle) {
        let pos = search_from + found + needle.len();
        let rest = &lowered[pos..];
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix(':') else {
            search_from = pos;
            continue;
        };
        let rest = rest.trim_start();
        for candidate in ["\"true\"", "true", "1"] {
            if let Some(after) = rest.strip_prefix(candidate) {
                let next_ok = after
                    .chars()
                    .next()
                    .map(|c| !(c.is_alphanumeric() || c == '_' || c == '.'))
                    .unwrap_or(true);
                if next_ok {
                    return true;
                }
            }
        }
        search_from = pos;
    }
    false
}

/// `"count": 123` 系の正規表現救済パターンから件数を取り出す。
/// 原本: `"count"\s*:\s*"?(\d{1,3})`（大文字小文字を区別しない）。
fn history_count_re(text: &str) -> Option<i64> {
    let lowered = text.to_lowercase();
    let needle = "\"count\"";
    let mut search_from = 0;
    while let Some(found) = lowered[search_from..].find(needle) {
        let pos = search_from + found + needle.len();
        let rest = &lowered[pos..];
        let rest = rest.trim_start();
        let Some(rest) = rest.strip_prefix(':') else {
            search_from = pos;
            continue;
        };
        let rest = rest.trim_start();
        let rest = rest.strip_prefix('"').unwrap_or(rest);
        let digits: String = rest
            .chars()
            .take_while(|c| c.is_ascii_digit())
            .take(3)
            .collect();
        if !digits.is_empty() {
            return digits.parse::<i64>().ok();
        }
        search_from = pos;
    }
    None
}

/// 判定モデルの散文フォールバック（否定）。
/// 原本: `不要|必要ありません|必要ない|必要ではあり?ません|いりません`。
fn judge_negative_re(text: &str) -> bool {
    if text.contains("不要")
        || text.contains("必要ありません")
        || text.contains("必要ない")
        || text.contains("いりません")
    {
        return true;
    }
    // 必要では + あ + り? + ません
    let mut from = 0;
    while let Some(found) = text[from..].find("必要ではあ") {
        let after = &text[from + found + "必要ではあ".len()..];
        let after = after.strip_prefix('り').unwrap_or(after);
        if after.starts_with("ません") {
            return true;
        }
        from += found + 1;
    }
    false
}

/// 履歴が必要な依頼に典型的な言い回し（モデル判定を待たずに即決する経路）。
pub fn history_hint_matches(prompt: &str) -> bool {
    const HINTS: [&str; 13] = [
        "さっき",
        "先ほど",
        "この会話",
        "このチャンネル",
        "会話履歴",
        "チャット履歴",
        "続き",
        "要約",
        "まとめ",
        "振り返",
        "これまでの",
        "今までの",
        "他の人の発言",
    ];
    HINTS.iter().any(|hint| prompt.contains(hint))
}

fn count_value_to_int(value: Option<&Json>) -> i64 {
    match value {
        Some(v) => py_int(v).unwrap_or(HISTORY_AUTO_DEFAULT),
        None => HISTORY_AUTO_DEFAULT,
    }
}

/// 判定JSONから読み込み件数を返す。不要・解析失敗は0。
/// 厳密なパースに失敗したらキーと値だけを正規表現相当で救済する。
pub fn parse_history_decision(text: &str) -> i64 {
    let raw = text;
    let data = first_json_object(raw);
    let count_value: Option<i64>;
    if let Some(data) = &data {
        if as_bool(data.get("history")) != Some(true) {
            return 0;
        }
        count_value = Some(count_value_to_int(data.get("count")));
    } else if history_true_re(raw) {
        count_value = Some(history_count_re(raw).unwrap_or(HISTORY_AUTO_DEFAULT));
    } else if judge_negative_re(raw) {
        return 0;
    } else if raw.contains("必要") {
        count_value = Some(HISTORY_AUTO_DEFAULT);
    } else {
        return 0;
    }
    let count = count_value.unwrap_or(HISTORY_AUTO_DEFAULT);
    count.clamp(1, HISTORY_AUTO_MAX)
}

#[cfg(test)]
mod tests {
    use super::super::parse_json_str;
    use super::*;
    use std::collections::HashMap;

    fn env_from(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let map: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| (k.to_string(), v.to_string()))
            .collect();
        move |key: &str| map.get(key).cloned()
    }

    #[test]
    fn resolve_preferred_matches_python() {
        // オラクル: resolve_preferred
        let env = env_from(&[]);
        assert_eq!(resolve_preferred(None, &env), "deepaicode::muse-ember");
        assert_eq!(resolve_preferred(Some(""), &env), "deepaicode::muse-ember");
        assert_eq!(resolve_preferred(Some("ai/auto"), &env), "ai/auto");
        assert_eq!(resolve_preferred(Some("kiosapi::m1"), &env), "kiosapi::m1");
        assert_eq!(
            resolve_preferred(Some("some-model"), &env),
            "deepaicode::muse-ember"
        );
        assert_eq!(
            resolve_preferred(Some(" deepaicode::y "), &env),
            "deepaicode::y"
        );
    }

    #[test]
    fn history_decision_matches_python() {
        // オラクル: history_decision の全ケース
        let cases: Vec<(&str, i64)> = vec![
            (r#"{"history": true, "count": 20}"#, 20),
            (r#"{"history": false}"#, 0),
            (r#"{"history": "true", "count": 3}"#, 3),
            (r#"{"history": true}"#, 10),
            (r#"{"history": true, "count": 999}"#, 50),
            (r#"{"history": true, "count": 0}"#, 1),
            ("前置き {\"history\": true, \"count\": 7} 後続の文章", 7),
            ("履歴は不要です", 0),
            ("履歴が必要です", 10),
            ("わかりません", 0),
            (r#"{"history": 1, "count": "15"}"#, 15),
            (r#"{"count": 5}"#, 0),
            ("history\": true, \"count\": 12", 0),
            (r#"{"history": true, "count": "abc"}"#, 10),
            (r#"{"history": true, "count": 5.9}"#, 5),
            ("", 0),
            (r#"{"history": "yes"}"#, 10),
        ];
        for (input, expected) in cases {
            assert_eq!(parse_history_decision(input), expected, "input: {input}");
        }
        assert_eq!(HISTORY_AUTO_DEFAULT, 10);
        assert_eq!(HISTORY_AUTO_MAX, 50);
    }

    #[test]
    fn first_json_object_matches_python() {
        // オラクル: first_json_object
        let value = first_json_object(r#"{"a": "} {"}"#).unwrap();
        assert_eq!(value.get("a").unwrap().as_str(), Some("} {"));
        let value = first_json_object("x {bad} {\"history\": false}").unwrap();
        assert_eq!(value.get("history"), Some(&Json::Bool(false)));
        assert_eq!(first_json_object("no json"), None);
        assert_eq!(first_json_object("[1, 2]"), None);
        let value = first_json_object("{\"a\": {\"b\": 1}} tail").unwrap();
        assert_eq!(value.get("a").and_then(|a| a.get("b")), Some(&Json::Int(1)));
        // parse_json_str 経由でも同じ形になることの確認
        assert!(parse_json_str(r#"{"a": 1}"#).is_some());
    }

    #[test]
    fn as_bool_matches_python() {
        // オラクル: as_bool
        assert_eq!(as_bool(Some(&Json::Bool(true))), Some(true));
        assert_eq!(as_bool(Some(&Json::Str("YES".into()))), Some(true));
        assert_eq!(as_bool(Some(&Json::Str(" off ".into()))), Some(false));
        assert_eq!(as_bool(Some(&Json::Int(0))), Some(false));
        assert_eq!(as_bool(Some(&Json::Int(2))), Some(true));
        assert_eq!(as_bool(None), None);
        assert_eq!(as_bool(Some(&Json::Str("maybe".into()))), None);
        assert_eq!(as_bool(Some(&Json::Num(0.0))), Some(false));
    }

    #[test]
    fn history_hint_matches_python() {
        // オラクル: history_hint
        assert!(history_hint_matches("さっきの話だけど"));
        assert!(history_hint_matches("続きを教えて"));
        assert!(!history_hint_matches("今日の天気は？"));
        assert!(history_hint_matches("まとめてください"));
    }
}
