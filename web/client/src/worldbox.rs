//! WORLD BOX クライアント: ゲート判定 → セーブ読込 → Canvas 2D の
//! 世界描画・移動・プレゼンス・セーブ保存。
//!
//! 原本: deshihito/BOT web/app/games/worldbox/WorldBoxClient.tsx（8,968 行）。
//! バッチCD で共有ワールドのコア（地形描画・構造物・アバター・カメラ・
//! WASD/スティック移動・スタミナ/ダッシュ/泳ぎ・ミニマップ・昼夜・
//! プレゼンス REST・セーブ v6）を移植し、バッチCG で空間系を追加した:
//! ロビー/ロビー2F・3F/テント/洞窟・遺跡・ダンジョンの描画と遷移
//! （フェード＋踏み込みトリガー）、≡メニューの全項目（ワープ・テント
//! 拡張・旅・鉄道パネル・全体マップ・パネル開閉・設定・コレクション）、
//! タイル上書き（畑・設置ブロック・設置光源の夜間穴あき・ひび割れ・
//! ポップ）、地形アクセントと雨、環境パーティクル、国・首都マーカー、
//! ステーションチップ、tileMsg トースト。
//! パネル群の本体（カジノ・経済・ギルドボード・闘技場・取引・スタンプ・
//! 金庫パズル・射撃・ジュークボックス・競馬・図鑑・資料室・祠・機械・
//! ピアノ・アーケード）、モブ・戦闘・スキル、インベントリ/ホットバー/
//! チャット/パーティ等の HUD、地表オブジェクトの描画と採取、音響
//! （BGM/効果音）は後続バッチ（PORTING-WEB.md の worldbox 行に明記）。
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
    CanvasRenderingContext2d, HtmlCanvasElement, HtmlElement, HtmlImageElement, HtmlInputElement,
    KeyboardEvent, PointerEvent, RequestInit,
};

