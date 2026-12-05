//! BALKU オンライン対戦クライアント（原本: web/app/games/balku/BalkuClient.tsx）。
//!
//! ルーム作成・参加は REST、同期は SSE（GET /api/balku/rooms/<code>/events）が
//! 主経路で、失敗時は1秒ポーリングへ自動フォールバックする。セッションは
//! sessionStorage の "balku-room-session"、表示名は sessionStorage の
//! "balku-display-name"（原本どおり sessionStorage 側）。
//!
//! 操作は原本のタップ経路を正として実装した（企画タップで施工シート、
//! 束タップで持ち上げ→場の左右タップで公開/伏せ提出、市場タップで購入、
//! 入札コインタップ、詳細シート内の束タップで BALKU コール等、全ての
//! GameAction がタップだけで実行できる）。
//! 原本との差分（PORTING-WEB.md にも記載）:
//!   - ポインタのドラッグ＆ドロップ／フリック操作そのものは未実装。
//!     ドラッグでしかできなかった売却は、売却ポケットのタップで
//!     「売却モード」を切り替え、手札タップで1枚売る形に置き換えた。
//!     強制BALKU権はチップのタップで武装し、相手の束タップで発動する。
//!     添付素材の取り外しは添付アイテムのタップ（原本はドラッグで戻す）。
//!   - フライ／パーティクル／画面シェイク等の移動演出は未実装
//!     （バナー・開示カード・コインポップ・フリップ等の状態演出は実装）。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::spawn_local;
use web_sys::{Element, EventSource, HtmlButtonElement, HtmlElement, HtmlInputElement};

use crate::balku_art::{mat_face_html, project_art_html};
use crate::dom::{btn, clear, el, elc, els, elt, on_click, push, set_style, text_input};
use crate::net::{error_text, get_json, post_json};
use crate::sound::{
    load_sound_settings, play_se, save_sound_settings, unlock_audio, SoundSettings,
};
use crate::util::{document, window};

const SESSION_KEY: &str = "balku-room-session";
const NAME_KEY: &str = "balku-display-name";
const SITE_URL: &str = "https://agobot.app";

/// 調達市場で買える素材（表示順。原本 MARKET_MATERIALS）。
pub const MARKET_MATERIALS: [&str; 8] = [
    "木材",
    "鉄骨",
    "コンクリート",
    "ガラス",
    "銅線",
    "合金",
    "超伝導体",
    "ゴミ",
];

/// 市場価格（原本 balku-game.ts の marketPrices）。
pub fn market_price(kind: &str) -> i64 {
    match kind {
        "合金" => 7,
        "超伝導体" => 10,
        "ゴミ" => 1,
        _ => 5,
    }
}

/// 提出時に対象の他社を選ぶ必要がある効果（原本 TARGETED_EFFECTS）。
const TARGETED_EFFECTS: [&str; 2] = ["stealCoins", "discard"];

/* --- スナップショットの読み取り（原本 balku-game.ts の純粋関数） --- */

/// scoreBreakdown: 提出点＋ボーナス。
pub fn score_points(player: &Value) -> i64 {
    let submitted: i64 = player
        .get("submitted")
        .and_then(|v| v.as_array())
        .map(|subs| {
            subs.iter()
                .map(|s| {
                    s.pointer("/project/points")
                        .and_then(|v| v.as_i64())
                        .unwrap_or(0)
                })
                .sum()
        })
        .unwrap_or(0);
    submitted
        + player
            .get("scoreBonus")
            .and_then(|v| v.as_i64())
            .unwrap_or(0)
}

/// isLegalSubmission: 必要素材が足りているか。
pub fn is_legal(project: &Value, materials: &[Value]) -> bool {
    let Some(reqs) = project.get("requirements").and_then(|v| v.as_object()) else {
        return true;
    };
    reqs.iter().all(|(kind, amount)| {
        let need = amount.as_i64().unwrap_or(0);
        let have = materials
            .iter()
            .filter(|c| c.get("material").and_then(|v| v.as_str()) == Some(kind.as_str()))
            .count() as i64;
        have >= need
    })
}

fn num(v: &Value, key: &str) -> i64 {
    v.get(key).and_then(|x| x.as_i64()).unwrap_or(0)
}

fn txt<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(|x| x.as_str()).unwrap_or("")
}

fn arr(v: &Value, key: &str) -> Vec<Value> {
    v.get(key)
        .and_then(|x| x.as_array())
        .cloned()
        .unwrap_or_default()
}

#[derive(Clone)]
struct Session {
    code: String,
    token: String,
}

#[derive(Clone)]
enum Preview {
    Project(Value),
    Material { kind: String, premium: bool },
}

#[derive(Clone)]
struct Banner {
    log_id: String,
    title: String,
    tone: &'static str,
}

struct App {
    #[allow(dead_code)] // マウント要素（保持のみ）
    root: Element,
    header_box: Element,
    screen_box: Element,
    chat_box: Element,
    session: Option<Session>,
    view: Option<Value>,
    error: String,
    notice: String,
    busy: bool,
    sync_polling: bool,
    public_rooms: Vec<Value>,
    name: String,
    create_max: u32,
    is_public: bool,
    join_code: String,
    invite_code: Option<String>,
    copied: bool,
    copied_link: bool,
    // 対戦中のローカル状態
    selected_project: Option<String>,
    attach: HashMap<String, i64>,
    target_seat: Option<i64>,
    bundle_held: bool,
    menu_open: bool,
    market_open: bool,
    detail_seat: Option<i64>,
    preview: Option<Preview>,
    armed_charge: Option<String>,
    sell_mode: bool,
    hover: Option<String>,
    banner: Option<Banner>,
    reveal: Option<(String, bool, bool)>, // (名前, legal, 接収か)
    flash_keys: HashSet<String>,
    prev_faceup: HashMap<String, bool>,
    last_log_id: Option<String>,
    sound_primed: bool,
    prev_active_seat: Option<i64>,
    finish_key: Option<String>,
    prev_coins: Option<i64>,
    coin_pop: Option<i64>,
    // チャット
    chat_open: bool,
    chat_sending: bool,
    chat_last_seen: Option<String>,
    chat_list_el: Option<Element>,
    chat_input_el: Option<HtmlInputElement>,
    chat_fab_el: Option<Element>,
    chat_rendered_open: Option<bool>,
    // 同期
    es: Option<EventSource>,
    poll_timer: Option<i32>,
    public_timer: Option<i32>,
}

type Shared = Rc<RefCell<App>>;

fn my_seat(app: &App) -> i64 {
    app.view
        .as_ref()
        .and_then(|v| v.pointer("/player/seat"))
        .and_then(|v| v.as_i64())
        .unwrap_or(-1)
}

fn state(app: &App) -> Option<Value> {
    app.view
        .as_ref()
        .and_then(|v| v.get("state"))
        .filter(|s| !s.is_null())
        .cloned()
}

fn me(app: &App) -> Option<Value> {
    let st = state(app)?;
    let seat = my_seat(app);
    arr(&st, "players")
        .into_iter()
        .find(|p| num(p, "seat") == seat)
}

fn player_by_seat(st: &Value, seat: i64) -> Option<Value> {
    arr(st, "players")
        .into_iter()
        .find(|p| num(p, "seat") == seat)
}

/* --- 起動 --- */

pub fn mount(root: &Element) {
    let header_box = el("div");
    let screen_box = el("div");
    let chat_box = el("div");
    push(root, &header_box);
    push(root, &screen_box);
    push(root, &chat_box);

    // セッション復元と表示名（原本の初期 useEffect）
    let session = load_session();
    let name = window()
        .session_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(NAME_KEY).ok().flatten())
        .unwrap_or_default();
    let invite = invite_from_search();

    let app: Shared = Rc::new(RefCell::new(App {
        root: root.clone(),
        header_box,
        screen_box,
        chat_box,
        session: None,
        view: None,
        error: String::new(),
        notice: String::new(),
        busy: false,
        sync_polling: false,
        public_rooms: Vec::new(),
        name,
        create_max: 2,
        is_public: true,
        join_code: invite.clone().unwrap_or_default(),
        invite_code: invite,
        copied: false,
        copied_link: false,
        selected_project: None,
        attach: HashMap::new(),
        target_seat: None,
        bundle_held: false,
        menu_open: false,
        market_open: false,
        detail_seat: None,
        preview: None,
        armed_charge: None,
        sell_mode: false,
        hover: None,
        banner: None,
        reveal: None,
        flash_keys: HashSet::new(),
        prev_faceup: HashMap::new(),
        last_log_id: None,
        sound_primed: false,
        prev_active_seat: None,
        finish_key: None,
        prev_coins: None,
        coin_pop: None,
        chat_open: false,
        chat_sending: false,
        chat_last_seen: None,
        chat_list_el: None,
        chat_input_el: None,
        chat_fab_el: None,
        chat_rendered_open: None,
        es: None,
        poll_timer: None,
        public_timer: None,
    }));

    // 最初の操作で AudioContext を解放（原本の pointerdown リスナー）
    {
        let closure = Closure::wrap(Box::new(unlock_audio) as Box<dyn FnMut()>);
        window()
            .add_event_listener_with_callback("pointerdown", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    // タイマー表示用のローカル刻み（原本 500ms）
    {
        let app2 = app.clone();
        let closure = Closure::wrap(Box::new(move || {
            let active = state(&app2.borrow())
                .map(|st| txt(&st, "phase") == "active")
                .unwrap_or(false);
            if active {
                render_screen(&app2);
            }
        }) as Box<dyn FnMut()>);
        window()
            .set_interval_with_callback_and_timeout_and_arguments_0(
                closure.as_ref().unchecked_ref(),
                500,
            )
            .ok();
        closure.forget();
    }

    if let Some(session) = session {
        set_session(&app, Some(session));
    } else {
        start_public_polling(&app);
    }
    render(&app);
}

fn load_session() -> Option<Session> {
    let raw = window()
        .session_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(SESSION_KEY).ok().flatten())?;
    let parsed: Value = serde_json::from_str(&raw).ok()?;
    Some(Session {
        code: parsed.get("code")?.as_str()?.to_string(),
        token: parsed.get("playerToken")?.as_str()?.to_string(),
    })
}

fn save_name(app: &Shared, value: &str) {
    app.borrow_mut().name = value.to_string();
    if let Ok(Some(storage)) = window().session_storage() {
        let _ = storage.set_item(NAME_KEY, value);
    }
}

fn set_session(app: &Shared, next: Option<Session>) {
    {
        let mut a = app.borrow_mut();
        if let Ok(Some(storage)) = window().session_storage() {
            match &next {
                Some(s) => {
                    let raw = json!({ "code": s.code, "playerToken": s.token }).to_string();
                    let _ = storage.set_item(SESSION_KEY, &raw);
                }
                None => {
                    let _ = storage.remove_item(SESSION_KEY);
                }
            }
        }
        a.session = next.clone();
        if next.is_none() {
            a.view = None;
        }
    }
    stop_sync(app);
    match next {
        Some(_) => {
            stop_public_polling(app);
            start_sync(app);
        }
        None => start_public_polling(app),
    }
}

/* --- 同期（SSE 主経路＋1秒ポーリング） --- */

