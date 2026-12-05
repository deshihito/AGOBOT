//! ワードウルフの盤面（原本: web/app/games/wordwolf/WordwolfClient.tsx）。
//!
//! view.state の契約（サーバー側 view_for）:
//!   - you.word に自分のお題だけが入る（自分がウルフかどうかは分からない）
//!   - phase discuss: discussionEndsAt まで議論、全員 ready で早期に投票へ
//!   - phase vote/revote: { type: "vote", target }。revote では tiedCandidates のみ投票可
//!   - phase finished: result にウルフ・お題ペア・集計が開示される
//!
//! 作成オプション: discussionSec（120/180/240、既定 180）を create_options で出す。
//! 原本に 3D シーンは無く、2D 盤面のみ。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlSelectElement};

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

const DISCUSSION_OPTIONS: [i64; 3] = [120, 180, 240];
#[allow(dead_code)] // 原本の既定値（サーバー側が正、照合用に保持）
const DEFAULT_DISCUSSION_SEC: i64 = 180;

#[derive(Default)]
struct WwState {
    prev_phase: Option<String>,
    finish_key: Option<String>,
}

#[derive(Default)]
pub struct WordwolfBoard {
    inner: Rc<RefCell<WwState>>,
    discussion_sec: Rc<RefCell<i64>>,
}

impl GameBoard for WordwolfBoard {
    fn tick(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        // 議論タイマーの更新のため、最新ビューで描き直す（原本の250ms時計）。
        self.render(area, view, room);
    }

    fn create_options(&mut self, container: &Element, _room: &RoomHandle) {
        let label = elc("label", "og-field");
        push(&label, &elt("span", "", "議論時間"));
        let select = el("select")
            .dyn_into::<HtmlSelectElement>()
            .expect("select");
        select.set_attribute("class", "og-input").ok();
        select.set_name("discussionSec");
        for sec in DISCUSSION_OPTIONS {
            let opt = el("option");
            opt.set_attribute("value", &sec.to_string()).ok();
            opt.set_text_content(Some(&format!("{sec}秒")));
            push(&select, &opt);
        }
        select.set_value(&self.discussion_sec.borrow().to_string());
        {
            let store = self.discussion_sec.clone();
            let sel2 = select.clone();
            let closure = Closure::wrap(Box::new(move || {
                if let Ok(n) = sel2.value().parse::<i64>() {
                    if DISCUSSION_OPTIONS.contains(&n) {
                        *store.borrow_mut() = n;
                    }
                }
            }) as Box<dyn FnMut()>);
            select
                .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
        }
        push(&label, &select);
        push(container, &label);
    }

