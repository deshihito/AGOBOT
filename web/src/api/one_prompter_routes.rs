//! One Prompter API。
//!
//! 原本:
//! - deshihito/BOT web/app/api/one-prompter/route.ts（POST）
//! - deshihito/BOT web/app/api/one-prompter/key/route.ts（GET/POST/DELETE）
//!
//! 生成は weblib/one_prompter（原本 lib/one-prompter/*）に委ねる。
//! API キー未設定・LLM 失敗時は { fallback: true } を返し、クライアントが
//! ルールベース版で続行する。キーの平文はレスポンスにもログにも出さない。

use std::sync::Arc;

use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderMap, StatusCode, Uri};
use axum::response::Response;
use serde_json::{json, Value};

use crate::api::coder_routes::coder_public_origin;
use crate::api::request::header_str;
use crate::api::respond;
use crate::auth::session::{
    read_cookie, read_session_info, session_owner_key, SessionInfo, SESSION_COOKIE,
};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::one_prompter::{
    delete_user_api_key, generate_followup_questions_with_llm, generate_questions_with_llm,
    is_user_key_enabled, load_user_api_key, load_user_api_key_meta, mask_from_tail,
    mask_user_api_key, revise_with_llm, save_user_api_key, synthesize_with_llm, validate_answers,
    validate_prompt_input, validate_revise_instruction, validate_rough, validate_user_api_key,
};
use crate::AppState;

/// 原本 route.ts のローカル publicOrigin（coder/run と同じ組み立て）。
fn public_origin(headers: &HeaderMap, uri: &Uri) -> String {
    coder_public_origin(headers, uri)
}

/// 原本 key/route.ts の sameOrigin。
fn same_origin(headers: &HeaderMap, uri: &Uri) -> bool {
    match header_str(headers, "origin") {
        None => true,
        Some(origin) => origin == public_origin(headers, uri),
    }
}

fn fallback() -> Response {
    respond::ok_json(json!({ "fallback": true }))
}

fn request_session(state: &AppState, headers: &HeaderMap) -> Option<SessionInfo> {
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    read_session_info(
        read_cookie(cookie_header, SESSION_COOKIE).as_deref(),
        state.config.session_secret(),
        unix_ms_now(),
    )
}

// ---------------------------------------------------------------- POST /one-prompter

pub async fn post_one_prompter(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if let Some(origin) = header_str(&headers, "origin") {
        if origin != public_origin(&headers, &uri) {
            return respond::error_json(StatusCode::FORBIDDEN, "リクエストを確認できません。");
        }
    }

    // ログイン中ユーザーが自前キーを登録していれば、そのキーだけで生成する
    // （共有キーへの自動フォールバックはしない）。読み取りに失敗した場合は
    // 従来どおり共有キーに倒す。ゲストは常に共有キー。
    let session = request_session(&state, &headers);
    let user_api_key = match &session {
        Some(session) => {
            let owner = session_owner_key(session.provider, &session.id);
            load_user_api_key(state.bot_api.as_ref(), &state.config, &owner).await
        }
        None => None,
    };
    let has_any_key = state.config.deepai_api_key().is_some() || user_api_key.is_some();
    let api_key = user_api_key.as_deref();

    let parsed: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return respond::error_json(StatusCode::BAD_REQUEST, "入力を確認できません。"),
    };
    let get = |name: &str| parsed.get(name);

    // revise は rough を使わないので、先に捌く
    if get("action").and_then(|v| v.as_str()) == Some("revise") {
        let prompt = validate_prompt_input(get("prompt"));
        let instruction = validate_revise_instruction(get("instruction"));
        let (Some(prompt), Some(instruction)) = (prompt, instruction) else {
            return respond::error_json(StatusCode::BAD_REQUEST, "入力を確認してください。");
        };
        if !has_any_key {
            return fallback();
        }
        let lang_present = parsed.get("lang").is_some();
        return match revise_with_llm(
            &state.config,
            &prompt,
            &instruction,
            get("lang"),
            lang_present,
            get("think"),
            api_key,
        )
        .await
        {
            Some(revised) => respond::ok_json(json!({ "prompt": revised })),
            None => fallback(),
        };
    }

    let Some(rough) = validate_rough(get("rough")) else {
        return respond::error_json(StatusCode::BAD_REQUEST, "入力を確認してください。");
    };

    // 共有キーも自前キーも無い場合は最初からフォールバック。
    if !has_any_key {
        return fallback();
    }

    match get("action").and_then(|v| v.as_str()) {
        Some("questions") => {
            if parsed.get("answers").is_some() {
                // 深掘り（2ラウンド目）。空配列は「深掘りなし」の正常系なので
                // fallback と区別して返す。
                let Some(prior_answers) = validate_answers(get("answers")) else {
                    return respond::error_json(
                        StatusCode::BAD_REQUEST,
                        "入力を確認してください。",
                    );
                };
                return match generate_followup_questions_with_llm(
                    &state.config,
                    &rough,
                    &prior_answers,
                    get("think"),
                    api_key,
                )
                .await
                {
                    Some(followups) => respond::ok_json(json!({ "questions": followups })),
                    None => fallback(),
                };
            }
            match generate_questions_with_llm(
                &state.config,
                &rough,
                get("count"),
                get("think"),
                api_key,
            )
            .await
            {
                Some(questions) => respond::ok_json(json!({ "questions": questions })),
                None => fallback(),
            }
        }
        Some("synthesize") => {
            let Some(answers) = validate_answers(get("answers")) else {
                return respond::error_json(StatusCode::BAD_REQUEST, "入力を確認してください。");
            };
            match synthesize_with_llm(
                &state.config,
                &rough,
                &answers,
                get("lang"),
                get("think"),
                api_key,
            )
            .await
            {
                Some(prompt) => respond::ok_json(json!({ "prompt": prompt })),
                None => fallback(),
            }
        }
        _ => respond::error_json(StatusCode::BAD_REQUEST, "入力を確認してください。"),
    }
}

