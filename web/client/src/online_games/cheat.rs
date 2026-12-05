//! ブラフの盤面（原本: web/app/games/cheat/CheatClient.tsx）。
//!
//! view.state の契約（サーバー weblib/online/cheat.rs の view_for）:
//!   yourHand は自分の手札（カード id 配列）、他人は others[].count
//!   （枚数）だけが見える。場の伏せ札は lastPlay（宣言のみ公開）。
//!   操作は { type: "play", cards } / { type: "challenge" }。
//!   手番のランクは expectedRank で固定され、出すカード自体は自由（ブラフ可）。
//!
//! 原本は three.js の CheatScene3D を主にし、WebGL が使えない場合に
//! 2D 手札へフォールバックする。本移植はその 2D 手札を正とする。
//! なお原本の state 無し時の文言は他ゲームと違い "読み込み中です…" で、
//! クラス名も og-* ではなく classic-* / muted を使う（原本どおり）。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

const RANK_LABELS: [&str; 13] = [
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
];
const SUITS: [&str; 4] = ["♠", "♥", "♦", "♣"];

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

fn rank_label(rank: i64) -> String {
    RANK_LABELS
        .get((rank - 1) as usize)
        .map(|s| s.to_string())
        .unwrap_or_else(|| rank.to_string())
}
fn card_suit(id: i64) -> usize {
    (id / 13) as usize
}
fn card_rank(id: i64) -> i64 {
    (id % 13) + 1
}

/// 原本 CardFace（インラインスタイルの縦並びスート＋ランク）。
fn card_face(id: i64, small: bool) -> Element {
    let suit = card_suit(id);
    let red = suit == 1 || suit == 2;
    let face = els(
        "span",
        "",
        &format!(
            "display:inline-flex;flex-direction:column;align-items:center;line-height:1.05;color:{};font-weight:700;font-size:{}px",
            if red { "#dc2626" } else { "#0f172a" },
            if small { 12 } else { 15 }
        ),
    );
    push(&face, &elt("span", "", &rank_label(card_rank(id))));
    let suit_el = els(
        "span",
        "",
        &format!("font-size:{}px", if small { 11 } else { 13 }),
    );
    suit_el.set_text_content(Some(SUITS[suit]));
    push(&face, &suit_el);
    face
}

#[derive(Default)]
struct CheatState {
    selected: Vec<i64>,
    prev_turn: Option<i64>,
    finish_key: Option<String>,
    reveal_key: Option<String>,
    reveal_seen: bool,
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
}

#[derive(Default)]
pub struct CheatBoard {
    inner: Rc<RefCell<CheatState>>,
}

impl GameBoard for CheatBoard {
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

fn render_inner(st: &Rc<RefCell<CheatState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state) = state(&view) else {
        push(&area, &elt("p", "muted", "読み込み中です…"));
        return;
    };
    let state = state.clone();
    let seat_me = my_seat(&view);
    let finished = gb(&state, "finished");
    let turn = gi(&state, "turn");
    let your_rank = gnull(&state, "yourRank");
    let expected_rank = gi(&state, "expectedRank");
    let candidate = gnull(&state, "candidate");
    let your_hand: Vec<i64> = arr(&state, "yourHand")
        .iter()
        .map(|v| v.as_i64().unwrap_or(0))
        .collect();
    let last_play = state.get("lastPlay").filter(|v| !v.is_null()).cloned();
    let last_reveal = state.get("lastReveal").filter(|v| !v.is_null()).cloned();

    // 選択の同期＋SE（原本の useEffect 群）
    {
        let mut s = st.borrow_mut();
        s.selected.retain(|id| your_hand.contains(id));
        if s.selected.len() > 3 {
            s.selected.truncate(3);
        }
        let prev = s.prev_turn.replace(turn);
        if prev.is_some() && prev != Some(turn) && turn == seat_me && !finished {
            play_se("turn");
        }
        if finished {
            let code = view
                .get("code")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_string();
            if s.finish_key.as_deref() != Some(code.as_str()) {
                s.finish_key = Some(code);
                play_se(if your_rank == Some(1) { "win" } else { "click" });
            }
        }
        let reveal_key = last_reveal.as_ref().map(|r| {
            let cards: Vec<String> = arr(r, "cards")
                .iter()
                .map(|v| v.as_i64().unwrap_or(0).to_string())
                .collect();
            format!(
                "{}:{}:{}:{}",
                gi(r, "challenger"),
                gi(r, "seat"),
                cards.join(","),
                gnull(r, "taker").map(|t| t.to_string()).unwrap_or_default()
            )
        });
        match (&reveal_key, s.reveal_seen) {
            (Some(key), true) => {
                if s.reveal_key.as_deref() != Some(key.as_str()) {
                    play_se("draw");
                }
                s.reveal_key = Some(key.clone());
            }
            (Some(key), false) => {
                s.reveal_key = Some(key.clone());
                s.reveal_seen = true;
            }
            _ => {}
        }
    }

