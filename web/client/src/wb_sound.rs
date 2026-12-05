//! WORLD BOX の音響基盤（BGM + SE、全て Web Audio 合成・アセットなし）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/sound.ts（971 行）を完全移植。
//! 計算とデータ（曲の譜面・SE の対応表・場面の選択）は純粋ロジックとして
//! 前半に置き、再生エンジン（AudioContext のグラフ構築とスケジューラ）を
//! 後半に置く（原本と同じ分担）。
//!
//! 音作りの方針（原本の指示どおり）: 音声ファイルは使わない。BGM は短く
//! 減衰する打鍵音（マリンバ風プラック）＋細い矩形波リード＋ノイズのハット
//! で組む乾いたゲーム音。BGM バスにローパスは掛けない。SE は素材の音
//! （木・石・土・水）をノイズ＋短トーンで作り分ける。BGM の譜面は決定的。

use std::cell::RefCell;
use std::collections::HashMap;

use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use web_sys::{
    AudioBuffer, AudioContext, AudioNode, BiquadFilterType, ConvolverNode, GainNode,
    OscillatorNode, OscillatorType,
};

/* ================= 純粋ロジック: BGM の譜面 ================= */

/// BGM の場面。ワールド昼/夜、ロビー、カジノで曲が切り替わる。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WbBgmScene {
    FieldDay,
    FieldNight,
    Lobby,
    Casino,
    Cave,
    Dungeon,
    Ruins,
}

impl WbBgmScene {
    pub fn as_str(&self) -> &'static str {
        match self {
            WbBgmScene::FieldDay => "field-day",
            WbBgmScene::FieldNight => "field-night",
            WbBgmScene::Lobby => "lobby",
            WbBgmScene::Casino => "casino",
            WbBgmScene::Cave => "cave",
            WbBgmScene::Dungeon => "dungeon",
            WbBgmScene::Ruins => "ruins",
        }
    }
}

/// 現在の状況から BGM の場面を決める。優先順位は カジノ > 屋内 > 夜 > 昼。
/// 屋内（ロビーとテント内装）は時刻に左右されずロビー曲にする。
/// night は daynight の nightAmount（0=昼、1=真夜中）。
pub fn bgm_scene_for(space: &str, night: f64, casino_open: bool) -> WbBgmScene {
    if casino_open {
        return WbBgmScene::Casino;
    }
    if space.starts_with("cave:") {
        return WbBgmScene::Cave;
    }
    if space.starts_with("dungeon:") {
        return WbBgmScene::Dungeon;
    }
    if space.starts_with("ruins:") {
        return WbBgmScene::Ruins;
    }
    if space != "world" {
        return WbBgmScene::Lobby;
    }
    if night > 0.5 {
        WbBgmScene::FieldNight
    } else {
        WbBgmScene::FieldDay
    }
}

/// 1 曲の譜面。steps は 4 小節 × 8 ステップ（8 分音符）= 32。None は休符。
pub struct WbBgmTrack {
    pub bpm: f64,
    /// リード/ベースの基準音（度数 0 の周波数 Hz）。
    pub root: f64,
    /// 音階（半音オフセット）。度数はこの配列へのインデックス。
    pub scale: &'static [i32],
    /// ベースライン（半音オフセット、root の 1 オクターブ下で鳴らす）。
    pub bass: &'static [Option<i32>],
    /// リード旋律（音階の度数インデックス）。
    pub lead: &'static [Option<i32>],
    /// ハットを打つステップ。
    pub hat: &'static [bool],
    /// キックを打つステップ。
    pub kick: &'static [bool],
}

pub const BGM_STEPS: usize = 32;

/// 半音オフセットから周波数を出す。
pub fn semitone_freq(root: f64, semitone: f64) -> f64 {
    root * 2f64.powf(semitone / 12.0)
}

/// 音階の度数インデックスから周波数を出す（範囲外は端に丸める）。
pub fn degree_freq(track: &WbBgmTrack, degree: f64, octave: f64) -> f64 {
    let idx = (degree.floor() as i64).clamp(0, track.scale.len() as i64 - 1) as usize;
    semitone_freq(track.root, track.scale[idx] as f64 + octave * 12.0)
}

const MAJOR_PENT: &[i32] = &[0, 2, 4, 7, 9, 12, 14, 16, 19, 21, 24];
const MINOR_PENT: &[i32] = &[0, 3, 5, 7, 10, 12, 15, 17, 19, 22, 24];

const fn hat_every(steps: &[usize]) -> [bool; BGM_STEPS] {
    let mut hat = [false; BGM_STEPS];
    let mut i = 0;
    while i < steps.len() {
        hat[steps[i] % BGM_STEPS] = true;
        i += 1;
    }
    hat
}

const fn bar_steps(per_bar: &[usize]) -> [bool; BGM_STEPS] {
    let mut out = [false; BGM_STEPS];
    let mut bar = 0;
    while bar < 4 {
        let mut i = 0;
        while i < per_bar.len() {
            out[bar * 8 + per_bar[i]] = true;
            i += 1;
        }
        bar += 1;
    }
    out
}

/// バーごとに根音が変わるベースライン（各バー step0 と step4 に根音、step6 は 5 度）。
const fn bass_line(bar_roots: &[i32]) -> [Option<i32>; BGM_STEPS] {
    let mut bass = [None; BGM_STEPS];
    let mut bar = 0;
    while bar < bar_roots.len() && bar < 4 {
        let r = bar_roots[bar];
        bass[bar * 8] = Some(r);
        bass[bar * 8 + 4] = Some(r);
        bass[bar * 8 + 6] = Some(r + 7);
        bar += 1;
    }
    bass
}

/// カジノ専用の跳ねるベースライン。
const fn casino_bass() -> [Option<i32>; BGM_STEPS] {
    let mut bass = [None; BGM_STEPS];
    let roots = [0, 5, 7, 5];
    let mut bar = 0;
    while bar < 4 {
        let r = roots[bar];
        let ss = [0usize, 2, 4, 6];
        let mut i = 0;
        while i < ss.len() {
            let s = ss[i];
            bass[bar * 8 + s] = Some(r + if s % 4 == 2 { 12 } else { 0 });
            i += 1;
        }
        bar += 1;
    }
    bass
}

const HAT_NONE: [bool; BGM_STEPS] = hat_every(&[]);
const HAT_26: [bool; BGM_STEPS] = bar_steps(&[2, 6]);
const KICK_04: [bool; BGM_STEPS] = bar_steps(&[0, 4]);
const HAT_LOBBY: [bool; BGM_STEPS] = bar_steps(&[1, 3, 5, 7]);
const HAT_RUINS: [bool; BGM_STEPS] = bar_steps(&[3, 7]);
const HAT_CASINO: [bool; BGM_STEPS] = bar_steps(&[0, 1, 2, 3, 4, 5, 6, 7]);
const KICK_CASINO: [bool; BGM_STEPS] = bar_steps(&[0, 2, 4, 6]);

const BASS_DAY: [Option<i32>; BGM_STEPS] = bass_line(&[0, 5, 0, 7]);
const BASS_NIGHT: [Option<i32>; BGM_STEPS] = bass_line(&[0, 8, 3, 10]);
const BASS_CAVE: [Option<i32>; BGM_STEPS] = bass_line(&[0, 3]);
const BASS_DUNGEON: [Option<i32>; BGM_STEPS] = bass_line(&[0, 0, 5, 3]);
const BASS_RUINS: [Option<i32>; BGM_STEPS] = bass_line(&[0, 10, 5, 8]);
const BASS_CASINO: [Option<i32>; BGM_STEPS] = casino_bass();

macro_rules! lead {
    ($($x:tt),* $(,)?) => { &[$(lead!(@one $x)),*] };
    (@one _) => { None };
    (@one $n:literal) => { Some($n) };
}

