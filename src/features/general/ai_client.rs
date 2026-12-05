//! AI プロバイダーの実行層（HTTP 呼び出し・CLI 起動）。
//! 元: core/general/ai/ai_provider_router.py / ai_deepai_code.py /
//!     ai_web_search.py / ai_omnirush.py、core/general/web_search.py
//!
//! 経路解決・free 判定・エラー変換などの純粋ロジックは
//! `crate::logic::general::ai` 側にあり、ここは「実際に叩く」部分だけを
//! 担う。HTTP は `crate::shared::http::HttpTransport` 越しで、テストでは
//! モックに差し替えられる。API キーは環境変数からのみ読み、保持する
//! のは呼び出し中だけ（ログ・保存はしない）。

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::sync::Mutex;

use crate::logic::general::ai::{
    self, deepai_code, omnirush, provider_router, web_search_tool, Json,
};
use crate::logic::general::web_search;
use crate::shared::http::{HttpRequest, HttpTransport, ReqwestTransport};

/// 実環境変数の読み取り口（logic 層の `Env`）。
pub fn real_env(key: &str) -> Option<String> {
    std::env::var(key).ok()
}

/// logic 層の Json と serde_json の相互変換（HTTP の送受信用）。
pub fn to_serde(value: &Json) -> serde_json::Value {
    match value {
        Json::Null => serde_json::Value::Null,
        Json::Bool(b) => serde_json::Value::Bool(*b),
        Json::Int(n) => serde_json::Value::Number((*n).into()),
        Json::Num(n) => serde_json::Number::from_f64(*n)
            .map(serde_json::Value::Number)
            .unwrap_or(serde_json::Value::Null),
        Json::Str(s) => serde_json::Value::String(s.clone()),
        Json::Arr(items) => serde_json::Value::Array(items.iter().map(to_serde).collect()),
        Json::Obj(pairs) => serde_json::Value::Object(
            pairs
                .iter()
                .map(|(k, v)| (k.clone(), to_serde(v)))
                .collect(),
        ),
    }
}