    let name_of = |seat: i64| -> String {
        for p in arr(&state, "players") {
            if gi(&p, "seat") == seat {
                if let Some(n) = p.get("name").and_then(|v| v.as_str()) {
                    return n.to_string();
                }
            }
        }
        format!("プレイヤー{}", seat + 1)
    };

    let my_turn = !finished && turn == seat_me;
    let can_challenge = my_turn
        && last_play
            .as_ref()
            .map(|lp| gi(lp, "seat") != seat_me)
            .unwrap_or(false);
    let i_am_candidate = candidate == Some(seat_me);

    let root = el("div");

    // ステータス
    let status_text = if finished {
        match your_rank {
            Some(r) => format!("結果: あなたは {} 位です。", r),
            None => "対戦が終了しました。".to_string(),
        }
    } else if i_am_candidate {
        "あなたは上がり候補です。次の人がチャレンジしなければ上がり確定です。".to_string()
    } else if my_turn {
        if can_challenge {
            let lp = last_play.as_ref().unwrap();
            format!(
                "{}の宣言「{}を{}枚」にチャレンジできます。出さずにチャレンジするか、そのままカードを出してください。",
                name_of(gi(lp, "seat")),
                rank_label(gi(lp, "rank")),
                gi(lp, "count")
            )
        } else {
            format!(
                "あなたの手番です。「{}」の宣言で1〜3枚出してください（中身は自由です）。",
                rank_label(expected_rank)
            )
        }
    } else {
        format!("{}の手番です。", name_of(turn))
    };
    let status = elc(
        "p",
        if my_turn {
            "classic-status juice-pulse"
        } else {
            "classic-status"
        },
    );
    status.set_attribute("role", "status").ok();
    status.set_text_content(Some(&status_text));
    push(&root, &status);

    // 他プレイヤー＋場の山
    let members = els(
        "div",
        "",
        "display:flex;gap:8px;flex-wrap:wrap;margin-bottom:12px",
    );
    for o in arr(&state, "others") {
        let seat = gi(&o, "seat");
        let chip = els(
            "span",
            "",
            &format!(
                "border:1px solid #cbd5e1;border-radius:999px;padding:3px 10px;font-size:13px;background:{}",
                if turn == seat && !finished { "#fef3c7" } else { "#ffffff" }
            ),
        );
        let mut label = format!(
            "{}: 残り{}枚",
            o.get("name").and_then(|v| v.as_str()).unwrap_or(""),
            gi(&o, "count")
        );
        if gb(&o, "candidate") {
            label.push_str("（上がり候補）");
        }
        if let Some(r) = gnull(&o, "rank") {
            label.push_str(&format!("（{}位）", r));
        }
        if gb(&o, "left") {
            label.push_str("（退出）");
        }
        chip.set_text_content(Some(&label));
        push(&members, &chip);
    }
    let pile_chip = els(
        "span",
        "",
        "border:1px solid #cbd5e1;border-radius:999px;padding:3px 10px;font-size:13px;background:#f8fafc",
    );
    pile_chip.set_text_content(Some(&format!("場の山 {}枚", gi(&state, "pileCount"))));
    push(&members, &pile_chip);
    push(&root, &members);

    // 場の宣言
    let declare = els(
        "div",
        "",
        "border:1px solid #e2e8f0;border-radius:10px;padding:10px;background:#f8fafc;margin-bottom:12px;font-size:14px",
    );
    declare.set_attribute("role", "group").ok();
    declare.set_attribute("aria-label", "場の宣言").ok();
    if let Some(lp) = &last_play {
        push(
            &declare,
            &elt(
                "span",
                "",
                &format!(
                    "最新の宣言: {} が「{}を {} 枚」と宣言（伏せ札）",
                    name_of(gi(lp, "seat")),
                    rank_label(gi(lp, "rank")),
                    gi(lp, "count")
                ),
            ),
        );
    } else {
        push(
            &declare,
            &elt("span", "muted", "場に宣言はまだありません。"),
        );
    }
    if !finished {
        let next = els("span", "", "display:block;margin-top:4px");
        let mut text = format!("次の宣言ランク: {}", rank_label(expected_rank));
        if let Some(c) = candidate {
            text.push_str(&format!(" ・ {} が上がり候補です", name_of(c)));
        }
        // 原本はランク部分だけ <strong>。ここでは行全体を1テキストで出す。
        next.set_text_content(Some(&text));
        push(&declare, &next);
    }
    push(&root, &declare);