static TRACK_FIELD_DAY: WbBgmTrack = WbBgmTrack {
    bpm: 104.0,
    root: 261.63,
    scale: MAJOR_PENT,
    bass: &BASS_DAY,
    lead: lead![
        4, _, 2, _, 3, _, 2, _, 1, _, 2, _, 3, _, _, _, 4, _, 5, _, 4, 3, 2, _, 3, _, 2, _, 1, _,
        0, _,
    ],
    hat: &HAT_26,
    kick: &KICK_04,
};
static TRACK_FIELD_NIGHT: WbBgmTrack = WbBgmTrack {
    bpm: 76.0,
    root: 220.0,
    scale: MINOR_PENT,
    bass: &BASS_NIGHT,
    lead: lead![
        4, _, _, _, 3, _, _, _, 2, _, _, _, _, _, _, _, 4, _, _, _, 5, _, 4, _, 3, _, _, _, 2, _,
        _, _,
    ],
    hat: &HAT_NONE,
    kick: &HAT_NONE,
};
static TRACK_LOBBY: WbBgmTrack = WbBgmTrack {
    bpm: 96.0,
    root: 174.61,
    scale: MAJOR_PENT,
    bass: &BASS_DAY,
    lead: lead![
        2, _, 3, _, 4, _, _, _, 3, _, 2, _, 1, _, 2, _, 2, _, 3, _, 4, _, 5, _, 4, _, 3, _, 2, _,
        _, _,
    ],
    hat: &HAT_LOBBY,
    kick: &KICK_04,
};
static TRACK_CAVE: WbBgmTrack = WbBgmTrack {
    bpm: 72.0,
    root: 220.0,
    scale: MINOR_PENT,
    bass: &BASS_CAVE,
    lead: lead![
        4, _, _, _, 3, _, _, _, _, _, 2, _, _, _, _, _, 3, _, _, _, 4, _, _, 5, _, _, _, _, 2, _,
        _, _,
    ],
    hat: &HAT_NONE,
    kick: &HAT_NONE,
};
static TRACK_DUNGEON: WbBgmTrack = WbBgmTrack {
    bpm: 96.0,
    root: 146.83,
    scale: MINOR_PENT,
    bass: &BASS_DUNGEON,
    lead: lead![
        4, _, 4, _, 3, _, 2, _, 4, _, _, _, 5, _, 4, 3, 2, _, 2, _, 3, _, 4, _, _, _, 3, _, 2, _,
        _, _,
    ],
    hat: &HAT_NONE,
    kick: &KICK_04,
};
static TRACK_RUINS: WbBgmTrack = WbBgmTrack {
    bpm: 84.0,
    root: 164.81,
    scale: MINOR_PENT,
    bass: &BASS_RUINS,
    lead: lead![
        4, _, _, _, _, _, 3, _, _, _, 2, _, _, _, _, _, 5, _, _, _, 4, _, _, _, 3, _, _, _, 2, _,
        _, _,
    ],
    hat: &HAT_RUINS,
    kick: &HAT_NONE,
};
static TRACK_CASINO: WbBgmTrack = WbBgmTrack {
    bpm: 132.0,
    root: 293.66,
    scale: MAJOR_PENT,
    bass: &BASS_CASINO,
    lead: lead![
        4, 3, 4, _, 5, 4, 3, _, 2, 3, 4, _, 3, 2, 1, _, 4, 3, 4, _, 5, 6, 5, 4, 3, _, 2, _, 1, _,
        0, _,
    ],
    hat: &HAT_CASINO,
    kick: &KICK_CASINO,
};

pub fn bgm_track(scene: WbBgmScene) -> &'static WbBgmTrack {
    match scene {
        WbBgmScene::FieldDay => &TRACK_FIELD_DAY,
        WbBgmScene::FieldNight => &TRACK_FIELD_NIGHT,
        WbBgmScene::Lobby => &TRACK_LOBBY,
        WbBgmScene::Casino => &TRACK_CASINO,
        WbBgmScene::Cave => &TRACK_CAVE,
        WbBgmScene::Dungeon => &TRACK_DUNGEON,
        WbBgmScene::Ruins => &TRACK_RUINS,
    }
}

/// 場面ごとの「賑やかさ」（リードの音数）。夜が一番静かであることの検証用。
pub fn lead_note_count(track: &WbBgmTrack) -> usize {
    track.lead.iter().filter(|n| n.is_some()).count()
}

/// 緊張レイヤーの条件: 敵対モブが近くにいるか、HP が 25% 以下。
/// 曲は変えず心拍だけ重ねる。
pub fn tension_for(hostile_near: bool, hp_frac: f64) -> bool {
    hostile_near || hp_frac <= 0.25
}

/* ================= 純粋ロジック: SE の語彙と対応表 ================= */

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum WbSeName {
    Chop,
    Mine,
    Till,
    Plant,
    Harvest,
    Place,
    Build,
    Debris,
    Splash,
    Step,
    Dash,
    Warp,
    Poof,
    Swing,
    Hit,
    Kill,
    Hurt,
    Coin,
    Buy,
    Sell,
    Craft,
    Open,
    Close,
    Click,
    Error,
    Success,
    Note,
}

impl WbSeName {
    pub fn from_str(s: &str) -> Option<WbSeName> {
        Some(match s {
            "chop" => WbSeName::Chop,
            "mine" => WbSeName::Mine,
            "till" => WbSeName::Till,
            "plant" => WbSeName::Plant,
            "harvest" => WbSeName::Harvest,
            "place" => WbSeName::Place,
            "build" => WbSeName::Build,
            "debris" => WbSeName::Debris,
            "splash" => WbSeName::Splash,
            "step" => WbSeName::Step,
            "dash" => WbSeName::Dash,
            "warp" => WbSeName::Warp,
            "poof" => WbSeName::Poof,
            "swing" => WbSeName::Swing,
            "hit" => WbSeName::Hit,
            "kill" => WbSeName::Kill,
            "hurt" => WbSeName::Hurt,
            "coin" => WbSeName::Coin,
            "buy" => WbSeName::Buy,
            "sell" => WbSeName::Sell,
            "craft" => WbSeName::Craft,
            "open" => WbSeName::Open,
            "close" => WbSeName::Close,
            "click" => WbSeName::Click,
            "error" => WbSeName::Error,
            "success" => WbSeName::Success,
            "note" => WbSeName::Note,
            _ => return None,
        })
    }
}

/// SE の優先度階層（勝敗・撃破 > ヒット > 行為 > 移動 > 刻み）。
pub fn se_tier(name: WbSeName) -> u8 {
    use WbSeName::*;
    match name {
        Kill | Success => 1,
        Hit | Hurt | Coin | Error => 2,
        Chop | Mine | Till | Plant | Harvest | Place | Build | Debris | Splash | Warp | Buy
        | Sell | Craft | Note => 3,
        Swing | Dash | Poof | Open | Close | Click => 4,
        Step => 5,
    }
}

pub fn se_tier_gain(tier: u8) -> f64 {
    match tier {
        1 => 0.22,
        2 => 0.16,
        3 => 0.12,
        4 => 0.08,
        _ => 0.04,
    }
}

fn tier_gain(name: WbSeName, local: f64) -> f64 {
    se_tier_gain(se_tier(name)) * local
}

/// 同じ SE を連打しないための最小間隔（ms）。足音などの暴発防止。
pub fn se_min_interval_ms(name: WbSeName) -> Option<f64> {
    use WbSeName::*;
    Some(match name {
        Step => 110.0,
        Dash => 140.0,
        Swing => 90.0,
        Splash => 120.0,
        Hit => 60.0,
        Kill => 150.0,
        Coin => 90.0,
        Success => 150.0,
        Note => 60.0,
        _ => return None,
    })
}

/// fx のバースト種別 → SE。演出の粒と音は同じイベントから出す。
pub fn se_for_fx_burst(kind: &str) -> WbSeName {
    match kind {
        "death" => WbSeName::Kill,
        "spawn" => WbSeName::Poof,
        "hit" => WbSeName::Hit,
        other => WbSeName::from_str(other).unwrap_or(WbSeName::Click),
    }
}

/// 足音の素材。バイオーム/空間から決める。
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FootstepMaterial {
    Grass,
    Stone,
    Wood,
    Snow,
    Sand,
    Water,
}

/// 足音の素材を決める（純粋ロジック）。泳ぎ中は水、テント内は木の床、
/// ロビー/洞窟/遺跡/ダンジョンは石、ワールドはバイオームで分ける。
pub fn footstep_material_for(
    biome: Option<&str>,
    space: Option<&str>,
    swimming: bool,
) -> FootstepMaterial {
    if swimming {
        return FootstepMaterial::Water;
    }
    let space = space.unwrap_or("world");
    if space == "tent" {
        return FootstepMaterial::Wood;
    }
    if space == "lobby" || space == "lobby2" || space == "lobby3" {
        return FootstepMaterial::Stone;
    }
    if space.starts_with("cave:") || space.starts_with("dungeon:") || space.starts_with("ruins:") {
        return FootstepMaterial::Stone;
    }
    match biome {
        Some("snowfield") | Some("snow_forest") => FootstepMaterial::Snow,
        Some("beach") | Some("dryland") => FootstepMaterial::Sand,
        Some("lake") | Some("wetland") => FootstepMaterial::Water,
        Some("highland") => FootstepMaterial::Stone,
        _ => FootstepMaterial::Grass,
    }
}

