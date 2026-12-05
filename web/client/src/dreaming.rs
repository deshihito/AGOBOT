//! 「dreaming」の WASM クライアント（原本: web/app/games/dreaming/DreamingClient.tsx
//! 2,872 行 + dreaming-sfx.ts 415 行）。
//!
//! 移植したもの（コア）:
//! - フルブリードシェル DOM（.dreaming-shell / .dreaming-stage / canvas /
//!   フローティング＆ドックのジョイスティック要素を原本 JSX と同じ構成で生成）
//! - Canvas 2D タイルグリッド描画: ドメインパレットによる床・壁系・水・線路・
//!   ランプ・裂け目の描き分け、グリフ（記憶残滓）、モチーフ（リング＋生成名）、
//!   アンカー結界枠、プレイヤー、残響の影（DreamStalker）、懐中電灯の光錐と
//!   暗闇ヴィネット、地名／ささやきの霧テキスト、最寄りシグナルの方向マーカー
//! - 入力: キーボード（矢印/WASD の KEY_TO_DIR、Space/Enter=パルス、F=しおり、
//!   M=ミュート切替）、画面ドラッグのジョイスティック（JOY_MAX_RADIUS=36、
//!   JOY_DEADZONE=0.18、ドック／フローティング両対応、斜め壁スライド付き
//!   連続歩行アキュムレータ、壁押し当て 0.5 秒でパルス溶解、静止 2.65 秒で
//!   記憶の島（アンカー）自動定着）
//! - 自律夢遊ループ: 温度・恐怖度で間隔が変わる setTimeout 駆動で
//!   ambientTemperatureFor → setDreamTemperature → driftDreamTick を回し、
//!   光錐の向き変化で syncStalkerVisibility を即時同期、心音 SE 連動
//! - 永続記録: localStorage の DREAMING_RECORD_KEY へ mergeRecordWithSession
//!   結果を保存し、起動時に parseDreamRecord で復元してセッションへ引き継ぐ
//! - 効果音（dreaming-sfx.ts の簡易移植）: 環境ドローン（領域混合で周波数補間、
//!   dread で五度→増四度へ歪む）、step / bump / collect / anchor / pulse /
//!   descend / heartbeat / stalker_spot / consumed の softTone・softNoise 合成。
//!   ミュートは原本どおり localStorage `ago-sfx-muted` を参照する。
//!
//! 残件（未移植・理由）:
//! - 高度な視覚効果: 頂点ワープ場（LSTM 駆動の流体メッシュ）、流体リボン、
//!   液状クロスモーフ、残像フィードバックバッファ、忘却ゴーストの有機ブロブ、
//!   フィルムグレイン、モチーフ線画 12 種の個別シルエット（本実装はリング＋
//!   名前表示で代替）、タイル出現マテリアライズ演出。いずれも描画専用演出で
//!   ゲームロジックには影響しないため、プレイ可能なコアを優先して未移植。
//! - SFX の残響バス（ディレイ帰還）は web-sys の DelayNode feature が
//!   Cargo.toml に無いため未移植（ドライ音のみで代替）。ミュート時の
//!   ambience 停止はフェードアウトの setTimeout 停止まで含めて移植済み。
//! - prefers-reduced-motion の参照は未移植（演出自体が簡略なため影響軽微）。

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use web_sys::{CanvasRenderingContext2d, Element, HtmlCanvasElement, KeyboardEvent, MouseEvent};

use crate::dom::{elc, push};
use crate::dreaming_model::*;
use crate::util::{document, window};

const JOY_MAX_RADIUS: f64 = 36.0;
const JOY_DEADZONE: f64 = 0.18;
const STILL_ANCHOR_DELAY_SEC: f64 = 0.85;
const STILL_ANCHOR_TOTAL_SEC: f64 = 2.65;
const BLOCKED_DISSOLVE_SEC: f64 = 0.5;

/// 原本 KEY_TO_DIR（矢印キーと WASD）。
fn key_to_dir(key: &str) -> Option<DreamDir> {
    match key {
        "ArrowUp" | "w" | "W" => Some(DreamDir::Up),
        "ArrowDown" | "s" | "S" => Some(DreamDir::Down),
        "ArrowLeft" | "a" | "A" => Some(DreamDir::Left),
        "ArrowRight" | "d" | "D" => Some(DreamDir::Right),
        _ => None,
    }
}

/// 原本 FACING_ANGLE（DreamDir::angle と同値）。
fn facing_angle(dir: DreamDir) -> f64 {
    dir.angle()
}

fn now_ms() -> f64 {
    js_sys::Date::now()
}

fn load_stored_record() -> DreamRecord {
    let raw = window()
        .local_storage()
        .ok()
        .flatten()
        .and_then(|s| s.get_item(DREAMING_RECORD_KEY).ok().flatten());
    match raw {
        Some(text) => {
            let value: serde_json::Value =
                serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
            parse_dream_record(&value)
        }
        None => parse_dream_record(&serde_json::Value::Null),
    }
}

fn save_stored_record(rec: &DreamRecord) {
    if let Ok(Some(storage)) = window().local_storage() {
        let _ = storage.set_item(DREAMING_RECORD_KEY, &dream_record_to_json(rec).to_string());
    }
}

// ============================================================
// 効果音（dreaming-sfx.ts の簡易移植。残響バスのみ未移植）
// ============================================================

mod sfx {
    use std::cell::RefCell;
    use wasm_bindgen::closure::Closure;
    use wasm_bindgen::JsCast;
    use web_sys::{
        AudioBuffer, AudioBufferSourceNode, AudioContext, AudioContextState, BiquadFilterNode,
        BiquadFilterType, GainNode, OscillatorNode, OscillatorType,
    };

    use super::DomainWeights;
    use crate::dreaming_model::{DomainId, DOMAIN_IDS};
    use crate::util::window;

    const MUTE_KEY: &str = "ago-sfx-muted";

    struct Ambience {
        master: GainNode,
        filter: BiquadFilterNode,
        osc1: OscillatorNode,
        osc2: OscillatorNode,
        osc3: OscillatorNode,
        lfo: OscillatorNode,
        lfo_gain: GainNode,
        noise_gain: GainNode,
        noise_filter: BiquadFilterNode,
        noise_src: AudioBufferSourceNode,
    }

    struct SfxState {
        ctx: Option<AudioContext>,
        noise_buf: Option<AudioBuffer>,
        ambience: Option<Ambience>,
        muted_cache: Option<bool>,
    }

    thread_local! {
        static SFX: RefCell<SfxState> = const { RefCell::new(SfxState {
            ctx: None,
            noise_buf: None,
            ambience: None,
            muted_cache: None,
        }) };
    }

    pub fn is_muted() -> bool {
        SFX.with(|cell| {
            let mut st = cell.borrow_mut();
            if let Some(m) = st.muted_cache {
                return m;
            }
            let m = window()
                .local_storage()
                .ok()
                .flatten()
                .and_then(|s| s.get_item(MUTE_KEY).ok().flatten())
                .map(|v| v == "1")
                .unwrap_or(false);
            st.muted_cache = Some(m);
            m
        })
    }

    pub fn set_muted(muted: bool) {
        SFX.with(|cell| cell.borrow_mut().muted_cache = Some(muted));
        if let Ok(Some(storage)) = window().local_storage() {
            let _ = storage.set_item(MUTE_KEY, if muted { "1" } else { "0" });
        }
    }

    fn get_ctx() -> Option<AudioContext> {
        if is_muted() {
            return None;
        }
        SFX.with(|cell| {
            let mut st = cell.borrow_mut();
            if st.ctx.is_none() {
                st.ctx = AudioContext::new().ok();
            }
            if let Some(c) = &st.ctx {
                if c.state() == AudioContextState::Suspended {
                    let _ = c.resume();
                }
            }
            st.ctx.clone()
        })
    }

    fn get_noise_buffer(c: &AudioContext) -> Option<AudioBuffer> {
        SFX.with(|cell| {
            let mut st = cell.borrow_mut();
            if let Some(buf) = &st.noise_buf {
                if (buf.sample_rate() - c.sample_rate()).abs() < 0.5 {
                    return Some(buf.clone());
                }
            }
            let len = (c.sample_rate() * 1.4) as u32;
            let buf = c.create_buffer(1, len, c.sample_rate()).ok()?;
            let mut data = vec![0.0f32; len as usize];
            // 柔らかいピンクノイズ寄りの 1 次フィルタノイズ
            let (mut b0, mut b1) = (0.0f32, 0.0f32);
            for v in data.iter_mut() {
                let white = (js_sys::Math::random() * 2.0 - 1.0) as f32;
                b0 = 0.96 * b0 + white * 0.04;
                b1 = 0.85 * b1 + white * 0.15;
                *v = ((b0 * 1.8 + b1 * 0.8) * 1.2).clamp(-1.0, 1.0);
            }
            buf.copy_to_channel(&data, 0).ok()?;
            st.noise_buf = Some(buf.clone());
            Some(buf)
        })
    }

