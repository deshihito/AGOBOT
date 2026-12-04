//! viewslopper のサーバー側処理（URL取得とLLM診断の呼び出し）。
//!
//! 原本: deshihito/BOT web/lib/viewslopper/viewslopper-server.ts
//! LLM 呼び出し自体は web 共通の DeepAI Code クライアント（原本 lib/deepai-code.ts）
//! を使う: キー管理・レーン探査・free ティアのモデル選別はサービス間で共通。
//! ここが持つのは「URLを安全に取りに行く」部分と、DeepAI Code クライアントの
//! Rust 実装（原本 lib/deepai-code.ts の該当部分）。
//!
//! 実接続はテストしない。ページ取得・DNS・LLM は注入可能な境界
//! （ViewHttp / DnsResolver / DeepaiClient トレイト）に分け、テストは
//! モックで検証する。

use std::future::Future;
use std::sync::Mutex;
use std::time::Duration;

use base64::Engine as _;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::weblib::viewslopper::{
    build_assess_messages, build_diagnosis_messages, build_rule_diagnosis, compose_appearance,
    compose_assessed, compute_text_stats, empty_ux_signals, extract_page, is_private_ip_literal,
    merge_assessments, needs_render_fallback, parse_assess_json, parse_diagnosis_json,
    resolve_url_reference, validate_view_url, AppearanceResult, ChatMessage, ComposedAssessment,
    DiagnosisItem, PageData, ViewScore, APPEARANCE_PROMPT, MAX_SCORE_TEXT_CHARS,
};

const FETCH_TIMEOUT_MS: u64 = 10_000;
const MAX_RESPONSE_BYTES: usize = 2_000_000;
const MAX_REDIRECTS: usize = 3;
// 取得はブラウザ UA で行う。自前 UA だと大手サイトが軽量版（リンクや見出しを
// 大幅に削った変種）を返し、構造シグナルが実物とかけ離れる（実測: Yahoo の
// リンク数 49 → ブラウザ UA では 129）。診断の材料は実物の HTML が前提。
const USER_AGENT: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0 Safari/537.36";
const RENDER_TIMEOUT_MS: u64 = 20_000;
const MAX_SCREENSHOT_BYTES: usize = 6_000_000;

/// 原本の ViewFetchError。ルート側はこの型だけを 422 に変換する。
#[derive(Debug, Clone, PartialEq)]
pub struct ViewFetchError(pub String);

impl std::fmt::Display for ViewFetchError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for ViewFetchError {}

fn fetch_error(message: &str) -> ViewFetchError {
    ViewFetchError(message.to_string())
}

// ---- 注入可能な HTTP / DNS 境界 ----

/// HTTP GET の生応答（リダイレクト追従は follow フラグで切り替える）。
#[derive(Debug, Clone)]
pub struct RawResponse {
    pub status: u16,
    pub content_type: Option<String>,
    pub location: Option<String>,
    /// リダイレクト追従後の最終 URL。
    pub final_url: String,
    pub body: Vec<u8>,
}

/// ページ取得の注入境界。実物は ReqwestViewHttp、テストはモック。
pub trait ViewHttp: Send + Sync {
    fn get(
        &self,
        url: &str,
        headers: Vec<(String, String)>,
        timeout_ms: u64,
        follow_redirects: bool,
    ) -> impl Future<Output = Result<RawResponse, String>> + Send;
}

/// 名前解決の注入境界。
pub trait DnsResolver: Send + Sync {
    fn resolve(&self, hostname: &str) -> impl Future<Output = Result<Vec<String>, String>> + Send;
}

/// reqwest による実 HTTP 実装。
pub struct ReqwestViewHttp {
    follow: reqwest::Client,
    no_follow: reqwest::Client,
}

impl ReqwestViewHttp {
    pub fn new() -> Self {
        let follow = reqwest::Client::builder()
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let no_follow = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self { follow, no_follow }
    }
}

impl Default for ReqwestViewHttp {
    fn default() -> Self {
        Self::new()
    }
}