/// 距離減衰の到達距離（タイル）。ここより遠い音は下限ゲインで聞こえる。
pub const SE_DISTANCE_MAX_TILES: f64 = 12.0;
/// 距離減衰の下限ゲイン（遠くても完全には消さない）。
pub const SE_DISTANCE_MIN_GAIN: f64 = 0.15;

/// 距離（タイル、チェビシェフ）からゲイン倍率を出す（純粋ロジック）。
pub fn distance_gain(distance_tiles: f64) -> f64 {
    if distance_tiles <= 0.0 {
        return 1.0;
    }
    (1.0 - distance_tiles / SE_DISTANCE_MAX_TILES).max(SE_DISTANCE_MIN_GAIN)
}

/// 再生ごとの微変動: ピッチ ±6%・音量 ±8% のゆらぎ。再生時のみ使う。
pub fn se_variation() -> (f64, f64) {
    (
        0.94 + js_sys::Math::random() * 0.12,
        0.92 + js_sys::Math::random() * 0.16,
    )
}

/// 同時発音の整理: この時間窓の中にこの発数を超えたら tier 4 以下を落とす。
pub const SE_BURST_WINDOW_MS: f64 = 80.0;
pub const SE_BURST_MAX: usize = 6;

/* ================= 設定（localStorage） ================= */

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct WbSoundSettings {
    pub bgm: bool,
    pub se: bool,
}

const STORAGE_KEY: &str = "worldbox-sound";
const SE_VOLUME: f64 = 0.9;
const BGM_VOLUME: f64 = 0.5;

/* ================= 再生エンジン（クライアント専用） ================= */

/// 場面遷移のクロスフェード時間（ms）。
pub const BGM_CROSSFADE_MS: f64 = 1200.0;
/// リバーブの残響時間（秒）とウェット量（0..1）。
pub const PIANO_REVERB_SECONDS: f64 = 1.8;
pub const PIANO_REVERB_WET: f64 = 0.22;
/// ダンパーありの減衰（秒）。ペダル中は PEDAL まで伸びる。
pub const PIANO_DECAY_SECONDS: f64 = 1.1;
pub const PIANO_PEDAL_DECAY_SECONDS: f64 = 4.0;

struct PianoVoice {
    gain: GainNode,
    oscs: Vec<OscillatorNode>,
}

struct BgmVoice {
    id: u64,
    scene: WbBgmScene,
    gain: GainNode,
    timer_id: i32,
    step: i64,
    next_step_at: f64,
}

struct Engine {
    ctx: Option<AudioContext>,
    se_bus: Option<GainNode>,
    master_bus: Option<GainNode>,
    noise_buffer: Option<AudioBuffer>,
    settings: WbSoundSettings,
    settings_loaded: bool,
    // SE
    last_played_at: HashMap<WbSeName, f64>,
    recent_se_times: Vec<f64>,
    se_pitch: f64,
    se_gain: f64,
    step_material: FootstepMaterial,
    // ピアノ
    piano_bus: Option<GainNode>,
    piano_pedal_down: bool,
    piano_voices: Vec<PianoVoice>,
    // BGM
    current_scene: Option<WbBgmScene>,
    active_voice: Option<BgmVoice>,
    tension_on: bool,
    bgm_was_playing_before_hidden: bool,
    visibility_wired: bool,
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine {
        ctx: None,
        se_bus: None,
        master_bus: None,
        noise_buffer: None,
        settings: WbSoundSettings { bgm: true, se: true },
        settings_loaded: false,
        last_played_at: HashMap::new(),
        recent_se_times: Vec::new(),
        se_pitch: 1.0,
        se_gain: 1.0,
        step_material: FootstepMaterial::Grass,
        piano_bus: None,
        piano_pedal_down: false,
        piano_voices: Vec::new(),
        current_scene: None,
        active_voice: None,
        tension_on: false,
        bgm_was_playing_before_hidden: false,
        visibility_wired: false,
    });
}

thread_local! {
    static NEXT_VOICE_ID: RefCell<u64> = const { RefCell::new(0) };
}

fn local_storage() -> Option<web_sys::Storage> {
    crate::util::window().local_storage().ok().flatten()
}

pub fn load_wb_sound_settings() -> WbSoundSettings {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.settings_loaded {
            return e.settings;
        }
        e.settings_loaded = true;
        if let Some(storage) = local_storage() {
            if let Ok(Some(raw)) = storage.get_item(STORAGE_KEY) {
                if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&raw) {
                    e.settings = WbSoundSettings {
                        bgm: parsed.get("bgm").and_then(|v| v.as_bool()) != Some(false),
                        se: parsed.get("se").and_then(|v| v.as_bool()) != Some(false),
                    };
                }
            }
        }
        e.settings
    })
}

pub fn save_wb_sound_settings(next: WbSoundSettings) {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        e.settings = next;
        e.settings_loaded = true;
    });
    if let Some(storage) = local_storage() {
        let _ = storage.set_item(
            STORAGE_KEY,
            &serde_json::json!({ "bgm": next.bgm, "se": next.se }).to_string(),
        );
    }
    apply_settings();
}

fn ensure_ctx() -> Option<AudioContext> {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.ctx.is_none() {
            let ctx = AudioContext::new().ok()?;
            let master = ctx.create_gain().ok()?;
            master.gain().set_value(1.0);
            let _ = master.connect_with_audio_node(&ctx.destination());
            let se = ctx.create_gain().ok()?;
            se.gain()
                .set_value(if e.settings.se { SE_VOLUME as f32 } else { 0.0 });
            let _ = se.connect_with_audio_node(&master);
            e.master_bus = Some(master);
            e.se_bus = Some(se);
            e.ctx = Some(ctx);
        }
        let ctx = e.ctx.clone().unwrap();
        if ctx.state() == web_sys::AudioContextState::Suspended {
            let _ = ctx.resume();
        }
        Some(ctx)
    })
}

/// 最初のユーザー操作で呼ぶ。Context を作り、場面が決まっていれば BGM を回し始める。
pub fn unlock_wb_audio() {
    load_wb_sound_settings();
    wire_visibility();
    if ensure_ctx().is_none() {
        return;
    }
    let (bgm_on, scene, has_voice) = ENGINE.with(|e| {
        let e = e.borrow();
        (e.settings.bgm, e.current_scene, e.active_voice.is_some())
    });
    if bgm_on {
        if let Some(scene) = scene {
            if !has_voice {
                start_voice(scene);
            }
        }
    }
}

fn apply_settings() {
    let (ctx, se_bus) = ENGINE.with(|e| {
        let e = e.borrow();
        (e.ctx.clone(), e.se_bus.clone())
    });
    let (Some(ctx), Some(se_bus)) = (ctx, se_bus) else {
        return;
    };
    let settings = ENGINE.with(|e| e.borrow().settings);
    let _ = se_bus.gain().set_target_at_time(
        if settings.se { SE_VOLUME as f32 } else { 0.0 },
        ctx.current_time(),
        0.03,
    );
    if settings.bgm {
        let (scene, has_voice) = ENGINE.with(|e| {
            let e = e.borrow();
            (e.current_scene, e.active_voice.is_some())
        });
        if let Some(scene) = scene {
            if !has_voice {
                start_voice(scene);
            }
        }
    } else {
        // 場面は覚えたまま止める（再び ON にしたら同じ場面から再開できる）
        let voice = ENGINE.with(|e| e.borrow_mut().active_voice.take());
        fade_out_voice(voice);
    }
}

/* --- 合成の部品 --- */

struct ToneOpts {
    freq: f64,
    freq_end: Option<f64>,
    dur: f64,
    kind: OscillatorType,
    gain: f64,
    at: f64,
    /// None = SE バス（ゆらぎ適用あり）。Some = 明示バス（BGM 等、ゆらぎなし）。
    dest: Option<AudioNode>,
}

