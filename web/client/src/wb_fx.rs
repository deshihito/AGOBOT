//! パーティクル基盤・天候ブレンド・大気ティント・光のゆらぎ（純粋ロジック）。
//!
//! 原本: deshihito/BOT web/lib/worldbox/fx.ts（環境粒・天候）+
//! visual-fx.ts の atmosphereTintFor / placedLightGlowColor +
//! anim.ts の flickerNoise / torchLightFlicker。
//! バースト系（行為への払い戻し）は行為そのものが後続バッチのため、
//! ここでは環境粒と出現ポップだけを移植する。

use crate::wb_daynight::weather_at;
use crate::wb_mapgen::{T_SNOW, T_SNOW_TREE};

// ---------------------------------------------------------------- パーティクル

/// パーティクル1粒（fx.ts の FxParticle）。
#[derive(Debug, Clone, PartialEq)]
pub struct FxParticle {
    pub x: f64,
    pub y: f64,
    pub vx: f64,
    pub vy: f64,
    pub age: f64,
    pub life: f64,
    pub size: f64,
    pub gravity: f64,
    pub drag: f64,
    pub rot: f64,
    pub vrot: f64,
    /// "chip" | "spark" | "drop" | "ring" | "puff" | "leaf" | "snow" | "glow"
    pub shape: &'static str,
    pub color: &'static str,
}

/// パーティクル系（決定的シードつき）。
#[derive(Debug, Clone)]
pub struct FxSystem {
    pub particles: Vec<FxParticle>,
    pub cap: usize,
    pub rng_state: i32,
    pub intensity: f64,
}

/// 同時パーティクル上限。
pub const FX_CAP: usize = 260;

pub fn create_fx_system(seed: i32) -> FxSystem {
    FxSystem {
        particles: Vec::new(),
        cap: FX_CAP.max(8),
        rng_state: seed,
        intensity: 1.0,
    }
}

/// 決定的乱数（mulberry32 系、fx.ts の fxRand）。
/// JS の >>> （符号なしシフト）と imul（32bit 折り返し乗算）を u32 で再現する。
pub fn fx_rand(sys: &mut FxSystem) -> f64 {
    sys.rng_state = sys.rng_state.wrapping_add(0x6d2b79f5);
    let s = sys.rng_state as u32;
    let mut t = (s ^ (s >> 15)).wrapping_mul(1 | s);
    t = t.wrapping_add((t ^ (t >> 7)).wrapping_mul(61 | t)) ^ t;
    ((t ^ (t >> 14)) as f64) / 4294967296.0
}

/// 粒の残り割合（1=生まれたて、0=消滅直前）。
pub fn fx_life_ratio(p: &FxParticle) -> f64 {
    if p.life <= 0.0 {
        return 0.0;
    }
    (1.0 - p.age / p.life).clamp(0.0, 1.0)
}

fn push_particle(sys: &mut FxSystem, p: FxParticle) {
    if sys.particles.len() >= sys.cap {
        // 上限では一番古い（残り割合が小さい）粒から捨てる。
        let mut worst = 0usize;
        let mut worst_ratio = f64::INFINITY;
        for (i, q) in sys.particles.iter().enumerate() {
            let r = fx_life_ratio(q);
            if r < worst_ratio {
                worst_ratio = r;
                worst = i;
            }
        }
        sys.particles.remove(worst);
    }
    sys.particles.push(p);
}

/// 粒を1ステップ進める。寿命が尽きた粒は除く。
pub fn step_fx(sys: &mut FxSystem, dt: f64) {
    if dt <= 0.0 {
        return;
    }
    let d = dt.min(0.05);
    let mut i = sys.particles.len();
    while i > 0 {
        i -= 1;
        let remove = {
            let p = &mut sys.particles[i];
            p.age += d;
            if p.age >= p.life {
                true
            } else {
                let drag_k = (1.0 - p.drag * d).max(0.0);
                p.vx *= drag_k;
                p.vy = p.vy * drag_k + p.gravity * d;
                p.x += p.vx * d;
                p.y += p.vy * d;
                p.rot += p.vrot * d;
                false
            }
        };
        if remove {
            sys.particles.remove(i);
        }
    }
}

// ---------------------------------------------------------------- 環境粒

struct AmbientSpec {
    colors: &'static [&'static str],
    size: (f64, f64),
    life: (f64, f64),
    fall: (f64, f64),
    sway: f64,
    shape: &'static str,
}

fn ambient_spec(kind: &str) -> AmbientSpec {
    match kind {
        "snow" => AmbientSpec {
            colors: &["#ffffff", "#e8f1f7"],
            size: (0.03, 0.07),
            life: (1.6, 2.8),
            fall: (0.5, 0.9),
            sway: 0.5,
            shape: "snow",
        },
        "leaf" => AmbientSpec {
            colors: &["#69b84a", "#3e7d2c", "#a8c256"],
            size: (0.05, 0.1),
            life: (1.4, 2.4),
            fall: (0.35, 0.65),
            sway: 0.8,
            shape: "leaf",
        },
        "rain" => AmbientSpec {
            colors: &["#7cc0e8", "#a8d4f0", "#3a7cb4"],
            size: (0.03, 0.06),
            life: (0.9, 1.4),
            fall: (7.0, 10.0),
            sway: 0.4,
            shape: "spark",
        },
        "firefly" => AmbientSpec {
            colors: &["#d8ffb0", "#aef29a"],
            size: (0.03, 0.055),
            life: (1.6, 2.6),
            fall: (-0.05, 0.05),
            sway: 0.6,
            shape: "glow",
        },
        _ => AmbientSpec {
            // pollen
            colors: &["#fff3b0", "#ffe98a"],
            size: (0.02, 0.045),
            life: (1.8, 3.0),
            fall: (0.06, 0.16),
            sway: 0.35,
            shape: "glow",
        },
    }
}

/// その場所で漂う環境粒の種類。優先順位は 雪 > 森 > 夜 > 花粉。
pub fn ambient_kind_for(tile: i64, is_tree: bool, night: f64) -> &'static str {
    if tile == T_SNOW || tile == T_SNOW_TREE {
        return "snow";
    }
    if is_tree {
        return "leaf";
    }
    if night > 0.45 {
        return "firefly";
    }
    "pollen"
}

/// 天候つきの環境粒の種類。優先順位は 雪 > 雨 > 森 > 夜 > 花粉。
/// （エンジン側の発生規則は worldbox.rs が持ち、こちらは視覚効果側の
/// 分類として残す。）
#[allow(dead_code)]
pub fn weather_ambient_kind(weather: &str, tile: i64, is_tree: bool, night: f64) -> &'static str {
    if tile == T_SNOW || tile == T_SNOW_TREE {
        return "snow";
    }
    if weather == "rain" {
        return "rain";
    }
    ambient_kind_for(tile, is_tree, night)
}

/// 画面範囲 [x0,x1]×[y0,∞) の上辺付近に環境粒を1つ出す。
pub fn spawn_ambient(sys: &mut FxSystem, kind: &str, x0: f64, x1: f64, y0: f64) {
    if sys.intensity <= 0.0 {
        return;
    }
    let spec = ambient_spec(kind);
    let x = x0 + fx_rand(sys) * (x1 - x0).max(0.1);
    let vx = (fx_rand(sys) - 0.5) * spec.sway;
    let vy = spec.fall.0 + fx_rand(sys) * (spec.fall.1 - spec.fall.0);
    let life = spec.life.0 + fx_rand(sys) * (spec.life.1 - spec.life.0);
    let size = spec.size.0 + fx_rand(sys) * (spec.size.1 - spec.size.0);
    let rot = fx_rand(sys) * std::f64::consts::TAU;
    let vrot = (fx_rand(sys) - 0.5) * 3.0;
    let ci = ((fx_rand(sys) * spec.colors.len() as f64).floor() as usize) % spec.colors.len();
    let p = FxParticle {
        x,
        y: y0 - 0.3,
        vx,
        vy,
        age: 0.0,
        life,
        size,
        gravity: 0.0,
        drag: 0.0,
        rot,
        vrot,
        shape: spec.shape,
        color: spec.colors[ci],
    };
    push_particle(sys, p);
}

