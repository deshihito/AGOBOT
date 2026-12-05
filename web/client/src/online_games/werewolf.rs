//! 人狼の盤面（原本: web/app/games/werewolf/WerewolfClient.tsx）。
//!
//! view.state の契約（サーバー側 view_for）:
//!   phase night/day/vote/finished、dayCount、you{role, alive}
//!   players[]: seat/name/alive、role は終了時か開示済みのときだけ付く（秘匿）
//!   wolves は自分が人狼のときだけ届く。night.seerResults は占い師の自分だけ。
//!   day{endsAt, readySeats, readyCount, aliveCount}、vote{submitted, votedCount, aliveCount, revote}
//! アクション: { type: "nightAction", target } / { type: "ready" } / { type: "vote", target }。
//!   対象は自分を選べない（全役職共通、狩人の護衛も自分は対象外）。
//! 作成オプション: discussionSec（60/120/180、既定 120）を create_options で出す。
//! 原本に 3D シーンは無く、2D 盤面のみ。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{Element, HtmlSelectElement};

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, el, elc, elt, on_click, push};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

const DISCUSSION_OPTIONS: [i64; 3] = [60, 120, 180];
#[allow(dead_code)] // 原本の既定値（サーバー側が正、照合用に保持）
const DEFAULT_DISCUSSION_SEC: i64 = 120;

fn role_meta(role: &str) -> (&'static str, &'static str, &'static str) {
    match role {
        "wolf" => (
            "人狼",
            "og-role-wolf",
            "毎夜、村人1人を襲撃します。昼は村人のふりをして生き残ってください。",
        ),
        "seer" => (
            "占い師",
            "og-role-seer",
            "毎夜、1人が人狼かどうかを占えます。結果はあなただけが見られます。",
        ),
        "hunter" => (
            "狩人",
            "og-role-hunter",
            "毎夜、1人を人狼の襲撃から護衛します。",
        ),
        _ => (
            "村人",
            "og-role-villager",
            "特殊な力はありません。議論と投票で人狼を見つけ出してください。",
        ),
    }
}

#[derive(Default)]
struct Ww2State {
    prev_phase: Option<String>,
    finish_key: Option<String>,
}

#[derive(Default)]
pub struct WerewolfBoard {
    inner: Rc<RefCell<Ww2State>>,
    discussion_sec: Rc<RefCell<i64>>,
}

impl GameBoard for WerewolfBoard {
    fn tick(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        // 議論タイマーの更新のため、最新ビューで描き直す（原本の1秒時計相当）。
        self.render(area, view, room);
    }

    fn create_options(&mut self, container: &Element, _room: &RoomHandle) {
        let label = elc("label", "og-field");
        push(&label, &elt("span", "", "議論時間"));
        let select = el("select")
            .dyn_into::<HtmlSelectElement>()
            .expect("select");
        select.set_attribute("class", "og-input").ok();
        select.set_name("discussionSec");
        for sec in DISCUSSION_OPTIONS {
            let opt = el("option");
            opt.set_attribute("value", &sec.to_string()).ok();
            opt.set_text_content(Some(&format!("{sec}秒")));
            push(&select, &opt);
        }
        select.set_value(&self.discussion_sec.borrow().to_string());
        {
            let store = self.discussion_sec.clone();
            let sel2 = select.clone();
            let closure = Closure::wrap(Box::new(move || {
                if let Ok(n) = sel2.value().parse::<i64>() {
                    if DISCUSSION_OPTIONS.contains(&n) {
                        *store.borrow_mut() = n;
                    }
                }
            }) as Box<dyn FnMut()>);
            select
                .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
        }
        push(&label, &select);
        push(container, &label);
    }

    fn create_options_value(&self) -> Option<Value> {
        Some(json!({ "discussionSec": *self.discussion_sec.borrow() }))
    }

