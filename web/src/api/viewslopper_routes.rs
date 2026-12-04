//! viewslopper の診断エンドポイント。
//!
//! 原本: deshihito/BOT web/app/api/viewslopper/route.ts（POST /api/viewslopper）
//! POST { url } → サーバー側でページを取得（SPA の殻しか取れない場合は描画経由で
//! 取り直す）し、採点の判断は LLM に寄せ、合計の集計だけコードで行う。
//! LLM が使えない場合は従来の決定的採点＋ルールベース診断にフォールバックする。
//! どちらの経路かは scoreSource で返す。
//!
//! ルート登録（api/mod.rs の Router への追加）は統合担当が行う。

use std::sync::Arc;

use axum::extract::{Request, State};
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Value};

use crate::weblib::viewslopper::{score_page, score_ux, validate_view_url};
use crate::weblib::viewslopper_server::{
    assess_appearance_with, assess_with, diagnose_with, fetch_page_with, ReqwestDeepaiClient,
    ReqwestViewHttp, SystemDns, ViewFetchError,
};
use crate::AppState;

use super::request::header_str;
use super::respond;

/// 原本 route.ts の publicOrigin: x-forwarded-proto / x-forwarded-host を
/// 優先し、無ければリクエスト URL 自身のプロトコルと Host から組み立てる。
pub fn public_origin(headers: &HeaderMap, uri: &Uri) -> String {
    let protocol = header_str(headers, "x-forwarded-proto")
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .unwrap_or_else(|| uri.scheme_str().unwrap_or("http").to_string());
    let host = header_str(headers, "x-forwarded-host")
        .and_then(|v| v.split(',').next())
        .map(|v| v.trim().to_string())
        .filter(|v| !v.is_empty())
        .or_else(|| header_str(headers, "host").map(|v| v.to_string()))
        .or_else(|| uri.authority().map(|a| a.to_string()))
        .unwrap_or_default();
    format!("{protocol}://{host}")
}

