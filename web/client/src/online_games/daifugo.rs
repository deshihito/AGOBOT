//! 大富豪の盤面（原本: web/app/games/daifugo/DaifugoClient.tsx）。
//!
//! view.state の契約（サーバー weblib/online/daifugo.rs の view_for）:
//!   yourHand は自分の手札（カード id 配列）、他人の手札は others[].count
//!   （枚数）だけが見える。場は field { cards, seat }、ルールは rules
//!   { revolution, eightCut, spade3Return, suitLock } と lockedSuit。
//!   操作は { type: "play", cards } / { type: "pass" }。
//!   ルーム作成オプションは { rules: {...} }（create_options が担う）。
//!
//! 原本は three.js の DaifugoScene3D を主にし、WebGL が使えない場合に
//! 2D 盤面へフォールバックする。本移植はその 2D 盤面を正とする。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::Element;

use super::{my_seat, player_name, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, text_input};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

const SUIT_GLYPHS: [&str; 4] = ["♠", "♥", "♦", "♣"];
/// 原本 RULE_FIELDS の並び（key, ラベル）。
const RULE_FIELDS: [(&str, &str); 4] = [
    ("revolution", "革命（5枚以上）"),
    ("eightCut", "8切り"),
    ("spade3Return", "スペ3返し"),
    ("suitLock", "縛り（同じマーク）"),
];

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

/// 大富豪のランク表示（id % 13 + 3 = 3..15）。
fn rank_label(id: i64) -> String {
    let rank = (id % 13) + 3;
    match rank {
        3..=10 => rank.to_string(),
        11 => "J".to_string(),
        12 => "Q".to_string(),
        13 => "K".to_string(),
        14 => "A".to_string(),
        _ => "2".to_string(),
    }
}

fn card_label(id: i64) -> String {
    if id == 52 {
        return "JOKER".to_string();
    }
    format!("{}{}", SUIT_GLYPHS[(id / 13) as usize], rank_label(id))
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

/// ルール設定（原本 DEFAULT_RULES: revolution / eightCut は true、他は false）。
#[derive(Clone, Copy)]
struct Rules {
    revolution: bool,
    eight_cut: bool,
    spade3_return: bool,
    suit_lock: bool,
}

impl Default for Rules {
    fn default() -> Self {
        Rules {
            revolution: true,
            eight_cut: true,
            spade3_return: false,
            suit_lock: false,
        }
    }
}

impl Rules {
    fn get(&self, key: &str) -> bool {
        match key {
            "revolution" => self.revolution,
            "eightCut" => self.eight_cut,
            "spade3Return" => self.spade3_return,
            _ => self.suit_lock,
        }
    }
    fn set(&mut self, key: &str, value: bool) {
        match key {
            "revolution" => self.revolution = value,
            "eightCut" => self.eight_cut = value,
            "spade3Return" => self.spade3_return = value,
            _ => self.suit_lock = value,
        }
    }
    fn to_json(self) -> Value {
        json!({
            "revolution": self.revolution,
            "eightCut": self.eight_cut,
            "spade3Return": self.spade3_return,
            "suitLock": self.suit_lock,
        })
    }
}

#[derive(Default)]
struct DaifugoState {
    selected: Vec<i64>,
    prev_turn: Option<i64>,
    finish_key: Option<String>,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
}

#[derive(Default)]
pub struct DaifugoBoard {
    inner: Rc<RefCell<DaifugoState>>,
    rules: Rc<RefCell<Rules>>,
}

impl GameBoard for DaifugoBoard {
    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        {
            let mut st = self.inner.borrow_mut();
            st.area = Some(area.clone());
            st.view = Some(view.clone());
            st.room = Some(room.clone());
        }
        render_inner(&self.inner);
    }

    /// 原本 DaifugoCreateOptions: ルール設定（ホスト）のチェックボックス群。
    /// 未操作でも既定値が options として渡るよう、create_options_value は
    /// 常に現在値（初期値は DEFAULT_RULES）を返す。
    fn create_options(&mut self, container: &Element, _room: &RoomHandle) {
        let fieldset = elc("fieldset", "og-field");
        push(&fieldset, &elt("legend", "", "ルール設定（ホスト）"));
        for (key, label) in RULE_FIELDS {
            let label_el = els(
                "label",
                "",
                "display:flex;gap:8px;align-items:center;margin-top:4px",
            );
            let checkbox = text_input("", "");
            checkbox.set_type("checkbox");
            checkbox.set_checked(self.rules.borrow().get(key));
            {
                let rules = self.rules.clone();
                let checkbox2 = checkbox.clone();
                let closure = Closure::wrap(Box::new(move || {
                    rules.borrow_mut().set(key, checkbox2.checked());
                }) as Box<dyn FnMut()>);
                checkbox
                    .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
                    .ok();
                closure.forget();
            }
            push(&label_el, &checkbox);
            push(&label_el, &elt("span", "", label));
            push(&fieldset, &label_el);
        }
        push(container, &fieldset);
    }

    fn create_options_value(&self) -> Option<Value> {
        Some(json!({ "rules": self.rules.borrow().to_json() }))
    }
}