use crate::util::{document, query, window};
use crate::wb_chat::{
    can_send_chat, chat_get_url, chat_post_body, hud_chat_lines, parse_chat_message, ChatChannel,
    ChatMessage,
};
use crate::wb_daynight::{
    is_night_phase, night_amount, phase_at_time, season_days_left, season_name, season_of,
    weather_at, weather_name,
};
use crate::wb_fx::{
    ambient_kind_for, atmosphere_tint_for, create_fx_system, phase_kind, placed_light_glow_color,
    pop_progress, pop_scale, spawn_ambient, step_fx, torch_light_flicker, transition_alpha,
    transition_done, transition_swap_due, weather_blend_at, FxSystem,
};
use crate::wb_instances::{
    build_cave_layer, build_dungeon_floor, build_ruins, light_radius_tiles, make_instance_space,
    parse_instance_space, placed_light_radius_tiles, CaveData, DungeonData, RuinsData,
    EVENT_DUNGEON_ENTRANCE,
};
use crate::wb_items::item_by_id;
use crate::wb_lobby::{
    build_lobby, build_lobby2, build_lobby3, build_tent, floor_label, floor_warp_at,
    is_flat_lobby_sprite, lobby_district_at, lobby_floor_fallback, lobby_floor_sprite,
    station_arcade_near, station_genre_near, station_near, tent_entry_for, tent_exit_for,
    tent_tier_of, InteriorData, LOBBY_SECRET_IN_LANDING, LOBBY_SECRET_OUT_LANDING,
    LOBBY_SECRET_STAIRS_IN, LOBBY_SECRET_STAIRS_OUT, LOBBY_STAIRS_DOWN, LOBBY_STAIRS_UP,
    LOBBY_UP_LANDING, LOBBY_WARP_PAD, L_SAND, L_VOID,
};
use crate::wb_mapgen::biome_at;
use crate::wb_mapgen::{
    is_solid_map_tile, structures_for_chunk, world_bounds, world_tile_at, CoordBounds, MAP_SEED,
    T_DIRT, T_GRASS, T_ROCK, T_SAND, T_SNOW, T_SNOW_TREE, T_TREE, T_WATER,
};
use crate::wb_mobs::{
    attack_target, create_behavior_state, knockback_target, locomotion_for, locomotion_pose,
    mob_by_id, mob_distance, mob_hp_now, mob_key_of, mob_sprite, parse_mob_state,
    step_mob_behavior, visible_mobs, BehaviorInput, MobBehaviorState, MobState, PlacedMob,
};
use crate::wb_move::{
    circle_hits_solid_with, find_free_near, find_free_near_with, is_stick_touch, step_move_with,
    stick_base, stick_vector, DASH_SPEED, PLAYER_RADIUS, STICK_RADIUS, SWIM_DASH_SPEED, SWIM_SPEED,
    WALK_SPEED,
};
use crate::wb_nations::{parse_nations, NationsState};
use crate::wb_objects::surface_solid_tiles;
use crate::wb_party::{parse_party_response, party_get_url, party_post_body, PartyResponse};
use crate::wb_presence::{
    clock_offset_estimate, create_remote_track, parse_presence_entry, select_visible_players,
    step_remote_track, update_remote_track, PresenceEntry, RemoteTrack,
};
use crate::wb_profile::{max_hp_for, parse_profile, PlayerProfile, HUNGER_MAX};
use crate::wb_save::{
    choose_initial_save, clamp_to_space, parse_save, serialize_save, Pos, WorldBoxState, SAVE_KEY,
};
use crate::wb_sound::{
    bgm_scene_for, footstep_material_for, play_wb_se, play_wb_step, set_wb_bgm_scene,
    set_wb_bgm_tension, tension_for, unlock_wb_audio, WbSeName, WbSeOptions,
};
use crate::wb_stamina::{
    can_dash, create_stamina, create_tap_tracker, is_stick_dash as stick_dash, register_key_tap,
    rescue_stamina, stamina_gauge_visible, step_stamina, StaminaState, StaminaUse, TapTracker,
    STAMINA_MAX,
};
use crate::wb_tiles::{
    crop_stage, effective_tile, is_override_active, merge_window, override_block_solid,
    parse_override, terrain_hp_fraction, tile_key, TileOverride,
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

/// プロフィールの必要分（原本 PlayerProfile の抜粋）。
#[derive(Default, Clone)]
struct ProfileState {
    tent_tier: i32,
    items: HashMap<String, i64>,
    role: Option<String>,
    respawn: Option<Pos>,
}

/// 期間イベント（GET /api/worldbox/events）。
#[derive(Clone)]
struct EventView {
    name: String,
    kind: String,
    days_left: i64,
}

/// インスタンスのサーバー状態（GET /api/worldbox/instances）。
#[derive(Default, Clone)]
struct InstanceState {
    cave_veins: HashMap<String, f64>,
    cave_chest: f64,
    ruins_chests: HashMap<String, bool>,
    ruins_traps: HashMap<String, bool>,
    ruins_doors: HashMap<String, bool>,
    dungeon_chests: HashSet<String>,
    dungeon_doors: HashMap<String, bool>,
    dungeon_floor_boss_dead: HashMap<String, bool>,
    dungeon_gate_floor2: bool,
    dungeon_gate_boss: bool,
    /// 開いている扉のタイル（固体判定から外す）。
    open_door_tiles: HashSet<(i32, i32)>,
}

/// 遷移の頂点で適用する移動（原本 beginTransition の中身）。
#[derive(Clone)]
enum PendingPlace {
    /// 空間ごと切り替える（doWarp / doFloorWarp / warpToInstance /
    /// teleport / respawn）。world_return の保存は予約側でなく適用時に行う
    /// ため、適用直前の空間・位置で判定できるよう種類を持たせる。
    Warp {
        space: String,
        x: f64,
        y: f64,
        save_world_return: bool,
    },
    /// 同一空間内の placePlayer（ロビーの擬似階段）。
    Place { x: f64, y: f64 },
}

/// 非同期アクション（step_frame の借用の外で実行する）。
enum Action {
    ExpandTent,
    Travel,
    OpenRail,
    RideRail {
        x: i64,
        y: i64,
    },
    TeleportPorter,
    TeleportHome,
    PostInstance {
        action: &'static str,
        extra: Vec<(&'static str, Value)>,
    },
    PartyEnter {
        ex: i64,
        ey: i64,
    },
    SetBed {
        x: i64,
        y: i64,
    },
    Plaza {
        kind: &'static str,
    },
    RefreshInstance,
}

/// モブの見た目ランタイム（原本の mobRenders 相当）。
/// 配置と HP/死亡は決定的配置＋サーバー状態が正で、ここは動きの表現だけを持つ。
struct MobRuntime {
    placed: PlacedMob,
    /// 現在位置（タイル座標、中心基準）。
    wx: f64,
    wy: f64,
    behavior: MobBehaviorState,
    phase: f64,
    face: i32,
    /// 直近フレームの移動速度（タイル/秒、姿勢判定用）。
    last_speed: f64,
    /// 被弾後などの逃走期限（epoch ms）。
    flee_until: f64,
    /// 中立の挑発期限（epoch ms）。
    provoked_until: f64,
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
    spawn: Pos,
    last_saved_x: f64,
    last_saved_y: f64,
    last_saved_at: f64,
    last_online_save_at: f64,
    online_save_pending: bool,
    // 空間（バッチCG）
    space: String,
    interiors: HashMap<String, InteriorData>,
    tent_built_tier: i32,
    cave: Option<CaveData>,
    ruins: Option<RuinsData>,
    dungeon: Option<DungeonData>,
    instance_state: InstanceState,
    last_tile_key: String,
    bed_key: String,
    force_hb: bool,
    force_save: bool,
    // 遷移（フェード）
    trans_start: f64,
    trans_enter: bool,
    trans_swapped: bool,
    trans_pending: Option<PendingPlace>,
    // プロフィール・国・イベント
    profile: Option<ProfileState>,
    nations: NationsState,
    events: Vec<EventView>,
    last_events_at: f64,
    last_nations_at: f64,
    // タイル上書き
    overrides: HashMap<String, TileOverride>,
    blocked: HashSet<String>,
    tiles_center: Option<(i64, i64)>,
    last_tiles_check: f64,
    pops: RefCell<HashMap<String, f64>>,
    // パーティクル
    fx: FxSystem,
    last_ambient_at: f64,
    last_phase_kind: &'static str,
    // 非同期アクションとメッセージ
    action: Option<Action>,
    tile_msg: Option<(String, f64, bool)>,
    tile_msg_shown: f64,
    // パネル・メニュー
    menu_open: bool,
    menu_dirty: bool,
    rail_open: bool,
    rail_stops: Vec<(i64, i64, bool)>,
    rail_connected: bool,
    rail_msg: String,
    rail_sig: String,
    mapview_open: bool,
    last_bigmap_at: f64,
    porter: Option<Pos>,
    last_porter_at: f64,
    open_panels: HashSet<&'static str>,
    bgm_on: bool,
    se_on: bool,
    report_open: bool,
    // ステーションチップ
    station: Option<String>,
    station_genre: Option<String>,
    station_arcade: Option<String>,
    plaza_msg: String,
    // 描画リソース
    avatar: HtmlImageElement,
    tile_imgs: HashMap<i64, HtmlImageElement>,
    lobby_imgs: HashMap<String, HtmlImageElement>,
    item_imgs: HashMap<String, HtmlImageElement>,
    farm_imgs: HashMap<String, HtmlImageElement>,
    dark: RefCell<Option<HtmlCanvasElement>>,
    // HUD
    show_map: bool,
    last_minimap_at: f64,
    last_status_at: f64,
    others_count: usize,
    // プロフィール / インベントリ（バッチCH）
    player_profile: Option<PlayerProfile>,
    sel_slot: usize,
    last_slot_tap: Option<(usize, f64)>,
    held_slot: Option<(String, usize)>,
    storage_open: bool,
    // チャット（バッチCH）
    chat_channel: ChatChannel,
    chat_msgs: Vec<ChatMessage>,
    last_chat_poll_at: f64,
    last_chat_sent_at: f64,
    // パーティ（バッチCH）
    party: PartyResponse,
    last_party_poll_at: f64,
    // モブ（バッチCH）
    mob_states: HashMap<String, MobState>,
    mobs: HashMap<String, MobRuntime>,
    mob_cache_key: String,
    last_mob_fetch_at: f64,
    mob_imgs: HashMap<String, HtmlImageElement>,
    last_contact_at: f64,
    // 音響（バッチCH）
    step_acc: f64,
    last_bgm_at: f64,
    last_vitals_at: f64,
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
        // 室内スプライトとアイテムアイコン（原本 textures.ts の先読みに相当）。
        let mut lobby_imgs = HashMap::new();
        for name in crate::wb_lobby_data::LOBBY_SPRITE_NAMES {
            let img = HtmlImageElement::new().expect("img");
            img.set_src(&format!("/img/worldbox/lobby/{name}.png"));
            lobby_imgs.insert(name.to_string(), img);
        }
        let mut item_imgs = HashMap::new();
        for def in crate::wb_items::ITEMS {
            if let Some(icon) = def.icon() {
                let img = HtmlImageElement::new().expect("img");
                img.set_src(&icon);
                item_imgs.insert(def.id.to_string(), img);
            }
        }
        // 畑スプライト（FARM_SPRITE_SRC: crop{n} → crop_stage{n}.png）。
        let mut farm_imgs = HashMap::new();
        for (key, file) in [
            ("farmland", "farmland"),
            ("stump", "stump"),
            ("crop0", "crop_stage0"),
            ("crop1", "crop_stage1"),
            ("crop2", "crop_stage2"),
        ] {
            let img = HtmlImageElement::new().expect("img");
            img.set_src(&format!("/img/worldbox/farm/{file}.png"));
            farm_imgs.insert(key.to_string(), img);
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
            spawn: Pos { x: 0.5, y: 0.5 },
            last_saved_x: 0.5,
            last_saved_y: 0.5,
            last_saved_at: 0.0,
            last_online_save_at: 0.0,
            online_save_pending: false,
            space: "world".to_string(),
            interiors: HashMap::new(),
            tent_built_tier: -1,
            cave: None,
            ruins: None,
            dungeon: None,
            instance_state: InstanceState::default(),
            last_tile_key: String::new(),
            bed_key: String::new(),
            force_hb: false,
            force_save: false,
            trans_start: -1.0,
            trans_enter: true,
            trans_swapped: false,
            trans_pending: None,
            profile: None,
            nations: NationsState::default(),
            events: Vec::new(),
            last_events_at: 0.0,
            last_nations_at: 0.0,
            overrides: HashMap::new(),
            blocked: HashSet::new(),
            tiles_center: None,
            last_tiles_check: 0.0,
            pops: RefCell::new(HashMap::new()),
            fx: create_fx_system(1),
            last_ambient_at: 0.0,
            last_phase_kind: "",
            action: None,
            tile_msg: None,
            tile_msg_shown: -1.0,
            menu_open: false,
            menu_dirty: true,
            rail_open: false,
            rail_stops: Vec::new(),
            rail_connected: false,
            rail_msg: String::new(),
            rail_sig: String::new(),
            mapview_open: false,
            last_bigmap_at: 0.0,
            porter: None,
            last_porter_at: 0.0,
            open_panels: HashSet::new(),
            bgm_on: true,
            se_on: true,
            report_open: false,
            station: None,
            station_genre: None,
            station_arcade: None,
            plaza_msg: String::new(),
            avatar,
            tile_imgs,
            lobby_imgs,
            item_imgs,
            farm_imgs,
            dark: RefCell::new(None),
            show_map: true,
            last_minimap_at: 0.0,
            last_status_at: 0.0,
            others_count: 0,
            player_profile: None,
            sel_slot: 0,
            last_slot_tap: None,
            held_slot: None,
            storage_open: false,
            chat_channel: ChatChannel::Proximity,
            chat_msgs: Vec::new(),
            last_chat_poll_at: -1.0e9,
            last_chat_sent_at: 0.0,
            party: PartyResponse::default(),
            last_party_poll_at: -1.0e9,
            mob_states: HashMap::new(),
            mobs: HashMap::new(),
            mob_cache_key: String::new(),
            last_mob_fetch_at: -1.0e9,
            mob_imgs: HashMap::new(),
            last_contact_at: 0.0,
            step_acc: 0.0,
            last_bgm_at: 0.0,
            last_vitals_at: -1.0e9,
            last_frame_ms: 0.0,
        }
    }

    fn presence_now(&self) -> f64 {
        js_sys::Date::now() + self.clock_offset_ms
    }

    /// 現在の空間の座標範囲（プレゼンス予測のクランプ用）。
    fn space_bounds(&self) -> CoordBounds {
        if self.space == "world" {
            return world_bounds();
        }
        if let Some(data) = self.peek_interior() {
            return CoordBounds {
                min_x: 0.0,
                max_x: data.width as f64,
                min_y: 0.0,
                max_y: data.height as f64,
            };
        }
        world_bounds()
    }

    /// 現在の空間の室内データ（構築済みのものだけを見る）。
    fn peek_interior(&self) -> Option<&InteriorData> {
        match self.space.as_str() {
            "lobby" | "lobby2" | "lobby3" | "tent" => self.interiors.get(&self.space),
            _ => match parse_instance_space(&self.space).map(|p| p.kind) {
                Some("cave") => self.cave.as_ref().map(|c| &c.data),
                Some("ruins") => self.ruins.as_ref().map(|r| &r.data),
                Some("dungeon") => self.dungeon.as_ref().map(|d| &d.data),
                _ => None,
            },
        }
    }

    /// 現在の空間のデータを必要なら構築する（移動・描画の前に呼ぶ）。
    fn ensure_space_data(&mut self) {
        match self.space.as_str() {
            "lobby" => {
                self.interiors
                    .entry("lobby".into())
                    .or_insert_with(build_lobby);
            }
            "lobby2" => {
                self.interiors
                    .entry("lobby2".into())
                    .or_insert_with(build_lobby2);
            }
            "lobby3" => {
                self.interiors
                    .entry("lobby3".into())
                    .or_insert_with(build_lobby3);
            }
            "tent" => {
                let tier = self.profile.as_ref().map(|p| p.tent_tier).unwrap_or(0);
                if self.tent_built_tier != tier || !self.interiors.contains_key("tent") {
                    self.interiors.insert("tent".into(), build_tent(tier));
                    self.tent_built_tier = tier;
                }
            }
            _ => {
                if let Some(parsed) = parse_instance_space(&self.space) {
                    match parsed.kind {
                        "cave" if self.cave.is_none() => {
                            self.cave = Some(build_cave_layer(
                                MAP_SEED,
                                parsed.entrance_x,
                                parsed.entrance_y,
                                parsed.layer,
                            ));
                        }
                        "ruins" if self.ruins.is_none() => {
                            self.ruins =
                                Some(build_ruins(MAP_SEED, parsed.entrance_x, parsed.entrance_y));
                        }
                        "dungeon" if self.dungeon.is_none() => {
                            self.dungeon = Some(build_dungeon_floor(
                                MAP_SEED,
                                parsed.entrance_x,
                                parsed.entrance_y,
                                parsed.layer,
                            ));
                        }
                        _ => {}
                    }
                }
            }
        }
    }

    /// 現在の空間でのタイル固体判定（移動用）。
    fn solid_at(&self, tx: i64, ty: i64) -> bool {
        if self.space == "world" {
            let now = js_sys::Date::now();
            let eff = effective_tile(&self.overrides, tx, ty, now);
            if eff != T_WATER && is_solid_map_tile(eff) {
                return true;
            }
            // 泳ぎ可否は呼び出し側（水は固体にしない。水中では別途扱う）。
            return self.blocked.contains(&tile_key(tx, ty));
        }
        let Some(data) = self.peek_interior() else {
            return true;
        };
        if !data.is_solid_at(tx as i32, ty as i32) {
            return false;
        }
        // 開いた扉は通れる。
        !self
            .instance_state
            .open_door_tiles
            .contains(&(tx as i32, ty as i32))
    }

    /// 足元が水か（ワールドのみ。実効タイルで判定）。
    fn is_water_here(&self, x: f64, y: f64) -> bool {
        if self.space != "world" {
            return false;
        }
        effective_tile(
            &self.overrides,
            x.floor() as i64,
            y.floor() as i64,
            js_sys::Date::now(),
        ) == T_WATER
    }

    /// 現在の空間で立てる場所を探す（placePlayer の救済）。
    fn find_free(&self, x: f64, y: f64) -> (f64, f64) {
        find_free_near_with(x, y, &|tx, ty| self.solid_at(tx, ty))
    }

    /// tileMsg を出す（deny=true で拒否の揺れ）。
    fn set_tile_msg(&mut self, text: &str, deny: bool) {
        self.tile_msg = Some((text.to_string(), perf_now(), deny));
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
    wire_hud(&root, &game);
    spawn_local(boot(root, gate_el, stage_wrap, canvas, game, avatar));
}

/// メニュー開閉・全画面・設定・パネル（HUD の DOM 配線）。
fn wire_chrome(root: &web_sys::Element, game: &Rc<RefCell<Game>>) {
    let Some(menu_btn) = query(root, "[data-wb-menu-btn]") else {
        return;
    };
    {
        let game = game.clone();
        let btn_in = menu_btn.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let mut g = game.borrow_mut();
            g.menu_open = !g.menu_open;
            let open = g.menu_open;
            if open {
                g.menu_dirty = true;
            }
            drop(g);
            btn_in
                .set_attribute("aria-expanded", if open { "true" } else { "false" })
                .ok();
        }) as Box<dyn FnMut(_)>);
        menu_btn
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // 設定サブメニュー（開閉のみ。BGM/効果音の実再生は音響バッチ）。
    if let (Some(settings_btn), Some(sub)) = (
        query(root, "[data-wb-menu-settings]"),
        query(root, "[data-wb-menu-settings-sub]"),
    ) {
        let open = Rc::new(RefCell::new(false));
        let btn_in = settings_btn.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let next = !*open.borrow();
            *open.borrow_mut() = next;
            set_display(&sub, if next { "grid" } else { "none" });
            btn_in
                .set_attribute("aria-expanded", if next { "true" } else { "false" })
                .ok();
        }) as Box<dyn FnMut(_)>);
        settings_btn
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-set-bgm]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let mut g = game.borrow_mut();
            g.bgm_on = !g.bgm_on;
            g.menu_dirty = true;
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-set-se]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let mut g = game.borrow_mut();
            g.se_on = !g.se_on;
            g.menu_dirty = true;
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-set-report]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let mut g = game.borrow_mut();
            // 通報フォーム本体は次バッチ。開閉状態とメニューを閉じる所作だけ。
            g.report_open = true;
            g.menu_open = false;
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // ステーションチップのボタン（パネル開閉 or 噴水/休憩）。
    if let Some(btn) = query(root, "[data-wb-station-btn]") {
        let game = game.clone();
        let btn2 = btn.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let Some(action) = btn2.get_attribute("data-wb-station-action") else {
                return;
            };
            let mut g = game.borrow_mut();
            if let Some(name) = action.strip_prefix("panel:") {
                // name は DOM 属性由来のため、既知のパネル名だけを受ける。
                let known: &[&'static str] = &[
                    "board",
                    "casino",
                    "arcade",
                    "guild",
                    "economy",
                    "arena",
                    "telescope",
                    "piano",
                    "race",
                    "shrine",
                    "jukebox",
                    "shooting",
                    "vault_puzzle",
                    "stamp",
                    "archive",
                ];
                if let Some(found) = known.iter().find(|k| **k == name) {
                    toggle_panel(&mut g, found);
                }
            } else if let Some(kind) = action.strip_prefix("plaza:") {
                let kind: &'static str = if kind == "fountain" {
                    "fountain"
                } else {
                    "rest"
                };
                g.action = Some(Action::Plaza { kind });
            }
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // 鉄道パネル（閉じる・行き先ボタンはコンテナへの委譲で受ける）。
    if let Some(btn) = query(root, "[data-wb-rail-close]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            game.borrow_mut().rail_open = false;
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(list_el) = query(root, "[data-wb-rail-stops]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |e: web_sys::Event| {
            let Some(target) = e.target() else { return };
            let Ok(el) = target.dyn_into::<web_sys::Element>() else {
                return;
            };
            let Some(spec) = el.get_attribute("data-wb-rail-stop") else {
                return;
            };
            let mut parts = spec.split(',');
            let (Some(x), Some(y)) = (
                parts.next().and_then(|s| s.parse::<i64>().ok()),
                parts.next().and_then(|s| s.parse::<i64>().ok()),
            ) else {
                return;
            };
            game.borrow_mut().action = Some(Action::RideRail { x, y });
        }) as Box<dyn FnMut(_)>);
        list_el
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // 全体マップパネル（閉じる・ポーター・自宅・キャンバスのクリック）。
    if let Some(btn) = query(root, "[data-wb-mapview-close]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let mut g = game.borrow_mut();
            g.mapview_open = false;
            g.menu_dirty = true;
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-mapview-porter]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            game.borrow_mut().action = Some(Action::TeleportPorter);
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-mapview-home]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            game.borrow_mut().action = Some(Action::TeleportHome);
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(canvas_el) = query(root, "[data-wb-mapview-canvas]") {
        let game = game.clone();
        let canvas2 = canvas_el.clone();
        let cb = Closure::wrap(Box::new(move |e: web_sys::MouseEvent| {
            let rect = canvas2.get_bounding_client_rect();
            if rect.width() < 1.0 {
                return;
            }
            let scale = 512.0 / rect.width();
            let px = e.offset_x() as f64 * scale;
            let py = e.offset_y() as f64 * scale;
            let mut g = game.borrow_mut();
            let cx = g.x.floor() as i64;
            let cy = g.y.floor() as i64;
            let tx = cx - 128 + (px / 2.0).floor() as i64;
            let ty = cy - 128 + (py / 2.0).floor() as i64;
            let near = |p: &Pos| {
                (p.x.floor() as i64 - tx).abs() <= 3 && (p.y.floor() as i64 - ty).abs() <= 3
            };
            if let Some(p) = &g.porter {
                if near(p) {
                    g.action = Some(Action::TeleportPorter);
                    return;
                }
            }
            if let Some(home) = g.profile.as_ref().and_then(|p| p.respawn) {
                if near(&home) {
                    g.action = Some(Action::TeleportHome);
                }
            }
        }) as Box<dyn FnMut(_)>);
        canvas_el
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(fs_btn) = query(root, "[data-wb-fs-btn]") {
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let doc = document();
            if doc.fullscreen_element().is_some() {
                doc.exit_fullscreen();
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
    // 季節・天気のフッターは rebuild_menu が担う（メニューを開くたびに更新）。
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
            // 保存されていた空間そのものから再開する（バッチCG）。
            g.space = state.space.clone();
            g.spawn = if state.space == "world" {
                Pos {
                    x: state.x,
                    y: state.y,
                }
            } else {
                state.world_return.unwrap_or(Pos { x: 0.5, y: 0.5 })
            };
            g.ensure_space_data();
            let (fx, fy) = g.find_free(state.x, state.y);
            g.x = fx;
            g.y = fy;
            g.cam_x = fx;
            g.cam_y = fy;
            if g.space == "world" && !g.is_water_here(fx, fy) {
                g.last_land = Pos { x: fx, y: fy };
            }
            g.last_tile_key = format!("{}:{},{}", g.space, fx.floor() as i64, fy.floor() as i64);
        }
        g.last_saved_x = g.x;
        g.last_saved_y = g.y;
        g.last_saved_at = perf_now();
        g.last_frame_ms = perf_now();
        // 初回入場はフェードインのみ（enter）。
        g.trans_start = perf_now();
        g.trans_enter = true;
        g.trans_swapped = true;
        if parse_instance_space(&g.space).is_some() {
            g.action = Some(Action::RefreshInstance);
        }
    }
    if choice.push_local_to_online {
        save_now(&game, true).await;
    }
    // プロフィール読込（原本 refreshInv: GET /api/worldbox/profile が正）。
    if let Some((200, v)) = fetch_json("/api/worldbox/profile").await {
        if let Some(pv) = v.get("profile") {
            game.borrow_mut().player_profile = Some(parse_profile(pv));
        }
    }
    // プロフィール・国・イベントの初回取得。
    refresh_profile(&game).await;
    refresh_nations(&game).await;
    refresh_events(&game).await;
    {
        let mut g = game.borrow_mut();
        let now = perf_now();
        g.last_nations_at = now;
        g.last_events_at = now;
        // テントで再開した場合、実ティアで空間を作り直して位置を丸める。
        if g.space == "tent" {
            g.ensure_space_data();
            let clamped = clamp_to_space("tent", g.x, g.y);
            let (fx, fy) = g.find_free(clamped.x, clamped.y);
            g.x = fx;
            g.y = fy;
            g.cam_x = fx;
            g.cam_y = fy;
        }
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
        .unwrap_or_else(js_sys::Date::now)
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
            unlock_wb_audio();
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
            unlock_wb_audio();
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
            } else {
                // スティック外のタップはタイル行為（モブ攻撃）。
                // 画面座標 → ワールドタイルへ変換して attack_at に渡す。
                let (tx, ty) = {
                    let g = game.borrow();
                    (
                        (g.cam_x + (px - rect.width() / 2.0) / TILE).floor() as i64,
                        (g.cam_y + (py - rect.height() / 2.0) / TILE).floor() as i64,
                    )
                };
                attack_at(&game, tx, ty);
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
                    space: g.space.clone(),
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
            space: g.space.clone(),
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
            "face": g.face, "space": g.space, "party": "",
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
    let space = game.borrow().space.clone();
    let game = game.clone();
    spawn_local(async move {
        let before = js_sys::Date::now();
        let url = format!(
            "/api/worldbox/presence?space={}",
            js_sys::encode_uri_component(&space)
        );
        let Some((200, v)) = fetch_json(&url).await else {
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
        if g.space != space {
            // 空間が切り替わっていたら、この結果は捨てる。
            return;
        }
        // 時計ずれ補正は平滑化して取り込む（原本: 0.3）。
        g.clock_offset_ms += (estimate - g.clock_offset_ms) * 0.3;
        let now = g.presence_now();
        let bounds = g.space_bounds();
        let visible = select_visible_players(&entries, None, now, Some(&space));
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

/// HUD の DOM 参照（シェル側の data-wb-* 要素群、バッチCH）。
struct HudEls {
    vitals: Option<web_sys::Element>,
    hp_bar: Option<web_sys::Element>,
    hp_num: Option<web_sys::Element>,
    hunger_bar: Option<web_sys::Element>,
    hunger_num: Option<web_sys::Element>,
    vital_extra: Option<web_sys::Element>,
    hotbar: Option<web_sys::Element>,
    slots: Vec<web_sys::Element>,
    chat: Option<web_sys::Element>,
    chat_msgs: Option<web_sys::Element>,
    party_invite: Option<web_sys::Element>,
    party_invite_text: Option<web_sys::Element>,
}

fn collect_hud(root: &web_sys::Element) -> HudEls {
    HudEls {
        vitals: query(root, "[data-wb-vitals]"),
        hp_bar: query(root, "[data-wb-hp-bar]"),
        hp_num: query(root, "[data-wb-hp-num]"),
        hunger_bar: query(root, "[data-wb-hunger-bar]"),
        hunger_num: query(root, "[data-wb-hunger-num]"),
        vital_extra: query(root, "[data-wb-vital-extra]"),
        hotbar: query(root, "[data-wb-hotbar]"),
        slots: crate::util::query_all(root, "[data-wb-slot]"),
        chat: query(root, "[data-wb-chat]"),
        chat_msgs: query(root, "[data-wb-chat-msgs]"),
        party_invite: query(root, "[data-wb-party-invite]"),
        party_invite_text: query(root, "[data-wb-party-invite-text]"),
    }
}
/// プロフィール JSON → ProfileState（CG 側の軽量プロフィール）。
fn parse_profile_state(raw: &Value) -> Option<ProfileState> {
    let p = raw.get("profile")?;
    let mut items = HashMap::new();
    if let Some(map) = p.get("items").and_then(|v| v.as_object()) {
        for (k, v) in map {
            if let Some(n) = v.as_i64() {
                items.insert(k.clone(), n);
            }
        }
    }
    let respawn = p.get("respawn").and_then(|r| {
        let x = r.get("x")?.as_f64()?;
        let y = r.get("y")?.as_f64()?;
        Some(Pos { x, y })
    });
    Some(ProfileState {
        tent_tier: tent_tier_of(p.get("tentTier").and_then(|v| v.as_i64()).unwrap_or(0)),
        items,
        role: p
            .get("role")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        respawn,
    })
}

/// プロフィールを取り直す（テントのティア・所持品・役職・リスポーン）。
async fn refresh_profile(game: &Rc<RefCell<Game>>) {
    if let Some((200, v)) = fetch_json("/api/worldbox/profile").await {
        if let Some(profile) = parse_profile_state(&v) {
            let mut g = game.borrow_mut();
            let old_tier = g.profile.as_ref().map(|p| p.tent_tier);
            g.profile = Some(profile);
            if g.space == "tent" && old_tier != g.profile.as_ref().map(|p| p.tent_tier) {
                // ティアが変わったら空間を作り直す。
                g.tent_built_tier = -1;
                g.ensure_space_data();
            }
            g.menu_dirty = true;
        }
    }
}

/// 国データを取り直す（首都マーカー・国色・旅の可否）。
async fn refresh_nations(game: &Rc<RefCell<Game>>) {
    if let Some((200, v)) = fetch_json("/api/worldbox/nations").await {
        let mut g = game.borrow_mut();
        g.nations = parse_nations(&v);
        g.last_nations_at = perf_now();
        g.menu_dirty = true;
    }
}

/// 期間イベントを取り直す（メニューのイベント欄とダンジョン導線）。
async fn refresh_events(game: &Rc<RefCell<Game>>) {
    if let Some((200, v)) = fetch_json("/api/worldbox/events").await {
        if let Some(list) = v.get("events").and_then(|e| e.as_array()) {
            let mut g = game.borrow_mut();
            g.events = list
                .iter()
                .map(|e| EventView {
                    name: e
                        .get("name")
                        .and_then(|n| n.as_str())
                        .unwrap_or("")
                        .to_string(),
                    kind: e
                        .get("kind")
                        .and_then(|n| n.as_str())
                        .unwrap_or("")
                        .to_string(),
                    days_left: e.get("daysLeft").and_then(|n| n.as_i64()).unwrap_or(0),
                })
                .collect();
            g.last_events_at = perf_now();
            g.menu_dirty = true;
        }
    }
}

/// タイル上書きの窓取得（128×128）と固体集合の再構築。
async fn refresh_tiles(game: &Rc<RefCell<Game>>) {
    let (px, py) = {
        let g = game.borrow();
        if g.space != "world" {
            return;
        }
        (g.x.floor() as i64, g.y.floor() as i64)
    };
    let (x0, y0) = (px - 64, py - 64);
    let (x1, y1) = (x0 + 127, y0 + 127);
    let url = format!("/api/worldbox/tiles?x0={x0}&y0={y0}&x1={x1}&y1={y1}");
    let Some((200, v)) = fetch_json(&url).await else {
        return;
    };
    let mut incoming = HashMap::new();
    if let Some(map) = v.get("overrides").and_then(|o| o.as_object()) {
        for (k, raw) in map {
            incoming.insert(k.clone(), parse_override(raw));
        }
    }
    let mut g = game.borrow_mut();
    merge_window(&mut g.overrides, x0, y0, x1, y1, &incoming);
    g.tiles_center = Some((px, py));
    g.last_tiles_check = perf_now();
    sync_blocked(&mut g);
}

/// 設置ブロック＋地表オブジェクトの固体集合を作り直す（syncBlockBlocked）。
fn sync_blocked(g: &mut Game) {
    let now = js_sys::Date::now();
    let mut next: HashSet<String> = HashSet::new();
    for (key, ov) in &g.overrides {
        if ov.block.is_none() || !is_override_active(Some(ov), now) {
            continue;
        }
        if override_block_solid(ov) {
            next.insert(key.clone());
        }
    }
    let (cx, cy) = g
        .tiles_center
        .unwrap_or_else(|| (g.x.floor() as i64, g.y.floor() as i64));
    for key in surface_solid_tiles(cx - 64, cy - 64, cx + 64, cy + 64) {
        next.insert(key);
    }
    g.blocked = next;
}

/// インスタンスのサーバー状態を取り直す（扉・宝箱・鉱脈・罠・ゲート）。
async fn refresh_instance_state(game: &Rc<RefCell<Game>>) {
    let space = game.borrow().space.clone();
    if parse_instance_space(&space).is_none() {
        return;
    }
    let url = format!(
        "/api/worldbox/instances?space={}",
        js_sys::encode_uri_component(&space)
    );
    let Some((200, v)) = fetch_json(&url).await else {
        return;
    };
    let mut g = game.borrow_mut();
    if g.space != space {
        return;
    }
    let mut st = InstanceState::default();
    if let Some(map) = v.get("veins").and_then(|x| x.as_object()) {
        for (k, val) in map {
            if let Some(n) = val.as_f64() {
                st.cave_veins.insert(k.clone(), n);
            }
        }
    }
    st.cave_chest = v.get("chest").and_then(|x| x.as_f64()).unwrap_or(0.0);
    let bool_map = |key: &str| -> HashMap<String, bool> {
        let mut out = HashMap::new();
        if let Some(map) = v.get(key).and_then(|x| x.as_object()) {
            for (k, val) in map {
                out.insert(k.clone(), val.as_bool().unwrap_or(false));
            }
        }
        out
    };
    st.ruins_chests = bool_map("chests");
    st.ruins_traps = bool_map("traps");
    st.ruins_doors = bool_map("doors");
    st.dungeon_doors = st.ruins_doors.clone();
    if let Some(map) = v.get("chests").and_then(|x| x.as_object()) {
        for k in map.keys() {
            st.dungeon_chests.insert(k.clone());
        }
    }
    if let Some(map) = v.get("floorBossDead").and_then(|x| x.as_object()) {
        for (k, val) in map {
            st.dungeon_floor_boss_dead
                .insert(k.clone(), val.as_bool().unwrap_or(false));
        }
    }
    st.dungeon_gate_floor2 = v
        .get("gateFloor2")
        .and_then(|x| x.as_bool())
        .unwrap_or(false);
    st.dungeon_gate_boss = v.get("gateBoss").and_then(|x| x.as_bool()).unwrap_or(false);
    // 開いた扉のタイル集合（ruins / dungeon 共通: doors の idx が true）。
    let doors_open = match parse_instance_space(&space).map(|p| p.kind) {
        Some("ruins") => g
            .ruins
            .as_ref()
            .map(|r| {
                r.doors
                    .iter()
                    .filter(|(idx, _, _)| st.ruins_doors.get(&idx.to_string()) == Some(&true))
                    .map(|(_, x, y)| (*x, *y))
                    .collect::<HashSet<(i32, i32)>>()
            })
            .unwrap_or_default(),
        Some("dungeon") => g
            .dungeon
            .as_ref()
            .map(|d| {
                d.doors
                    .iter()
                    .filter(|(idx, _, _)| st.dungeon_doors.get(&idx.to_string()) == Some(&true))
                    .map(|(_, x, y)| (*x, *y))
                    .collect::<HashSet<(i32, i32)>>()
            })
            .unwrap_or_default(),
        _ => HashSet::new(),
    };
    st.open_door_tiles = doors_open;
    g.instance_state = st;
}

/// エラーコード → tileMsg の文面（原本のラベル表の抜粋）。
fn tile_error_label(error: &str) -> Option<&'static str> {
    match error {
        "insufficient_balance" => Some("コインが足りない"),
        "leader_not_entered" => Some("リーダーの入場待ち"),
        "no_porter" => Some("ポーターなし"),
        "not_in_union" => Some("ユニオン未所属"),
        "no_home" => Some("ベッド未設定"),
        "combat_cooldown" => Some("被弾直後は不可"),
        "warp_cooldown" => Some("まだ使えない"),
        "not_in_world" => Some("ワールドでのみ可"),
        "not_on_rail" => Some("線路の上にいない"),
        "not_connected" => Some("つながっていない"),
        _ => None,
    }
}

/// 非同期アクションの実行（step_frame から借用の外で呼ばれる）。
fn run_action(game: &Rc<RefCell<Game>>, action: Action) {
    let game = game.clone();
    spawn_local(async move {
        match action {
            Action::RefreshInstance => refresh_instance_state(&game).await,
            Action::ExpandTent => {
                let resp = fetch_send(
                    "POST",
                    "/api/worldbox/profile",
                    Some(json!({ "action": "expand_tent" })),
                    false,
                )
                .await;
                match resp {
                    Some((200, v)) => {
                        if let Some(profile) = parse_profile_state(&v) {
                            let mut g = game.borrow_mut();
                            g.profile = Some(profile);
                            g.tent_built_tier = -1;
                            g.ensure_space_data();
                            g.set_tile_msg("テントが広くなった", false);
                            g.menu_dirty = true;
                        }
                    }
                    Some((_, v)) => {
                        let err = v.get("error").and_then(|e| e.as_str()).unwrap_or("");
                        let msg = if err == "insufficient_balance" {
                            "コインが足りない"
                        } else {
                            "拡張できない"
                        };
                        game.borrow_mut().set_tile_msg(msg, true);
                    }
                    None => game.borrow_mut().set_tile_msg("拡張できない", true),
                }
            }
            Action::Travel => {
                let resp = fetch_send(
                    "POST",
                    "/api/worldbox/nations",
                    Some(json!({ "action": "travel" })),
                    false,
                )
                .await;
                match resp {
                    Some((200, v)) => {
                        if let (Some(x), Some(y)) = (
                            v.get("x").and_then(|n| n.as_f64()),
                            v.get("y").and_then(|n| n.as_f64()),
                        ) {
                            let mut g = game.borrow_mut();
                            teleport_action(&mut g, x, y);
                        }
                    }
                    Some((_, v)) => {
                        let err = v.get("error").and_then(|e| e.as_str()).unwrap_or("");
                        let msg = match err {
                            "already_in_nation" => "既に国に所属しています",
                            "nation_not_found" => "国が見つからない",
                            "nation_private" => "非公開の国です",
                            "not_in_nation" => "国に所属していません",
                            "no_free_tile" => "空き地がありません",
                            _ => "移動できない",
                        };
                        game.borrow_mut().set_tile_msg(msg, true);
                    }
                    None => game.borrow_mut().set_tile_msg("移動できない", true),
                }
            }
            Action::OpenRail => match fetch_json("/api/worldbox/rails").await {
                Some((200, v)) => {
                    let mut g = game.borrow_mut();
                    let on_rail = v.get("onRail").and_then(|b| b.as_bool()).unwrap_or(false);
                    g.rail_connected = v
                        .get("capitalConnected")
                        .and_then(|b| b.as_bool())
                        .unwrap_or(false);
                    g.rail_stops = v
                        .get("stops")
                        .and_then(|s| s.as_array())
                        .map(|list| {
                            list.iter()
                                .filter_map(|s| {
                                    Some((
                                        s.get("x")?.as_i64()?,
                                        s.get("y")?.as_i64()?,
                                        s.get("capital").and_then(|b| b.as_bool()).unwrap_or(false),
                                    ))
                                })
                                .collect()
                        })
                        .unwrap_or_default();
                    g.rail_msg = if !on_rail {
                        "線路の上にいない".to_string()
                    } else if g.rail_stops.is_empty() {
                        "行き先なし".to_string()
                    } else {
                        String::new()
                    };
                    g.rail_open = true;
                }
                _ => {
                    let mut g = game.borrow_mut();
                    g.rail_msg = "線路の上にいない".to_string();
                    g.rail_stops = Vec::new();
                    g.rail_open = true;
                }
            },
            Action::RideRail { x, y } => {
                let resp = fetch_send(
                    "POST",
                    "/api/worldbox/rails",
                    Some(json!({ "action": "ride", "x": x, "y": y })),
                    false,
                )
                .await;
                match resp {
                    Some((200, v)) => {
                        if let (Some(nx), Some(ny)) = (
                            v.get("x").and_then(|n| n.as_f64()),
                            v.get("y").and_then(|n| n.as_f64()),
                        ) {
                            let mut g = game.borrow_mut();
                            g.rail_open = false;
                            teleport_action(&mut g, nx, ny);
                        }
                    }
                    Some((_, v)) => {
                        let err = v.get("error").and_then(|e| e.as_str()).unwrap_or("");
                        let msg = tile_error_label(err).unwrap_or("移動できない");
                        let mut g = game.borrow_mut();
                        g.rail_msg = msg.to_string();
                    }
                    None => {
                        game.borrow_mut().rail_msg = "移動できない".to_string();
                    }
                }
            }
            Action::TeleportPorter => {
                let resp = fetch_send(
                    "POST",
                    "/api/worldbox/warp",
                    Some(json!({ "action": "teleport" })),
                    false,
                )
                .await;
                handle_warp_response(&game, resp, "テレポートできない");
            }
            Action::TeleportHome => {
                let resp = fetch_send(
                    "POST",
                    "/api/worldbox/warp",
                    Some(json!({ "action": "home" })),
                    false,
                )
                .await;
                if let Some((200, v)) = &resp {
                    if let Some(profile) = parse_profile_state(v) {
                        game.borrow_mut().profile = Some(profile);
                    }
                }
                handle_warp_response(&game, resp, "帰還できない");
            }
            Action::PostInstance { action, extra } => {
                let (space, px, py) = {
                    let g = game.borrow();
                    (g.space.clone(), g.x, g.y)
                };
                let mut body = json!({
                    "action": action, "space": space, "px": px, "py": py,
                });
                for (k, val) in extra {
                    body[k] = val;
                }
                let resp = fetch_send("POST", "/api/worldbox/instances", Some(body), false).await;
                if let Some((_, v)) = resp {
                    if let Some(profile) = parse_profile_state(&v) {
                        game.borrow_mut().profile = Some(profile);
                    }
                    if let Some(tp) = v.get("teleport") {
                        if !tp.is_null() {
                            if let (Some(x), Some(y)) = (
                                tp.get("x").and_then(|n| n.as_f64()),
                                tp.get("y").and_then(|n| n.as_f64()),
                            ) {
                                let mut g = game.borrow_mut();
                                // instanceTeleport: 同一空間内の placePlayer を遷移で。
                                begin_transition(&mut g, PendingPlace::Place { x, y });
                            }
                        }
                    }
                    if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
                        if let Some(label) = tile_error_label(err) {
                            game.borrow_mut().set_tile_msg(label, true);
                        }
                    }
                }
                refresh_instance_state(&game).await;
            }
            Action::PartyEnter { ex, ey } => {
                let resp = fetch_send(
                    "POST",
                    "/api/worldbox/party",
                    Some(json!({ "action": "enter", "entrance": { "x": ex, "y": ey } })),
                    false,
                )
                .await;
                match resp {
                    Some((200, v)) if v.get("ok").and_then(|b| b.as_bool()).unwrap_or(false) => {
                        let space = v
                            .get("space")
                            .and_then(|s| s.as_str())
                            .map(|s| s.to_string())
                            .unwrap_or_else(|| make_instance_space("dungeon", ex, ey, 0));
                        let floor = build_dungeon_floor(MAP_SEED, ex, ey, 0);
                        let mut g = game.borrow_mut();
                        warp_to_instance(
                            &mut g,
                            space,
                            floor.portal.0 as f64 + 0.5,
                            floor.portal.1 as f64 + 0.5,
                        );
                    }
                    Some((_, v)) => {
                        let err = v.get("error").and_then(|e| e.as_str()).unwrap_or("");
                        let msg = if err == "leader_not_entered" {
                            "リーダーの入場待ち"
                        } else {
                            "入れない"
                        };
                        game.borrow_mut().set_tile_msg(msg, true);
                    }
                    None => game.borrow_mut().set_tile_msg("入れない", true),
                }
            }
            Action::SetBed { x, y } => {
                let resp = fetch_send(
                    "POST",
                    "/api/worldbox/vitals",
                    Some(json!({ "action": "set_bed", "x": x, "y": y })),
                    false,
                )
                .await;
                if let Some((_, v)) = resp {
                    if let Some(profile) = parse_profile_state(&v) {
                        game.borrow_mut().profile = Some(profile);
                    }
                }
            }
            Action::Plaza { kind } => {
                let resp = fetch_send(
                    "POST",
                    "/api/worldbox/plaza",
                    Some(json!({ "action": kind })),
                    false,
                )
                .await;
                let mut g = game.borrow_mut();
                match resp {
                    Some((200, v)) => {
                        if let Some(profile) = parse_profile_state(&v) {
                            g.profile = Some(profile);
                        }
                        g.plaza_msg = if kind == "fountain" {
                            match v.get("item").and_then(|i| i.as_str()) {
                                Some(item_id) => {
                                    let name =
                                        item_by_id(item_id).map(|d| d.name).unwrap_or(item_id);
                                    format!("スタミナが回復した。{name} を手に入れた")
                                }
                                None => "スタミナが回復した".to_string(),
                            }
                        } else {
                            "スタミナが回復した".to_string()
                        };
                    }
                    Some((_, v)) => {
                        let err = v.get("error").and_then(|e| e.as_str()).unwrap_or("");
                        g.plaza_msg = match err {
                            "insufficient_balance" => "コインが足りません".to_string(),
                            "rest_cooldown" => {
                                let sec =
                                    v.get("retryAfterSec").and_then(|n| n.as_i64()).unwrap_or(0);
                                format!("まだ休めません（あと {sec} 秒）")
                            }
                            "unauthorized" => "ログインが必要です".to_string(),
                            _ => "受け付けられませんでした".to_string(),
                        };
                    }
                    None => {
                        g.plaza_msg = "受け付けられませんでした".to_string();
                    }
                }
            }
        }
    });
}

/// ポーター/自宅ワープの応答処理（成功で teleport、失敗で tileMsg）。
fn handle_warp_response(
    game: &Rc<RefCell<Game>>,
    resp: Option<(u16, Value)>,
    fallback: &'static str,
) {
    match resp {
        Some((200, v)) => {
            if let (Some(x), Some(y)) = (
                v.get("x").and_then(|n| n.as_f64()),
                v.get("y").and_then(|n| n.as_f64()),
            ) {
                let mut g = game.borrow_mut();
                g.mapview_open = false;
                teleport_action(&mut g, x, y);
            }
        }
        Some((_, v)) => {
            let err = v.get("error").and_then(|e| e.as_str()).unwrap_or("");
            let msg = tile_error_label(err).unwrap_or(fallback);
            game.borrow_mut().set_tile_msg(msg, true);
        }
        None => game.borrow_mut().set_tile_msg(fallback, true),
    }
}

/// requestAnimationFrame ループを開始する。
fn start_loop(root: web_sys::Element, canvas: HtmlCanvasElement, game: Rc<RefCell<Game>>) {
    let cb = Rc::new(RefCell::new(None::<Closure<dyn FnMut(f64)>>));
    let cb2 = cb.clone();
    let minimap =
        query(&root, "[data-wb-minimap]").and_then(|el| el.dyn_into::<HtmlCanvasElement>().ok());
    let status_el = query(&root, "[data-wb-status]");
    let hud = collect_hud(&root);
    *cb.borrow_mut() = Some(Closure::wrap(Box::new(move |_t: f64| {
        step_frame(
            &root,
            &canvas,
            &game,
            minimap.as_ref(),
            status_el.as_ref(),
            &hud,
        );
        window()
            .request_animation_frame(cb2.borrow().as_ref().unwrap().as_ref().unchecked_ref())
            .ok();
    }) as Box<dyn FnMut(_)>));
    window()
        .request_animation_frame(cb.borrow().as_ref().unwrap().as_ref().unchecked_ref())
        .ok();
}

/// 空間のステータスラベル（原本 setStatusText の文言）。
fn space_label(g: &Game) -> String {
    if let Some(label) = floor_label(&g.space) {
        return label.to_string();
    }
    if g.space == "tent" {
        return "テント".to_string();
    }
    if let Some(inst) = parse_instance_space(&g.space) {
        return match inst.kind {
            "cave" => format!("洞窟 B{}", inst.layer + 1),
            "ruins" => "遺跡".to_string(),
            "dungeon" => format!("ダンジョン {}F", inst.layer + 1),
            _ => "インスタンス".to_string(),
        };
    }
    "共有ワールド".to_string()
}

/// 1 フレーム: 移動・カメラ・定期処理・描画。
fn step_frame(
    root: &web_sys::Element,
    canvas: &HtmlCanvasElement,
    game: &Rc<RefCell<Game>>,
    minimap: Option<&HtmlCanvasElement>,
    status_el: Option<&web_sys::Element>,
    hud: &HudEls,
) {
    let now = perf_now();
    // キャンバスのサイズ追従（DPR は最大 1.5）。
    let rect = canvas.get_bounding_client_rect();
    let (cw, ch) = (rect.width(), rect.height());
    if cw < 1.0 || ch < 1.0 {
        return;
    }
    let dpr = window().device_pixel_ratio().clamp(1.0, 1.5);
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
    let mut need_chat = false;
    let mut need_party = false;
    let mut need_mobs_fetch = false;
    let mut need_vitals = false;
    let mut contact_hit: Option<(String, i64, i64, i64, i64)> = None;
    let mut pending_action: Option<Action> = None;
    let mut need_tiles = false;
    let mut need_events = false;
    let mut need_nations = false;
    let mut need_porter = false;
    {
        let mut g = game.borrow_mut();
        let dt = ((now - g.last_frame_ms) / 1000.0).clamp(0.0, 0.1);
        g.last_frame_ms = now;
        // 遷移（フェード）: 頂点で空間を切り替え、終われば暗幕を上げる。
        if g.trans_start >= 0.0 {
            let elapsed = now - g.trans_start;
            if !g.trans_swapped && transition_swap_due(elapsed, g.trans_enter) {
                g.trans_swapped = true;
                if let Some(pending) = g.trans_pending.take() {
                    apply_pending(&mut g, pending);
                }
            }
            if transition_done(elapsed, g.trans_enter) {
                g.trans_start = -1.0;
                g.trans_pending = None;
            }
        }
        if dt > 0.0 {
            step_player(&mut g, dt);
            contact_hit = step_mobs(&mut g, dt, cw, ch);
        }
        // パーティクルを進める（環境粒の発生はワールドのみ、150ms 間隔）。
        step_fx(&mut g.fx, dt);
        if g.space == "world" && now - g.last_ambient_at >= 150.0 {
            g.last_ambient_at = now;
            spawn_ambient_particles(&mut g, cw, ch);
        }
        // カメラ（damp 追従 + 速度の 0.35 倍先読み）。
        let tx = g.x + g.vx * 0.35;
        let ty = g.y + g.vy * 0.35;
        g.cam_x = crate::wb_daynight::damp(g.cam_x, tx, 6.0, dt);
        g.cam_y = crate::wb_daynight::damp(g.cam_y, ty, 6.0, dt);
        // 他者の描画トラックと歩行位相を進める。
        let pnow = g.presence_now();
        let bounds = g.space_bounds();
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
        // 非同期アクションの取り出し。
        if g.action.is_some() {
            pending_action = g.action.take();
        }
        // ハートビート: 移動中 500ms / 静止 2s、4 タイル以上のジャンプは即送。
        let moving = g.vx.abs() > 0.01 || g.vy.abs() > 0.01;
        let jump = (g.x - g.last_hb_x).hypot(g.y - g.last_hb_y) >= 4.0;
        let interval = if moving { 500.0 } else { 2000.0 };
        if !g.superseded && (g.force_hb || jump || now - g.last_hb_at >= interval) {
            need_hb = true;
            g.force_hb = false;
        }
        // プレゼンス取得: REST の 1 秒間隔。
        if now - g.last_poll_at >= 1000.0 {
            need_poll = true;
        }
        // チャット取得: 原本の 3 秒間隔（WS 中継が無いため REST が正）。
        if now - g.last_chat_poll_at >= 3000.0 {
            need_chat = true;
            g.last_chat_poll_at = now;
        }
        // パーティ取得: 原本の 4 秒間隔。
        if now - g.last_party_poll_at >= 4000.0 {
            need_party = true;
            g.last_party_poll_at = now;
        }
        // モブ状態取得: 5 秒間隔でサーバー状態（HP/死亡/凍結）を重ねる。
        if now - g.last_mob_fetch_at >= 5000.0 {
            need_mobs_fetch = true;
            g.last_mob_fetch_at = now;
        }
        // バイタル定期精算: 原本の 15 秒間隔（空腹・毒はサーバー時刻で進む）。
        if now - g.last_vitals_at >= 15000.0 {
            need_vitals = true;
            g.last_vitals_at = now;
        }
        // BGM 場面と緊張レイヤー: 500ms ごとに見る（原本の tension 監視と同じ）。
        if now - g.last_bgm_at >= 500.0 {
            g.last_bgm_at = now;
            let phase = phase_at_time(js_sys::Date::now() / 1000.0);
            set_wb_bgm_scene(Some(bgm_scene_for("world", night_amount(phase), false)));
            let hostile_near = g.mobs.values().any(|m| {
                mob_by_id(&m.placed.mob_id)
                    .map(|d| {
                        d.temperament == crate::wb_mobs::MobTemperament::Hostile
                            && (m.wx - g.x).hypot(m.wy - g.y) <= 8.0
                    })
                    .unwrap_or(false)
            });
            let hp_frac = g
                .player_profile
                .as_ref()
                .map(|p| p.hp / max_hp_for(p) as f64)
                .unwrap_or(1.0);
            set_wb_bgm_tension(tension_for(hostile_near, hp_frac));
        }
        // タイル上書き: 窓の中心から 48 タイル以上動いたら 1 秒間隔で再取得。
        if g.space == "world" && now - g.last_tiles_check >= 1000.0 {
            g.last_tiles_check = now;
            let need = match g.tiles_center {
                None => true,
                Some((cx, cy)) => {
                    (g.x.floor() as i64 - cx).abs() >= 48 || (g.y.floor() as i64 - cy).abs() >= 48
                }
            };
            if need {
                need_tiles = true;
            }
        }
        // イベントは 60 秒間隔、国は 30 秒間隔で取り直す。
        if now - g.last_events_at >= 60_000.0 {
            need_events = true;
            g.last_events_at = now;
        }
        if now - g.last_nations_at >= 30_000.0 {
            need_nations = true;
            g.last_nations_at = now;
        }
        // 全体マップ表示中はポーターを 15 秒間隔で取り直す。
        if g.mapview_open && now - g.last_porter_at >= 15_000.0 {
            need_porter = true;
            g.last_porter_at = now;
        }
        // 自動保存: 1 タイル動いた、または 0.25 タイル + 5 秒経過。
        let moved = (g.x - g.last_saved_x).hypot(g.y - g.last_saved_y);
        if g.force_save || moved >= 1.0 || (moved >= 0.25 && now - g.last_saved_at >= 5000.0) {
            need_save = true;
            g.force_save = false;
        }
        if g.online_save_pending && now - g.last_online_save_at >= 3000.0 {
            need_online_flush = true;
        }
        // ステータスバー（250ms 間隔）: ラベル・人数・地区（ロビー）・座標。
        if now - g.last_status_at >= 250.0 {
            g.last_status_at = now;
            if let Some(el) = status_el {
                let mut text = space_label(&g);
                if g.others_count > 0 {
                    text += &format!(" ・ いま {} 人が歩いている", g.others_count);
                }
                if g.space == "lobby" {
                    text += &format!(" ・ {}", lobby_district_at(g.x, g.y));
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
    if need_chat {
        fetch_chat_into(game);
    }
    if need_party {
        fetch_party_into(game);
    }
    if need_mobs_fetch {
        fetch_mobs_into(game);
    }
    if need_vitals {
        post_vitals_sync(game);
    }
    if let Some(hit) = contact_hit {
        post_mob_damage(game, hit);
    }
    {
        let g = game.borrow();
        update_hud(hud, &g);
    }
    if let Some(action) = pending_action {
        run_action(game, action);
    }
    if need_tiles {
        let game = game.clone();
        spawn_local(async move {
            refresh_tiles(&game).await;
        });
    }
    if need_events {
        let game = game.clone();
        spawn_local(async move {
            refresh_events(&game).await;
        });
    }
    if need_nations {
        let game = game.clone();
        spawn_local(async move {
            refresh_nations(&game).await;
        });
    }
    if need_porter {
        let game = game.clone();
        spawn_local(async move {
            if let Some((200, v)) = fetch_json("/api/worldbox/warp").await {
                let porter = v.get("porter").and_then(|p| {
                    if p.is_null() {
                        None
                    } else {
                        Some(Pos {
                            x: p.get("x")?.as_f64()?,
                            y: p.get("y")?.as_f64()?,
                        })
                    }
                });
                let mut g = game.borrow_mut();
                g.porter = porter;
            }
        });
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

    // HUD の DOM 同期（メニュー・パネル・チップ・トースト・別タブ通知）。
    sync_hud(root, game, now);

    // 描画。
    let g = game.borrow();
    if g.space == "world" {
        draw_world(&ctx, &g, cw, ch, now);
    } else {
        draw_interior(&ctx, &g, cw, ch, now);
    }
    // 遷移の暗幕は描画の最後段（ミニマップより前）。
    if g.trans_start >= 0.0 {
        let alpha = transition_alpha(now - g.trans_start, g.trans_enter);
        if alpha > 0.0 {
            ctx.set_fill_style_str(&format!(
                "rgba({},{:.3})",
                crate::wb_fx::TRANSITION_OVERLAY_RGB,
                alpha.clamp(0.0, 1.0)
            ));
            ctx.fill_rect(0.0, 0.0, cw, ch);
        }
    }
    if g.show_map && g.space == "world" && now - g.last_minimap_at >= 200.0 {
        drop(g);
        game.borrow_mut().last_minimap_at = now;
        let g = game.borrow();
        if let Some(mm) = minimap {
            draw_minimap(mm, &g);
        }
    }
}

/// 環境パーティクルの発生（ワールドのみ、エンジン側の規則）。
fn spawn_ambient_particles(g: &mut Game, cw: f64, ch: f64) {
    let unix = js_sys::Date::now() / 1000.0;
    let phase = phase_at_time(unix);
    let kind_now = phase_kind(phase);
    let (weather, rain_strength) = weather_blend_at(unix);
    let tile = effective_tile(
        &g.overrides,
        g.x.floor() as i64,
        g.y.floor() as i64,
        js_sys::Date::now(),
    );
    let is_tree = tile == T_TREE || tile == T_SNOW_TREE;
    let night = night_amount(phase);
    let x0 = g.cam_x - cw / TILE / 2.0 - 1.0;
    let x1 = g.cam_x + cw / TILE / 2.0 + 1.0;
    let y0 = g.cam_y - ch / TILE / 2.0 - 1.0;
    let dry = ambient_kind_for(tile, is_tree, night);
    let spawn = |g: &mut Game, kind: &'static str| {
        spawn_ambient(&mut g.fx, kind, x0, x1, y0);
    };
    if tile == T_SNOW || tile == T_SNOW_TREE {
        spawn(g, "snow");
    } else if weather == "rain" {
        let rain_n = (3.0 * rain_strength).round() as i32;
        for _ in 0..rain_n {
            spawn(g, "rain");
        }
        if rain_strength < 0.5 {
            spawn(g, dry);
        }
    } else {
        spawn(g, dry);
    }
    if !g.last_phase_kind.is_empty() && g.last_phase_kind != kind_now {
        for _ in 0..4 {
            spawn(g, dry);
        }
    }
    g.last_phase_kind = kind_now;
}

/// placePlayer: 現在の空間内で位置を合わせる（救済・カメラ即追従・
/// 他者クリア・着地タイルを lastTileKey へ・保存とハートビートを即実行）。
fn place_player(g: &mut Game, x: f64, y: f64) {
    g.ensure_space_data();
    let (fx, fy) = g.find_free(x, y);
    g.x = fx;
    g.y = fy;
    if g.space == "world" && !g.is_water_here(fx, fy) {
        g.last_land = Pos { x: fx, y: fy };
    }
    g.vx = 0.0;
    g.vy = 0.0;
    g.cam_x = fx;
    g.cam_y = fy;
    g.others.clear();
    g.missed.clear();
    g.others_count = 0;
    g.last_tile_key = format!("{}:{},{}", g.space, fx.floor() as i64, fy.floor() as i64);
    g.force_save = true;
    g.force_hb = true;
    g.last_poll_at = 0.0;
    if g.space == "world" {
        // 移動先エリアの設置ブロックを即時に取り直す。
        g.tiles_center = None;
    }
}

/// beginTransition: フェードを開始する。未切替なら予約を最新で上書きし
/// （連打で二重ワープしない）、フェードイン中なら暗幕の下で即時適用する。
fn begin_transition(g: &mut Game, pending: PendingPlace) {
    if g.trans_start >= 0.0 {
        if !g.trans_swapped {
            g.trans_pending = Some(pending);
        } else if !transition_done(perf_now() - g.trans_start, g.trans_enter) {
            apply_pending(g, pending);
        } else {
            g.trans_start = perf_now();
            g.trans_enter = false;
            g.trans_swapped = false;
            g.trans_pending = Some(pending);
        }
        return;
    }
    g.trans_start = perf_now();
    g.trans_enter = false;
    g.trans_swapped = false;
    g.trans_pending = Some(pending);
}

/// 遷移の頂点で予約を適用する。
fn apply_pending(g: &mut Game, pending: PendingPlace) {
    match pending {
        PendingPlace::Place { x, y } => place_player(g, x, y),
        PendingPlace::Warp {
            space,
            x,
            y,
            save_world_return,
        } => {
            if save_world_return {
                g.world_return = Some(Pos { x: g.x, y: g.y });
            }
            if space != g.space {
                g.space = space;
                g.cave = None;
                g.ruins = None;
                g.dungeon = None;
                g.instance_state = InstanceState::default();
                g.open_panels.clear();
                g.rail_open = false;
                g.mapview_open = false;
                g.station = None;
                g.station_genre = None;
                g.station_arcade = None;
                g.ensure_space_data();
                if parse_instance_space(&g.space).is_some() {
                    g.action = Some(Action::RefreshInstance);
                }
            }
            place_player(g, x, y);
        }
    }
}

/// doWarp（≡メニューと踏み込みトリガーの共通入口）。
fn do_warp(g: &mut Game, target: &str) {
    if target == g.space {
        return;
    }
    let pending = match target {
        "lobby" => PendingPlace::Warp {
            space: "lobby".to_string(),
            x: crate::wb_lobby::LOBBY_ENTRY.0,
            y: crate::wb_lobby::LOBBY_ENTRY.1,
            save_world_return: true,
        },
        "tent" => {
            let tier = g.profile.as_ref().map(|p| p.tent_tier).unwrap_or(0);
            let (ex, ey) = tent_entry_for(tier);
            PendingPlace::Warp {
                space: "tent".to_string(),
                x: ex,
                y: ey,
                save_world_return: true,
            }
        }
        "world" => {
            let dest = g.world_return.unwrap_or(g.spawn);
            PendingPlace::Warp {
                space: "world".to_string(),
                x: dest.x,
                y: dest.y,
                save_world_return: false,
            }
        }
        _ => return,
    };
    begin_transition(g, pending);
}

/// インスタンス空間への遷移（入口の踏破）。
fn warp_to_instance(g: &mut Game, target: String, x: f64, y: f64) {
    if target == g.space {
        return;
    }
    let save_world_return = g.space == "world";
    begin_transition(
        g,
        PendingPlace::Warp {
            space: target,
            x,
            y,
            save_world_return,
        },
    );
}

/// サーバーが決めた移動先へのテレポート（旅・ポーター・自宅・鉄道）。
fn teleport_action(g: &mut Game, x: f64, y: f64) {
    begin_transition(
        g,
        PendingPlace::Warp {
            space: "world".to_string(),
            x,
            y,
            save_world_return: false,
        },
    );
}

/// 構造物をタイル座標で探す（自チャンク＋隣接チャンク）。
fn structure_at(tx: i64, ty: i64) -> Option<crate::wb_mapgen::PlacedStructure> {
    let ccx = tx.div_euclid(32);
    let ccy = ty.div_euclid(32);
    for dy in -1..=1 {
        for dx in -1..=1 {
            for st in structures_for_chunk(MAP_SEED, ccx + dx, ccy + dy) {
                if st.x == tx && st.y == ty {
                    return Some(st);
                }
            }
        }
    }
    None
}

/// 踏み込みトリガー（タイルが変わったときだけ発火）。
fn check_tile_triggers(g: &mut Game) {
    let tx = g.x.floor() as i64;
    let ty = g.y.floor() as i64;
    let key = format!("{}:{},{}", g.space, tx, ty);
    if g.last_tile_key.is_empty() {
        g.last_tile_key = key;
        return;
    }
    if key == g.last_tile_key {
        return;
    }
    g.last_tile_key = key;
    let now = js_sys::Date::now();
    if g.space == "world" {
        let block_id = g
            .overrides
            .get(&tile_key(tx, ty))
            .filter(|o| is_override_active(Some(o), now))
            .and_then(|o| o.block.as_ref())
            .map(|b| b.item_id.clone());
        match block_id.as_deref() {
            Some("tent") => {
                do_warp(g, "tent");
                return;
            }
            Some("bed") => {
                let bk = tile_key(tx, ty);
                if g.bed_key != bk {
                    g.bed_key = bk;
                    g.action = Some(Action::SetBed { x: tx, y: ty });
                }
                return;
            }
            _ => {}
        }
        if let Some(st) = structure_at(tx, ty) {
            match st.structure_id {
                "cave_entrance" => {
                    let c = build_cave_layer(MAP_SEED, tx, ty, 0);
                    warp_to_instance(
                        g,
                        make_instance_space("cave", tx, ty, 0),
                        c.portal.0 as f64 + 0.5,
                        c.portal.1 as f64 + 0.5,
                    );
                }
                "ruins_entrance" => {
                    let r = build_ruins(MAP_SEED, tx, ty);
                    warp_to_instance(
                        g,
                        make_instance_space("ruins", tx, ty, 0),
                        r.portal.0 as f64 + 0.5,
                        r.portal.1 as f64 + 0.5,
                    );
                }
                "dungeon_entrance" => {
                    g.action = Some(Action::PartyEnter { ex: tx, ey: ty });
                }
                _ => {}
            }
        }
        return;
    }
    if let Some(inst) = parse_instance_space(&g.space) {
        let (txi, tyi) = (tx as i32, ty as i32);
        match inst.kind {
            "cave" => {
                let Some(cave) = g.cave.as_ref() else { return };
                let (portal, down, up, onsen) = (
                    cave.portal,
                    cave.stairs_down,
                    cave.stairs_up,
                    cave.onsen.contains(&(txi, tyi)),
                );
                if (txi, tyi) == portal {
                    do_warp(g, "world");
                } else if Some((txi, tyi)) == down {
                    let next = build_cave_layer(
                        MAP_SEED,
                        inst.entrance_x,
                        inst.entrance_y,
                        inst.layer + 1,
                    );
                    let dest = next.stairs_up.unwrap_or(next.portal);
                    warp_to_instance(
                        g,
                        make_instance_space(
                            "cave",
                            inst.entrance_x,
                            inst.entrance_y,
                            inst.layer + 1,
                        ),
                        dest.0 as f64 + 0.5,
                        dest.1 as f64 + 0.5,
                    );
                } else if Some((txi, tyi)) == up {
                    let prev = build_cave_layer(
                        MAP_SEED,
                        inst.entrance_x,
                        inst.entrance_y,
                        inst.layer - 1,
                    );
                    let dest = prev.stairs_down.unwrap_or(prev.portal);
                    warp_to_instance(
                        g,
                        make_instance_space(
                            "cave",
                            inst.entrance_x,
                            inst.entrance_y,
                            inst.layer - 1,
                        ),
                        dest.0 as f64 + 0.5,
                        dest.1 as f64 + 0.5,
                    );
                } else if onsen {
                    g.action = Some(Action::PostInstance {
                        action: "onsen",
                        extra: Vec::new(),
                    });
                }
            }
            "ruins" => {
                let Some(ruins) = g.ruins.as_ref() else {
                    return;
                };
                let portal = ruins.portal;
                let trap_idx = ruins
                    .traps
                    .iter()
                    .find(|t| (t.x, t.y) == (txi, tyi))
                    .map(|t| t.idx);
                if (txi, tyi) == portal {
                    do_warp(g, "world");
                } else if let Some(idx) = trap_idx {
                    if g.instance_state.ruins_traps.get(&idx.to_string()) != Some(&true) {
                        g.action = Some(Action::PostInstance {
                            action: "trap",
                            extra: vec![("trapIdx", json!(idx))],
                        });
                    }
                }
            }
            "dungeon" => {
                let Some(dg) = g.dungeon.as_ref() else { return };
                let (portal, down) = (dg.portal, dg.stairs_down);
                if (txi, tyi) == portal {
                    if inst.layer <= 0 {
                        g.action = Some(Action::PostInstance {
                            action: "leave",
                            extra: Vec::new(),
                        });
                        do_warp(g, "world");
                    } else {
                        let prev = build_dungeon_floor(
                            MAP_SEED,
                            inst.entrance_x,
                            inst.entrance_y,
                            inst.layer - 1,
                        );
                        let dest = prev.stairs_down.unwrap_or(prev.portal);
                        warp_to_instance(
                            g,
                            make_instance_space(
                                "dungeon",
                                inst.entrance_x,
                                inst.entrance_y,
                                inst.layer - 1,
                            ),
                            dest.0 as f64 + 0.5,
                            dest.1 as f64 + 0.5,
                        );
                    }
                } else if Some((txi, tyi)) == down {
                    let boss_dead = g
                        .instance_state
                        .dungeon_floor_boss_dead
                        .get(&(inst.layer + 1).to_string())
                        .copied()
                        .unwrap_or(false);
                    if !boss_dead {
                        g.set_tile_msg("ボスを倒すと開く", false);
                        return;
                    }
                    let next_floor = inst.layer + 2;
                    let gate_ok = if next_floor >= 4 {
                        g.instance_state.dungeon_gate_boss
                    } else {
                        g.instance_state.dungeon_gate_floor2
                    };
                    if !gate_ok {
                        g.set_tile_msg("熟練ランクが足りない", false);
                        return;
                    }
                    let next = build_dungeon_floor(
                        MAP_SEED,
                        inst.entrance_x,
                        inst.entrance_y,
                        inst.layer + 1,
                    );
                    warp_to_instance(
                        g,
                        make_instance_space(
                            "dungeon",
                            inst.entrance_x,
                            inst.entrance_y,
                            inst.layer + 1,
                        ),
                        next.portal.0 as f64 + 0.5,
                        next.portal.1 as f64 + 0.5,
                    );
                }
            }
            _ => {}
        }
        return;
    }
    if g.space == "tent" {
        let tier = g.profile.as_ref().map(|p| p.tent_tier).unwrap_or(0);
        if (tx as i32, ty as i32) == tent_exit_for(tier) {
            do_warp(g, "world");
        }
        return;
    }
    // ロビーの階移動（floorWarpAt が正）。
    if let Some((to, ex, ey)) = floor_warp_at(&g.space, tx as i32, ty as i32) {
        if to != g.space {
            begin_transition(
                g,
                PendingPlace::Warp {
                    space: to.to_string(),
                    x: ex,
                    y: ey,
                    save_world_return: false,
                },
            );
        }
        return;
    }
    if g.space != "lobby" {
        return;
    }
    let t = (tx as i32, ty as i32);
    if t == LOBBY_WARP_PAD {
        do_warp(g, "world");
    } else if LOBBY_STAIRS_UP.contains(&t) {
        place_player(g, LOBBY_UP_LANDING.0, LOBBY_UP_LANDING.1);
    } else if LOBBY_STAIRS_DOWN.contains(&t) {
        place_player(
            g,
            crate::wb_lobby::LOBBY_DOWN_LANDING.0,
            crate::wb_lobby::LOBBY_DOWN_LANDING.1,
        );
    } else if LOBBY_SECRET_STAIRS_IN.contains(&t) {
        place_player(g, LOBBY_SECRET_IN_LANDING.0, LOBBY_SECRET_IN_LANDING.1);
        // 発見システム（trackLobbyTile）は次バッチ。
    } else if LOBBY_SECRET_STAIRS_OUT.contains(&t) {
        place_player(g, LOBBY_SECRET_OUT_LANDING.0, LOBBY_SECRET_OUT_LANDING.1);
    }
}

/// プレイヤーの移動 1 ステップ（入力 → 速度 → stepMove → スタミナ）。
fn step_player(g: &mut Game, dt: f64) {
    g.ensure_space_data();
    // ワープ遷移中は入力ベクトルをゼロにする（原本どおり）。
    let in_warp_transition = g.trans_start >= 0.0 && !g.trans_swapped;
    // 入力ベクトル（キー優先、スティックはアナログ量をそのまま使う）。
    let mut ix = 0.0f64;
    let mut iy = 0.0f64;
    if !in_warp_transition {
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
    }
    let len = ix.hypot(iy);
    if len > 1.0 {
        ix /= len;
        iy /= len;
    }
    let moving = len > 0.01;
    let swimming = g.space == "world" && g.is_water_here(g.x, g.y);
    let stick_dashing = g.joy_active && stick_dash(g.joy_dx, g.joy_dy);
    let key_dashing = g.dash_keys.iter().any(|k| g.keys.contains(k));
    let want_dash = (key_dashing || stick_dashing) && moving;
    let dashing = want_dash && can_dash(&g.stamina);
    // 床ブロックの速度倍率（小道は速く、はちみつは遅い。ワールドのみ）。
    let floor_mul = if g.space == "world" {
        let now = js_sys::Date::now();
        let key = tile_key(g.x.floor() as i64, g.y.floor() as i64);
        g.overrides
            .get(&key)
            .filter(|o| is_override_active(Some(o), now))
            .and_then(|o| o.block.as_ref())
            .map(|b| crate::wb_items::floor_speed_multiplier(Some(&b.item_id)))
            .unwrap_or(1.0)
    } else {
        1.0
    };
    let speed = if swimming {
        if dashing {
            SWIM_DASH_SPEED
        } else {
            SWIM_SPEED
        }
    } else if dashing {
        DASH_SPEED
    } else {
        WALK_SPEED * floor_mul
    };
    let (vx, vy) = if moving {
        (ix * speed, iy * speed)
    } else {
        (0.0, 0.0)
    };
    g.vx = vx;
    g.vy = vy;
    if moving {
        let (px, py) = (g.x, g.y);
        let r = step_move_with(px, py, vx, vy, dt, &|tx, ty| g.solid_at(tx, ty));
        g.x = r.x;
        g.y = r.y;
        // 空間の範囲でクランプ（有限空間は壁が周囲を囲うが、原本の
        // clampToSpace と同じ保険をかける）。
        if g.space != "world" {
            if let Some(data) = g.peek_interior() {
                let (w, h) = (data.width as f64, data.height as f64);
                g.x = g.x.clamp(0.0, w);
                g.y = g.y.clamp(0.0, h);
            }
        }
        if vx != 0.0 {
            g.face = if vx > 0.0 { 1 } else { -1 };
        }
        g.phase = crate::wb_daynight::advance_walk_phase(g.phase, vx.hypot(vy), dt);
        // 足音（原本: 素材別の合成 SE、歩行距離で鳴らす）。
        g.step_acc += speed * dt;
        let stride = if swimming { 2.6 } else { 2.0 };
        if g.step_acc >= stride {
            g.step_acc = 0.0;
            let biome = biome_at(
                crate::wb_mapgen::MAP_SEED,
                g.x.floor() as i64,
                g.y.floor() as i64,
            );
            play_wb_step(footstep_material_for(Some(biome), Some("world"), swimming));
        }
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
    if !swimming && !circle_hits_solid_with(g.x, g.y, PLAYER_RADIUS, &|tx, ty| g.solid_at(tx, ty)) {
        g.last_land = Pos { x: g.x, y: g.y };
    }
    // 埋没救済（半径半分で判定）。
    if circle_hits_solid_with(g.x, g.y, PLAYER_RADIUS / 2.0, &|tx, ty| g.solid_at(tx, ty)) {
        let (fx, fy) = g.find_free(g.x, g.y);
        g.x = fx;
        g.y = fy;
    }
    // 踏み込みトリガーとステーション判定。
    check_tile_triggers(g);
    update_station(g);
}

/// ステーションチップの対象を更新する（室内のみ）。
fn update_station(g: &mut Game) {
    if g.space == "world" {
        if g.station.is_some() {
            g.station = None;
            g.station_genre = None;
            g.station_arcade = None;
        }
        return;
    }
    let tx = g.x.floor() as i32;
    let ty = g.y.floor() as i32;
    let (st, genre, arcade) = match g.peek_interior() {
        Some(data) => {
            let st = station_near(&data.objects, tx, ty);
            let genre = match st {
                Some("shop") => station_genre_near(&data.objects, tx, ty),
                Some("smith") => Some("smith"),
                _ => None,
            };
            let arcade = if st == Some("arcade") {
                station_arcade_near(&data.objects, tx, ty)
            } else {
                None
            };
            (
                st.map(|s| s.to_string()),
                genre.map(|s| s.to_string()),
                arcade.map(|s| s.to_string()),
            )
        }
        None => (None, None, None),
    };
    if st != g.station || genre != g.station_genre || arcade != g.station_arcade {
        g.station = st;
        g.station_genre = genre;
        g.station_arcade = arcade;
        g.plaza_msg = String::new();
    }
}

/// ステーションの表示名（原本 STATION_LABEL）。
fn station_label(station: &str) -> &'static str {
    match station {
        "board" => "掲示板",
        "guild" => "ギルドボード",
        "shop" => "ショップ",
        "bank" => "銀行",
        "casino" => "カジノ",
        "arena" => "闘技場",
        "smith" => "鍛冶屋",
        "fountain" => "噴水",
        "rest" => "休憩",
        "arcade" => "アーケード",
        "race" => "競馬場",
        "piano" => "ピアノ",
        "sell" => "売却専用ショップ",
        "telescope" => "望遠鏡",
        "exchange" => "取引所",
        "shrine" => "おみくじ神社・祠",
        "jukebox" => "ジュークボックス",
        "shooting" => "縁日射的場",
        "vault_puzzle" => "古代暗号金庫",
        "stamp" => "総合案内・スタンプ帳",
        "archive" => "歴史博物館",
        _ => "施設",
    }
}

/// 店のジャンル名（shops.ts の SHOP_GENRES）。
fn shop_genre_label(genre: &str) -> &'static str {
    match genre {
        "tools" => "道具屋",
        "blocks" => "建築屋",
        "furniture" => "家具屋",
        "food" => "食料屋",
        "farm" => "種・素材屋",
        "smith" => "鍛冶屋",
        _ => "ショップ",
    }
}

/// アーケードのゲーム名（games-catalog.ts のタイトル）。
fn arcade_title(id: &str) -> Option<&'static str> {
    Some(match id {
        "reversi" => "リバーシ",
        "connect4" => "四目並べ",
        "battleship" => "海戦ゲーム",
        "werewolf" => "人狼",
        "wordwolf" => "ワードウルフ",
        "majority" => "多数決ゲーム",
        "territory" => "テリトリオ",
        "drawguess" => "お絵かき当て",
        "daifugo" => "大富豪",
        "babanuki" => "ババ抜き",
        "quizbattle" => "クイズバトル",
        "bombpass" => "爆弾パス",
        "shiritori" => "しりとり",
        "nanja" => "ナンジャモンジャ風",
        "liarsdice" => "ライアーズダイス",
        "cheat" => "ブラフ",
        "hagetaka" => "ハゲタカ",
        "burst" => "バースト",
        "texas" => "テキサスポーカー",
        "countdown" => "数字カウントダウン",
        "musicalchairs" => "椅子取り",
        "wordbasket" => "ワードバスケット",
        "speed" => "スピード",
        "typerace" => "タイピングレース",
        "calcrace" => "計算レース",
        "stopbattle" => "ストップウォッチ対戦",
        _ => return None,
    })
}

/// ステーションチップのボタン（文面と動作）。None はボタンなし。
/// 動作は "panel:<name>"（開閉トグル）か "plaza:<kind>"。
fn station_button(station: &str) -> Option<(&'static str, &'static str, &'static str)> {
    // (閉じていないときの文面, 開いているときの文面, 動作)
    Some(match station {
        "board" => ("開く", "閉じる", "panel:board"),
        "casino" => ("遊ぶ", "閉じる", "panel:casino"),
        "arcade" => ("遊ぶ", "閉じる", "panel:arcade"),
        "guild" => ("開く", "閉じる", "panel:guild"),
        "shop" | "sell" => ("開く", "開く", "panel:economy"),
        "bank" => ("開く", "開く", "panel:economy"),
        "smith" => ("開く", "開く", "panel:economy"),
        "exchange" => ("開く", "開く", "panel:economy"),
        "arena" => ("戦う", "閉じる", "panel:arena"),
        "telescope" => ("覗く", "閉じる", "panel:telescope"),
        "piano" => ("弾く", "閉じる", "panel:piano"),
        "race" => ("馬券", "閉じる", "panel:race"),
        "fountain" => (
            "コインを投げる（10）",
            "コインを投げる（10）",
            "plaza:fountain",
        ),
        "rest" => ("休む", "休む", "plaza:rest"),
        "shrine" => ("おみくじ", "閉じる", "panel:shrine"),
        "jukebox" => ("音楽を聴く", "閉じる", "panel:jukebox"),
        "shooting" => ("射的で遊ぶ", "閉じる", "panel:shooting"),
        "vault_puzzle" => ("解錠に挑戦", "閉じる", "panel:vault_puzzle"),
        "stamp" => ("案内マップ・スタンプ帳", "閉じる", "panel:stamp"),
        "archive" => ("資料を見る", "閉じる", "panel:archive"),
        _ => return None,
    })
}

/// ≡メニューの項目（原本 menuActions の順序・表示条件・文面）。
fn menu_actions(g: &Game) -> Vec<(&'static str, String)> {
    let mut out: Vec<(&'static str, String)> = Vec::new();
    out.push((
        "warp",
        if g.space == "world" {
            "ロビーへ行く".to_string()
        } else {
            "ワールドへ戻る".to_string()
        },
    ));
    if g.space == "tent" {
        if let Some(p) = &g.profile {
            if p.tent_tier < crate::wb_lobby::TENT_MAX_TIER {
                let next = crate::wb_lobby::TENT_TIERS[(p.tent_tier + 1) as usize];
                out.push((
                    "expand_tent",
                    format!("テント拡張（{}×{} / {}）", next.0, next.1, next.2),
                ));
            } else {
                out.push(("expand_tent", "テント拡張".to_string()));
            }
        }
    }
    if g.space == "world" {
        if let Some(ev) = g.events.iter().find(|e| e.kind == "limited_dungeon") {
            out.push((
                "event_dungeon",
                format!(
                    "{}へ行く",
                    if ev.name.is_empty() {
                        "期間ダンジョン"
                    } else {
                        &ev.name
                    }
                ),
            ));
        }
    }
    if g.nations.me_present {
        out.push(("travel", "国へ移動".to_string()));
    }
    if g.space == "world" {
        out.push(("rail", "線路".to_string()));
        out.push((
            "map",
            if g.show_map {
                "マップを隠す".to_string()
            } else {
                "マップを出す".to_string()
            },
        ));
    }
    if g.space == "lobby" {
        out.push((
            "guild_shop",
            if g.open_panels.contains("guild_shop") {
                "ギルドショップを閉じる".to_string()
            } else {
                "ギルドショップ".to_string()
            },
        ));
        out.push((
            "lobby_stamp",
            if g.open_panels.contains("stamp") {
                "館内マップを閉じる".to_string()
            } else {
                "館内マップ・スタンプ帳".to_string()
            },
        ));
    }
    out.push((
        "codex",
        if g.open_panels.contains("codex") {
            "冒険手帳を閉じる".to_string()
        } else {
            "冒険手帳".to_string()
        },
    ));
    out.push((
        "economy",
        if g.open_panels.contains("economy") {
            "経済を閉じる".to_string()
        } else {
            "経済".to_string()
        },
    ));
    if g.space == "world" {
        out.push((
            "mapview",
            if g.mapview_open {
                "マップを閉じる".to_string()
            } else {
                "マップを見る".to_string()
            },
        ));
    }
    out.push(("close", "閉じる".to_string()));
    out
}

/// メニュー項目の実行（実行後はメニューを閉じる。原本どおり）。
fn run_menu_action(game: &Rc<RefCell<Game>>, id: &str) {
    let mut g = game.borrow_mut();
    match id {
        "warp" => {
            let target = if g.space == "world" { "lobby" } else { "world" };
            do_warp(&mut g, target);
        }
        "expand_tent" => g.action = Some(Action::ExpandTent),
        "event_dungeon" => {
            let r = build_ruins(MAP_SEED, EVENT_DUNGEON_ENTRANCE.0, EVENT_DUNGEON_ENTRANCE.1);
            warp_to_instance(
                &mut g,
                make_instance_space(
                    "ruins",
                    EVENT_DUNGEON_ENTRANCE.0,
                    EVENT_DUNGEON_ENTRANCE.1,
                    0,
                ),
                r.portal.0 as f64 + 0.5,
                r.portal.1 as f64 + 0.5,
            );
        }
        "travel" => g.action = Some(Action::Travel),
        "rail" => g.action = Some(Action::OpenRail),
        "map" => {
            g.show_map = !g.show_map;
        }
        "guild_shop" => {
            toggle_panel(&mut g, "guild_shop");
        }
        "lobby_stamp" => {
            toggle_panel(&mut g, "stamp");
        }
        "codex" => {
            toggle_panel(&mut g, "codex");
        }
        "economy" => {
            toggle_panel(&mut g, "economy");
        }
        "mapview" => {
            g.mapview_open = !g.mapview_open;
            if g.mapview_open {
                g.last_porter_at = 0.0;
            }
        }
        _ => {}
    }
    g.menu_open = false;
    g.menu_dirty = true;
}

/// パネルの開閉トグル（本体は次バッチ。開閉状態と文面だけを持つ）。
fn toggle_panel(g: &mut Game, name: &'static str) {
    if !g.open_panels.remove(name) {
        g.open_panels.insert(name);
    }
    g.menu_dirty = true;
}

/// HUD の DOM 同期（step_frame から毎フレーム呼ばれる）。
fn sync_hud(root: &web_sys::Element, game: &Rc<RefCell<Game>>, now: f64) {
    // tileMsg のスタンプ変化を先に確定させる（DOM 側の再描画判定用）。
    let msg_changed = {
        let mut g = game.borrow_mut();
        match &g.tile_msg {
            Some((_, at, _)) if g.tile_msg_shown != *at => {
                g.tile_msg_shown = *at;
                true
            }
            _ => false,
        }
    };
    // メニューの表示は wire_chrome と共有する menu_open で決まる。
    {
        let g = game.borrow();
        if let Some(menu) = query(root, "[data-wb-menu]") {
            set_display(&menu, if g.menu_open { "grid" } else { "none" });
        }
        if let Some(el) = query(root, "[data-wb-superseded]") {
            set_display(&el, if g.superseded { "block" } else { "none" });
        }
        if let Some(el) = query(root, "[data-wb-minimap]") {
            set_display(&el, if g.space == "world" { "block" } else { "none" });
        }
        // tileMsg トースト（原本は置き換わるまで残る）。
        if let Some(el) = query(root, "[data-wb-tile-msg]") {
            match &g.tile_msg {
                Some((text, _, deny)) => {
                    set_display(&el, "block");
                    if msg_changed {
                        el.set_text_content(Some(text));
                        if *deny {
                            if let Ok(html_el) = el.clone().dyn_into::<HtmlElement>() {
                                let style = html_el.style();
                                let _ = style.remove_property("animation");
                                let _ = html_el.offset_width();
                                let _ =
                                    style.set_property("animation", "wb-deny-shake 260ms ease-out");
                            }
                        }
                    }
                }
                None => set_display(&el, "none"),
            }
        }
        // ステーションチップ（室内のみ）。
        if let Some(chip) = query(root, "[data-wb-station-chip]") {
            let show = g.space != "world" && g.station.is_some();
            set_display(&chip, if show { "flex" } else { "none" });
            if show {
                let station = g.station.clone().unwrap_or_default();
                if let Some(label_el) = query(root, "[data-wb-station-label]") {
                    let label = if station == "shop" {
                        match &g.station_genre {
                            Some(genre) => shop_genre_label(genre).to_string(),
                            None => station_label(&station).to_string(),
                        }
                    } else if station == "arcade" {
                        match &g.station_arcade {
                            Some(id) => arcade_title(id)
                                .unwrap_or_else(|| station_label(&station))
                                .to_string(),
                            None => station_label(&station).to_string(),
                        }
                    } else {
                        station_label(&station).to_string()
                    };
                    label_el.set_text_content(Some(&label));
                }
                if let Some(msg_el) = query(root, "[data-wb-station-msg]") {
                    if g.plaza_msg.is_empty() {
                        set_display(&msg_el, "none");
                    } else {
                        set_display(&msg_el, "inline");
                        msg_el.set_text_content(Some(&g.plaza_msg));
                    }
                }
                if let Some(btn) = query(root, "[data-wb-station-btn]") {
                    match station_button(&station) {
                        Some((open_label, close_label, action)) => {
                            set_display(&btn, "inline-block");
                            let panel_name = action.strip_prefix("panel:");
                            let is_open = panel_name
                                .map(|name| g.open_panels.contains(name))
                                .unwrap_or(false);
                            btn.set_text_content(Some(if is_open {
                                close_label
                            } else {
                                open_label
                            }));
                            btn.set_attribute("data-wb-station-action", action).ok();
                        }
                        None => set_display(&btn, "none"),
                    }
                }
            }
        }
        // 鉄道パネル。
        if let Some(panel) = query(root, "[data-wb-rail-panel]") {
            set_display(&panel, if g.rail_open { "block" } else { "none" });
            if g.rail_open {
                if let Some(el) = query(root, "[data-wb-rail-connected]") {
                    set_display(&el, if g.rail_connected { "inline" } else { "none" });
                }
                if let Some(el) = query(root, "[data-wb-rail-msg]") {
                    el.set_text_content(Some(&g.rail_msg));
                }
                let sig = g
                    .rail_stops
                    .iter()
                    .map(|(x, y, c)| format!("{x},{y},{c};"))
                    .collect::<String>();
                if sig != g.rail_sig {
                    drop(g);
                    let mut g = game.borrow_mut();
                    g.rail_sig = sig;
                    let stops = g.rail_stops.clone();
                    drop(g);
                    if let Some(list_el) = query(root, "[data-wb-rail-stops]") {
                        list_el.set_inner_html("");
                        for (x, y, capital) in stops {
                            let btn = document().create_element("button").expect("button");
                            btn.set_attribute("type", "button").ok();
                            btn.set_attribute(
                                "style",
                                "min-height:40px;padding:6px 14px;border-radius:10px;cursor:pointer;\
                                 border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.06);\
                                 color:inherit;text-align:left",
                            )
                            .ok();
                            btn.set_attribute("data-wb-rail-stop", &format!("{x},{y}"))
                                .ok();
                            btn.set_text_content(Some(&format!(
                                "X {x} / Y {y}{}",
                                if capital { "（首都）" } else { "" }
                            )));
                            list_el.append_child(&btn).ok();
                        }
                    }
                }
            }
        }
        // 全体マップパネル。
        let mapview_open = game.borrow().mapview_open;
        if let Some(panel) = query(root, "[data-wb-mapview]") {
            set_display(&panel, if mapview_open { "block" } else { "none" });
        }
    }
    if game.borrow().mapview_open && now - game.borrow().last_bigmap_at >= 500.0 {
        game.borrow_mut().last_bigmap_at = now;
        if let Some(canvas_el) = query(root, "[data-wb-mapview-canvas]") {
            if let Ok(canvas) = canvas_el.dyn_into::<HtmlCanvasElement>() {
                let g = game.borrow();
                draw_bigmap(&canvas, &g);
                if let Some(el) = query(root, "[data-wb-mapview-coords]") {
                    el.set_text_content(Some(&format!(
                        "あなたの座標 X {} / Y {}",
                        g.x.floor() as i64,
                        g.y.floor() as i64
                    )));
                }
                if let Some(btn) = query(root, "[data-wb-mapview-porter]") {
                    match &g.porter {
                        Some(p) => {
                            set_display(&btn, "inline-block");
                            btn.set_text_content(Some(&format!(
                                "ポーター X {} / Y {}",
                                p.x.floor() as i64,
                                p.y.floor() as i64
                            )));
                        }
                        None => set_display(&btn, "none"),
                    }
                }
                if let Some(btn) = query(root, "[data-wb-mapview-home]") {
                    match g.profile.as_ref().and_then(|p| p.respawn) {
                        Some(p) => {
                            set_display(&btn, "inline-block");
                            btn.set_text_content(Some(&format!(
                                "自宅 X {} / Y {}",
                                p.x.floor() as i64,
                                p.y.floor() as i64
                            )));
                        }
                        None => set_display(&btn, "none"),
                    }
                }
            }
        }
    }
    // ≡メニューの中身（開いている間、状態が変わったら作り直す）。
    let need_menu = {
        let g = game.borrow();
        g.menu_open && g.menu_dirty
    };
    if need_menu {
        rebuild_menu(root, game);
    }
}

/// ≡メニューの中身を作り直す（項目列・季節フッター・イベント・
/// コレクション・設定ラベル）。
fn rebuild_menu(root: &web_sys::Element, game: &Rc<RefCell<Game>>) {
    let actions = {
        let mut g = game.borrow_mut();
        g.menu_dirty = false;
        menu_actions(&g)
    };
    if let Some(container) = query(root, "[data-wb-menu-actions]") {
        container.set_inner_html("");
        for (id, label) in actions {
            let btn = document().create_element("button").expect("button");
            btn.set_attribute("type", "button").ok();
            btn.set_attribute(
                "style",
                "min-height:40px;padding:6px 14px;border-radius:10px;cursor:pointer;\
                 border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.10);\
                 color:inherit;text-align:left;touch-action:manipulation;user-select:none",
            )
            .ok();
            btn.set_text_content(Some(&label));
            let game = game.clone();
            let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
                run_menu_action(&game, id);
            }) as Box<dyn FnMut(_)>);
            btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .ok();
            cb.forget();
            container.append_child(&btn).ok();
        }
    }
    let g = game.borrow();
    // 季節フッター（左: 季節 ・ 天気、右: あとN日）。
    let now_ms = js_sys::Date::now();
    if let Some(el) = query(root, "[data-wb-menu-season]") {
        el.set_text_content(Some(&format!(
            "{} ・ {}",
            season_name(season_of(now_ms)),
            weather_name(weather_at(now_ms / 1000.0))
        )));
    }
    if let Some(el) = query(root, "[data-wb-menu-season-days]") {
        el.set_text_content(Some(&format!("あと{}日", season_days_left(now_ms))));
    }
    // イベント一覧。
    if let Some(el) = query(root, "[data-wb-menu-events]") {
        if g.events.is_empty() {
            set_display(&el, "none");
        } else {
            set_display(&el, "grid");
            el.set_inner_html("");
            if let Ok(html_el) = el.clone().dyn_into::<HtmlElement>() {
                let _ = html_el.style().set_property("gap", "6px");
            }
            for ev in &g.events {
                let row = document().create_element("div").expect("div");
                row.set_attribute(
                    "style",
                    "display:flex;justify-content:space-between;gap:8px;font-size:12px",
                )
                .ok();
                let name = document().create_element("span").expect("span");
                name.set_text_content(Some(&ev.name));
                let days = document().create_element("span").expect("span");
                days.set_text_content(Some(&format!("あと{}日", ev.days_left)));
                row.append_child(&name).ok();
                row.append_child(&days).ok();
                el.append_child(&row).ok();
            }
        }
    }
    // コレクション（固定6アイテムの所持数）。
    if let Some(el) = query(root, "[data-wb-menu-collection]") {
        match &g.profile {
            None => set_display(&el, "none"),
            Some(profile) => {
                set_display(&el, "grid");
                el.set_inner_html("");
                if let Ok(html_el) = el.clone().dyn_into::<HtmlElement>() {
                    let _ = html_el.style().set_property("gap", "6px");
                }
                let head = document().create_element("div").expect("div");
                head.set_attribute("style", "font-size:11px;opacity:0.85")
                    .ok();
                head.set_text_content(Some("コレクション"));
                el.append_child(&head).ok();
                let grid = document().create_element("div").expect("div");
                grid.set_attribute(
                    "style",
                    "display:grid;grid-template-columns:repeat(6,1fr);gap:4px",
                )
                .ok();
                for item_id in [
                    "ancient_relic",
                    "star_map",
                    "ancient_coin",
                    "dragon_scale",
                    "ghost_tear",
                    "golden_key",
                ] {
                    let count = profile.items.get(item_id).copied().unwrap_or(0);
                    let cell = document().create_element("div").expect("div");
                    cell.set_attribute(
                        "style",
                        &format!(
                            "aspect-ratio:1;border-radius:6px;background:rgba(255,255,255,0.08);\
                             display:flex;align-items:center;justify-content:center;{}",
                            if count == 0 { "opacity:0.38" } else { "" }
                        ),
                    )
                    .ok();
                    if let Some(def) = item_by_id(item_id) {
                        cell.set_attribute("title", def.name).ok();
                        if let Some(icon) = def.icon() {
                            let img = HtmlImageElement::new().expect("img");
                            img.set_src(&icon);
                            img.set_attribute("style", "width:80%;height:80%").ok();
                            cell.append_child(&img).ok();
                        }
                    }
                    grid.append_child(&cell).ok();
                }
                el.append_child(&grid).ok();
            }
        }
    }
    // 設定サブメニューのラベル。
    if let Some(btn) = query(root, "[data-wb-set-bgm]") {
        btn.set_text_content(Some(if g.bgm_on {
            "BGMを切る"
        } else {
            "BGMを入れる"
        }));
    }
    if let Some(btn) = query(root, "[data-wb-set-se]") {
        btn.set_text_content(Some(if g.se_on {
            "効果音を切る"
        } else {
            "効果音を入れる"
        }));
    }
}

/// 全体マップ（プレイヤー中心 256 タイル、512px）の描画。
fn draw_bigmap(canvas: &HtmlCanvasElement, g: &Game) {
    let Ok(Some(ctx)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = ctx.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    let cx = g.x.floor() as i64;
    let cy = g.y.floor() as i64;
    let (ox, oy) = (cx - 128, cy - 128);
    ctx.set_image_smoothing_enabled(false);
    for ty in 0..256i64 {
        for tx in 0..256i64 {
            let id = effective_tile(&g.overrides, ox + tx, oy + ty, js_sys::Date::now());
            ctx.set_fill_style_str(minimap_color(id));
            ctx.fill_rect(tx as f64 * 2.0, ty as f64 * 2.0, 2.0, 2.0);
        }
    }
    let to_x = |wx: f64| (wx - ox as f64) * 2.0;
    let to_y = |wy: f64| (wy - oy as f64) * 2.0;
    // 首都（国の色で 7×7＋白枠）。
    for nation in &g.nations.nations {
        let (mx, my) = (to_x(nation.capital.0 as f64), to_y(nation.capital.1 as f64));
        ctx.set_fill_style_str(&nation.color);
        ctx.fill_rect(mx - 3.5, my - 3.5, 7.0, 7.0);
        ctx.set_stroke_style_str("rgba(255,255,255,0.85)");
        ctx.set_line_width(1.0);
        ctx.stroke_rect(mx - 3.5, my - 3.5, 7.0, 7.0);
    }
    // 設置道標（旗・看板）。
    let now = js_sys::Date::now();
    for (key, ov) in &g.overrides {
        if !is_override_active(Some(ov), now) {
            continue;
        }
        let Some(block) = &ov.block else { continue };
        let (tx, ty) = {
            let mut parts = key.split(',');
            let x = parts.next().and_then(|s| s.parse::<i64>().ok());
            let y = parts.next().and_then(|s| s.parse::<i64>().ok());
            match (x, y) {
                (Some(x), Some(y)) => (x, y),
                _ => continue,
            }
        };
        if tx < ox || tx >= ox + 256 || ty < oy || ty >= oy + 256 {
            continue;
        }
        let (mx, my) = (to_x(tx as f64), to_y(ty as f64));
        match block.item_id.as_str() {
            "flag_red" | "flag_blue" => {
                ctx.set_fill_style_str(if block.item_id == "flag_red" {
                    "#e5484d"
                } else {
                    "#0091ff"
                });
                ctx.begin_path();
                ctx.move_to(mx, my - 4.0);
                ctx.line_to(mx + 6.0, my - 1.5);
                ctx.line_to(mx, my + 1.0);
                ctx.close_path();
                ctx.fill();
            }
            "sign_board" => {
                ctx.set_fill_style_str("#eab308");
                ctx.fill_rect(mx - 2.5, my - 2.5, 5.0, 5.0);
                ctx.set_stroke_style_str("rgba(0,0,0,0.7)");
                ctx.stroke_rect(mx - 2.5, my - 2.5, 5.0, 5.0);
            }
            _ => {}
        }
    }
    // 自ユニオンのポーター（金の菱形＋白枠）。
    if let Some(p) = &g.porter {
        let (mx, my) = (to_x(p.x), to_y(p.y));
        ctx.set_fill_style_str("#ffd23e");
        ctx.begin_path();
        ctx.move_to(mx, my - 5.0);
        ctx.line_to(mx + 5.0, my);
        ctx.line_to(mx, my + 5.0);
        ctx.line_to(mx - 5.0, my);
        ctx.close_path();
        ctx.fill();
        ctx.set_stroke_style_str("rgba(255,255,255,0.85)");
        ctx.stroke();
    }
    // 自宅ベッド（緑の円＋白枠）。
    if let Some(home) = g.profile.as_ref().and_then(|p| p.respawn) {
        let (mx, my) = (to_x(home.x), to_y(home.y));
        ctx.set_fill_style_str("#46a758");
        ctx.begin_path();
        let _ = ctx.arc(mx, my, 4.0, 0.0, std::f64::consts::TAU);
        ctx.fill();
        ctx.set_stroke_style_str("rgba(255,255,255,0.85)");
        ctx.stroke();
    }
    // 他プレイヤー（白丸）と自分（黄丸＋黒枠）。
    ctx.set_fill_style_str("#ffffff");
    for track in g.others.values() {
        ctx.begin_path();
        let _ = ctx.arc(
            to_x(track.rx),
            to_y(track.ry),
            2.6,
            0.0,
            std::f64::consts::TAU,
        );
        ctx.fill();
    }
    ctx.set_fill_style_str("#ffd23e");
    ctx.set_stroke_style_str("rgba(0,0,0,0.7)");
    ctx.begin_path();
    let _ = ctx.arc(to_x(g.x), to_y(g.y), 4.4, 0.0, std::f64::consts::TAU);
    ctx.fill();
    ctx.stroke();
}

/// テキストの幅（measureText）。
fn text_w(ctx: &CanvasRenderingContext2d, s: &str) -> f64 {
    ctx.measure_text(s).map(|m| m.width()).unwrap_or(0.0)
}

/// 室内スプライト1枚（未読込なら描かない）。
fn draw_lobby_sprite(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    sprite: &str,
    sx: f64,
    sy: f64,
    w: f64,
    h: f64,
) {
    if let Some(img) = g.lobby_imgs.get(sprite) {
        if tex_ready(img) {
            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(img, sx, sy, w, h);
        }
    }
}

/// 室内描画（ロビー/テント/インスタンス空間）。
/// 背景 → 床 → 平置き → 罠 → y 順リスト（物・NPC・他者・自分、secret は
/// 最後尾で透け）→ 洞窟/ダンジョンの闇 → パーティクル → スティック等。
fn draw_interior(ctx: &CanvasRenderingContext2d, g: &Game, cw: f64, ch: f64, now_ms: f64) {
    ctx.set_fill_style_str("#14121c");
    ctx.fill_rect(0.0, 0.0, cw, ch);
    let Some(data) = g.peek_interior() else {
        return;
    };
    let ox = (cw / 2.0 - g.cam_x * TILE).round();
    let oy = (ch / 2.0 - g.cam_y * TILE).round();
    let to_sx = |wx: f64| ox + wx * TILE;
    let to_sy = |wy: f64| oy + wy * TILE;

    // 床（L_VOID は背景のまま）。
    ctx.set_image_smoothing_enabled(false);
    let x0 = ((g.cam_x - cw / TILE / 2.0).floor() as i32 - 1).max(0);
    let x1 = ((g.cam_x + cw / TILE / 2.0).floor() as i32 + 1).min(data.width - 1);
    let y0 = ((g.cam_y - ch / TILE / 2.0).floor() as i32 - 1).max(0);
    let y1 = ((g.cam_y + ch / TILE / 2.0).floor() as i32 + 1).min(data.height - 1);
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let id = data.tile_at(tx, ty);
            if id == L_VOID {
                continue;
            }
            let px = ox + tx as f64 * TILE;
            let py = oy + ty as f64 * TILE;
            if id == L_SAND {
                match g.tile_imgs.get(&T_SAND) {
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
                        ctx.set_fill_style_str(lobby_floor_fallback(id));
                        ctx.fill_rect(px, py, TILE + 1.0, TILE + 1.0);
                    }
                }
                continue;
            }
            match lobby_floor_sprite(id).and_then(|name| g.lobby_imgs.get(name)) {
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
                    ctx.set_fill_style_str(lobby_floor_fallback(id));
                    ctx.fill_rect(px, py, TILE + 1.0, TILE + 1.0);
                }
            }
            if id == crate::wb_lobby::L_PLAZA {
                ctx.set_fill_style_str("rgba(255,255,255,0.10)");
                ctx.fill_rect(px, py, TILE + 1.0, TILE + 1.0);
            }
        }
    }
    ctx.set_image_smoothing_enabled(true);

    // 平置きオブジェクト（床の直後）。
    for o in &data.objects {
        if o.secret || !is_flat_lobby_sprite(o.sprite) {
            continue;
        }
        draw_lobby_sprite(
            ctx,
            g,
            o.sprite,
            ox + o.x as f64 * TILE,
            oy + o.y as f64 * TILE,
            o.w as f64 * TILE,
            o.h as f64 * TILE,
        );
    }

    // 遺跡の罠（未発動だけ薄いヒビ。斥候が近いと赤く視認できる）。
    if let Some(ruins) = &g.ruins {
        let scout = g.profile.as_ref().and_then(|p| p.role.as_deref()) == Some("scout");
        for trap in &ruins.traps {
            if g.instance_state.ruins_traps.get(&trap.idx.to_string()) == Some(&true) {
                continue;
            }
            let bx = ox + trap.x as f64 * TILE;
            let by = oy + trap.y as f64 * TILE;
            let near = (trap.x as f64 + 0.5 - g.x)
                .abs()
                .max((trap.y as f64 + 0.5 - g.y).abs())
                <= 3.0;
            let (style, width) = if scout && near {
                ("rgba(255,90,60,0.9)", 2.0)
            } else {
                ("rgba(30,26,20,0.35)", 1.0)
            };
            ctx.set_stroke_style_str(style);
            ctx.set_line_width(width);
            ctx.begin_path();
            ctx.move_to(bx + TILE * 0.2, by + TILE * 0.3);
            ctx.line_to(bx + TILE * 0.5, by + TILE * 0.55);
            ctx.line_to(bx + TILE * 0.45, by + TILE * 0.8);
            ctx.stroke();
            if scout && near {
                ctx.stroke_rect(bx + 2.0, by + 2.0, TILE - 4.0, TILE - 4.0);
            }
        }
    }

    // y 順リスト（オブジェクト・NPC・他者・自分）。
    enum DrawItem {
        Obj(usize),
        Npc(i32, i32),
        Player(Box<DrawnPlayer>),
        Secret(usize),
    }
    let mut list: Vec<(f64, DrawItem)> = Vec::new();
    for (i, o) in data.objects.iter().enumerate() {
        if is_flat_lobby_sprite(o.sprite) && !o.secret {
            continue;
        }
        // 画面外カリング（±4 タイル）。
        if (o.x as f64 - g.cam_x).abs() > cw / TILE / 2.0 + 4.0
            || (o.y as f64 - g.cam_y).abs() > ch / TILE / 2.0 + 4.0
        {
            continue;
        }
        if o.secret {
            list.push((1_000_000.0 + (o.y + o.h) as f64, DrawItem::Secret(i)));
        } else {
            list.push(((o.y + o.h) as f64, DrawItem::Obj(i)));
        }
    }
    for (nx, ny) in &data.npcs {
        list.push(((*ny + 1) as f64, DrawItem::Npc(*nx, *ny)));
    }
    for track in g.others.values() {
        list.push((
            track.ry + PLAYER_RADIUS,
            DrawItem::Player(Box::new(DrawnPlayer {
                sx: (ox + track.rx * TILE).round(),
                sy: (oy + track.ry * TILE).round() + TILE * PLAYER_RADIUS,
                face: track.entry.face,
                phase: g.other_phases.get(&track.entry.id).copied().unwrap_or(0.0),
                speed_ratio: (track.rvx.hypot(track.rvy) / WALK_SPEED).min(1.0),
                swim: false,
                name: Some(track.entry.clone()),
                sit: track.entry.sit,
            })),
        ));
    }
    list.push((
        g.y + PLAYER_RADIUS,
        DrawItem::Player(Box::new(DrawnPlayer {
            sx: (ox + g.x * TILE).round(),
            sy: (oy + g.y * TILE).round() + TILE * PLAYER_RADIUS,
            face: g.face,
            phase: g.phase,
            speed_ratio: (g.vx.hypot(g.vy) / WALK_SPEED).min(1.0),
            swim: false,
            name: None,
            sit: false,
        })),
    ));
    list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for (_, item) in &list {
        match item {
            DrawItem::Obj(i) | DrawItem::Secret(i) => {
                let o = &data.objects[*i];
                let secret = matches!(item, DrawItem::Secret(_));
                if secret {
                    let dx = o.x as f64 + o.w as f64 / 2.0 - g.x;
                    let dy = o.y as f64 + o.h as f64 / 2.0 - g.y;
                    if dx.hypot(dy) >= 2.2 {
                        continue;
                    }
                    ctx.set_global_alpha(0.34);
                }
                draw_interior_object(ctx, g, o, ox, oy, now_ms);
                if secret {
                    ctx.set_global_alpha(1.0);
                }
            }
            DrawItem::Npc(nx, ny) => {
                let p = DrawnPlayer {
                    sx: (ox + (*nx as f64 + 0.5) * TILE).round(),
                    sy: (oy + (*ny as f64 + 1.0) * TILE).round() + TILE * PLAYER_RADIUS,
                    face: 1,
                    phase: 0.0,
                    speed_ratio: 0.0,
                    swim: false,
                    name: None,
                    sit: false,
                };
                draw_avatar(ctx, g, &p, now_ms);
            }
            DrawItem::Player(p) => draw_avatar(ctx, g, p, now_ms),
        }
    }

    // 洞窟/ダンジョンの闇（放射グラデーション＋設置光源の穴＋ブルーム）。
    let kind = parse_instance_space(&g.space).map(|p| p.kind);
    if kind == Some("cave") || kind == Some("dungeon") {
        draw_dark_instance(ctx, g, cw, ch, &to_sx, &to_sy);
        draw_light_bloom(ctx, g, 1.0, now_ms, &to_sx, &to_sy);
    }

    draw_particles(ctx, g, &to_sx, &to_sy, false);
    draw_particles(ctx, g, &to_sx, &to_sy, true);
    draw_stick_and_gauge(ctx, g, cw, ch, &to_sx, &to_sy);
}