fn tone(opts: ToneOpts) {
    let (ctx, se_bus, se_pitch, se_gain) = ENGINE.with(|e| {
        let e = e.borrow();
        (e.ctx.clone(), e.se_bus.clone(), e.se_pitch, e.se_gain)
    });
    let (Some(ctx), Some(se_bus)) = (ctx, se_bus) else {
        return;
    };
    let is_se = opts.dest.is_none();
    let pitch = if is_se { se_pitch } else { 1.0 };
    let Ok(osc) = ctx.create_oscillator() else {
        return;
    };
    let Ok(g) = ctx.create_gain() else { return };
    osc.set_type(opts.kind);
    let _ = osc
        .frequency()
        .set_value_at_time((opts.freq * pitch).max(20.0) as f32, opts.at);
    if let Some(end) = opts.freq_end {
        let _ = osc
            .frequency()
            .exponential_ramp_to_value_at_time((end * pitch).max(20.0) as f32, opts.at + opts.dur);
    }
    let peak = opts.gain * if is_se { se_gain } else { 1.0 };
    let _ = g.gain().set_value_at_time(0.0001, opts.at);
    let _ = g
        .gain()
        .exponential_ramp_to_value_at_time(peak as f32, opts.at + 0.008);
    let _ = g
        .gain()
        .exponential_ramp_to_value_at_time(0.0001, opts.at + opts.dur);
    let _ = osc.connect_with_audio_node(&g);
    let dest: AudioNode = opts.dest.unwrap_or_else(|| se_bus.clone().into());
    let _ = g.connect_with_audio_node(&dest);
    let _ = osc.start_with_when(opts.at);
    let _ = osc.stop_with_when(opts.at + opts.dur + 0.05);
}

struct NoiseOpts {
    dur: f64,
    gain: f64,
    at: f64,
    kind: BiquadFilterType,
    filter_from: f64,
    filter_to: Option<f64>,
    dest: Option<AudioNode>,
}

#[allow(deprecated)] // stop_with_when は親クラスへ移ったが、バッファソースではこの形が確実
fn noise(opts: NoiseOpts) {
    // ノイズバッファを用意する（1 秒分、白ノイズ）。
    let ready = ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.noise_buffer.is_none() {
            if let Some(ctx) = e.ctx.clone() {
                if let Ok(buf) = ctx.create_buffer(1, ctx.sample_rate() as u32, ctx.sample_rate()) {
                    if let Ok(mut data) = buf.get_channel_data(0) {
                        for v in data.iter_mut() {
                            *v = (js_sys::Math::random() * 2.0 - 1.0) as f32;
                        }
                    }
                    e.noise_buffer = Some(buf);
                }
            }
        }
        e.noise_buffer.is_some()
    });
    if !ready {
        return;
    }
    let (ctx, se_bus, buf, se_pitch, se_gain) = ENGINE.with(|e| {
        let e = e.borrow();
        (
            e.ctx.clone(),
            e.se_bus.clone(),
            e.noise_buffer.clone(),
            e.se_pitch,
            e.se_gain,
        )
    });
    let (Some(ctx), Some(se_bus), Some(buf)) = (ctx, se_bus, buf) else {
        return;
    };
    let Ok(src) = ctx.create_buffer_source() else {
        return;
    };
    src.set_buffer(Some(&buf));
    src.set_loop(true);
    let Ok(filter) = ctx.create_biquad_filter() else {
        return;
    };
    let is_se = opts.dest.is_none();
    let pitch = if is_se { se_pitch } else { 1.0 };
    filter.set_type(opts.kind);
    filter.q().set_value(0.9);
    let _ = filter
        .frequency()
        .set_value_at_time((opts.filter_from * pitch) as f32, opts.at);
    if let Some(to) = opts.filter_to {
        let _ = filter
            .frequency()
            .exponential_ramp_to_value_at_time((to * pitch).max(30.0) as f32, opts.at + opts.dur);
    }
    let Ok(g) = ctx.create_gain() else { return };
    let peak = opts.gain * if is_se { se_gain } else { 1.0 };
    let _ = g.gain().set_value_at_time(0.0001, opts.at);
    let _ = g
        .gain()
        .exponential_ramp_to_value_at_time(peak as f32, opts.at + 0.012);
    let _ = g
        .gain()
        .exponential_ramp_to_value_at_time(0.0001, opts.at + opts.dur);
    let _ = src.connect_with_audio_node(&filter);
    let _ = filter.connect_with_audio_node(&g);
    let dest: AudioNode = opts.dest.unwrap_or_else(|| se_bus.clone().into());
    let _ = g.connect_with_audio_node(&dest);
    let _ = src.start_with_when_and_grain_offset(opts.at, js_sys::Math::random() * 0.4);
    let _ = src.stop_with_when(opts.at + opts.dur + 0.05);
}

/// 打鍵音（マリンバ風）: 三角波＋倍音の短い減衰。BGM のリードは全部これで鳴らす。
fn pluck(freq: f64, at: f64, gain: f64, dest: &AudioNode) {
    tone(ToneOpts {
        freq,
        freq_end: None,
        dur: 0.32,
        kind: OscillatorType::Triangle,
        gain,
        at,
        dest: Some(dest.clone()),
    });
    tone(ToneOpts {
        freq: freq * 2.0,
        freq_end: None,
        dur: 0.16,
        kind: OscillatorType::Sine,
        gain: gain * 0.35,
        at,
        dest: Some(dest.clone()),
    });
}

/* --- SE レシピ（素材の音を作り分ける） --- */

/// 足音の素材ごとのノイズ色。草=土ぼこり、石=硬いコツッ、木=ノック、
/// 雪=柔らかいサクッ、砂=サラッ、水=チャプッ。
fn step_material_noise(m: FootstepMaterial) -> (f64, f64, BiquadFilterType, f64, Option<f64>) {
    // (dur, gain 倍率, フィルタ種別, from, to)
    match m {
        FootstepMaterial::Grass => (0.05, 1.4, BiquadFilterType::Lowpass, 700.0, None),
        FootstepMaterial::Stone => (0.04, 1.1, BiquadFilterType::Bandpass, 1900.0, None),
        FootstepMaterial::Wood => (0.06, 1.2, BiquadFilterType::Bandpass, 950.0, None),
        FootstepMaterial::Snow => (0.09, 1.2, BiquadFilterType::Lowpass, 420.0, None),
        FootstepMaterial::Sand => (0.07, 1.3, BiquadFilterType::Bandpass, 1100.0, None),
        FootstepMaterial::Water => (0.1, 1.2, BiquadFilterType::Bandpass, 900.0, Some(2200.0)),
    }
}

fn se_tone(
    name: WbSeName,
    freq: f64,
    freq_end: Option<f64>,
    dur: f64,
    kind: OscillatorType,
    local: f64,
    at: f64,
) {
    tone(ToneOpts {
        freq,
        freq_end,
        dur,
        kind,
        gain: tier_gain(name, local),
        at,
        dest: None,
    });
}

fn se_noise(
    name: WbSeName,
    dur: f64,
    local: f64,
    at: f64,
    kind: BiquadFilterType,
    from: f64,
    to: Option<f64>,
) {
    noise(NoiseOpts {
        dur,
        gain: tier_gain(name, local),
        at,
        kind,
        filter_from: from,
        filter_to: to,
        dest: None,
    });
}

