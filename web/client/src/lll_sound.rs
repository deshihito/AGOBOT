//! LLL のサウンドエンジン（原本: web/lib/lll/lll-sound.ts の完全移植）。
//!
//! アセットファイルは使わず、SE も BGM も全て Web Audio で合成する。
//! 設定（BGM / SE の個別ミュート）は localStorage の "lll-sound" に保存する。
//! AudioContext は最初のユーザー操作で初期化する。BGM はシーン別プリセット
//! （home / scout / battle / boss）を持つ。

use std::cell::RefCell;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{
    AudioBuffer, AudioContext, BiquadFilterNode, BiquadFilterType, GainNode, OscillatorType,
};

use crate::util::{document, window};

pub const STORAGE_KEY: &str = "lll-sound";
const SE_VOLUME: f64 = 0.35;
const BGM_VOLUME: f64 = 0.15;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SoundSettings {
    pub bgm: bool,
    pub se: bool,
}

impl Default for SoundSettings {
    fn default() -> Self {
        Self {
            bgm: true,
            se: true,
        }
    }
}

/// localStorage の生値から設定を読む（原本 loadSoundSettings の解釈）。
pub fn parse_settings(raw: Option<&str>) -> SoundSettings {
    let Some(raw) = raw else {
        return SoundSettings::default();
    };
    let Ok(parsed) = serde_json::from_str::<serde_json::Value>(raw) else {
        return SoundSettings::default();
    };
    SoundSettings {
        bgm: parsed.get("bgm").and_then(|v| v.as_bool()) != Some(false),
        se: parsed.get("se").and_then(|v| v.as_bool()) != Some(false),
    }
}

struct Engine {
    settings: SoundSettings,
    settings_loaded: bool,
    ctx: Option<AudioContext>,
    se_bus: Option<GainNode>,
    bgm_bus: Option<GainNode>,
    bgm_filter: Option<BiquadFilterNode>,
    noise_buffer: Option<AudioBuffer>,
    bgm_timer: Option<i32>,
    bgm_next_bar_at: f64,
    bgm_chord_index: usize,
    bgm_scene: &'static str,
    bgm_was_playing_before_hidden: bool,
    visibility_bound: bool,
}

thread_local! {
    static ENGINE: RefCell<Engine> = RefCell::new(Engine {
        settings: SoundSettings::default(),
        settings_loaded: false,
        ctx: None,
        se_bus: None,
        bgm_bus: None,
        bgm_filter: None,
        noise_buffer: None,
        bgm_timer: None,
        bgm_next_bar_at: 0.0,
        bgm_chord_index: 0,
        bgm_scene: "home",
        bgm_was_playing_before_hidden: false,
        visibility_bound: false,
    });
}

fn with_engine<R>(f: impl FnOnce(&mut Engine) -> R) -> R {
    ENGINE.with(|cell| f(&mut cell.borrow_mut()))
}

pub fn load_sound_settings() -> SoundSettings {
    with_engine(|e| {
        if e.settings_loaded {
            return e.settings;
        }
        e.settings_loaded = true;
        let raw = window()
            .local_storage()
            .ok()
            .flatten()
            .and_then(|s| s.get_item(STORAGE_KEY).ok().flatten());
        e.settings = parse_settings(raw.as_deref());
        e.settings
    })
}

pub fn save_sound_settings(next: SoundSettings) {
    with_engine(|e| {
        e.settings = next;
        e.settings_loaded = true;
        if let Ok(Some(storage)) = window().local_storage() {
            let raw = serde_json::json!({ "bgm": next.bgm, "se": next.se }).to_string();
            let _ = storage.set_item(STORAGE_KEY, &raw);
        }
    });
    apply_settings();
}

