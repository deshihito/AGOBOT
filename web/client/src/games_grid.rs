//! ゲーム一覧の絞り込み・検索・ランダム選出（原本: web/app/games/GamesGrid.tsx）。
//!
//! サーバーが全カードを描画し、ここがフィルター（WORLD BOX／すべて／1人用／
//! CPU対戦／オンライン）とタイトル検索に応じてカードとセクションを出し分ける。
//! デイリー帯は絞り込みの対象外（原本どおり）。ワードルの連勝バッジは端末内
//! 記録（localStorage）からのみ出す。

use std::cell::RefCell;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlInputElement};

use crate::util::{query_all, query_all_doc, set_visible, window};

/// カード1枚分の判定材料（サーバーが data-* 属性で渡す）。
#[derive(Debug, Clone, PartialEq)]
pub struct CardData {
    pub slug: String,
    pub title: String,
    pub title_lower: String,
    pub desc_lower: String,
    pub players: String,
    pub genre: Option<String>,
    pub demoted: bool,
    pub playable: bool,
    pub external: bool,
}

/// 原本 GamesGrid の matchesFilter。
pub fn matches_filter(card: &CardData, filter: &str) -> bool {
    match filter {
        "worldbox" => card.genre.as_deref() == Some("worldbox"),
        "all" => true,
        "solo" => card.players.starts_with("1人"),
        "cpu" => card.players.contains("CPU"),
        "online" => card.players.contains("オンライン"),
        _ => true,
    }
}

/// 原本 GamesGrid の検索（タイトル／説明／スラッグへの部分一致）。
pub fn matches_query(card: &CardData, query: &str) -> bool {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return true;
    }
    card.title_lower.contains(&q) || card.desc_lower.contains(&q) || card.slug.contains(&q)
}

/// 原本 GamesShell のプロキシ接頭辞（Discord アクティビティ配下のみ）。
pub fn proxy_prefix(pathname: &str) -> &'static str {
    if pathname.starts_with("/.proxy/") || pathname == "/.proxy" {
        "/.proxy"
    } else {
        ""
    }
}

/// ワードルの連勝数（原本 loadWordleStreak）。
pub fn wordle_streak(raw: Option<&str>) -> i64 {
    let Some(raw) = raw else {
        return 0;
    };
    let Ok(data) = serde_json::from_str::<serde_json::Value>(raw) else {
        return 0;
    };
    match data.get("currentStreak").and_then(|v| v.as_f64()) {
        Some(n) if n > 0.0 => n.floor() as i64,
        _ => 0,
    }
}

struct GridState {
    filter: String,
    query: String,
    prefix: String,
}

fn card_data(el: &Element) -> CardData {
    let attr = |name: &str| el.get_attribute(name).unwrap_or_default();
    CardData {
        slug: attr("data-slug"),
        title: attr("data-title"),
        title_lower: attr("data-title-l"),
        desc_lower: attr("data-desc-l"),
        players: attr("data-players"),
        genre: el.get_attribute("data-genre").filter(|g| !g.is_empty()),
        demoted: el.has_attribute("data-demoted"),
        playable: el.has_attribute("data-playable"),
        external: el.has_attribute("data-external"),
    }
}

