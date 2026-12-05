//! ページ本体のサーバー描画（HTML）。
//!
//! 原本: deshihito/BOT web/app/ 配下の各 page.tsx と app/layout.tsx。
//! Next.js のサーバーコンポーネント相当を Axum ハンドラで描画し、
//! データは移植済みの weblib / dashboard / db のロジックを直接呼ぶ。
//! クライアント側の対話処理（ゲーム本体・設定フォーム・チャート操作等）は
//! WASM 化バッチの担当で、ここではサーバー描画できる範囲＋プレースホルダに留める。
//!
//! レイアウト（layout.tsx）: ヘッダー（SiteNav）・フッター（FOOTER_GROUPS）・
//! 最終CTA帯（PageChrome）・ビルド帯（BuildStatusBanner）の出し分けは
//! 原本 lib/site-chrome.ts の純粋関数どおりにパスで判定する。
//! スタイルシートは /assets/site.css として自前配信する。中身は原本
//! app/globals.css そのもの（site.css の冒頭コメントに取得元を明記）。
//! 原本は Tailwind を使わず globals.css 1ファイルで全ページを担うため、
//! サーバー描画でも CSS をそのまま使えば見た目が一致する。

pub mod admin;
pub mod content;
pub mod dashboard;
pub mod folio;
pub mod games;
pub mod guides;
pub mod guides_overrides;
pub mod home;
pub mod jinrou_roles_data;
pub mod ranking;
pub mod services;

use std::sync::Arc;

use axum::http::{header, HeaderMap, StatusCode};
use axum::response::{Html, IntoResponse, Redirect, Response};
use axum::Router;

use crate::api::build_status::{load_build_status, BuildState};
use crate::auth::session::{read_cookie, read_session, DiscordUser, SESSION_COOKIE};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::site::{
    is_nav_active, BOT_INVITE_URL, FOOTER_GROUPS, PRIMARY_NAV, SITE_URL, SUPPORT_SERVER_URL,
    UTILITY_NAV,
};
use crate::AppState;

pub const SITE_TITLE: &str = "AGOBOT | 使いたいこと、全部このボットでいい。";
const ADSENSE_SCRIPT_SRC: &str =
    "https://pagead2.googlesyndication.com/pagead/js/adsbygoogle.js?client=ca-pub-8881841779482492";
/// 原本 lib/build-status.ts の BUILDING_STALE_MS。
const BUILDING_STALE_MS: i64 = 30 * 60 * 1000;
/// 原本 lib/build-status.ts の GITHUB_REPO_URL + prUrl。
const GITHUB_REPO_URL: &str = "https://github.com/deshihito/BOT";

pub fn site_description() -> String {
    format!(
        "AGOBOTは、ゲーム{}種・音楽とVC・コイン経済・サーバー運営・AIまで、{}の機能を6つのスラッシュコマンドに集約した多機能Discordボットです。",
        guides::GAME_COUNT,
        guides::TOTAL_FUNCTIONS
    )
}

/// HTML エスケープ（原本 React の自動エスケープ相当）。
pub fn esc(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#x27;"),
            _ => out.push(c),
        }
    }
    out
}

/// 数値の桁区切り（原本 `toLocaleString("ja-JP")` 相当）。
pub fn fmt_num(value: i64) -> String {
    let negative = value < 0;
    let digits = value.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    if negative {
        format!("-{out}")
    } else {
        out
    }
}

/// ISO 8601 → JST の (年, 月, 日, 時, 分, 秒)。パースできなければ None。
pub fn jst_parts(iso: &str) -> Option<(i64, u32, u32, u32, u32, u32)> {
    let ms = crate::weblib::parse_iso8601_ms(iso)?;
    let jst = ms + 9 * 3_600_000;
    let days = jst.div_euclid(86_400_000);
    let secs = jst.rem_euclid(86_400_000) / 1000;
    let (y, m, d) = crate::weblib::civil_from_days(days);
    Some((
        y,
        m,
        d,
        (secs / 3600) as u32,
        ((secs % 3600) / 60) as u32,
        (secs % 60) as u32,
    ))
}

