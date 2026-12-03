//! 元: core/general/ai/ai_omnirush.py
//!
//! OmniRush CLI 経路の純粋ロジック。許可モデル表・思考強度・CLI 引数の
//! 組み立て・タイムアウトの丸め。CLI の探索と実行は対象外。

use super::{env_or, parse_py_int, Env};

/// 既定の CLI 待機時間（秒）。
pub const DEFAULT_CLI_TIMEOUT_SECONDS: i64 = 300;
/// CLI 待機時間の下限（秒）。
pub const MIN_CLI_TIMEOUT_SECONDS: i64 = 30;
/// CLI 待機時間の上限（秒）。
pub const MAX_CLI_TIMEOUT_SECONDS: i64 = 600;
/// プロンプト文字数の上限。
pub const MAX_PROMPT_CHARS: usize = 32_000;

/// OmniRush公式CLIで案内されているモデルのみ。Astraは公式既定モデル。
pub const MODEL_CHOICES: [(&str, &str); 3] = [
    ("omnirush::gpt-6-astra", "OmniRush · GPT 6 Astra"),
    ("omnirush::gpt-6.1-sol", "OmniRush · GPT 6.1 Sol"),
    ("omnirush::gpt-6-sol", "OmniRush · GPT 6 Sol"),
];

/// 対応する思考強度の一覧。
pub const REASONING_EFFORTS: [&str; 6] = ["minimal", "low", "medium", "high", "xhigh", "max"];

const SYSTEM_INSTRUCTION: &str = "あなたはDiscord上の質問に答える日本語アシスタントです。簡潔かつ正確に回答してください。これは通常のチャットです。ファイルを読んだり変更したりせず、コマンドやツールを実行せず、質問文に直接回答してください。";

/// 保存形式 ID → CLI の `--model` 値。
/// 戻り値: None = 許可リストに無い / Some(None) = 公式既定モデル（引数なし） /
/// Some(Some(m)) = `--model m` を付ける。
pub fn cli_model(model_id: &str) -> Option<Option<&'static str>> {
    match model_id {
        "omnirush::gpt-6-astra" => Some(None),
        "omnirush::gpt-6.1-sol" => Some(Some("gpt-6.1-sol")),
        "omnirush::gpt-6-sol" => Some(Some("gpt-6-sol")),
        _ => None,
    }
}

/// モデル選択 UI 用の選択肢（CLI が使える場合のみ、判定は配線側）。
pub fn model_choices() -> Vec<(String, String)> {
    MODEL_CHOICES
        .iter()
        .map(|(id, name)| (id.to_string(), name.to_string()))
        .collect()
}

/// 許可モデルだけ思考強度の一覧を返す。
pub fn supports_reasoning_efforts(model_id: &str) -> Vec<&'static str> {
    if cli_model(model_id).is_some() {
        REASONING_EFFORTS.to_vec()
    } else {
        Vec::new()
    }
}

/// 表示名（`OmniRush · ` の後ろ）。不明な ID は "OmniRush"。
pub fn model_name(model_id: Option<&str>) -> String {
    let id = model_id.unwrap_or("");
    for (choice_id, name) in MODEL_CHOICES {
        if choice_id == id {
            return name.split(" · ").nth(1).unwrap_or(name).to_string();
        }
    }
    "OmniRush".to_string()
}

/// `.env` で指定されたCLI待機時間を安全な範囲へ丸める。
pub fn cli_timeout_seconds(env: Env<'_>) -> i64 {
    let raw = env_or(env, "OMNIRUSH_TIMEOUT_SECONDS");
    let configured = if raw.is_empty() {
        None
    } else {
        parse_py_int(&raw)
    };
    match configured {
        Some(value) => value.clamp(MIN_CLI_TIMEOUT_SECONDS, MAX_CLI_TIMEOUT_SECONDS),
        None => DEFAULT_CLI_TIMEOUT_SECONDS,
    }
}

/// プロンプトの検証（NUL を空白へ置換・空チェック・文字数上限）。
/// 原本の `chat` 冒頭の検証順（モデル許可→プロンプト）に従うため、
/// モデルチェックは `build_args` 側で行う。
pub fn prepare_prompt(prompt: &str) -> Result<String, String> {
    let prompt = prompt.replace('\0', " ");
    if prompt.trim().is_empty() {
        return Err("質問内容が空です。".to_string());
    }
    if super::char_len(&prompt) > MAX_PROMPT_CHARS {
        return Err("OmniRushへ送る質問は32,000文字までです。".to_string());
    }
    Ok(prompt)
}