fn ensure_ctx() -> Option<AudioContext> {
    with_engine(|e| {
        if e.ctx.is_none() {
            let ctx = AudioContext::new().ok()?;
            let se_bus = ctx.create_gain().ok()?;
            se_bus
                .gain()
                .set_value(if e.settings.se { SE_VOLUME as f32 } else { 0.0 });
            let _ = se_bus.connect_with_audio_node(&ctx.destination());
            let bgm_bus = ctx.create_gain().ok()?;
            bgm_bus.gain().set_value(0.0);
            let filter = ctx.create_biquad_filter().ok()?;
            filter.set_type(BiquadFilterType::Lowpass);
            filter.frequency().set_value(820.0);
            let _ = filter.connect_with_audio_node(&bgm_bus);
            let _ = bgm_bus.connect_with_audio_node(&ctx.destination());
            e.se_bus = Some(se_bus);
            e.bgm_bus = Some(bgm_bus);
            e.bgm_filter = Some(filter);
            e.ctx = Some(ctx);
        }
        let ctx = e.ctx.clone().unwrap();
        if ctx.state() == web_sys::AudioContextState::Suspended {
            let _ = ctx.resume();
        }
        Some(ctx)
    })
}

/// 最初のユーザー操作で呼ぶ。Context を作り、BGM が有効なら回し始める。
pub fn unlock_audio() {
    load_sound_settings();
    if ensure_ctx().is_none() {
        return;
    }
    if load_sound_settings().bgm {
        start_bgm();
    }
}

