//! ゲーム一覧とゲーム詳細。
//!
//! 原本: deshihito/BOT web/app/games/page.tsx と app/games/[id]/page.tsx。
//! 一覧の検索・絞り込み・ランダム選出は WASM クライアント（games_grid）が
//! 担い、サーバーはカタログからの描画（ジャンルセクション・デイリー帯・
//! 全カード＋ツールバー）とカードの判定材料（data-* 属性）を出す。
//! 各ゲーム本体（*Client）は未移植で、詳細ページはヘッダー＋プレースホルダ。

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

/// WASM の絞り込み・検索が使う判定材料（原本 GamesGrid の state 相当）。
fn card_data_attrs(game: &WebGame, daily: bool) -> String {
    let mut attrs = format!(
        " data-game-card=\"1\" data-slug=\"{}\" data-title=\"{}\" data-title-l=\"{}\" \
data-desc-l=\"{}\" data-players=\"{}\" data-genre=\"{}\"",
        esc(game.slug),
        esc(game.title),
        esc(&game.title.to_lowercase()),
        esc(&game.description.to_lowercase()),
        esc(game.players),
        esc(game.genre.unwrap_or(""))
    );
    if game.demoted {
        attrs.push_str(" data-demoted=\"1\"");
    }
    if game.status == WebGameStatus::Playable {
        attrs.push_str(" data-playable=\"1\"");
    }
    if game.external_href.is_some() {
        attrs.push_str(" data-external=\"1\"");
    }
    if daily {
        attrs.push_str(" data-daily-card=\"1\"");
    }
    attrs
}

/// 原本 GamesGrid の GameCard。
fn game_card(game: &WebGame, daily: bool) -> String {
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
    let attrs = card_data_attrs(game, daily);
    if game.status != WebGameStatus::Playable {
        format!("<div class=\"game-card game-card-disabled\"{attrs}>{inner}</div>")
    } else if let Some(href) = game.external_href {
        format!(
            "<a class=\"game-card\" href=\"{}\" target=\"_blank\" rel=\"noreferrer\"{attrs}>{inner}</a>",
            esc(href)
        )
    } else {
        format!(
            "<a class=\"game-card\" href=\"/games/{}\"{attrs}>{inner}</a>",
            esc(game.slug)
        )
    }
}

fn games_grid(games: &[&WebGame], grid_attrs: &str, daily: bool) -> String {
    let mut out = format!("<div class=\"games-grid\"{grid_attrs}>");
    for game in games {
        out.push_str(&game_card(game, daily));
    }
    out.push_str("</div>");
    out
}

