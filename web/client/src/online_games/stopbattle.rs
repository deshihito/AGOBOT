//! ストップウォッチ対戦の盤面（原本: web/app/games/stopbattle/StopBattleClient.tsx）。
//!
//! view.state の契約（サーバー側 view_for）:
//!   phase counting: 目標タイムだけが分かり、経過時間は表示されない（ブラインド）。
//!     他人の記録は秘匿で、止めたかどうかだけが公開される。自分の記録は止めた後に見える。
//!   phase reveal: 全員の記録・誤差・得点が開示される。
//!   phase finished: standings が付く
//! アクションは { type: "stop" } のみ。
//! 原本に 3D シーンは無く、2D 盤面のみ。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, el, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

#[derive(Default)]
struct SbState {
    finish_key: Option<String>,
    turn_key: Option<String>,
}

#[derive(Default)]
pub struct StopBattleBoard {
    inner: Rc<RefCell<SbState>>,
}

impl GameBoard for StopBattleBoard {
    fn tick(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        // 計測中パルスの点滅のため、最新ビューで描き直す（原本の200ms時計相当）。
        self.render(area, view, room);
    }

    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state) = state(view) else {
            push(area, &elt("p", "og-muted", "ラウンド開始を待っています…"));
            return;
        };
        let state = state.clone();
        let seat_me = my_seat(view);
        let phase = gs(&state, "phase");

        // --- SE（原本の useEffect 群） ---
        {
            let mut s = self.inner.borrow_mut();
            if phase == "finished" {
                let code = view
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if s.finish_key.as_deref() != Some(code.as_str()) {
                    s.finish_key = Some(code);
                    let my_rank = arr(&state, "standings")
                        .iter()
                        .find(|row| gi(row, "seat") == seat_me)
                        .map(|row| gi(row, "rank"));
                    play_se(if my_rank == Some(1) { "win" } else { "click" });
                }
            }
            if phase == "counting" {
                let key = format!(
                    "{}:{}",
                    view.get("code").and_then(|v| v.as_str()).unwrap_or(""),
                    gi(&state, "round")
                );
                if s.turn_key.as_deref() != Some(key.as_str()) {
                    s.turn_key = Some(key);
                    play_se("turn");
                }
            }
        }

        let you = state.get("you").cloned().unwrap_or(Value::Null);
        let can_stop = phase == "counting" && !gb(&you, "stopped") && !gb(&you, "left");
        let pulse = ((now_ms() / 600.0) as i64) % 2 == 0;

        let root = els("div", "", "max-width:640px;margin:0 auto");

        // スコア行
        let score_row = el("div");
        score_row.set_attribute("class", "og-score-row").ok();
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
            label.push_str(&format!(" ・ {}点", gi(p, "score")));
            if phase == "counting" {
                label.push_str(if gb(p, "stopped") {
                    " ・ ストップ済み"
                } else {
                    " ・ 計測中"
                });
            }
            push(&score_row, &elt("span", "og-score", &label));
        }
        push(&root, &score_row);

        let round_line = els("p", "og-muted", "margin-top:8px");
        round_line.set_text_content(Some(&format!(
            "ラウンド {} / {}",
            gi(&state, "round") + 1,
            gi(&state, "totalRounds")
        )));
        push(&root, &round_line);

        if phase == "counting" {
            let wrap = els("div", "juice-slide", "text-align:center;padding:12px 0 4px");
            push(&wrap, &elt("p", "og-muted", "目標タイム"));
            let target = els(
                "div",
                "juice-flip",
                "font-size:56px;font-weight:800;line-height:1.15",
            );
            target.set_text_content(Some(&format!("{} 秒", fmt_sec(gi(&state, "targetMs")))));
            push(&wrap, &target);
            let live = els("p", "", "font-size:20px;margin:10px 0");
            live.set_attribute("aria-live", "polite").ok();
            let dot = els("span", "", if pulse { "opacity:1" } else { "opacity:0.25" });
            dot.set_text_content(Some("●"));
            push(&live, &dot);
            let txt = el("span");
            txt.set_text_content(Some(" 計測中…"));
            push(&live, &txt);
            push(&wrap, &live);
            push(
                &wrap,
                &elt(
                    "p",
                    "og-muted",
                    "経過時間は表示されません。感覚だけが頼りです。",
                ),
            );
            if can_stop {
                let b = btn("classic-btn", "止める！");
                set_style(
                    &b,
                    "min-width:220px;min-height:76px;font-size:26px;font-weight:800;margin-top:14px;border-radius:16px",
                );
                let room2 = room.clone();
                on_click(&b, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "stop" }));
                });
                push(&wrap, &b);
            } else {
                let msg = if gb(&you, "left") {
                    "退出したため、このゲームには参加していません。".to_string()
                } else {
                    let rec = match you.get("yourElapsedMs") {
                        Some(v) if !v.is_null() => {
                            format!("{} 秒", fmt_sec(v.as_i64().unwrap_or(0)))
                        }
                        _ => "—".to_string(),
                    };
                    format!("あなたの記録: {rec}（他の人の記録は締切まで見えません）")
                };
                let p = els("p", "og-muted juice-pop", "margin-top:14px");
                p.set_text_content(Some(&msg));
                push(&wrap, &p);
            }
            push(&root, &wrap);
        }

        if phase == "reveal" {
            let wrap = els("div", "juice-slide", "padding:12px 0 4px");
            let target_ms = gi(&state, "targetMs");
            let head = els("p", "", "text-align:center;font-size:20px");
            let t1 = el("span");
            t1.set_text_content(Some("目標は "));
            push(&head, &t1);
            let strong = els("strong", "juice-pop", "font-size:28px");
            strong.set_text_content(Some(&format!("{} 秒", fmt_sec(target_ms))));
            push(&head, &strong);
            push(&wrap, &head);
            let list = els("ul", "", "list-style:none;padding:0;margin:12px 0");
            for p in &arr(&state, "players") {
                let seat = gi(p, "seat");
                let winner = gb(p, "winner");
                let mut style = String::from(
                    "display:flex;justify-content:space-between;gap:12px;padding:6px 10px;border-radius:8px",
                );
                if winner {
                    style.push_str(";background:var(--accent-soft);font-weight:700");
                }
                let li = els("li", if winner { "juice-pop" } else { "" }, &style);
                let mut name = gs(p, "name").to_string();
                if seat == seat_me {
                    name.push_str("（あなた）");
                }
                if gb(p, "left") {
                    name.push_str("（退出）");
                }
                push(&li, &elt("span", "", &name));
                let mut rec = match p.get("elapsedMs") {
                    Some(v) if !v.is_null() => {
                        let e = v.as_i64().unwrap_or(0);
                        format!(
                            "{} 秒（{} 秒 {}）",
                            fmt_sec(e),
                            fmt_sec(gi(p, "errorMs")),
                            if e < target_ms { "早い" } else { "遅い" }
                        )
                    }
                    _ => "未送信".to_string(),
                };
                let gained = gi(p, "gained");
                if gained != 0 {
                    rec.push_str(&format!(" ・ +{gained}点"));
                }
                push(&li, &elt("span", "", &rec));
                push(&list, &li);
            }
            push(&wrap, &list);
            push(&root, &wrap);
        }

        if phase == "finished" {
            let wrap = els("div", "juice-slide", "padding:12px 0 4px");
            let h = els("h2", "juice-pulse", "text-align:center");
            h.set_text_content(Some("結果"));
            push(&wrap, &h);
            let list = els("ul", "", "list-style:none;padding:0;margin:12px 0");
            let players = arr(&state, "players");
            for s in &arr(&state, "standings") {
                let seat = gi(s, "seat");
                let Some(p) = players.iter().find(|x| gi(x, "seat") == seat) else {
                    continue;
                };
                let li =
                    els(
                        "li",
                        "",
                        &format!(
                        "display:flex;justify-content:space-between;gap:12px;padding:6px 10px{}",
                        if gi(s, "rank") == 1 { ";font-weight:700" } else { "" }
                    ),
                    );
                let mut name = format!("{}位 {}", gi(s, "rank"), gs(p, "name"));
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
                    &format!(
                        "全{}ラウンドが終わりました。再戦は下のボタンからどうぞ。",
                        gi(&state, "totalRounds")
                    ),
                ),
            );
            push(&root, &wrap);
        }

        push(area, &root);
    }
}

/// ms を「7.00」のような秒表記にする（原本 fmtSec）。
fn fmt_sec(ms: i64) -> String {
    format!("{:.2}", ms as f64 / 1000.0)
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
