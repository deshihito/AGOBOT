//! クイズバトルの盤面（原本: web/app/games/quizbattle/QuizBattleClient.tsx）。
//!
//! view.state の契約（サーバー view_for）:
//!   phase question: question（正解位置なし）/ players[].answered のみ公開、回答内容は秘匿
//!   phase reveal: correctChoice と players[].choice/correct/gained が開示される
//!   phase finished: standings が付く
//! 回答は { type: "answer", choice }。制限時間はサーバー側 tick で締め切られる。
//! 原本に 3D 盤面は無く、2D 盤面が正。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlButtonElement};

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{clear, el, elc, els, elt, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// サーバー側モジュール（quizbattle.rs の QB_TIME_LIMIT_MS）と一致させること。
const QB_TIME_LIMIT_MS: f64 = 15000.0;

#[derive(Default)]
struct QbState {
    finish_key: Option<String>,
    question_key: Option<String>,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
}

#[derive(Default)]
pub struct QuizBattleBoard {
    inner: Rc<RefCell<QbState>>,
}

impl GameBoard for QuizBattleBoard {
    fn tick(&mut self, _area: &Element, _view: &Value, _room: &RoomHandle) {
        // 残り時間バーの更新のため、保持したビューで描き直す（原本の200ms時計）。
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

fn render_inner(st: &Rc<RefCell<QbState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-muted", "問題を待っています…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let phase = state.get("phase").and_then(|v| v.as_str()).unwrap_or("");
    let code = view
        .get("code")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();

    // --- SE のタイミング（原本の useEffect 群） ---
    {
        let mut s = st.borrow_mut();
        if phase == "finished" && s.finish_key.as_deref() != Some(code.as_str()) {
            s.finish_key = Some(code.clone());
            let my_rank = state
                .get("standings")
                .and_then(|v| v.as_array())
                .and_then(|rows| {
                    rows.iter()
                        .find(|row| row.get("seat").and_then(|v| v.as_i64()) == Some(seat_me))
                })
                .and_then(|row| row.get("rank").and_then(|v| v.as_i64()));
            play_se(if my_rank == Some(1) { "win" } else { "click" });
        }
        let key = format!(
            "{}:{}:{}",
            code,
            state.get("index").and_then(|v| v.as_i64()).unwrap_or(0),
            phase
        );
        let prev = s.question_key.take();
        let you_left = state
            .pointer("/you/left")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if prev.is_some()
            && prev.as_deref() != Some(key.as_str())
            && phase == "question"
            && !you_left
        {
            play_se("turn");
        }
        s.question_key = Some(key);
    }

    let root = els("div", "", "max-width:640px;margin:0 auto");

    // スコア行
    let score_row = elc("div", "og-score-row");
    score_row.set_attribute("role", "status").ok();
    let players = state
        .get("players")
        .and_then(|v| v.as_array())
        .cloned()
        .unwrap_or_default();
    for p in &players {
        let seat = i64_of(p, "seat");
        let mut label = p
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("?")
            .to_string();
        if seat == seat_me {
            label.push_str("（あなた）");
        }
        if bool_of(p, "left") {
            label.push_str("（退出）");
        }
        label.push_str(&format!(" ・ {}点", i64_of(p, "score")));
        if phase == "question" {
            label.push_str(if bool_of(p, "answered") {
                " ・ 回答済み"
            } else {
                " ・ 考え中"
            });
        }
        push(&score_row, &elt("span", "og-score", &label));
    }
    push(&root, &score_row);

    let question = state.get("question").cloned().unwrap_or(Value::Null);
    if phase != "finished" && !question.is_null() {
        let you = state.get("you").cloned().unwrap_or(Value::Null);
        let can_answer =
            phase == "question" && !bool_of(&you, "answered") && !bool_of(&you, "left");
        let remaining_ms = state
            .get("questionEndsAt")
            .and_then(|v| v.as_f64())
            .map(|d| (d - now_ms()).max(0.0));
        let ratio = remaining_ms.map(|ms| ms / QB_TIME_LIMIT_MS).unwrap_or(0.0);

        // 問題ヘッダ行
        let head = els(
            "div",
            "",
            "display:flex;justify-content:space-between;align-items:baseline;gap:12px;flex-wrap:wrap;margin-top:8px",
        );
        let idx = els("p", "", "margin:0;font-weight:800");
        idx.set_text_content(Some(&format!(
            "第{}問 / {}",
            i64_of(&state, "index") + 1,
            i64_of(&state, "totalQuestions")
        )));
        push(&head, &idx);
        let cat = els(
            "span",
            "",
            "padding:2px 10px;border-radius:999px;background:#eef2ff;border:1px solid #c7d2fe;font-size:13px;font-weight:700",
        );
        cat.set_text_content(Some(
            question
                .get("category")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
        ));
        push(&head, &cat);
        if phase == "question" {
            if let Some(ms) = remaining_ms {
                let remain = els(
                    "span",
                    "",
                    "font-weight:800;font-variant-numeric:tabular-nums",
                );
                remain.set_text_content(Some(&format!("残り {:.1} 秒", ms / 1000.0)));
                push(&head, &remain);
            }
        }
        push(&root, &head);

        if phase == "question" {
            let outer = els(
                "div",
                "",
                "height:8px;border-radius:999px;background:#e5e7eb;margin:8px 0 14px;overflow:hidden",
            );
            outer.set_attribute("aria-hidden", "true").ok();
            let bar_color = if ratio < 0.25 { "#ef4444" } else { "#4a6fa5" };
            let inner = els(
                "div",
                "",
                &format!(
                    "height:100%;width:{}%;background:{};transition:width 0.2s linear",
                    ratio * 100.0,
                    bar_color
                ),
            );
            push(&outer, &inner);
            push(&root, &outer);
        }

        let q = els(
            "h2",
            "juice-pop",
            "font-size:20px;line-height:1.5;margin:6px 0 16px",
        );
        q.set_text_content(Some(
            question
                .get("question")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
        ));
        push(&root, &q);

        // 選択肢
        let choices = question
            .get("choices")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let your_choice = you.get("yourChoice").and_then(|v| v.as_i64());
        let correct = state.get("correctChoice").and_then(|v| v.as_i64());
        let grid = els("div", "", "display:grid;gap:10px");
        for (i, choice) in choices.iter().enumerate() {
            let i = i as i64;
            let revealed = phase == "reveal";
            let is_answer = revealed && correct == Some(i);
            let is_mine = your_choice == Some(i);
            let (bg, border) = if is_answer {
                ("#dcfce7", "#22c55e")
            } else if revealed && is_mine {
                ("#fee2e2", "#ef4444")
            } else if is_mine {
                ("#e0eaff", "#4a6fa5")
            } else {
                ("#fffdf6", "#d8c9a3")
            };
            let b = elc("button", if is_answer { "juice-pulse" } else { "" })
                .dyn_into::<HtmlButtonElement>()
                .expect("button");
            b.set_type("button");
            set_style(
                &b,
                &format!(
                    "display:flex;align-items:center;gap:10px;width:100%;min-height:52px;padding:12px 14px;border-radius:12px;border:2px solid {};background:{};color:inherit;font-size:16px;text-align:left;cursor:{};touch-action:manipulation",
                    border,
                    bg,
                    if can_answer { "pointer" } else { "default" }
                ),
            );
            if !can_answer {
                b.set_disabled(true);
            }
            let letter = els("span", "", "font-weight:800;opacity:0.6");
            letter.set_text_content(Some(["A", "B", "C", "D"][(i as usize).min(3)]));
            push(&b, &letter);
            let label = el("span");
            label.set_text_content(Some(choice.as_str().unwrap_or("")));
            push(&b, &label);
            if is_answer {
                let mark = el("span");
                mark.set_attribute("aria-hidden", "true").ok();
                mark.set_text_content(Some("✓"));
                push(&b, &mark);
            } else if revealed && is_mine {
                let mark = el("span");
                mark.set_attribute("aria-hidden", "true").ok();
                mark.set_text_content(Some("✗"));
                push(&b, &mark);
            }
            let room2 = room.clone();
            crate::dom::on_click(&b, move || {
                play_se("play");
                room2.move_action(json!({ "type": "answer", "choice": i }));
            });
            push(&grid, &b);
        }
        push(&root, &grid);

        if phase == "question" {
            let msg = if bool_of(&you, "left") {
                "退出したため、この対戦では回答できません。"
            } else if bool_of(&you, "answered") {
                "回答を受け付けました。全員の回答か制限時間で締め切られます。"
            } else {
                "正解で100点＋残り秒数×2点。速く正解するほど高得点です。"
            };
            let p = els("p", "og-muted", "text-align:center");
            p.set_text_content(Some(msg));
            push(&root, &p);
        }

        if phase == "reveal" {
            let wrap = els("div", "juice-slide", "margin-top:16px");
            let answer_text = correct
                .and_then(|c| choices.get(c as usize))
                .and_then(|v| v.as_str())
                .unwrap_or("—");
            let banner = elt(
                "p",
                "og-turn-banner",
                &format!("正解は「{}」でした", answer_text),
            );
            banner.set_attribute("role", "status").ok();
            push(&wrap, &banner);
            let list = els(
                "ul",
                "",
                "list-style:none;margin:10px 0 0;padding:0;display:grid;gap:6px",
            );
            for p in &players {
                let seat = i64_of(p, "seat");
                let li = els(
                    "li",
                    "juice-pop",
                    "display:flex;justify-content:space-between;gap:10px;padding:8px 12px;border-radius:10px;border:1px solid #e5e7eb;background:#fffdf6",
                );
                let choice_label = match p.get("choice").and_then(|v| v.as_i64()) {
                    Some(c) => choices
                        .get(c as usize)
                        .and_then(|v| v.as_str())
                        .unwrap_or("—")
                        .to_string(),
                    None => "無回答".to_string(),
                };
                let left = el("span");
                left.set_text_content(Some(&format!(
                    "{}{}: {}",
                    p.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
                    if seat == seat_me {
                        "（あなた）"
                    } else {
                        ""
                    },
                    choice_label
                )));
                push(&li, &left);
                let gained = if bool_of(p, "correct") {
                    format!("+{}点", i64_of(p, "gained"))
                } else {
                    "0点".to_string()
                };
                push(&li, &elt("strong", "", &gained));
                push(&list, &li);
            }
            push(&wrap, &list);
            push(&root, &wrap);
        }
    } else {
        // 結果発表
        let wrap = els("div", "juice-slide", "text-align:center");
        let my_rank = state
            .get("standings")
            .and_then(|v| v.as_array())
            .and_then(|rows| {
                rows.iter()
                    .find(|row| row.get("seat").and_then(|v| v.as_i64()) == Some(seat_me))
            })
            .and_then(|row| row.get("rank").and_then(|v| v.as_i64()));
        let title = els(
            "h2",
            if my_rank == Some(1) {
                "juice-pulse"
            } else {
                ""
            },
            "font-size:24px;margin:10px 0",
        );
        title.set_text_content(Some("結果発表"));
        push(&wrap, &title);
        let mut standings: Vec<Value> = state
            .get("standings")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_else(|| {
                players
                    .iter()
                    .map(|p| {
                        json!({ "seat": i64_of(p, "seat"), "score": i64_of(p, "score"), "rank": 0 })
                    })
                    .collect()
            });
        standings.sort_by(|a, b| {
            let ra = a.get("rank").and_then(|v| v.as_i64()).unwrap_or(0);
            let rb = b.get("rank").and_then(|v| v.as_i64()).unwrap_or(0);
            ra.cmp(&rb).then(
                b.get("score")
                    .and_then(|v| v.as_i64())
                    .unwrap_or(0)
                    .cmp(&a.get("score").and_then(|v| v.as_i64()).unwrap_or(0)),
            )
        });
        let list = els(
            "ul",
            "",
            "list-style:none;margin:0;padding:0;display:grid;gap:8px",
        );
        for s in &standings {
            let seat = i64_of(s, "seat");
            let Some(p) = players.iter().find(|p| i64_of(p, "seat") == seat) else {
                continue;
            };
            let rank = i64_of(s, "rank");
            let li = els(
                "li",
                "",
                &format!(
                    "display:flex;justify-content:space-between;padding:12px 16px;border-radius:12px;{};font-weight:{}",
                    if rank == 1 {
                        "border:2px solid #d9a41c;background:#fff3c4"
                    } else {
                        "border:1px solid #e5e7eb;background:#fffdf6"
                    },
                    if seat == seat_me { 800 } else { 400 }
                ),
            );
            let left = el("span");
            left.set_text_content(Some(&format!(
                "{}位 {}{}{}",
                rank,
                p.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
                if seat == seat_me {
                    "（あなた）"
                } else {
                    ""
                },
                if bool_of(p, "left") {
                    "（退出）"
                } else {
                    ""
                }
            )));
            push(&li, &left);
            push(
                &li,
                &elt("strong", "", &format!("{}点", i64_of(s, "score"))),
            );
            push(&list, &li);
        }
        push(&wrap, &list);
        push(
            &wrap,
            &elt(
                "p",
                "og-muted",
                &format!(
                    "全{}問が終わりました。再戦は下のボタンからどうぞ。",
                    i64_of(&state, "totalQuestions")
                ),
            ),
        );
        push(&root, &wrap);
    }

    push(&area, &root);
}
