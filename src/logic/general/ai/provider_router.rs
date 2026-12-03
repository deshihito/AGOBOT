//! 元: core/general/ai/ai_provider_router.py
//!
//! `!ai` 用 OpenAI 互換プロバイダーの経路解決と free ティア判定。
//! HTTP 呼び出し自体は対象外で、ここでは「どの経路が使えるか」「目録から
//! どのモデルが選べるか」「実行前に弾くべきモデルはどれか」の判定だけを扱う。

use super::{env_or, parse_py_float, py_str, Env, Json};

/// 自動切替を示す論理モデル ID。
pub const AUTO_MODEL: &str = "ai/auto";
/// 429 時の既定クールダウン秒。
pub const COOLDOWN_SECONDS: f64 = 60.0;
/// 自動切替全体のリクエスト予算秒。
pub const REQUEST_BUDGET_SECONDS: f64 = 90.0;

/// 公式エンドポイント（環境変数で上書きできる）。
pub fn base_url_for(name: &str) -> Option<&'static str> {
    Some(match name {
        "groq" => "https://api.groq.com/openai/v1",
        "gemini" => "https://generativelanguage.googleapis.com/v1beta/openai",
        "openrouter" => "https://openrouter.ai/api/v1",
        "cerebras" => "https://api.cerebras.ai/v1",
        "sambanova" => "https://api.sambanova.ai/v1",
        "deepseek" => "https://api.deepseek.com/v1",
        "mistral" => "https://api.mistral.ai/v1",
        "together" => "https://api.together.xyz/v1",
        "fireworks" => "https://api.fireworks.ai/inference/v1",
        "nvidia_nim" => "https://integrate.api.nvidia.com/v1",
        "openai" => "https://api.openai.com/v1",
        "apinex" => "https://api.apinex.bond/v1",
        "numes" => "https://api.numes.ai/api/v1",
        _ => return None,
    })
}

/// 解決済みの経路。
#[derive(Debug, Clone, PartialEq)]
pub struct Route {
    pub name: String,
    pub model: String,
    pub base_url: String,
    pub api_key: String,
}

/// プロバイダー名の正規化（小文字化・ハイフンをアンダースコアへ）。
pub fn normalize_provider_name(raw: &str) -> String {
    raw.trim().to_lowercase().replace('-', "_")
}