#[allow(clippy::too_many_arguments)]
fn play_recipe(name: WbSeName, t: f64) {
    use OscillatorType as O;
    use WbSeName::*;
    match name {
        // 木を打つ: 低い木の響き＋繊維のバリッというノイズ
        Chop => {
            se_tone(Chop, 190.0, Some(90.0), 0.1, O::Triangle, 1.4, t);
            se_noise(Chop, 0.09, 1.0, t, BiquadFilterType::Lowpass, 1100.0, None);
        }
        // 石を打つ: 金属っぽい高音の欠け＋硬いノック
        Mine => {
            se_tone(Mine, 2350.0, None, 0.05, O::Square, 0.5, t);
            se_tone(Mine, 320.0, Some(140.0), 0.07, O::Triangle, 1.2, t);
            se_noise(Mine, 0.05, 0.8, t, BiquadFilterType::Highpass, 2800.0, None);
        }
        // 土を耕す: 柔らかい低域ノイズのこすれ
        Till => {
            se_noise(
                Till,
                0.16,
                1.3,
                t,
                BiquadFilterType::Lowpass,
                620.0,
                Some(300.0),
            );
            se_tone(Till, 120.0, Some(70.0), 0.12, O::Sine, 1.0, t);
        }
        // 植える: 土の小さな音＋若葉の2音
        Plant => {
            se_noise(Plant, 0.08, 1.0, t, BiquadFilterType::Lowpass, 800.0, None);
            se_tone(Plant, 660.0, None, 0.09, O::Triangle, 0.8, t + 0.05);
            se_tone(Plant, 880.0, None, 0.12, O::Triangle, 0.8, t + 0.11);
        }
        // 収穫: ペンタの3音アルペジオ
        Harvest => {
            for (i, f) in [523.25, 659.25, 783.99].iter().enumerate() {
                se_tone(
                    Harvest,
                    *f,
                    None,
                    0.14,
                    O::Triangle,
                    1.0,
                    t + i as f64 * 0.055,
                );
            }
        }
        // 設置: 収まるドスッ＋土煙
        Place => {
            se_tone(Place, 165.0, Some(80.0), 0.11, O::Sine, 1.5, t);
            se_noise(Place, 0.09, 0.8, t, BiquadFilterType::Lowpass, 900.0, None);
        }
        // 建築: 木/石のノック2発＋確定音
        Build => {
            se_tone(Build, 210.0, Some(110.0), 0.07, O::Triangle, 1.2, t);
            se_tone(Build, 180.0, Some(95.0), 0.08, O::Triangle, 1.2, t + 0.09);
            se_tone(Build, 523.0, None, 0.12, O::Triangle, 0.7, t + 0.18);
        }
        // 破壊: 破片の散り＋落下
        Debris => {
            se_noise(
                Debris,
                0.18,
                1.2,
                t,
                BiquadFilterType::Bandpass,
                1600.0,
                Some(400.0),
            );
            se_tone(Debris, 240.0, Some(60.0), 0.2, O::Triangle, 1.0, t + 0.02);
        }
        // 水: バンドパスのうねり＋水滴2つ
        Splash => {
            se_noise(
                Splash,
                0.22,
                1.2,
                t,
                BiquadFilterType::Bandpass,
                900.0,
                Some(2400.0),
            );
            se_tone(Splash, 740.0, Some(1180.0), 0.07, O::Sine, 0.6, t + 0.06);
            se_tone(Splash, 620.0, Some(990.0), 0.07, O::Sine, 0.5, t + 0.13);
        }
        // 足音: 素材でノイズ色を変える（tier5）。石と木は短いノック音も重ねる。
        Step => {
            let m = ENGINE.with(|e| e.borrow().step_material);
            let (dur, gmul, kind, from, to) = step_material_noise(m);
            se_noise(Step, dur, gmul, t, kind, from, to);
            if m == FootstepMaterial::Stone {
                se_tone(Step, 1450.0, None, 0.025, O::Square, 0.5, t);
            } else if m == FootstepMaterial::Wood {
                se_tone(Step, 320.0, Some(180.0), 0.05, O::Triangle, 0.9, t);
            }
        }
        // ダッシュ: 風の筋
        Dash => {
            se_noise(
                Dash,
                0.16,
                1.4,
                t,
                BiquadFilterType::Bandpass,
                500.0,
                Some(2100.0),
            );
        }
        // ワープ: 矩形波の速い上昇アルペジオ
        Warp => {
            for (i, f) in [440.0, 587.0, 880.0, 1175.0].iter().enumerate() {
                se_tone(Warp, *f, None, 0.09, O::Square, 0.45, t + i as f64 * 0.045);
            }
        }
        // 消滅: 煙のプフ
        Poof => {
            se_noise(
                Poof,
                0.14,
                1.2,
                t,
                BiquadFilterType::Lowpass,
                1000.0,
                Some(300.0),
            );
        }
        // 振り: 風切り（下がるスイープ）
        Swing => {
            se_noise(
                Swing,
                0.11,
                1.6,
                t,
                BiquadFilterType::Bandpass,
                3200.0,
                Some(700.0),
            );
        }
        // 命中: 芯のある打撃
        Hit => {
            se_tone(Hit, 210.0, Some(65.0), 0.12, O::Triangle, 1.3, t);
            se_noise(Hit, 0.06, 0.8, t, BiquadFilterType::Bandpass, 2400.0, None);
        }
        // 撃破: 打撃＋下降フレーズ＋きらめき
        Kill => {
            se_tone(Kill, 160.0, Some(40.0), 0.3, O::Sine, 1.2, t);
            se_noise(Kill, 0.2, 0.8, t, BiquadFilterType::Lowpass, 900.0, None);
            se_tone(Kill, 784.0, None, 0.1, O::Triangle, 0.6, t + 0.08);
            se_tone(Kill, 1047.0, None, 0.16, O::Triangle, 0.6, t + 0.15);
        }
        // 被弾: 低い矩形のうなり
        Hurt => {
            se_tone(Hurt, 150.0, Some(90.0), 0.16, O::Square, 0.7, t);
        }
        // コイン: 定番の2音
        Coin => {
            se_tone(Coin, 2093.0, None, 0.08, O::Sine, 0.8, t);
            se_tone(Coin, 2637.0, None, 0.14, O::Sine, 0.8, t + 0.05);
        }
        Buy => {
            se_tone(Buy, 2093.0, None, 0.08, O::Sine, 0.8, t);
            se_tone(Buy, 2637.0, None, 0.14, O::Sine, 0.8, t + 0.05);
            se_tone(Buy, 784.0, None, 0.12, O::Triangle, 0.7, t + 0.12);
        }
        Sell => {
            se_tone(Sell, 784.0, None, 0.1, O::Triangle, 0.8, t);
            se_tone(Sell, 2093.0, None, 0.08, O::Sine, 0.7, t + 0.09);
            se_tone(Sell, 2637.0, None, 0.13, O::Sine, 0.7, t + 0.14);
        }
        // 合成: ノック＋完成のプラック
        Craft => {
            se_tone(Craft, 200.0, Some(110.0), 0.07, O::Triangle, 1.2, t);
            se_tone(Craft, 659.0, None, 0.12, O::Triangle, 0.8, t + 0.09);
            se_tone(Craft, 880.0, None, 0.16, O::Triangle, 0.8, t + 0.17);
        }
        Open => {
            se_tone(Open, 587.0, None, 0.07, O::Triangle, 1.0, t);
            se_tone(Open, 880.0, None, 0.1, O::Triangle, 0.9, t + 0.05);
        }
        Close => {
            se_tone(Close, 880.0, None, 0.06, O::Triangle, 1.0, t);
            se_tone(Close, 587.0, None, 0.09, O::Triangle, 0.9, t + 0.04);
        }
        Click => {
            se_tone(Click, 1050.0, None, 0.035, O::Square, 0.7, t);
        }
        Error => {
            se_tone(Error, 165.0, None, 0.11, O::Square, 0.6, t);
            se_tone(Error, 165.0, None, 0.15, O::Square, 0.6, t + 0.14);
        }
        // 成功ジングル: ペンタ4音
        Success => {
            for (i, f) in [523.25, 659.25, 783.99, 1046.5].iter().enumerate() {
                se_tone(
                    Success,
                    *f,
                    None,
                    0.18,
                    O::Triangle,
                    0.8,
                    t + i as f64 * 0.07,
                );
            }
        }
        // 楽器の単音（ピアノ等）: 基音 C5 を pitch でずらして音階にする。
        Note => {
            se_tone(Note, 523.25, None, 0.5, O::Triangle, 1.1, t);
            se_tone(Note, 523.25 * 2.0, None, 0.25, O::Sine, 0.4, t);
            se_tone(Note, 523.25 * 3.0, None, 0.12, O::Sine, 0.15, t);
        }
    }
}

#[derive(Default, Clone, Copy)]
pub struct WbSeOptions {
    /// ピッチ倍率（未指定は se_variation のゆらぎ）。
    pub pitch: Option<f64>,
    /// ゲイン倍率（未指定は se_variation のゆらぎ）。
    pub gain: Option<f64>,
    /// 音源までの距離（タイル、チェビシェフ）。遠いほど小さく聞こえる。
    pub distance: Option<f64>,
    /// 足音の素材（step のみ）。
    pub material: Option<FootstepMaterial>,
}

pub fn play_wb_se(name: WbSeName, opts: WbSeOptions) {
    load_wb_sound_settings();
    let now = crate::util::window()
        .performance()
        .map(|p| p.now())
        .unwrap_or(0.0);
    let proceed = ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if !e.settings.se || e.ctx.is_none() || e.se_bus.is_none() {
            return false;
        }
        if let Some(min_interval) = se_min_interval_ms(name) {
            let last = e.last_played_at.get(&name).copied().unwrap_or(0.0);
            if now - last < min_interval {
                return false;
            }
            e.last_played_at.insert(name, now);
        }
        // 同時発音の整理: 短い窓に詰め込みすぎたら tier 4 以下を落とす。
        while e
            .recent_se_times
            .first()
            .map(|t0| now - t0 > SE_BURST_WINDOW_MS)
            .unwrap_or(false)
        {
            e.recent_se_times.remove(0);
        }
        if e.recent_se_times.len() >= SE_BURST_MAX && se_tier(name) >= 4 {
            return false;
        }
        e.recent_se_times.push(now);
        let variation = se_variation();
        e.se_pitch = opts.pitch.unwrap_or(variation.0);
        e.se_gain = opts.gain.unwrap_or(variation.1) * distance_gain(opts.distance.unwrap_or(0.0));
        if name == WbSeName::Step {
            e.step_material = opts.material.unwrap_or(FootstepMaterial::Grass);
        }
        true
    });
    if !proceed {
        return;
    }
    let at = ENGINE.with(|e| e.borrow().ctx.as_ref().map(|c| c.current_time() + 0.01));
    if let Some(at) = at {
        play_recipe(name, at);
    }
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        e.se_pitch = 1.0;
        e.se_gain = 1.0;
    });
}