    /// 残響バスなしのドライ出力（未移植分はファイル冒頭コメント参照）。
    fn soft_tone(
        freq: f64,
        dur: f64,
        vol: f64,
        wave: OscillatorType,
        delay: f64,
        slide_to: Option<f64>,
    ) {
        let Some(c) = get_ctx() else { return };
        let Ok(osc) = c.create_oscillator() else {
            return;
        };
        let Ok(filter) = c.create_biquad_filter() else {
            return;
        };
        let Ok(gain) = c.create_gain() else { return };
        let t0 = c.current_time() + delay;
        osc.set_type(wave);
        let _ = osc.frequency().set_value_at_time(freq as f32, t0);
        if let Some(target) = slide_to {
            let _ = osc
                .frequency()
                .exponential_ramp_to_value_at_time(target.max(30.0) as f32, t0 + dur);
        }
        filter.set_type(BiquadFilterType::Lowpass);
        let _ = filter
            .frequency()
            .set_value_at_time((freq * 4.5).min(3400.0) as f32, t0);
        let g = gain.gain();
        let _ = g.set_value_at_time(0.0001, t0);
        let _ = g.linear_ramp_to_value_at_time(vol as f32, t0 + 0.018);
        let _ = g.exponential_ramp_to_value_at_time(0.0001, t0 + dur);
        let _ = osc.connect_with_audio_node(&filter);
        let _ = filter.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&c.destination());
        let _ = osc.start_with_when(t0);
        let _ = osc.stop_with_when(t0 + dur + 0.06);
    }

    fn soft_noise(dur: f64, vol: f64, freq: f64, q: f64, delay: f64) {
        let Some(c) = get_ctx() else { return };
        let Some(buf) = get_noise_buffer(&c) else {
            return;
        };
        let Ok(src) = c.create_buffer_source() else {
            return;
        };
        src.set_buffer(Some(&buf));
        src.set_loop(true);
        let Ok(filter) = c.create_biquad_filter() else {
            return;
        };
        filter.set_type(BiquadFilterType::Bandpass);
        filter.frequency().set_value(freq as f32);
        filter.q().set_value(q as f32);
        let Ok(gain) = c.create_gain() else { return };
        let t0 = c.current_time() + delay;
        let g = gain.gain();
        let _ = g.set_value_at_time(0.0001, t0);
        let _ = g.linear_ramp_to_value_at_time(vol as f32, t0 + 0.014);
        let _ = g.exponential_ramp_to_value_at_time(0.0001, t0 + dur);
        let _ = src.connect_with_audio_node(&filter);
        let _ = filter.connect_with_audio_node(&gain);
        let _ = gain.connect_with_audio_node(&c.destination());
        let _ = src.start_with_when(t0);
        let _ = src.stop_with_when(t0 + dur + 0.05);
    }

    // 領域ごとの基本ドローン周波数（Hz）と霧ノイズの帯域（原本 DOMAIN_AMBIENCE）
    const DOMAIN_AMBIENCE: [(f64, f64, f64, f64, f64); 6] = [
        (73.42, 110.0, 220.0, 520.0, 0.007),
        (87.31, 130.81, 293.66, 740.0, 0.005),
        (65.41, 98.0, 261.63, 440.0, 0.004),
        (77.78, 116.54, 233.08, 1180.0, 0.012),
        (61.74, 92.5, 185.0, 380.0, 0.011),
        (98.0, 146.83, 293.66, 860.0, 0.007),
    ];

    /// 現在の RNN 領域混合分布・温度・恐怖度 dread に応じて環境ドローンを連続調律する。
    pub fn update_ambience(weights: &DomainWeights, temperature: f64, depth: i32, dread: f64) {
        if is_muted() {
            stop_ambience();
            return;
        }
        let Some(c) = get_ctx() else { return };
        // get_noise_buffer は SFX を借用するため、外側の借用の前に取得しておく
        let noise_buf = get_noise_buffer(&c);
        SFX.with(|cell| {
            let mut st = cell.borrow_mut();
            if st.ambience.is_none() {
                let build: Option<Ambience> = (|| -> Option<Ambience> {
                    let master = c.create_gain().ok()?;
                    let filter = c.create_biquad_filter().ok()?;
                    let osc1 = c.create_oscillator().ok()?;
                    let osc2 = c.create_oscillator().ok()?;
                    let osc3 = c.create_oscillator().ok()?;
                    let g1 = c.create_gain().ok()?;
                    let g2 = c.create_gain().ok()?;
                    let g3 = c.create_gain().ok()?;
                    let lfo = c.create_oscillator().ok()?;
                    let lfo_gain = c.create_gain().ok()?;
                    let noise_src = c.create_buffer_source().ok()?;
                    noise_src.set_buffer(noise_buf.as_ref());
                    noise_src.set_loop(true);
                    let noise_filter = c.create_biquad_filter().ok()?;
                    noise_filter.set_type(BiquadFilterType::Bandpass);
                    noise_filter.q().set_value(0.85);
                    let noise_gain = c.create_gain().ok()?;

                    osc1.set_type(OscillatorType::Sine);
                    osc2.set_type(OscillatorType::Triangle);
                    osc3.set_type(OscillatorType::Sine);
                    g1.gain().set_value(0.52);
                    g2.gain().set_value(0.24);
                    g3.gain().set_value(0.14);
                    filter.set_type(BiquadFilterType::Lowpass);
                    filter.frequency().set_value(340.0);
                    filter.q().set_value(0.7);
                    lfo.set_type(OscillatorType::Sine);
                    lfo.frequency().set_value(0.14);
                    lfo_gain.gain().set_value(1.4);
                    let _ = lfo.connect_with_audio_node(&lfo_gain);
                    let _ = lfo_gain.connect_with_audio_param(&osc2.detune());
                    let _ = lfo_gain.connect_with_audio_param(&osc3.detune());
                    master.gain().set_value(0.0001);
                    noise_gain.gain().set_value(0.0001);
                    let _ = osc1.connect_with_audio_node(&g1);
                    let _ = g1.connect_with_audio_node(&filter);
                    let _ = osc2.connect_with_audio_node(&g2);
                    let _ = g2.connect_with_audio_node(&filter);
                    let _ = osc3.connect_with_audio_node(&g3);
                    let _ = g3.connect_with_audio_node(&filter);
                    let _ = filter.connect_with_audio_node(&master);
                    let _ = master.connect_with_audio_node(&c.destination());
                    let _ = noise_src.connect_with_audio_node(&noise_filter);
                    let _ = noise_filter.connect_with_audio_node(&noise_gain);
                    let _ = noise_gain.connect_with_audio_node(&c.destination());
                    let _ = osc1.start();
                    let _ = osc2.start();
                    let _ = osc3.start();
                    let _ = lfo.start();
                    let _ = noise_src.start();
                    Some(Ambience {
                        master,
                        filter,
                        osc1,
                        osc2,
                        osc3,
                        lfo,
                        lfo_gain,
                        noise_gain,
                        noise_filter,
                        noise_src,
                    })
                })();
                st.ambience = build;
            }
            let Some(amb) = &st.ambience else { return };

            let (mut root, mut fifth, mut upper, mut air_freq, mut air_vol) =
                (0.0, 0.0, 0.0, 0.0, 0.0);
            for d in DOMAIN_IDS {
                let w = weights[d.idx()];
                let cfg = DOMAIN_AMBIENCE[d.idx()];
                root += cfg.0 * w;
                fifth += cfg.1 * w;
                upper += cfg.2 * w;
                air_freq += cfg.3 * w;
                air_vol += cfg.4 * w;
            }
            let clamped_dread = dread.clamp(0.0, 1.0);
            let depth_shift = (1.0 - (depth - 1) as f64 * 0.026).max(0.82);
            let tritone_bend = 1.0 - clamped_dread * 0.062;
            let upper_bend = 1.0 + clamped_dread * 0.036;
            let t = c.current_time();
            let _ = amb
                .osc1
                .frequency()
                .set_target_at_time((root * depth_shift) as f32, t, 1.0);
            let _ = amb.osc2.frequency().set_target_at_time(
                (fifth * depth_shift * tritone_bend) as f32,
                t,
                0.85,
            );
            let _ = amb.osc3.frequency().set_target_at_time(
                (upper * depth_shift * upper_bend) as f32,
                t,
                0.9,
            );
            let cutoff =
                (460.0 - (temperature - 0.6) * 120.0 + clamped_dread * 190.0).clamp(180.0, 680.0);
            let _ = amb
                .filter
                .frequency()
                .set_target_at_time(cutoff as f32, t, 0.7);
            let _ = amb.lfo_gain.gain().set_target_at_time(
                (1.4 + (temperature - 0.5).max(0.0) * 9.5 + clamped_dread * 28.0) as f32,
                t,
                0.6,
            );
            let _ = amb.lfo.frequency().set_target_at_time(
                (0.11 + temperature * 0.1 + clamped_dread * 0.35) as f32,
                t,
                0.6,
            );
            let _ = amb.master.gain().set_target_at_time(
                (0.025 + clamped_dread * 0.018) as f32,
                t,
                0.9,
            );
            let _ = amb.noise_filter.frequency().set_target_at_time(
                (air_freq * (1.0 + clamped_dread * 0.65)) as f32,
                t,
                0.8,
            );
            let _ = amb.noise_gain.gain().set_target_at_time(
                (air_vol + clamped_dread * 0.012) as f32,
                t,
                0.8,
            );
        });
    }

    /// 夢の環境ドローンを静かにフェードアウトして停止する。
    pub fn stop_ambience() {
        let taken = SFX.with(|cell| cell.borrow_mut().ambience.take());
        let (Some(amb), Some(c)) = (taken, SFX.with(|cell| cell.borrow().ctx.clone())) else {
            return;
        };
        let t = c.current_time();
        let _ = amb.master.gain().cancel_scheduled_values(t);
        let _ = amb.master.gain().set_target_at_time(0.0001, t, 0.14);
        let _ = amb.noise_gain.gain().cancel_scheduled_values(t);
        let _ = amb.noise_gain.gain().set_target_at_time(0.0001, t, 0.14);
        let stop = Closure::once_into_js(move || {
            let _ = amb.osc1.stop();
            let _ = amb.osc2.stop();
            let _ = amb.osc3.stop();
            let _ = amb.lfo.stop();
            let _ = amb.noise_src.stop();
            let _ = amb.master.disconnect();
            let _ = amb.noise_gain.disconnect();
        });
        if let Some(f) = stop.dyn_ref::<js_sys::Function>() {
            let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(f, 450);
        }
    }

    // 領域ごとの足音トーン（原本 STEP_PITCH）
    fn step_pitch(domain: DomainId) -> (f64, f64, OscillatorType) {
        match domain {
            DomainId::Station => (210.0, 1450.0, OscillatorType::Triangle),
            DomainId::School => (185.0, 920.0, OscillatorType::Sine),
            DomainId::Library => (162.0, 720.0, OscillatorType::Sine),
            DomainId::Arcade => (230.0, 1850.0, OscillatorType::Triangle),
            DomainId::Harbor => (148.0, 620.0, OscillatorType::Sine),
            DomainId::Meadow => (196.0, 1180.0, OscillatorType::Sine),
        }
    }

    pub fn sfx_step(domain: DomainId, temperature: f64) {
        let (freq, noise_freq, wave) = step_pitch(domain);
        let drift = 0.94 + js_sys::Math::random() * 0.12 + (temperature - 0.92) * 0.05;
        soft_tone(
            freq * drift,
            0.09,
            0.038,
            wave,
            0.0,
            Some(freq * drift * 0.8),
        );
        soft_noise(0.06, 0.022, noise_freq * drift, 1.8, 0.0);
    }

    pub fn sfx_bump() {
        soft_tone(108.0, 0.11, 0.05, OscillatorType::Sine, 0.0, Some(72.0));
    }

    pub fn sfx_collect(generation: i32) {
        let scale = [293.66, 349.23, 440.0, 523.25, 659.25, 783.99];
        let base_idx = ((generation - 1) % 3).max(0) as usize;
        let f1 = scale[base_idx];
        let f2 = scale[base_idx + 2];
        let f3 = scale[(base_idx + 3).min(scale.len() - 1)];
        soft_tone(f1, 0.56, 0.065, OscillatorType::Sine, 0.0, None);
        soft_tone(f2, 0.64, 0.055, OscillatorType::Triangle, 0.085, None);
        if generation >= 2 {
            soft_tone(f3, 0.78, 0.05, OscillatorType::Sine, 0.17, None);
            soft_tone(f3 * 1.5, 0.52, 0.026, OscillatorType::Sine, 0.25, None);
        }
    }

    pub fn sfx_anchor(mode: &str) {
        match mode {
            "place" => {
                soft_tone(587.33, 0.22, 0.05, OscillatorType::Triangle, 0.0, None);
                soft_tone(880.0, 0.34, 0.045, OscillatorType::Sine, 0.07, None);
            }
            "evict" => {
                soft_tone(
                    523.25,
                    0.22,
                    0.048,
                    OscillatorType::Triangle,
                    0.0,
                    Some(392.0),
                );
                soft_tone(783.99, 0.3, 0.042, OscillatorType::Sine, 0.07, None);
                soft_noise(0.22, 0.024, 980.0, 1.2, 0.09);
            }
            _ => {
                soft_tone(440.0, 0.24, 0.045, OscillatorType::Sine, 0.0, Some(311.13));
            }
        }
    }

    pub fn sfx_pulse() {
        soft_tone(220.0, 0.44, 0.055, OscillatorType::Sine, 0.0, Some(330.0));
        soft_tone(
            330.0,
            0.52,
            0.038,
            OscillatorType::Triangle,
            0.06,
            Some(440.0),
        );
        soft_noise(0.26, 0.02, 860.0, 2.0, 0.02);
    }

    pub fn sfx_descend() {
        soft_tone(146.83, 1.05, 0.075, OscillatorType::Sine, 0.0, Some(98.0));
        soft_tone(
            293.66,
            0.72,
            0.048,
            OscillatorType::Triangle,
            0.1,
            Some(220.0),
        );
        soft_tone(440.0, 0.62, 0.038, OscillatorType::Sine, 0.22, Some(293.66));
        soft_noise(0.55, 0.024, 480.0, 0.9, 0.05);
    }

    pub fn sfx_heartbeat(intensity: f64) {
        let v = (0.02 + intensity * 0.085).clamp(0.015, 0.11);
        soft_tone(64.0, 0.16, v, OscillatorType::Sine, 0.0, Some(34.0));
        soft_tone(56.0, 0.2, v * 0.78, OscillatorType::Sine, 0.165, Some(30.0));
    }

    pub fn sfx_stalker_spot() {
        soft_tone(
            466.16,
            0.62,
            0.045,
            OscillatorType::Triangle,
            0.0,
            Some(448.0),
        );
        soft_tone(493.88, 0.68, 0.04, OscillatorType::Sine, 0.02, Some(476.0));
        soft_tone(92.5, 0.55, 0.055, OscillatorType::Sine, 0.0, Some(68.0));
        soft_noise(0.32, 0.028, 1950.0, 3.2, 0.0);
    }

    pub fn sfx_consumed() {
        soft_noise(0.85, 0.085, 760.0, 0.7, 0.0);
        soft_noise(0.65, 0.055, 2200.0, 1.4, 0.04);
        soft_tone(
            185.0,
            1.25,
            0.085,
            OscillatorType::Sawtooth,
            0.0,
            Some(44.0),
        );
        soft_tone(
            196.0,
            1.15,
            0.065,
            OscillatorType::Triangle,
            0.04,
            Some(46.5),
        );
        soft_tone(62.0, 1.4, 0.095, OscillatorType::Sine, 0.08, Some(32.0));
    }
}

