//! 元: core/general/ai/ai_web_search.py
//!
//! DeepAI Code の tool calling と Web 検索 RAG を接続する処理のうち、
//! ツール定義・応答本文の取り出し・ツール引数の解釈という純粋部分。
//! モデル呼び出しと検索実行のループは配線側。

use super::{obj, parse_json_str, py_int, py_str, py_str_or_empty, Json};

/// web_search ツールの定義（モデルへ渡す JSON）。
pub fn web_search_tool() -> Json {
    obj(vec![(
        "type",
        Json::Str("function".into()),
    ), (
        "function",
        obj(vec![
            ("name", Json::Str("web_search".into())),
            (
                "description",
                Json::Str(
                    "最新情報、時事情報、変化する仕様、外部ページの内容が必要な場合にWeb検索する。検索結果のURLを最終回答の根拠として示す。"
                        .into(),
                ),
            ),
            (
                "parameters",
                obj(vec![
                    ("type", Json::Str("object".into())),
                    (
                        "properties",
                        obj(vec![
                            (
                                "query",
                                obj(vec![
                                    ("type", Json::Str("string".into())),
                                    (
                                        "description",
                                        Json::Str("検索エンジンに渡す具体的な検索語".into()),
                                    ),
                                ]),
                            ),
                            (
                                "max_results",
                                obj(vec![
                                    ("type", Json::Str("integer".into())),
                                    ("minimum", Json::Int(1)),
                                    ("maximum", Json::Int(5)),
                                    ("default", Json::Int(3)),
                                ]),
                            ),
                        ]),
                    ),
                    (
                        "required",
                        Json::Arr(vec![Json::Str("query".into())]),
                    ),
                    ("additionalProperties", Json::Bool(false)),
                ]),
            ),
        ]),
    )])
}

/// 応答メッセージから本文を取り出す（list 形式は text 系パートを改行で連結）。
pub fn message_content(message: &Json) -> String {
    match message.get("content") {
        Some(Json::Arr(parts)) => parts
            .iter()
            .filter_map(|part| {
                part.as_obj()?;
                let kind = part.get("type").and_then(|t| t.as_str()).unwrap_or("");
                if kind == "text" || kind == "output_text" {
                    Some(part.get("text").map(py_str).unwrap_or_default())
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        Some(other) => py_str_or_empty(Some(other)).trim().to_string(),
        None => String::new(),
    }
}

/// ツール呼び出しの引数 JSON を (query, max_results) に解釈する。
/// 解釈できない場合は原本の「検索引数が不正です」系の理由を Err で返す。
pub fn parse_tool_arguments(arguments: &str) -> Result<(String, i64), String> {
    let parsed = parse_json_str(arguments)
        .ok_or_else(|| "検索引数が不正です: JSONとして読み取れません".to_string())?;
    let query = py_str_or_empty(parsed.get("query")).trim().to_string();
    let max_results = match parsed.get("max_results") {
        None => 3,
        Some(value) => py_int(value)
            .ok_or_else(|| "検索引数が不正です: max_results が整数ではありません".to_string())?,
    };
    Ok((query, max_results))
}

/// 最終回答の再構成に使う system 文（検索完了後の通常回答要求）。
pub const FINAL_ANSWER_SYSTEM: &str = "検索処理は完了しています。検索結果を根拠として、必ず回答本文を日本語で生成してください。ツール呼び出しは追加せず、参照URLも含めてください。";

/// 最終回答の再構成に使う user 文の前置き。
pub fn final_answer_user_content(context: &str) -> String {
    format!("以下はWeb検索で取得した参考資料です。内容を根拠として回答してください。\n{context}")
}

#[cfg(test)]
mod tests {
    use super::super::parse_json_str;
    use super::*;

    #[test]
    fn tool_definition_shape() {
        let tool = web_search_tool();
        assert_eq!(tool.get("type").unwrap().as_str(), Some("function"));
        let function = tool.get("function").unwrap();
        assert_eq!(function.get("name").unwrap().as_str(), Some("web_search"));
        let params = function.get("parameters").unwrap();
        assert_eq!(params.get("additionalProperties"), Some(&Json::Bool(false)));
        let max_results = params
            .get("properties")
            .and_then(|p| p.get("max_results"))
            .unwrap();
        assert_eq!(max_results.get("default"), Some(&Json::Int(3)));
    }

    #[test]
    fn message_content_cases() {
        let message = parse_json_str(r#"{"content": " 本文 "}"#).unwrap();
        assert_eq!(message_content(&message), "本文");
        let message = parse_json_str(
            r#"{"content": [{"type": "text", "text": "a"}, {"type": "image", "text": "x"}, {"type": "output_text", "text": "b"}, {"type": "text"}]}"#,
        )
        .unwrap();
        assert_eq!(message_content(&message), "a\nb");
        // ↑ 原本は text キーの無いパートを "" として連結する（末尾の改行は strip で落ちる）
        let message = parse_json_str(r#"{}"#).unwrap();
        assert_eq!(message_content(&message), "");
    }

    #[test]
    fn parse_arguments_cases() {
        assert_eq!(
            parse_tool_arguments(r#"{"query": " 天気 ", "max_results": 5}"#).unwrap(),
            ("天気".to_string(), 5)
        );
        assert_eq!(
            parse_tool_arguments(r#"{"query": "q"}"#).unwrap(),
            ("q".to_string(), 3)
        );
        assert!(parse_tool_arguments("not json").is_err());
        assert!(parse_tool_arguments(r#"{"query": "q", "max_results": "x"}"#).is_err());
    }
}
