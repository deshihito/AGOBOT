//! テキサスポーカー簡易版の盤面（原本: web/app/games/texas/TexasClient.tsx）。
//!
//! view.state の契約（サーバー側 view_for）:
//!   自分の手札は yourCards、他人の手札は枚数（cardCount）だけが見える。
//!   共通カードは board に現在のストリートで公開された分だけ入る。
//!   phase betting/handEnd/finished、street、pot、turn/yourTurn/callAmount、
//!   lastResult（showdown 時は hands が開示）、standings、log が届く。
//! ルールはレイズなしの簡易版: アンティ10点＋各ストリート固定10点、全5ハンド。
//!   アクションは { type: "act", move: "call" | "fold" } と { type: "next" } のみで、
//!   ベット額入力・チェック・レイズは原本にもサーバー契約にも存在しない。
//! 原本は three.js の TexasScene3D を主にし、WebGL が使えない場合に
//! 2D テーブルへフォールバックする。本移植はその 2D テーブルを正とする。

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, state, GameBoard};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

#[derive(Default)]
pub struct TexasBoard {
    prev_your_turn: bool,
    finish_key: Option<String>,
}

impl GameBoard for TexasBoard {
    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state) = state(view) else {
            push(area, &elt("p", "og-notice", "対戦の開始を待っています…"));
            return;
        };
        let state = state.clone();
        let seat_me = my_seat(view);
        let phase = gs(&state, "phase");
        let finished = gb(&state, "finished") || phase == "finished";
        let your_turn = gb(&state, "yourTurn");
        let hand_number = gi(&state, "handNumber");
        let players = arr(&state, "players");
        let name_of = |seat: i64| -> String {
            if seat == seat_me {
                return "あなた".to_string();
            }
            players
                .iter()
                .find(|p| gi(p, "seat") == seat)
                .map(|p| gs(p, "name").to_string())
                .unwrap_or_else(|| format!("プレイヤー{}", seat + 1))
        };
        let me = players.iter().find(|p| gi(p, "seat") == seat_me).cloned();

        // --- SE（原本の useEffect 群） ---
        {
            let was = self.prev_your_turn;
            self.prev_your_turn = your_turn;
            if !was && your_turn {
                play_se("turn");
            }
            if finished {
                let code = view
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if self.finish_key.as_deref() != Some(code.as_str()) {
                    self.finish_key = Some(code);
                    let my_rank = arr(&state, "standings")
                        .iter()
                        .find(|row| gi(row, "seat") == seat_me)
                        .map(|row| gi(row, "rank"));
                    play_se(if my_rank == Some(1) { "win" } else { "lose" });
                }
            }
        }

        let root = elc("div", "og-game og-texas");

        // バナー
        let last_result = state.get("lastResult").cloned().unwrap_or(Value::Null);
        let banner_text = if finished {
            "対戦終了".to_string()
        } else if phase == "handEnd" {
            format!(
                "ハンド {} 終了",
                if last_result.is_null() {
                    hand_number
                } else {
                    gi(&last_result, "hand")
                }
            )
        } else if your_turn {
            "あなたの手番です。参加するかフォールドを選んでください。".to_string()
        } else {
            match state.get("turn") {
                Some(t) if !t.is_null() => {
                    format!("{} の手番です（待機中）", name_of(t.as_i64().unwrap_or(-1)))
                }
                _ => "進行中です".to_string(),
            }
        };
        let banner = elc(
            "div",
            &format!(
                "og-turn-banner{}",
                if your_turn {
                    " og-turn-mine juice-pulse"
                } else {
                    ""
                }
            ),
        );
        banner.set_attribute("role", "status").ok();
        banner.set_attribute("aria-live", "polite").ok();
        push(&banner, &elt("span", "", &banner_text));
        push(&root, &banner);

        // ステータス行
        let street_label = match gs(&state, "street") {
            "flop" => "フロップ",
            "turn" => "ターン",
            "river" => "リバー",
            _ => "プリフロップ",
        };
        let mut status = format!(
            "ハンド {} / {} ・ {} ・ ポット {} 点",
            hand_number,
            gi(&state, "totalHands"),
            street_label,
            gi(&state, "pot")
        );
        if let Some(m) = &me {
            status.push_str(&format!(" ・ あなたのチップ {} 点", gi(m, "chips")));
        }
        push(&root, &elt("p", "og-status-line", &status));

        // プレイヤー一覧
        let members = elc("div", "og-members");
        members.set_attribute("aria-label", "プレイヤー").ok();
        for p in &players {
            let seat = gi(p, "seat");
            let is_turn = gb(p, "isTurn");
            let m = elc(
                "div",
                &format!("og-member{}", if is_turn { " og-member-turn" } else { "" }),
            );
            let mut name = gs(p, "name").to_string();
            if seat == seat_me {
                name.push_str("（あなた）");
            }
            if is_turn {
                name.push_str("（手番）");
            }
            push(&m, &elt("span", "og-member-name", &name));
            let meta = if gb(p, "left") {
                "退出".to_string()
            } else if !gb(p, "inHand") {
                if phase == "finished" {
                    format!("{} 点", gi(p, "chips"))
                } else if gi(p, "chips") <= 0 {
                    "脱落".to_string()
                } else {
                    "不参加".to_string()
                }
            } else if gb(p, "folded") {
                format!("フォールド ・ {} 点", gi(p, "chips"))
            } else {
                format!(
                    "{} 点 ・ 出した合計 {} 点{}",
                    gi(p, "chips"),
                    gi(p, "committed"),
                    if gb(p, "allIn") {
                        " ・ オールイン"
                    } else {
                        ""
                    }
                )
            };
            push(&m, &elt("span", "og-member-meta", &meta));
            // 他人の伏せ札（枚数だけ）
            if gb(p, "inHand") && !gb(p, "folded") && seat != seat_me {
                let backs = els("span", "", "display:inline-flex;gap:4px;margin-top:4px");
                for _ in 0..gi(p, "cardCount") {
                    let back = els(
                        "span",
                        "",
                        "display:inline-block;width:16px;height:22px;border-radius:3px;border:1px solid #7a4a21;background:repeating-linear-gradient(45deg, #a33b32 0 4px, #93332b 4px 8px)",
                    );
                    back.set_attribute("aria-hidden", "true").ok();
                    push(&backs, &back);
                }
                push(&m, &backs);
            }
            push(&members, &m);
        }
        push(&root, &members);

        // --- 2D テーブル（共通カード＋自分の手札） ---
        push(&root, &table_2d(&state, &me, hand_number));

        // アクション
        if phase == "betting" && your_turn {
            let section = el("section");
            section.set_attribute("aria-label", "アクション").ok();
            section.set_attribute("style", "margin-top:14px").ok();
            let row = els("div", "", "display:flex;gap:8px;flex-wrap:wrap");
            let call_amount = gi(&state, "callAmount");
            let call_label = match &me {
                Some(m) if gi(m, "chips") <= call_amount && call_amount < 10 => {
                    format!("オールイン（残り {call_amount} 点）")
                }
                _ => format!("参加する（{call_amount} 点）"),
            };
            let call_b = btn("og-btn og-btn-primary", &call_label);
            call_b
                .set_attribute("style", "min-height:48px;padding:10px 18px")
                .ok();
            if room.busy() {
                call_b.set_disabled(true);
            }
            let room2 = room.clone();
            on_click(&call_b, move || {
                play_se("play");
                room2.move_action(json!({ "type": "act", "move": "call" }));
            });
            push(&row, &call_b);
            let fold_b = btn("og-btn", "フォールド");
            fold_b
                .set_attribute("style", "min-height:48px;padding:10px 18px")
                .ok();
            if room.busy() {
                fold_b.set_disabled(true);
            }
            let room2 = room.clone();
            on_click(&fold_b, move || {
                play_se("play");
                room2.move_action(json!({ "type": "act", "move": "fold" }));
            });
            push(&row, &fold_b);
            push(&section, &row);
            push(
                &section,
                &elt("p", "og-muted", "簡易版のためレイズはありません。"),
            );
            push(&root, &section);
        }

        // ハンド結果
        if phase == "handEnd" && !last_result.is_null() {
            let section = elc("section", "og-result juice-slide");
            section.set_attribute("aria-label", "ハンド結果").ok();
            section.set_attribute("style", "margin-top:14px").ok();
            let h = el("h2");
            h.set_text_content(Some(&format!("ハンド {} の結果", gi(&last_result, "hand"))));
            push(&section, &h);
            let winners = arr(&last_result, "winners");
            let win_text = if winners.is_empty() {
                "勝者はいませんでした。".to_string()
            } else {
                let names: Vec<String> = winners
                    .iter()
                    .filter_map(|v| v.as_i64())
                    .map(&name_of)
                    .collect();
                format!(
                    "勝者: {}（ポット {} 点）",
                    names.join("、"),
                    gi(&last_result, "amount")
                )
            };
            push(&section, &elt("p", "og-status-line", &win_text));
            if gb(&last_result, "showdown") {
                if let Some(hands) = last_result.get("hands").and_then(|v| v.as_object()) {
                    let list = elc("ul", "og-result-list");
                    for (seat_str, info) in hands {
                        let seat: i64 = seat_str.parse().unwrap_or(-1);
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
                            &elt(
                                "span",
                                "",
                                &format!("{}: {}", name_of(seat), gs(info, "name")),
                            ),
                        );
                        let cards = els("span", "", "display:inline-flex;gap:4px;margin-left:8px");
                        for c in arr(info, "cards") {
                            if let Some(id) = c.as_i64() {
                                let card = card_face(id);
                                card.set_attribute(
                                    "style",
                                    "transform:scale(0.8);transform-origin:center",
                                )
                                .ok();
                                push(&cards, &card);
                            }
                        }
                        push(&li, &cards);
                        push(&list, &li);
                    }
                    push(&section, &list);
                }
            }
            let next_b = btn("og-btn og-btn-primary", "次のハンドへ");
            next_b
                .set_attribute("style", "min-height:48px;margin-top:8px")
                .ok();
            if room.busy() {
                next_b.set_disabled(true);
            }
            let room2 = room.clone();
            on_click(&next_b, move || {
                room2.move_action(json!({ "type": "next" }));
            });
            push(&section, &next_b);
            push(
                &section,
                &elt(
                    "p",
                    "og-muted",
                    "しばらくすると自動で次のハンドが始まります。",
                ),
            );
            push(&root, &section);
        }

        // 最終結果
        if finished {
            let standings = arr(&state, "standings");
            if !standings.is_empty() {
                let section = elc("section", "og-result juice-slide");
                section.set_attribute("aria-label", "最終結果").ok();
                section.set_attribute("style", "margin-top:14px").ok();
                let h = elc("h2", "juice-pulse");
                h.set_text_content(Some("最終結果"));
                push(&section, &h);
                let list = elc("ol", "og-result-list");
                let mut sorted = standings.clone();
                sorted.sort_by(|a, b| {
                    gi(a, "rank")
                        .cmp(&gi(b, "rank"))
                        .then(gi(a, "seat").cmp(&gi(b, "seat")))
                });
                for s in &sorted {
                    let seat = gi(s, "seat");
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
                        &elt("span", "og-result-rank", &format!("{}位", gi(s, "rank"))),
                    );
                    push(
                        &li,
                        &elt(
                            "span",
                            "",
                            &format!("{} ・ {} 点", name_of(seat), gi(s, "chips")),
                        ),
                    );
                    if seat == seat_me {
                        push(&li, &elt("span", "og-badge", "あなた"));
                    }
                    push(&list, &li);
                }
                push(&section, &list);
                push(&root, &section);
            }
        }

        // ログ（直近8件を新しい順）
        let log = arr(&state, "log");
        if !log.is_empty() {
            let section = elc("section", "og-log");
            section.set_attribute("aria-label", "対戦ログ").ok();
            section.set_attribute("style", "margin-top:14px").ok();
            let h = el("h2");
            h.set_text_content(Some("ログ"));
            push(&section, &h);
            let list = elc("ul", "og-log-list");
            for entry in log.iter().rev().take(8) {
                push(&list, &elt("li", "", &log_text(entry, &name_of)));
                let _ = entry;
            }
            push(&section, &list);
            push(&root, &section);
        }

        let note = els("p", "og-muted", "margin-top:12px");
        note.set_text_content(Some(
            "簡易版ルール: 全5ハンド、各ハンドのアンティ10点＋ストリートごとに固定10点（レイズなし）。チップ0で脱落し、5ハンド終了時点のチップで順位が決まります。",
        ));
        push(&root, &note);

        push(area, &root);
    }
}

