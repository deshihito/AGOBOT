//! WORLD BOX クライアント（コア）: ゲート判定 → セーブ読込 → Canvas 2D の
//! 世界描画・移動・プレゼンス・セーブ保存。
//!
//! 原本: deshihito/BOT web/app/games/worldbox/WorldBoxClient.tsx（8,968 行）
//! のうち、共有ワールドのコア（地形描画・構造物・アバター・カメラ・
//! WASD/スティック移動・スタミナ/ダッシュ/泳ぎ・ミニマップ・昼夜・
//! プレゼンス REST・セーブ v6）を移植したもの。ロビー/テント/インスタンス
//! 空間、各パネル群、モブ・戦闘、タイル上書き、音響、WS 中継は後続バッチ
//! （PORTING-WEB.md の worldbox 行に残件として明記）。
//!
//! 方式は原本どおり: 描画は Canvas 2D + requestAnimationFrame、React
//! state は HUD のみ（ここでは DOM 直接更新）。プレゼンスは REST のみで
//! 成立させる（WS 中継は Next 外の別プロセスで Rust サーバーには無いため、
//! 原本でも WS 不健全時は REST が正になる）。

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use serde_json::{json, Value};
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, HtmlImageElement, KeyboardEvent,
    PointerEvent, RequestInit,
};

use crate::util::{document, query, window};
use crate::wb_daynight::{
    night_amount, phase_at_time, season_days_left, season_name, season_of, weather_at, weather_name,
};
use crate::wb_mapgen::{
    structures_for_chunk, world_bounds, world_tile_at, T_DIRT, T_GRASS, T_ROCK, T_SAND, T_SNOW,
    T_SNOW_TREE, T_TREE, T_WATER,
};
use crate::wb_move::{
    can_stand_at, circle_hits_solid, find_free_near, is_stick_touch, is_water_at, step_move,
    stick_base, stick_vector, DASH_SPEED, PLAYER_RADIUS, STICK_RADIUS, SWIM_DASH_SPEED, SWIM_SPEED,
    WALK_SPEED,
};
use crate::wb_presence::{
    clock_offset_estimate, create_remote_track, parse_presence_entry, select_visible_players,
    step_remote_track, update_remote_track, PresenceEntry, RemoteTrack,
};
use crate::wb_save::{
    choose_initial_save, parse_save, serialize_save, Pos, WorldBoxState, SAVE_KEY,
};
use crate::wb_stamina::{
    can_dash, create_stamina, create_tap_tracker, is_stick_dash as stick_dash, register_key_tap,
    rescue_stamina, stamina_gauge_visible, step_stamina, StaminaState, StaminaUse, TapTracker,
    STAMINA_MAX,
};

/// 1タイルの画面サイズ（CSS px）。
const TILE: f64 = 44.0;
/// アバターの大きさ（タイル比）。
const AVATAR_TILES: f64 = 1.3;

/// 地形フォールバック色（テクスチャ未読込時）。
fn tile_fallback_color(id: i64) -> &'static str {
    match id {
        T_WATER => "#3a7cb4",
        T_SAND => "#ddd29a",
        T_ROCK => "#8d8d93",
        T_DIRT => "#8a5a2b",
        T_SNOW | T_SNOW_TREE => "#eef3f6",
        _ => "#57a639", // GRASS / TREE
    }
}

/// ミニマップの地形色。
fn minimap_color(id: i64) -> &'static str {
    match id {
        T_GRASS => "#57a639",
        T_WATER => "#3a7cb4",
        T_SAND => "#ddd29a",
        T_TREE => "#2f6121",
        T_ROCK => "#8d8d93",
        T_DIRT => "#8a5a2b",
        T_SNOW => "#f4f8fa",
        T_SNOW_TREE => "#9fc4bb",
        _ => "#57a639",
    }
}

/// 役職シンボル（roles.ts の symbol。ネームプレート用）。
fn role_symbol(role: Option<&str>) -> &'static str {
    match role.unwrap_or("free") {
        "blade" => "剣",
        "guard" => "盾",
        "scout" => "斥",
        "miner" => "採",
        "medic" => "薬",
        "teleporter" => "ポ",
        _ => "—",
    }
}

/// 雰囲気ティント（visual-fx.ts の atmosphereTintFor、雨なしの場合）。
fn atmosphere_tint(phase: f64) -> Option<(&'static str, f64)> {
    // dawn: phase 0.18..0.30 の中心 0.24 で山を作る
    if (0.18..0.30).contains(&phase) {
        let d = 1.0 - ((phase - 0.24) / 0.06).abs();
        let k = d.clamp(0.0, 1.0);
        if k <= 0.02 {
            return None;
        }
        return Some(("255,156,120", 0.11 * k));
    }
    // dusk: phase 0.68..0.86 の中心 0.77 で山を作る
    if (0.68..0.86).contains(&phase) {
        let d = 1.0 - ((phase - 0.77) / 0.09).abs();
        let k = d.clamp(0.0, 1.0);
        if k <= 0.02 {
            return None;
        }
        return Some(("255,126,64", 0.14 * k));
    }
    None
}

/// ゲームの実行時状態（原本の ref 群に相当）。
struct Game {
    // プレイヤー
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    face: i32,
    phase: f64,
    last_land: Pos,
    stamina: StaminaState,
    // カメラ
    cam_x: f64,
    cam_y: f64,
    // 入力
    keys: HashSet<String>,
    dash_keys: HashSet<String>,
    tap: TapTracker,
    joy_active: bool,
    joy_pointer: i32,
    joy_dx: f64,
    joy_dy: f64,
    // プレゼンス
    others: HashMap<String, RemoteTrack>,
    other_phases: HashMap<String, f64>,
    missed: HashMap<String, u32>,
    clock_offset_ms: f64,
    tab: String,
    tab_at: f64,
    superseded: bool,
    last_hb_at: f64,
    last_hb_x: f64,
    last_hb_y: f64,
    last_poll_at: f64,
    // セーブ
    logged_in: bool,
    world_return: Option<Pos>,
    last_saved_x: f64,
    last_saved_y: f64,
    last_saved_at: f64,
    last_online_save_at: f64,
    online_save_pending: bool,
    // HUD
    show_map: bool,
    last_minimap_at: f64,
    last_status_at: f64,
    others_count: usize,
    // 描画リソース
    avatar: HtmlImageElement,
    tile_imgs: HashMap<i64, HtmlImageElement>,
    dark: RefCell<Option<HtmlCanvasElement>>,
    // 計時
    last_frame_ms: f64,
}