// ---------------------------------------------------------------- 天候・時間帯

/// 天候の切り替わりをなだらかにする長さ（秒）。
pub const WEATHER_BLEND_SEC: f64 = 30.0;

/// 天候と雨の強さ（0〜1）。区間境界から 30 秒間は前区間と線形に混ぜる。
pub fn weather_blend_at(unix_sec: f64) -> (&'static str, f64) {
    let cur = weather_at(unix_sec);
    let period = crate::wb_daynight::WEATHER_PERIOD_SEC;
    let idx = (unix_sec / period).floor();
    let elapsed = unix_sec - idx * period;
    if elapsed >= WEATHER_BLEND_SEC {
        return (cur, if cur == "rain" { 1.0 } else { 0.0 });
    }
    let prev = weather_at((idx - 1.0) * period + 1.0);
    if prev == cur {
        return (cur, if cur == "rain" { 1.0 } else { 0.0 });
    }
    let k = elapsed / WEATHER_BLEND_SEC;
    (cur, if cur == "rain" { k } else { 1.0 - k })
}

/// 昼夜位相の時間帯名（fx.ts の phaseKind）。
pub fn phase_kind(phase: f64) -> &'static str {
    let mut p = phase % 1.0;
    if p < 0.0 {
        p += 1.0;
    }
    if (0.18..0.30).contains(&p) {
        "dawn"
    } else if (0.30..0.68).contains(&p) {
        "day"
    } else if (0.68..0.86).contains(&p) {
        "dusk"
    } else {
        "night"
    }
}

/// 昼夜位相と雨の強さに応じた空の薄い大気ティント（visual-fx.ts）。
/// 戻り値は (rgb, alpha)。真昼・晴れは None。
pub fn atmosphere_tint_for(phase: f64, rain_strength: f64) -> Option<(&'static str, f64)> {
    let pk = phase_kind(phase);
    if rain_strength > 0.15 && pk == "day" {
        return Some(("42,66,102", (rain_strength * 0.14).min(0.14)));
    }
    if pk == "dawn" {
        let d = 1.0 - ((phase - 0.24) / 0.06).abs();
        let k = d.clamp(0.0, 1.0);
        if k <= 0.02 {
            return None;
        }
        return Some(("255,156,120", (0.11 * k * 1000.0).round() / 1000.0));
    }
    if pk == "dusk" {
        let d = 1.0 - ((phase - 0.77) / 0.09).abs();
        let k = d.clamp(0.0, 1.0);
        if k <= 0.02 {
            return None;
        }
        return Some(("255,126,64", (0.14 * k * 1000.0).round() / 1000.0));
    }
    None
}

// ---------------------------------------------------------------- 光のゆらぎ

/// 時刻とシードから決まる 0〜1 のなめらかなゆらぎ（anim.ts の flickerNoise）。
pub fn flicker_noise(t: f64, seed: f64) -> f64 {
    let a = (t * 11.3 + seed * 12.9898).sin();
    let b = (t * 23.7 + seed * 78.233).sin();
    let c = (t * 5.1 + seed * 37.719).sin();
    0.5 + (a * 0.5 + b * 0.3 + c * 0.2) / 2.0
}

/// 松明の光の倍率（0.95〜1.05）。
pub fn torch_light_flicker(t: f64, seed: f64) -> f64 {
    0.95 + 0.1 * flicker_noise(t, seed)
}

/// 設置光源の暖色ブルーム色（visual-fx.ts の placedLightGlowColor）。
/// 戻り値は (rgb, coreRgb, strength)。光らない物は None。
pub fn placed_light_glow_color(item_id: &str) -> Option<(&'static str, &'static str, f64)> {
    match item_id {
        "torch" => Some(("255,152,64", "255,222,145", 0.28)),
        "campfire" => Some(("255,124,48", "255,204,112", 0.34)),
        "lamp" => Some(("255,208,118", "255,244,200", 0.26)),
        "glowstone_block" => Some(("255,232,148", "255,250,210", 0.24)),
        "lava_block" | "magma_block" => Some(("255,78,28", "255,168,72", 0.32)),
        _ => None,
    }
}

// ---------------------------------------------------------------- 出現ポップ

/// 出現の拡大率。0.55 から行き過ぎて（最大 ~1.13）1 に収まる。
pub fn pop_scale(k: f64) -> f64 {
    let c = k.clamp(0.0, 1.0);
    if c >= 1.0 {
        return 1.0;
    }
    1.0 - 0.45 * (-3.5 * c).exp() * (9.0 * c).cos()
}

/// ポップの経過比（開始時刻と現在時刻から、長さ ms）。
pub fn pop_progress(started_at: f64, now_ms: f64, duration_ms: f64) -> f64 {
    if duration_ms <= 0.0 {
        return 1.0;
    }
    ((now_ms - started_at) / duration_ms).clamp(0.0, 1.0)
}

// ---------------------------------------------------------------- 遷移

/// 遷移フェードの長さ（transition.ts）。
pub const FADE_OUT_MS: f64 = 140.0;
pub const FADE_IN_MS: f64 = 220.0;
/// 暗幕色（.wb-shell 背景 #0b0e14 と同一）。
pub const TRANSITION_OVERLAY_RGB: &str = "11,14,20";

fn smoothstep(k: f64) -> f64 {
    let c = k.clamp(0.0, 1.0);
    c * c * (3.0 - 2.0 * c)
}

/// 遷移の暗幕 alpha（transition.ts の transitionAlpha、kind "warp"）。
/// enter（初回入場）はフェードインのみ。
pub fn transition_alpha(elapsed_ms: f64, enter: bool) -> f64 {
    if enter {
        if elapsed_ms <= 0.0 {
            return 1.0;
        }
        if elapsed_ms >= FADE_IN_MS {
            return 0.0;
        }
        return 1.0 - smoothstep(elapsed_ms / FADE_IN_MS);
    }
    if elapsed_ms <= 0.0 {
        return 0.0;
    }
    if elapsed_ms < FADE_OUT_MS {
        return smoothstep(elapsed_ms / FADE_OUT_MS);
    }
    if elapsed_ms >= FADE_OUT_MS + FADE_IN_MS {
        return 0.0;
    }
    1.0 - smoothstep((elapsed_ms - FADE_OUT_MS) / FADE_IN_MS)
}

/// 切替（暗幕の頂点）に達したか。
pub fn transition_swap_due(elapsed_ms: f64, enter: bool) -> bool {
    if enter {
        return true;
    }
    elapsed_ms >= FADE_OUT_MS
}

/// 遷移が終わったか。
pub fn transition_done(elapsed_ms: f64, enter: bool) -> bool {
    if enter {
        elapsed_ms >= FADE_IN_MS
    } else {
        elapsed_ms >= FADE_OUT_MS + FADE_IN_MS
    }
}

// ---------------------------------------------------------------- バースト
// fx.ts の BURSTS / emitBurst / spawnBurst / 素材パレット / モブ演出。

