//! 独立シェル／クライアント前提ページ群（coder、one-prompter、viewslopper、
//! bgcut、activity/music）。
//!
//! 原本: deshihito/BOT web/app/ 配下の各 page.tsx / layout.tsx。
//! クライアント部品の対話部分（送信・質問フロー・診断実行・画像処理・
//! メニュー開閉など）は WASM バッチ担当で、ここでは各部品の初期描画を
//! サーバー描画で原本どおりに再現する。

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;

use super::{
    breadcrumbs_labels, current_user, esc, header_user, redirect_to, render_page, PageMeta,
    SITE_TITLE,
};
use crate::auth::session::{
    read_cookie, read_session_info, AuthProvider, SessionInfo, SESSION_COOKIE,
};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::bgcut::get_bgcut_session;
use crate::weblib::bgcut_core::BgCutPurpose;
use crate::weblib::bgcut_token::BgCutTokenStatus;
use crate::weblib::site::SITE_URL;
use crate::AppState;

/// GET /activity/music （原本: app/activity/music/page.tsx。/games への送客スタブ）
pub async fn activity_music_page() -> Response {
    redirect_to("/games")
}

/// GET /coder （原本: app/coder/page.tsx + CoderClient の初期描画）
pub async fn coder_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    if current_user(&state, &headers).is_none() {
        return redirect_to("/login");
    }
    let user = header_user(&state, &headers);
    // CoderClient の初期状態（入力が空のため送信ボタンは disabled）。
    let body = "<section class=\"coder-page\">\
<div class=\"coder-heading\"><h1>AGO Coder</h1><a href=\"/dashboard\">戻る</a></div>\
<form class=\"coder-form\"><textarea aria-label=\"入力\"></textarea>\
<button type=\"submit\" disabled>送信</button></form></section>";
    let meta = PageMeta {
        title: Some("AGO Coder | AGOBOT".to_string()),
        title_full: true,
        canonical: Some("/coder".to_string()),
        ..Default::default()
    };
    render_page(&state, "/coder", &meta, user.as_ref(), body)
}

const OP_DESCRIPTION: &str = "雑な意見を、神プロンプトに。漠然とした『やりたいこと』を二択の質問で詰め切り、完成プロンプトに仕上げるサービスです。";
/// 原本 app/one-prompter/page.tsx の OP_ICON（ロゴA「プロンプト記号」）。
const OP_ICON: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 64 64'%3E%3Crect x='6' y='6' width='52' height='52' rx='14' fill='%2317191c'/%3E%3Cpath d='M21 23 L31 32 L21 41' stroke='%23ffffff' stroke-width='5.5' fill='none' stroke-linecap='round' stroke-linejoin='round'/%3E%3Crect x='35' y='38.5' width='11' height='5' rx='2.5' fill='%23ffffff'/%3E%3C/svg%3E";
/// 原本 OpHeader の OpLogoMark（size=28）。
const OP_LOGO_MARK: &str = "<svg width=\"28\" height=\"28\" viewBox=\"0 0 64 64\" aria-hidden=\"true\" focusable=\"false\">\
<rect x=\"6\" y=\"6\" width=\"52\" height=\"52\" rx=\"14\" fill=\"#17191c\" />\
<path d=\"M21 23 L31 32 L21 41\" stroke=\"#ffffff\" stroke-width=\"5.5\" fill=\"none\" stroke-linecap=\"round\" stroke-linejoin=\"round\" />\
<rect x=\"35\" y=\"38.5\" width=\"11\" height=\"5\" rx=\"2.5\" fill=\"#ffffff\" /></svg>";

fn op_page_session(state: &AppState, headers: &HeaderMap) -> Option<SessionInfo> {
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    read_session_info(
        read_cookie(cookie_header, SESSION_COOKIE).as_deref(),
        state.config.session_secret(),
        unix_ms_now(),
    )
}

/// OpMenu が必要とするデータ（原本 layout.tsx がセッションから作る）。
/// クライアント（WASM）へ JSON アイランドで渡す。
fn op_menu_config(state: &AppState, headers: &HeaderMap) -> String {
    let user = op_page_session(state, headers).map(|session| {
        let avatar_url = match session.provider {
            AuthProvider::Google => session.avatar.clone(),
            AuthProvider::Discord => Some(crate::weblib::dashboard_core::user_avatar_url(
                &session.id,
                session.avatar.as_deref(),
            )),
        };
        serde_json::json!({ "name": session.username, "avatarUrl": avatar_url })
    });
    serde_json::json!({
        "user": user,
        "googleEnabled": state.config.is_google_configured(),
        "userKeyEnabled": crate::weblib::one_prompter::is_user_key_enabled(&state.config),
    })
    .to_string()
    .replace('<', "\\u003c")
}