impl Game {
    fn new(avatar: HtmlImageElement) -> Game {
        let mut tile_imgs = HashMap::new();
        for (id, path) in [
            (T_GRASS, "/img/worldbox/grass.png"),
            (T_DIRT, "/img/worldbox/dirt.png"),
            (T_TREE, "/img/worldbox/tree.png"),
            (T_ROCK, "/img/worldbox/rock.png"),
            (T_SNOW, "/img/worldbox/snow.png"),
            (T_SNOW_TREE, "/img/worldbox/snow-tree.png"),
        ] {
            let img = HtmlImageElement::new().expect("img");
            img.set_src(path);
            tile_imgs.insert(id, img);
        }
        for (id, uri) in [
            (T_WATER, crate::wb_textures::TEX_WATER),
            (T_SAND, crate::wb_textures::TEX_SAND),
        ] {
            let img = HtmlImageElement::new().expect("img");
            img.set_src(uri);
            tile_imgs.insert(id, img);
        }
        let now = js_sys::Date::now();
        Game {
            x: 0.5,
            y: 0.5,
            vx: 0.0,
            vy: 0.0,
            face: 1,
            phase: 0.0,
            last_land: Pos { x: 0.5, y: 0.5 },
            stamina: create_stamina(),
            cam_x: 0.5,
            cam_y: 0.5,
            keys: HashSet::new(),
            dash_keys: HashSet::new(),
            tap: create_tap_tracker(),
            joy_active: false,
            joy_pointer: -1,
            joy_dx: 0.0,
            joy_dy: 0.0,
            others: HashMap::new(),
            other_phases: HashMap::new(),
            missed: HashMap::new(),
            clock_offset_ms: 0.0,
            tab: format!(
                "{:x}{:x}",
                (js_sys::Math::random() * 1e16) as u64,
                now as u64
            ),
            tab_at: now,
            superseded: false,
            last_hb_at: 0.0,
            last_hb_x: 0.5,
            last_hb_y: 0.5,
            last_poll_at: 0.0,
            logged_in: false,
            world_return: None,
            last_saved_x: 0.5,
            last_saved_y: 0.5,
            last_saved_at: 0.0,
            last_online_save_at: 0.0,
            online_save_pending: false,
            show_map: true,
            last_minimap_at: 0.0,
            last_status_at: 0.0,
            others_count: 0,
            avatar,
            tile_imgs,
            dark: RefCell::new(None),
            last_frame_ms: 0.0,
        }
    }

    fn presence_now(&self) -> f64 {
        js_sys::Date::now() + self.clock_offset_ms
    }
}

/// 画像が描画可能か（原本 texReady 相当）。
fn tex_ready(img: &HtmlImageElement) -> bool {
    img.complete() && img.natural_width() > 0
}

/// JSON を返す GET。失敗時は None。
async fn fetch_json(url: &str) -> Option<(u16, Value)> {
    let init = RequestInit::new();
    let headers = web_sys::Headers::new().ok()?;
    let _ = headers.set("Accept", "application/json");
    init.set_headers(&headers);
    let promise = window().fetch_with_str_and_init(url, &init);
    let resp = JsFuture::from(promise)
        .await
        .ok()?
        .dyn_into::<web_sys::Response>()
        .ok()?;
    let status = resp.status();
    let text = JsFuture::from(resp.text().ok()?).await.ok()?.as_string()?;
    let value = serde_json::from_str::<Value>(&text).ok()?;
    Some((status, value))
}

/// JSON ボディの PUT/DELETE 等。戻り値は (status, body)。
/// keepalive は web-sys 0.3.77 の RequestInit に無いため、init は
/// 素の JS オブジェクトで組み立てる（fetch の辞書変換で解釈される）。
async fn fetch_send(
    method: &str,
    url: &str,
    body: Option<Value>,
    keepalive: bool,
) -> Option<(u16, Value)> {
    let init = js_sys::Object::new();
    let set = |k: &str, v: &JsValue| {
        let _ = js_sys::Reflect::set(&init, &JsValue::from_str(k), v);
    };
    set("method", &JsValue::from_str(method));
    if keepalive {
        set("keepalive", &JsValue::TRUE);
    }
    if let Some(body) = body {
        let headers = js_sys::Object::new();
        let _ = js_sys::Reflect::set(
            &headers,
            &JsValue::from_str("Content-Type"),
            &JsValue::from_str("application/json"),
        );
        set("headers", &headers);
        set("body", &JsValue::from_str(&body.to_string()));
    }
    let init: &RequestInit = init.unchecked_ref();
    let promise = window().fetch_with_str_and_init(url, init);
    let resp = JsFuture::from(promise)
        .await
        .ok()?
        .dyn_into::<web_sys::Response>()
        .ok()?;
    let status = resp.status();
    let text = JsFuture::from(resp.text().ok()?)
        .await
        .ok()?
        .as_string()
        .unwrap_or_default();
    let value = serde_json::from_str::<Value>(&text).unwrap_or(Value::Null);
    Some((status, value))
}

/// 要素の display を切り替える（hidden 属性は inline style に負けるため
/// style プロパティで直接切り替える）。
fn set_display(el: &web_sys::Element, value: &str) {
    if let Ok(html_el) = el.clone().dyn_into::<HtmlElement>() {
        let _ = html_el.style().set_property("display", value);
    }
}

/// エントリポイント: worldbox のシェルがあるページでのみ動く。
pub fn init() {
    let Some(root) = crate::util::query_doc("[data-worldbox-root]") else {
        return;
    };
    let Some(gate_el) = query(&root, "[data-wb-gate]") else {
        return;
    };
    let Some(stage_wrap) = query(&root, "[data-wb-stage-wrap]") else {
        return;
    };
    let Some(canvas_el) = query(&root, "[data-wb-canvas]") else {
        return;
    };
    let Ok(canvas) = canvas_el.dyn_into::<HtmlCanvasElement>() else {
        return;
    };
    let avatar = HtmlImageElement::new().expect("img");
    avatar.set_src("/img/nomal.png");
    let game = Rc::new(RefCell::new(Game::new(avatar.clone())));

    wire_chrome(&root, &game);
    spawn_local(boot(root, gate_el, stage_wrap, canvas, game, avatar));
}

/// メニュー開閉・全画面・マップ切替（HUD の DOM 配線）。
fn wire_chrome(root: &web_sys::Element, game: &Rc<RefCell<Game>>) {
    let Some(menu_btn) = query(root, "[data-wb-menu-btn]") else {
        return;
    };
    let Some(menu) = query(root, "[data-wb-menu]") else {
        return;
    };
    let menu_open = Rc::new(RefCell::new(false));
    let set_menu = {
        let menu = menu.clone();
        let menu_btn = menu_btn.clone();
        let menu_open = menu_open.clone();
        move |open: bool| {
            *menu_open.borrow_mut() = open;
            set_display(&menu, if open { "grid" } else { "none" });
            menu_btn
                .set_attribute("aria-expanded", if open { "true" } else { "false" })
                .ok();
        }
    };
    {
        let set_menu = set_menu.clone();
        let menu_open = menu_open.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let open = !*menu_open.borrow();
            set_menu(open);
        }) as Box<dyn FnMut(_)>);
        menu_btn
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(close_btn) = query(root, "[data-wb-menu-close]") {
        let set_menu = set_menu.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            set_menu(false);
        }) as Box<dyn FnMut(_)>);
        close_btn
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(map_btn) = query(root, "[data-wb-menu-map]") {
        let game = game.clone();
        let map_btn2 = map_btn.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let mut g = game.borrow_mut();
            g.show_map = !g.show_map;
            let show = g.show_map;
            drop(g);
            map_btn2.set_text_content(Some(if show {
                "マップを隠す"
            } else {
                "マップを出す"
            }));
        }) as Box<dyn FnMut(_)>);
        map_btn
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(fs_btn) = query(root, "[data-wb-fs-btn]") {
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let doc = document();
            if doc.fullscreen_element().is_some() {
                let _ = doc.exit_fullscreen();
            } else if let Some(el) = doc.document_element() {
                let _ = el.request_fullscreen();
            }
        }) as Box<dyn FnMut(_)>);
        fs_btn
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
        // 全画面の状態に合わせてラベルを出す。
        let fs_btn2 = fs_btn.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let on = document().fullscreen_element().is_some();
            fs_btn2.set_text_content(Some(if on { "戻す" } else { "全画面" }));
            fs_btn2
                .set_attribute(
                    "aria-label",
                    if on {
                        "全画面を終わる"
                    } else {
                        "全画面にする"
                    },
                )
                .ok();
            fs_btn2
                .set_attribute("aria-pressed", if on { "true" } else { "false" })
                .ok();
        }) as Box<dyn FnMut(_)>);
        document()
            .add_event_listener_with_callback("fullscreenchange", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // 季節・天気のフッター（メニュー内、原本の menuSeasonLabel 相当）。
    if let Some(season_el) = query(root, "[data-wb-menu-season]") {
        let now_ms = js_sys::Date::now();
        let season = season_of(now_ms);
        let label = format!(
            "{}（あと{}日） ・ {}",
            season_name(season),
            season_days_left(now_ms),
            weather_name(weather_at(now_ms / 1000.0))
        );
        season_el.set_text_content(Some(&label));
    }
}

