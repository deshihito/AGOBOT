//! ゲーム一覧とゲーム詳細。
//!
//! 原本: deshihito/BOT web/app/games/page.tsx と app/games/[id]/page.tsx。
//! 一覧の検索・絞り込み・ランダム選出は WASM クライアント（games_grid）が
//! 担い、サーバーはカタログからの描画（ジャンルセクション・デイリー帯・
//! 全カード＋ツールバー）とカードの判定材料（data-* 属性）を出す。
//! 各ゲーム本体（*Client）は順次 WASM 化中で、worldbox はコア実装済み
//! （詳細は PORTING-WEB.md）。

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

/// worldbox のシェル（原本: app/games/worldbox/WorldBoxClient.tsx の
/// ゲート画面とステージ構造）。中身の振る舞いは WASM クライアント
/// （web/client の worldbox モジュール）が data-wb-* 要素へ足す。
fn worldbox_shell() -> String {
    let btn = "min-height:40px;padding:6px 14px;border-radius:10px;cursor:pointer;\
border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.06);color:inherit;\
touch-action:manipulation;user-select:none;-webkit-user-select:none;-webkit-touch-callout:none";
    format!(
        "<div class=\"wb-shell\" data-worldbox-root=\"1\">\
<div data-wb-gate=\"1\" style=\"display:flex;flex-direction:column;align-items:center;\
justify-content:center;gap:14px;padding:20px;box-sizing:border-box;text-align:center;height:100%\">\
<h1 style=\"font-size:28px;margin:0\">AGO WORLD BOX</h1>\
<p role=\"status\" style=\"margin:0\" data-wb-gate-status=\"1\">読み込み中…</p>\
<div data-wb-gate-actions=\"1\" style=\"display:none;flex-direction:column;align-items:center;gap:14px\">\
<a href=\"/api/auth/discord/authorize?next=/games/worldbox\" \
style=\"{btn};text-decoration:none;display:inline-flex;align-items:center\">Discordでログイン</a>\
<a href=\"/games\" style=\"color:#9fd8e8;font-size:13px\">ゲーム一覧へ</a>\
</div></div>\
<div data-wb-stage-wrap=\"1\" style=\"display:none;flex-direction:column;height:100%\">\
<div data-wb-stage=\"1\" style=\"position:relative;touch-action:none;width:100%;flex:1 1 auto;min-height:0\">\
<canvas data-wb-canvas=\"1\" aria-label=\"AGO WORLD BOX の見下ろしマップ。スティックか WASD で歩けます\" \
style=\"width:100%;height:100%;display:block;touch-action:none;user-select:none;\
-webkit-user-select:none;-webkit-touch-callout:none;-webkit-tap-highlight-color:transparent\"></canvas>\
<div role=\"status\" data-wb-status=\"1\" style=\"position:absolute;top:calc(10px + env(safe-area-inset-top, 0px));\
left:50%;transform:translateX(-50%);padding:4px 12px;border-radius:10px;background:rgba(0,0,0,0.55);\
color:#fff;font-size:12px;line-height:1.5;white-space:nowrap;pointer-events:none;z-index:4;\
max-width:calc(100% - 176px);box-sizing:border-box;overflow:hidden;text-overflow:ellipsis\"></div>\
<button type=\"button\" data-wb-menu-btn=\"1\" aria-label=\"メニュー\" aria-expanded=\"false\" \
style=\"{btn};position:absolute;left:calc(10px + env(safe-area-inset-left, 0px));\
top:calc(10px + env(safe-area-inset-top, 0px));min-height:40px;min-width:44px;z-index:7;\
padding:4px 10px;font-size:18px;line-height:1;background:rgba(0,0,0,0.55);color:#fff\">≡</button>\
<button type=\"button\" data-wb-fs-btn=\"1\" aria-label=\"全画面にする\" aria-pressed=\"false\" \
style=\"{btn};position:absolute;right:calc(10px + env(safe-area-inset-right, 0px));\
top:calc(10px + env(safe-area-inset-top, 0px));min-height:40px;z-index:5;\
padding:4px 12px;font-size:12px;line-height:1;background:rgba(0,0,0,0.55);color:#fff\">全画面</button>\
<canvas data-wb-minimap=\"1\" width=\"256\" height=\"256\" aria-label=\"周辺マップ\" \
style=\"position:absolute;right:calc(10px + env(safe-area-inset-right, 0px));\
top:calc(10px + env(safe-area-inset-top, 0px));width:112px;height:112px;border-radius:10px;\
border:1px solid rgba(255,255,255,0.35);background:rgba(0,0,0,0.25);pointer-events:none\"></canvas>\
<div data-wb-menu=\"1\" style=\"display:none;position:absolute;left:calc(10px + env(safe-area-inset-left, 0px));\
top:calc(58px + env(safe-area-inset-top, 0px));gap:6px;padding:8px;border-radius:10px;\
background:rgba(0,0,0,0.72);color:#fff;z-index:8;max-height:calc(100% - 68px);\
max-width:calc(100% - 20px);box-sizing:border-box;overflow-y:auto;overscroll-behavior:contain;touch-action:pan-y\">\
<div data-wb-menu-actions=\"1\" style=\"display:contents\"></div>\
<button type=\"button\" data-wb-menu-settings=\"1\" aria-expanded=\"false\" \
style=\"{btn};background:rgba(255,255,255,0.10)\">設定</button>\
<div data-wb-menu-settings-sub=\"1\" style=\"display:none;padding-left:14px;gap:6px\">\
<button type=\"button\" data-wb-set-bgm=\"1\" style=\"{btn};background:rgba(255,255,255,0.10)\">BGMを切る</button>\
<button type=\"button\" data-wb-set-se=\"1\" style=\"{btn};background:rgba(255,255,255,0.10)\">効果音を切る</button>\
<button type=\"button\" data-wb-set-report=\"1\" style=\"{btn};background:rgba(255,255,255,0.10)\">通報する</button>\
</div>\
<div style=\"display:flex;justify-content:space-between;gap:8px;border-top:1px solid rgba(255,255,255,0.18);\
padding-top:6px;font-size:12px\">\
<span data-wb-menu-season=\"1\"></span><span data-wb-menu-season-days=\"1\"></span></div>\
<div data-wb-menu-events=\"1\" style=\"display:none\"></div>\
<div data-wb-menu-collection=\"1\" style=\"display:none\"></div>\
</div>\
<div data-wb-superseded=\"1\" style=\"display:none;position:absolute;left:50%;\
top:calc(48px + env(safe-area-inset-top, 0px));transform:translateX(-50%);\
padding:6px 14px;border-radius:10px;background:rgba(120,20,20,0.85);\
color:#fff;font-size:13px;white-space:nowrap;z-index:5;\
max-width:calc(100% - 16px);box-sizing:border-box;overflow:hidden;text-overflow:ellipsis\">\
別のタブで開いています（このタブは無効）</div>\
<div data-wb-tile-msg=\"1\" role=\"status\" style=\"display:none;position:absolute;left:50%;\
bottom:calc(58px + env(safe-area-inset-bottom, 0px));transform:translateX(-50%);\
padding:4px 12px;border-radius:10px;background:rgba(0,0,0,0.6);\
color:#fff;font-size:13px;white-space:nowrap;z-index:4;\
max-width:calc(100% - 16px);box-sizing:border-box;overflow:hidden;text-overflow:ellipsis\"></div>\
<div data-wb-station-chip=\"1\" style=\"display:none;position:absolute;left:50%;\
bottom:calc(10px + env(safe-area-inset-bottom, 0px));transform:translateX(-50%);\
gap:8px;align-items:center;padding:6px 8px 6px 14px;border-radius:10px;\
background:rgba(0,0,0,0.6);color:#fff;font-size:13px;white-space:nowrap;z-index:4;\
animation:wb-chip-pop 240ms ease-out\">\
<span data-wb-station-label=\"1\"></span>\
<span data-wb-station-msg=\"1\" role=\"status\" style=\"display:none\"></span>\
<button type=\"button\" data-wb-station-btn=\"1\" style=\"display:none;{btn};min-height:32px;padding:2px 10px\"></button>\
</div>\
<div data-wb-rail-panel=\"1\" class=\"wb-panel\" style=\"display:none;position:absolute;left:50%;top:50%;\
transform:translate(-50%,-50%);width:min(330px,calc(100% - 20px));max-height:calc(100% - 20px);\
overflow-y:auto;overscroll-behavior:contain;touch-action:pan-y;padding:12px;border-radius:12px;z-index:6;\
text-align:left;border:1px solid rgba(255,255,255,0.22);background:rgba(10,12,18,0.93);color:#f2f2f2;\
box-shadow:0 12px 36px rgba(0,0,0,0.5)\">\
<div style=\"display:flex;align-items:center;gap:8px\">\
<strong>線路</strong>\
<span data-wb-rail-connected=\"1\" style=\"display:none;font-size:12px;opacity:0.8\">首都と接続</span>\
<button type=\"button\" data-wb-rail-close=\"1\" style=\"{btn};margin-left:auto\">閉じる</button>\
</div>\
<div data-wb-rail-msg=\"1\" role=\"status\" style=\"font-size:13px;min-height:1.2em\"></div>\
<div data-wb-rail-stops=\"1\" style=\"display:grid;gap:6px;max-height:260px;overflow-y:auto\"></div>\
</div>\
<div data-wb-mapview=\"1\" class=\"wb-panel\" style=\"display:none;position:absolute;left:50%;top:50%;\
transform:translate(-50%,-50%);width:min(600px,calc(100% - 20px));max-height:calc(100% - 20px);\
overflow-y:auto;overscroll-behavior:contain;touch-action:pan-y;padding:12px;border-radius:12px;z-index:6;\
text-align:left;border:1px solid rgba(255,255,255,0.22);background:rgba(10,12,18,0.93);color:#f2f2f2;\
box-shadow:0 12px 36px rgba(0,0,0,0.5)\">\
<div style=\"display:flex;align-items:center;gap:8px;flex-wrap:wrap\">\
<strong>マップ</strong>\
<span data-wb-mapview-coords=\"1\" style=\"font-size:12px\"></span>\
<button type=\"button\" data-wb-mapview-porter=\"1\" style=\"display:none;{btn}\"></button>\
<button type=\"button\" data-wb-mapview-home=\"1\" style=\"display:none;{btn}\"></button>\
<button type=\"button\" data-wb-mapview-close=\"1\" style=\"{btn};margin-left:auto\">閉じる</button>\
</div>\
<canvas data-wb-mapview-canvas=\"1\" width=\"512\" height=\"512\" \
style=\"width:100%;height:auto;display:block;touch-action:none\"></canvas>\
</div>\
<div data-wb-vitals=\"1\" aria-label=\"HPと空腹度\" style=\"display:none;position:absolute;\
left:calc(10px + env(safe-area-inset-left, 0px));top:calc(52px + env(safe-area-inset-top, 0px));\
flex-direction:column;gap:4px;padding:6px 8px;border-radius:10px;background:rgba(0,0,0,0.6);\
color:#fff;z-index:4;pointer-events:none;min-width:132px\">\
<div style=\"display:flex;align-items:center;gap:6px\">\
<span style=\"color:#ff8a7a;font-size:11px;width:28px\">HP</span>\
<span style=\"flex:1;height:8px;border-radius:4px;background:rgba(255,255,255,0.18);overflow:hidden\">\
<span data-wb-hp-bar=\"1\" style=\"display:block;width:100%;height:100%;background:#7ed957\"></span></span>\
<strong data-wb-hp-num=\"1\" style=\"font-size:11px\">100</strong></div>\
<div style=\"display:flex;align-items:center;gap:6px\">\
<span style=\"color:#ffd23e;font-size:11px;width:28px\">空腹</span>\
<span style=\"flex:1;height:8px;border-radius:4px;background:rgba(255,255,255,0.18);overflow:hidden\">\
<span data-wb-hunger-bar=\"1\" style=\"display:block;width:100%;height:100%;background:#ffd23e\"></span></span>\
<strong data-wb-hunger-num=\"1\" style=\"font-size:11px\">100</strong></div>\
<div data-wb-vital-extra=\"1\" style=\"font-size:11px\"></div></div>\
<div data-wb-hotbar=\"1\" style=\"display:none;position:absolute;left:50%;\
bottom:calc(10px + env(safe-area-inset-bottom, 0px));transform:translateX(-50%);\
gap:4px;align-items:stretch;padding:4px;border-radius:10px;background:rgba(0,0,0,0.6);\
z-index:4;max-width:calc(100% - 16px);box-sizing:border-box\">\
<button type=\"button\" data-wb-slot=\"0\" aria-label=\"空き枠\" style=\"{btn};width:42px;height:42px;min-height:42px;padding:2px\"></button>\
<button type=\"button\" data-wb-slot=\"1\" aria-label=\"空き枠\" style=\"{btn};width:42px;height:42px;min-height:42px;padding:2px\"></button>\
<button type=\"button\" data-wb-slot=\"2\" aria-label=\"空き枠\" style=\"{btn};width:42px;height:42px;min-height:42px;padding:2px\"></button>\
<button type=\"button\" data-wb-slot=\"3\" aria-label=\"空き枠\" style=\"{btn};width:42px;height:42px;min-height:42px;padding:2px\"></button>\
<button type=\"button\" data-wb-slot=\"4\" aria-label=\"空き枠\" style=\"{btn};width:42px;height:42px;min-height:42px;padding:2px\"></button>\
<button type=\"button\" data-wb-inventory-btn=\"1\" aria-expanded=\"false\" \
style=\"{btn};height:42px;min-height:42px;padding:2px 8px;font-size:11px;color:#fff;background:rgba(255,255,255,0.08)\">インベントリ</button>\
</div>\
<div data-wb-party-invite=\"1\" style=\"display:none;position:absolute;\
top:calc(64px + env(safe-area-inset-top, 0px));left:50%;transform:translateX(-50%);\
align-items:center;gap:8px;padding:6px 10px;border-radius:10px;\
background:rgba(10,12,24,0.88);color:#fff;font-size:13px;z-index:5\">\
<span data-wb-party-invite-text=\"1\"></span>\
<button type=\"button\" data-wb-party-accept=\"1\" style=\"{btn}\">参加</button>\
<button type=\"button\" data-wb-party-decline=\"1\" style=\"{btn}\">断る</button></div>\
<div data-wb-chat=\"1\" style=\"display:none;position:absolute;z-index:5;\
right:calc(10px + env(safe-area-inset-right, 0px));\
bottom:calc(70px + env(safe-area-inset-bottom, 0px));width:min(300px,calc(100% - 20px));\
flex-direction:column;gap:4px\">\
<div data-wb-chat-msgs=\"1\" style=\"display:flex;flex-direction:column;gap:2px;\
max-height:132px;overflow:hidden;justify-content:flex-end\"></div>\
<div style=\"display:flex;gap:4px;align-items:center\">\
<button type=\"button\" data-wb-chat-ch=\"proximity\" aria-pressed=\"true\" style=\"{btn};min-height:30px;padding:2px 8px;font-size:12px\">近</button>\
<button type=\"button\" data-wb-chat-ch=\"global\" aria-pressed=\"false\" style=\"{btn};min-height:30px;padding:2px 8px;font-size:12px\">全</button>\
<button type=\"button\" data-wb-chat-ch=\"union\" aria-pressed=\"false\" style=\"{btn};min-height:30px;padding:2px 8px;font-size:12px\">ユ</button>\
<input data-wb-chat-input=\"1\" maxlength=\"120\" placeholder=\"チャット\" \
style=\"flex:1;min-width:0;padding:6px 8px;border-radius:8px;font-size:13px;\
border:1px solid rgba(255,255,255,0.25);background:rgba(8,10,16,0.7);color:#fff\" />\
</div></div>\
<div data-wb-discovery-toast=\"1\" role=\"status\" style=\"display:none;position:absolute;\
top:calc(44px + env(safe-area-inset-top, 0px));left:50%;transform:translateX(-50%);\
padding:6px 16px;border-radius:99px;background:rgba(10,12,20,0.88);color:#fff;\
font-size:13px;white-space:nowrap;z-index:7;pointer-events:none;\
border:1px solid rgba(255,255,255,0.25);max-width:calc(100% - 16px);\
box-sizing:border-box;overflow:hidden;text-overflow:ellipsis\"></div>\
<div data-wb-skill-gauge=\"1\" style=\"display:none;position:absolute;\
left:calc(10px + env(safe-area-inset-left, 0px));top:calc(168px + env(safe-area-inset-top, 0px));\
width:54px;height:54px;border-radius:50%;z-index:4;pointer-events:none\"></div>\
<div data-wb-trade-banner=\"1\" style=\"display:none;position:absolute;\
top:calc(64px + env(safe-area-inset-top, 0px));left:50%;transform:translateX(-50%);\
align-items:center;gap:8px;padding:6px 10px;border-radius:10px;\
background:rgba(10,12,24,0.88);color:#fff;font-size:13px;z-index:5;white-space:nowrap\">\
<span data-wb-trade-banner-text=\"1\"></span>\
<button type=\"button\" data-wb-trade-open=\"1\" style=\"{btn}\">開く</button>\
<button type=\"button\" data-wb-trade-decline=\"1\" style=\"{btn}\">断る</button></div>\
<div data-wb-player-card=\"1\" style=\"display:none;position:absolute;left:50%;\
bottom:calc(64px + env(safe-area-inset-bottom, 0px));transform:translateX(-50%);\
align-items:center;gap:8px;padding:6px 10px;border-radius:10px;\
background:rgba(10,12,24,0.9);color:#fff;font-size:13px;z-index:5;white-space:nowrap;\
max-width:calc(100% - 16px);box-sizing:border-box\">\
<span data-wb-player-card-info=\"1\" style=\"overflow:hidden;text-overflow:ellipsis\"></span>\
<button type=\"button\" data-wb-player-trade=\"1\" style=\"{btn}\">取引</button>\
<button type=\"button\" data-wb-player-invite=\"1\" style=\"{btn};display:none\">招待</button>\
<button type=\"button\" data-wb-player-close=\"1\" style=\"{btn}\">閉じる</button></div>\
<div data-wb-party-card=\"1\" style=\"display:none;position:absolute;\
right:calc(10px + env(safe-area-inset-right, 0px));\
bottom:calc(70px + env(safe-area-inset-bottom, 0px));width:168px;\
flex-direction:column;gap:6px;padding:8px;border-radius:10px;\
background:rgba(10,12,24,0.88);color:#fff;font-size:12px;z-index:5\">\
<div data-wb-party-card-members=\"1\" style=\"display:flex;flex-direction:column;gap:3px\"></div>\
<button type=\"button\" data-wb-party-enter=\"1\" style=\"{btn};display:none\">入場</button>\
<button type=\"button\" data-wb-party-leave=\"1\" style=\"{btn};display:none\">離脱</button>\
<button type=\"button\" data-wb-party-create=\"1\" style=\"{btn};display:none\">パーティ編成</button></div>\
<div data-wb-party-members=\"1\" style=\"display:none;position:absolute;\
right:calc(10px + env(safe-area-inset-right, 0px));\
top:calc(52px + env(safe-area-inset-top, 0px));flex-direction:column;gap:2px;\
padding:6px 8px;border-radius:10px;background:rgba(10,12,24,0.8);color:#fff;\
font-size:14px;z-index:4;pointer-events:none\"></div>\
<div data-wb-telescope-vignette=\"1\" style=\"display:none;position:absolute;inset:0;\
z-index:5;pointer-events:none;\
background:radial-gradient(circle at 50% 50%, transparent 52%, rgba(4,6,14,0.55) 78%, rgba(2,3,8,0.92) 100%)\"></div>\
<div data-wb-telescope-bar=\"1\" style=\"display:none;position:absolute;\
top:calc(10px + env(safe-area-inset-top, 0px));left:50%;transform:translateX(-50%);\
align-items:center;gap:8px;padding:6px 10px;border-radius:10px;\
background:rgba(10,12,24,0.88);color:#fff;font-size:13px;z-index:6\">\
<strong>望遠鏡</strong>\
<button type=\"button\" data-wb-telescope-recenter=\"1\" style=\"{btn}\">戻す</button>\
<button type=\"button\" data-wb-telescope-close=\"1\" style=\"{btn}\">閉じる</button></div>\
<div data-wb-panel=\"1\" style=\"display:none;position:absolute;left:50%;top:50%;\
transform:translate(-50%,-50%);width:min(600px,calc(100% - 20px));\
max-height:calc(100% - 20px);overflow-y:auto;box-sizing:border-box;\
background:rgba(10,12,18,0.93);color:#fff;border-radius:12px;z-index:6;\
border:1px solid rgba(255,255,255,0.22)\">\
<div data-wb-panel-head=\"1\" style=\"display:flex;align-items:center;gap:8px;padding:10px 12px;\
position:sticky;top:0;background:rgba(10,12,18,0.97);z-index:3\">\
<strong data-wb-panel-title=\"1\"></strong><span style=\"flex:1\"></span>\
<button type=\"button\" data-wb-panel-close=\"1\" style=\"{btn}\">閉じる</button></div>\
<div data-wb-panel-body=\"1\" style=\"padding:10px 12px\"></div></div>\
</div></div></div>"
    )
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
        if game.slug == "worldbox" {
            return render_page(&state, &path, &meta, user.as_ref(), &worldbox_shell());
        }
        // 原本はクライアント本体のみを返す（見出し等の前置きなし）。
        // lll / dreaming は WASM クライアントのマウント要素を出す
        // （原本クライアントが個別 CSS を import するため、その配信リンクも出す）。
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
    fn worldbox_shell_has_gate_and_stage() {
        let html = worldbox_shell();
        // ゲート画面（原本 WorldBoxClient の !gateOk 描画）。
        assert!(html.contains("data-worldbox-root=\"1\""));
        assert!(html.contains("AGO WORLD BOX"));
        assert!(html.contains("読み込み中…"));
        assert!(html.contains("/api/auth/discord/authorize?next=/games/worldbox"));
        assert!(html.contains("Discordでログイン"));
        // ステージ（canvas・ステータスバー・≡・全画面・ミニマップ・メニュー）。
        assert!(html.contains("data-wb-canvas=\"1\""));
        assert!(html.contains("data-wb-status=\"1\""));
        assert!(html.contains("data-wb-menu-btn=\"1\""));
        assert!(html.contains("data-wb-fs-btn=\"1\""));
        assert!(html.contains("data-wb-minimap=\"1\""));
        assert!(html.contains("data-wb-menu=\"1\""));
        // HUD（バイタル/ホットバー/チャット/パーティ招待/パネル基盤）。
        assert!(html.contains("data-wb-vitals=\"1\""));
        assert!(html.contains("data-wb-hp-bar=\"1\""));
        assert!(html.contains("data-wb-hunger-bar=\"1\""));
        assert!(html.contains("data-wb-hotbar=\"1\""));
        assert!(html.contains("data-wb-slot=\"4\""));
        assert!(html.contains("data-wb-inventory-btn=\"1\""));
        assert!(html.contains("data-wb-chat=\"1\""));
        assert!(html.contains("data-wb-chat-input=\"1\""));
        assert!(html.contains("data-wb-chat-ch=\"union\""));
        assert!(html.contains("data-wb-party-invite=\"1\""));
        assert!(html.contains("data-wb-panel=\"1\""));
        assert!(html.contains("data-wb-panel-body=\"1\""));
        assert!(html.contains("data-wb-panel-head=\"1\""));
        // バッチCI の HUD 追加分（発見トースト/スキルゲージ/取引バナー/
        // プレイヤーカード/パーティカード/望遠鏡）。
        assert!(html.contains("data-wb-discovery-toast=\"1\""));
        assert!(html.contains("data-wb-skill-gauge=\"1\""));
        assert!(html.contains("data-wb-trade-banner=\"1\""));
        assert!(html.contains("data-wb-trade-open=\"1\""));
        assert!(html.contains("data-wb-trade-decline=\"1\""));
        assert!(html.contains("data-wb-player-card=\"1\""));
        assert!(html.contains("data-wb-player-trade=\"1\""));
        assert!(html.contains("data-wb-player-invite=\"1\""));
        assert!(html.contains("data-wb-player-close=\"1\""));
        assert!(html.contains("data-wb-party-card=\"1\""));
        assert!(html.contains("data-wb-party-enter=\"1\""));
        assert!(html.contains("data-wb-party-leave=\"1\""));
        assert!(html.contains("data-wb-party-create=\"1\""));
        assert!(html.contains("data-wb-party-members=\"1\""));
        assert!(html.contains("data-wb-telescope-vignette=\"1\""));
        assert!(html.contains("data-wb-telescope-recenter=\"1\""));
        assert!(html.contains("data-wb-telescope-close=\"1\""));
        // メニューの原本構成（アクション列・設定サブメニュー・季節フッター・
        // イベント・コレクション）と、鉄道/全体マップパネル、ステーション
        // チップ、トースト、別タブ通知。
        assert!(html.contains("data-wb-menu-actions=\"1\""));
        assert!(html.contains("data-wb-menu-settings=\"1\""));
        assert!(html.contains("data-wb-set-bgm=\"1\""));
        assert!(html.contains("data-wb-set-se=\"1\""));
        assert!(html.contains("data-wb-set-report=\"1\""));
        assert!(html.contains("data-wb-menu-season=\"1\""));
        assert!(html.contains("data-wb-menu-season-days=\"1\""));
        assert!(html.contains("data-wb-menu-events=\"1\""));
        assert!(html.contains("data-wb-menu-collection=\"1\""));
        assert!(html.contains("data-wb-rail-panel=\"1\""));
        assert!(html.contains("data-wb-rail-stops=\"1\""));
        assert!(html.contains("data-wb-mapview=\"1\""));
        assert!(html.contains("data-wb-mapview-canvas=\"1\""));
        assert!(html.contains("data-wb-station-chip=\"1\""));
        assert!(html.contains("data-wb-tile-msg=\"1\""));
        assert!(html.contains("data-wb-superseded=\"1\""));
        // 初期状態ではステージとメニューは隠れている。
        assert!(html.contains("data-wb-stage-wrap=\"1\" style=\"display:none"));
        assert!(html.contains("data-wb-menu=\"1\" style=\"display:none"));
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