// ---------------------------------------------------------------- /one-prompter/key

pub async fn get_one_prompter_key(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    let Some(session) = request_session(&state, &headers) else {
        return respond::error_json(StatusCode::UNAUTHORIZED, "ログインが必要です。");
    };
    if !is_user_key_enabled(&state.config) {
        return respond::ok_json(json!({ "enabled": false, "registered": false, "masked": null }));
    }
    let owner = session_owner_key(session.provider, &session.id);
    let meta = load_user_api_key_meta(state.bot_api.as_ref(), &state.config, &owner).await;
    respond::ok_json(json!({
        "enabled": true,
        "registered": meta.is_some(),
        "masked": meta.map(|m| mask_from_tail(&m.tail)),
    }))
}

pub async fn post_one_prompter_key(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
    body: Bytes,
) -> Response {
    if !same_origin(&headers, &uri) {
        return respond::error_json(StatusCode::FORBIDDEN, "リクエストを確認できません。");
    }
    let Some(session) = request_session(&state, &headers) else {
        return respond::error_json(StatusCode::UNAUTHORIZED, "ログインが必要です。");
    };
    if !is_user_key_enabled(&state.config) {
        return respond::error_json(StatusCode::BAD_REQUEST, "この機能は現在使えません。");
    }
    let parsed: Value = match serde_json::from_slice(&body) {
        Ok(value) => value,
        Err(_) => return respond::error_json(StatusCode::BAD_REQUEST, "入力を確認できません。"),
    };
    let Some(api_key) = validate_user_api_key(parsed.get("apiKey")) else {
        return respond::error_json(StatusCode::BAD_REQUEST, "APIキーの形式を確認してください。");
    };
    let owner = session_owner_key(session.provider, &session.id);
    let saved = save_user_api_key(
        state.bot_api.as_ref(),
        &state.config,
        &owner,
        &api_key,
        unix_ms_now(),
    )
    .await;
    if !saved {
        return respond::error_json(StatusCode::INTERNAL_SERVER_ERROR, "保存できませんでした。");
    }
    respond::ok_json(json!({ "registered": true, "masked": mask_user_api_key(&api_key) }))
}

