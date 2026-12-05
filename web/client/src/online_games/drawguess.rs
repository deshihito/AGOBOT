//! お絵かき当ての盤面（原本: web/app/games/drawguess/DrawGuessClient.tsx）。
//!
//! view.state の契約（サーバー側 view_for）:
//!   choosing: 描き手にだけ wordOptions が渡る（3択）
//!   drawing: 描き手にだけ word、回答側には wordLength だけ。strokes / feed は全員共通
//!   reveal: word が全員に開示される
//!   finished: standings が付く
//! 座標は 0〜1000 に正規化して送る（canvas 内部解像度 1000x750、表示は 4:3）。
//! 描画は { type: "stroke", color, width, points }、回答は { type: "guess", text }、
//! お題選択は { type: "choose", index }、全消しは { type: "clear" }。
//! 原本に 3D シーンは無く、canvas 2D が本体。
//!
//! 実装上の工夫:
//! - canvas 要素と回答入力欄は再描画で作り直さず同じ DOM ノードを保持する
//!   （描画中のストロークと入力途中のテキストがサーバー更新で消えないように）。
//! - ポインター操作は web-sys の PointerEvent feature が Cargo.toml に無いため
//!   MouseEvent で代替している（タッチはブラウザのマウス互換イベント頼み。要確認）。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, HtmlInputElement, MouseEvent};

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, set_style, text_input};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// サーバー側モジュール（DG_COLORS / DG_WIDTHS）と一致させること。
const DG_COLORS: [&str; 8] = [
    "#111827", "#ef4444", "#f97316", "#eab308", "#22c55e", "#3b82f6", "#a855f7", "#ffffff",
];
const DG_WIDTHS: [i64; 3] = [6, 14, 28];
const DG_MAX_POINTS: usize = 200;
const DG_MAX_STROKES: usize = 300;
const DG_MAX_TOTAL_POINTS: usize = 20000;
const CANVAS_H_RATIO: f64 = 0.75; // 内部解像度 1000x750

struct DgState {
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
    color: String,
    width: i64,
    drawing: Option<Vec<(i64, i64)>>,
    canvas: Option<HtmlCanvasElement>,
    guess_input: Option<HtmlInputElement>,
    timer_el: Option<Element>,
    finish_key: Option<String>,
    prev_key: Option<String>,
    prev_correct: Option<bool>,
}

impl Default for DgState {
    fn default() -> Self {
        Self {
            area: None,
            view: None,
            room: None,
            color: DG_COLORS[0].to_string(),
            width: DG_WIDTHS[1],
            drawing: None,
            canvas: None,
            guess_input: None,
            timer_el: None,
            finish_key: None,
            prev_key: None,
            prev_correct: None,
        }
    }
}

#[derive(Default)]
pub struct DrawGuessBoard {
    inner: Rc<RefCell<DgState>>,
}

