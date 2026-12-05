//! ナンジャモンジャ風の盤面（原本: web/app/games/nanja/NanjaClient.tsx）。
//!
//! view.state の契約（サーバー view_for）:
//!   山札は deckCount のみ（中身は秘匿）。名前は覚えることが勝負なので対局中は
//!   配られず（named で命名済みかどうかだけ分かる）、終了時に names へ開示される。
//!   場の山・獲得枚数は公開。
//! アクションは { type: "flip" } / { type: "name", name } / { type: "shout", name }。
//! めくった人が初めての生き物に名前を付け（30秒制限）、名前のある生き物が
//! 再び出たら全員が名前を叫んで早い者勝ちで山をもらう。
//!
//! 原本は three.js の NanjaScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。
//! ただし生き物のバッジは原本では SVG（色×形＋中央にカナ）であり、
//! ここでは CSS の clip-path / border-radius による図形で代替する（意味は同一）。
//!
//! 名前入力とし叫び入力は再描画で内容とフォーカスが消えないよう、
//! フォーム要素ごと状態に保持して毎回同じノードを付け直す。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, Event, HtmlElement, HtmlInputElement};

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, set_style, text_input};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// 生き物マスタ: (color, shape, kana, label)。原本 CREATURES / サーバー
/// NANJA_CREATURES と同じ並び（表示専用）。
const CREATURES: &[(&str, &str, &str, &str)] = &[
    ("#d93a3a", "circle", "ア", "あか丸のア"),
    ("#d93a3a", "triangle", "イ", "あか三角のイ"),
    ("#d93a3a", "square", "ウ", "あか四角のウ"),
    ("#d93a3a", "star", "エ", "あか星のエ"),
    ("#d93a3a", "diamond", "オ", "あか菱形のオ"),
    ("#2f6fd0", "circle", "カ", "あお丸のカ"),
    ("#2f6fd0", "triangle", "キ", "あお三角のキ"),
    ("#2f6fd0", "square", "ク", "あお四角のク"),
    ("#2f6fd0", "star", "ケ", "あお星のケ"),
    ("#2f6fd0", "diamond", "コ", "あお菱形のコ"),
    ("#2f9e5f", "circle", "サ", "みどり丸のサ"),
    ("#2f9e5f", "triangle", "シ", "みどり三角のシ"),
    ("#2f9e5f", "square", "ス", "みどり四角のス"),
    ("#2f9e5f", "star", "セ", "みどり星のセ"),
    ("#2f9e5f", "diamond", "ソ", "みどり菱形のソ"),
    ("#e0aa00", "circle", "タ", "きいろ丸のタ"),
    ("#e0aa00", "triangle", "チ", "きいろ三角のチ"),
    ("#e0aa00", "square", "ツ", "きいろ四角のツ"),
    ("#e0aa00", "star", "テ", "きいろ星のテ"),
    ("#e0aa00", "diamond", "ト", "きいろ菱形のト"),
    ("#ef7d1a", "circle", "ナ", "オレンジ丸のナ"),
    ("#ef7d1a", "triangle", "ニ", "オレンジ三角のニ"),
    ("#ef7d1a", "square", "ヌ", "オレンジ四角のヌ"),
    ("#ef7d1a", "star", "ネ", "オレンジ星のネ"),
    ("#ef7d1a", "diamond", "ノ", "オレンジ菱形のノ"),
    ("#8b4fc0", "circle", "ハ", "むらさき丸のハ"),
    ("#8b4fc0", "triangle", "ヒ", "むらさき三角のヒ"),
    ("#8b4fc0", "square", "フ", "むらさき四角のフ"),
    ("#8b4fc0", "star", "ヘ", "むらさき星のヘ"),
    ("#8b4fc0", "diamond", "ホ", "むらさき菱形のホ"),
];

fn creature_label(id: i64) -> &'static str {
    CREATURES
        .get(id as usize)
        .map(|c| c.3)
        .unwrap_or("ふめいの生き物")
}