/// 原本の `Intl.DateTimeFormat("ja-JP", { timeZone: "Asia/Tokyo", year/month/day/hour/minute })`。
pub fn format_date_time(iso: &str) -> String {
    match jst_parts(iso) {
        Some((y, m, d, h, mi, _)) => format!("{y}/{m}/{d} {h:02}:{mi:02}"),
        None => iso.to_string(),
    }
}

/// ホーム用（月/日＋時:分）。
pub fn format_date_time_short(iso: &str) -> String {
    match jst_parts(iso) {
        Some((_, m, d, h, mi, _)) => format!("{m}/{d} {h:02}:{mi:02}"),
        None => iso.to_string(),
    }
}

/// ページ描画のメタ情報（原本の metadata 相当）。
#[derive(Default)]
pub struct PageMeta {
    /// ページタイトル（"| AGOBOT" を付けない素の題。None はサイト既定タイトル）。
    pub title: Option<String>,
    /// タイトルへ "| AGOBOT" を付けない（原本で完全な題を渡しているページ用）。
    pub title_full: bool,
    pub description: Option<String>,
    pub canonical: Option<String>,
    pub noindex: bool,
    /// 共通クローム（ヘッダー/フッター）を出さない独立シェルか。
    pub chromeless: bool,
    /// favicon の差し替え（原本で data URI の icon を出すページ用）。
    pub icon: Option<String>,
    /// og:site_name の差し替え（独立シェルのページ用）。
    pub og_site_name: Option<String>,
    /// og:url の差し替え（指定が無ければサイト URL 固定＝既存ページの挙動）。
    pub og_url: Option<String>,
    /// twitter:card の差し替え（指定が無ければ summary_large_image）。
    pub twitter_card: Option<String>,
    /// og:image を出さない（原本で og 画像を持たないページ用）。
    pub omit_og_image: bool,
}

/// ヘッダーに出すログインユーザー（原本 SiteNav の useHeaderUser 相当を
/// サーバー側セッションで解決する）。
pub struct HeaderUser {
    pub name: String,
    pub avatar_url: Option<String>,
}

pub fn header_user(state: &AppState, headers: &HeaderMap) -> Option<HeaderUser> {
    let user = current_user(state, headers)?;
    let avatar_url = match &user.avatar {
        Some(Some(hash_or_url)) => {
            if hash_or_url.starts_with("http") {
                Some(hash_or_url.clone())
            } else {
                Some(crate::weblib::dashboard_core::user_avatar_url(
                    &user.id,
                    Some(hash_or_url),
                ))
            }
        }
        _ => None,
    };
    Some(HeaderUser {
        name: user.username,
        avatar_url,
    })
}

/// 原本 lib/auth.ts の getCurrentUser（Cookie セッションの検証のみ）。
pub fn current_user(state: &AppState, headers: &HeaderMap) -> Option<DiscordUser> {
    let cookie_header = headers.get("cookie").and_then(|v| v.to_str().ok());
    read_session(
        read_cookie(cookie_header, SESSION_COOKIE).as_deref(),
        state.config.session_secret(),
        unix_ms_now(),
    )
}

/// 原本 lib/site-chrome.ts の CHROMELESS_PATHS。
const CHROMELESS_PATHS: &[&str] = &[
    "/one-prompter",
    "/viewslopper",
    "/folio",
    "/games/worldbox",
    "/games/lll",
    "/games/dreaming",
];

fn path_under(path: &str, base: &str) -> bool {
    path == base || path.starts_with(&format!("{base}/"))
}

pub fn is_chromeless_path(path: &str) -> bool {
    CHROMELESS_PATHS.iter().any(|base| path_under(path, base))
}

/// 原本 lib/site-chrome.ts の CTA_BAND_EXCLUDED_PATHS。
const CTA_BAND_EXCLUDED_PATHS: &[&str] = &[
    "/dashboard",
    "/admin",
    "/login",
    "/activity",
    "/coder",
    "/terms",
    "/privacy",
    "/credits",
    "/about",
    "/intents",
];

/// 原本 lib/site-chrome.ts の showsCtaBand。
pub fn shows_cta_band(path: &str) -> bool {
    let path = if path == "/.proxy" {
        "/"
    } else if let Some(rest) = path.strip_prefix("/.proxy/") {
        return shows_cta_band(&format!("/{rest}"));
    } else {
        path
    };
    if is_chromeless_path(path) {
        return false;
    }
    !CTA_BAND_EXCLUDED_PATHS
        .iter()
        .any(|base| path_under(path, base))
}