/// 室内オブジェクト1個の描画（洞窟の鉱脈・宝箱と遺跡の扉・宝箱は図形、
/// それ以外はスプライト）。
fn draw_interior_object(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    o: &crate::wb_lobby::LobbyObj,
    ox: f64,
    oy: f64,
    now_ms: f64,
) {
    let sx = ox + o.x as f64 * TILE;
    let sy = oy + o.y as f64 * TILE;
    let kind = parse_instance_space(&g.space).map(|p| p.kind);
    let now = js_sys::Date::now();
    if kind == Some("cave") {
        // 鉱脈: 枯渇中は描かない。岩の下地＋鉱石色の多角形。
        if let Some(vein) = g
            .cave
            .as_ref()
            .and_then(|c| c.veins.iter().find(|v| (v.x, v.y) == (o.x, o.y)))
        {
            let taken = g.instance_state.cave_veins.get(&vein.key).copied();
            let def = crate::wb_objects::special_object_by_id(vein.object_id);
            let ready = def
                .map(|d| crate::wb_objects::object_respawned(d, taken, now))
                .unwrap_or(true);
            if !ready {
                return;
            }
            let color = match vein.object_id {
                "coal_vein" => "#3a3a42",
                "copper_vein" => "#c47b4a",
                "rare_vein" => "#e8c85a",
                "crystal_cluster" => "#9fe8ff",
                "mithril_vein" => "#b9f2d8",
                _ => "#e8c85a",
            };
            ctx.set_fill_style_str("#55565f");
            ctx.fill_rect(sx + 3.0, sy + 8.0, TILE - 6.0, TILE - 10.0);
            ctx.set_fill_style_str(color);
            ctx.begin_path();
            ctx.move_to(sx + TILE * 0.3, sy + TILE * 0.55);
            ctx.line_to(sx + TILE * 0.5, sy + TILE * 0.3);
            ctx.line_to(sx + TILE * 0.7, sy + TILE * 0.55);
            ctx.line_to(sx + TILE * 0.55, sy + TILE * 0.75);
            ctx.line_to(sx + TILE * 0.38, sy + TILE * 0.72);
            ctx.close_path();
            ctx.fill();
            // 採掘者には金の枠が脈打つ。
            if g.profile.as_ref().and_then(|p| p.role.as_deref()) == Some("miner") {
                let alpha = 0.35 + 0.25 * (now_ms / 240.0).sin();
                ctx.set_stroke_style_str(&format!("rgba(255,210,62,{alpha:.3})"));
                ctx.set_line_width(2.0);
                ctx.stroke_rect(sx + 2.5, sy + 2.5, TILE - 5.0, TILE - 5.0);
            }
            return;
        }
        if o.sprite == "cave_chest" {
            let opened = g.instance_state.cave_chest > 0.0
                && now - g.instance_state.cave_chest < crate::wb_instances::CAVE_CHEST_RESPAWN_MS;
            ctx.set_fill_style_str(if opened { "#5d4020" } else { "#8a5a2b" });
            ctx.fill_rect(sx + 4.0, sy + 12.0, TILE - 8.0, TILE - 16.0);
            ctx.set_fill_style_str("#e8c85a");
            ctx.fill_rect(sx + 4.0, sy + 18.0, TILE - 8.0, 4.0);
            return;
        }
    }
    if kind == Some("ruins") {
        if o.sprite == "gold_door" {
            // 開扉済みは描かない（idx は doors の並びで引く）。
            let idx = g
                .ruins
                .as_ref()
                .and_then(|r| r.doors.iter().find(|(_, x, y)| (*x, *y) == (o.x, o.y)))
                .map(|(idx, _, _)| *idx);
            if let Some(idx) = idx {
                if g.instance_state.ruins_doors.get(&idx.to_string()) == Some(&true) {
                    return;
                }
            }
            ctx.set_fill_style_str("#7a6420");
            ctx.fill_rect(sx + 3.0, sy + 2.0, TILE - 6.0, TILE - 4.0);
            ctx.set_fill_style_str("#e8c85a");
            ctx.fill_rect(sx + 3.0, sy + 8.0, TILE - 6.0, 4.0);
            ctx.begin_path();
            let _ = ctx.arc(
                sx + TILE - 12.0,
                sy + TILE / 2.0,
                3.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
            return;
        }
        if o.sprite == "ruins_chest" {
            let chest = g
                .ruins
                .as_ref()
                .and_then(|r| r.chests.iter().find(|c| (c.x, c.y) == (o.x, o.y)));
            let (opened, main) = match chest {
                Some(c) => (
                    g.instance_state.ruins_chests.get(&c.idx.to_string()) == Some(&true),
                    c.main,
                ),
                None => (false, false),
            };
            ctx.set_fill_style_str(if opened { "#5d5040" } else { "#6e5a43" });
            ctx.fill_rect(sx + 4.0, sy + 12.0, TILE - 8.0, TILE - 16.0);
            ctx.set_fill_style_str(if main { "#e8c85a" } else { "#b9a888" });
            ctx.fill_rect(sx + 4.0, sy + 18.0, TILE - 8.0, 4.0);
            return;
        }
    }
    draw_lobby_sprite(
        ctx,
        g,
        o.sprite,
        sx,
        sy,
        o.w as f64 * TILE,
        o.h as f64 * TILE,
    );
}

/// 洞窟/ダンジョンの闇（オフスクリーンに放射グラデーションを塗り、
/// 設置光源の穴を抜いて重ねる）。
fn draw_dark_instance(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    cw: f64,
    ch: f64,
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
    let radius = player_light_radius(g) * TILE;
    let (sx, sy) = (to_sx(g.x), to_sy(g.y));
    if let Ok(grad) = dctx.create_radial_gradient(sx, sy, radius * 0.55, sx, sy, radius) {
        grad.add_color_stop(0.0, "rgba(5,6,14,0)").ok();
        grad.add_color_stop(1.0, "rgba(5,6,14,0.93)").ok();
        dctx.set_fill_style_canvas_gradient(&grad);
        dctx.fill_rect(0.0, 0.0, cw, ch);
    }
    // 設置光源の穴。
    dctx.set_global_composite_operation("destination-out").ok();
    let x0 = (g.cam_x - cw / TILE / 2.0).floor() as i64 - 12;
    let x1 = (g.cam_x + cw / TILE / 2.0).floor() as i64 + 12;
    let y0 = (g.cam_y - ch / TILE / 2.0).floor() as i64 - 12;
    let y1 = (g.cam_y + ch / TILE / 2.0).floor() as i64 + 12;
    for (lx, ly, r_tiles, _) in placed_lights(g, x0, x1, y0, y1) {
        let r = r_tiles * TILE;
        let (hx, hy) = (to_sx(lx as f64 + 0.5), to_sy(ly as f64 + 0.5));
        if let Ok(grad) = dctx.create_radial_gradient(hx, hy, r * 0.4, hx, hy, r) {
            grad.add_color_stop(0.0, "rgba(0,0,0,0.95)").ok();
            grad.add_color_stop(1.0, "rgba(0,0,0,0)").ok();
            dctx.set_fill_style_canvas_gradient(&grad);
            dctx.begin_path();
            let _ = dctx.arc(hx, hy, r, 0.0, std::f64::consts::TAU);
            dctx.fill();
        }
    }
    dctx.set_global_composite_operation("source-over").ok();
    let _ = ctx.draw_image_with_html_canvas_element(dark, 0.0, 0.0);
}

/// スティックとスタミナゲージ（ワールド・室内共通の HUD 部品）。
fn draw_stick_and_gauge(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    cw: f64,
    ch: f64,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
) {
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

/// ワールド描画（地形 → 構造物 → プレイヤー → 夜 → ティント → HUD）。
fn draw_world(ctx: &CanvasRenderingContext2d, g: &Game, cw: f64, ch: f64, now_ms: f64) {
    let to_sx = |wx: f64| ((wx - g.cam_x) * TILE + cw / 2.0).round();
    let to_sy = |wy: f64| ((wy - g.cam_y) * TILE + ch / 2.0).round();

    // 地形（原点スナップで並べる。タイル上書きの実効地形が優先）。
    ctx.set_image_smoothing_enabled(false);
    let x0 = (g.cam_x - cw / 2.0 / TILE).floor() as i64 - 1;
    let x1 = (g.cam_x + cw / 2.0 / TILE).floor() as i64 + 1;
    let y0 = (g.cam_y - ch / 2.0 / TILE).floor() as i64 - 1;
    let y1 = (g.cam_y + ch / 2.0 / TILE).floor() as i64 + 1;
    let origin_x = to_sx(x0 as f64);
    let origin_y = to_sy(y0 as f64);
    let now_date = js_sys::Date::now();
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let id = effective_tile(&g.overrides, tx, ty, now_date);
            let px = origin_x + (tx - x0) as f64 * TILE;
            let py = origin_y + (ty - y0) as f64 * TILE;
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

    // タイル上書き（畑・作物・切り株・設置ブロック・看板・ひび割れ）。
    draw_overrides(ctx, g, x0, x1, y0, y1, origin_x, origin_y, now_ms);

    // 構造物（決定的配置。原本の図形描画＋近接時の名前ラベル）。
    let cx0 = x0.div_euclid(32);
    let cx1 = x1.div_euclid(32);
    let cy0 = y0.div_euclid(32);
    let cy1 = y1.div_euclid(32);
    for cy in cy0..=cy1 {
        for cx in cx0..=cx1 {
            for s in structures_for_chunk(MAP_SEED, cx, cy) {
                draw_structure(ctx, &s, to_sx(s.x as f64), to_sy(s.y as f64), g);
            }
        }
    }

    // 首都マーカー（城壁と国の旗）。
    for nation in &g.nations.nations {
        let (wx, wy) = (nation.capital.0 as f64 + 0.5, nation.capital.1 as f64 + 1.0);
        if (wx - g.cam_x).abs() > cw / TILE / 2.0 + 2.0
            || (wy - g.cam_y).abs() > ch / TILE / 2.0 + 2.0
        {
            continue;
        }
        draw_capital(ctx, to_sx(wx), to_sy(wy), &nation.color);
    }

    // 地形アクセント（水面のシマーと雨の水紋）。
    draw_world_accents(ctx, g, x0, x1, y0, y1, origin_x, origin_y, now_ms);

    // モブ群（y 順で奥行き感、プレイヤーより先に描く。バッチCH）。
    {
        let mut mob_list: Vec<&MobRuntime> = g.mobs.values().collect();
        mob_list.sort_by(|a, b| a.wy.partial_cmp(&b.wy).unwrap_or(std::cmp::Ordering::Equal));
        for rt in mob_list {
            draw_mob(ctx, g, rt, &to_sx, &to_sy);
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
                swim: g.is_water_here(track.rx, track.ry),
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
            swim: g.is_water_here(g.x, g.y),
            name: None,
            sit: false,
        },
    ));
    draw_list.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    for (_, p) in &draw_list {
        draw_avatar(ctx, g, p, now_ms);
    }

    // 夜の暗転（暗幕にプレイヤーと設置光源の光を抜く）→ 雰囲気ティント
    // → 設置光源のブルーム → パーティクル（drawLightingAndAtmosphere 相当）。
    let unix = js_sys::Date::now() / 1000.0;
    let phase = phase_at_time(unix);
    let night = night_amount(phase);
    let (_, rain_strength) = weather_blend_at(unix);
    if night > 0.01 {
        draw_night(ctx, g, cw, ch, night, &to_sx, &to_sy);
    }
    if let Some((rgb, alpha)) = atmosphere_tint_for(phase, rain_strength) {
        ctx.set_fill_style_str(&format!("rgba({rgb},{alpha:.3})"));
        ctx.fill_rect(0.0, 0.0, cw, ch);
    }
    if night > 0.15 {
        draw_light_bloom(ctx, g, night, now_ms, &to_sx, &to_sy);
    }
    draw_particles(ctx, g, &to_sx, &to_sy, false);
    draw_particles(ctx, g, &to_sx, &to_sy, true);

    draw_stick_and_gauge(ctx, g, cw, ch, &to_sx, &to_sy);
}

/// プレイヤーの明かり半径（所持品: ランプ 9 / 松明 6 / 素 2.5）。
fn player_light_radius(g: &Game) -> f64 {
    let has = |id: &str| {
        g.profile
            .as_ref()
            .map(|p| p.items.get(id).copied().unwrap_or(0) > 0)
            .unwrap_or(false)
    };
    light_radius_tiles(has("lamp"), has("torch"))
}

/// 画面内の設置光源（タイル座標・半径・seed）を集める。
fn placed_lights(g: &Game, x0: i64, x1: i64, y0: i64, y1: i64) -> Vec<(i64, i64, f64, String)> {
    let now = js_sys::Date::now();
    let mut out = Vec::new();
    for (key, ov) in &g.overrides {
        if !is_override_active(Some(ov), now) {
            continue;
        }
        let Some(block) = &ov.block else { continue };
        let radius = placed_light_radius_tiles(&block.item_id);
        if radius <= 0.0 {
            continue;
        }
        let mut parts = key.split(',');
        let (Some(lx), Some(ly)) = (
            parts.next().and_then(|s| s.parse::<i64>().ok()),
            parts.next().and_then(|s| s.parse::<i64>().ok()),
        ) else {
            continue;
        };
        if lx < x0 || lx > x1 || ly < y0 || ly > y1 {
            continue;
        }
        out.push((lx, ly, radius, block.item_id.clone()));
    }
    out
}

/// 夜の暗幕（暗幕キャンバスにプレイヤーと設置光源の光を destination-out
/// で抜いてから重ねる。プレイヤーの半径は所持品で変わる）。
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
    let hole = |dctx: &CanvasRenderingContext2d, sx: f64, sy: f64, r_tiles: f64| {
        let r = r_tiles * TILE;
        if let Ok(grad) = dctx.create_radial_gradient(sx, sy, r * 0.4, sx, sy, r) {
            grad.add_color_stop(0.0, "rgba(0,0,0,0.95)").ok();
            grad.add_color_stop(1.0, "rgba(0,0,0,0)").ok();
            dctx.set_fill_style_canvas_gradient(&grad);
            dctx.begin_path();
            let _ = dctx.arc(sx, sy, r, 0.0, std::f64::consts::TAU);
            dctx.fill();
        }
    };
    // プレイヤーの光（ランプ 9 / 松明 6 / 素 2.5 タイル）。
    hole(&dctx, to_sx(g.x), to_sy(g.y), player_light_radius(g));
    // 設置光源の穴。
    let x0 = (g.cam_x - cw / TILE / 2.0).floor() as i64 - 12;
    let x1 = (g.cam_x + cw / TILE / 2.0).floor() as i64 + 12;
    let y0 = (g.cam_y - ch / TILE / 2.0).floor() as i64 - 12;
    let y1 = (g.cam_y + ch / TILE / 2.0).floor() as i64 + 12;
    for (lx, ly, radius, _) in placed_lights(g, x0, x1, y0, y1) {
        hole(
            &dctx,
            to_sx(lx as f64 + 0.5),
            to_sy(ly as f64 + 0.5),
            radius,
        );
    }
    dctx.set_global_composite_operation("source-over").ok();
    let _ = ctx.draw_image_with_html_canvas_element(dark, 0.0, 0.0);
}