fn valid_provider_name(name: &str) -> bool {
    // Python: re.fullmatch(r"[a-z][a-z0-9_]*", name)
    let mut chars = name.chars();
    match chars.next() {
        Some(c) if c.is_ascii_lowercase() => {}
        _ => return false,
    }
    chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

/// `AI_ROUTED_MODEL`（接頭辞なしの論理モデル）。
pub fn logical_model(env: Env<'_>) -> String {
    env_or(env, "AI_ROUTED_MODEL").trim().to_string()
}

fn provider_key(env: Env<'_>, name: &str) -> String {
    let upper = name.to_uppercase();
    let primary = env_or(env, &format!("AI_{upper}_API_KEY"))
        .trim()
        .to_string();
    if !primary.is_empty() {
        return primary;
    }
    env_or(env, &format!("{upper}_API_KEY")).trim().to_string()
}

fn provider_base_url(env: Env<'_>, name: &str) -> String {
    let upper = name.to_uppercase();
    let configured = env_or(env, &format!("AI_{upper}_BASE_URL"))
        .trim()
        .to_string();
    if !configured.is_empty() {
        return configured;
    }
    base_url_for(name).unwrap_or("").to_string()
}

/// `AI_PROVIDER_ORDER` の順に、キーとモデルが揃う経路だけを返す。
/// 撤去済みの logfare は順序に残っていても無視する。
pub fn routes(env: Env<'_>) -> Vec<Route> {
    let order = env_or(env, "AI_PROVIDER_ORDER");
    let mut result = Vec::new();
    let mut seen: Vec<String> = Vec::new();
    for raw_name in order.split(',') {
        let name = normalize_provider_name(raw_name);
        if !valid_provider_name(&name) || seen.contains(&name) {
            continue;
        }
        if name == "logfare" {
            continue;
        }
        seen.push(name.clone());
        let upper = name.to_uppercase();
        let key = provider_key(env, &name);
        let configured_model = env_or(env, &format!("AI_{upper}_MODEL")).trim().to_string();
        let model = if configured_model.is_empty() {
            logical_model(env)
        } else {
            configured_model
        };
        let base_url = provider_base_url(env, &name);
        if !key.is_empty() && !model.is_empty() && !base_url.is_empty() {
            result.push(Route {
                name,
                model,
                base_url: base_url.trim_end_matches('/').to_string(),
                api_key: key,
            });
        }
    }
    result
}

/// 利用可能な経路が1つでもあるか。
pub fn enabled(env: Env<'_>) -> bool {
    !routes(env).is_empty()
}

/// クールダウン中かどうか（`_cooldown_until` の判定）。
pub fn is_cooling_down(cooldown_until: f64, now: f64) -> bool {
    cooldown_until > now
}

/// `Retry-After` ヘッダの解釈。解釈できない場合は既定 60 秒、範囲は 1〜300 秒。
pub fn retry_after(value: Option<&str>) -> f64 {
    let seconds = match value {
        Some(raw) => parse_py_float(raw).unwrap_or(COOLDOWN_SECONDS),
        None => COOLDOWN_SECONDS,
    };
    seconds.clamp(1.0, 300.0)
}

// ---------------------------------------------------------------------
// モデル目録の絞り込み（GET /models の payload を受け取る部分）
// ---------------------------------------------------------------------

fn catalog_items(payload: &Json) -> Vec<Json> {
    let Some(items) = payload.get("data").and_then(|d| d.as_arr()) else {
        return Vec::new();
    };
    items
        .iter()
        .filter(|item| item.as_obj().is_some())
        .filter(|item| matches!(item.get("id"), Some(Json::Str(id)) if !id.trim().is_empty()))
        .cloned()
        .collect()
}

fn sort_by_id(models: &mut [Json]) {
    models.sort_by(|a, b| {
        let ka = a
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        let kb = b
            .get("id")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_lowercase();
        ka.cmp(&kb)
    });
}

/// KiosAPI: ID が文字列で空でないモデルを ID 順に返す。
pub fn filter_kiosapi_models(payload: &Json) -> Vec<Json> {
    let mut models = catalog_items(payload);
    sort_by_id(&mut models);
    models
}

/// APInex: `free/` 始まりのモデルだけを ID 順に返す。
pub fn filter_apinex_free_models(payload: &Json) -> Vec<Json> {
    let mut models: Vec<Json> = catalog_items(payload)
        .into_iter()
        .filter(|item| matches!(item.get("id"), Some(Json::Str(id)) if id.starts_with("free/")))
        .collect();
    sort_by_id(&mut models);
    models
}

/// Numes: `pricing` が全て 0 のモデルだけを ID 順に返す。
pub fn filter_numes_models(payload: &Json) -> Vec<Json> {
    let mut models: Vec<Json> = catalog_items(payload)
        .into_iter()
        .filter(numes_is_free)
        .collect();
    sort_by_id(&mut models);
    models
}

const NUMES_PRICE_FIELDS: [&str; 7] = [
    "prompt",
    "completion",
    "request",
    "image",
    "audio",
    "input_cache_read",
    "input_cache_write",
];

/// Numes 目録の `pricing` が全て 0 のモデルだけを free と判定する。
/// prompt / completion が無い、または価格フィールドのどれか1つでも
/// 0 でない・解釈できない場合は free とみなさない（フェイルクローズ）。
pub fn numes_is_free(model: &Json) -> bool {
    let Some(pricing) = model.get("pricing") else {
        return false;
    };
    let Some(fields) = pricing.as_obj() else {
        return false;
    };
    let has = |key: &str| fields.iter().any(|(k, _)| k == key);
    if !has("prompt") || !has("completion") {
        return false;
    }
    for field in NUMES_PRICE_FIELDS {
        if let Some((_, value)) = fields.iter().find(|(k, _)| k == field) {
            if !decimal_is_zero(value) {
                return false;
            }
        }
    }
    true
}

/// Python の `Decimal(str(value)) == 0` 相当。
/// 10進として解釈できない値（bool・"abc" 等）は false。
fn decimal_is_zero(value: &Json) -> bool {
    let text = match value {
        Json::Str(s) => s.clone(),
        Json::Int(n) => return *n == 0,
        Json::Num(n) => return *n == 0.0,
        _ => return false,
    };
    decimal_str_is_zero(&text)
}

fn decimal_str_is_zero(text: &str) -> bool {
    let t = text.trim();
    if t.is_empty() {
        return false;
    }
    let (mantissa, exponent) = match t.find(['e', 'E']) {
        Some(idx) => {
            let (m, e) = t.split_at(idx);
            let exp = &e[1..];
            let exp_digits = exp.strip_prefix(['+', '-']).unwrap_or(exp);
            if exp_digits.is_empty() || !exp_digits.chars().all(|c| c.is_ascii_digit()) {
                return false;
            }
            (m, true)
        }
        None => (t, false),
    };
    let _ = exponent;
    let mantissa = mantissa.strip_prefix(['+', '-']).unwrap_or(mantissa);
    if mantissa.is_empty() {
        return false;
    }
    let mut saw_digit = false;
    let mut saw_dot = false;
    for c in mantissa.chars() {
        match c {
            '0' => saw_digit = true,
            '1'..='9' => return false,
            '.' if !saw_dot => saw_dot = true,
            _ => return false,
        }
    }
    saw_digit
}

// ---------------------------------------------------------------------
// モデル能力の判定
// ---------------------------------------------------------------------

/// APIとモデルで明示的に対応する場合だけ思考強度を返す。
pub fn supported_reasoning_efforts(provider: &str, model: &str) -> Vec<&'static str> {
    if provider.to_lowercase() != "apinex" {
        return Vec::new();
    }
    let model_id = model.to_lowercase();
    let model_id = model_id.strip_prefix("free/").unwrap_or(&model_id);
    let families = [
        "deepseek-",
        "deepseek/",
        "gemini-",
        "gemini/",
        "claude-",
        "claude/",
        "gpt-",
        "gpt/",
        "glm-",
        "glm/",
        "grok-",
    ];
    if families.iter().any(|f| model_id.starts_with(f)) {
        return vec!["low", "medium", "high"];
    }
    Vec::new()
}