fn render_inner(st: &Rc<RefCell<DaifugoState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "og-notice", "対戦の開始を待っています…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let finished = gb(&state, "finished");
    let turn = gi(&state, "turn");
    let your_rank = gnull(&state, "yourRank");
    let your_hand: Vec<i64> = arr(&state, "yourHand")
        .iter()
        .map(|v| v.as_i64().unwrap_or(0))
        .collect();

    // 選択の同期＋SE（原本の useEffect 群）
    {
        let mut s = st.borrow_mut();
        s.selected.retain(|id| your_hand.contains(id));
        let prev = s.prev_turn.replace(turn);
        if prev.is_some() && prev != Some(turn) && turn == seat_me && !finished {
            play_se("turn");
        }
        if your_rank.is_some() || finished {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            let key = format!("{}:finished", code);
            if s.finish_key.as_deref() != Some(key.as_str()) {
                s.finish_key = Some(key);
                play_se(if your_rank == Some(1) {
                    "win"
                } else if finished && your_rank.is_none() {
                    "lose"
                } else {
                    "win"
                });
            }
        }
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
        for o in arr(&state, "others") {
            if gi(&o, "seat") == seat {
                if let Some(n) = o.get("name").and_then(|v| v.as_str()) {
                    return n.to_string();
                }
            }
        }
        player_name(&view, seat)
    };

    let is_my_turn = !finished && your_rank.is_none() && turn == seat_me;
    let rules = state.get("rules").cloned().unwrap_or(Value::Null);
    let has_rules = !rules.is_null();
    let locked_suit = gnull(&state, "lockedSuit");

    let root = elc("div", "og-game og-daifugo");

    // 手番バナー＋ルールバッジ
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
        "対戦終了".to_string()
    } else if let Some(r) = your_rank {
        format!("{}位で上がりました。残りの対戦を見守っています。", r)
    } else if is_my_turn {
        "あなたの手番です".to_string()
    } else {
        format!("{} の手番です", name_of(turn))
    };
    push(&banner, &elt("span", "", &banner_text));
    if gb(&state, "revolution") {
        push(
            &banner,
            &elt("span", "og-badge og-badge-revolution", "革命中"),
        );
    }
    if has_rules && gb(&rules, "suitLock") {
        if let Some(suit) = locked_suit {
            if (0..4).contains(&suit) {
                push(
                    &banner,
                    &elt(
                        "span",
                        "og-badge",
                        &format!("縛り中: {}", SUIT_GLYPHS[suit as usize]),
                    ),
                );
            }
        }
    }
    if has_rules && gb(&rules, "spade3Return") {
        push(&banner, &elt("span", "og-badge", "スペ3返しあり"));
    }
    if has_rules && gb(&rules, "suitLock") {
        push(&banner, &elt("span", "og-badge", "縛りあり"));
    }
    if has_rules && !gb(&rules, "revolution") {
        push(&banner, &elt("span", "og-badge", "革命なし"));
    }
    if has_rules && !gb(&rules, "eightCut") {
        push(&banner, &elt("span", "og-badge", "8切りなし"));
    }
    push(&root, &banner);

    // 他プレイヤー
    let members = elc("div", "og-members");
    members.set_attribute("aria-label", "他のプレイヤー").ok();
    for other in arr(&state, "others") {
        let seat = gi(&other, "seat");
        let is_turn = turn == seat && !finished;
        let member = elc(
            "div",
            if is_turn {
                "og-member og-member-turn"
            } else {
                "og-member"
            },
        );
        let mut name_label = other
            .get("name")
            .and_then(|v| v.as_str())
            .unwrap_or("")
            .to_string();
        if is_turn {
            name_label.push_str("（手番）");
        }
        push(&member, &elt("span", "og-member-name", &name_label));
        let meta = match gnull(&other, "finished") {
            Some(r) => format!("{}位", r),
            None => format!("残り {} 枚", gi(&other, "count")),
        };
        push(&member, &elt("span", "og-member-meta", &meta));
        push(&members, &member);
    }
    push(&root, &members);

    // 2D 盤面: 場
    let field = state.get("field").filter(|v| !v.is_null()).cloned();
    let field_area = elc("section", "og-field-area");
    field_area.set_attribute("aria-label", "場のカード").ok();
    if let Some(f) = &field {
        let cards_wrap = elc("div", "og-field-cards");
        for id_v in arr(f, "cards") {
            let id = id_v.as_i64().unwrap_or(0);
            let card = elc(
                "span",
                if is_red_card(id) {
                    "og-card og-card-field juice-flip og-card-red"
                } else {
                    "og-card og-card-field juice-flip"
                },
            );
            push(&card, &card_face(id));
            push(&cards_wrap, &card);
        }
        push(&field_area, &cards_wrap);
        push(
            &field_area,
            &elt(
                "p",
                "og-status-line",
                &format!("{} が出しました", name_of(gi(f, "seat"))),
            ),
        );
    } else {
        push(
            &field_area,
            &elt(
                "p",
                "og-status-line",
                "場は流れています。好きなカードを出せます。",
            ),
        );
    }
    push(&root, &field_area);

    // 2D 盤面: 自分の手札（複数選択）
    if !finished {
        let selected = st.borrow().selected.clone();
        let hand_el = elc("div", "og-hand");
        hand_el.set_attribute("role", "group").ok();
        hand_el.set_attribute("aria-label", "あなたの手札").ok();
        for id in &your_hand {
            let id = *id;
            let is_selected = selected.contains(&id);
            let mut class = "og-card".to_string();
            if is_red_card(id) {
                class.push_str(" og-card-red");
            }
            if is_selected {
                class.push_str(" og-card-selected");
            }
            let b = btn(&class, "");
            b.set_attribute("aria-pressed", if is_selected { "true" } else { "false" })
                .ok();
            b.set_attribute("aria-label", &card_aria_label(id)).ok();
            if !is_my_turn {
                b.set_disabled(true);
            }
            push(&b, &card_face(id));
            let st2 = st.clone();
            // 手番でないときはボタン自体が disabled（原本 toggleCard の isMyTurn チェックと等価）。
            on_click(&b, move || {
                play_se("select");
                {
                    let mut s = st2.borrow_mut();
                    if let Some(pos) = s.selected.iter().position(|c| *c == id) {
                        s.selected.remove(pos);
                    } else {
                        s.selected.push(id);
                    }
                }
                render_inner(&st2);
            });
            push(&hand_el, &b);
        }
        push(&root, &hand_el);
    }

    // 終了時の全順位
    if finished {
        let section = elc("section", "og-result juice-slide");
        section.set_attribute("aria-label", "最終順位").ok();
        let h = el("h2");
        if your_rank == Some(1) {
            h.set_attribute("class", "juice-pulse").ok();
        }
        h.set_text_content(Some("最終順位"));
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
        push(&section, &list);
        if let Some(r) = your_rank {
            push(
                &section,
                &elt("p", "og-status-line", &format!("あなたは {} 位でした。", r)),
            );
        }
        push(&root, &section);
    }

    // 操作（出す／パス）
    if !finished {
        let selected = st.borrow().selected.clone();
        let actions = elc("div", "og-actions");
        let play_label = if selected.is_empty() {
            "出す".to_string()
        } else {
            format!("出す（{}枚）", selected.len())
        };
        let play_btn = btn("og-button og-button-primary", &play_label);
        if !is_my_turn || selected.is_empty() {
            play_btn.set_disabled(true);
        }
        {
            let room2 = room.clone();
            let st2 = st.clone();
            let hand_snapshot = your_hand.clone();
            on_click(&play_btn, move || {
                let sel = st2.borrow().selected.clone();
                if sel.is_empty() {
                    return;
                }
                // 送信順は手札の並び順にそろえる（原本 playSelected）
                let cards: Vec<i64> = hand_snapshot
                    .iter()
                    .cloned()
                    .filter(|id| sel.contains(id))
                    .collect();
                play_se("play");
                room2.move_action(json!({ "type": "play", "cards": cards }));
                st2.borrow_mut().selected.clear();
            });
        }
        push(&actions, &play_btn);
        let pass_btn = btn("og-button", "パス");
        if !is_my_turn {
            pass_btn.set_disabled(true);
        }
        {
            let room2 = room.clone();
            let st2 = st.clone();
            on_click(&pass_btn, move || {
                play_se("play");
                room2.move_action(json!({ "type": "pass" }));
                st2.borrow_mut().selected.clear();
            });
        }
        push(&actions, &pass_btn);
        if your_rank.is_none() && !is_my_turn {
            push(
                &actions,
                &elt("span", "og-status-line", "相手の手を待っています…"),
            );
        }
        push(&root, &actions);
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
            let text = if entry.get("kind").and_then(|v| v.as_str()) == Some("play") {
                let cards: Vec<String> = arr(entry, "cards")
                    .iter()
                    .map(|v| card_label(v.as_i64().unwrap_or(0)))
                    .collect();
                format!("{} が {} を出しました", name_of(seat), cards.join(" "))
            } else {
                format!("{} がパスしました", name_of(seat))
            };
            let li = elc("li", if i == 0 { "juice-pop" } else { "" });
            li.set_text_content(Some(&text));
            push(&list, &li);
        }
        push(&section, &list);
        push(&root, &section);
    }

    push(&area, &root);
}
