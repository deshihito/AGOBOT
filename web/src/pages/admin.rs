//! 管理・広告まわりのダッシュボード系ページ。
//!
//! 原本: deshihito/BOT web/app/admin/page.tsx、app/admin/ads/page.tsx、
//! app/dashboard/ads/page.tsx、app/dashboard/admin/ads/page.tsx。
//! オーナー判定は API 側（api/ads_routes.rs の owner_discord_id /
//! weblib::ads_core::is_owner_user）と同一の流儀で、一致しない場合は
//! 存在自体を悟らせないため 404 にする（/dashboard/admin/ads だけは
//! 未ログイン時に /login へ送るのが原本の挙動）。
//! AdsClient / AdminAdsClient の対話部分（申請一覧の取得・送信・審査操作）は
//! クライアント部品のため WASM バッチ担当で、ここでは初期描画
//! （読み込み中…）までをサーバー描画で再現する。

use std::sync::Arc;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;

use super::{esc, header_user, redirect_to, render_not_found, render_page, PageMeta};
use crate::auth::session::{read_cookie, read_session_info, SessionInfo, SESSION_COOKIE};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::ads_core::is_owner_user;
use crate::AppState;

fn page_session(state: &AppState, headers: &HeaderMap) -> Option<SessionInfo> {
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    read_session_info(
        read_cookie(cookie_header, SESSION_COOKIE).as_deref(),
        state.config.session_secret(),
        unix_ms_now(),
    )
}

/// 原本 lib/ads.ts の ownerDiscordId()（数字のみのときだけ有効）。
fn owner_discord_id(state: &AppState) -> Option<String> {
    let raw = state.config.owner_discord_id.as_deref()?.trim();
    if !raw.is_empty() && raw.bytes().all(|b| b.is_ascii_digit()) {
        Some(raw.to_string())
    } else {
        None
    }
}

fn page_meta(title: &str) -> PageMeta {
    PageMeta {
        title: Some(title.to_string()),
        title_full: true,
        noindex: true,
        ..Default::default()
    }
}

fn header_plain(title: &str) -> String {
    format!(
        "<div class=\"dashboard-header\"><h1>{}</h1></div>",
        esc(title)
    )
}

fn header_with_user(title: &str, username: &str) -> String {
    format!(
        "<div class=\"dashboard-header\"><h1>{}</h1><span class=\"user-chip\">{}</span></div>",
        esc(title),
        esc(username)
    )
}

/// 再ログインパネル（原本の simple-panel、見出しだけページごとに異なる）。
fn relogin_body(title: &str, heading: &str) -> String {
    format!(
        "<section class=\"dashboard-page\">{}\
<div class=\"simple-panel\"><h2>{}</h2>\
<p>サーバー一覧の表示に必要な許可が、今回のログインには含まれていません。</p>\
<p><a class=\"discord-login-button\" href=\"/api/auth/discord/authorize\">Discordでログインし直す</a></p></div></section>",
        header_plain(title),
        esc(heading)
    )
}

/// オーナーゲート。None は「404 を返せ」の合図。
/// `redirect_login` が true のページ（/dashboard/admin/ads）では未ログインを
/// 呼び出し側で先にリダイレクトする。
fn owner_session(state: &AppState, headers: &HeaderMap) -> Option<SessionInfo> {
    let session = page_session(state, headers)?;
    let owner = owner_discord_id(state)?;
    if is_owner_user(Some(&session.id), Some(&owner)) {
        Some(session)
    } else {
        None
    }
}

/// GET /admin （原本: app/admin/page.tsx）
pub async fn admin_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = header_user(&state, &headers);
    let Some(session) = owner_session(&state, &headers) else {
        return render_not_found(&state, "/admin", user.as_ref());
    };
    if session.sid.is_none() {
        return render_page(
            &state,
            "/admin",
            &page_meta("管理 | AGOBOT"),
            user.as_ref(),
            &relogin_body("管理", "管理には再ログインが必要です"),
        );
    }
    let body = format!(
        "<section class=\"dashboard-page\">{}\
<div class=\"page-heading compact-heading\"><h2>管理メニュー</h2>\
<p class=\"muted\">連携広告枠への掲載申請を承認・却下・停止します。</p></div>\
<nav class=\"dashboard-list\" aria-label=\"管理メニュー\">\
<a href=\"/admin/ads\" class=\"dashboard-card\">広告申請の審査</a></nav></section>",
        header_with_user("管理", &session.username)
    );
    render_page(
        &state,
        "/admin",
        &page_meta("管理 | AGOBOT"),
        user.as_ref(),
        &body,
    )
}

