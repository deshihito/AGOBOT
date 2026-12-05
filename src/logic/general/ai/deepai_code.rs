//! 元: core/general/ai/ai_deepai_code.py
//!
//! DeepAI Code 経路の純粋ロジック。目録のパース（free ティアのみ残す）、
//! 実行段の free ガード、system メッセージ補完、上流ステータスのエラー変換。
//! HTTP 呼び出し・マシン指紋の生成は対象外。

use super::{char_len, env_or, parse_py_float, py_str, py_str_or_empty, py_truthy, Env, Json};

/// 保存形式の接頭辞。
pub const PREFIX: &str = "deepaicode::";
/// 既定モデル（接頭辞なし）。環境変数 `DEEPAI_DEFAULT_MODEL` で変更できる。
pub const DEFAULT_MODEL: &str = "muse-ember";
/// 既定の接続先。
pub const BASE_URL: &str = "https://api.deepai.org";
/// プロンプト合計文字数の上限。
pub const MAX_PROMPT_CHARS: usize = 32_000;
/// 課金レーン版数の探査順。
pub const LANE_CANDIDATES: [&str; 7] = ["4", "5", "6", "8", "12", "3", "2"];
/// 先頭が system/developer でない場合に補う最小の system 文。
pub const SYSTEM_FALLBACK: &str =
    "あなたはDiscord上の親切なアシスタントです。日本語で簡潔かつ正確に回答してください。";

const AUTH_MESSAGE: &str =
    "DeepAI Codeの認証に失敗しました。Pi の `.env` の `DEEPAI_API_KEY` を確認してください。";

/// DeepAI Code の安全なエラー（原本の例外階層に対応）。
#[derive(Debug, Clone, PartialEq)]
pub enum DeepAiError {
    /// DeepAICodeError（汎用）。
    General(String),
    /// DeepAICodeAuthError。
    Auth(String),
    /// DeepAICodeModelNotAllowedError。
    ModelNotAllowed(String),
    /// DeepAICodeBusy。
    Busy { retry_after: f64, message: String },
}

impl DeepAiError {
    pub fn message(&self) -> &str {
        match self {
            DeepAiError::General(m) | DeepAiError::Auth(m) | DeepAiError::ModelNotAllowed(m) => m,
            DeepAiError::Busy { message, .. } => message,
        }
    }
}

impl std::fmt::Display for DeepAiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message())
    }
}

impl std::error::Error for DeepAiError {}

/// 接頭辞なしの既定モデル ID（環境変数で上書き可、空白だけなら既定に戻す）。
pub fn configured_default_model(env: Env<'_>) -> String {
    let configured = env_or(env, "DEEPAI_DEFAULT_MODEL").trim().to_string();
    if configured.is_empty() {
        DEFAULT_MODEL.to_string()
    } else {
        configured
    }
}

/// ai_preferences に保存する形式 (deepaicode:: 付き) の既定モデル。
pub fn default_prefixed_model(env: Env<'_>) -> String {
    format!("{PREFIX}{}", configured_default_model(env))
}

/// `DEEPAI_CODE_API_KEY` を優先し、無ければ `DEEPAI_API_KEY` を使う。
/// （キーの有無判定用。値そのものは配線側が保持する。）
pub fn api_key(env: Env<'_>) -> String {
    let primary = env_or(env, "DEEPAI_CODE_API_KEY").trim().to_string();
    if !primary.is_empty() {
        return primary;
    }
    env_or(env, "DEEPAI_API_KEY").trim().to_string()
}

/// 接続先 URL（末尾スラッシュ除去、空なら既定）。
pub fn base_url(env: Env<'_>) -> String {
    let raw = env("DEEPAI_CODE_BASE_URL").unwrap_or_else(|| BASE_URL.to_string());
    let trimmed = raw.trim().trim_end_matches('/');
    if trimmed.is_empty() {
        BASE_URL.to_string()
    } else {
        trimmed.to_string()
    }
}

/// `Retry-After` の解釈（既定 30 秒、範囲 1〜30 秒）。
pub fn retry_after(value: Option<&str>) -> f64 {
    let seconds = match value {
        Some(raw) => parse_py_float(raw).unwrap_or(30.0),
        None => 30.0,
    };
    seconds.clamp(1.0, 30.0)
}