/// serde_json から logic 層の Json へ。整数に収まる数値は Int に寄せる。
pub fn from_serde(value: &serde_json::Value) -> Json {
    match value {
        serde_json::Value::Null => Json::Null,
        serde_json::Value::Bool(b) => Json::Bool(*b),
        serde_json::Value::Number(n) => {
            if let Some(i) = n.as_i64() {
                Json::Int(i)
            } else if let Some(u) = n.as_u64() {
                Json::Int(u as i64)
            } else {
                Json::Num(n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(s) => Json::Str(s.clone()),
        serde_json::Value::Array(items) => Json::Arr(items.iter().map(from_serde).collect()),
        serde_json::Value::Object(map) => Json::Obj(
            map.iter()
                .map(|(k, v)| (k.clone(), from_serde(v)))
                .collect(),
        ),
    }
}

/// ルーター経由の回答（Python 版 `Answer`）。
#[derive(Debug, Clone, PartialEq)]
pub struct Answer {
    pub text: String,
    pub provider: String,
    pub model: String,
}

/// OmniRush CLI の失敗分類（Python 版の例外階層）。
#[derive(Debug, Clone, PartialEq)]
pub enum OmniFailure {
    LoginRequired(String),
    Unavailable(String),
    Busy(String),
    Error(String),
}

/// AI 呼び出しの失敗分類。ユーザー向け文言への変換は呼び出し側
/// （cog.py の except 節に相当）が行う。
#[derive(Debug, Clone, PartialEq)]
pub enum AiFailure {
    /// ModelNotAllowedError 系: 文言をそのままユーザーへ返す。
    Shown(String),
    /// DeepAI Code の認証エラー（文言は原本の認証メッセージ）。
    DeepAiAuth(String),
    /// DeepAI Code の汎用エラー（Busy 含む、文言は原本のもの）。
    DeepAiGeneral(String),
    /// OmniRush 系。
    Omni(OmniFailure),
    /// それ以外の失敗（汎用文言へ倒す）。
    Failed,
}

fn deepai_failure(error: deepai_code::DeepAiError) -> AiFailure {
    match error {
        deepai_code::DeepAiError::Auth(m) => AiFailure::DeepAiAuth(m),
        deepai_code::DeepAiError::ModelNotAllowed(m) => AiFailure::Shown(m),
        other => AiFailure::DeepAiGeneral(other.message().to_string()),
    }
}

/// プロバイダー実行の状態一式（クールダウン・レーン・目録キャッシュ）。
pub struct AiClients {
    transport: Arc<dyn HttpTransport>,
    started: Instant,
    /// provider_router の `_cooldown_until`（単調時計の秒）。
    cooldowns: Mutex<HashMap<String, f64>>,
    /// DeepAI Code の課金レーン版数キャッシュ。
    deepai_lane: Mutex<Option<String>>,
    /// DeepAI Code のモデル目録キャッシュ。
    deepai_models: Mutex<Vec<deepai_code::ModelEntry>>,
    /// DeepAI Code のインスタンス ID（プロセスごとにランダム）。
    instance_id: String,
    /// OmniRush の同時実行ロック（Python 版 `_request_lock`）。
    omnirush_lock: Mutex<()>,
}

impl Default for AiClients {
    fn default() -> Self {
        Self::new()
    }
}

impl AiClients {
    pub fn new() -> Self {
        AiClients::with_transport(Arc::new(ReqwestTransport))
    }

    pub fn with_transport(transport: Arc<dyn HttpTransport>) -> Self {
        AiClients {
            transport,
            started: Instant::now(),
            cooldowns: Mutex::new(HashMap::new()),
            deepai_lane: Mutex::new(None),
            deepai_models: Mutex::new(Vec::new()),
            instance_id: random_hex(16),
            omnirush_lock: Mutex::new(()),
        }
    }

    fn now(&self) -> f64 {
        self.started.elapsed().as_secs_f64()
    }

    /// transport への素通し（リンク読み込み等の配線用）。
    pub async fn transport_request(
        &self,
        req: HttpRequest,
    ) -> Result<crate::shared::http::HttpResponse, crate::shared::http::HttpError> {
        self.transport.request(req).await
    }

    /// transport のストリーミング受信への素通し（Luna の SSE 生成用）。
    pub async fn transport_request_stream(
        &self,
        req: HttpRequest,
    ) -> Result<crate::shared::http::StreamResponse, crate::shared::http::HttpError> {
        self.transport.request_stream(req).await
    }

    /// APINEX の無料モデル目録（元: ai._fetch_apinex_models、バッチ BI）。
    /// キーが無ければ空。失敗時も空（Python 版と同じく握りつぶす）。
    pub async fn fetch_apinex_models(&self) -> Vec<Json> {
        let primary = ai::env_or(&real_env, "AI_APINEX_API_KEY");
        let key = if !primary.trim().is_empty() {
            primary
        } else {
            ai::env_or(&real_env, "APINEX_API_KEY")
        };
        if key.trim().is_empty() {
            return Vec::new();
        }
        let req = HttpRequest::get("https://api.apinex.bond/v1/models")
            .with_header("Authorization", format!("Bearer {key}"))
            .timeout(Duration::from_secs(10));
        let Ok(response) = self.transport.request(req).await else {
            return Vec::new();
        };
        if response.status != 200 {
            return Vec::new();
        }
        let Some(data) = response.json() else {
            return Vec::new();
        };
        provider_router::filter_apinex_free_models(&from_serde(&data))
    }

    /// バイト列のダウンロード（添付ファイル用）。
    pub async fn download_bytes(&self, url: &str) -> Result<Vec<u8>, AiFailure> {
        let req = HttpRequest::get(url).timeout(Duration::from_secs(30));
        let response = self
            .transport
            .request(req)
            .await
            .map_err(|_| AiFailure::Failed)?;
        if response.status >= 400 {
            return Err(AiFailure::Failed);
        }
        Ok(response.body)
    }

    // -----------------------------------------------------------------
    // OpenAI 互換ルーター（ai_provider_router.py）
    // -----------------------------------------------------------------

    /// 1経路への Chat Completions 呼び出し（`_call`）。
    async fn call_route(
        &self,
        route: &provider_router::Route,
        messages: &[Json],
        max_tokens: i64,
        reasoning_effort: Option<&str>,
        timeout: Duration,
    ) -> Result<String, AiFailure> {
        let mut payload = ai::obj(vec![
            ("model", Json::Str(route.model.clone())),
            ("messages", Json::Arr(messages.to_vec())),
            ("max_tokens", Json::Int(max_tokens)),
        ]);
        if let Some(effort) = reasoning_effort {
            if ["low", "medium", "high"].contains(&effort) {
                if let Json::Obj(pairs) = &mut payload {
                    ai::obj_set(pairs, "reasoning_effort", Json::Str(effort.to_string()));
                }
            }
        }
        let req = HttpRequest::post_json(
            format!("{}/chat/completions", route.base_url),
            &to_serde(&payload),
        )
        .with_header("Authorization", format!("Bearer {}", route.api_key))
        .timeout(timeout);
        let response = self
            .transport
            .request(req)
            .await
            .map_err(|_| AiFailure::Failed)?;
        if response.status >= 400 {
            if response.status == 429 {
                let wait = provider_router::retry_after(response.header("Retry-After"));
                self.cooldowns
                    .lock()
                    .await
                    .insert(route.name.clone(), self.now() + wait);
            }
            return Err(AiFailure::Failed);
        }
        let data = response.json().ok_or(AiFailure::Failed)?;
        provider_router::extract_answer_text(&from_serde(&data)).map_err(|_| AiFailure::Failed)
    }

    /// 自動切替（`chat`）。経路を順に試し、全体予算は
    /// REQUEST_BUDGET_SECONDS（90秒）。
    pub async fn router_chat(
        &self,
        messages: &[Json],
        max_tokens: i64,
    ) -> Result<Answer, AiFailure> {
        let routes = provider_router::routes(&real_env);
        if routes.is_empty() {
            return Err(AiFailure::Failed);
        }
        let deadline = self.now() + provider_router::REQUEST_BUDGET_SECONDS;
        for route in &routes {
            let cooldown_until = self
                .cooldowns
                .lock()
                .await
                .get(&route.name)
                .copied()
                .unwrap_or(0.0);
            if provider_router::is_cooling_down(cooldown_until, self.now()) {
                continue;
            }
            let remaining = deadline - self.now();
            if remaining <= 0.0 {
                break;
            }
            let timeout = Duration::from_secs_f64(remaining.min(45.0));
            if let Ok(text) = self
                .call_route(route, messages, max_tokens, None, timeout)
                .await
            {
                return Ok(Answer {
                    text,
                    provider: route.name.clone(),
                    model: route.model.clone(),
                });
            }
        }
        Err(AiFailure::Failed)
    }

    /// 指定プロバイダー・モデルでの呼び出し（`chat_with_model`）。
    /// Numes は free 目録の取得が前提（失敗時は None でフェイルクローズ）。
    pub async fn router_chat_with_model(
        &self,
        provider: &str,
        model: &str,
        messages: &[Json],
        reasoning_effort: Option<&str>,
        max_tokens: i64,
    ) -> Result<Answer, AiFailure> {
        let catalog;
        let catalog_ref: Option<&[Json]> =
            if provider_router::normalize_provider_name(provider) == "numes" {
                catalog = self.fetch_numes_models().await;
                catalog.as_deref()
            } else {
                None
            };
        let resolved = provider_router::resolve_chat(
            &real_env,
            provider,
            model,
            reasoning_effort,
            catalog_ref,
        )
        .map_err(|message| {
            // 「指定プロバイダーの設定がありません」だけは汎用失敗へ、
            // それ以外（free ガード系）は文言をそのまま返す。
            if message == "指定プロバイダーの設定がありません" {
                AiFailure::Failed
            } else {
                AiFailure::Shown(message)
            }
        })?;
        let text = self
            .call_route(
                &resolved.route,
                messages,
                max_tokens,
                resolved.reasoning_effort.as_deref(),
                Duration::from_secs(45),
            )
            .await?;
        Ok(Answer {
            text,
            provider: resolved.route.name.clone(),
            model: resolved.route.model.clone(),
        })
    }

    /// GET {base}/models の共通処理。失敗・非200は None。
    async fn fetch_catalog(&self, base_url: &str, key: &str) -> Option<Json> {
        let req = HttpRequest::get(format!("{base_url}/models"))
            .with_header("Authorization", format!("Bearer {key}"))
            .timeout(Duration::from_secs(45));
        let response = self.transport.request(req).await.ok()?;
        if response.status >= 400 {
            return None;
        }
        response.json().map(|value| from_serde(&value))
    }

    /// KiosAPI のモデル目録（`fetch_kiosapi_models`）。HTTP エラーは
    /// Python 版 raise_for_status と同じく失敗として返す。
    pub async fn fetch_kiosapi_models(&self) -> Result<Vec<Json>, AiFailure> {
        let key = {
            let primary = ai::env_or(&real_env, "AI_KIOSAPI_API_KEY");
            let key = if !primary.trim().is_empty() {
                primary
            } else {
                ai::env_or(&real_env, "KIOSAPI_API_KEY")
            };
            key.trim().to_string()
        };
        if key.is_empty() {
            return Ok(Vec::new());
        }
        let base = ai::env_or(&real_env, "AI_KIOSAPI_BASE_URL");
        let base = {
            let trimmed = base.trim().trim_end_matches('/');
            if trimmed.is_empty() {
                "https://kiosapi.com/v1".to_string()
            } else {
                trimmed.to_string()
            }
        };
        let req = HttpRequest::get(format!("{base}/models"))
            .with_header("Authorization", format!("Bearer {key}"))
            .timeout(Duration::from_secs(45));
        let response = self
            .transport
            .request(req)
            .await
            .map_err(|_| AiFailure::Failed)?;
        if response.status >= 400 {
            return Err(AiFailure::Failed);
        }
        let payload = response.json().ok_or(AiFailure::Failed)?;
        Ok(provider_router::filter_kiosapi_models(&from_serde(
            &payload,
        )))
    }

    /// Numes の free 目録（`fetch_numes_models`）。取得失敗は None
    /// （呼び出し側のフェイルクローズ判定に使う）。
    pub async fn fetch_numes_models(&self) -> Option<Vec<Json>> {
        let key = {
            let primary = ai::env_or(&real_env, "AI_NUMES_API_KEY");
            let key = if !primary.trim().is_empty() {
                primary
            } else {
                ai::env_or(&real_env, "NUMES_API_KEY")
            };
            key.trim().to_string()
        };
        if key.is_empty() {
            return None;
        }
        let base = ai::env_or(&real_env, "AI_NUMES_BASE_URL");
        let base = {
            let trimmed = base.trim().trim_end_matches('/');
            if trimmed.is_empty() {
                "https://api.numes.ai/api/v1".to_string()
            } else {
                trimmed.to_string()
            }
        };
        let payload = self.fetch_catalog(&base, &key).await?;
        Some(provider_router::filter_numes_models(&payload))
    }

    /// Groq の Chat Completions（mood 分析用。groq SDK の置き換え）。
    /// モデルは Python 版と同じ llama-3.3-70b-versatile。
    /// キー未設定・失敗時は None。
    pub async fn groq_chat(&self, prompt: &str) -> Option<String> {
        let key = ai::env_or(&real_env, "GROQ_API_KEY").trim().to_string();
        if key.is_empty() {
            return None;
        }
        let payload = ai::obj(vec![
            ("model", Json::Str("llama-3.3-70b-versatile".to_string())),
            (
                "messages",
                Json::Arr(vec![ai::obj(vec![
                    ("role", Json::Str("user".to_string())),
                    ("content", Json::Str(prompt.to_string())),
                ])]),
            ),
        ]);
        let req = HttpRequest::post_json(
            "https://api.groq.com/openai/v1/chat/completions",
            &to_serde(&payload),
        )
        .with_header("Authorization", format!("Bearer {key}"))
        .timeout(Duration::from_secs(60));
        let response = self.transport.request(req).await.ok()?;
        if response.status >= 400 {
            return None;
        }
        let data = from_serde(&response.json()?);
        provider_router::extract_answer_text(&data).ok()
    }

    // -----------------------------------------------------------------
    // DeepAI Code（ai_deepai_code.py）
    // -----------------------------------------------------------------

    fn deepai_headers(&self, lane: Option<&str>) -> Vec<(String, String)> {
        let mut headers = vec![
            ("Api-Key".to_string(), deepai_code::api_key(&real_env)),
            (
                "User-Agent".to_string(),
                "AGO-BOT/deepai-code-route".to_string(),
            ),
            (
                "X-DeepAI-Code-Instance".to_string(),
                self.instance_id.clone(),
            ),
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

    /// DeepAI Code への1リクエスト（`_request`）。リダイレクトは追わない。
    /// 戻り値は (status, payload, Retry-After)。
    async fn deepai_request(
        &self,
        method: &str,
        path: &str,
        lane: Option<&str>,
        body: Option<&Json>,
        timeout: Duration,
    ) -> Result<(u16, Option<Json>, Option<String>), AiFailure> {
        let url = format!("{}{}", deepai_code::base_url(&real_env), path);
        let mut req = if method == "GET" {
            HttpRequest::get(url)
        } else {
            HttpRequest::post_json(url, &to_serde(body.unwrap_or(&Json::Null)))
        };
        req.headers = self.deepai_headers(lane);
        if method != "GET" {
            req.headers
                .push(("Content-Type".to_string(), "application/json".to_string()));
        }
        req = req.timeout(timeout).follow_redirects(false);
        let response = self
            .transport
            .request(req)
            .await
            .map_err(|_| AiFailure::Failed)?;
        let payload = if response.is_json_content() {
            response.json().map(|value| from_serde(&value))
        } else {
            None
        };
        let retry_after = response.header("Retry-After").map(|v| v.to_string());
        Ok((response.status, payload, retry_after))
    }

    /// 課金レーン版数の解決（`_resolve_lane`）。
    async fn deepai_resolve_lane(&self) -> Result<String, AiFailure> {
        if let Some(lane) = self.deepai_lane.lock().await.clone() {
            return Ok(lane);
        }
        for candidate in deepai_code::LANE_CANDIDATES {
            let (status, payload, retry_after) = self
                .deepai_request(
                    "GET",
                    "/deepai_code/models",
                    Some(candidate),
                    None,
                    Duration::from_secs(45),
                )
                .await?;
            if status == 426 {
                continue;
            }
            if let Some(error) =
                deepai_code::raise_for_status(status, payload.as_ref(), retry_after.as_deref())
            {
                return Err(deepai_failure(error));
            }
            *self.deepai_lane.lock().await = Some(candidate.to_string());
            return Ok(candidate.to_string());
        }
        Err(AiFailure::DeepAiGeneral(
            "DeepAI Codeの課金レーン版数を特定できませんでした。".to_string(),
        ))
    }

    /// レーン付きで目録を取得しキャッシュする（`_models_with_lane`）。
    async fn deepai_models_with_lane(
        &self,
    ) -> Result<(String, Vec<deepai_code::ModelEntry>), AiFailure> {
        let mut lane = self.deepai_resolve_lane().await?;
        let (mut status, mut payload, mut retry_after) = self
            .deepai_request(
                "GET",
                "/deepai_code/models",
                Some(&lane),
                None,
                Duration::from_secs(45),
            )
            .await?;
        if status == 426 {
            *self.deepai_lane.lock().await = None;
            lane = self.deepai_resolve_lane().await?;
            let again = self
                .deepai_request(
                    "GET",
                    "/deepai_code/models",
                    Some(&lane),
                    None,
                    Duration::from_secs(45),
                )
                .await?;
            status = again.0;
            payload = again.1;
            retry_after = again.2;
        }
        if let Some(error) =
            deepai_code::raise_for_status(status, payload.as_ref(), retry_after.as_deref())
        {
            return Err(deepai_failure(error));
        }
        let models = payload
            .as_ref()
            .map(deepai_code::parse_models)
            .unwrap_or_default();
        *self.deepai_models.lock().await = models.clone();
        Ok((lane, models))
    }

    /// モデル目録の取得（`fetch_models`）。キー未設定時は空を返す。
    pub async fn deepai_fetch_models(&self) -> Result<Vec<deepai_code::ModelEntry>, AiFailure> {
        if deepai_code::api_key(&real_env).is_empty() {
            return Ok(Vec::new());
        }
        let (_, models) = self.deepai_models_with_lane().await?;
        Ok(models)
    }

    /// 目録キャッシュ（footer の表示名解決用）。
    pub async fn deepai_models_cache(&self) -> Vec<deepai_code::ModelEntry> {
        self.deepai_models.lock().await.clone()
    }

    /// chat / chat_completion の共通前段（キー・モデル・free ガード・
    /// system 補完・文字数上限）。戻り値は (レーン, 整形済み messages)。
    async fn deepai_prepare(
        &self,
        model_id: &str,
        messages: &[Json],
    ) -> Result<Vec<Json>, AiFailure> {
        if deepai_code::api_key(&real_env).is_empty() {
            return Err(AiFailure::DeepAiAuth(
                "DeepAI CodeのAPIキーが未設定です。Pi の `.env` に `DEEPAI_API_KEY` を設定してください。"
                    .to_string(),
            ));
        }
        let bare = model_id
            .strip_prefix(deepai_code::PREFIX)
            .unwrap_or(model_id);
        if bare.is_empty() {
            return Err(AiFailure::DeepAiGeneral(
                "DeepAI Codeのモデルが指定されていません。".to_string(),
            ));
        }
        let (_, models) = self.deepai_models_with_lane().await?;
        deepai_code::ensure_free_model(&models, bare).map_err(deepai_failure)?;
        let shaped = deepai_code::ensure_system_message(messages);
        deepai_code::check_prompt_size(&shaped).map_err(deepai_failure)?;
        Ok(shaped)
    }

    /// Chat Completions の JSON 全体を返す（`chat_completion`、ツール用）。
    pub async fn deepai_chat_completion(
        &self,
        model_id: &str,
        messages: &[Json],
        max_tokens: i64,
        tools: Option<Json>,
        tool_choice: Option<Json>,
        timeout: Option<Duration>,
    ) -> Result<Json, AiFailure> {
        let shaped = self.deepai_prepare(model_id, messages).await?;
        let bare = model_id
            .strip_prefix(deepai_code::PREFIX)
            .unwrap_or(model_id)
            .to_string();
        let mut payload = ai::obj(vec![
            ("model", Json::Str(bare)),
            ("messages", Json::Arr(shaped)),
            ("max_tokens", Json::Int(max_tokens)),
            ("stream", Json::Bool(false)),
        ]);
        if let Some(tools) = tools {
            if ai::py_truthy(Some(&tools)) {
                if let Json::Obj(pairs) = &mut payload {
                    ai::obj_set(pairs, "tools", tools);
                    ai::obj_set(
                        pairs,
                        "tool_choice",
                        tool_choice.unwrap_or_else(|| Json::Str("auto".to_string())),
                    );
                }
            }
        }
        let timeout = timeout.unwrap_or(Duration::from_secs(45));
        let mut lane = self.deepai_resolve_lane().await?;
        let (mut status, mut data, mut retry_after) = self
            .deepai_request(
                "POST",
                "/deepai_code/chat/completions",
                Some(&lane),
                Some(&payload),
                timeout,
            )
            .await?;
        if status == 426 {
            *self.deepai_lane.lock().await = None;
            lane = self.deepai_resolve_lane().await?;
            let again = self
                .deepai_request(
                    "POST",
                    "/deepai_code/chat/completions",
                    Some(&lane),
                    Some(&payload),
                    timeout,
                )
                .await?;
            status = again.0;
            data = again.1;
            retry_after = again.2;
        }
        if let Some(error) =
            deepai_code::raise_for_status(status, data.as_ref(), retry_after.as_deref())
        {
            return Err(deepai_failure(error));
        }
        match data {
            Some(data @ Json::Obj(_)) => Ok(data),
            _ => Err(AiFailure::DeepAiGeneral(
                "DeepAI Codeの応答形式が不正です。".to_string(),
            )),
        }
    }

    /// 本文だけを返す Chat Completions（`chat`）。
    pub async fn deepai_chat(
        &self,
        model_id: &str,
        messages: &[Json],
        timeout: Option<Duration>,
    ) -> Result<String, AiFailure> {
        let data = self
            .deepai_chat_completion(model_id, messages, 1200, None, None, timeout)
            .await?;
        let content = data
            .get("choices")
            .and_then(|c| c.as_arr())
            .and_then(|items| items.first())
            .and_then(|choice| choice.get("message"))
            .and_then(|message| message.get("content"))
            .ok_or_else(|| {
                AiFailure::DeepAiGeneral("DeepAI Codeから回答本文が返りませんでした。".to_string())
            })?;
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
            other => ai::py_str(other),
        };
        let text = text.trim().to_string();
        if text.is_empty() {
            return Err(AiFailure::DeepAiGeneral(
                "DeepAI Codeから空の回答が返りました。".to_string(),
            ));
        }
        Ok(text)
    }
}

// ---------------------------------------------------------------------
// Web 検索 RAG（ai_web_search.py + core/general/web_search.py）
// ---------------------------------------------------------------------

impl AiClients {
    /// 公開 URL の HTML を取得する（web_search の `_fetch_html`）。
    /// リダイレクトは手動で最大 MAX_REDIRECTS 回、各ホップで公開
    /// アドレスか検証する。戻り値は (最終URL, HTML)。HTML でない
    /// 応答は本文空で返す。
    async fn fetch_html(&self, url: &str) -> Result<(String, String), String> {
        let mut current = url.to_string();
        for _ in 0..=web_search::MAX_REDIRECTS {
            if !self.is_public_url(&current).await {
                return Err("公開HTTP(S) URL以外は取得できません。".to_string());
            }
            let req = HttpRequest::get(current.clone())
                .with_header("User-Agent", web_search::USER_AGENT)
                .timeout(Duration::from_secs(15))
                .follow_redirects(false);
            let response = self.transport.request(req).await.map_err(|e| e.message)?;
            if [301, 302, 303, 307, 308].contains(&response.status) {
                let location = response
                    .header("Location")
                    .ok_or_else(|| "リダイレクト先がありません。".to_string())?;
                current = web_search::url_join(&current, location);
                continue;
            }
            if response.status >= 400 {
                return Err(format!(
                    "ページ取得に失敗しました（HTTP {}）。",
                    response.status
                ));
            }
            if !self.is_public_url(&current).await {
                return Err("安全でないリダイレクト先を拒否しました。".to_string());
            }
            let content_type = response.header("Content-Type").unwrap_or("").to_string();
            if !content_type.contains("text/html")
                && !content_type.contains("application/xhtml+xml")
            {
                return Ok((current, String::new()));
            }
            if response.body.len() > web_search::MAX_BODY_BYTES {
                return Err("ページが大きすぎます。".to_string());
            }
            return Ok((current, response.text()));
        }
        Err("リダイレクトが多すぎます。".to_string())
    }

    /// logic 層の is_public_url に実 DNS 解決を渡す。
    async fn is_public_url(&self, url: &str) -> bool {
        let host = url_host(url).unwrap_or_default();
        let resolved = resolve_host(&host).await;
        web_search::is_public_url(url, &|_| resolved.clone())
    }

    /// 検索して結果ページの本文まで取得する（web_search の `retrieve`）。
    pub async fn web_retrieve(&self, query: &str, max_results: i64) -> Result<Vec<Json>, String> {
        let results = self.web_search(query, max_results).await?;
        let mut documents = Vec::new();
        for result in results {
            let url = ai::py_str_or_empty(result.get("url"));
            match self.fetch_html(&url).await {
                Ok((final_url, html)) => {
                    let (title, text) = web_search::extract_text(&html);
                    if !text.is_empty() {
                        let mut doc = result.clone();
                        if let Json::Obj(pairs) = &mut doc {
                            ai::obj_set(
                                pairs,
                                "title",
                                Json::Str(if title.is_empty() {
                                    ai::py_str_or_empty(result.get("title"))
                                } else {
                                    title
                                }),
                            );
                            ai::obj_set(pairs, "url", Json::Str(final_url));
                            ai::obj_set(pairs, "content", Json::Str(text));
                        }
                        documents.push(doc);
                        continue;
                    }
                    let mut doc = result.clone();
                    if let Json::Obj(pairs) = &mut doc {
                        ai::obj_set(
                            pairs,
                            "content",
                            Json::Str("（本文を取得できませんでした）".to_string()),
                        );
                    }
                    documents.push(doc);
                }
                Err(_) => {
                    let mut doc = result.clone();
                    if let Json::Obj(pairs) = &mut doc {
                        ai::obj_set(
                            pairs,
                            "content",
                            Json::Str("（本文を取得できませんでした）".to_string()),
                        );
                    }
                    documents.push(doc);
                }
            }
        }
        Ok(documents)
    }

    /// DuckDuckGo HTML → 失敗時は Bing（web_search の `search`）。
    async fn web_search(&self, query: &str, max_results: i64) -> Result<Vec<Json>, String> {
        let normalized = web_search::normalize_query(query);
        if normalized.is_empty() {
            return Err("検索語が空です。".to_string());
        }
        let limit = web_search::clamp_max_results(max_results) as usize;
        let ddg_url = web_search::search_url(query);
        let (_, html) = self.fetch_html(&ddg_url).await?;
        let mut results = parse_ddg_results(&html, &ddg_url);
        // 非公開 URL の結果は捨てる（Python 版 _is_public_url 判定）
        let mut filtered = Vec::new();
        for result in results.drain(..) {
            let url = ai::py_str_or_empty(result.get("url"));
            if self.is_public_url(&url).await {
                filtered.push(result);
            }
            if filtered.len() >= limit {
                break;
            }
        }
        if !filtered.is_empty() {
            return Ok(filtered);
        }
        let bing_url = web_search::bing_search_url(query);
        let (_, html) = self.fetch_html(&bing_url).await?;
        let mut results = parse_bing_results(&html, &bing_url);
        let mut filtered = Vec::new();
        for result in results.drain(..) {
            let url = ai::py_str_or_empty(result.get("url"));
            if self.is_public_url(&url).await {
                filtered.push(result);
            }
            if filtered.len() >= limit {
                break;
            }
        }
        Ok(filtered)
    }

    /// 最終回答の再構成（ai_web_search の `final_answer`）。
    async fn web_final_answer(
        &self,
        model: &str,
        messages: &[Json],
        contexts: &[String],
        max_tokens: i64,
    ) -> Result<String, AiFailure> {
        let context = ai::trunc_chars(&contexts.join("\n\n"), 18_000);
        let mut fallback = messages.to_vec();
        fallback.push(ai::obj(vec![
            ("role", Json::Str("system".to_string())),
            (
                "content",
                Json::Str(web_search_tool::FINAL_ANSWER_SYSTEM.to_string()),
            ),
        ]));
        fallback.push(ai::obj(vec![
            ("role", Json::Str("user".to_string())),
            (
                "content",
                Json::Str(web_search_tool::final_answer_user_content(&context)),
            ),
        ]));
        let data = self
            .deepai_chat_completion(model, &fallback, max_tokens, None, None, None)
            .await?;
        let message = data
            .get("choices")
            .and_then(|c| c.as_arr())
            .and_then(|items| items.first())
            .and_then(|choice| choice.get("message"))
            .cloned()
            .unwrap_or(Json::Null);
        Ok(web_search_tool::message_content(&message))
    }

    /// web_search ツールを最大2回実行して回答する
    /// （ai_web_search の `answer_with_web_search`）。
    /// 戻り値は (回答, 参照ソース)。
    pub async fn answer_with_web_search(
        &self,
        messages: &[Json],
        model: &str,
        max_tokens: i64,
    ) -> Result<(String, Vec<Json>), AiFailure> {
        let mut working = messages.to_vec();
        let mut sources: Vec<Json> = Vec::new();
        let mut contexts: Vec<String> = Vec::new();
        let tool = web_search_tool::web_search_tool();
        for _ in 0..2 {
            let data = self
                .deepai_chat_completion(
                    model,
                    &working,
                    max_tokens,
                    Some(Json::Arr(vec![tool.clone()])),
                    Some(Json::Str("auto".to_string())),
                    None,
                )
                .await?;
            let message = data
                .get("choices")
                .and_then(|c| c.as_arr())
                .and_then(|items| items.first())
                .and_then(|choice| choice.get("message"))
                .cloned()
                .unwrap_or(Json::Null);
            let tool_calls = message
                .get("tool_calls")
                .and_then(|calls| calls.as_arr())
                .cloned()
                .unwrap_or_default();
            if tool_calls.is_empty() {
                let content = web_search_tool::message_content(&message);
                if !content.is_empty() {
                    return Ok((content, sources));
                }
                if !sources.is_empty() {
                    let answer = self
                        .web_final_answer(model, messages, &contexts, max_tokens)
                        .await?;
                    return Ok((answer, sources));
                }
                return Ok((String::new(), sources));
            }
            working.push(message);
            for call in &tool_calls {
                let function = call.get("function").cloned().unwrap_or(Json::Null);
                let name = ai::py_str_or_empty(function.get("name"));
                let result = if name != "web_search" {
                    ai::obj(vec![(
                        "error",
                        Json::Str("許可されていないツールです。".to_string()),
                    )])
                } else {
                    let arguments = ai::py_str_or_empty(function.get("arguments"));
                    match web_search_tool::parse_tool_arguments(&arguments) {
                        Ok((query, max_results)) => match self
                            .web_retrieve(&query, max_results)
                            .await
                        {
                            Ok(documents) => {
                                let compact = web_search::compact_documents(&documents);
                                sources.extend(documents.iter().cloned());
                                contexts.push(compact.clone());
                                let source_list: Vec<Json> = documents
                                    .iter()
                                    .map(|doc| {
                                        ai::obj(vec![
                                            (
                                                "title",
                                                Json::Str(ai::py_str_or_empty(doc.get("title"))),
                                            ),
                                            ("url", Json::Str(ai::py_str_or_empty(doc.get("url")))),
                                            (
                                                "snippet",
                                                Json::Str(ai::py_str_or_empty(doc.get("snippet"))),
                                            ),
                                        ])
                                    })
                                    .collect();
                                ai::obj(vec![
                                    ("query", Json::Str(query)),
                                    ("sources", Json::Arr(source_list)),
                                    ("retrieved_context", Json::Str(compact)),
                                ])
                            }
                            Err(error) => ai::obj(vec![(
                                "error",
                                Json::Str(format!(
                                    "Web検索に失敗しました: {}",
                                    ai::trunc_chars(&error, 200)
                                )),
                            )]),
                        },
                        Err(error) => ai::obj(vec![(
                            "error",
                            Json::Str(format!("検索引数が不正です: {error}")),
                        )]),
                    }
                };
                working.push(ai::obj(vec![
                    ("role", Json::Str("tool".to_string())),
                    (
                        "tool_call_id",
                        Json::Str(
                            call.get("id")
                                .map(ai::py_str)
                                .filter(|id| !id.is_empty())
                                .unwrap_or_else(|| "web_search".to_string()),
                        ),
                    ),
                    ("content", Json::Str(ai::dump_json(&result))),
                ]));
            }
        }
        let answer = self
            .web_final_answer(model, messages, &contexts, max_tokens)
            .await?;
        Ok((answer, sources))
    }

    // -----------------------------------------------------------------
    // OmniRush CLI（ai_omnirush.py）
    // -----------------------------------------------------------------

    /// OmniRush CLI を1回だけ呼び出す（`chat`）。
    pub async fn omnirush_chat(
        &self,
        model_id: &str,
        prompt: &str,
        reasoning_effort: Option<&str>,
    ) -> Result<String, AiFailure> {
        let args = omnirush::build_args(model_id, reasoning_effort, prompt)
            .map_err(|message| AiFailure::Omni(OmniFailure::Error(message)))?;
        let executable = omnirush_cli_path().ok_or_else(|| {
            AiFailure::Omni(OmniFailure::Unavailable(
                "OmniRush CLIが見つかりません。Bot実行ユーザーのPATH、または \
                 OMNIRUSH_CLI_PATH=/home/luna/.npm-global/bin/omnirush を確認してください。"
                    .to_string(),
            ))
        })?;
        // 同時実行中は即 Busy（Python 版 _request_lock.locked() 判定）
        let _guard = match self.omnirush_lock.try_lock() {
            Ok(guard) => guard,
            Err(_) => {
                return Err(AiFailure::Omni(OmniFailure::Busy(
                    "OmniRushの別リクエストを処理中です。少し待ってから再試行してください。"
                        .to_string(),
                )))
            }
        };
        let timeout_seconds = omnirush::cli_timeout_seconds(&real_env);
        let workdir = std::env::temp_dir().join(format!("bot-omnirush-{}", std::process::id()));
        let _ = tokio::fs::create_dir_all(&workdir).await;
        let env = omnirush_child_env(&executable);
        let output = tokio::time::timeout(
            Duration::from_secs(timeout_seconds as u64),
            tokio::process::Command::new(&executable)
                .args(&args)
                .current_dir(&workdir)
                .env_clear()
                .envs(env)
                .stdin(std::process::Stdio::null())
                .output(),
        )
        .await;
        let output = match output {
            Err(_) => {
                return Err(AiFailure::Omni(OmniFailure::Error(format!(
                    "OmniRushの応答が{timeout_seconds}秒以内に完了しませんでした。"
                ))));
            }
            Ok(Err(_)) => {
                return Err(AiFailure::Omni(OmniFailure::Unavailable(
                    "OmniRush CLIを起動できませんでした。".to_string(),
                )));
            }
            Ok(Ok(output)) => output,
        };
        let stdout_text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        let stderr_text = String::from_utf8_lossy(&output.stderr).trim().to_string();
        let answer = stdout_text.clone();
        if !output.status.success() {
            let error_text = format!("{stderr_text}\n{stdout_text}").to_lowercase();
            let tail: String = {
                let source = if stderr_text.is_empty() {
                    &stdout_text
                } else {
                    &stderr_text
                };
                ai::trunc_chars(source, 1200)
            };
            if ["login", "log in", "sign in", "unauthoriz", "authenticat"]
                .iter()
                .any(|token| error_text.contains(token))
            {
                return Err(AiFailure::Omni(OmniFailure::LoginRequired(format!(
                    "OmniRush CLIのログインが必要です。CLI出力: {tail}"
                ))));
            }
            if [
                "unknown model",
                "invalid model",
                "model not found",
                "model unavailable",
            ]
            .iter()
            .any(|token| error_text.contains(token))
            {
                return Err(AiFailure::Omni(OmniFailure::Error(format!(
                    "選択したOmniRushモデルを利用できません。モデル一覧を開き直してください。詳細: {tail}"
                ))));
            }
            let detail = if stderr_text.is_empty() && stdout_text.is_empty() {
                "stderr/stdout が空です".to_string()
            } else if stderr_text.is_empty() {
                stdout_text.clone()
            } else {
                stderr_text.clone()
            };
            let detail = strip_terminal_controls(&detail);
            let detail = ai::trunc_chars(&detail, 1800);
            return Err(AiFailure::Omni(OmniFailure::Error(format!(
                "OmniRush CLIがエラーを返しました (exit {})\n{detail}",
                output.status.code().unwrap_or(-1)
            ))));
        }
        if answer.is_empty() {
            let detail = if stderr_text.is_empty() {
                "CLIの標準出力が空です".to_string()
            } else {
                ai::trunc_chars(&stderr_text, 1000)
            };
            return Err(AiFailure::Omni(OmniFailure::Error(format!(
                "OmniRush CLIから空の回答が返りました。\n{detail}"
            ))));
        }
        Ok(answer)
    }
}

/// OmniRush CLI のパス解決（`cli_path`）。OMNIRUSH_CLI_PATH が
/// 実行ファイルならそれ、コマンド名なら PATH から探す。
fn omnirush_cli_path() -> Option<String> {
    let configured = ai::env_or(&real_env, "OMNIRUSH_CLI_PATH")
        .trim()
        .to_string();
    if !configured.is_empty() {
        if configured.contains('/') {
            return if is_executable(&configured) {
                Some(configured)
            } else {
                None
            };
        }
        return which(&configured);
    }
    which("omnirush")
}

fn is_executable(path: &str) -> bool {
    use std::os::unix::fs::PermissionsExt;
    std::fs::metadata(path)
        .map(|meta| meta.is_file() && meta.permissions().mode() & 0o111 != 0)
        .unwrap_or(false)
}

fn which(name: &str) -> Option<String> {
    let path_var = std::env::var("PATH").unwrap_or_default();
    for dir in path_var.split(':') {
        if dir.is_empty() {
            continue;
        }
        let candidate = format!("{dir}/{name}");
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

/// CLI 子プロセス用の最小環境（`chat` の child_env）。
/// Bot の API キー等は継承しない。
fn omnirush_child_env(executable: &str) -> Vec<(String, String)> {
    let home = std::env::var("HOME").unwrap_or_default();
    let mut entries: Vec<String> = Vec::new();
    if let Some(parent) = std::path::Path::new(executable).parent() {
        entries.push(parent.to_string_lossy().into_owned());
    }
    if let Some(node) = which("node") {
        if let Some(parent) = std::path::Path::new(&node).parent() {
            entries.push(parent.to_string_lossy().into_owned());
        }
    } else {
        // nvm 配下の最新 Node を探す（systemd 起動時の保険、原本どおり）
        let nvm_root = std::path::Path::new(&home)
            .join(".nvm")
            .join("versions")
            .join("node");
        if let Ok(read) = std::fs::read_dir(&nvm_root) {
            let mut candidates: Vec<std::path::PathBuf> = read
                .flatten()
                .map(|entry| entry.path().join("bin").join("node"))
                .filter(|path| {
                    path.is_file()
                        && std::fs::metadata(path)
                            .map(|m| {
                                use std::os::unix::fs::PermissionsExt;
                                m.permissions().mode() & 0o111 != 0
                            })
                            .unwrap_or(false)
                })
                .collect();
            candidates.sort();
            if let Some(newest) = candidates.last() {
                if let Some(parent) = newest.parent() {
                    entries.push(parent.to_string_lossy().into_owned());
                }
            }
        }
    }
    for extra in ["/usr/local/bin", "/usr/bin", "/bin"] {
        entries.push(extra.to_string());
    }
    entries.dedup();
    vec![
        ("HOME".to_string(), home),
        ("PATH".to_string(), entries.join(":")),
        ("LANG".to_string(), "C.UTF-8".to_string()),
        ("LC_ALL".to_string(), "C.UTF-8".to_string()),
    ]
}

/// 端末制御文字の除去（OmniRush のエラー詳細整形）。
fn strip_terminal_controls(text: &str) -> String {
    let mut out = String::new();
    let mut chars = text.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            if chars.peek() == Some(&'[') {
                chars.next();
                for next in chars.by_ref() {
                    if ('@'..='~').contains(&next) {
                        break;
                    }
                }
                continue;
            }
            continue;
        }
        if (c as u32) < 0x20 && !matches!(c, '\n' | '\r' | '\t') {
            continue;
        }
        out.push(c);
    }
    out
}

/// プロセスごとのランダム hex（DeepAI Code の _INSTANCE_ID 相当）。
fn random_hex(bytes: usize) -> String {
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
        ^ (std::process::id() as u64) << 32;
    let mut out = String::new();
    for _ in 0..bytes {
        // xorshift64* （乱数源は rand クレートでも良いが、識別子用途のため軽量に）
        seed ^= seed >> 12;
        seed ^= seed << 25;
        seed ^= seed >> 27;
        let value = seed.wrapping_mul(0x2545F4914F6CDD1D);
        out.push_str(&format!("{:02x}", (value >> 56) as u8));
    }
    out
}

/// DeepAI Code のマシンフィンガープリント（sha256 hex）。
/// 生のマシン ID は外へ出さない。
fn machine_fingerprint() -> String {
    use std::sync::OnceLock;
    static CACHE: OnceLock<String> = OnceLock::new();
    CACHE
        .get_or_init(|| {
            let mut raw = String::new();
            for path in ["/sys/class/dmi/id/product_uuid", "/etc/machine-id"] {
                if let Ok(value) = std::fs::read_to_string(path) {
                    let value = value.trim().to_string();
                    if !value.is_empty() {
                        raw = value;
                        break;
                    }
                }
            }
            let normalized: String = raw
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_lowercase();
            if normalized.is_empty() {
                return String::new();
            }
            crate::logic::general::bg_cutout::sha256(normalized.as_bytes())
                .iter()
                .map(|byte| format!("{byte:02x}"))
                .collect()
        })
        .clone()
}

/// URL からホスト名を取り出す（簡易版）。
fn url_host(url: &str) -> Option<String> {
    let rest = url.split("://").nth(1)?;
    let authority = rest.split(['/', '?', '#']).next()?;
    let authority = authority.rsplit('@').next()?;
    if let Some(stripped) = authority.strip_prefix('[') {
        return Some(stripped.split(']').next()?.to_string());
    }
    Some(authority.split(':').next()?.to_string())
}

/// ホスト名を IP 文字列へ解決する（失敗時は空）。
async fn resolve_host(host: &str) -> Vec<String> {
    if host.is_empty() {
        return Vec::new();
    }
    if host.parse::<std::net::IpAddr>().is_ok() {
        return vec![host.to_string()];
    }
    match tokio::net::lookup_host((host, 0)).await {
        Ok(iter) => iter.map(|addr| addr.ip().to_string()).collect(),
        Err(_) => Vec::new(),
    }
}

// ---------------------------------------------------------------------
// 検索結果 HTML の簡易パース（BeautifulSoup の置き換え）
// ---------------------------------------------------------------------

/// HTML エンティティの最小デコード。
fn decode_entities(text: &str) -> String {
    text.replace("&amp;", "&")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&nbsp;", " ")
}

/// タグを取り除いて空白を整える（get_text(" ") 相当の近似）。
fn html_to_plain(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ => {
                if !in_tag {
                    out.push(c);
                }
            }
        }
    }
    decode_entities(&out)
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// `<a ...>` タグを走査して (属性, 内側HTML) を返す。
fn scan_anchors(html: &str) -> Vec<(Vec<(String, String)>, String)> {
    let bytes = html.as_bytes();
    let mut anchors = Vec::new();
    let mut i = 0;
    while i + 2 < bytes.len() {
        if bytes[i] == b'<'
            && (bytes[i + 1] == b'a' || bytes[i + 1] == b'A')
            && (bytes[i + 2] == b' ' || bytes[i + 2] == b'>')
        {
            let Some(tag_end) = html[i..].find('>') else {
                break;
            };
            let tag = &html[i..i + tag_end];
            let attrs = parse_attrs(tag);
            let inner_start = i + tag_end + 1;
            let close = html[inner_start..]
                .to_lowercase()
                .find("</a>")
                .map(|pos| inner_start + pos);
            let inner = match close {
                Some(end) => html[inner_start..end].to_string(),
                None => String::new(),
            };
            anchors.push((attrs, inner));
            i = inner_start;
        } else {
            i += 1;
        }
    }
    anchors
}

fn parse_attrs(tag: &str) -> Vec<(String, String)> {
    let mut attrs = Vec::new();
    let mut rest = tag;
    while let Some(eq) = rest.find('=') {
        let name = rest[..eq]
            .split_whitespace()
            .last()
            .unwrap_or("")
            .to_lowercase();
        let after = &rest[eq + 1..];
        let value = if let Some(stripped) = after.strip_prefix('"') {
            match stripped.find('"') {
                Some(end) => {
                    let value = &stripped[..end];
                    rest = &stripped[end + 1..];
                    value.to_string()
                }
                None => {
                    rest = "";
                    stripped.to_string()
                }
            }
        } else if let Some(stripped) = after.strip_prefix('\'') {
            match stripped.find('\'') {
                Some(end) => {
                    let value = &stripped[..end];
                    rest = &stripped[end + 1..];
                    value.to_string()
                }
                None => {
                    rest = "";
                    stripped.to_string()
                }
            }
        } else {
            let value: String = after
                .chars()
                .take_while(|c| !c.is_whitespace() && *c != '>')
                .collect();
            rest = &after[value.len()..];
            value
        };
        if !name.is_empty() {
            attrs.push((name, decode_entities(&value)));
        }
        if rest.is_empty() {
            break;
        }
    }
    attrs
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|(key, _)| key == name)
        .map(|(_, value)| value.as_str())
}

fn class_has(attrs: &[(String, String)], needle: &str) -> bool {
    attr(attrs, "class")
        .map(|class| class.split_whitespace().any(|part| part == needle))
        .unwrap_or(false)
}

/// DuckDuckGo HTML の結果抽出（`.result a.result__a` + `.result__snippet`）。
fn parse_ddg_results(html: &str, base_url: &str) -> Vec<Json> {
    let anchors = scan_anchors(html);
    let mut results = Vec::new();
    // スニペットはタイトルリンクの後に来るため、出現順にペアにする
    let mut items: Vec<(String, String)> = Vec::new();
    for (attrs, inner) in &anchors {
        if class_has(attrs, "result__a") {
            if let Some(href) = attr(attrs, "href") {
                items.push((href.to_string(), html_to_plain(inner)));
            }
        }
    }
    let snippets: Vec<String> = anchors
        .iter()
        .filter(|(attrs, _)| class_has(attrs, "result__snippet"))
        .map(|(_, inner)| html_to_plain(inner))
        .collect();
    for (index, (href, title)) in items.iter().enumerate() {
        let url = web_search::unwrap_result_url(href, base_url);
        let snippet = snippets.get(index).cloned().unwrap_or_default();
        results.push(ai::obj(vec![
            ("title", Json::Str(ai::trunc_chars(title, 300))),
            ("url", Json::Str(url)),
            ("snippet", Json::Str(ai::trunc_chars(&snippet, 700))),
        ]));
    }
    results
}

/// Bing の結果抽出（`li.b_algo` 内の `h2 a` + `p`）。
fn parse_bing_results(html: &str, base_url: &str) -> Vec<Json> {
    let lowered = html.to_lowercase();
    let mut results = Vec::new();
    let mut search_from = 0;
    while let Some(found) = lowered[search_from..].find("b_algo") {
        let block_start = search_from + found;
        let block_end = lowered[block_start..]
            .find("b_algo")
            .map(|pos| block_start + pos)
            .unwrap_or(html.len());
        let block = &html[block_start..block_end.min(html.len())];
        search_from = block_start + "b_algo".len();
        let anchors = scan_anchors(block);
        let Some((attrs, inner)) = anchors.first() else {
            continue;
        };
        let Some(href) = attr(attrs, "href") else {
            continue;
        };
        let url = web_search::unwrap_result_url(href, base_url);
        // スニペットは最初の <p> のテキスト
        let snippet = match (
            block.to_lowercase().find("<p"),
            block.to_lowercase().find("</p>"),
        ) {
            (Some(start), Some(end)) if end > start => html_to_plain(&block[start..end]),
            _ => String::new(),
        };
        results.push(ai::obj(vec![
            (
                "title",
                Json::Str(ai::trunc_chars(&html_to_plain(inner), 300)),
            ),
            ("url", Json::Str(url)),
            ("snippet", Json::Str(ai::trunc_chars(&snippet, 700))),
        ]));
    }
    results
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::shared::http::{HttpResponse, MockTransport};

    fn chat_payload(text: &str) -> serde_json::Value {
        serde_json::json!({
            "choices": [{"message": {"content": text}}]
        })
    }

    #[tokio::test]
    async fn router_chat_uses_first_route() {
        // 環境変数はプロセス共有のため、このテストでは routes() が空に
        // なる前提（AI_PROVIDER_ORDER 未設定）で「失敗」を確認する。
        let clients = AiClients::with_transport(Arc::new(MockTransport::new(vec![])));
        let messages = vec![ai::obj(vec![
            ("role", Json::Str("user".to_string())),
            ("content", Json::Str("hi".to_string())),
        ])];
        let result = clients.router_chat(&messages, 100).await;
        assert_eq!(result.unwrap_err(), AiFailure::Failed);
    }

    #[tokio::test]
    async fn call_route_extracts_text_and_records_429_cooldown() {
        let mock = Arc::new(MockTransport::new(vec![
            MockTransport::json_response(200, &chat_payload(" 回答 ")),
            Ok(HttpResponse {
                status: 429,
                headers: vec![("Retry-After".to_string(), "30".to_string())],
                body: Vec::new(),
            }),
        ]));
        let clients = AiClients::with_transport(mock.clone());
        let route = provider_router::Route {
            name: "groq".to_string(),
            model: "m1".to_string(),
            base_url: "https://example.invalid/v1".to_string(),
            api_key: "dummy".to_string(),
        };
        let messages = vec![ai::obj(vec![
            ("role", Json::Str("user".to_string())),
            ("content", Json::Str("hi".to_string())),
        ])];
        let text = clients
            .call_route(&route, &messages, 100, None, Duration::from_secs(5))
            .await
            .unwrap();
        assert_eq!(text, "回答");
        // リクエスト形式: POST /chat/completions + Bearer
        {
            let recorded = mock.requests.lock().unwrap();
            assert_eq!(
                recorded[0].url,
                "https://example.invalid/v1/chat/completions"
            );
            assert!(recorded[0]
                .headers
                .iter()
                .any(|(k, v)| k == "Authorization" && v == "Bearer dummy"));
            let body: serde_json::Value =
                serde_json::from_slice(recorded[0].body.as_ref().unwrap()).unwrap();
            assert_eq!(body["model"], serde_json::json!("m1"));
            assert_eq!(body["max_tokens"], serde_json::json!(100));
        }
        // 429 → クールダウン記録 + Failed
        let err = clients
            .call_route(&route, &messages, 100, None, Duration::from_secs(5))
            .await
            .unwrap_err();
        assert_eq!(err, AiFailure::Failed);
        let cooldowns = clients.cooldowns.lock().await;
        assert!(cooldowns.get("groq").copied().unwrap_or(0.0) > clients.now());
    }

    #[tokio::test]
    async fn deepai_chat_requires_key() {
        // DEEPAI_API_KEY 未設定の環境では認証エラー（キー未設定）になる
        if deepai_code::api_key(&real_env).is_empty() {
            let clients = AiClients::with_transport(Arc::new(MockTransport::new(vec![])));
            let messages = vec![ai::obj(vec![
                ("role", Json::Str("user".to_string())),
                ("content", Json::Str("hi".to_string())),
            ])];
            let err = clients
                .deepai_chat("deepaicode::muse-ember", &messages, None)
                .await
                .unwrap_err();
            assert!(matches!(err, AiFailure::DeepAiAuth(_)), "{err:?}");
        }
    }

    #[test]
    fn json_conversion_round_trip() {
        let value = ai::obj(vec![
            ("a", Json::Int(3)),
            (
                "b",
                Json::Arr(vec![Json::Str("x".to_string()), Json::Num(1.5)]),
            ),
            ("c", Json::Bool(true)),
            ("d", Json::Null),
        ]);
        let serde_value = to_serde(&value);
        assert_eq!(from_serde(&serde_value), value);
    }

    #[test]
    fn ddg_parse_extracts_results() {
        let html = r#"<div class="result">
          <a rel="nofollow" class="result__a" href="//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fpage">Example Title</a>
          <a class="result__snippet" href="//duckduckgo.com/l/?uddg=x">Snippet <b>text</b> here</a>
        </div>"#;
        let results = parse_ddg_results(html, "https://html.duckduckgo.com/html/?q=x");
        assert_eq!(results.len(), 1);
        assert_eq!(
            ai::py_str_or_empty(results[0].get("url")),
            "https://example.com/page"
        );
        assert_eq!(
            ai::py_str_or_empty(results[0].get("title")),
            "Example Title"
        );
        assert_eq!(
            ai::py_str_or_empty(results[0].get("snippet")),
            "Snippet text here"
        );
    }

    #[test]
    fn terminal_controls_are_stripped() {
        assert_eq!(strip_terminal_controls("a\x1b[31mred\x1b[0m\x07b"), "aredb");
    }
}