/// 審査ページ本体（/admin/ads と /dashboard/admin/ads で共用）。
fn admin_ads_response(
    state: &AppState,
    headers: &HeaderMap,
    path: &str,
    session: &SessionInfo,
) -> Response {
    let user = header_user(state, headers);
    if session.sid.is_none() {
        return render_page(
            state,
            path,
            &page_meta("広告申請の審査 | AGOBOT"),
            user.as_ref(),
            &relogin_body("広告申請の審査", "審査には再ログインが必要です"),
        );
    }
    // AdminAdsClient の初期描画（データ取得前）。
    let body = format!(
        "<section class=\"dashboard-page\">{}\
<p class=\"muted\" id=\"admin-ads-root\">読み込み中…</p></section>",
        header_with_user("広告申請の審査", &session.username)
    );
    render_page(
        state,
        path,
        &page_meta("広告申請の審査 | AGOBOT"),
        user.as_ref(),
        &body,
    )
}

/// GET /admin/ads （原本: app/admin/ads/page.tsx。未ログインでも 404）
pub async fn admin_ads_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let user = header_user(&state, &headers);
    let Some(session) = owner_session(&state, &headers) else {
        return render_not_found(&state, "/admin/ads", user.as_ref());
    };
    admin_ads_response(&state, &headers, "/admin/ads", &session)
}

/// GET /dashboard/admin/ads （原本: app/dashboard/admin/ads/page.tsx。
/// 未ログインは /login、オーナーでなければ 404）
pub async fn dashboard_admin_ads_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    let user = header_user(&state, &headers);
    if page_session(&state, &headers).is_none() {
        return redirect_to("/login");
    }
    let Some(session) = owner_session(&state, &headers) else {
        return render_not_found(&state, "/dashboard/admin/ads", user.as_ref());
    };
    admin_ads_response(&state, &headers, "/dashboard/admin/ads", &session)
}

/// GET /dashboard/ads （原本: app/dashboard/ads/page.tsx）
pub async fn dashboard_ads_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
) -> Response {
    let user = header_user(&state, &headers);
    let Some(session) = page_session(&state, &headers) else {
        return redirect_to("/login");
    };
    if session.sid.is_none() {
        return render_page(
            &state,
            "/dashboard/ads",
            &page_meta("サーバー広告の申請 | AGOBOT"),
            user.as_ref(),
            &relogin_body("サーバー広告の申請", "申請には再ログインが必要です"),
        );
    }
    let context = state
        .dashboard
        .get_dashboard_context(state.bot_api.as_ref(), &session, unix_ms_now())
        .await;
    let Some(context) = context else {
        let body = format!(
            "<section class=\"dashboard-page\">{}\
<div class=\"simple-panel\"><h2>サーバー一覧を取得できませんでした</h2>\
<p>Discordとの通信に失敗したか、ログインの有効期限が切れています。ログインし直してください。</p>\
<p><a class=\"discord-login-button\" href=\"/api/auth/discord/authorize\">Discordでログインし直す</a></p></div></section>",
            header_plain("サーバー広告の申請")
        );
        return render_page(
            &state,
            "/dashboard/ads",
            &page_meta("サーバー広告の申請 | AGOBOT"),
            user.as_ref(),
            &body,
        );
    };
    // AdsClient の初期描画（データ取得前）。
    let body = format!(
        "<section class=\"dashboard-page\">{}\
<div class=\"page-heading compact-heading\"><h2>連携広告枠への掲載申請</h2>\
<p class=\"muted\">あなたが管理していてAGOBOTが導入されているサーバーは、boardNotify RTAの記録表示に出る連携広告枠へ掲載を申請できます。 \
審査を通ると、他のサーバーの記録表示に順番で表示されます。掲載期限はないため、停止されるかAGOBOTがサーバーから退出するまで表示され続けます。</p></div>\
<p class=\"muted\" id=\"ads-root\">読み込み中…</p></section>",
        header_with_user("サーバー広告の申請", &context.user.username)
    );
    render_page(
        &state,
        "/dashboard/ads",
        &page_meta("サーバー広告の申請 | AGOBOT"),
        user.as_ref(),
        &body,
    )
}
