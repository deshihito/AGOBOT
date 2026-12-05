//! 数字カウントダウン の盤面（原本: web/app/games/countdown/CountdownClient.tsx）。
//!
//! view.state の契約（サーバー側 online/countdown.rs の view_for）:
//!   phase playing: 目標と数字は全員共通で公開。他人の式は秘匿（submitted フラグのみ）
//!   phase reveal: players[].value / distance / points / steps が開示される
//!   phase finished: standings が付く
//! 式は数字タイルと演算子をタップして組み立て、最後の計算結果が答えになる。
//! 提出は { type: "submit", steps, pick }（steps の各要素は
//! { a: { kind, index }, op, b: { kind, index } }）。
//!
//! 原本は DOM 盤面のみ（3D なし）。ただし盤面スワイプ（左=1つ戻す、
//! 右=やり直す、上=提出）と U / R キーのショートカットは本移植では
//! 未移植で、同じ操作のボタン（1つ戻す / やり直す / 提出）で代替する。

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{json, Value};
use web_sys::Element;

use super::{my_seat, now_ms, state, GameBoard};
use crate::dom::{btn, clear, elc, els, elt, on_click, push, set_style};
use crate::online_room::RoomHandle;
use crate::sound::play_se;

/// サーバー側モジュール（online/countdown.rs の CD_TIME_LIMIT_MS）と一致させること。
const CD_TIME_LIMIT_MS: f64 = 60000.0;

const OPS: [&str; 4] = ["+", "-", "*", "/"];

fn op_label(op: &str) -> &'static str {
    match op {
        "+" => "＋",
        "-" => "－",
        "*" => "×",
        "/" => "÷",
        _ => "?",
    }
}

#[derive(Clone, PartialEq, Eq)]
struct CdRef {
    kind: String,
    index: usize,
}

#[derive(Clone)]
struct CdStep {
    a: CdRef,
    op: String,
    b: CdRef,
}

#[derive(Clone)]
struct Builder {
    steps: Vec<CdStep>,
    step_values: Vec<i64>,
    used_nums: Vec<bool>,
    used_steps: Vec<bool>,
    sel: Option<CdRef>,
    op: Option<String>,
    error: Option<String>,
}

fn fresh_builder(numbers_len: usize) -> Builder {
    Builder {
        steps: Vec::new(),
        step_values: Vec::new(),
        used_nums: vec![false; numbers_len],
        used_steps: Vec::new(),
        sel: None,
        op: None,
        error: None,
    }
}

/// 2つの値の演算を検証つきで計算する（サーバーの evaluate_countdown と同じ規則）。
fn combine(a: i64, op: &str, b: i64) -> Result<i64, String> {
    match op {
        "+" => Ok(a + b),
        "-" => {
            if a - b > 0 {
                Ok(a - b)
            } else {
                Err("引き算の結果は正の数でなければなりません".to_string())
            }
        }
        "*" => Ok(a * b),
        "/" => {
            if b != 0 && a % b == 0 {
                Ok(a / b)
            } else {
                Err("割り算は割り切れる場合だけ使えます".to_string())
            }
        }
        _ => Err("不明な演算子です".to_string()),
    }
}

fn parse_steps(v: &Value) -> Vec<CdStep> {
    let Some(arr) = v.as_array() else {
        return Vec::new();
    };
    let parse_ref = |r: &Value| -> CdRef {
        CdRef {
            kind: r
                .get("kind")
                .and_then(|x| x.as_str())
                .unwrap_or("num")
                .to_string(),
            index: r.get("index").and_then(|x| x.as_i64()).unwrap_or(0) as usize,
        }
    };
    arr.iter()
        .map(|s| CdStep {
            a: parse_ref(s.get("a").unwrap_or(&Value::Null)),
            op: s
                .get("op")
                .and_then(|x| x.as_str())
                .unwrap_or("+")
                .to_string(),
            b: parse_ref(s.get("b").unwrap_or(&Value::Null)),
        })
        .collect()
}