/// 招待ボタン（原本 app/InviteCta.tsx の InviteButton）。
pub fn invite_button(class_name: &str) -> String {
    format!(
        "<a class=\"{}\" href=\"{}\" target=\"_blank\" rel=\"noreferrer\">Discordに追加</a>",
        esc(class_name),
        esc(BOT_INVITE_URL)
    )
}

/// 判断材料ストリップ（原本 app/FactsStrip.tsx）。
pub fn facts_strip(facts: &[(&str, String)], label: &str) -> String {
    let mut out = format!("<dl class=\"facts-strip\" aria-label=\"{}\">", esc(label));
    for (name, value) in facts {
        out.push_str(&format!(
            "<div class=\"fact\"><dt>{}</dt><dd>{}</dd></div>",
            esc(name),
            esc(value)
        ));
    }
    out.push_str("</dl>");
    out
}

/// パンくず（原本 app/Breadcrumbs.tsx。先頭は常にトップ、最後は現在地）。
pub fn breadcrumbs_labels(items: &[(&str, Option<&str>)]) -> String {
    let mut out = String::from("<nav class=\"breadcrumbs\" aria-label=\"パンくず\">");
    out.push_str("<a href=\"/\">トップ</a>");
    for (label, href) in items {
        out.push_str("<span> / </span>");
        match href {
            Some(href) => out.push_str(&format!("<a href=\"{}\">{}</a>", esc(href), esc(label))),
            None => out.push_str(&format!("<span>{}</span>", esc(label))),
        }
    }
    out.push_str("</nav>");
    out
}

/// ビルド帯（原本 app/BuildStatusBanner.tsx の初期表示相当。
/// ポーリングはクライアント側の役割のため、サーバー描画では表示のみ）。
fn build_banner(state: &AppState) -> String {
    let Some(status) = load_build_status(&state.config.build_status_path) else {
        return String::new();
    };
    if status.state != BuildState::Building {
        return String::new();
    }
    let started_ms = crate::weblib::parse_iso8601_ms(&status.started_at);
    let active = started_ms
        .map(|ms| unix_ms_now() - ms <= BUILDING_STALE_MS)
        .unwrap_or(false);
    if !active {
        return String::new();
    }
    let mut text = String::new();
    if status.prs.is_empty() {
        text.push_str("新しいバージョンをビルド中…");
    } else {
        for (i, pr) in status.prs.iter().enumerate() {
            if i > 0 {
                text.push('・');
            }
            text.push_str(&format!(
                "<a href=\"{}/pull/{}\" target=\"_blank\" rel=\"noreferrer\">PR #{}</a>",
                GITHUB_REPO_URL, pr.number, pr.number
            ));
        }
        text.push_str(" をビルド中…");
    }
    if let Some(first) = status.prs.iter().find(|pr| !pr.title.is_empty()) {
        text.push_str(&format!(
            "<span class=\"build-banner-title\">{}</span>",
            esc(&first.title)
        ));
    }
    format!(
        "<div class=\"build-banner\" role=\"status\"><div class=\"build-banner-inner\">\
<span class=\"build-banner-dot\" aria-hidden=\"true\"></span>\
<p class=\"build-banner-text\">{text}</p></div></div>"
    )
}

