//! 椅子取り の盤面（原本: web/app/games/musicalchairs/MusicalChairsClient.tsx）。
//!
//! view.state の契約（サーバー側 online/musicalchairs.rs の view_for）:
//!   phase playing: 音楽が流れている（止まる時刻は渡らない）
//!   phase racing: 止まった。全員が「座る」を競い、座れたかどうかだけ公開される
//!   phase intermission: lastResult で座れた順と脱落者が開示される
//!   phase finished: standings が付く
//! アクションは { type: "sit" }。進行はサーバー側の tick で進む。
//! 反応順はサーバー受信順で決まる。
//!
//! 原本は three.js の MusicalChairsScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// サーバー側モジュール（online/musicalchairs.rs の MC_REACT_LIMIT_MS）と一致させること。
const MC_REACT_LIMIT_MS: f64 = 5000.0;

#[derive(Default)]
pub struct MusicalChairsBoard {
    prev_phase: String,
    finish_key: Option<String>,
    turn_key: Option<String>,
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

impl GameBoard for MusicalChairsBoard {
    fn tick(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        // 反応バーの更新のため描き直す（原本の 100ms 時計）。
        self.render(area, view, room);
    }

    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state_v) = state(view) else {
            push(area, &elt("p", "og-muted", "対戦の開始を待っています…"));
            return;
        };
        let state_v = state_v.clone();
        let seat_me = my_seat(view);
        let phase = state_v
            .get("phase")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        let round = g(&state_v, "round");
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

