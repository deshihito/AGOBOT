//! ババ抜きの盤面（原本: web/app/games/babanuki/BabanukiClient.tsx）。
//!
//! view.state の契約（サーバー weblib/online/babanuki.rs の view_for）:
//!   yourHand は自分の手札（カード id 配列）、他人の手札は others[].count
//!   （枚数）だけが見える。引く操作は { type: "draw", index } で、index は
//!   引く相手の手札の位置（中身は見えない）。
//!
//! 原本は three.js の BabanukiScene3D を主にし、WebGL が使えない場合に
//! 2D テーブルへフォールバックする。本移植はその 2D テーブルを正とする。

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, player_name, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

const SUIT_GLYPHS: [&str; 4] = ["♠", "♥", "♦", "♣"];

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

fn is_red_card(id: i64) -> bool {
    if id == 52 {
        return false;
    }
    let suit = id / 13;
    suit == 1 || suit == 2
}

fn rank_label(id: i64) -> String {
    let rank = (id % 13) + 1;
    match rank {
        1 => "A".to_string(),
        2..=10 => rank.to_string(),
        11 => "J".to_string(),
        12 => "Q".to_string(),
        _ => "K".to_string(),
    }
}

fn card_aria_label(id: i64) -> String {
    if id == 52 {
        return "ジョーカー".to_string();
    }
    let suit_name = ["スペード", "ハート", "ダイヤ", "クラブ"][(id / 13) as usize];
    format!("{}の{}", suit_name, rank_label(id))
}

/// 原本 CardFace（og-card-face / og-card-suit / og-card-rank）。
fn card_face(id: i64) -> Element {
    let face = elc("span", "og-card-face");
    if id == 52 {
        push(&face, &elt("span", "og-card-suit", "★"));
        push(&face, &elt("span", "og-card-rank", "JOKER"));
    } else {
        push(
            &face,
            &elt("span", "og-card-suit", SUIT_GLYPHS[(id / 13) as usize]),
        );
        push(&face, &elt("span", "og-card-rank", &rank_label(id)));
    }
    face
}

#[derive(Default)]
pub struct BabanukiBoard {
    prev_turn: Option<i64>,
    finish_key: Option<String>,
}