impl GameBoard for DrawGuessBoard {
    fn tick(&mut self, _area: &Element, view: &Value, _room: &RoomHandle) {
        // 残り時間表示だけを更新する（盤面を作り直すと描画中ストロークが消える）。
        let st = self.inner.borrow();
        if let (Some(timer), Some(state)) = (st.timer_el.clone(), state(view)) {
            if let Some(ends) = state.get("phaseEndsAt").and_then(|v| v.as_f64()) {
                let sec = ((ends - now_ms()) / 1000.0).ceil().max(0.0) as i64;
                timer.set_text_content(Some(&format!("残り {sec} 秒")));
            }
        }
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

fn gi(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}
fn gb(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}
fn gs<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}
fn arr(v: &Value, key: &str) -> Vec<Value> {
    v.get(key)
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default()
}

/// 現在のビューから描画可否を判定する（イベントハンドラ用）。
fn draw_flags(st: &Rc<RefCell<DgState>>) -> (bool, bool, usize) {
    let st = st.borrow();
    let Some(view) = &st.view else {
        return (false, false, 0);
    };
    let Some(state) = state(view) else {
        return (false, false, 0);
    };
    let you = state.get("you").cloned().unwrap_or(Value::Null);
    let strokes = arr(state, "strokes");
    let can = gs(state, "phase") == "drawing" && gb(&you, "isDrawer") && !gb(&you, "left");
    (can, strokes.len() >= DG_MAX_STROKES, strokes.len())
}

fn render_inner(st: &Rc<RefCell<DgState>>) {
    let (area, view, room) = {
        let s = st.borrow();
        match (s.area.clone(), s.view.clone(), s.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state_v) = state(&view) else {
        push(&area, &elt("p", "og-muted", "部屋の準備を待っています…"));
        return;
    };
    let state_v = state_v.clone();
    let seat_me = my_seat(&view);
    let phase = gs(&state_v, "phase").to_string();
    let you = state_v.get("you").cloned().unwrap_or(Value::Null);
    let players = arr(&state_v, "players");
    let name_of = |seat: i64| -> String {
        players
            .iter()
            .find(|p| gi(p, "seat") == seat)
            .map(|p| gs(p, "name").to_string())
            .unwrap_or_else(|| "?".to_string())
    };

    // --- SE（原本の useEffect 群） ---
    {
        let mut s = st.borrow_mut();
        if phase == "finished" {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if s.finish_key.as_deref() != Some(code.as_str()) {
                s.finish_key = Some(code);
                let my_rank = arr(&state_v, "standings")
                    .iter()
                    .find(|row| gi(row, "seat") == seat_me)
                    .map(|row| gi(row, "rank"));
                play_se(if my_rank == Some(1) { "win" } else { "click" });
            }
        }
        let key = format!(
            "{}:{}:{}:{}",
            view.get("code").and_then(|v| v.as_str()).unwrap_or(""),
            gi(&state_v, "roundIndex"),
            phase,
            state_v
                .get("drawerSeat")
                .and_then(|v| v.as_i64())
                .map(|n| n.to_string())
                .unwrap_or_default()
        );
        let prev = s.prev_key.take();
        if prev.is_some()
            && prev.as_deref() != Some(key.as_str())
            && gb(&you, "isDrawer")
            && (phase == "choosing" || phase == "drawing")
        {
            play_se("turn");
        }
        s.prev_key = Some(key);
        let correct = gb(&you, "correct");
        if s.prev_correct == Some(false) && correct {
            play_se("coin");
        }
        s.prev_correct = Some(correct);
    }

    let strokes = arr(&state_v, "strokes");
    let at_stroke_limit = strokes.len() >= DG_MAX_STROKES;
    let can_draw = phase == "drawing" && gb(&you, "isDrawer") && !gb(&you, "left");
    let _can_guess =
        phase == "drawing" && !gb(&you, "isDrawer") && !gb(&you, "left") && !gb(&you, "correct");
    let drawer_seat = state_v.get("drawerSeat").and_then(|v| v.as_i64());
    let drawer = drawer_seat.and_then(|ds| players.iter().find(|p| gi(p, "seat") == ds).cloned());

    let root = els("div", "", "max-width:720px;margin:0 auto");

    // スコア行
    let score_row = elc("div", "og-score-row");
    score_row.set_attribute("role", "status").ok();
    for p in &players {
        let seat = gi(p, "seat");
        let mut label = String::new();
        if gb(p, "isDrawer") {
            label.push_str("（描き手）");
        }
        label.push_str(gs(p, "name"));
        if seat == seat_me {
            label.push_str("（あなた）");
        }
        if gb(p, "left") {
            label.push_str("（退出）");
        }
        label.push_str(&format!(" ・ {}点", gi(p, "score")));
        if phase == "drawing" && gb(p, "correct") {
            label.push_str(" ・ 正解済み");
        }
        push(&score_row, &elt("span", "og-score", &label));
    }
    push(&root, &score_row);

    // 描き手表示と残り時間
    if phase != "finished" {
        let head = els(
            "div",
            "",
            "display:flex;justify-content:space-between;align-items:baseline;gap:12px;flex-wrap:wrap;margin-top:8px",
        );
        let mut label = format!(
            "{} 人目の描き手 / {} 人",
            gi(&state_v, "roundIndex") + 1,
            gi(&state_v, "totalRounds")
        );
        if let Some(d) = &drawer {
            label.push_str(&format!(
                " ・ {}{} が描きます",
                gs(d, "name"),
                if gi(d, "seat") == seat_me {
                    "（あなた）"
                } else {
                    ""
                }
            ));
        }
        let p = els("p", "", "margin:0;font-weight:800");
        p.set_text_content(Some(&label));
        push(&head, &p);
        if let Some(ends) = state_v.get("phaseEndsAt").and_then(|v| v.as_f64()) {
            let sec = ((ends - now_ms()) / 1000.0).ceil().max(0.0) as i64;
            let timer = els(
                "span",
                "",
                "font-weight:800;font-variant-numeric:tabular-nums",
            );
            timer.set_text_content(Some(&format!("残り {sec} 秒")));
            st.borrow_mut().timer_el = Some(timer.clone());
            push(&head, &timer);
        } else {
            st.borrow_mut().timer_el = None;
        }
        push(&root, &head);
    }

    // お題選択
    if phase == "choosing" {
        if gb(&you, "isDrawer") {
            if let Some(options) = state_v.get("wordOptions").and_then(|v| v.as_array()) {
                let wrap = els("div", "juice-pop", "margin-top:16px");
                push(&wrap, &elt("p", "", "描くお題を選んでください"));
                if let Some(first) = wrap.first_element_child() {
                    set_style(&first, "font-weight:800;margin:0 0 10px");
                }
                let row = els("div", "", "display:flex;gap:10px;flex-wrap:wrap");
                for (i, word) in options.iter().enumerate() {
                    let opt = els(
                        "div",
                        "",
                        "min-height:52px;padding:12px 22px;font-size:18px;font-weight:800;border-radius:12px;border:2px solid #d8c9a3;background:#fffdf6;cursor:pointer;touch-action:manipulation",
                    );
                    opt.set_text_content(Some(word.as_str().unwrap_or("")));
                    let room2 = room.clone();
                    on_click(&opt, move || {
                        play_se("play");
                        room2.move_action(json!({ "type": "choose", "index": i }));
                    });
                    push(&row, &opt);
                }
                push(&wrap, &row);
                push(&root, &wrap);
            }
        } else {
            let msg = match &drawer {
                Some(d) => format!("{} さんがお題を選んでいます…", gs(d, "name")),
                None => "お題の選択を待っています…".to_string(),
            };
            let banner = els("p", "og-turn-banner", "margin-top:16px");
            banner.set_attribute("role", "status").ok();
            banner.set_text_content(Some(&msg));
            push(&root, &banner);
        }
    }

    if phase == "drawing" || phase == "reveal" {
        // お題表示
        if phase == "drawing" && gb(&you, "isDrawer") {
            if let Some(word) = state_v.get("word").and_then(|v| v.as_str()) {
                let p = els("p", "", "margin:14px 0 8px;font-weight:800;font-size:18px");
                p.set_attribute("role", "status").ok();
                let t1 = el("span");
                t1.set_text_content(Some("お題: "));
                push(&p, &t1);
                let w = els("span", "", "color:#b3543f");
                w.set_text_content(Some(word));
                push(&p, &w);
                let note = els("span", "og-muted", "font-weight:400;font-size:14px");
                note.set_text_content(Some(" （あなただけに見えています）"));
                push(&p, &note);
                push(&root, &p);
            }
        }
        if phase == "drawing" && !gb(&you, "isDrawer") {
            let wl = state_v
                .get("wordLength")
                .and_then(|v| v.as_i64())
                .map(|n| n.to_string())
                .unwrap_or_else(|| "？".to_string());
            let p = els("p", "", "margin:14px 0 8px;font-weight:800;font-size:18px");
            p.set_attribute("role", "status").ok();
            p.set_text_content(Some(&format!(
                "お題は {wl} 文字{}",
                if gb(&you, "correct") {
                    " ・ あなたは正解済みです"
                } else {
                    ""
                }
            )));
            push(&root, &p);
        }

        // canvas（同じノードを保持し、リスナーは初回だけ付ける）
        let canvas = ensure_canvas(st, &room);
        set_style(
            &canvas,
            &format!(
                "width:100%;aspect-ratio:4 / 3;background:#ffffff;border:2px solid #d8c9a3;border-radius:12px;touch-action:{};cursor:{};display:block",
                if can_draw { "none" } else { "auto" },
                if can_draw { "crosshair" } else { "default" }
            ),
        );
        push(&root, &canvas);

        if can_draw && at_stroke_limit {
            push(
                &root,
                &elt(
                    "p",
                    "og-muted",
                    &format!(
                        "ストローク数が上限（{}本）に達しました。「全部消す」で描き直せます。",
                        DG_MAX_STROKES
                    ),
                ),
            );
            if let Some(last) = root.last_element_child() {
                set_style(&last, "margin:10px 0 0");
            }
        }

        // 描画ツール
        if can_draw {
            let tools = els(
                "div",
                "",
                "display:flex;gap:12px;align-items:center;flex-wrap:wrap;margin-top:10px",
            );
            let colors = els("div", "", "display:flex;gap:6px");
            colors.set_attribute("role", "group").ok();
            colors.set_attribute("aria-label", "色").ok();
            let cur_color = st.borrow().color.clone();
            for c in DG_COLORS {
                let selected = cur_color == c;
                let swatch = els(
                    "div",
                    "",
                    &format!(
                        "width:40px;height:40px;border-radius:50%;background:{};border:{};cursor:pointer;touch-action:manipulation",
                        c,
                        if selected { "3px solid #111827" } else { "2px solid #d1d5db" }
                    ),
                );
                swatch.set_attribute("aria-label", &format!("色 {c}")).ok();
                swatch
                    .set_attribute("aria-pressed", if selected { "true" } else { "false" })
                    .ok();
                let st2 = st.clone();
                let c_owned = c.to_string();
                on_click(&swatch, move || {
                    st2.borrow_mut().color = c_owned.clone();
                    render_inner(&st2);
                });
                push(&colors, &swatch);
            }
            push(&tools, &colors);
            let widths = els("div", "", "display:flex;gap:6px");
            widths.set_attribute("role", "group").ok();
            widths.set_attribute("aria-label", "太さ").ok();
            let cur_width = st.borrow().width;
            for (idx, w) in DG_WIDTHS.iter().enumerate() {
                let selected = cur_width == *w;
                let label = ["細", "中", "太"][idx];
                let chip = els(
                    "div",
                    "",
                    &format!(
                        "min-width:44px;height:40px;padding:0 10px;border-radius:999px;border:{};background:#fffdf6;font-weight:700;cursor:pointer;touch-action:manipulation;display:flex;align-items:center;justify-content:center",
                        if selected { "2px solid #111827" } else { "2px solid #d1d5db" }
                    ),
                );
                chip.set_attribute("aria-pressed", if selected { "true" } else { "false" })
                    .ok();
                chip.set_text_content(Some(label));
                let st2 = st.clone();
                let wv = *w;
                on_click(&chip, move || {
                    st2.borrow_mut().width = wv;
                    render_inner(&st2);
                });
                push(&widths, &chip);
            }
            push(&tools, &widths);
            let clear_b = btn("classic-btn", "全部消す");
            let room2 = room.clone();
            on_click(&clear_b, move || {
                room2.move_action(json!({ "type": "clear" }));
            });
            push(&tools, &clear_b);
            push(&root, &tools);
        }

        // 回答フォーム
        if phase == "drawing" && !gb(&you, "isDrawer") {
            if gb(&you, "left") {
                let p = els("p", "og-muted", "text-align:center");
                p.set_text_content(Some("退出したため、この対戦では回答できません。"));
                push(&root, &p);
            } else if gb(&you, "correct") {
                let p = els("p", "og-muted", "text-align:center");
                p.set_text_content(Some(
                    "正解済みです。全員の正解か制限時間でラウンドが終わります。",
                ));
                push(&root, &p);
            } else {
                let form = el("form");
                set_style(&form, "display:flex;gap:8px;margin-top:12px");
                let input = ensure_guess_input(st);
                push(&form, &input);
                let submit = btn("classic-btn", "回答");
                set_style(&submit, "min-height:48px;padding:10px 22px;font-size:16px");
                let st2 = st.clone();
                on_click(&submit, move || submit_guess(&st2));
                push(&form, &submit);
                // Enter 送信（form の submit イベント）
                {
                    let st3 = st.clone();
                    let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
                        e.prevent_default();
                        submit_guess(&st3);
                    })
                        as Box<dyn FnMut(web_sys::Event)>);
                    form.add_event_listener_with_callback(
                        "submit",
                        closure.as_ref().unchecked_ref(),
                    )
                    .ok();
                    closure.forget();
                }
                push(&root, &form);
            }
        }