        // 原本 nameOf: state.players の名前（無ければ プレイヤー{seat+1}）。
        let name_of = |seat: i64| -> String {
            for p in &players {
                if g(p, "seat") == seat {
                    if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                        return name.to_string();
                    }
                }
            }
            format!("プレイヤー{}", seat + 1)
        };

        // --- SE のタイミング（原本の useEffect 群） ---
        if phase == "racing" && self.prev_phase == "playing" {
            play_se("error");
        }
        if !phase.is_empty() {
            self.prev_phase = phase.clone();
        }
        if phase == "finished" && self.finish_key.as_deref() != Some(code.as_str()) {
            self.finish_key = Some(code.clone());
            play_se(
                if state_v.get("winnerSeat").and_then(|v| v.as_i64()) == Some(seat_me) {
                    "win"
                } else {
                    "click"
                },
            );
        }
        if phase == "playing" {
            let key = format!("{code}:{round}");
            if self.turn_key.as_deref() != Some(key.as_str()) {
                self.turn_key = Some(key);
                play_se("turn");
            }
        }

        let can_sit = phase == "racing" && b(&you, "alive") && !b(&you, "sat");
        let react_ratio = if phase == "racing" {
            state_v
                .get("reactEndsAt")
                .and_then(|v| v.as_f64())
                .map(|ends| (ends - now_ms()).max(0.0) / MC_REACT_LIMIT_MS)
        } else {
            None
        };
        let result = state_v.get("lastResult").filter(|v| !v.is_null()).cloned();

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
            } else if !b(p, "alive") {
                label.push_str("（脱落）");
            }
            if (phase == "racing" || phase == "intermission") && b(p, "alive") && b(p, "sat") {
                label.push_str(" ・ 座れた");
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
                &format!(
                    "ラウンド {} ・ 残り {} 人 ・ 椅子は {} 個",
                    round + 1,
                    g(&state_v, "aliveCount"),
                    g(&state_v, "chairs")
                ),
            ),
        );

        // 2D 盤面（椅子とプレイヤー）
        let board = els(
            "div",
            "",
            "display:flex;justify-content:center;align-items:flex-end;gap:10px;padding:16px 10px;flex-wrap:wrap",
        );
        board.set_attribute("role", "img").ok();
        board
            .set_attribute(
                "aria-label",
                &format!(
                    "椅子 {} 個とプレイヤー {} 人（2D表示）",
                    g(&state_v, "chairs"),
                    players.len()
                ),
            )
            .ok();
        for _ in 0..g(&state_v, "chairs") {
            push(
                &board,
                &els(
                    "span",
                    "",
                    "width:34px;height:44px;display:inline-block;border:3px solid #9a6b3f;border-bottom-width:10px;border-radius:4px;background:#c0392b",
                ),
            );
        }
        for p in &players {
            let seat = g(p, "seat");
            push(
                &board,
                &els(
                    "span",
                    "",
                    &format!(
                        "width:22px;height:22px;border-radius:999px;display:inline-block;background:{};border:{}",
                        if b(p, "alive") && !b(p, "left") { "#3f7fe0" } else { "#8a8f96" },
                        if seat == seat_me { "3px solid #ffffff" } else { "3px solid transparent" }
                    ),
                ),
            );
        }
        push(&root, &board);

        if phase == "playing" {
            let wrap = els("div", "juice-slide", "text-align:center;padding:18px 0 6px");
            let notes = styled(
                "div",
                "juice-pulse",
                "font-size:56px;line-height:1.2",
                "♪♫♪",
            );
            notes.set_attribute("aria-hidden", "true").ok();
            push(&wrap, &notes);
            let msg = styled(
                "p",
                "",
                "font-weight:700;font-size:18px",
                "音楽が流れています…",
            );
            msg.set_attribute("role", "status").ok();
            push(&wrap, &msg);
            push(
                &wrap,
                &elt("p", "og-muted", "止まったら、すぐに「座る！」を押そう。"),
            );
            if b(&you, "alive") {
                let button = btn("classic-btn", "まだ止まっていない…");
                set_style(
                    &button,
                    "min-width:200px;min-height:64px;font-size:20px;font-weight:800;opacity:0.55",
                );
                button.set_disabled(true);
                push(&wrap, &button);
            } else {
                push(
                    &wrap,
                    &elt(
                        "p",
                        "og-muted",
                        "あなたは脱落しました。対戦の様子は見られます。",
                    ),
                );
            }
            push(&root, &wrap);
        }

        if phase == "racing" {
            let wrap = els("div", "juice-slide", "text-align:center;padding:18px 0 6px");
            let alert = styled(
                "p",
                "juice-pulse",
                "font-weight:800;font-size:22px",
                "音楽が止まった！",
            );
            alert.set_attribute("role", "alert").ok();
            push(&wrap, &alert);
            if let Some(ratio) = react_ratio {
                let outer = els(
                    "div",
                    "",
                    "height:8px;border-radius:4px;background:var(--soft);overflow:hidden;margin-top:8px",
                );
                outer.set_attribute("aria-hidden", "true").ok();
                let inner = els(
                    "div",
                    "",
                    &format!(
                        "height:100%;width:{}%;background:var(--accent);transition:width 0.1s linear",
                        (ratio * 100.0).round() as i64
                    ),
                );
                push(&outer, &inner);
                push(&wrap, &outer);
            }
            if can_sit {
                let button = btn("classic-btn classic-btn-active", "座る！");
                set_style(
                    &button,
                    "min-width:220px;min-height:72px;font-size:24px;font-weight:800;margin-top:14px",
                );
                let room2 = room.clone();
                on_click(&button, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "sit" }));
                });
                push(&wrap, &button);
            } else if b(&you, "alive") {
                let p = styled(
                    "p",
                    "juice-pop",
                    "font-weight:700;margin-top:14px",
                    "座れました！ 結果を待っています…",
                );
                p.set_attribute("role", "status").ok();
                push(&wrap, &p);
            } else {
                push(
                    &wrap,
                    &styled(
                        "p",
                        "og-muted",
                        "margin-top:14px",
                        "あなたは脱落しました。対戦の様子は見られます。",
                    ),
                );
            }
            push(
                &wrap,
                &styled(
                    "p",
                    "og-muted",
                    "margin-top:8px",
                    "一番遅かった人が脱落します。",
                ),
            );
            push(&root, &wrap);
        }

        if phase == "intermission" {
            if let Some(result) = &result {
                let wrap = els("div", "juice-slide", "padding:12px 0 4px");
                let eliminated = g(result, "eliminatedSeat");
                let reason = result.get("reason").and_then(|v| v.as_str()).unwrap_or("");
                let head = styled(
                    "p",
                    if eliminated == seat_me {
                        "juice-shake"
                    } else {
                        "juice-pop"
                    },
                    "text-align:center;font-weight:700;font-size:18px",
                    &format!(
                        "{} さんが脱落しました{}",
                        name_of(eliminated),
                        if reason == "nosit" {
                            "（時間内に座れませんでした）"
                        } else {
                            "（一番遅かった）"
                        }
                    ),
                );
                head.set_attribute("role", "status").ok();
                push(&wrap, &head);
                let list = els("ul", "", "list-style:none;padding:0;margin:12px 0");
                if let Some(sits) = result.get("sits").and_then(|v| v.as_array()) {
                    for s in sits {
                        let seat = g(s, "seat");
                        let li = els(
                            "li",
                            "",
                            "display:flex;justify-content:space-between;padding:4px 10px",
                        );
                        let mut label = format!("{} 番目 {}", g(s, "order") + 1, name_of(seat));
                        if seat == seat_me {
                            label.push_str("（あなた）");
                        }
                        push(&li, &elt("span", "", &label));
                        push(&li, &elt("span", "", "座れた"));
                        push(&list, &li);
                    }
                }
                if let Some(not_sat) = result.get("notSat").and_then(|v| v.as_array()) {
                    for seat_v in not_sat {
                        let seat = seat_v.as_i64().unwrap_or(-1);
                        let li = els(
                            "li",
                            "",
                            "display:flex;justify-content:space-between;padding:4px 10px;opacity:0.75",
                        );
                        let mut label = name_of(seat);
                        if seat == seat_me {
                            label.push_str("（あなた）");
                        }
                        push(&li, &elt("span", "", &label));
                        push(&li, &elt("span", "", "座れず"));
                        push(&list, &li);
                    }
                }
                push(&wrap, &list);
                push(
                    &wrap,
                    &styled(
                        "p",
                        "og-muted",
                        "text-align:center",
                        "まもなく次のラウンドが始まります。",
                    ),
                );
                push(&root, &wrap);
            }
        }

        if phase == "finished" {
            let wrap = els("div", "juice-slide", "padding:12px 0 4px");
            push(
                &wrap,
                &styled("h2", "juice-pulse", "text-align:center", "結果"),
            );
            let winner = state_v.get("winnerSeat").and_then(|v| v.as_i64());
            let win_text = match winner {
                None => "勝者はいませんでした。".to_string(),
                Some(w) if w == seat_me => "あなたの勝ちです！".to_string(),
                Some(w) => format!("{} さんの勝ちです。", name_of(w)),
            };
            push(
                &wrap,
                &styled(
                    "p",
                    if winner == Some(seat_me) {
                        "juice-pulse"
                    } else {
                        ""
                    },
                    "text-align:center;font-size:18px",
                    &win_text,
                ),
            );
            let list = els("ul", "", "list-style:none;padding:0;margin:12px 0");
            if let Some(rows) = state_v.get("standings").and_then(|v| v.as_array()) {
                for row in rows {
                    let seat = g(row, "seat");
                    let rank = g(row, "rank");
                    let li = els(
                        "li",
                        "",
                        &format!(
                            "display:flex;justify-content:space-between;gap:12px;padding:6px 10px;font-weight:{}",
                            if rank == 1 { "700" } else { "400" }
                        ),
                    );
                    let mut label = format!("{}位 {}", rank, name_of(seat));
                    if seat == seat_me {
                        label.push_str("（あなた）");
                    }
                    push(&li, &elt("span", "", &label));
                    let left_label = players
                        .iter()
                        .find(|p| g(p, "seat") == seat)
                        .map(|p| if b(p, "left") { "退出" } else { "" })
                        .unwrap_or("");
                    push(&li, &elt("span", "", left_label));
                    push(&list, &li);
                }
            }
            push(&wrap, &list);
            push(
                &wrap,
                &styled(
                    "p",
                    "og-muted",
                    "text-align:center",
                    "再戦は下のボタンからどうぞ。",
                ),
            );
            push(&root, &wrap);
        }

        push(area, &root);
    }
}