/// 起動: ゲート判定 → アバター先読み → セーブ読込 → ループ開始。
async fn boot(
    root: web_sys::Element,
    gate_el: web_sys::Element,
    stage_wrap: web_sys::Element,
    canvas: HtmlCanvasElement,
    game: Rc<RefCell<Game>>,
    avatar: HtmlImageElement,
) {
    // ゲート判定（原本: GET /api/worldbox/gate の allowed）。
    let allowed = match fetch_json("/api/worldbox/gate").await {
        Some((200, v)) => v.get("allowed").and_then(|b| b.as_bool()).unwrap_or(false),
        _ => false,
    };
    if !allowed {
        if let Some(status) = query(&root, "[data-wb-gate-status]") {
            status.set_text_content(Some("ログインが必要"));
        }
        if let Some(actions) = query(&root, "[data-wb-gate-actions]") {
            set_display(&actions, "flex");
        }
        return;
    }
    // アバターの先読み（原本: スプライト先読み完了で booted、2500ms で打切り）。
    wait_image(&avatar, 2500.0).await;

    // セーブ読込（オンライン優先、無ければローカル、どちらも無ければ新規）。
    let local = window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(SAVE_KEY).ok().flatten())
        .and_then(|text| parse_save(Some(&text)));
    let mut logged_in = false;
    let mut online = None;
    if let Some((200, v)) = fetch_json("/api/worldbox/save").await {
        logged_in = true;
        online = parse_save(v.get("save").and_then(|s| s.as_str()));
    }
    let choice = choose_initial_save(online, local, logged_in);
    {
        let mut g = game.borrow_mut();
        g.logged_in = logged_in;
        if let Some(state) = &choice.state {
            g.world_return = state.world_return;
            // 本バッチはワールド空間のみ描画する。他空間で保存されていた
            // 場合は worldReturn（無ければ原点付近）から再開する。
            let (sx, sy) = if state.space == "world" {
                (state.x, state.y)
            } else if let Some(wr) = state.world_return {
                (wr.x, wr.y)
            } else {
                (0.5, 0.5)
            };
            let (fx, fy) = find_free_near(sx, sy, true);
            g.x = fx;
            g.y = fy;
            g.cam_x = fx;
            g.cam_y = fy;
            if !is_water_at(fx, fy) {
                g.last_land = Pos { x: fx, y: fy };
            }
        }
        g.last_saved_x = g.x;
        g.last_saved_y = g.y;
        g.last_saved_at = perf_now();
        g.last_frame_ms = perf_now();
    }
    if choice.push_local_to_online {
        save_now(&game, true).await;
    }

    // ステージ表示へ切り替えてループ開始。
    set_display(&gate_el, "none");
    set_display(&stage_wrap, "flex");
    wire_input(&canvas, &game);
    wire_unload(&game);
    start_loop(root, canvas, game);
}

fn perf_now() -> f64 {
    window()
        .performance()
        .map(|p| p.now())
        .unwrap_or_else(|| js_sys::Date::now())
}

/// setTimeout ベースの sleep。
async fn sleep_ms(ms: f64) {
    let promise = js_sys::Promise::new(&mut |resolve, _| {
        let cb = Closure::once_into_js(move || {
            let _ = resolve.call0(&JsValue::NULL);
        });
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(
            cb.as_ref().unchecked_ref(),
            ms as i32,
        );
    });
    let _ = JsFuture::from(promise).await;
}

/// 画像の読込完了を待つ（タイムアウト付き、ポーリング）。
async fn wait_image(img: &HtmlImageElement, timeout_ms: f64) {
    let start = perf_now();
    while !img.complete() && perf_now() - start < timeout_ms {
        sleep_ms(50.0).await;
    }
}

/// 移動キー（WASD + 矢印）か。
fn is_move_key(code: &str) -> bool {
    matches!(
        code,
        "KeyW" | "KeyA" | "KeyS" | "KeyD" | "ArrowUp" | "ArrowDown" | "ArrowLeft" | "ArrowRight"
    )
}