/// CLI 引数の組み立て（実行ファイル名を除く）。
pub fn build_args(
    model_id: &str,
    reasoning_effort: Option<&str>,
    prompt: &str,
) -> Result<Vec<String>, String> {
    let Some(model) = cli_model(model_id) else {
        return Err("選択されたOmniRushモデルは許可リストにありません。".to_string());
    };
    let prompt = prepare_prompt(prompt)?;
    let mut args = vec!["--permissions".to_string(), "careful".to_string()];
    if let Some(model) = model {
        args.push("--model".to_string());
        args.push(model.to_string());
    }
    if let Some(effort) = reasoning_effort {
        if REASONING_EFFORTS.contains(&effort) {
            args.push("--thinking".to_string());
            args.push(effort.to_string());
        }
    }
    args.push("--print".to_string());
    args.push(format!("{SYSTEM_INSTRUCTION}\n\nユーザーの質問:\n{prompt}"));
    Ok(args)
}

#[cfg(test)]
mod tests {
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
    fn model_tables_match_python() {
        // オラクル: omni_choices / omni_model_ids
        assert_eq!(
            model_choices(),
            vec![
                (
                    "omnirush::gpt-6-astra".to_string(),
                    "OmniRush · GPT 6 Astra".to_string()
                ),
                (
                    "omnirush::gpt-6.1-sol".to_string(),
                    "OmniRush · GPT 6.1 Sol".to_string()
                ),
                (
                    "omnirush::gpt-6-sol".to_string(),
                    "OmniRush · GPT 6 Sol".to_string()
                ),
            ]
        );
        assert_eq!(cli_model("omnirush::gpt-6-astra"), Some(None));
        assert_eq!(
            cli_model("omnirush::gpt-6.1-sol"),
            Some(Some("gpt-6.1-sol"))
        );
        assert_eq!(cli_model("omnirush::gpt-6-sol"), Some(Some("gpt-6-sol")));
        assert_eq!(cli_model("omnirush::nope"), None);
        assert_eq!(model_name(Some("omnirush::gpt-6-astra")), "GPT 6 Astra");
        assert_eq!(model_name(Some("omnirush::gpt-6-sol")), "GPT 6 Sol");
        assert_eq!(model_name(None), "OmniRush");
        assert_eq!(model_name(Some("x")), "OmniRush");
    }

    #[test]
    fn efforts_and_timeout_match_python() {
        // オラクル: omni_efforts / omni_timeout
        assert_eq!(
            supports_reasoning_efforts("omnirush::gpt-6-astra"),
            ["minimal", "low", "medium", "high", "xhigh", "max"]
        );
        assert!(supports_reasoning_efforts("omnirush::nope").is_empty());
        let cases: Vec<(Option<&str>, i64)> = vec![
            (None, 300),
            (Some("10"), 30),
            (Some("9999"), 600),
            (Some("120"), 120),
            (Some("abc"), 300),
            (Some("30"), 30),
            (Some("600"), 600),
        ];
        for (value, expected) in cases {
            let env = match value {
                Some(v) => env_from(&[("OMNIRUSH_TIMEOUT_SECONDS", v)]),
                None => env_from(&[]),
            };
            assert_eq!(cli_timeout_seconds(&env), expected, "value: {value:?}");
        }
    }

    #[test]
    fn build_args_and_prompt_validation() {
        let args = build_args("omnirush::gpt-6-astra", Some("high"), "質問です").unwrap();
        assert_eq!(args[0], "--permissions");
        assert_eq!(args[1], "careful");
        assert_eq!(args[2], "--thinking");
        assert_eq!(args[3], "high");
        assert_eq!(args[4], "--print");
        assert!(args[5].ends_with("ユーザーの質問:\n質問です"));
        // 既定モデルは --model を付けない。不明な思考強度は落とす。
        let args = build_args("omnirush::gpt-6-sol", Some("extreme"), "q").unwrap();
        assert_eq!(args[2], "--model");
        assert_eq!(args[3], "gpt-6-sol");
        assert!(!args.iter().any(|a| a == "--thinking"));
        // エラー文言
        assert_eq!(
            build_args("omnirush::nope", None, "q").unwrap_err(),
            "選択されたOmniRushモデルは許可リストにありません。"
        );
        assert_eq!(prepare_prompt("  ").unwrap_err(), "質問内容が空です。");
        assert_eq!(
            prepare_prompt(&"x".repeat(32_001)).unwrap_err(),
            "OmniRushへ送る質問は32,000文字までです。"
        );
        assert_eq!(prepare_prompt("a\0b").unwrap(), "a b");
        assert_eq!(MAX_PROMPT_CHARS, 32_000);
    }
}