        // 回答フィード（直近8件）
        let feed = arr(&state_v, "feed");
        if !feed.is_empty() {
            let list = els(
                "ul",
                "",
                "list-style:none;margin:14px 0 0;padding:0;display:grid;gap:6px",
            );
            let start = feed.len().saturating_sub(8);
            let shown = &feed[start..];
            for (idx, entry) in shown.iter().enumerate() {
                let correct = gb(entry, "correct");
                let li = els(
                    "li",
                    if idx + 1 == shown.len() { "juice-pop" } else { "" },
                    &format!(
                        "padding:7px 12px;border-radius:10px;border:1px solid #e5e7eb;background:{}",
                        if correct { "#f0fdf4" } else { "#fffdf6" }
                    ),
                );
                let strong = el("strong");
                strong.set_text_content(Some(&name_of(gi(entry, "seat"))));
                push(&li, &strong);
                let text = el("span");
                text.set_text_content(Some(&format!(
                    ": {}",
                    if correct {
                        "正解！".to_string()
                    } else {
                        gs(entry, "text").to_string()
                    }
                )));
                push(&li, &text);
                push(&list, &li);
            }
            push(&root, &list);
        }

        // reveal の答え合わせ
        if phase == "reveal" {
            let word = state_v.get("word").and_then(|v| v.as_str()).unwrap_or("—");
            let correct_seats = arr(&state_v, "correctSeats");
            let mut msg = format!("お題は「{word}」でした");
            if correct_seats.is_empty() {
                msg.push_str(" ・ 正解者はいませんでした");
            } else {
                let names: Vec<String> = correct_seats
                    .iter()
                    .filter_map(|v| v.as_i64())
                    .map(&name_of)
                    .collect();
                msg.push_str(&format!(" ・ 正解: {}", names.join("、")));
            }
            let banner = els("p", "og-turn-banner juice-slide", "margin-top:14px");
            banner.set_attribute("role", "status").ok();
            banner.set_text_content(Some(&msg));
            push(&root, &banner);
        }
    }

    // 終了
    if phase == "finished" {
        let wrap = els("div", "juice-slide", "text-align:center");
        let my_rank = arr(&state_v, "standings")
            .iter()
            .find(|row| gi(row, "seat") == seat_me)
            .map(|row| gi(row, "rank"));
        let h = els(
            "h2",
            if my_rank == Some(1) {
                "juice-pulse"
            } else {
                ""
            },
            "font-size:24px;margin:10px 0",
        );
        h.set_text_content(Some("結果発表"));
        push(&wrap, &h);
        if let Some(word) = state_v.get("word").and_then(|v| v.as_str()) {
            push(
                &wrap,
                &elt("p", "muted", &format!("最後のお題は「{word}」でした。")),
            );
        }
        let list = els(
            "ul",
            "",
            "list-style:none;margin:0;padding:0;display:grid;gap:8px",
        );
        let mut standings = arr(&state_v, "standings");
        if standings.is_empty() {
            standings = players
                .iter()
                .map(|p| json!({ "seat": gi(p, "seat"), "score": gi(p, "score"), "rank": 0 }))
                .collect();
        }
        standings.sort_by(|a, b| {
            gi(a, "rank")
                .cmp(&gi(b, "rank"))
                .then(gi(b, "score").cmp(&gi(a, "score")))
        });
        for s in &standings {
            let seat = gi(s, "seat");
            let Some(p) = players.iter().find(|x| gi(x, "seat") == seat) else {
                continue;
            };
            let rank = gi(s, "rank");
            let li = els(
                "li",
                "",
                &format!(
                    "display:flex;justify-content:space-between;padding:12px 16px;border-radius:12px;border:{};background:{};{}",
                    if rank == 1 { "2px solid #d9a41c" } else { "1px solid #e5e7eb" },
                    if rank == 1 { "#fff3c4" } else { "#fffdf6" },
                    if seat == seat_me { "font-weight:800" } else { "" }
                ),
            );
            let mut name = format!("{}位 {}", rank, gs(p, "name"));
            if seat == seat_me {
                name.push_str("（あなた）");
            }
            if gb(p, "left") {
                name.push_str("（退出）");
            }
            push(&li, &elt("span", "", &name));
            let sc = el("strong");
            sc.set_text_content(Some(&format!("{}点", gi(s, "score"))));
            push(&li, &sc);
            push(&list, &li);
        }
        push(&wrap, &list);
        push(
            &wrap,
            &elt(
                "p",
                "og-muted",
                "全員が1回ずつ描き終わりました。再戦は下のボタンからどうぞ。",
            ),
        );
        push(&root, &wrap);
    }

    push(&area, &root);

    // canvas の再描画（確定ストローク＋描画中ストローク）
    redraw_canvas(st);
}