/// キーボードとスティック（ポインタ）の入力配線。
fn wire_input(canvas: &HtmlCanvasElement, game: &Rc<RefCell<Game>>) {
    {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |e: KeyboardEvent| {
            let code = e.code();
            if is_move_key(&code) {
                e.prevent_default();
                if !e.repeat() {
                    let mut g = game.borrow_mut();
                    let (tap, double) = register_key_tap(&g.tap, &code, perf_now());
                    g.tap = tap;
                    if double {
                        g.dash_keys.insert(code.clone());
                    }
                    g.keys.insert(code);
                }
            }
        }) as Box<dyn FnMut(_)>);
        window()
            .add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |e: KeyboardEvent| {
            let code = e.code();
            if is_move_key(&code) {
                let mut g = game.borrow_mut();
                g.keys.remove(&code);
                g.dash_keys.remove(&code);
            }
        }) as Box<dyn FnMut(_)>);
        window()
            .add_event_listener_with_callback("keyup", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    {
        let game = game.clone();
        let canvas2 = canvas.clone();
        let cb = Closure::wrap(Box::new(move |e: PointerEvent| {
            let rect = canvas2.get_bounding_client_rect();
            let (px, py) = (e.offset_x() as f64, e.offset_y() as f64);
            let base = stick_base(rect.width(), rect.height());
            if is_stick_touch(px, py, base) {
                let mut g = game.borrow_mut();
                g.joy_active = true;
                g.joy_pointer = e.pointer_id();
                g.joy_dx = 0.0;
                g.joy_dy = 0.0;
                let _ = canvas2.set_pointer_capture(e.pointer_id());
            }
        }) as Box<dyn FnMut(_)>);
        canvas
            .add_event_listener_with_callback("pointerdown", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    {
        let game = game.clone();
        let canvas2 = canvas.clone();
        let cb = Closure::wrap(Box::new(move |e: PointerEvent| {
            let mut g = game.borrow_mut();
            if !g.joy_active || e.pointer_id() != g.joy_pointer {
                return;
            }
            let rect = canvas2.get_bounding_client_rect();
            let base = stick_base(rect.width(), rect.height());
            let (dx, dy) = stick_vector(e.offset_x() as f64, e.offset_y() as f64, base);
            g.joy_dx = dx;
            g.joy_dy = dy;
        }) as Box<dyn FnMut(_)>);
        canvas
            .add_event_listener_with_callback("pointermove", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |e: PointerEvent| {
            let mut g = game.borrow_mut();
            if e.pointer_id() == g.joy_pointer {
                g.joy_active = false;
                g.joy_dx = 0.0;
                g.joy_dy = 0.0;
            }
        }) as Box<dyn FnMut(_)>);
        canvas
            .add_event_listener_with_callback("pointerup", cb.as_ref().unchecked_ref())
            .ok();
        canvas
            .add_event_listener_with_callback("pointercancel", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // 右クリックメニューを抑止（原本: canvas の onContextMenu）。
    let cb = Closure::wrap(Box::new(move |e: web_sys::Event| {
        e.prevent_default();
    }) as Box<dyn FnMut(_)>);
    canvas
        .add_event_listener_with_callback("contextmenu", cb.as_ref().unchecked_ref())
        .ok();
    cb.forget();
}

/// 終了時: プレゼンス DELETE とセーブ PUT（keepalive）。
fn wire_unload(game: &Rc<RefCell<Game>>) {
    let game = game.clone();
    let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
        let (save_text, logged_in) = {
            let g = game.borrow();
            (
                serialize_save(&WorldBoxState {
                    space: "world".to_string(),
                    x: g.x,
                    y: g.y,
                    world_return: g.world_return,
                }),
                g.logged_in,
            )
        };
        if let Ok(Some(storage)) = window().local_storage() {
            let _ = storage.set_item(SAVE_KEY, &save_text);
        }
        spawn_local(async move {
            let _ = fetch_send("DELETE", "/api/worldbox/presence", None, true).await;
            if logged_in {
                let _ = fetch_send(
                    "PUT",
                    "/api/worldbox/save",
                    Some(json!({ "save": save_text })),
                    true,
                )
                .await;
            }
        });
    }) as Box<dyn FnMut(_)>);
    window()
        .add_event_listener_with_callback("beforeunload", cb.as_ref().unchecked_ref())
        .ok();
    cb.forget();
}

/// セーブを書く（ローカルは常時、オンラインはログイン時）。
async fn save_now(game: &Rc<RefCell<Game>>, force_online: bool) {
    let (text, logged_in) = {
        let mut g = game.borrow_mut();
        let text = serialize_save(&WorldBoxState {
            space: "world".to_string(),
            x: g.x,
            y: g.y,
            world_return: g.world_return,
        });
        g.last_saved_x = g.x;
        g.last_saved_y = g.y;
        g.last_saved_at = perf_now();
        (text, g.logged_in)
    };
    if let Ok(Some(storage)) = window().local_storage() {
        let _ = storage.set_item(SAVE_KEY, &text);
    }
    if logged_in {
        let now = perf_now();
        let due = {
            let g = game.borrow();
            force_online || now - g.last_online_save_at >= 3000.0
        };
        if due {
            game.borrow_mut().last_online_save_at = now;
            game.borrow_mut().online_save_pending = false;
            let _ = fetch_send(
                "PUT",
                "/api/worldbox/save",
                Some(json!({ "save": text })),
                false,
            )
            .await;
        } else {
            game.borrow_mut().online_save_pending = true;
        }
    }
}

/// ハートビート送信（409 の tab_superseded / position_jump に対応）。
fn send_heartbeat(game: &Rc<RefCell<Game>>) {
    let body = {
        let g = game.borrow();
        if g.superseded {
            return;
        }
        json!({
            "name": "",
            "x": g.x, "y": g.y, "vx": g.vx, "vy": g.vy,
            "face": g.face, "space": "world", "party": "",
            "sit": false, "tab": g.tab, "tabAt": g.tab_at,
        })
    };
    {
        let mut g = game.borrow_mut();
        g.last_hb_at = perf_now();
        g.last_hb_x = g.x;
        g.last_hb_y = g.y;
    }
    let game = game.clone();
    spawn_local(async move {
        if let Some((status, resp)) =
            fetch_send("PUT", "/api/worldbox/presence", Some(body), false).await
        {
            if status == 409 {
                match resp.get("error").and_then(|e| e.as_str()) {
                    Some("tab_superseded") => {
                        game.borrow_mut().superseded = true;
                    }
                    Some("position_jump") => {
                        // 保管位置へスナップバックする。
                        if let (Some(x), Some(y)) = (
                            resp.get("x").and_then(|v| v.as_f64()),
                            resp.get("y").and_then(|v| v.as_f64()),
                        ) {
                            let mut g = game.borrow_mut();
                            g.x = x;
                            g.y = y;
                            g.cam_x = x;
                            g.cam_y = y;
                        }
                    }
                    _ => {}
                }
            }
        }
    });
}

/// プレゼンスのポーリング（REST、WS 不健全時の 1 秒間隔が正）。
fn poll_presence(game: &Rc<RefCell<Game>>) {
    game.borrow_mut().last_poll_at = perf_now();
    let game = game.clone();
    spawn_local(async move {
        let before = js_sys::Date::now();
        let Some((200, v)) = fetch_json("/api/worldbox/presence?space=world").await else {
            return;
        };
        let after = js_sys::Date::now();
        let server_now = v.get("now").and_then(|n| n.as_f64()).unwrap_or(after);
        let estimate = clock_offset_estimate(server_now, before, after);
        let mut entries: Vec<PresenceEntry> = Vec::new();
        if let Some(players) = v.get("players").and_then(|p| p.as_array()) {
            for raw in players {
                if let Some(e) = parse_presence_entry(raw) {
                    entries.push(e);
                }
            }
        }
        let mut g = game.borrow_mut();
        // 時計ずれ補正は平滑化して取り込む（原本: 0.3）。
        g.clock_offset_ms += (estimate - g.clock_offset_ms) * 0.3;
        let now = g.presence_now();
        let bounds = world_bounds();
        let visible = select_visible_players(&entries, None, now, Some("world"));
        let mut seen: HashSet<String> = HashSet::new();
        for e in visible {
            seen.insert(e.id.clone());
            let id = e.id.clone();
            match g.others.get(&id) {
                Some(track) => {
                    let updated = update_remote_track(track, e, now, &bounds);
                    g.others.insert(id.clone(), updated);
                }
                None => {
                    let track = create_remote_track(e, now, &bounds);
                    g.others.insert(id.clone(), track);
                }
            }
            g.missed.insert(id, 0);
        }
        // 欠落 2 回で他者を削除する（1 回の欠落では消さない）。
        let ids: Vec<String> = g.others.keys().cloned().collect();
        for id in ids {
            if seen.contains(&id) {
                g.missed.insert(id, 0);
            } else {
                let m = g.missed.get(&id).copied().unwrap_or(0) + 1;
                if m >= 2 {
                    g.others.remove(&id);
                    g.other_phases.remove(&id);
                    g.missed.remove(&id);
                } else {
                    g.missed.insert(id, m);
                }
            }
        }
        g.others_count = g.others.len();
    });
}