/// 確認できる入力モダリティ、またはAPInex公式対応モデルだけを許可する。
pub fn supports_images(provider: &str, model: &str, metadata: Option<&Json>) -> bool {
    let name = provider.to_lowercase();
    if name == "apinex" {
        let lowered = model.to_lowercase();
        let model_id = lowered.strip_prefix("free/").unwrap_or(&lowered);
        let documented = [
            "gemini-3.8-flash",
            "gemini-3.1-pro",
            "claude-sonnet-5.5",
            "claude-opus-5.5",
            "gpt-5.6-luna",
            "gpt-5.6-sol",
            "gpt-6-luna",
            "gpt-6-astra",
        ];
        return documented
            .iter()
            .any(|cand| model_id == *cand || model_id.starts_with(&format!("{cand}-")));
    }
    let Some(metadata) = metadata else {
        return false;
    };
    if metadata.as_obj().is_none() {
        return false;
    }
    let chat = metadata.get("chat_capabilities");
    let upstream = metadata.get("upstream_metadata");
    let candidates: Vec<Option<&Json>> = vec![
        metadata.get("input_modalities"),
        metadata.get("modalities"),
        chat.and_then(|c| c.get("input_modalities")),
        upstream.and_then(|u| u.get("input_modalities")),
    ];
    candidates.iter().any(|values| {
        let Some(Json::Arr(items)) = values else {
            return false;
        };
        items.iter().any(|value| {
            matches!(
                py_str(value).to_lowercase().as_str(),
                "image" | "images" | "vision"
            )
        })
    })
}