/// GET /one-prompter （原本: app/one-prompter/layout.tsx + page.tsx +
/// OnePrompterClient の入力フェーズ初期描画、OpMenu は閉状態）
pub async fn one_prompter_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let client = "<div class=\"op-panel\">\
<label class=\"op-label\" for=\"op-input\">やりたいこと</label>\
<p class=\"op-count\">漠然としていて大丈夫です。思いついたままの言葉で書いてください。あとは二択の質問で細かく詰めていきます。</p>\
<textarea id=\"op-input\" placeholder=\"例：転職の自己PRを書きたい\" rows=\"3\" maxlength=\"500\" autofocus></textarea>\
<div class=\"op-settings\" role=\"group\" aria-label=\"設定\">\
<span class=\"op-settings-label\">設定</span>\
<div class=\"op-countrow\"><span class=\"op-countlabel\">質問の数</span>\
<button type=\"button\" class=\"op-suboption\">3問</button>\
<button type=\"button\" class=\"op-suboption selected\">5問</button>\
<button type=\"button\" class=\"op-suboption\">8問</button></div>\
<div class=\"op-countrow\"><span class=\"op-countlabel\">プロンプトの言語</span>\
<button type=\"button\" class=\"op-suboption\">日本語</button>\
<button type=\"button\" class=\"op-suboption\">英語</button>\
<button type=\"button\" class=\"op-suboption selected\">AI向け（英語フレーム）</button></div>\
<div class=\"op-countrow\"><span class=\"op-countlabel\">思考</span>\
<button type=\"button\" class=\"op-suboption\" aria-pressed=\"false\">より考える</button></div>\
</div>\
<div class=\"op-actions\"><button type=\"button\" class=\"op-primary\" disabled>質問に答える</button></div>\
</div>";
    let body = format!(
        "<div class=\"op-shell\">\
<header class=\"op-header\"><p class=\"op-brand\">{OP_LOGO_MARK}One Prompter</p>\
<div class=\"op-header-right\"><div class=\"op-menu\">\
<button type=\"button\" class=\"op-menu-button\" aria-label=\"メニュー\" aria-haspopup=\"true\" aria-expanded=\"false\">☰</button>\
<script type=\"application/json\" id=\"op-config\">{}</script>\
</div></div></header>\
<div class=\"op-page\"><div class=\"page-heading\"><h1 class=\"op-lead\">雑な意見を、神プロンプトに。</h1></div>{client}</div>\
<footer class=\"op-footer\" aria-hidden=\"true\"></footer></div>",
        op_menu_config(&state, &headers)
    );
    let meta = PageMeta {
        title: Some("One Prompter".to_string()),
        title_full: true,
        description: Some(OP_DESCRIPTION.to_string()),
        canonical: Some("/one-prompter".to_string()),
        icon: Some(OP_ICON.to_string()),
        og_site_name: Some("One Prompter".to_string()),
        og_url: Some(format!("{SITE_URL}/one-prompter")),
        twitter_card: Some("summary".to_string()),
        omit_og_image: true,
        ..Default::default()
    };
    render_page(&state, "/one-prompter", &meta, None, &body)
}

const VS_DESCRIPTION: &str = "URLを投げると、ページの Slop 度を証拠つきで容赦なく言い渡す。Slop Score・診断・UX摩擦・外観まで、言い訳無用の毒舌診断。";
/// 原本 app/viewslopper/page.tsx の VS_ICON。
const VS_ICON: &str = "data:image/svg+xml,%3Csvg xmlns='http://www.w3.org/2000/svg' viewBox='0 0 64 64'%3E%3Crect x='6' y='6' width='52' height='52' rx='14' fill='%2317191c'/%3E%3Crect x='18' y='36' width='7' height='12' rx='2' fill='%23ffffff'/%3E%3Crect x='29' y='28' width='7' height='20' rx='2' fill='%23ffffff'/%3E%3Crect x='40' y='18' width='7' height='30' rx='2' fill='%23e5484d'/%3E%3C/svg%3E";