/// 素材別足音。素材は footstep_material_for で決めて渡す。
pub fn play_wb_step(material: FootstepMaterial) {
    play_wb_se(
        WbSeName::Step,
        WbSeOptions {
            material: Some(material),
            ..Default::default()
        },
    );
}

/* --- ピアノ専用バス: リバーブ（生成インパルスのコンボルバ）＋サステインペダル --- */

fn ensure_piano_bus() -> Option<GainNode> {
    ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.piano_bus.is_some() {
            return e.piano_bus.clone();
        }
        let ctx = e.ctx.clone()?;
        let se_bus = e.se_bus.clone()?;
        let bus = ctx.create_gain().ok()?;
        bus.gain().set_value(0.9);
        let _ = bus.connect_with_audio_node(&se_bus);
        // リバーブ: 指数減衰ノイズのインパルス応答をその場で生成する（アセットなし）。
        let rate = ctx.sample_rate();
        let len = ((rate * PIANO_REVERB_SECONDS as f32) as usize).max(1);
        if let Ok(ir) = ctx.create_buffer(2, len as u32, rate) {
            for ch in 0..2 {
                if let Ok(mut data) = ir.get_channel_data(ch) {
                    for (i, v) in data.iter_mut().enumerate() {
                        *v = ((js_sys::Math::random() * 2.0 - 1.0)
                            * (1.0 - i as f64 / len as f64).powf(2.6))
                            as f32;
                    }
                }
            }
            if let Ok(conv) = ConvolverNode::new(&ctx) {
                conv.set_buffer(Some(&ir));
                let wet = ctx.create_gain().ok()?;
                wet.gain().set_value(PIANO_REVERB_WET as f32);
                let _ = bus.connect_with_audio_node(&conv);
                let _ = conv.connect_with_audio_node(&wet);
                let _ = wet.connect_with_audio_node(&se_bus);
            }
        }
        e.piano_bus = Some(bus.clone());
        Some(bus)
    })
}

fn piano_decay_seconds() -> f64 {
    ENGINE.with(|e| {
        if e.borrow().piano_pedal_down {
            PIANO_PEDAL_DECAY_SECONDS
        } else {
            PIANO_DECAY_SECONDS
        }
    })
}

/// ピアノの1音（基音＋倍音2つ、note レシピと同じ配分）を専用バスで鳴らす。
fn piano_note(freq: f64, at: f64) {
    let Some(bus) = ensure_piano_bus() else {
        return;
    };
    let ctx = ENGINE.with(|e| e.borrow().ctx.clone());
    let Some(ctx) = ctx else { return };
    let Ok(g) = ctx.create_gain() else { return };
    let _ = g.gain().set_value_at_time(0.0001, at);
    let _ = g
        .gain()
        .exponential_ramp_to_value_at_time(tier_gain(WbSeName::Note, 1.1) as f32, at + 0.008);
    let _ = g
        .gain()
        .exponential_ramp_to_value_at_time(0.0001, at + piano_decay_seconds());
    let _ = g.connect_with_audio_node(&bus);
    let mut oscs = Vec::new();
    let partials: [(f64, OscillatorType, f64); 3] = [
        (1.0, OscillatorType::Triangle, 1.0),
        (2.0, OscillatorType::Sine, 0.36),
        (3.0, OscillatorType::Sine, 0.14),
    ];
    for (mult, kind, ratio) in partials {
        let Ok(osc) = ctx.create_oscillator() else {
            continue;
        };
        osc.set_type(kind);
        osc.frequency().set_value((freq * mult) as f32);
        if let Ok(og) = ctx.create_gain() {
            og.gain().set_value(ratio as f32);
            let _ = osc.connect_with_audio_node(&og);
            let _ = og.connect_with_audio_node(&g);
        }
        let _ = osc.start_with_when(at);
        let _ = osc.stop_with_when(at + PIANO_PEDAL_DECAY_SECONDS + 0.1);
        oscs.push(osc);
    }
    ENGINE.with(|e| {
        e.borrow_mut()
            .piano_voices
            .push(PianoVoice { gain: g, oscs })
    });
}

/// サステインペダルの ON/OFF。踏んでいる間は鳴っている音の減衰が伸び、
/// 離すと残っている音はダンパーで短く止まる。パネルが閉じたら必ず OFF に戻す。
pub fn set_piano_pedal(down: bool) {
    let ctx = ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.piano_pedal_down == down {
            return None;
        }
        e.piano_pedal_down = down;
        e.ctx.clone()
    });
    let Some(ctx) = ctx else { return };
    let now = ctx.current_time();
    let voices: Vec<(GainNode, Vec<OscillatorNode>)> = ENGINE.with(|e| {
        e.borrow()
            .piano_voices
            .iter()
            .map(|v| (v.gain.clone(), v.oscs.clone()))
            .collect()
    });
    for (gain, oscs) in voices {
        let param = gain.gain();
        let cur = param.value().max(0.0001) as f64;
        let _ = param.cancel_scheduled_values(now);
        let _ = param.set_value_at_time(cur as f32, now);
        if down {
            let _ =
                param.exponential_ramp_to_value_at_time(0.0001, now + PIANO_PEDAL_DECAY_SECONDS);
        } else {
            let _ = param.exponential_ramp_to_value_at_time(0.0001, now + 0.35);
            for osc in oscs {
                let _ = osc.stop_with_when(now + 0.45);
            }
        }
    }
}

/// ペダルを踏んでいるか（テスト/表示用）。
pub fn piano_pedal_is_down() -> bool {
    ENGINE.with(|e| e.borrow().piano_pedal_down)
}

/// ピアノの音（半音オフセット列、C5=0）。和音と速い連打のために play_wb_se の
/// 名前単位スロットルを通さず、専用バス（リバーブ＋ペダル）で鳴らす。
pub fn play_piano_notes(semitones: &[i32]) {
    load_wb_sound_settings();
    let ok = ENGINE.with(|e| {
        let e = e.borrow();
        e.settings.se && e.ctx.is_some() && e.se_bus.is_some()
    });
    if !ok {
        return;
    }
    let notes: Vec<i32> = semitones
        .iter()
        .copied()
        .filter(|n| (-24..=24).contains(n))
        .take(12)
        .collect();
    if notes.is_empty() {
        return;
    }
    let at = ENGINE.with(|e| e.borrow().ctx.as_ref().map(|c| c.current_time() + 0.01));
    if let Some(at) = at {
        for n in notes {
            piano_note(523.25 * 2f64.powf(n as f64 / 12.0), at);
        }
    }
}

/* --- BGM シーケンサ（決定的ループ、ルックアヘッド方式） --- */

fn schedule_step(track: &WbBgmTrack, step: usize, at: f64, dest: &AudioNode, tension: bool) {
    if let Some(bass_semi) = track.bass[step] {
        tone(ToneOpts {
            freq: semitone_freq(track.root / 2.0, bass_semi as f64),
            freq_end: None,
            dur: 0.34,
            kind: OscillatorType::Triangle,
            gain: 0.16,
            at,
            dest: Some(dest.clone()),
        });
    }
    if let Some(lead_degree) = track.lead[step] {
        pluck(degree_freq(track, lead_degree as f64, 0.0), at, 0.14, dest);
    }
    if track.hat[step] {
        noise(NoiseOpts {
            dur: 0.03,
            gain: 0.028,
            at,
            kind: BiquadFilterType::Highpass,
            filter_from: 6500.0,
            filter_to: None,
            dest: Some(dest.clone()),
        });
    }
    if track.kick[step] {
        tone(ToneOpts {
            freq: 120.0,
            freq_end: Some(42.0),
            dur: 0.12,
            kind: OscillatorType::Sine,
            gain: 0.2,
            at,
            dest: Some(dest.clone()),
        });
    }
    // 緊張レイヤー: 1小節に2打の低い心拍（lub-dub）。曲そのものは変えない。
    if tension {
        if step.is_multiple_of(8) {
            tone(ToneOpts {
                freq: 92.0,
                freq_end: Some(44.0),
                dur: 0.16,
                kind: OscillatorType::Sine,
                gain: 0.2,
                at,
                dest: Some(dest.clone()),
            });
        } else if step % 8 == 3 {
            tone(ToneOpts {
                freq: 82.0,
                freq_end: Some(40.0),
                dur: 0.13,
                kind: OscillatorType::Sine,
                gain: 0.14,
                at,
                dest: Some(dest.clone()),
            });
        }
    }
}