    fn create_options_value(&self) -> Option<Value> {
        Some(json!({ "discussionSec": *self.discussion_sec.borrow() }))
    }

    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state) = state(view) else {
            push(area, &elt("p", "og-muted", "お題を配っています…"));
            return;
        };
        let state = state.clone();
        let seat_me = my_seat(view);
        let phase = gs(&state, "phase").to_string();
        let you = state.get("you").cloned().unwrap_or(Value::Null);
        let result = state.get("result").cloned().unwrap_or(Value::Null);

        // --- SE（原本の useEffect 群） ---
        {
            let mut s = self.inner.borrow_mut();
            let prev = s.prev_phase.take();
            if prev.is_some()
                && prev.as_deref() != Some(phase.as_str())
                && (phase == "vote" || phase == "revote")
                && !gb(&you, "left")
            {
                play_se("turn");
            }
            s.prev_phase = Some(phase.clone());
            if phase == "finished" && !result.is_null() {
                let code = view
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if s.finish_key.as_deref() != Some(code.as_str()) {
                    s.finish_key = Some(code);
                    let i_am_wolf = gi(&result, "wolfSeat") == seat_me;
                    let won = (gs(&result, "winner") == "wolf") == i_am_wolf;
                    play_se(if won { "win" } else { "lose" });
                }
            }
        }

        let in_vote = phase == "vote" || phase == "revote";
        let can_act = !gb(&you, "left") && phase != "finished";
        let remaining_ms = state
            .get("discussionEndsAt")
            .and_then(|v| v.as_f64())
            .map(|ends| ends - now_ms());

        let root = els("div", "", "max-width:640px;margin:0 auto");

        // 自分のお題カード
        let card = els(
            "div",
            "juice-pop",
            "text-align:center;padding:18px 12px;border-radius:14px;border:2px solid #8b5cf6;background:#f5f0ff;margin-bottom:12px",
        );
        push(&card, &elt("p", "", "あなたのお題"));
        // 原本は上の p に fontSize:13;color:#6b7280 を付けている
        if let Some(first) = card.first_element_child() {
            set_style(&first, "margin:0;font-size:13px;color:#6b7280");
        }
        let word = els("p", "", "margin:4px 0 0;font-size:30px;font-weight:800");
        word.set_text_content(Some(gs(&you, "word")));
        push(&card, &word);
        push(
            &card,
            &elt(
                "p",
                "",
                "自分が少数派（ウルフ）かどうかは分かりません。お題そのものは口に出さず、関連する話で議論してください。",
            ),
        );
        if let Some(last) = card.last_element_child() {
            set_style(&last, "margin:6px 0 0;font-size:12px;color:#6b7280");
        }
        push(&root, &card);

        // スコア行
        let score_row = elc("div", "og-score-row");
        score_row.set_attribute("role", "status").ok();
        for p in &arr(&state, "players") {
            let seat = gi(p, "seat");
            let mut label = gs(p, "name").to_string();
            if seat == seat_me {
                label.push_str("（あなた）");
            }
            if gb(p, "left") {
                label.push_str("（退出）");
            }
            if phase == "discuss" && !gb(p, "left") {
                label.push_str(if gb(p, "ready") {
                    " ・ 準備OK"
                } else {
                    " ・ 議論中"
                });
            }
            if in_vote && !gb(p, "left") {
                label.push_str(if gb(p, "voted") {
                    " ・ 投票済み"
                } else {
                    " ・ 未投票"
                });
            }
            push(&score_row, &elt("span", "og-score", &label));
        }
        push(&root, &score_row);

        if phase == "discuss" {
            let wrap = els("div", "", "text-align:center;margin-top:14px");
            let timer = els(
                "p",
                "",
                "font-size:20px;font-weight:800;font-variant-numeric:tabular-nums",
            );
            timer.set_text_content(Some(&format!(
                "議論タイム {}",
                remaining_ms.map(format_clock).unwrap_or_default()
            )));
            push(&wrap, &timer);
            push(
                &wrap,
                &elt(
                    "p",
                    "og-muted",
                    "チャットで話し合い、違うお題を持っていそうな人を探してください。全員が「投票へ」を押すと早めに投票へ進みます。",
                ),
            );
            if can_act && !gb(&you, "ready") {
                let b = btn("classic-btn", "投票へ進む");
                if room.busy() {
                    b.set_disabled(true);
                }
                let room2 = room.clone();
                on_click(&b, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "ready" }));
                });
                push(&wrap, &b);
            } else if gb(&you, "ready") {
                push(&wrap, &elt("p", "og-muted", "他の人の準備を待っています…"));
            }
            push(&root, &wrap);
        }

        if in_vote {
            let wrap = els("div", "juice-slide", "margin-top:14px");
            let h = els("h2", "juice-pulse", "font-size:20px;margin:6px 0");
            h.set_text_content(Some(if phase == "revote" {
                "決選投票：ウルフだと思う人を選んでください"
            } else {
                "投票：ウルフだと思う人を選んでください"
            }));
            push(&wrap, &h);
            if gb(&you, "voted") {
                push(
                    &wrap,
                    &elt("p", "og-muted", "投票済みです。全員の投票を待っています…"),
                );
            } else if can_act {
                let grid = els("div", "", "display:grid;gap:8px");
                let tied = arr(&state, "tiedCandidates");
                for p in &arr(&state, "players") {
                    let seat = gi(p, "seat");
                    if gb(p, "left") || seat == seat_me {
                        continue;
                    }
                    if phase == "revote" && !tied.iter().any(|t| t.as_i64() == Some(seat)) {
                        continue;
                    }
                    let b = btn("classic-btn", &format!("{} に投票", gs(p, "name")));
                    set_style(&b, "min-height:48px;font-size:16px");
                    if room.busy() {
                        b.set_disabled(true);
                    }
                    let room2 = room.clone();
                    on_click(&b, move || {
                        play_se("play");
                        room2.move_action(json!({ "type": "vote", "target": seat }));
                    });
                    push(&grid, &b);
                }
                push(&wrap, &grid);
            } else {
                push(&wrap, &elt("p", "og-muted", "退出したため投票できません。"));
            }
            push(&root, &wrap);
        }

        if phase == "finished" && !result.is_null() {
            let wrap = els("div", "juice-slide", "text-align:center;margin-top:14px");
            let winner = gs(&result, "winner");
            let wolf_seat = gi(&result, "wolfSeat");
            let i_won = (winner == "wolf") == (wolf_seat == seat_me);
            let h = els(
                "h2",
                if i_won { "juice-pulse" } else { "" },
                "font-size:24px;margin:8px 0",
            );
            h.set_text_content(Some(if winner == "majority" {
                "多数派の勝ち！ウルフを当てました"
            } else {
                "ウルフの逃げ切り勝ち！"
            }));
            push(&wrap, &h);
            let players = arr(&state, "players");
            let name_of = |seat: i64| -> String {
                players
                    .iter()
                    .find(|p| gi(p, "seat") == seat)
                    .map(|p| gs(p, "name").to_string())
                    .unwrap_or_else(|| "?".to_string())
            };
            let p1 = els("p", "", "font-size:16px");
            p1.set_text_content(Some(&format!(
                "ウルフは {} さんでした。",
                name_of(wolf_seat)
            )));
            push(&wrap, &p1);
            push(
                &wrap,
                &elt(
                    "p",
                    "",
                    &format!(
                        "多数派のお題「{}」／少数派のお題「{}」",
                        gs(&result, "majorityWord"),
                        gs(&result, "minorityWord")
                    ),
                ),
            );
            match result.get("caughtSeat") {
                Some(v) if !v.is_null() => {
                    push(
                        &wrap,
                        &elt(
                            "p",
                            "",
                            &format!(
                                "投票で指名されたのは {} さんです。",
                                name_of(v.as_i64().unwrap_or(-1))
                            ),
                        ),
                    );
                }
                _ => push(&wrap, &elt("p", "", "同票などで指名は決まりませんでした。")),
            }
            let list = els(
                "ul",
                "",
                "list-style:none;margin:12px 0 0;padding:0;display:grid;gap:6px",
            );
            let tally = result.get("tally").cloned().unwrap_or(Value::Null);
            for p in &players {
                let seat = gi(p, "seat");
                let count = tally
                    .get(seat.to_string())
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0);
                let is_wolf = seat == wolf_seat;
                let li = els(
                    "li",
                    "juice-pop",
                    &format!(
                        "display:flex;justify-content:space-between;padding:8px 14px;border-radius:10px;border:{};background:#fffdf6",
                        if is_wolf { "2px solid #8b5cf6" } else { "1px solid #e5e7eb" }
                    ),
                );
                let mut name = gs(p, "name").to_string();
                if is_wolf {
                    name.push_str("（ウルフ）");
                }
                if gb(p, "left") {
                    name.push_str("（退出）");
                }
                push(&li, &elt("span", "", &name));
                let c = el("strong");
                c.set_text_content(Some(&format!("{count}票")));
                push(&li, &c);
                push(&list, &li);
            }
            push(&wrap, &list);
            push(&wrap, &elt("p", "og-muted", "再戦は下のボタンからどうぞ。"));
            push(&root, &wrap);
        }

        push(area, &root);
    }
}

/// ミリ秒を「m:ss」表記にする（原本 formatClock）。
fn format_clock(ms: f64) -> String {
    let total = ((ms / 1000.0).ceil()).max(0.0) as i64;
    format!("{}:{:02}", total / 60, total % 60)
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