fn header_html(path: &str, user: Option<&HeaderUser>) -> String {
    let mut nav_primary = String::new();
    for link in PRIMARY_NAV {
        let current = if !link.external && is_nav_active(path, link.href) {
            " aria-current=\"page\""
        } else {
            ""
        };
        nav_primary.push_str(&format!(
            "<a href=\"{}\"{}>{}</a>",
            esc(link.href),
            current,
            esc(link.label)
        ));
    }
    let mut nav_utility = String::new();
    for link in UTILITY_NAV {
        if link.external {
            nav_utility.push_str(&format!(
                "<a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">{}</a>",
                esc(link.href),
                esc(link.label)
            ));
        } else {
            nav_utility.push_str(&format!(
                "<a href=\"{}\">{}</a>",
                esc(link.href),
                esc(link.label)
            ));
        }
    }
    nav_utility.push_str(&invite_button("invite-button"));
    if let Some(user) = user {
        let icon = match &user.avatar_url {
            Some(url) => format!(
                "<img class=\"user-avatar\" src=\"{}\" alt=\"\" width=\"28\" height=\"28\" />",
                esc(url)
            ),
            None => format!(
                "<span class=\"nav-user-fallback\" aria-hidden=\"true\">{}</span>",
                esc(&user
                    .name
                    .chars()
                    .next()
                    .map(|c| c.to_string())
                    .unwrap_or_else(|| "?".to_string()))
            ),
        };
        nav_utility.push_str(&format!(
            "<a href=\"/dashboard\" class=\"nav-user-icon\" aria-label=\"{} のダッシュボード\" title=\"{}\">{}</a>",
            esc(&user.name),
            esc(&user.name),
            icon
        ));
    }
    format!(
        "<header><nav aria-label=\"メインメニュー\">\
<a href=\"/\" class=\"brand\"><img src=\"/img/nomal.png\" alt=\"\" />AGOBOT</a>\
<div class=\"nav-primary\">{nav_primary}</div>\
<div class=\"nav-utility\">{nav_utility}</div>\
</nav></header>"
    )
}

fn footer_html() -> String {
    let mut groups = String::new();
    for group in FOOTER_GROUPS {
        groups.push_str(&format!(
            "<nav class=\"footer-group\" aria-label=\"{}\"><p class=\"footer-group-title\">{}</p>",
            esc(group.label),
            esc(group.label)
        ));
        for link in group.links {
            if link.external {
                groups.push_str(&format!(
                    "<a href=\"{}\" target=\"_blank\" rel=\"noreferrer\">{}</a>",
                    esc(link.href),
                    esc(link.label)
                ));
            } else {
                groups.push_str(&format!(
                    "<a href=\"{}\">{}</a>",
                    esc(link.href),
                    esc(link.label)
                ));
            }
        }
        groups.push_str("</nav>");
    }
    format!("<footer><div class=\"footer-inner\">{groups}</div></footer>")
}

fn cta_band_html() -> String {
    format!(
        "<aside class=\"final-cta-band\" aria-label=\"導入のご案内\"><div class=\"final-cta-inner\">\
<p class=\"final-cta-copy\">使いたいこと、全部このボットでいい。</p>\
<div class=\"final-cta-actions\">{}\
<a class=\"sub-cta-link\" href=\"{}\" target=\"_blank\" rel=\"noreferrer\">サポートサーバー</a>\
</div></div></aside><div class=\"mobile-cta-bar\">{}</div>",
        invite_button("invite-button"),
        esc(SUPPORT_SERVER_URL),
        invite_button("invite-button")
    )
}