fn step_values_of(numbers: &[i64], steps: &[CdStep]) -> Vec<Option<i64>> {
    let mut values: Vec<Option<i64>> = Vec::new();
    for s in steps {
        let get = |r: &CdRef, values: &Vec<Option<i64>>| -> Option<i64> {
            if r.kind == "num" {
                numbers.get(r.index).copied()
            } else {
                values.get(r.index).copied().flatten()
            }
        };
        let v = match (get(&s.a, &values), get(&s.b, &values)) {
            (Some(a), Some(b)) => combine(a, &s.op, b).ok(),
            _ => None,
        };
        values.push(v);
    }
    values
}

/// 原本 formatSteps: 式の各行を文字列にする。
fn format_steps(numbers: &[i64], steps: &[CdStep], pick: Option<i64>) -> Vec<String> {
    if steps.is_empty() {
        return match pick {
            Some(p) => match numbers.get(p as usize) {
                Some(n) => vec![format!("{n}（そのまま）")],
                None => Vec::new(),
            },
            None => Vec::new(),
        };
    }
    let values = step_values_of(numbers, steps);
    let ref_text = |r: &CdRef| -> String {
        if r.kind == "num" {
            numbers
                .get(r.index)
                .map(|n| n.to_string())
                .unwrap_or_else(|| "?".to_string())
        } else {
            values
                .get(r.index)
                .copied()
                .flatten()
                .map(|v| v.to_string())
                .unwrap_or_else(|| "?".to_string())
        }
    };
    steps
        .iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                "{} {} {} = {}",
                ref_text(&s.a),
                op_label(&s.op),
                ref_text(&s.b),
                values
                    .get(i)
                    .copied()
                    .flatten()
                    .map(|v| v.to_string())
                    .unwrap_or_else(|| "?".to_string())
            )
        })
        .collect()
}

#[derive(Default)]
struct CdState {
    area: Option<Element>,
    view: Option<Value>,
    room: Option<RoomHandle>,
    builder: Option<Builder>,
    builder_round: i64,
    builder_code: String,
    finish_key: Option<String>,
    turn_key: Option<String>,
}

#[derive(Default)]
pub struct CountdownBoard {
    inner: Rc<RefCell<CdState>>,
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

impl GameBoard for CountdownBoard {
    fn tick(&mut self, _area: &Element, _view: &Value, _room: &RoomHandle) {
        // 残り時間表示の更新のため、保持したビューで描き直す（原本の200ms時計）。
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

fn render_inner(st: &Rc<RefCell<CdState>>) {
    let (area, view, room) = {
        let st = st.borrow();
        match (st.area.clone(), st.view.clone(), st.room.clone()) {
            (Some(a), Some(v), Some(r)) => (a, v, r),
            _ => return,
        }
    };
    clear(&area);
    let Some(state_v) = state(&view) else {
        push(&area, &elt("p", "og-muted", "対戦の開始を待っています…"));
        return;
    };
    let state_v = state_v.clone();
    let seat_me = my_seat(&view);
    let phase = state_v
        .get("phase")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let round = g(&state_v, "round");
    let total_rounds = g(&state_v, "totalRounds");
    let target = g(&state_v, "target");
    let numbers: Vec<i64> = state_v
        .get("numbers")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_default();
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

    // ラウンド（または対戦）が変わったら式ビルダーを作り直す。
    if phase == "playing" {
        let mut s = st.borrow_mut();
        if s.builder.is_none() || s.builder_round != round || s.builder_code != code {
            s.builder = Some(fresh_builder(numbers.len()));
            s.builder_round = round;
            s.builder_code = code.clone();
        }
    }

    // --- SE のタイミング（原本の useEffect 群） ---
    {
        let mut s = st.borrow_mut();
        if phase == "finished" && s.finish_key.as_deref() != Some(code.as_str()) {
            s.finish_key = Some(code.clone());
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
        if phase == "playing" {
            let key = format!("{code}:{round}");
            if s.turn_key.as_deref() != Some(key.as_str()) {
                s.turn_key = Some(key);
                play_se("turn");
            }
        }
    }

    let submitted = b(&you, "submitted") || b(&you, "left");
    let can_play = phase == "playing" && !submitted;
    let builder: Builder = st
        .borrow()
        .builder
        .clone()
        .unwrap_or_else(|| fresh_builder(numbers.len()));

    let answer: Option<i64> = if !builder.steps.is_empty() {
        builder.step_values.last().copied()
    } else {
        match &builder.sel {
            Some(r) if r.kind == "num" => numbers.get(r.index).copied(),
            _ => None,
        }
    };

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
        if phase == "playing" {
            label.push_str(if b(p, "submitted") {
                " ・ 提出済み"
            } else {
                " ・ 考え中"
            });
        }
        push(&score_row, &elt("span", "og-score", &label));
    }
    push(&root, &score_row);

    let remaining_ms = state_v
        .get("roundEndsAt")
        .and_then(|v| v.as_f64())
        .map(|ends| (ends - now_ms()).max(0.0));
    let remaining_ratio = remaining_ms.map(|ms| ms / CD_TIME_LIMIT_MS).unwrap_or(0.0);

    if phase != "finished" {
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
                &format!("第{}ラウンド / {}", round + 1, total_rounds),
            ),
        );
        if phase == "playing" {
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

        if phase == "playing" {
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
                        "#4a6fa5"
                    }
                ),
            );
            push(&outer, &inner);
            push(&root, &outer);
        }