/// POST /api/viewslopper 本体。
pub async fn post_viewslopper(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let (parts, body) = req.into_parts();
    if let Some(origin) = header_str(&parts.headers, "origin") {
        if origin != public_origin(&parts.headers, &parts.uri) {
            return respond::error_json(StatusCode::FORBIDDEN, "リクエストを確認できません。");
        }
    }
    let bytes = match axum::body::to_bytes(body, usize::MAX).await {
        Ok(bytes) => bytes,
        Err(_) => {
            return respond::error_json(StatusCode::BAD_REQUEST, "入力を確認できません。");
        }
    };
    let parsed: Value = match serde_json::from_slice(&bytes) {
        Ok(value) => value,
        Err(_) => {
            return respond::error_json(StatusCode::BAD_REQUEST, "入力を確認できません。");
        }
    };
    let Some(url) = validate_view_url(parsed.get("url")) else {
        return respond::error_json(
            StatusCode::BAD_REQUEST,
            "URLを確認しろ（http/https の公開ページだけが対象だ）。",
        );
    };

    let http = ReqwestViewHttp::new();
    let dns = SystemDns;
    let page = match fetch_page_with(&http, &dns, &url).await {
        Ok(page) => page,
        Err(ViewFetchError(message)) => {
            return respond::error_json(StatusCode::UNPROCESSABLE_ENTITY, &message);
        }
    };
    let heuristic = score_page(&page);
    let heuristic_ux = score_ux(&page.ux);
    let client = ReqwestDeepaiClient::from_config(&state.config);
    let vision_override = state
        .config
        .viewslopper_vision_model
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty());
    // 本文採点と外観採点は独立に走らせる（外観はスクショ＋vision で時間がかかる）。
    let (assessed, appearance_outcome) = tokio::join!(
        assess_with(&client, &page, &heuristic),
        assess_appearance_with(&http, &client, &page, vision_override),
    );
    let appearance = match &appearance_outcome {
        Some(outcome) => {
            let mut value = serde_json::to_value(&outcome.result)
                .unwrap_or_else(|_| json!({ "score": 0, "grade": "", "findings": [] }));
            if let Some(obj) = value.as_object_mut() {
                obj.insert(
                    "screenshotUrl".to_string(),
                    Value::String(outcome.screenshot_url.clone()),
                );
            }
            value
        }
        None => Value::Null,
    };
    let ux = json!({
        "friction": heuristic_ux.friction,
        "grade": heuristic_ux.grade,
        "findings": heuristic_ux.findings,
        "signals": page.ux,
    });
    if let Some(assessed) = assessed {
        return respond::ok_json(json!({
            "url": page.url,
            "title": page.title,
            "description": page.description,
            "headings": page.headings,
            "textChars": page.text.chars().count(),
            "rendered": page.rendered,
            "score": assessed.total,
            "grade": assessed.grade,
            "dimensions": assessed.dimensions,
            "diagnosis": assessed.diagnosis,
            "diagnosisSource": "llm",
            "scoreSource": "llm",
            "ux": ux,
            "appearance": appearance,
        }));
    }
    let diagnosis = diagnose_with(&client, &page, &heuristic).await;
    respond::ok_json(json!({
        "url": page.url,
        "title": page.title,
        "description": page.description,
        "headings": page.headings,
        "textChars": page.text.chars().count(),
        "rendered": page.rendered,
        "score": heuristic.total,
        "grade": heuristic.grade,
        "dimensions": heuristic.dimensions,
        "diagnosis": diagnosis.items,
        "diagnosisSource": if diagnosis.llm { "llm" } else { "rules" },
        "scoreSource": "rules",
        "ux": ux,
        "appearance": appearance,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::dashboard::DashboardService;
    use crate::rooms::RoomStores;

    fn test_state() -> Arc<AppState> {
        Arc::new(AppState {
            config: Config::default(),
            bot_api: None,
            dashboard: DashboardService::default(),
            rooms: Arc::new(RoomStores::new(None)),
        })
    }

    #[test]
    fn public_origin_prefers_forwarded_headers() {
        let mut headers = HeaderMap::new();
        headers.insert("x-forwarded-proto", "https, http".parse().unwrap());
        headers.insert("x-forwarded-host", "agobot.app, internal".parse().unwrap());
        headers.insert("host", "localhost:3000".parse().unwrap());
        let uri: Uri = "/api/viewslopper".parse().unwrap();
        assert_eq!(public_origin(&headers, &uri), "https://agobot.app");
    }

    #[test]
    fn public_origin_falls_back_to_host_header() {
        let mut headers = HeaderMap::new();
        headers.insert("host", "example.com:8080".parse().unwrap());
        let uri: Uri = "http://example.com:8080/api/viewslopper".parse().unwrap();
        assert_eq!(public_origin(&headers, &uri), "http://example.com:8080");
    }

    #[tokio::test]
    async fn origin_mismatch_is_403() {
        let req = Request::builder()
            .method("POST")
            .uri("/api/viewslopper")
            .header("origin", "https://evil.example.com")
            .header("host", "agobot.app")
            .body(axum::body::Body::from("{}"))
            .unwrap();
        let response = post_viewslopper(State(test_state()), req).await;
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
    }

    #[tokio::test]
    async fn invalid_json_is_400() {
        let req = Request::builder()
            .method("POST")
            .uri("/api/viewslopper")
            .header("host", "agobot.app")
            .body(axum::body::Body::from("not json"))
            .unwrap();
        let response = post_viewslopper(State(test_state()), req).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
    }

    #[tokio::test]
    async fn private_url_is_400() {
        let req = Request::builder()
            .method("POST")
            .uri("/api/viewslopper")
            .header("host", "agobot.app")
            .body(axum::body::Body::from(
                r#"{"url":"https://192.168.1.1/admin"}"#,
            ))
            .unwrap();
        let response = post_viewslopper(State(test_state()), req).await;
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: Value = serde_json::from_slice(&body).unwrap();
        assert_eq!(
            value,
            json!({ "error": "URLを確認しろ（http/https の公開ページだけが対象だ）。" })
        );
    }
}
