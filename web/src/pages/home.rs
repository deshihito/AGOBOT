//! トップページ。
//!
//! 原本: deshihito/BOT web/app/page.tsx。HomeIntro の導入演出は初期描画
//! （brand 段階）をサーバーで出し、段階遷移は WASM クライアントが担う。

use std::sync::Arc;

use axum::extract::State;
use axum::http::HeaderMap;
use axum::response::Response;

use super::guides::COMMAND_GUIDES;
use super::{esc, format_date_time_short, header_user, invite_button, render_page, PageMeta};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::site::{
    is_bot_status_fresh, parse_bot_status_snapshot, BOT_STATUS_KEY, BOT_STATUS_NAMESPACE,
};
use crate::AppState;

/// GET / （原本: app/page.tsx）
pub async fn home_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    // 原本 loadBotStatus: Bot API 未設定・取得失敗なら null。
    let bot_status = match state.bot_api.as_ref() {
        Some(client) => client
            .kv_get(BOT_STATUS_NAMESPACE, BOT_STATUS_KEY)
            .await
            .ok()
            .flatten()
            .and_then(|raw| parse_bot_status_snapshot(&raw)),
        None => None,
    };
    let now_ms = unix_ms_now();

    let mut commands = String::new();
    for guide in COMMAND_GUIDES {
        commands.push_str(&format!(
            "<a href=\"/commands/{}\" class=\"home-command-link\"><code>{}</code><span>{}</span></a>",
            guide.slug,
            esc(guide.command),
            esc(guide.title)
        ));
    }

    let status_item = match &bot_status {
        Some(status) => {
            let fresh = is_bot_status_fresh(status, now_ms);
            format!(
                "<li>Bot の稼働状況：{}<span class=\"muted\">（最終確認 {}）</span> <a href=\"/status\">ステータスを見る</a></li>",
                if fresh { "稼働中" } else { "最新の状態を確認中" },
                esc(&format_date_time_short(&status.updated_at))
            )
        }
        None => "<li>Bot の稼働状況は <a href=\"/status\">ステータス</a> で確認できます。</li>"
            .to_string(),
    };

    let json_ld = format!(
        "{{\"@context\":\"https://schema.org\",\"@type\":\"SoftwareApplication\",\"name\":\"AGOBOT\",\
\"applicationCategory\":\"CommunicationApplication\",\"operatingSystem\":\"Discord\",\"inLanguage\":\"ja\",\
\"description\":\"{}\",\"offers\":{{\"@type\":\"Offer\",\"price\":\"0\",\"priceCurrency\":\"JPY\"}}}}",
        esc(&super::site_description())
    );

    let invite = invite_button("primary-link invite-hero");
    // 原本 HomeIntro の初期描画（brand 段階）。遷移は WASM が担う。
    let intro = "<div class=\"home-intro\" aria-hidden=\"true\">\
<noscript><style>.home-intro{display:none}</style></noscript>\
<div class=\"home-intro-brand home-intro-show\">\
<img src=\"/img/nomal.png\" alt=\"\" /><span>AGOBOT</span></div>\
<p class=\"home-intro-tagline\">使いたいこと、全部このボットでいい。</p></div>";
    let body = format!(
        "{intro}<script type=\"application/ld+json\">{json_ld}</script>\
<section class=\"home-video\"><h2>紹介動画</h2>\
<video autoplay muted loop playsinline controls preload=\"metadata\" poster=\"/video/intro-poster.jpg\" src=\"/video/intro.mp4\"></video></section>\
<section class=\"home-hero\"><div class=\"home-brand\">\
<img src=\"/img/nomal.png\" alt=\"AGOBOT\" /><span class=\"home-brand-name\">AGOBOT</span></div>\
<h1>使いたいこと、全部このボットでいい。</h1>\
<p class=\"home-hero-actions\">{invite}<a href=\"/commands\">コマンド一覧を見る</a></p></section>\
<section class=\"home-entries\" aria-label=\"コマンドと遊び場への入口\">\
<h2>コマンドから探す</h2><nav class=\"home-command-grid\" aria-label=\"コマンド\">{commands}</nav>\
<h2 style=\"margin-top:26px\">遊ぶ・見る</h2><nav class=\"home-command-grid\" aria-label=\"遊ぶ・見る\">\
<a href=\"/games\" class=\"home-command-link\"><span>ゲーム</span><span>ブラウザでそのまま遊べる</span></a>\
<a href=\"/ranking\" class=\"home-command-link\"><span>ランキング</span><span>全サーバー横断の記録</span></a>\
</nav></section>\
<section class=\"home-repeater\" aria-label=\"よく使うページと更新情報\">\
<div><h2>よく使うページ</h2><nav class=\"quick-links\" aria-label=\"クイックリンク\">\
<a href=\"/dashboard\">ダッシュボード</a><a href=\"/status\">ステータス</a>\
<a href=\"/ranking\">ランキング</a><a href=\"/games\">ゲーム</a></nav></div>\
<div><h2>更新情報</h2><ul class=\"home-updates\">{status_item}\
<li>ランキングは1時間ごとに更新されます。<a href=\"/ranking\">ランキングを見る</a></li>\
</ul></div></section>"
    );

    let meta = PageMeta {
        canonical: Some("/".to_string()),
        ..Default::default()
    };
    render_page(
        &state,
        "/",
        &meta,
        header_user(&state, &headers).as_ref(),
        &body,
    )
}