/// 設置光源の暖色ブルーム（lighter 合成、揺らぎ付き）。
/// プレイヤー自身の光源（lamp > torch）も seed=7 で描く。
fn draw_light_bloom(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    light_mul: f64,
    now_ms: f64,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
) {
    let t = now_ms / 1000.0;
    ctx.set_global_composite_operation("lighter").ok();
    let bloom = |ctx: &CanvasRenderingContext2d,
                 sx: f64,
                 sy: f64,
                 item_id: &str,
                 seed: f64,
                 r_tiles: f64| {
        let Some((rgb, core, strength)) = placed_light_glow_color(item_id) else {
            return;
        };
        let flicker = torch_light_flicker(t, seed);
        let r = r_tiles * TILE * 0.72 * flicker;
        let a = strength * light_mul * (0.9 + 0.1 * flicker);
        if let Ok(grad) = ctx.create_radial_gradient(sx, sy, 0.0, sx, sy, r) {
            grad.add_color_stop(0.0, &format!("rgba({core},{:.3})", a))
                .ok();
            grad.add_color_stop(0.5, &format!("rgba({rgb},{:.3})", a * 0.45))
                .ok();
            grad.add_color_stop(1.0, &format!("rgba({rgb},0)")).ok();
            ctx.set_fill_style_canvas_gradient(&grad);
            ctx.begin_path();
            let _ = ctx.arc(sx, sy, r, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }
    };
    let x0 = (g.cam_x - 40.0).floor() as i64;
    let x1 = (g.cam_x + 40.0).floor() as i64;
    let y0 = (g.cam_y - 40.0).floor() as i64;
    let y1 = (g.cam_y + 40.0).floor() as i64;
    for (lx, ly, radius, item_id) in placed_lights(g, x0, x1, y0, y1) {
        let seed = (lx * 31 + ly * 17) as f64;
        bloom(
            ctx,
            to_sx(lx as f64 + 0.5),
            to_sy(ly as f64 + 0.5),
            &item_id,
            seed,
            radius,
        );
    }
    // プレイヤー自身の光源。
    if let Some(profile) = &g.profile {
        let own = if profile.items.get("lamp").copied().unwrap_or(0) > 0 {
            Some("lamp")
        } else if profile.items.get("torch").copied().unwrap_or(0) > 0 {
            Some("torch")
        } else {
            None
        };
        if let Some(item_id) = own {
            let radius = placed_light_radius_tiles(item_id);
            bloom(ctx, to_sx(g.x), to_sy(g.y), item_id, 7.0, radius);
        }
    }
    ctx.set_global_composite_operation("source-over").ok();
}

/// ひび割れの折れ線（タイル内 0..1 の相対座標、原本 BLOCK_CRACK_LINES）。
const BLOCK_CRACK_LINES: &[[(f64, f64); 4]; 3] = &[
    [(0.16, 0.08), (0.34, 0.3), (0.29, 0.5), (0.47, 0.68)],
    [(0.86, 0.18), (0.66, 0.38), (0.73, 0.56), (0.56, 0.8)],
    [(0.18, 0.86), (0.42, 0.7), (0.6, 0.88), (0.82, 0.74)],
];

/// ひび割れ描画（残り HP 割合で段階が増える。形はタイル座標で決定的）。
fn draw_block_cracks(
    ctx: &CanvasRenderingContext2d,
    bx: f64,
    by: f64,
    tx: i64,
    ty: i64,
    hp_frac: f64,
) {
    let dmg = 1.0 - hp_frac;
    if dmg <= 0.0 {
        return;
    }
    let stage = if dmg < 0.34 {
        1usize
    } else if dmg < 0.67 {
        2
    } else {
        3
    };
    let jitter =
        (((tx as f64 * 127.1 + ty as f64 * 311.7).sin() * 43758.5453).abs() % 1.0 - 0.5) * 0.07;
    ctx.save();
    ctx.set_stroke_style_str(&format!("rgba(14,10,8,{:.3})", 0.34 + 0.18 * stage as f64));
    ctx.set_line_width(1.3);
    ctx.set_line_join("round");
    for line in BLOCK_CRACK_LINES.iter().take(stage) {
        ctx.begin_path();
        for (j, (lx, ly)) in line.iter().enumerate() {
            let px = bx + (lx + jitter) * TILE;
            let py = by + (ly + jitter) * TILE;
            if j == 0 {
                ctx.move_to(px, py);
            } else {
                ctx.line_to(px, py);
            }
        }
        ctx.stroke();
    }
    ctx.restore();
}

/// タイル上書きの描画（畑・作物・切り株・設置ブロック・装飾・看板）。
#[allow(clippy::too_many_arguments)]
fn draw_overrides(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    x0: i64,
    x1: i64,
    y0: i64,
    y1: i64,
    origin_x: f64,
    origin_y: f64,
    now_ms: f64,
) {
    let now = js_sys::Date::now();
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let Some(ov) = g.overrides.get(&tile_key(tx, ty)) else {
                continue;
            };
            if !is_override_active(Some(ov), now) {
                continue;
            }
            let bx = origin_x + (tx - x0) as f64 * TILE;
            let by = origin_y + (ty - y0) as f64 * TILE;
            // 畑・切り株・作物。
            if ov.farmland == Some(true) {
                match g.farm_imgs.get("farmland") {
                    Some(img) if tex_ready(img) => {
                        let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                            img, bx, by, TILE, TILE,
                        );
                    }
                    _ => {
                        ctx.set_fill_style_str("#8a5a2b");
                        ctx.fill_rect(bx, by, TILE, TILE);
                    }
                }
            }
            if ov.stump == Some(true) {
                if let Some(img) = g.farm_imgs.get("stump") {
                    if tex_ready(img) {
                        let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                            img, bx, by, TILE, TILE,
                        );
                    }
                }
            }
            if let Some(Some(crop)) = &ov.crop {
                let stage = crop_stage(crop, now);
                if let Some(img) = g.farm_imgs.get(&format!("crop{stage}")) {
                    if tex_ready(img) {
                        let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                            img, bx, by, TILE, TILE,
                        );
                    }
                }
            }
            // 地形（岩・木）のひび割れ。
            if ov.hp.is_some() {
                let eff = effective_tile(&g.overrides, tx, ty, now);
                let frac = terrain_hp_fraction(ov, eff);
                draw_block_cracks(ctx, bx, by, tx, ty, frac);
            }
            // 設置ブロック。
            if let Some(block) = &ov.block {
                draw_placed_block(ctx, g, ov, block, bx, by, tx, ty, now_ms);
            }
            // 装飾（植木鉢の花）と展示品。
            if let Some(deco) = &ov.deco {
                if let Some(img) = g.item_imgs.get(deco) {
                    if tex_ready(img) {
                        let s = TILE * 0.55;
                        let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                            img,
                            bx + (TILE - s) / 2.0,
                            by + TILE * 0.06,
                            s,
                            s,
                        );
                    }
                }
            }
            if let Some(display) = &ov.display {
                if let Some(img) = g.item_imgs.get(display) {
                    if tex_ready(img) {
                        let s = TILE * 0.6;
                        let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                            img,
                            bx + (TILE - s) / 2.0,
                            by + TILE * 0.02,
                            s,
                            s,
                        );
                    }
                }
            }
            // 看板の文面。
            if let Some(text) = &ov.sign_text {
                if !text.is_empty() {
                    ctx.set_font("bold 10px sans-serif");
                    let w = (text_w(ctx, text) + 8.0).min(TILE - 2.0);
                    ctx.set_fill_style_str("rgba(20,14,8,0.72)");
                    ctx.fill_rect(bx + (TILE - w) / 2.0, by + TILE * 0.3, w, 14.0);
                    ctx.set_fill_style_str("#ffe9b8");
                    ctx.set_text_align("center");
                    let _ = ctx.fill_text_with_max_width(
                        text,
                        bx + TILE / 2.0,
                        by + TILE * 0.3 + 10.0,
                        TILE - 4.0,
                    );
                }
            }
        }
    }
}