// ---------------------------------------------------------------------
// 指定プロバイダー呼び出しの事前解決（chat_with_model の HTTP 前段）
// ---------------------------------------------------------------------

/// 実行段ガードを通過した呼び出し計画。
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedChat {
    pub route: Route,
    pub reasoning_effort: Option<String>,
}

/// Numes の free 目録に無いモデルを実行段で弾く際の文言。
pub fn numes_not_allowed_message(model: &str) -> String {
    format!(
        "モデル `{model}` は AGO では使えません。\
         Numes は free ティア（価格が 0 のモデル）だけ利用できます。\
         `/general` の「チャットAIモデルを設定」で選び直してください。"
    )
}

/// APInex の Free カテゴリ外モデルを実行段で弾く際の文言。
pub fn apinex_not_allowed_message(model: &str) -> String {
    format!(
        "モデル `{model}` は AGO では使えません。\
         APInex は Free カテゴリ（`free/` 始まり）のモデルだけ利用できます。\
         `/general` の「チャットAIモデルを設定」で選び直してください。"
    )
}

/// `chat_with_model` の事前解決。HTTP は行わない。
/// `numes_catalog` は Numes 目録の取得結果（取得失敗時は None で、
/// その場合はフェイルクローズとして実行を止める）。
pub fn resolve_chat(
    env: Env<'_>,
    provider: &str,
    model: &str,
    reasoning_effort: Option<&str>,
    numes_catalog: Option<&[Json]>,
) -> Result<ResolvedChat, String> {
    let name = normalize_provider_name(provider);
    let upper = name.to_uppercase();
    let key = provider_key(env, &name);
    let configured_base = env_or(env, &format!("AI_{upper}_BASE_URL"))
        .trim()
        .to_string();
    let base_url = if !configured_base.is_empty() {
        configured_base
    } else if let Some(known) = base_url_for(&name) {
        known.to_string()
    } else if name == "kiosapi" {
        "https://kiosapi.com/v1".to_string()
    } else {
        String::new()
    };
    if key.is_empty() || base_url.is_empty() || model.is_empty() {
        return Err("指定プロバイダーの設定がありません".to_string());
    }
    if name == "numes" {
        let Some(catalog) = numes_catalog else {
            return Err(
                "Numesのモデル一覧を確認できないため、実行できませんでした。\
                 しばらくしてから再試行してください。"
                    .to_string(),
            );
        };
        let allowed = catalog
            .iter()
            .any(|item| matches!(item.get("id"), Some(Json::Str(id)) if id == model));
        if !allowed {
            return Err(numes_not_allowed_message(model));
        }
    } else if name == "apinex" && !model.starts_with("free/") {
        return Err(apinex_not_allowed_message(model));
    }
    let effort = reasoning_effort
        .filter(|effort| supported_reasoning_efforts(&name, model).contains(effort));
    Ok(ResolvedChat {
        route: Route {
            name,
            model: model.to_string(),
            base_url: base_url.trim_end_matches('/').to_string(),
            api_key: key,
        },
        reasoning_effort: effort.map(|e| e.to_string()),
    })
}