/// 色の明るさから、中央に重ねるカナの文字色を決める（原本 kanaColor）。
fn kana_color(hex: &str) -> &'static str {
    let parse = |s: &str| i64::from_str_radix(s, 16).unwrap_or(0);
    let (r, g, b) = (parse(&hex[1..3]), parse(&hex[3..5]), parse(&hex[5..7]));
    if (0.299 * r as f64 + 0.587 * g as f64 + 0.114 * b as f64) / 255.0 > 0.55 {
        "#333333"
    } else {
        "#ffffff"
    }
}

const STAR_CLIP: &str = "clip-path:polygon(50% 8%, 60% 36.3%, 89.9% 37%, 66.2% 55.3%, 74.7% 84%, 50% 67%, 25.3% 84%, 33.8% 55.3%, 10.1% 37%, 40% 36.3%)";

/// 生き物の図形バッジ（色×形の図形＋中央に頭文字カナ）。原本は SVG、本移植は CSS 図形。
fn creature_badge(id: i64, size: i64) -> Option<Element> {
    let c = CREATURES.get(id as usize)?;
    let (color, shape, kana, label) = *c;
    let wrap = els(
        "div",
        "",
        &format!(
            "position:relative;width:{}px;height:{}px;display:grid;place-items:center;flex:none",
            size, size
        ),
    );
    wrap.set_attribute("role", "img").ok();
    wrap.set_attribute("aria-label", label).ok();
    let shape_style = match shape {
        "circle" => "border-radius:50%".to_string(),
        "triangle" => "clip-path:polygon(50% 12%, 88% 80%, 12% 80%)".to_string(),
        "square" => format!("border-radius:{}px", (size * 8) / 100),
        "star" => STAR_CLIP.to_string(),
        _ => "clip-path:polygon(50% 8%, 90% 50%, 50% 92%, 10% 50%)".to_string(),
    };
    let shape_el = els(
        "div",
        "",
        &format!(
            "position:absolute;inset:0;background:{};{}",
            color, shape_style
        ),
    );
    push(&wrap, &shape_el);
    let kana_el = els(
        "span",
        "",
        &format!(
            "position:relative;font-size:{}px;font-weight:800;color:{};line-height:1",
            size * 32 / 100,
            kana_color(color)
        ),
    );
    kana_el.set_text_content(Some(kana));
    push(&wrap, &kana_el);
    Some(wrap)
}

#[derive(Default)]
struct NjState {
    was_mine: bool,
    finish_key: Option<String>,
    shout_clear_key: Option<String>,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
    name_form: Option<Element>,
    name_input: Option<HtmlInputElement>,
    shout_form: Option<Element>,
    shout_input: Option<HtmlInputElement>,
    shout_btn: Option<web_sys::HtmlButtonElement>,
    shout_lock_note: Option<Element>,
    focus_which: Option<u8>, // 1 = 名前入力, 2 = 叫び入力
}

#[derive(Default)]
pub struct NanjaBoard {
    inner: Rc<RefCell<NjState>>,
}

impl GameBoard for NanjaBoard {
    fn tick(&mut self, _area: &Element, _view: &Value, _room: &RoomHandle) {
        // フェーズ締切のカウントダウン表示のため、保持したビューで描き直す。
        // 入力フォームは保持ノードを付け直すので内容は消えない。
        render_inner(&self.inner);
    }

    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        {
            let mut st = self.inner.borrow_mut();
            st.area = Some(area.clone());
            st.view = Some(view.clone());
            st.room = Some(room.clone());
        }
        render_inner(&self.inner);
    }
}

fn i64_of(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}

fn bool_of(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()) == Some(true)
}

fn on_event<E, F>(target: &E, name: &str, f: F)
where
    E: AsRef<web_sys::EventTarget>,
    F: FnMut(Event) + 'static,
{
    let closure = Closure::wrap(Box::new(f) as Box<dyn FnMut(Event)>);
    target
        .as_ref()
        .add_event_listener_with_callback(name, closure.as_ref().unchecked_ref())
        .ok();
    closure.forget();
}

/// state.players から名前を引く（原本 nameOf: null は「—」）。
fn name_of(state: &Value, seat: Option<i64>) -> String {
    let Some(seat) = seat else {
        return "—".to_string();
    };
    if let Some(players) = state.get("players").and_then(|v| v.as_array()) {
        for p in players {
            if i64_of(p, "seat") == seat {
                if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                    return name.to_string();
                }
            }
        }
    }
    format!("プレイヤー{}", seat + 1)
}

