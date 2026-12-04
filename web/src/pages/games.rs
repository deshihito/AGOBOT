//! ゲーム一覧とゲーム詳細。
//!
//! 原本: deshihito/BOT web/app/games/page.tsx と app/games/[id]/page.tsx。
//! 一覧の検索・絞り込み・ランダム選出と、各ゲーム本体（*Client）は
//! クライアント側処理のため WASM 化バッチの担当。ここではカタログからの
//! サーバー描画（ジャンルセクション・デイリー帯・全カード）と、
//! 詳細ページのヘッダー＋プレースホルダまでを担う。

use std::sync::Arc;

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::response::Response;

use super::{
    breadcrumbs_labels, esc, facts_strip, header_user, invite_button, redirect_to,
    render_not_found, render_page, PageMeta,
};
use crate::db::bot_api::unix_ms_now;
use crate::weblib::games_catalog::{
    daily_picks, games_in_genre, get_web_game, playable_games, web_games, WebGame, WebGameStatus,
    GAME_GENRES,
};
use crate::AppState;

const TILE_COLORS: [(&str, &str); 3] = [
    ("solo", "#4e7a51"),
    ("cpu", "#46618e"),
    ("online", "#8a4f7d"),
];

/// 原本 GamesGrid の genreOf（players 表示文字列から分類）。
fn genre_key(game: &WebGame) -> &'static str {
    if game.players.contains("オンライン") {
        "online"
    } else if game.players.contains("CPU") {
        "cpu"
    } else {
        "solo"
    }
}

fn tile_color(game: &WebGame) -> &'static str {
    let key = genre_key(game);
    TILE_COLORS
        .iter()
        .find(|(k, _)| *k == key)
        .map(|(_, v)| *v)
        .unwrap_or("#4e7a51")
}

/// 原本 GamesGrid の GameCard。
fn game_card(game: &WebGame) -> String {
    let first = game.title.chars().next().unwrap_or_default();
    let mut meta = format!("<span>{}</span>", esc(game.players));
    if game.activity {
        meta.push_str("<span class=\"game-badge\">Discordアクティビティ対応</span>");
    }
    if game.status == WebGameStatus::ComingSoon {
        meta.push_str("<span class=\"game-badge game-badge-muted\">準備中</span>");
    }
    let arrow = if game.status == WebGameStatus::Playable {
        "<span class=\"card-arrow\" aria-hidden=\"true\">→</span>"
    } else {
        ""
    };
    let inner = format!(
        "<div class=\"game-card-tile\" style=\"background:{}\" aria-hidden=\"true\">{}</div>\
<div class=\"game-card-body\"><h2>{}</h2><p>{}</p>\
<div class=\"game-card-meta\">{meta}</div></div>{arrow}",
        tile_color(game),
        esc(&first.to_string()),
        esc(game.title),
        esc(game.description)
    );
    if game.status != WebGameStatus::Playable {
        format!("<div class=\"game-card game-card-disabled\">{inner}</div>")
    } else if let Some(href) = game.external_href {
        format!(
            "<a class=\"game-card\" href=\"{}\" target=\"_blank\" rel=\"noreferrer\">{inner}</a>",
            esc(href)
        )
    } else {
        format!(
            "<a class=\"game-card\" href=\"/games/{}\">{inner}</a>",
            esc(game.slug)
        )
    }
}

fn games_grid(games: &[&WebGame]) -> String {
    let mut out = String::from("<div class=\"games-grid\">");
    for game in games {
        out.push_str(&game_card(game));
    }
    out.push_str("</div>");
    out
}

/// JST の日付ラベル（例: 2026年12月5日（金））。原本 DailyStrip の label。
fn jst_date_label(epoch_ms: i64) -> String {
    let jst = epoch_ms + 9 * 3_600_000;
    let days = jst.div_euclid(86_400_000);
    let (y, m, d) = crate::weblib::civil_from_days(days);
    // 1970-01-01 は木曜日。日曜=0 の添字へ換算する。
    let weekday = ["日", "月", "火", "水", "木", "金", "土"][((days + 4).rem_euclid(7)) as usize];
    format!("{y}年{m}月{d}日（{weekday}）")
}

