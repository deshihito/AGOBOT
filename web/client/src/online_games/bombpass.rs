//! 爆弾パス の盤面（原本: web/app/games/bombpass/BombPassClient.tsx）。
//!
//! view.state の契約（サーバー側 online/bombpass.rs の view_for）:
//!   phase playing / finished、holder、round、
//!   you { seat, alive, left, isHolder }、
//!   players[] { seat, name, losses, alive, left, isHolder }、
//!   finished、winner（席 or null）、lastEvent { kind, from/to/seat }。
//! 爆発までの残り時間はサーバー側でも伏せられ、ビューには含まれない（全員非表示）。
//! パスは { type: "pass", target }。
//!
//! 原本は three.js の BombPassScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

#[derive(Default)]
pub struct BombPassBoard {
    finish_key: Option<String>,
    was_holder: bool,
    last_event_key: Option<String>,
}

fn g(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}

fn b(v: &Value, key: &str) -> bool {
    v.get(key).and_then(|x| x.as_bool()).unwrap_or(false)
}

/// スタイル付き要素を作ってテキストを入れる。
fn styled(tag: &str, class: &str, css: &str, text: &str) -> Element {
    let e = els(tag, class, css);
    e.set_text_content(Some(text));
    e
}

impl GameBoard for BombPassBoard {
    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state) = state(view) else {
            push(area, &elt("p", "og-notice", "対戦の開始を待っています…"));
            return;
        };
        let state = state.clone();
        let seat_me = my_seat(view);
        let finished = b(&state, "finished");
        let holder = g(&state, "holder");
        let round = g(&state, "round");
        let you = state.get("you").cloned().unwrap_or(Value::Null);
        let players: Vec<Value> = state
            .get("players")
            .and_then(|v| v.as_array())
            .cloned()
            .unwrap_or_default();

        // 原本 nameOf: 自分は「あなた」、他は state.players の名前。
        let name_of = |seat: i64| -> String {
            if seat == seat_me {
                return "あなた".to_string();
            }
            for p in &players {
                if g(p, "seat") == seat {
                    if let Some(name) = p.get("name").and_then(|v| v.as_str()) {
                        return name.to_string();
                    }
                }
            }
            format!("プレイヤー{}", seat + 1)
        };

        let is_holder = !finished && b(&you, "alive") && holder == seat_me;

        // --- SE のタイミング（原本の useEffect 群） ---
        if finished {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if self.finish_key.as_deref() != Some(code.as_str()) {
                self.finish_key = Some(code);
                let winner = state.get("winner").and_then(|v| v.as_i64());
                play_se(match winner {
                    Some(w) if w == seat_me => "win",
                    None => "click",
                    Some(_) => "lose",
                });
            }
        }
        if is_holder && !self.was_holder {
            play_se("turn");
        }
        self.was_holder = is_holder;
        if let Some(ev) = state.get("lastEvent").filter(|v| !v.is_null()) {
            let key = ev.to_string();
            if self.last_event_key.as_deref() != Some(key.as_str()) {
                let kind = ev.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                if kind == "explode" || kind == "eliminate" {
                    play_se("lose");
                }
                self.last_event_key = Some(key);
            }
        }

        let root = elc("div", "");

        // 状態行
        let status_class = if finished {
            "juice-slide"
        } else if is_holder {
            "juice-pulse"
        } else {
            ""
        };
        let status_text = if finished {
            match state.get("winner").and_then(|v| v.as_i64()) {
                Some(w) => format!("{} の勝ちです！", name_of(w)),
                None => "引き分け（全員脱落）".to_string(),
            }
        } else {
            format!(
                "ラウンド {} ／ 爆弾は {} が持っています",
                round,
                name_of(holder)
            )
        };
        let status = styled(
            "p",
            status_class,
            "font-weight:700;margin:4px 0 10px",
            &status_text,
        );
        status.set_attribute("role", "status").ok();
        push(&root, &status);

        // 直近イベント
        let event_text = match state.get("lastEvent").filter(|v| !v.is_null()) {
            None => "爆弾は誰かの手にあります…いつ爆発するかは誰にも分かりません。".to_string(),
            Some(ev) => {
                let kind = ev.get("kind").and_then(|v| v.as_str()).unwrap_or("");
                match kind {
                    "pass" => format!(
                        "{} が {} に爆弾をパスしました",
                        name_of(g(ev, "from")),
                        name_of(g(ev, "to"))
                    ),
                    "explode" => format!("爆発！ {} に1失点", name_of(g(ev, "seat"))),
                    "eliminate" => {
                        format!("爆発！ {} は3失点で脱落しました", name_of(g(ev, "seat")))
                    }
                    "left" => format!("{} が退出しました（脱落）", name_of(g(ev, "seat"))),
                    _ => String::new(),
                }
            }
        };
        let event_el = styled(
            "p",
            "juice-pop",
            "margin:0 0 14px;color:#475569;font-size:14px",
            &event_text,
        );
        event_el.set_attribute("aria-live", "polite").ok();
        push(&root, &event_el);

        // 2D テーブル（プレイヤー一覧）
        let list = els(
            "ul",
            "",
            "list-style:none;padding:0;margin:0 0 16px;display:flex;flex-direction:column;gap:8px",
        );
        for p in &players {
            let seat = g(p, "seat");
            let alive = b(p, "alive");
            let p_is_holder = b(p, "isHolder") && !finished;
            let losses = g(p, "losses");
            let li = els(
                "li",
                "",
                &format!(
                    "display:flex;align-items:center;gap:10px;padding:8px 12px;border-radius:10px;border:{};background:{};opacity:{};font-size:15px",
                    if p_is_holder { "2px solid #dc2626" } else { "1px solid #e2e8f0" },
                    if alive { "#fff" } else { "#f1f5f9" },
                    if alive { "1" } else { "0.6" }
                ),
            );
            let icon = els(
                "span",
                if p_is_holder { "juice-pulse" } else { "" },
                "font-size:20px;display:inline-block",
            );
            if p_is_holder {
                let bomb = els(
                    "span",
                    "",
                    "display:inline-block;width:19px;height:19px;border-radius:50%;background:radial-gradient(circle at 35% 32%, #9ca3af, #111827 70%);vertical-align:middle",
                );
                bomb.set_attribute("aria-hidden", "true").ok();
                push(&icon, &bomb);
            } else {
                icon.set_text_content(Some(if alive { "○" } else { "✕" }));
            }
            push(&li, &icon);
            let mut name_text = name_of(seat);
            if b(p, "left") {
                name_text.push_str("（退出）");
            }
            push(
                &li,
                &styled(
                    "span",
                    "",
                    if seat == seat_me {
                        "font-weight:700"
                    } else {
                        "font-weight:400"
                    },
                    &name_text,
                ),
            );
            let loss_span = els("span", "", "margin-left:auto");
            loss_span
                .set_attribute("aria-label", &format!("失点 {losses}"))
                .ok();
            let mut loss_text = format!(
                "失点: {}",
                if losses > 0 {
                    "✖".repeat(losses as usize)
                } else {
                    "0".to_string()
                }
            );
            if losses > 0 {
                loss_text.push_str(&format!("（{losses}）"));
            }
            loss_span.set_text_content(Some(&loss_text));
            push(&li, &loss_span);
            push(&list, &li);
        }
        push(&root, &list);

        if !finished && !b(&you, "alive") {
            push(
                &root,
                &elt(
                    "p",
                    "og-notice",
                    "あなたは脱落しました。最後まで見届けましょう。",
                ),
            );
        }

        if is_holder {
            let wrap = elc("div", "juice-slide");
            push(
                &wrap,
                &styled(
                    "p",
                    "juice-pulse",
                    "font-weight:700;margin:0 0 8px",
                    "あなたが爆弾を持っています！ 誰かにパス：",
                ),
            );
            let btn_row = els("div", "", "display:flex;flex-wrap:wrap;gap:8px");
            for p in &players {
                let seat = g(p, "seat");
                if !b(p, "alive") || seat == seat_me {
                    continue;
                }
                let button = btn("", &format!("{} にパス", name_of(seat)));
                set_style(
                    &button,
                    "padding:10px 16px;border-radius:999px;border:1px solid #8a90a3;background:#22304f;color:#fff;font-size:15px;font-weight:700;cursor:pointer;min-height:44px",
                );
                let room2 = room.clone();
                on_click(&button, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "pass", "target": seat }));
                });
                push(&btn_row, &button);
            }
            push(&wrap, &btn_row);
            push(&root, &wrap);
        }
        if !finished && b(&you, "alive") && !is_holder {
            push(
                &root,
                &styled(
                    "p",
                    "",
                    "color:#64748b;font-size:14px",
                    "爆弾が回ってくるのを待っています…",
                ),
            );
        }

        push(
            &root,
            &styled(
                "p",
                "",
                "color:#64748b;font-size:13px;margin-top:16px",
                "ルール: 爆発した瞬間に持っていた人が1失点。3失点で脱落し、最後の1人が勝ちです。爆発までの時間は誰にも分かりません。",
            ),
        );

        push(area, &root);
    }
}
