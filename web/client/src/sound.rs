//! BALKU のサウンドエンジン（原本: web/lib/balku/balku-sound.ts の完全移植）。
//!
//! アセットファイルは使わず、SE も BGM も全て Web Audio で合成する。
//! 設定（BGM / SE の個別ミュート）は localStorage の "balku-sound" に保存する。
//! AudioContext は最初のユーザー操作で初期化する。

use std::cell::RefCell;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use web_sys::{
    AudioBuffer, AudioContext, BiquadFilterNode, BiquadFilterType, GainNode, OscillatorType,
};

use crate::util::{document, window};

pub const STORAGE_KEY: &str = "balku-sound";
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
            filter.frequency().set_value(780.0);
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
    to_bgm: bool,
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
        let peak = opts.gain;
        let _ = g.gain().set_value_at_time(0.0001, t);
        let _ = g
            .gain()
            .exponential_ramp_to_value_at_time(peak as f32, t + 0.012);
        let _ = g
            .gain()
            .exponential_ramp_to_value_at_time(0.0001, t + opts.dur);
        let _ = osc.connect_with_audio_node(&g);
        if opts.to_bgm {
            if let Some(filter) = &e.bgm_filter {
                let _ = g.connect_with_audio_node(filter);
            }
        } else {
            let _ = g.connect_with_audio_node(&se_bus);
        }
        let _ = osc.start_with_when(t);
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
        to_bgm: false,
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

/// SE を鳴らす。名前は原本 BalkuSeName の文字列。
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
        "click" => tone_simple(1150.0, 0.04, Square, 0.08, t),
        "select" => {
            tone_simple(620.0, 0.06, Triangle, 0.16, t);
            tone_simple(930.0, 0.07, Triangle, 0.12, t + 0.045);
        }
        "draw" => {
            noise(0.11, 0.14, t, 900.0, Some(2600.0));
            tone(&ToneOpts {
                freq: 520.0,
                freq_end: Some(880.0),
                dur: 0.09,
                kind: Sine,
                gain: 0.07,
                at: t + 0.03,
                to_bgm: false,
            });
        }
        "play" => {
            noise(0.07, 0.18, t, 2400.0, Some(900.0));
            tone_simple(170.0, 0.09, Sine, 0.2, t + 0.02);
        }
        "submit" => {
            tone_simple(440.0, 0.14, Triangle, 0.16, t);
            tone_simple(554.0, 0.14, Triangle, 0.16, t + 0.02);
            tone_simple(659.0, 0.2, Triangle, 0.16, t + 0.04);
            tone_simple(880.0, 0.24, Sine, 0.1, t + 0.1);
        }
        "coin" => {
            tone_simple(2093.0, 0.09, Sine, 0.14, t);
            tone_simple(2637.0, 0.12, Sine, 0.12, t + 0.055);
        }
        "shop" => {
            tone_simple(1180.0, 0.06, Triangle, 0.14, t);
            tone_simple(1568.0, 0.08, Triangle, 0.12, t + 0.05);
            tone_simple(2093.0, 0.1, Sine, 0.1, t + 0.11);
        }
        "sell" => {
            noise(0.06, 0.1, t, 2000.0, Some(1000.0));
            tone_simple(1568.0, 0.07, Sine, 0.12, t + 0.04);
            tone_simple(2093.0, 0.1, Sine, 0.1, t + 0.1);
        }
        "bid" => {
            tone_simple(740.0, 0.06, Square, 0.09, t);
            tone_simple(988.0, 0.08, Square, 0.08, t + 0.06);
        }
        "auctionWin" => {
            for (i, f) in [523.0, 659.0, 784.0].iter().enumerate() {
                tone_simple(*f, 0.16, Triangle, 0.15, t + i as f64 * 0.07);
            }
            noise(0.08, 0.1, t + 0.2, 1600.0, Some(800.0));
        }
        "bulkSuccess" => {
            tone(&ToneOpts {
                freq: 196.0,
                freq_end: Some(392.0),
                dur: 0.18,
                kind: Triangle,
                gain: 0.2,
                at: t,
                to_bgm: false,
            });
            noise(0.14, 0.14, t + 0.08, 1200.0, Some(500.0));
            for (i, f) in [392.0, 494.0, 587.0].iter().enumerate() {
                tone_simple(*f, 0.22, Triangle, 0.14, t + 0.16 + i as f64 * 0.05);
            }
        }
        "bulkFail" => {
            tone(&ToneOpts {
                freq: 320.0,
                freq_end: Some(96.0),
                dur: 0.42,
                kind: Sawtooth,
                gain: 0.13,
                at: t,
                to_bgm: false,
            });
            tone_simple(84.0, 0.4, Square, 0.1, t + 0.08);
        }
        "forceBulk" => {
            tone_simple(988.0, 0.07, Square, 0.11, t);
            tone_simple(988.0, 0.07, Square, 0.11, t + 0.13);
            tone(&ToneOpts {
                freq: 148.0,
                freq_end: Some(62.0),
                dur: 0.4,
                kind: Sawtooth,
                gain: 0.14,
                at: t + 0.2,
                to_bgm: false,
            });
            noise(0.2, 0.12, t + 0.2, 900.0, Some(300.0));
        }
        "turn" => {
            tone_simple(880.0, 0.1, Sine, 0.13, t);
            tone_simple(1109.0, 0.16, Sine, 0.12, t + 0.09);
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
        "error" => {
            tone_simple(185.0, 0.13, Square, 0.1, t);
            tone_simple(185.0, 0.18, Square, 0.1, t + 0.17);
        }
        _ => {}
    }
}