/// 設置ブロック1個の描画（アイコン・平置き・門・ポップ・ひび割れ）。
#[allow(clippy::too_many_arguments)]
fn draw_placed_block(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    ov: &TileOverride,
    block: &crate::wb_tiles::PlacedBlock,
    bx: f64,
    by: f64,
    tx: i64,
    ty: i64,
    now_ms: f64,
) {
    let item_id = &block.item_id;
    let is_floor = crate::wb_items::is_floor_item(item_id);
    let flat = is_floor && item_id != "rug" && item_id != "bridge_block";
    let gate_open = crate::wb_items::is_gate_item(item_id) && ov.gate_open == Some(true);
    // 出現ポップ（初見時刻を記録し 240ms で膨らむ。平置きは等倍）。
    let ps = if flat {
        1.0
    } else {
        let key = tile_key(tx, ty);
        let started = {
            let mut pops = g.pops.borrow_mut();
            *pops.entry(key).or_insert(now_ms)
        };
        pop_scale(pop_progress(started, now_ms, 240.0))
    };
    let img = g.item_imgs.get(item_id);
    match img {
        Some(img) if tex_ready(img) => {
            if flat {
                let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                    img,
                    bx + 2.0,
                    by + TILE * 0.36,
                    TILE - 4.0,
                    TILE * 0.6,
                );
            } else if gate_open {
                let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                    img,
                    bx,
                    by,
                    TILE * 0.28,
                    TILE,
                );
            } else {
                let s = TILE * ps;
                let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                    img,
                    bx + (TILE - s) / 2.0,
                    by + TILE - s,
                    s,
                    s,
                );
            }
        }
        _ => {
            // アイコンが無いアイテムは平色の矩形。
            if flat {
                ctx.set_fill_style_str(if item_id == "rug" {
                    "#8a4a56"
                } else {
                    "#7a6a55"
                });
                ctx.fill_rect(bx + 2.0, by + TILE * 0.36, TILE - 4.0, TILE * 0.6);
            } else if gate_open {
                ctx.set_fill_style_str("#8a6a42");
                ctx.fill_rect(bx, by, TILE * 0.28, TILE);
            } else {
                ctx.set_fill_style_str("#9a7b4f");
                let s = TILE * ps;
                ctx.fill_rect(bx + (TILE - s) / 2.0, by + TILE - s, s, s);
            }
        }
    }
    // HP のあるブロックはひび割れ（満タンなら内部で無描画）。
    if block.hp.is_some() || block.fort.is_some() {
        let frac = crate::wb_items::block_hp_fraction(item_id, block.hp, block.fort);
        draw_block_cracks(ctx, bx, by, tx, ty, frac);
    }
}