/// `theosPerRequest` が 0 のモデルだけを free と判定する。
/// 変換できない値（欠落含む）はコスト不明として free とみなさない。
pub fn is_free(theos_per_request: Option<&Json>) -> bool {
    let Some(value) = theos_per_request else {
        return false;
    };
    let text = match value {
        Json::Str(s) => s.clone(),
        other => py_str(other),
    };
    match parse_py_float(&text) {
        Some(number) => number == 0.0,
        None => false,
    }
}

/// 正規化済みの目録エントリ。
/// 原本は目録 dict の全フィールドを保持するが、ここでは後段の判定に使う
/// フィールドだけを型に残す。max_tokens / context_window は Luna の
/// 出力予算（_deepai_budget_from_catalog）が使うため保持する。
#[derive(Debug, Clone, PartialEq)]
pub struct ModelEntry {
    pub id: String,
    pub name: String,
    pub supports_images: bool,
    pub free: bool,
    /// 目録の maxTokens（出力上限）。数値として読めなければ None。
    pub max_tokens: Option<i64>,
    /// 目録の contextWindow（文脈窓）。数値として読めなければ None。
    pub context_window: Option<i64>,
}

/// 目録の数値フィールドを読む（Python 版 `int(entry.get(...) or 0)` の
/// 失敗時フォールバック込み: 読めなければ None）。
fn catalog_int(item: &Json, key: &str) -> Option<i64> {
    match item.get(key) {
        Some(Json::Int(n)) => Some(*n),
        Some(Json::Num(n)) => Some(*n as i64),
        Some(Json::Str(s)) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

/// 目録を正規化する。Responses 専用モデルと free でないモデルは除外する。
pub fn parse_models(payload: &Json) -> Vec<ModelEntry> {
    let raw: Option<&Json> = match payload {
        Json::Obj(_) => payload.get("data").or_else(|| payload.get("models")),
        Json::Arr(_) => Some(payload),
        _ => None,
    };
    let Some(items) = raw.and_then(|r| r.as_arr()) else {
        return Vec::new();
    };
    let mut models = Vec::new();
    for item in items {
        if item.as_obj().is_none() {
            continue;
        }
        let model_id = py_str_or_empty(item.get("id")).trim().to_string();
        if model_id.is_empty() {
            continue;
        }
        let api = py_str_or_empty(item.get("api")).trim().to_lowercase();
        if api == "openai-responses" {
            continue;
        }
        if !is_free(item.get("theosPerRequest")) {
            continue;
        }
        let supports_images = match item.get("input") {
            Some(Json::Arr(inputs)) => inputs.iter().any(|value| {
                matches!(
                    py_str(value).to_lowercase().as_str(),
                    "image" | "images" | "vision"
                )
            }),
            _ => false,
        };
        let name_value = item.get("name");
        let name = if py_truthy(name_value) {
            py_str(name_value.unwrap())
        } else {
            model_id.clone()
        };
        models.push(ModelEntry {
            max_tokens: catalog_int(item, "maxTokens"),
            context_window: catalog_int(item, "contextWindow"),
            id: model_id,
            name,
            supports_images,
            free: true,
        });
    }
    models.sort_by_key(|m| m.id.to_lowercase());
    models
}

/// Luna の DeepAI 出力予算の下限（luna_ai.DEEPAI_MIN_COMPLETION_TOKENS）。
pub const LUNA_MIN_COMPLETION_TOKENS: i64 = 6000;
/// 文脈窓から差し引くマージン（luna_ai.DEEPAI_CONTEXT_MARGIN_TOKENS）。
pub const LUNA_CONTEXT_MARGIN_TOKENS: i64 = 1024;

/// 出力予算を決める（luna_ai._deepai_budget_from_catalog の純関数移植）。
///
/// - 基本は目録の maxTokens（モデルの出力上限）をそのまま使う。推論
///   トークンも上限に含まれるため、呼び出し側の小さな予算では推論が
///   本文を食い潰して空返信になる。
/// - 入力＋出力が文脈窓を超える場合は、窓から入力推定とマージンを
///   引いた分まで出力をリサイズする。入力推定は1文字=1トークン。
/// - 目録に上限情報が無い場合は下限方式（max(max_tokens, 6000））。
pub fn deepai_budget_from_catalog(
    entry: Option<&ModelEntry>,
    messages: &[Json],
    max_tokens: i64,
) -> i64 {
    let fallback = max_tokens.max(LUNA_MIN_COMPLETION_TOKENS);
    let Some(entry) = entry else {
        return fallback;
    };
    let cap = entry.max_tokens.unwrap_or(0);
    let window = entry.context_window.unwrap_or(0);
    if cap <= 0 && window <= 0 {
        return fallback;
    }
    let mut budget = if cap > 0 { cap } else { window };
    if window > 0 {
        let input_estimate: i64 = messages
            .iter()
            .map(|message| content_chars(message.get("content")))
            .sum();
        budget = budget.min(window - input_estimate - LUNA_CONTEXT_MARGIN_TOKENS);
    }
    if budget <= 0 {
        return fallback;
    }
    budget
}

/// メッセージ本文の文字数（Python 版 `len(str(m.get("content", "")))`
/// の本文近似: 文字列はそのまま、パート列は text の合計、その他は
/// py_str 化した長さ）。
fn content_chars(content: Option<&Json>) -> i64 {
    match content {
        Some(Json::Str(text)) => text.chars().count() as i64,
        Some(Json::Arr(parts)) => parts
            .iter()
            .map(|part| match part.get("text") {
                Some(Json::Str(text)) => text.chars().count() as i64,
                _ => 0,
            })
            .sum(),
        Some(other) => py_str(other).chars().count() as i64,
        None => 0,
    }
}

/// 先頭が system/developer でない場合だけ最小の system を補う。
/// 既存のメッセージは一切改変しない。
pub fn ensure_system_message(messages: &[Json]) -> Vec<Json> {
    if let Some(first) = messages.first() {
        let role = py_str_or_empty(first.get("role")).to_lowercase();
        if role == "system" || role == "developer" {
            return messages.to_vec();
        }
    }
    let mut out = vec![super::obj(vec![
        ("role", Json::Str("system".into())),
        ("content", Json::Str(SYSTEM_FALLBACK.into())),
    ])];
    out.extend(messages.iter().cloned());
    out
}

/// メッセージ本文の合計文字数（`chat` の上限チェック用）。
pub fn prompt_total_chars(messages: &[Json]) -> usize {
    messages
        .iter()
        .map(|message| char_len(&py_str_or_empty(message.get("content"))))
        .sum()
}

/// 上限を超えるプロンプトを弾く。
pub fn check_prompt_size(messages: &[Json]) -> Result<(), DeepAiError> {
    if prompt_total_chars(messages) > MAX_PROMPT_CHARS {
        return Err(DeepAiError::General(
            "DeepAI Codeへ送る内容は32,000文字までです。".to_string(),
        ));
    }
    Ok(())
}

/// 上流ステータスを安全なエラーへ変換する。レーン 426 は呼び出し側で扱うため
/// ここでは汎用エラーになる（原本どおり）。エラーが無ければ None。
pub fn raise_for_status(
    status: u16,
    payload: Option<&Json>,
    retry_after_header: Option<&str>,
) -> Option<DeepAiError> {
    if [301, 302, 303, 307, 308].contains(&status) {
        return Some(DeepAiError::Auth(AUTH_MESSAGE.to_string()));
    }
    if status < 400 {
        return None;
    }
    match status {
        401 | 404 => Some(DeepAiError::Auth(AUTH_MESSAGE.to_string())),
        409 => {
            let wait = retry_after(retry_after_header);
            Some(DeepAiError::Busy {
                retry_after: wait,
                message: format!(
                    "DeepAI Codeが混雑しています。{wait:.0}秒ほど待ってから再試行してください。"
                ),
            })
        }
        403 => {
            let detail = payload
                .map(|p| {
                    let error = p.get("error");
                    if py_truthy(error) {
                        py_str(error.unwrap())
                    } else {
                        py_str_or_empty(p.get("detail"))
                    }
                })
                .unwrap_or_default();
            if detail.contains("email_unverified") {
                Some(DeepAiError::Auth(
                    "DeepAIアカウントのメール確認が完了していません。確認メールのリンクを開いてください。"
                        .to_string(),
                ))
            } else {
                Some(DeepAiError::Auth(
                    "DeepAI Codeへのアクセスが拒否されました（403）。".to_string(),
                ))
            }
        }
        _ => Some(DeepAiError::General(format!(
            "DeepAI Codeがエラーを返しました (HTTP {status})"
        ))),
    }
}

/// 目録キャッシュから表示名を引く。無ければ接頭辞を外した ID、それも
/// 空なら "DeepAI Code"。
pub fn model_name(cache: &[ModelEntry], model_id: Option<&str>) -> String {
    let bare = model_id
        .unwrap_or("")
        .strip_prefix(PREFIX)
        .unwrap_or(model_id.unwrap_or(""));
    for model in cache {
        if model.id == bare {
            return model.name.clone();
        }
    }
    if bare.is_empty() {
        "DeepAI Code".to_string()
    } else {
        bare.to_string()
    }
}

/// 目録キャッシュの input に image を含むモデルだけ画像を許可する。
pub fn supports_images(cache: &[ModelEntry], model_id: &str) -> bool {
    let bare = model_id.strip_prefix(PREFIX).unwrap_or(model_id);
    cache
        .iter()
        .any(|model| model.id == bare && model.supports_images)
}

/// 実行段ガード: free ティアのモデルでなければ上流へ送らずに弾く。
/// 目録が空（取得できない）場合もフェイルクローズで止める。
pub fn ensure_free_model(cache: &[ModelEntry], bare: &str) -> Result<(), DeepAiError> {
    if cache.is_empty() {
        return Err(DeepAiError::General(
            "DeepAI Codeのモデル一覧を確認できないため、実行できませんでした。\
             しばらくしてから再試行してください。"
                .to_string(),
        ));
    }
    let found = cache.iter().find(|model| model.id == bare);
    match found {
        Some(model) if model.free => Ok(()),
        _ => Err(DeepAiError::ModelNotAllowed(format!(
            "モデル `{bare}` は AGO では使えません。\
             DeepAI Code は free ティア（Theos を消費しない）モデルだけ利用できます。\
             `/general` の「チャットAIモデルを設定」で選び直してください。"
        ))),
    }
}

/// モデル選択 UI 用の選択肢（`model_choices` の整形部）。
pub fn model_choices(models: &[ModelEntry]) -> Vec<(String, String)> {
    models
        .iter()
        .map(|model| {
            (
                format!("{PREFIX}{}", model.id),
                format!("DeepAI Code · {}", model.name),
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::super::{obj, parse_json_str};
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
    fn default_model_resolution() {
        let env = env_from(&[]);
        assert_eq!(default_prefixed_model(&env), "deepaicode::muse-ember");
        let env = env_from(&[("DEEPAI_DEFAULT_MODEL", "custom-1")]);
        assert_eq!(default_prefixed_model(&env), "deepaicode::custom-1");
        let env = env_from(&[("DEEPAI_DEFAULT_MODEL", "  ")]);
        assert_eq!(default_prefixed_model(&env), "deepaicode::muse-ember");
        // API キーは DEEPAI_CODE_API_KEY を優先（有無だけ確認）
        let env = env_from(&[
            ("DEEPAI_API_KEY", "fallback"),
            ("DEEPAI_CODE_API_KEY", "primary"),
        ]);
        assert_eq!(api_key(&env), "primary");
        let env = env_from(&[("DEEPAI_API_KEY", "fallback")]);
        assert_eq!(api_key(&env), "fallback");
    }

    #[test]
    fn is_free_matches_python() {
        // オラクル: deepai_is_free
        let s = |v: &str| Json::Str(v.to_string());
        assert!(is_free(Some(&s("0"))));
        assert!(is_free(Some(&Json::Int(0))));
        assert!(is_free(Some(&s("0.0"))));
        assert!(is_free(Some(&s(" 0 "))));
        assert!(!is_free(Some(&s("0.5"))));
        assert!(!is_free(None));
        assert!(!is_free(Some(&s("abc"))));
        assert!(!is_free(Some(&s(""))));
        assert!(!is_free(Some(&Json::Int(3))));
    }

    #[test]
    fn parse_models_matches_python() {
        // オラクル: deepai_parse_models（a/b/d の3件、ID順）
        let payload = parse_json_str(
            r#"{"data": [
                {"id": "b-model", "name": "B", "theosPerRequest": "0", "input": ["text", "image"]},
                {"id": "a-model", "theosPerRequest": 0},
                {"id": "resp", "theosPerRequest": "0", "api": "openai-responses"},
                {"id": "paid", "theosPerRequest": "1.5"},
                {"id": "unknown-cost"},
                {"id": "  "},
                "junk",
                {"id": "c-model", "theosPerRequest": "0.0", "api": "OpenAI-Responses "},
                {"id": "d-model", "theosPerRequest": "0", "input": "image"}
            ]}"#,
        )
        .unwrap();
        let models = parse_models(&payload);
        assert_eq!(
            models,
            vec![
                ModelEntry {
                    id: "a-model".into(),
                    name: "a-model".into(),
                    supports_images: false,
                    free: true,
                    max_tokens: None,
                    context_window: None
                },
                ModelEntry {
                    id: "b-model".into(),
                    name: "B".into(),
                    supports_images: true,
                    free: true,
                    max_tokens: None,
                    context_window: None
                },
                ModelEntry {
                    id: "d-model".into(),
                    name: "d-model".into(),
                    supports_images: false,
                    free: true,
                    max_tokens: None,
                    context_window: None
                },
            ]
        );
        // リスト payload / models キー / 壊れた payload
        let list = parse_json_str(r#"[{"id": "x", "theosPerRequest": "0"}]"#).unwrap();
        assert_eq!(parse_models(&list).len(), 1);
        let keyed = parse_json_str(r#"{"models": [{"id": "y", "theosPerRequest": 0}]}"#).unwrap();
        assert_eq!(parse_models(&keyed)[0].id, "y");
        assert_eq!(parse_models(&Json::Int(42)), Vec::new());
        // maxTokens / contextWindow は予算計算用に保持する。
        let capped = parse_json_str(
            r#"[{"id": "z", "theosPerRequest": 0, "maxTokens": 8192, "contextWindow": "200000"}]"#,
        )
        .unwrap();
        let entry = &parse_models(&capped)[0];
        assert_eq!(entry.max_tokens, Some(8192));
        assert_eq!(entry.context_window, Some(200000));
    }

    #[test]
    fn deepai_budget_matches_python_rules() {
        let entry = |max_tokens: Option<i64>, context_window: Option<i64>| ModelEntry {
            id: "m".into(),
            name: "m".into(),
            supports_images: false,
            free: true,
            max_tokens,
            context_window,
        };
        let messages = vec![super::super::obj(vec![(
            "content",
            Json::Str("x".repeat(1000)),
        )])];
        // 目録なし・上限情報なしは下限方式。
        assert_eq!(deepai_budget_from_catalog(None, &messages, 800), 6000);
        assert_eq!(
            deepai_budget_from_catalog(Some(&entry(None, None)), &messages, 800),
            6000
        );
        // 基本は目録の maxTokens。窓が十分大きければそのまま。
        assert_eq!(
            deepai_budget_from_catalog(Some(&entry(Some(8192), Some(200_000))), &messages, 800),
            8192
        );
        // 窓を超える分はリサイズ: 3000 - 1000 - 1024 = 976。
        assert_eq!(
            deepai_budget_from_catalog(Some(&entry(Some(8192), Some(3000))), &messages, 800),
            976
        );
        // リサイズで 0 以下なら下限方式。
        assert_eq!(
            deepai_budget_from_catalog(Some(&entry(Some(8192), Some(1500))), &messages, 800),
            6000
        );
        // maxTokens が無ければ窓そのものが予算。
        assert_eq!(
            deepai_budget_from_catalog(Some(&entry(None, Some(50_000))), &messages, 800),
            50_000 - 1000 - 1024
        );
    }

    #[test]
    fn ensure_system_message_matches_python() {
        let fallback = obj(vec![
            ("role", Json::Str("system".into())),
            ("content", Json::Str(SYSTEM_FALLBACK.into())),
        ]);
        assert_eq!(ensure_system_message(&[]), vec![fallback.clone()]);
        let user = obj(vec![
            ("role", Json::Str("user".into())),
            ("content", Json::Str("hi".into())),
        ]);
        assert_eq!(
            ensure_system_message(std::slice::from_ref(&user)),
            vec![fallback.clone(), user]
        );
        let system = obj(vec![
            ("role", Json::Str("System".into())),
            ("content", Json::Str("s".into())),
        ]);
        assert_eq!(
            ensure_system_message(std::slice::from_ref(&system)),
            vec![system]
        );
        let developer = obj(vec![
            ("role", Json::Str("developer".into())),
            ("content", Json::Str("d".into())),
        ]);
        assert_eq!(
            ensure_system_message(std::slice::from_ref(&developer)),
            vec![developer]
        );
        let no_role = obj(vec![("content", Json::Str("x".into()))]);
        assert_eq!(
            ensure_system_message(std::slice::from_ref(&no_role)),
            vec![fallback, no_role]
        );
    }

    #[test]
    fn retry_after_matches_python() {
        assert_eq!(retry_after(None), 30.0);
        assert_eq!(retry_after(Some("10")), 10.0);
        assert_eq!(retry_after(Some("100")), 30.0);
        assert_eq!(retry_after(Some("0")), 1.0);
        assert_eq!(retry_after(Some("abc")), 30.0);
    }

    #[test]
    fn raise_for_status_matches_python() {
        // オラクル: deepai_raise_for_status
        assert_eq!(raise_for_status(200, None, None), None);
        for status in [302u16, 401, 404] {
            match raise_for_status(status, None, None) {
                Some(DeepAiError::Auth(m)) => assert_eq!(
                    m,
                    "DeepAI Codeの認証に失敗しました。Pi の `.env` の `DEEPAI_API_KEY` を確認してください。"
                ),
                other => panic!("status {status}: {other:?}"),
            }
        }
        match raise_for_status(409, None, Some("12.5")) {
            Some(DeepAiError::Busy {
                retry_after,
                message,
            }) => {
                assert_eq!(retry_after, 12.5);
                assert_eq!(
                    message,
                    "DeepAI Codeが混雑しています。12秒ほど待ってから再試行してください。"
                );
            }
            other => panic!("{other:?}"),
        }
        match raise_for_status(409, None, None) {
            Some(DeepAiError::Busy { retry_after, .. }) => assert_eq!(retry_after, 30.0),
            other => panic!("{other:?}"),
        }
        let payload = parse_json_str(r#"{"error": "email_unverified: x"}"#).unwrap();
        match raise_for_status(403, Some(&payload), None) {
            Some(DeepAiError::Auth(m)) => assert_eq!(
                m,
                "DeepAIアカウントのメール確認が完了していません。確認メールのリンクを開いてください。"
            ),
            other => panic!("{other:?}"),
        }
        let payload = parse_json_str(r#"{"detail": "nope"}"#).unwrap();
        match raise_for_status(403, Some(&payload), None) {
            Some(DeepAiError::Auth(m)) => {
                assert_eq!(m, "DeepAI Codeへのアクセスが拒否されました（403）。")
            }
            other => panic!("{other:?}"),
        }
        match raise_for_status(500, None, None) {
            Some(DeepAiError::General(m)) => {
                assert_eq!(m, "DeepAI Codeがエラーを返しました (HTTP 500)")
            }
            other => panic!("{other:?}"),
        }
        match raise_for_status(426, None, None) {
            Some(DeepAiError::General(m)) => {
                assert_eq!(m, "DeepAI Codeがエラーを返しました (HTTP 426)")
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn cache_lookups_match_python() {
        let payload = parse_json_str(
            r#"{"data": [
                {"id": "b-model", "name": "B", "theosPerRequest": "0", "input": ["text", "image"]},
                {"id": "a-model", "theosPerRequest": 0}
            ]}"#,
        )
        .unwrap();
        let cache = parse_models(&payload);
        assert_eq!(model_name(&cache, Some("deepaicode::b-model")), "B");
        assert_eq!(model_name(&cache, Some("a-model")), "a-model");
        assert_eq!(model_name(&cache, Some("deepaicode::zzz")), "zzz");
        assert_eq!(model_name(&cache, None), "DeepAI Code");
        assert!(supports_images(&cache, "deepaicode::b-model"));
        assert!(!supports_images(&cache, "a-model"));
        assert!(!supports_images(&cache, "zzz"));
        // free ガード
        assert!(ensure_free_model(&cache, "a-model").is_ok());
        match ensure_free_model(&cache, "zzz") {
            Err(DeepAiError::ModelNotAllowed(m)) => {
                assert!(m.contains("DeepAI Code は free ティア"))
            }
            other => panic!("{other:?}"),
        }
        match ensure_free_model(&[], "a-model") {
            Err(DeepAiError::General(m)) => assert!(m.contains("モデル一覧を確認できない")),
            other => panic!("{other:?}"),
        }
        assert_eq!(LANE_CANDIDATES, ["4", "5", "6", "8", "12", "3", "2"]);
        assert_eq!(MAX_PROMPT_CHARS, 32_000);
    }

    #[test]
    fn prompt_size_check() {
        let big = obj(vec![
            ("role", Json::Str("user".into())),
            ("content", Json::Str("x".repeat(32_001))),
        ]);
        assert!(check_prompt_size(&[big]).is_err());
        let small = obj(vec![
            ("role", Json::Str("user".into())),
            ("content", Json::Str("hi".into())),
        ]);
        assert!(check_prompt_size(&[small]).is_ok());
    }
}