/// GET /games （原本: app/games/page.tsx）
pub async fn games_page(State(state): State<Arc<AppState>>, headers: HeaderMap) -> Response {
    let playable_count = playable_games().count();
    let now_ms = unix_ms_now();

    let mut body = String::new();
    body.push_str(&breadcrumbs_labels(&[("ゲーム", None)]));
    body.push_str(
        "<div class=\"page-heading\"><p class=\"eyebrow\">WEB GAMES</p><h1>ゲーム</h1>\
<p class=\"muted\">ブラウザでそのまま遊べるゲーム集です。\
Discord のボイスチャンネルでアクティビティとして起動しても、そのまま遊べます。</p></div>",
    );
    body.push_str(&facts_strip(
        &[
            ("遊べるゲーム", format!("{playable_count}本")),
            ("対応環境", "ブラウザ／Discordアクティビティ".to_string()),
            ("対戦相手", "CPU・オンライン".to_string()),
            ("料金", "無料".to_string()),
        ],
        "ゲームの判断材料",
    ));
    // 原本 DiscordPlayCta（通常ブラウザ表示）。
    body.push_str(&format!(
        "<section class=\"games-discord-cta\" aria-label=\"Discordで遊ぶ\"><h2>Discordで遊ぶ</h2>\
<p class=\"muted\">AGOBOT を追加したサーバーのボイスチャンネルでアクティビティを起動すると、このゲーム集が Discord の中でそのまま遊べます。\
オンライン対戦では Discord の名前とアバターが自動で使われ、ルームの招待リンクを送るだけで友達が参加できます。</p>{}</section>",
        invite_button("invite-button")
    ));

    // ジャンルセクション（原本 GamesGrid の先頭セクション）。
    for genre in GAME_GENRES {
        let games: Vec<&WebGame> = games_in_genre(genre.id).collect();
        if games.is_empty() {
            continue;
        }
        body.push_str(&format!(
            "<section aria-label=\"{}\" style=\"margin:0 0 28px\">\
<p class=\"eyebrow\">GENRE</p><h2 style=\"margin:0 0 4px\">{}</h2>\
<p class=\"muted\" style=\"margin:0 0 14px\">{}</p>{}</section>",
            esc(genre.label),
            esc(genre.label),
            esc(genre.description),
            games_grid(&games)
        ));
    }

    // 今日のデイリー帯（原本 DailyStrip。ワードルの連勝数は端末内記録のため出さない）。
    let label = jst_date_label(now_ms);
    let picks = daily_picks(now_ms);
    body.push_str("<section aria-label=\"今日のデイリー\" style=\"margin:0 0 28px\">");
    body.push_str("<p class=\"eyebrow\">DAILY</p><h2 style=\"margin:0 0 4px\">今日のデイリー</h2>");
    body.push_str(&format!(
        "<p class=\"muted\" style=\"margin:0 0 14px\">{}のラインアップです。毎日0時（JST）に切り替わります。</p>",
        esc(&label)
    ));
    if let Some(wordle) = get_web_game("wordle") {
        let first = wordle.title.chars().next().unwrap_or_default();
        body.push_str(&format!(
            "<a class=\"game-card\" href=\"/games/{}\" style=\"margin:0 0 14px\">\
<div class=\"game-card-tile\" style=\"background:{}\" aria-hidden=\"true\">{}</div>\
<div class=\"game-card-body\"><h2>今日のワードル</h2>\
<p>{}の答えは全員共通です。6回以内に当ててみましょう。</p>\
<div class=\"game-card-meta\"><span>デイリー</span></div></div>\
<span class=\"card-arrow\" aria-hidden=\"true\">→</span></a>",
            wordle.slug,
            tile_color(wordle),
            esc(&first.to_string()),
            esc(&label)
        ));
    }
    if !picks.is_empty() {
        body.push_str(
            "<p class=\"muted\" style=\"margin:0 0 10px;font-size:14px\">日替わりおすすめ</p>",
        );
        body.push_str(&games_grid(&picks));
    }
    body.push_str("</section>");

    // 全タイトル（ジャンル所属を除き、通常→格下げの順）。
    let all = web_games();
    let primary: Vec<&WebGame> = all
        .iter()
        .filter(|g| !g.demoted && g.genre.is_none())
        .collect();
    let demoted: Vec<&WebGame> = all
        .iter()
        .filter(|g| g.demoted && g.genre.is_none())
        .collect();
    if !primary.is_empty() {
        body.push_str(&games_grid(&primary));
    }
    if !demoted.is_empty() {
        body.push_str(&format!(
            "<section aria-label=\"その他のゲーム\" style=\"margin-top:36px\">\
<h2 style=\"margin:0 0 14px\">その他のゲーム</h2>{}</section>",
            games_grid(&demoted)
        ));
    }

    body.push_str(
        "<p class=\"quiet-note\">チェスの対局データは端末の中だけで処理され、サーバーへ送信されることはありません。\
BALKU と LLL は、対戦と進行の保存のためにサーバーと通信します。</p>",
    );

    let meta = PageMeta {
        title: Some("ゲーム".to_string()),
        description: Some(
            "ブラウザでそのまま遊べるAGOBOTのWEBゲーム。チェスなどのCPU対戦を、Discordのアクティビティからも遊べます。"
                .to_string(),
        ),
        canonical: Some("/games".to_string()),
        ..Default::default()
    };
    render_page(
        &state,
        "/games",
        &meta,
        header_user(&state, &headers).as_ref(),
        &body,
    )
}