impl ViewHttp for ReqwestViewHttp {
    async fn get(
        &self,
        url: &str,
        headers: Vec<(String, String)>,
        timeout_ms: u64,
        follow_redirects: bool,
    ) -> Result<RawResponse, String> {
        let client = if follow_redirects {
            &self.follow
        } else {
            &self.no_follow
        };
        let mut request = client.get(url).timeout(Duration::from_millis(timeout_ms));
        for (name, value) in headers {
            request = request.header(name, value);
        }
        let response = request.send().await.map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let content_type = response
            .headers()
            .get(reqwest::header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let location = response
            .headers()
            .get(reqwest::header::LOCATION)
            .and_then(|v| v.to_str().ok())
            .map(|s| s.to_string());
        let final_url = response.url().to_string();
        let body = response.bytes().await.map_err(|e| e.to_string())?.to_vec();
        Ok(RawResponse {
            status,
            content_type,
            location,
            final_url,
            body,
        })
    }
}

/// tokio の名前解決による実 DNS 実装。
pub struct SystemDns;

impl DnsResolver for SystemDns {
    async fn resolve(&self, hostname: &str) -> Result<Vec<String>, String> {
        // IP リテラルはそのまま返す（lookup_host も同じ挙動）
        let addrs = tokio::net::lookup_host((hostname, 80))
            .await
            .map_err(|e| e.to_string())?;
        Ok(addrs.map(|a| a.ip().to_string()).collect())
    }
}

/// 名前解決の結果にプライベート宛先が混ざっていないか確認する（SSRF対策）。
async fn assert_public_host<D: DnsResolver>(dns: &D, hostname: &str) -> Result<(), ViewFetchError> {
    if is_private_ip_literal(hostname) {
        return Err(fetch_error(
            "そのURLは診断できない。公開ページを出せ、逃げるな。",
        ));
    }
    let records = dns
        .resolve(hostname)
        .await
        .map_err(|_| fetch_error("URL先に接続できませんでした。"))?;
    if records.is_empty() || records.iter().any(|r| is_private_ip_literal(r)) {
        return Err(fetch_error(
            "そのURLは診断できない。公開ページを出せ、逃げるな。",
        ));
    }
    Ok(())
}

/// URL のページを取得して PageData にする。リダイレクトは最大3回まで、
/// 飛び先も含めて毎回検証（validate_view_url＋名前解決チェック）を通す。
/// サイズ上限・タイムアウト・対応Content-Type（HTML/プレーンテキスト）もここで守る。
pub async fn fetch_page_with<H: ViewHttp, D: DnsResolver>(
    http: &H,
    dns: &D,
    raw_url: &str,
) -> Result<PageData, ViewFetchError> {
    let mut current = validate_view_url(Some(&Value::String(raw_url.to_string())))
        .ok_or_else(|| fetch_error("URLを確認してください。"))?;
    for hop in 0..=MAX_REDIRECTS {
        let parsed = crate::weblib::viewslopper::parse_url(&current)
            .ok_or_else(|| fetch_error("URLを確認してください。"))?;
        // IPv6 リテラルは角括弧を外して解決する
        let hostname = parsed
            .host
            .strip_prefix('[')
            .and_then(|h| h.strip_suffix(']'))
            .unwrap_or(&parsed.host)
            .to_string();
        assert_public_host(dns, &hostname).await?;
        let response = http
            .get(
                &current,
                vec![
                    ("User-Agent".to_string(), USER_AGENT.to_string()),
                    (
                        "Accept".to_string(),
                        "text/html,application/xhtml+xml,text/plain".to_string(),
                    ),
                ],
                FETCH_TIMEOUT_MS,
                false,
            )
            .await
            .map_err(|_| fetch_error("URL先に接続できませんでした。"))?;
        if (300..400).contains(&response.status) {
            let location = response.location.clone();
            if location.is_none() || hop == MAX_REDIRECTS {
                return Err(fetch_error("リダイレクトが多すぎます。"));
            }
            let joined =
                resolve_url_reference(&current, location.as_deref().unwrap()).unwrap_or_default();
            let next = validate_view_url(Some(&Value::String(joined))).ok_or_else(|| {
                fetch_error("そのURLは診断できない。公開ページを出せ、逃げるな。")
            })?;
            current = next;
            continue;
        }
        if !(200..300).contains(&response.status) {
            return Err(fetch_error(&format!(
                "ページを取得できませんでした（{}）。",
                response.status
            )));
        }
        let content_type = response.content_type.clone().unwrap_or_default();
        if response.body.len() > MAX_RESPONSE_BYTES {
            return Err(fetch_error("ページが大きすぎます。"));
        }
        let body_text = String::from_utf8_lossy(&response.body).into_owned();
        if content_type.contains("text/plain") {
            return Ok(PageData {
                url: current,
                title: String::new(),
                description: String::new(),
                headings: Vec::new(),
                text: body_text.chars().take(MAX_SCORE_TEXT_CHARS).collect(),
                ux: empty_ux_signals(),
                rendered: false,
            });
        }
        if !content_type.contains("html") {
            return Err(fetch_error("HTMLページだけが対象だ。それ以外は門前払い。"));
        }
        let page = extract_page(&body_text, &current);
        // SPA の殻しか取れていない場合は、描画経由で本文を取り直す。
        // 直接取得の UX シグナル（元の HTML 構造から数えたもの）はそのまま使う。
        if needs_render_fallback(&body_text, page.text.chars().count()) {
            if let Some(rendered) = fetch_rendered_with(http, &current).await {
                if rendered.text.chars().count() > page.text.chars().count() {
                    return Ok(PageData {
                        title: if page.title.is_empty() {
                            rendered.title
                        } else {
                            page.title.clone()
                        },
                        headings: rendered.headings,
                        text: rendered.text,
                        rendered: true,
                        ..page
                    });
                }
            }
        }
        return Ok(page);
    }
    Err(fetch_error("ページを取得できませんでした。"))
}

#[derive(Debug, Clone, PartialEq)]
pub struct RenderedText {
    pub title: String,
    pub headings: Vec<String>,
    pub text: String,
}

/// r.jina.ai の Markdown 応答を分解する純関数。
pub fn parse_rendered_markdown(raw: &str) -> Option<RenderedText> {
    let mut text = raw;
    if let Some(marker) = text.find("Markdown Content:") {
        text = &text[marker + "Markdown Content:".len()..];
    }
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let title = text
        .lines()
        .find_map(|line| line.strip_prefix("Title:").map(|t| t.trim().to_string()))
        .filter(|t| !t.is_empty())
        .or_else(|| {
            text.lines()
                .find_map(|line| line.strip_prefix("# ").map(|t| t.trim().to_string()))
        })
        .unwrap_or_default();
    let headings: Vec<String> = text
        .lines()
        .filter_map(|line| {
            let stripped = line
                .strip_prefix("## ")
                .or_else(|| line.strip_prefix("# "))?;
            Some(stripped.trim().chars().take(120).collect::<String>())
        })
        .take(30)
        .collect();
    Some(RenderedText {
        title,
        headings,
        text: text.chars().take(MAX_SCORE_TEXT_CHARS).collect(),
    })
}

/// JavaScript 描画後のテキストを外部リーダー（r.jina.ai）経由で取る。
/// 自前でヘッドレスブラウザを持たないための割り切りで、失敗したら None
/// （呼び出し側は直接取得の結果で続行する）。返すのは本文テキストと
/// Markdown 見出しから拾ったタイトル・見出しだけ。
pub async fn fetch_rendered_with<H: ViewHttp>(http: &H, url: &str) -> Option<RenderedText> {
    let response = http
        .get(
            &format!("https://r.jina.ai/{url}"),
            vec![
                ("User-Agent".to_string(), USER_AGENT.to_string()),
                ("Accept".to_string(), "text/plain".to_string()),
            ],
            RENDER_TIMEOUT_MS,
            true,
        )
        .await
        .ok()?;
    if !(200..300).contains(&response.status) {
        return None;
    }
    if response.body.len() > MAX_RESPONSE_BYTES {
        return None;
    }
    let text = String::from_utf8_lossy(&response.body).into_owned();
    parse_rendered_markdown(&text)
}

#[derive(Debug, Clone, PartialEq)]
pub struct Screenshot {
    pub data_url: String,
    pub screenshot_url: String,
}

/// 描画後のスクリーンショットを r.jina.ai から取る。本文の描画取得と同じ提供元で、
/// 見出しテキストではなく画像そのものを返す経路。失敗したら None。
/// screenshot_url は署名付きで数時間で失効する（結果画面での即時表示用）。
pub async fn fetch_screenshot_with<H: ViewHttp>(http: &H, url: &str) -> Option<Screenshot> {
    let response = http
        .get(
            &format!("https://r.jina.ai/{url}"),
            vec![
                ("User-Agent".to_string(), USER_AGENT.to_string()),
                ("x-respond-with".to_string(), "screenshot".to_string()),
            ],
            RENDER_TIMEOUT_MS,
            true,
        )
        .await
        .ok()?;
    if !(200..300).contains(&response.status) {
        return None;
    }
    if response.body.is_empty() || response.body.len() > MAX_SCREENSHOT_BYTES {
        return None;
    }
    let content_type = response.content_type.clone().unwrap_or_default();
    if !content_type.starts_with("image/") {
        return None;
    }
    let mime = content_type.split(';').next().unwrap_or("").to_string();
    Some(Screenshot {
        data_url: format!(
            "data:{mime};base64,{}",
            base64::engine::general_purpose::STANDARD.encode(&response.body)
        ),
        screenshot_url: response.final_url,
    })
}

// ---- DeepAI Code クライアント（原本 lib/deepai-code.ts の該当部分） ----
// - 上流は https://api.deepai.org/deepai_code（OpenAI 互換 chat/completions）
// - 認証は Authorization ではなく Api-Key ヘッダ
// - 毎日の無料枠 (Theos) の付与にはマシン指紋ヘッダが必要
//   （生のマシンIDは送らず、sha256 化した hex だけを送る）
// - 課金レーン版数 X-DeepAI-Code-Theos は候補を探査してキャッシュする
// - AGO に載せるのは free ティア（theosPerRequest が 0）のモデルだけ。
//   目録で確認できないモデルは上流へ送らない（フェイルクローズ）
// API キーが未設定なら呼び出し側がルールベース版にフォールバックする。

pub const DEEPAI_DEFAULT_MODEL: &str = "muse-ember";
const DEEPAI_REQUEST_TIMEOUT_MS: u64 = 30_000;
// 課金レーン版数の探査順（Bot 側 LANE_CANDIDATES と同じ）。
const LANE_CANDIDATES: &[&str] = &["4", "5", "6", "8", "12", "3", "2"];
const DEEPAI_USER_AGENT: &str = "AGO-BOT/deepai-code-route";
const SYSTEM_FALLBACK: &str =
    "あなたはDiscord上の親切なアシスタントです。日本語で簡潔かつ正確に回答してください。";

#[derive(Debug, Clone, PartialEq)]
pub struct DeepaiModel {
    pub id: String,
    pub name: String,
    pub supports_images: bool,
}

/// LLM 呼び出しの注入境界。実物は ReqwestDeepaiClient、テストはモック。
pub trait DeepaiClient: Send + Sync {
    /// API キーが設定されているか（原本 deepaiApiKeys().length > 0）。
    fn has_keys(&self) -> bool;
    /// Chat Completions を1回実行して本文を返す（原本 deepaiChat）。
    fn chat(
        &self,
        messages: Vec<Value>,
        max_tokens: u32,
    ) -> impl Future<Output = Result<String, String>> + Send;
    /// 画像入力チャット（原本 deepaiImageChat）。全モデル失敗時は None。
    fn image_chat(
        &self,
        data_url: &str,
        prompt: &str,
        max_tokens: u32,
        timeout_ms: u64,
        model_override: Option<&str>,
    ) -> impl Future<Output = Option<String>> + Send;
}

/// ChatMessage（テキスト）を OpenAI 互換の JSON メッセージにする。
pub fn text_messages(messages: &[ChatMessage]) -> Vec<Value> {
    messages
        .iter()
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect()
}

/// マシン指紋（原本 machineFingerprint）。読めない環境では空文字。
pub fn machine_fingerprint() -> String {
    for path in ["/sys/class/dmi/id/product_uuid", "/etc/machine-id"] {
        if let Ok(raw) = std::fs::read_to_string(path) {
            let cleaned: String = raw
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_lowercase();
            if !cleaned.is_empty() {
                let digest = Sha256::digest(cleaned.as_bytes());
                return digest.iter().map(|b| format!("{b:02x}")).collect();
            }
        }
    }
    String::new()
}

/// JS の Number(String(v)) 相当で free（theosPerRequest === 0）判定する。
fn is_free(theos_per_request: Option<&Value>) -> bool {
    let s = match theos_per_request {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        Some(Value::Bool(b)) => b.to_string(),
        Some(Value::Null) | None => "null".to_string(),
        Some(_) => return false,
    };
    if s.is_empty() {
        return false;
    }
    match s.parse::<f64>() {
        Ok(v) => v.is_finite() && v == 0.0,
        Err(_) => false,
    }
}

/// 原本 parseModels: free ティアだけを残し、id 昇順に並べる。
pub fn parse_models(payload: &Value) -> Vec<DeepaiModel> {
    let raw = if let Some(arr) = payload.as_array() {
        Some(arr.clone())
    } else {
        payload
            .get("data")
            .or_else(|| payload.get("models"))
            .and_then(|v| v.as_array().cloned())
    };
    let Some(raw) = raw else { return Vec::new() };
    let mut models: Vec<DeepaiModel> = Vec::new();
    for item in &raw {
        let Some(rec) = item.as_object() else {
            continue;
        };
        let id = rec
            .get("id")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .unwrap_or_default();
        if id.is_empty() {
            continue;
        }
        if rec
            .get("api")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_lowercase())
            .as_deref()
            == Some("openai-responses")
        {
            continue;
        }
        if !is_free(rec.get("theosPerRequest")) {
            continue;
        }
        let inputs: Vec<String> = rec
            .get("input")
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(|v| v.as_str().map(|s| s.to_lowercase()))
                    .collect()
            })
            .unwrap_or_default();
        models.push(DeepaiModel {
            name: rec
                .get("name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(&id)
                .to_string(),
            supports_images: inputs
                .iter()
                .any(|v| ["image", "images", "vision"].contains(&v.as_str())),
            id,
        });
    }
    models.sort_by(|a, b| a.id.cmp(&b.id));
    models
}