        // 目標
        let target_wrap = els("div", "", "text-align:center;margin:6px 0 12px");
        push(&target_wrap, &elt("span", "og-muted", "目標"));
        push(
            &target_wrap,
            &styled(
                "div",
                "juice-flip",
                "font-size:44px;font-weight:900;line-height:1.1",
                &target.to_string(),
            ),
        );
        push(&root, &target_wrap);

        if phase == "playing" {
            if b(&you, "left") {
                push(
                    &root,
                    &styled(
                        "p",
                        "og-muted",
                        "text-align:center",
                        "退出したため、この対戦では提出できません。",
                    ),
                );
            } else if b(&you, "submitted") {
                let wrap = els("div", "", "text-align:center");
                let banner = styled(
                    "p",
                    "og-turn-banner juice-slide",
                    "",
                    &format!(
                        "「{}」で提出済み。全員の提出か制限時間で締め切られます。",
                        you.get("yourValue")
                            .and_then(|v| v.as_i64())
                            .map(|v| v.to_string())
                            .unwrap_or_default()
                    ),
                );
                banner.set_attribute("role", "status").ok();
                push(&wrap, &banner);
                let your_steps = parse_steps(you.get("yourSteps").unwrap_or(&Value::Null));
                let your_pick = you.get("yourPick").and_then(|v| v.as_i64());
                let list = els(
                    "ul",
                    "",
                    "list-style:none;margin:8px 0 0;padding:0;color:#4b4237",
                );
                for line in format_steps(&numbers, &your_steps, your_pick) {
                    push(
                        &list,
                        &styled("li", "", "font-variant-numeric:tabular-nums", &line),
                    );
                }
                push(&wrap, &list);
                push(&root, &wrap);
            } else {
                push(
                    &root,
                    &builder_ui(st, &builder, &numbers, target, answer, can_play, &room),
                );
            }
        }