/// 絞り込みツールバー（原本 GamesGrid のツールバー。初期状態は filter=all）。
fn games_toolbar() -> String {
    let button_style = "min-height:40px;padding:8px 16px;border-radius:999px;\
border:1px solid var(--line, #d8d8d8);cursor:pointer;font-size:14px";
    let mut buttons = String::new();
    for (key, label) in [
        ("worldbox", "WORLD BOX"),
        ("all", "すべて"),
        ("solo", "1人用"),
        ("cpu", "CPU対戦"),
        ("online", "オンライン"),
    ] {
        let active = key == "all";
        buttons.push_str(&format!(
            "<button type=\"button\" data-filter=\"{key}\" aria-pressed=\"{}\" \
style=\"{button_style};background:{};color:{}\">{label}</button>",
            if active { "true" } else { "false" },
            if active {
                "var(--ink, #222)"
            } else {
                "transparent"
            },
            if active {
                "var(--paper, #fff)"
            } else {
                "inherit"
            }
        ));
    }
    format!(
        "<div data-games-toolbar=\"1\" style=\"display:flex;flex-wrap:wrap;gap:8px;\
align-items:center;margin:0 0 16px\">{buttons}\
<input data-games-search=\"1\" type=\"search\" placeholder=\"ゲーム名で検索\" \
aria-label=\"ゲーム名で検索\" value=\"\" \
style=\"flex:1 1 160px;max-width:280px;min-height:40px;padding:8px 12px;\
border-radius:999px;border:1px solid var(--line, #d8d8d8);font-size:14px\" />\
<button type=\"button\" data-games-random=\"1\" \
style=\"min-height:40px;padding:8px 16px;border-radius:999px;\
border:1px solid #d8d8d8;background:transparent;color:inherit;cursor:pointer;\
font-size:14px\">ランダムで1本</button></div>\
<p class=\"muted\" data-games-empty=\"1\" style=\"display:none\">\
条件に合うゲームがありません。絞り込みや検索を変えてみてください。</p>"
    )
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
            "<section data-genre-section=\"{}\" aria-label=\"{}\" style=\"margin:0 0 28px\">\
<p class=\"eyebrow\">GENRE</p><h2 style=\"margin:0 0 4px\">{}</h2>\
<p class=\"muted\" style=\"margin:0 0 14px\">{}</p>{}</section>",
            esc(genre.id),
            esc(genre.label),
            esc(genre.label),
            esc(genre.description),
            games_grid(&games, "", false)
        ));
    }

    // 今日のデイリー帯（原本 DailyStrip。ワードルの連勝バッジは WASM が
    // 端末内記録から付ける）。
    let label = jst_date_label(now_ms);
    let picks = daily_picks(now_ms);
    body.push_str(
        "<section data-daily-strip=\"1\" aria-label=\"今日のデイリー\" style=\"margin:0 0 28px\">",
    );
    body.push_str("<p class=\"eyebrow\">DAILY</p><h2 style=\"margin:0 0 4px\">今日のデイリー</h2>");
    body.push_str(&format!(
        "<p class=\"muted\" style=\"margin:0 0 14px\">{}のラインアップです。毎日0時（JST）に切り替わります。</p>",
        esc(&label)
    ));
    if let Some(wordle) = get_web_game("wordle") {
        let first = wordle.title.chars().next().unwrap_or_default();
        body.push_str(&format!(
            "<a class=\"game-card\" data-daily-card=\"1\" href=\"/games/{}\" style=\"margin:0 0 14px\">\
<div class=\"game-card-tile\" style=\"background:{}\" aria-hidden=\"true\">{}</div>\
<div class=\"game-card-body\"><h2>今日のワードル</h2>\
<p>{}の答えは全員共通です。6回以内に当ててみましょう。</p>\
<div class=\"game-card-meta\" data-wordle-meta=\"1\"><span>デイリー</span></div></div>\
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
        body.push_str(&games_grid(&picks, "", true));
    }
    body.push_str("</section>");

    // 絞り込みツールバー（原本 GamesGrid。帯と結果の間）。
    body.push_str(&games_toolbar());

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
        body.push_str(&games_grid(&primary, " data-primary-grid=\"1\"", false));
    }
    if !demoted.is_empty() {
        body.push_str(&format!(
            "<section data-demoted-section=\"1\" aria-label=\"その他のゲーム\" style=\"margin-top:36px\">\
<h2 style=\"margin:0 0 14px\">その他のゲーム</h2>{}</section>",
            games_grid(&demoted, "", false)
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
        // 原本はクライアント本体のみを返す（見出し等の前置きなし）。
        // lll / dreaming は WASM クライアントのマウント要素を出す
        // （原本クライアントが個別 CSS を import するため、その配信リンクも出す）。
        // worldbox のクライアントは別バッチ担当のため案内のまま。
        let css_link = match game.slug {
            "lll" => "<link rel=\"stylesheet\" href=\"/assets/lll.css\" />",
            "dreaming" => "<link rel=\"stylesheet\" href=\"/assets/dreaming.css\" />",
            _ => "",
        };
        let body = if matches!(game.slug, "lll" | "dreaming") {
            format!("{css_link}<div data-game-client=\"{}\"></div>", game.slug)
        } else {
            format!(
                "{css_link}<section aria-label=\"{}\"><p>このゲーム画面はクライアント（WASM）化バッチで実装されます。</p>\
<p><a href=\"/games\">ゲーム一覧へ戻る</a></p></section>",
                esc(game.title)
            )
        };
        return render_page(&state, &path, &meta, user.as_ref(), &body);
    }

    // 原本 [id]/page.tsx: 詳細ヘッダーの直後にクライアント本体が続く
    // （タイトル・説明の繰り返しはない）。balku とオンライン対戦は
    // WASM クライアントのマウント要素を出す。
    let body = if game.slug == "balku" {
        format!(
            "{}<div data-game-client=\"balku\"></div>",
            detail_header(game)
        )
    } else if crate::weblib::online::get_online_game(game.slug).is_some() {
        format!(
            "{}<div data-online-game=\"{}\"></div>",
            detail_header(game),
            game.slug
        )
    } else {
        format!(
            "{}<section aria-label=\"{}\"><p>このゲームの画面はクライアント（WASM）化バッチで実装されます。</p></section>",
            detail_header(game),
            esc(game.title)
        )
    };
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
        let html = game_card(playable, false);
        assert!(html.contains("href=\"/games/chess\""));
        // WASM の絞り込み用に data-* 属性が付く。
        assert!(html.contains("data-game-card=\"1\""));
        assert!(html.contains("data-slug=\"chess\""));
        // カタログ現行データに準備中タイトルは無いため、合成データで確認する。
        let soon_owned = WebGame {
            status: WebGameStatus::ComingSoon,
            ..*playable
        };
        let html = game_card(&soon_owned, false);
        assert!(html.contains("game-card-disabled"));
        assert!(html.contains("準備中"));
    }

    #[test]
    fn toolbar_has_all_filters() {
        let html = games_toolbar();
        for key in ["worldbox", "all", "solo", "cpu", "online"] {
            assert!(html.contains(&format!("data-filter=\"{key}\"")));
        }
        assert!(html.contains("data-games-search=\"1\""));
        assert!(html.contains("data-games-random=\"1\""));
    }
}