/// 1ページ分の完全な HTML を組み立てる（原本 app/layout.tsx 相当）。
pub fn render_page(
    state: &AppState,
    path: &str,
    meta: &PageMeta,
    user: Option<&HeaderUser>,
    body: &str,
) -> Response {
    let title = match &meta.title {
        None => SITE_TITLE.to_string(),
        Some(title) if meta.title_full => title.clone(),
        Some(title) => format!("{title} | AGOBOT"),
    };
    let description = meta.description.clone().unwrap_or_else(site_description);
    let canonical = meta
        .canonical
        .as_deref()
        .map(|c| format!("{SITE_URL}{c}"))
        .unwrap_or_else(|| SITE_URL.to_string());
    let robots = if meta.noindex {
        "<meta name=\"robots\" content=\"noindex, nofollow\" />"
    } else {
        ""
    };
    let chromeless = meta.chromeless || is_chromeless_path(path);
    let (header, banner, cta, footer) = if chromeless {
        (String::new(), String::new(), String::new(), String::new())
    } else {
        (
            header_html(path, user),
            build_banner(state),
            if shows_cta_band(path) {
                cta_band_html()
            } else {
                String::new()
            },
            footer_html(),
        )
    };
    let icon = meta.icon.as_deref().unwrap_or("/img/nomal.png");
    let og_url = meta.og_url.as_deref().unwrap_or(SITE_URL);
    let og_site_name = meta.og_site_name.as_deref().unwrap_or("AGOBOT");
    let og_image = if meta.omit_og_image {
        ""
    } else {
        "<meta property=\"og:image\" content=\"/img/ogp.png\" />"
    };
    let twitter_card = meta
        .twitter_card
        .as_deref()
        .unwrap_or("summary_large_image");
    let html = format!(
        "<!doctype html><html lang=\"ja\"><head><meta charset=\"utf-8\" />\
<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\" />\
<title>{}</title><meta name=\"description\" content=\"{}\" />{robots}\
<link rel=\"canonical\" href=\"{}\" /><link rel=\"icon\" href=\"{}\" />\
<meta property=\"og:type\" content=\"website\" /><meta property=\"og:locale\" content=\"ja_JP\" />\
<meta property=\"og:url\" content=\"{}\" /><meta property=\"og:site_name\" content=\"{}\" />\
<meta property=\"og:title\" content=\"{}\" /><meta property=\"og:description\" content=\"{}\" />\
{og_image}\
<meta name=\"twitter:card\" content=\"{}\" />\
<link rel=\"stylesheet\" href=\"/assets/site.css\" />\
<script async src=\"{}\" crossorigin=\"anonymous\"></script></head>\
<body>{header}{banner}<main>{body}</main>{cta}{footer}</body></html>",
        esc(&title),
        esc(&description),
        esc(&canonical),
        esc(icon),
        esc(og_url),
        esc(og_site_name),
        esc(&title),
        esc(&description),
        esc(twitter_card),
        ADSENSE_SCRIPT_SRC,
    );
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/html; charset=utf-8")],
        Html(html),
    )
        .into_response()
}

/// 404 ページ（原本 notFound の共通枠版）。
pub fn render_not_found(state: &AppState, path: &str, user: Option<&HeaderUser>) -> Response {
    let body = "<h1>404</h1><p>ページが見つかりません。</p>".to_string();
    let meta = PageMeta {
        title: Some("404".to_string()),
        noindex: true,
        ..Default::default()
    };
    let response = render_page(state, path, &meta, user, &body);
    let (mut parts, body) = response.into_parts();
    parts.status = StatusCode::NOT_FOUND;
    Response::from_parts(parts, body)
}

/// リダイレクト（原本 redirect() 相当）。
pub fn redirect_to(location: &str) -> Response {
    Redirect::to(location).into_response()
}

async fn serve_css() -> Response {
    (
        StatusCode::OK,
        [(header::CONTENT_TYPE, "text/css; charset=utf-8")],
        SITE_CSS,
    )
        .into_response()
}

/// ページ系ルート一式。/api より外側（ルート直下）にマージする。
pub fn pages_router() -> Router<Arc<AppState>> {
    Router::new()
        .route("/assets/site.css", axum::routing::get(serve_css))
        .route("/", axum::routing::get(home::home_page))
        .route("/games", axum::routing::get(games::games_page))
        .route("/games/{id}", axum::routing::get(games::game_detail_page))
        .route("/dashboard", axum::routing::get(dashboard::dashboard_page))
        .route(
            "/dashboard/{guild_id}",
            axum::routing::get(dashboard::guild_overview_page),
        )
        .route(
            "/dashboard/{guild_id}/{section}",
            axum::routing::get(dashboard::guild_section_page),
        )
        .route("/ranking", axum::routing::get(ranking::ranking_page))
        .route("/status", axum::routing::get(ranking::status_page))
        .route("/about", axum::routing::get(content::about_page))
        .route("/faq", axum::routing::get(content::faq_page))
        .route("/features", axum::routing::get(content::features_page))
        .route("/credits", axum::routing::get(content::credits_page))
        .route("/terms", axum::routing::get(content::terms_page))
        .route("/privacy", axum::routing::get(content::privacy_page))
        .route("/intents", axum::routing::get(content::intents_page))
        .route("/login", axum::routing::get(content::login_page))
        .route("/commands", axum::routing::get(content::commands_page))
        .route(
            "/commands/{command}",
            axum::routing::get(content::command_page),
        )
        .route(
            "/commands/{command}/{genre}",
            axum::routing::get(content::genre_page),
        )
        .route(
            "/activity/music",
            axum::routing::get(services::activity_music_page),
        )
        .route("/admin", axum::routing::get(admin::admin_page))
        .route("/admin/ads", axum::routing::get(admin::admin_ads_page))
        .route(
            "/dashboard/ads",
            axum::routing::get(admin::dashboard_ads_page),
        )
        .route(
            "/dashboard/admin/ads",
            axum::routing::get(admin::dashboard_admin_ads_page),
        )
        .route("/coder", axum::routing::get(services::coder_page))
        .route("/bgcut/{token}", axum::routing::get(services::bgcut_page))
        .route(
            "/folio/deshihito",
            axum::routing::get(folio::deshihito_page),
        )
        .route("/folio/tadanoen", axum::routing::get(folio::tadanoen_page))
        .route(
            "/one-prompter",
            axum::routing::get(services::one_prompter_page),
        )
        .route(
            "/viewslopper",
            axum::routing::get(services::viewslopper_page),
        )
        .route(
            "/viewslopper/history",
            axum::routing::get(services::viewslopper_history_page),
        )
        .route(
            "/jinrou/roles",
            axum::routing::get(content::jinrou_roles_page),
        )
        .route(
            "/jinrou/roles/{id}",
            axum::routing::get(content::jinrou_role_page),
        )
}