fn start_sync(app: &Shared) {
    fetch_view_async(app);
    let Some(session) = app.borrow().session.clone() else {
        return;
    };
    let url = format!(
        "/api/balku/rooms/{}/events?token={}",
        session.code,
        crate::net::encode_uri_component(&session.token)
    );
    let Ok(es) = EventSource::new(&url) else {
        start_polling(app);
        return;
    };
    {
        let app2 = app.clone();
        let closure = Closure::wrap(Box::new(move |event: web_sys::MessageEvent| {
            if let Some(data) = event.data().as_string() {
                if let Ok(view) = serde_json::from_str::<Value>(&data) {
                    app2.borrow_mut().sync_polling = false;
                    adopt_view(&app2, view);
                }
            }
        }) as Box<dyn FnMut(_)>);
        es.set_onmessage(Some(closure.as_ref().unchecked_ref()));
        closure.forget();
    }
    {
        let app2 = app.clone();
        let closure = Closure::wrap(Box::new(move || {
            // ルームが消えた（原本 room-error イベント）
            if let Some(es) = app2.borrow_mut().es.take() {
                es.close();
            }
            set_session(&app2, None);
            render(&app2);
        }) as Box<dyn FnMut()>);
        es.add_event_listener_with_callback("room-error", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    {
        let app2 = app.clone();
        let closure = Closure::wrap(Box::new(move || {
            let es = app2.borrow_mut().es.take();
            if let Some(es) = es {
                es.close();
            }
            start_polling(&app2);
        }) as Box<dyn FnMut()>);
        es.set_onerror(Some(closure.as_ref().unchecked_ref()));
        closure.forget();
    }
    app.borrow_mut().es = Some(es);
}

fn start_polling(app: &Shared) {
    let mut a = app.borrow_mut();
    if a.poll_timer.is_some() {
        return;
    }
    a.sync_polling = true;
    drop(a);
    let app2 = app.clone();
    let closure = Closure::wrap(Box::new(move || {
        if app2.borrow().session.is_some() {
            fetch_view_async(&app2);
        }
    }) as Box<dyn FnMut()>);
    if let Ok(id) = window().set_interval_with_callback_and_timeout_and_arguments_0(
        closure.as_ref().unchecked_ref(),
        1000,
    ) {
        app.borrow_mut().poll_timer = Some(id);
    }
    closure.forget();
}

fn stop_sync(app: &Shared) {
    let mut a = app.borrow_mut();
    if let Some(es) = a.es.take() {
        es.close();
    }
    if let Some(id) = a.poll_timer.take() {
        window().clear_interval_with_handle(id);
    }
    a.sync_polling = false;
}

fn start_public_polling(app: &Shared) {
    if app.borrow().public_timer.is_some() {
        return;
    }
    fetch_public(app);
    let app2 = app.clone();
    let closure = Closure::wrap(Box::new(move || {
        if app2.borrow().session.is_none() {
            fetch_public(&app2);
        }
    }) as Box<dyn FnMut()>);
    if let Ok(id) = window().set_interval_with_callback_and_timeout_and_arguments_0(
        closure.as_ref().unchecked_ref(),
        4000,
    ) {
        app.borrow_mut().public_timer = Some(id);
    }
    closure.forget();
}

fn stop_public_polling(app: &Shared) {
    if let Some(id) = app.borrow_mut().public_timer.take() {
        window().clear_interval_with_handle(id);
    }
}

fn fetch_public(app: &Shared) {
    let app2 = app.clone();
    spawn_local(async move {
        if let Ok((status, data)) = get_json("/api/balku/rooms/public").await {
            if status == 200 {
                app2.borrow_mut().public_rooms = arr(&data, "rooms");
                if app2.borrow().session.is_none() {
                    render(&app2);
                }
            }
        }
    });
}

fn fetch_view_async(app: &Shared) {
    let app2 = app.clone();
    spawn_local(async move {
        fetch_view(&app2).await;
    });
}

async fn fetch_view(app: &Shared) -> Option<Value> {
    let session = app.borrow().session.clone()?;
    let url = format!(
        "/api/balku/rooms/{}?token={}",
        session.code,
        crate::net::encode_uri_component(&session.token)
    );
    match get_json(&url).await {
        Ok((status, data)) => {
            if status == 403 || status == 404 {
                app.borrow_mut().error = "ルームから切断されました。".to_string();
                set_session(app, None);
                render(app);
                return None;
            }
            if status != 200 {
                return None;
            }
            adopt_view(app, data.clone());
            Some(data)
        }
        Err(_) => None,
    }
}

/// ビューを取り込んで演出系の副作用（SE・バナー等）を処理してから描く。
fn adopt_view(app: &Shared, view: Value) {
    {
        let mut a = app.borrow_mut();
        a.view = Some(view);
    }
    view_effects(app);
    render(app);
}

/// ログ連動 SE・バナー・手番通知・終局音・コインポップ・選択掃除。
fn view_effects(app: &Shared) {
    let Some(st) = state(&app.borrow()) else {
        return;
    };
    let seat = my_seat(&app.borrow());
    let phase = txt(&st, "phase").to_string();

    // 選択中の企画が手札から消えたら選択を掃除する
    {
        let mut a = app.borrow_mut();
        if let Some(selected) = a.selected_project.clone() {
            let in_hand = me(&a)
                .map(|m| arr(&m, "hand").iter().any(|c| txt(c, "id") == selected))
                .unwrap_or(false);
            if !in_hand {
                a.selected_project = None;
                a.attach.clear();
                a.target_seat = None;
                a.bundle_held = false;
            }
        }
    }

    // 最新ログの演出
    let logs = arr(&st, "logs");
    if let Some(latest) = logs.first() {
        let log_id = txt(latest, "id").to_string();
        let text = txt(latest, "text").to_string();
        let mut a = app.borrow_mut();
        if a.last_log_id.as_deref() != Some(log_id.as_str()) {
            a.last_log_id = Some(log_id.clone());
            let primed = a.sound_primed;
            a.sound_primed = true;
            if primed {
                if text.contains("強制BALKU発動") {
                    play_se("forceBulk");
                } else if text.contains("BALKU成功") {
                    play_se("bulkSuccess");
                } else if text.contains("BALKU失敗") {
                    play_se("bulkFail");
                } else if text.contains("自動オークション成立") {
                    play_se("auctionWin");
                    play_se("coin");
                } else if text.contains("落札") {
                    play_se("coin");
                } else if text.contains("公開で")
                    || text.contains("伏せ企画を完成")
                    || text.contains("伏せて")
                {
                    play_se("play");
                }
                // 接収で消えた束の開示カード
                let seized_name = if text.contains("BALKU成功") {
                    extract_quoted(&text, "違法建築「", "」")
                } else if text.contains("強制BALKU発動") {
                    extract_nth_quoted(&text, 2)
                } else {
                    None
                };
                if let Some(name) = seized_name {
                    a.reveal = Some((name, false, true));
                    let app2 = app.clone();
                    set_timeout(2100, move || {
                        let mut a2 = app2.borrow_mut();
                        if a2.reveal.as_ref().map(|r| r.2) == Some(true) {
                            a2.reveal = None;
                        }
                        drop(a2);
                        render_screen(&app2);
                    });
                }
            }
            // バナー（同じログでは二度出さない）
            if let Some((title, tone)) = event_banner(&text) {
                a.banner = Some(Banner {
                    log_id: log_id.clone(),
                    title: title.to_string(),
                    tone,
                });
                let app2 = app.clone();
                set_timeout(2200, move || {
                    let mut a2 = app2.borrow_mut();
                    if a2.banner.as_ref().map(|b| b.log_id.as_str()) == Some(log_id.as_str()) {
                        a2.banner = None;
                    }
                    drop(a2);
                    render(&app2);
                });
            }
        }
    }

    // 伏せ束が開示されたらフラッシュ＋開示カード
    {
        let mut a = app.borrow_mut();
        let mut flashes: Vec<String> = Vec::new();
        let mut reveal: Option<(String, bool)> = None;
        for p in arr(&st, "players") {
            for sub in arr(&p, "submitted") {
                let key = format!("{}:{}", num(&p, "seat"), txt(&sub, "id"));
                let face_up = sub.get("faceUp").and_then(|v| v.as_bool()) == Some(true);
                if a.prev_faceup.get(&key) == Some(&false) && face_up {
                    flashes.push(key.clone());
                    let proj = sub.get("project").cloned().unwrap_or(Value::Null);
                    reveal = Some((
                        txt(&proj, "name").to_string(),
                        sub.get("legal").and_then(|v| v.as_bool()) == Some(true),
                    ));
                }
                a.prev_faceup.insert(key, face_up);
            }
        }
        if !flashes.is_empty() {
            for k in &flashes {
                a.flash_keys.insert(k.clone());
            }
            if let Some((name, legal)) = reveal {
                a.reveal = Some((name, legal, false));
            }
            let app2 = app.clone();
            set_timeout(900, move || {
                app2.borrow_mut().flash_keys.clear();
                render_screen(&app2);
            });
            let app3 = app.clone();
            set_timeout(2100, move || {
                let mut a3 = app3.borrow_mut();
                if a3.reveal.as_ref().map(|r| r.2) == Some(false) {
                    a3.reveal = None;
                }
                drop(a3);
                render_screen(&app3);
            });
        }
    }

    // 自分の手番が来たら知らせる
    if phase == "active" {
        let active_seat = num(&st, "activeSeat");
        let mut a = app.borrow_mut();
        let prev = a.prev_active_seat;
        a.prev_active_seat = Some(active_seat);
        if prev.is_some() && prev != Some(active_seat) && active_seat == seat {
            play_se("turn");
        }
    }

    // 終局音（勝ち/負けを一度だけ）
    if phase == "finished" {
        let key = format!(
            "{}:{}",
            num(&st, "turn"),
            arr(&st, "finalScores")
                .iter()
                .map(|s| num(s, "seat").to_string())
                .collect::<Vec<_>>()
                .join(",")
        );
        let mut a = app.borrow_mut();
        if a.finish_key.as_deref() != Some(key.as_str()) {
            a.finish_key = Some(key);
            let winner = arr(&st, "winnerSeats")
                .iter()
                .any(|s| s.as_i64() == Some(seat));
            play_se(if winner { "win" } else { "lose" });
        }
    }

    // 自分のコイン増減ポップ
    if let Some(m) = me(&app.borrow()) {
        let coins = num(&m, "coins");
        let mut a = app.borrow_mut();
        let prev = a.prev_coins;
        a.prev_coins = Some(coins);
        if let Some(prev) = prev {
            if prev != coins {
                a.coin_pop = Some(coins - prev);
                let app2 = app.clone();
                set_timeout(1500, move || {
                    app2.borrow_mut().coin_pop = None;
                    render_screen(&app2);
                });
            }
        }
    }
}

fn extract_quoted(text: &str, start: &str, end: &str) -> Option<String> {
    let from = text.find(start)? + start.len();
    let to = text[from..].find(end)? + from;
    Some(text[from..to].to_string())
}

fn extract_nth_quoted(text: &str, n: usize) -> Option<String> {
    let mut rest = text;
    for i in 0..n {
        let from = rest.find('「')? + '「'.len_utf8();
        let to = rest[from..].find('」')? + from;
        if i + 1 == n {
            return Some(rest[from..to].to_string());
        }
        rest = &rest[to + '」'.len_utf8()..];
    }
    None
}

/// 大きなイベントのログだけをバナー表示用に拾う（原本 toEventBanner）。
fn event_banner(text: &str) -> Option<(&'static str, &'static str)> {
    if text.contains("強制BALKU発動") {
        Some(("確定BALKU", "danger"))
    } else if text.contains("BALKU成功") {
        Some(("違法建築を接収", "good"))
    } else if text.contains("BALKU失敗") {
        Some(("BALKU 失敗", "danger"))
    } else if text.contains("自動オークション成立") {
        Some(("落札成立", "good"))
    } else if text.contains("山札消尽") {
        Some(("最終精算", "warning"))
    } else if text.contains("脱落") {
        Some(("施工者脱落", "danger"))
    } else {
        None
    }
}

fn set_timeout(ms: i32, f: impl FnOnce() + 'static) {
    let closure = Closure::once_into_js(f);
    window()
        .set_timeout_with_callback_and_timeout_and_arguments_0(closure.as_ref().unchecked_ref(), ms)
        .ok();
}

/* --- 操作（REST） --- */

fn valid_name(app: &Shared) -> Option<String> {
    let name = app.borrow().name.trim().to_string();
    if !(2..=24).contains(&name.chars().count()) {
        app.borrow_mut().error = "名前は2〜24文字で入力してください。".to_string();
        render(app);
        return None;
    }
    Some(name)
}

fn create_room(app: &Shared) {
    let Some(name) = valid_name(app) else { return };
    if app.borrow().busy {
        return;
    }
    app.borrow_mut().busy = true;
    app.borrow_mut().error.clear();
    render(app);
    let (max_players, is_public) = {
        let a = app.borrow();
        (a.create_max, a.is_public)
    };
    let app2 = app.clone();
    spawn_local(async move {
        let body = json!({ "displayName": name, "maxPlayers": max_players, "isPublic": is_public });
        let result = post_json("/api/balku/rooms", &body).await;
        app2.borrow_mut().busy = false;
        match result {
            Ok((status, data)) if (200..300).contains(&status) => {
                if let (Some(code), Some(token)) = (
                    data.get("code").and_then(|v| v.as_str()),
                    data.get("playerToken").and_then(|v| v.as_str()),
                ) {
                    let session = Session {
                        code: code.to_string(),
                        token: token.to_string(),
                    };
                    set_session(&app2, Some(session));
                }
            }
            Ok((_, data)) => {
                app2.borrow_mut().error = error_text(&data, "ルームを作成できませんでした。");
            }
            Err(_) => {
                app2.borrow_mut().error = "通信に失敗しました。".to_string();
            }
        }
        render(&app2);
    });
}

fn join_room(app: &Shared, code: &str) {
    let Some(name) = valid_name(app) else { return };
    if app.borrow().busy {
        return;
    }
    let normalized = code.trim().to_uppercase();
    let valid = normalized.len() == 6
        && normalized
            .chars()
            .all(|c| c.is_ascii_uppercase() || ('2'..='9').contains(&c));
    if !valid {
        app.borrow_mut().error = "ルームコードは6文字で入力してください。".to_string();
        render(app);
        return;
    }
    app.borrow_mut().busy = true;
    app.borrow_mut().error.clear();
    render(app);
    let app2 = app.clone();
    spawn_local(async move {
        let body = json!({ "code": normalized, "displayName": name });
        let result = post_json("/api/balku/rooms/join", &body).await;
        app2.borrow_mut().busy = false;
        match result {
            Ok((status, data)) if (200..300).contains(&status) => {
                if let (Some(code), Some(token)) = (
                    data.get("code").and_then(|v| v.as_str()),
                    data.get("playerToken").and_then(|v| v.as_str()),
                ) {
                    let session = Session {
                        code: code.to_string(),
                        token: token.to_string(),
                    };
                    set_session(&app2, Some(session));
                    app2.borrow_mut().invite_code = None;
                }
            }
            Ok((_, data)) => {
                app2.borrow_mut().error = error_text(&data, "参加できませんでした。");
            }
            Err(_) => {
                app2.borrow_mut().error = "通信に失敗しました。".to_string();
            }
        }
        render(&app2);
    });
}

/// ゲームアクションの送信（原本 doMove。BALKU 系は 409 で1回だけ再送）。
fn do_move(app: &Shared, action: Value) {
    let (session, view) = {
        let a = app.borrow();
        (a.session.clone(), a.view.clone())
    };
    let (Some(session), Some(view)) = (session, view) else {
        return;
    };
    if app.borrow().busy {
        return;
    }
    app.borrow_mut().busy = true;
    app.borrow_mut().error.clear();
    match action.get("type").and_then(|v| v.as_str()) {
        Some("submit") => play_se("submit"),
        Some("buyMaterial") => play_se("shop"),
        Some("sellCards") => play_se("sell"),
        Some("bid") => play_se("bid"),
        Some("endTurn") => play_se("click"),
        _ => {}
    }
    let revision = view.get("revision").cloned().unwrap_or(Value::Null);
    let action_type = action
        .get("type")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let app2 = app.clone();
    spawn_local(async move {
        let url = format!("/api/balku/rooms/{}/move", session.code);
        let body = json!({
            "playerToken": session.token,
            "expectedRevision": revision,
            "action": action,
        });
        let mut result = post_json(&url, &body).await;
        // BALKU 系は 409 になりやすい局面があるため、最新盤面で1回だけ再送
        if let Ok((409, _)) = &result {
            if action_type == "bulkCall" || action_type == "forceBulk" {
                if let Some(fresh) = fetch_view(&app2).await {
                    let body = json!({
                        "playerToken": session.token,
                        "expectedRevision": fresh.get("revision").cloned().unwrap_or(Value::Null),
                        "action": action,
                    });
                    result = post_json(&url, &body).await;
                }
            }
        }
        app2.borrow_mut().busy = false;
        match result {
            Ok((409, data)) => {
                app2.borrow_mut().notice = error_text(&data, "盤面が更新されました。");
                render(&app2);
                fetch_view(&app2).await;
            }
            Ok((status, _data)) if (200..300).contains(&status) => {
                {
                    let mut a = app2.borrow_mut();
                    a.detail_seat = None;
                    a.preview = None;
                }
                fetch_view(&app2).await;
            }
            Ok((_, data)) => {
                app2.borrow_mut().error = error_text(&data, "操作できませんでした。");
                render(&app2);
            }
            Err(_) => {
                app2.borrow_mut().error = "通信に失敗しました。".to_string();
                render(&app2);
            }
        }
    });
}

fn do_host_action(app: &Shared, kind: &'static str) {
    let (session, view) = {
        let a = app.borrow();
        (a.session.clone(), a.view.clone())
    };
    let (Some(session), Some(view)) = (session, view) else {
        return;
    };
    if app.borrow().busy {
        return;
    }
    app.borrow_mut().busy = true;
    app.borrow_mut().error.clear();
    render(app);
    let app2 = app.clone();
    spawn_local(async move {
        let url = format!("/api/balku/rooms/{}/{}", session.code, kind);
        let body = json!({
            "playerToken": session.token,
            "expectedRevision": view.get("revision").cloned().unwrap_or(Value::Null),
        });
        let result = post_json(&url, &body).await;
        app2.borrow_mut().busy = false;
        match result {
            Ok((409, data)) => {
                app2.borrow_mut().notice = error_text(&data, "盤面が更新されました。");
                render(&app2);
                fetch_view(&app2).await;
            }
            Ok((status, _data)) if (200..300).contains(&status) => {
                fetch_view(&app2).await;
            }
            Ok((_, data)) => {
                app2.borrow_mut().error = error_text(&data, "操作できませんでした。");
                render(&app2);
            }
            Err(_) => {
                app2.borrow_mut().error = "通信に失敗しました。".to_string();
                render(&app2);
            }
        }
    });
}

fn leave_room(app: &Shared) {
    let (session, view) = {
        let a = app.borrow();
        if a.busy {
            return;
        }
        (a.session.clone(), a.view.clone())
    };
    let Some(session) = session else { return };
    app.borrow_mut().busy = true;
    render(app);
    let app2 = app.clone();
    spawn_local(async move {
        if let Some(view) = view {
            let url = format!("/api/balku/rooms/{}/leave", session.code);
            let body = json!({
                "playerToken": session.token,
                "expectedRevision": view.get("revision").cloned().unwrap_or(Value::Null),
            });
            if let Ok((status, data)) = post_json(&url, &body).await {
                if status == 409 {
                    app2.borrow_mut().busy = false;
                    app2.borrow_mut().notice =
                        error_text(&data, "盤面が更新されました。もう一度退出してください。");
                    render(&app2);
                    fetch_view(&app2).await;
                    return;
                }
            }
        }
        app2.borrow_mut().busy = false;
        app2.borrow_mut().error.clear();
        app2.borrow_mut().notice.clear();
        set_session(&app2, None);
        render(&app2);
    });
}

fn do_cpu(app: &Shared, action: &'static str, seat: Option<i64>) {
    let Some(session) = app.borrow().session.clone() else {
        return;
    };
    if app.borrow().busy {
        return;
    }
    app.borrow_mut().busy = true;
    app.borrow_mut().error.clear();
    render(app);
    let app2 = app.clone();
    spawn_local(async move {
        let url = format!("/api/balku/rooms/{}/cpu", session.code);
        let mut body = json!({ "playerToken": session.token, "action": action });
        if let Some(seat) = seat {
            body["seat"] = json!(seat);
        }
        let result = post_json(&url, &body).await;
        app2.borrow_mut().busy = false;
        match result {
            Ok((status, _data)) if (200..300).contains(&status) => {
                play_se("click");
                fetch_view(&app2).await;
            }
            Ok((_, data)) => {
                app2.borrow_mut().error = error_text(&data, "CPUを操作できませんでした。");
                render(&app2);
            }
            Err(_) => {
                app2.borrow_mut().error = "通信に失敗しました。".to_string();
                render(&app2);
            }
        }
    });
}

/* --- 描画 --- */

fn render(app: &Shared) {
    render_header(app);
    render_screen(app);
    render_chat(app);
}

fn render_header(app: &Shared) {
    let a = app.borrow();
    let box_el = a.header_box.clone();
    clear(&box_el);
    let active = state(&a)
        .map(|st| txt(&st, "phase") == "active")
        .unwrap_or(false)
        && a.view.is_some();
    if !active {
        // パンくず＋見出し（対戦中は畳む。原本 header）
        let nav = elc("nav", "breadcrumbs");
        nav.set_attribute("aria-label", "パンくず").ok();
        let link = elt("a", "", "ゲーム");
        link.set_attribute("href", "/games").ok();
        push(&nav, &link);
        push(&nav, &elt("span", "", " / "));
        push(&nav, &elt("span", "", "BALKU"));
        push(&box_el, &nav);
        let heading = elc("div", "page-heading compact-heading");
        push(&heading, &elt("h1", "", "BALKU"));
        push(
            &heading,
            &elt(
                "p",
                "muted",
                "素材を集めて企画を完成させる、オンライン建築ブラフ。",
            ),
        );
        push(&box_el, &heading);
        // サウンドバー（BGM / SE の個別ミュート）
        let bar = elc("div", "balku-soundbar");
        bar.set_attribute("role", "group").ok();
        bar.set_attribute("aria-label", "サウンド設定").ok();
        let settings = load_sound_settings();
        let bgm = sound_toggle_btn(
            "bgm",
            &format!("♪ BGM {}", if settings.bgm { "ON" } else { "OFF" }),
            settings.bgm,
            app,
        );
        let se = sound_toggle_btn(
            "se",
            &format!("SE {}", if settings.se { "ON" } else { "OFF" }),
            settings.se,
            app,
        );
        push(&bar, &bgm);
        push(&bar, &se);
        push(&box_el, &bar);
    }
    if !a.error.is_empty() {
        let e = elt("p", "balku-error", &a.error);
        e.set_attribute("role", "alert").ok();
        push(&box_el, &e);
    }
    if !a.notice.is_empty() {
        push(&box_el, &elt("p", "balku-notice", &a.notice));
    }
}

fn sound_toggle_btn(key: &'static str, label: &str, on: bool, app: &Shared) -> HtmlButtonElement {
    let b = btn(
        if on {
            "balku-snd-btn balku-snd-on"
        } else {
            "balku-snd-btn"
        },
        label,
    );
    b.set_attribute("aria-pressed", if on { "true" } else { "false" })
        .ok();
    let app2 = app.clone();
    on_click(&b, move || {
        unlock_audio();
        let cur = load_sound_settings();
        let next = match key {
            "bgm" => SoundSettings {
                bgm: !cur.bgm,
                se: cur.se,
            },
            _ => SoundSettings {
                bgm: cur.bgm,
                se: !cur.se,
            },
        };
        save_sound_settings(next);
        if key == "se" && next.se {
            play_se("click");
        }
        render(&app2);
    });
    b
}

fn render_screen(app: &Shared) {
    let a = app.borrow();
    let box_el = a.screen_box.clone();
    clear(&box_el);
    let session = a.session.clone();
    let view = a.view.clone();
    drop(a);
    match (session, view) {
        (None, _) => render_entry(app, &box_el),
        (Some(session), None) => {
            push(
                &box_el,
                &elt("p", "muted", &format!("ルーム {} に接続中…", session.code)),
            );
            let b = btn("balku-btn balku-btn-ghost", "接続をやめる");
            let app2 = app.clone();
            on_click(&b, move || {
                set_session(&app2, None);
                render(&app2);
            });
            push(&box_el, &b);
        }
        (Some(session), Some(view)) => {
            let st = view.get("state").cloned().unwrap_or(Value::Null);
            match txt(&view, "status") {
                "lobby" => render_lobby(app, &box_el, &session, &view, &st),
                "finished" => render_finished(app, &box_el, &view, &st),
                _ => render_active(app, &box_el, &session, &view, &st),
            }
        }
    }
}

/* --- 入室画面 --- */

fn balku_name_field(app: &Shared) -> Element {
    let label = elc("label", "balku-field");
    push(&label, &elt("span", "", "あなたの名前"));
    let input = text_input("balku-input", "2〜24文字");
    input.set_max_length(24);
    input.set_value(&app.borrow().name);
    let app2 = app.clone();
    let input2 = input.clone();
    let closure = Closure::wrap(Box::new(move || {
        save_name(&app2, &input2.value());
    }) as Box<dyn FnMut()>);
    input
        .add_event_listener_with_callback("input", closure.as_ref().unchecked_ref())
        .ok();
    closure.forget();
    push(&label, &input);
    label
}

fn render_entry(app: &Shared, box_el: &Element) {
    let table = elc("div", "balku-table balku-table-lobby");
    let steps = elc("ol", "balku-steps");
    for (n, text) in [
        ("1.", "素材を集めて企画を完成させる"),
        ("2.", "伏せ提出でブラフ、怪しければ BALKU で暴く"),
        ("3.", "山札が尽きたら最終精算。高得点の勝ち"),
    ] {
        let li = el("li");
        push(&li, &elt("strong", "", n));
        text_node(&li, &format!(" {text}"));
        push(&steps, &li);
    }
    push(&table, &steps);

    // 招待パネル
    if let Some(code) = app.borrow().invite_code.clone() {
        let panel = elc("section", "balku-panel balku-invite-panel");
        push(&panel, &elt("h2", "", &format!("ルーム {code} への招待")));
        push(&panel, &balku_name_field(app));
        let actions = elc("div", "balku-actions");
        let join = btn("balku-btn balku-btn-primary", "このルームに参加");
        join.set_disabled(app.borrow().busy);
        {
            let app2 = app.clone();
            let code2 = code.clone();
            on_click(&join, move || join_room(&app2, &code2));
        }
        push(&actions, &join);
        let close = btn("balku-btn balku-btn-ghost", "閉じる");
        {
            let app2 = app.clone();
            on_click(&close, move || {
                app2.borrow_mut().invite_code = None;
                render(&app2);
            });
        }
        push(&actions, &close);
        push(&panel, &actions);
        push(&table, &panel);
    }

    let grid = elc("div", "balku-lobby-grid");
    // 作成 / 参加パネル
    let panel = elc("section", "balku-panel");
    push(&panel, &elt("h2", "", "ルームを作成 / 参加"));
    push(&panel, &balku_name_field(app));
    let field = elc("div", "balku-field");
    push(&field, &elt("span", "", "人数（作成時）"));
    let seg = elc("div", "balku-segmented");
    seg.set_attribute("role", "group").ok();
    seg.set_attribute("aria-label", "人数").ok();
    for n in [2u32, 3, 4] {
        let selected = app.borrow().create_max == n;
        let b = btn(
            if selected {
                "balku-segmented-active"
            } else {
                ""
            },
            &format!("{n}人"),
        );
        b.set_attribute("aria-pressed", if selected { "true" } else { "false" })
            .ok();
        let app2 = app.clone();
        on_click(&b, move || {
            app2.borrow_mut().create_max = n;
            render(&app2);
        });
        push(&seg, &b);
    }
    push(&field, &seg);
    push(&panel, &field);
    let check = elc("label", "balku-check");
    let checkbox = text_input("", "");
    checkbox.set_type("checkbox");
    checkbox.set_checked(app.borrow().is_public);
    {
        let app2 = app.clone();
        let checkbox2 = checkbox.clone();
        let closure = Closure::wrap(Box::new(move || {
            app2.borrow_mut().is_public = checkbox2.checked();
        }) as Box<dyn FnMut()>);
        checkbox
            .add_event_listener_with_callback("change", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    push(&check, &checkbox);
    text_node(&check, " 公開ルームにする（一覧に載せる）");
    push(&panel, &check);
    let create = btn("balku-btn balku-btn-primary", "ルームを作成");
    create.set_disabled(app.borrow().busy);
    {
        let app2 = app.clone();
        on_click(&create, move || create_room(&app2));
    }
    push(&panel, &create);
    let join_row = elc("div", "balku-join-row");
    let code_input = text_input("balku-input balku-code-input", "コード6文字");
    code_input.set_max_length(6);
    code_input.set_attribute("aria-label", "ルームコード").ok();
    code_input.set_value(&app.borrow().join_code);
    {
        let app2 = app.clone();
        let input2 = code_input.clone();
        let closure = Closure::wrap(Box::new(move || {
            let upper = input2.value().to_uppercase();
            input2.set_value(&upper);
            app2.borrow_mut().join_code = upper;
        }) as Box<dyn FnMut()>);
        code_input
            .add_event_listener_with_callback("input", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    push(&join_row, &code_input);
    let join = btn("balku-btn", "参加");
    join.set_disabled(app.borrow().busy);
    {
        let app2 = app.clone();
        on_click(&join, move || {
            let code = app2.borrow().join_code.clone();
            join_room(&app2, &code);
        });
    }
    push(&join_row, &join);
    push(&panel, &join_row);
    push(&grid, &panel);

    // 公開ルームパネル
    let public_panel = elc("section", "balku-panel");
    push(&public_panel, &elt("h2", "", "公開ルーム"));
    let rooms = app.borrow().public_rooms.clone();
    if rooms.is_empty() {
        push(
            &public_panel,
            &elt("p", "muted", "いま入れる公開ルームはありません。"),
        );
    } else {
        let list = elc("div", "balku-public-list");
        for room in &rooms {
            let code = txt(room, "code").to_string();
            let row = elc("div", "balku-public-row");
            push(&row, &elt("span", "balku-public-code", &code));
            push(
                &row,
                &elt(
                    "span",
                    "muted",
                    &format!(
                        "{} / {} 人",
                        num(room, "playerCount"),
                        num(room, "maxPlayers")
                    ),
                ),
            );
            let join = btn("balku-btn", "参加");
            join.set_disabled(
                app.borrow().busy || num(room, "playerCount") >= num(room, "maxPlayers"),
            );
            let app2 = app.clone();
            on_click(&join, move || join_room(&app2, &code));
            push(&row, &join);
            push(&list, &row);
        }
        push(&public_panel, &list);
    }
    push(&grid, &public_panel);
    push(&table, &grid);
    push(box_el, &table);
}

/* --- 待機画面 --- */

fn render_lobby(app: &Shared, box_el: &Element, session: &Session, view: &Value, st: &Value) {
    let table = elc("div", "balku-table");
    let panel = elc("section", "balku-panel");
    push(&panel, &elt("h2", "", "待機中"));
    let code_row = elc("div", "balku-room-code-row");
    push(&code_row, &elt("span", "balku-room-code", &session.code));
    let copy = copy_button(app, true);
    push(&code_row, &copy);
    let link = copy_button(app, false);
    push(&code_row, &link);
    push(&panel, &code_row);
    push(
        &panel,
        &elt(
            "p",
            "muted",
            "招待リンクかコードを共有すると、他のプレイヤーが参加できます。",
        ),
    );
    let seat = my_seat(&app.borrow());
    let is_host = view.pointer("/player/isHost").and_then(|v| v.as_bool()) == Some(true);
    let cpu_seats: Vec<i64> = arr(view, "cpuSeats")
        .iter()
        .filter_map(|v| v.as_i64())
        .collect();
    let list = elc("div", "balku-player-list");
    let players = arr(st, "players");
    for p in &players {
        let p_seat = num(p, "seat");
        let row = elc("div", "balku-player-row");
        let span = el("span");
        let mut label = txt(p, "name").to_string();
        if p_seat == seat {
            label.push_str("（あなた）");
        }
        if p_seat == 0 {
            label.push_str("（ホスト）");
        }
        text_node(&span, &label);
        if cpu_seats.contains(&p_seat) {
            push(&span, &elt("span", "balku-badge balku-badge-cpu", "CPU"));
        }
        push(&row, &span);
        if is_host && cpu_seats.contains(&p_seat) {
            let remove = btn("balku-btn balku-btn-ghost balku-cpu-remove", "外す");
            remove.set_disabled(app.borrow().busy);
            let app2 = app.clone();
            on_click(&remove, move || do_cpu(&app2, "remove", Some(p_seat)));
            push(&row, &remove);
        }
        push(&list, &row);
    }
    push(&panel, &list);
    push(
        &panel,
        &elt(
            "p",
            "muted",
            &format!("{} / {} 人", players.len(), num(view, "maxPlayers")),
        ),
    );
    let actions = elc("div", "balku-actions");
    if is_host {
        let start = btn("balku-btn balku-btn-primary", "対戦を開始");
        start.set_disabled(app.borrow().busy || players.len() < 2);
        let app2 = app.clone();
        on_click(&start, move || do_host_action(&app2, "start"));
        push(&actions, &start);
    } else {
        push(&actions, &elt("p", "muted", "ホストの開始を待っています…"));
    }
    if is_host && (players.len() as i64) < num(view, "maxPlayers") {
        let add = btn("balku-btn", "CPUを追加");
        add.set_disabled(app.borrow().busy);
        let app2 = app.clone();
        on_click(&add, move || do_cpu(&app2, "add", None));
        push(&actions, &add);
    }
    let leave = btn("balku-btn balku-btn-ghost", "退出");
    leave.set_disabled(app.borrow().busy);
    {
        let app2 = app.clone();
        on_click(&leave, move || leave_room(&app2));
    }
    push(&actions, &leave);
    push(&panel, &actions);
    if is_host && players.len() < 2 {
        push(
            &panel,
            &elt(
                "p",
                "muted",
                "あと1席で開始できます。参加者を待つか、CPUを追加してください。",
            ),
        );
    }
    push(&table, &panel);
    push(box_el, &table);
}

fn copy_button(app: &Shared, is_code: bool) -> HtmlButtonElement {
    let a = app.borrow();
    let label = if is_code {
        if a.copied {
            "コピーしました"
        } else {
            "コードをコピー"
        }
    } else if a.copied_link {
        "コピーしました"
    } else {
        "招待リンクをコピー"
    };
    let b = btn("balku-btn", label);
    let app2 = app.clone();
    on_click(&b, move || {
        let Some(session) = app2.borrow().session.clone() else {
            return;
        };
        let text = if is_code {
            session.code.clone()
        } else {
            format!("{SITE_URL}/games/balku?room={}", session.code)
        };
        copy_text(&app2, &text, is_code);
    });
    b
}

fn copy_text(app: &Shared, text: &str, is_code: bool) {
    let promise = window().navigator().clipboard().write_text(text);
    let app2 = app.clone();
    let fallback = text.to_string();
    spawn_local(async move {
        match wasm_bindgen_futures::JsFuture::from(promise).await {
            Ok(_) => {
                {
                    let mut a = app2.borrow_mut();
                    if is_code {
                        a.copied = true;
                    } else {
                        a.copied_link = true;
                    }
                }
                render(&app2);
                let app3 = app2.clone();
                set_timeout(1500, move || {
                    let mut a = app3.borrow_mut();
                    a.copied = false;
                    a.copied_link = false;
                    drop(a);
                    render(&app3);
                });
            }
            Err(_) => {
                let mut a = app2.borrow_mut();
                a.notice = if is_code {
                    format!("ルームコード: {fallback}")
                } else {
                    format!("招待リンク: {fallback}")
                };
                drop(a);
                render(&app2);
            }
        }
    });
}

/* --- 終了画面 --- */

fn render_finished(app: &Shared, box_el: &Element, view: &Value, st: &Value) {
    render_banner(app, box_el, st);
    let table = elc("div", "balku-table");
    let panel = elc("section", "balku-panel balku-panel-results");
    let seat = my_seat(&app.borrow());
    let winner_seats: Vec<i64> = arr(st, "winnerSeats")
        .iter()
        .filter_map(|v| v.as_i64())
        .collect();
    if winner_seats.contains(&seat) {
        let confetti = elc("div", "balku-confetti");
        confetti.set_attribute("aria-hidden", "true").ok();
        let colors = ["#f5c518", "#39bfe8", "#57c785", "#fdf6dd"];
        for i in 0..18 {
            let s = el("span");
            set_style(
                &s,
                &format!(
                    "left:{}%;animation-delay:{:.2}s;background:{}",
                    (i * 53) % 96 + 2,
                    (i % 6) as f64 * 0.14,
                    colors[i % 4]
                ),
            );
            push(&confetti, &s);
        }
        push(&panel, &confetti);
    }
    push(&panel, &elt("h2", "", "最終精算"));
    let scores = arr(st, "finalScores");
    let winner_names: Vec<String> = scores
        .iter()
        .filter(|s| winner_seats.contains(&num(s, "seat")))
        .map(|s| txt(s, "name").to_string())
        .collect();
    let winner_text = if winner_seats.len() > 1 {
        format!("共同勝利: {}", winner_names.join(" / "))
    } else {
        format!(
            "勝者: {}",
            winner_names
                .first()
                .cloned()
                .unwrap_or_else(|| "—".to_string())
        )
    };
    push(&panel, &elt("p", "balku-winner", &winner_text));
    let table_el = elc("table", "balku-results");
    let thead = el("thead");
    let tr = el("tr");
    for h in ["順位", "会社", "提出点", "ボーナス", "合計"] {
        push(&tr, &elt("th", "", h));
    }
    push(&thead, &tr);
    push(&table_el, &thead);
    let tbody = el("tbody");
    for (index, score) in scores.iter().enumerate() {
        let s_seat = num(score, "seat");
        let row = elc(
            "tr",
            if winner_seats.contains(&s_seat) {
                "balku-result-row balku-result-win"
            } else {
                "balku-result-row"
            },
        );
        set_style(
            &row,
            &format!("animation-delay:{:.2}s", index as f64 * 0.35),
        );
        push(&row, &elt("td", "", &(index + 1).to_string()));
        let mut name = txt(score, "name").to_string();
        if s_seat == seat {
            name.push_str("（あなた）");
        }
        push(&row, &elt("td", "", &name));
        let delay = (index * 350) as i32;
        let td1 = el("td");
        count_up(&td1, num(score, "submittedPoints"), delay);
        push(&row, &td1);
        let td2 = el("td");
        count_up(&td2, num(score, "bonusPoints"), delay);
        push(&row, &td2);
        let td3 = el("td");
        let strong = el("strong");
        let span = el("span");
        count_up(&span, num(score, "points"), delay);
        push(&strong, &span);
        text_node(&strong, " PT");
        push(&td3, &strong);
        push(&row, &td3);
        push(&tbody, &row);
    }
    push(&table_el, &tbody);
    push(&panel, &table_el);
    let is_host = view.pointer("/player/isHost").and_then(|v| v.as_bool()) == Some(true);
    let actions = elc("div", "balku-actions");
    if is_host {
        let restart = btn("balku-btn balku-btn-primary", "再戦を準備");
        restart.set_disabled(app.borrow().busy);
        let app2 = app.clone();
        on_click(&restart, move || do_host_action(&app2, "restart"));
        push(&actions, &restart);
    }
    let leave = btn("balku-btn balku-btn-ghost", "退出");
    leave.set_disabled(app.borrow().busy);
    {
        let app2 = app.clone();
        on_click(&leave, move || leave_room(&app2));
    }
    push(&actions, &leave);
    push(&panel, &actions);
    if !is_host {
        push(&panel, &elt("p", "muted", "再戦の準備はホストが行います。"));
    }
    push(&table, &panel);
    push(box_el, &table);
}

/// 最終精算の点数カウントアップ（原本 CountUp: 550ms で数える）。
#[allow(clippy::type_complexity)]
fn count_up(target: &Element, value: i64, delay_ms: i32) {
    target.set_text_content(Some("0"));
    let reduced = window()
        .match_media("(prefers-reduced-motion: reduce)")
        .ok()
        .flatten()
        .map(|m| m.matches())
        .unwrap_or(false);
    if reduced {
        target.set_text_content(Some(&value.to_string()));
        return;
    }
    let target = target.clone();
    let started = Rc::new(RefCell::new(None::<f64>));
    let closure_holder: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
    let started2 = started.clone();
    let closure = Closure::wrap(Box::new(move || {
        let now = js_sys::Date::now();
        let mut s = started2.borrow_mut();
        if s.is_none() {
            *s = Some(now + delay_ms as f64);
        }
        let start = s.unwrap();
        let p = ((now - start) / 550.0).clamp(0.0, 1.0);
        target.set_text_content(Some(&((value as f64 * p).round() as i64).to_string()));
    }) as Box<dyn FnMut()>);
    // requestAnimationFrame の代わりに 16ms 間隔で近似する
    let id = window()
        .set_interval_with_callback_and_timeout_and_arguments_0(
            closure.as_ref().unchecked_ref(),
            16,
        )
        .unwrap_or(0);
    *closure_holder.borrow_mut() = Some(closure);
    // 完了後に interval と closure を片付ける
    let holder3 = closure_holder.clone();
    set_timeout(delay_ms + 700, move || {
        window().clear_interval_with_handle(id);
        holder3.borrow_mut().take();
    });
}

fn render_banner(app: &Shared, box_el: &Element, st: &Value) {
    let Some(banner) = app.borrow().banner.clone() else {
        return;
    };
    let div = elc("div", &format!("balku-banner balku-banner-{}", banner.tone));
    div.set_attribute("role", "status").ok();
    div.set_attribute("aria-live", "polite").ok();
    push(&div, &elt("strong", "", &banner.title));
    let latest = arr(st, "logs").first().cloned().unwrap_or(Value::Null);
    let text = if txt(&latest, "id") == banner.log_id {
        txt(&latest, "text").to_string()
    } else {
        String::new()
    };
    push(&div, &elt("span", "", &text));
    push(box_el, &div);
}

fn text_node(parent: &Element, text: &str) {
    let node = document().create_text_node(text);
    parent.append_child(node.as_ref()).ok();
}

/// URL の ?room= から招待コードを読む。
fn invite_from_search() -> Option<String> {
    let search = window().location().search().ok()?;
    for pair in search.trim_start_matches('?').split('&') {
        let mut it = pair.splitn(2, '=');
        if it.next() == Some("room") {
            let raw = it.next().unwrap_or("");
            let decoded = js_sys::decode_uri_component(raw).ok()?.as_string()?;
            let normalized = decoded.trim().to_uppercase();
            let valid = normalized.len() == 6
                && normalized
                    .chars()
                    .all(|c| c.is_ascii_uppercase() || ('2'..='9').contains(&c));
            return if valid { Some(normalized) } else { None };
        }
    }
    None
}

/* --- 対戦画面 --- */

fn now_ms() -> f64 {
    js_sys::Date::now()
}

fn timer_bar(sec: i64, total: i64) -> Element {
    let pct = ((sec as f64 / total as f64) * 100.0).clamp(0.0, 100.0);
    let level = if pct <= 25.0 {
        " balku-timerbar-danger"
    } else if pct <= 50.0 {
        " balku-timerbar-warn"
    } else {
        ""
    };
    let outer = elc("span", &format!("balku-timerbar{level}"));
    outer.set_attribute("aria-hidden", "true").ok();
    let fill = elc("span", "balku-timerbar-fill");
    set_style(&fill, &format!("width:{}%", pct.round() as i64));
    push(&outer, &fill);
    outer
}

fn card_back(mini: bool) -> Element {
    elt(
        "span",
        if mini {
            "balku-cardback balku-cardback-mini"
        } else {
            "balku-cardback"
        },
        "B",
    )
}

fn back_stack(count: i64) -> Element {
    let s = elc("span", "balku-backstack");
    s.set_attribute("aria-label", &format!("カード {count}枚"))
        .ok();
    push(&s, &card_back(true));
    push(
        &s,
        &elt("span", "balku-backstack-count", &format!("×{count}")),
    );
    s
}

fn project_art_el(card: &Value, mini: bool) -> Element {
    let name = txt(card, "name");
    let effect_type = card
        .pointer("/effect/type")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let wrap = el("span");
    wrap.set_inner_html(&project_art_html(name, effect_type, mini));
    // svg 要素だけを取り出す（ラッパーを残さない）
    if let Some(svg) = wrap.first_element_child() {
        return svg;
    }
    wrap
}

fn mat_face_el(kind: &str, premium: bool, mini: bool) -> Element {
    let wrap = el("span");
    wrap.set_inner_html(&mat_face_html(kind, premium, mini));
    if let Some(face) = wrap.first_element_child() {
        return face;
    }
    wrap
}

/// 企画カードの頭（名前＋点数）＋アート。
fn project_card_head(card: &Value) -> Element {
    let head = elc("span", "balku-card-head");
    push(&head, &elt("strong", "", txt(card, "name")));
    push(
        &head,
        &elt("span", "", &format!("{} PT", num(card, "points"))),
    );
    head
}

fn hand_of(me: &Value) -> Vec<Value> {
    arr(me, "hand")
}

fn hand_projects(me: &Value) -> Vec<Value> {
    hand_of(me)
        .into_iter()
        .filter(|c| txt(c, "kind") == "project")
        .collect()
}

fn hand_materials(me: &Value) -> Vec<Value> {
    hand_of(me)
        .into_iter()
        .filter(|c| txt(c, "kind") == "material")
        .collect()
}

fn owned_count(me: &Value, kind: &str) -> i64 {
    hand_materials(me)
        .iter()
        .filter(|c| txt(c, "material") == kind)
        .count() as i64
}

fn attach_of(app: &App, me: &Value, kind: &str) -> i64 {
    let want = app.attach.get(kind).copied().unwrap_or(0);
    want.min(owned_count(me, kind))
}

/// 種類ごとの添付数 → 実カードID（手札の先頭から割り当て。原本 buildMaterialIds）。
fn build_material_ids(app: &App, me: &Value) -> Vec<String> {
    let mats = hand_materials(me);
    let mut ids = Vec::new();
    for kind in MARKET_MATERIALS {
        let n = attach_of(app, me, kind);
        for c in mats
            .iter()
            .filter(|c| txt(c, "material") == kind)
            .take(n.max(0) as usize)
        {
            ids.push(txt(c, "id").to_string());
        }
    }
    ids
}

fn place_project(app: &Shared, card: &Value) {
    let me_val = me(&app.borrow());
    let mut a = app.borrow_mut();
    a.selected_project = Some(txt(card, "id").to_string());
    a.attach.clear();
    if let Some(m) = &me_val {
        if let Some(reqs) = card.get("requirements").and_then(|v| v.as_object()) {
            for (kind, amount) in reqs {
                let n = owned_count(m, kind).min(amount.as_i64().unwrap_or(0));
                a.attach.insert(kind.clone(), n);
            }
        }
    }
    a.target_seat = None;
}

fn select_project(app: &Shared, card: &Value) {
    play_se("select");
    let id = txt(card, "id").to_string();
    let already = app.borrow().selected_project.as_deref() == Some(id.as_str());
    if already {
        let mut a = app.borrow_mut();
        a.selected_project = None;
        a.attach.clear();
        a.target_seat = None;
        a.bundle_held = false;
        drop(a);
        render_screen(app);
        return;
    }
    app.borrow_mut().bundle_held = false;
    place_project(app, card);
    render_screen(app);
}

fn submit_selected(app: &Shared, face_up: bool) {
    let a = app.borrow();
    let Some(st) = state(&a) else { return };
    let Some(m) = me(&a) else { return };
    let my_turn = num(&st, "activeSeat") == my_seat(&a)
        && m.get("eliminated").and_then(|v| v.as_bool()) != Some(true);
    let Some(selected_id) = a.selected_project.clone() else {
        return;
    };
    let Some(project) = hand_projects(&m)
        .into_iter()
        .find(|c| txt(c, "id") == selected_id)
    else {
        return;
    };
    let needs_target = TARGETED_EFFECTS
        .iter()
        .any(|t| Some(*t) == project.pointer("/effect/type").and_then(|v| v.as_str()));
    let target = a.target_seat;
    let ids = build_material_ids(&a, &m);
    let busy = a.busy;
    drop(a);
    if !my_turn || busy || (needs_target && target.is_none()) {
        play_se("error");
        return;
    }
    let mut action = json!({
        "type": "submit",
        "projectId": selected_id,
        "materialIds": ids,
        "faceUp": face_up,
    });
    if needs_target {
        action["targetSeat"] = json!(target);
    }
    {
        let mut a = app.borrow_mut();
        a.selected_project = None;
        a.attach.clear();
        a.target_seat = None;
        a.bundle_held = false;
    }
    do_move(app, action);
}

fn render_active(app: &Shared, box_el: &Element, session: &Session, view: &Value, st: &Value) {
    render_banner(app, box_el, st);
    let a = app.borrow();
    let seat = my_seat(&a);
    let Some(m) = me(&a) else {
        push(box_el, &elt("p", "muted", "対戦情報を読み込み中…"));
        return;
    };
    let cpu_seats: Vec<i64> = arr(view, "cpuSeats")
        .iter()
        .filter_map(|v| v.as_i64())
        .collect();
    let active_seat = num(st, "activeSeat");
    let my_turn =
        active_seat == seat && m.get("eliminated").and_then(|v| v.as_bool()) != Some(true);
    let turn_sec = st
        .get("turnDeadlineAt")
        .and_then(|v| v.as_f64())
        .map(|d| (((d - now_ms()) / 1000.0).ceil() as i64).max(0));
    let deck_initial = num(st, "deckInitialCount");
    let deck_count = num(st, "deckCount");
    let deck_pct = if deck_initial > 0 {
        ((deck_count as f64 / deck_initial as f64) * 100.0)
            .round()
            .clamp(0.0, 100.0) as i64
    } else {
        0
    };
    let my_points = score_points(&m);
    let selected_project = a.selected_project.as_ref().and_then(|id| {
        hand_projects(&m)
            .into_iter()
            .find(|c| txt(c, "id") == id.as_str())
    });
    let needs_target = selected_project
        .as_ref()
        .map(|p| {
            TARGETED_EFFECTS
                .iter()
                .any(|t| Some(*t) == p.pointer("/effect/type").and_then(|v| v.as_str()))
        })
        .unwrap_or(false);
    let target_picking = selected_project.is_some() && needs_target && my_turn;
    let menu_open = a.menu_open;
    let market_open = a.market_open;
    let sync_polling = a.sync_polling;
    let busy = a.busy;
    drop(a);

    let table = elc("div", "balku-table balku-table-game");

    // メニューボタン＋ドロワー
    let menu_btn = btn("balku-menu-btn", "");
    menu_btn
        .set_attribute("aria-expanded", if menu_open { "true" } else { "false" })
        .ok();
    menu_btn.set_attribute("aria-label", "メニューを開く").ok();
    for _ in 0..3 {
        push(&menu_btn, &el("span"));
    }
    {
        let app2 = app.clone();
        on_click(&menu_btn, move || {
            let mut a = app2.borrow_mut();
            a.menu_open = !a.menu_open;
            drop(a);
            render_screen(&app2);
        });
    }
    push(&table, &menu_btn);
    if menu_open {
        push(&table, &menu_drawer(app, session, st, &m, sync_polling));
    }

    // 上段: 他社席
    let seats = elc("div", "balku-seats");
    seats.set_attribute("data-drop", "pass").ok();
    for p in arr(st, "players").iter().filter(|p| num(p, "seat") != seat) {
        push(
            &seats,
            &seat_el(
                app,
                st,
                p,
                seat,
                active_seat,
                turn_sec,
                &cpu_seats,
                target_picking,
            ),
        );
    }
    push(&table, &seats);

    // 中央: 場＋市場の棚
    let fieldrow = elc("div", "balku-fieldrow");
    let field = elc("div", "balku-field");
    {
        // 束を持ち上げ中は場タップ＝提出（左半分=公開 / 右半分=伏せ）
        let app2 = app.clone();
        let field2 = field.clone();
        let closure = Closure::wrap(Box::new(move |event: web_sys::MouseEvent| {
            let a = app2.borrow();
            if !a.bundle_held || a.selected_project.is_none() {
                return;
            }
            drop(a);
            event.stop_propagation();
            let rect = field2.get_bounding_client_rect();
            let open = (event.client_x() as f64) < rect.left() + rect.width() / 2.0;
            submit_selected(&app2, open);
        }) as Box<dyn FnMut(_)>);
        field
            .add_event_listener_with_callback_and_bool(
                "click",
                closure.as_ref().unchecked_ref(),
                true,
            )
            .ok();
        closure.forget();
    }
    let auction = st.get("auction").filter(|v| !v.is_null()).cloned();
    match &auction {
        Some(auction) => {
            push(&field, &auction_el(app, st, auction, &m, seat, busy));
        }
        None => {
            push(&field, &myfield_el(app, &m, my_points));
        }
    }
    push(&fieldrow, &field);
    // 市場の棚タブ
    let tab = els("div", "balku-shelf-tab", "");
    tab.set_text_content(Some("調達市場"));
    tab.set_attribute("role", "button").ok();
    tab.set_attribute("tabindex", "0").ok();
    tab.set_attribute("aria-expanded", if market_open { "true" } else { "false" })
        .ok();
    {
        let app2 = app.clone();
        on_click(&tab, move || {
            let mut a = app2.borrow_mut();
            a.market_open = !a.market_open;
            drop(a);
            render_screen(&app2);
        });
    }
    push(&fieldrow, &tab);
    if market_open {
        push(&fieldrow, &market_el(app, &m, my_turn, busy));
    }
    push(&table, &fieldrow);

    // 下段: 自分の領域
    let self_el = self_area(
        app, st, &m, seat, my_turn, turn_sec, deck_pct, my_points, busy,
    );
    push(&table, &self_el);

    // 施工シート（企画選択時）
    if let Some(project) = &selected_project {
        push(
            &table,
            &build_sheet(app, st, &m, project, my_turn, turn_sec, needs_target),
        );
    }
    // 詳細シート
    if let Some(detail_seat) = app.borrow().detail_seat {
        if let Some(p) = player_by_seat(st, detail_seat) {
            push(&table, &detail_sheet(app, st, &p, &m, seat, &cpu_seats));
        }
    }
    // 拡大プレビュー
    if let Some(preview) = app.borrow().preview.clone() {
        push(&table, &preview_overlay(app, &preview, &m));
    }
    // 開示カード
    if let Some((name, legal, seized)) = app.borrow().reveal.clone() {
        push(&table, &reveal_overlay(&name, legal, seized));
    }
    push(box_el, &table);
}

fn menu_drawer(
    app: &Shared,
    session: &Session,
    st: &Value,
    m: &Value,
    sync_polling: bool,
) -> Element {
    let drawer = elc("div", "balku-menu-drawer");
    // ルーム
    let sec = elc("div", "balku-menu-sec");
    push(&sec, &elt("h3", "", "ルーム"));
    let row = elc("div", "balku-menu-row");
    push(&row, &elt("code", "balku-code", &session.code));
    let copy = copy_button(app, true);
    copy.set_attribute("class", "balku-btn balku-btn-ghost")
        .ok();
    push(&row, &copy);
    let link = copy_button(app, false);
    link.set_attribute("class", "balku-btn balku-btn-ghost")
        .ok();
    push(&row, &link);
    push(&sec, &row);
    if sync_polling {
        push(&sec, &elt("p", "balku-sync-note", "ポーリングで同期中"));
    }
    push(&drawer, &sec);
    // サウンド
    let sec = elc("div", "balku-menu-sec");
    push(&sec, &elt("h3", "", "サウンド"));
    let row = elc("div", "balku-menu-row");
    let settings = load_sound_settings();
    let bgm = sound_toggle_btn(
        "bgm",
        &format!("BGM {}", if settings.bgm { "ON" } else { "OFF" }),
        settings.bgm,
        app,
    );
    let se = sound_toggle_btn(
        "se",
        &format!("SE {}", if settings.se { "ON" } else { "OFF" }),
        settings.se,
        app,
    );
    push(&row, &bgm);
    push(&row, &se);
    push(&sec, &row);
    push(&drawer, &sec);
    // スコア
    let sec = elc("div", "balku-menu-sec");
    push(&sec, &elt("h3", "", "スコア"));
    let ul = elc("ul", "balku-menu-scores");
    let my_seat_v = my_seat(&app.borrow());
    for p in arr(st, "players") {
        let li = el("li");
        let mut name = txt(&p, "name").to_string();
        if num(&p, "seat") == my_seat_v {
            name.push_str("（あなた）");
        }
        push(&li, &elt("span", "", &name));
        let mut info = format!(
            "{}コイン / 提出 {}件",
            num(&p, "coins"),
            arr(&p, "submitted").len()
        );
        if num(&p, "seat") == my_seat_v {
            info.push_str(&format!(" / 現在 {}点", score_points(m)));
        }
        push(&li, &elt("span", "", &info));
        push(&ul, &li);
    }
    push(&sec, &ul);
    push(&drawer, &sec);
    // ログ
    let sec = elc("div", "balku-menu-sec");
    push(&sec, &elt("h3", "", "ログ"));
    let log_box = elc("div", "balku-menu-log");
    for log in arr(st, "logs") {
        push(
            &log_box,
            &elt(
                "p",
                &format!("balku-logline balku-log-{}", txt(&log, "tone")),
                txt(&log, "text"),
            ),
        );
    }
    push(&sec, &log_box);
    push(&drawer, &sec);
    // 進め方
    let sec = elc("div", "balku-menu-sec");
    push(&sec, &elt("h3", "", "進め方"));
    let ul = elc("ul", "balku-menu-rules");
    for rule in [
        "企画カードをタップし、素材をドラッグして施工ゾーンで束を作る。",
        "束を場へ放つと提出。放つ位置が左なら公開、右なら伏せ。",
        "相手の伏せ束は自分の側へ引くと BALKU。違法を暴けば没収、正規なら奪われる。",
        "調達市場はテーブル右端のタブから開く。",
        "「パス」を押すと手番を渡す。手番トークンを次の席へ放っても同じ。",
    ] {
        push(&ul, &elt("li", "", rule));
    }
    push(&sec, &ul);
    push(&drawer, &sec);
    let leave = btn("balku-btn balku-btn-ghost", "退出する");
    leave.set_disabled(app.borrow().busy);
    {
        let app2 = app.clone();
        on_click(&leave, move || leave_room(&app2));
    }
    push(&drawer, &leave);
    drawer
}

#[allow(clippy::too_many_arguments)]
fn seat_el(
    app: &Shared,
    st: &Value,
    p: &Value,
    my_seat_v: i64,
    active_seat: i64,
    turn_sec: Option<i64>,
    cpu_seats: &[i64],
    target_picking: bool,
) -> Element {
    let p_seat = num(p, "seat");
    let eliminated = p.get("eliminated").and_then(|v| v.as_bool()) == Some(true);
    let mut cls = String::from("balku-seat");
    if eliminated {
        cls.push_str(" balku-seat-out");
    }
    if active_seat == p_seat {
        cls.push_str(" balku-seat-active");
    }
    if target_picking && !eliminated {
        cls.push_str(" balku-seat-targetable");
    }
    if target_picking && app.borrow().target_seat == Some(p_seat) {
        cls.push_str(" balku-seat-targeted");
    }
    let seat = elc("div", &cls);
    seat.set_attribute("tabindex", "0").ok();
    seat.set_attribute(
        "aria-label",
        &format!("{}の席（タップで提出の詳細）", txt(p, "name")),
    )
    .ok();
    {
        let app2 = app.clone();
        on_click(&seat, move || {
            play_se("select");
            let picking = {
                let a = app2.borrow();
                let st2 = state(&a);
                let sel = a.selected_project.clone();
                match (st2, sel) {
                    (Some(st2), Some(sel)) => {
                        let m = me(&a);
                        let proj = m.as_ref().and_then(|m| {
                            hand_projects(m).into_iter().find(|c| txt(c, "id") == sel)
                        });
                        let my_turn = num(&st2, "activeSeat") == my_seat(&a);
                        proj.map(|p2| {
                            my_turn
                                && TARGETED_EFFECTS.iter().any(|t| {
                                    Some(*t) == p2.pointer("/effect/type").and_then(|v| v.as_str())
                                })
                        })
                        .unwrap_or(false)
                    }
                    _ => false,
                }
            };
            if picking && !eliminated {
                app2.borrow_mut().target_seat = Some(p_seat);
            } else {
                app2.borrow_mut().detail_seat = Some(p_seat);
            }
            render_screen(&app2);
        });
    }
    // 最新の束の顔
    let submitted = arr(p, "submitted");
    match submitted.last() {
        None => {
            push(&seat, &elt("div", "balku-seat-noface", "提出なし"));
        }
        Some(sub) => {
            let stack = elc("div", "balku-seatstack");
            push(&stack, &stack_face(app, p, sub, my_seat_v));
            if submitted.len() > 1 {
                let count = elt(
                    "span",
                    "balku-stack-count",
                    &format!("×{}", submitted.len()),
                );
                count
                    .set_attribute("aria-label", &format!("提出 {}件", submitted.len()))
                    .ok();
                push(&stack, &count);
            }
            push(&seat, &stack);
        }
    }
    // メタ
    let meta = elc("div", "balku-seat-meta");
    let head = elc("div", "balku-seat-head");
    push(&head, &elt("span", "balku-nameplate", txt(p, "name")));
    if cpu_seats.contains(&p_seat) {
        push(&head, &elt("span", "balku-badge balku-badge-cpu", "CPU"));
    }
    if eliminated {
        push(&head, &elt("span", "balku-badge balku-badge-bad", "脱落"));
    }
    push(&meta, &head);
    if !eliminated {
        let line = elc("span", "balku-seat-statsline");
        push(&line, &back_stack(num(p, "handCount")));
        let mut text = format!("{}コイン / {} PT", num(p, "coins"), score_points(p));
        if active_seat == p_seat {
            if let Some(sec) = turn_sec {
                text.push_str(&format!(" / あと{sec}秒"));
            }
        }
        push(&line, &elt("span", "", &text));
        push(&meta, &line);
        if active_seat == p_seat {
            if let Some(sec) = turn_sec {
                push(&meta, &timer_bar(sec, 60));
            }
        }
    }
    let _ = st;
    push(&seat, &meta);
    seat
}

/// 束の顔（席の要約スタック用。原本 renderStackFace）。
fn stack_face(app: &Shared, owner: &Value, sub: &Value, my_seat_v: i64) -> Element {
    let is_mine = num(owner, "seat") == my_seat_v;
    let face_up = sub.get("faceUp").and_then(|v| v.as_bool()) == Some(true);
    let flash =
        app.borrow()
            .flash_keys
            .contains(&format!("{}:{}", num(owner, "seat"), txt(sub, "id")));
    let project = sub.get("project").cloned().unwrap_or(Value::Null);
    if !face_up {
        let face = elc(
            "div",
            &format!(
                "balku-stackface balku-stackface-down{}",
                if flash {
                    " balku-bundle-flash balku-bundle-flip"
                } else {
                    ""
                }
            ),
        );
        if is_mine {
            push(&face, &project_art_el(&project, true));
        }
        let main = elc("div", "balku-stackface-main");
        push(
            &main,
            &elt(
                "span",
                "balku-stackface-name",
                if is_mine {
                    txt(&project, "name")
                } else {
                    "伏せ企画"
                },
            ),
        );
        if is_mine {
            push(
                &main,
                &elt(
                    "span",
                    "balku-stackface-pts",
                    &format!("{} PT", num(&project, "points")),
                ),
            );
        }
        push(
            &main,
            &elt("span", "balku-badge balku-badge-hazard", "伏せ"),
        );
        if is_mine {
            let legal = sub.get("legal").and_then(|v| v.as_bool()) == Some(true);
            push(
                &main,
                &elt(
                    "span",
                    if legal {
                        "balku-badge balku-badge-ok"
                    } else {
                        "balku-badge balku-badge-bad"
                    },
                    if legal { "正規" } else { "違法" },
                ),
            );
        }
        push(&face, &main);
        return face;
    }
    let face = elc(
        "div",
        &format!(
            "balku-stackface{}",
            if flash {
                " balku-bundle-flash balku-bundle-flip"
            } else {
                ""
            }
        ),
    );
    push(&face, &project_art_el(&project, true));
    let main = elc("div", "balku-stackface-main");
    push(
        &main,
        &elt("span", "balku-stackface-name", txt(&project, "name")),
    );
    push(
        &main,
        &elt(
            "span",
            "balku-stackface-pts",
            &format!("{} PT", num(&project, "points")),
        ),
    );
    let legal = sub.get("legal").and_then(|v| v.as_bool()) == Some(true);
    push(
        &main,
        &elt(
            "span",
            if legal {
                "balku-badge balku-badge-ok"
            } else {
                "balku-badge balku-badge-bad"
            },
            if legal { "正規" } else { "違法" },
        ),
    );
    push(&face, &main);
    face
}

/// 束の全サイズ表示（詳細シート用。原本 renderBundle）。
fn bundle_el(app: &Shared, owner: &Value, sub: &Value, m: &Value, my_seat_v: i64) -> Element {
    let owner_seat = num(owner, "seat");
    let is_mine = owner_seat == my_seat_v;
    let face_up = sub.get("faceUp").and_then(|v| v.as_bool()) == Some(true);
    let project = sub.get("project").cloned().unwrap_or(Value::Null);
    let owner_eliminated = owner.get("eliminated").and_then(|v| v.as_bool()) == Some(true);
    let me_eliminated = m.get("eliminated").and_then(|v| v.as_bool()) == Some(true);
    let can_bulk = !is_mine && !me_eliminated && !owner_eliminated;
    let legal = sub.get("legal").and_then(|v| v.as_bool()) == Some(true);
    let flash = app
        .borrow()
        .flash_keys
        .contains(&format!("{}:{}", owner_seat, txt(sub, "id")));
    let armed = app.borrow().armed_charge.clone();
    let mut cls = if face_up {
        "balku-bundle".to_string()
    } else {
        "balku-bundle balku-bundle-down".to_string()
    };
    if flash {
        cls.push_str(" balku-bundle-flash balku-bundle-flip");
    }
    if can_bulk {
        cls.push_str(" balku-draggable balku-bundle-pullable");
    }
    let bundle = elc("div", &cls);
    if can_bulk {
        bundle.set_attribute("tabindex", "0").ok();
        bundle.set_attribute("role", "button").ok();
        bundle
            .set_attribute(
                "aria-label",
                &format!("{}の提出をBALKUする", txt(owner, "name")),
            )
            .ok();
        bundle
            .set_attribute(
                "data-bulk-target",
                &format!("{}:{}", owner_seat, txt(sub, "id")),
            )
            .ok();
        let app2 = app.clone();
        let sub_id = txt(sub, "id").to_string();
        on_click(&bundle, move || {
            if let Some(charge_id) = armed.clone() {
                app2.borrow_mut().armed_charge = None;
                do_move(
                    &app2,
                    json!({
                        "type": "forceBulk",
                        "chargeId": charge_id,
                        "targetSeat": owner_seat,
                        "submissionId": sub_id,
                    }),
                );
            } else {
                do_move(
                    &app2,
                    json!({
                        "type": "bulkCall",
                        "targetSeat": owner_seat,
                        "submissionId": sub_id,
                    }),
                );
            }
        });
    }
    if face_up {
        push(
            &bundle,
            &elt(
                "span",
                if legal {
                    "balku-stamp"
                } else {
                    "balku-stamp balku-stamp-bad"
                },
                if legal { "承認" } else { "違法" },
            ),
        );
    }
    let main = elc("div", "balku-bundle-main");
    if !face_up {
        push(
            &main,
            &elt(
                "span",
                "balku-bundle-name",
                if is_mine {
                    txt(&project, "name")
                } else {
                    "伏せ企画"
                },
            ),
        );
        push(
            &main,
            &elt("span", "balku-badge balku-badge-hazard", "伏せ"),
        );
        push(
            &main,
            &elt(
                "span",
                "muted",
                &format!("素材 {}枚", num(sub, "materialCount")),
            ),
        );
        if is_mine {
            push(
                &main,
                &elt(
                    "span",
                    if legal {
                        "balku-badge balku-badge-ok"
                    } else {
                        "balku-badge balku-badge-bad"
                    },
                    if legal { "正規" } else { "違法" },
                ),
            );
        }
        push(&bundle, &main);
        if is_mine {
            push(&bundle, &project_art_el(&project, false));
        }
        push(&bundle, &bundle_mats(sub, is_mine));
        return bundle;
    }
    push(
        &main,
        &elt("span", "balku-bundle-name", txt(&project, "name")),
    );
    push(
        &main,
        &elt("span", "", &format!("{} PT", num(&project, "points"))),
    );
    push(
        &main,
        &elt(
            "span",
            if legal {
                "balku-badge balku-badge-ok"
            } else {
                "balku-badge balku-badge-bad"
            },
            if legal { "正規" } else { "違法" },
        ),
    );
    push(
        &main,
        &elt(
            "span",
            "muted",
            &format!("素材 {}枚", num(sub, "materialCount")),
        ),
    );
    push(&bundle, &main);
    push(&bundle, &project_art_el(&project, false));
    push(
        &bundle,
        &elt(
            "p",
            "balku-bundle-effect",
            project
                .pointer("/effect/label")
                .and_then(|v| v.as_str())
                .unwrap_or(""),
        ),
    );
    push(&bundle, &bundle_mats(sub, true));
    bundle
}

fn bundle_mats(sub: &Value, visible: bool) -> Element {
    let count = num(sub, "materialCount");
    let mats = arr(sub, "materials");
    let shown = if visible { mats.len().min(8) } else { 0 };
    let wrap = elc("div", "balku-bundle-mats");
    wrap.set_attribute("aria-label", &format!("添付素材 {count}枚"))
        .ok();
    if visible {
        for mat in mats.iter().take(shown) {
            let kind = txt(mat, "material");
            let premium = txt(mat, "rarity") == "premium";
            push(&wrap, &mat_face_el(kind, premium, true));
        }
    }
    if count > shown as i64 {
        push(
            &wrap,
            &elt("span", "muted", &format!("+{}", count - shown as i64)),
        );
    }
    wrap
}

fn myfield_el(app: &Shared, m: &Value, my_points: i64) -> Element {
    let field = elc("div", "balku-myfield");
    field.set_attribute("role", "button").ok();
    field.set_attribute("tabindex", "0").ok();
    field.set_attribute("aria-label", "あなたの提出の詳細").ok();
    {
        let app2 = app.clone();
        on_click(&field, move || {
            play_se("select");
            let seat = my_seat(&app2.borrow());
            app2.borrow_mut().detail_seat = Some(seat);
            render_screen(&app2);
        });
    }
    push(&field, &elt("span", "balku-plate", "あなたの提出"));
    let submitted = arr(m, "submitted");
    match submitted.last() {
        None => {
            push(
                &field,
                &elt("p", "balku-table-note", "まだ提出していません。"),
            );
        }
        Some(sub) => {
            let stack = elc("div", "balku-seatstack");
            let seat = num(m, "seat");
            push(&stack, &stack_face(app, m, sub, seat));
            if submitted.len() > 1 {
                let count = elt(
                    "span",
                    "balku-stack-count",
                    &format!("×{}", submitted.len()),
                );
                count
                    .set_attribute("aria-label", &format!("提出 {}件", submitted.len()))
                    .ok();
                push(&stack, &count);
            }
            push(&field, &stack);
        }
    }
    push(
        &field,
        &elt("span", "balku-myfield-total", &format!("{my_points} PT")),
    );
    field
}

fn auction_el(
    app: &Shared,
    st: &Value,
    auction: &Value,
    m: &Value,
    my_seat_v: i64,
    busy: bool,
) -> Element {
    let wrap = elc("div", "balku-auction");
    wrap.set_attribute("role", "status").ok();
    wrap.set_attribute("data-drop", "auction").ok();
    push(&wrap, &elt("span", "balku-plate", "オークション"));
    let card = auction.get("card").cloned().unwrap_or(Value::Null);
    if txt(&card, "kind") == "project" {
        let card_el = elc(
            "span",
            "balku-card balku-card-small balku-card-static balku-auction-card",
        );
        card_el.set_attribute("role", "button").ok();
        card_el.set_attribute("tabindex", "0").ok();
        card_el
            .set_attribute("aria-label", &format!("{}を拡大表示", txt(&card, "name")))
            .ok();
        push(&card_el, &project_card_head(&card));
        push(&card_el, &project_art_el(&card, true));
        let app2 = app.clone();
        on_click(&card_el, move || {
            app2.borrow_mut().preview = Some(Preview::Project(card.clone()));
            render_screen(&app2);
        });
        push(&wrap, &card_el);
    } else {
        let kind = txt(&card, "material").to_string();
        let premium = txt(&card, "rarity") == "premium";
        let face = elc("span", "balku-auction-card");
        face.set_attribute("role", "button").ok();
        face.set_attribute("tabindex", "0").ok();
        face.set_attribute("aria-label", &format!("{kind}を拡大表示"))
            .ok();
        push(&face, &mat_face_el(&kind, premium, false));
        let app2 = app.clone();
        on_click(&face, move || {
            app2.borrow_mut().preview = Some(Preview::Material {
                kind: kind.clone(),
                premium,
            });
            render_screen(&app2);
        });
        push(&wrap, &face);
    }
    let highest = num(auction, "highestBid");
    let bidder = auction.get("highestBidderSeat").and_then(|v| v.as_i64());
    let bidder_text = match bidder {
        Some(seat) => format!(
            "（{}）",
            player_by_seat(st, seat)
                .map(|p| txt(&p, "name").to_string())
                .unwrap_or_default()
        ),
        None => "（入札なし）".to_string(),
    };
    let deadline = auction
        .get("deadlineAt")
        .and_then(|v| v.as_f64())
        .unwrap_or(0.0);
    let sec = (((deadline - now_ms()) / 1000.0).ceil() as i64).max(0);
    let info = elc("span", "balku-auction-info");
    text_node(&info, &format!("現在 {highest}コイン{bidder_text}"));
    let sec_span = elt(
        "span",
        if sec <= 5 { "balku-auction-danger" } else { "" },
        &format!(" ・ あと{sec}秒"),
    );
    push(&info, &sec_span);
    push(&info, &timer_bar(sec, 15));
    push(&wrap, &info);
    // 入札コイン
    let coins = elc("span", "balku-bidcoins");
    coins
        .set_attribute("aria-label", "入札コイン（出品物へドラッグ）")
        .ok();
    let eliminated = m.get("eliminated").and_then(|v| v.as_bool()) == Some(true);
    for plus in [1i64, 5, 10] {
        let amount = highest + plus;
        let can_bid =
            !busy && !eliminated && num(m, "coins") >= amount && bidder != Some(my_seat_v);
        let coin = elt(
            "span",
            &format!(
                "balku-coin balku-draggable{}",
                if can_bid { "" } else { " balku-inert" }
            ),
            &format!("+{plus}"),
        );
        coin.set_attribute("tabindex", if can_bid { "0" } else { "-1" })
            .ok();
        coin.set_attribute("role", "button").ok();
        coin.set_attribute("aria-label", &format!("{amount}コインで入札"))
            .ok();
        if can_bid {
            let app2 = app.clone();
            on_click(&coin, move || {
                do_move(&app2, json!({ "type": "bid", "amount": amount }));
            });
        }
        push(&coins, &coin);
    }
    push(&wrap, &coins);
    wrap
}

fn market_el(app: &Shared, m: &Value, my_turn: bool, busy: bool) -> Element {
    let aside = elc("aside", "balku-shelf balku-shelf-drawer");
    push(
        &aside,
        &elt("span", "balku-plate", "調達市場（手札へドラッグで購入）"),
    );
    let market = elc("div", "balku-market");
    for kind in MARKET_MATERIALS {
        let price = market_price(kind);
        let can_buy = !busy && my_turn && num(m, "coins") >= price;
        let card = elc(
            "div",
            &format!(
                "balku-market-card balku-draggable{}",
                if can_buy { "" } else { " balku-inert" }
            ),
        );
        card.set_attribute("tabindex", if can_buy { "0" } else { "-1" })
            .ok();
        card.set_attribute("role", "button").ok();
        card.set_attribute(
            "aria-label",
            &format!("{kind}を{price}コインで購入（自分の領域へドラッグ、またはタップ）"),
        )
        .ok();
        push(&card, &mat_face_el(kind, kind == "超伝導体", true));
        push(
            &card,
            &elt("span", "balku-price-tag", &format!("{price}コイン")),
        );
        if can_buy {
            let app2 = app.clone();
            on_click(&card, move || {
                do_move(&app2, json!({ "type": "buyMaterial", "material": kind }));
            });
        }
        push(&market, &card);
    }
    push(&aside, &market);
    aside
}

#[allow(clippy::too_many_arguments)]
fn self_area(
    app: &Shared,
    st: &Value,
    m: &Value,
    my_seat_v: i64,
    my_turn: bool,
    turn_sec: Option<i64>,
    deck_pct: i64,
    my_points: i64,
    busy: bool,
) -> Element {
    let section = elc("section", "balku-self");
    section.set_attribute("aria-label", "あなたの領域").ok();
    section.set_attribute("data-drop", "hand").ok();
    let eliminated = m.get("eliminated").and_then(|v| v.as_bool()) == Some(true);
    let a = app.borrow();
    let sell_mode = a.sell_mode;
    let hover = a.hover.clone();
    let coin_pop = a.coin_pop;
    let selected_id = a.selected_project.clone();
    drop(a);

    // 情報バー
    let infobar = elc("div", "balku-infobar");
    if my_turn && !eliminated {
        let token = elc(
            "span",
            "balku-chip balku-chip-now balku-draggable balku-turntoken",
        );
        token.set_attribute("tabindex", "0").ok();
        token.set_attribute("role", "button").ok();
        token
            .set_attribute("aria-label", "手番トークン（相手の席へ放つとパス）")
            .ok();
        let label = match turn_sec {
            Some(sec) => format!("あなたの手番 ・ あと{sec}秒"),
            None => "あなたの手番".to_string(),
        };
        token.set_text_content(Some(&label));
        {
            let app2 = app.clone();
            on_click(&token, move || do_move(&app2, json!({ "type": "endTurn" })));
        }
        push(&infobar, &token);
        let pass = elt("span", "balku-passbtn", "パス");
        pass.set_attribute("role", "button").ok();
        pass.set_attribute("tabindex", "0").ok();
        pass.set_attribute("aria-label", "パス（手番を次の人へ渡す）")
            .ok();
        {
            let app2 = app.clone();
            on_click(&pass, move || do_move(&app2, json!({ "type": "endTurn" })));
        }
        push(&infobar, &pass);
    } else {
        let active_name = player_by_seat(st, num(st, "activeSeat"))
            .map(|p| txt(&p, "name").to_string())
            .unwrap_or_default();
        let label = if eliminated {
            "脱落（観戦中）".to_string()
        } else {
            match turn_sec {
                Some(sec) => format!("{active_name}の手番 ・ あと{sec}秒"),
                None => format!("{active_name}の手番"),
            }
        };
        push(&infobar, &elt("span", "balku-chip", &label));
    }
    // 山札チップ
    let deck_chip = elc("span", "balku-chip balku-chip-deck");
    push(&deck_chip, &card_back(true));
    let deckbar = elc("span", "balku-deckbar");
    deckbar.set_attribute("aria-hidden", "true").ok();
    let fill = elc("span", "balku-deckbar-fill");
    set_style(&fill, &format!("width:{deck_pct}%"));
    push(&deckbar, &fill);
    push(&deck_chip, &deckbar);
    push(
        &deck_chip,
        &elt(
            "span",
            "",
            &format!(
                "第{}ターン ・ 山札 {} / {}",
                num(st, "turn"),
                num(st, "deckCount"),
                num(st, "deckInitialCount")
            ),
        ),
    );
    push(&infobar, &deck_chip);
    if turn_sec.is_some() && txt(st, "phase") == "active" {
        push(&infobar, &timer_bar(turn_sec.unwrap_or(0), 60));
    }
    // コインチップ
    let coin_chip = elc("span", "balku-chip balku-chip-coins");
    text_node(
        &coin_chip,
        &format!("{}コイン / {} PT", num(m, "coins"), my_points),
    );
    if let Some(delta) = coin_pop {
        let pop = elt(
            "span",
            &format!(
                "balku-coin-pop{}",
                if delta < 0 {
                    " balku-coin-pop-minus"
                } else {
                    ""
                }
            ),
            &if delta > 0 {
                format!("+{delta}")
            } else {
                delta.to_string()
            },
        );
        pop.set_attribute("aria-hidden", "true").ok();
        push(&coin_chip, &pop);
    }
    push(&infobar, &coin_chip);
    // 強制BALKU権チップ（タップで武装→相手の束タップで発動）
    let armed = app.borrow().armed_charge.clone();
    for charge in arr(m, "forceBulkCharges")
        .iter()
        .filter(|c| c.get("used").and_then(|v| v.as_bool()) != Some(true))
    {
        let charge_id = txt(charge, "id").to_string();
        let is_armed = armed.as_deref() == Some(charge_id.as_str());
        let chip = elt(
            "span",
            &format!(
                "balku-chip balku-chip-charge balku-draggable{}",
                if is_armed {
                    " balku-chip-charge-armed"
                } else {
                    ""
                }
            ),
            &format!("強制BALKU権（{}）", txt(charge, "sourceProject")),
        );
        chip.set_attribute("tabindex", "0").ok();
        chip.set_attribute("role", "button").ok();
        chip.set_attribute(
            "aria-label",
            &format!(
                "強制BALKU権（{}）：相手の束へドラッグで発動",
                txt(charge, "sourceProject")
            ),
        )
        .ok();
        chip.set_attribute(
            "title",
            &format!(
                "強制BALKU権（{}）：相手の束へドラッグで発動",
                txt(charge, "sourceProject")
            ),
        )
        .ok();
        let app2 = app.clone();
        on_click(&chip, move || {
            let mut a = app2.borrow_mut();
            if a.armed_charge.as_deref() == Some(charge_id.as_str()) {
                a.armed_charge = None;
            } else {
                a.armed_charge = Some(charge_id.clone());
            }
            drop(a);
            render_screen(&app2);
        });
        push(&infobar, &chip);
    }
    push(&section, &infobar);

    // 施工ゾーンの案内（企画未選択時）
    if selected_id.is_none() {
        let buildbar = elc("section", "balku-buildbar");
        buildbar.set_attribute("data-drop", "build").ok();
        buildbar.set_attribute("aria-label", "施工ゾーン").ok();
        push(
            &buildbar,
            &elt("span", "balku-buildbar-label", "施工ゾーン"),
        );
        push(
            &buildbar,
            &elt(
                "span",
                "balku-buildbar-hint",
                "企画カードをここへドラッグ（または手札でタップ）",
            ),
        );
        push(&section, &buildbar);
    }

    if let Some(hover) = hover {
        let p = elt("p", "balku-preview", &hover);
        p.set_attribute("aria-live", "polite").ok();
        push(&section, &p);
    }

    // 企画カードのファン
    let fan = elc("div", "balku-fan balku-fan-projects");
    fan.set_attribute("aria-label", "企画カード").ok();
    let projects = hand_projects(m);
    for card in &projects {
        let card_id = txt(card, "id").to_string();
        let selected = selected_id.as_deref() == Some(card_id.as_str());
        // 正規完成できる企画か（原本 selectLegalMaterials が非 null）
        let ready = {
            let mut counts_ok = true;
            if let Some(reqs) = card.get("requirements").and_then(|v| v.as_object()) {
                for (kind, amount) in reqs {
                    if owned_count(m, kind) < amount.as_i64().unwrap_or(0) {
                        counts_ok = false;
                    }
                }
            }
            counts_ok
        };
        let mut cls = String::from("balku-card balku-fan-item balku-draggable");
        if ready {
            cls.push_str(" balku-card-ready");
        }
        if selected {
            cls.push_str(" balku-card-selected");
        }
        if !my_turn {
            cls.push_str(" balku-inert");
        }
        let card_el = elc("div", &cls);
        card_el.set_attribute("role", "button").ok();
        card_el
            .set_attribute("tabindex", if my_turn { "0" } else { "-1" })
            .ok();
        card_el.set_attribute("data-hand-project", &card_id).ok();
        push(&card_el, &project_card_head(card));
        push(&card_el, &project_art_el(card, false));
        {
            let app2 = app.clone();
            let card2 = card.clone();
            on_click(&card_el, move || {
                if sell_mode {
                    do_move(&app2, json!({ "type": "sellCards", "cardIds": [card_id] }));
                    app2.borrow_mut().sell_mode = false;
                    return;
                }
                if !my_turn {
                    play_se("select");
                    app2.borrow_mut().preview = Some(Preview::Project(card2.clone()));
                    render_screen(&app2);
                    return;
                }
                select_project(&app2, &card2);
            });
        }
        // ホバーでの説明（原本 hoverCard）
        {
            let app2 = app.clone();
            let label = format!(
                "{}（{} PT）：{}",
                txt(card, "name"),
                num(card, "points"),
                card.pointer("/effect/label")
                    .and_then(|v| v.as_str())
                    .unwrap_or("")
            );
            let closure = Closure::wrap(Box::new(move || {
                app2.borrow_mut().hover = Some(label.clone());
                render_screen(&app2);
            }) as Box<dyn FnMut()>);
            card_el
                .add_event_listener_with_callback("mouseenter", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
            let app3 = app.clone();
            let closure = Closure::wrap(Box::new(move || {
                app3.borrow_mut().hover = None;
                render_screen(&app3);
            }) as Box<dyn FnMut()>);
            card_el
                .add_event_listener_with_callback("mouseleave", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
        }
        push(&fan, &card_el);
    }
    if projects.is_empty() {
        push(
            &fan,
            &elt("p", "balku-table-note", "企画カードはありません。"),
        );
    }
    push(&section, &fan);

    // 素材カードのファン（種類ごとにまとめる）
    let fan = elc("div", "balku-fan balku-fan-mats");
    fan.set_attribute("aria-label", "素材カード").ok();
    let mats = hand_materials(m);
    let selected_project = selected_id.as_ref().and_then(|id| {
        hand_projects(m)
            .into_iter()
            .find(|c| txt(c, "id") == id.as_str())
    });
    for kind in MARKET_MATERIALS {
        let owned = owned_count(m, kind);
        if owned == 0 {
            continue;
        }
        let premium = mats
            .iter()
            .any(|c| txt(c, "material") == kind && txt(c, "rarity") == "premium");
        let attached = selected_project
            .as_ref()
            .map(|_| attach_of(&app.borrow(), m, kind))
            .unwrap_or(0);
        let mut cls = String::from("balku-matgroup balku-fan-item balku-draggable");
        if attached > 0 {
            cls.push_str(" balku-matgroup-attached");
        }
        if !my_turn {
            cls.push_str(" balku-inert");
        }
        let group = elc("div", &cls);
        group.set_attribute("role", "button").ok();
        group
            .set_attribute("tabindex", if my_turn { "0" } else { "-1" })
            .ok();
        group
            .set_attribute("aria-label", &format!("{kind} {owned}枚"))
            .ok();
        push(&group, &mat_face_el(kind, premium, true));
        push(
            &group,
            &elt("span", "balku-matgroup-count", &format!("×{owned}")),
        );
        if attached > 0 {
            push(
                &group,
                &elt(
                    "span",
                    "balku-badge balku-badge-ok",
                    &format!("添付 {attached}"),
                ),
            );
        }
        {
            let app2 = app.clone();
            on_click(&group, move || {
                if sell_mode {
                    // 種類の先頭1枚を売る（原本のドラッグ売却と等価）
                    let first = hand_materials(&me(&app2.borrow()).unwrap_or(Value::Null))
                        .into_iter()
                        .find(|c| txt(c, "material") == kind);
                    if let Some(first) = first {
                        let id = txt(&first, "id").to_string();
                        app2.borrow_mut().sell_mode = false;
                        do_move(&app2, json!({ "type": "sellCards", "cardIds": [id] }));
                    }
                    return;
                }
                let a = app2.borrow();
                let m_now = me(&a);
                let sel = a.selected_project.clone();
                drop(a);
                let Some(m_now) = m_now else { return };
                let in_requirements = sel
                    .as_ref()
                    .and_then(|id| {
                        hand_projects(&m_now)
                            .into_iter()
                            .find(|c| txt(c, "id") == id.as_str())
                    })
                    .map(|p| {
                        p.get("requirements")
                            .and_then(|v| v.as_object())
                            .map(|r| r.contains_key(kind))
                            .unwrap_or(false)
                    })
                    .unwrap_or(false);
                if sel.is_some() && in_requirements {
                    play_se("play");
                    let mut a = app2.borrow_mut();
                    let next = attach_of(&a, &m_now, kind) + 1;
                    let capped = next.min(owned_count(&m_now, kind));
                    a.attach.insert(kind.to_string(), capped);
                    drop(a);
                    render_screen(&app2);
                } else if sel.is_none() {
                    play_se("select");
                    app2.borrow_mut().preview = Some(Preview::Material {
                        kind: kind.to_string(),
                        premium,
                    });
                    render_screen(&app2);
                }
            });
        }
        {
            let app2 = app.clone();
            let label = {
                let mut s = format!("{kind} ×{owned}");
                if selected_project.is_some() {
                    s.push_str("（タップ/ドロップで施工ゾーンへ添付）");
                }
                s
            };
            let closure = Closure::wrap(Box::new(move || {
                app2.borrow_mut().hover = Some(label.clone());
                render_screen(&app2);
            }) as Box<dyn FnMut()>);
            group
                .add_event_listener_with_callback("mouseenter", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
            let app3 = app.clone();
            let closure = Closure::wrap(Box::new(move || {
                app3.borrow_mut().hover = None;
                render_screen(&app3);
            }) as Box<dyn FnMut()>);
            group
                .add_event_listener_with_callback("mouseleave", closure.as_ref().unchecked_ref())
                .ok();
            closure.forget();
        }
        push(&fan, &group);
    }
    if mats.is_empty() {
        push(&fan, &elt("p", "balku-table-note", "素材はありません。"));
    }
    push(&section, &fan);

    // 売却ポケット（タップで売却モード。原本はドラッグ先）
    let pocket = elc(
        "div",
        &format!(
            "balku-sellpocket{}",
            if sell_mode { " balku-drop-hot" } else { "" }
        ),
    );
    pocket.set_attribute("data-drop", "sell").ok();
    pocket.set_attribute("role", "button").ok();
    pocket.set_attribute("tabindex", "0").ok();
    text_node(&pocket, "売却ポケット");
    push(
        &pocket,
        &elt(
            "span",
            "",
            if sell_mode {
                "売るカードをタップしてください（もう一度タップで解除）"
            } else {
                "カードをここへ放つと +1コイン / 枚"
            },
        ),
    );
    {
        let app2 = app.clone();
        on_click(&pocket, move || {
            let mut a = app2.borrow_mut();
            a.sell_mode = !a.sell_mode;
            drop(a);
            render_screen(&app2);
        });
    }
    push(&section, &pocket);
    let _ = my_seat_v;
    let _ = busy;
    section
}

/* --- 施工シート --- */

fn build_sheet(
    app: &Shared,
    st: &Value,
    m: &Value,
    project: &Value,
    my_turn: bool,
    turn_sec: Option<i64>,
    needs_target: bool,
) -> Element {
    let sheet = elc("section", "balku-buildsheet");
    sheet.set_attribute("data-drop", "build").ok();
    sheet.set_attribute("aria-label", "施工ゾーン").ok();
    // ハンドル（タップで閉じる）
    let handle = elc("div", "balku-sheet-handle");
    handle.set_attribute("role", "button").ok();
    handle.set_attribute("tabindex", "0").ok();
    handle
        .set_attribute("aria-label", "施工ゾーンを閉じる")
        .ok();
    push(&handle, &elc("span", "balku-sheet-grip"));
    {
        let app2 = app.clone();
        on_click(&handle, move || {
            let mut a = app2.borrow_mut();
            a.selected_project = None;
            a.attach.clear();
            a.target_seat = None;
            a.bundle_held = false;
            drop(a);
            render_screen(&app2);
        });
    }
    push(&sheet, &handle);

    let body = elc("div", "balku-buildsheet-body");
    // 束カード（タップで持ち上げ/置く。Enter で公開提出）
    let held = app.borrow().bundle_held;
    let card = elc(
        "div",
        &format!(
            "balku-build-card balku-draggable{}{}",
            if my_turn { "" } else { " balku-inert" },
            if held { " balku-build-card-held" } else { "" }
        ),
    );
    card.set_attribute("tabindex", "0").ok();
    card.set_attribute("role", "button").ok();
    card.set_attribute(
        "aria-label",
        &format!(
            "{}の束（場へ放つと提出。場の左半分が公開、右半分が伏せ。タップで持ち上げ）",
            txt(project, "name")
        ),
    )
    .ok();
    {
        let app2 = app.clone();
        on_click(&card, move || {
            let my_turn_now = {
                let a = app2.borrow();
                state(&a)
                    .map(|st2| num(&st2, "activeSeat") == my_seat(&a))
                    .unwrap_or(false)
            };
            if !my_turn_now {
                return;
            }
            let now_held = app2.borrow().bundle_held;
            play_se(if now_held { "draw" } else { "select" });
            app2.borrow_mut().bundle_held = !now_held;
            render_screen(&app2);
        });
        let app3 = app.clone();
        let closure = Closure::wrap(Box::new(move |event: web_sys::KeyboardEvent| {
            if event.key() == "Enter" {
                event.prevent_default();
                submit_selected(&app3, true);
            }
        }) as Box<dyn FnMut(_)>);
        card.add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    push(&card, &project_art_el(project, false));
    let card_main = elc("div", "balku-build-card-main");
    push(&card_main, &elt("strong", "", txt(project, "name")));
    push(
        &card_main,
        &elt("span", "", &format!("{} PT", num(project, "points"))),
    );
    if my_turn {
        if let Some(sec) = turn_sec {
            let timer = elc("span", "balku-build-timer");
            text_node(&timer, &format!("あと{sec}秒"));
            push(&timer, &timer_bar(sec, 60));
            push(&card_main, &timer);
        }
    }
    push(&card, &card_main);
    let effect_label = project
        .pointer("/effect/label")
        .and_then(|v| v.as_str())
        .unwrap_or("");
    let immediate = project.get("immediate").and_then(|v| v.as_bool()) == Some(true);
    push(
        &card,
        &elt(
            "p",
            "balku-build-effect",
            &if immediate {
                format!("即時 / {effect_label}")
            } else {
                effect_label.to_string()
            },
        ),
    );
    push(&body, &card);

    // 施工情報（添付・必要素材チップ・対象）
    let info = elc("div", "balku-build-info");
    let ids = build_material_ids(&app.borrow(), m);
    let selected_cards: Vec<Value> = hand_materials(m)
        .into_iter()
        .filter(|c| ids.contains(&txt(c, "id").to_string()))
        .collect();
    if !selected_cards.is_empty() {
        let attached = elc("div", "balku-attached");
        attached.set_attribute("aria-label", "添付中の素材").ok();
        for kind in MARKET_MATERIALS {
            let n = attach_of(&app.borrow(), m, kind);
            if n == 0 {
                continue;
            }
            let item = elc("span", "balku-attached-item balku-draggable");
            item.set_attribute("title", "手札へドラッグで戻す").ok();
            item.set_attribute("role", "button").ok();
            item.set_attribute("tabindex", "0").ok();
            item.set_attribute("aria-label", &format!("{kind}を1枚外す"))
                .ok();
            push(&item, &mat_face_el(kind, kind == "超伝導体", true));
            push(
                &item,
                &elt("span", "balku-attached-count", &format!("×{n}")),
            );
            let app2 = app.clone();
            on_click(&item, move || {
                // タップで1枚外す（原本はドラッグで手札へ戻す）
                let mut a = app2.borrow_mut();
                let cur = a.attach.get(kind).copied().unwrap_or(0);
                if cur <= 1 {
                    a.attach.remove(kind);
                } else {
                    a.attach.insert(kind.to_string(), cur - 1);
                }
                drop(a);
                render_screen(&app2);
            });
            push(&attached, &item);
        }
        push(&info, &attached);
    }
    // 必要素材チップ
    let chips = elc("div", "balku-reqchips");
    chips.set_attribute("aria-label", "必要素材").ok();
    let reqs = project.get("requirements").and_then(|v| v.as_object());
    match reqs {
        None => {
            push(
                &chips,
                &elt("span", "balku-req-chip balku-req-chip-ok", "素材不要"),
            );
        }
        Some(reqs) if reqs.is_empty() => {
            push(
                &chips,
                &elt("span", "balku-req-chip balku-req-chip-ok", "素材不要"),
            );
        }
        Some(reqs) => {
            for (kind, amount) in reqs {
                let need = amount.as_i64().unwrap_or(0);
                let attached = attach_of(&app.borrow(), m, kind);
                let ok = attached >= need;
                push(
                    &chips,
                    &elt(
                        "span",
                        &format!(
                            "balku-req-chip {}",
                            if ok {
                                "balku-req-chip-ok"
                            } else {
                                "balku-req-chip-ng"
                            }
                        ),
                        &format!("{kind} {attached}/{need}"),
                    ),
                );
            }
        }
    }
    let legal = is_legal(project, &selected_cards);
    push(
        &chips,
        &elt(
            "span",
            &format!(
                "balku-legal-badge {}",
                if legal {
                    "balku-legal-badge-ok"
                } else {
                    "balku-legal-badge-ng"
                }
            ),
            if legal {
                "正規完成"
            } else {
                "違法建築になる"
            },
        ),
    );
    push(&info, &chips);
    // 対象選択
    if needs_target {
        let row = elc("div", "balku-targetrow");
        row.set_attribute("aria-label", "効果の対象").ok();
        push(&row, &elt("span", "balku-target-hint", "効果の対象:"));
        let target = app.borrow().target_seat;
        for p in arr(st, "players").iter().filter(|p| {
            num(p, "seat") != my_seat(&app.borrow())
                && p.get("eliminated").and_then(|v| v.as_bool()) != Some(true)
        }) {
            let p_seat = num(p, "seat");
            let chip = elt(
                "span",
                &format!(
                    "balku-targetchip{}",
                    if target == Some(p_seat) {
                        " balku-targetchip-on"
                    } else {
                        ""
                    }
                ),
                txt(p, "name"),
            );
            chip.set_attribute("role", "button").ok();
            chip.set_attribute("tabindex", "0").ok();
            chip.set_attribute(
                "aria-pressed",
                if target == Some(p_seat) {
                    "true"
                } else {
                    "false"
                },
            )
            .ok();
            let app2 = app.clone();
            on_click(&chip, move || {
                play_se("select");
                app2.borrow_mut().target_seat = Some(p_seat);
                render_screen(&app2);
            });
            push(&row, &chip);
        }
        if target.is_none() {
            push(
                &row,
                &elt("strong", "balku-target-hint", "相手を選んでください"),
            );
        }
        push(&info, &row);
    }
    push(&body, &info);
    push(&sheet, &body);
    sheet
}

/* --- 詳細シート --- */

fn detail_sheet(
    app: &Shared,
    st: &Value,
    p: &Value,
    m: &Value,
    my_seat_v: i64,
    cpu_seats: &[i64],
) -> Element {
    let wrap = elc("div", "balku-sheet-wrap");
    let backdrop = elc("div", "balku-sheet-backdrop");
    {
        let app2 = app.clone();
        on_click(&backdrop, move || {
            app2.borrow_mut().detail_seat = None;
            render_screen(&app2);
        });
    }
    push(&wrap, &backdrop);
    let sheet = elc("section", "balku-sheet");
    sheet
        .set_attribute("aria-label", &format!("{}の提出詳細", txt(p, "name")))
        .ok();
    let handle = elc("div", "balku-sheet-handle");
    handle.set_attribute("role", "button").ok();
    handle.set_attribute("tabindex", "0").ok();
    handle.set_attribute("aria-label", "詳細を閉じる").ok();
    push(&handle, &elc("span", "balku-sheet-grip"));
    {
        let app2 = app.clone();
        on_click(&handle, move || {
            app2.borrow_mut().detail_seat = None;
            render_screen(&app2);
        });
    }
    push(&sheet, &handle);
    let head = elc("div", "balku-sheet-head");
    push(&head, &elt("span", "balku-nameplate", txt(p, "name")));
    let p_seat = num(p, "seat");
    if cpu_seats.contains(&p_seat) {
        push(&head, &elt("span", "balku-badge balku-badge-cpu", "CPU"));
    }
    let eliminated = p.get("eliminated").and_then(|v| v.as_bool()) == Some(true);
    if eliminated {
        push(&head, &elt("span", "balku-badge balku-badge-bad", "脱落"));
    } else {
        let stats = elc("span", "balku-seat-stats");
        push(&stats, &back_stack(num(p, "handCount")));
        push(
            &stats,
            &elt(
                "span",
                "",
                &format!(
                    "{}コイン / {} PT / 提出 {}件",
                    num(p, "coins"),
                    score_points(p),
                    arr(p, "submitted").len()
                ),
            ),
        );
        push(&head, &stats);
    }
    push(&sheet, &head);
    let bundles = elc("div", "balku-sheet-bundles");
    let submitted = arr(p, "submitted");
    if submitted.is_empty() {
        push(&bundles, &elt("p", "balku-table-note", "提出なし"));
    } else {
        for sub in &submitted {
            push(&bundles, &bundle_el(app, p, sub, m, my_seat_v));
        }
    }
    push(&sheet, &bundles);
    if p_seat != my_seat_v && m.get("eliminated").and_then(|v| v.as_bool()) != Some(true) {
        push(
            &sheet,
            &elt(
                "p",
                "balku-sheet-note",
                "相手の束は、自分の側へ引くと BALKU できます。",
            ),
        );
    }
    let _ = st;
    push(&wrap, &sheet);
    wrap
}

/* --- 拡大プレビュー --- */

fn preview_overlay(app: &Shared, preview: &Preview, m: &Value) -> Element {
    let wrap = elc("div", "balku-sheet-wrap");
    let backdrop = elc("div", "balku-sheet-backdrop");
    {
        let app2 = app.clone();
        on_click(&backdrop, move || {
            app2.borrow_mut().preview = None;
            render_screen(&app2);
        });
    }
    push(&wrap, &backdrop);
    let sheet = elc("section", "balku-sheet balku-preview-sheet");
    sheet.set_attribute("aria-label", "カードの拡大表示").ok();
    let handle = elc("div", "balku-sheet-handle");
    handle.set_attribute("role", "button").ok();
    handle.set_attribute("tabindex", "0").ok();
    handle.set_attribute("aria-label", "拡大表示を閉じる").ok();
    push(&handle, &elc("span", "balku-sheet-grip"));
    {
        let app2 = app.clone();
        on_click(&handle, move || {
            app2.borrow_mut().preview = None;
            render_screen(&app2);
        });
    }
    push(&sheet, &handle);
    match preview {
        Preview::Project(card) => {
            let card_el = elc("div", "balku-preview-card");
            push(&card_el, &project_art_el(card, false));
            let main = elc("div", "balku-preview-main");
            push(&main, &elt("strong", "", txt(card, "name")));
            push(
                &main,
                &elt("span", "", &format!("{} PT", num(card, "points"))),
            );
            push(&card_el, &main);
            let effect_label = card
                .pointer("/effect/label")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let immediate = card.get("immediate").and_then(|v| v.as_bool()) == Some(true);
            push(
                &card_el,
                &elt(
                    "p",
                    "balku-card-effect",
                    &if immediate {
                        format!("即時 / {effect_label}")
                    } else {
                        effect_label.to_string()
                    },
                ),
            );
            let chips = elc("span", "balku-req-chips");
            match card.get("requirements").and_then(|v| v.as_object()) {
                None => {
                    push(
                        &chips,
                        &elt("span", "balku-req-chip balku-req-chip-ok", "素材不要"),
                    );
                }
                Some(reqs) if reqs.is_empty() => {
                    push(
                        &chips,
                        &elt("span", "balku-req-chip balku-req-chip-ok", "素材不要"),
                    );
                }
                Some(reqs) => {
                    for (kind, amount) in reqs {
                        let need = amount.as_i64().unwrap_or(0);
                        let owned = owned_count(m, kind);
                        let ok = owned >= need;
                        push(
                            &chips,
                            &elt(
                                "span",
                                &format!(
                                    "balku-req-chip {}",
                                    if ok {
                                        "balku-req-chip-ok"
                                    } else {
                                        "balku-req-chip-ng"
                                    }
                                ),
                                &format!("{kind} {owned}/{need}"),
                            ),
                        );
                    }
                }
            }
            push(&card_el, &chips);
            push(&sheet, &card_el);
        }
        Preview::Material { kind, premium } => {
            let card_el = elc("div", "balku-preview-card balku-preview-material");
            push(&card_el, &mat_face_el(kind, *premium, false));
            let main = elc("div", "balku-preview-main");
            push(&main, &elt("strong", "", kind));
            push(
                &main,
                &elt("span", "", &format!("所持 {}枚", owned_count(m, kind))),
            );
            push(&card_el, &main);
            push(
                &card_el,
                &elt(
                    "p",
                    "balku-card-effect",
                    &format!("調達市場では {}コイン / 売却は 1コイン", market_price(kind)),
                ),
            );
            push(&sheet, &card_el);
        }
    }
    push(&wrap, &sheet);
    wrap
}

/* --- 開示カード --- */

fn reveal_overlay(name: &str, legal: bool, seized: bool) -> Element {
    let wrap = elc(
        "div",
        &format!(
            "balku-reveal balku-reveal-overlay{}{}",
            if seized { " balku-reveal-seize" } else { "" },
            if legal { " balku-reveal-ok" } else { "" }
        ),
    );
    wrap.set_attribute("role", "status").ok();
    wrap.set_attribute("aria-live", "polite").ok();
    push(&wrap, &elt("span", "balku-plate", "開示"));
    let card = elc("span", "balku-reveal-card");
    push(&card, &elt("strong", "", name));
    if !legal {
        let cracks = el("span");
        cracks.set_inner_html(
            r###"<svg class="balku-cracks" viewBox="0 0 100 60" aria-hidden="true" focusable="false"><path d="M8 4 L26 22 L18 34 L34 50 M26 22 L44 18 M62 2 L58 20 L74 30 L68 48 M58 20 L46 34" stroke="#2b2b26" stroke-width="1.6" fill="none" opacity="0.65" /></svg>"###,
        );
        if let Some(svg) = cracks.first_element_child() {
            push(&card, &svg);
        }
    }
    push(
        &card,
        &elt(
            "span",
            &format!("balku-stamp{}", if legal { "" } else { " balku-stamp-bad" }),
            if legal { "承認" } else { "違法" },
        ),
    );
    push(&wrap, &card);
    wrap
}

/* --- チャット（右下固定ウィジェット） --- */

fn chat_unread(app: &App) -> i64 {
    let Some(view) = &app.view else { return 0 };
    let messages = arr(view, "chat");
    let Some(last_seen) = &app.chat_last_seen else {
        return 0;
    };
    let idx = messages
        .iter()
        .position(|m| txt(m, "id") == last_seen.as_str());
    let from = idx.map(|i| i + 1).unwrap_or(0);
    let seat = my_seat(app);
    messages[from..]
        .iter()
        .filter(|m| num(m, "playerId") != seat)
        .count() as i64
}

fn render_chat(app: &Shared) {
    let a = app.borrow();
    let box_el = a.chat_box.clone();
    let in_room = a.session.is_some() && a.view.is_some();
    if !in_room {
        drop(a);
        app.borrow_mut().chat_rendered_open = None;
        clear(&box_el);
        return;
    }
    // 初回表示では既存の履歴を未読にしない
    let messages = arr(a.view.as_ref().unwrap(), "chat");
    drop(a);
    {
        let mut a = app.borrow_mut();
        if a.chat_last_seen.is_none() {
            if let Some(last) = messages.last() {
                a.chat_last_seen = Some(txt(last, "id").to_string());
            }
        }
        if a.chat_open {
            if let Some(last) = messages.last() {
                a.chat_last_seen = Some(txt(last, "id").to_string());
            }
        }
    }
    let open = app.borrow().chat_open;
    // 開閉状態が変わった時だけ組み直す（入力欄を壊さない）
    if app.borrow().chat_rendered_open != Some(open) {
        app.borrow_mut().chat_rendered_open = Some(open);
        build_chat(app, &box_el, open);
    }
    update_chat_list(app);
}

fn build_chat(app: &Shared, box_el: &Element, open: bool) {
    clear(box_el);
    let wrap = elc("div", "balku-chat");
    if !open {
        let fab = btn("balku-chat-fab", "チャット");
        app.borrow_mut().chat_fab_el = Some(fab.clone().into());
        let app2 = app.clone();
        on_click(&fab, move || {
            app2.borrow_mut().chat_open = true;
            render_chat(&app2);
        });
        push(&wrap, &fab);
        push(box_el, &wrap);
        return;
    }
    let panel = elc("div", "balku-chat-panel");
    panel.set_attribute("role", "dialog").ok();
    panel.set_attribute("aria-label", "ルームチャット").ok();
    let head = elc("div", "balku-chat-head");
    push(&head, &elt("span", "balku-plate", "ルームチャット"));
    let close = btn("balku-chat-close", "×");
    close.set_attribute("aria-label", "チャットを閉じる").ok();
    {
        let app2 = app.clone();
        on_click(&close, move || {
            app2.borrow_mut().chat_open = false;
            render_chat(&app2);
        });
    }
    push(&head, &close);
    push(&panel, &head);
    let list = elc("div", "balku-chat-list");
    push(&panel, &list);
    app.borrow_mut().chat_list_el = Some(list);
    let form = elc("form", "balku-chat-form");
    let input = text_input("balku-chat-input", "メッセージ（200文字まで）");
    input.set_attribute("aria-label", "チャットメッセージ").ok();
    app.borrow_mut().chat_input_el = Some(input.clone());
    let send = btn("balku-btn balku-btn-primary balku-chat-send", "送信");
    send.set_type("submit");
    push(&form, &input);
    push(&form, &send);
    {
        let app2 = app.clone();
        let closure = Closure::wrap(Box::new(move |event: web_sys::Event| {
            event.prevent_default();
            send_chat(&app2);
        }) as Box<dyn FnMut(_)>);
        form.add_event_listener_with_callback("submit", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    push(&panel, &form);
    push(&wrap, &panel);
    push(box_el, &wrap);
}

fn update_chat_list(app: &Shared) {
    let a = app.borrow();
    // バッジ更新（未読がある時だけ付ける。原本の条件付き表示）
    if !a.chat_open {
        if let Some(fab) = &a.chat_fab_el {
            let unread = chat_unread(&a);
            let existing = fab.query_selector(".balku-chat-badge").ok().flatten();
            match (unread > 0, existing) {
                (true, Some(badge)) => {
                    badge.set_text_content(Some(&unread.to_string()));
                }
                (true, None) => {
                    let badge = elt("span", "balku-chat-badge", &unread.to_string());
                    push(fab, &badge);
                }
                (false, Some(badge)) => {
                    badge.remove();
                }
                (false, None) => {}
            }
        }
        return;
    }
    let Some(list) = a.chat_list_el.clone() else {
        return;
    };
    let Some(view) = a.view.clone() else { return };
    let seat = my_seat(&a);
    drop(a);
    clear(&list);
    let messages = arr(&view, "chat");
    if messages.is_empty() {
        push(
            &list,
            &elt("p", "balku-chat-empty", "まだメッセージはありません。"),
        );
    } else {
        for m in &messages {
            let mine = num(m, "playerId") == seat;
            let row = elc(
                "div",
                if mine {
                    "balku-chat-msg balku-chat-mine"
                } else {
                    "balku-chat-msg"
                },
            );
            let meta = elc("span", "balku-chat-meta");
            text_node(&meta, txt(m, "name"));
            let at = m.get("at").and_then(|v| v.as_f64()).unwrap_or(0.0);
            let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(at));
            push(
                &meta,
                &elt(
                    "span",
                    "balku-chat-time",
                    &format!("{:02}:{:02}", date.get_hours(), date.get_minutes()),
                ),
            );
            push(&row, &meta);
            push(&row, &elt("span", "balku-chat-text", txt(m, "text")));
            push(&list, &row);
        }
    }
    if let Ok(html_el) = list.clone().dyn_into::<HtmlElement>() {
        html_el.set_scroll_top(html_el.scroll_height());
    }
}

fn send_chat(app: &Shared) {
    let (session, text) = {
        let a = app.borrow();
        if a.chat_sending {
            return;
        }
        let text = a
            .chat_input_el
            .as_ref()
            .map(|i| i.value().trim().to_string())
            .unwrap_or_default();
        (a.session.clone(), text)
    };
    let Some(session) = session else { return };
    if text.is_empty() {
        return;
    }
    app.borrow_mut().chat_sending = true;
    app.borrow_mut().error.clear();
    let app2 = app.clone();
    spawn_local(async move {
        let url = format!("/api/balku/rooms/{}/chat", session.code);
        let body = json!({ "playerToken": session.token, "text": text });
        let result = post_json(&url, &body).await;
        app2.borrow_mut().chat_sending = false;
        match result {
            Ok((status, _data)) if (200..300).contains(&status) => {
                if let Some(input) = app2.borrow().chat_input_el.clone() {
                    input.set_value("");
                }
                play_se("click");
                fetch_view(&app2).await;
            }
            Ok((_, data)) => {
                app2.borrow_mut().error = error_text(&data, "メッセージを送信できませんでした。");
                render(&app2);
            }
            Err(_) => {
                app2.borrow_mut().error = "通信に失敗しました。".to_string();
                render(&app2);
            }
        }
    });
}