        if phase == "reveal" {
            let block = els("div", "juice-slide", "margin-top:6px");
            let winner = players.iter().find(|p| g(p, "points") > 0);
            let banner_text = match winner {
                Some(w) => format!(
                    "{} が {}（目標まで {}）で +{}点！",
                    w.get("name").and_then(|v| v.as_str()).unwrap_or("?"),
                    g(w, "value"),
                    g(w, "distance"),
                    g(w, "points")
                ),
                None => "誰も提出しませんでした。".to_string(),
            };
            let banner = styled("p", "og-turn-banner", "", &banner_text);
            banner.set_attribute("role", "status").ok();
            push(&block, &banner);
            let list = els(
                "ul",
                "",
                "list-style:none;margin:10px 0 0;padding:0;display:grid;gap:8px",
            );
            for p in &players {
                let seat = g(p, "seat");
                let points = g(p, "points");
                let li = els(
                    "li",
                    "",
                    &format!(
                        "padding:10px 14px;border-radius:10px;border:{};background:{}",
                        if points > 0 {
                            "2px solid #22c55e"
                        } else {
                            "1px solid #e5e7eb"
                        },
                        if points > 0 { "#dcfce7" } else { "#fffdf6" }
                    ),
                );
                let head = els(
                    "div",
                    "",
                    "display:flex;justify-content:space-between;gap:10px",
                );
                let mut name_label = p
                    .get("name")
                    .and_then(|v| v.as_str())
                    .unwrap_or("?")
                    .to_string();
                if seat == seat_me {
                    name_label.push_str("（あなた）");
                }
                push(&head, &styled("span", "", "font-weight:700", &name_label));
                let value_label = if !p.get("value").map(|v| v.is_null()).unwrap_or(true) {
                    let mut s = format!("{}（あと {}）", g(p, "value"), g(p, "distance"));
                    if points > 0 {
                        s.push_str(&format!(" +{points}点"));
                    }
                    s
                } else if b(p, "left") {
                    "退出".to_string()
                } else {
                    "出さなかった".to_string()
                };
                push(&head, &elt("strong", "", &value_label));
                push(&li, &head);
                if p.get("steps").map(|v| !v.is_null()).unwrap_or(false) {
                    let steps = parse_steps(p.get("steps").unwrap_or(&Value::Null));
                    let pick = p.get("pick").and_then(|v| v.as_i64());
                    let slist = els(
                        "ul",
                        "",
                        "list-style:none;margin:6px 0 0;padding:0;color:#4b4237;font-variant-numeric:tabular-nums",
                    );
                    for line in format_steps(&numbers, &steps, pick) {
                        push(&slist, &elt("li", "", &line));
                    }
                    push(&li, &slist);
                }
                push(&list, &li);
            }
            push(&block, &list);
            push(&root, &block);
        }
    } else {
        // finished
        let wrap = els("div", "juice-slide", "text-align:center");
        push(
            &wrap,
            &styled(
                "h2",
                "juice-pulse",
                "font-size:24px;margin:10px 0",
                "結果発表",
            ),
        );
        let mut rows: Vec<(i64, i64, i64)> =
            match state_v.get("standings").and_then(|v| v.as_array()) {
                Some(arr) => arr
                    .iter()
                    .map(|row| (g(row, "seat"), g(row, "score"), g(row, "rank")))
                    .collect(),
                None => players
                    .iter()
                    .map(|p| (g(p, "seat"), g(p, "score"), 0))
                    .collect(),
            };
        rows.sort_by(|a, c| a.2.cmp(&c.2).then(c.1.cmp(&a.1)));
        let list = els(
            "ul",
            "",
            "list-style:none;margin:0;padding:0;display:grid;gap:8px",
        );
        for (seat, score, rank) in &rows {
            let Some(p) = players.iter().find(|p| g(p, "seat") == *seat) else {
                continue;
            };
            let li = els(
                "li",
                "",
                &format!(
                    "display:flex;justify-content:space-between;padding:12px 16px;border-radius:12px;border:{};background:{};font-weight:{}",
                    if *rank == 1 { "2px solid #d9a41c" } else { "1px solid #e5e7eb" },
                    if *rank == 1 { "#fff3c4" } else { "#fffdf6" },
                    if *seat == seat_me { "800" } else { "400" }
                ),
            );
            let mut left_label = format!(
                "{}位 {}",
                rank,
                p.get("name").and_then(|v| v.as_str()).unwrap_or("?")
            );
            if *seat == seat_me {
                left_label.push_str("（あなた）");
            }
            if b(p, "left") {
                left_label.push_str("（退出）");
            }
            push(&li, &elt("span", "", &left_label));
            push(&li, &elt("strong", "", &format!("{score}点")));
            push(&list, &li);
        }
        push(&wrap, &list);
        push(
            &wrap,
            &elt(
                "p",
                "og-muted",
                &format!(
                    "全{}ラウンドが終わりました。再戦は下のボタンからどうぞ。",
                    total_rounds
                ),
            ),
        );
        push(&root, &wrap);
    }

    push(&area, &root);
}