fn apply(state: &GridState) {
    let mut total_visible = 0usize;

    // ジャンルセクション: 配下のカードを出し分け、0件ならセクションごと隠す。
    for section in query_all_doc("[data-genre-section]") {
        let mut visible = 0usize;
        for card_el in query_all(&section, "[data-game-card]") {
            let card = card_data(&card_el);
            let show = matches_filter(&card, &state.filter) && matches_query(&card, &state.query);
            set_visible(&card_el, show);
            if show {
                visible += 1;
            }
        }
        set_visible(&section, visible > 0);
        total_visible += visible;
    }

    // 通常グリッド。
    for grid in query_all_doc("[data-primary-grid]") {
        let mut visible = 0usize;
        for card_el in query_all(&grid, "[data-game-card]") {
            let card = card_data(&card_el);
            let show = matches_filter(&card, &state.filter) && matches_query(&card, &state.query);
            set_visible(&card_el, show);
            if show {
                visible += 1;
            }
        }
        set_visible(&grid, visible > 0);
        total_visible += visible;
    }

    // 格下げセクション。
    for section in query_all_doc("[data-demoted-section]") {
        let mut visible = 0usize;
        for card_el in query_all(&section, "[data-game-card]") {
            let card = card_data(&card_el);
            let show = matches_filter(&card, &state.filter) && matches_query(&card, &state.query);
            set_visible(&card_el, show);
            if show {
                visible += 1;
            }
        }
        set_visible(&section, visible > 0);
        total_visible += visible;
    }

    for empty in query_all_doc("[data-games-empty]") {
        set_visible(&empty, total_visible == 0);
    }

    // フィルターボタンの見た目（原本の aria-pressed と条件付きスタイル）。
    for button in query_all_doc("[data-filter]") {
        let key = button.get_attribute("data-filter").unwrap_or_default();
        let active = key == state.filter;
        button
            .set_attribute("aria-pressed", if active { "true" } else { "false" })
            .ok();
        if let Ok(html) = button.clone().dyn_into::<web_sys::HtmlElement>() {
            let style = html.style();
            let _ = style.set_property(
                "background",
                if active {
                    "var(--ink, #222)"
                } else {
                    "transparent"
                },
            );
            let _ = style.set_property(
                "color",
                if active {
                    "var(--paper, #fff)"
                } else {
                    "inherit"
                },
            );
        }
    }
}

fn pick_random(state: &GridState) {
    // 原本 pickRandom: プールはカタログ全体の playable かつ外部リンクでないもの。
    // DOM 上ではデイリー帯を除いた一覧カードがカタログと一致する。
    let mut pool: Vec<CardData> = Vec::new();
    for card_el in query_all_doc("[data-game-card]") {
        if card_el.has_attribute("data-daily-card") {
            continue;
        }
        let card = card_data(&card_el);
        if card.playable && !card.external && !pool.iter().any(|c: &CardData| c.slug == card.slug) {
            pool.push(card);
        }
    }
    if pool.is_empty() {
        return;
    }
    let index = (js_sys::Math::random() * pool.len() as f64).floor() as usize;
    let picked = &pool[index.min(pool.len() - 1)];

    let toolbar = query_all_doc("[data-games-toolbar]").into_iter().next();
    let Some(toolbar) = toolbar else {
        return;
    };
    let link = query_all(&toolbar, "[data-games-picked]")
        .into_iter()
        .next();
    let link = match link {
        Some(link) => link,
        None => {
            let Ok(a) = crate::util::document().create_element("a") else {
                return;
            };
            a.set_attribute("data-games-picked", "1").ok();
            a.set_attribute("style", "font-size:14px").ok();
            let _ = toolbar.append_child(&a);
            a
        }
    };
    link.set_attribute("href", &format!("{}/games/{}", state.prefix, picked.slug))
        .ok();
    link.set_text_content(Some(&format!("→ {}を遊ぶ", picked.title)));
}