fn start_voice(scene: WbBgmScene) {
    let prepared = ENGINE.with(|e| {
        let e = e.borrow();
        let ctx = e.ctx.clone()?;
        let master = e.master_bus.clone()?;
        let gain = ctx.create_gain().ok()?;
        gain.gain().set_value(0.0);
        let _ = gain.connect_with_audio_node(&master);
        Some((ctx, gain))
    });
    let Some((ctx, gain)) = prepared else {
        return;
    };
    let track = bgm_track(scene);
    let step_sec = 60.0 / track.bpm / 2.0;
    // シーケンサのタイマー: 110ms ごとにルックアヘッドでステップを予約する。
    let gain_for_timer = gain.clone();
    let voice_id = NEXT_VOICE_ID.with(|n| {
        let mut n = n.borrow_mut();
        *n += 1;
        *n
    });
    let cb = Closure::wrap(Box::new(move || {
        let Some(ctx) = ENGINE.with(|e| e.borrow().ctx.clone()) else {
            return;
        };
        let now = ctx.current_time();
        ENGINE.with(|e| {
            let mut e = e.borrow_mut();
            // この声が現役でなければ何もしない（フェードアウト済み）。
            let is_active = e
                .active_voice
                .as_ref()
                .map(|v| v.id == voice_id)
                .unwrap_or(false);
            if !is_active {
                return;
            }
            let tension = e.tension_on;
            let voice = e.active_voice.as_mut().unwrap();
            // タイマーが遅れた分は飛ばす（過去のステップを束で鳴らさない）。
            if voice.next_step_at < now - step_sec {
                let missed = ((now - voice.next_step_at) / step_sec).ceil() as i64;
                voice.step += missed;
                voice.next_step_at += missed as f64 * step_sec;
            }
            while voice.next_step_at < now + 0.28 {
                let step = (voice.step % BGM_STEPS as i64) as usize;
                let at = voice.next_step_at;
                schedule_step(track, step, at, &gain_for_timer.clone().into(), tension);
                voice.step += 1;
                voice.next_step_at += step_sec;
            }
        });
    }) as Box<dyn FnMut()>);
    let timer_id = crate::util::window()
        .set_interval_with_callback_and_timeout_and_arguments_0(cb.as_ref().unchecked_ref(), 110)
        .unwrap_or(0);
    cb.forget();
    let _ = gain.gain().set_target_at_time(
        BGM_VOLUME as f32,
        ctx.current_time(),
        BGM_CROSSFADE_MS / 3000.0,
    );
    ENGINE.with(|e| {
        e.borrow_mut().active_voice = Some(BgmVoice {
            id: voice_id,
            scene,
            gain,
            timer_id,
            step: 0,
            next_step_at: ctx.current_time() + 0.06,
        });
    });
}

fn fade_out_voice(voice: Option<BgmVoice>) {
    let Some(voice) = voice else { return };
    if voice.timer_id != 0 {
        crate::util::window().clear_interval_with_handle(voice.timer_id);
    }
    let ctx = ENGINE.with(|e| e.borrow().ctx.clone());
    if let Some(ctx) = ctx {
        let _ = voice.gain.gain().set_target_at_time(
            0.0,
            ctx.current_time(),
            BGM_CROSSFADE_MS / 3000.0,
        );
    }
    // フェードが終わったらバスを外す。
    let gain = voice.gain.clone();
    let cb = Closure::once_into_js(move || {
        let _ = gain.disconnect();
    });
    let _ = crate::util::window().set_timeout_with_callback_and_timeout_and_arguments_0(
        cb.unchecked_ref(),
        (BGM_CROSSFADE_MS + 400.0) as i32,
    );
}

pub fn stop_wb_bgm() {
    let voice = ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        e.current_scene = None;
        e.active_voice.take()
    });
    fade_out_voice(voice);
}

/// 場面を切り替える。同じ場面なら何もしない。None で停止。
/// 旧声を絞りつつ新声を上げるクロスフェード。
pub fn set_wb_bgm_scene(scene: Option<WbBgmScene>) {
    load_wb_sound_settings();
    let current = ENGINE.with(|e| e.borrow().current_scene);
    if scene == current {
        return;
    }
    let Some(scene) = scene else {
        stop_wb_bgm();
        return;
    };
    ENGINE.with(|e| e.borrow_mut().current_scene = Some(scene));
    let ready = ENGINE.with(|e| {
        let e = e.borrow();
        e.settings.bgm && e.ctx.is_some() && e.master_bus.is_some()
    });
    if !ready {
        return;
    }
    let old = ENGINE.with(|e| e.borrow_mut().active_voice.take());
    fade_out_voice(old);
    start_voice(scene);
}

/// 現在の BGM 場面（テスト/表示用）。
pub fn current_wb_bgm_scene() -> Option<WbBgmScene> {
    ENGINE.with(|e| e.borrow().current_scene)
}

/// 緊張レイヤーの ON/OFF。次のステップから心拍が重なる。
pub fn set_wb_bgm_tension(on: bool) {
    ENGINE.with(|e| e.borrow_mut().tension_on = on);
}

/// 緊張レイヤーが今 ON か（テスト/表示用）。
pub fn current_wb_bgm_tension() -> bool {
    ENGINE.with(|e| e.borrow().tension_on)
}

/// 非表示タブでは BGM を止め、戻ったらミュートでなければ再開する。
fn wire_visibility() {
    let need = ENGINE.with(|e| {
        let mut e = e.borrow_mut();
        if e.visibility_wired {
            false
        } else {
            e.visibility_wired = true;
            true
        }
    });
    if !need {
        return;
    }
    let doc = crate::util::document();
    let cb = Closure::wrap(Box::new(move || {
        let doc = crate::util::document();
        if doc.hidden() {
            let voice = ENGINE.with(|e| {
                let mut e = e.borrow_mut();
                e.bgm_was_playing_before_hidden = e.active_voice.is_some();
                e.active_voice.take()
            });
            fade_out_voice(voice);
        } else {
            let resume = ENGINE.with(|e| {
                let mut e = e.borrow_mut();
                let was = e.bgm_was_playing_before_hidden;
                e.bgm_was_playing_before_hidden = false;
                was && e.settings.bgm && e.current_scene.is_some() && e.ctx.is_some()
            });
            if resume {
                if let Some(scene) = current_wb_bgm_scene() {
                    start_voice(scene);
                }
            }
        }
    }) as Box<dyn FnMut()>);
    let _ = doc.add_event_listener_with_callback("visibilitychange", cb.as_ref().unchecked_ref());
    cb.forget();
}

// ---------------------------------------------------------------------------
// ジュークボックス専用オーディオ（原本 WorldBoxJukeboxPanel の AudioContext）。
// パネルを開いている間だけ生きる独立コンテキストで、閉じたら close する。
// ---------------------------------------------------------------------------

pub struct JukeAudio {
    ctx: AudioContext,
}

impl JukeAudio {
    pub fn new() -> Option<JukeAudio> {
        AudioContext::new().ok().map(|ctx| JukeAudio { ctx })
    }