const SITE_CSS: &str = include_str!("site.css");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn esc_escapes_html() {
        assert_eq!(
            esc("<a href=\"x\">&'"),
            "&lt;a href=&quot;x&quot;&gt;&amp;&#x27;"
        );
    }

    #[test]
    fn fmt_num_groups_digits() {
        assert_eq!(fmt_num(0), "0");
        assert_eq!(fmt_num(1234567), "1,234,567");
        assert_eq!(fmt_num(-12345), "-12,345");
    }

    #[test]
    fn cta_band_rules_match_original() {
        assert!(shows_cta_band("/"));
        assert!(shows_cta_band("/games"));
        assert!(!shows_cta_band("/dashboard"));
        assert!(!shows_cta_band("/dashboard/123"));
        assert!(!shows_cta_band("/terms"));
        assert!(!shows_cta_band("/games/worldbox"));
        assert!(shows_cta_band("/.proxy/games"));
        assert!(!shows_cta_band("/login"));
    }

    #[test]
    fn chromeless_rules() {
        assert!(is_chromeless_path("/games/lll"));
        assert!(is_chromeless_path("/folio/deshihito"));
        assert!(!is_chromeless_path("/games/chess"));
        assert!(!is_chromeless_path("/"));
    }

    #[tokio::test]
    async fn major_pages_render() {
        use axum::body::Body;
        use axum::http::Request;
        use tower::ServiceExt;

        let config = crate::config::Config {
            build_status_path: std::env::temp_dir().join("no-such-status.json"),
            static_dir: std::env::temp_dir(),
            ..Default::default()
        };
        let app = crate::app(config);
        let get = |path: &str| {
            app.clone()
                .oneshot(Request::get(path).body(Body::empty()).unwrap())
        };
        for (path, needle) in [
            ("/", "使いたいこと、全部このボットでいい。"),
            ("/games", "今日のデイリー"),
            ("/games/chess", "チェス"),
            ("/about", "運営者情報"),
            ("/faq", "よくある質問"),
            ("/terms", "利用規約"),
            ("/privacy", "プライバシーポリシー"),
            ("/credits", "クレジット"),
            ("/ranking", "ランキング"),
            ("/status", "ステータス"),
            ("/commands", "コマンド"),
            ("/commands/game", "/game"),
            ("/jinrou/roles", "人狼 役職図鑑"),
            ("/jinrou/roles/seer", "占い師"),
            ("/login", "ログイン"),
            ("/intents", "Privileged Gateway Intents"),
            ("/features", "機能紹介"),
        ] {
            let response = get(path).await.unwrap();
            assert_eq!(response.status(), StatusCode::OK, "GET {path}");
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            let text = String::from_utf8_lossy(&body);
            assert!(text.contains(needle), "GET {path} should contain {needle}");
            assert!(text.contains("<footer>"), "GET {path} should have chrome");
        }

        // 独立シェル（worldbox）は共通クロームを出さない。
        let response = get("/games/worldbox").await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
        let body = axum::body::to_bytes(response.into_body(), usize::MAX)
            .await
            .unwrap();
        assert!(!String::from_utf8_lossy(&body).contains("<footer>"));

        // 未知のゲーム・役職は 404 ページ。
        for path in [
            "/games/nosuchgame",
            "/jinrou/roles/nosuchrole",
            "/commands/nosuch",
        ] {
            let response = get(path).await.unwrap();
            assert_eq!(response.status(), StatusCode::NOT_FOUND, "GET {path}");
        }

        // 未ログインのダッシュボードは /login へリダイレクト。
        let response = get("/dashboard").await.unwrap();
        assert_eq!(response.status(), StatusCode::SEE_OTHER);

        // スタイルシート配信。
        let response = get("/assets/site.css").await.unwrap();
        assert_eq!(response.status(), StatusCode::OK);
    }

    #[test]
    fn jst_formatting() {
        assert_eq!(
            format_date_time("2026-12-01T00:00:00+09:00"),
            "2026/12/1 00:00"
        );
        assert_eq!(format_date_time("2026-11-30T15:30:00Z"), "2026/12/1 00:30");
        assert_eq!(format_date_time("not-a-date"), "not-a-date");
    }

    #[tokio::test]
    async fn rest_pages_render_and_gate() {
        use axum::body::Body;
        use axum::http::Request;
        use tower::ServiceExt;

        use crate::auth::session::{create_session, AuthProvider, DiscordUser};

        let config = crate::config::Config {
            build_status_path: std::env::temp_dir().join("no-such-status.json"),
            static_dir: std::env::temp_dir(),
            discord_client_secret: Some("test-secret".to_string()),
            owner_discord_id: Some("123456789".to_string()),
            bot_api_key: Some("test-bot-api-key".to_string()),
            ..Default::default()
        };
        let app = crate::app(config);
        async fn fetch(
            app: axum::Router,
            path: &str,
            cookie: Option<String>,
        ) -> (StatusCode, String, Option<String>) {
            let mut builder = Request::get(path);
            if let Some(cookie) = cookie {
                builder = builder.header("cookie", cookie);
            }
            let response = app
                .oneshot(builder.body(Body::empty()).unwrap())
                .await
                .unwrap();
            let status = response.status();
            let location = response
                .headers()
                .get("location")
                .and_then(|v| v.to_str().ok())
                .map(str::to_string);
            let body = axum::body::to_bytes(response.into_body(), usize::MAX)
                .await
                .unwrap();
            (status, String::from_utf8_lossy(&body).to_string(), location)
        }
        let session_cookie = |id: &str, sid: Option<&str>| {
            let user = DiscordUser {
                id: id.to_string(),
                username: "owner".to_string(),
                avatar: None,
                provider: Some(AuthProvider::Discord),
            };
            let token = create_session(&user, sid, "test-secret", unix_ms_now()).unwrap();
            format!("{SESSION_COOKIE}={token}")
        };

        // activity/music は /games へのリダイレクトスタブ。
        let (status, _, location) = fetch(app.clone(), "/activity/music", None).await;
        assert_eq!(status, StatusCode::SEE_OTHER);
        assert_eq!(location.as_deref(), Some("/games"));

        // 未ログイン: /admin 系は 404、/dashboard 配下と /coder は /login。
        for path in ["/admin", "/admin/ads"] {
            let (status, _, _) = fetch(app.clone(), path, None).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "GET {path}");
        }
        for path in ["/dashboard/ads", "/dashboard/admin/ads", "/coder"] {
            let (status, _, location) = fetch(app.clone(), path, None).await;
            assert_eq!(status, StatusCode::SEE_OTHER, "GET {path}");
            assert_eq!(location.as_deref(), Some("/login"), "GET {path}");
        }

        // オーナー以外は /admin が 404 のまま。
        let (status, _, _) = fetch(
            app.clone(),
            "/admin",
            Some(session_cookie("999999999", Some(&"b".repeat(64)))),
        )
        .await;
        assert_eq!(status, StatusCode::NOT_FOUND);

        // オーナー＋sid あり: 管理メニューと審査ページの初期描画。
        let owner = session_cookie("123456789", Some(&"a".repeat(64)));
        let (status, text, _) = fetch(app.clone(), "/admin", Some(owner.clone())).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("管理メニュー"));
        assert!(text.contains("href=\"/admin/ads\""));
        for path in ["/admin/ads", "/dashboard/admin/ads"] {
            let (status, text, _) = fetch(app.clone(), path, Some(owner.clone())).await;
            assert_eq!(status, StatusCode::OK, "GET {path}");
            assert!(text.contains("広告申請の審査"), "GET {path}");
            assert!(text.contains("読み込み中…"), "GET {path}");
        }
        // /coder はログインできれば開ける。
        let (status, text, _) = fetch(app.clone(), "/coder", Some(owner.clone())).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("AGO Coder"));
        assert!(text.contains("<button type=\"submit\" disabled>送信</button>"));
        // /dashboard/ads は context 取得に失敗してエラーパネルになる（Bot API 未接続）。
        let (status, text, _) = fetch(app.clone(), "/dashboard/ads", Some(owner.clone())).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("サーバー一覧を取得できませんでした"));

        // オーナーでも sid が無ければ再ログインパネル。
        let (status, text, _) = fetch(
            app.clone(),
            "/admin",
            Some(session_cookie("123456789", None)),
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("管理には再ログインが必要です"));

        // bgcut: 検証基盤はあるがトークンが不正。
        let (status, text, _) = fetch(app.clone(), "/bgcut/not-a-token", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("リンクが正しくありません"));
        assert!(text.contains("背景透過"));

        // コマンドのジャンル別ページ。
        let (status, text, _) = fetch(app.clone(), "/commands/game/games", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("<h1>ゲーム一覧</h1>"));
        assert!(text.contains("人狼"));
        assert!(text.contains("49件"));
        let (status, text, _) = fetch(app.clone(), "/commands/general/money", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("<title>マネー | /general | AGOBOT</title>"));
        assert!(text.contains("マネーパネル"));
        let (status, text, _) = fetch(app.clone(), "/commands/support/moderation", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("サーバー内のみ"));
        for path in ["/commands/game/nosuch", "/commands/nosuch/games"] {
            let (status, _, _) = fetch(app.clone(), path, None).await;
            assert_eq!(status, StatusCode::NOT_FOUND, "GET {path}");
        }
        // コマンドページにはジャンルカードが出る。
        let (status, text, _) = fetch(app.clone(), "/commands/game", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("href=\"/commands/game/games\""));
        assert!(text.contains("49件の機能を見る"));

        // folio は共通クロームなしの独立ページ。
        let (status, text, _) = fetch(app.clone(), "/folio/deshihito", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("<title>deshihito / lunamOOn</title>"));
        assert!(text.contains("通称：でし"));
        assert!(text.contains("© deshihito"));
        assert!(!text.contains("<footer>"));
        let (status, text, _) = fetch(app.clone(), "/folio/tadanoen", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("<title>tadanoen</title>"));
        assert!(text.contains("folio-fa-bubbles"));
        assert!(text.contains("folio-fa-backdrop"));
        assert!(text.contains("© tadanoen"));
        assert!(text.contains("Diego Delso"));
        assert!(!text.contains("<footer>"));

        // one-prompter / viewslopper の独立シェル。
        let (status, text, _) = fetch(app.clone(), "/one-prompter", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("<title>One Prompter</title>"));
        assert!(text.contains("op-shell"));
        assert!(text.contains("雑な意見を、神プロンプトに。"));
        assert!(text.contains("op-menu-button"));
        assert!(text.contains("質問に答える"));
        assert!(!text.contains("<footer>"));
        let (status, text, _) = fetch(app.clone(), "/viewslopper", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("<title>viewslopper</title>"));
        assert!(text.contains("vs-shell"));
        assert!(text.contains("そのページ、どれだけ Slop か暴いてやる。"));
        assert!(text.contains("href=\"/viewslopper/history\""));
        let (status, text, _) = fetch(app.clone(), "/viewslopper/history", None).await;
        assert_eq!(status, StatusCode::OK);
        assert!(text.contains("晒し上げの記録"));
        assert!(text.contains("読み込み中…"));
    }
}