/// 2D テーブル（原本 table2d: 共通カード＋自分の手札）。
fn table_2d(state: &Value, me: &Option<Value>, hand_number: i64) -> Element {
    let frag = el("div");
    // 共通カード
    let board_sec = el("section");
    board_sec.set_attribute("aria-label", "共通カード").ok();
    board_sec.set_attribute("style", "margin-top:14px").ok();
    push(&board_sec, &elt("p", "og-status-line", "共通カード"));
    let row = els("div", "", "display:flex;gap:6px;flex-wrap:wrap");
    let board = arr(state, "board");
    for i in 0..5 {
        match board.get(i).and_then(|v| v.as_i64()) {
            Some(id) => push(&row, &card_face(id)),
            None => {
                let empty = els(
                    "span",
                    "",
                    "display:inline-flex;align-items:center;justify-content:center;width:52px;height:72px;border-radius:8px;border:2px dashed var(--line);color:var(--muted);font-size:12px",
                );
                empty.set_attribute("aria-hidden", "true").ok();
                empty.set_text_content(Some("?"));
                push(&row, &empty);
            }
        }
    }
    push(&board_sec, &row);
    push(&frag, &board_sec);

    // 自分の手札
    let hand_sec = el("section");
    hand_sec.set_attribute("aria-label", "あなたの手札").ok();
    hand_sec.set_attribute("style", "margin-top:14px").ok();
    push(&hand_sec, &elt("p", "og-status-line", "あなたの手札"));
    let hand = elc("div", "og-hand");
    hand.set_attribute("role", "group").ok();
    hand.set_attribute("aria-label", "あなたの手札").ok();
    let your_cards = arr(state, "yourCards");
    for c in &your_cards {
        if let Some(id) = c.as_i64() {
            push(&hand, &card_face(id));
        }
    }
    if your_cards.is_empty() {
        let not_in = me.as_ref().map(|m| !gb(m, "inHand")).unwrap_or(false);
        push(
            &hand,
            &elt(
                "span",
                "og-status-line",
                if not_in {
                    "このハンドは不参加です。"
                } else {
                    "配られていません。"
                },
            ),
        );
    }
    let _ = hand_number;
    push(&hand_sec, &hand);
    push(&frag, &hand_sec);
    frag
}

