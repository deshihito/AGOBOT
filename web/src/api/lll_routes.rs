//! LLL（画像鑑定カードバトル）API のルート群。
//!
//! 原本: deshihito/BOT web/app/api/lll/ 配下10本
//! （session / profile / team / grow / mission / appraise / pvp /
//! battle/start / battle/action / battle/[id]）。
//! 実体は weblib::lll_server（原本 lib/lll/lll-server.ts）。
//! LllError はステータスと文言をそのまま返し、それ以外はルート別の
//! 500 フォールバック文言で包む（原本どおり）。

use std::collections::HashMap;
use std::sync::Arc;

use axum::extract::{Path, Query, Request, State};
use axum::http::StatusCode;
use axum::response::Response;
use serde_json::{json, Value};

use crate::weblib::lll_server::{
    self, AppraiseRequest, BattleRequestBody, BattleStartRequest, GrowRequest, LllEnv, LllError,
};
use crate::AppState;

use super::respond;
use super::room_http::read_json_body;

fn env_of(state: &AppState) -> LllEnv<'_> {
    LllEnv {
        config: &state.config,
        bot: state.bot_api.as_ref(),
    }
}

fn error_response(error: LllError, _fallback: &str) -> Response {
    let status = StatusCode::from_u16(error.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    respond::error_json(status, &error.message)
}

/// セッション開始。既存トークンが有効ならそのプロフィール、無ければ新規発行＋スターター付与。
/// ボディ無し・JSON でなくても新規セッションとして扱う（原本どおり）。
pub async fn post_session(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let bytes = axum::body::to_bytes(req.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap_or_default();
    let body: Option<Value> = serde_json::from_slice(&bytes).ok();
    let token = lll_server::parse_session_body(body.as_ref());
    match lll_server::get_or_create_profile(&env_of(&state), token.as_deref()).await {
        Ok(result) => respond::ok_json(serde_json::to_value(result).unwrap_or(Value::Null)),
        Err(error) => error_response(error, "セッションを開始できませんでした"),
    }
}

/// プロフィール取得。
pub async fn get_profile(
    State(state): State<Arc<AppState>>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let token_value = query.get("token").map(|t| Value::String(t.clone()));
    let token = match lll_server::parse_token(token_value.as_ref()) {
        Ok(token) => token,
        Err(error) => return error_response(error, "プロフィールを取得できませんでした"),
    };
    match lll_server::get_profile(&env_of(&state), &token).await {
        Some(profile) => respond::ok_json(
            json!({ "profile": serde_json::to_value(profile).unwrap_or(Value::Null) }),
        ),
        None => respond::error_json(StatusCode::NOT_FOUND, "プロフィールが見つかりません。"),
    }
}

/// チーム（3枚）保存。
pub async fn post_team(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let (token, team_ids) = lll_server::parse_team_body(&body)?;
        lll_server::set_team(&env_of(&state), &token, &team_ids).await
    }
    .await;
    match result {
        Ok(profile) => respond::ok_json(
            json!({ "profile": serde_json::to_value(profile).unwrap_or(Value::Null) }),
        ),
        Err(error) => error_response(error, "チームを保存できませんでした"),
    }
}

/// 強化・限界突破・覚醒・分解・ロック・お気に入り・調律・遺物・カスタムデッキ・両替。
pub async fn post_grow(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let env = env_of(&state);
    let result: Result<Value, LllError> = async {
        fn to_value<T: serde::Serialize>(result: Result<T, LllError>) -> Result<Value, LllError> {
            match result {
                Ok(value) => Ok(serde_json::to_value(value).unwrap_or(Value::Null)),
                Err(error) => Err(error),
            }
        }
        let input = lll_server::parse_grow_body(&body)?;
        match input {
            GrowRequest::Exchange { token } => {
                to_value(lll_server::exchange_lumen(&env, &token).await)
            }
            GrowRequest::LimitBreak { token, card_id } => to_value(
                lll_server::limit_break_card(&env, &token, &card_id)
                    .await
                    .map(|(profile, card)| json!({ "profile": profile, "card": card })),
            ),
            GrowRequest::Awaken { token, card_id } => to_value(
                lll_server::awaken_card(&env, &token, &card_id)
                    .await
                    .map(|(profile, card)| json!({ "profile": profile, "card": card })),
            ),
            GrowRequest::Dismantle { token, card_ids } => {
                to_value(lll_server::dismantle_cards(&env, &token, &card_ids).await)
            }
            GrowRequest::Lock { token, card_id } => {
                to_value(lll_server::toggle_lock_card(&env, &token, &card_id).await)
            }
            GrowRequest::Favorite { token, card_id } => to_value(
                lll_server::set_favorite_card(&env, &token, &card_id)
                    .await
                    .map(|profile| json!({ "profile": profile })),
            ),
            GrowRequest::CustomDeck { token, counts } => to_value(
                lll_server::set_custom_tactic_deck(&env, &token, &counts)
                    .await
                    .map(|profile| json!({ "profile": profile })),
            ),
            GrowRequest::PlayerName { token, name } => to_value(
                lll_server::set_player_name(&env, &token, &name)
                    .await
                    .map(|profile| json!({ "profile": profile })),
            ),
            GrowRequest::CraftRelic { token, relic_id } => {
                to_value(lll_server::craft_relic(&env, &token, &relic_id).await)
            }
            GrowRequest::EquipRelics { token, relic_ids } => to_value(
                lll_server::equip_relics(&env, &token, &relic_ids)
                    .await
                    .map(|profile| json!({ "profile": profile })),
            ),
            GrowRequest::TuneTrait {
                token,
                card_id,
                trait_kind,
            } => to_value(
                lll_server::tune_card_trait(&env, &token, &card_id, trait_kind)
                    .await
                    .map(|(profile, card)| json!({ "profile": profile, "card": card })),
            ),
            GrowRequest::TuneSkill2 {
                token,
                card_id,
                skill_kind,
            } => to_value(
                lll_server::tune_card_skill2(&env, &token, &card_id, skill_kind)
                    .await
                    .map(|(profile, card)| json!({ "profile": profile, "card": card })),
            ),
            GrowRequest::LevelUp { token, card_id } => to_value(
                lll_server::grow_card(&env, &token, &card_id)
                    .await
                    .map(|(profile, card)| json!({ "profile": profile, "card": card })),
            ),
        }
    }
    .await;
    match result {
        Ok(value) => respond::ok_json(value),
        Err(error) => error_response(error, "強化できませんでした"),
    }
}

/// デイリーミッション / 実績報酬の受け取り。
pub async fn post_mission(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        let (token, kind, id) = lll_server::parse_mission_body(&body)?;
        lll_server::claim_mission(&env_of(&state), &token, &kind, &id).await
    }
    .await;
    match result {
        Ok(result) => respond::ok_json(serde_json::to_value(result).unwrap_or(Value::Null)),
        Err(error) => error_response(error, "報酬を受け取れませんでした"),
    }
}