fn event_text(state: &Value, ev: &Value) -> String {
    let seat = ev.get("seat").and_then(|v| v.as_i64());
    match ev.get("type").and_then(|v| v.as_str()).unwrap_or("") {
        "flip" => format!("{} がカードをめくりました。", name_of(state, seat)),
        "named" => format!(
            "{} が {} に「{}」と名付けました{}。",
            name_of(state, seat),
            creature_label(i64_of(ev, "creature")),
            ev.get("name").and_then(|v| v.as_str()).unwrap_or(""),
            if bool_of(ev, "auto") {
                "（時間切れの自動名）"
            } else {
                ""
            }
        ),
        "won" => format!(
            "{} が「{}」と叫んで正解！ 山の {} 枚をゲット。",
            name_of(state, seat),
            ev.get("name").and_then(|v| v.as_str()).unwrap_or(""),
            i64_of(ev, "count")
        ),
        "wrong" => format!(
            "{} の叫びはハズレ。この山ではもう叫べません。",
            name_of(state, seat)
        ),
        "dead" => "全員ハズレで、この山は流れました。".to_string(),
        "left" => format!("{} が退出しました。", name_of(state, seat)),
        _ => String::new(),
    }
}

fn submit_name(st: &Rc<RefCell<NjState>>, which: u8) {
    let (room, value) = {
        let s = st.borrow();
        let input = if which == 1 {
            s.name_input.as_ref()
        } else {
            s.shout_input.as_ref()
        };
        (
            s.room.clone(),
            input
                .map(|i| i.value().trim().to_string())
                .unwrap_or_default(),
        )
    };
    if value.is_empty() {
        return;
    }
    let Some(room) = room else { return };
    if which == 1 {
        play_se("click");
        room.move_action(json!({ "type": "name", "name": value }));
    } else {
        play_se("play");
        room.move_action(json!({ "type": "shout", "name": value }));
    }
    let s = st.borrow();
    let input = if which == 1 {
        s.name_input.as_ref()
    } else {
        s.shout_input.as_ref()
    };
    if let Some(input) = input {
        input.set_value("");
    }
}

const INPUT_STYLE: &str = "min-height:44px;padding:0 12px;border-radius:8px;border:1px solid var(--line);font-size:16px;min-width:220px";

/// 名前付けフォーム（保持ノード）。初回だけ作る。
fn ensure_name_form(st: &Rc<RefCell<NjState>>) -> Element {
    if let Some(form) = st.borrow().name_form.clone() {
        return form;
    }
    let form = els(
        "form",
        "",
        "display:flex;gap:8px;justify-content:center;flex-wrap:wrap;margin:10px 0",
    );
    let input = text_input("", "名前（12文字まで）");
    set_style(&input, INPUT_STYLE);
    input.set_attribute("aria-label", "生き物の名前").ok();
    input.set_max_length(24);
    let button = btn("classic-btn", "名前をつける");
    set_style(&button, "font-weight:700");
    button.set_type("submit");
    {
        let st2 = st.clone();
        on_event(&input, "focus", move |_| {
            st2.borrow_mut().focus_which = Some(1);
        });
    }
    {
        let st2 = st.clone();
        on_event(&input, "blur", move |_| {
            let mut s = st2.borrow_mut();
            if s.focus_which == Some(1) {
                s.focus_which = None;
            }
        });
    }
    {
        let st2 = st.clone();
        on_event(&form, "submit", move |ev| {
            ev.prevent_default();
            submit_name(&st2, 1);
        });
    }
    push(&form, &input);
    push(&form, &button);
    let mut s = st.borrow_mut();
    s.name_input = Some(input);
    s.name_form = Some(form.clone());
    form
}