impl GameBoard for BabanukiBoard {
    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state) = state(view) else {
            push(area, &elt("p", "og-notice", "対戦の開始を待っています…"));
            return;
        };
        let state = state.clone();
        let seat_me = my_seat(view);
        let finished = gb(&state, "finished");
        let turn = gi(&state, "turn");
        let your_rank = gnull(&state, "yourRank");
        let loser = gnull(&state, "loser");
        let code = view
            .get("code")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();

        // --- SE（原本の useEffect 群） ---
        if !finished {
            let prev = self.prev_turn.replace(turn);
            if prev.is_some() && prev != Some(turn) && turn == seat_me {
                play_se("turn");
            }
        }
        if finished && self.finish_key.as_deref() != Some(code.as_str()) {
            self.finish_key = Some(code.clone());
            play_se(if loser == Some(seat_me) {
                "lose"
            } else {
                "win"
            });
        }

        let name_of = |seat: i64| -> String {
            if seat == seat_me {
                return "あなた".to_string();
            }
            for p in arr(&state, "players") {
                if gi(&p, "seat") == seat {
                    if let Some(n) = p.get("name").and_then(|v| v.as_str()) {
                        return n.to_string();
                    }
                }
            }
            player_name(view, seat)
        };

        let is_my_turn = !finished && your_rank.is_none() && turn == seat_me;
        let draw_from = gnull(&state, "drawFrom");
        let others = arr(&state, "others");
        let draw_target = others
            .iter()
            .find(|o| Some(gi(o, "seat")) == draw_from)
            .cloned();

        let root = elc("div", "og-game og-babanuki");

        // 手番バナー
        let banner = elc(
            "div",
            if is_my_turn {
                "og-turn-banner og-turn-mine juice-pulse"
            } else {
                "og-turn-banner"
            },
        );
        banner.set_attribute("role", "status").ok();
        let banner_text = if finished {
            let mut t = "対戦終了".to_string();
            if let Some(l) = loser {
                t.push_str(&format!(": {} の負け", name_of(l)));
                if loser == Some(seat_me) {
                    t.push_str("（ジョーカー）");
                }
            }
            t
        } else if let Some(r) = your_rank {
            format!("{}位で上がりました。残りの対戦を見守っています。", r)
        } else if is_my_turn {
            let target_name = draw_target
                .as_ref()
                .and_then(|o| {
                    o.get("name")
                        .and_then(|v| v.as_str())
                        .map(|s| s.to_string())
                })
                .unwrap_or_else(|| "隣".to_string());
            format!(
                "あなたの手番です。{} の手札から1枚引いてください。",
                target_name
            )
        } else {
            format!("{} の手番です（待機中）", name_of(turn))
        };
        push(&banner, &elt("span", "", &banner_text));
        push(&root, &banner);

        // 他プレイヤー
        let members = elc("div", "og-members");
        members.set_attribute("aria-label", "他のプレイヤー").ok();
        for other in &others {
            let seat = gi(other, "seat");
            let is_turn = turn == seat && !finished;
            let member = elc(
                "div",
                if is_turn {
                    "og-member og-member-turn"
                } else {
                    "og-member"
                },
            );
            if draw_from == Some(seat) && !finished {
                set_style(&member, "outline:2px solid #d9a41c;outline-offset:2px");
            }
            let mut name_label = other
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if is_turn {
                name_label.push_str("（手番）");
            }
            if draw_from == Some(seat) && is_my_turn {
                name_label.push_str("（引く相手）");
            }
            push(&member, &elt("span", "og-member-name", &name_label));
            let meta = if gb(other, "left") {
                "退出".to_string()
            } else if let Some(r) = gnull(other, "rank") {
                format!("{}位", r)
            } else {
                format!("手札 {} 枚", gi(other, "count"))
            };
            push(&member, &elt("span", "og-member-meta", &meta));
            push(&members, &member);
        }
        push(&root, &members);

        // 終了時の結果
        if finished {
            let section = elc("section", "og-result juice-slide");
            section.set_attribute("aria-label", "最終結果").ok();
            let h = el("h2");
            if loser != Some(seat_me) {
                h.set_attribute("class", "juice-pulse").ok();
            }
            h.set_text_content(Some("結果"));
            push(&section, &h);
            let list = elc("ol", "og-result-list");
            for (index, seat_v) in arr(&state, "finishOrder").iter().enumerate() {
                let seat = seat_v.as_i64().unwrap_or(-1);
                let li = elc(
                    "li",
                    if seat == seat_me {
                        "og-result-mine"
                    } else {
                        ""
                    },
                );
                push(
                    &li,
                    &elt("span", "og-result-rank", &format!("{}位", index + 1)),
                );
                push(&li, &elt("span", "", &name_of(seat)));
                if seat == seat_me {
                    push(&li, &elt("span", "og-badge", "あなた"));
                }
                push(&list, &li);
            }
            if let Some(l) = loser {
                let li = elc("li", if l == seat_me { "og-result-mine" } else { "" });
                push(&li, &elt("span", "og-result-rank", "負け"));
                push(
                    &li,
                    &elt("span", "", &format!("{}（ジョーカー）", name_of(l))),
                );
                if l == seat_me {
                    push(&li, &elt("span", "og-badge", "あなた"));
                }
                push(&list, &li);
            }
            push(&section, &list);
            let msg = if loser == Some(seat_me) {
                "ジョーカーを持ってしまいました…".to_string()
            } else if let Some(r) = your_rank {
                format!("あなたは {} 位でした。", r)
            } else {
                "対戦が終了しました。".to_string()
            };
            push(&section, &elt("p", "og-status-line", &msg));
            push(&root, &section);
        }

        // 2D テーブル（引く操作＋自分の手札）
        if !finished {
            if is_my_turn {
                if let Some(target) = &draw_target {
                    let target_name = target
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let count = gi(target, "count");
                    let section = el("section");
                    section.set_attribute("aria-label", "カードを引く").ok();
                    set_style(&section, "margin-top:12px");
                    push(
                        &section,
                        &elt(
                            "p",
                            "og-status-line",
                            &format!("{} の手札（裏向き）から1枚選んでください。", target_name),
                        ),
                    );
                    let group = els("div", "", "display:flex;flex-wrap:wrap;gap:6px");
                    group.set_attribute("role", "group").ok();
                    group
                        .set_attribute("aria-label", &format!("{}の手札", target_name))
                        .ok();
                    let busy = room.busy();
                    for index in 0..count {
                        let b = btn("", "🂠");
                        set_style(&b, "width:52px;height:72px;min-height:48px;border-radius:8px;border:2px solid #7a4a21;background:repeating-linear-gradient(45deg, #a33b32 0 8px, #93332b 8px 16px);color:#fff;font-size:20px;cursor:pointer;touch-action:manipulation");
                        if busy {
                            b.set_disabled(true);
                            set_style(&b, "width:52px;height:72px;min-height:48px;border-radius:8px;border:2px solid #7a4a21;background:repeating-linear-gradient(45deg, #a33b32 0 8px, #93332b 8px 16px);color:#fff;font-size:20px;cursor:default;touch-action:manipulation");
                        }
                        b.set_attribute(
                            "aria-label",
                            &format!("{}の手札 {}枚目を引く", target_name, index + 1),
                        )
                        .ok();
                        let room2 = room.clone();
                        on_click(&b, move || {
                            play_se("play");
                            room2.move_action(json!({ "type": "draw", "index": index }));
                        });
                        push(&group, &b);
                    }
                    push(&section, &group);
                    push(&root, &section);
                }
            }

            // 自分の手札
            let hand = arr(&state, "yourHand");
            let section = el("section");
            section.set_attribute("aria-label", "あなたの手札").ok();
            set_style(&section, "margin-top:16px");
            push(
                &section,
                &elt(
                    "p",
                    "og-status-line",
                    &format!("あなたの手札（{}枚）", hand.len()),
                ),
            );
            let hand_el = elc("div", "og-hand");
            hand_el.set_attribute("role", "group").ok();
            hand_el.set_attribute("aria-label", "あなたの手札").ok();
            for id_v in &hand {
                let id = id_v.as_i64().unwrap_or(0);
                let card = elc(
                    "span",
                    if is_red_card(id) {
                        "og-card juice-pop og-card-red"
                    } else {
                        "og-card juice-pop"
                    },
                );
                card.set_attribute("role", "img").ok();
                card.set_attribute("aria-label", &card_aria_label(id)).ok();
                if id == 52 {
                    set_style(&card, "border-color:#7a4a21;background:#fff7e0");
                }
                push(&card, &card_face(id));
                push(&hand_el, &card);
            }
            if hand.is_empty() {
                push(
                    &hand_el,
                    &elt("span", "og-status-line", "手札はありません（上がり）。"),
                );
            }
            push(&section, &hand_el);
            push(
                &section,
                &elt(
                    "p",
                    "og-muted",
                    "同じ数字が2枚そろうと自動で捨てられます。最後までジョーカーを持っていた人が負けです。",
                ),
            );
            push(&root, &section);
        }

        // ログ（末尾6件を新しい順）
        let log = arr(&state, "log");
        if !log.is_empty() {
            let recent: Vec<&Value> = log.iter().rev().take(6).collect();
            let section = elc("section", "og-log");
            section.set_attribute("aria-label", "対戦ログ").ok();
            push(&section, &elt("h2", "", "ログ"));
            let list = elc("ul", "og-log-list");
            for (i, entry) in recent.iter().enumerate() {
                let seat = gi(entry, "seat");
                let text = match entry.get("kind").and_then(|v| v.as_str()).unwrap_or("") {
                    "draw" => {
                        let from = gnull(entry, "from")
                            .map(&name_of)
                            .unwrap_or_else(|| "隣".to_string());
                        format!("{} が {} から1枚引きました", name_of(seat), from)
                    }
                    "pair" => format!("{} がペアを捨てました", name_of(seat)),
                    "finish" => format!("{} が上がりました", name_of(seat)),
                    "lose" => format!("{} がジョーカーを持って負けました", name_of(seat)),
                    "left" => format!("{} が退出しました", name_of(seat)),
                    _ => String::new(),
                };
                let li = elc("li", if i == 0 { "juice-pop" } else { "" });
                li.set_text_content(Some(&text));
                push(&list, &li);
            }
            push(&section, &list);
            push(&root, &section);
        }

        push(area, &root);
    }
}
