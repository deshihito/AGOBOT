//! 汎用 HTTP クライアント基盤（バッチ AY で新設）。
//!
//! Python 版は各所で aiohttp を直接使っていた（ai_provider_router /
//! ai_deepai_code / ai_context / web_search 等）。Rust 版では HTTP 実行を
//! このモジュールに寄せ、呼び出し側は [`HttpTransport`] トレイト越しに
//! 使う。テストでは [`MockTransport`] に差し替えられる（実キー・実接続
//! なしで配線を検証するための境界）。
//!
//! - 秘密情報（API キー等）は呼び出し側がヘッダーとして渡すだけで、
//!   このモジュールは保持もログ出力もしない。
//! - エラー本文は鍵やプロンプトが混ざる上流があるため、ステータスと
//!   ヘッダーだけを返し、本文は呼び出し側の判断で読む
//!   （Python 版 ai_provider_router の「エラーボディは記録しない」方針）。

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::Mutex;
use std::time::Duration;

/// 非同期関数の戻り値（async-trait 依存を避けるための Box 化）。
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// HTTP リクエスト。
#[derive(Debug, Clone, PartialEq)]
pub struct HttpRequest {
    pub method: String,
    pub url: String,
    pub headers: Vec<(String, String)>,
    pub body: Option<Vec<u8>>,
    /// 全体のタイムアウト（Python 版 aiohttp.ClientTimeout(total=...) 相当）。
    pub timeout: Duration,
    /// リダイレクトを追うか（DeepAI Code は追わないのが仕様）。
    pub follow_redirects: bool,
}

impl HttpRequest {
    pub fn get(url: impl Into<String>) -> Self {
        HttpRequest {
            method: "GET".to_string(),
            url: url.into(),
            headers: Vec::new(),
            body: None,
            timeout: Duration::from_secs(45),
            follow_redirects: true,
        }
    }

    /// JSON 本文つき POST（Content-Type: application/json を付ける）。
    pub fn post_json(url: impl Into<String>, body: &serde_json::Value) -> Self {
        HttpRequest {
            method: "POST".to_string(),
            url: url.into(),
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: Some(serde_json::to_vec(body).unwrap_or_default()),
            timeout: Duration::from_secs(45),
            follow_redirects: true,
        }
    }

    pub fn with_header(mut self, name: &str, value: impl Into<String>) -> Self {
        self.headers.push((name.to_string(), value.into()));
        self
    }

    pub fn timeout(mut self, timeout: Duration) -> Self {
        self.timeout = timeout;
        self
    }

    pub fn follow_redirects(mut self, follow: bool) -> Self {
        self.follow_redirects = follow;
        self
    }
}

/// HTTP レスポンス。本文はバイト列で保持し、解釈は呼び出し側が行う。
#[derive(Debug, Clone, PartialEq)]
pub struct HttpResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// ヘッダーを大文字小文字を区別せず引く。
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// Content-Type に "json" を含むか（Python 版 _request の判定）。
    pub fn is_json_content(&self) -> bool {
        self.header("Content-Type")
            .map(|value| value.to_lowercase().contains("json"))
            .unwrap_or(false)
    }

    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// JSON として読む。失敗したら None（Python 版の payload=None 相当）。
    pub fn json(&self) -> Option<serde_json::Value> {
        serde_json::from_slice(&self.body).ok()
    }
}

