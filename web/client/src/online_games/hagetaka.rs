//! ハゲタカの盤面（原本: web/app/games/hagetaka/HagetakaClient.tsx）。
//!
//! view.state の契約（サーバー weblib/online/hagetaka.rs の view_for）:
//!   phase bidding: 場の得点カードと自分の手札は公開、他人の入札は
//!   submitted のみ（秘匿）。決着は全員提出のタイミングで即座に行われ、
//!   前ラウンドの結果は lastResult / history で開示される。
//!   phase finished: standings が付く。提出は { type: "bid", card }。
//!
//! 原本は three.js の HagetakaScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

fn gi(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}
fn gb(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}
fn gnull(v: &Value, key: &str) -> Option<i64> {
    v.get(key).and_then(|x| x.as_i64())
}
fn arr(v: &Value, key: &str) -> Vec<Value> {
    v.get(key)
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default()
}

fn prize_label(value: i64) -> String {
    if value > 0 {
        format!("+{}", value)
    } else {
        value.to_string()
    }
}

#[derive(Default)]
pub struct HagetakaBoard {
    finish_key: Option<String>,
    turn_key: Option<String>,
}

impl GameBoard for HagetakaBoard {
    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state) = state(view) else {
            push(area, &elt("p", "og-muted", "対戦の開始を待っています…"));
            return;
        };
        let state = state.clone();
        let seat_me = my_seat(view);
        let phase = state
            .get("phase")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let code = view
            .get("code")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let players = arr(&state, "players");
        let you = state.get("you").cloned().unwrap_or(Value::Null);

        // --- SE（原本の useEffect 群） ---
        if phase == "finished" && self.finish_key.as_deref() != Some(code.as_str()) {
            self.finish_key = Some(code.clone());
            let my_rank = arr(&state, "standings")
                .iter()
                .find(|s| gi(s, "seat") == seat_me)
                .map(|s| gi(s, "rank"));
            play_se(if my_rank == Some(1) { "win" } else { "click" });
        }
        if phase == "bidding" {
            let key = format!("{}:{}", code, gi(&state, "round"));
            let prev = self.turn_key.replace(key.clone());
            if prev.is_some()
                && prev.as_deref() != Some(key.as_str())
                && !gb(&you, "submitted")
                && !gb(&you, "left")
            {
                play_se("turn");
            }
        }

        let can_bid = phase == "bidding" && !gb(&you, "submitted") && !gb(&you, "left");
        let last = state.get("lastResult").filter(|v| !v.is_null()).cloned();
        let name_of_seat = |seat: i64| -> String {
            players
                .iter()
                .find(|p| gi(p, "seat") == seat)
                .and_then(|p| {
                    p.get("name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                })
                .unwrap_or_else(|| "?".to_string())
        };

        let root = els("div", "", "max-width:640px;margin:0 auto");

        // スコア行
        let score_row = elc("div", "og-score-row");
        score_row.set_attribute("role", "status").ok();
        for p in &players {
            let seat = gi(p, "seat");
            let mut label = p
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if seat == seat_me {
                label.push_str("（あなた）");
            }
            if gb(p, "left") {
                label.push_str("（退出）");
            }
            label.push_str(&format!(
                " ・ {}点 ・ 残り{}枚",
                gi(p, "score"),
                gi(p, "handCount")
            ));
            if phase == "bidding" {
                label.push_str(if gb(p, "submitted") {
                    " ・ 出した"
                } else {
                    " ・ 考え中"
                });
            }
            push(&score_row, &elt("span", "og-score", &label));
        }
        push(&root, &score_row);

        if phase == "finished" {
            let wrap = els("div", "juice-slide", "text-align:center;margin:16px 0");
            let title = els("p", "juice-pulse", "font-size:20px;font-weight:700");
            title.set_text_content(Some("対戦終了"));
            push(&wrap, &title);
            let list = els("ul", "", "list-style:none;padding:0");
            for s in &arr(&state, "standings") {
                let seat = gi(s, "seat");
                let mut label = format!("{}位: {}", gi(s, "rank"), name_of_seat(seat));
                if seat == seat_me {
                    label.push_str("（あなた）");
                }
                label.push_str(&format!(" ・ {}点", gi(s, "score")));
                let li = els("li", "", "margin:4px 0");
                li.set_text_content(Some(&label));
                push(&list, &li);
            }
            push(&wrap, &list);
            push(&wrap, &elt("p", "og-muted", "再戦は下のボタンからどうぞ。"));
            push(&root, &wrap);
        } else {
            // 2D 盤面
            let round_label = els("p", "", "text-align:center;margin:12px 0 4px");
            round_label.set_text_content(Some(&format!(
                "ラウンド {} / {}",
                gi(&state, "round") + 1,
                gi(&state, "totalRounds")
            )));
            push(&root, &round_label);

            let table_wrap = els("div", "", "text-align:center;margin:8px 0");
            table_wrap.set_attribute("role", "group").ok();
            table_wrap
                .set_attribute("aria-label", "場の得点カード")
                .ok();
            push(&table_wrap, &elt("span", "og-muted", "場の得点カード: "));
            for v in &arr(&state, "table") {
                let value = v.as_i64().unwrap_or(0);
                let chip = els(
                    "span",
                    "juice-pop",
                    &format!(
                        "display:inline-block;min-width:44px;padding:8px 6px;margin:0 3px;border-radius:8px;font-weight:700;font-size:18px;color:#fff;background:{}",
                        if value >= 0 { "#43a35c" } else { "#e2534a" }
                    ),
                );
                chip.set_text_content(Some(&prize_label(value)));
                push(&table_wrap, &chip);
            }
            let total = els("span", "", "margin-left:8px;font-weight:700");
            total.set_text_content(Some(&format!(
                "合計 {}",
                prize_label(gi(&state, "tableTotal"))
            )));
            push(&table_wrap, &total);
            push(&root, &table_wrap);

            let table_total = gi(&state, "tableTotal");
            let note = els("p", "og-muted", "text-align:center");
            note.set_text_content(Some(&format!(
                "{}同じ数字同士は無効になり、決着しないと次へ持ち越します。",
                if table_total >= 0 {
                    "合計がプラスのときは、一番高い数字を出した人が取ります。"
                } else {
                    "合計がマイナスのときは、一番低い数字を出した人が引き取ります。"
                }
            )));
            push(&root, &note);

            if can_bid {
                let hand_wrap = els(
                    "div",
                    "",
                    "display:flex;flex-wrap:wrap;gap:6px;justify-content:center;margin:12px 0",
                );
                hand_wrap.set_attribute("role", "group").ok();
                hand_wrap
                    .set_attribute("aria-label", "入札カードを選ぶ")
                    .ok();
                if let Some(hand) = you.get("hand").and_then(|v| v.as_array()) {
                    for card_v in hand {
                        let card = card_v.as_i64().unwrap_or(0);
                        let b = btn("og-btn", &card.to_string());
                        set_style(
                            &b,
                            "min-width:48px;min-height:52px;font-size:17px;font-weight:700",
                        );
                        let room2 = room.clone();
                        on_click(&b, move || {
                            play_se("play");
                            room2.move_action(json!({ "type": "bid", "card": card }));
                        });
                        push(&hand_wrap, &b);
                    }
                }
                push(&root, &hand_wrap);
            } else {
                let msg = if gb(&you, "left") {
                    "退出したため、この対戦には参加していません。".to_string()
                } else {
                    format!(
                        "あなたは {} を出しました。全員の提出を待っています…",
                        gnull(&you, "yourCard")
                            .map(|c| c.to_string())
                            .unwrap_or_default()
                    )
                };
                let p = els("p", "", "text-align:center;margin:12px 0");
                p.set_text_content(Some(&msg));
                push(&root, &p);
            }
        }

        // 前ラウンドの結果
        if let Some(last) = &last {
            let block = els(
                "div",
                "juice-slide",
                "margin-top:16px;border-top:1px solid var(--line, #ddd);padding-top:10px",
            );
            let h = els("p", "", "font-weight:700;margin:0 0 6px");
            h.set_text_content(Some(&format!(
                "前ラウンド（{}）の結果",
                gi(last, "round") + 1
            )));
            push(&block, &h);
            let prizes: Vec<String> = arr(last, "prizes")
                .iter()
                .map(|v| prize_label(v.as_i64().unwrap_or(0)))
                .collect();
            let taker = gnull(last, "taker");
            let outcome = if gb(last, "carried") {
                "全員同じ数字で無効になり、持ち越しになりました".to_string()
            } else if let Some(t) = taker {
                format!("{} が取りました", name_of_seat(t))
            } else {
                "誰も取りませんでした".to_string()
            };
            let p = els("p", "", "margin:0 0 6px");
            p.set_text_content(Some(&format!(
                "得点カード {}（合計 {}）→ {}",
                prizes.join(" / "),
                prize_label(gi(last, "prizeTotal")),
                outcome
            )));
            push(&block, &p);
            let bids_wrap = els("div", "", "display:flex;flex-wrap:wrap;gap:6px");
            for b in &arr(last, "bids") {
                let seat = gi(b, "seat");
                let mut label = format!(
                    "{}: {}",
                    name_of_seat(seat),
                    gnull(b, "card")
                        .map(|c| c.to_string())
                        .unwrap_or_else(|| "―".to_string())
                );
                if taker == Some(seat) {
                    label.push_str(" （獲得）");
                }
                push(&bids_wrap, &elt("span", "og-score juice-flip", &label));
            }
            push(&block, &bids_wrap);
            push(&root, &block);
        }

        push(area, &root);
    }
}