/// 式ビルダー UI（タイル・演算子・式・操作ボタン）。
fn builder_ui(
    st: &Rc<RefCell<CdState>>,
    builder: &Builder,
    numbers: &[i64],
    target: i64,
    answer: Option<i64>,
    can_play: bool,
    room: &RoomHandle,
) -> Element {
    let frag = elc("div", "");
    push(
        &frag,
        &styled(
            "p",
            "muted",
            "text-align:center;margin:0 0 8px",
            "数字タイル→演算子→数字タイルの順にタップして計算を組み立てます。各数字は1回まで、中間結果は正の整数だけ。最後の計算結果が答えになります。盤面を左にスワイプで1つ戻す、右でやり直し、上で提出もできます。",
        ),
    );

    let tile_style = |active: bool, used: bool| -> String {
        format!(
            "min-width:56px;min-height:56px;padding:8px 10px;border-radius:12px;border:2px solid {};background:{};color:{};font-size:20px;font-weight:800;cursor:{};touch-action:manipulation",
            if active { "#4a6fa5" } else { "#d8c9a3" },
            if used {
                "#e5e7eb"
            } else if active {
                "#e0eaff"
            } else {
                "#fffdf6"
            },
            if used { "#9ca3af" } else { "inherit" },
            if can_play && !used { "pointer" } else { "default" }
        )
    };

    // 使える数（元の数字＋計算結果）
    let tiles = els(
        "div",
        "",
        "display:flex;gap:8px;justify-content:center;flex-wrap:wrap",
    );
    tiles.set_attribute("role", "group").ok();
    tiles.set_attribute("aria-label", "使える数字").ok();
    for (i, n) in numbers.iter().enumerate() {
        let r = CdRef {
            kind: "num".to_string(),
            index: i,
        };
        let active = builder.sel.as_ref() == Some(&r);
        let used = builder.used_nums.get(i).copied().unwrap_or(false);
        let tile = btn("", &n.to_string());
        set_style(&tile, &tile_style(active, used));
        tile.set_attribute("aria-pressed", if active { "true" } else { "false" })
            .ok();
        if used {
            tile.set_disabled(true);
        }
        let st2 = st.clone();
        on_click(&tile, move || tap_tile(&st2, r.clone()));
        push(&tiles, &tile);
    }
    for (i, v) in builder.step_values.iter().enumerate() {
        let r = CdRef {
            kind: "step".to_string(),
            index: i,
        };
        let active = builder.sel.as_ref() == Some(&r);
        let used = builder.used_steps.get(i).copied().unwrap_or(false);
        let tile = btn("juice-pop", &v.to_string());
        set_style(
            &tile,
            &format!("{};border-style:dashed", tile_style(active, used)),
        );
        tile.set_attribute("aria-pressed", if active { "true" } else { "false" })
            .ok();
        if used {
            tile.set_disabled(true);
        }
        let st2 = st.clone();
        on_click(&tile, move || tap_tile(&st2, r.clone()));
        push(&tiles, &tile);
    }
    push(&frag, &tiles);

    // 演算子
    let ops_row = els(
        "div",
        "",
        "display:flex;gap:8px;justify-content:center;margin-top:10px",
    );
    ops_row.set_attribute("role", "group").ok();
    ops_row.set_attribute("aria-label", "演算子").ok();
    for op in OPS {
        let active = builder.op.as_deref() == Some(op);
        let tile = btn("", op_label(op));
        set_style(
            &tile,
            &format!(
                "width:56px;height:48px;border-radius:12px;border:2px solid {};background:{};font-size:22px;font-weight:800;cursor:{};touch-action:manipulation;display:flex;align-items:center;justify-content:center",
                if active { "#4a6fa5" } else { "#d8c9a3" },
                if active { "#e0eaff" } else { "#fffdf6" },
                if can_play && builder.sel.is_some() { "pointer" } else { "default" }
            ),
        );
        tile.set_attribute("aria-pressed", if active { "true" } else { "false" })
            .ok();
        let st2 = st.clone();
        on_click(&tile, move || {
            let mut s = st2.borrow_mut();
            if let Some(bd) = &mut s.builder {
                if bd.sel.is_some() {
                    bd.op = Some(op.to_string());
                    bd.error = None;
                }
            }
            drop(s);
            render_inner(&st2);
        });
        push(&ops_row, &tile);
    }
    push(&frag, &ops_row);

    // 組み立てた式
    if !builder.steps.is_empty() {
        let lines = format_steps(numbers, &builder.steps, None);
        let list = els(
            "ul",
            "",
            "list-style:none;margin:12px 0 0;padding:0;text-align:center;color:#4b4237",
        );
        let last = lines.len().saturating_sub(1);
        for (i, line) in lines.iter().enumerate() {
            push(
                &list,
                &styled(
                    "li",
                    if i == last { "juice-pop" } else { "" },
                    "font-variant-numeric:tabular-nums;font-weight:700",
                    line,
                ),
            );
        }
        push(&frag, &list);
    }

    // 選択中 / 答えの表示
    let status_text = match &builder.sel {
        Some(r) => {
            let v = if r.kind == "num" {
                numbers.get(r.index).copied().unwrap_or(0)
            } else {
                builder.step_values.get(r.index).copied().unwrap_or(0)
            };
            match &builder.op {
                Some(op) => format!("選択中: {} {} …", v, op_label(op)),
                None => format!("選択中: {}（演算子を選んでください）", v),
            }
        }
        None => match answer {
            Some(a) => format!("答え: {}（目標まで {}）", a, (a - target).abs()),
            None => "数字タイルを選んでください。そのまま提出もできます。".to_string(),
        },
    };
    push(
        &frag,
        &styled(
            "p",
            "",
            "text-align:center;margin:10px 0 0;font-weight:800",
            &status_text,
        ),
    );

    if let Some(error) = &builder.error {
        let p = styled(
            "p",
            "juice-shake",
            "text-align:center;color:#dc2626;font-weight:700",
            error,
        );
        p.set_attribute("role", "alert").ok();
        push(&frag, &p);
    }

    // 操作ボタン
    let actions = els(
        "div",
        "",
        "display:flex;gap:8px;justify-content:center;margin-top:10px;flex-wrap:wrap",
    );
    let undo_btn = btn("classic-btn", "1つ戻す");
    let st2 = st.clone();
    on_click(&undo_btn, move || {
        undo_step(&st2);
    });
    push(&actions, &undo_btn);
    let reset_btn = btn("classic-btn", "やり直す");
    let st3 = st.clone();
    let numbers_len = numbers.len();
    on_click(&reset_btn, move || {
        {
            let mut s = st3.borrow_mut();
            if s.builder.is_some() {
                s.builder = Some(fresh_builder(numbers_len));
            }
        }
        render_inner(&st3);
    });
    push(&actions, &reset_btn);
    let submit_label = match answer {
        Some(a) => format!("{a} で提出"),
        None => "提出".to_string(),
    };
    let submit_btn = btn("classic-btn classic-btn-active", &submit_label);
    set_style(&submit_btn, "min-width:140px");
    if answer.is_none() {
        submit_btn.set_disabled(true);
    }
    let st4 = st.clone();
    let room2 = room.clone();
    on_click(&submit_btn, move || {
        submit_steps(&st4, &room2);
    });
    push(&actions, &submit_btn);
    push(&frag, &actions);

    frag
}

