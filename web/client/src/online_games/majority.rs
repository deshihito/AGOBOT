//! 多数決ゲーム の盤面（原本: web/app/games/majority/MajorityClient.tsx）。
//!
//! view.state の契約（サーバー側 online/majority.rs の view_for）:
//!   phase question: question（お題と選択肢）/ players[].answered のみ公開、回答内容は秘匿
//!   phase reveal: tally（得票分布）と players[].choice/gained が開示される
//!   phase finished: standings が付く
//! 回答は { type: "answer", choice }。制限時間はサーバー側の tick で締め切られる。
//! 採点: 最多得票の選択肢を選んだ人全員が「最多得票数 × 10点」。
//!
//! 原本は DOM 盤面のみ（3D なし）。

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, elc, els, elt, on_click, push};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// サーバー側モジュール（online/majority.rs の MJ_TIME_LIMIT_MS）と一致させること。
const MJ_TIME_LIMIT_MS: f64 = 20000.0;

#[derive(Default)]
pub struct MajorityBoard {
    finish_key: Option<String>,
    prev_key: Option<String>,
}

fn g(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}

fn b(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

fn styled(tag: &str, class: &str, css: &str, text: &str) -> Element {
    let e = els(tag, class, css);
    e.set_text_content(Some(text));
    e
}

impl GameBoard for MajorityBoard {
    fn tick(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        // 残り時間表示の更新（原本の 200ms 時計）。
        self.render(area, view, room);
    }

    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state_v) = state(view) else {
            push(area, &elt("p", "og-muted", "お題を待っています…"));
            return;
        };
        let state_v = state_v.clone();
        let seat_me = my_seat(view);
        let phase = state_v
            .get("phase")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let index = g(&state_v, "index");
        let total = g(&state_v, "totalQuestions");
        let you = state_v.get("you").cloned().unwrap_or(Value::Null);
        let players: Vec<Value> = state_v
            .get("players")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();
        let code = view
            .get("code")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        // --- SE のタイミング（原本の useEffect 群） ---
        if phase == "finished" && self.finish_key.as_deref() != Some(code.as_str()) {
            self.finish_key = Some(code.clone());
            let my_rank = state_v
                .get("standings")
                .and_then(|v| v.as_array())
                .and_then(|rows| {
                    rows.iter()
                        .find(|row| g(row, "seat") == seat_me)
                        .map(|row| g(row, "rank"))
                });
            play_se(if my_rank == Some(1) { "win" } else { "click" });
        }
        {
            let key = format!("{code}:{index}:{phase}");
            let prev = self.prev_key.take();
            if prev.is_some()
                && prev.as_deref() != Some(key.as_str())
                && phase == "question"
                && !b(&you, "left")
            {
                play_se("turn");
            }
            self.prev_key = Some(key);
        }

        let remaining_ms = state_v
            .get("questionEndsAt")
            .and_then(|v| v.as_f64())
            .map(|ends| (ends - now_ms()).max(0.0));
        let remaining_ratio = remaining_ms.map(|ms| ms / MJ_TIME_LIMIT_MS).unwrap_or(0.0);
        let can_answer = phase == "question" && !b(&you, "answered") && !b(&you, "left");
        let revealing = phase == "reveal";

        let root = els("div", "", "max-width:640px;margin:0 auto");

        // スコア行
        let score_row = elc("div", "og-score-row");
        score_row.set_attribute("role", "status").ok();
        for p in &players {
            let seat = g(p, "seat");
            let mut label = p
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("?")
                .to_string();
            if seat == seat_me {
                label.push_str("（あなた）");
            }
            if b(p, "left") {
                label.push_str("（退出）");
            }
            label.push_str(&format!(" ・ {}点", g(p, "score")));
            if phase == "question" {
                label.push_str(if b(p, "answered") {
                    " ・ 回答済み"
                } else {
                    " ・ 考え中"
                });
            }
            push(&score_row, &elt("span", "og-score", &label));
        }
        push(&root, &score_row);

        push(
            &root,
            &styled(
                "p",
                "og-muted",
                "margin-top:8px",
                "ルール：最多得票の答えを選んだ人全員が「最多得票数 × 10点」をもらえます。",
            ),
        );

        let question = state_v.get("question").filter(|v| !v.is_null()).cloned();
        if phase != "finished" {
            if let Some(question) = &question {
                let choices: Vec<String> = question
                    .get("choices")
                    .and_then(|v| v.as_array())
                    .map(|arr| {
                        arr.iter()
                            .map(|c| c.as_str().unwrap_or("").to_string())
                            .collect()
                    })
                    .unwrap_or_default();
                let tally: Option<Vec<i64>> = state_v
                    .get("tally")
                    .and_then(|v| v.as_array())
                    .map(|arr| arr.iter().map(|v| v.as_i64().unwrap_or(0)).collect());
                let top_votes = state_v.get("topVotes").and_then(|v| v.as_i64());
                let max_votes = tally
                    .as_ref()
                    .map(|t| t.iter().max().copied().unwrap_or(1).max(1))
                    .unwrap_or(1);
                let your_choice = you.get("yourChoice").and_then(|v| v.as_i64());

                let head_row = els(
                    "div",
                    "",
                    "display:flex;justify-content:space-between;align-items:baseline;gap:12px;flex-wrap:wrap;margin-top:8px",
                );
                push(
                    &head_row,
                    &styled(
                        "p",
                        "",
                        "margin:0;font-weight:800",
                        &format!("第{}問 / {}", index + 1, total),
                    ),
                );
                if phase == "question" {
                    if let Some(ms) = remaining_ms {
                        push(
                            &head_row,
                            &styled(
                                "span",
                                "",
                                "font-weight:800;font-variant-numeric:tabular-nums",
                                &format!("残り {:.1} 秒", ms / 1000.0),
                            ),
                        );
                    }
                }
                push(&root, &head_row);

                if phase == "question" {
                    let outer = els(
                        "div",
                        "",
                        "height:8px;border-radius:999px;background:#e5e7eb;margin:8px 0 14px;overflow:hidden",
                    );
                    outer.set_attribute("aria-hidden", "true").ok();
                    let inner = els(
                        "div",
                        "",
                        &format!(
                            "height:100%;width:{}%;background:{};transition:width 0.2s linear",
                            (remaining_ratio * 100.0).round() as i64,
                            if remaining_ratio < 0.25 {
                                "#ef4444"
                            } else {
                                "#7c3aed"
                            }
                        ),
                    );
                    push(&outer, &inner);
                    push(&root, &outer);
                }

                push(
                    &root,
                    &styled(
                        "h2",
                        "juice-pop",
                        "font-size:22px;line-height:1.5;margin:6px 0 16px",
                        question.get("topic").and_then(|v| v.as_str()).unwrap_or(""),
                    ),
                );

                let grid = els("div", "", "display:grid;gap:10px");
                for (i, choice) in choices.iter().enumerate() {
                    let i = i as i64;
                    let is_mine = your_choice == Some(i);
                    let votes = if revealing {
                        tally.as_ref().and_then(|t| t.get(i as usize).copied())
                    } else {
                        None
                    };
                    let is_top = revealing
                        && top_votes.is_some()
                        && votes.is_some()
                        && votes == top_votes
                        && votes.unwrap_or(0) > 0;
                    let (bg, border) = if is_top {
                        ("#dcfce7", "#22c55e")
                    } else if revealing && is_mine {
                        ("#fee2e2", "#ef4444")
                    } else if !revealing && is_mine {
                        ("#ede9fe", "#7c3aed")
                    } else {
                        ("#fffdf6", "#d8c9a3")
                    };
                    let button = btn(if is_top { "juice-pulse" } else { "" }, "");
                    crate::dom::set_style(
                        &button,
                        &format!(
                            "position:relative;min-height:52px;text-align:left;padding:10px 14px;border-radius:12px;border:2px solid {border};background:{bg};font-size:16px;font-weight:700;cursor:{};overflow:hidden",
                            if can_answer { "pointer" } else { "default" }
                        ),
                    );
                    if !can_answer {
                        button.set_disabled(true);
                    }
                    if let (true, Some(v)) = (revealing, votes) {
                        let overlay = els(
                            "span",
                            "",
                            &format!(
                                "position:absolute;top:0;left:0;height:100%;width:{}%;background:rgba(124, 58, 237, 0.12)",
                                (v as f64 / max_votes as f64 * 100.0).round() as i64
                            ),
                        );
                        overlay.set_attribute("aria-hidden", "true").ok();
                        push(&button, &overlay);
                    }
                    let inner = els(
                        "span",
                        "",
                        "position:relative;display:flex;justify-content:space-between;gap:10px",
                    );
                    let mut left_label = choice.clone();
                    if is_mine {
                        left_label.push_str("（あなた）");
                    }
                    push(&inner, &elt("span", "", &left_label));
                    if revealing {
                        if let Some(v) = votes {
                            push(
                                &inner,
                                &elt(
                                    "span",
                                    "",
                                    &format!("{}票{}", v, if is_top { " ★最多" } else { "" }),
                                ),
                            );
                        }
                    }
                    push(&button, &inner);
                    let room2 = room.clone();
                    on_click(&button, move || {
                        play_se("play");
                        room2.move_action(json!({ "type": "answer", "choice": i }));
                    });
                    push(&grid, &button);
                }
                push(&root, &grid);

                if revealing {
                    let block = els("div", "juice-slide", "margin-top:14px");
                    push(
                        &block,
                        &styled("p", "", "font-weight:700;margin:0 0 6px", "結果"),
                    );
                    let list = els(
                        "ul",
                        "",
                        "list-style:none;margin:0;padding:0;display:grid;gap:4px",
                    );
                    for p in &players {
                        let seat = g(p, "seat");
                        let choice_text = match p.get("choice").and_then(|v| v.as_i64()) {
                            None => "無回答".to_string(),
                            Some(c) => choices
                                .get(c as usize)
                                .cloned()
                                .unwrap_or_else(|| "?".to_string()),
                        };
                        let mut label = format!(
                            "{}{}：{}",
                            p.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
                            if seat == seat_me {
                                "（あなた）"
                            } else {
                                ""
                            },
                            choice_text
                        );
                        let gained = g(p, "gained");
                        if gained > 0 {
                            label.push_str(&format!(" ・ +{gained}点"));
                        }
                        push(&list, &styled("li", "", "font-size:14px", &label));
                    }
                    push(&block, &list);
                    push(&root, &block);
                } else if b(&you, "answered") {
                    push(
                        &root,
                        &styled(
                            "p",
                            "og-muted",
                            "margin-top:12px",
                            "回答しました。全員の回答か制限時間で締め切られます。",
                        ),
                    );
                }
            }
        }

        if phase == "finished" {
            if let Some(rows) = state_v.get("standings").and_then(|v| v.as_array()) {
                let my_is_first = rows
                    .iter()
                    .find(|row| g(row, "seat") == seat_me)
                    .map(|row| g(row, "rank") == 1)
                    .unwrap_or(false);
                let block = els("div", "juice-slide", "margin-top:16px");
                push(
                    &block,
                    &styled(
                        "h2",
                        if my_is_first { "juice-pulse" } else { "" },
                        "font-size:20px;margin:0 0 10px",
                        "最終結果",
                    ),
                );
                let list = els(
                    "ul",
                    "",
                    "list-style:none;margin:0;padding:0;display:grid;gap:8px",
                );
                for row in rows {
                    let seat = g(row, "seat");
                    let Some(p) = players.iter().find(|p| g(p, "seat") == seat) else {
                        continue;
                    };
                    let rank = g(row, "rank");
                    let li = els(
                        "li",
                        "",
                        &format!(
                            "display:flex;justify-content:space-between;padding:10px 14px;border-radius:10px;border:{};background:{};font-weight:700",
                            if seat == seat_me { "2px solid #7c3aed" } else { "1px solid #e5e7eb" },
                            if rank == 1 { "#f5f3ff" } else { "#fff" }
                        ),
                    );
                    let mut left_label = format!(
                        "{}位 {}",
                        rank,
                        p.get("name").and_then(|v| v.as_str()).unwrap_or("?")
                    );
                    if seat == seat_me {
                        left_label.push_str("（あなた）");
                    }
                    if b(p, "left") {
                        left_label.push_str("（退出）");
                    }
                    push(&li, &elt("span", "", &left_label));
                    push(&li, &elt("strong", "", &format!("{}点", g(row, "score"))));
                    push(&list, &li);
                }
                push(&block, &list);
                push(
                    &block,
                    &elt(
                        "p",
                        "og-muted",
                        &format!("全{}問が終わりました。再戦は下のボタンからどうぞ。", total),
                    ),
                );
                push(&root, &block);
            }
        }

        push(area, &root);
    }
}