/// 通信レベルの失敗（接続不可・タイムアウト等）。ステータスを持たない。
#[derive(Debug, Clone, PartialEq)]
pub struct HttpError {
    pub message: String,
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for HttpError {}

/// ストリーミング応答。ステータスとヘッダーは確定済みで、本文は
/// チャンク列として届く（Python 版 aiohttp の逐次読み相当）。
pub struct StreamResponse {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub chunks: tokio::sync::mpsc::Receiver<Result<Vec<u8>, HttpError>>,
}

impl StreamResponse {
    /// ヘッダーを大文字小文字を区別せず引く。
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// HTTP 実行の差し替え境界。実運用は [`ReqwestTransport`]、テストは
/// [`MockTransport`]。
pub trait HttpTransport: Send + Sync {
    fn request(&self, req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>>;

    /// ストリーミング受信。既定実装は通常リクエストに倒し、本文全体を
    /// 1チャンクとして流す（モック・簡易 transport 用）。
    fn request_stream(&self, req: HttpRequest) -> BoxFuture<'_, Result<StreamResponse, HttpError>> {
        Box::pin(async move {
            let response = self.request(req).await?;
            let (tx, rx) = tokio::sync::mpsc::channel(4);
            if !response.body.is_empty() {
                let _ = tx.try_send(Ok(response.body));
            }
            Ok(StreamResponse {
                status: response.status,
                headers: response.headers,
                chunks: rx,
            })
        })
    }
}

/// reqwest による実 transport。リクエストごとにタイムアウトと
/// リダイレクト方針が変わるため、クライアントは都度組み立てる
/// （Python 版が呼び出しごとに ClientSession を作るのと同じ）。
pub struct ReqwestTransport;

impl HttpTransport for ReqwestTransport {
    fn request(&self, req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
        Box::pin(async move {
            let policy = if req.follow_redirects {
                reqwest::redirect::Policy::limited(10)
            } else {
                reqwest::redirect::Policy::none()
            };
            let client = reqwest::Client::builder()
                .timeout(req.timeout)
                .redirect(policy)
                .build()
                .map_err(|e| HttpError {
                    message: e.to_string(),
                })?;
            let method =
                reqwest::Method::from_bytes(req.method.as_bytes()).map_err(|_| HttpError {
                    message: format!("不正なメソッドです: {}", req.method),
                })?;
            let mut builder = client.request(method, &req.url);
            for (name, value) in &req.headers {
                builder = builder.header(name.as_str(), value.as_str());
            }
            if let Some(body) = req.body {
                builder = builder.body(body);
            }
            let response = builder.send().await.map_err(|e| HttpError {
                message: e.to_string(),
            })?;
            let status = response.status().as_u16();
            let headers = response
                .headers()
                .iter()
                .map(|(name, value)| {
                    (
                        name.as_str().to_string(),
                        value.to_str().unwrap_or_default().to_string(),
                    )
                })
                .collect();
            let body = response
                .bytes()
                .await
                .map_err(|e| HttpError {
                    message: e.to_string(),
                })?
                .to_vec();
            Ok(HttpResponse {
                status,
                headers,
                body,
            })
        })
    }

    fn request_stream(&self, req: HttpRequest) -> BoxFuture<'_, Result<StreamResponse, HttpError>> {
        Box::pin(async move {
            let policy = if req.follow_redirects {
                reqwest::redirect::Policy::limited(10)
            } else {
                reqwest::redirect::Policy::none()
            };
            let client = reqwest::Client::builder()
                .timeout(req.timeout)
                .redirect(policy)
                .build()
                .map_err(|e| HttpError {
                    message: e.to_string(),
                })?;
            let method =
                reqwest::Method::from_bytes(req.method.as_bytes()).map_err(|_| HttpError {
                    message: format!("不正なメソッドです: {}", req.method),
                })?;
            let mut builder = client.request(method, &req.url);
            for (name, value) in &req.headers {
                builder = builder.header(name.as_str(), value.as_str());
            }
            if let Some(body) = req.body {
                builder = builder.body(body);
            }
            let mut response = builder.send().await.map_err(|e| HttpError {
                message: e.to_string(),
            })?;
            let status = response.status().as_u16();
            let headers = response
                .headers()
                .iter()
                .map(|(name, value)| {
                    (
                        name.as_str().to_string(),
                        value.to_str().unwrap_or_default().to_string(),
                    )
                })
                .collect();
            let (tx, rx) = tokio::sync::mpsc::channel::<Result<Vec<u8>, HttpError>>(8);
            tokio::spawn(async move {
                loop {
                    match response.chunk().await {
                        Ok(Some(chunk)) => {
                            if tx.send(Ok(chunk.to_vec())).await.is_err() {
                                break;
                            }
                        }
                        Ok(None) => break,
                        Err(error) => {
                            let _ = tx
                                .send(Err(HttpError {
                                    message: error.to_string(),
                                }))
                                .await;
                            break;
                        }
                    }
                }
            });
            Ok(StreamResponse {
                status,
                headers,
                chunks: rx,
            })
        })
    }
}

/// テスト用の差し替え transport。登録した応答を順に返し、受け取った
/// リクエストを記録する。
pub struct MockTransport {
    responses: Mutex<VecDeque<Result<HttpResponse, HttpError>>>,
    pub requests: Mutex<Vec<HttpRequest>>,
}

impl MockTransport {
    pub fn new(responses: Vec<Result<HttpResponse, HttpError>>) -> Self {
        MockTransport {
            responses: Mutex::new(responses.into()),
            requests: Mutex::new(Vec::new()),
        }
    }