/// 叫びフォーム（保持ノード）。初回だけ作る。送信ボタンとロック文も
/// 保持ノードとして作り、render 側では無効化と付け外しだけを行う。
fn ensure_shout_form(st: &Rc<RefCell<NjState>>) -> Element {
    if let Some(form) = st.borrow().shout_form.clone() {
        return form;
    }
    let form = els(
        "form",
        "",
        "display:flex;gap:8px;justify-content:center;flex-wrap:wrap;margin:10px 0",
    );
    let input = text_input("", "名前を入力して叫ぶ！");
    set_style(&input, INPUT_STYLE);
    input.set_attribute("aria-label", "叫ぶ名前").ok();
    {
        let st2 = st.clone();
        on_event(&input, "focus", move |_| {
            st2.borrow_mut().focus_which = Some(2);
        });
    }
    {
        let st2 = st.clone();
        on_event(&input, "blur", move |_| {
            let mut s = st2.borrow_mut();
            if s.focus_which == Some(2) {
                s.focus_which = None;
            }
        });
    }
    {
        let st2 = st.clone();
        on_event(&form, "submit", move |ev| {
            ev.prevent_default();
            submit_name(&st2, 2);
        });
    }
    push(&form, &input);
    let button = btn("classic-btn", "叫ぶ！");
    set_style(&button, "font-weight:700");
    button.set_type("submit");
    push(&form, &button);
    let note = elt(
        "p",
        "og-muted",
        "あなたはこの山ではハズレ済みです。次の山をお待ちください。",
    );
    set_style(&note, "width:100%;text-align:center;margin:0");
    let mut s = st.borrow_mut();
    s.shout_input = Some(input);
    s.shout_btn = Some(button);
    s.shout_lock_note = Some(note);
    s.shout_form = Some(form.clone());
    form
}