/// 原本 extractContent: choices[0].message.content を取り出す。
pub fn extract_content(data: &Value) -> String {
    let Some(choices) = data.get("choices").and_then(|v| v.as_array()) else {
        return String::new();
    };
    let Some(first) = choices.first() else {
        return String::new();
    };
    let content = first.get("message").and_then(|m| m.get("content"));
    match content {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|p| p.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

/// 先頭が system/developer でなければフォールバック system を差す（原本 ensureSystemMessage）。
fn ensure_system_message(messages: Vec<Value>) -> Vec<Value> {
    let first_role = messages
        .first()
        .and_then(|m| m.get("role"))
        .and_then(|r| r.as_str())
        .map(|r| r.to_lowercase());
    if matches!(first_role.as_deref(), Some("system") | Some("developer")) {
        return messages;
    }
    let mut out = vec![json!({ "role": "system", "content": SYSTEM_FALLBACK })];
    out.extend(messages);
    out
}

/// reqwest による DeepAI Code 実クライアント。レーンと目録はキャッシュする。
pub struct ReqwestDeepaiClient {
    base_url: String,
    api_key: Option<String>,
    instance_id: String,
    http: reqwest::Client,
    lane_cache: Mutex<Option<String>>,
    models_cache: Mutex<Vec<DeepaiModel>>,
}

impl ReqwestDeepaiClient {
    pub fn from_config(config: &Config) -> Self {
        // 原本 INSTANCE_ID = randomBytes(16).toString("hex")。
        // ここでは時刻と PID から sha256 で 32 hex 字を作る（秘密ではない識別子）。
        let seed = format!(
            "{}:{}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0),
            std::process::id()
        );
        let digest = Sha256::digest(seed.as_bytes());
        let instance_id: String = digest[..16].iter().map(|b| format!("{b:02x}")).collect();
        Self {
            base_url: config.deepai_base_url(),
            api_key: config.deepai_api_key().map(|s| s.to_string()),
            instance_id,
            http: reqwest::Client::new(),
            lane_cache: Mutex::new(None),
            models_cache: Mutex::new(Vec::new()),
        }
    }

    fn build_headers(&self, lane: Option<&str>) -> Vec<(String, String)> {
        let mut headers = vec![
            (
                "Api-Key".to_string(),
                self.api_key.clone().unwrap_or_default(),
            ),
            ("User-Agent".to_string(), DEEPAI_USER_AGENT.to_string()),
            (
                "X-DeepAI-Code-Instance".to_string(),
                self.instance_id.clone(),
            ),
            ("Content-Type".to_string(), "application/json".to_string()),
        ];
        let fingerprint = machine_fingerprint();
        if !fingerprint.is_empty() {
            headers.push(("X-DeepAI-Code-Machine".to_string(), fingerprint));
        }
        if let Some(lane) = lane {
            headers.push(("X-DeepAI-Code-Theos".to_string(), lane.to_string()));
        }
        headers
    }

    async fn request_json(
        &self,
        method: &str,
        path: &str,
        lane: Option<&str>,
        body: Option<&Value>,
        timeout_ms: u64,
    ) -> Result<(u16, Value), String> {
        let mut request = self
            .http
            .request(
                method.parse().map_err(|_| "method".to_string())?,
                format!("{}{}", self.base_url, path),
            )
            .timeout(Duration::from_millis(timeout_ms));
        for (name, value) in self.build_headers(lane) {
            request = request.header(name, value);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request.send().await.map_err(|e| e.to_string())?;
        let status = response.status().as_u16();
        let data: Value = response.json().await.unwrap_or(Value::Null);
        Ok((status, data))
    }

    /// 原本 resolveLane: キャッシュ済みレーンを試し、426 なら候補を順に探査する。
    async fn resolve_lane(&self, timeout_ms: u64) -> Result<(String, Vec<DeepaiModel>), String> {
        let api_key = self
            .api_key
            .clone()
            .ok_or_else(|| "DEEPAI_API_KEY が設定されていません。".to_string())?;
        let _ = api_key;
        let cached = self.lane_cache.lock().unwrap().clone();
        if let Some(lane) = cached {
            let (status, data) = self
                .request_json("GET", "/deepai_code/models", Some(&lane), None, timeout_ms)
                .await?;
            if status != 426 {
                if status >= 400 {
                    return Err(format!("DeepAI Code API error {status}"));
                }
                let models = parse_models(&data);
                *self.models_cache.lock().unwrap() = models.clone();
                return Ok((lane, models));
            }
            *self.lane_cache.lock().unwrap() = None;
        }
        for candidate in LANE_CANDIDATES {
            let (status, data) = self
                .request_json(
                    "GET",
                    "/deepai_code/models",
                    Some(candidate),
                    None,
                    timeout_ms,
                )
                .await?;
            if status == 426 {
                continue;
            }
            if status >= 400 {
                return Err(format!("DeepAI Code API error {status}"));
            }
            *self.lane_cache.lock().unwrap() = Some(candidate.to_string());
            let models = parse_models(&data);
            *self.models_cache.lock().unwrap() = models.clone();
            return Ok((candidate.to_string(), models));
        }
        Err("DeepAI Codeの課金レーン版数を特定できませんでした。".to_string())
    }

    /// free ティアのモデル目録を取得する。キー未設定・失敗時は空（原本 fetchFreeModels）。
    pub async fn fetch_free_models(&self, timeout_ms: u64) -> Vec<DeepaiModel> {
        if self.api_key.is_none() {
            return Vec::new();
        }
        match self.resolve_lane(timeout_ms).await {
            Ok((_, models)) => models,
            Err(_) => Vec::new(),
        }
    }

    /// 原本 deepaiChatCompletion: free 目録で確認できたモデルだけを送る。
    async fn chat_completion(
        &self,
        messages: Vec<Value>,
        max_tokens: u32,
        timeout_ms: u64,
        model: Option<&str>,
    ) -> Result<Value, String> {
        if self.api_key.is_none() {
            return Err("DEEPAI_API_KEY が設定されていません。".to_string());
        }
        let model = model
            .map(|m| m.trim())
            .filter(|m| !m.is_empty())
            .unwrap_or(DEEPAI_DEFAULT_MODEL);
        let (lane, models) = self.resolve_lane(timeout_ms).await?;
        let catalog = if !models.is_empty() {
            models
        } else {
            self.models_cache.lock().unwrap().clone()
        };
        if catalog.is_empty() {
            return Err(
                "DeepAI Codeのモデル一覧を確認できないため、実行できませんでした。".to_string(),
            );
        }
        if !catalog.iter().any(|m| m.id == model) {
            return Err(format!(
                "モデル {model} は AGO では使えません（free ティアのみ利用可）。"
            ));
        }
        let payload = json!({
            "model": model,
            "messages": ensure_system_message(messages),
            "max_tokens": max_tokens,
            "stream": false,
        });
        let (status, data) = self
            .request_json(
                "POST",
                "/deepai_code/chat/completions",
                Some(&lane),
                Some(&payload),
                timeout_ms,
            )
            .await?;
        if status == 426 {
            *self.lane_cache.lock().unwrap() = None;
            let (retry_lane, _) = self.resolve_lane(timeout_ms).await?;
            let (second_status, second_data) = self
                .request_json(
                    "POST",
                    "/deepai_code/chat/completions",
                    Some(&retry_lane),
                    Some(&payload),
                    timeout_ms,
                )
                .await?;
            if second_status >= 400 {
                return Err(format!("DeepAI Code API error {second_status}"));
            }
            if !second_data.is_object() {
                return Err("DeepAI Codeの応答形式が不正です。".to_string());
            }
            return Ok(second_data);
        }
        if status >= 400 {
            return Err(format!("DeepAI Code API error {status}"));
        }
        if !data.is_object() {
            return Err("DeepAI Codeの応答形式が不正です。".to_string());
        }
        Ok(data)
    }

    async fn deepai_chat(
        &self,
        messages: Vec<Value>,
        max_tokens: u32,
        timeout_ms: u64,
        model: Option<&str>,
    ) -> Result<String, String> {
        let data = self
            .chat_completion(messages, max_tokens, timeout_ms, model)
            .await?;
        let content = extract_content(&data);
        if content.is_empty() {
            return Err("DeepAI Code の応答に回答本文がありませんでした。".to_string());
        }
        Ok(content)
    }
}

impl DeepaiClient for ReqwestDeepaiClient {
    fn has_keys(&self) -> bool {
        self.api_key.is_some()
    }

    async fn chat(&self, messages: Vec<Value>, max_tokens: u32) -> Result<String, String> {
        self.deepai_chat(messages, max_tokens, DEEPAI_REQUEST_TIMEOUT_MS, None)
            .await
    }

    async fn image_chat(
        &self,
        data_url: &str,
        prompt: &str,
        max_tokens: u32,
        timeout_ms: u64,
        model_override: Option<&str>,
    ) -> Option<String> {
        if !self.has_keys() {
            return None;
        }
        let models = self.fetch_free_models(timeout_ms).await;
        let vision_ids: Vec<String> = models
            .iter()
            .filter(|m| m.supports_images)
            .map(|m| m.id.clone())
            .collect();
        let mut candidates: Vec<String> = Vec::new();
        if let Some(over) = model_override {
            candidates.push(over.to_string());
        }
        for id in vision_ids {
            if !candidates.contains(&id) {
                candidates.push(id);
            }
        }
        for model in candidates {
            let messages = vec![json!({
                "role": "user",
                "content": [
                    { "type": "text", "text": prompt },
                    { "type": "image_url", "image_url": { "url": data_url } },
                ],
            })];
            match self
                .deepai_chat(messages, max_tokens, timeout_ms, Some(&model))
                .await
            {
                Ok(content) if !content.is_empty() => return Some(content),
                _ => continue,
            }
        }
        None
    }
}

// ---- 採点・診断・外観（原本 assess / diagnose / assessAppearance） ----

async fn run_assess_once<C: DeepaiClient>(
    client: &C,
    messages: Vec<Value>,
) -> Option<crate::weblib::viewslopper::LlmAssessment> {
    match client.chat(messages, 2200).await {
        Ok(raw) => parse_assess_json(&raw),
        Err(_) => None,
    }
}

/// LLM 主採点。判断（次元・UX軸のスコアと根拠）は LLM が行い、合計の集計は
/// compose_assessed が決定的に行う。キーが無い・応答が不正・失敗した場合は
/// None を返し、呼び出し側が従来の決定的採点＋診断にフォールバックする。
pub async fn assess_with<C: DeepaiClient>(
    client: &C,
    page: &PageData,
    heuristic: &ViewScore,
) -> Option<ComposedAssessment> {
    if !client.has_keys() {
        return None;
    }
    let messages = text_messages(&build_assess_messages(page, heuristic));
    // 同じページでも実行ごとに点がブレるため、2回並行で採って平均を採用する
    // （片方だけ成功したらその1回分で成立させる）。
    let (first, second) = tokio::join!(
        run_assess_once(client, messages.clone()),
        run_assess_once(client, messages)
    );
    let parsed = match (first, second) {
        (Some(a), Some(b)) => Some(merge_assessments(&a, &b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    let Some(parsed) = parsed else {
        tracing::error!("viewslopper: assess failed (both runs unusable)");
        return None;
    };
    Some(compose_assessed(
        &parsed,
        heuristic,
        compute_text_stats(&page.text).as_ref(),
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub struct AppearanceOutcome {
    pub result: AppearanceResult,
    pub screenshot_url: String,
}

/// 外観採点: スクリーンショット取得 → vision モデルが4軸を採点 → コードが集計。
/// 取得や採点ができなければ None（画面では外観セクションを出さない）。
pub async fn assess_appearance_with<H: ViewHttp, C: DeepaiClient>(
    http: &H,
    client: &C,
    page: &PageData,
    vision_model_override: Option<&str>,
) -> Option<AppearanceOutcome> {
    if !client.has_keys() {
        return None;
    }
    let shot = fetch_screenshot_with(http, &page.url).await?;
    let raw = client
        .image_chat(
            &shot.data_url,
            APPEARANCE_PROMPT,
            900,
            45_000,
            vision_model_override,
        )
        .await?;
    let result = compose_appearance(&raw)?;
    Some(AppearanceOutcome {
        result,
        screenshot_url: shot.screenshot_url,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct DiagnoseOutcome {
    pub items: Vec<DiagnosisItem>,
    pub llm: bool,
}

/// LLM（DeepAI Code）で診断文を作る。キーがない・失敗・形式崩れのときは
/// ルールベース診断に落とす（スコアはどちらでも同じ決定的計算のもの）。
/// LLM 主採点（assess）が成功した場合はこちらは使わない。
pub async fn diagnose_with<C: DeepaiClient>(
    client: &C,
    page: &PageData,
    score: &ViewScore,
) -> DiagnoseOutcome {
    if !client.has_keys() {
        return DiagnoseOutcome {
            items: build_rule_diagnosis(score),
            llm: false,
        };
    }
    match client
        .chat(text_messages(&build_diagnosis_messages(page, score)), 1200)
        .await
    {
        Ok(raw) => {
            if let Some(items) = parse_diagnosis_json(&raw) {
                return DiagnoseOutcome { items, llm: true };
            }
        }
        Err(error) => {
            tracing::error!("viewslopper: DeepAI call failed: {error}");
        }
    }
    DiagnoseOutcome {
        items: build_rule_diagnosis(score),
        llm: false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::weblib::viewslopper::{extract_page, score_page, validate_view_url, DimensionKey};
    use std::collections::HashMap;
    use std::sync::Mutex as StdMutex;

    /// URL → 応答の固定テーブルで応えるモック HTTP。
    struct MockHttp {
        routes: StdMutex<HashMap<String, RawResponse>>,
    }

    impl MockHttp {
        fn new() -> Self {
            Self {
                routes: StdMutex::new(HashMap::new()),
            }
        }
        fn add(&self, url: &str, response: RawResponse) {
            self.routes
                .lock()
                .unwrap()
                .insert(url.to_string(), response);
        }
    }

    impl ViewHttp for MockHttp {
        async fn get(
            &self,
            url: &str,
            _headers: Vec<(String, String)>,
            _timeout_ms: u64,
            _follow: bool,
        ) -> Result<RawResponse, String> {
            self.routes
                .lock()
                .unwrap()
                .get(url)
                .cloned()
                .ok_or_else(|| "connection failed".to_string())
        }
    }

    struct MockDns;

    impl DnsResolver for MockDns {
        async fn resolve(&self, hostname: &str) -> Result<Vec<String>, String> {
            if hostname == "bad.example.com" {
                return Ok(vec!["192.168.0.1".to_string()]);
            }
            Ok(vec!["93.184.216.34".to_string()])
        }
    }

    fn html_response(body: &str) -> RawResponse {
        RawResponse {
            status: 200,
            content_type: Some("text/html; charset=utf-8".to_string()),
            location: None,
            final_url: "https://example.com/".to_string(),
            body: body.as_bytes().to_vec(),
        }
    }

    #[tokio::test]
    async fn fetch_page_extracts_html() {
        let http = MockHttp::new();
        http.add(
            "https://example.com/",
            html_response("<html lang=\"ja\"><head><title>題</title></head><body><h1>見出し</h1><p>本文テキストです。内容があります。</p></body></html>"),
        );
        let page = fetch_page_with(&http, &MockDns, "https://example.com/")
            .await
            .expect("取得できるはず");
        assert_eq!(page.title, "題");
        assert!(page.text.contains("本文テキスト"));
        assert!(!page.rendered);
    }

    #[tokio::test]
    async fn fetch_page_rejects_private_dns() {
        let http = MockHttp::new();
        let error = fetch_page_with(&http, &MockDns, "https://bad.example.com/")
            .await
            .expect_err("プライベート宛先は弾く");
        assert_eq!(
            error.0,
            "そのURLは診断できない。公開ページを出せ、逃げるな。"
        );
    }

    #[tokio::test]
    async fn fetch_page_follows_redirect_and_revalidates() {
        let http = MockHttp::new();
        http.add(
            "https://example.com/",
            RawResponse {
                status: 302,
                content_type: None,
                location: Some("/next".to_string()),
                final_url: "https://example.com/".to_string(),
                body: Vec::new(),
            },
        );
        let mut next = html_response(
            "<html><body><h1>移動先</h1><p>中身のある本文テキスト。</p></body></html>",
        );
        next.final_url = "https://example.com/next".to_string();
        http.add("https://example.com/next", next);
        let page = fetch_page_with(&http, &MockDns, "https://example.com/")
            .await
            .expect("リダイレクト先を取得できるはず");
        assert_eq!(page.url, "https://example.com/next");
        assert!(page.text.contains("中身のある本文"));
    }

    #[tokio::test]
    async fn fetch_page_rejects_non_html() {
        let http = MockHttp::new();
        http.add(
            "https://example.com/",
            RawResponse {
                status: 200,
                content_type: Some("application/json".to_string()),
                location: None,
                final_url: "https://example.com/".to_string(),
                body: b"{}".to_vec(),
            },
        );
        let error = fetch_page_with(&http, &MockDns, "https://example.com/")
            .await
            .expect_err("JSON は門前払い");
        assert_eq!(error.0, "HTMLページだけが対象だ。それ以外は門前払い。");
    }

    #[tokio::test]
    async fn fetch_page_uses_render_fallback_for_spa_shell() {
        let http = MockHttp::new();
        let shell = "<html><head><title>SPA</title></head><body><div id=\"root\"></div><script src=\"a.js\"></script><script src=\"b.js\"></script><script src=\"c.js\"></script></body></html>";
        http.add("https://example.com/", html_response(shell));
        http.add(
            "https://r.jina.ai/https://example.com/",
            RawResponse {
                status: 200,
                content_type: Some("text/plain".to_string()),
                location: None,
                final_url: "https://r.jina.ai/https://example.com/".to_string(),
                body: "Title: SPA\n\nMarkdown Content:\n# SPA\n\n描画後の本文テキストがここに入る。十分な長さの本文である。".as_bytes().to_vec(),
            },
        );
        let page = fetch_page_with(&http, &MockDns, "https://example.com/")
            .await
            .expect("描画フォールバックで取得できるはず");
        assert!(page.rendered);
        assert!(page.text.contains("描画後の本文"));
    }

    #[test]
    fn parse_rendered_markdown_extracts_title_and_headings() {
        let raw = "Title: 記事タイトル\n\nMarkdown Content:\n# 記事タイトル\n\n## 章1\n本文。\n## 章2\n続き。";
        let parsed = parse_rendered_markdown(raw).expect("分解できるはず");
        assert_eq!(parsed.title, "記事タイトル");
        assert_eq!(parsed.headings.len(), 3);
        assert!(parsed.text.starts_with("# 記事タイトル"));
        assert!(parse_rendered_markdown("   ").is_none());
    }

    struct MockDeepai {
        keys: bool,
        chat_result: Result<String, String>,
        image_result: Option<String>,
    }

    impl DeepaiClient for MockDeepai {
        fn has_keys(&self) -> bool {
            self.keys
        }
        async fn chat(&self, _messages: Vec<Value>, _max_tokens: u32) -> Result<String, String> {
            self.chat_result.clone()
        }
        async fn image_chat(
            &self,
            _data_url: &str,
            _prompt: &str,
            _max_tokens: u32,
            _timeout_ms: u64,
            _model_override: Option<&str>,
        ) -> Option<String> {
            self.image_result.clone()
        }
    }

    const ASSESS_JSON: &str = r#"{"dimensions":[
      {"key":"cliche","score":70,"evidence":"e","why":"w","fix":"f"},
      {"key":"vague","score":60,"evidence":"e","why":"w","fix":"f"},
      {"key":"abstract","score":50,"evidence":"e","why":"w","fix":"f"},
      {"key":"repeat","score":40,"evidence":"e","why":"w","fix":"f"},
      {"key":"mechanical","score":30,"evidence":"e","why":"w","fix":"f"},
      {"key":"bait","score":20,"evidence":"e","why":"w","fix":"f"}
    ]}"#;

    fn sample_page() -> PageData {
        extract_page(
            "<html><head><title>t</title></head><body><p>本文です。</p></body></html>",
            "https://example.com/",
        )
    }

    #[tokio::test]
    async fn assess_uses_llm_when_available() {
        let client = MockDeepai {
            keys: true,
            chat_result: Ok(ASSESS_JSON.to_string()),
            image_result: None,
        };
        let page = sample_page();
        let heuristic = score_page(&page);
        let assessed = assess_with(&client, &page, &heuristic)
            .await
            .expect("LLM 採点が成立するはず");
        // 70*20+60*25+50*15+40*15+30*15+20*10 = 4900 → 49
        assert_eq!(assessed.total, 49);
        assert_eq!(assessed.dimensions[0].key, DimensionKey::Cliche);
    }

    #[tokio::test]
    async fn assess_returns_none_without_keys() {
        let client = MockDeepai {
            keys: false,
            chat_result: Ok(ASSESS_JSON.to_string()),
            image_result: None,
        };
        let page = sample_page();
        let heuristic = score_page(&page);
        assert!(assess_with(&client, &page, &heuristic).await.is_none());
    }

    #[tokio::test]
    async fn diagnose_falls_back_to_rules_on_llm_failure() {
        let client = MockDeepai {
            keys: true,
            chat_result: Err("boom".to_string()),
            image_result: None,
        };
        let page = sample_page();
        let heuristic = score_page(&page);
        let outcome = diagnose_with(&client, &page, &heuristic).await;
        assert!(!outcome.llm);
        assert!(!outcome.items.is_empty());
    }

    #[tokio::test]
    async fn diagnose_uses_llm_items_when_valid() {
        let client = MockDeepai {
            keys: true,
            chat_result: Ok(
                r#"[{"dimension":"bait","evidence":"最強","why":"煽りすぎ","fix":"落とせ"}]"#
                    .to_string(),
            ),
            image_result: None,
        };
        let page = sample_page();
        let heuristic = score_page(&page);
        let outcome = diagnose_with(&client, &page, &heuristic).await;
        assert!(outcome.llm);
        assert_eq!(outcome.items[0].dimension, DimensionKey::Bait);
    }

    #[tokio::test]
    async fn appearance_combines_screenshot_and_vision() {
        let http = MockHttp::new();
        http.add(
            "https://r.jina.ai/https://example.com/",
            RawResponse {
                status: 200,
                content_type: Some("image/png".to_string()),
                location: None,
                final_url: "https://r.jina.ai/screenshot.png".to_string(),
                body: vec![0x89, 0x50, 0x4e, 0x47],
            },
        );
        let client = MockDeepai {
            keys: true,
            chat_result: Err("unused".to_string()),
            image_result: Some(
                r#"{"axes":[
                  {"key":"template","score":80,"evidence":"e","why":"w","fix":"f"},
                  {"key":"alignment","score":40,"evidence":"e","why":"w","fix":"f"},
                  {"key":"typography","score":20,"evidence":"e","why":"w","fix":"f"},
                  {"key":"identity","score":60,"evidence":"e","why":"w","fix":"f"}
                ]}"#
                .to_string(),
            ),
        };
        let page = sample_page();
        let outcome = assess_appearance_with(&http, &client, &page, None)
            .await
            .expect("外観採点が成立するはず");
        assert_eq!(outcome.result.score, 54);
        assert_eq!(outcome.screenshot_url, "https://r.jina.ai/screenshot.png");
    }

    #[test]
    fn parse_models_keeps_only_free_tier() {
        let payload = json!([
            { "id": "paid", "theosPerRequest": 3 },
            { "id": "free-one", "theosPerRequest": 0, "input": ["text", "image"] },
            { "id": "free-two", "theosPerRequest": "0" },
            { "id": "responses", "theosPerRequest": 0, "api": "openai-responses" }
        ]);
        let models = parse_models(&payload);
        assert_eq!(models.len(), 2);
        assert_eq!(models[0].id, "free-one");
        assert!(models[0].supports_images);
        assert_eq!(models[1].id, "free-two");
    }

    #[test]
    fn extract_content_reads_string_and_parts() {
        let data = json!({ "choices": [{ "message": { "content": " 回答 " } }] });
        assert_eq!(extract_content(&data), "回答");
        let parts = json!({ "choices": [{ "message": { "content": [{ "text": "a" }, { "text": "b" }] } }] });
        assert_eq!(extract_content(&parts), "a\nb");
        assert_eq!(extract_content(&json!({})), "");
    }

    #[test]
    fn validate_url_roundtrip_for_fetch() {
        assert!(validate_view_url(Some(&json!("https://example.com/"))).is_some());
    }
}