// ============================================================
// クライアント本体
// ============================================================

#[derive(Default)]
struct Joy {
    active: bool,
    pointer_id: i32,
    /// true = フローティング（画面ドラッグ）、false = ドック定位置。
    mode_float: bool,
    float_shown: bool,
    origin_x: f64,
    origin_y: f64,
    nx: f64,
    ny: f64,
    mag: f64,
}

#[derive(Default)]
struct MoveCtrl {
    accum_x: f64,
    accum_y: f64,
    was_moving: bool,
    last_step_ms: f64,
    pushing_blocked: bool,
    blocked_hold_sec: f64,
    still_sec: f64,
    last_bump_sfx_ms: f64,
}

#[derive(Default)]
struct Cam {
    x: f64,
    y: f64,
    px: f64,
    py: f64,
    facing_angle: f64,
    bump_x: f64,
    bump_y: f64,
    descend_flash: f64,
    consumed_flash: f64,
    spot_flash: f64,
    shake: f64,
    smooth_dread: f64,
    pulse_wave: f64,
}

struct Ui {
    state: DreamState,
    record: DreamRecord,
    saved_steps: i32,
    saved_forgotten: i32,
    keys: HashSet<DreamDir>,
    joy: Joy,
    mc: MoveCtrl,
    cam: Cam,
    audio_unlocked: bool,
    last_heartbeat_ms: f64,
    last_spot_sfx_ms: f64,
    last_frame_ms: f64,
    smooth_h: [f64; RNN_DIM],
    smooth_weights: DomainWeights,
    stage: Element,
    canvas: HtmlCanvasElement,
    ctx: CanvasRenderingContext2d,
    float_el: Element,
    float_knob: Element,
    dock_el: Element,
    dock_knob: Element,
}

type Shared = Rc<RefCell<Ui>>;

fn unlock_audio(ui: &mut Ui) {
    if !ui.audio_unlocked {
        ui.audio_unlocked = true;
        if !sfx::is_muted() {
            let s = &ui.state;
            sfx::update_ambience(&s.domain_weights, s.temperature, s.depth, s.dread);
        }
    }
}

/// 永続記録と環境音の同期（原本 syncMetaAndPersistence）。
fn sync_meta_and_persistence(ui: &mut Ui) {
    let ev_kind = ui.state.last_event.kind;
    let step_delta = (ui.state.step - ui.saved_steps).max(0) as i64;
    let forgot_delta = (ui.state.forgotten_count - ui.saved_forgotten).max(0) as i64;
    if step_delta > 0
        || forgot_delta > 0
        || matches!(
            ev_kind,
            DreamEventKind::Collect
                | DreamEventKind::Reunion
                | DreamEventKind::Descend
                | DreamEventKind::Consumed
        )
    {
        ui.saved_steps = ui.state.step;
        ui.saved_forgotten = ui.state.forgotten_count;
        let merged = merge_record_with_session(&ui.record, &ui.state, step_delta, forgot_delta);
        ui.record = merged;
        save_stored_record(&ui.record);
    }

    if ui.audio_unlocked && !sfx::is_muted() {
        let s = &ui.state;
        sfx::update_ambience(&s.domain_weights, s.temperature, s.depth, s.dread);
    }
}

/// イベントに応じた SE とカメラ演出（原本 handleEventEffects のコア部分）。
fn handle_event_effects(ui: &mut Ui) {
    let now = now_ms();
    let ev = ui.state.last_event.clone();
    match ev.kind {
        DreamEventKind::Move => {
            sfx::sfx_step(ui.state.dominant_domain, ui.state.temperature);
        }
        DreamEventKind::Blocked => {
            if now - ui.mc.last_bump_sfx_ms >= 380.0 {
                sfx::sfx_bump();
                ui.mc.last_bump_sfx_ms = now;
            }
            ui.cam.bump_x = (ev.x - ui.state.player.x).signum() as f64 * 0.22;
            ui.cam.bump_y = (ev.y - ui.state.player.y).signum() as f64 * 0.22;
        }
        DreamEventKind::Collect | DreamEventKind::Reunion => {
            sfx::sfx_collect(ev.generation.unwrap_or(1));
            ui.cam.pulse_wave = 1.0;
        }
        DreamEventKind::Anchor => {
            sfx::sfx_anchor("place");
        }
        DreamEventKind::AnchorEvict => {
            sfx::sfx_anchor("evict");
        }
        DreamEventKind::AnchorRemove => {
            sfx::sfx_anchor("remove");
        }
        DreamEventKind::Pulse => {
            sfx::sfx_pulse();
            ui.cam.pulse_wave = 1.0;
        }
        DreamEventKind::Descend => {
            sfx::sfx_descend();
            ui.cam.x = 0.0;
            ui.cam.y = 0.0;
            ui.cam.px = 0.0;
            ui.cam.py = 0.0;
            ui.cam.descend_flash = 1.0;
        }
        DreamEventKind::Consumed => {
            sfx::sfx_consumed();
            ui.cam.x = 0.0;
            ui.cam.y = 0.0;
            ui.cam.px = 0.0;
            ui.cam.py = 0.0;
            ui.cam.consumed_flash = 1.0;
            ui.cam.shake = 14.0;
        }
        _ => {}
    }
    sync_meta_and_persistence(ui);
}