/// 詳細ヘッダー（原本 GamesChrome の GameDetailHeader）。
fn detail_header(game: &WebGame) -> String {
    let mut out = breadcrumbs_labels(&[("ゲーム", Some("/games")), (game.title, None)]);
    out.push_str(&facts_strip(
        &[
            (
                "状態",
                if game.status == WebGameStatus::Playable {
                    "今すぐ遊べます".to_string()
                } else {
                    "準備中".to_string()
                },
            ),
            ("人数", game.players.to_string()),
            (
                "対応環境",
                if game.activity {
                    "ブラウザ／Discordアクティビティ".to_string()
                } else {
                    "ブラウザ".to_string()
                },
            ),
            ("料金", "無料".to_string()),
        ],
        &format!("{} の判断材料", game.title),
    ));
    if let Some(guide) = game.guide {
        out.push_str(&format!(
            "<p class=\"quiet-note\"><a href=\"{}\">{} →</a></p>",
            esc(guide.href),
            esc(guide.label)
        ));
    }
    out
}

/// GET /games/{id} （原本: app/games/[id]/page.tsx）
/// ゲーム本体はクライアント処理のため、ヘッダー＋ステージのプレースホルダを出す。
/// worldbox / lll / dreaming は原本どおり独立シェル（共通クロームなし）。
pub async fn game_detail_page(
    State(state): State<Arc<AppState>>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let user = header_user(&state, &headers);
    let Some(game) = get_web_game(&id) else {
        return render_not_found(&state, &format!("/games/{id}"), user.as_ref());
    };
    if let Some(href) = game.external_href {
        return redirect_to(href);
    }
    let path = format!("/games/{}", game.slug);
    let meta = PageMeta {
        title: Some(game.title.to_string()),
        description: Some(game.description.to_string()),
        canonical: Some(path.clone()),
        chromeless: matches!(game.slug, "worldbox" | "lll" | "dreaming"),
        ..Default::default()
    };

    if game.status != WebGameStatus::Playable {
        let body = format!(
            "{}<div class=\"page-heading\"><h1>{}</h1><p class=\"muted\">{}</p>\
<p class=\"quiet-note\">このゲームは準備中です。</p></div>",
            detail_header(game),
            esc(game.title),
            esc(game.description)
        );
        return render_page(&state, &path, &meta, user.as_ref(), &body);
    }

    // 独立シェル組（worldbox / lll / dreaming）はヘッダーも出さない（原本どおり）。
    if meta.chromeless {
        // 原本はクライアント本体のみを返す（見出し等の前置きなし）。画面本体は
        // WASM 化バッチの担当で、ここでは案内だけを素の section で出す。
        let body = format!(
            "<section aria-label=\"{}\"><p>このゲーム画面はクライアント（WASM）化バッチで実装されます。</p>\
<p><a href=\"/games\">ゲーム一覧へ戻る</a></p></section>",
            esc(game.title)
        );
        return render_page(&state, &path, &meta, user.as_ref(), &body);
    }

    let stage_note = if game.slug == "balku" {
        "BALKU のルーム作成・参加は /api/balku/rooms 系 API で提供されています。対戦画面はクライアント（WASM）化バッチで実装されます。"
    } else if crate::weblib::online::get_online_game(game.slug).is_some() {
        "オンライン対戦のルーム作成・参加は /api/online 系 API で提供されています。対戦画面はクライアント（WASM）化バッチで実装されます。"
    } else {
        "このゲームの画面はクライアント（WASM）化バッチで実装されます。"
    };
    // 原本 [id]/page.tsx: 詳細ヘッダーの直後にクライアント本体が続く
    // （タイトル・説明の繰り返しはない）。本体は WASM 化バッチの担当。
    let body = format!(
        "{}<section aria-label=\"{}\"><p>{}</p></section>",
        detail_header(game),
        esc(game.title),
        stage_note
    );
    render_page(&state, &path, &meta, user.as_ref(), &body)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn jst_label_weekday() {
        // 2026-12-04 は金曜日（JST）。
        let ms = crate::weblib::parse_iso8601_ms("2026-12-04T03:00:00Z").unwrap();
        assert_eq!(jst_date_label(ms), "2026年12月4日（金）");
    }

    #[test]
    fn card_renders_playable_and_coming_soon() {
        let playable = get_web_game("chess").unwrap();
        let html = game_card(playable);
        assert!(html.contains("href=\"/games/chess\""));
        // カタログ現行データに準備中タイトルは無いため、合成データで確認する。
        let soon_owned = WebGame {
            status: WebGameStatus::ComingSoon,
            ..*playable
        };
        let html = game_card(&soon_owned);
        assert!(html.contains("game-card-disabled"));
        assert!(html.contains("準備中"));
    }
}