/* --- BGM シーケンサ（原本の移植） --- */

const BAR_SEC: f64 = 4.8;
const CHORDS: [[f64; 4]; 4] = [
    [110.0, 164.81, 196.0, 261.63],
    [87.31, 130.81, 164.81, 220.0],
    [130.81, 164.81, 196.0, 246.94],
    [98.0, 146.83, 196.0, 246.94],
];
const PLUCK_SCALE: [f64; 6] = [440.0, 523.25, 587.33, 659.25, 783.99, 880.0];

fn pad(freq: f64, at: f64, dur: f64) {
    with_engine(|e| {
        let (Some(ctx), Some(filter)) = (e.ctx.clone(), e.bgm_filter.clone()) else {
            return;
        };
        for (kind, detune) in [(OscillatorType::Sine, 0.0), (OscillatorType::Triangle, 5.0)] {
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
            let _ = g.gain().exponential_ramp_to_value_at_time(0.032, at + 1.4);
            let _ = g.gain().set_value_at_time(0.032, at + dur - 1.5);
            let _ = g.gain().exponential_ramp_to_value_at_time(0.0001, at + dur);
            let _ = osc.connect_with_audio_node(&g);
            let _ = g.connect_with_audio_node(&filter);
            let _ = osc.start_with_when(at);
            let _ = osc.stop_with_when(at + dur + 0.05);
        }
    });
}

fn pluck(freq: f64, at: f64) {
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
        osc.frequency().set_value(freq as f32);
        let _ = g.gain().set_value_at_time(0.0001, at);
        let _ = g.gain().exponential_ramp_to_value_at_time(0.045, at + 0.02);
        let _ = g.gain().exponential_ramp_to_value_at_time(0.0001, at + 0.9);
        let _ = osc.connect_with_audio_node(&g);
        let _ = g.connect_with_audio_node(&filter);
        let _ = osc.start_with_when(at);
        let _ = osc.stop_with_when(at + 1.0);
    });
}

fn schedule_bar() {
    let Some(ctx) = with_engine(|e| e.ctx.clone()) else {
        return;
    };
    let (at, chord) = with_engine(|e| {
        let at = (ctx.current_time() + 0.06).max(e.bgm_next_bar_at);
        let chord = CHORDS[e.bgm_chord_index % CHORDS.len()];
        e.bgm_chord_index += 1;
        e.bgm_next_bar_at = at + BAR_SEC;
        (at, chord)
    });
    for freq in chord {
        pad(freq, at, BAR_SEC + 0.4);
    }
    for step in 0..4 {
        if js_sys::Math::random() < 0.34 {
            let idx = (js_sys::Math::random() * PLUCK_SCALE.len() as f64) as usize;
            pluck(
                PLUCK_SCALE[idx.min(PLUCK_SCALE.len() - 1)],
                at + step as f64 * 1.2 + 0.1,
            );
        }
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
        400,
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
        assert_eq!(
            parse_settings(Some(r#"{"se":false,"bgm":true}"#)),
            SoundSettings {
                bgm: true,
                se: false
            }
        );
    }
}
