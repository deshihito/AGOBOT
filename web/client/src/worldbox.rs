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
//! バッチCI で最終分を追加した: ステーション系パネル群の本体（カジノ・
//! 経済・ギルドボード・闘技場・取引・スタンプ・金庫パズル・射撃・
//! ジュークボックス・競馬・図鑑・資料室・祠・機械・ピアノ・アーケード・
//! 通報フォーム）、スキル発動とクールダウンゲージ、発見システム、
//! 地表オブジェクトの描画と採取・採掘・釣り、地面ドロップ、タイル行為
//! （掘る・置く・植える・要塞化・看板・棚・井戸・鉢）、演出レイヤー
//! （モブの予兆/投射物/蜘蛛の糸/凍結プリズム/残像、バースト系、
//! スキルFX、フローティングテキスト、パーティカード、プレイヤー
//! カード、取引バナー、望遠鏡、秘密通路の放射グラデーション）。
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
    HtmlSelectElement, HtmlTextAreaElement, KeyboardEvent, PointerEvent, RequestInit,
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
use crate::wb_discovery::{
    district_by_name as discovery_district_by_name, parse_discovery_state as parse_discovery,
    record_district_discovery, record_fortune_draw, record_quiz_clear,
    record_secret_room_discovery, record_shooting_score, record_vault_clear,
    secret_room_at as discovery_secret_room_at, serialize_discovery_state,
    toggle_fortune_tie as discovery_toggle_tie, DiscoveryState, FortuneRecord,
    DISCOVERY_STORAGE_KEY,
};
use crate::wb_fx::{
    afterimage_alpha, ambient_kind_for, atmosphere_tint_for, burst_palette_for, create_fx_system,
    floating_text_colors, floating_text_pose, hash01, mob_fx_color, phase_kind,
    placed_light_glow_color, pop_progress, pop_scale, prune_afterimages, push_afterimage,
    se_for_fx_burst, skill_fx_duration_ms, skill_fx_progress, skill_fx_stage, spawn_ambient,
    spawn_burst, spawn_fire_trail_fx, spawn_floating_text, spawn_ice_shatter_fx, spawn_mob_fx,
    spawn_slam_dust_fx, step_floating_texts, step_fx, swing_style_for, telegraph_tint_for,
    telegraph_tremble, thunder_bolt_points, thunder_branches, torch_light_flicker,
    transition_alpha, transition_done, transition_swap_due, weather_blend_at, Afterimage,
    FloatingText, FxSystem, SkillFxEffect,
};
use crate::wb_instances::{
    build_cave_layer, build_dungeon_floor, build_ruins, light_radius_tiles, make_instance_space,
    parse_instance_space, placed_light_radius_tiles, CaveData, DungeonData, RuinsData,
    EVENT_DUNGEON_ENTRANCE,
};
use crate::wb_items::{
    is_container_item, is_flower_pot_item, is_gate_item, is_machine_item, is_seat_item,
    is_shelf_item, is_sign_item, is_stall_item, is_well_item, item_by_id, placed_station_kinds,
    CROPS,
};
use crate::wb_lobby::{
    build_lobby, build_lobby2, build_lobby3, build_tent, floor_label, floor_warp_at,
    is_flat_lobby_sprite, is_secret_passage_tile, lobby_district_at, lobby_floor_fallback,
    lobby_floor_sprite, station_arcade_near, station_genre_near, station_near, tent_entry_for,
    tent_exit_for, tent_tier_of, InteriorData, LobbyObj, LOBBY_SECRET_IN_LANDING,
    LOBBY_SECRET_OUT_LANDING, LOBBY_SECRET_STAIRS_IN, LOBBY_SECRET_STAIRS_OUT, LOBBY_STAIRS_DOWN,
    LOBBY_STAIRS_UP, LOBBY_UP_LANDING, LOBBY_WARP_PAD, L_SAND, L_VOID,
};
use crate::wb_mapgen::biome_at;
use crate::wb_mapgen::{
    is_solid_map_tile, structures_for_chunk, tile_ivs_at, world_bounds, world_tile_at, CoordBounds,
    MAP_SEED, T_DIRT, T_GRASS, T_ROCK, T_SAND, T_SNOW, T_SNOW_TREE, T_TREE, T_WATER,
};
use crate::wb_mobs::{
    attack_target, create_behavior_state, knockback_target, locomotion_for, locomotion_pose,
    mob_by_id, mob_distance, mob_hp_now, mob_key_of, mob_sprite, parse_mob_state, pattern_def,
    step_mob_behavior, visible_mobs, BehaviorInput, MobBehaviorState, MobState, PatternKind,
    PlacedMob,
};
use crate::wb_move::{
    circle_hits_solid_with, find_free_near, find_free_near_with, is_stick_touch, step_move_with,
    stick_base, stick_vector, DASH_SPEED, PLAYER_RADIUS, STICK_RADIUS, SWIM_DASH_SPEED, SWIM_SPEED,
    WALK_SPEED,
};
use crate::wb_nations::{parse_nations, NationsState};
use crate::wb_objects::{
    fishing_ready, fishing_spot_at, object_respawned, special_object_by_id, surface_object_at,
    surface_solid_tiles,
};
use crate::wb_panels::*;
use crate::wb_party::{parse_party_response, party_get_url, party_post_body, PartyResponse};
use crate::wb_presence::{
    clock_offset_estimate, create_remote_track, parse_presence_entry, select_visible_players,
    step_remote_track, update_remote_track, PresenceEntry, RemoteTrack,
};
use crate::wb_profile::{count_item, max_hp_for, parse_profile, PlayerProfile, HUNGER_MAX};
use crate::wb_roles::{active_skill_for, skill_cooldown_left, SKILLS as ROLE_SKILLS};
use crate::wb_save::{
    choose_initial_save, clamp_to_space, parse_save, serialize_save, Pos, WorldBoxState, SAVE_KEY,
};
use crate::wb_sound::{
    bgm_scene_for, footstep_material_for, play_piano_notes, play_wb_se, play_wb_step,
    set_piano_pedal, set_wb_bgm_scene, set_wb_bgm_tension, tension_for, unlock_wb_audio, WbSeName,
    WbSeOptions,
};
use crate::wb_stamina::{
    can_dash, create_stamina, create_tap_tracker, is_stick_dash as stick_dash, register_key_tap,
    rescue_stamina, stamina_gauge_visible, step_stamina, StaminaState, StaminaUse, TapTracker,
    STAMINA_MAX,
};
use crate::wb_tiles::{
    action_for_tile, crop_stage, effective_tile, is_override_active, merge_window,
    override_block_solid, parse_override, terrain_hp_fraction, tile_key, tile_view, TileOverride,
    TileView,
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

/// ステーションパネル群の状態（バッチCI）。原本の各 Panel コンポーネントの
/// state に相当する。active は単一オーバーレイに最後に表示するパネル。
struct Panels {
    active: Option<&'static str>,
    /// 開いた直後に一度だけ走らせる取得フックの対象。
    open_due: Option<&'static str>,
    /// 再描画が必要（非同期結果の反映など）。
    dirty: bool,
    /// 最後に描画した HTML（差分が無いフレームの再描画を避ける）。
    last_html: String,
    casino: CasinoState,
    economy: EconomyState,
    guild: GuildBoardState,
    arena: ArenaState,
    racing: RacingState,
    trade: TradeState,
    codex: CodexState,
    stamp: StampState,
    archive: ArchiveState,
    shrine: ShrineState,
    vault: VaultState,
    shooting: ShootingState,
    jukebox: JukeboxState,
    guild_shop: GuildShopState,
    machine: Option<MachineState>,
    piano: PianoState,
    board: BoardState,
    stall: Option<StallState>,
    sign: Option<(i64, i64)>,
    fortify: Option<FortifyState>,
    seed_picker: Option<(i64, i64)>,
    container: Option<ContainerState>,
    report_text: String,
    invite_guild_id: Option<String>,
    last_poll_at: f64,
    last_tick_at: f64,
}

impl Panels {
    fn new() -> Panels {
        Panels {
            active: None,
            open_due: nil_due(),
            dirty: true,
            last_html: String::new(),
            casino: CasinoState::default(),
            economy: EconomyState::default(),
            guild: GuildBoardState::default(),
            arena: ArenaState::default(),
            racing: RacingState::default(),
            trade: TradeState::default(),
            codex: CodexState::default(),
            stamp: StampState::default(),
            archive: ArchiveState::default(),
            shrine: ShrineState::default(),
            vault: VaultState::default(),
            shooting: ShootingState::default(),
            jukebox: JukeboxState::default(),
            guild_shop: GuildShopState::default(),
            machine: None,
            piano: PianoState::default(),
            board: BoardState::default(),
            stall: None,
            sign: None,
            fortify: None,
            seed_picker: None,
            container: None,
            report_text: String::new(),
            invite_guild_id: None,
            last_poll_at: 0.0,
            last_tick_at: 0.0,
        }
    }
}

fn nil_due() -> Option<&'static str> {
    None
}

/// モブの予兆（telegraph）の描画ランタイム。
struct MobTelegraph {
    pattern: &'static str,
    x: f64,
    y: f64,
    tx: f64,
    ty: f64,
    dir_x: f64,
    dir_y: f64,
    from: f64,
    until: f64,
    size: f64,
}

/// モブの投射物の描画ランタイム。
struct MobProjectile {
    pattern: &'static str,
    x: f64,
    y: f64,
    tx: f64,
    ty: f64,
    from: f64,
    until: f64,
    color: &'static str,
}

/// fx イベント（原本の fxEventsRef）。kind はバースト種別 or "whiff"。
struct FxEvent {
    kind: String,
    x: f64,
    y: f64,
    color: Option<&'static str>,
    colors: Option<&'static [&'static str]>,
    size_tiles: Option<f64>,
    mob_key: Option<String>,
    dir_x: Option<f64>,
    stop: bool,
}