/// 状態遷移を適用し、イベント効果まで処理する（原本 applyTransition）。
fn apply_transition(ui: &mut Ui, next: DreamState) {
    unlock_audio(ui);
    ui.state = next;
    handle_event_effects(ui);
}

pub fn mount(root: &Element) {
    // 原本 JSX と同じシェル構成を組み立てる
    let shell = elc("div", "dreaming-shell");
    let stage = elc("div", "dreaming-stage");
    stage.set_attribute("role", "application").ok();
    stage.set_attribute("aria-label", "dreaming の夢空間").ok();

    let canvas_el = elc("canvas", "dreaming-canvas");
    let canvas = canvas_el
        .clone()
        .dyn_into::<HtmlCanvasElement>()
        .expect("canvas");
    let ctx = canvas
        .get_context("2d")
        .ok()
        .flatten()
        .and_then(|v| v.dyn_into::<CanvasRenderingContext2d>().ok())
        .expect("2d context");

    let float_el = elc("div", "dreaming-joy-float");
    float_el.set_attribute("aria-hidden", "true").ok();
    let float_core = elc("div", "dreaming-joy-core");
    let float_knob = elc("div", "dreaming-joy-knob");
    push(&float_el, &float_core);
    push(&float_el, &float_knob);

    let dock_el = elc("div", "dreaming-joystick");
    dock_el
        .set_attribute("aria-label", "移動ジョイスティック")
        .ok();
    let dock_core = elc("div", "dreaming-joy-core");
    dock_core.set_attribute("aria-hidden", "true").ok();
    let dock_knob = elc("div", "dreaming-joy-knob");
    dock_knob.set_attribute("aria-hidden", "true").ok();
    push(&dock_el, &dock_core);
    push(&dock_el, &dock_knob);

    push(&stage, &canvas_el);
    push(&stage, &float_el);
    push(&stage, &dock_el);
    push(&shell, &stage);
    push(root, &shell);

    // クライアント起動後に実シード生成＋保存済み記録を読み込む（原本の初期 useEffect）
    let stored = load_stored_record();
    let seed = ((now_ms() as i32) ^ 0x5a17d3) % 2147483647;
    let mut fresh = create_dream_game(seed);
    fresh.discovered_motifs = stored.discovered_motifs.clone();
    fresh.archive = stored.recent_archive.clone();
    fresh.max_generation = stored.max_generation as i32;

    let cam = Cam {
        descend_flash: 0.72,
        ..Default::default()
    };

    let ui: Shared = Rc::new(RefCell::new(Ui {
        smooth_h: fresh.rnn.h,
        smooth_weights: fresh.domain_weights,
        state: fresh,
        record: stored,
        saved_steps: 0,
        saved_forgotten: 0,
        keys: HashSet::new(),
        joy: Joy::default(),
        mc: MoveCtrl::default(),
        cam,
        audio_unlocked: false,
        last_heartbeat_ms: 0.0,
        last_spot_sfx_ms: 0.0,
        last_frame_ms: now_ms(),
        stage: stage.clone(),
        canvas,
        ctx,
        float_el,
        float_knob,
        dock_el,
        dock_knob,
    }));

    register_keyboard(&ui);
    register_pointer(&ui);
    start_drift_loop(&ui);
    start_render_loop(&ui);
}