/// 地形アクセント（水面のシマーと雨の水紋、drawWorldEnvironmentalAccents）。
#[allow(clippy::too_many_arguments)]
fn draw_world_accents(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    x0: i64,
    x1: i64,
    y0: i64,
    y1: i64,
    origin_x: f64,
    origin_y: f64,
    now_ms: f64,
) {
    let t = now_ms / 1000.0;
    let now = js_sys::Date::now();
    ctx.set_line_width(2.0);
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let id = effective_tile(&g.overrides, tx, ty, now);
            if id != T_WATER {
                continue;
            }
            if ((tx * 73856093) ^ (ty * 19349663)) & 3 != 0 {
                continue;
            }
            let phase = t + tx as f64 * 0.9 + ty as f64 * 1.3;
            let alpha = 0.14 + 0.14 * phase.sin();
            if alpha <= 0.08 {
                continue;
            }
            let bx = origin_x + (tx - x0) as f64 * TILE;
            let by = origin_y + (ty - y0) as f64 * TILE;
            let sx = bx + (0.28 + 0.12 * (phase * 0.7).sin()) * TILE;
            let sy = by + 0.45 * TILE;
            ctx.set_stroke_style_str(&format!("rgba(220,248,255,{alpha:.3})"));
            ctx.begin_path();
            ctx.move_to(sx, sy);
            ctx.line_to(sx + TILE * 0.3, sy);
            ctx.stroke();
        }
    }
    // 雨の水紋（140ms スロットごとの決定的配置、最大10個）。
    let (_, rain_strength) = weather_blend_at(t);
    if rain_strength > 0.25 {
        let slot = (now_ms / 140.0).floor();
        ctx.set_stroke_style_str("#cdeeff");
        ctx.set_line_width(1.5);
        for i in 0..10 {
            let seed = slot * 31.0 + i as f64 * 17.0;
            let fx = (seed * 12.9898).sin().abs();
            let fy = (seed * 78.233).sin().abs();
            let wx = g.cam_x + (fx - 0.5) * (x1 - x0) as f64;
            let wy = g.cam_y + (fy - 0.5) * (y1 - y0) as f64;
            if effective_tile(&g.overrides, wx.floor() as i64, wy.floor() as i64, now) != T_WATER {
                continue;
            }
            let k = ((now_ms / 140.0) % 1.0 + i as f64 / 10.0) % 1.0;
            let px = origin_x + (wx - x0 as f64) * TILE;
            let py = origin_y + (wy - y0 as f64) * TILE;
            ctx.set_global_alpha((1.0 - k) * 0.38 * rain_strength);
            ctx.begin_path();
            let _ = ctx.ellipse(
                px,
                py,
                TILE * 0.3 * k + 2.0,
                TILE * 0.13 * k + 1.0,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.stroke();
        }
        ctx.set_global_alpha(1.0);
    }
}