/// 1回のバーストで出す粒の上限。
pub const FX_BURST_MAX: i64 = 26;

#[derive(Debug, Clone, Copy)]
pub struct BurstSpec {
    pub count: f64,
    pub shapes: &'static [&'static str],
    pub colors: &'static [&'static str],
    pub speed: (f64, f64),
    /// 発射方向の中心角（ラジアン、-π/2 が上）。None は全方位。
    pub dir: Option<f64>,
    pub spread: f64,
    pub life: (f64, f64),
    pub size: (f64, f64),
    pub gravity: f64,
    pub drag: f64,
    pub vrot: f64,
}

const UP: f64 = -std::f64::consts::FRAC_PI_2;

pub fn burst_spec(kind: &str) -> Option<BurstSpec> {
    use std::f64::consts::PI;
    Some(match kind {
        "chop" => BurstSpec {
            count: 12.0,
            shapes: &["chip", "chip", "spark"],
            colors: &["#8a5a2b", "#5d3a17", "#c89b62", "#2f6121"],
            speed: (1.2, 3.4),
            dir: Some(UP),
            spread: 2.2,
            life: (0.3, 0.6),
            size: (0.06, 0.13),
            gravity: 7.0,
            drag: 1.2,
            vrot: 9.0,
        },
        "mine" => BurstSpec {
            count: 12.0,
            shapes: &["chip", "chip", "spark"],
            colors: &["#8d8d93", "#55555c", "#c9c9cf", "#3c3c42"],
            speed: (1.2, 3.6),
            dir: Some(UP),
            spread: 2.2,
            life: (0.3, 0.55),
            size: (0.05, 0.12),
            gravity: 7.5,
            drag: 1.2,
            vrot: 10.0,
        },
        "debris" => BurstSpec {
            count: 16.0,
            shapes: &["chip", "puff", "spark"],
            colors: &["#9a7b4f", "#6b543a", "#c9b18a", "#4c4438"],
            speed: (1.4, 4.0),
            dir: Some(UP),
            spread: 2.6,
            life: (0.35, 0.7),
            size: (0.06, 0.15),
            gravity: 7.0,
            drag: 1.4,
            vrot: 9.0,
        },
        "till" => BurstSpec {
            count: 10.0,
            shapes: &["chip", "puff"],
            colors: &["#8a5a2b", "#5d3a17", "#a9743f", "#3d2712"],
            speed: (0.8, 2.4),
            dir: Some(UP),
            spread: 2.0,
            life: (0.3, 0.55),
            size: (0.06, 0.13),
            gravity: 6.5,
            drag: 1.6,
            vrot: 7.0,
        },
        "plant" => BurstSpec {
            count: 9.0,
            shapes: &["spark", "chip"],
            colors: &["#69b84a", "#3e7d2c", "#cfe89a", "#8a5a2b"],
            speed: (0.6, 1.8),
            dir: Some(UP),
            spread: 2.4,
            life: (0.35, 0.65),
            size: (0.04, 0.09),
            gravity: 3.5,
            drag: 1.4,
            vrot: 5.0,
        },
        "harvest" => BurstSpec {
            count: 16.0,
            shapes: &["spark", "spark", "chip"],
            colors: &["#ffd23e", "#f59e0b", "#69b84a", "#fff3b0"],
            speed: (1.4, 3.8),
            dir: Some(UP),
            spread: 2.4,
            life: (0.4, 0.8),
            size: (0.04, 0.1),
            gravity: 5.5,
            drag: 1.1,
            vrot: 8.0,
        },
        "place" => BurstSpec {
            count: 8.0,
            shapes: &["puff", "ring"],
            colors: &["#d8cfc0", "#a89a83", "#ffffff"],
            speed: (0.5, 1.4),
            dir: None,
            spread: PI * 2.0,
            life: (0.25, 0.45),
            size: (0.08, 0.16),
            gravity: -0.6,
            drag: 2.2,
            vrot: 0.0,
        },
        "build" => BurstSpec {
            count: 14.0,
            shapes: &["chip", "puff", "spark"],
            colors: &["#c89b62", "#8a5a2b", "#9aa0a6", "#5d3a17"],
            speed: (1.0, 3.0),
            dir: Some(UP),
            spread: 2.4,
            life: (0.35, 0.65),
            size: (0.05, 0.13),
            gravity: 6.5,
            drag: 1.4,
            vrot: 8.0,
        },
        "splash" => BurstSpec {
            count: 12.0,
            shapes: &["drop", "drop", "ring"],
            colors: &["#7cc0e8", "#3a7cb4", "#ffffff", "#bfe6ff"],
            speed: (1.0, 3.0),
            dir: Some(UP),
            spread: 1.7,
            life: (0.3, 0.55),
            size: (0.04, 0.1),
            gravity: 8.0,
            drag: 0.7,
            vrot: 0.0,
        },
        "step" => BurstSpec {
            count: 2.0,
            shapes: &["puff"],
            colors: &["#cfc4ae", "#a89a83"],
            speed: (0.2, 0.6),
            dir: Some(UP),
            spread: 2.6,
            life: (0.2, 0.35),
            size: (0.05, 0.09),
            gravity: -0.8,
            drag: 2.4,
            vrot: 0.0,
        },
        "dash" => BurstSpec {
            count: 3.0,
            shapes: &["spark"],
            colors: &["#ffffff", "#d8ecff"],
            speed: (0.4, 1.0),
            dir: None,
            spread: PI * 2.0,
            life: (0.16, 0.28),
            size: (0.05, 0.1),
            gravity: 0.0,
            drag: 3.2,
            vrot: 0.0,
        },
        "warp" => BurstSpec {
            count: 20.0,
            shapes: &["glow", "spark"],
            colors: &["#b79cff", "#7c5cd6", "#ffffff", "#e6dcff"],
            speed: (0.3, 1.1),
            dir: Some(UP),
            spread: 0.9,
            life: (0.45, 0.9),
            size: (0.05, 0.12),
            gravity: -2.6,
            drag: 1.0,
            vrot: 0.0,
        },
        "poof" => BurstSpec {
            count: 10.0,
            shapes: &["puff"],
            colors: &["#e8e4da", "#b9b2a2", "#8d867a"],
            speed: (0.5, 1.5),
            dir: None,
            spread: PI * 2.0,
            life: (0.35, 0.6),
            size: (0.1, 0.2),
            gravity: -1.2,
            drag: 2.0,
            vrot: 0.0,
        },
        "hit" => BurstSpec {
            count: 10.0,
            shapes: &["spark", "spark", "chip"],
            colors: &["#e5484d", "#ffffff", "#7a1f24", "#ffb3b8"],
            speed: (1.6, 4.2),
            dir: Some(UP),
            spread: 2.4,
            life: (0.18, 0.38),
            size: (0.04, 0.09),
            gravity: 6.0,
            drag: 1.6,
            vrot: 8.0,
        },
        "death" => BurstSpec {
            count: 22.0,
            shapes: &["chip", "puff", "chip"],
            colors: &["#c9c2b4", "#8d867a", "#5c564c", "#e8e4da"],
            speed: (1.2, 3.8),
            dir: None,
            spread: PI * 2.0,
            life: (0.4, 0.85),
            size: (0.09, 0.22),
            gravity: 5.5,
            drag: 1.3,
            vrot: 8.0,
        },
        "spawn" => BurstSpec {
            count: 14.0,
            shapes: &["puff", "glow"],
            colors: &["#e6dcff", "#b79cff", "#ffffff", "#8d867a"],
            speed: (0.3, 1.2),
            dir: Some(UP),
            spread: 1.2,
            life: (0.4, 0.8),
            size: (0.08, 0.18),
            gravity: -2.2,
            drag: 1.2,
            vrot: 0.0,
        },
        _ => return None,
    })
}