pub async fn delete_one_prompter_key(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    uri: Uri,
) -> Response {
    if !same_origin(&headers, &uri) {
        return respond::error_json(StatusCode::FORBIDDEN, "リクエストを確認できません。");
    }
    let Some(session) = request_session(&state, &headers) else {
        return respond::error_json(StatusCode::UNAUTHORIZED, "ログインが必要です。");
    };
    let owner = session_owner_key(session.provider, &session.id);
    delete_user_api_key(state.bot_api.as_ref(), &state.config, &owner).await;
    respond::ok_json(json!({ "registered": false, "masked": null }))
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::Request;
    use tower::ServiceExt;

    use crate::auth::session::{create_session, AuthProvider, DiscordUser};
    use crate::config::Config;

    fn session_cookie(secret: &str) -> String {
        create_session(
            &DiscordUser {
                id: "42".to_string(),
                username: "ago".to_string(),
                avatar: Some(None),
                provider: Some(AuthProvider::Discord),
            },
            None,
            secret,
            unix_ms_now(),
        )
        .unwrap()
    }

    async fn body_json(response: Response) -> Value {
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        serde_json::from_slice(&body).unwrap()
    }

    #[tokio::test]
    async fn post_fallback_without_any_key() {
        // キー未設定なら検証を通った入力でも { fallback: true }。
        let app = crate::app(Config::from_pairs([
            ("DISCORD_CLIENT_SECRET", "csecret"),
            ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
        ]));
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/one-prompter")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"action":"questions","rough":"テストしたい"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(body_json(response).await, json!({ "fallback": true }));

        // rough が不正なら 400。
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/one-prompter")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"action":"questions","rough":"  "}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);

        // JSON でない → 400 入力を確認できません。
        let response = app
            .oneshot(
                Request::post("/api/one-prompter")
                    .header("content-type", "application/json")
                    .body(Body::from("junk"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body_json(response).await,
            json!({ "error": "入力を確認できません。" })
        );
    }

    #[tokio::test]
    async fn post_origin_mismatch_is_403() {
        let app = crate::app(Config::from_pairs([("AGOBOT_WEB_STATIC_DIR", "/tmp")]));
        let response = app
            .oneshot(
                Request::post("/api/one-prompter")
                    .header("host", "agobot.app")
                    .header("origin", "https://evil.example")
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"action":"questions","rough":"x"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        assert_eq!(
            body_json(response).await,
            json!({ "error": "リクエストを確認できません。" })
        );
    }

    #[tokio::test]
    async fn post_revise_validates_before_key_check() {
        let app = crate::app(Config::from_pairs([("AGOBOT_WEB_STATIC_DIR", "/tmp")]));
        // revise の入力が不正ならキー未設定でも 400（フォールバックではない）。
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/one-prompter")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"action":"revise","prompt":"","instruction":"短く"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        // 入力が正しければキー未設定でフォールバック。
        let response = app
            .oneshot(
                Request::post("/api/one-prompter")
                    .header("content-type", "application/json")
                    .body(Body::from(
                        r#"{"action":"revise","prompt":"完成プロンプト","instruction":"短く"}"#,
                    ))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(body_json(response).await, json!({ "fallback": true }));
    }

    #[tokio::test]
    async fn key_routes_require_login() {
        let app = crate::app(Config::from_pairs([("AGOBOT_WEB_STATIC_DIR", "/tmp")]));
        for method in ["GET", "POST", "DELETE"] {
            let response = app
                .clone()
                .oneshot(
                    Request::builder()
                        .method(method)
                        .uri("/api/one-prompter/key")
                        .header("content-type", "application/json")
                        .body(Body::from("{}"))
                        .unwrap(),
                )
                .await
                .unwrap();
            assert_eq!(response.status(), StatusCode::UNAUTHORIZED, "{method}");
            assert_eq!(
                body_json(response).await,
                json!({ "error": "ログインが必要です。" }),
                "{method}"
            );
        }
    }

    #[tokio::test]
    async fn key_get_reports_disabled_without_secret() {
        let config = Config::from_pairs([
            ("DISCORD_CLIENT_SECRET", "csecret"),
            ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
        ]);
        let app = crate::app(config);
        let response = app
            .oneshot(
                Request::get("/api/one-prompter/key")
                    .header(
                        "cookie",
                        format!("ago_session={}", session_cookie("csecret")),
                    )
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        assert_eq!(
            body_json(response).await,
            json!({ "enabled": false, "registered": false, "masked": null })
        );
    }

    #[tokio::test]
    async fn key_post_rejects_bad_origin_and_disabled() {
        let config = Config::from_pairs([
            ("DISCORD_CLIENT_SECRET", "csecret"),
            ("AGOBOT_WEB_STATIC_DIR", "/tmp"),
        ]);
        let app = crate::app(config);
        // Origin 不一致 → 403（セッション確認より先）。
        let response = app
            .clone()
            .oneshot(
                Request::post("/api/one-prompter/key")
                    .header("host", "agobot.app")
                    .header("origin", "https://evil.example")
                    .header("content-type", "application/json")
                    .body(Body::from("{}"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::FORBIDDEN);
        // 機能無効（鍵 env なし）→ 400 この機能は現在使えません。
        let response = app
            .oneshot(
                Request::post("/api/one-prompter/key")
                    .header(
                        "cookie",
                        format!("ago_session={}", session_cookie("csecret")),
                    )
                    .header("content-type", "application/json")
                    .body(Body::from(r#"{"apiKey":"sk-12345678"}"#))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        assert_eq!(
            body_json(response).await,
            json!({ "error": "この機能は現在使えません。" })
        );
    }
}