/// 原本 app/viewslopper/layout.tsx の外枠。
fn vs_shell(children: &str) -> String {
    format!(
        "<div class=\"vs-shell\">\
<header class=\"vs-header\" style=\"padding:16px 20px\">\
<span style=\"font-weight:700;letter-spacing:0.02em\">viewslopper</span></header>\
{children}\
<footer class=\"vs-footer\" aria-hidden=\"true\" style=\"height:48px\"></footer></div>"
    )
}

const VS_CONTAINER_STYLE: &str = "max-width:720px;margin:0 auto;padding:28px 20px 0";

/// GET /viewslopper （原本: app/viewslopper/page.tsx + ViewslopperClient の初期描画）
pub async fn viewslopper_page(State(state): State<Arc<AppState>>) -> Response {
    let client = "<div><div style=\"display:flex;gap:8px\">\
<input type=\"url\" inputmode=\"url\" placeholder=\"https://…\" aria-label=\"晒すURL\" \
style=\"flex:1;min-width:0;padding:12px 14px;border-radius:10px;border:1px solid #2c2f36;background:#17191c;color:#f2f3f5;font-size:16px\" />\
<button type=\"button\" disabled \
style=\"padding:12px 20px;border-radius:10px;border:none;font-weight:700;font-size:16px;background:#2c2f36;color:#8a8f98;cursor:default\">晒す</button>\
</div></div>";
    let children = format!(
        "<div style=\"{VS_CONTAINER_STYLE}\">\
<h1 style=\"font-size:26px;line-height:1.35;margin:0 0 8px\">そのページ、どれだけ Slop か暴いてやる。</h1>\
<p style=\"color:#b6bac2;margin:0 0 20px;line-height:1.7\">URLを入れろ。Slop Score と証拠つきの言い渡しを返す。甘い言葉は期待するな。</p>\
{client}\
<p style=\"margin-top:28px\"><a href=\"/viewslopper/history\" style=\"color:#8a8f98;font-size:13px\">過去の晒し上げを見る →</a></p></div>"
    );
    let body = vs_shell(&children);
    let meta = PageMeta {
        title: Some("viewslopper".to_string()),
        title_full: true,
        description: Some(VS_DESCRIPTION.to_string()),
        canonical: Some("/viewslopper".to_string()),
        icon: Some(VS_ICON.to_string()),
        og_site_name: Some("viewslopper".to_string()),
        og_url: Some(format!("{SITE_URL}/viewslopper")),
        twitter_card: Some("summary".to_string()),
        omit_og_image: true,
        ..Default::default()
    };
    render_page(&state, "/viewslopper", &meta, None, &body)
}

/// GET /viewslopper/history （原本: app/viewslopper/history/page.tsx。
/// 一覧は localStorage 由来のためクライアント部品が担当し、サーバー描画は
/// 読み込み中表示まで。メタ情報は持たないためレイアウト既定のまま）
pub async fn viewslopper_history_page(State(state): State<Arc<AppState>>) -> Response {
    let children = format!(
        "<div style=\"{VS_CONTAINER_STYLE}\">\
<a href=\"/viewslopper\" style=\"color:#8a8f98;font-size:13px;text-decoration:none\">← また晒しに行く</a>\
<h1 style=\"font-size:24px;margin:14px 0 6px\">晒し上げの記録</h1>\
<p style=\"color:#8a8f98;font-size:13px;margin:0 0 20px;line-height:1.7\">証拠はこの端末にのみ残る（最大50件）。消せば無かったことになるが、スコアは変わらない。</p>\
<p style=\"color:#8a8f98\">読み込み中…</p></div>"
    );
    let body = vs_shell(&children);
    let meta = PageMeta {
        title: Some(SITE_TITLE.to_string()),
        title_full: true,
        ..Default::default()
    };
    render_page(&state, "/viewslopper/history", &meta, None, &body)
}

/// 原本 BgCutClient の expiresText（JST の HH:MM、2桁）。
fn jst_hh_mm(expires_at_seconds: f64) -> String {
    let jst_ms = (expires_at_seconds * 1000.0) as i64 + 9 * 3_600_000;
    let secs = jst_ms.rem_euclid(86_400_000) / 1000;
    format!("{:02}:{:02}", secs / 3600, (secs % 3600) / 60)
}