/// requestAnimationFrame ループを開始する。
fn start_loop(root: web_sys::Element, canvas: HtmlCanvasElement, game: Rc<RefCell<Game>>) {
    let cb = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let cb2 = cb.clone();
    let minimap =
        query(&root, "[data-wb-minimap]").and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok());
    let status_el = query(&root, "[data-wb-status]");
    *cb.borrow_mut() = Some(Closure::wrap(Box::new(move |_t: f64| {
        step_frame(&canvas, &game, minimap.as_ref(), status_el.as_ref());
        window()
            .request_animation_frame(cb2.borrow().as_ref().unwrap().as_ref().unchecked_ref())
            .ok();
    }) as Box<dyn FnMut(_)>));
    window()
        .request_animation_frame(cb.borrow().as_ref().unwrap().as_ref().unchecked_ref())
        .ok();
}

/// 1 フレーム: 移動・カメラ・定期処理・描画。
fn step_frame(
    canvas: &HtmlCanvasElement,
    game: &Rc<RefCell<Game>>,
    minimap: Option<&HtmlCanvasElement>,
    status_el: Option<&web_sys::Element>,
) {
    let now = perf_now();
    // キャンバスのサイズ追従（DPR は最大 1.5）。
    let rect = canvas.get_bounding_client_rect();
    let (cw, ch) = (rect.width(), rect.height());
    if cw < 1.0 || ch < 1.0 {
        return;
    }
    let dpr = window().device_pixel_ratio().min(1.5).max(1.0);
    let pw = (cw * dpr).round() as u32;
    let ph = (ch * dpr).round() as u32;
    if canvas.width() != pw || canvas.height() != ph {
        canvas.set_width(pw);
        canvas.set_height(ph);
    }
    let Ok(Some(ctx)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    ctx.set_transform(dpr, 0.0, 0.0, dpr, 0.0, 0.0).ok();

    let mut need_hb = false;
    let mut need_poll = false;
    let mut need_save = false;
    let mut need_online_flush = false;
    {
        let mut g = game.borrow_mut();
        let dt = ((now - g.last_frame_ms) / 1000.0).clamp(0.0, 0.1);
        g.last_frame_ms = now;
        if dt > 0.0 {
            step_player(&mut g, dt);
        }
        // カメラ（damp 追従 + 速度の 0.35 倍先読み）。
        let tx = g.x + g.vx * 0.35;
        let ty = g.y + g.vy * 0.35;
        g.cam_x = crate::wb_daynight::damp(g.cam_x, tx, 6.0, dt);
        g.cam_y = crate::wb_daynight::damp(g.cam_y, ty, 6.0, dt);
        // 他者の描画トラックと歩行位相を進める。
        let pnow = g.presence_now();
        let bounds = world_bounds();
        let ids: Vec<String> = g.others.keys().cloned().collect();
        for id in ids {
            if let Some(track) = g.others.get(&id) {
                let speed = track.rvx.hypot(track.rvy);
                let stepped = step_remote_track(track, pnow, dt, &bounds);
                g.others.insert(id.clone(), stepped);
                let phase = g.other_phases.get(&id).copied().unwrap_or(0.0);
                g.other_phases
                    .insert(id, crate::wb_daynight::advance_walk_phase(phase, speed, dt));
            }
        }
        // ハートビート: 移動中 500ms / 静止 2s、4 タイル以上のジャンプは即送。
        let moving = g.vx.abs() > 0.01 || g.vy.abs() > 0.01;
        let jump = (g.x - g.last_hb_x).hypot(g.y - g.last_hb_y) >= 4.0;
        let interval = if moving { 500.0 } else { 2000.0 };
        if !g.superseded && (jump || now - g.last_hb_at >= interval) {
            need_hb = true;
        }
        // プレゼンス取得: REST の 1 秒間隔。
        if now - g.last_poll_at >= 1000.0 {
            need_poll = true;
        }
        // 自動保存: 1 タイル動いた、または 0.25 タイル + 5 秒経過。
        let moved = (g.x - g.last_saved_x).hypot(g.y - g.last_saved_y);
        if moved >= 1.0 || (moved >= 0.25 && now - g.last_saved_at >= 5000.0) {
            need_save = true;
        }
        if g.online_save_pending && now - g.last_online_save_at >= 3000.0 {
            need_online_flush = true;
        }
        // ステータスバー（250ms 間隔）。
        if now - g.last_status_at >= 250.0 {
            g.last_status_at = now;
            if let Some(el) = status_el {
                let mut text = "共有ワールド".to_string();
                if g.others_count > 0 {
                    text += &format!(" ・ いま {} 人が歩いている", g.others_count);
                }
                text += &format!(
                    " ・ 座標 X {} / Y {}",
                    g.x.floor() as i64,
                    g.y.floor() as i64
                );
                el.set_text_content(Some(&text));
            }
        }
    }
    if need_hb {
        send_heartbeat(game);
    }
    if need_poll {
        poll_presence(game);
    }
    if need_save {
        let game = game.clone();
        spawn_local(async move {
            save_now(&game, false).await;
        });
    } else if need_online_flush {
        let game = game.clone();
        spawn_local(async move {
            save_now(&game, true).await;
        });
    }

    // 描画。
    let g = game.borrow();
    draw_world(&ctx, &g, cw, ch, now);
    if g.show_map && now - g.last_minimap_at >= 200.0 {
        drop(g);
        game.borrow_mut().last_minimap_at = now;
        let g = game.borrow();
        if let Some(mm) = minimap {
            draw_minimap(mm, &g);
        }
    }
}

/// プレイヤーの移動 1 ステップ（入力 → 速度 → stepMove → スタミナ）。
fn step_player(g: &mut Game, dt: f64) {
    // 入力ベクトル（キー優先、スティックはアナログ量をそのまま使う）。
    let mut ix = 0.0f64;
    let mut iy = 0.0f64;
    if g.keys.contains("KeyA") || g.keys.contains("ArrowLeft") {
        ix -= 1.0;
    }
    if g.keys.contains("KeyD") || g.keys.contains("ArrowRight") {
        ix += 1.0;
    }
    if g.keys.contains("KeyW") || g.keys.contains("ArrowUp") {
        iy -= 1.0;
    }
    if g.keys.contains("KeyS") || g.keys.contains("ArrowDown") {
        iy += 1.0;
    }
    if ix == 0.0 && iy == 0.0 && g.joy_active {
        ix = g.joy_dx;
        iy = g.joy_dy;
    }
    let len = ix.hypot(iy);
    if len > 1.0 {
        ix /= len;
        iy /= len;
    }
    let moving = len > 0.01;
    let swimming = is_water_at(g.x, g.y);
    let stick_dashing = g.joy_active && stick_dash(g.joy_dx, g.joy_dy);
    let key_dashing = g.dash_keys.iter().any(|k| g.keys.contains(k));
    let want_dash = (key_dashing || stick_dashing) && moving;
    let dashing = want_dash && can_dash(&g.stamina);
    let speed = if swimming {
        if dashing {
            SWIM_DASH_SPEED
        } else {
            SWIM_SPEED
        }
    } else if dashing {
        DASH_SPEED
    } else {
        WALK_SPEED
    };
    let (vx, vy) = if moving {
        (ix * speed, iy * speed)
    } else {
        (0.0, 0.0)
    };
    g.vx = vx;
    g.vy = vy;
    if moving {
        let r = step_move(g.x, g.y, vx, vy, dt, true);
        g.x = r.x;
        g.y = r.y;
        if vx != 0.0 {
            g.face = if vx > 0.0 { 1 } else { -1 };
        }
        g.phase = crate::wb_daynight::advance_walk_phase(g.phase, vx.hypot(vy), dt);
    }
    // スタミナ。
    let use_ = if !moving {
        StaminaUse::None
    } else if swimming {
        if dashing {
            StaminaUse::SwimDash
        } else {
            StaminaUse::Swim
        }
    } else if dashing {
        StaminaUse::Dash
    } else {
        StaminaUse::None
    };
    let stepped = step_stamina(&g.stamina, use_, dt);
    g.stamina = stepped.state;
    if stepped.emptied && swimming {
        // 水中で空になったら直近の陸へ戻される。
        g.x = g.last_land.x;
        g.y = g.last_land.y;
        g.cam_x = g.x;
        g.cam_y = g.y;
        g.stamina = rescue_stamina(&g.stamina);
    }
    if !swimming && can_stand_at(g.x, g.y, true) {
        g.last_land = Pos { x: g.x, y: g.y };
    }
    // 埋没救済（半径半分で判定）。
    if circle_hits_solid(g.x, g.y, PLAYER_RADIUS / 2.0, true) {
        let (fx, fy) = find_free_near(g.x, g.y, true);
        g.x = fx;
        g.y = fy;
    }
}

/// テキストの幅（measureText）。
fn text_w(ctx: &CanvasRenderingContext2d, s: &str) -> f64 {
    ctx.measure_text(s).map(|m| m.width()).unwrap_or(0.0)
}

/// ワールド描画（地形 → 構造物 → プレイヤー → 夜 → ティント → HUD）。
fn draw_world(ctx: &CanvasRenderingContext2d, g: &Game, cw: f64, ch: f64, now_ms: f64) {
    let to_sx = |wx: f64| ((wx - g.cam_x) * TILE + cw / 2.0).round();
    let to_sy = |wy: f64| ((wy - g.cam_y) * TILE + ch / 2.0).round();

    // 地形（整数ピクセルへスナップ、スムージングなし）。
    ctx.set_image_smoothing_enabled(false);
    let x0 = (g.cam_x - cw / 2.0 / TILE).floor() as i64 - 1;
    let x1 = (g.cam_x + cw / 2.0 / TILE).floor() as i64 + 1;
    let y0 = (g.cam_y - ch / 2.0 / TILE).floor() as i64 - 1;
    let y1 = (g.cam_y + ch / 2.0 / TILE).floor() as i64 + 1;
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let id = world_tile_at(tx, ty);
            let px = to_sx(tx as f64);
            let py = to_sy(ty as f64);
            match g.tile_imgs.get(&id) {
                Some(img) if tex_ready(img) => {
                    let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                        img,
                        px,
                        py,
                        TILE + 1.0,
                        TILE + 1.0,
                    );
                }
                _ => {
                    ctx.set_fill_style_str(tile_fallback_color(id));
                    ctx.fill_rect(px, py, TILE + 1.0, TILE + 1.0);
                }
            }
        }
    }
    ctx.set_image_smoothing_enabled(true);

    // 構造物（決定的配置、入口/遺跡/野営地の簡易図形は原本どおり）。
    let cx0 = x0.div_euclid(32);
    let cx1 = x1.div_euclid(32);
    let cy0 = y0.div_euclid(32);
    let cy1 = y1.div_euclid(32);
    for cy in cy0..=cy1 {
        for cx in cx0..=cx1 {
            for s in structures_for_chunk(crate::wb_mapgen::MAP_SEED, cx, cy) {
                draw_structure(
                    ctx,
                    s.structure_id,
                    to_sx(s.x as f64 + 0.5),
                    to_sy(s.y as f64 + 1.0),
                );
            }
        }
    }

    // プレイヤー群（y 順で奥行き感）。
    let mut draw_list: Vec<(f64, DrawnPlayer)> = Vec::new();
    for track in g.others.values() {
        draw_list.push((
            track.ry + PLAYER_RADIUS,
            DrawnPlayer {
                sx: to_sx(track.rx),
                sy: to_sy(track.ry) + TILE * PLAYER_RADIUS,
                face: track.entry.face,
                phase: g.other_phases.get(&track.entry.id).copied().unwrap_or(0.0),
                speed_ratio: (track.rvx.hypot(track.rvy) / WALK_SPEED).min(1.0),
                swim: is_water_at(track.rx, track.ry),
                name: Some(track.entry.clone()),
                sit: track.entry.sit,
            },
        ));
    }
    draw_list.push((
        g.y + PLAYER_RADIUS,
        DrawnPlayer {
            sx: to_sx(g.x),
            sy: to_sy(g.y) + TILE * PLAYER_RADIUS,
            face: g.face,
            phase: g.phase,
            speed_ratio: (g.vx.hypot(g.vy) / WALK_SPEED).min(1.0),
            swim: is_water_at(g.x, g.y),
            name: None,
            sit: false,
        },
    ));
    draw_list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for (_, p) in &draw_list {
        draw_avatar(ctx, g, p, now_ms);
    }

    // 夜の暗転（原本: 暗幕キャンバスにプレイヤーの光を抜く）。
    let phase = phase_at_time(js_sys::Date::now() / 1000.0);
    let night = night_amount(phase);
    if night > 0.01 {
        draw_night(ctx, g, cw, ch, night, &to_sx, &to_sy);
    }
    // 朝焼け・夕焼けティント。
    if let Some((rgb, alpha)) = atmosphere_tint(phase) {
        ctx.set_fill_style_str(&format!("rgba({rgb},{alpha:.3})"));
        ctx.fill_rect(0.0, 0.0, cw, ch);
    }

    // スティック（固定基点）。
    let base = stick_base(cw, ch);
    ctx.set_fill_style_str(if g.joy_active {
        "rgba(255,255,255,0.16)"
    } else {
        "rgba(255,255,255,0.08)"
    });
    ctx.begin_path();
    let _ = ctx.arc(base.0, base.1, STICK_RADIUS, 0.0, std::f64::consts::TAU);
    ctx.fill();
    ctx.set_fill_style_str(if g.joy_active {
        "rgba(255,255,255,0.45)"
    } else {
        "rgba(255,255,255,0.22)"
    });
    ctx.begin_path();
    let knob = if g.joy_active { 26.0 } else { 22.0 };
    let _ = ctx.arc(
        base.0 + g.joy_dx * 34.0,
        base.1 + g.joy_dy * 34.0,
        knob,
        0.0,
        std::f64::consts::TAU,
    );
    ctx.fill();

    // スタミナの円形ゲージ（キャラの左上、満タンで放置すると消える）。
    if stamina_gauge_visible(&g.stamina) {
        let size = TILE * AVATAR_TILES;
        let gx = to_sx(g.x) - size * 0.72;
        let gy = to_sy(g.y) + TILE * PLAYER_RADIUS - size * 0.80;
        let gr = 11.0;
        ctx.begin_path();
        let _ = ctx.arc(gx, gy, gr, 0.0, std::f64::consts::TAU);
        ctx.set_fill_style_str("rgba(10,16,10,0.45)");
        ctx.fill();
        let frac = g.stamina.value / STAMINA_MAX;
        ctx.begin_path();
        let _ = ctx.arc(
            gx,
            gy,
            gr - 2.5,
            -std::f64::consts::FRAC_PI_2,
            -std::f64::consts::FRAC_PI_2 + frac * std::f64::consts::TAU,
        );
        ctx.set_stroke_style_str(if g.stamina.exhausted {
            "#e5484d"
        } else if frac < 0.35 {
            "#f5c542"
        } else {
            "#58d158"
        });
        ctx.set_line_width(3.0);
        ctx.stroke();
    }
}