/// 画像スカウト（鑑定）またはチケット召喚。
pub async fn post_appraise(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let env = env_of(&state);
    let result = async {
        match lll_server::parse_appraise_body(&body)? {
            AppraiseRequest::Ticket { token } => lll_server::ticket_summon(&env, &token).await,
            AppraiseRequest::Image {
                token,
                features,
                image_data_url,
            } => lll_server::appraise(&env, &token, &features, &image_data_url).await,
        }
    }
    .await;
    match result {
        Ok(result) => respond::ok_json(serde_json::to_value(result).unwrap_or(Value::Null)),
        Err(error) => error_response(error, "鑑定できませんでした"),
    }
}

/// 模擬PvP対戦相手（ゴーストライバル一覧）の取得。
pub async fn post_pvp(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let result = async {
        if !body.is_object() {
            return Err(LllError::new(400, "リクエストの形式が正しくありません。"));
        }
        let token = lll_server::parse_token(body.get("token"))?;
        lll_server::list_pvp_rivals(&env_of(&state), &token).await
    }
    .await;
    match result {
        Ok(rivals) => respond::ok_json(
            json!({ "rivals": serde_json::to_value(rivals).unwrap_or(Value::Null) }),
        ),
        Err(error) => error_response(error, "対戦相手を読み込めませんでした"),
    }
}

/// 対戦開始（ラダー / 深淵の試練 / 模擬PvP）。
pub async fn post_battle_start(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let env = env_of(&state);
    let result = async {
        match lll_server::parse_battle_start_body(&body)? {
            BattleStartRequest::Abyss {
                token,
                floor,
                tactic_deck_id,
            } => {
                lll_server::start_abyss_battle(&env, &token, floor, tactic_deck_id.as_deref()).await
            }
            BattleStartRequest::Pvp {
                token,
                rival_id,
                tactic_deck_id,
            } => {
                lll_server::start_pvp_battle(&env, &token, &rival_id, tactic_deck_id.as_deref())
                    .await
            }
            BattleStartRequest::Ladder {
                token,
                tier_index,
                tactic_deck_id,
            } => {
                lll_server::start_battle(&env, &token, tier_index, tactic_deck_id.as_deref()).await
            }
        }
    }
    .await;
    match result {
        Ok(result) => respond::ok_json(serde_json::to_value(result).unwrap_or(Value::Null)),
        Err(error) => error_response(error, "対戦を開始できませんでした"),
    }
}

/// 行動・戦術・オート進行を適用する。進めた状態と最新のプロフィールを返す。
pub async fn post_battle_action(State(state): State<Arc<AppState>>, req: Request) -> Response {
    let body = match read_json_body(req.into_body()).await {
        Ok(body) => body,
        Err(response) => return response,
    };
    let env = env_of(&state);
    let result = async {
        match lll_server::parse_battle_action_body(&body)? {
            BattleRequestBody::Auto { token, battle_id } => {
                lll_server::battle_auto_step(&env, &token, &battle_id).await
            }
            BattleRequestBody::Tactic {
                token,
                battle_id,
                card_id,
            } => lll_server::battle_tactic(&env, &token, &battle_id, &card_id).await,
            BattleRequestBody::Action {
                token,
                battle_id,
                action,
            } => lll_server::battle_action(&env, &token, &battle_id, &action).await,
        }
    }
    .await;
    match result {
        Ok(result) => respond::ok_json(serde_json::to_value(result).unwrap_or(Value::Null)),
        Err(error) => error_response(error, "操作を処理できませんでした"),
    }
}