const SUIT_GLYPHS: [&str; 4] = ["♠", "♥", "♦", "♣"];
const SUIT_NAMES: [&str; 4] = ["スペード", "ハート", "ダイヤ", "クラブ"];

fn is_red(id: i64) -> bool {
    let suit = id / 13;
    suit == 1 || suit == 2
}

fn rank_label(id: i64) -> String {
    match (id % 13) + 1 {
        1 => "A".to_string(),
        11 => "J".to_string(),
        12 => "Q".to_string(),
        13 => "K".to_string(),
        n => n.to_string(),
    }
}

fn card_face(id: i64) -> Element {
    let suit = (id / 13).clamp(0, 3) as usize;
    let card = elc(
        "span",
        &format!(
            "og-card juice-flip{}",
            if is_red(id) { " og-card-red" } else { "" }
        ),
    );
    card.set_attribute("role", "img").ok();
    card.set_attribute(
        "aria-label",
        &format!("{}の{}", SUIT_NAMES[suit], rank_label(id)),
    )
    .ok();
    let face = elc("span", "og-card-face");
    push(&face, &elt("span", "og-card-suit", SUIT_GLYPHS[suit]));
    push(&face, &elt("span", "og-card-rank", &rank_label(id)));
    push(&card, &face);
    card
}

fn log_text<F: Fn(i64) -> String>(entry: &Value, name_of: &F) -> String {
    let seat_name = entry
        .get("seat")
        .and_then(|v| v.as_i64())
        .map(name_of)
        .unwrap_or_else(|| "?".to_string());
    match gs(entry, "kind") {
        "hand" => format!("―― ハンド {} 開始（アンティ10点） ――", gi(entry, "hand")),
        "call" => format!("{} が {} 点で参加", seat_name, gi(entry, "amount")),
        "fold" => format!("{} がフォールド", seat_name),
        "win" => {
            if gb(entry, "showdown") {
                format!(
                    "{} が {} で {} 点を獲得",
                    seat_name,
                    gs(entry, "handName"),
                    gi(entry, "amount")
                )
            } else {
                format!(
                    "{} が {} 点を獲得（他全員フォールド）",
                    seat_name,
                    gi(entry, "amount")
                )
            }
        }
        "left" => format!("{} が退出しました", seat_name),
        _ => String::new(),
    }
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