/// 夜の暗幕（原本: 暗幕キャンバスにプレイヤーの光（素の半径 2.5 タイル）を
/// destination-out で抜いてから重ねる。設置光源の穴はタイル上書きと一緒に
/// 後続バッチで足す）。
fn draw_night(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    cw: f64,
    ch: f64,
    night: f64,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
) {
    let mut slot = g.dark.borrow_mut();
    if slot.is_none() {
        let created = document()
            .create_element("canvas")
            .ok()
            .and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok());
        *slot = created;
    }
    let Some(dark) = slot.as_ref() else {
        // 暗幕が作れない場合は単層の暗幕に倒す（原本の fallback と同じ）。
        ctx.set_fill_style_str(&format!("rgba(9,13,42,{:.3})", night * 0.36));
        ctx.fill_rect(0.0, 0.0, cw, ch);
        return;
    };
    let (dw, dh) = (cw.round() as u32, ch.round() as u32);
    if dark.width() != dw || dark.height() != dh {
        dark.set_width(dw.max(1));
        dark.set_height(dh.max(1));
    }
    let Ok(Some(dctx)) = dark.get_context("2d") else {
        return;
    };
    let Ok(dctx) = dctx.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    dctx.set_transform(1.0, 0.0, 0.0, 1.0, 0.0, 0.0).ok();
    dctx.clear_rect(0.0, 0.0, cw, ch);
    dctx.set_fill_style_str(&format!("rgba(9,13,42,{:.3})", night * 0.36));
    dctx.fill_rect(0.0, 0.0, cw, ch);
    dctx.set_global_composite_operation("destination-out").ok();
    // プレイヤーの光（半径 2.5 タイル、中心 0.95 → 外周 0 の放射）。
    let (sx, sy) = (to_sx(g.x), to_sy(g.y));
    let r = 2.5 * TILE;
    if let Ok(grad) = dctx.create_radial_gradient(sx, sy, r * 0.4, sx, sy, r) {
        grad.add_color_stop(0.0, "rgba(0,0,0,0.95)").ok();
        grad.add_color_stop(1.0, "rgba(0,0,0,0)").ok();
        dctx.set_fill_style_canvas_gradient(&grad);
        dctx.begin_path();
        let _ = dctx.arc(sx, sy, r, 0.0, std::f64::consts::TAU);
        dctx.fill();
    }
    dctx.set_global_composite_operation("source-over").ok();
    let _ = ctx.draw_image_with_html_canvas_element(dark, 0.0, 0.0);
}