fn render_inner(st: &Rc<RefCell<NjState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-muted", "盤面を待っています…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let phase = state.get("phase").and_then(|v| v.as_str()).unwrap_or("");
    let finished = bool_of(&state, "finished");
    let current = i64_of(&state, "current");
    let naming_seat = state.get("namingSeat").and_then(|v| v.as_i64());
    let pile_count = i64_of(&state, "pileCount");
    let code = view
        .get("code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    // 叫び入力は山が変わる/フェーズが変わったら消す（原本の useEffect）。
    {
        let key = format!("{}:{}", pile_count, phase);
        let mut s = st.borrow_mut();
        if s.shout_clear_key.as_deref() != Some(key.as_str()) {
            s.shout_clear_key = Some(key);
            if let Some(input) = &s.shout_input {
                input.set_value("");
            }
        }
    }

    let is_my_action = !finished
        && ((phase == "flip" && current == seat_me)
            || (phase == "naming" && naming_seat == Some(seat_me)));

    // --- SE のタイミング（原本の useEffect 群） ---
    {
        let mut s = st.borrow_mut();
        if !finished {
            if is_my_action && !s.was_mine {
                play_se("turn");
            }
            s.was_mine = is_my_action;
        }
        if finished && s.finish_key.as_deref() != Some(code.as_str()) {
            s.finish_key = Some(code.clone());
            let winner = state
                .get("winners")
                .and_then(|v| v.as_array())
                .map(|ws| ws.iter().any(|w| w.as_i64() == Some(seat_me)))
                .unwrap_or(false);
            play_se(if winner { "win" } else { "click" });
        }
    }

    let root = elc("div", "og-board-wrap");

    // バナー
    let banner_text = if finished {
        let winners = state
            .get("winners")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let names: Vec<String> = winners
            .iter()
            .map(|w| name_of(&state, w.as_i64()))
            .collect();
        format!(
            "結果: {} の勝ち",
            if names.is_empty() {
                "—".to_string()
            } else {
                names.join("・")
            }
        )
    } else if phase == "flip" {
        if current == seat_me {
            "あなたの番です。カードをめくってください。".to_string()
        } else {
            format!("{} の番です。", name_of(&state, Some(current)))
        }
    } else if phase == "naming" {
        if naming_seat == Some(seat_me) {
            "初めての生き物！ 名前を付けてください。".to_string()
        } else {
            format!("{} が名前を考え中…", name_of(&state, naming_seat))
        }
    } else {
        "名前のある生き物が出た！ 名前を叫んだ人が山をもらえます。".to_string()
    };
    let banner = els(
        "div",
        &format!(
            "og-turn-banner{}{}",
            if finished {
                " juice-slide"
            } else {
                " og-turn-mine"
            },
            if is_my_action { " juice-pulse" } else { "" }
        ),
        "",
    );
    banner.set_attribute("role", "status").ok();
    banner.set_text_content(Some(&banner_text));
    push(&root, &banner);

    // スコア行
    let score_row = elc("div", "og-score-row");
    let left_seats: Vec<i64> = state
        .get("leftSeats")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    let captured: Vec<i64> = state
        .get("captured")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_default();
    if let Some(players) = state.get("players").and_then(|v| v.as_array()) {
        for p in players {
            let seat = i64_of(p, "seat");
            let mut label = p
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("?")
                .to_string();
            if seat == seat_me {
                label.push_str("（あなた）");
            }
            if left_seats.contains(&seat) {
                label.push_str("（退出）");
            }
            label.push_str(&format!(
                " ・ {} 枚",
                captured.get(seat as usize).copied().unwrap_or(0)
            ));
            if !finished && phase == "flip" && current == seat {
                label.push_str(" ・ 手番");
            }
            push(&score_row, &elt("span", "og-score", &label));
        }
    }
    push(&root, &score_row);

    // 2D 盤面（場の山＋山札）
    let top = state.get("top").and_then(|v| v.as_i64());
    let board = els(
        "div",
        "",
        "display:flex;gap:24px;justify-content:center;align-items:center;margin:10px 0;flex-wrap:wrap",
    );
    {
        let cell = els("div", "", "text-align:center");
        let card = els(
            "div",
            if top.is_some() { "juice-flip" } else { "" },
            "display:grid;place-items:center;width:120px;height:120px;border-radius:16px;border:3px solid #c9b489;background:#fffdf6;font-size:56px;line-height:1",
        );
        card.set_attribute("role", "img").ok();
        card.set_attribute(
            "aria-label",
            &match top {
                Some(t) => format!("場の山の一番上 {}", creature_label(t)),
                None => "場の山は空です".to_string(),
            },
        )
        .ok();
        match top.and_then(|t| creature_badge(t, 104)) {
            Some(badge) => push(&card, &badge),
            None => card.set_text_content(Some("・")),
        }
        push(&cell, &card);
        let cap = els("p", "og-muted", "margin:4px 0 0;font-size:12px");
        cap.set_text_content(Some(&format!("場の山 {} 枚", pile_count)));
        push(&cell, &cap);
        push(&board, &cell);
    }
    {
        let cell = els("div", "", "text-align:center");
        let deck = els(
            "div",
            "",
            "display:grid;place-items:center;width:84px;height:120px;border-radius:12px;border:2px solid #8a7a55;background:repeating-linear-gradient(45deg,#f3ead8,#f3ead8 6px,#e9dcbf 6px,#e9dcbf 12px);font-size:30px",
        );
        deck.set_attribute("role", "img").ok();
        deck.set_attribute(
            "aria-label",
            &format!("山札 残り {} 枚", i64_of(&state, "deckCount")),
        )
        .ok();
        let star = els(
            "div",
            "",
            &format!("width:36px;height:36px;background:#8a7a55;{}", STAR_CLIP),
        );
        star.set_attribute("aria-hidden", "true").ok();
        push(&deck, &star);
        push(&cell, &deck);
        let cap = els("p", "og-muted", "margin:4px 0 0;font-size:12px");
        cap.set_text_content(Some(&format!(
            "山札 残り {} 枚",
            i64_of(&state, "deckCount")
        )));
        push(&cell, &cap);
        push(&board, &cell);
    }
    push(&root, &board);

    // 場の山の履歴（直近8枚）
    let pile: Vec<i64> = state
        .get("pile")
        .and_then(|v| v.as_array())
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    if pile_count > 1 {
        let hist = els(
            "div",
            "",
            "display:flex;justify-content:center;gap:4px;margin:2px 0;flex-wrap:wrap",
        );
        hist.set_attribute("role", "img").ok();
        hist.set_attribute("aria-label", "場の山の履歴").ok();
        for c in pile.iter().rev().take(8).rev() {
            if let Some(badge) = creature_badge(*c, 26) {
                push(&hist, &badge);
            }
        }
        push(&root, &hist);
    }

    // 直近イベント
    if let Some(ev) = state.get("lastEvent").filter(|v| !v.is_null()) {
        let text = event_text(&state, ev);
        if !text.is_empty() {
            let p = els("p", "og-muted juice-pop", "text-align:center");
            p.set_attribute("role", "status").ok();
            p.set_text_content(Some(&text));
            push(&root, &p);
        }
    }

    let phase_left = state
        .get("phaseEndsAt")
        .and_then(|v| v.as_f64())
        .map(|d| ((d - now_ms()) / 1000.0).ceil().max(0.0) as i64);
    let naming_left = state
        .get("namingEndsAt")
        .and_then(|v| v.as_f64())
        .map(|d| ((d - now_ms()) / 1000.0).ceil().max(0.0) as i64);

    if !finished && phase == "flip" {
        if let Some(sec) = phase_left {
            push(
                &root,
                &elt(
                    "p",
                    "og-muted",
                    &format!("あと {} 秒で、自動的にカードがめくられます。", sec),
                ),
            );
            if let Some(last) = root.last_element_child() {
                set_style(&last, "text-align:center;font-size:13px");
            }
        }
    }
    if !finished && phase == "shout" {
        if let Some(sec) = phase_left {
            let p = elt(
                "p",
                "og-muted",
                &format!("あと {} 秒で、この山は流れます。", sec),
            );
            set_style(&p, "text-align:center;font-size:13px");
            push(&root, &p);
        }
    }

    // めくるボタン
    if !finished && phase == "flip" && current == seat_me {
        let wrap = els(
            "div",
            "",
            "display:flex;justify-content:center;margin:10px 0",
        );
        let button = btn("classic-btn", "カードをめくる");
        set_style(&button, "min-width:200px;font-weight:700");
        let room2 = room.clone();
        on_click(&button, move || {
            play_se("play");
            room2.move_action(json!({ "type": "flip" }));
        });
        push(&wrap, &button);
        push(&root, &wrap);
    }

    // 名前付けフォーム / 他人の命名待ち
    if !finished && phase == "naming" && naming_seat == Some(seat_me) {
        let form = ensure_name_form(st);
        // 送信ボタンの文言に残り秒数を入れる（原本どおり）。
        if let Some(btn_el) = form.query_selector("button").ok().flatten() {
            btn_el.set_text_content(Some(&match naming_left {
                Some(sec) => format!("名前をつける（あと {} 秒）", sec),
                None => "名前をつける".to_string(),
            }));
        }
        push(&root, &form);
    }
    if !finished && phase == "naming" && naming_seat != Some(seat_me) {
        let p = elt(
            "p",
            "og-muted",
            &format!(
                "命名の制限時間: あと {} 秒（過ぎると自動で名前が付きます）",
                naming_left
                    .map(|s| s.to_string())
                    .unwrap_or_else(|| "—".to_string())
            ),
        );
        set_style(&p, "text-align:center");
        push(&root, &p);
    }

    // 叫びフォーム
    if !finished && phase == "shout" {
        let form = ensure_shout_form(st);
        let my_locked = state
            .get("shoutLocked")
            .and_then(|v| v.as_array())
            .and_then(|a| a.get(seat_me as usize))
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        {
            let s = st.borrow();
            if let Some(input) = &s.shout_input {
                input.set_disabled(my_locked);
            }
            if let Some(b) = &s.shout_btn {
                b.set_disabled(my_locked);
            }
            // ロック文は保持ノードへ付け外しする（再描画で増殖させない）。
            if let (Some(form_el), Some(note)) = (&s.shout_form, &s.shout_lock_note) {
                if my_locked {
                    push(form_el, note);
                } else {
                    note.remove();
                }
            }
        }
        push(&root, &form);
    }

    // 結果
    if finished {
        if let Some(rows) = state.get("standings").and_then(|v| v.as_array()) {
            let wrap = els("div", "juice-slide", "max-width:420px;margin:10px auto");
            for s in rows {
                let rank = i64_of(s, "rank");
                let row = els(
                    "div",
                    "",
                    &format!(
                        "display:flex;justify-content:space-between;padding:6px 10px;border-top:1px solid var(--line);font-weight:{}",
                        if rank == 1 { 800 } else { 400 }
                    ),
                );
                let seat = i64_of(s, "seat");
                let left = el("span");
                left.set_text_content(Some(&format!(
                    "{} 位 ・ {}{}{}",
                    rank,
                    s.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
                    if seat == seat_me {
                        "（あなた）"
                    } else {
                        ""
                    },
                    if bool_of(s, "left") {
                        "（退出）"
                    } else {
                        ""
                    }
                )));
                push(&row, &left);
                let right = el("span");
                right.set_text_content(Some(&format!("{} 枚", i64_of(s, "captured"))));
                push(&row, &right);
                push(&wrap, &row);
            }
            push(&root, &wrap);
        }
    }

    // 生き物の一覧
    {
        let wrap = els("div", "", "max-width:560px;margin:12px auto 0");
        let head = elt(
            "p",
            "og-muted",
            "生き物の一覧（名前は覚えるのが勝負なので、対局中は伏せられます）",
        );
        set_style(&head, "font-size:13px;margin:0 0 6px");
        push(&wrap, &head);
        let grid = els(
            "div",
            "",
            "display:grid;grid-template-columns:repeat(auto-fill, minmax(150px, 1fr));gap:6px",
        );
        let named: Vec<bool> = state
            .get("named")
            .and_then(|v| v.as_array())
            .map(|a| a.iter().map(|v| v.as_bool().unwrap_or(false)).collect())
            .unwrap_or_default();
        let names = state
            .get("names")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let named_by = state
            .get("namedBy")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        for (id, _) in CREATURES.iter().enumerate() {
            let is_named = named.get(id).copied().unwrap_or(false);
            let revealed = if finished {
                names
                    .get(id)
                    .and_then(|v| v.as_str())
                    .map(|s| s.to_string())
            } else {
                None
            };
            let cell = els(
                "div",
                "",
                &format!(
                    "display:flex;align-items:center;gap:8px;padding:6px 8px;border:1px solid var(--line);border-radius:8px;background:{};opacity:{}",
                    if is_named { "#fffdf6" } else { "transparent" },
                    if is_named { "1" } else { "0.55" }
                ),
            );
            if let Some(badge) = creature_badge(id as i64, 38) {
                push(&cell, &badge);
            }
            let span = els("span", "", "font-size:13px");
            let by_label = format!(
                "名付け: {}",
                name_of(&state, named_by.get(id).and_then(|v| v.as_i64()))
            );
            if let Some(name) = revealed {
                let strong = el("strong");
                strong.set_text_content(Some(&name));
                push(&span, &strong);
                push(&span, &el("br"));
                let sub = els("span", "og-muted", "font-size:11px");
                sub.set_text_content(Some(&by_label));
                push(&span, &sub);
            } else if is_named {
                let named_node = crate::util::document().create_text_node("命名済み");
                span.append_child(named_node.as_ref()).ok();
                push(&span, &el("br"));
                let sub = els("span", "og-muted", "font-size:11px");
                sub.set_text_content(Some(&by_label));
                push(&span, &sub);
            } else {
                span.set_text_content(Some(creature_label(id as i64)));
            }
            push(&cell, &span);
            push(&grid, &cell);
        }
        push(&wrap, &grid);
        push(&root, &wrap);
    }

    let footer = elt(
        "p",
        "og-muted",
        "初めて出た生き物には、めくった人が名前を付けます。名前のある生き物が再び出たら、名前を最初に正しく叫んだ人が場の山を全部もらえます。ハズレたらその山では叫べません。名前は対局中は一覧に表示されません。終了時に全ての名前が公開されます。",
    );
    set_style(&footer, "text-align:center;font-size:13px");
    push(&root, &footer);

    push(&area, &root);

    // フォーカスの復元
    let s = st.borrow();
    let target = match s.focus_which {
        Some(1) => s.name_input.as_ref(),
        Some(2) => s.shout_input.as_ref(),
        _ => None,
    };
    if let Some(input) = target {
        if !input.disabled() {
            let html: Element = input.clone().into();
            if let Ok(html) = html.dyn_into::<HtmlElement>() {
                html.focus().ok();
            }
            let len = input.value().encode_utf16().count() as u32;
            input.set_selection_range(len, len).ok();
        }
    }
}