/// 対戦状態の取得（ポーリング用）。
pub async fn get_battle(
    State(state): State<Arc<AppState>>,
    Path(id): Path<String>,
    Query(query): Query<HashMap<String, String>>,
) -> Response {
    let result = async {
        let battle_id = lll_server::parse_battle_id(&id)?;
        let token_value = query.get("token").map(|t| Value::String(t.clone()));
        let token = lll_server::parse_token(token_value.as_ref())?;
        lll_server::get_battle(&env_of(&state), &token, &battle_id).await
    }
    .await;
    match result {
        Ok(battle) => respond::ok_json(json!({ "battle": battle })),
        Err(error) => error_response(error, "対戦を取得できませんでした"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::http::{Method, Request};
    use axum::routing::{get, post};
    use axum::Router;
    use tower::ServiceExt;

    use crate::config::Config;
    use crate::dashboard::DashboardService;

    fn test_router() -> Router {
        let state = Arc::new(AppState {
            config: Config::default(),
            bot_api: None,
            dashboard: DashboardService::default(),
            rooms: Arc::new(crate::rooms::RoomStores::new(None)),
        });
        Router::new()
            .route("/lll/session", post(post_session))
            .route("/lll/profile", get(get_profile))
            .route("/lll/team", post(post_team))
            .route("/lll/grow", post(post_grow))
            .route("/lll/mission", post(post_mission))
            .route("/lll/appraise", post(post_appraise))
            .route("/lll/pvp", post(post_pvp))
            .route("/lll/battle/start", post(post_battle_start))
            .route("/lll/battle/action", post(post_battle_action))
            .route("/lll/battle/{id}", get(get_battle))
            .with_state(state)
    }

    async fn send(
        router: &Router,
        method: Method,
        uri: &str,
        body: Option<Value>,
    ) -> (StatusCode, Value) {
        let mut builder = Request::builder().method(method).uri(uri);
        let body = match body {
            Some(value) => {
                builder = builder.header("content-type", "application/json");
                Body::from(value.to_string())
            }
            None => Body::empty(),
        };
        let response = router
            .clone()
            .oneshot(builder.body(body).unwrap())
            .await
            .unwrap();
        let status = response.status();
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap_or(Value::Null);
        (status, value)
    }

    #[tokio::test]
    async fn session_profile_battle_http_flow() {
        let router = test_router();
        let (status, created) = send(&router, Method::POST, "/lll/session", Some(json!({}))).await;
        assert_eq!(status, StatusCode::OK);
        let token = created["token"].as_str().unwrap().to_string();
        assert_eq!(created["profile"]["cards"].as_array().unwrap().len(), 3);

        let (status, fetched) = send(
            &router,
            Method::GET,
            &format!("/lll/profile?token={token}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(fetched["profile"]["token"], json!(token));

        let (status, err) = send(&router, Method::GET, "/lll/profile?token=short", None).await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(err["error"], json!("トークンが正しくありません。"));

        let (status, started) = send(
            &router,
            Method::POST,
            "/lll/battle/start",
            Some(json!({ "token": token, "tierIndex": 0 })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let battle_id = started["battleId"].as_str().unwrap().to_string();

        let (status, fetched_battle) = send(
            &router,
            Method::GET,
            &format!("/lll/battle/{battle_id}?token={token}"),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(fetched_battle["battle"]["id"], json!(battle_id));

        // まだ解放されていないティアは 400
        let (status, err) = send(
            &router,
            Method::POST,
            "/lll/battle/start",
            Some(json!({ "token": token, "tierIndex": 5 })),
        )
        .await;
        assert_eq!(status, StatusCode::BAD_REQUEST);
        assert_eq!(err["error"], json!("このティアはまだ解放されていません。"));
    }

    #[tokio::test]
    async fn invalid_json_and_pvp() {
        let router = test_router();
        // JSON でないボディは 400（句点なし文言）
        let response = router
            .clone()
            .oneshot(
                Request::builder()
                    .method(Method::POST)
                    .uri("/lll/team")
                    .body(Body::from("not json"))
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(response.status(), StatusCode::BAD_REQUEST);
        let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        let value: Value = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(value["error"], json!("リクエストの形式が正しくありません"));

        let (_, created) = send(&router, Method::POST, "/lll/session", Some(json!({}))).await;
        let token = created["token"].as_str().unwrap().to_string();
        let (status, rivals) = send(
            &router,
            Method::POST,
            "/lll/pvp",
            Some(json!({ "token": token })),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(rivals["rivals"].as_array().unwrap().len() >= 3);
    }
}