/// 構造物の描画（原本 drawList 内の図形をそのまま）。
fn draw_structure(ctx: &CanvasRenderingContext2d, kind: &str, sx: f64, sy: f64) {
    let def = crate::wb_mapgen::STRUCTURES.iter().find(|d| d.id == kind);
    let Some(def) = def else { return };
    match def.kind {
        "entrance" => {
            ctx.set_fill_style_str("#20242c");
            ctx.begin_path();
            let _ = ctx.ellipse(
                sx,
                sy - 2.0,
                TILE * 0.42,
                TILE * 0.20,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
            ctx.set_fill_style_str("#05070a");
            ctx.begin_path();
            let _ = ctx.ellipse(
                sx,
                sy - 2.0,
                TILE * 0.30,
                TILE * 0.13,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
            ctx.set_stroke_style_str("rgba(0,0,0,0.35)");
            ctx.set_line_width(3.0);
            ctx.begin_path();
            let _ = ctx.ellipse(
                sx,
                sy - 2.0,
                TILE * 0.42,
                TILE * 0.20,
                0.0,
                std::f64::consts::PI,
                std::f64::consts::TAU,
            );
            ctx.stroke();
        }
        "site" => {
            ctx.set_fill_style_str("rgba(120,96,60,0.5)");
            ctx.begin_path();
            let _ = ctx.ellipse(
                sx,
                sy - 2.0,
                TILE * 0.44,
                TILE * 0.18,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
            ctx.set_fill_style_str("#6b4a2a");
            ctx.fill_rect(sx - 10.0, sy - 26.0, 4.0, 24.0);
            ctx.fill_rect(sx + 6.0, sy - 26.0, 4.0, 24.0);
            ctx.fill_rect(sx - 12.0, sy - 28.0, 28.0, 4.0);
        }
        _ => {
            // ruin
            ctx.set_fill_style_str("#7d7d84");
            ctx.fill_rect(sx - 12.0, sy - 30.0, 7.0, 28.0);
            ctx.fill_rect(sx + 5.0, sy - 20.0, 7.0, 18.0);
            ctx.set_fill_style_str("rgba(0,0,0,0.25)");
            ctx.begin_path();
            let _ = ctx.ellipse(
                sx,
                sy - 1.0,
                TILE * 0.3,
                TILE * 0.1,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
        }
    }
}

/// 描画用プレイヤー（自他共通）。
struct DrawnPlayer {
    sx: f64,
    sy: f64,
    face: i32,
    phase: f64,
    speed_ratio: f64,
    swim: bool,
    name: Option<PresenceEntry>,
    sit: bool,
}

/// アバター描画（原本 drawAvatar の移植、nation 色枠は国データ未移植のため
/// 既定枠色のみ）。
fn draw_avatar(ctx: &CanvasRenderingContext2d, g: &Game, p: &DrawnPlayer, now_ms: f64) {
    let size = TILE * AVATAR_TILES;
    let sink = if p.swim {
        size * 0.34
    } else if p.sit {
        size * 0.16
    } else {
        0.0
    };
    let bob = if p.swim {
        (now_ms / 280.0 + p.phase).sin() * TILE * 0.02
    } else if p.sit {
        0.0
    } else {
        crate::wb_daynight::walk_bob(p.phase) * TILE * 0.07 * p.speed_ratio
    };
    let squash = if p.swim {
        1.0
    } else if p.sit {
        0.86
    } else {
        1.0 - (1.0 - crate::wb_daynight::walk_squash_y(p.phase)) * p.speed_ratio
    };
    let waterline = p.sy - size * 0.28;
    // 影。
    ctx.set_fill_style_str("rgba(20,30,16,0.30)");
    ctx.begin_path();
    let _ = ctx.ellipse(
        p.sx,
        p.sy,
        size * 0.30,
        size * 0.10,
        0.0,
        0.0,
        std::f64::consts::TAU,
    );
    ctx.fill();
    if tex_ready(&g.avatar) {
        let paint = |alpha: f64, y0: f64, y1: f64| {
            ctx.save();
            ctx.begin_path();
            ctx.rect(p.sx - size, y0, size * 2.0, y1 - y0);
            ctx.clip();
            ctx.set_global_alpha(alpha);
            let _ = ctx.translate(p.sx, p.sy - bob + sink);
            let _ = ctx.rotate(crate::wb_daynight::move_lean(p.speed_ratio) * p.face as f64);
            let _ = ctx.scale(p.face as f64 * (1.0 + (1.0 - squash) * 0.7), squash);
            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                &g.avatar,
                -size / 2.0,
                -size,
                size,
                size,
            );
            ctx.restore();
        };
        if p.swim {
            paint(0.55, waterline, p.sy + size);
            paint(1.0, p.sy - size * 2.0, waterline);
        } else {
            paint(1.0, p.sy - size * 2.0, p.sy + size);
        }
    } else {
        ctx.set_fill_style_str("#f4f6f8");
        ctx.begin_path();
        let _ = ctx.arc(
            p.sx,
            p.sy - size / 2.0 - bob + sink,
            size * 0.36,
            0.0,
            std::f64::consts::TAU,
        );
        ctx.fill();
    }
    if p.swim {
        // 水面の波紋。
        let t = now_ms / 1000.0;
        for i in 0..2 {
            let k = (t * 0.9 + i as f64 * 0.5 + p.phase * 0.13) % 1.0;
            ctx.set_stroke_style_str(&format!("rgba(255,255,255,{:.3})", 0.5 * (1.0 - k)));
            ctx.set_line_width(1.5);
            ctx.begin_path();
            let _ = ctx.ellipse(
                p.sx,
                p.sy + 1.0,
                size * (0.30 + 0.22 * k),
                size * (0.10 + 0.07 * k),
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.stroke();
        }
    }
    if let Some(entry) = &p.name {
        if !entry.name.is_empty() {
            draw_name_plate(ctx, p, entry, size, sink, bob);
        }
    }
}

/// ネームプレート（Discord マーク + 役職シンボル + 称号 + 名前 + 熟練ドット）。
fn draw_name_plate(
    ctx: &CanvasRenderingContext2d,
    p: &DrawnPlayer,
    entry: &PresenceEntry,
    size: f64,
    sink: f64,
    bob: f64,
) {
    let symbol = role_symbol(entry.role.as_deref());
    let rank = entry.rank.unwrap_or(1);
    let title_text = entry
        .title
        .as_deref()
        .filter(|t| !t.is_empty())
        .map(|t| format!("[{t}] "))
        .unwrap_or_default();
    ctx.set_font("600 11px sans-serif");
    let title_w = if title_text.is_empty() {
        0.0
    } else {
        text_w(ctx, &title_text)
    };
    let name_w = text_w(ctx, &entry.name);
    let symbol_w = text_w(ctx, symbol);
    let glyph_w = 11.0;
    let plate_w = 6.0 + glyph_w + (3.0 + symbol_w) + 4.0 + title_w + name_w + 6.0;
    let plate_h = if rank > 1 { 24.0 } else { 17.0 };
    let top = p.sy - size + sink - bob - plate_h - 4.0;
    let left = p.sx - plate_w / 2.0;
    ctx.begin_path();
    let _ = ctx.round_rect_with_f64(left, top, plate_w, plate_h, 5.0);
    ctx.set_fill_style_str("rgba(8,10,16,0.62)");
    ctx.fill();
    ctx.set_line_width(1.5);
    ctx.set_stroke_style_str("rgba(255,255,255,0.35)");
    ctx.stroke();
    // Discord マーク（白い角丸＋目2つ）。
    let gx = left + 5.0;
    let gy = top + 4.0;
    ctx.set_fill_style_str("#ffffff");
    ctx.begin_path();
    let _ = ctx.round_rect_with_f64(gx, gy, 9.0, 9.0, 3.0);
    ctx.fill();
    ctx.set_fill_style_str("rgba(8,10,16,0.85)");
    ctx.fill_rect(gx + 2.0, gy + 3.5, 2.0, 2.0);
    ctx.fill_rect(gx + 5.5, gy + 3.5, 2.0, 2.0);
    let mut tx = gx + glyph_w + 1.0;
    ctx.set_text_align("left");
    ctx.set_fill_style_str("#ffd75e");
    let _ = ctx.fill_text(symbol, tx, top + 12.5);
    tx += symbol_w + 4.0;
    if !title_text.is_empty() {
        ctx.set_line_width(3.0);
        ctx.set_stroke_style_str("rgba(10,16,10,0.65)");
        let _ = ctx.stroke_text(&title_text, tx, top + 12.5);
        ctx.set_fill_style_str("#ffd75e");
        let _ = ctx.fill_text(&title_text, tx, top + 12.5);
        tx += title_w;
    }
    ctx.set_line_width(3.0);
    ctx.set_stroke_style_str("rgba(10,16,10,0.65)");
    let _ = ctx.stroke_text(&entry.name, tx, top + 12.5);
    ctx.set_fill_style_str("#ffffff");
    let _ = ctx.fill_text(&entry.name, tx, top + 12.5);
    if rank > 1 {
        // 熟練ドット（ランク分だけ金の点）。
        let dots_w = rank as f64 * 6.0 - 2.0;
        let mut dx = p.sx - dots_w / 2.0;
        ctx.set_fill_style_str("#f2c53c");
        for _ in 0..rank {
            ctx.begin_path();
            let _ = ctx.arc(dx + 2.0, top + 19.5, 2.0, 0.0, std::f64::consts::TAU);
            ctx.fill();
            dx += 6.0;
        }
    }
    ctx.set_text_align("center");
}

/// ミニマップ（プレイヤー中心 128 タイル、約 5Hz で更新）。
fn draw_minimap(mm: &HtmlCanvasElement, g: &Game) {
    let Ok(Some(mctx)) = mm.get_context("2d") else {
        return;
    };
    let Ok(mctx) = mctx.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    let ox = g.x.floor() as i64 - 64;
    let oy = g.y.floor() as i64 - 64;
    mctx.set_image_smoothing_enabled(false);
    for ty in 0..128i64 {
        for tx in 0..128i64 {
            let id = world_tile_at(ox + tx, oy + ty);
            mctx.set_fill_style_str(minimap_color(id));
            mctx.fill_rect(tx as f64 * 2.0, ty as f64 * 2.0, 2.0, 2.0);
        }
    }
    let to_map_x = |wx: f64| (wx - ox as f64) * 2.0;
    let to_map_y = |wy: f64| (wy - oy as f64) * 2.0;
    mctx.set_fill_style_str("#ffffff");
    for track in g.others.values() {
        mctx.fill_rect(
            to_map_x(track.rx).floor() - 1.0,
            to_map_y(track.ry).floor() - 1.0,
            2.0,
            2.0,
        );
    }
    mctx.set_fill_style_str("#ffd23e");
    mctx.set_stroke_style_str("rgba(0,0,0,0.6)");
    mctx.begin_path();
    let _ = mctx.arc(
        to_map_x(g.x),
        to_map_y(g.y),
        2.6,
        0.0,
        std::f64::consts::TAU,
    );
    mctx.fill();
    mctx.stroke();
}