fn register_keyboard(ui: &Shared) {
    {
        let ui2 = ui.clone();
        let closure = Closure::wrap(Box::new(move |e: KeyboardEvent| {
            let mut ui = ui2.borrow_mut();
            if let Some(dir) = key_to_dir(&e.key()) {
                e.prevent_default();
                unlock_audio(&mut ui);
                ui.keys.insert(dir);
                return;
            }
            match e.key().as_str() {
                " " | "Enter" => {
                    e.prevent_default();
                    let cur = ui.state.clone();
                    apply_transition(&mut ui, pulse_dream(cur));
                }
                "f" | "F" => {
                    e.prevent_default();
                    let cur = ui.state.clone();
                    apply_transition(&mut ui, toggle_anchor(cur));
                }
                "m" | "M" => {
                    e.prevent_default();
                    let next_muted = !sfx::is_muted();
                    sfx::set_muted(next_muted);
                    if next_muted {
                        sfx::stop_ambience();
                    } else {
                        unlock_audio(&mut ui);
                        let s = &ui.state;
                        sfx::update_ambience(&s.domain_weights, s.temperature, s.depth, s.dread);
                    }
                }
                _ => {}
            }
        }) as Box<dyn FnMut(KeyboardEvent)>);
        window()
            .add_event_listener_with_callback("keydown", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    {
        let ui2 = ui.clone();
        let closure = Closure::wrap(Box::new(move |e: KeyboardEvent| {
            if let Some(dir) = key_to_dir(&e.key()) {
                ui2.borrow_mut().keys.remove(&dir);
            }
        }) as Box<dyn FnMut(KeyboardEvent)>);
        window()
            .add_event_listener_with_callback("keyup", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    {
        let ui2 = ui.clone();
        let closure = Closure::wrap(Box::new(move || {
            let mut ui = ui2.borrow_mut();
            ui.keys.clear();
            ui.joy.active = false;
            ui.joy.pointer_id = -1;
            ui.joy.nx = 0.0;
            ui.joy.ny = 0.0;
            ui.joy.mag = 0.0;
            ui.joy.float_shown = false;
            ui.stage.set_attribute("data-dragging", "false").ok();
        }) as Box<dyn FnMut()>);
        window()
            .add_event_listener_with_callback("blur", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
}

/// PointerEvent の pointerId は web-sys の feature に無いため Reflect で読む。
fn pointer_id_of(e: &web_sys::Event) -> i32 {
    js_sys::Reflect::get(e.as_ref(), &JsValue::from_str("pointerId"))
        .ok()
        .and_then(|v| v.as_f64())
        .unwrap_or(-1.0) as i32
}

fn update_joy_from_point(joy: &mut Joy, client_x: f64, client_y: f64) {
    let dx = client_x - joy.origin_x;
    let dy = client_y - joy.origin_y;
    let dist = dx.hypot(dy);
    if !joy.mode_float {
        // dock モードでは floatShwon は使わない
    } else if !joy.float_shown && dist >= 5.0 {
        joy.float_shown = true;
    }
    let clamped = dist.min(JOY_MAX_RADIUS);
    if dist > 0.001 {
        joy.nx = (dx / dist) * (clamped / JOY_MAX_RADIUS);
        joy.ny = (dy / dist) * (clamped / JOY_MAX_RADIUS);
        joy.mag = clamped / JOY_MAX_RADIUS;
    } else {
        joy.nx = 0.0;
        joy.ny = 0.0;
        joy.mag = 0.0;
    }
}

fn register_pointer(ui: &Shared) {
    let stage = ui.borrow().stage.clone();
    {
        let ui2 = ui.clone();
        let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
            let Ok(me) = e.clone().dyn_into::<MouseEvent>() else {
                return;
            };
            // 原本: マウスは左ボタンのみ（pointerType は Reflect で読む）
            let pointer_type = js_sys::Reflect::get(e.as_ref(), &JsValue::from_str("pointerType"))
                .ok()
                .and_then(|v| v.as_string());
            if pointer_type.as_deref() == Some("mouse") && me.button() != 0 {
                return;
            }
            let mut ui = ui2.borrow_mut();
            if ui.joy.active {
                return;
            }
            unlock_audio(&mut ui);
            let pid = pointer_id_of(&e);
            ui.stage.set_pointer_capture(pid).ok();
            ui.stage.set_attribute("data-dragging", "true").ok();

            let dock_rect = ui.dock_el.get_bounding_client_rect();
            let dock_cx = dock_rect.left() + dock_rect.width() * 0.5;
            let dock_cy = dock_rect.top() + dock_rect.height() * 0.5;
            let is_on_dock = (me.client_x() as f64 - dock_cx).hypot(me.client_y() as f64 - dock_cy)
                <= dock_rect.width() * 0.62;

            ui.joy.active = true;
            ui.joy.pointer_id = pid;
            if is_on_dock {
                ui.joy.mode_float = false;
                ui.joy.origin_x = dock_cx;
                ui.joy.origin_y = dock_cy;
                ui.joy.float_shown = false;
                let (cx, cy) = (me.client_x() as f64, me.client_y() as f64);
                update_joy_from_point(&mut ui.joy, cx, cy);
            } else {
                ui.joy.mode_float = true;
                ui.joy.origin_x = me.client_x() as f64;
                ui.joy.origin_y = me.client_y() as f64;
                ui.joy.nx = 0.0;
                ui.joy.ny = 0.0;
                ui.joy.mag = 0.0;
                ui.joy.float_shown = false;
            }
        }) as Box<dyn FnMut(web_sys::Event)>);
        stage
            .add_event_listener_with_callback("pointerdown", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    {
        let ui2 = ui.clone();
        let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
            let Ok(me) = e.clone().dyn_into::<MouseEvent>() else {
                return;
            };
            let mut ui = ui2.borrow_mut();
            if !ui.joy.active || ui.joy.pointer_id != pointer_id_of(&e) {
                return;
            }
            let (cx, cy) = (me.client_x() as f64, me.client_y() as f64);
            update_joy_from_point(&mut ui.joy, cx, cy);
        }) as Box<dyn FnMut(web_sys::Event)>);
        stage
            .add_event_listener_with_callback("pointermove", closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
    for event_name in ["pointerup", "pointercancel"] {
        let ui2 = ui.clone();
        let stage2 = stage.clone();
        let closure = Closure::wrap(Box::new(move |e: web_sys::Event| {
            let mut ui = ui2.borrow_mut();
            if !ui.joy.active || ui.joy.pointer_id != pointer_id_of(&e) {
                return;
            }
            ui.stage.release_pointer_capture(ui.joy.pointer_id).ok();
            ui.joy.active = false;
            ui.joy.pointer_id = -1;
            ui.joy.nx = 0.0;
            ui.joy.ny = 0.0;
            ui.joy.mag = 0.0;
            ui.joy.float_shown = false;
            ui.stage.set_attribute("data-dragging", "false").ok();
        }) as Box<dyn FnMut(web_sys::Event)>);
        stage2
            .add_event_listener_with_callback(event_name, closure.as_ref().unchecked_ref())
            .ok();
        closure.forget();
    }
}

/// リアルタイム自律夢遊ループ（原本の setTimeout 再帰スケジューリング）。
#[allow(clippy::type_complexity)]
fn start_drift_loop(ui: &Shared) {
    let holder: Rc<RefCell<Option<Closure<dyn FnMut()>>>> = Rc::new(RefCell::new(None));
    let holder2 = holder.clone();
    let ui2 = ui.clone();
    let closure = Closure::wrap(Box::new(move || {
        {
            let mut ui = ui2.borrow_mut();
            if !document().hidden() {
                let latest = ui.state.clone();
                let breathed =
                    ambient_temperature_for(latest.depth, latest.rnn.steps, latest.dread);
                let tempered = if (breathed - latest.temperature).abs() >= 0.02 {
                    set_dream_temperature(latest, breathed)
                } else {
                    latest
                };
                let facing = ui.cam.facing_angle;
                let next = drift_dream_tick(tempered, Some(facing));
                ui.state = next;
                if ui.state.last_event.kind == DreamEventKind::Consumed {
                    handle_event_effects(&mut ui);
                } else {
                    sync_meta_and_persistence(&mut ui);
                }
            }
        }
        let interval = {
            let ui = ui2.borrow();
            (2050.0 - (ui.state.temperature - MIN_TEMPERATURE) * 760.0 - ui.state.dread * 420.0)
                .clamp(760.0, 2150.0)
                .round() as i32
        };
        if let Some(cb) = holder2.borrow().as_ref() {
            window()
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    cb.as_ref().unchecked_ref(),
                    interval,
                )
                .ok();
        }
    }) as Box<dyn FnMut()>);
    // 初回は即時ではなく 1 回分の間隔を置いて開始する（原本も scheduleNext から）
    let interval = {
        let ui = ui.borrow();
        (2050.0 - (ui.state.temperature - MIN_TEMPERATURE) * 760.0 - ui.state.dread * 420.0)
            .clamp(760.0, 2150.0)
            .round() as i32
    };
    *holder.borrow_mut() = Some(closure);
    {
        let h = holder.borrow();
        if let Some(cb) = h.as_ref() {
            window()
                .set_timeout_with_callback_and_timeout_and_arguments_0(
                    cb.as_ref().unchecked_ref(),
                    interval,
                )
                .ok();
        }
    }
}

/// 1 歩移動の試行（斜め入力での壁スライド付き）。
fn attempt_step(ui: &mut Ui, primary: DreamDir, secondary: Option<DreamDir>, now: f64) {
    // 原本は applyTransition を連鎖させる（blocked でも向き変更は状態へ残る）
    let mut res = move_dream(ui.state.clone(), primary);
    if res.last_event.kind == DreamEventKind::Blocked {
        if let Some(sec) = secondary {
            res = move_dream(res, sec);
        }
    }
    let blocked = res.last_event.kind == DreamEventKind::Blocked;
    apply_transition(ui, res);
    if blocked {
        ui.mc.pushing_blocked = true;
    } else {
        ui.mc.pushing_blocked = false;
        ui.mc.blocked_hold_sec = 0.0;
        ui.mc.last_step_ms = now;
    }
}

fn pick_dirs(vx: f64, vy: f64) -> (DreamDir, Option<DreamDir>) {
    let horiz = if vx >= 0.0 {
        DreamDir::Right
    } else {
        DreamDir::Left
    };
    let vert = if vy >= 0.0 {
        DreamDir::Down
    } else {
        DreamDir::Up
    };
    if vx.abs() >= vy.abs() {
        (horiz, if vy.abs() >= 0.35 { Some(vert) } else { None })
    } else {
        (vert, if vx.abs() >= 0.35 { Some(horiz) } else { None })
    }
}

#[allow(clippy::type_complexity)]
fn start_render_loop(ui: &Shared) {
    let holder: Rc<RefCell<Option<Closure<dyn FnMut(f64)>>>> = Rc::new(RefCell::new(None));
    let holder2 = holder.clone();
    let ui2 = ui.clone();
    let closure = Closure::wrap(Box::new(move |now: f64| {
        {
            let mut ui = ui2.borrow_mut();
            render_frame(&mut ui, now);
        }
        {
            let h = holder2.borrow();
            if let Some(cb) = h.as_ref() {
                window()
                    .request_animation_frame(cb.as_ref().unchecked_ref())
                    .ok();
            }
        }
    }) as Box<dyn FnMut(f64)>);
    *holder.borrow_mut() = Some(closure);
    {
        let h = holder.borrow();
        if let Some(cb) = h.as_ref() {
            window()
                .request_animation_frame(cb.as_ref().unchecked_ref())
                .ok();
        }
    }
}

/// 連続歩行・ジョイスティック DOM 同期・光錐同期・心音・描画（原本 render のコア）。
fn render_frame(ui: &mut Ui, now: f64) {
    let dt = ((now - ui.last_frame_ms) / 1000.0).clamp(0.001, 0.05);
    ui.last_frame_ms = now;

    // 0. ジョイスティック＆キーボード入力の合成
    let (mut ix, mut iy) = (0.0, 0.0);
    if ui.joy.active && ui.joy.mag >= JOY_DEADZONE {
        ix = ui.joy.nx;
        iy = ui.joy.ny;
    } else if !ui.keys.is_empty() {
        if ui.keys.contains(&DreamDir::Left) {
            ix -= 1.0;
        }
        if ui.keys.contains(&DreamDir::Right) {
            ix += 1.0;
        }
        if ui.keys.contains(&DreamDir::Up) {
            iy -= 1.0;
        }
        if ui.keys.contains(&DreamDir::Down) {
            iy += 1.0;
        }
        let k_len = ix.hypot(iy);
        if k_len > 0.0 {
            ix /= k_len;
            iy /= k_len;
        }
    }
    let in_mag = ix.hypot(iy);
    let is_moving = in_mag >= JOY_DEADZONE;

    // ジョイスティック DOM の同期
    {
        let stage_rect = ui.stage.get_bounding_client_rect();
        if ui.joy.active && ui.joy.mode_float && ui.joy.float_shown {
            if let Some(html) = crate::dom::html(&ui.float_el) {
                let style = html.style();
                let _ = style.set_property(
                    "left",
                    &format!("{}px", ui.joy.origin_x - stage_rect.left()),
                );
                let _ =
                    style.set_property("top", &format!("{}px", ui.joy.origin_y - stage_rect.top()));
            }
            ui.float_el.set_attribute("data-visible", "true").ok();
            if let Some(html) = crate::dom::html(&ui.float_knob) {
                let _ = html.style().set_property(
                    "transform",
                    &format!(
                        "translate3d({:.1}px, {:.1}px, 0)",
                        ui.joy.nx * JOY_MAX_RADIUS,
                        ui.joy.ny * JOY_MAX_RADIUS
                    ),
                );
            }
            ui.float_knob.set_attribute("data-spring", "false").ok();
            ui.dock_el.set_attribute("data-hidden", "true").ok();
            ui.dock_el.set_attribute("data-active", "false").ok();
        } else {
            ui.float_el.set_attribute("data-visible", "false").ok();
            let dragging_dock = ui.joy.active && !ui.joy.mode_float;
            ui.dock_el.set_attribute("data-hidden", "false").ok();
            ui.dock_el
                .set_attribute(
                    "data-active",
                    if dragging_dock || is_moving {
                        "true"
                    } else {
                        "false"
                    },
                )
                .ok();
            if let Some(html) = crate::dom::html(&ui.dock_knob) {
                let vis_x = if dragging_dock { ui.joy.nx } else { ix * 0.85 };
                let vis_y = if dragging_dock { ui.joy.ny } else { iy * 0.85 };
                let _ = html.style().set_property(
                    "transform",
                    &format!(
                        "translate3d({:.1}px, {:.1}px, 0)",
                        vis_x * JOY_MAX_RADIUS,
                        vis_y * JOY_MAX_RADIUS
                    ),
                );
            }
            ui.dock_knob
                .set_attribute("data-spring", if dragging_dock { "false" } else { "true" })
                .ok();
        }
    }

    // 連続移動アキュムレータ・壁押し当て溶解・佇み自動しおり
    if is_moving {
        ui.mc.still_sec = 0.0;
        let norm_mag = ((in_mag - JOY_DEADZONE) / (1.0 - JOY_DEADZONE)).min(1.0);
        let steps_per_sec = 1.9 + norm_mag * 3.4;

        if !ui.mc.was_moving && now - ui.mc.last_step_ms > 120.0 {
            // 倒し始めの 1 歩は即座に反応
            let (pri, sec) = pick_dirs(ix, iy);
            attempt_step(ui, pri, sec, now);
            ui.mc.accum_x = 0.0;
            ui.mc.accum_y = 0.0;
        } else {
            ui.mc.accum_x += ix * steps_per_sec * dt;
            ui.mc.accum_y += iy * steps_per_sec * dt;
            if ui.mc.accum_x.abs() >= 1.0 || ui.mc.accum_y.abs() >= 1.0 {
                if ui.mc.accum_x.abs() >= ui.mc.accum_y.abs() {
                    let pri = if ui.mc.accum_x > 0.0 {
                        DreamDir::Right
                    } else {
                        DreamDir::Left
                    };
                    let sec = if iy.abs() >= 0.35 {
                        Some(if iy > 0.0 {
                            DreamDir::Down
                        } else {
                            DreamDir::Up
                        })
                    } else {
                        None
                    };
                    ui.mc.accum_x -= ui.mc.accum_x.signum();
                    attempt_step(ui, pri, sec, now);
                } else {
                    let pri = if ui.mc.accum_y > 0.0 {
                        DreamDir::Down
                    } else {
                        DreamDir::Up
                    };
                    let sec = if ix.abs() >= 0.35 {
                        Some(if ix > 0.0 {
                            DreamDir::Right
                        } else {
                            DreamDir::Left
                        })
                    } else {
                        None
                    };
                    ui.mc.accum_y -= ui.mc.accum_y.signum();
                    attempt_step(ui, pri, sec, now);
                }
            }
        }

        // 壁に押し当て続けると夢の波紋で道が溶け開く
        if ui.mc.pushing_blocked {
            ui.mc.blocked_hold_sec += dt;
            if ui.mc.blocked_hold_sec >= BLOCKED_DISSOLVE_SEC {
                ui.mc.blocked_hold_sec = 0.0;
                ui.mc.pushing_blocked = false;
                let cur = ui.state.clone();
                apply_transition(ui, pulse_dream(cur));
            }
        }
        ui.mc.was_moving = true;
    } else {
        ui.mc.accum_x = 0.0;
        ui.mc.accum_y = 0.0;
        ui.mc.was_moving = false;
        ui.mc.pushing_blocked = false;
        ui.mc.blocked_hold_sec = 0.0;

        // 歩いた後に同じ場所で静かに佇むと記憶の島（しおり）として定着する
        let already_anchored = ui
            .state
            .anchors
            .iter()
            .any(|a| chebyshev(a.x, a.y, ui.state.player.x, ui.state.player.y) <= 1);
        if ui.state.step > 0 && !already_anchored && !document().hidden() {
            ui.mc.still_sec += dt;
            if ui.mc.still_sec >= STILL_ANCHOR_TOTAL_SEC {
                ui.mc.still_sec = 0.0;
                let cur = ui.state.clone();
                apply_transition(ui, toggle_anchor(cur));
            }
        } else {
            ui.mc.still_sec = 0.0;
        }
    }

    // 光錐の向きを滑らかにアナログ角へ追従させ、影の視認を即時同期
    let target_angle = if is_moving {
        iy.atan2(ix)
    } else {
        facing_angle(ui.state.player.facing)
    };
    let mut angle_diff = target_angle - ui.cam.facing_angle;
    while angle_diff > std::f64::consts::PI {
        angle_diff -= std::f64::consts::PI * 2.0;
    }
    while angle_diff < -std::f64::consts::PI {
        angle_diff += std::f64::consts::PI * 2.0;
    }
    ui.cam.facing_angle += angle_diff * 0.18;

    {
        let cur = ui.state.clone();
        let (synced, newly_spotted) = sync_stalker_visibility(cur, ui.cam.facing_angle);
        let changed = synced.stalkers.len() != ui.state.stalkers.len()
            || synced
                .stalkers
                .iter()
                .zip(ui.state.stalkers.iter())
                .any(|(a, b)| a.seen != b.seen)
            || (synced.dread - ui.state.dread).abs() > f64::EPSILON;
        if changed {
            ui.state = synced;
            if newly_spotted && now - ui.last_spot_sfx_ms > 1300.0 {
                ui.last_spot_sfx_ms = now;
                sfx::sfx_stalker_spot();
                ui.cam.spot_flash = 0.55;
                ui.cam.shake = ui.cam.shake.max(5.2);
                if ui.audio_unlocked && !sfx::is_muted() {
                    let s = &ui.state;
                    sfx::update_ambience(&s.domain_weights, s.temperature, s.depth, s.dread);
                }
            }
        }
    }

    // 影との距離・見つめ合いに応じた心音ループ
    if ui.audio_unlocked && !sfx::is_muted() && ui.state.dread >= 0.24 {
        let hb_interval = (1180.0 - (ui.state.dread - 0.24) * 980.0).max(420.0);
        if now - ui.last_heartbeat_ms >= hb_interval {
            ui.last_heartbeat_ms = now;
            sfx::sfx_heartbeat(ui.state.dread);
        }
    }

    // 滑らかなカメラ・隠れ状態・領域重み・恐怖度補間
    let lerp = 0.14;
    ui.cam.px += (ui.state.player.x as f64 - ui.cam.px) * lerp;
    ui.cam.py += (ui.state.player.y as f64 - ui.cam.py) * lerp;
    ui.cam.x += (ui.state.player.x as f64 - ui.cam.x) * (lerp * 0.65);
    ui.cam.y += (ui.state.player.y as f64 - ui.cam.y) * (lerp * 0.65);
    ui.cam.bump_x *= 0.76;
    ui.cam.bump_y *= 0.76;
    ui.cam.descend_flash = (ui.cam.descend_flash - 0.02).max(0.0);
    ui.cam.consumed_flash = (ui.cam.consumed_flash - 0.015).max(0.0);
    ui.cam.spot_flash = (ui.cam.spot_flash - 0.04).max(0.0);
    ui.cam.shake *= 0.86;
    ui.cam.pulse_wave = (ui.cam.pulse_wave - 0.025).max(0.0);
    ui.cam.smooth_dread += (ui.state.dread - ui.cam.smooth_dread) * 0.07;
    for i in 0..RNN_DIM {
        ui.smooth_h[i] += (ui.state.rnn.h[i] - ui.smooth_h[i]) * 0.055;
    }
    for d in DOMAIN_IDS {
        let idx = d.idx();
        ui.smooth_weights[idx] += (ui.state.domain_weights[idx] - ui.smooth_weights[idx]) * 0.055;
    }

    draw(ui, now);
}

// ============================================================
// Canvas 2D 描画（コア）
// ============================================================

fn css(rgb: [i32; 3], alpha: f64) -> JsValue {
    JsValue::from_str(&rgb_css(rgb, alpha))
}

fn draw(ui: &mut Ui, now: f64) {
    let time_sec = now / 1000.0;
    let rect = ui.stage.get_bounding_client_rect();
    let width = rect.width().max(1.0);
    let height = rect.height().max(1.0);
    let dpr = window().device_pixel_ratio().clamp(1.0, 2.0);
    let pw = (width * dpr).floor() as u32;
    let ph = (height * dpr).floor() as u32;
    if ui.canvas.width() != pw || ui.canvas.height() != ph {
        ui.canvas.set_width(pw);
        ui.canvas.set_height(ph);
    }

    let ctx = &ui.ctx;
    let s = &ui.state;
    let cam = &ui.cam;
    let sw = ui.smooth_weights;

    ctx.save();
    let _ = ctx.scale(dpr, dpr);

    // カメラ震え
    let dread = cam.smooth_dread;
    if cam.shake > 0.2 || dread > 0.65 {
        let trem = cam.shake + (dread - 0.65).max(0.0) * 4.5;
        let _ = ctx.translate(
            ((time_sec * 53.0).sin() * 0.6 + (time_sec * 31.0).cos() * 0.4) * trem,
            ((time_sec * 47.0).cos() * 0.6 + (time_sec * 29.0).sin() * 0.4) * trem,
        );
    }

    let fog_rgb = blend_domain_colors(&sw, ColorChannel::Fog);
    let accent_rgb = blend_domain_colors(&sw, ColorChannel::Accent);
    let ink_rgb = blend_domain_colors(&sw, ColorChannel::Ink);

    // 背景：中心に微かな余韻を帯びた深い闇霧グラデーション
    if let Ok(bg) = ctx.create_radial_gradient(
        width * 0.5 + (time_sec * 0.35).sin() * 24.0,
        height * 0.48 + (time_sec * 0.28).cos() * 18.0,
        width.min(height) * 0.06,
        width * 0.5,
        height * 0.5,
        width.max(height) * 0.78,
    ) {
        let _ = bg.add_color_stop(
            0.0,
            &rgb_css(
                [
                    (fog_rgb[0] + 8).min(255),
                    (fog_rgb[1] + 9).min(255),
                    (fog_rgb[2] + 11).min(255),
                ],
                1.0,
            ),
        );
        let _ = bg.add_color_stop(1.0, &rgb_css(fog_rgb, 1.0));
        ctx.set_fill_style(&JsValue::from(bg));
    } else {
        ctx.set_fill_style(&css(fog_rgb, 1.0));
    }
    ctx.fill_rect(0.0, 0.0, width, height);

    let tile_sz = (width.min(height) / 9.8).clamp(40.0, 64.0);
    let center_x = width / 2.0;
    let center_y = height / 2.0;
    let w2s = |wx: f64, wy: f64| {
        (
            center_x + (wx - cam.x + cam.bump_x) * tile_sz,
            center_y + (wy - cam.y + cam.bump_y) * tile_sz,
        )
    };

    // 記憶されているタイル群
    let tiles_snapshot: Vec<DreamTile> = s.tiles.values().cloned().collect();
    for tile in &tiles_snapshot {
        let (sx, sy) = w2s(tile.x as f64, tile.y as f64);
        if sx + tile_sz * 1.5 < -tile_sz
            || sx - tile_sz * 1.5 > width + tile_sz
            || sy + tile_sz * 1.5 < -tile_sz
            || sy - tile_sz * 1.5 > height + tile_sz
        {
            continue;
        }
        let dist_from_player =
            ((tile.x as f64 - cam.px).powi(2) + (tile.y as f64 - cam.py).powi(2)).sqrt();
        let vision_fade =
            (1.0 - (dist_from_player - (VIEW_RADIUS as f64 - 2.0)) / 2.8).clamp(0.0, 1.0);
        let alpha = (tile.memory * vision_fade).clamp(0.0, 1.0);
        if alpha <= 0.025 {
            continue;
        }
        let floor_rgb = blend_domain_colors(&tile.domain_blend, ColorChannel::Floor);
        let wall_rgb = blend_domain_colors(&tile.domain_blend, ColorChannel::Wall);
        let accent_t = blend_domain_colors(&tile.domain_blend, ColorChannel::Accent);
        let ink_t = blend_domain_colors(&tile.domain_blend, ColorChannel::Ink);
        let half = tile_sz / 2.0;

        // 床ベース（継ぎ目防止に僅かに広げる）
        ctx.set_fill_style(&css(floor_rgb, alpha));
        ctx.fill_rect(
            sx - half - 0.75,
            sy - half - 0.75,
            tile_sz + 1.5,
            tile_sz + 1.5,
        );

        // 領域境界の滲みウォッシュ
        if tile.bleed_shock > 0.14 {
            if let Ok(bleed) =
                ctx.create_radial_gradient(sx, sy, tile_sz * 0.06, sx, sy, tile_sz * 1.02)
            {
                let _ = bleed.add_color_stop(
                    0.0,
                    &rgb_css(accent_t, alpha * (0.11 + tile.bleed_shock * 0.18)),
                );
                let _ = bleed.add_color_stop(1.0, &rgb_css(accent_t, 0.0));
                ctx.set_fill_style(&JsValue::from(bleed));
                ctx.begin_path();
                let _ = ctx.arc(sx, sy, tile_sz * 1.02, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
        }

        match tile.kind {
            TileKind::Wall | TileKind::Window | TileKind::Shelf => {
                let inset = tile_sz * 0.07;
                ctx.set_fill_style(&css(wall_rgb, alpha));
                ctx.fill_rect(
                    sx - half + inset,
                    sy - half + inset,
                    tile_sz - inset * 2.0,
                    tile_sz - inset * 2.0,
                );
                if tile.kind == TileKind::Window {
                    ctx.set_fill_style(&css(accent_t, alpha * 0.5));
                    ctx.fill_rect(
                        sx - tile_sz * 0.22,
                        sy - tile_sz * 0.3,
                        tile_sz * 0.44,
                        tile_sz * 0.6,
                    );
                } else if tile.kind == TileKind::Shelf {
                    ctx.set_stroke_style(&css(ink_t, alpha * 0.4));
                    ctx.set_line_width(1.0);
                    for k in 1..4 {
                        let ly = sy - half + tile_sz * (k as f64) / 4.0;
                        ctx.begin_path();
                        ctx.move_to(sx - half + inset, ly);
                        ctx.line_to(sx + half - inset, ly);
                        ctx.stroke();
                    }
                }
            }
            TileKind::Water => {
                let deep = [
                    (wall_rgb[0] as f64 * 0.58).round().max(8.0) as i32,
                    (wall_rgb[1] as f64 * 0.94 + 14.0).round().max(20.0) as i32,
                    (wall_rgb[2] as f64 * 1.2 + 24.0).round().max(36.0) as i32,
                ];
                ctx.set_fill_style(&css(deep, alpha * 0.94));
                ctx.begin_path();
                let _ = ctx.arc(sx, sy, tile_sz * 0.46, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
                let wave = (time_sec * 1.65 + tile.x as f64 * 0.9 + tile.y as f64 * 0.7).sin();
                ctx.set_stroke_style(&css(ink_t, alpha * (0.18 + wave.abs() * 0.16)));
                ctx.set_line_width(1.1);
                ctx.begin_path();
                ctx.move_to(sx - tile_sz * 0.28, sy - tile_sz * 0.1 + wave * 2.8);
                ctx.line_to(sx + tile_sz * 0.26, sy - tile_sz * 0.08 + wave * 2.0);
                ctx.stroke();
            }
            TileKind::Rail => {
                let n_rail =
                    s.tiles.get(&(tile.x, tile.y - 1)).map(|t| t.kind) == Some(TileKind::Rail);
                let s_rail =
                    s.tiles.get(&(tile.x, tile.y + 1)).map(|t| t.kind) == Some(TileKind::Rail);
                let vertical = n_rail || s_rail;
                ctx.set_stroke_style(&css(ink_t, alpha * 0.55));
                ctx.set_line_width(2.0);
                for off in [-0.16, 0.16] {
                    ctx.begin_path();
                    if vertical {
                        ctx.move_to(sx + off * tile_sz, sy - half);
                        ctx.line_to(sx + off * tile_sz, sy + half);
                    } else {
                        ctx.move_to(sx - half, sy + off * tile_sz);
                        ctx.line_to(sx + half, sy + off * tile_sz);
                    }
                    ctx.stroke();
                }
            }
            TileKind::Lamp => {
                if let Ok(glow) = ctx.create_radial_gradient(sx, sy, 1.0, sx, sy, tile_sz * 0.9) {
                    let _ = glow.add_color_stop(0.0, &rgb_css(accent_t, alpha * 0.5));
                    let _ = glow.add_color_stop(1.0, &rgb_css(accent_t, 0.0));
                    ctx.set_fill_style(&JsValue::from(glow));
                    ctx.fill_rect(sx - tile_sz, sy - tile_sz, tile_sz * 2.0, tile_sz * 2.0);
                }
                ctx.set_fill_style(&css(accent_t, alpha));
                ctx.begin_path();
                let _ = ctx.arc(sx, sy, tile_sz * 0.09, 0.0, std::f64::consts::PI * 2.0);
                ctx.fill();
            }
            TileKind::Rift => {
                ctx.set_fill_style(&css([5, 3, 10], alpha));
                ctx.fill_rect(sx - half, sy - half, tile_sz, tile_sz);
                let rot = time_sec * 0.9 + (tile.x * 7 + tile.y * 13) as f64;
                ctx.set_stroke_style(&css(accent_t, alpha * 0.85));
                ctx.set_line_width(2.0);
                ctx.begin_path();
                let _ = ctx.arc(sx, sy, tile_sz * 0.3, rot, rot + std::f64::consts::PI * 1.4);
                ctx.stroke();
                ctx.begin_path();
                let _ = ctx.arc(
                    sx,
                    sy,
                    tile_sz * 0.16,
                    -rot * 1.3,
                    -rot * 1.3 + std::f64::consts::PI * 1.2,
                );
                ctx.stroke();
            }
            TileKind::Floor => {}
        }

        // 忘却しかけたタイルに浮かぶ文字残滓
        if tile.memory < 0.9 {
            let g_alpha = ((1.0 - tile.memory) * 1.4).clamp(0.0, 0.85) * alpha;
            if g_alpha > 0.03 {
                ctx.set_font(&format!(
                    "400 {}px \"Shippori Mincho\", \"Hiragino Mincho ProN\", serif",
                    (tile_sz * 0.34).round()
                ));
                ctx.set_text_align("center");
                ctx.set_text_baseline("middle");
                ctx.set_fill_style(&css(ink_t, g_alpha));
                let _ = ctx.fill_text(&tile.glyph, sx, sy);
            }
        }

        // モチーフ（リング＋生成名。線画シルエットは未移植）
        if let Some(motif) = &tile.motif {
            let pulse = 0.5 + 0.5 * (time_sec * 2.2 + (tile.x + tile.y) as f64).sin();
            ctx.set_stroke_style(&css(accent_t, alpha * (0.55 + pulse * 0.35)));
            ctx.set_line_width(if motif.generation >= 2 { 2.4 } else { 1.6 });
            ctx.begin_path();
            let _ = ctx.arc(sx, sy, tile_sz * 0.3, 0.0, std::f64::consts::PI * 2.0);
            ctx.stroke();
            ctx.set_fill_style(&css(accent_t, alpha));
            ctx.begin_path();
            let _ = ctx.arc(sx, sy, tile_sz * 0.07, 0.0, std::f64::consts::PI * 2.0);
            ctx.fill();
            ctx.set_font(&format!(
                "400 {}px \"Shippori Mincho\", \"Hiragino Mincho ProN\", serif",
                (tile_sz * 0.26).round().max(10.0)
            ));
            ctx.set_text_align("center");
            ctx.set_text_baseline("bottom");
            ctx.set_fill_style(&css(ink_t, alpha * 0.92));
            let _ = ctx.fill_text(&motif.name, sx, sy - tile_sz * 0.36);
        }
    }

    // アンカー結界（5×5 の記憶の島）
    for a in &s.anchors {
        let (ax, ay) = w2s(a.x as f64, a.y as f64);
        let size = tile_sz * (ANCHOR_RADIUS as f64 * 2.0 + 1.0);
        ctx.set_stroke_style(&JsValue::from_str("rgba(216, 178, 106, 0.5)"));
        ctx.set_line_width(1.4);
        ctx.stroke_rect(ax - size / 2.0, ay - size / 2.0, size, size);
        ctx.set_font(&format!(
            "400 {}px \"Shippori Mincho\", \"Hiragino Mincho ProN\", serif",
            (tile_sz * 0.24).round().max(10.0)
        ));
        ctx.set_text_align("center");
        ctx.set_text_baseline("bottom");
        ctx.set_fill_style(&JsValue::from_str("rgba(216, 178, 106, 0.85)"));
        let _ = ctx.fill_text(&a.label, ax, ay - size / 2.0 - 4.0);
    }

    // 静止時の記憶の島の定着プログレス
    if ui.mc.still_sec > STILL_ANCHOR_DELAY_SEC {
        let progress = ((ui.mc.still_sec - STILL_ANCHOR_DELAY_SEC)
            / (STILL_ANCHOR_TOTAL_SEC - STILL_ANCHOR_DELAY_SEC))
            .clamp(0.0, 1.0);
        let (px_s, py_s) = w2s(cam.px, cam.py);
        ctx.set_stroke_style(&JsValue::from_str(&format!(
            "rgba(216, 178, 106, {:.3})",
            0.25 + progress * 0.55
        )));
        ctx.set_line_width(2.0);
        ctx.begin_path();
        let _ = ctx.arc(
            px_s,
            py_s,
            tile_sz * (0.4 + progress * (ANCHOR_RADIUS as f64 + 0.5)),
            0.0,
            std::f64::consts::PI * 2.0,
        );
        ctx.stroke();
    }

    // 残響の影（DreamStalker）
    for st in &s.stalkers {
        let (sx, sy) = w2s(st.x as f64, st.y as f64);
        if sx < -tile_sz || sx > width + tile_sz || sy < -tile_sz || sy > height + tile_sz {
            continue;
        }
        let dist = ((st.x as f64 - cam.px).powi(2) + (st.y as f64 - cam.py).powi(2)).sqrt();
        let fade = (1.0 - (dist - 5.0) / 3.0).clamp(0.25, 1.0);
        // 細長い影の体
        ctx.set_fill_style(&JsValue::from_str(&format!(
            "rgba(4, 4, 9, {:.3})",
            0.88 * fade
        )));
        ctx.begin_path();
        let _ = ctx.ellipse(
            sx,
            sy,
            tile_sz * 0.2,
            tile_sz * 0.52,
            0.0,
            0.0,
            std::f64::consts::PI * 2.0,
        );
        ctx.fill();
        // 目（光錐に捉えられているときだけ強く光る）
        let eye_alpha = if st.seen { 0.95 } else { 0.35 * fade };
        ctx.set_fill_style(&JsValue::from_str(&format!(
            "rgba(232, 238, 240, {eye_alpha:.3})"
        )));
        for ex in [-0.07, 0.07] {
            ctx.begin_path();
            let _ = ctx.arc(
                sx + ex * tile_sz,
                sy - tile_sz * 0.28,
                tile_sz * 0.035,
                0.0,
                std::f64::consts::PI * 2.0,
            );
            ctx.fill();
        }
        if st.seen || dist < 3.5 {
            ctx.set_font(&format!(
                "400 {}px \"Shippori Mincho\", \"Hiragino Mincho ProN\", serif",
                (tile_sz * 0.24).round().max(10.0)
            ));
            ctx.set_text_align("center");
            ctx.set_text_baseline("bottom");
            ctx.set_fill_style(&JsValue::from_str(&format!(
                "rgba(214, 96, 82, {:.3})",
                if st.seen { 0.9 } else { 0.5 * fade }
            )));
            let _ = ctx.fill_text(&st.name, sx, sy - tile_sz * 0.62);
        }
    }

    // プレイヤー
    let (px_s, py_s) = w2s(cam.px, cam.py);
    ctx.set_fill_style(&css(ink_rgb, 0.95));
    ctx.begin_path();
    let _ = ctx.arc(px_s, py_s, tile_sz * 0.16, 0.0, std::f64::consts::PI * 2.0);
    ctx.fill();
    ctx.set_stroke_style(&css(accent_rgb, 0.9));
    ctx.set_line_width(2.0);
    ctx.begin_path();
    ctx.move_to(px_s, py_s);
    ctx.line_to(
        px_s + ui.cam.facing_angle.cos() * tile_sz * 0.34,
        py_s + ui.cam.facing_angle.sin() * tile_sz * 0.34,
    );
    ctx.stroke();

    // パルスの波紋
    if ui.cam.pulse_wave > 0.0 {
        let pw = ui.cam.pulse_wave;
        ctx.set_stroke_style(&css(ink_rgb, pw * 0.7));
        ctx.set_line_width(2.0);
        ctx.begin_path();
        let _ = ctx.arc(
            px_s,
            py_s,
            (1.0 - pw) * tile_sz * 3.6 + tile_sz * 0.3,
            0.0,
            std::f64::consts::PI * 2.0,
        );
        ctx.stroke();
    }

    // 懐中電灯の光錐＋暗闇ヴィネット
    {
        let ang = ui.cam.facing_angle;
        let reach = 5.8 * tile_sz;
        let grad = ctx.create_radial_gradient(px_s, py_s, tile_sz * 0.4, px_s, py_s, reach);
        if let Ok(g) = grad {
            let _ = g.add_color_stop(0.0, "rgba(250, 244, 220, 0.13)");
            let _ = g.add_color_stop(1.0, "rgba(250, 244, 220, 0)");
            ctx.set_fill_style(&JsValue::from(g));
            ctx.begin_path();
            ctx.move_to(px_s, py_s);
            let _ = ctx.arc(px_s, py_s, reach, ang - 0.64, ang + 0.64);
            ctx.close_path();
            ctx.fill();
        }
        if let Ok(vig) = ctx.create_radial_gradient(
            px_s,
            py_s,
            tile_sz * 2.2,
            px_s,
            py_s,
            width.max(height) * 0.72,
        ) {
            let _ = vig.add_color_stop(0.0, &rgb_css(fog_rgb, 0.0));
            let _ = vig.add_color_stop(1.0, &rgb_css(fog_rgb, 0.88));
            ctx.set_fill_style(&JsValue::from(vig));
            ctx.fill_rect(0.0, 0.0, width, height);
        }
    }

    // 最寄りシグナルへの方向マーカー
    if let Some(sig) = find_nearest_signal(s) {
        let ang = (sig.dy as f64).atan2(sig.dx as f64);
        let mx = px_s + ang.cos() * tile_sz * 1.1;
        let my = py_s + ang.sin() * tile_sz * 1.1;
        ctx.set_fill_style(&css(accent_rgb, 0.8));
        ctx.begin_path();
        ctx.move_to(mx + ang.cos() * 8.0, my + ang.sin() * 8.0);
        ctx.line_to(mx + (ang + 2.5).cos() * 6.0, my + (ang + 2.5).sin() * 6.0);
        ctx.line_to(mx + (ang - 2.5).cos() * 6.0, my + (ang - 2.5).sin() * 6.0);
        ctx.close_path();
        ctx.fill();
    }

    // 霧テキスト（地名・ささやき）
    {
        ctx.set_text_align("center");
        ctx.set_text_baseline("top");
        ctx.set_font(&format!(
            "500 {}px \"Shippori Mincho\", \"Hiragino Mincho ProN\", serif",
            (tile_sz * 0.42).round().max(15.0)
        ));
        ctx.set_fill_style(&css(ink_rgb, 0.92));
        let _ = ctx.fill_text(&s.place_name, width / 2.0, height * 0.07);
        if let Some(w) = &s.whisper {
            ctx.set_font(&format!(
                "400 {}px \"Shippori Mincho\", \"Hiragino Mincho ProN\", serif",
                (tile_sz * 0.3).round().max(12.0)
            ));
            ctx.set_fill_style(&css(ink_rgb, 0.75));
            let _ = ctx.fill_text(&w.text, width / 2.0, height * 0.07 + tile_sz * 0.62);
            if let Some(sub) = &w.sub {
                ctx.set_font(&format!(
                    "400 {}px \"Shippori Mincho\", \"Hiragino Mincho ProN\", serif",
                    (tile_sz * 0.24).round().max(10.0)
                ));
                ctx.set_fill_style(&css(accent_rgb, 0.65));
                let _ = ctx.fill_text(sub, width / 2.0, height * 0.07 + tile_sz * 1.05);
            }
        }
        // 左下の最小メタ（層・領域・温度・しおり数）
        ctx.set_text_align("left");
        ctx.set_text_baseline("bottom");
        ctx.set_font(&format!(
            "400 {}px \"Shippori Mincho\", \"Hiragino Mincho ProN\", serif",
            (tile_sz * 0.24).round().max(10.0)
        ));
        ctx.set_fill_style(&css(ink_rgb, 0.5));
        let meta = format!(
            "第{}層 {} T={:.2} しおり {}/{}",
            s.depth,
            domain_palette(s.dominant_domain).label,
            s.temperature,
            s.anchors.len(),
            MAX_ANCHORS
        );
        let _ = ctx.fill_text(&meta, 14.0, height - 12.0);
    }

    // フラッシュ類
    if ui.cam.descend_flash > 0.0 {
        ctx.set_fill_style(&JsValue::from_str(&format!(
            "rgba(204, 224, 236, {:.3})",
            ui.cam.descend_flash * 0.35
        )));
        ctx.fill_rect(0.0, 0.0, width, height);
    }
    if ui.cam.consumed_flash > 0.0 {
        ctx.set_fill_style(&JsValue::from_str(&format!(
            "rgba(120, 16, 12, {:.3})",
            ui.cam.consumed_flash * 0.5
        )));
        ctx.fill_rect(0.0, 0.0, width, height);
    }
    if ui.cam.spot_flash > 0.0 {
        ctx.set_fill_style(&JsValue::from_str(&format!(
            "rgba(220, 214, 204, {:.3})",
            ui.cam.spot_flash * 0.18
        )));
        ctx.fill_rect(0.0, 0.0, width, height);
    }

    ctx.restore();
}
