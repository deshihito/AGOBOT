//! LibreTranslate クライアントのリクエスト構築と応答解釈。
//! 元: core/general/libretranslate.py（LibreTranslateClient.translate /
//! health の前後処理）
//!
//! 対象外: HTTP の実送信。ここでは base_url / api_key の解決、
//! リクエスト body の組み立て、応答の解釈（エラー文の形式を含む）を
//! 移植する。

/// 既定の接続先（LIBRETRANSLATE_URL 未設定時）。
pub const DEFAULT_BASE_URL: &str = "http://127.0.0.1:18080";
pub const DEFAULT_TIMEOUT_SECONDS: f64 = 30.0;

/// クライアント設定（base_url は末尾の "/" を落として保持する）。
#[derive(Debug, Clone, PartialEq)]
pub struct LibreTranslateConfig {
    pub base_url: String,
    pub api_key: String,
    pub timeout_seconds: f64,
}

/// __init__ の解決規則: 引数 > 環境変数 > 既定値。
/// env_url / env_key は LIBRETRANSLATE_URL / LIBRETRANSLATE_API_KEY の値。
pub fn resolve_config(
    base_url: Option<&str>,
    api_key: Option<&str>,
    env_url: Option<&str>,
    env_key: Option<&str>,
) -> LibreTranslateConfig {
    let base = base_url
        .map(str::to_string)
        .unwrap_or_else(|| env_url.unwrap_or(DEFAULT_BASE_URL).to_string());
    LibreTranslateConfig {
        base_url: base.trim_end_matches('/').to_string(),
        api_key: api_key
            .map(str::to_string)
            .unwrap_or_else(|| env_key.unwrap_or("").to_string()),
        timeout_seconds: DEFAULT_TIMEOUT_SECONDS,
    }
}

/// translate のリクエスト先 URL。
pub fn translate_url(config: &LibreTranslateConfig) -> String {
    format!("{}/translate", config.base_url)
}

/// health のリクエスト先 URL。
pub fn languages_url(config: &LibreTranslateConfig) -> String {
    format!("{}/languages", config.base_url)
}

/// translate のリクエスト body（JSON 文字列）。
/// api_key が空でなければ "api_key" を含める。キー順は原本の dict 順
/// （q, source, target, format, api_key）。
pub fn translate_payload(
    config: &LibreTranslateConfig,
    text: &str,
    source: &str,
    target: &str,
    format: &str,
) -> String {
    let mut body = format!(
        "{{\"q\":{},\"source\":{},\"target\":{},\"format\":{}",
        json_string(text),
        json_string(source),
        json_string(target),
        json_string(format),
    );
    if !config.api_key.is_empty() {
        body += &format!(",\"api_key\":{}", json_string(&config.api_key));
    }
    body.push('}');
    body
}

/// 応答の解釈結果。
#[derive(Debug, Clone, PartialEq)]
pub enum TranslateOutcome {
    /// translatedText。
    Ok(String),
    /// LibreTranslateError のメッセージ。
    Error(String),
}

/// translate の応答解釈: HTTP 400 以上はエラー文、translatedText が
/// 文字列でなければ不正な応答としてエラーにする。
/// data_text は応答 JSON の表示（Python の f"{data}" 相当を呼び出し側が
/// 渡す。通常は JSON の再シリアライズ）。
pub fn interpret_response(
    status: u16,
    translated_text: Option<&str>,
    data_text: &str,
) -> TranslateOutcome {
    if status >= 400 {
        return TranslateOutcome::Error(format!(
            "LibreTranslate returned HTTP {status}: {data_text}"
        ));
    }
    match translated_text {
        Some(text) => TranslateOutcome::Ok(text.to_string()),
        None => TranslateOutcome::Error(format!(
            "LibreTranslate returned an invalid response: {data_text}"
        )),
    }
}

/// 接続失敗時のエラー文（LibreTranslateError "Could not reach ..."）。
pub fn unreachable_message(config: &LibreTranslateConfig) -> String {
    format!("Could not reach LibreTranslate at {}", config.base_url)
}

/// health: ステータスが 400 未満なら true。
pub fn is_healthy(status: u16) -> bool {
    status < 400
}

fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn config_resolution() {
        // オラクル lt_default / lt_custom
        let config = resolve_config(None, None, None, None);
        assert_eq!(config.base_url, "http://127.0.0.1:18080");
        assert_eq!(config.api_key, "");
        assert_eq!(config.timeout_seconds, 30.0);
        let config = resolve_config(Some("http://example.com:5000/"), Some("k"), None, None);
        assert_eq!(config.base_url, "http://example.com:5000");
        assert_eq!(config.api_key, "k");
        // 環境変数フォールバックと引数の優先
        let config = resolve_config(None, None, Some("http://env:1/"), Some("envkey"));
        assert_eq!(config.base_url, "http://env:1");
        assert_eq!(config.api_key, "envkey");
        let config = resolve_config(Some("http://arg:2"), None, Some("http://env:1"), None);
        assert_eq!(config.base_url, "http://arg:2");
    }

    #[test]
    fn payload_and_urls() {
        let config = resolve_config(None, None, None, None);
        assert_eq!(translate_url(&config), "http://127.0.0.1:18080/translate");
        assert_eq!(languages_url(&config), "http://127.0.0.1:18080/languages");
        assert_eq!(
            translate_payload(&config, "こんにちは", "ja", "en", "text"),
            "{\"q\":\"こんにちは\",\"source\":\"ja\",\"target\":\"en\",\"format\":\"text\"}"
        );
        let keyed = resolve_config(None, Some("secret"), None, None);
        assert_eq!(
            translate_payload(&keyed, "hi", "auto", "ja", "text"),
            "{\"q\":\"hi\",\"source\":\"auto\",\"target\":\"ja\",\"format\":\"text\",\"api_key\":\"secret\"}"
        );
    }

    #[test]
    fn response_interpretation() {
        assert_eq!(
            interpret_response(200, Some("Hello"), "{}"),
            TranslateOutcome::Ok("Hello".to_string())
        );
        assert_eq!(
            interpret_response(500, None, "{'error': 'x'}"),
            TranslateOutcome::Error("LibreTranslate returned HTTP 500: {'error': 'x'}".to_string())
        );
        assert_eq!(
            interpret_response(200, None, "{'foo': 1}"),
            TranslateOutcome::Error(
                "LibreTranslate returned an invalid response: {'foo': 1}".to_string()
            )
        );
        let config = resolve_config(None, None, None, None);
        assert_eq!(
            unreachable_message(&config),
            "Could not reach LibreTranslate at http://127.0.0.1:18080"
        );
        assert!(is_healthy(200));
        assert!(is_healthy(399));
        assert!(!is_healthy(400));
    }
}