/// 地面ドロップ（ground-items.ts の GroundItem）。
#[derive(Clone)]
struct GroundItemW {
    id: String,
    item_id: String,
    count: i64,
    x: f64,
    y: f64,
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
    // パネル群・演出・発見（バッチCI）
    panels: Panels,
    self_id: String,
    fx_events: Vec<FxEvent>,
    float_texts: Vec<FloatingText>,
    float_next_id: u64,
    afterimages: Vec<Afterimage>,
    telegraphs: Vec<MobTelegraph>,
    projectiles: Vec<MobProjectile>,
    webs: Vec<(i64, i64, f64)>,
    skill_fx: Vec<(SkillFxEffect, i32)>,
    shake_amount: f64,
    shake_started: f64,
    shake_duration: f64,
    hitstop_until: f64,
    discovery: DiscoveryState,
    disc_loaded: bool,
    disc_toast: Option<(String, f64)>,
    disc_last_tile: (i64, i64),
    ground_items: Vec<GroundItemW>,
    ground_space: String,
    last_ground_at: f64,
    surface_states: HashMap<String, f64>,
    fish_caught: HashMap<String, f64>,
    fishing: Option<(i64, i64, f64)>,
    last_tap_tile: Option<(i64, i64, f64)>,
    last_attack_at: f64,
    revealed_mobs: HashSet<String>,
    deaths: Vec<(String, i64, i64, f64)>,
    player_card: Option<(String, f64)>,
    trade_view: Option<Value>,
    last_trade_at: f64,
    telescope: bool,
    tele_cam: (f64, f64),
    tele_drag: Option<(i32, f64, f64, f64, f64)>,
    hurt_at: f64,
    swing: Option<(f64, Option<String>, i32, bool)>,
    deny_fx: Option<(i64, i64, f64)>,
    last_step_beat: i64,
    last_dash_fx_at: f64,
    last_dash_img_at: f64,
    world_kinds: String,
    juke_audio: Option<crate::wb_sound::JukeAudio>,
    piano_steps: HashMap<String, usize>,
    casino_spin: Option<(Value, f64, u8)>,
    casino_delayed: Option<(Value, f64, String)>,
    craft_pending: Option<Value>,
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
            panels: Panels::new(),
            self_id: String::new(),
            fx_events: Vec::new(),
            float_texts: Vec::new(),
            float_next_id: 0,
            afterimages: Vec::new(),
            telegraphs: Vec::new(),
            projectiles: Vec::new(),
            webs: Vec::new(),
            skill_fx: Vec::new(),
            shake_amount: 0.0,
            shake_started: 0.0,
            shake_duration: 1.0,
            hitstop_until: 0.0,
            discovery: DiscoveryState::default(),
            disc_loaded: false,
            disc_toast: None,
            disc_last_tile: (i64::MIN, i64::MIN),
            ground_items: Vec::new(),
            ground_space: String::new(),
            last_ground_at: 0.0,
            surface_states: HashMap::new(),
            fish_caught: HashMap::new(),
            fishing: None,
            last_tap_tile: None,
            last_attack_at: 0.0,
            revealed_mobs: HashSet::new(),
            deaths: Vec::new(),
            player_card: None,
            trade_view: None,
            last_trade_at: 0.0,
            telescope: false,
            tele_cam: (0.0, 0.0),
            tele_drag: None,
            hurt_at: 0.0,
            swing: None,
            deny_fx: None,
            last_step_beat: -1,
            last_dash_fx_at: 0.0,
            last_dash_img_at: 0.0,
            world_kinds: String::new(),
            juke_audio: None,
            piano_steps: HashMap::new(),
            casino_spin: None,
            casino_delayed: None,
            craft_pending: None,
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
            g.report_open = true;
            g.menu_open = false;
            panel_open(&mut g, "report");
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // 望遠鏡バー（戻す/閉じる）。
    if let Some(btn) = query(root, "[data-wb-telescope-recenter]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let mut g = game.borrow_mut();
            g.tele_cam = (g.x, g.y);
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-telescope-close]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            panel_close(&mut game.borrow_mut(), "telescope");
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // プレイヤーカード（取引/招待/閉じる）。
    if let Some(btn) = query(root, "[data-wb-player-trade]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let target = game.borrow().player_card.as_ref().map(|(id, _)| id.clone());
            if let Some(id) = target {
                game.borrow_mut().player_card = None;
                start_trade_with(&game, &id);
            }
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-player-invite]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let target = game.borrow().player_card.as_ref().map(|(id, _)| id.clone());
            if let Some(id) = target {
                post_party_action(&game, "invite", json!({ "targetId": id }));
            }
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-player-close]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            game.borrow_mut().player_card = None;
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // 取引バナー（開く/断る）。
    if let Some(btn) = query(root, "[data-wb-trade-open]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            // 招かれた側の pending は先に accept してから開く。
            let pending_invite = {
                let g = game.borrow();
                g.trade_view.as_ref().and_then(|t| {
                    let trade = t.get("trade")?;
                    if trade.get("state").and_then(|s| s.as_str()) == Some("pending") {
                        let (_, is_invitee) = trade_partner(trade, &g.self_id);
                        if is_invitee {
                            trade.get("id").cloned()
                        } else {
                            None
                        }
                    } else {
                        None
                    }
                })
            };
            if let Some(tid) = pending_invite {
                trade_post(&game, json!({ "action": "accept", "tradeId": tid }));
            }
            panel_open(&mut game.borrow_mut(), "trade");
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-trade-decline]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let tid = game
                .borrow()
                .trade_view
                .as_ref()
                .and_then(|t| t.get("trade").and_then(|tr| tr.get("id")).cloned());
            if let Some(tid) = tid {
                trade_post(&game, json!({ "action": "decline", "tradeId": tid }));
            }
            game.borrow_mut().trade_view = None;
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // パーティカード（入場/離脱/編成）。
    if let Some(btn) = query(root, "[data-wb-party-enter]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            let entrance = nearest_dungeon_entrance(&game.borrow());
            if let Some((ex, ey)) = entrance {
                game.borrow_mut().action = Some(Action::PartyEnter { ex, ey });
            }
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-party-leave]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            // リーダーの leave はサーバー側で解散として処理される。
            post_party_action(&game, "leave", json!({}));
        }) as Box<dyn FnMut(_)>);
        btn.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    if let Some(btn) = query(root, "[data-wb-party-create]") {
        let game = game.clone();
        let cb = Closure::wrap(Box::new(move |_e: web_sys::Event| {
            post_party_action(&game, "create", json!({}));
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
            // 入力欄フォーカス中はゲームキーを受けない。
            let in_field = e
                .target()
                .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                .map(|el| matches!(el.tag_name().as_str(), "INPUT" | "TEXTAREA" | "SELECT"))
                .unwrap_or(false);
            if !in_field {
                let piano_open = game.borrow().panels.active == Some("piano");
                if piano_open {
                    if code == "Space" {
                        e.prevent_default();
                        if !e.repeat() {
                            crate::wb_sound::set_piano_pedal(true);
                            game.borrow_mut().panels.piano.pedal = true;
                        }
                        return;
                    }
                    if let Some(semi) = piano_key_to_semi(&code) {
                        e.prevent_default();
                        if !e.repeat() {
                            play_piano_key(&game, semi);
                        }
                        return;
                    }
                    if is_move_key(&code) {
                        // ピアノ表示中は移動キーをピアノ優先で止める。
                        return;
                    }
                }
                if code == "Escape" {
                    let active = game.borrow().panels.active;
                    if let Some(name) = active {
                        panel_close(&mut game.borrow_mut(), name);
                    }
                    return;
                }
            }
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
            if code == "Space" && game.borrow().panels.active == Some("piano") {
                crate::wb_sound::set_piano_pedal(false);
                game.borrow_mut().panels.piano.pedal = false;
            }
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
            } else if game.borrow().telescope {
                // 望遠鏡中はドラッグで視点だけを動かす。
                let mut g = game.borrow_mut();
                g.tele_drag = Some((e.pointer_id(), px, py, g.tele_cam.0, g.tele_cam.1));
                let _ = canvas2.set_pointer_capture(e.pointer_id());
            } else {
                // スティック外のタップはタップ処理（原本 onPointerDown の優先順）。
                let (tx, ty) = {
                    let g = game.borrow();
                    (
                        (g.cam_x + (px - rect.width() / 2.0) / TILE).floor() as i64,
                        (g.cam_y + (py - rect.height() / 2.0) / TILE).floor() as i64,
                    )
                };
                handle_tap(&game, tx, ty);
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
            if let Some((pid, sx0, sy0, cx0, cy0)) = g.tele_drag {
                if e.pointer_id() == pid {
                    g.tele_cam = (
                        cx0 - (e.offset_x() as f64 - sx0) / TILE,
                        cy0 - (e.offset_y() as f64 - sy0) / TILE,
                    );
                }
                return;
            }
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
            if let Some((pid, ..)) = g.tele_drag {
                if e.pointer_id() == pid {
                    g.tele_drag = None;
                }
            }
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
    if let Some(sid) = v.get("selfId").and_then(|s| s.as_str()) {
        if !sid.is_empty() {
            g.self_id = sid.to_string();
        }
    }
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
            // 望遠鏡中はプレイヤーが止まる（視点だけが動く）。
            if !g.telescope {
                step_player(&mut g, dt);
            }
            contact_hit = step_mobs(&mut g, dt, cw, ch);
        }
        track_discovery_tile(&mut g, now);
        // fx イベント消化とスキル FX の段階遷移（バッチCI）。
        process_fx_events(&mut g, now);
        step_skill_fx(&mut g, now);
        step_floating_texts(&mut g.float_texts, now);
        prune_afterimages(&mut g.afterimages, now);
        step_foot_fx(&mut g, now);
        // パーティクルを進める（ヒットストップ中は止める）。
        if now >= g.hitstop_until {
            step_fx(&mut g.fx, dt);
        }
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
    // パネル群の取得・ポーリング・時間駆動と DOM 同期（バッチCI）。
    ci_frame_hooks(game, now);
    sync_panels(root, game, now);
    sync_ci_hud(root, game, now);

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
        // worldStationKinds: 周囲 ±2 タイルの設置ブロックが提供する機能の集合。
        let (px, py) = (g.x.floor() as i64, g.y.floor() as i64);
        let now = js_sys::Date::now();
        let mut kinds: Vec<&'static str> = Vec::new();
        for dy in -2..=2 {
            for dx in -2..=2 {
                if let Some(ov) = g.overrides.get(&tile_key(px + dx, py + dy)) {
                    if !is_override_active(Some(ov), now) {
                        continue;
                    }
                    if let Some(b) = &ov.block {
                        for k in placed_station_kinds(&b.item_id) {
                            if !kinds.contains(k) {
                                kinds.push(k);
                            }
                        }
                    }
                }
            }
        }
        kinds.sort();
        g.world_kinds = kinds.join(",");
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

/// パネルの開閉トグル（バッチCI で本体と接続）。
fn toggle_panel(g: &mut Game, name: &'static str) {
    if g.open_panels.contains(name) {
        panel_close(g, name);
    } else {
        panel_open(g, name);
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
    let (shx, shy) = shake_offset(g, now_ms);
    let cam_x = (if g.telescope { g.tele_cam.0 } else { g.cam_x }) + shx;
    let cam_y = (if g.telescope { g.tele_cam.1 } else { g.cam_y }) + shy;
    let ox = (cw / 2.0 - cam_x * TILE).round();
    let oy = (ch / 2.0 - cam_y * TILE).round();
    let to_sx = |wx: f64| ox + wx * TILE;
    let to_sy = |wy: f64| oy + wy * TILE;

    // 床（L_VOID は背景のまま）。
    ctx.set_image_smoothing_enabled(false);
    let x0 = ((cam_x - cw / TILE / 2.0).floor() as i32 - 1).max(0);
    let x1 = ((cam_x + cw / TILE / 2.0).floor() as i32 + 1).min(data.width - 1);
    let y0 = ((cam_y - ch / TILE / 2.0).floor() as i32 - 1).max(0);
    let y1 = ((cam_y + ch / TILE / 2.0).floor() as i32 + 1).min(data.height - 1);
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

    draw_mob_fx_layers(ctx, g, &to_sx, &to_sy, now_ms);
    draw_afterimages(ctx, g, &to_sx, &to_sy, now_ms);
    draw_ground_items(ctx, g, &to_sx, &to_sy, now_ms);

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
        if (o.x as f64 - cam_x).abs() > cw / TILE / 2.0 + 4.0
            || (o.y as f64 - cam_y).abs() > ch / TILE / 2.0 + 4.0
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
    draw_skill_fx_layer(ctx, g, &to_sx, &to_sy, now_ms);
    draw_self_swing(ctx, g, &to_sx, &to_sy, now_ms);
    draw_guild_plot_labels(ctx, g, &to_sx, &to_sy);
    draw_floating_texts(ctx, g, &to_sx, &to_sy, now_ms);
    draw_deny_fx(ctx, g, &to_sx, &to_sy, now_ms);
    draw_secret_passage_gradient(ctx, g, cw, ch, &to_sx, &to_sy);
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
    let _ = dctx.set_global_composite_operation("destination-out").ok();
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
    let _ = dctx.set_global_composite_operation("source-over").ok();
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
    let (shx, shy) = shake_offset(g, now_ms);
    let cam_x = (if g.telescope { g.tele_cam.0 } else { g.cam_x }) + shx;
    let cam_y = (if g.telescope { g.tele_cam.1 } else { g.cam_y }) + shy;
    let to_sx = |wx: f64| ((wx - cam_x) * TILE + cw / 2.0).round();
    let to_sy = |wy: f64| ((wy - cam_y) * TILE + ch / 2.0).round();

    // 地形（原点スナップで並べる。タイル上書きの実効地形が優先）。
    ctx.set_image_smoothing_enabled(false);
    let x0 = (cam_x - cw / 2.0 / TILE).floor() as i64 - 1;
    let x1 = (cam_x + cw / 2.0 / TILE).floor() as i64 + 1;
    let y0 = (cam_y - ch / 2.0 / TILE).floor() as i64 - 1;
    let y1 = (cam_y + ch / 2.0 / TILE).floor() as i64 + 1;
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
        if (wx - cam_x).abs() > cw / TILE / 2.0 + 2.0 || (wy - cam_y).abs() > ch / TILE / 2.0 + 2.0
        {
            continue;
        }
        draw_capital(ctx, to_sx(wx), to_sy(wy), &nation.color);
    }

    // 地形アクセント（水面のシマーと雨の水紋）。
    draw_world_accents(ctx, g, x0, x1, y0, y1, origin_x, origin_y, now_ms);
    draw_surface_objects(ctx, g, x0, x1, y0, y1, &to_sx, &to_sy, now_ms);
    draw_ground_items(ctx, g, &to_sx, &to_sy, now_ms);

    draw_mob_fx_layers(ctx, g, &to_sx, &to_sy, now_ms);
    draw_afterimages(ctx, g, &to_sx, &to_sy, now_ms);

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
    draw_skill_fx_layer(ctx, g, &to_sx, &to_sy, now_ms);
    draw_self_swing(ctx, g, &to_sx, &to_sy, now_ms);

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
    if now_ms - g.hurt_at < 350.0 {
        let a = (1.0 - (now_ms - g.hurt_at) / 350.0) * 0.28;
        if let Ok(grad) = ctx.create_radial_gradient(
            cw / 2.0,
            ch / 2.0,
            (cw.min(ch)) * 0.32,
            cw / 2.0,
            ch / 2.0,
            (cw.max(ch)) * 0.62,
        ) {
            grad.add_color_stop(0.0, "rgba(255,60,50,0)").ok();
            grad.add_color_stop(1.0, &format!("rgba(255,60,50,{a:.3})"))
                .ok();
            ctx.set_fill_style_canvas_gradient(&grad);
            ctx.fill_rect(0.0, 0.0, cw, ch);
        }
    }
    if night > 0.15 {
        draw_light_bloom(ctx, g, night, now_ms, &to_sx, &to_sy);
    }
    draw_particles(ctx, g, &to_sx, &to_sy, false);
    draw_particles(ctx, g, &to_sx, &to_sy, true);
    draw_floating_texts(ctx, g, &to_sx, &to_sy, now_ms);
    draw_deny_fx(ctx, g, &to_sx, &to_sy, now_ms);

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
    let _ = dctx.set_global_composite_operation("destination-out").ok();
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
    let _ = dctx.set_global_composite_operation("source-over").ok();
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
    let _ = ctx.set_global_composite_operation("lighter").ok();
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
    let _ = ctx.set_global_composite_operation("source-over").ok();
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
    // 原本 drawParticleEnhanced: 形状ごとの多層描画。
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
        match p.shape {
            "chip" => {
                let _ = ctx.rotate(p.rot);
                ctx.set_global_alpha(0.92 * ratio.min(1.0));
                ctx.set_fill_style_str(p.color);
                ctx.fill_rect(-size / 2.0, -size / 2.0, size, size);
                ctx.set_global_alpha(0.35 * ratio);
                ctx.set_fill_style_str("#ffffff");
                ctx.fill_rect(-size / 2.0, -size / 2.0, size, size * 0.32);
            }
            "leaf" => {
                let sway = (p.age * 3.0 + p.rot).sin() * 0.35;
                let _ = ctx.rotate(p.rot + sway);
                ctx.set_global_alpha(0.92 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.begin_path();
                let _ = ctx.ellipse(
                    0.0,
                    0.0,
                    size * 0.62,
                    size * 0.34,
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.fill();
                ctx.set_global_alpha(0.4 * ratio);
                ctx.set_stroke_style_str("rgba(255,255,255,0.7)");
                ctx.set_line_width(1.0);
                ctx.begin_path();
                ctx.move_to(-size * 0.5, 0.0);
                ctx.line_to(size * 0.5, 0.0);
                ctx.stroke();
            }
            "spark" => {
                let ang = p.vy.atan2(p.vx);
                let _ = ctx.rotate(ang);
                ctx.set_global_alpha(0.9 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.fill_rect(-size, -size * 0.16, size * 2.0, size * 0.32);
                ctx.set_global_alpha(0.95 * ratio);
                ctx.set_fill_style_str("#ffffff");
                ctx.fill_rect(-size * 0.45, -size * 0.08, size * 0.9, size * 0.16);
            }
            "ring" => {
                let prog = 1.0 - ratio;
                let r = size * (0.35 + prog * 0.85);
                ctx.set_global_alpha(0.75 * ratio);
                ctx.set_stroke_style_str(p.color);
                ctx.set_line_width(2.5);
                ctx.begin_path();
                let _ = ctx.ellipse(0.0, 0.0, r, r * 0.62, 0.0, 0.0, std::f64::consts::TAU);
                ctx.stroke();
                ctx.set_global_alpha(0.4 * ratio);
                ctx.set_line_width(1.2);
                ctx.begin_path();
                let _ = ctx.ellipse(
                    0.0,
                    0.0,
                    r * 0.72,
                    r * 0.72 * 0.62,
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.stroke();
            }
            "puff" => {
                ctx.set_global_alpha(0.34 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.begin_path();
                let _ = ctx.arc(
                    0.0,
                    0.0,
                    size * (1.35 - ratio * 0.35),
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.fill();
                ctx.set_global_alpha(0.22 * ratio);
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size * 0.6, 0.0, std::f64::consts::TAU);
                ctx.fill();
            }
            "glow" => {
                let _ = ctx.set_global_composite_operation("lighter");
                let pulse = 1.0 + 0.18 * (p.age * 6.0).sin();
                ctx.set_global_alpha(0.30 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size * 1.9 * pulse, 0.0, std::f64::consts::TAU);
                ctx.fill();
                ctx.set_global_alpha(0.55 * ratio);
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size * 1.05 * pulse, 0.0, std::f64::consts::TAU);
                ctx.fill();
                ctx.set_global_alpha(0.95 * ratio);
                ctx.set_fill_style_str("#ffffff");
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size * 0.42, 0.0, std::f64::consts::TAU);
                ctx.fill();
                let _ = ctx.set_global_composite_operation("source-over");
            }
            "snow" => {
                ctx.set_global_alpha(0.9 * ratio);
                ctx.set_stroke_style_str(p.color);
                ctx.set_line_width(1.2);
                for i in 0..3 {
                    let a = p.rot + i as f64 * std::f64::consts::PI / 3.0;
                    ctx.begin_path();
                    ctx.move_to(-a.cos() * size * 0.7, -a.sin() * size * 0.7);
                    ctx.line_to(a.cos() * size * 0.7, a.sin() * size * 0.7);
                    ctx.stroke();
                }
                ctx.set_global_alpha(0.75 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size * 0.3, 0.0, std::f64::consts::TAU);
                ctx.fill();
            }
            "drop" => {
                ctx.set_global_alpha(0.85 * ratio);
                ctx.set_fill_style_str(p.color);
                ctx.begin_path();
                let _ = ctx.arc(0.0, 0.0, size * 0.55, 0.0, std::f64::consts::TAU);
                ctx.fill();
                ctx.set_global_alpha(0.8 * ratio);
                ctx.set_fill_style_str("#ffffff");
                ctx.begin_path();
                let _ = ctx.arc(
                    -size * 0.18,
                    -size * 0.18,
                    size * 0.16,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.fill();
            }
            _ => {
                let _ = ctx.rotate(p.rot);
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
            let is_new = !g.mobs.contains_key(&key);
            if is_new {
                let color = mob_fx_color(&m.mob_id).unwrap_or("#ffffff");
                g.fx_events.push(FxEvent {
                    kind: "spawn".into(),
                    x: m.x as f64 + 0.5,
                    y: m.y as f64 + 0.5,
                    color: Some(color),
                    colors: None,
                    size_tiles: Some(m.size as f64),
                    mob_key: None,
                    dir_x: None,
                    stop: false,
                });
                if mob_by_id(&m.mob_id).map(|d| d.size >= 4).unwrap_or(false) {
                    g.fx_events.push(FxEvent {
                        kind: "hit".into(),
                        x: m.x as f64 + 0.5,
                        y: m.y as f64 + 0.5,
                        color: Some(color),
                        colors: None,
                        size_tiles: Some(m.size as f64),
                        mob_key: None,
                        dir_x: None,
                        stop: false,
                    });
                    start_shake(g, 4.0, epoch);
                }
            }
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
        let events = bout.events.clone();
        let (btx, bty) = (bout.state.tx, bout.state.ty);
        let teleported = bout.teleport;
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
            g.hurt_at = epoch;
        }
        // バッチCI: 行動イベント（予兆・投射物・バースト・残像）。
        let (mwx, mwy) = g.mobs.get(&key).map(|r| (r.wx, r.wy)).unwrap_or((wx, wy));
        if teleported.is_some() {
            push_afterimage(
                &mut g.afterimages,
                Afterimage {
                    x: wx,
                    y: wy,
                    face: 1,
                    size_tiles: def.size as f64,
                    mob_id: Some(placed.mob_id.clone()),
                    kind: "mob_teleport",
                    color: mob_fx_color(&placed.mob_id).unwrap_or("#c8b0ff"),
                    created_at: epoch,
                    duration_ms: 280.0,
                },
            );
            g.fx_events.push(FxEvent {
                kind: "spawn".into(),
                x: mwx,
                y: mwy,
                color: mob_fx_color(&placed.mob_id),
                colors: None,
                size_tiles: Some(def.size as f64),
                mob_key: None,
                dir_x: None,
                stop: false,
            });
        }
        // strike 中の高速移動は残像を残す。
        if speed >= 6.0 && dist_t > 0.2 {
            push_afterimage(
                &mut g.afterimages,
                Afterimage {
                    x: mwx,
                    y: mwy,
                    face: 1,
                    size_tiles: def.size as f64,
                    mob_id: Some(placed.mob_id.clone()),
                    kind: "mob_dash",
                    color: mob_fx_color(&placed.mob_id).unwrap_or("#ff8866"),
                    created_at: epoch,
                    duration_ms: 220.0,
                },
            );
        }
        for ev in &events {
            match ev.kind {
                "telegraph" => {
                    if let Some(pat) = ev.pattern {
                        if let Some(pd) = pattern_def(pat) {
                            g.telegraphs.push(MobTelegraph {
                                pattern: pat,
                                x: ev.x,
                                y: ev.y,
                                tx: btx,
                                ty: bty,
                                dir_x: ev.dir_x,
                                dir_y: ev.dir_y,
                                from: epoch,
                                until: epoch + pd.windup_ms,
                                size: def.size as f64,
                            });
                        }
                    }
                }
                "strike" => {
                    if let Some(pat) = ev.pattern {
                        if let Some(pd) = pattern_def(pat) {
                            match pd.kind {
                                PatternKind::Projectile => {
                                    g.projectiles.push(MobProjectile {
                                        pattern: pat,
                                        x: ev.x,
                                        y: ev.y,
                                        tx: btx,
                                        ty: bty,
                                        from: epoch,
                                        until: epoch + 380.0,
                                        color: mob_fx_color(&placed.mob_id).unwrap_or("#ffffff"),
                                    });
                                }
                                PatternKind::Burst => {
                                    let kind = if matches!(pat, "roar" | "gust" | "leaf_burst") {
                                        "spawn"
                                    } else {
                                        "hit"
                                    };
                                    let color = if pat == "breath_cone" {
                                        Some("#e07c3c")
                                    } else {
                                        mob_fx_color(&placed.mob_id)
                                    };
                                    g.fx_events.push(FxEvent {
                                        kind: kind.into(),
                                        x: mwx,
                                        y: mwy,
                                        color,
                                        colors: None,
                                        size_tiles: Some(def.size as f64),
                                        mob_key: None,
                                        dir_x: Some(ev.dir_x),
                                        stop: false,
                                    });
                                }
                                _ => {}
                            }
                        }
                        match pat {
                            "slam" | "club_slam" | "slam_big" | "tail_sweep" | "roar" => {
                                start_shake(g, if def.size >= 4 { 5.0 } else { 3.0 }, epoch);
                                spawn_slam_dust_fx(
                                    &mut g.fx,
                                    mwx,
                                    mwy,
                                    pattern_def(pat).map(|p| p.radius).unwrap_or(1.4),
                                );
                            }
                            "breath_cone" => {
                                spawn_fire_trail_fx(&mut g.fx, mwx, mwy, ev.dir_x, ev.dir_y);
                            }
                            "shard_burst" => {
                                spawn_ice_shatter_fx(&mut g.fx, mwx, mwy, 12);
                            }
                            _ => {}
                        }
                    }
                }
                _ => {
                    // enrage
                    g.fx_events.push(FxEvent {
                        kind: "hit".into(),
                        x: mwx,
                        y: mwy,
                        color: Some("#e2483a"),
                        colors: None,
                        size_tiles: Some(def.size as f64),
                        mob_key: None,
                        dir_x: None,
                        stop: false,
                    });
                    start_shake(g, 4.0, epoch);
                }
            }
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
            if g.panels.container.is_some() {
                g.panels.container = None;
            }
            if let Some(name) = g.panels.active {
                if name == "report" {
                    g.report_open = false;
                }
                panel_close(&mut g, name);
            }
        }) as Box<dyn FnMut(_)>);
        close_btn
            .add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
            .ok();
        cb.forget();
    }
    // パネル body へのイベント委譲（[data-wb-act] クリック / select 変更 /
    // 入力の静かな状態更新）。バッチCI のパネル群はここから dispatch される。
    if let Some(body) = query(root, "[data-wb-panel-body]") {
        {
            let game = game.clone();
            let body2 = body.clone();
            let cb = Closure::wrap(Box::new(move |e: web_sys::Event| {
                let Some(target) = e
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                else {
                    return;
                };
                let Ok(Some(act_el)) = target.closest("[data-wb-act]") else {
                    return;
                };
                let act = act_el.get_attribute("data-wb-act").unwrap_or_default();
                let arg = act_el.get_attribute("data-wb-arg").unwrap_or_default();
                let arg2 = act_el.get_attribute("data-wb-arg2").unwrap_or_default();
                on_panel_action(&game, &body2, &act, &arg, &arg2);
            }) as Box<dyn FnMut(_)>);
            body.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref())
                .ok();
            cb.forget();
        }
        {
            let game = game.clone();
            let body2 = body.clone();
            let cb = Closure::wrap(Box::new(move |e: web_sys::Event| {
                let Some(target) = e
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                else {
                    return;
                };
                on_panel_change(&game, &body2, &target);
            }) as Box<dyn FnMut(_)>);
            body.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref())
                .ok();
            cb.forget();
        }
        {
            let game = game.clone();
            let cb = Closure::wrap(Box::new(move |e: web_sys::Event| {
                let Some(target) = e
                    .target()
                    .and_then(|t| t.dyn_into::<web_sys::Element>().ok())
                else {
                    return;
                };
                on_panel_input(&game, &target);
            }) as Box<dyn FnMut(_)>);
            body.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref())
                .ok();
            cb.forget();
        }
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
        // drawFrozenPrism: 八角形グラデーション＋光沢線＋回る氷片。
        let pcx = cx;
        let pcy = foot - size_px * 0.5;
        let pr = size_px * 0.52;
        ctx.save();
        if let Ok(grad) = ctx.create_radial_gradient(pcx, pcy, pr * 0.15, pcx, pcy, pr) {
            grad.add_color_stop(0.0, "rgba(210,245,255,0.55)").ok();
            grad.add_color_stop(1.0, "rgba(120,200,255,0.35)").ok();
            ctx.set_fill_style_canvas_gradient(&grad);
        } else {
            ctx.set_fill_style_str("rgba(150,220,255,0.45)");
        }
        ctx.begin_path();
        for i in 0..8 {
            let a = i as f64 * std::f64::consts::TAU / 8.0 + std::f64::consts::PI / 8.0;
            let (vx, vy) = (pcx + a.cos() * pr, pcy + a.sin() * pr);
            if i == 0 {
                ctx.move_to(vx, vy);
            } else {
                ctx.line_to(vx, vy);
            }
        }
        ctx.close_path();
        ctx.fill();
        ctx.set_stroke_style_str("rgba(240,252,255,0.75)");
        ctx.set_line_width(1.2);
        ctx.begin_path();
        ctx.move_to(pcx - pr * 0.55, pcy + pr * 0.3);
        ctx.line_to(pcx + pr * 0.1, pcy - pr * 0.55);
        ctx.move_to(pcx - pr * 0.2, pcy + pr * 0.55);
        ctx.line_to(pcx + pr * 0.5, pcy - pr * 0.2);
        ctx.stroke();
        // 回る氷片 2 つ。
        ctx.set_fill_style_str("rgba(230,250,255,0.9)");
        for i in 0..2 {
            let a = epoch * 0.002 + i as f64 * std::f64::consts::PI;
            let (ix, iy) = (pcx + a.cos() * pr * 0.8, pcy + a.sin() * pr * 0.8);
            ctx.save();
            let _ = ctx.translate(ix, iy);
            let _ = ctx.rotate(a);
            ctx.fill_rect(-3.0, -1.2, 6.0, 2.4);
            ctx.restore();
        }
        ctx.restore();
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
    // HUD バッジ（drawMobHudAndBadges）: 警戒「!」/ 予兆ドット / ボスの王冠＋名前。
    // ※ HP バーの trail（追従残像）は MobRuntime に履歴状態が無いため未実装。
    let head_y = foot - size_px - 16.0;
    match rt.behavior.mode {
        crate::wb_mobs::MobMode::Alert => {
            let bounce = (epoch * 0.012).sin().abs() * 3.0;
            ctx.set_font("800 13px sans-serif");
            ctx.set_text_align("center");
            ctx.set_line_width(3.0);
            ctx.set_stroke_style_str("rgba(20,10,0,0.8)");
            let _ = ctx.stroke_text("!", cx, head_y - bounce);
            ctx.set_fill_style_str("#ffd23e");
            let _ = ctx.fill_text("!", cx, head_y - bounce);
        }
        crate::wb_mobs::MobMode::Windup if (epoch / 120.0) as i64 % 2 == 0 => {
            ctx.set_fill_style_str("#ff5040");
            ctx.begin_path();
            let _ = ctx.arc(cx, head_y, 3.5, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }
        _ => {}
    }
    if def.size >= 4 {
        // ボス: 王冠＋名前ラベル（激怒時は [怒]）。
        let label = if rt.behavior.enraged {
            format!("[怒] {}", def.name)
        } else {
            def.name.to_string()
        };
        ctx.set_font("700 11px sans-serif");
        ctx.set_text_align("center");
        let w = text_w(ctx, &label) + 12.0;
        ctx.set_fill_style_str("rgba(10,10,14,0.65)");
        ctx.fill_rect(cx - w / 2.0, head_y - 24.0, w, 14.0);
        ctx.set_fill_style_str("#ffd23e");
        let _ = ctx.fill_text("♛", cx - w / 2.0 - 8.0, head_y - 13.0);
        ctx.set_fill_style_str(if rt.behavior.enraged {
            "#ff9a8a"
        } else {
            "#fff"
        });
        let _ = ctx.fill_text(&label, cx, head_y - 13.0);
    }
}

// ===========================================================================
// バッチCI: パネル群・スキル・発見・タイル行為・演出の統合
// ===========================================================================

/// パネル側の TILE_ERROR_LABEL（ローカルのワープ用文言表と区別する）。
fn tile_err(code: &str) -> &'static str {
    crate::wb_panels::tile_error_label(code).unwrap_or("")
}

/// SE を名前で鳴らす（エンジン側で設定を確認する）。
fn se(name: &str) {
    if let Some(n) = WbSeName::from_str(name) {
        play_wb_se(n, WbSeOptions::default());
    }
}

/// 距離減衰つき SE。
fn se_dist(name: &str, dist_tiles: f64) {
    if let Some(n) = WbSeName::from_str(name) {
        play_wb_se(
            n,
            WbSeOptions {
                distance: Some(dist_tiles),
                ..Default::default()
            },
        );
    }
}

/// カメラシェイク開始（startShake）。
fn start_shake(g: &mut Game, amount: f64, now: f64) {
    g.shake_amount = amount;
    g.shake_started = now;
    g.shake_duration = 280.0;
}

fn shake_offset(g: &Game, now_ms: f64) -> (f64, f64) {
    if g.shake_amount <= 0.0 {
        return (0.0, 0.0);
    }
    let k = (now_ms - g.shake_started) / g.shake_duration.max(1.0);
    if k >= 1.0 {
        return (0.0, 0.0);
    }
    let decay = (1.0 - k) * g.shake_amount;
    let t = now_ms * 0.09;
    (
        (t.sin() * decay) / TILE,
        ((t * 1.3).cos() * decay * 0.7) / TILE,
    )
}

/// denyAtTile: 赤い輪＋シェイク表示＋SE error。
fn deny_at_tile(g: &mut Game, x: i64, y: i64) {
    let now = js_sys::Date::now();
    g.deny_fx = Some((x, y, now));
    se("error");
}

/// フローティングテキストを追加する。
fn float_text(g: &mut Game, x: f64, y: f64, text: &str, kind: &'static str, scale: Option<f64>) {
    let now = js_sys::Date::now();
    let mut next = g.float_next_id;
    spawn_floating_text(&mut g.float_texts, &mut next, x, y, text, kind, now, scale);
    g.float_next_id = next;
}

/// プロフィール JSON を Game へ反映する。
fn apply_profile_json(g: &mut Game, data: &Value) {
    if let Some(pv) = data.get("profile") {
        g.player_profile = Some(parse_profile(pv));
    }
}

/// ロビー系スペースか（lobby/lobby2/lobby3）。
fn is_lobby_space(space: &str) -> bool {
    space == "lobby" || space == "lobby2" || space == "lobby3"
}

/// 発見状態の読み込み（初回のみ）と保存。
fn ensure_discovery(g: &mut Game) {
    if g.disc_loaded {
        return;
    }
    g.disc_loaded = true;
    if let Ok(Some(storage)) = window().local_storage() {
        if let Ok(Some(raw)) = storage.get_item(DISCOVERY_STORAGE_KEY) {
            g.discovery = parse_discovery(Some(&raw));
            return;
        }
    }
    g.discovery = DiscoveryState::default();
}

fn save_discovery(g: &Game) {
    if let Ok(Some(storage)) = window().local_storage() {
        let _ = storage.set_item(
            DISCOVERY_STORAGE_KEY,
            &serialize_discovery_state(&g.discovery),
        );
    }
}

fn show_disc_toast(g: &mut Game, text: String) {
    let now = js_sys::Date::now();
    g.disc_toast = Some((text, now + 4500.0));
}

/// ロビーのタイル移動に伴う発見トラッキング（trackLobbyTile）。
fn track_discovery_tile(g: &mut Game, _now: f64) {
    if !is_lobby_space(&g.space) {
        g.disc_last_tile = (i64::MIN, i64::MIN);
        return;
    }
    ensure_discovery(g);
    let tile = (g.x.floor() as i64, g.y.floor() as i64);
    if tile == g.disc_last_tile {
        return;
    }
    g.disc_last_tile = tile;
    if let Some(room) = discovery_secret_room_at(tile.0, tile.1) {
        if record_secret_room_discovery(&mut g.discovery, room.id) {
            se("success");
            show_disc_toast(g, format!("🗝️ 秘密の部屋を発見！「{}」", room.name));
            save_discovery(g);
        }
    }
    let district_name = lobby_district_at(g.x, g.y);
    if let Some(def) = discovery_district_by_name(&district_name) {
        if record_district_discovery(&mut g.discovery, def.id) {
            let n = g.discovery.districts.len();
            show_disc_toast(g, format!("🗺️ 新エリア踏破！「{}」 ({}/20)", def.name, n));
            save_discovery(g);
        }
    }
}

// ---------------------------------------------------------------------------
// パネルの開閉と描画
// ---------------------------------------------------------------------------

/// パネルを開く（原本の開閉条件: ロビー系パネルはロビーでのみ）。
fn panel_open(g: &mut Game, name: &'static str) {
    match name {
        "telescope" => {
            g.telescope = true;
            g.tele_cam = (g.x, g.y);
            g.open_panels.insert("telescope");
            return;
        }
        "casino" | "arena" | "race" | "piano" | "jukebox" | "shrine" | "shooting"
        | "vault_puzzle" | "stamp" | "archive" | "guild_shop" | "guild" | "board" => {
            if !is_lobby_space(&g.space) {
                return;
            }
        }
        "machine" if g.space != "world" => {
            return;
        }
        _ => {}
    }
    if name == "stamp" || name == "archive" || name == "shrine" || name == "vault_puzzle" {
        ensure_discovery(g);
    }
    if name == "piano" {
        // ピアノを開くときはペダルを必ず解除状態から始める。
        set_piano_pedal(false);
    }
    if name == "jukebox" && g.juke_audio.is_none() {
        g.juke_audio = crate::wb_sound::JukeAudio::new();
    }
    g.open_panels.insert(name);
    g.panels.active = Some(name);
    g.panels.open_due = Some(name);
    g.panels.dirty = true;
    g.storage_open = false;
    g.menu_dirty = true;
}

/// パネルを閉じる（ピアノ/ジュークボックスの後始末を含む）。
fn panel_close(g: &mut Game, name: &str) {
    g.open_panels.remove(name);
    if name == "piano" {
        set_piano_pedal(false);
        g.panels.piano.pressed.clear();
        g.panels.piano.pedal = false;
    }
    if name == "jukebox" {
        g.panels.jukebox.playing = false;
        if let Some(audio) = g.juke_audio.take() {
            audio.close();
        }
    }
    if g.panels.active == Some(name) {
        g.panels.active = None;
    }
    if name == "telescope" {
        g.telescope = false;
    }
    g.panels.dirty = true;
    g.menu_dirty = true;
}

/// 表示中のパネル種別（コンテナ > インベントリ > アクティブパネル）。
fn visible_panel(g: &Game) -> Option<&'static str> {
    if g.panels.container.is_some() {
        return Some("container");
    }
    if g.storage_open {
        return Some("storage");
    }
    g.panels.active
}

/// パネル種別ごとのオーバーレイ外観（原本 panelStyle 群）。
fn panel_chrome(name: &str) -> (String, String, bool) {
    // (panel style 上書き, body padding, 共有ヘッダーを隠すか)
    let base = "display:block;position:absolute;box-sizing:border-box;color:#fff;overflow-y:auto;overscroll-behavior:contain;touch-action:pan-y;";
    let centered = |width: &str, bg: &str, radius: &str, extra: &str| {
        format!(
            "{base}left:50%;top:50%;transform:translate(-50%,-50%);width:{width};max-height:calc(100% - 20px);background:{bg};border-radius:{radius};border:1px solid rgba(255,255,255,0.22);z-index:6;{extra}"
        )
    };
    match name {
        "casino" => (
            centered("min(430px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "0".into(),
            true,
        ),
        "economy" => (
            centered("min(430px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "0".into(),
            true,
        ),
        "arena" => (
            centered("min(430px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "0".into(),
            true,
        ),
        "race" => (
            centered("min(430px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "0".into(),
            true,
        ),
        "guild" => (
            centered("min(430px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "0".into(),
            true,
        ),
        "trade" => (
            centered("min(430px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "0".into(),
            true,
        ),
        "codex" => (
            centered("min(430px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "0".into(),
            true,
        ),
        "guild_shop" => (
            centered("min(430px, calc(100% - 20px))", "rgba(16,20,18,0.96)", "12px", ""),
            "0".into(),
            true,
        ),
        "shrine" => (
            centered("min(480px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "14px", "border-color:rgba(255,210,120,0.3);"),
            "0".into(),
            true,
        ),
        "stamp" | "archive" | "vault_puzzle" | "shooting" | "jukebox" | "board" => (
            centered("min(430px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "0".into(),
            true,
        ),
        "machine" => (
            format!(
                "{base}left:50%;bottom:calc(10px + env(safe-area-inset-bottom, 0px));transform:translateX(-50%);width:min(340px, calc(100% - 20px));max-height:calc(100% - 20px);background:rgba(16,20,18,0.94);border-radius:12px;border:1px solid rgba(255,255,255,0.22);z-index:30;"
            ),
            "0".into(),
            true,
        ),
        "piano" => (
            format!(
                "{base}left:50%;bottom:calc(10px + env(safe-area-inset-bottom, 0px));transform:translateX(-50%);width:min(560px, calc(100% - 16px));background:rgba(12,14,22,0.94);border-radius:14px;border:1px solid rgba(255,255,255,0.22);z-index:6;overflow:hidden;"
            ),
            "0".into(),
            true,
        ),
        "arcade" => (
            format!(
                "{base}left:50%;top:50%;transform:translate(-50%,-50%);width:min(920px, calc(100% - 16px));height:calc(100% - 16px);background:rgba(10,12,18,0.97);border-radius:12px;border:1px solid rgba(255,255,255,0.22);z-index:6;"
            ),
            "0".into(),
            true,
        ),
        "report" => (
            centered("min(330px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "12px 14px".into(),
            true,
        ),
        _ => (
            centered("min(430px, calc(100% - 20px))", "rgba(12,14,22,0.95)", "12px", ""),
            "0".into(),
            true,
        ),
    }
}

/// アクティブパネルの HTML を組み立てる。
fn render_panel_html(g: &Game, now: f64) -> Option<String> {
    let name = visible_panel(g)?;
    let profile = g.player_profile.as_ref();
    let html = match name {
        "storage" => return None, // 既存の render_storage_panel が担当
        "container" => {
            let c = g.panels.container.as_ref()?;
            let p = profile?;
            container_panel_html(c, p)
        }
        "casino" => casino_html(&g.panels.casino, now),
        "economy" => {
            let ctx = EconomyCtx {
                space: g.space.clone(),
                station: g.station.clone(),
                genre: g.station_genre.clone(),
                world_kinds: g
                    .world_kinds
                    .split(',')
                    .filter(|s| !s.is_empty())
                    .map(|s| s.to_string())
                    .collect(),
            };
            economy_html(&g.panels.economy, &ctx, profile, now)
        }
        "arena" => arena_html(&g.panels.arena),
        "race" => racing_html(&g.panels.racing, now, &fmt_clock_hm),
        "guild" => {
            let ctx = GuildBoardCtx {
                invite_guild_id: g.panels.invite_guild_id.clone(),
                player_x: g.x,
                player_y: g.y,
                fmt_datetime: String::new(),
            };
            guild_board_html(
                &g.panels.guild,
                &g.nations,
                profile,
                &ctx,
                &fmt_clock_hm,
                &fmt_datetime_md,
            )
        }
        "trade" => trade_html(&g.panels.trade, profile),
        "codex" => codex_html(&g.panels.codex, profile),
        "stamp" => stamp_html(
            &g.panels.stamp,
            &g.discovery,
            g.x,
            g.y,
            &lobby_district_at(g.x, g.y),
        ),
        "archive" => archive_html(&g.panels.archive, &g.discovery),
        "shrine" => shrine_html(&g.panels.shrine, g.discovery.fortune_count as usize, now),
        "vault_puzzle" => vault_html(&g.panels.vault, g.discovery.vault_clears as usize),
        "shooting" => shooting_html(&g.panels.shooting, g.discovery.best_shooting_score),
        "jukebox" => jukebox_html(&g.panels.jukebox),
        "guild_shop" => guild_shop_html(&g.panels.guild_shop, profile),
        "machine" => {
            let m = g.panels.machine.as_ref()?;
            machine_html(m, profile)
        }
        "piano" => piano_html(&g.panels.piano, now),
        "board" => board_html(&g.panels.board, g.logged_in, &fmt_datetime_md),
        "stall" => {
            let s = g.panels.stall.as_ref()?;
            stall_html(s, profile)
        }
        "sign" => {
            let (x, y) = g.panels.sign?;
            sign_html(x, y)
        }
        "fortify" => {
            let f = g.panels.fortify.as_ref()?;
            fortify_html(f)
        }
        "seed" => {
            let (x, y) = g.panels.seed_picker?;
            let _ = (x, y);
            let p = profile?;
            seed_picker_html(p)
        }
        "report" => report_html(&g.panels.report_text),
        "arcade" => {
            let slug = g.station_arcade.clone().unwrap_or_default();
            let title = arcade_title(&slug);
            format!(
                "<div style=\"display:flex;align-items:center;gap:8px;padding:10px 12px\"><strong>{}</strong><span style=\"flex:1\"></span><button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div><div data-wb-arcade-mount=\"1\" data-online-game=\"{}\" style=\"height:calc(100% - 45px)\"></div>",
                esc(title.unwrap_or("アーケード")),
                PANEL_BTN,
                esc(&slug),
            )
        }
        _ => return None,
    };
    Some(html)
}

/// パネル DOM の同期（sync_hud の後に呼ぶ）。
fn sync_panels(root: &web_sys::Element, game: &Rc<RefCell<Game>>, now: f64) {
    let Some(panel) = query(root, "[data-wb-panel]") else {
        return;
    };
    let (visible, html, chrome) = {
        let mut g = game.borrow_mut();
        match visible_panel(&g) {
            None => (false, String::new(), None),
            Some("storage") => (true, String::new(), None), // 既存描画に任せる
            Some(name) => {
                let html = render_panel_html(&g, now).unwrap_or_default();
                let changed = g.panels.dirty || html != g.panels.last_html;
                if changed {
                    g.panels.last_html = html.clone();
                    g.panels.dirty = false;
                }
                (
                    true,
                    if changed { html } else { String::new() },
                    Some(panel_chrome(name)),
                )
            }
        }
    };
    if !visible {
        set_display(&panel, "none");
        return;
    }
    let Some((style, body_pad, hide_head)) = chrome else {
        return; // storage は render_storage_panel が表示を管理する
    };
    let html_el: &HtmlElement = panel.dyn_ref::<HtmlElement>().unwrap();
    html_el.set_attribute("style", &style).ok();
    if let Some(head) = query(&panel, "[data-wb-panel-head]") {
        set_display(&head, if hide_head { "none" } else { "flex" });
    }
    if !html.is_empty() {
        if let Some(body) = query(&panel, "[data-wb-panel-body]") {
            let body_el: &HtmlElement = body.dyn_ref::<HtmlElement>().unwrap();
            body_el
                .set_attribute("style", &format!("padding:{body_pad}"))
                .ok();
            body_el.set_inner_html(&html);
            // アーケードはマウント先にオンラインゲームを差し込む。
            if let Some(mount) = query(&panel, "[data-wb-arcade-mount]") {
                if let Some(slug) = mount.get_attribute("data-online-game") {
                    if !slug.is_empty() {
                        crate::online_shell::mount(&mount, &slug);
                    }
                }
            }
        }
    }
    {
        let g = game.borrow();
        draw_casino_confetti(&panel, &g, now);
    }
    set_display(&panel, "block");
}

/// カジノ紙吹雪（決定的粒子を経過時間から解析的に描く）。
fn draw_casino_confetti(panel: &web_sys::Element, g: &Game, now: f64) {
    let Some(cel) = &g.panels.casino.celebration else {
        return;
    };
    if cel.tier <= 0 {
        return;
    }
    let Some(canvas_el) = query(panel, "[data-wb-casino-confetti]") else {
        return;
    };
    let Some(canvas) = canvas_el.dyn_ref::<HtmlCanvasElement>() else {
        return;
    };
    let (count, dur, _, _) = tier_fx(cel.tier);
    let elapsed = now - cel.started_ms;
    if elapsed < 0.0 || elapsed > dur + 1600.0 {
        return;
    }
    let w = canvas.client_width() as f64;
    let h = canvas.client_height() as f64;
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    if canvas.width() != w as u32 {
        canvas.set_width(w as u32);
    }
    if canvas.height() != h as u32 {
        canvas.set_height(h as u32);
    }
    let Ok(Some(c)) = canvas.get_context("2d") else {
        return;
    };
    let Ok(ctx) = c.dyn_into::<CanvasRenderingContext2d>() else {
        return;
    };
    ctx.clear_rect(0.0, 0.0, w, h);
    let fade = if elapsed > dur {
        (1.0 - (elapsed - dur) / 1600.0).clamp(0.0, 1.0)
    } else {
        1.0
    };
    for p in confetti_particles(count, cel.seed) {
        let t = elapsed / 1000.0 - p.delay * 2.0;
        if t < 0.0 {
            continue;
        }
        let px = (p.x + p.vx * t * 0.16 + (t * 2.2 + p.spin).sin() * 0.012) * w;
        let py = (p.y + p.vy * t * 0.22 + 0.16 * t * t) * h;
        if py > h + 12.0 {
            continue;
        }
        ctx.save();
        ctx.set_global_alpha(0.92 * fade);
        let _ = ctx.translate(px, py);
        let _ = ctx.rotate(p.spin * t);
        ctx.set_fill_style_str(p.color);
        ctx.fill_rect(-p.size / 2.0, -p.size / 4.0, p.size, p.size / 2.0);
        ctx.restore();
    }
    ctx.set_global_alpha(1.0);
}

/// コンテナパネルの HTML（原本 openContainer のパネル構成）。
fn container_panel_html(c: &ContainerState, p: &PlayerProfile) -> String {
    let mut h = String::new();
    h.push_str(&format!(
        "<div style=\"display:flex;align-items:center;gap:8px\"><strong>収納</strong><span style=\"flex:1\"></span><button type=\"button\" data-wb-act=\"panel-close\" style=\"{}\">閉じる</button></div>",
        PANEL_BTN
    ));
    if c.space == "world" && c.mine {
        h.push_str("<div style=\"display:flex;gap:6px;align-items:center;margin-top:8px;flex-wrap:wrap\"><span style=\"font-size:12px;opacity:0.85\">公開範囲:</span>");
        for (scope, label) in ACCESS_SCOPES {
            let sel = c.access == scope;
            h.push_str(&format!(
                "<button type=\"button\" data-wb-act=\"cont-access\" data-wb-arg=\"{scope}\" style=\"{btn};min-height:30px;padding:2px 10px;{extra}\">{label}</button>",
                btn = PANEL_BTN,
                extra = if sel {
                    "background:rgba(255,210,62,0.85);color:#17171f;border-color:#ffd23e"
                } else {
                    ""
                },
            ));
        }
        h.push_str("</div>");
    }
    h.push_str("<div style=\"margin-top:10px\">");
    h.push_str(&container_slots_html(&c.slots, &c.held, "container"));
    h.push_str("</div><hr style=\"border:none;border-top:1px solid rgba(255,255,255,0.15);margin:10px 0\" />");
    h.push_str(&container_slots_html(
        &profile_slots_as_container(&p.storage),
        &c.held,
        "profile_storage",
    ));
    h.push_str(
        "<hr style=\"border:none;border-top:1px solid rgba(255,255,255,0.15);margin:10px 0\" />",
    );
    h.push_str(&container_slots_html(
        &profile_slots_as_container(&p.hotbar),
        &c.held,
        "profile_hotbar",
    ));
    let all_empty = c.slots.iter().all(|s| s.is_none());
    if all_empty {
        h.push_str(&format!(
            "<button type=\"button\" data-wb-act=\"cont-collect\" style=\"{};width:100%;margin-top:10px\">回収</button>",
            PANEL_BTN
        ));
    }
    h
}

/// 通報フォームの HTML。
fn report_html(text: &str) -> String {
    let disabled = if text.trim().is_empty() {
        " disabled"
    } else {
        ""
    };
    format!(
        "<div style=\"display:flex;align-items:center;gap:8px\"><strong>通報</strong><span style=\"flex:1\"></span><button type=\"button\" data-wb-act=\"panel-close\" style=\"{btn}\">閉じる</button></div>\
<p style=\"font-size:12px;opacity:0.85;margin:8px 0\">困ったことがあれば運営へ知らせてください。</p>\
<textarea data-wb-report-text=\"1\" rows=\"3\" maxlength=\"300\" style=\"width:100%;box-sizing:border-box;padding:8px;border-radius:8px;border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.06);color:#fff\">{text}</textarea>\
<button type=\"button\" data-wb-act=\"report-send\"{disabled} style=\"{btn};width:100%;margin-top:8px\">送信</button>",
        btn = PANEL_BTN,
        text = esc(text),
    )
}

/// 署名パネル（看板編集）の HTML。
fn sign_html(_x: i64, _y: i64) -> String {
    format!(
        "<div style=\"display:flex;align-items:center;gap:8px\"><strong>看板</strong><span style=\"flex:1\"></span><button type=\"button\" data-wb-act=\"panel-close\" style=\"{btn}\">閉じる</button></div>\
<input data-wb-sign-text=\"1\" maxlength=\"40\" placeholder=\"看板の文（40文字まで）\" style=\"width:100%;box-sizing:border-box;margin-top:10px;padding:8px;border-radius:8px;border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.06);color:#fff\" />\
<button type=\"button\" data-wb-act=\"sign-write\" style=\"{btn};width:100%;margin-top:8px\">書く</button>",
        btn = PANEL_BTN,
    )
}

const PANEL_BTN: &str = "min-height:40px;padding:6px 14px;border-radius:10px;cursor:pointer;border:1px solid rgba(255,255,255,0.25);background:rgba(255,255,255,0.06);color:inherit;touch-action:manipulation";

/// 時刻整形（HH:MM）。
fn fmt_clock_hm(ms: f64) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms));
    format!("{:02}:{:02}", d.get_hours(), d.get_minutes())
}

/// 日時整形（M/D HH:MM）。
fn fmt_datetime_md(ms: f64) -> String {
    let d = js_sys::Date::new(&wasm_bindgen::JsValue::from_f64(ms));
    format!(
        "{}/{} {:02}:{:02}",
        d.get_month() + 1,
        d.get_date(),
        d.get_hours(),
        d.get_minutes()
    )
}

// ---------------------------------------------------------------------------
// パネルの取得・ポーリング・時間駆動
// ---------------------------------------------------------------------------

/// パネル用 GET（完了時に Game を書き換える）。
fn panel_get(
    game: &Rc<RefCell<Game>>,
    url: String,
    done: impl FnOnce(&mut Game, u16, &Value) + 'static,
) {
    let game = game.clone();
    spawn_local(async move {
        let res = fetch_json(&url).await;
        let mut g = game.borrow_mut();
        if let Some((status, data)) = res {
            done(&mut g, status, &data);
        }
        g.panels.dirty = true;
    });
}

/// パネル用 POST。
fn panel_post(
    game: &Rc<RefCell<Game>>,
    url: &str,
    body: Value,
    done: impl FnOnce(&mut Game, u16, &Value) + 'static,
) {
    let game = game.clone();
    let url = url.to_string();
    spawn_local(async move {
        let res = fetch_send("POST", &url, Some(body), false).await;
        let mut g = game.borrow_mut();
        if let Some((status, data)) = res {
            done(&mut g, status, &data);
        }
        g.panels.dirty = true;
    });
}

fn fetch_casino(game: &Rc<RefCell<Game>>) {
    panel_get(game, "/api/worldbox/casino".into(), |g, status, v| {
        let c = &mut g.panels.casino;
        match status {
            200 => {
                c.load = LoadState::Ready;
                c.data = Some(v.clone());
            }
            401 | 403 => c.load = LoadState::Guest,
            _ => {
                if c.load != LoadState::Ready {
                    c.load = LoadState::Unavailable;
                }
            }
        }
    });
    panel_get(
        game,
        "/api/worldbox/casino-tournament".into(),
        |g, status, v| {
            if status == 200 {
                g.panels.casino.tournament = Some(v.clone());
            }
        },
    );
}

fn fetch_arena_all(game: &Rc<RefCell<Game>>) {
    panel_get(game, "/api/worldbox/arena".into(), |g, status, v| {
        let a = &mut g.panels.arena;
        match status {
            200 => {
                a.load = LoadState::Ready;
                a.arena = Some(v.clone());
            }
            401 | 403 => a.load = LoadState::Guest,
            _ => {
                if a.load != LoadState::Ready {
                    a.load = LoadState::Unavailable;
                }
            }
        }
    });
    panel_get(game, "/api/worldbox/pvp".into(), |g, _status, v| {
        g.panels.arena.pvp = Some(v.clone());
    });
    panel_get(game, "/api/worldbox/tournament".into(), |g, _status, v| {
        g.panels.arena.tournament = Some(v.clone());
    });
}

fn fetch_racing(game: &Rc<RefCell<Game>>) {
    panel_get(game, "/api/worldbox/racing".into(), |g, status, v| {
        let r = &mut g.panels.racing;
        match status {
            200 => {
                r.load = LoadState::Ready;
                r.data = Some(v.clone());
                r.server_now = jnum(v, "now").unwrap_or(0.0);
                r.client_now = js_sys::Date::now();
            }
            401 | 403 => r.load = LoadState::Guest,
            _ => {
                if r.load != LoadState::Ready {
                    r.load = LoadState::Unavailable;
                }
            }
        }
    });
}

fn fetch_trade(game: &Rc<RefCell<Game>>, id: Option<&str>) {
    let url = match id {
        Some(id) => format!("/api/worldbox/trade?id={id}"),
        None => "/api/worldbox/trade".to_string(),
    };
    panel_get(game, url, |g, _status, v| {
        apply_trade_view(g, v);
    });
}

/// 取引ビューの反映（applyServerTrade）。
fn apply_trade_view(g: &mut Game, v: &Value) {
    let trade = v.get("trade").cloned().unwrap_or(Value::Null);
    g.trade_view = if trade.is_null() {
        None
    } else {
        Some(trade.clone())
    };
    let t = &mut g.panels.trade;
    t.balance = v.get("balance").and_then(|b| b.as_i64());
    let prev_id = t
        .trade
        .as_ref()
        .and_then(|t| t.get("id"))
        .and_then(|i| i.as_str())
        .map(|s| s.to_string());
    let new_id = trade
        .get("id")
        .and_then(|i| i.as_str())
        .map(|s| s.to_string());
    if trade.is_null() {
        t.trade = None;
    } else {
        let state = jstr(&trade, "state");
        if state == "completed" {
            t.msg = Some("取引完了".into());
            t.trade = None;
            g.trade_view = None;
        } else if state == "cancelled" {
            t.msg = Some("取引終了".into());
            t.trade = None;
            g.trade_view = None;
        } else {
            if prev_id != new_id {
                // 自分の提示をドラフトへ同期する。
                let my_id = g.self_id.clone();
                let sides = ["a", "b"];
                for side in sides {
                    if let Some(s) = trade.get(side) {
                        if jstr(s, "id") == my_id {
                            t.draft_items = offer_items(s);
                            let coins = s.get("coins").and_then(|c| c.as_i64()).unwrap_or(0);
                            t.draft_coins_text = if coins == 0 {
                                String::new()
                            } else {
                                coins.to_string()
                            };
                        }
                    }
                }
            }
            t.trade = Some(trade);
        }
    }
    g.panels.dirty = true;
}

fn fetch_economy_open(game: &Rc<RefCell<Game>>) {
    // プロフィール（401→guest / 他→unavailable）。
    panel_get(game, "/api/worldbox/profile".into(), |g, status, v| {
        let e = &mut g.panels.economy;
        match status {
            200 => {
                e.load = LoadState::Ready;
                apply_profile_json(g, &json!({ "profile": v }));
            }
            401 | 403 => e.load = LoadState::Guest,
            _ => {
                if e.load != LoadState::Ready {
                    e.load = LoadState::Unavailable;
                }
            }
        }
    });
    fetch_economy_bridge(game);
    fetch_exchange(game);
    // steal 対象（同空間のプレゼンス）。
    let space = game.borrow().space.clone();
    panel_get(
        game,
        format!("/api/worldbox/presence?space={space}"),
        |g, _status, v| {
            let mut targets = Vec::new();
            if let Some(list) = v.get("players").and_then(|p| p.as_array()) {
                for p in list {
                    let id = jstr(p, "id");
                    if !id.is_empty() && id != g.self_id {
                        targets.push((id, jstr(p, "name")));
                    }
                }
            }
            g.panels.economy.steal_targets = targets;
        },
    );
}

fn fetch_economy_bridge(game: &Rc<RefCell<Game>>) {
    panel_get(game, "/api/worldbox/economy".into(), |g, _status, v| {
        g.panels.economy.bridge = Some(v.clone());
    });
}

fn fetch_exchange(game: &Rc<RefCell<Game>>) {
    panel_get(game, "/api/worldbox/exchange".into(), |g, _status, v| {
        g.panels.economy.token = Some(v.clone());
    });
}

fn fetch_guild_shop(game: &Rc<RefCell<Game>>) {
    panel_get(game, "/api/worldbox/guild-shop".into(), |g, _status, v| {
        g.panels.guild_shop.shop = Some(v.clone());
    });
}

fn fetch_board(game: &Rc<RefCell<Game>>) {
    panel_get(game, "/api/worldbox/board".into(), |g, _status, v| {
        let b = &mut g.panels.board;
        b.posts = v
            .get("posts")
            .and_then(|p| p.as_array())
            .cloned()
            .unwrap_or_default();
        b.loaded = true;
    });
}

fn fetch_stall(game: &Rc<RefCell<Game>>, x: i64, y: i64) {
    panel_get(
        game,
        format!("/api/worldbox/stalls?x={x}&y={y}"),
        move |g, _status, v| {
            if let Some(s) = g.panels.stall.as_mut() {
                if s.x == x && s.y == y {
                    match v.get("stall") {
                        Some(stall) if !stall.is_null() => {
                            s.info = StallLoad::Loaded(stall.clone());
                            s.mine = stall.get("mine").and_then(|m| m.as_bool()).unwrap_or(false);
                        }
                        _ => s.info = StallLoad::Empty,
                    }
                }
            }
        },
    );
}

fn fetch_machine(game: &Rc<RefCell<Game>>, x: i64, y: i64) {
    panel_get(
        game,
        format!("/api/worldbox/machines?x={x}&y={y}"),
        move |g, _status, v| match v.get("machine") {
            Some(m) if !m.is_null() => {
                if let Some(ms) = g.panels.machine.as_mut() {
                    ms.machine = Some(m.clone());
                }
                apply_profile_json(g, v);
            }
            _ => {
                g.panels.machine = None;
                if g.panels.active == Some("machine") {
                    panel_close(g, "machine");
                }
            }
        },
    );
}

fn fetch_container(game: &Rc<RefCell<Game>>, x: i64, y: i64, item_id: &str, space: &str) {
    let url = if space == "world" {
        format!("/api/worldbox/containers?x={x}&y={y}")
    } else {
        format!("/api/worldbox/containers?x={x}&y={y}&space={space}")
    };
    let item_id = item_id.to_string();
    let space = space.to_string();
    panel_get(game, url, move |g, _status, v| {
        if let Some(err) = v.get("error").and_then(|e| e.as_str()) {
            g.panels.container = None;
            let label = tile_err(err);
            g.set_tile_msg(label, true);
            return;
        }
        let Some(c) = v.get("container") else {
            return;
        };
        let slots: Vec<Option<(String, i64)>> = c
            .get("slots")
            .and_then(|s| s.as_array())
            .map(|arr| {
                arr.iter()
                    .map(|s| {
                        if s.is_null() {
                            None
                        } else {
                            Some((
                                jstr(s, "id"),
                                s.get("count").and_then(|n| n.as_i64()).unwrap_or(0),
                            ))
                        }
                    })
                    .collect()
            })
            .unwrap_or_default();
        g.panels.container = Some(ContainerState {
            x,
            y,
            space: space.clone(),
            item_id: item_id.clone(),
            slots,
            access: jstr(c, "access"),
            mine: v.get("mine").and_then(|m| m.as_bool()).unwrap_or(false),
            held: None,
        });
        g.storage_open = false;
        g.held_slot = None;
    });
}

/// 地面ドロップの取得（空間ごと、4 秒ポーリング）。
fn fetch_ground_items(game: &Rc<RefCell<Game>>) {
    let space = game.borrow().space.clone();
    panel_get(
        game,
        format!("/api/worldbox/ground-items?space={space}"),
        move |g, _status, v| {
            let mut items = Vec::new();
            if let Some(list) = v.get("items").and_then(|i| i.as_array()) {
                for it in list {
                    let id = jstr(it, "id");
                    if id.is_empty() || id.len() > 64 {
                        continue;
                    }
                    let count = it
                        .get("count")
                        .and_then(|c| c.as_f64())
                        .unwrap_or(0.0)
                        .floor() as i64;
                    if count < 1 {
                        continue;
                    }
                    items.push(GroundItemW {
                        id,
                        item_id: jstr(it, "itemId"),
                        count,
                        x: it.get("x").and_then(|n| n.as_f64()).unwrap_or(0.0),
                        y: it.get("y").and_then(|n| n.as_f64()).unwrap_or(0.0),
                    });
                    if items.len() >= 200 {
                        break;
                    }
                }
            }
            g.ground_items = items;
        },
    );
}

/// 地表オブジェクトの枯渇状態の取得。
fn fetch_surface_states(game: &Rc<RefCell<Game>>) {
    panel_get(game, "/api/worldbox/objects".into(), |g, _status, v| {
        let mut map = HashMap::new();
        if let Some(states) = v.get("states").and_then(|s| s.as_object()) {
            for (k, val) in states {
                if let Some(n) = val.as_f64() {
                    map.insert(k.clone(), n);
                }
            }
        }
        g.surface_states = map;
    });
}

/// パネル開閉に伴う取得と定期ポーリング（step_frame から呼ぶ）。
fn ci_frame_hooks(game: &Rc<RefCell<Game>>, now: f64) {
    let (open_due, active) = {
        let mut g = game.borrow_mut();
        (g.panels.open_due.take(), g.panels.active)
    };
    if let Some(name) = open_due {
        match name {
            "casino" => fetch_casino(game),
            "arena" => fetch_arena_all(game),
            "race" => fetch_racing(game),
            "economy" => fetch_economy_open(game),
            "guild" => fetch_guild_tab(game, "requests"),
            "guild_shop" => fetch_guild_shop(game),
            "board" => fetch_board(game),
            "trade" => fetch_trade(game, None),
            "stall" => {
                let xy = game.borrow().panels.stall.as_ref().map(|s| (s.x, s.y));
                if let Some((x, y)) = xy {
                    fetch_stall(game, x, y);
                }
            }
            "machine" => {
                let xy = game.borrow().panels.machine.as_ref().map(|m| (m.x, m.y));
                if let Some((x, y)) = xy {
                    fetch_machine(game, x, y);
                }
            }
            _ => {}
        }
    }
    // 定期ポーリング（3 秒: casino/arena/racing、4 秒: trade・地面ドロップ）。
    let (poll_panels, poll_trade, poll_ground) = {
        let mut g = game.borrow_mut();
        let mut pp = false;
        if now - g.panels.last_poll_at >= 3000.0 {
            g.panels.last_poll_at = now;
            pp = true;
        }
        let mut pt = false;
        if now - g.last_trade_at >= 4000.0 {
            g.last_trade_at = now;
            pt = true;
        }
        let mut pg = false;
        if g.ground_space != g.space {
            g.ground_space = g.space.clone();
            g.ground_items.clear();
            pg = true;
        }
        if now - g.last_ground_at >= 4000.0 {
            g.last_ground_at = now;
            pg = true;
        }
        (pp, pt, pg)
    };
    if poll_panels {
        match active {
            Some("casino") => fetch_casino(game),
            Some("arena") => fetch_arena_all(game),
            Some("race") => fetch_racing(game),
            _ => {}
        }
    }
    if poll_trade {
        fetch_trade(game, None);
    }
    if poll_ground {
        fetch_ground_items(game);
    }
    panel_tick(game, now);
}

/// ギルドボードのタブ別取得。
fn fetch_guild_tab(game: &Rc<RefCell<Game>>, tab: &str) {
    match tab {
        "requests" => panel_get(game, "/api/worldbox/requests".into(), |g, _s, v| {
            g.panels.guild.requests = Some(v.clone());
        }),
        "goals" => panel_get(game, "/api/worldbox/union-goals".into(), |g, _s, v| {
            g.panels.guild.goals = Some(v.clone());
        }),
        "settings" => panel_get(game, "/api/worldbox/nation-settings".into(), |g, _s, v| {
            g.panels.guild.settings = Some(v.clone());
        }),
        "war" => panel_get(game, "/api/worldbox/war".into(), |g, _s, v| {
            g.panels.guild.war = Some(v.clone());
        }),
        "board" => {
            panel_get(
                game,
                "/api/worldbox/chat?channel=union&space=lobby".into(),
                |g, _s, v| {
                    g.panels.guild.board_posts = v
                        .get("messages")
                        .and_then(|m| m.as_array())
                        .cloned()
                        .unwrap_or_default();
                },
            );
            panel_get(game, "/api/worldbox/union-settings".into(), |g, _s, v| {
                g.panels.guild.union_settings = Some(v.clone());
            });
        }
        _ => {}
    }
}

/// 時間駆動の更新（カジノ演出・射的・ジュークボックス・合成・ピアノ）。
fn panel_tick(game: &Rc<RefCell<Game>>, now: f64) {
    let mut g = game.borrow_mut();
    let dt = ((now - g.panels.last_tick_at) / 1000.0).clamp(0.0, 0.1);
    g.panels.last_tick_at = now;
    let active = g.panels.active;
    // カジノのスロット演出。
    if let Some((data, started, stage)) = g.casino_spin.take() {
        let elapsed = now - started;
        let c = &mut g.panels.casino;
        let mut next_stage = stage;
        if stage == 0 && elapsed >= 450.0 {
            c.stopped = 1;
            next_stage = 1;
            se("place");
        }
        if stage <= 1 && elapsed >= 950.0 {
            c.stopped = 2;
            next_stage = 2;
            if c.reach {
                for i in 0..5 {
                    let _ = i;
                }
                se("note");
            }
        }
        let finish_at = if c.reach { 2250.0 } else { 1450.0 };
        if elapsed >= finish_at {
            finish_casino_play(&mut g, &data);
        } else {
            // 回転中のリールは 70ms ごとに更新する見た目だけ。
            if (elapsed / 70.0).floor() != ((elapsed - dt * 1000.0) / 70.0).floor() {
                for i in c.stopped..3 {
                    c.reels[i] = (js_sys::Math::random() * 6.0).floor() as i64;
                }
            }
            g.casino_spin = Some((data, started, next_stage));
            g.panels.dirty = true;
        }
    }
    // カジノの遅延確定（ルーレット/ダイス/セブン）。
    if let Some((data, at, kind)) = g.casino_delayed.take() {
        if now >= at {
            match kind.as_str() {
                "seven" => {
                    let c = &mut g.panels.casino;
                    c.rolling7 = None;
                    c.last_spin = Some(data.clone());
                    finish_casino_play(&mut g, &data);
                }
                _ => finish_casino_play(&mut g, &data),
            }
        } else {
            if kind == "seven" {
                let c = &mut g.panels.casino;
                if let Some(r) = c.rolling7.as_mut() {
                    for cell in r.iter_mut() {
                        if cell.is_none() {
                            *cell = Some((js_sys::Math::random() * 10.0).floor() as i64);
                        }
                    }
                }
                g.panels.dirty = true;
            }
            g.casino_delayed = Some((data, at, kind));
        }
    }
    // お祝いの消滅。
    if let Some(celeb) = &g.panels.casino.celebration {
        let (_, dur, _, _) = tier_fx(celeb.tier);
        if now - celeb.started_ms > dur + 1600.0 {
            g.panels.casino.celebration = None;
            g.panels.dirty = true;
        }
    }
    // 射的。
    if active == Some("shooting") && g.panels.shooting.phase == "playing" {
        let mut rng = || js_sys::Math::random();
        if shooting_step(&mut g.panels.shooting, dt, &mut rng) {
            let score = g.panels.shooting.score;
            record_shooting_score(&mut g.discovery, score);
            save_discovery(&g);
            se("success");
        }
        g.panels.dirty = true;
    }
    // ジュークボックス。
    if active == Some("jukebox") && g.panels.jukebox.playing {
        let j = &mut g.panels.jukebox;
        let interval = juke_interval_ms(j.bpm);
        if now - j.last_step_ms >= interval {
            j.last_step_ms = now;
            j.step = (j.step + 1) % 8;
            let step = j.step;
            let grid = j.grid;
            let wave = j.wave.clone();
            if let Some(audio) = &g.juke_audio {
                for row in 0..5 {
                    if grid[row][step] {
                        audio.play_note(JUKE_PITCH_FREQS[row], &wave);
                    }
                }
            }
            g.panels.dirty = true;
        }
    }
    // 合成の完了（2.4 秒）。
    if g.panels.economy.craft_busy && now - g.panels.economy.craft_started_ms >= 2400.0 {
        g.panels.economy.craft_busy = false;
        if let Some(data) = g.craft_pending.take() {
            apply_profile_json(&mut g, &data);
            let crafted = jstr(&data, "craftedId");
            let crafted = if crafted.is_empty() {
                "mystery_lump".to_string()
            } else {
                crafted
            };
            let rare = jstr(&data, "rareId");
            let cname = item_by_id(&crafted).map(|d| d.name).unwrap_or("何か");
            let msg = if rare.is_empty() {
                format!("{cname}ができた")
            } else {
                let rname = item_by_id(&rare).map(|d| d.name).unwrap_or("何か");
                format!("{cname}ができた（{rname}も）")
            };
            g.panels.economy.crafted =
                Some((crafted, if rare.is_empty() { None } else { Some(rare) }));
            g.panels.economy.msg = Some(msg);
            se("success");
        }
        g.panels.dirty = true;
    }
    // ピアノの打鍵表示（160ms で消える）。
    if active == Some("piano") {
        let before = g.panels.piano.pressed.len();
        g.panels.piano.pressed.retain(|(_, at)| now - at < 160.0);
        if g.panels.piano.pressed.len() != before {
            g.panels.dirty = true;
        }
    }
    // 祠のシェイク終了で再描画。
    if active == Some("shrine")
        && g.panels.shrine.shaking_until > 0.0
        && now >= g.panels.shrine.shaking_until
        && g.panels.shrine.fortune.is_none()
    {
        g.panels.dirty = true;
    }
    // 競馬のカウントダウン（1 秒ごとに再描画）。
    if active == Some("race") && (now / 1000.0).floor() != ((now - dt * 1000.0) / 1000.0).floor() {
        g.panels.dirty = true;
    }
}

/// カジノの結果確定（finishPlay）。
fn finish_casino_play(g: &mut Game, data: &Value) {
    let c = &mut g.panels.casino;
    c.spinning = false;
    c.busy = false;
    c.stopped = 3;
    if let Some(ev) = data.get("event").and_then(|e| e.as_str()) {
        match ev {
            "super_jackpot" => {
                start_celebration(g, 4, ji(data, "payout"));
            }
            "seven_bonus" => {
                let tier = win_tier(ji(data, "payout"), ji(data, "bet")).max(3);
                start_celebration(g, tier, ji(data, "payout"));
            }
            "kakuhen_start" => {
                start_celebration(g, 2, ji(data, "payout"));
            }
            "penalty" | "six_confiscate" => {
                g.panels.casino.celebration = Some(Celebration {
                    tier: 0,
                    amount: 0,
                    started_ms: js_sys::Date::now(),
                    seed: (js_sys::Math::random() * 1_000_000_000.0) as u64,
                });
                se("error");
            }
            _ => {}
        }
    } else if ji(data, "payout") > 0 {
        let tier = win_tier(ji(data, "payout"), ji(data, "bet"));
        if tier > 0 {
            start_celebration(g, tier, ji(data, "payout"));
        } else {
            se("coin");
        }
    } else {
        se("error");
    }
    apply_profile_json(g, data);
    if let Some(d) = data.get("casino") {
        g.panels.casino.data = Some(d.clone());
    }
    g.panels.dirty = true;
}

fn start_celebration(g: &mut Game, tier: i32, amount: i64) {
    g.panels.casino.celebration = Some(Celebration {
        tier,
        amount,
        started_ms: js_sys::Date::now(),
        seed: (js_sys::Math::random() * 1_000_000_000.0) as u64,
    });
    se("success");
}

// ---------------------------------------------------------------------------
// パネルのアクション委譲（[data-wb-act]）
// ---------------------------------------------------------------------------

/// パネル内の input 値（セレクタは data 属性）。
fn panel_val(body: &web_sys::Element, selector: &str) -> String {
    query(body, selector)
        .and_then(|el| el.dyn_into::<HtmlInputElement>().ok())
        .map(|i| i.value())
        .unwrap_or_default()
}

fn panel_sel(body: &web_sys::Element, selector: &str) -> String {
    query(body, selector)
        .and_then(|el| el.dyn_into::<HtmlSelectElement>().ok())
        .map(|s| s.value())
        .unwrap_or_default()
}

fn panel_num(body: &web_sys::Element, selector: &str, fallback: i64) -> i64 {
    panel_val(body, selector)
        .trim()
        .parse::<f64>()
        .map(|v| v.floor() as i64)
        .unwrap_or(fallback)
}

/// 経済系の汎用 POST（/api/worldbox/profile の act ヘルパー相当）。
fn eco_act(
    game: &Rc<RefCell<Game>>,
    body: Value,
    describe: impl Fn(&Value) -> Option<String> + 'static,
) {
    panel_post(
        game,
        "/api/worldbox/profile",
        body,
        move |g, status, data| {
            let e = &mut g.panels.economy;
            if status != 200 {
                let err = jstr(data, "error");
                e.msg = Some(if err == "market_trade_failed" {
                    let m = jstr(data, "message");
                    if m.is_empty() {
                        economy_error_label(&err)
                    } else {
                        m
                    }
                } else {
                    economy_error_label(&err)
                });
                se("error");
                return;
            }
            apply_profile_json(g, data);
            let e = &mut g.panels.economy;
            if let Some(m) = describe(data) {
                e.msg = Some(m);
            }
        },
    );
    let game2 = game.clone();
    spawn_local(async move {
        // bridge は少し遅れて取り直す（原本の refresh 相当）。
        fetch_economy_bridge(&game2);
    });
}

/// カジノの play 系 POST。
fn casino_post(
    game: &Rc<RefCell<Game>>,
    body: Value,
    on_ok: impl FnOnce(&mut Game, &Value) + 'static,
) {
    panel_post(
        game,
        "/api/worldbox/casino",
        body,
        move |g, status, data| {
            if status != 200 {
                let c = &mut g.panels.casino;
                c.busy = false;
                c.spinning = false;
                c.msg = Some(casino_error_label(&jstr(data, "error"), true));
                se("error");
                return;
            }
            on_ok(g, data);
        },
    );
}

fn dispatch_casino(game: &Rc<RefCell<Game>>, body_el: &web_sys::Element, act: &str, arg: &str) {
    match act {
        "casino-bet" => {
            let mut g = game.borrow_mut();
            if let Ok(v) = arg.parse::<i64>() {
                g.panels.casino.bet = v;
                g.panels.dirty = true;
            }
        }
        "casino-pick" => {
            let mut g = game.borrow_mut();
            g.panels.casino.pick = arg.to_string();
            g.panels.dirty = true;
        }
        "casino-dice-range" => {
            let mut g = game.borrow_mut();
            if let Ok(v) = arg.parse::<i64>() {
                g.panels.casino.dice_range = v;
                g.panels.dirty = true;
            }
        }
        "casino-play-slot" | "casino-play-roulette" | "casino-play-dice" => {
            let (bet, pick, range, number) = {
                let g = game.borrow();
                let c = &g.panels.casino;
                (
                    c.bet,
                    c.pick.clone(),
                    c.dice_range,
                    panel_val(body_el, "[data-wb-casino-dice-number]"),
                )
            };
            let game_kind = match act {
                "casino-play-roulette" => "roulette",
                "casino-play-dice" => "dice",
                _ => "slot",
            }
            .to_string();
            {
                let mut g = game.borrow_mut();
                let c = &mut g.panels.casino;
                c.busy = true;
                c.msg = None;
                if game_kind == "slot" {
                    c.spinning = true;
                    c.stopped = 0;
                    c.reach = false;
                    c.spin_started_ms = js_sys::Date::now();
                }
            }
            se("coin");
            let mut body = json!({ "action": "play", "game": game_kind, "bet": bet });
            match game_kind.as_str() {
                "roulette" => body["pick"] = json!(pick),
                "dice" => {
                    body["maxValue"] = json!(range);
                    if let Ok(n) = number.trim().parse::<i64>() {
                        body["number"] = json!(n);
                    }
                }
                _ => {}
            }
            let gk = game_kind.clone();
            casino_post(game, body, move |g, data| {
                let now = js_sys::Date::now();
                match gk.as_str() {
                    "slot" => {
                        // リールの最終値を先に確定し、演出の完了で finish する。
                        let reels = data
                            .get("reels")
                            .and_then(|r| r.as_array())
                            .map(|a| {
                                [
                                    a.first().and_then(|v| v.as_i64()).unwrap_or(0),
                                    a.get(1).and_then(|v| v.as_i64()).unwrap_or(0),
                                    a.get(2).and_then(|v| v.as_i64()).unwrap_or(0),
                                ]
                            })
                            .unwrap_or([0, 0, 0]);
                        let reach = is_reach(&reels);
                        let c = &mut g.panels.casino;
                        c.reach = reach;
                        let started = c.spin_started_ms;
                        // 停止タイミングで最終値へ寄せるため data を保持する。
                        g.casino_spin = Some((data.clone(), started, 0));
                        // リール表示は tick が回し、停止時に最終値へ合わせる。
                        g.casino_delayed = None;
                        let _ = now;
                        // 最終リール値は finish 時に data から復元する。
                        c.reels = reels;
                    }
                    "roulette" => {
                        let n = ji(data, "number");
                        let color = jstr(data, "color");
                        let c = &mut g.panels.casino;
                        c.wheel_num = Some(n);
                        c.wheel_color = Some(color);
                        g.casino_delayed = Some((data.clone(), now + 1000.0, "roulette".into()));
                    }
                    "dice" => {
                        let c = &mut g.panels.casino;
                        c.dice_face = Some(ji(data, "roll"));
                        g.casino_delayed = Some((data.clone(), now + 800.0, "dice".into()));
                    }
                    _ => finish_casino_play(g, data),
                }
            });
        }
        "casino-slot7-start" => {
            {
                let mut g = game.borrow_mut();
                g.panels.casino.busy = true;
            }
            let bet = game.borrow().panels.casino.bet;
            casino_post(
                game,
                json!({ "action": "slot7_start", "bet": bet }),
                |g, data| {
                    let c = &mut g.panels.casino;
                    c.busy = false;
                    if let Some(d) = data.get("casino") {
                        c.data = Some(d.clone());
                    }
                    apply_profile_json(g, data);
                },
            );
        }
        "casino-slot7-spin" => {
            {
                let mut g = game.borrow_mut();
                let c = &mut g.panels.casino;
                c.busy = true;
                c.rolling7 = Some(vec![None, None, None]);
            }
            se("coin");
            casino_post(game, json!({ "action": "slot7_spin" }), |g, data| {
                let now = js_sys::Date::now();
                g.casino_delayed = Some((data.clone(), now + 620.0, "seven".into()));
            });
        }
        "casino-bj-start" => {
            let bet = game.borrow().panels.casino.bet;
            {
                let mut g = game.borrow_mut();
                g.panels.casino.busy = true;
                g.panels.casino.bj_final = None;
            }
            se("place");
            casino_post(
                game,
                json!({ "action": "bj_start", "bet": bet }),
                |g, data| {
                    let final_ = data.get("final").cloned();
                    let casino_data = data.get("casino").cloned();
                    {
                        let c = &mut g.panels.casino;
                        c.busy = false;
                        c.bj_final = final_;
                    }
                    if data.get("final").is_some() {
                        bj_outcome_fx(g, data);
                    }
                    if let Some(d) = casino_data {
                        g.panels.casino.data = Some(d);
                    }
                    apply_profile_json(g, data);
                },
            );
        }
        "casino-bj-hit" | "casino-bj-stand" | "casino-bj-double" => {
            let action = match act {
                "casino-bj-hit" => "bj_hit",
                "casino-bj-stand" => "bj_stand",
                _ => "bj_double",
            };
            se("place");
            casino_post(game, json!({ "action": action }), |g, data| {
                let final_ = data.get("final").cloned();
                let casino_data = data.get("casino").cloned();
                {
                    let c = &mut g.panels.casino;
                    c.busy = false;
                    c.bj_final = final_;
                }
                if data.get("final").is_some() {
                    bj_outcome_fx(g, data);
                }
                if let Some(d) = casino_data {
                    g.panels.casino.data = Some(d);
                }
                apply_profile_json(g, data);
            });
        }
        "casino-double-start" => {
            let bet = game.borrow().panels.casino.bet;
            casino_post(
                game,
                json!({ "action": "double_start", "bet": bet }),
                |g, data| {
                    let c = &mut g.panels.casino;
                    c.busy = false;
                    c.last_go = None;
                    if let Some(d) = data.get("casino") {
                        c.data = Some(d.clone());
                    }
                    apply_profile_json(g, data);
                },
            );
        }
        "casino-double-go" => {
            let pick = game.borrow().panels.casino.pick.clone();
            let pick = if pick.is_empty() {
                "high".to_string()
            } else {
                pick
            };
            casino_post(
                game,
                json!({ "action": "double_go", "pick": pick }),
                |g, data| {
                    let c = &mut g.panels.casino;
                    c.busy = false;
                    c.last_go = Some(data.clone());
                    if ji(data, "currentValue") > 0
                        && data.get("bust").and_then(|b| b.as_bool()) != Some(true)
                    {
                        se("success");
                    }
                    if let Some(d) = data.get("casino") {
                        c.data = Some(d.clone());
                    }
                    apply_profile_json(g, data);
                },
            );
        }
        "casino-double-cashout" => {
            let current = {
                let g = game.borrow();
                g.panels
                    .casino
                    .data
                    .as_ref()
                    .and_then(|d| d.get("doubleUp"))
                    .map(|s| ji(s, "currentValue"))
                    .unwrap_or(0)
            };
            casino_post(
                game,
                json!({ "action": "double_cashout" }),
                move |g, data| {
                    let casino_data = data.get("casino").cloned();
                    g.panels.casino.busy = false;
                    if current > 0 {
                        let tier = win_tier(current, ji(data, "bet"));
                        start_celebration(g, tier, current);
                    }
                    if let Some(d) = casino_data {
                        g.panels.casino.data = Some(d);
                    }
                    apply_profile_json(g, data);
                },
            );
        }
        "casino-tournament-enter" => {
            panel_post(
                game,
                "/api/worldbox/casino-tournament",
                json!({ "action": "enter" }),
                |g, status, data| {
                    let c = &mut g.panels.casino;
                    if status == 200 {
                        c.tournament = Some(data.clone());
                        c.tournament_msg = Some("参加した".into());
                        apply_profile_json(g, data);
                    } else {
                        c.tournament_msg = Some(casino_error_label(&jstr(data, "error"), false));
                    }
                },
            );
        }
        _ => {}
    }
}

/// BJ の結果演出（bjOutcomeFx）。
fn bj_outcome_fx(g: &mut Game, data: &Value) {
    let outcome = data
        .get("final")
        .map(|f| jstr(f, "outcome"))
        .unwrap_or_default();
    match outcome.as_str() {
        "blackjack" => {
            let payout = data.get("final").map(|f| ji(f, "payout")).unwrap_or(0);
            start_celebration(g, 3, payout);
        }
        "win" => {
            let payout = data.get("final").map(|f| ji(f, "payout")).unwrap_or(0);
            start_celebration(g, 1, payout);
        }
        "lose" | "bust" | "dealer_blackjack" => se("error"),
        _ => {}
    }
}

fn dispatch_economy(game: &Rc<RefCell<Game>>, body_el: &web_sys::Element, act: &str, arg: &str) {
    match act {
        "eco-tab" => {
            let mut g = game.borrow_mut();
            g.panels.economy.tab = arg.to_string();
            g.panels.economy.tab_forced = true;
            g.panels.dirty = true;
        }
        "eco-sel-bag" | "eco-sel-shop" | "eco-sel-sell" | "eco-sel-discovered"
        | "eco-sel-enhance" => {
            let mut g = game.borrow_mut();
            let e = &mut g.panels.economy;
            let v = if e.sel_bag.as_deref() == Some(arg) && act == "eco-sel-bag" {
                None
            } else {
                Some(arg.to_string())
            };
            match act {
                "eco-sel-bag" => e.sel_bag = v,
                "eco-sel-shop" => e.sel_shop = v,
                "eco-sel-sell" => e.sel_sell = v,
                "eco-sel-discovered" => e.sel_discovered = v,
                _ => e.sel_enhance = v,
            }
            g.panels.dirty = true;
        }
        "eco-eat" => {
            let item = arg.to_string();
            eco_act(game, json!({ "action": "eat", "itemId": item }), |data| {
                let _ = data;
                Some("食べた".into())
            });
            se("success");
        }
        "eco-drop" => {
            let count = panel_num(body_el, "[data-wb-eco-drop-count]", 1).max(1);
            let item = arg.to_string();
            eco_act(
                game,
                json!({ "action": "drop", "itemId": item, "count": count }),
                |_| Some("捨てた".into()),
            );
        }
        "eco-buy" => {
            let item = arg.to_string();
            eco_act(
                game,
                json!({ "action": "buy", "itemId": item }),
                move |data| {
                    let name = item_by_id(&item).map(|d| d.name).unwrap_or("品物");
                    let _ = data;
                    Some(format!("{name}を買った"))
                },
            );
        }
        "eco-sell" => {
            let item = arg.to_string();
            eco_act(
                game,
                json!({ "action": "sell", "itemId": item }),
                move |data| {
                    let price = ji(data, "price");
                    Some(format!("{} コインで売った", fmt_num(price)))
                },
            );
            se("coin");
        }
        "eco-craft-add" => {
            let mut g = game.borrow_mut();
            let e = &mut g.panels.economy;
            if e.craft_set.len() < 3 {
                e.craft_set.push((arg.to_string(), 1));
            }
            g.panels.dirty = true;
        }
        "eco-craft-remove" => {
            let mut g = game.borrow_mut();
            let e = &mut g.panels.economy;
            if let Some(pos) = e.craft_set.iter().position(|(id, _)| id == arg) {
                e.craft_set.remove(pos);
            }
            g.panels.dirty = true;
        }
        "eco-craft-fire" => {
            let items: Vec<String> = {
                let g = game.borrow();
                g.panels
                    .economy
                    .craft_set
                    .iter()
                    .map(|(id, _)| id.clone())
                    .collect()
            };
            if items.is_empty() {
                return;
            }
            {
                let mut g = game.borrow_mut();
                let e = &mut g.panels.economy;
                e.craft_busy = true;
                e.craft_started_ms = js_sys::Date::now();
                e.craft_hint = None;
                e.crafted = None;
                e.msg = None;
                g.panels.dirty = true;
            }
            se("craft");
            panel_post(
                game,
                "/api/worldbox/profile",
                json!({ "action": "craft", "itemIds": items }),
                |g, status, data| {
                    if status != 200 {
                        let e = &mut g.panels.economy;
                        e.craft_busy = false;
                        e.msg = Some(economy_error_label(&jstr(data, "error")));
                        se("error");
                        return;
                    }
                    // 結果の反映は 2.4 秒後の tick で行う（煙の演出の間は保持）。
                    g.panels.economy.craft_hint = data
                        .get("hint")
                        .and_then(|h| h.as_str())
                        .map(|s| s.to_string());
                    g.craft_pending = Some(data.clone());
                },
            );
        }
        "eco-enhance" => {
            let item = arg.to_string();
            panel_post(
                game,
                "/api/worldbox/profile",
                json!({ "action": "enhance", "itemId": item }),
                move |g, status, data| {
                    let e = &mut g.panels.economy;
                    if status != 200 {
                        e.msg = Some(economy_error_label(&jstr(data, "error")));
                        se("error");
                        return;
                    }
                    apply_profile_json(g, data);
                    let name = item_by_id(&item).map(|d| d.name).unwrap_or("品物");
                    let e = &mut g.panels.economy;
                    e.msg = Some(format!("{name}を強化した"));
                    e.enhance_flash = Some((item.clone(), js_sys::Date::now()));
                    se("success");
                },
            );
        }
        "eco-steal" => {
            let target = arg.to_string();
            panel_post(
                game,
                "/api/worldbox/profile",
                json!({ "action": "steal", "targetId": target }),
                move |g, status, data| {
                    let e = &mut g.panels.economy;
                    if status != 200 {
                        e.msg = Some(economy_error_label(&jstr(data, "error")));
                        se("error");
                        return;
                    }
                    apply_profile_json(g, data);
                    let success = data
                        .get("success")
                        .and_then(|s| s.as_bool())
                        .unwrap_or(false);
                    let amount = ji(data, "amount");
                    let name = jstr(data, "targetName");
                    let e = &mut g.panels.economy;
                    e.msg = Some(match (success, amount > 0) {
                        (true, true) => {
                            format!("{name} から {} コインを steal しました", fmt_num(amount))
                        }
                        (true, false) => format!("{name} からは何も盗めなかった"),
                        _ => "steal に失敗した".to_string(),
                    });
                    if success && amount > 0 {
                        se("coin");
                    }
                },
            );
        }
        "eco-steal-refresh" | "eco-bridge-refresh" => {
            fetch_economy_bridge(game);
            fetch_exchange(game);
        }
        "eco-transfer" => {
            let to = panel_val(body_el, "[data-wb-eco-transfer-to]");
            let amount = panel_num(body_el, "[data-wb-eco-transfer-amount]", 0);
            if to.trim().is_empty() || amount <= 0 {
                return;
            }
            panel_post(
                game,
                "/api/worldbox/economy",
                json!({ "action": "transfer", "toDiscordId": to.trim(), "amount": amount }),
                |g, status, data| {
                    let e = &mut g.panels.economy;
                    if status == 200 {
                        e.msg = Some("送金を受け付けました".into());
                        se("coin");
                    } else {
                        e.msg = Some(economy_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
            let game2 = game.clone();
            spawn_local(async move {
                fetch_economy_bridge(&game2);
            });
        }
        "eco-token-buy" => {
            let amount = panel_num(body_el, "[data-wb-eco-buy-amount]", 0);
            eco_act(
                game,
                json!({ "action": "token_buy", "amount": amount }),
                |data| {
                    Some(format!(
                        "アゴトークン {} を買いました",
                        fmt_num(ji(data, "tokens"))
                    ))
                },
            );
        }
        "eco-token-sell" => {
            let amount = panel_val(body_el, "[data-wb-eco-sell-amount]")
                .trim()
                .parse::<f64>()
                .unwrap_or(0.0);
            eco_act(
                game,
                json!({ "action": "token_sell", "amount": amount }),
                |data| {
                    Some(format!(
                        "アゴトークン {} を {} コインで売りました",
                        jstr(data, "sellAmount"),
                        fmt_num(ji(data, "netAga"))
                    ))
                },
            );
        }
        "eco-token-convert" => {
            eco_act(game, json!({ "action": "token_convert" }), |data| {
                Some(format!(
                    "旧トークン {} 枚をアゴトークンに変換しました",
                    fmt_num(ji(data, "legacy"))
                ))
            });
        }
        _ => {}
    }
}

fn dispatch_arena(game: &Rc<RefCell<Game>>, act: &str, arg: &str) {
    match act {
        "arena-start" => {
            arena_post(
                game,
                "/api/worldbox/arena",
                json!({ "action": "start", "tier": arg }),
            );
        }
        "arena-act" => {
            arena_post(
                game,
                "/api/worldbox/arena",
                json!({ "action": "act", "move": arg }),
            );
        }
        "arena-forfeit" => {
            arena_post(game, "/api/worldbox/arena", json!({ "action": "forfeit" }));
        }
        "arena-next" => {
            let mut g = game.borrow_mut();
            g.panels.arena.msg = None;
            g.panels.dirty = true;
            drop(g);
            fetch_arena_all(game);
        }
        "pvp-queue" => arena_post(game, "/api/worldbox/pvp", json!({ "action": "queue" })),
        "pvp-leave" => arena_post(game, "/api/worldbox/pvp", json!({ "action": "leave" })),
        "pvp-act" => arena_post(
            game,
            "/api/worldbox/pvp",
            json!({ "action": "act", "move": arg }),
        ),
        "pvp-forfeit" => arena_post(game, "/api/worldbox/pvp", json!({ "action": "forfeit" })),
        "pvp-next" => {
            let mut g = game.borrow_mut();
            g.panels.arena.pvp_outcome = None;
            g.panels.arena.pvp_msg = None;
            g.panels.dirty = true;
            drop(g);
            fetch_arena_all(game);
        }
        "arena-tournament-enter" => {
            arena_post(
                game,
                "/api/worldbox/tournament",
                json!({ "action": "enter" }),
            );
        }
        _ => {}
    }
}

/// 闘技場系の汎用 POST（応答で該当ビューを差し替える）。
fn arena_post(game: &Rc<RefCell<Game>>, url: &'static str, body: Value) {
    {
        let mut g = game.borrow_mut();
        g.panels.arena.busy = true;
        g.panels.dirty = true;
    }
    panel_post(game, url, body, move |g, status, data| {
        let a = &mut g.panels.arena;
        a.busy = false;
        if status != 200 {
            let err = jstr(data, "error");
            let label = arena_error_label(&err);
            if url.contains("pvp") {
                a.pvp_msg = Some(label);
            } else {
                a.msg = Some(label);
            }
            se("error");
            if err == "payment_pending" {
                a.load = LoadState::Loading;
            }
            return;
        }
        apply_profile_json(g, data);
        let a = &mut g.panels.arena;
        match url {
            "/api/worldbox/arena" => {
                if let Some(o) = data.get("outcome") {
                    a.msg = Some(jstr(o, "result"));
                }
                if let Some(v) = data.get("arena") {
                    a.arena = Some(v.clone());
                } else {
                    a.arena = Some(data.clone());
                }
            }
            "/api/worldbox/pvp" => {
                if let Some(o) = data.get("outcome") {
                    a.pvp_outcome = Some(jstr(o, "result"));
                }
                if let Some(v) = data.get("pvp") {
                    a.pvp = Some(v.clone());
                } else if data.get("outcome").is_none() {
                    a.pvp = Some(data.clone());
                }
            }
            "/api/worldbox/tournament" => {
                if let Some(v) = data.get("tournament") {
                    a.tournament = Some(v.clone());
                } else {
                    a.tournament = Some(data.clone());
                }
                a.msg = Some("大会に参加した".into());
            }
            _ => {}
        }
    });
    if url == "/api/worldbox/arena" {
        let game2 = game.clone();
        spawn_local(async move {
            let _ = &game2;
        });
    }
}

fn dispatch_racing(game: &Rc<RefCell<Game>>, act: &str, arg: &str) {
    match act {
        "race-sel" => {
            let mut g = game.borrow_mut();
            g.panels.racing.sel_horse = Some(arg.to_string());
            g.panels.dirty = true;
        }
        "race-type" => {
            let mut g = game.borrow_mut();
            g.panels.racing.bet_type = arg.to_string();
            g.panels.dirty = true;
        }
        "race-amount" => {
            let mut g = game.borrow_mut();
            if let Ok(v) = arg.parse::<i64>() {
                g.panels.racing.amount = v;
                g.panels.dirty = true;
            }
        }
        "race-buy" => {
            let (horse, bet_type, amount, post_ms) = {
                let g = game.borrow();
                let r = &g.panels.racing;
                let post_ms = r
                    .data
                    .as_ref()
                    .and_then(|d| d.get("race"))
                    .map(|race| ji(race, "postMs"))
                    .unwrap_or(0);
                (
                    r.sel_horse.clone().unwrap_or_default(),
                    r.bet_type.clone(),
                    r.amount,
                    post_ms,
                )
            };
            if horse.is_empty() {
                return;
            }
            {
                let mut g = game.borrow_mut();
                g.panels.racing.busy = true;
                g.panels.dirty = true;
            }
            let bet_id = format!(
                "{}-{}",
                js_sys::Date::now() as i64,
                (js_sys::Math::random() * 1e9) as i64
            );
            panel_post(
                game,
                "/api/worldbox/racing",
                json!({
                    "action": "bet", "postMs": post_ms, "horseId": horse,
                    "type": bet_type, "amount": amount, "clientBetId": bet_id,
                }),
                |g, status, data| {
                    let r = &mut g.panels.racing;
                    r.busy = false;
                    if status == 200 {
                        r.msg = Some("購入しました".into());
                        se("coin");
                        apply_profile_json(g, data);
                    } else {
                        r.msg = Some(racing_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
            let game2 = game.clone();
            spawn_local(async move {
                fetch_racing(&game2);
            });
        }
        _ => {}
    }
}

fn dispatch_guild(
    game: &Rc<RefCell<Game>>,
    body_el: &web_sys::Element,
    act: &str,
    arg: &str,
    arg2: &str,
) {
    match act {
        "gb-tab" => {
            {
                let mut g = game.borrow_mut();
                g.panels.guild.tab = arg.to_string();
                g.panels.dirty = true;
            }
            fetch_guild_tab(game, arg);
        }
        "gb-req-sel" => {
            let mut g = game.borrow_mut();
            g.panels.guild.req_sel = Some(arg.to_string());
            g.panels.dirty = true;
        }
        "gb-form-item" => {
            let mut g = game.borrow_mut();
            g.panels.guild.form_item = arg.to_string();
            g.panels.dirty = true;
        }
        "gb-req-post" => {
            let (item, count, reward) = {
                let g = game.borrow();
                (
                    g.panels.guild.form_item.clone(),
                    panel_num(body_el, "[data-wb-gb-req-count]", 1),
                    panel_num(body_el, "[data-wb-gb-req-reward]", 100),
                )
            };
            panel_post(
                game,
                "/api/worldbox/requests",
                json!({ "action": "post", "itemId": item, "count": count, "reward": reward }),
                |g, status, data| {
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        if let Some(r) = data.get("requests") {
                            gb.requests = Some(json!({ "requests": r }));
                        }
                        gb.req_msg = Some("依頼を出した".into());
                        apply_profile_json(g, data);
                        se("success");
                    } else {
                        gb.req_msg = Some(request_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
        }
        "gb-req-fulfill" => {
            let id = arg.to_string();
            panel_post(
                game,
                "/api/worldbox/requests",
                json!({ "action": "fulfill", "id": id }),
                |g, status, data| {
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        if let Some(r) = data.get("requests") {
                            gb.requests = Some(json!({ "requests": r }));
                        }
                        gb.req_msg = Some("納品した".into());
                        apply_profile_json(g, data);
                        se("success");
                    } else {
                        gb.req_msg = Some(request_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
        }
        "gb-req-cancel" => {
            let id = arg.to_string();
            panel_post(
                game,
                "/api/worldbox/requests",
                json!({ "action": "cancel", "id": id }),
                |g, status, data| {
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        if let Some(r) = data.get("requests") {
                            gb.requests = Some(json!({ "requests": r }));
                        }
                        gb.req_msg = Some("依頼を取り消した".into());
                        apply_profile_json(g, data);
                    } else {
                        gb.req_msg = Some(request_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
        }
        "gb-role-set" => {
            // 冒険役職の変更（roles）。
            let role = arg.to_string();
            panel_post(
                game,
                "/api/worldbox/roles",
                json!({ "action": "set_role", "role": role }),
                move |g, status, data| {
                    if status == 200 {
                        apply_profile_json(g, data);
                    }
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        let name = crate::wb_roles::ADVENTURE_ROLES
                            .iter()
                            .find(|r| r.id == role)
                            .map(|r| r.name)
                            .unwrap_or("役職");
                        gb.role_msg = Some(format!("{name}になりました"));
                        se("success");
                    } else {
                        let err = jstr(data, "error");
                        gb.role_msg = Some(match err.as_str() {
                            "not_at_guild_board" => "ギルドボードの前で操作してください".into(),
                            "not_enough_coins" => "コインが足りません".into(),
                            _ => "変更できませんでした".into(),
                        });
                        se("error");
                    }
                },
            );
        }
        "gb-board-send" => {
            let text = panel_val(body_el, "[data-wb-gb-board-text]");
            if text.trim().is_empty() {
                return;
            }
            panel_post(
                game,
                "/api/worldbox/chat",
                json!({ "channel": "union", "text": text.trim(), "space": "lobby" }),
                |g, status, data| {
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        gb.board_msg = None;
                    } else {
                        gb.board_msg = Some(match status {
                            429 => "少し待ってから送ってください".into(),
                            409 => "ユニオンに所属していません".into(),
                            _ => {
                                let _ = data;
                                "送れませんでした".into()
                            }
                        });
                        se("error");
                    }
                },
            );
            let game2 = game.clone();
            spawn_local(async move {
                fetch_guild_tab(&game2, "board");
            });
        }
        "gb-union-mode" | "gb-union-events" => {
            let (mode, events) = {
                let g = game.borrow();
                let us = g.panels.guild.union_settings.as_ref();
                let mode = if act == "gb-union-mode" {
                    arg.to_string()
                } else {
                    us.map(|u| jstr(u, "mode")).unwrap_or_else(|| "off".into())
                };
                let events = if act == "gb-union-events" {
                    arg == "1"
                } else {
                    us.and_then(|u| u.get("events"))
                        .and_then(|e| e.as_bool())
                        .unwrap_or(false)
                };
                (mode, events)
            };
            union_settings_save(game, mode, None, events);
        }
        "gb-union-pick" => {
            let mut g = game.borrow_mut();
            g.panels.guild.picking_channel = true;
            g.panels.dirty = true;
        }
        "gb-union-channel" => {
            let (mode, events) = {
                let g = game.borrow();
                let us = g.panels.guild.union_settings.as_ref();
                (
                    us.map(|u| jstr(u, "mode")).unwrap_or_else(|| "off".into()),
                    us.and_then(|u| u.get("events"))
                        .and_then(|e| e.as_bool())
                        .unwrap_or(false),
                )
            };
            {
                let mut g = game.borrow_mut();
                g.panels.guild.picking_channel = false;
            }
            union_settings_save(game, mode, Some(arg.to_string()), events);
        }
        "gb-war-declare" => {
            let target = panel_sel(body_el, "[data-wb-gb-war-target]");
            let target = if target.is_empty() {
                game.borrow().panels.guild.war_target.clone()
            } else {
                target
            };
            if target.is_empty() {
                return;
            }
            panel_post(
                game,
                "/api/worldbox/war",
                json!({ "action": "declare", "targetGuildId": target }),
                |g, status, data| {
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        gb.war = Some(data.clone());
                        gb.war_msg = Some("宣戦した".into());
                        apply_profile_json(g, data);
                    } else {
                        gb.war_msg = Some(war_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
        }
        "gb-war-attack" | "gb-war-repair" => {
            let action = if act == "gb-war-attack" {
                "attack"
            } else {
                "repair"
            };
            let (px, py) = {
                let g = game.borrow();
                (g.x, g.y)
            };
            panel_post(
                game,
                "/api/worldbox/war",
                json!({ "action": action, "warId": arg, "px": px, "py": py }),
                move |g, status, data| {
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        let destroyed = data
                            .get("destroyed")
                            .and_then(|d| d.as_bool())
                            .unwrap_or(false);
                        gb.war_msg = Some(if destroyed {
                            "マークを破壊した".into()
                        } else if action == "attack" {
                            "攻撃した".into()
                        } else {
                            "修復した".into()
                        });
                        if let Some(w) = data.get("war") {
                            gb.war = Some(w.clone());
                        }
                        apply_profile_json(g, data);
                    } else {
                        gb.war_msg = Some(war_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
            let game2 = game.clone();
            spawn_local(async move {
                fetch_guild_tab(&game2, "war");
            });
        }
        "gb-set-tax" | "gb-set-entry-fee" | "gb-set-exit-fee" | "gb-set-visibility" => {
            let (action, value) = match act {
                "gb-set-tax" => ("set_tax", arg.parse::<i64>().unwrap_or(0)),
                "gb-set-entry-fee" => ("set_entry_fee", arg.parse::<i64>().unwrap_or(0)),
                "gb-set-exit-fee" => ("set_exit_fee", arg.parse::<i64>().unwrap_or(0)),
                _ => ("set_visibility", 0),
            };
            let mut body = json!({ "action": action });
            match act {
                "gb-set-tax" => body["ratePercent"] = json!(value),
                "gb-set-entry-fee" => body["fee"] = json!(value),
                "gb-set-exit-fee" => body["percent"] = json!(value),
                _ => body["public"] = json!(arg == "public"),
            }
            panel_post(
                game,
                "/api/worldbox/nation-settings",
                body,
                |g, status, data| {
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        gb.settings = Some(data.clone());
                        gb.settings_msg = Some("変更した".into());
                        apply_profile_json(g, data);
                    } else {
                        gb.settings_msg = Some(settings_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
        }
        "gb-set-minister" => {
            // arg=ユーザーID、arg2="1" で任命、"0" で解任。
            let appoint = arg2 == "1";
            panel_post(
                game,
                "/api/worldbox/nation-settings",
                json!({ "action": "set_minister", "userId": arg, "minister": appoint }),
                |g, status, data| {
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        gb.settings = Some(data.clone());
                        gb.settings_msg = Some("変更した".into());
                    } else {
                        gb.settings_msg = Some(settings_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
        }
        "gb-withdraw" => {
            let amount = arg.parse::<i64>().unwrap_or(0);
            panel_post(
                game,
                "/api/worldbox/nation-settings",
                json!({ "action": "withdraw", "amount": amount }),
                |g, status, data| {
                    let gb = &mut g.panels.guild;
                    if status == 200 {
                        gb.settings = Some(data.clone());
                        gb.settings_msg = Some("引き出した".into());
                        apply_profile_json(g, data);
                    } else {
                        gb.settings_msg = Some(settings_error_label(&jstr(data, "error")));
                        se("error");
                    }
                },
            );
        }
        "gb-nation-found" | "gb-nation-join" | "gb-nation-leave" => {
            let (action, extra) = match act {
                "gb-nation-found" => ("found", json!({})),
                "gb-nation-join" => ("join", json!({ "guildId": arg })),
                _ => ("leave", json!({})),
            };
            let mut body = json!({ "action": action });
            if let Some(obj) = extra.as_object() {
                for (k, v) in obj {
                    body[k] = v.clone();
                }
            }
            panel_post(game, "/api/worldbox/nations", body, |g, status, data| {
                let gb = &mut g.panels.guild;
                if status == 200 {
                    gb.nation_msg = Some("完了した".into());
                    apply_profile_json(g, data);
                    se("success");
                } else {
                    gb.nation_msg = Some(nation_error_label(&jstr(data, "error")));
                    se("error");
                }
            });
            let game2 = game.clone();
            spawn_local(async move {
                refresh_nations(&game2).await;
            });
        }
        "gb-nation-invite" => {
            let gid = arg.to_string();
            let url = format!("https://agobot.app/games/worldbox?union={gid}");
            let mut g = game.borrow_mut();
            g.panels.guild.nation_msg = Some(url);
            g.panels.dirty = true;
        }
        // 目標タブは GET のみ（サーバーに POST /union-goals は無い＝進捗は
        // サーバー側で自動集計される。パネル HTML も報告ボタンを出さない）。
        _ => {}
    }
}

fn union_settings_save(
    game: &Rc<RefCell<Game>>,
    mode: String,
    channel: Option<String>,
    events: bool,
) {
    let mut body = json!({ "mode": mode, "events": events });
    if let Some(ch) = channel {
        body["channelId"] = json!(ch);
    }
    panel_post(
        game,
        "/api/worldbox/union-settings",
        body,
        |g, status, data| {
            let gb = &mut g.panels.guild;
            if status == 200 {
                gb.union_settings = Some(data.clone());
                gb.board_msg = Some("保存した".into());
                se("success");
            } else {
                let err = jstr(data, "error");
                gb.board_msg = Some(match err.as_str() {
                    "directory_unavailable" => "チャンネル一覧が取得できません".into(),
                    "global_not_available" => "全体チャンネルは使えません".into(),
                    "channel_not_listed" => "そのチャンネルは選べません".into(),
                    _ => "保存できませんでした".into(),
                });
                se("error");
            }
        },
    );
}

fn dispatch_trade(game: &Rc<RefCell<Game>>, body_el: &web_sys::Element, act: &str, arg: &str) {
    let trade_id = {
        let g = game.borrow();
        g.panels
            .trade
            .trade
            .as_ref()
            .map(|t| jstr(t, "id"))
            .unwrap_or_default()
    };
    match act {
        "trade-sel-mine" | "trade-sel-partner" | "trade-sel-hand" => {
            let mut g = game.borrow_mut();
            let t = &mut g.panels.trade;
            match act {
                "trade-sel-mine" => t.sel_mine = Some(arg.to_string()),
                "trade-sel-partner" => t.sel_partner = Some(arg.to_string()),
                _ => t.sel_hand = Some(arg.to_string()),
            }
            g.panels.dirty = true;
        }
        "trade-add" | "trade-add-max" => {
            let mut g = game.borrow_mut();
            let owned = g
                .player_profile
                .as_ref()
                .map(|p| count_item(p, arg))
                .unwrap_or(0);
            let t = &mut g.panels.trade;
            let cur = t
                .draft_items
                .iter()
                .find(|(id, _)| id == arg)
                .map(|(_, c)| *c)
                .unwrap_or(0);
            let want = if act == "trade-add-max" {
                owned
            } else {
                cur + 1
            };
            let next = want.min(owned).min(TRADE_MAX_ITEM_COUNT);
            if cur == 0 && next > 0 {
                if t.draft_items.len() >= TRADE_MAX_DISTINCT_ITEMS {
                    t.msg = Some("最大10種".into());
                } else {
                    t.draft_items.push((arg.to_string(), next));
                }
            } else if let Some(slot) = t.draft_items.iter_mut().find(|(id, _)| id == arg) {
                slot.1 = next;
            }
            g.panels.dirty = true;
        }
        "trade-adj" => {
            // arg="itemId|delta" 形式。
            let mut parts = arg.split('|');
            let item = parts.next().unwrap_or("").to_string();
            let delta: i64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let mut g = game.borrow_mut();
            let owned = g
                .player_profile
                .as_ref()
                .map(|p| count_item(p, &item))
                .unwrap_or(0);
            let t = &mut g.panels.trade;
            if let Some(slot) = t.draft_items.iter_mut().find(|(id, _)| *id == item) {
                slot.1 = (slot.1 + delta).clamp(0, owned.min(TRADE_MAX_ITEM_COUNT));
            }
            t.draft_items.retain(|(_, c)| *c > 0);
            g.panels.dirty = true;
        }
        "trade-remove" => {
            let mut g = game.borrow_mut();
            g.panels.trade.draft_items.retain(|(id, _)| id != arg);
            g.panels.dirty = true;
        }
        "trade-coins-add" => {
            let delta: i64 = arg.parse().unwrap_or(0);
            let mut g = game.borrow_mut();
            let t = &mut g.panels.trade;
            let cur: i64 = t.draft_coins_text.trim().parse().unwrap_or(0);
            t.draft_coins_text = (cur + delta).clamp(0, TRADE_MAX_COINS).to_string();
            g.panels.dirty = true;
        }
        "trade-apply" => {
            let coins_text = panel_val(body_el, "[data-wb-trade-coins]");
            let (items, coins) = {
                let mut g = game.borrow_mut();
                let t = &mut g.panels.trade;
                if !coins_text.is_empty() {
                    t.draft_coins_text = coins_text;
                }
                let coins: i64 = t
                    .draft_coins_text
                    .trim()
                    .parse::<f64>()
                    .map(|v| v.floor() as i64)
                    .unwrap_or(0)
                    .clamp(0, TRADE_MAX_COINS);
                (t.draft_items.clone(), coins)
            };
            let items_json: Vec<Value> = items
                .iter()
                .map(|(id, c)| json!({ "itemId": id, "count": c }))
                .collect();
            trade_post(
                game,
                json!({ "action": "set_offer", "tradeId": trade_id, "items": items_json, "coins": coins }),
            );
        }
        "trade-ready" => {
            let ready = arg == "1";
            trade_post(
                game,
                json!({ "action": "ready", "tradeId": trade_id, "ready": ready }),
            );
        }
        "trade-confirm" => {
            trade_post(game, json!({ "action": "confirm", "tradeId": trade_id }));
        }
        "trade-accept" => {
            trade_post(game, json!({ "action": "accept", "tradeId": trade_id }));
        }
        "trade-decline" => {
            trade_post(game, json!({ "action": "decline", "tradeId": trade_id }));
            let mut g = game.borrow_mut();
            g.trade_view = None;
            if g.panels.active == Some("trade") {
                panel_close(&mut g, "trade");
            }
        }
        "trade-cancel" => {
            trade_post(game, json!({ "action": "cancel", "tradeId": trade_id }));
        }
        _ => {}
    }
}

/// 取引の汎用 POST。
fn trade_post(game: &Rc<RefCell<Game>>, body: Value) {
    {
        let mut g = game.borrow_mut();
        g.panels.trade.busy = true;
        g.panels.dirty = true;
    }
    panel_post(game, "/api/worldbox/trade", body, |g, status, data| {
        let t = &mut g.panels.trade;
        t.busy = false;
        if status != 200 {
            t.msg = Some(trade_error_label(&jstr(data, "error")));
            se("error");
            return;
        }
        apply_profile_json(g, data);
        if data.get("trade").is_some() {
            apply_trade_view(g, data);
        }
    });
    let game2 = game.clone();
    spawn_local(async move {
        fetch_trade(&game2, None);
    });
}

fn dispatch_codex(game: &Rc<RefCell<Game>>, act: &str, arg: &str) {
    match act {
        "codex-tab" => {
            let mut g = game.borrow_mut();
            g.panels.codex.tab = arg.to_string();
            g.panels.dirty = true;
        }
        "codex-cat" => {
            let mut g = game.borrow_mut();
            g.panels.codex.category = Some(arg.to_string());
            g.panels.dirty = true;
        }
        "codex-kind" => {
            let mut g = game.borrow_mut();
            g.panels.codex.kind = Some(arg.to_string());
            g.panels.dirty = true;
        }
        "codex-sel-recipe" => {
            let mut g = game.borrow_mut();
            g.panels.codex.sel_recipe = Some(arg.to_string());
            g.panels.dirty = true;
        }
        "codex-title" => {
            let title = arg.to_string();
            panel_post(
                game,
                "/api/worldbox/profile",
                json!({ "action": "set_title", "title": title }),
                move |g, status, data| {
                    if status == 200 {
                        apply_profile_json(g, data);
                    }
                    let c = &mut g.panels.codex;
                    if status == 200 {
                        c.msg = Some(if title.is_empty() {
                            "称号を外した".into()
                        } else {
                            format!("称号「{title}」を装備")
                        });
                        se("success");
                    } else {
                        let err = jstr(data, "error");
                        c.msg = Some(if err == "title_locked" {
                            "未解放の称号".into()
                        } else {
                            "変更に失敗しました".into()
                        });
                        se("error");
                    }
                },
            );
        }
        _ => {}
    }
}

fn dispatch_guild_shop(game: &Rc<RefCell<Game>>, body_el: &web_sys::Element, act: &str, arg: &str) {
    match act {
        "gs-sel-listing" => {
            let mut g = game.borrow_mut();
            g.panels.guild_shop.sel_listing = Some(arg.to_string());
            g.panels.dirty = true;
        }
        "gs-sel-sell" => {
            let mut g = game.borrow_mut();
            g.panels.guild_shop.sel_sell_item = Some(arg.to_string());
            g.panels.dirty = true;
        }
        "gs-register" => {
            gs_post(
                game,
                json!({ "action": "register", "plotIdx": arg.parse::<i64>().unwrap_or(0) }),
            );
        }
        "gs-unregister" => {
            gs_post(
                game,
                json!({ "action": "unregister", "plotIdx": arg.parse::<i64>().unwrap_or(0) }),
            );
        }
        "gs-buy" => {
            gs_post(
                game,
                json!({ "action": "buy", "listingId": arg, "count": 1 }),
            );
        }
        "gs-unlist" => {
            gs_post(game, json!({ "action": "unlist", "listingId": arg }));
        }
        "gs-list" => {
            let (item, count, price) = {
                let g = game.borrow();
                (
                    g.panels
                        .guild_shop
                        .sel_sell_item
                        .clone()
                        .unwrap_or_default(),
                    panel_num(body_el, "[data-wb-gs-count]", 1),
                    panel_num(body_el, "[data-wb-gs-price]", 100),
                )
            };
            if item.is_empty() {
                return;
            }
            gs_post(
                game,
                json!({ "action": "list", "itemId": item, "count": count, "price": price }),
            );
        }
        _ => {}
    }
}

fn gs_post(game: &Rc<RefCell<Game>>, body: Value) {
    {
        let mut g = game.borrow_mut();
        g.panels.guild_shop.busy = true;
        g.panels.dirty = true;
    }
    panel_post(game, "/api/worldbox/guild-shop", body, |g, status, data| {
        let s = &mut g.panels.guild_shop;
        s.busy = false;
        if status == 200 {
            s.shop = Some(data.clone());
            s.msg = None;
            apply_profile_json(g, data);
            se("success");
        } else {
            s.msg = Some(guild_shop_error_label(&jstr(data, "error")));
            se("error");
        }
    });
}

fn dispatch_machine(game: &Rc<RefCell<Game>>, body_el: &web_sys::Element, act: &str, arg: &str) {
    let xy = {
        let g = game.borrow();
        g.panels.machine.as_ref().map(|m| (m.x, m.y))
    };
    let Some((x, y)) = xy else { return };
    match act {
        "mc-sel-buffer" => {
            let mut g = game.borrow_mut();
            if let Some(m) = g.panels.machine.as_mut() {
                m.sel_buffer = Some(arg.to_string());
            }
            g.panels.dirty = true;
        }
        "mc-collect" => {
            machine_post(game, x, y, json!({ "action": "collect" }));
        }
        "mc-deposit" => {
            let item = arg.to_string();
            if item.is_empty() {
                return;
            }
            let count = {
                let g = game.borrow();
                let owned = g
                    .player_profile
                    .as_ref()
                    .map(|p| count_item(p, &item))
                    .unwrap_or(0);
                owned.min(10)
            };
            machine_post(
                game,
                x,
                y,
                json!({ "action": "deposit_seed", "itemId": item, "count": count }),
            );
        }
        "mc-preset" | "mc-toggle-enabled" | "mc-toggle-store" => {
            let program = {
                let g = game.borrow();
                let m = g.panels.machine.as_ref().unwrap();
                let mut p = m
                    .machine
                    .as_ref()
                    .and_then(|mm| mm.get("program"))
                    .cloned()
                    .unwrap_or(json!({}));
                match act {
                    "mc-preset" => {
                        if let Some(preset) =
                            DEVICE_PRESETS.iter().find(|p| p.id == arg || p.name == arg)
                        {
                            p = json!({
                                "trigger": preset.program.0, "action": preset.program.1,
                                "intervalSec": preset.program.2, "enabled": preset.program.3,
                                "autoStore": preset.program.4,
                            });
                        }
                    }
                    "mc-toggle-enabled" => {
                        let cur = p.get("enabled").and_then(|v| v.as_bool()).unwrap_or(true);
                        p["enabled"] = json!(!cur);
                    }
                    _ => {
                        let cur = p
                            .get("autoStore")
                            .and_then(|v| v.as_bool())
                            .unwrap_or(false);
                        p["autoStore"] = json!(!cur);
                    }
                }
                p
            };
            machine_post(
                game,
                x,
                y,
                json!({ "action": "set_program", "program": program }),
            );
        }
        "mc-apply-code" => {
            let code = panel_val(body_el, "[data-wb-mc-code]");
            if code.trim().is_empty() {
                return;
            }
            machine_post(
                game,
                x,
                y,
                json!({ "action": "apply_code", "code": code.trim() }),
            );
        }
        "mc-program-change" => {
            // select 変更（trigger/action/interval）は change イベントから来る。
            let program = {
                let g = game.borrow();
                let m = g.panels.machine.as_ref().unwrap();
                let mut p = m
                    .machine
                    .as_ref()
                    .and_then(|mm| mm.get("program"))
                    .cloned()
                    .unwrap_or(json!({}));
                let trigger = panel_sel(body_el, "[data-wb-mc-trigger]");
                let action = panel_sel(body_el, "[data-wb-mc-action]");
                let interval = panel_sel(body_el, "[data-wb-mc-interval]");
                if !trigger.is_empty() {
                    p["trigger"] = json!(trigger);
                }
                if !action.is_empty() {
                    p["action"] = json!(action);
                }
                if let Ok(v) = interval.parse::<i64>() {
                    p["intervalSec"] = json!(v);
                }
                p
            };
            machine_post(
                game,
                x,
                y,
                json!({ "action": "set_program", "program": program }),
            );
        }
        _ => {}
    }
}

fn machine_post(game: &Rc<RefCell<Game>>, x: i64, y: i64, mut body: Value) {
    body["x"] = json!(x);
    body["y"] = json!(y);
    {
        let mut g = game.borrow_mut();
        if let Some(m) = g.panels.machine.as_mut() {
            m.busy = true;
        }
        g.panels.dirty = true;
    }
    panel_post(
        game,
        "/api/worldbox/machines",
        body,
        move |g, status, data| {
            if status == 200 {
                if let Some(m) = data.get("machine") {
                    if let Some(ms) = g.panels.machine.as_mut() {
                        ms.machine = Some(m.clone());
                        ms.msg = None;
                    }
                }
                apply_profile_json(g, data);
                se("success");
            } else if let Some(ms) = g.panels.machine.as_mut() {
                ms.msg = Some(machine_error_label(&jstr(data, "error")));
                se("error");
            }
            if let Some(ms) = g.panels.machine.as_mut() {
                ms.busy = false;
            }
        },
    );
}

fn dispatch_small(game: &Rc<RefCell<Game>>, body_el: &web_sys::Element, act: &str, arg: &str) {
    match act {
        // --- スタンプ/資料室 ---
        "stamp-tab" => {
            let mut g = game.borrow_mut();
            g.panels.stamp.tab = arg.to_string();
            g.panels.dirty = true;
        }
        "archive-tab" => {
            let mut g = game.borrow_mut();
            g.panels.archive.tab = arg.to_string();
            g.panels.dirty = true;
        }
        "archive-quiz-sel" => {
            let mut g = game.borrow_mut();
            if let Ok(v) = arg.parse::<usize>() {
                g.panels.archive.quiz_idx = v;
                g.panels.archive.feedback = None;
            }
            g.panels.dirty = true;
        }
        "archive-quiz-answer" => {
            let (idx, choice) = {
                let g = game.borrow();
                (
                    g.panels.archive.quiz_idx,
                    arg.parse::<usize>().unwrap_or(usize::MAX),
                )
            };
            let Some(item) = QUIZ_ITEMS.get(idx) else {
                return;
            };
            let correct = choice == item.answer_idx;
            let mut g = game.borrow_mut();
            if correct {
                let explain = quiz_explain(item);
                g.panels.archive.feedback = Some(format!("⭕ 正解！ {explain}"));
                record_quiz_clear(&mut g.discovery, item.id);
                save_discovery(&g);
                se("success");
            } else {
                g.panels.archive.feedback =
                    Some("❌ 惜しい！ 展示資料や館内のヒントを思い出してみよう。".into());
                se("error");
            }
            g.panels.dirty = true;
        }
        // --- 祠 ---
        "shrine-draw" => {
            {
                let mut g = game.borrow_mut();
                g.panels.shrine.shaking_until = js_sys::Date::now() + 380.0;
                g.panels.dirty = true;
            }
            se("click");
            let game2 = game.clone();
            spawn_local(async move {
                // 380ms のシェイク後に確定する（setTimeout の代替にポーリング）。
                let deadline = js_sys::Date::now() + 380.0;
                loop {
                    let now = js_sys::Date::now();
                    if now >= deadline {
                        break;
                    }
                    let promise = js_sys::Promise::new(&mut |resolve, _| {
                        let _ = window()
                            .set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, 40);
                    });
                    let _ = JsFuture::from(promise).await;
                }
                let mut g = game2.borrow_mut();
                let t = draw_fortune_tier(js_sys::Math::random());
                let ri = |n: usize| (js_sys::Math::random() * n as f64).floor() as usize % n;
                let message = t.messages[ri(t.messages.len())].to_string();
                let lucky_item = LUCKY_ITEMS[ri(LUCKY_ITEMS.len())].to_string();
                let lucky_dir = LUCKY_DIRS[ri(LUCKY_DIRS.len())].to_string();
                let undiscovered: Vec<&crate::wb_discovery::SecretRoomDef> =
                    crate::wb_discovery::LOBBY_SECRET_ROOMS
                        .iter()
                        .filter(|r| !g.discovery.secret_rooms.iter().any(|id| id == r.id))
                        .collect();
                let pool: Vec<&crate::wb_discovery::SecretRoomDef> = if undiscovered.is_empty() {
                    crate::wb_discovery::LOBBY_SECRET_ROOMS.iter().collect()
                } else {
                    undiscovered
                };
                let whisper = if pool.is_empty() {
                    String::new()
                } else {
                    pool[(js_sys::Math::random() * pool.len() as f64).floor() as usize % pool.len()]
                        .riddle
                        .to_string()
                };
                let record = FortuneRecord {
                    rank: t.rank.to_string(),
                    message,
                    lucky_item,
                    lucky_dir,
                    secret_whisper: whisper,
                    tied: false,
                };
                g.panels.shrine.fortune = Some(record.clone());
                g.panels.shrine.shaking_until = 0.0;
                record_fortune_draw(&mut g.discovery, record);
                save_discovery(&g);
                if t.rank == "超大吉" || t.rank == "大吉" {
                    se("success");
                } else {
                    se("coin");
                }
                g.panels.dirty = true;
            });
        }
        "shrine-tie" => {
            let mut g = game.borrow_mut();
            if let Some(f) = g.panels.shrine.fortune.as_mut() {
                f.tied = true;
            }
            discovery_toggle_tie(&mut g.discovery);
            save_discovery(&g);
            g.panels.dirty = true;
            se("open");
        }
        // --- 金庫パズル ---
        "vault-tab" => {
            let mut g = game.borrow_mut();
            g.panels.vault.tab = arg.to_string();
            g.panels.dirty = true;
        }
        "vault-new" => {
            let mut g = game.borrow_mut();
            let mut rng = || js_sys::Math::random();
            g.panels.vault.secret = gen_cipher_secret(&mut rng);
            g.panels.vault.cipher_solved = false;
            g.panels.vault.msg = "新しい暗号を設定しました".into();
            g.panels.vault.log = Vec::new();
            g.panels.dirty = true;
        }
        "vault-check" => {
            let guess = panel_val(body_el, "[data-wb-vault-guess]");
            let digits: Vec<i64> = guess
                .chars()
                .filter_map(|c| c.to_digit(10).map(|d| d as i64))
                .collect();
            let mut g = game.borrow_mut();
            let v = &mut g.panels.vault;
            let valid = digits.len() == 4
                && digits
                    .iter()
                    .collect::<std::collections::HashSet<_>>()
                    .len()
                    == 4;
            if !valid {
                v.msg = "重複なしの4桁の数字を入れてください".into();
                se("error");
            } else {
                let arr = [digits[0], digits[1], digits[2], digits[3]];
                let (bulls, cows) = eval_guess(&v.secret, &arr);
                v.log.push((guess.clone(), bulls, cows));
                if bulls == 4 {
                    v.cipher_solved = true;
                    v.msg = "解錠！".into();
                    record_vault_clear(&mut g.discovery);
                    save_discovery(&g);
                    se("success");
                } else {
                    v.msg = format!("{bulls} 的中 / {cows} かすり");
                    se("click");
                }
            }
            g.panels.dirty = true;
        }
        "vault-circuit" => {
            let idx: usize = arg.parse().unwrap_or(usize::MAX);
            let mut g = game.borrow_mut();
            let v = &mut g.panels.vault;
            if let Some(cell) = v.cells.get_mut(idx) {
                cell.rot = (cell.rot + 1) % 4;
            }
            if circuit_solved(&v.cells) && !v.circuit_solved {
                v.circuit_solved = true;
                v.msg = "回路がつながった！".into();
                record_vault_clear(&mut g.discovery);
                save_discovery(&g);
                se("success");
            }
            g.panels.dirty = true;
        }
        "vault-circuit-reset" => {
            let mut g = game.borrow_mut();
            g.panels.vault.cells = INITIAL_CIRCUIT.map(|(is_l, rot)| CircuitCell { is_l, rot });
            g.panels.vault.circuit_solved = false;
            g.panels.vault.msg = "導線を初期位置へ戻しました".into();
            g.panels.dirty = true;
        }
        "vault-rune" => {
            // 原本 spinRune: 自分と次のリングが連動して回り、全て ◈(0) で解錠。
            let idx: usize = arg.parse().unwrap_or(usize::MAX);
            let mut g = game.borrow_mut();
            let v = &mut g.panels.vault;
            if v.runes_solved || idx >= 4 {
                g.panels.dirty = true;
                return;
            }
            se("click");
            v.runes[idx] = (v.runes[idx] + 1) % 4;
            let partner = (idx + 1) % 4;
            v.runes[partner] = (v.runes[partner] + 1) % 4;
            if v.runes.iter().all(|r| *r == 0) {
                v.runes_solved = true;
                v.msg = "全ての紋章が ◈ に揃い、秘密金庫が開いた！".into();
                record_vault_clear(&mut g.discovery);
                save_discovery(&g);
                se("success");
            }
            g.panels.dirty = true;
        }
        "vault-runes-reset" => {
            let mut g = game.borrow_mut();
            g.panels.vault.runes = [2, 1, 3, 2];
            g.panels.vault.runes_solved = false;
            g.panels.vault.msg = "ルーンリングをリセットしました".into();
            g.panels.dirty = true;
        }
        // --- 射的 ---
        "shoot-start" => {
            let mut g = game.borrow_mut();
            let mut rng = || js_sys::Math::random();
            shooting_start(&mut g.panels.shooting, &mut rng);
            g.panels.dirty = true;
            se("click");
        }
        "shoot-reload" => {
            let mut g = game.borrow_mut();
            g.panels.shooting.ammo = SHOOT_CLIP_SIZE;
            g.panels.dirty = true;
            se("click");
        }
        "shoot-overlay" => {
            // 背景タップは空振り扱い（命中処理は shoot-hit 側）。
        }
        "shoot-hit" => {
            let id: u64 = arg.parse().unwrap_or(0);
            let mut g = game.borrow_mut();
            let s = &mut g.panels.shooting;
            if s.phase != "playing" {
                return;
            }
            if s.ammo <= 0 {
                s.feedback = "弾切れ！リロードボタンを押してね".into();
                se("error");
                g.panels.dirty = true;
                return;
            }
            s.ammo -= 1;
            if let Some(pos) = s.targets.iter().position(|t| t.id == id) {
                let t = s.targets.remove(pos);
                if t.kind == "bomb" {
                    s.score = (s.score - 120).max(0);
                    s.combo = 0;
                    s.feedback = "爆弾！ -120".into();
                    se("error");
                } else {
                    s.combo += 1;
                    let gain = t.points + (s.combo - 1) * 10;
                    s.score += gain;
                    s.feedback = format!("{} +{}", t.emoji, gain);
                    if t.kind == "crown" {
                        se("coin");
                    } else {
                        se("hit");
                    }
                }
            } else {
                s.combo = 0;
                se("swing");
            }
            g.panels.dirty = true;
        }
        // --- ジュークボックス ---
        "juke-preset" => {
            let mut g = game.borrow_mut();
            if let Some(p) = JUKE_PRESETS.iter().find(|p| p.id == arg) {
                let j = &mut g.panels.jukebox;
                j.preset = p.id.to_string();
                j.bpm = p.bpm;
                j.wave = p.wave.to_string();
                j.grid = p.grid;
            }
            g.panels.dirty = true;
        }
        "juke-cell" => {
            let mut parts = arg.split('|');
            let row: usize = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let col: usize = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            let freq = {
                let mut g = game.borrow_mut();
                let mut freq = None;
                {
                    let j = &mut g.panels.jukebox;
                    if row < 5 && col < 8 {
                        j.grid[row][col] = !j.grid[row][col];
                        if j.grid[row][col] {
                            freq = Some(JUKE_PITCH_FREQS[row]);
                        }
                    }
                }
                g.panels.dirty = true;
                let wave = g.panels.jukebox.wave.clone();
                freq.map(|f| (f, wave))
            };
            if let Some((f, wave)) = freq {
                if let Some(audio) = &game.borrow().juke_audio {
                    audio.play_note(f, &wave);
                }
            }
        }
        "juke-clear" => {
            let mut g = game.borrow_mut();
            g.panels.jukebox.grid = [[false; 8]; 5];
            g.panels.dirty = true;
        }
        "juke-toggle" => {
            let mut g = game.borrow_mut();
            let j = &mut g.panels.jukebox;
            j.playing = !j.playing;
            j.last_step_ms = js_sys::Date::now();
            g.panels.dirty = true;
        }
        // --- ピアノ ---
        "piano-key" => {
            let semi: i32 = arg.parse().unwrap_or(0);
            play_piano_key(game, semi);
        }
        "piano-pedal" => {
            let mut g = game.borrow_mut();
            let p = &mut g.panels.piano;
            p.pedal = !p.pedal;
            let down = p.pedal;
            g.panels.dirty = true;
            drop(g);
            set_piano_pedal(down);
        }
        // --- 掲示板 ---
        "board-post" => {
            let text = panel_val(body_el, "[data-wb-board-text]");
            if text.trim().is_empty() {
                return;
            }
            panel_post(
                game,
                "/api/worldbox/board",
                json!({ "text": text.trim() }),
                |g, status, data| {
                    let b = &mut g.panels.board;
                    if status == 200 {
                        b.msg = Some("投稿した".into());
                        if let Some(posts) = data.get("posts").and_then(|p| p.as_array()) {
                            b.posts = posts.clone();
                        }
                        se("success");
                    } else {
                        b.msg = Some("投稿できませんでした".into());
                        se("error");
                    }
                },
            );
            let game2 = game.clone();
            spawn_local(async move {
                fetch_board(&game2);
            });
        }
        // --- 屋台 ---
        "stall-buy" => {
            stall_post(game, json!({ "action": "buy" }));
        }
        "stall-unlist" => {
            stall_post(game, json!({ "action": "unlist" }));
        }
        "stall-list" => {
            let (item, price, count) = {
                let g = game.borrow();
                (
                    g.panels
                        .stall
                        .as_ref()
                        .and_then(|s| s.sel_item.clone())
                        .unwrap_or_default(),
                    panel_num(body_el, "[data-wb-stall-price]", 100),
                    panel_num(body_el, "[data-wb-stall-count]", 1),
                )
            };
            if item.is_empty() {
                return;
            }
            stall_post(
                game,
                json!({ "action": "list_item", "itemId": item, "price": price, "count": count }),
            );
        }
        "stall-sel" => {
            let mut g = game.borrow_mut();
            if let Some(s) = g.panels.stall.as_mut() {
                s.sel_item = Some(arg.to_string());
            }
            g.panels.dirty = true;
        }
        // --- 要塞化 ---
        "fortify-up" => {
            let f = game.borrow().panels.fortify.as_ref().map(|f| FortifyState {
                x: f.x,
                y: f.y,
                item_id: f.item_id.clone(),
                fort: f.fort,
                gate_access: f.gate_access.clone(),
            });
            if let Some(f) = f {
                post_tile_action(game, "fortify", f.x, f.y, None, None, None, None);
                let game2 = game.clone();
                spawn_local(async move {
                    refresh_tiles(&game2).await;
                    let mut g = game2.borrow_mut();
                    let now = js_sys::Date::now();
                    let view = tile_view(&g.overrides, f.x, f.y, now, Some(&g.self_id));
                    if let Some(b) = &view.block {
                        if let Some(fs) = g.panels.fortify.as_mut() {
                            fs.fort = b.fort;
                            fs.gate_access = b.gate_access.clone();
                        }
                    }
                    g.panels.dirty = true;
                });
            }
        }
        "fortify-access" => {
            let f = game.borrow().panels.fortify.as_ref().map(|f| (f.x, f.y));
            if let Some((fx, fy)) = f {
                post_tile_action(
                    game,
                    "set_gate_access",
                    fx,
                    fy,
                    None,
                    None,
                    None,
                    Some(arg.to_string()),
                );
                let mut g = game.borrow_mut();
                if let Some(fs) = g.panels.fortify.as_mut() {
                    fs.gate_access = Some(arg.to_string());
                }
                g.panels.dirty = true;
            }
        }
        // --- 種ピッカー ---
        "seed-pick" => {
            let xy = game.borrow().panels.seed_picker;
            if let Some((x, y)) = xy {
                // arg は seedId（作物 id ではなく種アイテム id の場合があるため作物表で解決）。
                let seed_id = CROPS
                    .iter()
                    .find(|c| c.seed_id == arg || c.id == arg)
                    .map(|c| c.seed_id)
                    .unwrap_or(arg);
                post_tile_action(
                    game,
                    "plant",
                    x,
                    y,
                    Some(seed_id.to_string()),
                    None,
                    None,
                    None,
                );
                let mut g = game.borrow_mut();
                g.panels.seed_picker = None;
                panel_close(&mut g, "seed");
            }
        }
        // --- コンテナ ---
        "cont-slot" => {
            let mut parts = arg.split('|');
            let side = parts.next().unwrap_or("").to_string();
            let idx: usize = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
            container_tap_slot(game, &side, idx);
        }
        "cont-access" => {
            let c = game.borrow().panels.container.as_ref().map(|c| (c.x, c.y));
            let arg = arg.to_string();
            if let Some((cx, cy)) = c {
                panel_post(
                    game,
                    "/api/worldbox/containers",
                    json!({ "action": "set_access", "x": cx, "y": cy, "access": arg }),
                    move |g, status, data| {
                        if status == 200 {
                            if let Some(cs) = g.panels.container.as_mut() {
                                cs.access = arg.clone();
                            }
                        } else {
                            let label = tile_err(&jstr(data, "error"));
                            g.set_tile_msg(label, true);
                        }
                    },
                );
            }
        }
        "cont-collect" => {
            let c = game.borrow().panels.container.as_ref().map(|c| (c.x, c.y));
            if let Some((cx, cy)) = c {
                post_tile_action(game, "mine_block", cx, cy, None, None, None, None);
                let mut g = game.borrow_mut();
                g.panels.container = None;
                g.panels.dirty = true;
            }
        }
        // --- 看板 ---
        "sign-write" => {
            let text = panel_val(body_el, "[data-wb-sign-text]");
            let xy = game.borrow().panels.sign;
            if let Some((x, y)) = xy {
                let text = crate::wb_items::sanitize_sign_text(&text);
                post_tile_action(game, "set_sign", x, y, None, None, Some(text), None);
                let mut g = game.borrow_mut();
                g.panels.sign = None;
                panel_close(&mut g, "sign");
            }
        }
        // --- 通報 ---
        "report-send" => {
            let text = {
                let g = game.borrow();
                g.panels.report_text.trim().to_string()
            };
            if text.is_empty() {
                return;
            }
            panel_post(
                game,
                "/api/worldbox/ops",
                json!({ "action": "report", "text": text }),
                |g, status, _data| {
                    if status == 200 {
                        g.set_tile_msg("通報した", false);
                    } else {
                        g.set_tile_msg("通報できない", true);
                    }
                    panel_close(g, "report");
                },
            );
        }
        _ => {}
    }
}

/// 屋台の汎用 POST。
fn stall_post(game: &Rc<RefCell<Game>>, mut body: Value) {
    let xy = {
        let g = game.borrow();
        g.panels.stall.as_ref().map(|s| (s.x, s.y))
    };
    let Some((x, y)) = xy else { return };
    body["x"] = json!(x);
    body["y"] = json!(y);
    panel_post(
        game,
        "/api/worldbox/stalls",
        body,
        move |g, status, data| {
            if status == 200 {
                if let Some(s) = g.panels.stall.as_mut() {
                    if let Some(stall) = data.get("stall") {
                        if stall.is_null() {
                            s.info = StallLoad::Empty;
                        } else {
                            s.info = StallLoad::Loaded(stall.clone());
                            s.mine = stall
                                .get("mine")
                                .and_then(|m| m.as_bool())
                                .unwrap_or(s.mine);
                        }
                    }
                    s.msg = None;
                }
                apply_profile_json(g, data);
                se("success");
            } else if let Some(s) = g.panels.stall.as_mut() {
                let label = tile_err(&jstr(data, "error"));
                s.msg = Some(label.to_string());
                se("error");
            }
        },
    );
}

/// コンテナのスロットタップ（held 方式）。
fn container_tap_slot(game: &Rc<RefCell<Game>>, side: &str, idx: usize) {
    let (c, held) = {
        let g = game.borrow();
        match &g.panels.container {
            Some(c) => (
                ContainerState {
                    x: c.x,
                    y: c.y,
                    space: c.space.clone(),
                    item_id: c.item_id.clone(),
                    slots: c.slots.clone(),
                    access: c.access.clone(),
                    mine: c.mine,
                    held: c.held.clone(),
                },
                c.held.clone(),
            ),
            None => return,
        }
    };
    match held {
        None => {
            // 持ち上げ（中身がある枠だけ）。
            let has = match side {
                "container" => c.slots.get(idx).map(|s| s.is_some()).unwrap_or(false),
                "profile_storage" => game
                    .borrow()
                    .player_profile
                    .as_ref()
                    .and_then(|p| p.storage.get(idx))
                    .map(|s| s.is_some())
                    .unwrap_or(false),
                "profile_hotbar" => game
                    .borrow()
                    .player_profile
                    .as_ref()
                    .and_then(|p| p.hotbar.get(idx))
                    .map(|s| s.is_some())
                    .unwrap_or(false),
                _ => false,
            };
            if has {
                let mut g = game.borrow_mut();
                if let Some(cs) = g.panels.container.as_mut() {
                    cs.held = Some((side.to_string(), idx));
                }
                g.panels.dirty = true;
                se("click");
            }
        }
        Some((hs, hi)) if hs == side && hi == idx => {
            let mut g = game.borrow_mut();
            if let Some(cs) = g.panels.container.as_mut() {
                cs.held = None;
            }
            g.panels.dirty = true;
        }
        Some((hs, hi)) => {
            let mut body = json!({
                "action": "move", "x": c.x, "y": c.y,
                "from": { "side": hs, "index": hi },
                "to": { "side": side, "index": idx },
            });
            if c.space != "world" {
                body["space"] = json!(c.space);
            }
            panel_post(game, "/api/worldbox/containers", body, |g, status, data| {
                if status == 200 {
                    apply_profile_json(g, data);
                    if let Some(cs) = g.panels.container.as_mut() {
                        cs.held = None;
                        if let Some(cont) = data.get("container") {
                            cs.slots = cont
                                .get("slots")
                                .and_then(|s| s.as_array())
                                .map(|arr| {
                                    arr.iter()
                                        .map(|s| {
                                            if s.is_null() {
                                                None
                                            } else {
                                                Some((
                                                    jstr(s, "id"),
                                                    s.get("count")
                                                        .and_then(|n| n.as_i64())
                                                        .unwrap_or(0),
                                                ))
                                            }
                                        })
                                        .collect()
                                })
                                .unwrap_or_default();
                            cs.mine = data
                                .get("mine")
                                .and_then(|m| m.as_bool())
                                .unwrap_or(cs.mine);
                        }
                    }
                    se("place");
                } else {
                    let label = tile_err(&jstr(data, "error"));
                    g.set_tile_msg(
                        if label.is_empty() {
                            "動かせない"
                        } else {
                            label
                        },
                        true,
                    );
                    se("error");
                }
            });
        }
    }
}

/// ピアノの打鍵（ローカル再生＋打鍵表示）。
fn play_piano_key(game: &Rc<RefCell<Game>>, semi: i32) {
    play_piano_notes(&[semi]);
    let mut g = game.borrow_mut();
    let now = js_sys::Date::now();
    g.panels.piano.pressed.push((semi, now));
    g.panels.dirty = true;
}

/// パネルのアクション入口（wire_hud の委譲から呼ぶ）。
fn on_panel_action(
    game: &Rc<RefCell<Game>>,
    body_el: &web_sys::Element,
    act: &str,
    arg: &str,
    arg2: &str,
) {
    if act == "panel-close" {
        let mut g = game.borrow_mut();
        if let Some(name) = visible_panel(&g) {
            let name = name.to_string();
            if name == "storage" {
                g.storage_open = false;
                g.held_slot = None;
            } else if name == "container" {
                g.panels.container = None;
                g.panels.dirty = true;
            } else {
                panel_close(&mut g, &name);
            }
        }
        return;
    }
    match act {
        a if a.starts_with("casino-") => dispatch_casino(game, body_el, act, arg),
        a if a.starts_with("eco-") => dispatch_economy(game, body_el, act, arg),
        a if a.starts_with("arena-") || a.starts_with("pvp-") => dispatch_arena(game, act, arg),
        a if a.starts_with("race-") => dispatch_racing(game, act, arg),
        a if a.starts_with("gb-") => dispatch_guild(game, body_el, act, arg, arg2),
        a if a.starts_with("trade-") => dispatch_trade(game, body_el, act, arg),
        a if a.starts_with("codex-") => dispatch_codex(game, act, arg),
        a if a.starts_with("gs-") => dispatch_guild_shop(game, body_el, act, arg),
        a if a.starts_with("mc-") => dispatch_machine(game, body_el, act, arg),
        _ => dispatch_small(game, body_el, act, arg),
    }
}

/// パネルの select 変更（change イベント）。
fn on_panel_change(
    game: &Rc<RefCell<Game>>,
    body_el: &web_sys::Element,
    target: &web_sys::Element,
) {
    if target.has_attribute("data-wb-mc-trigger")
        || target.has_attribute("data-wb-mc-action")
        || target.has_attribute("data-wb-mc-interval")
    {
        dispatch_machine(game, body_el, "mc-program-change", "");
    } else if target.has_attribute("data-wb-mc-preset") {
        let v = panel_sel(body_el, "[data-wb-mc-preset]");
        dispatch_machine(game, body_el, "mc-preset", &v);
    } else if target.has_attribute("data-wb-juke-wave") {
        let v = panel_sel(body_el, "[data-wb-juke-wave]");
        let mut g = game.borrow_mut();
        g.panels.jukebox.wave = v;
        g.panels.dirty = true;
    } else if target.has_attribute("data-wb-gb-war-target") {
        let v = panel_sel(body_el, "[data-wb-gb-war-target]");
        let mut g = game.borrow_mut();
        g.panels.guild.war_target = v;
        g.panels.dirty = true;
    }
}

/// パネルの input イベント（静かな状態更新のみ）。
fn on_panel_input(game: &Rc<RefCell<Game>>, target: &web_sys::Element) {
    if target.has_attribute("data-wb-report-text") {
        if let Some(ta) = target.dyn_ref::<HtmlTextAreaElement>() {
            let mut g = game.borrow_mut();
            g.panels.report_text = ta.value();
        }
    } else if target.has_attribute("data-wb-juke-bpm") {
        if let Some(input) = target.dyn_ref::<HtmlInputElement>() {
            if let Ok(v) = input.value().parse::<i64>() {
                let mut g = game.borrow_mut();
                g.panels.jukebox.bpm = v;
                g.panels.dirty = true;
            }
        }
    } else if target.has_attribute("data-wb-casino-dice-number") {
        if let Some(input) = target.dyn_ref::<HtmlInputElement>() {
            let mut g = game.borrow_mut();
            g.panels.casino.dice_number = input.value();
        }
    } else if target.has_attribute("data-wb-trade-coins") {
        if let Some(input) = target.dyn_ref::<HtmlInputElement>() {
            let mut g = game.borrow_mut();
            g.panels.trade.draft_coins_text = input.value();
        }
    }
}

// ---------------------------------------------------------------------------
// タイル行為・地表オブジェクト・釣り・地面ドロップ・スキル・タップ振り分け
// ---------------------------------------------------------------------------

/// postTileAction（原本どおり: 成功でバースト＋上書き差し替え＋プロフィール反映）。
#[allow(clippy::too_many_arguments)]
fn post_tile_action(
    game: &Rc<RefCell<Game>>,
    action: &'static str,
    x: i64,
    y: i64,
    seed_id: Option<String>,
    item_id: Option<String>,
    text: Option<String>,
    access: Option<String>,
) {
    let prev_block = {
        let g = game.borrow();
        g.overrides
            .get(&tile_key(x, y))
            .and_then(|o| o.block.as_ref().map(|b| b.item_id.clone()))
    };
    let mut body = json!({ "action": action, "x": x, "y": y });
    if let Some(s) = &seed_id {
        body["seedId"] = json!(s);
    }
    if let Some(s) = &item_id {
        body["itemId"] = json!(s);
    }
    if let Some(s) = &text {
        body["text"] = json!(s);
    }
    if let Some(s) = &access {
        body["access"] = json!(s);
    }
    panel_post(game, "/api/worldbox/tiles", body, move |g, status, data| {
        if status != 200 {
            let err = jstr(data, "error");
            let label = tile_err(&err);
            g.set_tile_msg(
                if label.is_empty() {
                    "できませんでした"
                } else {
                    label
                },
                true,
            );
            g.fx_events.push(FxEvent {
                kind: "whiff".into(),
                x: x as f64 + 0.5,
                y: y as f64 + 0.5,
                color: None,
                colors: None,
                size_tiles: None,
                mob_key: None,
                dir_x: None,
                stop: false,
            });
            return;
        }
        // バースト。
        let mut kind = match action {
            "chop" => "chop",
            "mine" => "mine",
            "till" => "till",
            "plant" => "plant",
            "harvest" => "harvest",
            "place_block" => "place",
            "mine_block" => "debris",
            "plant_flower" => "plant",
            "remove_flower" => "harvest",
            "toggle_gate" => "place",
            "set_gate_access" => "place",
            "set_sign" => "place",
            "set_display" => "place",
            "clear_display" => "harvest",
            "draw_water" => "splash",
            "fortify" => "place",
            _ => "",
        };
        let mut colors: Option<&'static [&'static str]> = None;
        if action == "mine_block" {
            if let Some(pb) = &prev_block {
                colors = burst_palette_for(pb);
            }
            let remains = g
                .overrides
                .get(&tile_key(x, y))
                .map(|o| o.block.is_some())
                .unwrap_or(false);
            if remains {
                kind = "mine";
            }
        }
        if !kind.is_empty() {
            g.fx_events.push(FxEvent {
                kind: kind.into(),
                x: x as f64 + 0.5,
                y: y as f64 + 0.5,
                color: None,
                colors,
                size_tiles: None,
                mob_key: None,
                dir_x: None,
                stop: false,
            });
        }
        // 上書きの差し替え。
        if let Some(k) = data.get("key").and_then(|k| k.as_str()) {
            if let Some(ov) = data.get("override") {
                if ov.is_null() {
                    g.overrides.remove(k);
                } else {
                    let parsed = parse_override(ov);
                    g.overrides.insert(k.to_string(), parsed);
                }
            }
            sync_blocked(g);
        }
        // 自分のゲートを開閉したら権限プロンプトを開く。
        if action == "toggle_gate" {
            let now = js_sys::Date::now();
            let view = tile_view(&g.overrides, x, y, now, Some(&g.self_id));
            if let Some(b) = &view.block {
                if b.mine && is_gate_item(&b.item_id) {
                    g.panels.fortify = Some(FortifyState {
                        x,
                        y,
                        item_id: b.item_id.clone(),
                        fort: b.fort,
                        gate_access: b.gate_access.clone(),
                    });
                    panel_open(g, "fortify");
                }
            }
        }
        apply_profile_json(g, data);
        if let Some(broke) = data.get("broke").and_then(|b| b.as_str()) {
            let name = item_by_id(broke).map(|d| d.name).unwrap_or("道具");
            g.set_tile_msg(&format!("{name}が壊れた"), true);
            se("debris");
        }
        match action {
            "till" | "plant" => {
                let ivs = tile_ivs_at(x, y);
                g.set_tile_msg(&format!("豊穣度 {}", ivs.fertility), false);
            }
            "mine" => {
                let ivs = tile_ivs_at(x, y);
                g.set_tile_msg(&format!("純度 {}", ivs.purity), false);
            }
            _ => {}
        }
    });
}

/// 地表オブジェクトへの行為（postSurfaceObject）。
fn post_surface_object(game: &Rc<RefCell<Game>>, x: i64, y: i64, object_id: &str) {
    let def = special_object_by_id(object_id);
    let object_id = object_id.to_string();
    let game2 = game.clone();
    panel_post(
        game,
        "/api/worldbox/objects",
        json!({ "x": x, "y": y }),
        move |g, status, data| {
            if status != 200 {
                let err = jstr(data, "error");
                let label = tile_err(&err);
                g.set_tile_msg(
                    if label.is_empty() {
                        "できない"
                    } else {
                        label
                    },
                    true,
                );
                if err == "depleted" {
                    let game3 = game2.clone();
                    spawn_local(async move {
                        fetch_surface_states(&game3);
                    });
                }
                return;
            }
            let key = format!("{x},{y}");
            g.surface_states.insert(key, js_sys::Date::now());
            apply_profile_json(g, data);
            let trapped = data
                .get("trapped")
                .and_then(|t| t.as_bool())
                .unwrap_or(false);
            let kind = if trapped {
                "hit"
            } else {
                match def {
                    Some(d) if d.interaction == "mine" => "mine",
                    Some(d) if d.interaction == "rest" => "splash",
                    Some(d) if d.tool == Some("axe") => "chop",
                    _ => "harvest",
                }
            };
            g.fx_events.push(FxEvent {
                kind: kind.into(),
                x: x as f64 + 0.5,
                y: y as f64 + 0.5,
                color: None,
                colors: burst_palette_for(&object_id),
                size_tiles: None,
                mob_key: None,
                dir_x: None,
                stop: false,
            });
            let gained_raw = gained_names(data.get("gained").unwrap_or(&Value::Null));
            let gained = if gained_raw.is_empty() {
                None
            } else {
                Some(gained_raw)
            };
            let healed = ji(data, "healed");
            let verb = def.map(|d| d.interaction).unwrap_or("採取");
            let verb_label = match verb {
                "harvest" => "採取",
                "mine" => "採掘",
                "search" => "探索",
                "open" => "開封",
                "rest" => "休息",
                "fish" => "釣り",
                _ => "採取",
            };
            let msg = if trapped {
                "罠だった！".to_string()
            } else if healed > 0 {
                match &gained {
                    Some(names) => format!("温泉で回復した（{names}）"),
                    None => "温泉で回復した".to_string(),
                }
            } else {
                match &gained {
                    Some(names) => format!("{verb_label}: {names}"),
                    None => "何も無かった".to_string(),
                }
            };
            let msg = match data.get("broke").and_then(|b| b.as_str()) {
                Some(broke) => {
                    let name = item_by_id(broke).map(|d| d.name).unwrap_or("道具");
                    se("debris");
                    format!("{msg}（{name}が壊れた）")
                }
                None => msg,
            };
            g.set_tile_msg(&msg, trapped);
            let game3 = game2.clone();
            spawn_local(async move {
                fetch_surface_states(&game3);
            });
        },
    );
}

/// 釣りのキャッチ（postCatch）。
fn post_catch(game: &Rc<RefCell<Game>>, x: i64, y: i64) {
    panel_post(
        game,
        "/api/worldbox/fishing",
        json!({ "x": x, "y": y }),
        move |g, status, data| {
            if status != 200 {
                let err = jstr(data, "error");
                let msg = match err.as_str() {
                    "tool_required" => "釣り竿が要る",
                    "not_respawned" => "魚がいない",
                    _ => "釣れない",
                };
                g.set_tile_msg(msg, true);
                return;
            }
            g.fish_caught
                .insert(format!("{x},{y}"), js_sys::Date::now());
            apply_profile_json(g, data);
            let rain = data
                .get("rainBonus")
                .and_then(|r| r.as_bool())
                .unwrap_or(false);
            let gained_raw = gained_names(data.get("gained").unwrap_or(&Value::Null));
            match if gained_raw.is_empty() {
                None
            } else {
                Some(gained_raw)
            } {
                Some(names) => {
                    let msg = if rain {
                        format!("雨の恵みで追釣: {names}")
                    } else {
                        format!("釣れた: {names}")
                    };
                    g.set_tile_msg(&msg, false);
                }
                None => g.set_tile_msg("何も釣れなかった", false),
            }
        },
    );
}

/// 地面ドロップの拾得。
fn pickup_ground_item(game: &Rc<RefCell<Game>>, item: GroundItemW) {
    let game_inner = game.clone();
    let space = game.borrow().space.clone();
    let id = item.id.clone();
    panel_post(
        game,
        "/api/worldbox/ground-items",
        json!({ "action": "pickup", "space": space, "id": id }),
        move |g, status, data| {
            if status == 200 {
                g.ground_items.retain(|i| i.id != item.id);
                apply_profile_json(g, data);
                let name = item_by_id(&item.item_id)
                    .map(|d| d.name)
                    .unwrap_or("アイテム");
                float_text(
                    g,
                    item.x,
                    item.y - 0.2,
                    &format!("+{} {}", item.count, name),
                    "pickup",
                    Some(0.92),
                );
                se("success");
            } else {
                let game2 = game_inner.clone();
                spawn_local(async move {
                    fetch_ground_items(&game2);
                });
            }
        },
    );
}

/// コンテナを開く（openContainer）。
fn open_container_at(game: &Rc<RefCell<Game>>, x: i64, y: i64, item_id: &str, space: &str) {
    game.borrow_mut().storage_open = false;
    fetch_container(game, x, y, item_id, space);
    se("open");
}

/// スキルのダブルタップ発動（castSkillAt）。消費したら true。
fn cast_skill_at(game: &Rc<RefCell<Game>>, tx: i64, ty: i64) -> bool {
    let (profile, space, px, py) = {
        let g = game.borrow();
        match &g.player_profile {
            Some(p) => (p.clone(), g.space.clone(), g.x, g.y),
            None => return false,
        }
    };
    if profile.role == "free" {
        return false;
    }
    let now = js_sys::Date::now();
    // 衛生兵: 死亡マーカーへのダブルタップで蘇生。
    if profile.role == "medic" {
        let death_here = {
            let g = game.borrow();
            g.deaths.iter().any(|(_, dx, dy, _)| *dx == tx && *dy == ty)
        };
        if death_here {
            panel_post(
                game,
                "/api/worldbox/roles",
                json!({ "action": "revive", "space": space, "px": px, "py": py }),
                move |g, status, data| {
                    if status == 200 {
                        apply_profile_json(g, data);
                        g.deaths.retain(|(_, dx, dy, _)| !(*dx == tx && *dy == ty));
                        push_skill_fx(g, "heal_zone", tx as f64 + 0.5, ty as f64 + 0.5, px, py);
                        se("warp");
                    }
                },
            );
            return true;
        }
    }
    let role = profile.role.clone();
    let skill = if role == "teleporter" {
        ROLE_SKILLS.iter().find(|s| s.id == "porter")
    } else if role == "guard" && tx == px.floor() as i64 && ty == py.floor() as i64 {
        ROLE_SKILLS.iter().find(|s| s.id == "taunt")
    } else {
        active_skill_for(&profile)
    };
    let Some(skill) = skill else { return false };
    if skill_cooldown_left(&profile, skill.id, now) > 0.0 {
        return false;
    }
    // 周囲 18 タイル以内のモブ現在タイル（最大 32 件）。
    let mob_tiles: Vec<Value> = {
        let g = game.borrow();
        g.mobs
            .values()
            .filter(|m| (m.wx - px).abs() <= 18.0 && (m.wy - py).abs() <= 18.0)
            .take(32)
            .map(|m| json!({ "x": m.wx.floor() as i64, "y": m.wy.floor() as i64 }))
            .collect()
    };
    let skill_id = skill.id.to_string();
    let fx_kind = skill.fx.to_string();
    let game_inner = game.clone();
    panel_post(
        game,
        "/api/worldbox/roles",
        json!({
            "action": "skill", "skill": skill_id, "tx": tx as f64 + 0.5, "ty": ty as f64 + 0.5,
            "space": space, "px": px, "py": py, "mobs": mob_tiles,
        }),
        move |g, status, data| {
            let err = jstr(data, "error");
            if !err.is_empty() {
                if err == "cooldown" {
                    let game2 = game_inner.clone();
                    spawn_local(async move {
                        refresh_profile(&game2).await;
                    });
                    return;
                }
                deny_at_tile(g, tx, ty);
                return;
            }
            if status != 200 {
                return;
            }
            let prev_hp = g.player_profile.as_ref().map(|p| p.hp).unwrap_or(0.0);
            apply_profile_json(g, data);
            let fx = data
                .get("fx")
                .and_then(|f| f.as_str())
                .unwrap_or(&fx_kind)
                .to_string();
            let cx = data
                .get("cx")
                .and_then(|n| n.as_f64())
                .unwrap_or(tx as f64 + 0.5);
            let cy = data
                .get("cy")
                .and_then(|n| n.as_f64())
                .unwrap_or(ty as f64 + 0.5);
            push_skill_fx(g, &fx, cx, cy, px, py);
            match fx.as_str() {
                "heal_zone" => {
                    let new_hp = g.player_profile.as_ref().map(|p| p.hp).unwrap_or(prev_hp);
                    let gain = (new_hp - prev_hp).round() as i64;
                    if gain > 0 {
                        float_text(g, px, py - 0.4, &format!("+{gain} 回復"), "heal", None);
                    } else {
                        float_text(g, px, py - 0.4, "回復陣!", "heal", None);
                    }
                }
                "taunt" => float_text(g, px, py - 0.4, "挑発!", "status", None),
                _ => {}
            }
            if let Some(results) = data.get("results").and_then(|r| r.as_array()) {
                for r in results {
                    let key = jstr(r, "key");
                    let (mx, my, prev) = match g.mobs.get(&key) {
                        Some(rt) => {
                            let prev = g.mob_states.get(&key).map(|s| s.hp).unwrap_or(0);
                            (rt.wx, rt.wy, prev)
                        }
                        None => continue,
                    };
                    let hp = ji(r, "hp");
                    let dead = r.get("dead").and_then(|d| d.as_bool()).unwrap_or(false);
                    let dmg = if dead { prev } else { (prev - hp).max(0) };
                    if dmg > 0 || dead {
                        let (text, kind) = if fx == "ice_lance" && !dead {
                            (format!("{dmg} 氷結!"), "damage")
                        } else if dead || fx == "meteor" || fx == "thunder_strike" {
                            (format!("{dmg}"), "crit")
                        } else {
                            (format!("{dmg}"), "damage")
                        };
                        float_text(g, mx, my - 0.4, &text, kind, None);
                    }
                    let mut st = g.mob_states.get(&key).cloned().unwrap_or(MobState {
                        hp: 0,
                        dead_until: None,
                        frozen_until: None,
                        dmg: None,
                    });
                    st.hp = hp;
                    if dead {
                        st.dead_until = Some(js_sys::Date::now() + crate::wb_mobs::MOB_RESPAWN_MS);
                    }
                    g.mob_states.insert(key, st);
                }
            }
            match fx.as_str() {
                "heal_zone" | "taunt" | "porter" => se("warp"),
                _ => se("hit"),
            }
            let game2 = game_inner.clone();
            spawn_local(async move {
                fetch_mobs_into(&game2);
            });
        },
    );
    true
}

/// スキル FX を 1 件追加する。
fn push_skill_fx(g: &mut Game, kind: &str, x: f64, y: f64, from_x: f64, from_y: f64) {
    let now = js_sys::Date::now();
    g.skill_fx.push((
        SkillFxEffect {
            kind: kind.to_string(),
            x,
            y,
            from_x,
            from_y,
            started_at: now,
            seed: js_sys::Math::random(),
        },
        -1,
    ));
    // 発動直後の段階バースト。
    let effect = g.skill_fx.last().unwrap().0.clone();
    crate::wb_fx::spawn_skill_fx(&mut g.fx, &effect, 0);
}

/// スキル FX の段階遷移（毎フレーム）。
fn step_skill_fx(g: &mut Game, now: f64) {
    g.skill_fx.retain(|(e, _)| skill_fx_progress(e, now) < 1.0);
    let mut spawned: Vec<SkillFxEffect> = Vec::new();
    for (e, stage) in g.skill_fx.iter_mut() {
        let s = skill_fx_stage(e, now);
        if s != *stage {
            *stage = s;
            if s > 0 {
                spawned.push(e.clone());
            }
        }
    }
    for e in spawned {
        let stage = skill_fx_stage(&e, now);
        crate::wb_fx::spawn_skill_fx(&mut g.fx, &e, stage);
    }
    let _ = skill_fx_duration_ms;
}

/// fx イベントの消化（原本の fxEvents 処理）。
fn process_fx_events(g: &mut Game, now: f64) {
    let events = std::mem::take(&mut g.fx_events);
    for ev in events {
        if ev.stop {
            g.hitstop_until = now + 70.0;
        }
        match ev.kind.as_str() {
            "whiff" => {
                g.swing = Some((now, None, g.face, true));
                se("swing");
            }
            "hit" | "death" | "spawn" => {
                let size = ev.size_tiles.unwrap_or(1.0);
                let color = ev.color.unwrap_or("#ffffff");
                spawn_mob_fx(&mut g.fx, &ev.kind, ev.x, ev.y, size, Some(color));
                if let Some(name) = se_for_fx_burst(&ev.kind) {
                    let dist = (ev.x - g.x).hypot(ev.y - g.y);
                    se_dist(name, dist);
                }
                if ev.kind == "death" {
                    start_shake(g, if size >= 4.0 { 6.0 } else { 3.0 }, now);
                    if size >= 4.0 {
                        spawn_mob_fx(&mut g.fx, "hit", ev.x, ev.y, size, Some(color));
                    }
                }
                if ev.kind == "spawn" {
                    g.pops
                        .borrow_mut()
                        .insert(format!("fx:{:.1}:{:.1}", ev.x, ev.y), now);
                }
                if ev.kind == "hit" {
                    if let Some(key) = &ev.mob_key {
                        if let Some(rt) = g.mobs.get_mut(key) {
                            let dx = ev.x - g.x;
                            let dy = ev.y - g.y;
                            let len = dx.hypot(dy).max(0.001);
                            rt.wx += dx / len * 0.20;
                            rt.wy += dy / len * 0.20;
                            let def = mob_by_id(&rt.placed.mob_id);
                            let passive = def
                                .map(|d| d.temperament != crate::wb_mobs::MobTemperament::Hostile)
                                .unwrap_or(false);
                            if passive {
                                rt.flee_until = now + 900.0;
                                rt.provoked_until = now + 6000.0;
                            }
                        }
                    }
                }
            }
            kind => {
                spawn_burst(&mut g.fx, kind, ev.x, ev.y, ev.dir_x, ev.color, ev.colors);
                if let Some(name) = se_for_fx_burst(kind) {
                    let dist = (ev.x - g.x).hypot(ev.y - g.y);
                    se_dist(name, dist);
                }
                match kind {
                    "chop" | "mine" => start_shake(g, 2.0, now),
                    "debris" => start_shake(g, 3.0, now),
                    "place" => {
                        g.pops
                            .borrow_mut()
                            .insert(format!("fx:{:.1}:{:.1}", ev.x, ev.y), now);
                    }
                    "build" => {
                        start_shake(g, 3.0, now);
                        g.pops
                            .borrow_mut()
                            .insert(format!("fx:{:.1}:{:.1}", ev.x, ev.y), now);
                    }
                    _ => {}
                }
            }
        }
    }
}

/// 足音・ダッシュの fx（step_frame から呼ぶ）。
fn step_foot_fx(g: &mut Game, now: f64) {
    let speed = g.vx.hypot(g.vy);
    // 足音 beat（SE 自体は step_player が歩行距離で鳴らす。ここは粒だけ）。
    let beat = (g.phase * 2.0).floor() as i64;
    if beat != g.last_step_beat {
        g.last_step_beat = beat;
        if speed > 0.6 {
            if g.is_water_here(g.x, g.y) {
                spawn_burst(&mut g.fx, "splash", g.x, g.y + 0.3, None, None, None);
            } else {
                spawn_burst(&mut g.fx, "step", g.x, g.y + 0.3, None, None, None);
            }
        }
    }
    // ダッシュ中: 45ms ごとに dash バースト、65ms ごとに残像。
    let dashing = speed > WALK_SPEED + 0.1;
    if dashing {
        if now - g.last_dash_fx_at >= 45.0 {
            g.last_dash_fx_at = now;
            spawn_burst(&mut g.fx, "dash", g.x, g.y + 0.2, None, None, None);
        }
        if now - g.last_dash_img_at >= 65.0 {
            g.last_dash_img_at = now;
            push_afterimage(
                &mut g.afterimages,
                Afterimage {
                    x: g.x,
                    y: g.y + PLAYER_RADIUS,
                    face: g.face,
                    size_tiles: AVATAR_TILES,
                    mob_id: None,
                    kind: "player_dash",
                    color: "#cfe8ff",
                    created_at: now,
                    duration_ms: 260.0,
                },
            );
        }
    }
}

/// タップの振り分け（原本 onPointerDown の優先順）。
fn handle_tap(game: &Rc<RefCell<Game>>, tx: i64, ty: i64) {
    let now = js_sys::Date::now();
    // 地面ドロップ（全空間で最優先）。
    {
        let g = game.borrow();
        let item = g
            .ground_items
            .iter()
            .find(|i| i.x.floor() as i64 == tx && i.y.floor() as i64 == ty)
            .cloned();
        if let Some(item) = item {
            let cheb = (item.x.floor() as i64 - g.x.floor() as i64)
                .abs()
                .max((item.y.floor() as i64 - g.y.floor() as i64).abs());
            if cheb <= 2 {
                drop(g);
                pickup_ground_item(game, item);
                return;
            }
        }
    }
    let space = game.borrow().space.clone();
    if is_lobby_space(&space) || space == "tent" {
        handle_indoor_tap(game, tx, ty);
        return;
    }
    // 他プレイヤー。
    {
        let g = game.borrow();
        let mut hit: Option<(String, f64)> = None;
        for (id, track) in g.others.iter() {
            if track.entry.space != g.space {
                continue;
            }
            if track.rx.floor() as i64 == tx && track.ry.floor() as i64 == ty {
                let d = (track.rx - g.x).hypot(track.ry - g.y);
                hit = Some((id.clone(), d));
                break;
            }
        }
        if let Some((id, d)) = hit {
            let pvp_ok = pvp_space_allowed(&g.space);
            if d <= 2.5 && pvp_ok {
                drop(g);
                attack_player(game, &id);
                return;
            }
            drop(g);
            show_player_card(game, &id);
            return;
        }
    }
    // ダブルタップ → スキル。
    {
        let mut g = game.borrow_mut();
        let is_double = match g.last_tap_tile {
            Some((lx, ly, at)) => now - at <= 450.0 && (lx - tx).abs() <= 1 && (ly - ty).abs() <= 1,
            None => false,
        };
        g.last_tap_tile = Some((tx, ty, now));
        if is_double {
            drop(g);
            if cast_skill_at(game, tx, ty) {
                return;
            }
        }
    }
    // モブ。
    if handle_mob_tap(game, tx, ty) {
        return;
    }
    match space.as_str() {
        "world" => handle_tile_tap(game, tx, ty),
        "ruins" => handle_instance_tap(game, tx, ty, "ruins"),
        "dungeon" => handle_instance_tap(game, tx, ty, "dungeon"),
        "cave" => handle_instance_tap(game, tx, ty, "cave"),
        _ => {}
    }
}

/// PvP が許される空間か（pvpSpaceAllowed）。
fn pvp_space_allowed(space: &str) -> bool {
    !is_lobby_space(space) && space != "tent"
}

/// 他プレイヤーへの攻撃（350ms スロットル）。
fn attack_player(game: &Rc<RefCell<Game>>, target_id: &str) {
    let now = js_sys::Date::now();
    {
        let mut g = game.borrow_mut();
        if now - g.last_attack_at < 350.0 {
            return;
        }
        g.last_attack_at = now;
        // 向きを相手へ。
        if let Some(track) = g.others.get(target_id) {
            let dx = track.rx - g.x;
            if dx.abs() > 0.01 {
                g.face = if dx > 0.0 { 1 } else { -1 };
            }
        }
        let sel = selected_item_id(&g);
        g.swing = Some((now, sel, g.face, false));
    }
    se("swing");
    let (px, py) = {
        let g = game.borrow();
        (g.x, g.y)
    };
    panel_post(
        game,
        "/api/worldbox/pvp",
        json!({ "action": "attack", "targetId": target_id, "px": px, "py": py }),
        |g, status, data| {
            if status == 200 {
                apply_profile_json(g, data);
                se("hit");
            }
        },
    );
}

/// プレイヤーカードを表示する。
fn show_player_card(game: &Rc<RefCell<Game>>, target_id: &str) {
    let mut g = game.borrow_mut();
    g.player_card = Some((target_id.to_string(), js_sys::Date::now() + 6000.0));
}

/// 選択中ホットバーのアイテム id。
fn selected_item_id(g: &Game) -> Option<String> {
    g.player_profile
        .as_ref()
        .and_then(|p| p.hotbar.get(g.sel_slot))
        .and_then(|s| s.as_ref().map(|d| d.id.clone()))
}

/// 選択中アイテムの道具種別。
fn selected_tool(g: &Game) -> Option<crate::wb_items::ToolKind> {
    selected_item_id(g)
        .and_then(|id| item_by_id(&id))
        .and_then(|d| d.tool)
}

/// モブへのタップ（handleMobTap）。
fn handle_mob_tap(game: &Rc<RefCell<Game>>, tx: i64, ty: i64) -> bool {
    let now = js_sys::Date::now();
    let (has_profile, tool, px, py) = {
        let g = game.borrow();
        (
            g.player_profile.is_some(),
            selected_tool(&g),
            g.x.floor() as i64,
            g.y.floor() as i64,
        )
    };
    if !has_profile {
        return false;
    }
    let is_sword = tool == Some(crate::wb_items::ToolKind::Sword);
    if is_sword {
        // 範囲方式: attack_target で対象決定。
        let placed: Vec<PlacedMob> = {
            let g = game.borrow();
            g.mobs.values().map(|r| r.placed.clone()).collect()
        };
        let target = attack_target(px, py, tx, ty, &placed).cloned();
        let mut g = game.borrow_mut();
        let dx = tx as f64 + 0.5 - g.x;
        if dx.abs() > 0.01 {
            g.face = if dx > 0.0 { 1 } else { -1 };
        }
        let sel = selected_item_id(&g);
        g.swing = Some((now, sel, g.face, target.is_none()));
        drop(g);
        se("swing");
        match target {
            Some(p) => {
                let key = mob_key_of(&p.mob_id, p.x, p.y);
                game.borrow_mut().revealed_mobs.insert(key);
                attack_at(game, tx, ty);
                true
            }
            None => false,
        }
    } else {
        // タップタイルを占有する生存モブ。
        let found = {
            let g = game.borrow();
            g.mobs.values().find_map(|rt| {
                let state =
                    g.mob_states
                        .get(&mob_key_of(&rt.placed.mob_id, rt.placed.x, rt.placed.y));
                let dead = state.map(|s| s.hp <= 0).unwrap_or(false);
                if dead {
                    return None;
                }
                let size = mob_by_id(&rt.placed.mob_id)
                    .map(|d| d.size as f64)
                    .unwrap_or(1.0);
                let half = (size / 2.0).ceil() as i64;
                if (rt.wx.floor() as i64 - tx).abs() <= half.max(0)
                    && (rt.wy.floor() as i64 - ty).abs() <= half.max(0)
                {
                    Some(rt.placed.clone())
                } else {
                    None
                }
            })
        };
        let Some(placed) = found else { return false };
        let key = mob_key_of(&placed.mob_id, placed.x, placed.y);
        let (cur_tx, cur_ty) = {
            let g = game.borrow();
            g.mobs
                .get(&key)
                .map(|r| (r.wx.floor() as i64, r.wy.floor() as i64))
                .unwrap_or((placed.x, placed.y))
        };
        let dist = ((cur_tx - px) as f64).hypot((cur_ty - py) as f64);
        if dist > crate::wb_mobs::MOB_ATTACK_RANGE as f64 {
            let mut g = game.borrow_mut();
            g.revealed_mobs.insert(key);
            g.set_tile_msg("遠すぎる", true);
            deny_at_tile(&mut g, tx, ty);
            return true;
        }
        {
            let mut g = game.borrow_mut();
            let dx = tx as f64 + 0.5 - g.x;
            if dx.abs() > 0.01 {
                g.face = if dx > 0.0 { 1 } else { -1 };
            }
            let sel = selected_item_id(&g);
            g.swing = Some((now, sel, g.face, false));
            if now - g.last_attack_at < 350.0 {
                return true;
            }
            g.last_attack_at = now;
        }
        se("swing");
        attack_at(game, cur_tx, cur_ty);
        true
    }
}

/// 室内タップ（handleIndoorTap）。
fn handle_indoor_tap(game: &Rc<RefCell<Game>>, tx: i64, ty: i64) {
    let (px, py, space) = {
        let g = game.borrow();
        (g.x.floor() as i64, g.y.floor() as i64, g.space.clone())
    };
    if (tx - px).abs().max((ty - py).abs()) > 1 {
        return;
    }
    let obj: Option<LobbyObj> = {
        let g = game.borrow();
        g.peek_interior().and_then(|data| {
            data.objects
                .iter()
                .find(|o| {
                    let (txi, tyi) = (tx as i32, ty as i32);
                    txi >= o.x && txi < o.x + o.w && tyi >= o.y && tyi < o.y + o.h
                })
                .cloned()
        })
    };
    let Some(obj) = obj else { return };
    if is_seat_item(obj.sprite) {
        // 座る/立つ（sitTile の切替は次バッチの着座状態に委ね、SE と移動だけ行う）。
        let mut g = game.borrow_mut();
        g.x = obj.x as f64 + obj.w as f64 / 2.0;
        g.y = obj.y as f64 + obj.h as f64 / 2.0;
        drop(g);
        se("poof");
        return;
    }
    if is_container_item(obj.sprite) {
        open_container_at(game, obj.x as i64, obj.y as i64, obj.sprite, &space);
    }
}

/// インスタンス（遺跡/ダンジョン/洞窟）のタップ。
fn handle_instance_tap(game: &Rc<RefCell<Game>>, tx: i64, ty: i64, kind: &str) {
    enum InstTap {
        Chest {
            action: &'static str,
            idx: Option<i32>,
            vein: Option<(String, &'static str)>,
        },
        Door {
            idx: i32,
        },
        Deny(&'static str),
        None,
    }
    let decision = {
        let g = game.borrow();
        let dist = ((tx as f64 + 0.5) - g.x).hypot((ty as f64 + 0.5) - g.y);
        let layer = parse_instance_space(&g.space).map(|i| i.layer).unwrap_or(0);
        match kind {
            "dungeon" => {
                let dg = g.dungeon.as_ref();
                match dg {
                    None => InstTap::None,
                    Some(dg) => {
                        if let Some(chest) = dg
                            .chests
                            .iter()
                            .find(|c| c.x == tx as i32 && c.y == ty as i32)
                        {
                            let key = format!("{}:{}", layer, chest.idx);
                            if g.instance_state.dungeon_chests.contains(&key) {
                                InstTap::Deny("もう無い")
                            } else if dist > 2.0 {
                                InstTap::Deny("遠すぎる")
                            } else {
                                InstTap::Chest {
                                    action: "open_chest",
                                    idx: Some(chest.idx),
                                    vein: None,
                                }
                            }
                        } else if let Some(door) = dg
                            .doors
                            .iter()
                            .find(|d| d.1 == tx as i32 && d.2 == ty as i32)
                        {
                            let key = format!("{}:{}", layer, door.0);
                            if g.instance_state.dungeon_doors.get(&key) == Some(&true) {
                                InstTap::None
                            } else if dist > 2.0 {
                                InstTap::Deny("遠すぎる")
                            } else {
                                InstTap::Door { idx: door.0 }
                            }
                        } else {
                            InstTap::None
                        }
                    }
                }
            }
            "ruins" => {
                let ru = g.ruins.as_ref();
                match ru {
                    None => InstTap::None,
                    Some(ru) => {
                        if let Some(chest) = ru
                            .chests
                            .iter()
                            .find(|c| c.x == tx as i32 && c.y == ty as i32)
                        {
                            let key = chest.idx.to_string();
                            if g.instance_state.ruins_chests.get(&key) == Some(&true) {
                                InstTap::Deny("もう無い")
                            } else if dist > 2.0 {
                                InstTap::Deny("遠すぎる")
                            } else {
                                InstTap::Chest {
                                    action: "open_chest",
                                    idx: Some(chest.idx),
                                    vein: None,
                                }
                            }
                        } else if let Some(door) = ru
                            .doors
                            .iter()
                            .find(|d| d.1 == tx as i32 && d.2 == ty as i32)
                        {
                            let key = door.0.to_string();
                            if g.instance_state.ruins_doors.get(&key) == Some(&true) {
                                InstTap::None
                            } else if dist > 2.0 {
                                InstTap::Deny("遠すぎる")
                            } else {
                                InstTap::Door { idx: door.0 }
                            }
                        } else {
                            InstTap::None
                        }
                    }
                }
            }
            "cave" => {
                let cv = g.cave.as_ref();
                match cv {
                    None => InstTap::None,
                    Some(cv) => {
                        if let Some(vein) = cv
                            .veins
                            .iter()
                            .find(|v| v.x == tx as i32 && v.y == ty as i32)
                        {
                            let depleted_until = g
                                .instance_state
                                .cave_veins
                                .get(&vein.key)
                                .copied()
                                .unwrap_or(0.0);
                            if js_sys::Date::now() < depleted_until {
                                InstTap::Deny("枯渇している")
                            } else if dist > 2.0 {
                                InstTap::Deny("遠すぎる")
                            } else {
                                InstTap::Chest {
                                    action: "mine",
                                    idx: None,
                                    vein: Some((vein.key.clone(), vein.object_id)),
                                }
                            }
                        } else if let Some((cx, cy)) = cv.chest {
                            if cx == tx as i32 && cy == ty as i32 {
                                if dist > 2.0 {
                                    InstTap::Deny("遠すぎる")
                                } else {
                                    InstTap::Chest {
                                        action: "open_chest",
                                        idx: None,
                                        vein: None,
                                    }
                                }
                            } else {
                                InstTap::None
                            }
                        } else {
                            InstTap::None
                        }
                    }
                }
            }
            _ => InstTap::None,
        }
    };
    let mut g = game.borrow_mut();
    match decision {
        InstTap::Deny(msg) => {
            g.set_tile_msg(msg, true);
            deny_at_tile(&mut g, tx, ty);
        }
        InstTap::Chest { action, idx, vein } => {
            let mut extra = vec![("fxX", json!(tx)), ("fxY", json!(ty))];
            if let Some(i) = idx {
                extra.insert(0, ("chestIdx", json!(i)));
            }
            if let Some((key, obj)) = vein {
                extra.insert(0, ("veinKey", json!(key)));
                extra.push(("fxObjectId", json!(obj)));
            }
            g.action = Some(Action::PostInstance { action, extra });
        }
        InstTap::Door { idx } => {
            g.action = Some(Action::PostInstance {
                action: "open_door",
                extra: vec![
                    ("doorIdx", json!(idx)),
                    ("fxX", json!(tx)),
                    ("fxY", json!(ty)),
                ],
            });
        }
        InstTap::None => {}
    }
}

/// ワールドのタイル行為（handleTileTap）。
fn handle_tile_tap(game: &Rc<RefCell<Game>>, tx: i64, ty: i64) {
    let now = js_sys::Date::now();
    let (profile, sel_item, tool, px, py) = {
        let g = game.borrow();
        let sel = selected_item_id(&g);
        (
            g.player_profile.clone(),
            sel.clone(),
            sel.as_deref()
                .and_then(|id| item_by_id(id))
                .and_then(|d| d.tool),
            g.x.floor() as i64,
            g.y.floor() as i64,
        )
    };
    let Some(_profile) = profile else { return };
    let sel_def = sel_item.as_deref().and_then(|id| item_by_id(id));
    let wants_place = sel_def
        .map(|d| {
            d.category == crate::wb_items::ItemCategory::Block
                || d.facility.is_some()
                || d.places_block.is_some()
        })
        .unwrap_or(false);
    if (tx - px).abs().max((ty - py).abs()) > 1 {
        if wants_place {
            let mut g = game.borrow_mut();
            g.set_tile_msg("遠すぎる", true);
            deny_at_tile(&mut g, tx, ty);
        }
        return;
    }
    // 1. 釣り（最優先）。
    if fishing_spot_at(MAP_SEED, tx, ty) {
        let mut g = game.borrow_mut();
        if let Some((fx, fy, bite_at)) = g.fishing {
            if fx == tx && fy == ty {
                if now >= bite_at && now <= bite_at + 1100.0 {
                    g.fishing = None;
                    drop(g);
                    post_catch(game, tx, ty);
                } else {
                    g.fishing = None;
                    g.set_tile_msg("逃げられた", true);
                    drop(g);
                    se("splash");
                }
                return;
            }
        }
        let has_rod = g
            .player_profile
            .as_ref()
            .map(|p| count_item(p, "fishing_rod") > 0)
            .unwrap_or(false);
        if !has_rod {
            let label = tile_err("tool_required");
            g.set_tile_msg(label, true);
            deny_at_tile(&mut g, tx, ty);
            return;
        }
        let ready = fishing_ready(g.fish_caught.get(&format!("{tx},{ty}")).copied(), now);
        if !ready {
            g.set_tile_msg("魚がいない", true);
            deny_at_tile(&mut g, tx, ty);
            return;
        }
        g.fishing = Some((tx, ty, now + 1200.0 + js_sys::Math::random() * 2500.0));
        drop(g);
        se("splash");
        return;
    }
    // 2. 地表オブジェクト。
    if let Some(placed) = surface_object_at(MAP_SEED, tx, ty) {
        if placed.object_id != "fishing_spot" {
            let (harvested_at, has_block) = {
                let g = game.borrow();
                (
                    g.surface_states.get(&format!("{tx},{ty}")).copied(),
                    g.overrides
                        .get(&tile_key(tx, ty))
                        .map(|o| o.block.is_some())
                        .unwrap_or(false),
                )
            };
            let def = special_object_by_id(placed.object_id);
            let respawned = def
                .map(|d| object_respawned(d, harvested_at, now))
                .unwrap_or(true);
            if respawned {
                // 道具チェック。
                if let Some(d) = def {
                    if let Some(tool_name) = d.tool {
                        let has_tool = game
                            .borrow()
                            .player_profile
                            .as_ref()
                            .map(|p| {
                                p.items.keys().any(|id| {
                                    item_by_id(id)
                                        .and_then(|def2| def2.tool)
                                        .map(|t| {
                                            format!("{t:?}").to_lowercase().contains(tool_name)
                                        })
                                        .unwrap_or(false)
                                }) || p.hotbar.iter().flatten().any(|s| {
                                    item_by_id(&s.id)
                                        .and_then(|def2| def2.tool)
                                        .map(|t| {
                                            format!("{t:?}").to_lowercase().contains(tool_name)
                                        })
                                        .unwrap_or(false)
                                })
                            })
                            .unwrap_or(false);
                        if !has_tool {
                            let mut g = game.borrow_mut();
                            let label = tile_err("tool_required");
                            g.set_tile_msg(label, true);
                            deny_at_tile(&mut g, tx, ty);
                            return;
                        }
                    }
                }
                {
                    let mut g = game.borrow_mut();
                    let sel = selected_item_id(&g);
                    g.swing = Some((now, sel, g.face, false));
                }
                se("swing");
                post_surface_object(game, tx, ty, placed.object_id);
                return;
            } else if !has_block {
                let mut g = game.borrow_mut();
                let label = tile_err("depleted");
                g.set_tile_msg(label, true);
                deny_at_tile(&mut g, tx, ty);
                return;
            }
        }
    }
    // 3. タイルビュー。
    let view: TileView = {
        let g = game.borrow();
        tile_view(&g.overrides, tx, ty, now, Some(&g.self_id))
    };
    // 4. ブロック種別分岐。
    if let Some(block) = &view.block {
        let item_id = block.item_id.clone();
        if is_container_item(&item_id) {
            open_container_at(game, tx, ty, &item_id, "world");
            return;
        }
        if is_machine_item(&item_id) {
            if block.mine {
                let mut g = game.borrow_mut();
                g.panels.machine = Some(MachineState {
                    x: tx,
                    y: ty,
                    machine: None,
                    sel_buffer: None,
                    msg: None,
                    busy: false,
                });
                panel_open(&mut g, "machine");
            } else {
                let mut g = game.borrow_mut();
                let label = tile_err("not_owner");
                g.set_tile_msg(label, false);
            }
            return;
        }
        if is_stall_item(&item_id) {
            let mut g = game.borrow_mut();
            g.panels.stall = Some(StallState {
                x: tx,
                y: ty,
                info: StallLoad::Loading,
                mine: block.mine,
                sel_item: None,
                msg: None,
            });
            panel_open(&mut g, "stall");
            drop(g);
            fetch_stall(game, tx, ty);
            return;
        }
        if is_sign_item(&item_id) {
            if block.mine {
                let mut g = game.borrow_mut();
                g.panels.sign = Some((tx, ty));
                panel_open(&mut g, "sign");
            }
            return;
        }
        if is_shelf_item(&item_id) {
            if !block.mine {
                let mut g = game.borrow_mut();
                let label = tile_err("not_owner");
                g.set_tile_msg(label, true);
                deny_at_tile(&mut g, tx, ty);
                return;
            }
            if block.display.is_some() {
                post_tile_action(game, "clear_display", tx, ty, None, None, None, None);
            } else if let Some(sel) = &sel_item {
                let is_tool = item_by_id(sel).and_then(|d| d.tool).is_some();
                if !is_tool {
                    post_tile_action(
                        game,
                        "set_display",
                        tx,
                        ty,
                        None,
                        Some(sel.clone()),
                        None,
                        None,
                    );
                } else {
                    let mut g = game.borrow_mut();
                    g.set_tile_msg("かばんの品を選んでタップ", false);
                }
            } else {
                let mut g = game.borrow_mut();
                g.set_tile_msg("かばんの品を選んでタップ", false);
            }
            return;
        }
        if is_well_item(&item_id) {
            let has_bucket = game
                .borrow()
                .player_profile
                .as_ref()
                .map(|p| count_item(p, "bucket") > 0)
                .unwrap_or(false);
            if has_bucket {
                post_tile_action(game, "draw_water", tx, ty, None, None, None, None);
            } else {
                let mut g = game.borrow_mut();
                g.set_tile_msg("バケツが必要", true);
            }
            return;
        }
        if item_id == "piano" {
            let scale = [0, 2, 4, 7, 9, 12, 9, 7, 4, 2];
            let step = {
                let mut g = game.borrow_mut();
                let key = tile_key(tx, ty);
                let s = g.piano_steps.get(&key).copied().unwrap_or(0);
                g.piano_steps.insert(key, s + 1);
                s
            };
            let semi = scale[step % scale.len()];
            if let Some(name) = WbSeName::from_str("note") {
                play_wb_se(
                    name,
                    WbSeOptions {
                        pitch: Some(2f64.powf(semi as f64 / 12.0)),
                        ..Default::default()
                    },
                );
            }
            return;
        }
        if is_seat_item(&item_id) {
            let mut g = game.borrow_mut();
            g.x = tx as f64 + 0.5;
            g.y = ty as f64 + 0.5;
            drop(g);
            se("poof");
            return;
        }
        if is_flower_pot_item(&item_id) && block.mine {
            let has_deco = game
                .borrow()
                .overrides
                .get(&tile_key(tx, ty))
                .and_then(|o| o.deco.clone())
                .is_some();
            if has_deco {
                post_tile_action(game, "remove_flower", tx, ty, None, None, None, None);
                return;
            }
            let sel_is_flower = sel_item.as_deref() == Some("flower");
            if sel_is_flower {
                post_tile_action(
                    game,
                    "plant_flower",
                    tx,
                    ty,
                    None,
                    sel_item.clone(),
                    None,
                    None,
                );
                return;
            }
        }
    }
    // 5. 文脈アクション。
    let seed_id = sel_item
        .as_deref()
        .and_then(|id| CROPS.iter().find(|c| c.seed_id == id).map(|c| c.seed_id));
    let act = action_for_tile(&view, tool, seed_id, sel_item.as_deref());
    match act {
        Some(crate::wb_tiles::TileContextAction::PlantPicker) => {
            let mut g = game.borrow_mut();
            g.panels.seed_picker = Some((tx, ty));
            panel_open(&mut g, "seed");
        }
        Some(crate::wb_tiles::TileContextAction::Act {
            action,
            seed_id: a_seed,
            item_id: a_item,
        }) => {
            {
                let mut g = game.borrow_mut();
                let sel = selected_item_id(&g);
                g.swing = Some((now, sel, g.face, false));
            }
            se("swing");
            post_tile_action(game, action, tx, ty, a_seed, a_item, None, None);
        }
        None => {
            // 自分のブロックを素手でタップ → 要塞化パネル。
            if let Some(block) = &view.block {
                if block.mine && sel_item.is_none() {
                    let mut g = game.borrow_mut();
                    g.panels.fortify = Some(FortifyState {
                        x: tx,
                        y: ty,
                        item_id: block.item_id.clone(),
                        fort: block.fort,
                        gate_access: block.gate_access.clone(),
                    });
                    panel_open(&mut g, "fortify");
                    return;
                }
            }
            if sel_item.is_some() && tool != Some(crate::wb_items::ToolKind::Sword) {
                let mut g = game.borrow_mut();
                let label = tile_err("tile_blocked");
                g.set_tile_msg(label, true);
                deny_at_tile(&mut g, tx, ty);
            }
        }
    }
}

// ---------------------------------------------------------------------------
// バッチCI の HUD 同期（トースト・ゲージ・バナー・カード・望遠鏡）
// ---------------------------------------------------------------------------

/// 取引の開始（プレイヤーカードから）。
fn start_trade_with(game: &Rc<RefCell<Game>>, target_id: &str) {
    panel_post(
        game,
        "/api/worldbox/trade",
        json!({ "action": "invite", "targetId": target_id }),
        |g, status, data| {
            if status == 200 {
                apply_trade_view(g, data);
                if g.trade_view.is_some() {
                    panel_open(g, "trade");
                }
            } else {
                let err = jstr(data, "error");
                let msg = match err.as_str() {
                    "target_not_near" => "相手が近くにいない",
                    "target_busy" => "相手は取り込み中",
                    "already_trading" => "すでに取引中",
                    _ => "取引できない",
                };
                g.set_tile_msg(msg, true);
            }
        },
    );
}

fn sync_ci_hud(root: &web_sys::Element, game: &Rc<RefCell<Game>>, now: f64) {
    let g = game.borrow();
    // 発見トースト。
    if let Some(el) = query(root, "[data-wb-discovery-toast]") {
        match &g.disc_toast {
            Some((text, until)) if now < *until && is_lobby_space(&g.space) => {
                el.set_text_content(Some(text));
                set_display(&el, "block");
            }
            _ => set_display(&el, "none"),
        }
    }
    // スキルゲージ。
    if let Some(el) = query(root, "[data-wb-skill-gauge]") {
        let gauge = skill_gauge_state(&g, now);
        match gauge {
            Some((symbol, pct)) => {
                let key = format!("{symbol}:{:.2}", pct);
                if el.get_attribute("data-wb-gauge-key").as_deref() != Some(&key) {
                    el.set_attribute("data-wb-gauge-key", &key).ok();
                    let deg = pct * 360.0;
                    let glow = if pct >= 1.0 {
                        "box-shadow:0 0 12px rgba(255,210,62,0.8);"
                    } else {
                        ""
                    };
                    let html_el: &HtmlElement = el.dyn_ref::<HtmlElement>().unwrap();
                    html_el.set_attribute(
                        "style",
                        &format!(
                            "display:flex;align-items:center;justify-content:center;position:absolute;left:calc(10px + env(safe-area-inset-left, 0px));top:calc(168px + env(safe-area-inset-top, 0px));width:54px;height:54px;border-radius:50%;z-index:4;pointer-events:none;background:conic-gradient(#ffd23e {deg}deg, rgba(255,255,255,0.15) {deg}deg);{glow}"
                        ),
                    ).ok();
                    el.set_inner_html(&format!(
                        "<span style=\"width:42px;height:42px;border-radius:50%;background:rgba(10,12,20,0.9);display:flex;align-items:center;justify-content:center;font-size:20px\">{symbol}</span>"
                    ));
                } else {
                    set_display(&el, "flex");
                }
            }
            None => set_display(&el, "none"),
        }
    }
    // 取引バナー。
    if let Some(el) = query(root, "[data-wb-trade-banner]") {
        let show = g.panels.active != Some("trade");
        match (&g.trade_view, show) {
            (Some(trade), true) => {
                let state = jstr(trade, "state");
                if state == "pending" || state == "open" {
                    let (partner_name, is_invitee) = trade_partner(trade, &g.self_id);
                    if let Some(text_el) = query(&el, "[data-wb-trade-banner-text]") {
                        text_el.set_text_content(Some(&if state == "pending" && is_invitee {
                            format!("{partner_name} から取引")
                        } else {
                            format!("取引中: {partner_name}")
                        }));
                    }
                    if let Some(decline) = query(&el, "[data-wb-trade-decline]") {
                        set_display(
                            &decline,
                            if state == "pending" && is_invitee {
                                "block"
                            } else {
                                "none"
                            },
                        );
                    }
                    let top = if g.party.invite.is_some() { 114 } else { 64 };
                    let html_el: &HtmlElement = el.dyn_ref::<HtmlElement>().unwrap();
                    html_el
                        .set_attribute(
                            "style",
                            &format!(
                                "display:flex;position:absolute;top:calc({top}px + env(safe-area-inset-top, 0px));left:50%;transform:translateX(-50%);align-items:center;gap:8px;padding:6px 10px;border-radius:10px;background:rgba(10,12,24,0.88);color:#fff;font-size:13px;z-index:5;white-space:nowrap"
                            ),
                        )
                        .ok();
                } else {
                    set_display(&el, "none");
                }
            }
            _ => set_display(&el, "none"),
        }
    }
    // プレイヤーカード。
    if let Some(el) = query(root, "[data-wb-player-card]") {
        let card = g
            .player_card
            .as_ref()
            .filter(|(_, until)| now < *until)
            .and_then(|(id, _)| g.others.get(id).map(|t| (id.clone(), t.entry.clone())));
        match card {
            Some((_, entry)) => {
                if let Some(info) = query(&el, "[data-wb-player-card-info]") {
                    let (symbol, role_name) = entry
                        .role
                        .as_deref()
                        .and_then(|r| {
                            crate::wb_roles::ADVENTURE_ROLES
                                .iter()
                                .find(|d| d.id == r)
                                .map(|d| (d.symbol, d.name))
                        })
                        .unwrap_or(("🧑", "放浪者"));
                    let rank = entry.rank.unwrap_or(0);
                    let dots = "●".repeat(rank.max(0) as usize);
                    let title = entry
                        .title
                        .as_ref()
                        .map(|t| format!("[{t}] "))
                        .unwrap_or_default();
                    info.set_inner_html(&format!(
                        "<span style=\"color:#ffd75e\">{symbol}</span> {title}{} <span style=\"color:#f2c53c;font-size:9px\">{dots}</span> <span style=\"opacity:0.8\">{role_name}</span>",
                        esc(&entry.name),
                    ));
                }
                if let Some(invite) = query(&el, "[data-wb-player-invite]") {
                    let can_invite = g.party.is_leader && g.party.party.is_some();
                    set_display(&invite, if can_invite { "block" } else { "none" });
                }
                set_display(&el, "flex");
            }
            None => set_display(&el, "none"),
        }
    }
    // パーティカード（ダンジョン入口）。
    if let Some(el) = query(root, "[data-wb-party-card]") {
        let entrance = nearest_dungeon_entrance(&g);
        let show = g.space == "world" && (entrance.is_some() || g.party.party.is_some());
        if show {
            if let Some(members_el) = query(&el, "[data-wb-party-card-members]") {
                let html = match &g.party.party {
                    Some(party) => party
                        .members
                        .iter()
                        .map(|m| {
                            let (symbol, _) = crate::wb_roles::ADVENTURE_ROLES
                                .iter()
                                .find(|d| d.id == m.role)
                                .map(|d| (d.symbol, d.name))
                                .unwrap_or(("🧑", "放浪者"));
                            format!(
                                "<div>{symbol} {} <span style=\"color:#f2c53c;font-size:9px\">{}</span></div>",
                                esc(&m.name),
                                "●".repeat(m.rank.max(0) as usize),
                            )
                        })
                        .collect::<Vec<_>>()
                        .join(""),
                    None => "<div style=\"opacity:0.8\">パーティ未編成</div>".to_string(),
                };
                members_el.set_inner_html(&html);
            }
            let has_party = g.party.party.is_some();
            if let Some(btn) = query(&el, "[data-wb-party-enter]") {
                set_display(
                    &btn,
                    if has_party && entrance.is_some() {
                        "block"
                    } else {
                        "none"
                    },
                );
            }
            if let Some(btn) = query(&el, "[data-wb-party-leave]") {
                set_display(&btn, if has_party { "block" } else { "none" });
                btn.set_text_content(Some(if g.party.is_leader {
                    "解散"
                } else {
                    "離脱"
                }));
            }
            if let Some(btn) = query(&el, "[data-wb-party-create]") {
                set_display(&btn, if !has_party { "block" } else { "none" });
            }
            set_display(&el, "flex");
        } else {
            set_display(&el, "none");
        }
    }
    // ダンジョン内メンバー列。
    if let Some(el) = query(root, "[data-wb-party-members]") {
        if g.space.starts_with("dungeon") {
            if let Some(party) = &g.party.party {
                let html = party
                    .members
                    .iter()
                    .map(|m| {
                        crate::wb_roles::ADVENTURE_ROLES
                            .iter()
                            .find(|d| d.id == m.role)
                            .map(|d| d.symbol)
                            .unwrap_or("🧑")
                    })
                    .collect::<Vec<_>>()
                    .join(" ");
                el.set_text_content(Some(&html));
                set_display(&el, "flex");
            } else {
                set_display(&el, "none");
            }
        } else {
            set_display(&el, "none");
        }
    }
    // 望遠鏡。
    if let Some(el) = query(root, "[data-wb-telescope-vignette]") {
        set_display(&el, if g.telescope { "block" } else { "none" });
    }
    if let Some(el) = query(root, "[data-wb-telescope-bar]") {
        set_display(&el, if g.telescope { "flex" } else { "none" });
    }
}

/// スキルゲージの状態（symbol と充填率 0..1）。
fn skill_gauge_state(g: &Game, now: f64) -> Option<(String, f64)> {
    let profile = g.player_profile.as_ref()?;
    let role = profile.role.as_str();
    if role == "free" {
        return None;
    }
    let skill = if role == "teleporter" {
        ROLE_SKILLS.iter().find(|s| s.id == "porter")
    } else if role == "guard" {
        ROLE_SKILLS
            .iter()
            .find(|s| s.id == "taunt")
            .or_else(|| active_skill_for(profile))
    } else {
        active_skill_for(profile)
    }?;
    let left = skill_cooldown_left(profile, skill.id, now);
    let pct = if skill.cooldown_ms <= 0.0 {
        1.0
    } else {
        (1.0 - left / skill.cooldown_ms).clamp(0.0, 1.0)
    };
    let symbol = crate::wb_roles::ADVENTURE_ROLES
        .iter()
        .find(|r| r.id == role)
        .map(|r| r.symbol.to_string())
        .unwrap_or_else(|| "✦".to_string());
    Some((symbol, pct))
}

/// 取引相手の名前と自分が招待された側か。
fn trade_partner(trade: &Value, self_id: &str) -> (String, bool) {
    let a = trade.get("a");
    let b = trade.get("b");
    let a_id = a.map(|s| jstr(s, "id")).unwrap_or_default();
    if a_id == self_id {
        (b.map(|s| jstr(s, "name")).unwrap_or_default(), false)
    } else {
        (a.map(|s| jstr(s, "name")).unwrap_or_default(), true)
    }
}

/// 最も近いダンジョン入口（4 タイル以内）。
fn nearest_dungeon_entrance(g: &Game) -> Option<(i64, i64)> {
    if g.space != "world" {
        return None;
    }
    let (px, py) = (g.x.floor() as i64, g.y.floor() as i64);
    let (cx, cy) = (px.div_euclid(32), py.div_euclid(32));
    for dcy in -1..=1 {
        for dcx in -1..=1 {
            for s in structures_for_chunk(MAP_SEED, cx + dcx, cy + dcy) {
                if s.structure_id == "dungeon_entrance"
                    && (s.x - px).abs() <= 4
                    && (s.y - py).abs() <= 4
                {
                    return Some((s.x, s.y));
                }
            }
        }
    }
    None
}

// ---------------------------------------------------------------------------
// バッチCI の描画レイヤー（予兆/投射物/糸/残像/スキルFX/地表オブジェクト等）
// ---------------------------------------------------------------------------

/// setLineDash の薄いラッパー（web-sys は JsValue を要求する）。
fn set_dash(ctx: &CanvasRenderingContext2d, values: &[f64]) {
    let arr = js_sys::Array::new();
    for v in values {
        arr.push(&wasm_bindgen::JsValue::from_f64(*v));
    }
    let _ = ctx.set_line_dash(&arr.into());
}

/// 地表オブジェクトの描画（world: 採取スポットを図形＋アイコンで出す）。
#[allow(clippy::too_many_arguments)]
fn draw_surface_objects(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    x0: i64,
    x1: i64,
    y0: i64,
    y1: i64,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    let now = js_sys::Date::now();
    for ty in y0..=y1 {
        for tx in x0..=x1 {
            let Some(placed) = surface_object_at(MAP_SEED, tx, ty) else {
                continue;
            };
            let Some(def) = special_object_by_id(placed.object_id) else {
                continue;
            };
            let harvested = g.surface_states.get(&format!("{tx},{ty}")).copied();
            let respawned = object_respawned(def, harvested, now);
            let cx = to_sx(tx as f64 + 0.5);
            let cy = to_sy(ty as f64 + 0.5);
            ctx.save();
            if !respawned {
                ctx.set_global_alpha(0.35);
            }
            // 土台の円＋種別色の図形（原本の簡易スプライト相当）。
            let (body, accent) = surface_object_colors(placed.object_id);
            ctx.set_fill_style_str(body);
            ctx.begin_path();
            let _ = ctx.ellipse(
                cx,
                cy + TILE * 0.18,
                TILE * 0.30,
                TILE * 0.16,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
            ctx.set_fill_style_str(accent);
            ctx.begin_path();
            let bob = if respawned {
                (now_ms * 0.004 + (tx * 7 + ty * 13) as f64).sin() * 1.5
            } else {
                0.0
            };
            let _ = ctx.arc(
                cx,
                cy - TILE * 0.08 + bob,
                TILE * 0.20,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
            ctx.set_fill_style_str("rgba(255,255,255,0.5)");
            ctx.begin_path();
            let _ = ctx.arc(
                cx - TILE * 0.07,
                cy - TILE * 0.15 + bob,
                TILE * 0.06,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
            ctx.restore();
        }
    }
}

fn surface_object_colors(id: &str) -> (&'static str, &'static str) {
    match id {
        "berry_bush" => ("#3f6d35", "#c94f6d"),
        "herb_patch" => ("#4a7d3a", "#9fd86a"),
        "mushroom_ring" => ("#5d5142", "#d96a5a"),
        "copper_vein" | "coal_vein" => ("#6a625a", "#c97b3c"),
        "rare_vein" => ("#5a5f75", "#7fd4dc"),
        "crystal_cluster" => ("#4a4470", "#b79cff"),
        "mithril_vein" => ("#3f5a66", "#bfeef2"),
        "fallen_log" => ("#6b4a2e", "#8a6844"),
        "old_well" => ("#5a5f6a", "#7fb8d9"),
        "ruins_chest" => ("#6a5636", "#e8c33c"),
        "hot_spring" => ("#3f6d7d", "#aee6f5"),
        "fishing_spot" => ("#2e5a7d", "#9fd8e8"),
        "shell_beach" => ("#c9b489", "#f2e3c8"),
        "driftwood" => ("#8a7355", "#b89a6e"),
        "wild_grain" => ("#7d7038", "#e8cf6a"),
        "fruit_tree" => ("#3f6d35", "#e8873c"),
        "bee_hive" => ("#7d6238", "#e8c33c"),
        "ancient_tablet" => ("#5f5a4e", "#cfc7a8"),
        "spirit_flower" => ("#44557d", "#d98ac9"),
        "iron_sand" => ("#4e4a44", "#9a938a"),
        _ => ("#5a5a4a", "#cfc7a8"),
    }
}

/// 地面ドロップの描画（アイコン＋個数、上下に揺れる）。
fn draw_ground_items(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    for item in &g.ground_items {
        let sx = to_sx(item.x + 0.5);
        let sy = to_sy(item.y + 0.5);
        let bob = (now_ms * 0.005 + item.x * 3.0 + item.y).sin() * 2.0;
        ctx.set_fill_style_str("rgba(20,16,8,0.35)");
        ctx.begin_path();
        let _ = ctx.ellipse(
            sx,
            sy + TILE * 0.22,
            TILE * 0.20,
            TILE * 0.08,
            0.0,
            0.0,
            std::f64::consts::TAU,
        );
        ctx.fill();
        if let Some(img) = g.item_imgs.get(&item.item_id) {
            if tex_ready(img) {
                let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                    img,
                    sx - 13.0,
                    sy - 16.0 + bob,
                    26.0,
                    26.0,
                );
            }
        } else if let Some(def) = item_by_id(&item.item_id) {
            ctx.set_font("11px sans-serif");
            ctx.set_fill_style_str("#fff");
            ctx.set_text_align("center");
            let _ = ctx.fill_text(def.name, sx, sy + bob);
        }
        if item.count > 1 {
            ctx.set_font("700 10px sans-serif");
            ctx.set_fill_style_str("#ffe8a3");
            ctx.set_text_align("right");
            let _ = ctx.fill_text(&format!("×{}", item.count), sx + 14.0, sy + 12.0 + bob);
        }
    }
}

/// モブの予兆・投射物・蜘蛛の糸（地面レイヤー）。
fn draw_mob_fx_layers(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    // 蜘蛛の糸。
    for (wx, wy, until) in &g.webs {
        let remain = ((until - now_ms) / 2600.0).clamp(0.0, 1.0);
        draw_mob_web(
            ctx,
            to_sx(*wx as f64 + 0.5),
            to_sy(*wy as f64 + 0.5),
            remain,
        );
    }
    // 予兆。
    for t in &g.telegraphs {
        if now_ms > t.until {
            continue;
        }
        draw_mob_telegraph(ctx, t, to_sx, to_sy, now_ms);
    }
    // 投射物。
    for p in &g.projectiles {
        if now_ms > p.until {
            continue;
        }
        draw_mob_projectile(ctx, p, to_sx, to_sy, now_ms);
    }
}

/// drawMobWebEnhanced。
fn draw_mob_web(ctx: &CanvasRenderingContext2d, cx: f64, cy: f64, remain_ratio: f64) {
    let alpha = (remain_ratio * 1.4).min(0.65);
    ctx.save();
    ctx.set_global_alpha(alpha);
    ctx.set_stroke_style_str("#e8f2ff");
    ctx.set_line_width(1.2);
    for i in 0..8 {
        let a = i as f64 * std::f64::consts::TAU / 8.0;
        ctx.begin_path();
        ctx.move_to(cx, cy);
        ctx.line_to(cx + a.cos() * TILE * 0.5, cy + a.sin() * TILE * 0.5);
        ctx.stroke();
    }
    for r in [0.22, 0.38] {
        ctx.begin_path();
        let _ = ctx.ellipse(
            cx,
            cy,
            TILE * r,
            TILE * r * 0.8,
            0.0,
            0.0,
            std::f64::consts::TAU,
        );
        ctx.stroke();
    }
    ctx.restore();
}

/// drawMobTelegraphEnhanced。
fn draw_mob_telegraph(
    ctx: &CanvasRenderingContext2d,
    t: &MobTelegraph,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    let Some(pd) = pattern_def(t.pattern) else {
        return;
    };
    let frac = ((now_ms - t.from) / (t.until - t.from).max(1.0)).clamp(0.0, 1.0);
    let (fill, stroke, _) = telegraph_tint_for(t.pattern);
    let pulse = 0.05 * (now_ms * 0.032).sin();
    let tremble = telegraph_tremble(frac, now_ms);
    let (ccx, ccy) = match pd.kind {
        PatternKind::Dash | PatternKind::Teleport | PatternKind::Projectile => (t.tx, t.ty),
        _ => (t.x, t.y),
    };
    let shape = pd.telegraph;
    ctx.save();
    match shape {
        crate::wb_mobs::TelegraphShape::Circle | crate::wb_mobs::TelegraphShape::Ring => {
            let cx = to_sx(ccx) + tremble * TILE;
            let cy = to_sy(ccy);
            let r = pd.radius * TILE * (t.size.max(1.0) * 0.5 + 0.5);
            ctx.set_fill_style_str(&format!("rgba({fill},{:.3})", 0.10 + frac * 0.16 + pulse));
            ctx.begin_path();
            let _ = ctx.ellipse(cx, cy, r, r * 0.82, 0.0, 0.0, std::f64::consts::TAU);
            ctx.fill();
            if shape == crate::wb_mobs::TelegraphShape::Ring {
                ctx.set_fill_style_str(&format!("rgba({fill},{:.3})", 0.16 + frac * 0.2));
                ctx.begin_path();
                let _ = ctx.ellipse(
                    cx,
                    cy,
                    r * 0.55,
                    r * 0.55 * 0.82,
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.fill();
            }
            // 内側チャージ。
            ctx.set_fill_style_str(&format!("rgba({fill},{:.3})", 0.25 + frac * 0.3));
            ctx.begin_path();
            let _ = ctx.ellipse(
                cx,
                cy,
                r * frac,
                r * frac * 0.82,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.fill();
            ctx.set_stroke_style_str(&format!("rgba({stroke},0.9)"));
            ctx.set_line_width(2.0);
            ctx.begin_path();
            let _ = ctx.ellipse(cx, cy, r, r * 0.82, 0.0, 0.0, std::f64::consts::TAU);
            ctx.stroke();
        }
        crate::wb_mobs::TelegraphShape::Line => {
            let len = pd.radius * TILE;
            let ang = t.dir_y.atan2(t.dir_x);
            let cx = to_sx(t.x);
            let cy = to_sy(t.y);
            let _ = ctx.translate(cx, cy);
            let _ = ctx.rotate(ang);
            ctx.set_fill_style_str(&format!("rgba({fill},{:.3})", 0.12 + frac * 0.18 + pulse));
            ctx.fill_rect(0.0, -TILE * 0.4, len, TILE * 0.8);
            ctx.set_fill_style_str(&format!("rgba({fill},{:.3})", 0.3 + frac * 0.3));
            ctx.fill_rect(0.0, -TILE * 0.4, len * frac, TILE * 0.8);
            ctx.set_stroke_style_str(&format!("rgba({stroke},0.9)"));
            ctx.set_line_width(2.0);
            ctx.stroke_rect(0.0, -TILE * 0.4, len, TILE * 0.8);
        }
        crate::wb_mobs::TelegraphShape::Cone => {
            let ang = t.dir_y.atan2(t.dir_x);
            let cx = to_sx(t.x) + tremble * TILE;
            let cy = to_sy(t.y);
            let r = pd.radius * TILE;
            ctx.set_fill_style_str(&format!("rgba({fill},{:.3})", 0.12 + frac * 0.18 + pulse));
            ctx.begin_path();
            ctx.move_to(cx, cy);
            let _ = ctx.arc(cx, cy, r, ang - 0.5, ang + 0.5);
            ctx.close_path();
            ctx.fill();
            ctx.set_fill_style_str(&format!("rgba({fill},{:.3})", 0.28 + frac * 0.3));
            ctx.begin_path();
            ctx.move_to(cx, cy);
            let _ = ctx.arc(cx, cy, r * frac, ang - 0.5, ang + 0.5);
            ctx.close_path();
            ctx.fill();
            ctx.set_stroke_style_str(&format!("rgba({stroke},0.9)"));
            ctx.set_line_width(2.0);
            ctx.begin_path();
            ctx.move_to(cx, cy);
            let _ = ctx.arc(cx, cy, r, ang - 0.5, ang + 0.5);
            ctx.close_path();
            ctx.stroke();
        }
        crate::wb_mobs::TelegraphShape::None => {}
    }
    ctx.restore();
}

/// drawMobProjectileEnhanced。
fn draw_mob_projectile(
    ctx: &CanvasRenderingContext2d,
    p: &MobProjectile,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    let f = ((now_ms - p.from) / (p.until - p.from).max(1.0)).clamp(0.0, 1.0);
    let wx = p.x + (p.tx - p.x) * f;
    let wy = p.y + (p.ty - p.y) * f;
    let arc_h = match p.pattern {
        "rock_throw" => (f * std::f64::consts::PI).sin() * TILE * 1.25,
        "bone_throw" => (f * std::f64::consts::PI).sin() * TILE * 0.35,
        _ => 0.0,
    };
    let sx = to_sx(wx);
    let sy = to_sy(wy);
    // 地面の影。
    ctx.set_fill_style_str("rgba(10,10,14,0.3)");
    ctx.begin_path();
    let _ = ctx.ellipse(sx, sy + 4.0, 7.0, 3.5, 0.0, 0.0, std::f64::consts::TAU);
    ctx.fill();
    let py = sy - arc_h;
    ctx.save();
    let _ = ctx.translate(sx, py);
    match p.pattern {
        "bone_throw" => {
            let _ = ctx.rotate(f * 9.0);
            ctx.set_fill_style_str("#efe9da");
            ctx.fill_rect(-8.0, -2.5, 16.0, 5.0);
            ctx.begin_path();
            let _ = ctx.arc(-8.0, -2.0, 3.2, 0.0, std::f64::consts::TAU);
            let _ = ctx.arc(-8.0, 2.0, 3.2, 0.0, std::f64::consts::TAU);
            let _ = ctx.arc(8.0, -2.0, 3.2, 0.0, std::f64::consts::TAU);
            let _ = ctx.arc(8.0, 2.0, 3.2, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }
        "rock_throw" => {
            let _ = ctx.rotate(f * 5.0);
            ctx.set_fill_style_str("#8d8578");
            ctx.begin_path();
            for i in 0..6 {
                let a = i as f64 * std::f64::consts::TAU / 6.0;
                let r = 7.5 + if i % 2 == 0 { 1.5 } else { -1.0 };
                let (vx, vy) = (a.cos() * r, a.sin() * r);
                if i == 0 {
                    ctx.move_to(vx, vy);
                } else {
                    ctx.line_to(vx, vy);
                }
            }
            ctx.close_path();
            ctx.fill();
            ctx.set_fill_style_str("rgba(255,255,255,0.4)");
            ctx.begin_path();
            let _ = ctx.arc(-2.5, -2.5, 2.4, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }
        "web_shot" => {
            ctx.set_fill_style_str("#f2f7ff");
            ctx.begin_path();
            let _ = ctx.arc(0.0, 0.0, 6.0, 0.0, std::f64::consts::TAU);
            ctx.fill();
            ctx.set_stroke_style_str("rgba(230,240,255,0.8)");
            ctx.set_line_width(1.0);
            for i in 0..4 {
                let a = i as f64 * std::f64::consts::PI / 2.0 + 0.4;
                ctx.begin_path();
                ctx.move_to(0.0, 0.0);
                ctx.line_to(a.cos() * 10.0, a.sin() * 10.0);
                ctx.stroke();
            }
        }
        _ => {
            ctx.set_fill_style_str(p.color);
            ctx.begin_path();
            let _ = ctx.arc(0.0, 0.0, 6.0, 0.0, std::f64::consts::TAU);
            ctx.fill();
            ctx.set_fill_style_str("rgba(255,255,255,0.55)");
            ctx.begin_path();
            let _ = ctx.arc(-2.0, -2.0, 2.2, 0.0, std::f64::consts::TAU);
            ctx.fill();
        }
    }
    ctx.restore();
}

/// 残像（drawAfterimages）。エンティティの背面に描く。
fn draw_afterimages(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    for a in &g.afterimages {
        let alpha = afterimage_alpha(a, now_ms);
        if alpha <= 0.01 {
            continue;
        }
        let sx = to_sx(a.x);
        let sy = to_sy(a.y);
        ctx.save();
        ctx.set_global_alpha(alpha);
        if a.kind == "player_dash" {
            // 自分のアバターを薄く残す。
            let w = TILE * a.size_tiles;
            let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                &g.avatar,
                sx - w / 2.0,
                sy - w,
                w,
                w,
            );
        } else if let Some(mid) = &a.mob_id {
            if let Some(img) = g.mob_imgs.get(mid) {
                if tex_ready(img) {
                    let w = TILE * a.size_tiles;
                    let _ = ctx.draw_image_with_html_image_element_and_dw_and_dh(
                        img,
                        sx - w / 2.0,
                        sy - w / 2.0,
                        w,
                        w,
                    );
                } else {
                    ctx.set_fill_style_str(a.color);
                    ctx.begin_path();
                    let _ = ctx.ellipse(
                        sx,
                        sy,
                        TILE * a.size_tiles * 0.4,
                        TILE * a.size_tiles * 0.3,
                        0.0,
                        0.0,
                        std::f64::consts::TAU,
                    );
                    ctx.fill();
                }
            } else {
                ctx.set_fill_style_str(a.color);
                ctx.begin_path();
                let _ = ctx.ellipse(
                    sx,
                    sy,
                    TILE * a.size_tiles * 0.4,
                    TILE * a.size_tiles * 0.3,
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.fill();
            }
        }
        ctx.restore();
    }
}

/// フローティングテキスト（drawFloatingTexts）。
fn draw_floating_texts(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    for t in &g.float_texts {
        let (dx, dy, scale, alpha) = floating_text_pose(t, now_ms);
        if alpha <= 0.01 {
            continue;
        }
        let (fill, stroke) = floating_text_colors(t.kind);
        let sx = to_sx(t.x + dx);
        let sy = to_sy(t.y + dy);
        let font_size = 13.0 * scale;
        ctx.save();
        ctx.set_global_alpha(alpha);
        ctx.set_font(&format!("800 {}px sans-serif", font_size));
        ctx.set_text_align("center");
        ctx.set_line_width((font_size * 0.24).max(2.5));
        ctx.set_stroke_style_str(stroke);
        let _ = ctx.stroke_text(&t.text, sx, sy);
        ctx.set_fill_style_str(fill);
        let _ = ctx.fill_text(&t.text, sx, sy);
        ctx.restore();
    }
    ctx.set_global_alpha(1.0);
}

/// deny の赤い輪。
fn draw_deny_fx(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    if let Some((x, y, at)) = g.deny_fx {
        let k = (now_ms - at) / 450.0;
        if k >= 1.0 {
            return;
        }
        let cx = to_sx(x as f64 + 0.5);
        let cy = to_sy(y as f64 + 0.5);
        ctx.save();
        ctx.set_global_alpha(1.0 - k);
        ctx.set_stroke_style_str("#ff5040");
        ctx.set_line_width(3.0);
        ctx.begin_path();
        let _ = ctx.ellipse(
            cx,
            cy,
            TILE * (0.5 - k * 0.18),
            TILE * (0.5 - k * 0.18) * 0.82,
            0.0,
            0.0,
            std::f64::consts::TAU,
        );
        ctx.stroke();
        ctx.set_line_width(2.0);
        ctx.begin_path();
        ctx.move_to(cx - 8.0, cy - 8.0);
        ctx.line_to(cx + 8.0, cy + 8.0);
        ctx.move_to(cx + 8.0, cy - 8.0);
        ctx.line_to(cx - 8.0, cy + 8.0);
        ctx.stroke();
        ctx.restore();
    }
}

/// 自分のスイング（drawWeaponSlashGlow）。
fn draw_self_swing(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    let Some((started, item, face, whiff)) = &g.swing else {
        return;
    };
    let k = (now_ms - started) / 220.0;
    if k >= 1.0 {
        return;
    }
    let style = swing_style_for(item.as_deref(), *whiff);
    let cx = to_sx(g.x);
    let cy = to_sy(g.y);
    let dir = *face as f64;
    let r = TILE * 1.05 * style.radius_mul;
    let sweep = 1.9;
    let base = if dir > 0.0 {
        -0.5
    } else {
        std::f64::consts::PI + 0.5 - sweep
    };
    let a0 =
        base + sweep * k * dir.signum().max(0.0) + if dir < 0.0 { sweep * (1.0 - k) } else { 0.0 };
    let a1 = a0 + sweep * 0.55;
    ctx.save();
    let _ = ctx.set_global_composite_operation("lighter");
    ctx.set_global_alpha((1.0 - k) * 0.8);
    ctx.set_stroke_style_str(style.glow);
    ctx.set_line_width(10.0 * style.width_mul);
    ctx.begin_path();
    let _ = ctx.arc(cx, cy, r, a0.min(a1), a0.max(a1));
    ctx.stroke();
    ctx.set_global_alpha((1.0 - k) * 0.95);
    ctx.set_stroke_style_str(style.primary);
    ctx.set_line_width(3.5 * style.width_mul);
    ctx.begin_path();
    let _ = ctx.arc(cx, cy, r, a0.min(a1), a0.max(a1));
    ctx.stroke();
    if style.has_glint {
        let ga = (a0 + a1) / 2.0;
        let gx = cx + ga.cos() * r;
        let gy = cy + ga.sin() * r;
        ctx.set_fill_style_str(style.core);
        ctx.set_global_alpha((1.0 - k) * 0.9);
        ctx.begin_path();
        let _ = ctx.arc(gx, gy, 2.6, 0.0, std::f64::consts::TAU);
        ctx.fill();
    }
    ctx.restore();
    ctx.set_global_alpha(1.0);
}

/// スキル FX（drawSkillFxEnhanced の主要形）。
fn draw_skill_fx_layer(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    for (e, _) in &g.skill_fx {
        let prog = skill_fx_progress(e, now_ms);
        if prog >= 1.0 {
            continue;
        }
        let stage = skill_fx_stage(e, now_ms);
        draw_skill_fx_one(ctx, e, prog, stage, to_sx, to_sy, now_ms);
    }
}

fn draw_skill_fx_one(
    ctx: &CanvasRenderingContext2d,
    e: &SkillFxEffect,
    prog: f64,
    stage: i32,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
    now_ms: f64,
) {
    let cx = to_sx(e.x);
    let cy = to_sy(e.y);
    let fade = if prog > 0.75 {
        1.0 - (prog - 0.75) / 0.25
    } else {
        1.0
    };
    ctx.save();
    match e.kind.as_str() {
        "heal_zone" => {
            let r = TILE * 2.2;
            if let Ok(grad) = ctx.create_radial_gradient(cx, cy, r * 0.1, cx, cy, r) {
                grad.add_color_stop(0.0, "rgba(126,242,138,0.30)").ok();
                grad.add_color_stop(1.0, "rgba(126,242,138,0)").ok();
                ctx.set_fill_style_canvas_gradient(&grad);
                ctx.begin_path();
                let _ = ctx.ellipse(cx, cy, r, r * 0.8, 0.0, 0.0, std::f64::consts::TAU);
                ctx.fill();
            }
            ctx.set_global_alpha(0.8 * fade);
            ctx.set_stroke_style_str("#7ef28a");
            ctx.set_line_width(2.0);
            ctx.begin_path();
            let _ = ctx.ellipse(
                cx,
                cy,
                r * (0.6 + prog * 0.4),
                r * (0.6 + prog * 0.4) * 0.8,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.stroke();
            // 回転する破線リング。
            set_dash(ctx, &[6.0, 8.0]);
            let _ = ctx.translate(cx, cy);
            let _ = ctx.rotate(now_ms * 0.0012);
            ctx.begin_path();
            let _ = ctx.ellipse(
                0.0,
                0.0,
                r * 0.85,
                r * 0.68,
                0.0,
                0.0,
                std::f64::consts::TAU,
            );
            ctx.stroke();
            set_dash(ctx, &[]);
            // 「＋」シンボル 6 個。
            ctx.set_fill_style_str("#baffd0");
            for i in 0..6 {
                let a = i as f64 * std::f64::consts::TAU / 6.0 + e.seed * 6.0;
                let px = (a.cos() * r * 0.55) - 0.0;
                let py = a.sin() * r * 0.44 - prog * 14.0;
                ctx.fill_rect(px - 1.5, py - 5.0, 3.0, 10.0);
                ctx.fill_rect(px - 5.0, py - 1.5, 10.0, 3.0);
            }
        }
        "poison_field" => {
            let r = TILE * 2.4;
            ctx.set_global_alpha(0.30 * fade);
            ctx.set_fill_style_str("#6dc043");
            ctx.begin_path();
            let _ = ctx.ellipse(cx, cy, r, r * 0.8, 0.0, 0.0, std::f64::consts::TAU);
            ctx.fill();
            for i in 0..7 {
                let h = hash01(e.seed * 91.0 + i as f64 * 17.0);
                let bx = cx + (h - 0.5) * r * 1.4;
                let by = cy + (hash01(e.seed * 57.0 + i as f64 * 29.0) - 0.5) * r
                    - ((now_ms * 0.02 + h * 20.0) % 16.0);
                ctx.set_global_alpha(0.5 * fade);
                ctx.set_fill_style_str("#9be15d");
                ctx.begin_path();
                let _ = ctx.arc(bx, by, 3.0 + h * 4.0, 0.0, std::f64::consts::TAU);
                ctx.fill();
            }
        }
        "sweep" | "whirlwind" => {
            let _ = ctx.set_global_composite_operation("lighter");
            let r = TILE * if e.kind == "whirlwind" { 2.6 } else { 1.9 };
            let spins = if e.kind == "whirlwind" { 3 } else { 1 };
            for s in 0..spins {
                let a0 = e.seed * 6.0 + prog * 5.0 + s as f64 * 2.1;
                ctx.set_global_alpha(0.55 * fade);
                ctx.set_stroke_style_str("#cfe8ff");
                ctx.set_line_width(7.0);
                ctx.begin_path();
                let _ = ctx.arc(cx, cy, r * (0.7 + 0.3 * prog), a0, a0 + 2.2);
                ctx.stroke();
                ctx.set_global_alpha(0.9 * fade);
                ctx.set_stroke_style_str("#ffffff");
                ctx.set_line_width(2.5);
                ctx.begin_path();
                let _ = ctx.arc(cx, cy, r * (0.7 + 0.3 * prog), a0, a0 + 2.2);
                ctx.stroke();
            }
            let _ = ctx.set_global_composite_operation("source-over");
        }
        "fireball" | "ice_lance" => {
            let flight_end = 0.4;
            let (fx, fy) = (to_sx(e.from_x), to_sy(e.from_y));
            if prog < flight_end {
                let f = prog / flight_end;
                let px = fx + (cx - fx) * f;
                let py = fy + (cy - fy) * f;
                let (main, core) = if e.kind == "fireball" {
                    ("#ff9a3c", "#fff2a6")
                } else {
                    ("#9ce4ff", "#ffffff")
                };
                let _ = ctx.set_global_composite_operation("lighter");
                ctx.set_global_alpha(0.6 * fade);
                ctx.set_fill_style_str(main);
                ctx.begin_path();
                let _ = ctx.arc(px, py, 13.0, 0.0, std::f64::consts::TAU);
                ctx.fill();
                ctx.set_global_alpha(0.95);
                ctx.set_fill_style_str(core);
                ctx.begin_path();
                let _ = ctx.arc(px, py, 6.0, 0.0, std::f64::consts::TAU);
                ctx.fill();
                let _ = ctx.set_global_composite_operation("source-over");
            } else {
                let f = (prog - flight_end) / (1.0 - flight_end);
                let (main, _) = if e.kind == "fireball" {
                    ("#ff9a3c", "")
                } else {
                    ("#9ce4ff", "")
                };
                ctx.set_global_alpha(0.7 * (1.0 - f));
                ctx.set_stroke_style_str(main);
                ctx.set_line_width(3.0);
                ctx.begin_path();
                let _ = ctx.ellipse(
                    cx,
                    cy,
                    TILE * (0.3 + f * 0.9),
                    TILE * (0.3 + f * 0.9) * 0.8,
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.stroke();
            }
        }
        "thunder_strike" => {
            if stage == 0 {
                // 予兆のガイド柱。
                ctx.set_global_alpha(0.25 + 0.2 * (now_ms * 0.02).sin().abs());
                ctx.set_fill_style_str("#aef2ff");
                ctx.fill_rect(cx - 3.0, cy - TILE * 3.0, 6.0, TILE * 3.0);
                ctx.set_global_alpha(0.6);
                ctx.set_stroke_style_str("#aef2ff");
                ctx.set_line_width(1.5);
                ctx.begin_path();
                let _ = ctx.ellipse(
                    cx,
                    cy,
                    TILE * 0.8,
                    TILE * 0.64,
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.stroke();
            } else {
                // 落雷（3 層ストローク＋枝）。
                let top = cy - TILE * 3.2;
                let pts = thunder_bolt_points(e.seed, cx, top, cx, cy);
                for (width, color, alpha) in [
                    (9.0, "#5ecbff", 0.35),
                    (4.5, "#aef2ff", 0.8),
                    (2.0, "#ffffff", 0.98),
                ] {
                    ctx.set_global_alpha(alpha * fade);
                    ctx.set_stroke_style_str(color);
                    ctx.set_line_width(width);
                    ctx.begin_path();
                    for (i, (px, py)) in pts.iter().enumerate() {
                        if i == 0 {
                            ctx.move_to(*px, *py);
                        } else {
                            ctx.line_to(*px, *py);
                        }
                    }
                    ctx.stroke();
                }
                let branches = thunder_branches(e.seed, cx, top, cx, cy);
                ctx.set_global_alpha(0.7 * fade);
                ctx.set_stroke_style_str("#aef2ff");
                ctx.set_line_width(1.4);
                for br in branches {
                    // thunder_branches はワールド座標系なので画面へ寄せる。
                    let off_x = cx - e.x * TILE;
                    let off_y = cy - e.y * TILE;
                    ctx.begin_path();
                    for (i, (px, py)) in br.iter().enumerate() {
                        let (sx, sy) = (px * TILE + off_x, py * TILE + off_y);
                        if i == 0 {
                            ctx.move_to(sx, sy);
                        } else {
                            ctx.line_to(sx, sy);
                        }
                    }
                    ctx.stroke();
                }
                if stage == 2 {
                    ctx.set_global_alpha(0.6 * fade);
                    ctx.set_stroke_style_str("#ffffff");
                    ctx.set_line_width(2.5);
                    ctx.begin_path();
                    let _ = ctx.ellipse(
                        cx,
                        cy,
                        TILE * (0.4 + prog * 0.8),
                        TILE * (0.4 + prog * 0.8) * 0.8,
                        0.0,
                        0.0,
                        std::f64::consts::TAU,
                    );
                    ctx.stroke();
                }
            }
        }
        "meteor" => {
            if stage == 0 {
                // 予兆: 収束リング＋十字。
                let r = TILE * 1.6 * (1.0 - prog * 0.4);
                ctx.set_global_alpha(0.7 * fade);
                ctx.set_stroke_style_str("#ff9442");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                let _ = ctx.ellipse(cx, cy, r, r * 0.8, 0.0, 0.0, std::f64::consts::TAU);
                ctx.stroke();
                ctx.begin_path();
                ctx.move_to(cx - r, cy);
                ctx.line_to(cx + r, cy);
                ctx.move_to(cx, cy - r * 0.8);
                ctx.line_to(cx, cy + r * 0.8);
                ctx.stroke();
            } else if stage == 1 {
                // 落下: 影＋炎尾＋岩塊。
                let f = ((prog - 0.6) / 0.2).clamp(0.0, 1.0);
                ctx.set_fill_style_str("rgba(10,10,14,0.35)");
                ctx.begin_path();
                let _ = ctx.ellipse(
                    cx,
                    cy,
                    TILE * 0.5 * f + 4.0,
                    TILE * 0.3 * f + 2.0,
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.fill();
                let mx = cx + (1.0 - f) * TILE * 2.2;
                let my = cy - (1.0 - f) * TILE * 2.6;
                let _ = ctx.set_global_composite_operation("lighter");
                ctx.set_global_alpha(0.7);
                ctx.set_fill_style_str("#ff9a3c");
                ctx.begin_path();
                let _ = ctx.arc(mx, my, 15.0, 0.0, std::f64::consts::TAU);
                ctx.fill();
                let _ = ctx.set_global_composite_operation("source-over");
                ctx.set_fill_style_str("#6a5138");
                ctx.begin_path();
                let _ = ctx.arc(mx, my, 9.0, 0.0, std::f64::consts::TAU);
                ctx.fill();
            } else {
                // 着弾: 放射亀裂＋二重衝撃波。
                let f = ((prog - 0.8) / 0.2).clamp(0.0, 1.0);
                ctx.set_global_alpha(0.8 * (1.0 - f));
                ctx.set_stroke_style_str("#ffb066");
                ctx.set_line_width(2.5);
                for i in 0..8 {
                    let a = i as f64 * std::f64::consts::TAU / 8.0 + e.seed;
                    ctx.begin_path();
                    ctx.move_to(cx, cy);
                    ctx.line_to(cx + a.cos() * TILE * 1.3 * f, cy + a.sin() * TILE * 1.0 * f);
                    ctx.stroke();
                }
                for (rr, alpha) in [(1.1, 0.7), (1.7, 0.4)] {
                    ctx.set_global_alpha(alpha * (1.0 - f));
                    ctx.set_stroke_style_str("#ffd2a0");
                    ctx.set_line_width(3.0);
                    ctx.begin_path();
                    let _ = ctx.ellipse(
                        cx,
                        cy,
                        TILE * rr * f,
                        TILE * rr * f * 0.8,
                        0.0,
                        0.0,
                        std::f64::consts::TAU,
                    );
                    ctx.stroke();
                }
            }
        }
        "arrow_rain" => {
            let r = TILE * 2.3;
            ctx.set_global_alpha(0.5 * fade);
            ctx.set_stroke_style_str("#ffe8a3");
            set_dash(ctx, &[5.0, 6.0]);
            ctx.set_line_width(1.5);
            ctx.begin_path();
            let _ = ctx.ellipse(cx, cy, r, r * 0.8, 0.0, 0.0, std::f64::consts::TAU);
            ctx.stroke();
            set_dash(ctx, &[]);
            for i in 0..14 {
                let h1 = hash01(e.seed * 71.0 + i as f64 * 13.0);
                let h2 = hash01(e.seed * 37.0 + i as f64 * 23.0);
                let ax = cx + (h1 - 0.5) * r * 1.7;
                let target_y = cy + (h2 - 0.5) * r * 1.3;
                let fall = ((prog * 1.6 - h1 * 0.5) / 0.85).clamp(0.0, 1.0);
                let ay = target_y - (1.0 - fall) * TILE * 2.4;
                ctx.set_global_alpha(0.9 * fade);
                ctx.set_stroke_style_str("#ffe8a3");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                ctx.move_to(ax + 5.0, ay - 12.0);
                ctx.line_to(ax, ay);
                ctx.stroke();
                if fall > 0.85 {
                    ctx.set_global_alpha(0.5 * fade);
                    ctx.begin_path();
                    let _ = ctx.ellipse(ax, target_y, 6.0, 3.0, 0.0, 0.0, std::f64::consts::TAU);
                    ctx.stroke();
                }
            }
        }
        "taunt" => {
            let r = TILE * 1.7;
            for (rr, alpha) in [(1.0, 0.75), (0.72, 0.5)] {
                ctx.set_global_alpha(alpha * fade);
                ctx.set_stroke_style_str("#ffd23e");
                ctx.set_line_width(2.5);
                ctx.begin_path();
                let _ = ctx.ellipse(
                    cx,
                    cy,
                    r * rr * (0.8 + prog * 0.3),
                    r * rr * (0.8 + prog * 0.3) * 0.8,
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.stroke();
            }
            // 盾紋章。
            ctx.set_global_alpha(0.9 * fade);
            ctx.set_fill_style_str("#ffd23e");
            ctx.begin_path();
            ctx.move_to(cx, cy - TILE * 1.1);
            ctx.line_to(cx + 8.0, cy - TILE * 1.1 + 4.0);
            ctx.line_to(cx + 8.0, cy - TILE * 1.1 + 13.0);
            ctx.line_to(cx, cy - TILE * 1.1 + 19.0);
            ctx.line_to(cx - 8.0, cy - TILE * 1.1 + 13.0);
            ctx.line_to(cx - 8.0, cy - TILE * 1.1 + 4.0);
            ctx.close_path();
            ctx.fill();
        }
        "warp" => {
            // 線形グラデーション柱＋二重リング。
            {
                let grad = ctx.create_linear_gradient(0.0, cy - TILE * 1.8, 0.0, cy + TILE * 0.4);
                grad.add_color_stop(0.0, "rgba(184,116,255,0)").ok();
                grad.add_color_stop(0.5, "rgba(184,116,255,0.55)").ok();
                grad.add_color_stop(1.0, "rgba(184,116,255,0)").ok();
                ctx.set_fill_style_canvas_gradient(&grad);
                ctx.fill_rect(cx - TILE * 0.45, cy - TILE * 1.8, TILE * 0.9, TILE * 2.2);
            }
            for (rr, alpha) in [(1.0, 0.8), (0.6, 0.55)] {
                ctx.set_global_alpha(alpha * fade);
                ctx.set_stroke_style_str("#c99bff");
                ctx.set_line_width(2.0);
                ctx.begin_path();
                let _ = ctx.ellipse(
                    cx,
                    cy,
                    TILE * rr * (0.5 + prog * 0.6),
                    TILE * rr * (0.5 + prog * 0.6) * 0.8,
                    0.0,
                    0.0,
                    std::f64::consts::TAU,
                );
                ctx.stroke();
            }
        }
        _ => {}
    }
    ctx.restore();
    ctx.set_global_alpha(1.0);
}

/// ギルドショップ区画の名前ラベル（ロビー）。
const GUILD_PLOT_ANCHORS: [(i64, i64); 6] =
    [(4, 51), (9, 51), (14, 51), (4, 57), (9, 57), (14, 57)];

fn draw_guild_plot_labels(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
) {
    let Some(shop) = &g.panels.guild_shop.shop else {
        return;
    };
    let Some(plots) = shop.get("plots").and_then(|p| p.as_array()) else {
        return;
    };
    ctx.set_font("11px sans-serif");
    ctx.set_text_align("center");
    for (idx, plot) in plots.iter().enumerate() {
        if idx >= GUILD_PLOT_ANCHORS.len() || plot.is_null() {
            continue;
        }
        let name = jstr(plot, "guildName");
        if name.is_empty() {
            continue;
        }
        let (ax, ay) = GUILD_PLOT_ANCHORS[idx];
        let sx = to_sx(ax as f64 + 0.5);
        let sy = to_sy(ay as f64);
        let w = text_w(ctx, &name) + 10.0;
        ctx.set_fill_style_str("rgba(10,12,18,0.7)");
        ctx.fill_rect(sx - w / 2.0, sy - 16.0, w, 14.0);
        ctx.set_fill_style_str("#ffe8a3");
        let _ = ctx.fill_text(&name, sx, sy - 5.0);
    }
}

/// 秘密通路タイル上の放射グラデーション。
fn draw_secret_passage_gradient(
    ctx: &CanvasRenderingContext2d,
    g: &Game,
    cw: f64,
    ch: f64,
    to_sx: &impl Fn(f64) -> f64,
    to_sy: &impl Fn(f64) -> f64,
) {
    if g.space != "lobby" || !is_secret_passage_tile(g.x, g.y) {
        return;
    }
    let cx = to_sx(g.x);
    let cy = to_sy(g.y);
    let outer = (cw.max(ch)) * 0.52;
    if let Ok(grad) = ctx.create_radial_gradient(cx, cy, TILE * 1.4, cx, cy, outer) {
        grad.add_color_stop(0.0, "rgba(255,225,160,0.04)").ok();
        grad.add_color_stop(1.0, "rgba(6,7,14,0.42)").ok();
        ctx.set_fill_style_canvas_gradient(&grad);
        ctx.fill_rect(0.0, 0.0, cw, ch);
    }
}