fn pick_palette(colors: &[&'static str], sys: &mut FxSystem) -> &'static str {
    if colors.is_empty() {
        return "#ffffff";
    }
    colors[(fx_rand(sys) * colors.len() as f64).floor() as usize % colors.len()]
}

/// バーストの実生成（emitBurst）。返り値は実際に出た粒数。
#[allow(clippy::too_many_arguments)]
pub fn emit_burst(
    sys: &mut FxSystem,
    spec: &BurstSpec,
    x: f64,
    y: f64,
    count: f64,
    size_mul: f64,
    scatter_x: f64,
    scatter_y: f64,
    dir_x: Option<f64>,
    color: Option<&'static str>,
    colors: Option<&[&'static str]>,
) -> i64 {
    let n = ((count * sys.intensity).round() as i64).clamp(0, FX_BURST_MAX);
    for _ in 0..n {
        // 乱数の消費順は原本 emitBurst の評価順に合わせる。
        let base_dir = match spec.dir {
            Some(d) => d,
            None => fx_rand(sys) * std::f64::consts::TAU,
        };
        let ang = base_dir + (fx_rand(sys) - 0.5) * spec.spread;
        let speed = spec.speed.0 + fx_rand(sys) * (spec.speed.1 - spec.speed.0);
        let mut vx = ang.cos() * speed;
        let vy = ang.sin() * speed;
        if let Some(dx) = dir_x {
            vx += dx * 0.8;
        }
        let px = x + (fx_rand(sys) - 0.5) * scatter_x;
        let py = y + (fx_rand(sys) - 0.5) * scatter_y;
        let life = spec.life.0 + fx_rand(sys) * (spec.life.1 - spec.life.0);
        let size = (spec.size.0 + fx_rand(sys) * (spec.size.1 - spec.size.0)) * size_mul;
        let rot = fx_rand(sys) * std::f64::consts::TAU;
        let vrot = (fx_rand(sys) - 0.5) * 2.0 * spec.vrot;
        let shape = spec.shapes
            [(fx_rand(sys) * spec.shapes.len() as f64).floor() as usize % spec.shapes.len()];
        let c = match color {
            Some(c) => c,
            None => pick_palette(colors.unwrap_or(spec.colors), sys),
        };
        push_particle(
            sys,
            FxParticle {
                x: px,
                y: py,
                vx,
                vy,
                age: 0.0,
                life,
                size,
                gravity: spec.gravity,
                drag: spec.drag,
                rot,
                vrot,
                shape,
                color: c,
            },
        );
    }
    n
}

/// 行為の払い戻しとして粒を出す（spawnBurst）。x/y はタイル単位。
pub fn spawn_burst(
    sys: &mut FxSystem,
    kind: &str,
    x: f64,
    y: f64,
    dir_x: Option<f64>,
    color: Option<&'static str>,
    colors: Option<&[&'static str]>,
) -> i64 {
    let Some(spec) = burst_spec(kind) else {
        return 0;
    };
    emit_burst(
        sys, &spec, x, y, spec.count, 1.0, 0.3, 0.2, dir_x, color, colors,
    )
}

/// 素材別パレット（部分一致・具体優先）。
pub const MATERIAL_PALETTES: &[(&str, &[&str])] = &[
    ("mithril", &["#bfeef2", "#7fd4dc", "#e8ffff", "#4fa8b8"]),
    ("crystal", &["#e6dcff", "#b79cff", "#ffffff", "#8f7fe0"]),
    ("diamond", &["#e8ffff", "#bfeef2", "#ffffff", "#9fd8e8"]),
    ("ruby", &["#ff8fa0", "#e5484d", "#ffd3d8", "#a02430"]),
    ("sapphire", &["#8fb8ff", "#3a6fd8", "#d3e4ff", "#244a96"]),
    ("emerald", &["#8fe8b0", "#2fae5f", "#d8ffdf", "#1c7a42"]),
    ("rare", &["#e6dcff", "#ffd23e", "#bfeef2", "#ffffff"]),
    ("gold", &["#ffd23e", "#f5b921", "#fff3b0", "#c8890a"]),
    ("copper", &["#e08a4c", "#b05f2a", "#f2c094", "#7a3f1c"]),
    ("iron", &["#c9cdd4", "#8d939e", "#eef1f5", "#5c626c"]),
    ("coal", &["#3c3c42", "#232327", "#5c5c64", "#101013"]),
    ("sulfur", &["#ffe14d", "#f2c41c", "#fff7ae", "#d19a06"]),
    ("glass", &["#dff6ff", "#a8dcf0", "#ffffff", "#7cc0e8"]),
    ("chest", &["#ffd23e", "#c89b62", "#fff3b0", "#8a5a2b"]),
    ("berry", &["#e5484d", "#a8327a", "#ffb3b8", "#7a1f24"]),
    ("beehive", &["#ffb52e", "#f59e0b", "#ffd97a", "#c87f0a"]),
    ("honey", &["#ffb52e", "#f59e0b", "#ffd97a", "#c87f0a"]),
    ("mushroom", &["#e8e0d0", "#c96f4a", "#fff6e8", "#8d5a3a"]),
    ("flower", &["#ffb7d5", "#ff8fb8", "#fff0f6", "#e56aa0"]),
    ("herb", &["#69b84a", "#3e7d2c", "#cfe89a", "#8a5a2b"]),
    ("nest", &["#d8b36a", "#a87f3f", "#f2dda6", "#7a5a24"]),
    ("driftwood", &["#c9b18a", "#9a7b4f", "#e8dcc2", "#6b543a"]),
    ("log", &["#8a5a2b", "#5d3a17", "#c89b62", "#2f6121"]),
    ("wood", &["#8a5a2b", "#5d3a17", "#c89b62", "#2f6121"]),
    ("stone", &["#8d8d93", "#55555c", "#c9c9cf", "#3c3c42"]),
    ("rock", &["#8d8d93", "#55555c", "#c9c9cf", "#3c3c42"]),
];

/// ID から素材パレットを引く。無ければ None。
/// 注: 色は &'static str のため、原本の動的文字列パレット（サーバー由来）は
/// 対象外で、静的パレットに一致する ID だけが対象になる。
pub fn burst_palette_for(id: &str) -> Option<&'static [&'static str]> {
    for (key, palette) in MATERIAL_PALETTES {
        if id.contains(key) {
            return Some(palette);
        }
    }
    None
}

/// モブの大きさに応じた粒数倍率。
pub fn mob_count_mul(size_tiles: f64) -> f64 {
    (0.8 + 0.18 * size_tiles).min(2.6)
}

/// モブの大きさに応じた粒サイズ倍率。
pub fn mob_size_mul(size_tiles: f64) -> f64 {
    (0.85 + 0.09 * size_tiles).min(2.2)
}

/// モブの出現/被ダメージ/死亡の粒を出す（spawnMobFx）。
/// color は静的色のみ（モブ色は MOB_FX_COLOR の静的表から渡す）。
pub fn spawn_mob_fx(
    sys: &mut FxSystem,
    event: &str,
    x: f64,
    y: f64,
    size_tiles: f64,
    color: Option<&'static str>,
) -> i64 {
    let st = if size_tiles.is_finite() {
        size_tiles.floor().clamp(1.0, 20.0)
    } else {
        1.0
    };
    let Some(spec) = burst_spec(event) else {
        return 0;
    };
    emit_burst(
        sys,
        &spec,
        x,
        y,
        spec.count * mob_count_mul(st),
        mob_size_mul(st),
        (st * 0.8).max(0.3),
        (st * 0.8).max(0.2),
        None,
        color,
        None,
    )
}

// ---------------------------------------------------------------- スキル演出
// fx.ts のスキルプリセット（描画は wb_render_fx、粒は段階遷移で委譲）。

#[derive(Debug, Clone, PartialEq)]
pub struct SkillFxEffect {
    pub kind: String,
    pub x: f64,
    pub y: f64,
    pub from_x: f64,
    pub from_y: f64,
    pub started_at: f64,
    pub seed: f64,
}

pub fn skill_fx_duration_ms(kind: &str) -> f64 {
    match kind {
        "fireball" => 650.0,
        "heal_zone" => 2500.0,
        "sweep" => 350.0,
        "thunder_strike" => 850.0,
        "ice_lance" => 500.0,
        "meteor" => 1450.0,
        "whirlwind" => 900.0,
        "arrow_rain" => 1500.0,
        "poison_field" => 3000.0,
        "taunt" => 500.0,
        "warp" => 1200.0,
        _ => 1000.0,
    }
}

/// 進行度（0..1、終了したら 1 以上）。
pub fn skill_fx_progress(effect: &SkillFxEffect, now_ms: f64) -> f64 {
    (now_ms - effect.started_at) / skill_fx_duration_ms(&effect.kind)
}

/// 段階番号（予告=0、本体=1、余韻=2）。
pub fn skill_fx_stage(effect: &SkillFxEffect, now_ms: f64) -> i32 {
    let p = skill_fx_progress(effect, now_ms);
    match effect.kind.as_str() {
        "thunder_strike" => {
            if p < 0.55 {
                0
            } else if p < 0.75 {
                1
            } else {
                2
            }
        }
        "meteor" => {
            if p < 0.6 {
                0
            } else if p < 0.8 {
                1
            } else {
                2
            }
        }
        "fireball" | "ice_lance" => {
            if p < 0.4 {
                0
            } else {
                1
            }
        }
        _ => {
            if p < 0.15 {
                0
            } else {
                1
            }
        }
    }
}

/// 決定的な 0..1 ハッシュ（JS の imul 系を i32 ラップで再現）。
pub fn hash01(n: f64) -> f64 {
    let mut t: i32 = (n as i32) ^ 0x9e3779b9u32 as i32;
    t = (t ^ (t >> 16)).wrapping_mul(0x21f0aaad);
    t = (t ^ (t >> 15)).wrapping_mul(0x735a2d97);
    ((t ^ (t >> 15)) as u32 as f64) / 4294967296.0
}

/// 落雷の稲妻ポリライン（決定的生成）。
pub fn thunder_bolt_points(seed: f64, x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<(f64, f64)> {
    let mut pts = vec![(x0, y0)];
    let segs = 6.0;
    for i in 1..6 {
        let t = i as f64 / segs;
        let jitter = (hash01(seed * 31.0 + i as f64 * 17.0) - 0.5) * 0.5 * (1.0 - (t - 0.5).abs());
        pts.push((x0 + (x1 - x0) * t + jitter, y0 + (y1 - y0) * t));
    }
    pts.push((x1, y1));
    pts
}

/// 段階遷移時の粒を出す（spawnSkillFx）。
pub fn spawn_skill_fx(sys: &mut FxSystem, effect: &SkillFxEffect, stage: i32) {
    let (x, y) = (effect.x, effect.y);
    match effect.kind.as_str() {
        "fireball" => {
            if stage == 1 {
                spawn_burst(sys, "death", x, y, None, None, None);
                spawn_burst(sys, "poof", x, y, None, None, None);
            }
        }
        "meteor" => {
            if stage == 2 {
                spawn_burst(sys, "death", x, y, None, None, None);
                spawn_burst(sys, "mine", x, y, None, None, None);
                spawn_burst(sys, "death", x, y, None, None, None);
            }
        }
        "thunder_strike" => {
            if stage == 1 {
                spawn_burst(sys, "death", x, y, None, None, None);
                spawn_burst(sys, "poof", x, y, None, None, None);
                spawn_electric_spark_fx(sys, x, y, 10);
            }
        }
        "ice_lance" => {
            if stage == 1 {
                spawn_burst(sys, "poof", x, y, None, None, None);
            }
        }
        "sweep" | "whirlwind" => {
            if stage == 1 {
                spawn_burst(sys, "dash", x, y, None, None, None);
            }
        }
        "arrow_rain" => {
            if stage == 1 {
                spawn_burst(sys, "poof", x, y, None, None, None);
            }
        }
        "heal_zone" => {
            if stage == 1 {
                spawn_burst(sys, "warp", x, y, None, None, None);
                spawn_heal_mote_fx(sys, x, y, 10);
            }
        }
        "poison_field" => {
            if stage == 1 {
                spawn_burst(sys, "poof", x, y, None, None, None);
                spawn_poison_bubble_fx(sys, x, y, 10);
            }
        }
        "taunt" => {
            if stage == 1 {
                spawn_burst(sys, "poof", x, y, None, None, None);
            }
        }
        "warp" if stage == 1 => {
            spawn_burst(sys, "warp", x, y, None, None, None);
            spawn_burst(sys, "warp", x, y, None, None, None);
        }
        _ => {}
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fx_rand_is_deterministic() {
        let mut a = create_fx_system(42);
        let mut b = create_fx_system(42);
        for _ in 0..16 {
            assert_eq!(fx_rand(&mut a), fx_rand(&mut b));
        }
        let mut c = create_fx_system(42);
        let v: Vec<f64> = (0..4).map(|_| fx_rand(&mut c)).collect();
        assert!(v.iter().all(|x| (0.0..1.0).contains(x)));
    }

    #[test]
    fn step_fx_ages_out() {
        let mut sys = create_fx_system(1);
        spawn_ambient(&mut sys, "pollen", 0.0, 10.0, 0.0);
        assert_eq!(sys.particles.len(), 1);
        for _ in 0..200 {
            step_fx(&mut sys, 0.05);
        }
        assert!(sys.particles.is_empty());
    }

    #[test]
    fn weather_blend_ramps_at_boundary() {
        // 区間境界ちょうどでは雨強さは前区間寄り（0 か 1 のどちらか端）。
        let period = crate::wb_daynight::WEATHER_PERIOD_SEC;
        let (_, s0) = weather_blend_at(period * 100.0);
        assert!(s0 == 0.0 || s0 == 1.0);
        let (_, s1) = weather_blend_at(period * 100.0 + WEATHER_BLEND_SEC + 1.0);
        assert!(s1 == 0.0 || s1 == 1.0);
        // 境界の途中は 0..1 の間。
        let (_, sm) = weather_blend_at(period * 100.0 + 15.0);
        assert!((0.0..=1.0).contains(&sm));
    }

    #[test]
    fn tint_rules() {
        // 真昼の雨。
        let (rgb, a) = atmosphere_tint_for(0.5, 1.0).expect("rain tint");
        assert_eq!(rgb, "42,66,102");
        assert!((a - 0.14).abs() < 1e-9);
        // 真昼の晴れは無し。
        assert!(atmosphere_tint_for(0.5, 0.0).is_none());
        // 夜は無し。
        assert!(atmosphere_tint_for(0.95, 1.0).is_none());
        // 朝の中心。
        let (_, a) = atmosphere_tint_for(0.24, 0.0).expect("dawn");
        assert!((a - 0.11).abs() < 1e-9);
    }

    #[test]
    fn transition_curve() {
        assert_eq!(transition_alpha(0.0, false), 0.0);
        assert_eq!(transition_alpha(FADE_OUT_MS, false), 1.0);
        assert_eq!(transition_alpha(FADE_OUT_MS + FADE_IN_MS, false), 0.0);
        assert!(transition_swap_due(FADE_OUT_MS, false));
        assert!(!transition_swap_due(FADE_OUT_MS - 1.0, false));
        assert!(transition_done(FADE_OUT_MS + FADE_IN_MS, false));
        assert_eq!(transition_alpha(0.0, true), 1.0);
        assert_eq!(transition_alpha(FADE_IN_MS, true), 0.0);
    }

    #[test]
    fn bursts_and_palettes() {
        let mut sys = create_fx_system(7);
        let n = spawn_burst(&mut sys, "chop", 10.0, 10.0, None, None, None);
        assert_eq!(n, 12);
        assert_eq!(sys.particles.len(), 12);
        assert!(sys.particles.iter().all(|p| p.age == 0.0 && p.life > 0.0));
        // 上限は FX_BURST_MAX。
        let n2 = spawn_burst(&mut sys, "death", 0.0, 0.0, None, None, None);
        assert_eq!(n2, 22);
        // モブ演出は大きさでスケールし、上限で頭打ち。
        let mut sys2 = create_fx_system(3);
        let n3 = spawn_mob_fx(&mut sys2, "death", 0.0, 0.0, 20.0, None);
        assert_eq!(n3, FX_BURST_MAX);
        assert_eq!(burst_palette_for("mithril_ore").unwrap()[0], "#bfeef2");
        assert_eq!(burst_palette_for("iron_sword").unwrap()[0], "#c9cdd4");
        assert!(burst_palette_for("plain_thing").is_none());
        // 具体優先: crystal は crystal、gold_ingot は gold。
        assert_eq!(burst_palette_for("gold_crystal").unwrap()[0], "#e6dcff");
    }

    #[test]
    fn skill_fx_stages() {
        let fx = |kind: &str| SkillFxEffect {
            kind: kind.to_string(),
            x: 0.0,
            y: 0.0,
            from_x: 0.0,
            from_y: 0.0,
            started_at: 1000.0,
            seed: 1.0,
        };
        assert_eq!(skill_fx_stage(&fx("thunder_strike"), 1000.0), 0);
        assert_eq!(
            skill_fx_stage(&fx("thunder_strike"), 1000.0 + 850.0 * 0.6),
            1
        );
        assert_eq!(
            skill_fx_stage(&fx("thunder_strike"), 1000.0 + 850.0 * 0.9),
            2
        );
        assert_eq!(skill_fx_stage(&fx("meteor"), 1000.0 + 1450.0 * 0.7), 1);
        assert_eq!(skill_fx_stage(&fx("fireball"), 1000.0 + 650.0 * 0.5), 1);
        assert_eq!(skill_fx_stage(&fx("sweep"), 1000.0 + 350.0 * 0.1), 0);
        assert!((hash01(42.0) - hash01(42.0)).abs() < f64::EPSILON);
        assert!(hash01(1.0) >= 0.0 && hash01(1.0) < 1.0);
        let pts = thunder_bolt_points(3.0, 0.0, 0.0, 2.0, 5.0);
        assert_eq!(pts.len(), 7);
        assert_eq!(pts[0], (0.0, 0.0));
        assert_eq!(pts[6], (2.0, 5.0));
    }

    #[test]
    fn pop_curve() {
        assert!((pop_scale(0.0) - 0.55).abs() < 1e-9);
        assert_eq!(pop_scale(1.0), 1.0);
        assert!(pop_scale(0.35) > 1.0); // 行き過ぎる
    }
}

// ---------------------------------------------------------------------------
// フローティングテキスト・残像・追加エミッタ（visual-fx.ts の残り）
// ---------------------------------------------------------------------------

/// フローティングテキスト（visual-fx.ts の FloatingText）。
#[derive(Clone)]
pub struct FloatingText {
    #[allow(dead_code)]
    pub id: u64,
    pub x: f64,
    pub y: f64,
    pub text: String,
    /// "damage" | "crit" | "player_hurt" | "heal" | "status" | "pickup"
    pub kind: &'static str,
    pub created_at: f64,
    pub duration_ms: f64,
    pub vx: f64,
    pub scale: f64,
}

pub const FLOATING_TEXT_CAP: usize = 28;

#[allow(clippy::too_many_arguments)]
pub fn spawn_floating_text(
    list: &mut Vec<FloatingText>,
    next_id: &mut u64,
    x: f64,
    y: f64,
    text: &str,
    kind: &'static str,
    now_ms: f64,
    scale: Option<f64>,
) {
    *next_id += 1;
    let id = *next_id;
    let jitter = (((id * 37) % 11) as f64 - 5.0) * 0.08;
    let duration_ms = match kind {
        "crit" => 1050.0,
        "status" => 950.0,
        _ => 820.0,
    };
    let scale = scale.unwrap_or(match kind {
        "crit" => 1.28,
        "status" => 1.05,
        _ => 1.0,
    });
    list.push(FloatingText {
        id,
        x: x + jitter * 0.6,
        y,
        text: text.to_string(),
        kind,
        created_at: now_ms,
        duration_ms,
        vx: jitter * 0.45,
        scale,
    });
    while list.len() > FLOATING_TEXT_CAP {
        list.remove(0);
    }
}

pub fn step_floating_texts(list: &mut Vec<FloatingText>, now_ms: f64) {
    list.retain(|t| now_ms - t.created_at < t.duration_ms);
}

/// 位置・透明度・拡大率（floatingTextPose）。
pub fn floating_text_pose(t: &FloatingText, now_ms: f64) -> (f64, f64, f64, f64) {
    let k = ((now_ms - t.created_at) / t.duration_ms).clamp(0.0, 1.0);
    let rise = 1.0 - (1.0 - k).powf(2.3);
    let dy = -(0.25 + rise * if t.kind == "crit" { 1.05 } else { 0.85 });
    let dx = t.vx * k;
    let pop = if k < 0.18 {
        0.65 + (k / 0.18) * 0.55
    } else if k < 0.32 {
        1.2 - ((k - 0.18) / 0.14) * 0.2
    } else {
        1.0
    };
    let alpha = if k < 0.65 {
        1.0
    } else {
        1.0 - (k - 0.65) / 0.35
    };
    (dx, dy, pop * t.scale, alpha)
}

/// (fill, stroke) の色対（floatingTextColors）。
pub fn floating_text_colors(kind: &str) -> (&'static str, &'static str) {
    match kind {
        "crit" => ("#ffd74a", "#5c1408"),
        "player_hurt" => ("#ff6b6b", "#3a0a10"),
        "heal" => ("#7ef28a", "#0c3518"),
        "status" => ("#9fe8ff", "#0e2240"),
        "pickup" => ("#ffe8a3", "#281e0a"),
        _ => ("#ffffff", "#181a24"),
    }
}

/// 残像（visual-fx.ts の Afterimage）。
#[derive(Clone)]
pub struct Afterimage {
    pub x: f64,
    pub y: f64,
    #[allow(dead_code)]
    pub face: i32,
    pub size_tiles: f64,
    pub mob_id: Option<String>,
    /// "player_dash" | "mob_dash" | "mob_teleport"
    pub kind: &'static str,
    pub color: &'static str,
    pub created_at: f64,
    pub duration_ms: f64,
}

pub const AFTERIMAGE_CAP: usize = 32;

pub fn push_afterimage(list: &mut Vec<Afterimage>, item: Afterimage) {
    list.push(item);
    while list.len() > AFTERIMAGE_CAP {
        list.remove(0);
    }
}

pub fn prune_afterimages(list: &mut Vec<Afterimage>, now_ms: f64) {
    list.retain(|a| now_ms - a.created_at < a.duration_ms);
}

pub fn afterimage_alpha(a: &Afterimage, now_ms: f64) -> f64 {
    let k = ((now_ms - a.created_at) / a.duration_ms).clamp(0.0, 1.0);
    (1.0 - k) * if a.kind == "mob_teleport" { 0.55 } else { 0.38 }
}

/// 予兆の色（telegraphTintFor）。(fill_rgb, stroke_rgb, accent)
pub fn telegraph_tint_for(pattern: &str) -> (&'static str, &'static str, &'static str) {
    match pattern {
        "breath_cone" => ("255,112,42", "255,176,72", "#ff9442"),
        "gust" | "shard_burst" => ("88,196,255", "165,232,255", "#7fe0ff"),
        "web_shot" | "phase_strike" => ("184,116,255", "224,180,255", "#c99bff"),
        "root_strike" | "leaf_burst" => ("110,208,92", "178,242,140", "#8be068"),
        _ => ("255,64,44", "255,120,88", "#ff5c44"),
    }
}

pub fn telegraph_tremble(frac: f64, now_ms: f64) -> f64 {
    if frac <= 0.45 {
        return 0.0;
    }
    let k = ((frac - 0.45) / 0.55).clamp(0.0, 1.0);
    (now_ms * 0.09).sin() * 0.045 * k
}

/// 道具スイングの素材スタイル（swingStyleFor）。
pub struct SwingStyle {
    pub primary: &'static str,
    pub glow: &'static str,
    pub core: &'static str,
    pub width_mul: f64,
    pub radius_mul: f64,
    pub has_glint: bool,
}

pub fn swing_style_for(item_id: Option<&str>, whiff: bool) -> SwingStyle {
    if whiff || item_id.is_none() {
        return SwingStyle {
            primary: "rgba(255,255,255,0.65)",
            glow: "rgba(210,225,245,0.22)",
            core: "#fff",
            width_mul: if whiff { 0.65 } else { 0.9 },
            radius_mul: 0.92,
            has_glint: false,
        };
    }
    let id = item_id.unwrap_or("");
    if id.contains("mithril") {
        SwingStyle {
            primary: "#7fefff",
            glow: "rgba(110,235,255,0.45)",
            core: "#fff",
            width_mul: 1.45,
            radius_mul: 1.15,
            has_glint: true,
        }
    } else if id.contains("gold") {
        SwingStyle {
            primary: "#ffd84d",
            glow: "rgba(255,195,55,0.42)",
            core: "#fff9d6",
            width_mul: 1.25,
            radius_mul: 1.08,
            has_glint: true,
        }
    } else if id.contains("iron") {
        SwingStyle {
            primary: "#dbe9ff",
            glow: "rgba(155,195,255,0.36)",
            core: "#fff",
            width_mul: 1.18,
            radius_mul: 1.05,
            has_glint: true,
        }
    } else if id.contains("stone") || id.contains("wood") {
        SwingStyle {
            primary: "#f3eee2",
            glow: "rgba(220,210,190,0.28)",
            core: "#fff",
            width_mul: 1.0,
            radius_mul: 1.0,
            has_glint: false,
        }
    } else {
        SwingStyle {
            primary: "#f0f6ff",
            glow: "rgba(200,225,255,0.28)",
            core: "#fff",
            width_mul: 1.0,
            radius_mul: 0.98,
            has_glint: false,
        }
    }
}

/// 雷の枝分かれ（thunderBranches）。3 本のポリライン（画面ではなくワールド座標系）。
pub fn thunder_branches(seed: f64, x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec<(f64, f64)>> {
    let mut out = Vec::new();
    for b in 0..3 {
        let bf = b as f64;
        let start_t = 0.22 + bf * 0.24;
        let sx = x0 + (x1 - x0) * start_t + (hash01(seed * 19.0 + bf * 41.0) - 0.5) * 0.3;
        let sy = y0 + (y1 - y0) * start_t;
        let side = if b % 2 == 0 { 1.0 } else { -1.0 }
            * if hash01(seed * 7.0 + bf * 13.0) > 0.25 {
                1.0
            } else {
                -1.0
            };
        let ex = sx + side * (0.35 + hash01(seed * 23.0 + bf * 7.0) * 0.5);
        let ey = sy + 0.5 + hash01(seed * 29.0 + bf * 3.0) * 0.7;
        let mx = (sx + ex) / 2.0 + (hash01(seed * 37.0 + bf * 11.0) - 0.5) * 0.22;
        let my = (sy + ey) / 2.0;
        out.push(vec![(sx, sy), (mx, my), (ex, ey)]);
    }
    out
}

/// モブの本体色（WorldBoxClient の MOB_STYLE / MOB_FX_COLOR）。
pub fn mob_fx_color(id: &str) -> Option<&'static str> {
    Some(match id {
        "mouse" => "#9a8f85",
        "chicken" => "#f2ede2",
        "rabbit" => "#e8e2d6",
        "frog" => "#69a84f",
        "crab" => "#d96b4a",
        "bee" => "#e8c33c",
        "slime" => "#6fc46a",
        "pig" => "#e8a0b4",
        "sheep" => "#ddd6c8",
        "cow" => "#efe9dd",
        "deer" => "#b0824f",
        "horse" => "#8a6844",
        "boar" => "#7a5c40",
        "wolf" => "#8d939e",
        "spider" => "#4c4453",
        "skeleton" => "#e9e6da",
        "bear" => "#6f5138",
        "golem" => "#8d9291",
        "treant" => "#5d7a3c",
        "sea_serpent" => "#3f7f9e",
        "giant_golem" => "#7c8382",
        "giant" => "#c9a186",
        "ancient_turtle" => "#5f7f5a",
        "world_dragon" => "#7a4a8c",
        "cat" => "#c9a06a",
        "dog" => "#a97c50",
        "duck" => "#f0ead8",
        "goat" => "#d8d2c4",
        "fox" => "#d97c3c",
        "tanuki" => "#8a6844",
        "bird_blue" => "#5a9ec9",
        "crow" => "#3a3f4a",
        "owl" => "#7a6248",
        "penguin" => "#44506a",
        "butterfly" => "#c97ab8",
        "ladybug" => "#d94a3c",
        "snail" => "#b8a86a",
        "fish_blue" => "#4a86c9",
        "fish_orange" => "#e07c3c",
        "jellyfish" => "#d98ac9",
        "octopus" => "#b85a7a",
        "mushroom" => "#d96a5a",
        "werewolf" => "#6a5a8c",
        _ => return None,
    })
}

/// バースト種別 → SE 名（seForFxBurst 相当）。
pub fn se_for_fx_burst(kind: &str) -> Option<&'static str> {
    Some(match kind {
        "chop" => "chop",
        "mine" => "mine",
        "till" => "till",
        "plant" => "plant",
        "harvest" => "harvest",
        "place" | "build" => "place",
        "debris" => "debris",
        "splash" => "splash",
        "poof" => "poof",
        "warp" => "warp",
        "hit" => "hit",
        "death" => "kill",
        "spawn" => "poof",
        "step" => "step",
        "dash" => "dash",
        _ => return None,
    })
}

fn emit_custom(
    sys: &mut FxSystem,
    _x: f64,
    _y: f64,
    count: i64,
    make: &mut dyn FnMut(&mut FxSystem, usize) -> FxParticle,
) {
    let n = ((count as f64 * sys.intensity).round() as i64).max(0);
    for i in 0..n {
        let p = make(sys, i as usize);
        push_particle(sys, p);
    }
}

/// 炎の尾（spawnFireTrailFx）。
pub fn spawn_fire_trail_fx(sys: &mut FxSystem, x: f64, y: f64, dir_x: f64, dir_y: f64) {
    const COLORS: [&str; 4] = ["#ff9a3c", "#ffd23e", "#ff5a2a", "#fff2a6"];
    emit_custom(sys, x, y, 8, &mut |sys, i| {
        let back = fx_rand(sys) * 0.5;
        let spread = (fx_rand(sys) - 0.5) * 0.5;
        FxParticle {
            x: x - dir_x * back + spread * dir_y.abs(),
            y: y - dir_y * back + spread * dir_x.abs() * 0.4,
            vx: -dir_x * 0.6 + (fx_rand(sys) - 0.5) * 0.8,
            vy: -0.9 - fx_rand(sys) * 0.8,
            age: 0.0,
            life: 0.35 + fx_rand(sys) * 0.4,
            size: 0.10 + fx_rand(sys) * 0.12,
            gravity: -2.0,
            drag: 2.2,
            rot: fx_rand(sys) * std::f64::consts::TAU,
            vrot: (fx_rand(sys) - 0.5) * 4.0,
            shape: if i % 3 == 0 { "puff" } else { "glow" },
            color: COLORS[i % COLORS.len()],
        }
    });
}

/// 氷の破片（spawnIceShatterFx）。
pub fn spawn_ice_shatter_fx(sys: &mut FxSystem, x: f64, y: f64, count: i64) {
    const COLORS: [&str; 4] = ["#e8fbff", "#9ce4ff", "#4eb8f0", "#ffffff"];
    emit_custom(sys, x, y, count, &mut |sys, i| {
        let ang = fx_rand(sys) * std::f64::consts::TAU;
        let speed = 0.8 + fx_rand(sys) * 2.2;
        FxParticle {
            x,
            y,
            vx: ang.cos() * speed,
            vy: ang.sin() * speed - 0.8,
            age: 0.0,
            life: 0.4 + fx_rand(sys) * 0.45,
            size: 0.07 + fx_rand(sys) * 0.10,
            gravity: 4.5,
            drag: 1.2,
            rot: fx_rand(sys) * std::f64::consts::TAU,
            vrot: (fx_rand(sys) - 0.5) * 14.0,
            shape: if i % 4 == 0 { "glow" } else { "chip" },
            color: COLORS[i % COLORS.len()],
        }
    });
}

/// 電気火花（spawnElectricSparkFx）。
pub fn spawn_electric_spark_fx(sys: &mut FxSystem, x: f64, y: f64, count: i64) {
    const COLORS: [&str; 4] = ["#ffffff", "#aef2ff", "#ffe96b", "#5ecbff"];
    emit_custom(sys, x, y, count, &mut |sys, i| {
        let ang = fx_rand(sys) * std::f64::consts::TAU;
        let speed = 1.2 + fx_rand(sys) * 3.0;
        FxParticle {
            x,
            y,
            vx: ang.cos() * speed,
            vy: ang.sin() * speed,
            age: 0.0,
            life: 0.18 + fx_rand(sys) * 0.3,
            size: 0.06 + fx_rand(sys) * 0.08,
            gravity: 0.5,
            drag: 2.6,
            rot: ang,
            vrot: 0.0,
            shape: if i % 5 == 0 { "glow" } else { "spark" },
            color: COLORS[i % COLORS.len()],
        }
    });
}

/// 回復の粒（spawnHealMoteFx）。
pub fn spawn_heal_mote_fx(sys: &mut FxSystem, x: f64, y: f64, count: i64) {
    const COLORS: [&str; 4] = ["#8ef596", "#c4ffad", "#fff29a", "#ffffff"];
    emit_custom(sys, x, y, count, &mut |sys, i| FxParticle {
        x: x + (fx_rand(sys) - 0.5) * 1.1,
        y: y + (fx_rand(sys) - 0.5) * 0.5,
        vx: (fx_rand(sys) - 0.5) * 0.4,
        vy: -0.7 - fx_rand(sys) * 0.7,
        age: 0.0,
        life: 0.6 + fx_rand(sys) * 0.6,
        size: 0.07 + fx_rand(sys) * 0.08,
        gravity: -0.6,
        drag: 1.0,
        rot: fx_rand(sys) * std::f64::consts::TAU,
        vrot: (fx_rand(sys) - 0.5) * 3.0,
        shape: "glow",
        color: COLORS[i % COLORS.len()],
    });
}

/// 毒の泡（spawnPoisonBubbleFx）。
pub fn spawn_poison_bubble_fx(sys: &mut FxSystem, x: f64, y: f64, count: i64) {
    const COLORS: [&str; 4] = ["#9be15d", "#6dc043", "#b87cff", "#d7f989"];
    emit_custom(sys, x, y, count, &mut |sys, i| FxParticle {
        x: x + (fx_rand(sys) - 0.5) * 1.2,
        y: y + (fx_rand(sys) - 0.5) * 0.5,
        vx: (fx_rand(sys) - 0.5) * 0.5,
        vy: -0.4 - fx_rand(sys) * 0.6,
        age: 0.0,
        life: 0.5 + fx_rand(sys) * 0.6,
        size: 0.08 + fx_rand(sys) * 0.10,
        gravity: -0.8,
        drag: 1.1,
        rot: fx_rand(sys) * std::f64::consts::TAU,
        vrot: (fx_rand(sys) - 0.5) * 2.0,
        shape: if i % 3 == 0 { "puff" } else { "drop" },
        color: COLORS[i % COLORS.len()],
    });
}

/// 着弾の土煙（spawnSlamDustFx）。
pub fn spawn_slam_dust_fx(sys: &mut FxSystem, x: f64, y: f64, radius_tiles: f64) {
    const COLORS: [&str; 4] = ["#d8cfc0", "#a89a83", "#8d867a", "#efe7d8"];
    emit_custom(sys, x, y, 10, &mut |sys, i| {
        if i == 0 {
            return FxParticle {
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                age: 0.0,
                life: 0.45,
                size: radius_tiles * 0.5,
                gravity: 0.0,
                drag: 0.0,
                rot: 0.0,
                vrot: 0.0,
                shape: "ring",
                color: COLORS[0],
            };
        }
        let ang = fx_rand(sys) * std::f64::consts::TAU;
        let speed = 0.7 + fx_rand(sys) * 1.4;
        FxParticle {
            x: x + ang.cos() * radius_tiles * 0.3,
            y: y + ang.sin() * radius_tiles * 0.15,
            vx: ang.cos() * speed,
            vy: ang.sin() * speed * 0.4 - 0.3,
            age: 0.0,
            life: 0.4 + fx_rand(sys) * 0.4,
            size: 0.12 + fx_rand(sys) * 0.14,
            gravity: 0.8,
            drag: 1.8,
            rot: fx_rand(sys) * std::f64::consts::TAU,
            vrot: (fx_rand(sys) - 0.5) * 3.0,
            shape: "puff",
            color: COLORS[i % COLORS.len()],
        }
    });
}