pub fn init() {
    let toolbar = query_all_doc("[data-games-toolbar]").into_iter().next();
    let Some(toolbar) = toolbar else {
        return;
    };
    let pathname = window().location().pathname().unwrap_or_default();
    let prefix = proxy_prefix(&pathname).to_string();

    // プロキシ配下ではカードリンクにも接頭辞が要る（原本はリンク生成時に付ける）。
    if !prefix.is_empty() {
        for card_el in query_all_doc("a[data-game-card]") {
            if let Some(href) = card_el.get_attribute("href") {
                if href.starts_with("/games/") {
                    card_el
                        .set_attribute("href", &format!("{prefix}{href}"))
                        .ok();
                }
            }
        }
    }

    // ワードルの連勝バッジ（端末内記録がある場合のみ）。
    let raw = window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|storage| storage.get_item("ago-wordle-stats").ok().flatten());
    let streak = wordle_streak(raw.as_deref());
    if streak > 0 {
        if let Some(meta) = query_all_doc("[data-wordle-meta]").into_iter().next() {
            if let Ok(span) = crate::util::document().create_element("span") {
                span.set_class_name("game-badge");
                span.set_text_content(Some(&format!("ワードル {streak}連勝中")));
                let _ = meta.append_child(&span);
            }
        }
    }

    let state = Rc::new(RefCell::new(GridState {
        filter: "all".to_string(),
        query: String::new(),
        prefix,
    }));

    for button in query_all(&toolbar, "[data-filter]") {
        let key = button.get_attribute("data-filter").unwrap_or_default();
        let captured = state.clone();
        let on_click = Closure::wrap(Box::new(move |_event: web_sys::Event| {
            captured.borrow_mut().filter = key.clone();
            apply(&captured.borrow());
        }) as Box<dyn FnMut(web_sys::Event)>);
        let _ = button.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref());
        on_click.forget();
    }

    if let Some(input) = query_all(&toolbar, "[data-games-search]")
        .into_iter()
        .next()
    {
        let captured = state.clone();
        let on_input = Closure::wrap(Box::new(move |event: web_sys::Event| {
            if let Some(target) = event.target() {
                if let Ok(input) = target.dyn_into::<HtmlInputElement>() {
                    captured.borrow_mut().query = input.value();
                    apply(&captured.borrow());
                }
            }
        }) as Box<dyn FnMut(web_sys::Event)>);
        let _ = input.add_event_listener_with_callback("input", on_input.as_ref().unchecked_ref());
        on_input.forget();
    }

    if let Some(random) = query_all(&toolbar, "[data-games-random]")
        .into_iter()
        .next()
    {
        let captured = state.clone();
        let on_click = Closure::wrap(Box::new(move |_event: web_sys::Event| {
            pick_random(&captured.borrow());
        }) as Box<dyn FnMut(web_sys::Event)>);
        let _ = random.add_event_listener_with_callback("click", on_click.as_ref().unchecked_ref());
        on_click.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn card(players: &str, genre: Option<&str>) -> CardData {
        CardData {
            slug: "chess".to_string(),
            title: "チェス".to_string(),
            title_lower: "ちぇす".to_string(),
            desc_lower: "たいせん".to_string(),
            players: players.to_string(),
            genre: genre.map(str::to_string),
            demoted: false,
            playable: true,
            external: false,
        }
    }

    #[test]
    fn filter_rules_match_original() {
        assert!(matches_filter(&card("1人", None), "solo"));
        assert!(!matches_filter(&card("1人", None), "cpu"));
        assert!(matches_filter(&card("1〜2人 / CPU対戦", None), "cpu"));
        assert!(matches_filter(
            &card("2人 / オンライン対戦", None),
            "online"
        ));
        assert!(matches_filter(&card("1人", Some("worldbox")), "worldbox"));
        assert!(!matches_filter(&card("1人", None), "worldbox"));
        assert!(matches_filter(&card("1人", None), "all"));
    }

    #[test]
    fn query_matches_title_desc_slug() {
        let c = card("1人", None);
        assert!(matches_query(&c, ""));
        assert!(matches_query(&c, " ちぇ "));
        assert!(matches_query(&c, "たいせん"));
        assert!(matches_query(&c, "CHESS"));
        assert!(!matches_query(&c, "将棋"));
    }

    #[test]
    fn prefix_rules() {
        assert_eq!(proxy_prefix("/.proxy/games"), "/.proxy");
        assert_eq!(proxy_prefix("/.proxy"), "/.proxy");
        assert_eq!(proxy_prefix("/games"), "");
    }

    #[test]
    fn streak_parsing() {
        assert_eq!(wordle_streak(Some(r#"{"currentStreak": 3}"#)), 3);
        assert_eq!(wordle_streak(Some(r#"{"currentStreak": 0}"#)), 0);
        assert_eq!(wordle_streak(Some("not json")), 0);
        assert_eq!(wordle_streak(None), 0);
    }
}