/// パーティクルの描画（shape ごとの描き分け、drawParticleEnhanced）。
/// glow_pass=true では glow 形状だけ、false ではそれ以外を描く。
fn draw_particles(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    glow_pass: bool,
) {
    for p in &g.fx.particles {
        let is_glow = p.shape == "glow";
        if is_glow != glow_pass {
            continue;
        }
        let ratio = crate::wb_fx::fx_life_ratio(p);
        if ratio <= 0.0 {
            continue;
        }
        let sx = to_sx(p.x);
        let sy = to_sy(p.y);
        let size = p.size * TILE;
        ctx.save();
        let _ = ctx.translate(sx, sy);
        let _ = ctx.rotate(p.rot);
        match p.shape {
            "snow" => {
                ctx.set_global_alpha(0.85 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size, 0.0, std::f64::consts::TAU);
                ctx.fill();
            }
            "leaf" => {
                ctx.set_global_alpha(0.9 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.begin_path();
                let _ = ctx.ellipse(0.0, 0.0, size, size * 0.55, 0.0, 0.0, std::f64::consts::TAU);
                ctx.fill();
            }
            "spark" => {
                // 雨粒: 落下方向の細い線。
                ctx.set_global_alpha(0.7 * ratio);
                ctx.set_stroke_style_str(p.color);
                ctx.set_line_width(1.5);
                ctx.begin_path();
                ctx.move_to(0.0, -size * 2.2);
                ctx.line_to(0.0, size * 0.6);
                ctx.stroke();
            }
            "glow" => {
                ctx.set_global_alpha(0.55 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size * 1.6, 0.0, std::f64::consts::TAU);
                ctx.fill();
                ctx.set_global_alpha(0.9 * ratio);
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size * 0.6, 0.0, std::f64::consts::TAU);
                ctx.fill();
            }
            _ => {
                ctx.set_global_alpha(0.8 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.fill_rect(-size / 2.0, -size / 2.0, size, size);
            }
        }
        ctx.restore();
    }
    ctx.set_global_alpha(1.0);
}

/// 構造物の描画（原本どおり: 入口は石の矩形＋黒いアーチ、それ以外は
/// 石ブロック＋上帯。プレイヤーが5タイル以内なら名前ラベルを出す）。
/// sx, sy はタイル左上。
fn draw_structure(
    ctx: &CanvasRenderingContext2d,
    s: &crate::wb_mapgen::PlacedStructure,
    sx: f64,
    sy: f64,
    g: &Game,
) {
    let def = crate::wb_mapgen::STRUCTURES
        .iter()
        .find(|d| d.id == s.structure_id);
    let Some(def) = def else { return };
    if def.kind == "entrance" {
        ctx.set_fill_style_str("#4a4a55");
        ctx.fill_rect(sx + 2.0, sy + 4.0, TILE - 4.0, TILE - 4.0);
        ctx.set_fill_style_str("#0a0a10");
        ctx.begin_path();
        let _ = ctx.arc(
            sx + TILE / 2.0,
            sy + TILE - 6.0,
            TILE * 0.26,
            std::f64::consts::PI,
            std::f64::consts::TAU,
        );
        ctx.fill();
        ctx.fill_rect(
            sx + TILE / 2.0 - TILE * 0.26,
            sy + TILE - 6.0,
            TILE * 0.52,
            6.0,
        );
    } else {
        ctx.set_fill_style_str("rgba(120,116,100,0.9)");
        ctx.fill_rect(sx + 3.0, sy + 6.0, TILE - 6.0, TILE - 6.0);
        ctx.set_fill_style_str("rgba(90,86,70,0.9)");
        ctx.fill_rect(sx + 3.0, sy + 6.0, TILE - 6.0, 6.0);
    }
    // 名前ラベル（5タイル以内）。
    let dx = s.x as f64 + 0.5 - g.x;
    let dy = s.y as f64 + 0.5 - g.y;
    if dx.hypot(dy) <= 5.0 {
        ctx.set_font("11px sans-serif");
        let w = text_w(ctx, def.name) + 10.0;
        let lx = sx + TILE / 2.0 - w / 2.0;
        let ly = sy - 16.0;
        ctx.set_fill_style_str("rgba(10,10,14,0.65)");
        ctx.fill_rect(lx, ly, w, 14.0);
        ctx.set_fill_style_str("#fff");
        ctx.set_text_align("center");
        let _ = ctx.fill_text(def.name, sx + TILE / 2.0, ly + 11.0);
    }
}

/// 首都の描画（足元の影＋城壁＋胸壁＋国の色の旗）。
/// sx, sy は (capital + 0.5, capital + 1) の画面位置。
fn draw_capital(ctx: &CanvasRenderingContext2d, sx: f64, sy: f64, color: &str) {
    ctx.set_fill_style_str("rgba(20,30,16,0.30)");
    ctx.begin_path();
    let _ = ctx.ellipse(
        sx,
        sy,
        TILE * 0.34,
        TILE * 0.12,
        0.0,
        0.0,
        std::f64::consts::TAU,
    );
    ctx.fill();
    let w = TILE * 0.52;
    let h = TILE * 0.62;
    ctx.set_fill_style_str("#9aa0a6");
    ctx.fill_rect(sx - w / 2.0, sy - h, w, h);
    ctx.set_stroke_style_str("rgba(30,34,38,0.8)");
    ctx.set_line_width(1.0);
    ctx.stroke_rect(sx - w / 2.0, sy - h, w, h);
    ctx.set_fill_style_str("#878d94");
    for i in 0..3 {
        let bw = w / 5.0;
        ctx.fill_rect(sx - w / 2.0 + i as f64 * (w / 3.0), sy - h - 4.0, bw, 5.0);
    }
    // 旗竿と旗。
    ctx.set_stroke_style_str("#4c4438");
    ctx.set_line_width(2.0);
    ctx.begin_path();
    ctx.move_to(sx, sy - h - 4.0);
    ctx.line_to(sx, sy - h - 16.0);
    ctx.stroke();
    ctx.set_fill_style_str(color);
    ctx.begin_path();
    ctx.move_to(sx, sy - h - 16.0);
    ctx.line_to(sx + 10.0, sy - h - 12.0);
    ctx.line_to(sx, sy - h - 8.0);
    ctx.close_path();
    ctx.fill();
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

/// アバター描画（原本 drawAvatar の移植。ネームプレートの枠色は
/// 所属国の色を使う）。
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
            let frame = g.nations.player_colors.get(&entry.id).map(|s| s.as_str());
            draw_name_plate(ctx, p, entry, size, sink, bob, frame);
        }
    }
}