/// Chat Completions 応答 JSON から回答本文を取り出す（`_call` の後段）。
pub fn extract_answer_text(data: &Json) -> Result<String, String> {
    let content = data
        .get("choices")
        .and_then(|c| c.as_arr())
        .and_then(|items| items.first())
        .and_then(|choice| choice.get("message"))
        .and_then(|message| message.get("content"))
        .ok_or_else(|| "回答本文がありません".to_string())?;
    let text = match content {
        Json::Arr(parts) => parts
            .iter()
            .filter_map(|part| match part {
                Json::Obj(_) => match part.get("text") {
                    Some(Json::Str(text)) => Some(text.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("\n"),
        Json::Null => String::new(),
        other => py_str(other),
    };
    let text = text.trim().to_string();
    if text.is_empty() {
        return Err("回答本文が空です".to_string());
    }
    Ok(text)
}

/// HTTP エラー（`ProviderHTTPError`）。文言は `HTTP {status}`。
#[derive(Debug, Clone, PartialEq)]
pub struct ProviderHttpError(pub u16);

impl std::fmt::Display for ProviderHttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "HTTP {}", self.0)
    }
}

impl std::error::Error for ProviderHttpError {}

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
    fn routes_resolution_matches_python() {
        // オラクル: routes_env1（原本 ai_provider_router.routes() を実行して採取）
        let env = env_from(&[
            (
                "AI_PROVIDER_ORDER",
                "groq, OpenRouter ,logfare,groq,bad-name,numes,kiosapi,unknownx",
            ),
            ("AI_GROQ_API_KEY", "gk"),
            ("AI_GROQ_MODEL", "groq-model"),
            ("OPENROUTER_API_KEY", "ok"),
            ("AI_ROUTED_MODEL", "logical-1"),
            ("AI_NUMES_API_KEY", "nk"),
            ("AI_NUMES_MODEL", "numes-model"),
            ("AI_NUMES_BASE_URL", "https://numes.example/v1/"),
            ("AI_KIOSAPI_API_KEY", "kk"),
            ("AI_UNKNOWNX_API_KEY", "uk"),
        ]);
        let found = routes(&env);
        assert_eq!(
            found,
            vec![
                Route {
                    name: "groq".into(),
                    model: "groq-model".into(),
                    base_url: "https://api.groq.com/openai/v1".into(),
                    api_key: "gk".into()
                },
                Route {
                    name: "openrouter".into(),
                    model: "logical-1".into(),
                    base_url: "https://openrouter.ai/api/v1".into(),
                    api_key: "ok".into()
                },
                Route {
                    name: "numes".into(),
                    model: "numes-model".into(),
                    base_url: "https://numes.example/v1".into(),
                    api_key: "nk".into()
                },
            ]
        );
        assert_eq!(logical_model(&env), "logical-1");
        assert!(enabled(&env));
    }

    #[test]
    fn routes_empty_and_missing_key() {
        let env = env_from(&[("AI_PROVIDER_ORDER", "")]);
        assert_eq!(routes(&env), Vec::new());
        // キーが無い groq は落ち、残りだけが返る（オラクル: routes_no_groq_key）
        let env = env_from(&[
            (
                "AI_PROVIDER_ORDER",
                "groq, OpenRouter ,logfare,groq,bad-name,numes,kiosapi,unknownx",
            ),
            ("AI_GROQ_MODEL", "groq-model"),
            ("OPENROUTER_API_KEY", "ok"),
            ("AI_ROUTED_MODEL", "logical-1"),
            ("AI_NUMES_API_KEY", "nk"),
            ("AI_NUMES_MODEL", "numes-model"),
            ("AI_NUMES_BASE_URL", "https://numes.example/v1/"),
            ("AI_KIOSAPI_API_KEY", "kk"),
            ("AI_UNKNOWNX_API_KEY", "uk"),
        ]);
        let found = routes(&env);
        let names: Vec<&str> = found.iter().map(|r| r.name.as_str()).collect();
        assert_eq!(names, ["openrouter", "numes"]);
    }

    #[test]
    fn numes_free_judgement_matches_python() {
        // オラクル: numes_is_free の各ケース
        let cases: Vec<(&str, bool)> = vec![
            (r#"{"pricing": {"prompt": "0", "completion": "0"}}"#, true),
            (
                r#"{"pricing": {"prompt": "0.00", "completion": "0", "request": "0"}}"#,
                true,
            ),
            (r#"{"pricing": {"prompt": "0"}}"#, false),
            (r#"{"pricing": {"completion": "0"}}"#, false),
            (
                r#"{"pricing": {"prompt": "0.0001", "completion": "0"}}"#,
                false,
            ),
            (
                r#"{"pricing": {"prompt": "abc", "completion": "0"}}"#,
                false,
            ),
            (r#"{"pricing": "free"}"#, false),
            (
                r#"{"pricing": {"prompt": "0", "completion": "0", "image": "1"}}"#,
                false,
            ),
            (r#"{"pricing": {"prompt": 0, "completion": 0.0}}"#, true),
            (
                r#"{"pricing": {"prompt": "0e-3", "completion": "-0"}}"#,
                true,
            ),
            (r#"{"pricing": {"prompt": true, "completion": "0"}}"#, false),
            (r#"{"pricing": null}"#, false),
        ];
        for (json, expected) in cases {
            let model = parse_json_str(json).unwrap();
            assert_eq!(numes_is_free(&model), expected, "case: {json}");
        }
    }

    #[test]
    fn reasoning_efforts_matches_python() {
        assert_eq!(
            supported_reasoning_efforts("apinex", "free/deepseek-v3"),
            ["low", "medium", "high"]
        );
        assert_eq!(
            supported_reasoning_efforts("apinex", "free/llama-3.1"),
            Vec::<&str>::new()
        );
        assert_eq!(
            supported_reasoning_efforts("APINEX", "free/gpt-5"),
            ["low", "medium", "high"]
        );
        assert_eq!(
            supported_reasoning_efforts("apinex", "grok-4"),
            ["low", "medium", "high"]
        );
        assert_eq!(
            supported_reasoning_efforts("groq", "deepseek-v3"),
            Vec::<&str>::new()
        );
    }

    #[test]
    fn supports_images_matches_python() {
        assert!(supports_images("apinex", "free/gemini-3.8-flash", None));
        assert!(supports_images("apinex", "free/gemini-3.8-flash-001", None));
        assert!(supports_images("apinex", "free/gpt-6-luna", None));
        assert!(!supports_images("apinex", "free/llama-3", None));
        let meta = parse_json_str(r#"{"input_modalities": ["text", "image"]}"#).unwrap();
        assert!(supports_images("groq", "m", Some(&meta)));
        let meta =
            parse_json_str(r#"{"chat_capabilities": {"input_modalities": ["vision"]}}"#).unwrap();
        assert!(supports_images("groq", "m", Some(&meta)));
        let meta =
            parse_json_str(r#"{"upstream_metadata": {"input_modalities": ["images"]}}"#).unwrap();
        assert!(supports_images("groq", "m", Some(&meta)));
        assert!(!supports_images("groq", "m", None));
        let meta = parse_json_str(r#"{"modalities": ["text"]}"#).unwrap();
        assert!(!supports_images("groq", "m", Some(&meta)));
    }

    #[test]
    fn retry_after_matches_python() {
        assert_eq!(retry_after(None), 60.0);
        assert_eq!(retry_after(Some("120")), 120.0);
        assert_eq!(retry_after(Some("9999")), 300.0);
        assert_eq!(retry_after(Some("0")), 1.0);
        assert_eq!(retry_after(Some("abc")), 60.0);
        assert_eq!(retry_after(Some("-5")), 1.0);
        assert_eq!(retry_after(Some("2.5")), 2.5);
    }

    #[test]
    fn catalog_filters_match_python() {
        let payload = parse_json_str(
            r#"{"data": [{"id": "Zeta"}, {"id": "alpha"}, {"id": ""}, {"id": "  "}, {"id": 3}, "junk", {"id": "Beta"}, {"name": "no-id"}]}"#,
        )
        .unwrap();
        let ids: Vec<String> = filter_kiosapi_models(&payload)
            .iter()
            .map(|m| m.get("id").unwrap().as_str().unwrap().to_string())
            .collect();
        assert_eq!(ids, ["alpha", "Beta", "Zeta"]);

        let payload = parse_json_str(
            r#"{"data": [{"id": "free/a"}, {"id": "paid/b"}, {"id": "free/"}, {"id": "Free/c"}, {"id": "free/B"}]}"#,
        )
        .unwrap();
        let ids: Vec<String> = filter_apinex_free_models(&payload)
            .iter()
            .map(|m| m.get("id").unwrap().as_str().unwrap().to_string())
            .collect();
        assert_eq!(ids, ["free/", "free/a", "free/B"]);

        let payload = parse_json_str(
            r#"{"data": [{"id": "n1", "pricing": {"prompt": "0", "completion": "0"}}, {"id": "n2", "pricing": {"prompt": "1", "completion": "0"}}]}"#,
        )
        .unwrap();
        let ids: Vec<String> = filter_numes_models(&payload)
            .iter()
            .map(|m| m.get("id").unwrap().as_str().unwrap().to_string())
            .collect();
        assert_eq!(ids, ["n1"]);
    }

    #[test]
    fn resolve_chat_guards() {
        let env = env_from(&[("AI_APINEX_API_KEY", "ak"), ("AI_NUMES_API_KEY", "nk")]);
        // APInex は free/ 始まりでないモデルを弾く
        let err = resolve_chat(&env, "apinex", "paid/model", None, None).unwrap_err();
        assert!(err.contains("APInex は Free カテゴリ"));
        let ok = resolve_chat(&env, "apinex", "free/deepseek-v3", Some("high"), None).unwrap();
        assert_eq!(ok.route.base_url, "https://api.apinex.bond/v1");
        assert_eq!(ok.reasoning_effort.as_deref(), Some("high"));
        // 対応しない思考強度は落とす
        let ok = resolve_chat(&env, "apinex", "free/llama-3", Some("high"), None).unwrap();
        assert_eq!(ok.reasoning_effort, None);
        // Numes は目録が無ければフェイルクローズ
        let err = resolve_chat(&env, "numes", "some-model", None, None).unwrap_err();
        assert!(err.contains("モデル一覧を確認できない"));
        let catalog = vec![obj(vec![("id", Json::Str("some-model".into()))])];
        assert!(resolve_chat(&env, "numes", "some-model", None, Some(&catalog)).is_ok());
        let err = resolve_chat(&env, "numes", "other", None, Some(&catalog)).unwrap_err();
        assert!(err.contains("Numes は free ティア"));
        // 設定が無ければ汎用エラー
        let env = env_from(&[]);
        let err = resolve_chat(&env, "groq", "m", None, None).unwrap_err();
        assert_eq!(err, "指定プロバイダーの設定がありません");
    }

    #[test]
    fn extract_answer_text_cases() {
        let data = parse_json_str(r#"{"choices": [{"message": {"content": " 回答 "}}]}"#).unwrap();
        assert_eq!(extract_answer_text(&data).unwrap(), "回答");
        let data = parse_json_str(
            r#"{"choices": [{"message": {"content": [{"type": "text", "text": "a"}, {"text": "b"}, {"type": "image"}]}}]}"#,
        )
        .unwrap();
        assert_eq!(extract_answer_text(&data).unwrap(), "a\nb");
        let data = parse_json_str(r#"{"choices": []}"#).unwrap();
        assert_eq!(
            extract_answer_text(&data).unwrap_err(),
            "回答本文がありません"
        );
        let data = parse_json_str(r#"{"choices": [{"message": {"content": "  "}}]}"#).unwrap();
        assert_eq!(extract_answer_text(&data).unwrap_err(), "回答本文が空です");
    }
}