fn apply_settings() {
    let proceed = with_engine(|e| {
        let (Some(ctx), Some(se_bus)) = (e.ctx.clone(), e.se_bus.clone()) else {
            return false;
        };
        let t = ctx.current_time();
        let _ = se_bus.gain().set_target_at_time(
            if e.settings.se { SE_VOLUME as f32 } else { 0.0 },
            t,
            0.03,
        );
        true
    });
    if !proceed {
        return;
    }
    if load_sound_settings().bgm {
        start_bgm();
    } else {
        stop_bgm();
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
}

fn tone(opts: &ToneOpts) {
    with_engine(|e| {
        let (Some(ctx), Some(se_bus)) = (e.ctx.clone(), e.se_bus.clone()) else {
            return;
        };
        let t = opts.at;
        let Ok(osc) = ctx.create_oscillator() else {
            return;
        };
        let Ok(g) = ctx.create_gain() else {
            return;
        };
        osc.set_type(opts.kind);
        let _ = osc
            .frequency()
            .set_value_at_time(opts.freq.max(20.0) as f32, t);
        if let Some(end) = opts.freq_end {
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(end.max(20.0) as f32, t + opts.dur);
        }
        let _ = g.gain().set_value_at_time(0.0001, t);
        let _ = g
            .gain()
            .exponential_ramp_to_value_at_time(opts.gain as f32, t + 0.012);
        let _ = g
            .gain()
            .exponential_ramp_to_value_at_time(0.0001, t + opts.dur);
        let _ = osc.connect_with_audio_node(&g);
        let _ = g.connect_with_audio_node(&se_bus);
        let _ = osc.start_with_when(t);
        #[allow(deprecated)]
        let _ = osc.stop_with_when(t + opts.dur + 0.05);
    });
}

fn tone_simple(freq: f64, dur: f64, kind: OscillatorType, gain: f64, at: f64) {
    tone(&ToneOpts {
        freq,
        freq_end: None,
        dur,
        kind,
        gain,
        at,
    });
}

fn tone_glide(freq: f64, freq_end: f64, dur: f64, kind: OscillatorType, gain: f64, at: f64) {
    tone(&ToneOpts {
        freq,
        freq_end: Some(freq_end),
        dur,
        kind,
        gain,
        at,
    });
}

#[allow(deprecated)] // stop_with_when は親クラスへ移ったが、バッファソースではこの形が確実
fn noise(dur: f64, gain: f64, at: f64, filter_from: f64, filter_to: Option<f64>) {
    with_engine(|e| {
        let (Some(ctx), Some(se_bus)) = (e.ctx.clone(), e.se_bus.clone()) else {
            return;
        };
        let t = at;
        if e.noise_buffer.is_none() {
            let len = ctx.sample_rate() as u32;
            if let Ok(buffer) = ctx.create_buffer(1, len, ctx.sample_rate()) {
                let data: Vec<f32> = (0..len)
                    .map(|_| (js_sys::Math::random() * 2.0 - 1.0) as f32)
                    .collect();
                let array = js_sys::Float32Array::from(data.as_slice());
                let _ = buffer.copy_to_channel_with_f32_array(&array, 0);
                e.noise_buffer = Some(buffer);
            }
        }
        let Some(buffer) = e.noise_buffer.clone() else {
            return;
        };
        let Ok(src) = ctx.create_buffer_source() else {
            return;
        };
        src.set_buffer(Some(&buffer));
        src.set_loop(true);
        let Ok(filter) = ctx.create_biquad_filter() else {
            return;
        };
        filter.set_type(BiquadFilterType::Bandpass);
        filter.q().set_value(0.9);
        let _ = filter.frequency().set_value_at_time(filter_from as f32, t);
        if let Some(to) = filter_to {
            let _ = filter
                .frequency()
                .exponential_ramp_to_value_at_time(to as f32, t + dur);
        }
        let Ok(g) = ctx.create_gain() else {
            return;
        };
        let _ = g.gain().set_value_at_time(0.0001, t);
        let _ = g
            .gain()
            .exponential_ramp_to_value_at_time(gain as f32, t + 0.015);
        let _ = g.gain().exponential_ramp_to_value_at_time(0.0001, t + dur);
        let _ = src.connect_with_audio_node(&filter);
        let _ = filter.connect_with_audio_node(&g);
        let _ = g.connect_with_audio_node(&se_bus);
        let offset = js_sys::Math::random() * 0.4;
        let _ = src.start_with_when_and_grain_offset(t, offset);
        let _ = src.stop_with_when(t + dur + 0.05);
    });
}

/* --- SE レシピ（原本 SE_RECIPES の移植） --- */

/// SE を鳴らす。名前は原本 LllSeName の文字列。
pub fn play_se(name: &str) {
    let settings = load_sound_settings();
    if !settings.se {
        return;
    }
    let has_ctx = with_engine(|e| e.ctx.is_some() && e.se_bus.is_some());
    if !has_ctx {
        return;
    }
    if let Some(ctx) = ensure_ctx() {
        let t = ctx.current_time() + 0.01;
        recipe(name, t);
    }
}

fn recipe(name: &str, t: f64) {
    use OscillatorType::*;
    match name {
        "tap" => tone_simple(980.0, 0.045, Square, 0.07, t),
        "flip" => {
            noise(0.12, 0.15, t, 800.0, Some(2800.0));
            tone_glide(480.0, 920.0, 0.1, Sine, 0.07, t + 0.03);
        }
        "stamp" => {
            tone_glide(150.0, 70.0, 0.16, Sine, 0.26, t);
            noise(0.06, 0.12, t, 1400.0, Some(500.0));
            tone_simple(1245.0, 0.09, Sine, 0.1, t + 0.09);
            tone_simple(1865.0, 0.12, Sine, 0.08, t + 0.13);
        }
        "hit" => {
            noise(0.09, 0.2, t, 2600.0, Some(700.0));
            tone_glide(190.0, 90.0, 0.11, Triangle, 0.2, t + 0.01);
        }
        "heal" => {
            for (i, f) in [523.0, 659.0, 784.0].iter().enumerate() {
                tone_simple(*f, 0.18, Sine, 0.11, t + i as f64 * 0.06);
            }
            tone_simple(1047.0, 0.26, Sine, 0.08, t + 0.19);
        }
        "win" => {
            for (i, f) in [523.0, 659.0, 784.0, 1047.0].iter().enumerate() {
                tone_simple(*f, 0.34, Triangle, 0.15, t + i as f64 * 0.11);
            }
            tone_simple(1319.0, 0.5, Triangle, 0.13, t + 0.46);
            tone_simple(1568.0, 0.7, Sine, 0.09, t + 0.6);
        }
        "lose" => {
            for (i, f) in [392.0, 370.0, 349.0, 311.0].iter().enumerate() {
                tone_simple(*f, 0.3, Triangle, 0.12, t + i as f64 * 0.13);
            }
            tone_simple(156.0, 0.6, Sine, 0.1, t + 0.55);
        }
        "levelup" => {
            for (i, f) in [523.0, 659.0, 784.0, 1047.0, 1319.0].iter().enumerate() {
                tone_simple(*f, 0.16, Triangle, 0.13, t + i as f64 * 0.055);
            }
            tone_simple(2093.0, 0.22, Sine, 0.08, t + 0.3);
        }
        "error" => {
            tone_simple(185.0, 0.13, Square, 0.1, t);
            tone_simple(185.0, 0.18, Square, 0.1, t + 0.17);
        }
        "coin" => {
            tone_simple(2093.0, 0.09, Sine, 0.14, t);
            tone_simple(2637.0, 0.12, Sine, 0.12, t + 0.055);
        }
        "status" => {
            tone_glide(220.0, 110.0, 0.18, Sawtooth, 0.07, t);
            tone_simple(440.0, 0.1, Sine, 0.08, t + 0.05);
        }
        "ko" => {
            noise(0.25, 0.2, t, 3000.0, Some(200.0));
            tone_glide(320.0, 60.0, 0.3, Triangle, 0.2, t);
            tone_simple(98.0, 0.4, Sine, 0.14, t + 0.05);
        }
        "guard" => {
            tone_simple(1568.0, 0.07, Square, 0.06, t);
            tone_simple(2093.0, 0.09, Sine, 0.07, t + 0.05);
            noise(0.05, 0.06, t, 3200.0, Some(2400.0));
        }
        "break" => {
            noise(0.18, 0.18, t, 4000.0, Some(800.0));
            tone_glide(880.0, 220.0, 0.16, Square, 0.07, t);
        }
        "cutin" => {
            noise(0.16, 0.18, t, 600.0, Some(4200.0));
            tone_glide(440.0, 1175.0, 0.18, Sawtooth, 0.09, t);
            tone_simple(880.0, 0.24, Triangle, 0.14, t + 0.12);
            tone_simple(1319.0, 0.28, Sine, 0.12, t + 0.16);
        }
        "weak" => {
            noise(0.12, 0.22, t, 3400.0, Some(650.0));
            tone_glide(240.0, 95.0, 0.14, Triangle, 0.22, t);
            tone_simple(1175.0, 0.11, Sine, 0.13, t + 0.03);
            tone_simple(1568.0, 0.16, Sine, 0.11, t + 0.07);
        }
        "summon" => {
            noise(0.45, 0.12, t, 350.0, Some(2600.0));
            for (i, f) in [261.6, 329.6, 392.0, 523.3, 659.3].iter().enumerate() {
                tone_simple(*f, 0.28, Sine, 0.09, t + i as f64 * 0.075);
            }
        }
        "legend" => {
            noise(0.35, 0.15, t, 900.0, Some(4800.0));
            for (i, f) in [523.25, 659.25, 783.99, 1046.5, 1318.5, 1567.98]
                .iter()
                .enumerate()
            {
                tone_simple(*f, 0.48, Triangle, 0.13, t + i as f64 * 0.06);
            }
            tone_simple(2093.0, 0.75, Sine, 0.1, t + 0.36);
        }
        "claim" => {
            for (i, f) in [784.0, 988.0, 1175.0, 1568.0].iter().enumerate() {
                tone_simple(*f, 0.16, Sine, 0.12, t + i as f64 * 0.045);
            }
        }
        "awaken" => {
            tone_glide(220.0, 880.0, 0.26, Triangle, 0.14, t);
            for (i, f) in [587.3, 740.0, 880.0, 1174.7, 1480.0].iter().enumerate() {
                tone_simple(*f, 0.32, Sine, 0.11, t + 0.14 + i as f64 * 0.06);
            }
        }
        _ => {}
    }
}

/* --- BGM シーケンサ（シーン別プリセット、原本の移植） --- */

struct BgmPreset {
    bar_sec: f64,
    filter_freq: f64,
    chords: [[f64; 4]; 4],
    scale: &'static [f64],
    pluck_chance: f64,
    steps_per_bar: u32,
    bass: bool,
    pad_gain: f64,
    pluck_type: OscillatorType,
    pluck_dur: f64,
}

fn preset(scene: &str) -> BgmPreset {
    use OscillatorType::*;
    match scene {
        "scout" => BgmPreset {
            bar_sec: 4.2,
            filter_freq: 1180.0,
            chords: [
                [174.61, 220.0, 261.63, 329.63],
                [196.0, 246.94, 293.66, 329.63],
                [164.81, 196.0, 246.94, 293.66],
                [110.0, 164.81, 246.94, 261.63],
            ],
            scale: &[329.63, 392.0, 440.0, 493.88, 587.33, 659.25],
            pluck_chance: 0.65,
            steps_per_bar: 6,
            bass: false,
            pad_gain: 0.028,
            pluck_type: Sine,
            pluck_dur: 0.45,
        },
        "battle" => BgmPreset {
            bar_sec: 2.4,
            filter_freq: 1380.0,
            chords: [
                [110.0, 164.81, 220.0, 261.63],
                [87.31, 130.81, 174.61, 220.0],
                [130.81, 196.0, 261.63, 329.63],
                [98.0, 146.83, 196.0, 246.94],
            ],
            scale: &[220.0, 261.63, 293.66, 329.63, 392.0, 440.0, 523.25],
            pluck_chance: 0.85,
            steps_per_bar: 8,
            bass: true,
            pad_gain: 0.025,
            pluck_type: Triangle,
            pluck_dur: 0.45,
        },
        "boss" => BgmPreset {
            bar_sec: 2.0,
            filter_freq: 1650.0,
            chords: [
                [146.83, 174.61, 220.0, 261.63],
                [116.54, 146.83, 174.61, 233.08],
                [98.0, 146.83, 196.0, 233.08],
                [110.0, 138.59, 164.81, 196.0],
            ],
            scale: &[293.66, 349.23, 392.0, 440.0, 466.16, 554.37, 587.33],
            pluck_chance: 0.95,
            steps_per_bar: 8,
            bass: true,
            pad_gain: 0.028,
            pluck_type: Sawtooth,
            pluck_dur: 0.45,
        },
        _ => BgmPreset {
            bar_sec: 5.2,
            filter_freq: 860.0,
            chords: [
                [130.81, 164.81, 196.0, 246.94],
                [110.0, 130.81, 164.81, 196.0],
                [146.83, 174.61, 220.0, 261.63],
                [98.0, 123.47, 146.83, 174.61],
            ],
            scale: &[261.63, 293.66, 329.63, 392.0, 440.0, 523.25],
            pluck_chance: 0.35,
            steps_per_bar: 4,
            bass: false,
            pad_gain: 0.03,
            pluck_type: Triangle,
            pluck_dur: 1.0,
        },
    }
}

fn pad(freq: f64, at: f64, dur: f64, peak_gain: f64) {
    with_engine(|e| {
        let (Some(ctx), Some(filter)) = (e.ctx.clone(), e.bgm_filter.clone()) else {
            return;
        };
        let attack = 0.8f64.min(dur * 0.28);
        for (kind, detune) in [(OscillatorType::Sine, 0.0), (OscillatorType::Triangle, 4.0)] {
            let Ok(osc) = ctx.create_oscillator() else {
                continue;
            };
            let Ok(g) = ctx.create_gain() else {
                return;
            };
            osc.set_type(kind);
            osc.frequency().set_value(freq as f32);
            osc.detune().set_value(detune as f32);
            let _ = g.gain().set_value_at_time(0.0001, at);
            let _ = g
                .gain()
                .exponential_ramp_to_value_at_time(peak_gain as f32, at + attack);
            let _ = g
                .gain()
                .set_value_at_time(peak_gain as f32, (at + attack).max(at + dur - attack));
            let _ = g.gain().exponential_ramp_to_value_at_time(0.0001, at + dur);
            let _ = osc.connect_with_audio_node(&g);
            let _ = g.connect_with_audio_node(&filter);
            let _ = osc.start_with_when(at);
            #[allow(deprecated)]
            let _ = osc.stop_with_when(at + dur + 0.05);
        }
    });
}

fn pluck(freq: f64, at: f64, kind: OscillatorType, dur: f64, gain: f64) {
    with_engine(|e| {
        let (Some(ctx), Some(filter)) = (e.ctx.clone(), e.bgm_filter.clone()) else {
            return;
        };
        let Ok(osc) = ctx.create_oscillator() else {
            return;
        };
        let Ok(g) = ctx.create_gain() else {
            return;
        };
        osc.set_type(kind);
        osc.frequency().set_value(freq as f32);
        let _ = g.gain().set_value_at_time(0.0001, at);
        let _ = g
            .gain()
            .exponential_ramp_to_value_at_time(gain as f32, at + 0.015);
        let _ = g.gain().exponential_ramp_to_value_at_time(0.0001, at + dur);
        let _ = osc.connect_with_audio_node(&g);
        let _ = g.connect_with_audio_node(&filter);
        let _ = osc.start_with_when(at);
        #[allow(deprecated)]
        let _ = osc.stop_with_when(at + dur + 0.06);
    });
}

fn bass_pulse(freq: f64, at: f64, dur: f64) {
    with_engine(|e| {
        let (Some(ctx), Some(filter)) = (e.ctx.clone(), e.bgm_filter.clone()) else {
            return;
        };
        let Ok(osc) = ctx.create_oscillator() else {
            return;
        };
        let Ok(g) = ctx.create_gain() else {
            return;
        };
        osc.set_type(OscillatorType::Triangle);
        osc.frequency().set_value((freq * 0.5) as f32);
        let _ = g.gain().set_value_at_time(0.0001, at);
        let _ = g.gain().exponential_ramp_to_value_at_time(0.06, at + 0.02);
        let _ = g.gain().exponential_ramp_to_value_at_time(0.0001, at + dur);
        let _ = osc.connect_with_audio_node(&g);
        let _ = g.connect_with_audio_node(&filter);
        let _ = osc.start_with_when(at);
        #[allow(deprecated)]
        let _ = osc.stop_with_when(at + dur + 0.05);
    });
}

fn schedule_bar() {
    let Some(ctx) = with_engine(|e| e.ctx.clone()) else {
        return;
    };
    let scene = with_engine(|e| e.bgm_scene);
    let p = preset(scene);
    if let Some(filter) = with_engine(|e| e.bgm_filter.clone()) {
        let _ =
            filter
                .frequency()
                .set_target_at_time(p.filter_freq as f32, ctx.current_time(), 0.25);
    }
    let (at, chord, chord_index) = with_engine(|e| {
        let at = (ctx.current_time() + 0.06).max(e.bgm_next_bar_at);
        let chord = p.chords[e.bgm_chord_index % p.chords.len()];
        e.bgm_chord_index += 1;
        let idx = e.bgm_chord_index;
        e.bgm_next_bar_at = at + p.bar_sec;
        (at, chord, idx)
    });
    for freq in chord {
        pad(freq, at, p.bar_sec + 0.25, p.pad_gain);
    }
    let step_dur = p.bar_sec / p.steps_per_bar as f64;
    for step in 0..p.steps_per_bar {
        let step_at = at + step as f64 * step_dur;
        if p.bass && step % 2 == 0 {
            bass_pulse(chord[0], step_at, step_dur * 1.4);
        }
        if js_sys::Math::random() < p.pluck_chance {
            let idx = if scene == "battle" || scene == "boss" {
                (chord_index + step as usize) % p.scale.len()
            } else {
                ((js_sys::Math::random() * p.scale.len() as f64) as usize).min(p.scale.len() - 1)
            };
            pluck(
                p.scale[idx],
                step_at + 0.02,
                p.pluck_type,
                p.pluck_dur,
                0.036,
            );
        }
    }
}

/// BGM シーンを切り替える（原本 setBgmScene）。
pub fn set_bgm_scene(scene: &'static str) {
    let changed = with_engine(|e| {
        if e.bgm_scene == scene {
            false
        } else {
            e.bgm_scene = scene;
            true
        }
    });
    if !changed {
        return;
    }
    let playing = with_engine(|e| e.ctx.is_some() && e.bgm_timer.is_some());
    if playing {
        with_engine(|e| {
            if let Some(ctx) = &e.ctx {
                e.bgm_next_bar_at = ctx.current_time() + 0.08;
            }
            e.bgm_chord_index = 0;
        });
        schedule_bar();
    }
}

pub fn start_bgm() {
    let settings = load_sound_settings();
    if !settings.bgm {
        return;
    }
    let started = with_engine(|e| {
        let (Some(ctx), Some(bgm_bus)) = (e.ctx.clone(), e.bgm_bus.clone()) else {
            return false;
        };
        if e.bgm_timer.is_some() {
            return false;
        }
        let _ = bgm_bus
            .gain()
            .set_target_at_time(BGM_VOLUME as f32, ctx.current_time(), 0.4);
        e.bgm_next_bar_at = ctx.current_time() + 0.08;
        e.bgm_chord_index = 0;
        true
    });
    if !started {
        return;
    }
    schedule_bar();
    let closure = Closure::wrap(Box::new(|| {
        let due = with_engine(|e| match &e.ctx {
            Some(ctx) => e.bgm_next_bar_at < ctx.current_time() + 1.4,
            None => false,
        });
        if due {
            schedule_bar();
        }
    }) as Box<dyn FnMut()>);
    if let Ok(id) = window().set_interval_with_callback_and_timeout_and_arguments_0(
        closure.as_ref().unchecked_ref(),
        350,
    ) {
        with_engine(|e| e.bgm_timer = Some(id));
    }
    closure.forget();
}

pub fn stop_bgm() {
    let timer = with_engine(|e| {
        let timer = e.bgm_timer.take();
        if let (Some(ctx), Some(bgm_bus)) = (e.ctx.clone(), e.bgm_bus.clone()) {
            let _ = bgm_bus
                .gain()
                .set_target_at_time(0.0, ctx.current_time(), 0.15);
        }
        timer
    });
    if let Some(id) = timer {
        window().clear_interval_with_handle(id);
    }
}

/// 非表示タブで BGM を止める原本文書リスナーの登録（起動時に1回だけ）。
pub fn init() {
    let bound = with_engine(|e| {
        let was = e.visibility_bound;
        e.visibility_bound = true;
        was
    });
    if bound {
        return;
    }
    let closure = Closure::wrap(Box::new(|| {
        if document().hidden() {
            let playing = with_engine(|e| {
                e.bgm_was_playing_before_hidden = e.bgm_timer.is_some();
                e.bgm_timer.is_some()
            });
            if playing {
                stop_bgm();
            }
        } else {
            let resume = with_engine(|e| {
                let was = e.bgm_was_playing_before_hidden;
                e.bgm_was_playing_before_hidden = false;
                was
            });
            if resume && load_sound_settings().bgm {
                start_bgm();
            }
        }
    }) as Box<dyn FnMut()>);
    document()
        .add_event_listener_with_callback("visibilitychange", closure.as_ref().unchecked_ref())
        .ok();
    closure.forget();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_defaults() {
        assert_eq!(parse_settings(None), SoundSettings::default());
        assert_eq!(parse_settings(Some("not json")), SoundSettings::default());
    }

    #[test]
    fn parse_respects_false_only() {
        assert_eq!(
            parse_settings(Some(r#"{"bgm":false}"#)),
            SoundSettings {
                bgm: false,
                se: true
            }
        );
    }

    #[test]
    fn presets_cover_scenes() {
        for scene in ["home", "scout", "battle", "boss"] {
            let p = preset(scene);
            assert_eq!(p.chords.len(), 4);
            assert!(!p.scale.is_empty());
        }
    }
}