/// ネームプレート（Discord マーク + 役職シンボル + 称号 + 名前 + 熟練ドット）。
#[allow(clippy::too_many_arguments)]
fn draw_name_plate(
    ctx: &CanvasRenderingContext2d,
    p: &DrawnPlayer,
    entry: &PresenceEntry,
    size: f64,
    sink: f64,
    bob: f64,
    frame_color: Option<&str>,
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
    // 枠色は所属国の色（playerNations）があればそれを使う。
    ctx.set_stroke_style_str(frame_color.unwrap_or("rgba(255,255,255,0.35)"));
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
    // 首都（国の色で 3×3）。
    for nation in &g.nations.nations {
        let (mx, my) = (
            to_map_x(nation.capital.0 as f64),
            to_map_y(nation.capital.1 as f64),
        );
        if mx < -3.0 || my < -3.0 || mx > 259.0 || my > 259.0 {
            continue;
        }
        mctx.set_fill_style_str(&nation.color);
        mctx.fill_rect(mx - 1.5, my - 1.5, 3.0, 3.0);
    }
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

// ---------------------------------------------------------------- バッチCH: モブ・HUD・チャット・パーティ・音響の統合

/// モブの行動を1フレーム進める。接触ダメージが発生したら
/// (mobId, アンカーx, アンカーy, 現在タイルx, 現在タイルy) を返す。
fn step_mobs(g: &mut Game, dt: f64, cw: f64, ch: f64) -> Option<(String, i64, i64, i64, i64)> {
    if dt <= 0.0 {
        return None;
    }
    let epoch = js_sys::Date::now();
    let is_night = is_night_phase(phase_at_time(epoch / 1000.0));
    let x0 = (g.cam_x - cw / 2.0 / TILE).floor() as i64 - 3;
    let x1 = (g.cam_x + cw / 2.0 / TILE).floor() as i64 + 3;
    let y0 = (g.cam_y - ch / 2.0 / TILE).floor() as i64 - 3;
    let y1 = (g.cam_y + ch / 2.0 / TILE).floor() as i64 + 3;
    // 原本と同じく 32 タイル窓単位で配置キャッシュを差し替える。
    let cache_key = format!(
        "{}:{}:{}:{}:{}",
        x0 >> 5,
        y0 >> 5,
        x1 >> 5,
        y1 >> 5,
        is_night as i32
    );
    if cache_key != g.mob_cache_key {
        g.mob_cache_key = cache_key;
        let placed = visible_mobs(crate::wb_mapgen::MAP_SEED, x0, y0, x1, y1, is_night);
        let keys: HashSet<String> = placed
            .iter()
            .map(|m| mob_key_of(&m.mob_id, m.x, m.y))
            .collect();
        g.mobs.retain(|k, _| keys.contains(k));
        for m in placed {
            if !g.mob_imgs.contains_key(&m.mob_id) {
                if let Some(src) = mob_sprite(&m.mob_id) {
                    let img = HtmlImageElement::new().expect("img");
                    img.set_src(src);
                    g.mob_imgs.insert(m.mob_id.clone(), img);
                }
            }
            let key = mob_key_of(&m.mob_id, m.x, m.y);
            g.mobs.entry(key).or_insert_with(|| MobRuntime {
                wx: m.x as f64 + 0.5,
                wy: m.y as f64 + 0.5,
                behavior: create_behavior_state(m.x as f64 + 0.5, m.y as f64 + 0.5),
                phase: js_sys::Math::random() * 6.0,
                face: 1,
                last_speed: 0.0,
                flee_until: 0.0,
                provoked_until: 0.0,
                placed: m.clone(),
            });
        }
    }
    let mut contact: Option<(String, i64, i64, i64, i64)> = None;
    let keys: Vec<String> = g.mobs.keys().cloned().collect();
    for key in keys {
        let (placed, wx, wy, behavior, flee_until, provoked_until) = {
            let rt = g.mobs.get(&key).unwrap();
            (
                rt.placed.clone(),
                rt.wx,
                rt.wy,
                rt.behavior.clone(),
                rt.flee_until,
                rt.provoked_until,
            )
        };
        let Some(def) = mob_by_id(&placed.mob_id) else {
            continue;
        };
        let state = g.mob_states.get(&key);
        let (hp, alive) = mob_hp_now(def, state, epoch);
        if !alive {
            g.mobs.remove(&key);
            continue;
        }
        let frozen = state
            .and_then(|s| s.frozen_until)
            .map(|u| u > epoch)
            .unwrap_or(false);
        let mut rng = || js_sys::Math::random();
        let bout = step_mob_behavior(
            &behavior,
            BehaviorInput {
                def,
                now: epoch,
                pos: (wx, wy),
                anchor: (placed.x as f64 + 0.5, placed.y as f64 + 0.5),
                player: Some((g.x, g.y)),
                fleeing: epoch < flee_until,
                provoked: epoch < provoked_until,
                frozen,
                hp_frac: hp as f64 / def.hp as f64,
                rng: &mut rng,
            },
        );
        let rt = g.mobs.get_mut(&key).unwrap();
        rt.behavior = bout.state;
        if let Some((tx, ty)) = bout.teleport {
            rt.wx = tx;
            rt.wy = ty;
        }
        let (tx, ty) = bout.target;
        let speed = bout.speed;
        let dx = tx - rt.wx;
        let dy = ty - rt.wy;
        let dist_t = dx.hypot(dy);
        let stop_at = if rt.behavior.mode == crate::wb_mobs::MobMode::Chase {
            0.85
        } else {
            0.03
        };
        rt.last_speed = 0.0;
        if dist_t > stop_at && speed > 0.0 {
            let step = (dist_t - stop_at).min(speed * dt);
            rt.wx += dx / dist_t * step;
            rt.wy += dy / dist_t * step;
            rt.phase = crate::wb_daynight::advance_walk_phase(rt.phase, speed, dt);
            rt.last_speed = speed;
            if dx < -0.02 {
                rt.face = -1;
            } else if dx > 0.02 {
                rt.face = 1;
            }
        }
        // 接触ダメージ（ダメージ適用はサーバーの vitals が正）。
        let cur = PlacedMob {
            mob_id: placed.mob_id.clone(),
            x: rt.wx.floor() as i64,
            y: rt.wy.floor() as i64,
            biome: placed.biome,
            size: placed.size,
        };
        let hostile = def.temperament == crate::wb_mobs::MobTemperament::Hostile
            || (def.temperament == crate::wb_mobs::MobTemperament::Neutral
                && epoch < provoked_until);
        if hostile
            && contact.is_none()
            && mob_distance(g.x.floor() as i64, g.y.floor() as i64, &cur) == 0
            && epoch - g.last_contact_at >= 1000.0
        {
            g.last_contact_at = epoch;
            let (kx, ky) = knockback_target(&cur, (g.x, g.y), 1.2);
            g.x = kx;
            g.y = ky;
            contact = Some((placed.mob_id.clone(), placed.x, placed.y, cur.x, cur.y));
        }
    }
    contact
}

/// バイタル応答（profile / died / respawn）を反映する。
fn apply_vitals_response(game: &Rc<RefCell<Game>>, data: &Value) {
    if let Some(pv) = data.get("profile") {
        game.borrow_mut().player_profile = Some(parse_profile(pv));
    }
    // 死亡時はリスポーン地点へ戻す（原本 applyVitalsResult の respawn 処理）。
    if data.get("died").and_then(|d| d.as_bool()) == Some(true) {
        if let Some(r) = data.get("respawn") {
            if let (Some(x), Some(y)) = (
                r.get("x").and_then(|n| n.as_f64()),
                r.get("y").and_then(|n| n.as_f64()),
            ) {
                let (fx, fy) = find_free_near(x, y, true);
                let mut g = game.borrow_mut();
                g.x = fx;
                g.y = fy;
                g.cam_x = fx;
                g.cam_y = fy;
            }
        }
    }
}

/// バイタルの定期精算（原本: 15 秒間隔で action:"sync"）。
fn post_vitals_sync(game: &Rc<RefCell<Game>>) {
    let (px, py) = {
        let g = game.borrow();
        (g.x, g.y)
    };
    let game = game.clone();
    spawn_local(async move {
        if let Some((200, data)) = fetch_send(
            "POST",
            "/api/worldbox/vitals",
            Some(json!({ "action": "sync", "px": px, "py": py, "space": "world" })),
            false,
        )
        .await
        {
            apply_vitals_response(&game, &data);
        }
    });
}

/// モブ接触ダメージの申告（原本 postMobDamage）。
fn post_mob_damage(game: &Rc<RefCell<Game>>, hit: (String, i64, i64, i64, i64)) {
    let (px, py) = {
        let g = game.borrow();
        (g.x, g.y)
    };
    let game = game.clone();
    spawn_local(async move {
        if let Some((200, data)) = fetch_send(
            "POST",
            "/api/worldbox/vitals",
            Some(json!({
                "action": "damage", "mobId": hit.0, "x": hit.1, "y": hit.2,
                "px": px, "py": py, "mx": hit.3, "my": hit.4,
            })),
            false,
        )
        .await
        {
            apply_vitals_response(&game, &data);
            if let Some(name) = WbSeName::from_str("hit") {
                play_wb_se(name, WbSeOptions::default());
            }
        }
    });
}

/// チャット取得（原本: 3 秒間隔、対象チャンネル＋空間 world）。
fn fetch_chat_into(game: &Rc<RefCell<Game>>) {
    let channel = game.borrow().chat_channel;
    let game = game.clone();
    spawn_local(async move {
        if let Some((200, v)) = fetch_json(&chat_get_url(channel, "world")).await {
            if let Some(list) = v.get("messages").and_then(|m| m.as_array()) {
                let msgs: Vec<ChatMessage> = list.iter().filter_map(parse_chat_message).collect();
                game.borrow_mut().chat_msgs = msgs;
            }
        }
    });
}

/// パーティ取得（原本: 4 秒間隔）。
fn fetch_party_into(game: &Rc<RefCell<Game>>) {
    let game = game.clone();
    spawn_local(async move {
        if let Some((200, v)) = fetch_json(&party_get_url(None)).await {
            game.borrow_mut().party = parse_party_response(&v);
        }
    });
}

/// パーティ操作（参加/辞退/作成/離脱など。送信後に取り直す）。
fn post_party_action(game: &Rc<RefCell<Game>>, action: &str, extra: Value) {
    let (px, py) = {
        let g = game.borrow();
        (g.x, g.y)
    };
    let body = party_post_body(action, px, py, extra);
    let game = game.clone();
    spawn_local(async move {
        let _ = fetch_send("POST", "/api/worldbox/party", Some(body), false).await;
        fetch_party_into(&game);
    });
}

/// モブ状態取得（HP/死亡/凍結はサーバーが正。プレイヤー中心 ±64 タイル）。
fn fetch_mobs_into(game: &Rc<RefCell<Game>>) {
    let (x0, y0) = {
        let g = game.borrow();
        (g.x.floor() as i64 - 64, g.y.floor() as i64 - 64)
    };
    let url = format!(
        "/api/worldbox/mobs?x0={x0}&y0={y0}&x1={}&y1={}",
        x0 + 127,
        y0 + 127
    );
    let game = game.clone();
    spawn_local(async move {
        if let Some((200, v)) = fetch_json(&url).await {
            if let Some(states) = v.get("states").and_then(|s| s.as_object()) {
                let mut g = game.borrow_mut();
                for (k, raw) in states {
                    if let Some(st) = parse_mob_state(raw) {
                        g.mob_states.insert(k.clone(), st);
                    }
                }
            }
        }
    });
}

/// タップしたタイルへのモブ攻撃（原本 attackMob: サーバーが配置・距離・HP の正）。
fn attack_at(game: &Rc<RefCell<Game>>, tx: i64, ty: i64) {
    let (target, px, py) = {
        let g = game.borrow();
        let placed: Vec<PlacedMob> = g.mobs.values().map(|r| r.placed.clone()).collect();
        let t = attack_target(g.x.floor() as i64, g.y.floor() as i64, tx, ty, &placed).cloned();
        (t, g.x, g.y)
    };
    let Some(placed) = target else {
        return;
    };
    let key = mob_key_of(&placed.mob_id, placed.x, placed.y);
    let cur = {
        let g = game.borrow();
        g.mobs
            .get(&key)
            .map(|r| (r.wx.floor() as i64, r.wy.floor() as i64))
    };
    let game = game.clone();
    spawn_local(async move {
        let mut body = json!({
            "action": "attack", "mobId": placed.mob_id, "x": placed.x, "y": placed.y,
            "px": px, "py": py,
        });
        if let Some((mx, my)) = cur {
            body["mx"] = json!(mx);
            body["my"] = json!(my);
        }
        let Some((status, data)) =
            fetch_send("POST", "/api/worldbox/mobs", Some(body), false).await
        else {
            return;
        };
        // 攻撃した個体は挑発（中立）/逃走（非敵対）させる。
        {
            let mut g = game.borrow_mut();
            let now = js_sys::Date::now();
            if let Some(rt) = g.mobs.get_mut(&key) {
                rt.provoked_until = now + 8000.0;
                if mob_by_id(&placed.mob_id)
                    .map(|d| d.temperament == crate::wb_mobs::MobTemperament::Passive)
                    .unwrap_or(false)
                {
                    rt.flee_until = now + 3000.0;
                }
            }
        }
        if status != 200 {
            return;
        }
        if let Some(name) = WbSeName::from_str("hit") {
            play_wb_se(name, WbSeOptions::default());
        }
        let resp_key = data
            .get("key")
            .and_then(|k| k.as_str())
            .unwrap_or(&key)
            .to_string();
        {
            let mut g = game.borrow_mut();
            if let Some(pv) = data.get("profile") {
                g.player_profile = Some(parse_profile(pv));
            }
            let dead = data.get("dead").and_then(|d| d.as_bool()) == Some(true);
            let hp = data.get("hp").and_then(|n| n.as_f64());
            if dead || hp.is_some() {
                let prev = g.mob_states.get(&resp_key).cloned();
                g.mob_states.insert(
                    resp_key.clone(),
                    MobState {
                        hp: if dead { 0 } else { hp.unwrap_or(0.0) as i64 },
                        dead_until: if dead {
                            data.get("deadUntil")
                                .and_then(|n| n.as_f64())
                                .or(Some(js_sys::Date::now() + crate::wb_mobs::MOB_RESPAWN_MS))
                        } else {
                            None
                        },
                        frozen_until: prev.and_then(|s| s.frozen_until),
                        dmg: None,
                    },
                );
            }
            if data.get("broke").and_then(|b| b.as_str()).is_some() {
                if let Some(name) = WbSeName::from_str("debris") {
                    play_wb_se(name, WbSeOptions::default());
                }
            }
        }
    });
}

/// スロット1枠の中身 HTML（アイコン画像 or 名前 + 個数）。
fn slot_inner_html(slot: &crate::wb_profile::ItemSlot) -> String {
    let Some(s) = slot else {
        return String::new();
    };
    let count = if s.count > 1 {
        format!("<span style=\"font-size:10px\">{}</span>", s.count)
    } else {
        String::new()
    };
    match item_by_id(&s.id) {
        Some(def) => match def.icon() {
            Some(icon) => format!(
                "<img src=\"{}\" alt=\"\" style=\"width:26px;height:26px;image-rendering:pixelated;vertical-align:middle\">{count}",
                crate::util::esc_html(&icon)
            ),
            None => format!(
                "<span style=\"font-size:10px;line-height:1.1\">{}</span>{count}",
                crate::util::esc_html(&def.name.chars().take(4).collect::<String>())
            ),
        },
        None => format!(
            "<span style=\"font-size:10px;line-height:1.1\">{}</span>{count}",
            crate::util::esc_html(&s.id.chars().take(4).collect::<String>())
        ),
    }
}

/// HUD の定期反映（バイタル/ホットバー/チャット/パーティ招待）。
fn update_hud(hud: &HudEls, g: &Game) {
    match &g.player_profile {
        Some(p) => {
            if let Some(el) = &hud.vitals {
                set_display(el, "flex");
            }
            if let Some(el) = &hud.hotbar {
                set_display(el, "flex");
            }
            let max_hp = max_hp_for(p) as f64;
            let hp_pct = (p.hp / max_hp * 100.0).clamp(0.0, 100.0);
            if let Some(el) = &hud.hp_bar {
                if let Ok(h) = el.clone().dyn_into::<HtmlElement>() {
                    let _ = h.style().set_property("width", &format!("{hp_pct:.1}%"));
                    let _ = h.style().set_property(
                        "background",
                        if p.hp <= 25.0 { "#e2483a" } else { "#7ed957" },
                    );
                }
            }
            if let Some(el) = &hud.hp_num {
                el.set_text_content(Some(&format!("{}", p.hp.floor() as i64)));
            }
            let hunger_pct = (p.hunger / HUNGER_MAX as f64 * 100.0).clamp(0.0, 100.0);
            if let Some(el) = &hud.hunger_bar {
                if let Ok(h) = el.clone().dyn_into::<HtmlElement>() {
                    let _ = h
                        .style()
                        .set_property("width", &format!("{hunger_pct:.1}%"));
                    let _ = h.style().set_property(
                        "background",
                        if p.hunger <= 20.0 {
                            "#ff7a59"
                        } else {
                            "#ffd23e"
                        },
                    );
                }
            }
            if let Some(el) = &hud.hunger_num {
                el.set_text_content(Some(&format!("{}", p.hunger.floor() as i64)));
            }
            if let Some(el) = &hud.vital_extra {
                let now = js_sys::Date::now() as i64;
                let mut lines: Vec<String> = Vec::new();
                if p.status
                    .iter()
                    .any(|e| e.kind == crate::wb_profile::StatusKind::Poison)
                {
                    lines.push("<span style=\"color:#b6f26d\">毒</span>".to_string());
                }
                for e in &p.status {
                    if (e.kind == crate::wb_profile::StatusKind::Warm
                        || e.kind == crate::wb_profile::StatusKind::Alert)
                        && e.until > now
                    {
                        let mins = (((e.until - now) as f64) / 60000.0).ceil().max(1.0) as i64;
                        let (label, color) = if e.kind == crate::wb_profile::StatusKind::Warm {
                            ("温かい食事", "#ffb37a")
                        } else {
                            ("自然回復", "#9adfff")
                        };
                        lines.push(format!(
                            "<span style=\"color:{color}\">{label} あと{mins}分</span>"
                        ));
                    }
                }
                if p.role != "free" {
                    lines.push(format!(
                        "<span style=\"color:#fff\">役職 {}</span>",
                        role_symbol(Some(&p.role))
                    ));
                }
                el.set_inner_html(&lines.join("<br>"));
            }
            for (i, el) in hud.slots.iter().enumerate() {
                let slot = p.hotbar.get(i).cloned().unwrap_or(None);
                el.set_inner_html(&slot_inner_html(&slot));
                let label = match &slot {
                    Some(s) => item_by_id(&s.id)
                        .map(|d| d.name.to_string())
                        .unwrap_or_else(|| s.id.clone()),
                    None => "空き枠".to_string(),
                };
                el.set_attribute("aria-label", &label).ok();
                el.set_attribute(
                    "aria-pressed",
                    if i == g.sel_slot { "true" } else { "false" },
                )
                .ok();
                if let Ok(h) = el.clone().dyn_into::<HtmlElement>() {
                    if i == g.sel_slot {
                        let _ = h
                            .style()
                            .set_property("background", "rgba(255,210,62,0.30)");
                        let _ = h
                            .style()
                            .set_property("border-color", "rgba(255,210,62,0.85)");
                    } else {
                        let _ = h
                            .style()
                            .set_property("background", "rgba(255,255,255,0.06)");
                        let _ = h
                            .style()
                            .set_property("border-color", "rgba(255,255,255,0.25)");
                    }
                }
            }
        }
        None => {
            if let Some(el) = &hud.vitals {
                set_display(el, "none");
            }
            if let Some(el) = &hud.hotbar {
                set_display(el, "none");
            }
        }
    }
    if let Some(el) = &hud.chat {
        set_display(el, "flex");
    }
    if let Some(el) = &hud.chat_msgs {
        let mut html = String::new();
        for m in hud_chat_lines(&g.chat_msgs) {
            html.push_str(&format!(
                "<div style=\"align-self:flex-start;max-width:100%;padding:2px 8px;border-radius:8px;background:rgba(8,10,16,0.55);color:#fff;font-size:12px;line-height:1.35;overflow:hidden;text-overflow:ellipsis;white-space:nowrap\"><strong style=\"margin-right:5px\">{}</strong>{}{}</div>",
                crate::util::esc_html(&m.name),
                if m.source.as_deref() == Some("discord") {
                    "<span style=\"margin-right:5px;font-size:9px;padding:0 4px;border-radius:5px;border:1px solid rgba(255,255,255,0.4)\">Discord</span>"
                } else {
                    ""
                },
                crate::util::esc_html(&m.text),
            ));
        }
        el.set_inner_html(&html);
    }
    match &g.party.invite {
        Some(inv) => {
            if let Some(el) = &hud.party_invite {
                set_display(el, "flex");
            }
            if let Some(el) = &hud.party_invite_text {
                el.set_text_content(Some(&format!("{} のパーティ", inv.leader_name)));
            }
        }
        None => {
            if let Some(el) = &hud.party_invite {
                set_display(el, "none");
            }
        }
    }
}

/// インベントリパネル（原本の storageOpen パネル: ストレージ10枠＋ホットバー5枠、
/// タップで持ち替え、もう一度タップで移動をサーバーへ送る）。
fn render_storage_panel(root: &web_sys::Element, game: &Rc<RefCell<Game>>) {
    let Some(panel) = query(root, "[data-wb-panel]") else {
        return;
    };
    let Some(body) = query(root, "[data-wb-panel-body]") else {
        return;
    };
    let Some(title) = query(root, "[data-wb-panel-title]") else {
        return;
    };
    let grid = |slots: &[crate::wb_profile::ItemSlot],
                zone: &str,
                held: &Option<(String, usize)>| {
        let mut html = String::new();
        for (i, slot) in slots.iter().enumerate() {
            let is_held = held
                .as_ref()
                .map(|(z, idx)| z == zone && *idx == i)
                .unwrap_or(false);
            html.push_str(&format!(
                "<button type=\"button\" data-wb-store-slot=\"{zone}:{i}\" aria-label=\"{}\" style=\"width:42px;height:42px;padding:2px;border-radius:8px;cursor:pointer;border:1px solid {};background:{};color:#fff\">{}</button>",
                match slot {
                    Some(s) => crate::util::esc_html(
                        &item_by_id(&s.id).map(|d| d.name.to_string()).unwrap_or_else(|| s.id.clone()),
                    ),
                    None => "空き枠".to_string(),
                },
                if is_held { "#ffd75e" } else { "rgba(255,255,255,0.25)" },
                if is_held { "rgba(255,215,94,0.25)" } else { "rgba(255,255,255,0.06)" },
                slot_inner_html(slot),
            ));
        }
        html
    };
    {
        let mut g = game.borrow_mut();
        let Some(p) = g.player_profile.clone() else {
            return;
        };
        let held = g.held_slot.clone();
        body.set_inner_html(&format!(
            "<div style=\"font-size:12px;opacity:0.85;margin-bottom:4px\">ストレージ</div>\
<div style=\"display:grid;grid-template-columns:repeat(5,42px);gap:4px;margin-bottom:10px\">{}</div>\
<div style=\"font-size:12px;opacity:0.85;margin-bottom:4px\">ホットバー</div>\
<div style=\"display:grid;grid-template-columns:repeat(5,42px);gap:4px\">{}</div>",
            grid(&p.storage, "storage", &held),
            grid(&p.hotbar, "hotbar", &held),
        ));
        g.storage_open = true;
    }
    title.set_text_content(Some("インベントリ"));
    set_display(&panel, "block");
}

/// ホットバーのタップ（原本 tapHotbar: 選択、食べ物はダブルタップで食べる）。
fn tap_hotbar(game: &Rc<RefCell<Game>>, idx: usize) {
    let now = perf_now();
    let mut eat_id: Option<String> = None;
    {
        let mut g = game.borrow_mut();
        let double = g
            .last_slot_tap
            .map(|(i, t)| i == idx && now - t < 350.0)
            .unwrap_or(false);
        g.last_slot_tap = Some((idx, now));
        g.sel_slot = idx;
        if double {
            if let Some(p) = &g.player_profile {
                if let Some(slot) = p.hotbar.get(idx).cloned().unwrap_or(None) {
                    if let Some(def) = item_by_id(&slot.id) {
                        if def.hunger.is_some()
                            || def.heal.is_some()
                            || def.cure_poison == Some(true)
                        {
                            eat_id = Some(slot.id.clone());
                        }
                    }
                }
            }
        }
    }
    if let Some(id) = eat_id {
        let game = game.clone();
        spawn_local(async move {
            if let Some((200, data)) = fetch_send(
                "POST",
                "/api/worldbox/profile",
                Some(json!({ "action": "eat", "itemId": id })),
                false,
            )
            .await
            {
                if let Some(pv) = data.get("profile") {
                    game.borrow_mut().player_profile = Some(parse_profile(pv));
                }
                if let Some(name) = WbSeName::from_str("note") {
                    play_wb_se(name, WbSeOptions::default());
                }
            }
        });
    }
}

/// チャット送信（原本 sendChat: 空は送らず、最小間隔を守る）。
fn send_chat(game: &Rc<RefCell<Game>>, input: &HtmlInputElement) {
    let text = input.value();
    if text.trim().is_empty() {
        return;
    }
    let now = js_sys::Date::now();
    let channel = {
        let mut g = game.borrow_mut();
        if !can_send_chat(&text, g.last_chat_sent_at, now) {
            return;
        }
        g.last_chat_sent_at = now;
        g.chat_channel
    };
    input.set_value("");
    let game = game.clone();
    spawn_local(async move {
        if let Some((200, data)) = fetch_send(
            "POST",
            "/api/worldbox/chat",
            Some(chat_post_body(channel, &text, "world")),
            false,
        )
        .await
        {
            if let Some(msg) = data.get("message") {
                if let Some(parsed) = parse_chat_message(msg) {
                    let mut g = game.borrow_mut();
                    g.chat_msgs.insert(0, parsed);
                    g.chat_msgs.truncate(crate::wb_chat::CHAT_MAX_MESSAGES);
                }
            }
        }
    });
}

/// HUD の DOM 配線（チャット/パーティ/パネル/ホットバー）。
fn wire_hud(root: &web_sys::Element, game: &Rc<RefCell<Game>>) {
    // チャンネル切替ボタン。
    let buttons = crate::util::query_all(root, "[data-wb-chat-ch]");
    for btn in &buttons {
        let game = game.clone();
        let all = buttons.clone();
        let btn2 = btn.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let Some(ch) = btn2
                .get_attribute("data-wb-chat-ch")
                .and_then(|s| ChatChannel::from_str(&s))
            else {
                return;
            };
            {
                let mut g = game.borrow_mut();
                g.chat_channel = ch;
                g.last_chat_poll_at = -1.0e9;
            }
            for b in &all {
                let on = b.get_attribute("data-wb-chat-ch").as_deref() == Some(ch.as_str());
                b.set_attribute("aria-pressed", if on { "true" } else { "false" })
                    .ok();
            }
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // チャット入力（Enter で送信、キー伝播は止める）。
    if let Some(input_el) = query(root, "[data-wb-chat-input]") {
        if let Ok(input) = input_el.dyn_into::<HtmlInputElement>() {
            let game = game.clone();
            let input2 = input.clone();
            let cb = Closure::wrap(Box::new(move |e: KeyboardEvent| {
                e.stop_propagation();
                if e.key() == "Enter" {
                    e.prevent_default();
                    send_chat(&game, &input2);
                }
            }) as Box<dyn FnMut(_)>);
            input
                .add_event_listener_with_callback("keydown", cb.as_ref().unchecked_ref())
                .ok();
            cb.forget();
        }
    }
    // パーティ招待への応答。
    for (selector, action) in [
        ("[data-wb-party-accept]", "accept"),
        ("[data-wb-party-decline]", "decline"),
    ] {
        if let Some(btn) = query(root, selector) {
            let game = game.clone();
            let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
                let invite = game.borrow().party.invite.clone();
                if let Some(inv) = invite {
                    post_party_action(&game, action, json!({ "partyId": inv.party_id }));
                }
            }) as Box<dyn FnMut(_)>);
            btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .ok();
            cb.forget();
        }
    }
    // パネルの閉じるボタン。
    if let Some(close_btn) = query(root, "[data-wb-panel-close]") {
        let root2 = root.clone();
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            if let Some(panel) = query(&root2, "[data-wb-panel]") {
                set_display(&panel, "none");
            }
            let mut g = game.borrow_mut();
            g.storage_open = false;
            g.held_slot = None;
        }) as Box<dyn FnMut(_)>);
        close_btn
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // インベントリ開閉。
    if let Some(inv_btn) = query(root, "[data-wb-inventory-btn]") {
        let root2 = root.clone();
        let game = game.clone();
        let inv_btn2 = inv_btn.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let open = game.borrow().storage_open;
            if open {
                if let Some(panel) = query(&root2, "[data-wb-panel]") {
                    set_display(&panel, "none");
                }
                let mut g = game.borrow_mut();
                g.storage_open = false;
                g.held_slot = None;
                inv_btn2.set_attribute("aria-expanded", "false").ok();
            } else {
                render_storage_panel(&root2, &game);
                inv_btn2.set_attribute("aria-expanded", "true").ok();
            }
        }) as Box<dyn FnMut(_)>);
        inv_btn
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // ホットバーのタップ。
    for btn in crate::util::query_all(root, "[data-wb-slot]") {
        let game = game.clone();
        let idx = btn
            .get_attribute("data-wb-slot")
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(0);
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            tap_hotbar(&game, idx);
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // パネル内スロットのクリック（持ち替え→移動）。
    if let Some(body) = query(root, "[data-wb-panel-body]") {
        let root2 = root.clone();
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |e: web_sys::Event| {
            let Some(target) = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
            else {
                return;
            };
            let Ok(Some(btn)) = target.closest("[data-wb-store-slot]") else {
                return;
            };
            let Some(spec) = btn.get_attribute("data-wb-store-slot") else {
                return;
            };
            let Some((zone_s, idx_s)) = spec.split_once(':') else {
                return;
            };
            let zone = zone_s.to_string();
            let Ok(idx) = idx_s.parse::<usize>() else {
                return;
            };
            let held = game.borrow().held_slot.clone();
            match held {
                None => {
                    game.borrow_mut().held_slot = Some((zone.to_string(), idx));
                    render_storage_panel(&root2, &game);
                }
                Some((hz, hi)) if hz == zone && hi == idx => {
                    game.borrow_mut().held_slot = None;
                    render_storage_panel(&root2, &game);
                }
                Some((hz, hi)) => {
                    game.borrow_mut().held_slot = None;
                    let game2 = game.clone();
                    let root3 = root2.clone();
                    spawn_local(async move {
                        if let Some((200, data)) = fetch_send(
                            "POST",
                            "/api/worldbox/profile",
                            Some(json!({
                                "action": "move",
                                "from": { "zone": hz, "index": hi },
                                "to": { "zone": zone, "index": idx },
                            })),
                            false,
                        )
                        .await
                        {
                            if let Some(pv) = data.get("profile") {
                                game2.borrow_mut().player_profile = Some(parse_profile(pv));
                            }
                        }
                        render_storage_panel(&root3, &game2);
                    });
                }
            }
        }) as Box<dyn FnMut(_)>);
        body.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
}

/// モブ描画（スプライト＋移動様式の姿勢、素材が無ければ原本フォールバック図形）。
fn draw_mob(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    rt: &MobRuntime,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
) {
    let Some(def) = mob_by_id(&rt.placed.mob_id) else {
        return;
    };
    let epoch = js_sys::Date::now();
    let key = mob_key_of(&rt.placed.mob_id, rt.placed.x, rt.placed.y);
    let (hp, alive) = mob_hp_now(def, g.mob_states.get(&key), epoch);
    if !alive {
        return;
    }
    let size_px = def.size as f64 * TILE;
    let moving = rt.last_speed > 0.05;
    let pose = locomotion_pose(locomotion_for(def.id), rt.phase, moving);
    let cx = to_sx(rt.wx) + pose.sway * TILE;
    let foot = to_sy(rt.wy) + size_px * 0.5;
    let bob_px = pose.bob * TILE;
    // 影。
    ctx.set_fill_style_str("rgba(20,30,16,0.30)");
    ctx.begin_path();
    let _ = ctx.ellipse(
        cx,
        foot,
        size_px * 0.32,
        size_px * 0.11,
        0.0,
        0.0,
        std::f64::consts::TAU,
    );
    ctx.fill();
    let img = g.mob_imgs.get(def.id).filter(|i| tex_ready(i));
    match img {
        Some(img) => {
            ctx.save();
            let _ = ctx.translate(cx, foot - bob_px);
            let _ = ctx.rotate(pose.tilt);
            let _ = ctx.scale(
                rt.face as f64 * (1.0 + (1.0 - pose.squash_y) * 0.7),
                pose.squash_y,
            );
            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                img,
                -size_px / 2.0,
                -size_px,
                size_px,
                size_px,
            );
            ctx.restore();
        }
        None => {
            // 素材未読込時の最小限の図形（原本フォールバック）。
            ctx.set_fill_style_str(
                if def.temperament == crate::wb_mobs::MobTemperament::Hostile {
                    "#a04a4a"
                } else {
                    "#b8b0a2"
                },
            );
            ctx.begin_path();
            let _ = ctx.ellipse(
                cx,
                foot - size_px * 0.30 - bob_px,
                size_px * 0.38,
                size_px * 0.30,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
            ctx.set_fill_style_str(
                if def.temperament == crate::wb_mobs::MobTemperament::Hostile {
                    "#c22e2e"
                } else {
                    "#26221e"
                },
            );
            for s in [-1.0, 1.0] {
                ctx.begin_path();
                let _ = ctx.arc(
                    cx + rt.face as f64 * size_px * 0.08 + s * size_px * 0.11,
                    foot - size_px * 0.34 - bob_px,
                    (size_px * 0.045).max(1.8),
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.fill();
            }
        }
    }
    // 凍結中は氷色で覆う。
    let frozen = g
        .mob_states
        .get(&key)
        .and_then(|s| s.frozen_until)
        .map(|u| u > epoch)
        .unwrap_or(false);
    if frozen {
        ctx.set_fill_style_str("rgba(150,220,255,0.45)");
        ctx.begin_path();
        let _ = ctx.ellipse(
            cx,
            foot - size_px * 0.5,
            size_px * 0.42,
            size_px * 0.5,
            0.0,
            0.0,
            std::f64::consts::TAU,
        );
        ctx.fill();
    }
    // HP バー（ダメージを受けた個体だけ）。
    if hp < def.hp {
        let bw = (size_px * 0.92).clamp(28.0, 200.0);
        let bh = 4.0;
        let bx = cx - bw / 2.0;
        let by = foot - size_px - 9.0;
        ctx.set_fill_style_str("rgba(10,12,14,0.68)");
        ctx.fill_rect(bx - 1.0, by - 1.0, bw + 2.0, bh + 2.0);
        ctx.set_fill_style_str("rgba(255,255,255,0.22)");
        ctx.fill_rect(bx, by, bw, bh);
        let frac = (hp as f64 / def.hp as f64).clamp(0.0, 1.0);
        ctx.set_fill_style_str(if frac > 0.5 {
            "#7ed957"
        } else if frac > 0.25 {
            "#f2c53c"
        } else {
            "#e2483a"
        });
        ctx.fill_rect(bx, by, bw * frac, bh);
    }
}