fn bgcut_gone_page(
    state: &AppState,
    headers: &HeaderMap,
    title: &str,
    body_text: &str,
) -> Response {
    let user = header_user(state, headers);
    let body = format!(
        "<div>{}\
<div class=\"page-heading\"><h1>{}</h1><p class=\"muted\">{}</p></div>\
<p>背景透過は Discord の /general パネル「背景透過・絵文字/スタンプ化」から リンクを発行して使います。リンクの有効期限は60分です。</p></div>",
        breadcrumbs_labels(&[("背景透過", None)]),
        esc(title),
        esc(body_text)
    );
    let meta = PageMeta {
        title: Some("背景透過・絵文字/スタンプ化".to_string()),
        description: Some(
            "画像やGIFの背景透過と、Discordの絵文字／スタンプ用への圧縮を、あなたのブラウザの中で行います。"
                .to_string(),
        ),
        noindex: true,
        ..Default::default()
    };
    render_page(state, "/bgcut", &meta, user.as_ref(), &body)
}

/// GET /bgcut/{token} （原本: app/bgcut/[token]/page.tsx + BgCutClient の初期描画。
/// 画像処理本体はブラウザ内処理のため WASM バッチ担当）
pub async fn bgcut_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(token): Path<String>,
) -> Response {
    let now_seconds = unix_ms_now() / 1000;
    let status = get_bgcut_session(&token, state.config.bot_api_key.as_deref(), now_seconds);
    match status {
        BgCutTokenStatus::Unconfigured => bgcut_gone_page(
            &state,
            &headers,
            "この環境では利用できません",
            "リンク検証の基盤が未設定のため、背景透過ページを開けません。",
        ),
        BgCutTokenStatus::Invalid => bgcut_gone_page(
            &state,
            &headers,
            "リンクが正しくありません",
            "背景透過のリンクが正しくないか、既に使われています。",
        ),
        BgCutTokenStatus::Expired { .. } => bgcut_gone_page(
            &state,
            &headers,
            "このリンクは期限切れです",
            "背景透過リンクの有効期限（60分）が切れました。Discord で新しいリンクを発行してください。",
        ),
        BgCutTokenStatus::Ok { payload } => {
            let user = header_user(&state, &headers);
            let (purpose_label, purpose_spec) = match payload.purpose {
                BgCutPurpose::Emoji => ("絵文字用", "256KB以下・最大128×128"),
                BgCutPurpose::Sticker => ("スタンプ用", "512KB以下・320×320"),
            };
            let client = format!(
                "<div class=\"bgcut-page\">\
<p class=\"muted\">用途：{purpose_label}（{purpose_spec}） ／ リンクの有効期限：{} まで</p>\
<p>画像や GIF を選ぶと、この端末のブラウザの中で背景透過と圧縮を行います。 画像がサーバーへ送られることはありません（Discord へ投稿する場合を除く）。</p>\
<div class=\"bgcut-drop\" role=\"button\" tabindex=\"0\">\
<p>タップして画像／GIFを選ぶ（ドラッグ＆ドロップも可）</p>\
<p class=\"muted\">上限 25MB / 6000万画素 ・ アニメ GIF 対応</p></div>\
<input type=\"file\" accept=\"image/*\" hidden />\
<script type=\"application/json\" id=\"bgcut-config\">{}</script></div>",
                jst_hh_mm(payload.expires_at),
                serde_json::json!({
                    "token": token,
                    "purpose": payload.purpose.as_str(),
                    "expiresAt": payload.expires_at,
                })
                .to_string()
                .replace('<', "\\u003c")
            );
            let body = format!(
                "<div>{}\
<div class=\"page-heading\"><p class=\"eyebrow\">BACKGROUND CUTOUT</p>\
<h1>背景透過・絵文字/スタンプ化</h1></div>{client}</div>",
                breadcrumbs_labels(&[("背景透過", None)])
            );
            let meta = PageMeta {
                title: Some("背景透過・絵文字/スタンプ化".to_string()),
                description: Some(
                    "画像やGIFの背景透過と、Discordの絵文字／スタンプ用への圧縮を、あなたのブラウザの中で行います。"
                        .to_string(),
                ),
                noindex: true,
                ..Default::default()
            };
            render_page(&state, "/bgcut", &meta, user.as_ref(), &body)
        }
    }
}