    /// 1 音鳴らす（oscillator + gain エンベロープ、0.28 秒）。
    pub fn play_note(&self, freq: f64, wave: &str) {
        let t = self.ctx.current_time();
        let Ok(osc) = self.ctx.create_oscillator() else {
            return;
        };
        osc.set_type(match wave {
            "square" => web_sys::OscillatorType::Square,
            "triangle" => web_sys::OscillatorType::Triangle,
            "sawtooth" => web_sys::OscillatorType::Sawtooth,
            _ => web_sys::OscillatorType::Sine,
        });
        osc.frequency().set_value(freq as f32);
        let Ok(gain) = self.ctx.create_gain() else {
            return;
        };
        let param = gain.gain();
        let _ = param.set_value_at_time(0.0001, t);
        let _ = param.exponential_ramp_to_value_at_time(0.16, t + 0.02);
        let _ = param.exponential_ramp_to_value_at_time(0.0001, t + 0.28);
        let _ = osc.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&self.ctx.destination());
        let _ = osc.start_with_when(t);
        let _ = osc.stop_with_when(t + 0.3);
    }

    pub fn close(self) {
        let _ = self.ctx.close();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scene_priority() {
        assert_eq!(bgm_scene_for("world", 0.0, true), WbBgmScene::Casino);
        assert_eq!(bgm_scene_for("cave:1", 0.0, false), WbBgmScene::Cave);
        assert_eq!(bgm_scene_for("dungeon:2", 0.9, false), WbBgmScene::Dungeon);
        assert_eq!(bgm_scene_for("ruins:3", 0.0, false), WbBgmScene::Ruins);
        assert_eq!(bgm_scene_for("lobby", 0.9, false), WbBgmScene::Lobby);
        assert_eq!(bgm_scene_for("tent", 0.9, false), WbBgmScene::Lobby);
        assert_eq!(bgm_scene_for("world", 0.9, false), WbBgmScene::FieldNight);
        assert_eq!(bgm_scene_for("world", 0.5, false), WbBgmScene::FieldDay);
    }

    #[test]
    fn tracks_shape() {
        for scene in [
            WbBgmScene::FieldDay,
            WbBgmScene::FieldNight,
            WbBgmScene::Lobby,
            WbBgmScene::Casino,
            WbBgmScene::Cave,
            WbBgmScene::Dungeon,
            WbBgmScene::Ruins,
        ] {
            let t = bgm_track(scene);
            assert_eq!(t.bass.len(), BGM_STEPS, "{}", scene.as_str());
            assert_eq!(t.lead.len(), BGM_STEPS, "{}", scene.as_str());
            assert_eq!(t.hat.len(), BGM_STEPS, "{}", scene.as_str());
            assert_eq!(t.kick.len(), BGM_STEPS, "{}", scene.as_str());
        }
        // 夜が一番静か（原本の検証観点）。
        let night = lead_note_count(bgm_track(WbBgmScene::FieldNight));
        assert!(night <= lead_note_count(bgm_track(WbBgmScene::FieldDay)));
        assert!(night <= lead_note_count(bgm_track(WbBgmScene::Casino)));
        // カジノのベースは全バーで鳴る。
        assert_eq!(
            bgm_track(WbBgmScene::Casino)
                .bass
                .iter()
                .filter(|b| b.is_some())
                .count(),
            16
        );
    }

    #[test]
    fn tracks_match_oracle() {
        // 原本 sound.ts を Node で実行して得たオラクル値（lead 配列）。
        let cases: [(WbBgmScene, [Option<i32>; 32]); 7] = [
            (
                WbBgmScene::FieldDay,
                [
                    Some(4),
                    None,
                    Some(2),
                    None,
                    Some(3),
                    None,
                    Some(2),
                    None,
                    Some(1),
                    None,
                    Some(2),
                    None,
                    Some(3),
                    None,
                    None,
                    None,
                    Some(4),
                    None,
                    Some(5),
                    None,
                    Some(4),
                    Some(3),
                    Some(2),
                    None,
                    Some(3),
                    None,
                    Some(2),
                    None,
                    Some(1),
                    None,
                    Some(0),
                    None,
                ],
            ),
            (
                WbBgmScene::FieldNight,
                [
                    Some(4),
                    None,
                    None,
                    None,
                    Some(3),
                    None,
                    None,
                    None,
                    Some(2),
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(4),
                    None,
                    None,
                    None,
                    Some(5),
                    None,
                    Some(4),
                    None,
                    Some(3),
                    None,
                    None,
                    None,
                    Some(2),
                    None,
                    None,
                    None,
                ],
            ),
            (
                WbBgmScene::Lobby,
                [
                    Some(2),
                    None,
                    Some(3),
                    None,
                    Some(4),
                    None,
                    None,
                    None,
                    Some(3),
                    None,
                    Some(2),
                    None,
                    Some(1),
                    None,
                    Some(2),
                    None,
                    Some(2),
                    None,
                    Some(3),
                    None,
                    Some(4),
                    None,
                    Some(5),
                    None,
                    Some(4),
                    None,
                    Some(3),
                    None,
                    Some(2),
                    None,
                    None,
                    None,
                ],
            ),
            (
                WbBgmScene::Cave,
                [
                    Some(4),
                    None,
                    None,
                    None,
                    Some(3),
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(2),
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(3),
                    None,
                    None,
                    None,
                    Some(4),
                    None,
                    None,
                    Some(5),
                    None,
                    None,
                    None,
                    None,
                    Some(2),
                    None,
                    None,
                    None,
                ],
            ),
            (
                WbBgmScene::Dungeon,
                [
                    Some(4),
                    None,
                    Some(4),
                    None,
                    Some(3),
                    None,
                    Some(2),
                    None,
                    Some(4),
                    None,
                    None,
                    None,
                    Some(5),
                    None,
                    Some(4),
                    Some(3),
                    Some(2),
                    None,
                    Some(2),
                    None,
                    Some(3),
                    None,
                    Some(4),
                    None,
                    None,
                    None,
                    Some(3),
                    None,
                    Some(2),
                    None,
                    None,
                    None,
                ],
            ),
            (
                WbBgmScene::Ruins,
                [
                    Some(4),
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(3),
                    None,
                    None,
                    None,
                    Some(2),
                    None,
                    None,
                    None,
                    None,
                    None,
                    Some(5),
                    None,
                    None,
                    None,
                    Some(4),
                    None,
                    None,
                    None,
                    Some(3),
                    None,
                    None,
                    None,
                    Some(2),
                    None,
                    None,
                    None,
                ],
            ),
            (
                WbBgmScene::Casino,
                [
                    Some(4),
                    Some(3),
                    Some(4),
                    None,
                    Some(5),
                    Some(4),
                    Some(3),
                    None,
                    Some(2),
                    Some(3),
                    Some(4),
                    None,
                    Some(3),
                    Some(2),
                    Some(1),
                    None,
                    Some(4),
                    Some(3),
                    Some(4),
                    None,
                    Some(5),
                    Some(6),
                    Some(5),
                    Some(4),
                    Some(3),
                    None,
                    Some(2),
                    None,
                    Some(1),
                    None,
                    Some(0),
                    None,
                ],
            ),
        ];
        for (scene, lead) in cases {
            assert_eq!(bgm_track(scene).lead, lead, "{}", scene.as_str());
        }
        // 洞窟のベースは 2 バー分のみ（barRoots が 2 つ）。
        let cave_bass = bgm_track(WbBgmScene::Cave).bass;
        assert!(cave_bass[16..].iter().all(|b| b.is_none()));
        assert_eq!(cave_bass[0], Some(0));
        assert_eq!(cave_bass[8], Some(3));
    }

    #[test]
    fn freq_math() {
        assert!((semitone_freq(440.0, 12.0) - 880.0).abs() < 1e-9);
        assert!((semitone_freq(440.0, 0.0) - 440.0).abs() < 1e-9);
        let t = bgm_track(WbBgmScene::FieldDay);
        assert!((degree_freq(t, 0.0, 0.0) - 261.63).abs() < 1e-9);
        // 範囲外は端に丸める。
        assert!((degree_freq(t, 999.0, 0.0) - degree_freq(t, 10.0, 0.0)).abs() < 1e-9);
    }

    #[test]
    fn tiers_and_intervals() {
        assert_eq!(se_tier(WbSeName::Kill), 1);
        assert_eq!(se_tier(WbSeName::Step), 5);
        assert_eq!(se_tier_gain(1), 0.22);
        assert_eq!(se_min_interval_ms(WbSeName::Step), Some(110.0));
        assert_eq!(se_min_interval_ms(WbSeName::Chop), None);
        assert_eq!(se_for_fx_burst("death"), WbSeName::Kill);
        assert_eq!(se_for_fx_burst("spawn"), WbSeName::Poof);
        assert_eq!(se_for_fx_burst("chop"), WbSeName::Chop);
    }

    #[test]
    fn distance_and_material() {
        assert_eq!(distance_gain(0.0), 1.0);
        assert_eq!(distance_gain(-3.0), 1.0);
        assert_eq!(distance_gain(12.0), SE_DISTANCE_MIN_GAIN);
        assert_eq!(distance_gain(100.0), SE_DISTANCE_MIN_GAIN);
        assert!((distance_gain(6.0) - 0.5).abs() < 1e-9);
        assert_eq!(
            footstep_material_for(Some("snowfield"), Some("world"), false),
            FootstepMaterial::Snow
        );
        assert_eq!(
            footstep_material_for(Some("grass"), Some("world"), true),
            FootstepMaterial::Water
        );
        assert_eq!(
            footstep_material_for(None, Some("tent"), false),
            FootstepMaterial::Wood
        );
        assert_eq!(
            footstep_material_for(None, Some("dungeon:x"), false),
            FootstepMaterial::Stone
        );
        assert_eq!(
            footstep_material_for(Some("beach"), Some("world"), false),
            FootstepMaterial::Sand
        );
    }

    #[test]
    fn tension_rule() {
        assert!(tension_for(true, 1.0));
        assert!(tension_for(false, 0.25));
        assert!(!tension_for(false, 0.26));
    }
}