    /// JSON 応答を簡単に作る。
    pub fn json_response(
        status: u16,
        value: &serde_json::Value,
    ) -> Result<HttpResponse, HttpError> {
        Ok(HttpResponse {
            status,
            headers: vec![("Content-Type".to_string(), "application/json".to_string())],
            body: serde_json::to_vec(value).unwrap_or_default(),
        })
    }
}

impl HttpTransport for MockTransport {
    fn request(&self, req: HttpRequest) -> BoxFuture<'_, Result<HttpResponse, HttpError>> {
        Box::pin(async move {
            self.requests.lock().unwrap().push(req);
            self.responses
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or_else(|| {
                    Err(HttpError {
                        message: "MockTransport: 応答が登録されていません".to_string(),
                    })
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mock_transport_records_and_replays() {
        let mock = MockTransport::new(vec![MockTransport::json_response(
            200,
            &serde_json::json!({"ok": true}),
        )]);
        let req = HttpRequest::post_json(
            "https://example.invalid/v1/chat",
            &serde_json::json!({"a": 1}),
        )
        .with_header("Authorization", "Bearer dummy");
        let res = mock.request(req).await.unwrap();
        assert_eq!(res.status, 200);
        assert_eq!(res.json().unwrap()["ok"], serde_json::json!(true));
        assert!(res.is_json_content());
        {
            let recorded = mock.requests.lock().unwrap();
            assert_eq!(recorded.len(), 1);
            assert_eq!(recorded[0].method, "POST");
            assert_eq!(recorded[0].headers[1].0, "Authorization");
            assert_eq!(recorded[0].headers[1].1, "Bearer dummy");
        }
        // 応答が尽きたらエラー
        let err = mock
            .request(HttpRequest::get("https://example.invalid/"))
            .await
            .unwrap_err();
        assert!(err.message.contains("応答が登録されていません"));
    }

    #[tokio::test]
    async fn mock_stream_delivers_body_as_chunks() {
        let mock = MockTransport::new(vec![Ok(HttpResponse {
            status: 200,
            headers: vec![("Content-Type".to_string(), "text/event-stream".to_string())],
            body: b"data: {\"a\":1}\n\n".to_vec(),
        })]);
        let mut stream = mock
            .request_stream(HttpRequest::get("https://example.invalid/sse"))
            .await
            .unwrap();
        assert_eq!(stream.status, 200);
        assert_eq!(stream.header("content-type"), Some("text/event-stream"));
        let chunk = stream.chunks.recv().await.unwrap().unwrap();
        assert_eq!(chunk, b"data: {\"a\":1}\n\n".to_vec());
        assert!(stream.chunks.recv().await.is_none());
    }

    #[test]
    fn response_header_lookup_is_case_insensitive() {
        let res = HttpResponse {
            status: 429,
            headers: vec![("Retry-After".to_string(), "12".to_string())],
            body: Vec::new(),
        };
        assert_eq!(res.header("retry-after"), Some("12"));
        assert_eq!(res.header("RETRY-AFTER"), Some("12"));
        assert_eq!(res.header("missing"), None);
    }
}