    fn render(&mut self, area: &Element, view: &Value, room: &RoomHandle) {
        clear(area);
        let Some(state) = state(view) else {
            push(area, &elt("p", "og-notice", "対戦の開始を待っています…"));
            return;
        };
        let state = state.clone();
        let seat_me = my_seat(view);
        let phase = gs(&state, "phase").to_string();
        let day_count = gi(&state, "dayCount");
        let you = state.get("you").cloned().unwrap_or(Value::Null);
        let my_role = gs(&you, "role").to_string();
        let i_am_alive = gb(&you, "alive");
        let players = arr(&state, "players");
        let name_of = |seat: i64| -> String {
            players
                .iter()
                .find(|p| gi(p, "seat") == seat)
                .map(|p| gs(p, "name").to_string())
                .unwrap_or_else(|| format!("プレイヤー{}", seat + 1))
        };

        // --- SE（原本の useEffect 群） ---
        {
            let mut s = self.inner.borrow_mut();
            let prev = s.prev_phase.take();
            if prev.is_some() && prev.as_deref() != Some(phase.as_str()) && phase != "finished" {
                play_se("turn");
            }
            s.prev_phase = Some(phase.clone());
            if phase == "finished" {
                let code = view
                    .get("code")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
                    .to_string();
                if s.finish_key.as_deref() != Some(code.as_str()) {
                    s.finish_key = Some(code);
                    let i_am_wolf = my_role == "wolf";
                    let won = (gs(&state, "winner") == "wolf") == i_am_wolf;
                    play_se(if won { "win" } else { "lose" });
                }
            }
        }

        let root = elc("div", "og-game og-werewolf");

        // フェーズバナー
        let vote = state.get("vote").cloned().unwrap_or(Value::Null);
        let phase_label = match phase.as_str() {
            "night" => format!("{day_count}日目 夜"),
            "day" => format!("{day_count}日目 昼"),
            "vote" => format!(
                "{day_count}日目 投票{}",
                if gb(&vote, "revote") {
                    "（再投票）"
                } else {
                    ""
                }
            ),
            _ => "対戦終了".to_string(),
        };
        let day = state.get("day").cloned().unwrap_or(Value::Null);
        let remaining_sec: Option<i64> = if phase == "day" {
            day.get("endsAt")
                .and_then(|v| v.as_f64())
                .map(|ends| ((ends - now_ms()) / 1000.0).ceil().max(0.0) as i64)
        } else {
            None
        };
        let banner = elc(
            "div",
            &format!("og-phase-banner og-phase-{phase} juice-slide"),
        );
        banner.set_attribute("role", "status").ok();
        banner.set_attribute("aria-live", "polite").ok();
        push(&banner, &elt("span", "og-phase-title", &phase_label));
        if let Some(sec) = remaining_sec {
            push(
                &banner,
                &elt("span", "og-timer", &format!("残り {}", format_clock(sec))),
            );
        }
        push(&root, &banner);

        // 前夜・前回の結果
        if phase != "finished" {
            if let Some(lnr) = state.get("lastNightResult").filter(|v| !v.is_null()) {
                let msg = match lnr.get("deadSeat") {
                    Some(v) if !v.is_null() => format!(
                        "昨夜、{} が襲撃されました。",
                        name_of(v.as_i64().unwrap_or(-1))
                    ),
                    _ => "昨夜は誰も襲撃されませんでした。".to_string(),
                };
                push(&root, &elt("p", "og-notice juice-slide", &msg));
            }
            if let Some(le) = state.get("lastExecution").filter(|v| !v.is_null()) {
                let msg = if gb(le, "tied") {
                    "前回の投票は同票で、処刑はありませんでした。".to_string()
                } else {
                    match le.get("deadSeat") {
                        Some(v) if !v.is_null() => format!(
                            "前回の投票で {} が処刑されました。",
                            name_of(v.as_i64().unwrap_or(-1))
                        ),
                        _ => "前回の投票で処刑はありませんでした。".to_string(),
                    }
                };
                push(&root, &elt("p", "og-notice juice-slide", &msg));
            }
        }

        // 自分の役職カード
        let (role_label, role_class, role_desc) = role_meta(&my_role);
        let wolves = arr(&state, "wolves");
        let card = elc("section", &format!("og-role-card {role_class} juice-pop"));
        card.set_attribute("aria-label", "あなたの役職").ok();
        push(&card, &elt("span", "og-role-label", "あなたの役職"));
        push(&card, &elt("span", "og-role-name", role_label));
        push(&card, &elt("span", "og-role-desc", role_desc));
        if !i_am_alive {
            push(
                &card,
                &elt(
                    "span",
                    "og-role-desc",
                    "あなたは死亡しています。対戦の行方を見守ってください。",
                ),
            );
        }
        if my_role == "wolf" {
            let allies: Vec<String> = wolves
                .iter()
                .filter_map(|v| v.as_i64())
                .filter(|s| *s != seat_me)
                .map(&name_of)
                .collect();
            push(
                &card,
                &elt(
                    "span",
                    "og-role-desc",
                    &if allies.is_empty() {
                        "人狼の仲間はいません（単独）。".to_string()
                    } else {
                        format!("人狼の仲間: {}", allies.join("、"))
                    },
                ),
            );
        }
        push(&root, &card);

        // プレイヤー一覧
        let grid = elc("div", "og-player-grid");
        grid.set_attribute("aria-label", "プレイヤー一覧").ok();
        for p in &players {
            let seat = gi(p, "seat");
            let alive = gb(p, "alive");
            let mut class = String::from("og-member");
            if !alive {
                class.push_str(" og-member-dead");
            }
            if seat == seat_me {
                class.push_str(" og-member-mine");
            }
            let m = elc("div", &class);
            let mut name = gs(p, "name").to_string();
            if seat == seat_me {
                name.push_str("（あなた）");
            }
            push(&m, &elt("span", "og-member-name", &name));
            let role = p.get("role").and_then(|v| v.as_str());
            let mut meta = if alive { "生存" } else { "死亡" }.to_string();
            if let Some(r) = role {
                if !alive || phase == "finished" {
                    meta.push_str(&format!(" / {}", role_meta(r).0));
                }
            }
            push(&m, &elt("span", "og-member-meta", &meta));
            push(&grid, &m);
        }
        push(&root, &grid);

        let night = state.get("night").cloned().unwrap_or(Value::Null);

        // ===== 夜 =====
        if phase == "night" {
            let panel = elc("section", "og-phase-panel juice-slide");
            panel.set_attribute("aria-label", "夜の行動").ok();
            if !i_am_alive || my_role == "villager" {
                push(
                    &panel,
                    &elt("p", "og-status-line", "夜が明けるのを待っています…"),
                );
            } else if gb(&night, "submitted") {
                push(
                    &panel,
                    &elt(
                        "p",
                        "og-status-line",
                        "提出済みです。夜が明けるのを待っています…",
                    ),
                );
            } else {
                let label = match my_role.as_str() {
                    "wolf" => "襲撃する相手",
                    "seer" => "占う相手",
                    "hunter" => "護衛する相手",
                    _ => "",
                };
                let h = el("h2");
                h.set_text_content(Some(&format!("{label}を選んでください")));
                push(&panel, &h);
                let targets = elc("div", "og-target-grid");
                for p in &players {
                    let seat = gi(p, "seat");
                    if !gb(p, "alive") || seat == seat_me {
                        continue;
                    }
                    if my_role == "wolf" && wolves.iter().any(|w| w.as_i64() == Some(seat)) {
                        continue;
                    }
                    if my_role != "wolf" && my_role != "seer" && my_role != "hunter" {
                        continue;
                    }
                    let b = btn("og-button", gs(p, "name"));
                    let room2 = room.clone();
                    on_click(&b, move || {
                        play_se("play");
                        room2.move_action(json!({ "type": "nightAction", "target": seat }));
                    });
                    push(&targets, &b);
                }
                push(&panel, &targets);
            }
            if my_role == "seer" {
                let results = arr(&night, "seerResults");
                if !results.is_empty() {
                    let hist = elc("div", "og-seer-history");
                    let h = el("h2");
                    h.set_text_content(Some("占い履歴"));
                    push(&hist, &h);
                    let list = elc("ul", "og-log-list");
                    for r in &results {
                        push(
                            &list,
                            &elt(
                                "li",
                                "",
                                &format!(
                                    "{}日目: {} は {}",
                                    gi(r, "day"),
                                    name_of(gi(r, "target")),
                                    if gb(r, "isWolf") {
                                        "人狼"
                                    } else {
                                        "人狼ではない"
                                    }
                                ),
                            ),
                        );
                    }
                    push(&hist, &list);
                    push(&panel, &hist);
                }
            }
            push(&root, &panel);
        }

        // ===== 昼（議論） =====
        if phase == "day" {
            let panel = elc("section", "og-phase-panel juice-slide");
            panel.set_attribute("aria-label", "昼の議論").ok();
            push(
                &panel,
                &elt(
                    "p",
                    "og-status-line",
                    &format!(
                        "話し合い中です。終了に同意: {} / {} 人",
                        gi(&day, "readyCount"),
                        gi(&day, "aliveCount")
                    ),
                ),
            );
            if let Some(sec) = remaining_sec {
                let t = elc("p", "og-timer");
                t.set_attribute("aria-live", "off").ok();
                t.set_text_content(Some(&format!("議論終了まで {}", format_clock(sec))));
                push(&panel, &t);
            }
            let already_ready = arr(&day, "readySeats")
                .iter()
                .any(|v| v.as_i64() == Some(seat_me));
            if i_am_alive {
                let actions = elc("div", "og-actions");
                let b = btn(
                    "og-button og-button-primary",
                    if already_ready {
                        "終了に同意済み"
                    } else {
                        "話し合いを終える"
                    },
                );
                if already_ready {
                    b.set_disabled(true);
                }
                let room2 = room.clone();
                on_click(&b, move || {
                    play_se("play");
                    room2.move_action(json!({ "type": "ready" }));
                });
                push(&actions, &b);
                push(&panel, &actions);
            } else {
                push(
                    &panel,
                    &elt(
                        "p",
                        "og-status-line",
                        "死亡しているため、議論の終了には参加できません。",
                    ),
                );
            }
            push(&root, &panel);
        }

        // ===== 投票 =====
        if phase == "vote" {
            let panel = elc("section", "og-phase-panel juice-slide");
            panel.set_attribute("aria-label", "投票").ok();
            if gb(&vote, "revote") {
                push(&panel, &elt("p", "og-notice", "同票のため再投票です。"));
            }
            push(
                &panel,
                &elt(
                    "p",
                    "og-status-line",
                    &format!(
                        "投票済み: {} / {} 人",
                        gi(&vote, "votedCount"),
                        gi(&vote, "aliveCount")
                    ),
                ),
            );
            if !i_am_alive {
                push(
                    &panel,
                    &elt(
                        "p",
                        "og-status-line",
                        "死亡しているため投票できません。結果を待っています…",
                    ),
                );
            } else if gb(&vote, "submitted") {
                push(
                    &panel,
                    &elt("p", "og-status-line", "投票済みです。結果を待っています…"),
                );
            } else {
                let h = el("h2");
                h.set_text_content(Some("処刑する相手に投票してください"));
                push(&panel, &h);
                let targets = elc("div", "og-target-grid");
                for p in &players {
                    let seat = gi(p, "seat");
                    if !gb(p, "alive") || seat == seat_me {
                        continue;
                    }
                    let b = btn("og-button", gs(p, "name"));
                    let room2 = room.clone();
                    on_click(&b, move || {
                        play_se("play");
                        room2.move_action(json!({ "type": "vote", "target": seat }));
                    });
                    push(&targets, &b);
                }
                push(&panel, &targets);
            }
            push(&root, &panel);
        }

        // ===== 終了 =====
        if phase == "finished" {
            let panel = elc("section", "og-result juice-slide");
            panel.set_attribute("aria-label", "対戦結果").ok();
            let winner = gs(&state, "winner");
            let h = elc("h2", "juice-pulse");
            h.set_text_content(Some(match winner {
                "wolf" => "人狼陣営の勝利",
                "village" => "村人陣営の勝利",
                _ => "対戦終了",
            }));
            push(&panel, &h);
            push(
                &panel,
                &elt(
                    "p",
                    "og-status-line",
                    match winner {
                        "wolf" => "人狼が村を支配しました。",
                        "village" => "人狼を全て追放しました。",
                        _ => "",
                    },
                ),
            );
            let grid = elc("div", "og-player-grid");
            for p in &players {
                let seat = gi(p, "seat");
                let m = elc(
                    "div",
                    &format!(
                        "og-member{}",
                        if seat == seat_me {
                            " og-member-mine"
                        } else {
                            ""
                        }
                    ),
                );
                let mut name = gs(p, "name").to_string();
                if seat == seat_me {
                    name.push_str("（あなた）");
                }
                push(&m, &elt("span", "og-member-name", &name));
                let role_label = p
                    .get("role")
                    .and_then(|v| v.as_str())
                    .map(|r| role_meta(r).0)
                    .unwrap_or("役職不明");
                push(
                    &m,
                    &elt(
                        "span",
                        "og-member-meta",
                        &format!(
                            "{} / {}",
                            role_label,
                            if gb(p, "alive") { "生存" } else { "死亡" }
                        ),
                    ),
                );
                push(&grid, &m);
            }
            push(&panel, &grid);
            push(&root, &panel);
        }

        push(area, &root);
    }
}

/// 秒を「m:ss」表記にする（原本 formatClock）。
fn format_clock(total_sec: i64) -> String {
    format!("{}:{:02}", total_sec / 60, total_sec % 60)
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