/// canvas ノードを用意する（初回だけ生成し、リスナーを付ける）。
fn ensure_canvas(st: &Rc<RefCell<DgState>>, _room: &RoomHandle) -> Element {
    let existing = st.borrow().canvas.clone();
    if let Some(canvas) = existing {
        return canvas.into();
    }
    let canvas = el("canvas")
        .dyn_into::<HtmlCanvasElement>()
        .expect("canvas");
    canvas.set_width(1000);
    canvas.set_height(750);
    canvas
        .set_attribute("aria-label", "お絵かきキャンバス")
        .ok();

    // mousedown
    {
        let st2 = st.clone();
        let closure = Closure::wrap(Box::new(move |e: MouseEvent| {
            let (can, at_limit, _) = draw_flags(&st2);
            if !can || at_limit {
                return;
            }
            e.prevent_default();
            let pt = to_norm(&st2, &e);
            st2.borrow_mut().drawing = Some(vec![pt]);
            redraw_canvas(&st2);
        }) as Box<dyn FnMut(MouseEvent)>);
        canvas
            .add_event_listener_with_callback("mousedown", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    // mousemove
    {
        let st2 = st.clone();
        let closure = Closure::wrap(Box::new(move |e: MouseEvent| {
            let (can, _, _) = draw_flags(&st2);
            if !can {
                return;
            }
            let pt = to_norm(&st2, &e);
            {
                let mut s = st2.borrow_mut();
                let Some(pts) = s.drawing.as_mut() else {
                    return;
                };
                let last = *pts.last().unwrap();
                let dist = ((pt.0 - last.0) as f64).hypot((pt.1 - last.1) as f64);
                if dist < 6.0 || pts.len() >= DG_MAX_POINTS {
                    return;
                }
                pts.push(pt);
            }
            redraw_canvas(&st2);
        }) as Box<dyn FnMut(MouseEvent)>);
        canvas
            .add_event_listener_with_callback("mousemove", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    // mouseup / mouseleave で確定
    for event in ["mouseup", "mouseleave"] {
        let st2 = st.clone();
        let closure = Closure::wrap(Box::new(move |_: MouseEvent| {
            finish_stroke(&st2);
        }) as Box<dyn FnMut(MouseEvent)>);
        canvas
            .add_event_listener_with_callback(event, closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }

    st.borrow_mut().canvas = Some(canvas.clone());
    canvas.into()
}

/// 回答入力欄を用意する（同じノードを保持して入力途中のテキストを守る）。
fn ensure_guess_input(st: &Rc<RefCell<DgState>>) -> HtmlInputElement {
    if let Some(input) = st.borrow().guess_input.clone() {
        return input;
    }
    let input = text_input("", "お題はなに？");
    input.set_max_length(50);
    input.set_attribute("aria-label", "お題の回答").ok();
    set_style(
        &input,
        "flex:1;min-height:48px;padding:10px 14px;font-size:16px;border-radius:10px;border:2px solid #d8c9a3;background:#fffdf6",
    );
    st.borrow_mut().guess_input = Some(input.clone());
    input
}

fn submit_guess(st: &Rc<RefCell<DgState>>) {
    let (room, text) = {
        let s = st.borrow();
        let Some(input) = &s.guess_input else { return };
        (s.room.clone(), input.value().trim().to_string())
    };
    if text.is_empty() {
        return;
    }
    // canGuess の再確認（原本 submitGuess と同じガード）
    let (can, _, _) = guess_flags(st);
    if !can {
        return;
    }
    if let Some(room) = room {
        play_se("play");
        room.move_action(json!({ "type": "guess", "text": text }));
    }
    if let Some(input) = st.borrow().guess_input.clone() {
        input.set_value("");
    }
}

fn guess_flags(st: &Rc<RefCell<DgState>>) -> (bool, bool, usize) {
    let s = st.borrow();
    let Some(view) = &s.view else {
        return (false, false, 0);
    };
    let Some(state) = state(view) else {
        return (false, false, 0);
    };
    let you = state.get("you").cloned().unwrap_or(Value::Null);
    let can = gs(state, "phase") == "drawing"
        && !gb(&you, "isDrawer")
        && !gb(&you, "left")
        && !gb(&you, "correct");
    (can, false, 0)
}

/// マウス座標を 0〜1000 正規化座標へ変換する（原本 toNorm）。
fn to_norm(st: &Rc<RefCell<DgState>>, e: &MouseEvent) -> (i64, i64) {
    let canvas = st.borrow().canvas.clone();
    let Some(canvas) = canvas else {
        return (0, 0);
    };
    let rect = canvas.get_bounding_client_rect();
    let x = (((e.client_x() as f64 - rect.left()) / rect.width()) * 1000.0)
        .round()
        .clamp(0.0, 1000.0) as i64;
    let y = (((e.client_y() as f64 - rect.top()) / rect.height()) * 1000.0)
        .round()
        .clamp(0.0, 1000.0) as i64;
    (x, y)
}

/// 描画中ストロークを確定して送信する（原本 onPointerUp）。
fn finish_stroke(st: &Rc<RefCell<DgState>>) {
    let (points, color, width, room) = {
        let mut s = st.borrow_mut();
        let Some(points) = s.drawing.take() else {
            return;
        };
        (points, s.color.clone(), s.width, s.room.clone())
    };
    redraw_canvas(st);
    if points.is_empty() {
        return;
    }
    // サーバー側の総点数上限を超えるストロークは送らない
    let total: usize = {
        let s = st.borrow();
        let Some(view) = &s.view else { return };
        let Some(state) = state(view) else { return };
        arr(state, "strokes")
            .iter()
            .map(|stroke| arr(stroke, "points").len())
            .sum()
    };
    if total + points.len() > DG_MAX_TOTAL_POINTS {
        return;
    }
    if let Some(room) = room {
        let pts: Vec<Value> = points.iter().map(|(x, y)| json!([x, y])).collect();
        room.move_action(
            json!({ "type": "stroke", "color": color, "width": width, "points": pts }),
        );
    }
}

/// canvas へ確定ストローク＋描画中ストロークを描く（原本 drawStrokes）。
fn redraw_canvas(st: &Rc<RefCell<DgState>>) {
    let (canvas, strokes, live) = {
        let s = st.borrow();
        let Some(canvas) = s.canvas.clone() else {
            return;
        };
        let strokes = s
            .view
            .as_ref()
            .and_then(|v| state(v))
            .map(|state| arr(state, "strokes"))
            .unwrap_or_default();
        let live = s.drawing.clone().map(|pts| (s.color.clone(), s.width, pts));
        (canvas, strokes, live)
    };
    let Ok(Some(ctx_obj)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx_obj.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    ctx.clear_rect(0.0, 0.0, canvas.width() as f64, canvas.height() as f64);
    ctx.set_line_cap("round");
    ctx.set_line_join("round");
    for stroke in &strokes {
        draw_one(&ctx, stroke);
    }
    if let Some((color, width, pts)) = live {
        let v = json!({ "color": color, "width": width, "points": pts.iter().map(|(x, y)| json!([x, y])).collect::<Vec<_>>() });
        draw_one(&ctx, &v);
    }
}

fn draw_one(ctx: &CanvasRenderingContext2d, stroke: &Value) {
    let points = arr(stroke, "points");
    if points.is_empty() {
        return;
    }
    let color = gs(stroke, "color");
    let width = stroke.get("width").and_then(|v| v.as_f64()).unwrap_or(0.0);
    ctx.set_stroke_style_str(color);
    ctx.set_fill_style_str(color);
    ctx.set_line_width(width);
    let pt = |p: &Value| -> (f64, f64) {
        let a = p.as_array();
        let x = a
            .and_then(|a| a.first())
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        let y = a
            .and_then(|a| a.get(1))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.0);
        (x, y)
    };
    if points.len() == 1 {
        let (x, y) = pt(&points[0]);
        ctx.begin_path();
        ctx.arc(
            x,
            y * CANVAS_H_RATIO,
            width / 2.0,
            0.0,
            std::f64::consts::TAU,
        )
        .ok();
        ctx.fill();
        return;
    }
    ctx.begin_path();
    for (i, p) in points.iter().enumerate() {
        let (x, y) = pt(p);
        if i == 0 {
            ctx.move_to(x, y * CANVAS_H_RATIO);
        } else {
            ctx.line_to(x, y * CANVAS_H_RATIO);
        }
    }
    ctx.stroke();
}
