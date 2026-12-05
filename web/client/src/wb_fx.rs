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
    fn pop_curve() {
        assert!((pop_scale(0.0) - 0.55).abs() < 1e-9);
        assert_eq!(pop_scale(1.0), 1.0);
        assert!(pop_scale(0.35) > 1.0); // 行き過ぎる
    }
}