    // チャレンジの開示結果
    if let Some(reveal) = &last_reveal {
        let block = els(
            "div",
            "juice-slide",
            "border:1px solid #f59e0b;border-radius:10px;padding:10px;background:#fffbeb;margin-bottom:12px;font-size:14px",
        );
        block.set_attribute("role", "group").ok();
        block
            .set_attribute("aria-label", "チャレンジの開示結果")
            .ok();
        let honest = gb(reveal, "honest");
        let mut text = format!(
            "{} のチャレンジ: {}の宣言は{}。",
            name_of(gi(reveal, "challenger")),
            name_of(gi(reveal, "seat")),
            if honest {
                "本当でした"
            } else {
                "嘘でした"
            }
        );
        match gnull(reveal, "taker") {
            Some(t) => text.push_str(&format!("場の山は {} が引き取りました。", name_of(t))),
            None => text.push_str("場の山は破棄されました。"),
        }
        let p = els("p", "", "margin:0 0 6px");
        p.set_text_content(Some(&text));
        push(&block, &p);
        let cards_wrap = els("div", "", "display:flex;gap:6px;flex-wrap:wrap");
        for id_v in arr(reveal, "cards") {
            let id = id_v.as_i64().unwrap_or(0);
            let chip = els(
                "span",
                "juice-flip",
                "border:1px solid #94a3b8;border-radius:6px;background:#fff;padding:3px 6px",
            );
            push(&chip, &card_face(id, true));
            push(&cards_wrap, &chip);
        }
        push(&block, &cards_wrap);
        push(&root, &block);
    }

    // 自分の手札（2D）
    let mut h_text = format!("あなたの手札（{}枚）", your_hand.len());
    if let Some(r) = your_rank {
        h_text.push_str(&format!(" ・ {}位確定", r));
    }
    let h = els("h2", "", "font-size:15px;margin:8px 0");
    h.set_text_content(Some(&h_text));
    push(&root, &h);

    let selected = st.borrow().selected.clone();
    let hand_wrap = els(
        "div",
        "",
        "display:flex;flex-wrap:wrap;gap:6px;margin-bottom:12px",
    );
    for id in &your_hand {
        let id = *id;
        let is_sel = selected.contains(&id);
        let b = btn("", "");
        set_style(
            &b,
            &format!(
                "border:{};border-radius:8px;background:{};padding:5px 7px;cursor:{};box-shadow:0 1px 2px rgba(0,0,0,0.08)",
                if is_sel { "2px solid #d97706" } else { "1px solid #cbd5e1" },
                if is_sel { "#fffbeb" } else { "#ffffff" },
                if my_turn { "pointer" } else { "default" }
            ),
        );
        if !my_turn {
            b.set_disabled(true);
        }
        b.set_attribute("aria-pressed", if is_sel { "true" } else { "false" })
            .ok();
        b.set_attribute(
            "aria-label",
            &format!("{}の{}", SUITS[card_suit(id)], rank_label(card_rank(id))),
        )
        .ok();
        push(&b, &card_face(id, false));
        let st2 = st.clone();
        on_click(&b, move || {
            // 原本 toggleCard（手番チェックはボタンの disabled と同じ条件）
            play_se("select");
            {
                let mut s = st2.borrow_mut();
                if let Some(pos) = s.selected.iter().position(|c| *c == id) {
                    s.selected.remove(pos);
                } else if s.selected.len() < 3 {
                    s.selected.push(id);
                }
            }
            render_inner(&st2);
        });
        push(&hand_wrap, &b);
    }
    if your_hand.is_empty() {
        let span = els("span", "muted", "font-size:13px");
        span.set_text_content(Some("手札はありません。"));
        push(&hand_wrap, &span);
    }
    push(&root, &hand_wrap);