/// タイルのタップ（原本 tapTile）。
fn tap_tile(st: &Rc<RefCell<CdState>>, r: CdRef) {
    {
        let mut s = st.borrow_mut();
        let Some(view) = s.view.clone() else { return };
        let Some(state_v) = state(&view) else { return };
        let you = state_v.get("you").cloned().unwrap_or(Value::Null);
        if state_v.get("phase").and_then(|v| v.as_str()) != Some("playing")
            || b(&you, "submitted")
            || b(&you, "left")
        {
            return;
        }
        let numbers: Vec<i64> = state_v
            .get("numbers")
            .and_then(|v| v.as_array())
            .map(|arr| arr.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
            .unwrap_or_default();
        let Some(bd) = &mut s.builder else { return };
        let used = if r.kind == "num" {
            bd.used_nums.get(r.index).copied().unwrap_or(false)
        } else {
            bd.used_steps.get(r.index).copied().unwrap_or(false)
        };
        if used {
            return;
        }
        play_se("click");
        if bd.sel.is_none() || bd.op.is_none() {
            bd.sel = Some(r);
            bd.error = None;
        } else {
            let sel = bd.sel.clone().unwrap();
            if sel == r {
                return;
            }
            let op = bd.op.clone().unwrap();
            let value_of = |bd: &Builder, r: &CdRef| -> i64 {
                if r.kind == "num" {
                    numbers.get(r.index).copied().unwrap_or(0)
                } else {
                    bd.step_values.get(r.index).copied().unwrap_or(0)
                }
            };
            let sel_value = value_of(bd, &sel);
            let r_value = value_of(bd, &r);
            match combine(sel_value, &op, r_value) {
                Err(reason) => {
                    bd.error = Some(reason);
                }
                Ok(value) => {
                    for rr in [&sel, &r] {
                        if rr.kind == "num" {
                            if let Some(u) = bd.used_nums.get_mut(rr.index) {
                                *u = true;
                            }
                        } else if let Some(u) = bd.used_steps.get_mut(rr.index) {
                            *u = true;
                        }
                    }
                    bd.steps.push(CdStep { a: sel, op, b: r });
                    bd.step_values.push(value);
                    bd.used_steps.push(false);
                    bd.sel = None;
                    bd.op = None;
                    bd.error = None;
                }
            }
        }
    }
    render_inner(st);
}

/// 1つ戻す（原本 undo）。
fn undo_step(st: &Rc<RefCell<CdState>>) {
    {
        let mut s = st.borrow_mut();
        if let Some(bd) = &mut s.builder {
            if let Some(last) = bd.steps.pop() {
                bd.step_values.pop();
                for rr in [&last.a, &last.b] {
                    if rr.kind == "num" {
                        if let Some(u) = bd.used_nums.get_mut(rr.index) {
                            *u = false;
                        }
                    } else if let Some(u) = bd.used_steps.get_mut(rr.index) {
                        *u = false;
                    }
                }
                bd.used_steps.pop();
                bd.sel = None;
                bd.op = None;
                bd.error = None;
            }
        }
    }
    render_inner(st);
}

/// 提出（原本 onSubmit）。ビルダーの検証は combine で済んでいるため、
/// そのまま { type: "submit", steps, pick } を送る。
fn submit_steps(st: &Rc<RefCell<CdState>>, room: &RoomHandle) {
    let action = {
        let s = st.borrow();
        let Some(bd) = &s.builder else { return };
        if !bd.steps.is_empty() {
            let steps: Vec<Value> = bd
                .steps
                .iter()
                .map(|step| {
                    json!({
                        "a": { "kind": step.a.kind, "index": step.a.index },
                        "op": step.op,
                        "b": { "kind": step.b.kind, "index": step.b.index },
                    })
                })
                .collect();
            json!({ "type": "submit", "steps": steps, "pick": Value::Null })
        } else {
            match &bd.sel {
                Some(r) if r.kind == "num" => {
                    json!({ "type": "submit", "steps": [], "pick": r.index })
                }
                _ => return,
            }
        }
    };
    play_se("play");
    room.move_action(action);
}