    // アクション
    if my_turn {
        let controls = elc("div", "classic-controls");
        controls.set_attribute("role", "group").ok();
        controls.set_attribute("aria-label", "アクション").ok();
        if can_challenge {
            let challenge_btn = btn("classic-btn", "チャレンジする");
            set_style(
                &challenge_btn,
                "border-color:#dc2626;color:#dc2626;font-weight:700",
            );
            let room2 = room.clone();
            on_click(&challenge_btn, move || {
                play_se("play");
                room2.move_action(json!({ "type": "challenge" }));
            });
            push(&controls, &challenge_btn);
        }
        let play_btn = btn(
            "classic-btn classic-btn-active",
            &format!(
                "「{}を{}枚」と宣言して出す",
                rank_label(expected_rank),
                selected.len()
            ),
        );
        if selected.is_empty() {
            play_btn.set_disabled(true);
        }
        {
            let room2 = room.clone();
            let st2 = st.clone();
            on_click(&play_btn, move || {
                let cards = st2.borrow().selected.clone();
                if cards.is_empty() {
                    return;
                }
                play_se("play");
                room2.move_action(json!({ "type": "play", "cards": cards }));
                st2.borrow_mut().selected.clear();
            });
        }
        push(&controls, &play_btn);
        push(&root, &controls);
    }

    // 終了時の結果
    if finished {
        let block = els("div", "juice-slide", "margin-top:12px");
        let h = els("h2", "", "font-size:15px;margin:8px 0");
        if your_rank == Some(1) {
            h.set_attribute("class", "juice-pulse").ok();
        }
        h.set_text_content(Some("結果"));
        push(&block, &h);
        let list = els("ul", "", "margin:0;padding-left:18px");
        let others = arr(&state, "others");
        for p in arr(&state, "players") {
            let seat = gi(&p, "seat");
            let other = others.iter().find(|o| gi(o, "seat") == seat).cloned();
            let (rank, left) = if seat == seat_me {
                (your_rank, false)
            } else {
                (
                    other.as_ref().and_then(|o| gnull(o, "rank")),
                    other.as_ref().map(|o| gb(o, "left")).unwrap_or(false),
                )
            };
            let mut label = format!(
                "{}: {}",
                p.get("name").and_then(|v| v.as_str()).unwrap_or(""),
                if left {
                    "退出".to_string()
                } else if let Some(r) = rank {
                    format!("{}位", r)
                } else {
                    "—".to_string()
                }
            );
            if rank == Some(1) {
                label.push_str(" （1位）");
            }
            let li = el("li");
            li.set_text_content(Some(&label));
            push(&list, &li);
        }
        push(&block, &list);
        push(&block, &elt("p", "muted", "再戦は下のボタンからどうぞ。"));
        push(&root, &block);
    }

    // ログ（末尾6件、時系列順＝原本どおり）
    let log = arr(&state, "log");
    if !log.is_empty() {
        let list = els(
            "ul",
            "",
            "margin-top:12px;padding-left:18px;font-size:13px;color:#475569",
        );
        list.set_attribute("role", "log").ok();
        list.set_attribute("aria-label", "進行ログ").ok();
        for entry in log.iter().rev().take(6).collect::<Vec<_>>().iter().rev() {
            let seat = gi(entry, "seat");
            let text = match entry.get("kind").and_then(|v| v.as_str()).unwrap_or("") {
                "play" => format!(
                    "{} が「{}を{}枚」と宣言した",
                    name_of(seat),
                    rank_label(gnull(entry, "rank").unwrap_or(1)),
                    gi(entry, "count")
                ),
                "challenge" => format!(
                    "{} がチャレンジ（宣言は{}だった）",
                    name_of(seat),
                    if gb(entry, "honest") { "本当" } else { "嘘" }
                ),
                "take" => format!(
                    "{} が場の山 {}枚を引き取った",
                    name_of(seat),
                    gi(entry, "count")
                ),
                "finish" => format!("{} が上がった", name_of(seat)),
                "last" => format!("{} が最後まで残った", name_of(seat)),
                _ => format!("{} が退出した", name_of(seat)),
            };
            let li = el("li");
            li.set_text_content(Some(&text));
            push(&list, &li);
        }
        push(&root, &list);
    }

    push(
        &root,
        &elt(
            "p",
            "",
            "ルール: 手番のランク（A→2→…→K の順）を宣言して伏せ札を1〜3枚出します。中身は宣言と違っても構いません。次の人は出す前にチャレンジでき、嘘なら出した人、本当ならチャレンジした人が場の山を全部引き取ります。手札を出し切ると上がり候補になり、次の人がチャレンジせずに出せば上がり確定です。",
        ),
    );
    // 原本のルール文は style fontSize:13, color:#475569, marginTop:10
    if let Some(last_child) = root.last_element_child() {
        set_style(&last_child, "font-size:13px;color:#475569;margin-top:10px");
    }

    push(&area, &root);
}
