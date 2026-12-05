//! 立体音響（spatial）DSP 本体。
//! 元: core/vc/music/spatial.py（`PythonSpatialAudioSource._read_spatial` と
//!     FDN リバーブ）/ core/vc/music/hrtf.py（実測 KEMAR の読み込み）/
//!     core/vc/music/measured.py（実測スピーカー特性と空気吸収 ISO 9613-1）
//!
//! 処理チェーンは Python 版と同一:
//!   モノラル化 → 実測スピーカー FIR（あれば）→ 空気吸収 → 5帯域分割
//!   （Butterworth SOS）→ 帯域ごとの回転＋WFS タップ → HRTF 畳み込み
//!   （overlap-add）→ FDN リバーブ（初期反射＋フィードバック遅延網）→
//!   ウェットバランス追従 → ミックス → 音量 → クリップ。
//! 数値精度の配分も Python 版に合わせる（帯域分割と HRTF 畳み込みは
//! f64、FDN 本体は f32 でワンポールだけ f64、蓄積バッファは f32）。
//!
//! 実測データ（assets/hrtf/kemar_hrir_48k.npz / assets/spatial/
//! speakers.npz）が読めない場合は Python 版と同じく簡易 HRTF モデルと
//! プリセット特性へフォールバックする。
//!
//! フレーム境界は呼び出し側が 20ms（960 サンプル）で区切る前提だが、
//! エンジン自体は任意のサンプル数を受け付ける（Python 版 read() と同じ）。

use std::collections::HashMap;
use std::f64::consts::PI;
use std::io::Read as _;
use std::sync::Arc;

use rustfft::num_complex::{Complex32, Complex64};
use rustfft::FftPlanner;

/// サンプリングレート（Discord 音声は 48kHz 固定）。
pub const SR: usize = 48000;
const SR_F: f64 = 48000.0;

/// 回転モード（元: state['spatial_rot_mode']）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotMode {
    Off,
    Standard,
    ThreeD,
    Live,
}

impl RotMode {
    /// state の文字列から解釈する。未知の値は Python 版の else 分岐
    /// （静止）と同じく Off 扱い。
    pub fn parse(value: &str) -> RotMode {
        match value {
            "standard" => RotMode::Standard,
            "3d" => RotMode::ThreeD,
            "live" => RotMode::Live,
            _ => RotMode::Off,
        }
    }
}

/// 1フレームぶんの再生パラメータ（元: state dict の該当キー）。
/// Python 版は read() のたびに state を読むため、呼び出し側も
/// フレームごとに最新の値を渡すこと。
#[derive(Debug, Clone)]
pub struct SpatialParams {
    /// 音像の距離（元: spatial_distance、既定 2.0。下限 0.1 は処理側で適用）。
    pub distance: f64,
    /// 部屋のリバーブ量（元: spatial_room_size、既定 0.3）。
    pub room_size: f64,
    /// 部屋の広さ m（元: spatial_room_m、既定 6.0）。
    pub room_m: f64,
    /// スピーカー特性キー（元: spatial_speaker、既定 "studio"）。
    pub speaker: String,
    /// 回転モード（元: spatial_rot_mode）。
    pub rot_mode: RotMode,
    /// FDN ウェット量（元: fdn_wet。None なら room_size * 0.6）。
    pub fdn_wet: Option<f64>,
    /// 音量（元: volume、0.0〜2.0 にクリップされる）。
    pub volume: f64,
}

impl Default for SpatialParams {
    fn default() -> Self {
        SpatialParams {
            distance: 2.0,
            room_size: 0.3,
            room_m: 6.0,
            speaker: "studio".to_string(),
            rot_mode: RotMode::Standard,
            fdn_wet: None,
            volume: 1.0,
        }
    }
}

// ================================================================ npz / npy

/// .npy の最小パーサ（C 順・リトルエンディアンのみ）。
struct NpyArray {
    descr: String,
    shape: Vec<usize>,
    data: Vec<u8>,
}

impl NpyArray {
    fn parse(bytes: &[u8]) -> Option<NpyArray> {
        if bytes.len() < 10 || &bytes[0..6] != b"\x93NUMPY" {
            return None;
        }
        let (header_len, header_start) = match bytes[6] {
            1 => (u16::from_le_bytes([bytes[8], bytes[9]]) as usize, 10usize),
            2 | 3 => (
                u32::from_le_bytes([bytes[8], bytes[9], bytes[10], bytes[11]]) as usize,
                12usize,
            ),
            _ => return None,
        };
        let header =
            std::str::from_utf8(bytes.get(header_start..header_start + header_len)?).ok()?;
        if header.contains("'fortran_order': True") {
            return None;
        }
        let descr = header
            .split("'descr': '")
            .nth(1)?
            .split('\'')
            .next()?
            .to_string();
        let shape_str = header.split("shape': (").nth(1)?.split(')').next()?;
        let shape: Vec<usize> = shape_str
            .split(',')
            .filter_map(|s| s.trim().parse::<usize>().ok())
            .collect();
        let data = bytes.get(header_start + header_len..)?.to_vec();
        Some(NpyArray { descr, shape, data })
    }

    fn as_f32(&self) -> Option<Vec<f32>> {
        if self.descr != "<f4" {
            return None;
        }
        Some(
            self.data
                .as_chunks::<4>()
                .0
                .iter()
                .map(|c| f32::from_le_bytes(*c))
                .collect(),
        )
    }

    fn as_i64(&self) -> Option<Vec<i64>> {
        if self.descr != "<i8" {
            return None;
        }
        Some(
            self.data
                .as_chunks::<8>()
                .0
                .iter()
                .map(|c| i64::from_le_bytes(*c))
                .collect(),
        )
    }
}

/// npz（zip）から名前指定で .npy を取り出す。
fn npz_member(bytes: &[u8], name: &str) -> Option<Vec<u8>> {
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(bytes)).ok()?;
    let mut file = archive.by_name(name).ok()?;
    let mut out = Vec::new();
    file.read_to_end(&mut out).ok()?;
    Some(out)
}

fn npz_array(bytes: &[u8], name: &str) -> Option<NpyArray> {
    NpyArray::parse(&npz_member(bytes, name)?)
}

// ================================================================ HRTF

/// 仰角キー（Python 版テーブルの高さキー -4.0 / 0.0 / 4.0）。
fn y_index(y: i8) -> usize {
    match y {
        -4 => 0,
        4 => 2,
        _ => 1,
    }
}

/// HRTF テーブル一式（元: hrtf.load_hrtf_tables の戻り値）。
pub struct HrtfTables {
    pub num_directions: usize,
    pub hrir_len: usize,
    /// [y_index][direction] → HRIR（左）。
    table_l: Vec<Vec<Vec<f32>>>,
    table_r: Vec<Vec<Vec<f32>>>,
    /// 実測 KEMAR かどうか（パネルのエンジン行表示用）。
    pub is_real: bool,
}

impl HrtfTables {
    /// HRIR を引く（y は -4 / 0 / 4 のいずれか）。
    pub fn hrir_l(&self, y: i8, dir: usize) -> &[f32] {
        &self.table_l[y_index(y)][dir % self.num_directions]
    }

    pub fn hrir_r(&self, y: i8, dir: usize) -> &[f32] {
        &self.table_r[y_index(y)][dir % self.num_directions]
    }

    /// 簡易 HRTF モデル（元: spatial.py のフォールバック構築部）。
    pub fn synthetic() -> HrtfTables {
        let num_directions = 36; // 10度刻み
        let hrir_len = 96;
        let head_radius = 0.0875f64;
        let vsound = 340.0f64;
        let max_delay = (head_radius / vsound) * SR_F;
        let mut table_l = vec![Vec::new(); 3];
        let mut table_r = vec![Vec::new(); 3];
        for (yi, &y) in [-4.0f64, 0.0, 4.0].iter().enumerate() {
            let elevation_factor = 1.0 + (y * 0.05);
            for idx in 0..num_directions {
                let angle_rad = (idx as f64 * (360.0 / num_directions as f64)) * PI / 180.0;
                let itd_l = (max_delay * (1.0 - angle_rad.sin())) as i32;
                let itd_r = (max_delay * (1.0 + angle_rad.sin())) as i32;
                let atten_l =
                    0.4 + 0.6 * (0.5 * (1.0 + (angle_rad - PI / 2.0).cos())).clamp(0.0, 1.0);
                let atten_r =
                    0.4 + 0.6 * (0.5 * (1.0 + (angle_rad - 3.0 * PI / 2.0).cos())).clamp(0.0, 1.0);
                let mut ir_l = vec![0.0f32; hrir_len];
                let mut ir_r = vec![0.0f32; hrir_len];
                if 0 <= itd_l && itd_l < hrir_len as i32 - 20 {
                    ir_l[itd_l as usize] = atten_l as f32;
                    ir_l[(itd_l + (6.0 * elevation_factor) as i32) as usize] =
                        (-0.25 * atten_l) as f32;
                }
                if 0 <= itd_r && itd_r < hrir_len as i32 - 20 {
                    ir_r[itd_r as usize] = atten_r as f32;
                    ir_r[(itd_r + (6.0 * elevation_factor) as i32) as usize] =
                        (-0.25 * atten_r) as f32;
                }
                table_l[yi].push(ir_l);
                table_r[yi].push(ir_r);
            }
        }
        HrtfTables {
            num_directions,
            hrir_len,
            table_l,
            table_r,
            is_real: false,
        }
    }

    /// 実測 KEMAR（kemar_hrir_48k.npz）から構築する（元: hrtf.py）。
    /// 形が想定と違う場合は None（呼び出し側が簡易モデルへ落とす）。
    pub fn from_kemar_npz(bytes: &[u8]) -> Option<HrtfTables> {
        let left = npz_array(bytes, "hrir_left.npy")?;
        let right = npz_array(bytes, "hrir_right.npy")?;
        let elevations = npz_array(bytes, "elevations.npy")?.as_i64()?;
        let step = npz_array(bytes, "azimuth_step.npy")?.as_i64()?;
        let step = *step.first()?;
        if step <= 0 {
            return None;
        }
        let num_directions = (360 / step) as usize;
        let left_data = left.as_f32()?;
        let right_data = right.as_f32()?;
        if left.shape.len() != 3 || right.shape.len() != 3 {
            return None;
        }
        let hrir_len = left.shape[2];
        if left.shape[1] != num_directions || right.shape != left.shape {
            return None;
        }
        // 計測仰角 → エンジン側の高さキー（元: _ELEVATION_TO_Y）。
        let mut table_l = vec![Vec::new(); 3];
        let mut table_r = vec![Vec::new(); 3];
        for (row, &elevation) in elevations.iter().enumerate() {
            let y = match elevation {
                -30 => -4i8,
                0 => 0i8,
                30 => 4i8,
                _ => return None,
            };
            let yi = y_index(y);
            if !table_l[yi].is_empty() {
                return None;
            }
            let base = row * num_directions * hrir_len;
            for idx in 0..num_directions {
                let start = base + idx * hrir_len;
                table_l[yi].push(left_data.get(start..start + hrir_len)?.to_vec());
                table_r[yi].push(right_data.get(start..start + hrir_len)?.to_vec());
            }
        }
        if table_l.iter().any(|t| t.len() != num_directions) {
            return None;
        }
        Some(HrtfTables {
            num_directions,
            hrir_len,
            table_l,
            table_r,
            is_real: true,
        })
    }
}

// ================================================================ スピーカー実測

/// 実測スピーカー特性 1 件分（元: measured.load_speakers の要素）。
pub struct SpeakerData {
    /// 軸上周波数特性の FIR（256 タップ）。
    pub fir: Vec<f32>,
    /// 指向性 [帯域3][方位72]（5度刻み、正面=1）。
    pub directivity: [[f32; 72]; 3],
}

/// 実測スピーカー特性一式（元: measured.load_speakers の戻り値）。
pub struct SpeakerSet {
    map: HashMap<String, SpeakerData>,
}

pub const SPEAKER_KEYS: [&str; 4] = ["studio", "theater", "pa", "small"];

impl SpeakerSet {
    pub fn from_npz(bytes: &[u8]) -> Option<SpeakerSet> {
        let mut map = HashMap::new();
        for key in SPEAKER_KEYS {
            let fir = npz_array(bytes, &format!("{key}_fir.npy"))?.as_f32()?;
            let dir_arr = npz_array(bytes, &format!("{key}_directivity.npy"))?;
            if dir_arr.shape != [3, 72] {
                return None;
            }
            let dir_data = dir_arr.as_f32()?;
            let mut directivity = [[0.0f32; 72]; 3];
            for band in 0..3 {
                directivity[band].copy_from_slice(&dir_data[band * 72..band * 72 + 72]);
            }
            map.insert(key.to_string(), SpeakerData { fir, directivity });
        }
        Some(SpeakerSet { map })
    }

    /// プリセット名で引く。無ければ studio（元: speakers.get(key) or
    /// speakers['studio']）。
    pub fn get(&self, key: &str) -> &SpeakerData {
        self.map.get(key).unwrap_or_else(|| &self.map["studio"])
    }
}

/// 簡易スピーカープリセット（gains, directivity）。
/// 元: spatial.py の speaker_presets（wall_absorption は本エンジンでは
/// 未使用＝FDN 側で部屋を扱うため読み捨てる）。
fn speaker_preset(name: &str) -> ([f64; 3], [f64; 3]) {
    match name {
        "theater" => ([1.4, 0.9, 0.9], [0.5, 1.2, 2.0]),
        "pa" => ([1.1, 1.2, 1.3], [2.0, 3.5, 6.0]),
        "small" => ([0.4, 1.1, 1.0], [1.0, 1.5, 2.0]),
        _ => ([1.0, 1.0, 1.1], [1.0, 2.0, 3.5]), // studio（未知キーも）
    }
}

// ================================================================ 空気吸収

/// ISO 9613-1 の空気吸収係数（dB/m）。20°C・湿度70%・1気圧。
/// 元: measured._iso9613_alpha_db_per_m。
fn iso9613_alpha_db_per_m(freq_hz: f64) -> f64 {
    let t = 293.15f64;
    let t0 = 293.15f64;
    let pr = 1.0f64;
    let psat = 10.0f64.powf(-6.8346 * (273.16 / t).powf(1.261) + 4.6151);
    let h = 70.0 * psat / pr;
    let fr_o = pr * (24.0 + 4.04e4 * h * (0.02 + h) / (0.391 + h));
    let fr_n = pr
        * (t / t0).powf(-0.5)
        * (9.0 + 280.0 * h * (-4.170 * ((t / t0).powf(-1.0 / 3.0) - 1.0)).exp());
    let f = freq_hz;
    let term = 1.84e-11 * (1.0 / pr) * (t / t0).powf(0.5)
        + (t / t0).powf(-2.5)
            * (0.01275 * (-2239.1 / t).exp() / (fr_o + f * f / fr_o)
                + 0.1068 * (-3352.0 / t).exp() / (fr_n + f * f / fr_n));
    8.686 * f * f * term
}

/// 距離に対する空気吸収ゲイン（元: measured.air_absorption_gain）。
pub fn air_absorption_gain(distance_m: f64, freq_hz: f64) -> f64 {
    let alpha = iso9613_alpha_db_per_m(freq_hz);
    10.0f64.powf(-alpha * distance_m.max(0.0) / 20.0)
}

// ================================================================ WFS タップ

/// 波面合成（WFS）の駆動重みテーブル（元: spatial._wfs_tap_table）。
fn wfs_tap_table(half_aperture_deg: f64, step_deg: f64) -> Vec<(f64, f64)> {
    let mut taps = Vec::new();
    let n = (half_aperture_deg / step_deg).round() as i32;
    for k in -n..=n {
        let off = f64::from(k) * step_deg;
        let w = (PI * off / (2.0 * half_aperture_deg)).cos().powi(2) * off.to_radians().cos();
        if w > 0.01 {
            taps.push((off, w));
        }
    }
    let total: f64 = taps.iter().map(|(_, w)| w).sum();
    taps.iter().map(|(off, w)| (*off, w / total)).collect()
}

// ================================================================ 帯域分割 SOS

/// バイカッド 1 段（a0 = 1 に正規化済み）。
#[derive(Debug, Clone, Copy)]
struct SosSection {
    b: [f64; 3],
    a1: f64,
    a2: f64,
}

fn prewarp(f_hz: f64) -> f64 {
    2.0 * SR_F * (PI * f_hz / SR_F).tan()
}

/// Butterworth 2 次プロトタイプの極（buttap(2)）。
fn prototype_poles() -> [Complex64; 2] {
    [
        Complex64::from_polar(1.0, 3.0 * PI / 4.0),
        Complex64::from_polar(1.0, 5.0 * PI / 4.0),
    ]
}

/// 双線形変換のゲイン: k_z = k_s * Π(c - z_s) / Π(c - p_s)。
fn bilinear_gain(k_s: f64, zeros_s: &[Complex64], poles_s: &[Complex64]) -> f64 {
    let c = 2.0 * SR_F;
    let mut num = Complex64::new(k_s, 0.0);
    for z in zeros_s {
        num *= c - z;
    }
    let mut den = Complex64::new(1.0, 0.0);
    for p in poles_s {
        den *= c - p;
    }
    (num / den).re
}

/// 極の共役ペアから分母係数を作る。
fn section_from_pole(pole_z: Complex64, b: [f64; 3]) -> SosSection {
    SosSection {
        b,
        a1: -2.0 * pole_z.re,
        a2: pole_z.norm_sqr(),
    }
}

fn bilinear_pole(p_s: Complex64) -> Complex64 {
    let c = 2.0 * SR_F;
    (c + p_s) / (c - p_s)
}

/// 2 次ローパス（scipy.signal.iirfilter(2, fc, 'lowpass', 'butter')）。
fn butter_lowpass(fc: f64) -> Vec<SosSection> {
    let wo = prewarp(fc);
    let poles_s: Vec<Complex64> = prototype_poles().iter().map(|p| p * wo).collect();
    let k_s = wo * wo; // lp2lp: k * wo**degree (degree=2)
    let gain = bilinear_gain(k_s, &[], &poles_s);
    let pole_z = bilinear_pole(poles_s[0]);
    vec![section_from_pole(pole_z, [gain, 2.0 * gain, gain])]
}

/// 2 次ハイパス（scipy.signal.iirfilter(2, fc, 'highpass', 'butter')）。
fn butter_highpass(fc: f64) -> Vec<SosSection> {
    let wo = prewarp(fc);
    let poles_s: Vec<Complex64> = prototype_poles().iter().map(|p| wo / p).collect();
    // lp2hp のゲイン補正: k * Re(Π(-z)/Π(-p))。零点なし・極の積=1 で 1。
    let gain = bilinear_gain(1.0, &[Complex64::new(0.0, 0.0); 2], &poles_s);
    let pole_z = bilinear_pole(poles_s[0]);
    vec![section_from_pole(pole_z, [gain, -2.0 * gain, gain])]
}

/// 2 次バンドパス（scipy.signal.iirfilter(2, [flo, fhi], 'bandpass',
/// 'butter') は 4 次＝2 段になる）。
fn butter_bandpass(flo: f64, fhi: f64) -> Vec<SosSection> {
    let wlo = prewarp(flo);
    let whi = prewarp(fhi);
    let wo = (wlo * whi).sqrt();
    let bw = whi - wlo;
    let proto = prototype_poles();
    let p1 = proto[0];
    // s^2 - bw*p*s + wo^2 = 0 の 2 根（もう一方のプロトタイプ極からは
    // 共役が得られる）。
    let bp = bw * p1;
    let disc = (bp * bp - 4.0 * wo * wo).sqrt();
    let s_a = (bp + disc) / 2.0;
    let s_b = (bp - disc) / 2.0;
    let poles_s = [s_a, s_b, s_a.conj(), s_b.conj()];
    let k_s = bw * bw; // lp2bp: k * B**degree (degree=2)
    let gain = bilinear_gain(k_s, &[Complex64::new(0.0, 0.0); 2], &poles_s);
    let pa = bilinear_pole(s_a);
    let pb = bilinear_pole(s_b);
    vec![
        section_from_pole(pa, [gain, 2.0 * gain, gain]),
        section_from_pole(pb, [1.0, -2.0, 1.0]),
    ]
}

/// 5 帯域の SOS 一式（元: spatial.py の band_sos 構築）。
fn band_sos() -> [Vec<SosSection>; 5] {
    [
        butter_lowpass(150.0),
        butter_bandpass(150.0, 500.0),
        butter_bandpass(500.0, 1800.0),
        butter_bandpass(1800.0, 5000.0),
        butter_highpass(5000.0),
    ]
}

/// scipy.signal.sosfilt 相当（DF-II 転置、zi はセクションごとの状態）。
/// scipy は float32 入力でも sos（float64）に合わせて float64 で計算し
/// float64 を返すため、ここも f64 で通す。
fn sosfilt(sos: &[SosSection], zi: &mut [[f64; 2]], x: &[f64]) -> Vec<f64> {
    let mut out = Vec::with_capacity(x.len());
    for &sample in x {
        let mut v = sample;
        for (sec, state) in sos.iter().zip(zi.iter_mut()) {
            let y = sec.b[0] * v + state[0];
            state[0] = sec.b[1] * v - sec.a1 * y + state[1];
            state[1] = sec.b[2] * v - sec.a2 * y;
            v = y;
        }
        out.push(v);
    }
    out
}

// ================================================================ FFT

/// 実数入力の rfft（長さ n にゼロ詰め、n/2+1 本を返す）。
fn rfft64(planner: &mut FftPlanner<f64>, x: &[f64], n: usize) -> Vec<Complex64> {
    let mut buf = vec![Complex64::new(0.0, 0.0); n];
    for (i, &v) in x.iter().enumerate().take(n) {
        buf[i] = Complex64::new(v, 0.0);
    }
    planner.plan_fft_forward(n).process(&mut buf);
    buf.truncate(n / 2 + 1);
    buf
}

/// rfft の逆変換（scipy.fft.irfft 相当、1/n 正規化込み）。
fn irfft64(planner: &mut FftPlanner<f64>, spec: &[Complex64], n: usize) -> Vec<f64> {
    let mut buf = vec![Complex64::new(0.0, 0.0); n];
    buf[..spec.len()].copy_from_slice(spec);
    for i in 1..n / 2 {
        buf[n - i] = buf[i].conj();
    }
    planner.plan_fft_inverse(n).process(&mut buf);
    let scale = 1.0 / n as f64;
    buf.iter().map(|c| c.re * scale).collect()
}

fn rfft32(planner: &mut FftPlanner<f32>, x: &[f32], n: usize) -> Vec<Complex32> {
    let mut buf = vec![Complex32::new(0.0, 0.0); n];
    for (i, &v) in x.iter().enumerate().take(n) {
        buf[i] = Complex32::new(v, 0.0);
    }
    planner.plan_fft_forward(n).process(&mut buf);
    buf.truncate(n / 2 + 1);
    buf
}

fn irfft32(planner: &mut FftPlanner<f32>, spec: &[Complex32], n: usize) -> Vec<f32> {
    let mut buf = vec![Complex32::new(0.0, 0.0); n];
    buf[..spec.len()].copy_from_slice(spec);
    for i in 1..n / 2 {
        buf[n - i] = buf[i].conj();
    }
    planner.plan_fft_inverse(n).process(&mut buf);
    let scale = 1.0 / n as f32;
    buf.iter().map(|c| c.re * scale).collect()
}

/// 線形畳み込み（scipy.signal.oaconvolve(mode='full') 相当、f64）。
fn convolve_full_f64(planner: &mut FftPlanner<f64>, x: &[f64], h: &[f32]) -> Vec<f64> {
    let out_len = x.len() + h.len() - 1;
    let n = out_len.next_power_of_two();
    let sx = rfft64(planner, x, n);
    let h_f64: Vec<f64> = h.iter().map(|&v| f64::from(v)).collect();
    let sh = rfft64(planner, &h_f64, n);
    let prod: Vec<Complex64> = sx.iter().zip(sh.iter()).map(|(a, b)| a * b).collect();
    let mut out = irfft64(planner, &prod, n);
    out.truncate(out_len);
    out
}

/// 線形畳み込み（f32 版。実測スピーカー FIR の長フレーム経路用）。
fn convolve_full_f32(planner: &mut FftPlanner<f32>, x: &[f32], h: &[f32]) -> Vec<f32> {
    let out_len = x.len() + h.len() - 1;
    let n = out_len.next_power_of_two();
    let sx = rfft32(planner, x, n);
    let sh = rfft32(planner, h, n);
    let prod: Vec<Complex32> = sx.iter().zip(sh.iter()).map(|(a, b)| a * b).collect();
    let mut out = irfft32(planner, &prod, n);
    out.truncate(out_len);
    out
}

// ================================================================ FDN リバーブ

/// FDN 行列（Hadamard / 2）。元: spatial._FDN_MATRIX。
const FDN_MATRIX: [[f32; 4]; 4] = [
    [0.5, 0.5, 0.5, 0.5],
    [0.5, -0.5, 0.5, -0.5],
    [0.5, 0.5, -0.5, -0.5],
    [0.5, -0.5, -0.5, 0.5],
];
const FDN_OUT_GAIN: f32 = 0.34;
const ERING_LEN: usize = 16384;

/// FDN リバーブ（元: spatial._fdn_setup / _fdn_reverb）。
struct Fdn {
    room: Option<f64>,
    delays: [usize; 4],
    gains: [f64; 4],
    bufs: [Vec<f32>; 4],
    /// ワンポール低域の状態（scipy.signal.lfilter の zi 相当、f64）。
    lp_state: [f64; 4],
    pos: usize,
    early: Vec<(usize, f32, bool)>,
    ering_l: Vec<f32>,
    ering_r: Vec<f32>,
    epos: usize,
}

impl Fdn {
    fn new() -> Fdn {
        Fdn {
            room: None,
            delays: [0; 4],
            gains: [0.0; 4],
            bufs: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
            lp_state: [0.0; 4],
            pos: 0,
            early: Vec::new(),
            ering_l: vec![0.0; ERING_LEN],
            ering_r: vec![0.0; ERING_LEN],
            epos: 0,
        }
    }

    /// 部屋の広さに合わせて遅延・減衰・初期反射を組み直す。
    fn setup(&mut self, room_m: f64) {
        let size = room_m;
        self.delays = [3.1, 3.7, 4.3, 5.0].map(|f| {
            let ms = size * f;
            ((ms * SR_F / 1000.0) as usize).max(200)
        });
        let rt60 = (0.35 + 0.085 * size).clamp(0.4, 2.6);
        self.gains = self
            .delays
            .map(|d| 10.0f64.powf(-3.0 * (d as f64 / SR_F) / rt60));
        self.bufs = self.delays.map(|d| vec![0.0f32; d + 2048]);
        self.lp_state = [0.0; 4];
        self.pos = 0;
        self.early = [
            (0.9, 0.45, false),
            (1.7, 0.34, true),
            (2.6, 0.25, false),
            (3.8, 0.18, true),
        ]
        .iter()
        .map(|&(ms, gain, cross)| {
            (
                ((size * ms * SR_F / 1000.0) as usize).max(64),
                gain as f32,
                cross,
            )
        })
        .collect();
        self.ering_l = vec![0.0; ERING_LEN];
        self.ering_r = vec![0.0; ERING_LEN];
        self.epos = 0;
        self.room = Some(size);
    }

    /// ウェット信号（未スケール）を返す。
    fn reverb(&mut self, in_l: &[f32], in_r: &[f32], room_m: f64) -> (Vec<f32>, Vec<f32>) {
        let n = in_l.len();
        if self.room != Some(room_m) {
            self.setup(room_m);
        }
        let mut out_l = vec![0.0f32; n];
        let mut out_r = vec![0.0f32; n];

        // --- 初期反射（純粋な遅延。フレーム一括で書いてから読む） ---
        for i in 0..n {
            let idx = (self.epos + i) % ERING_LEN;
            self.ering_l[idx] = in_l[i];
            self.ering_r[idx] = in_r[i];
        }
        for ei in 0..self.early.len() {
            let (dly, gain, cross) = self.early[ei];
            for i in 0..n {
                let ridx =
                    ((self.epos + i) as i64 - dly as i64).rem_euclid(ERING_LEN as i64) as usize;
                if cross {
                    out_l[i] += gain * self.ering_r[ridx];
                    out_r[i] += gain * self.ering_l[ridx];
                } else {
                    out_l[i] += gain * self.ering_l[ridx];
                    out_r[i] += gain * self.ering_r[ridx];
                }
            }
        }
        self.epos += n;

        // --- FDN 本体（ブロック処理） ---
        const BLOCK: usize = 192;
        const DAMP: f64 = 0.42;
        let b0 = 1.0 - DAMP;
        let mut start = 0;
        while start < n {
            let m = (n - start).min(BLOCK);
            let mut delayed: [Vec<f32>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            let mut damped: [Vec<f32>; 4] = [Vec::new(), Vec::new(), Vec::new(), Vec::new()];
            for ch in 0..4 {
                let len = self.bufs[ch].len() as i64;
                let mut d = vec![0.0f32; m];
                let mut dm = vec![0.0f32; m];
                let mut state = self.lp_state[ch];
                for j in 0..m {
                    let ridx = (self.pos as i64 - self.delays[ch] as i64 + j as i64).rem_euclid(len)
                        as usize;
                    let x = self.bufs[ch][ridx];
                    d[j] = x;
                    // scipy.signal.lfilter([1-damp], [1, -damp]) の1段:
                    // y = (1-damp)*x + z; z <- damp*y
                    let y = b0 * f64::from(x) + state;
                    state = DAMP * y;
                    dm[j] = (y * self.gains[ch]) as f32;
                }
                self.lp_state[ch] = state;
                delayed[ch] = d;
                damped[ch] = dm;
            }
            for ch in 0..4 {
                let len = self.bufs[ch].len();
                for j in 0..m {
                    let mut fb = 0.0f32;
                    for (k, dm) in damped.iter().enumerate() {
                        fb += FDN_MATRIX[ch][k] * dm[j];
                    }
                    let ins = (if ch % 2 == 0 {
                        in_l[start + j]
                    } else {
                        in_r[start + j]
                    }) * 0.5;
                    let widx = (self.pos + j) % len;
                    self.bufs[ch][widx] = ins + fb;
                }
            }
            self.pos += m;
            for j in 0..m {
                out_l[start + j] += (delayed[0][j] + delayed[2][j]) * FDN_OUT_GAIN;
                out_r[start + j] += (delayed[1][j] + delayed[3][j]) * FDN_OUT_GAIN;
            }
            start += m;
        }
        (out_l, out_r)
    }
}

// ================================================================ エンジン

const BAND_Y: [i8; 5] = [-4, -4, 0, 4, 4];
const BAND_PHASE_INIT: [f64; 5] = [0.0, 1.3, 0.0, 2.6, 4.2];
const WOBBLE_AMP: [f64; 5] = [0.18, 0.26, 0.0, 0.38, 0.50];
const WOBBLE_RATE: [f64; 5] = [-0.003, -0.0015, 0.0, 0.004, 0.008];
const SP_BAND_MAP: [usize; 5] = [0, 1, 1, 2, 2];
const BAND_CENTER_HZ: [f64; 5] = [75.0, 275.0, 950.0, 3000.0, 9000.0];
const SINGLE_TAP: [(f64, f64); 1] = [(0.0, 1.0)];
/// HRTF 畳み込みの FFT 長（Python 版の分岐閾値と同一）。
const HRIR_FFT_LEN: usize = 1152;
/// スピーカー FIR の FFT 長（Python 版と同一）。
const SP_FFT_LEN: usize = 2048;

/// 立体音響エンジン（元: PythonSpatialAudioSource の spatial 経路）。
/// 1 トラックに 1 インスタンスを作り、フレームごとに処理する。
pub struct SpatialEngine {
    hrtf: Arc<HrtfTables>,
    speakers: Option<Arc<SpeakerSet>>,
    band_sos: [Vec<SosSection>; 5],
    band_zi: [Vec<[f64; 2]>; 5],
    band_phases: [f64; 5],
    rot_theta: f64,
    live_phase: f64,
    conv_overlap_l: Vec<f32>,
    conv_overlap_r: Vec<f32>,
    /// スピーカー FIR の overlap（Python 版は 255 固定長で初期化される）。
    sp_fir_overlap: Vec<f32>,
    sp_spec_cache: HashMap<String, Vec<Complex32>>,
    spec_cache: HashMap<(u8, i8, usize, usize), Vec<Complex64>>,
    fdn: Fdn,
    wet_balance: f64,
    planner64: FftPlanner<f64>,
    planner32: FftPlanner<f32>,
    taps_narrow: Vec<(f64, f64)>,
    taps_wide: Vec<(f64, f64)>,
}

impl SpatialEngine {
    pub fn new(hrtf: Arc<HrtfTables>, speakers: Option<Arc<SpeakerSet>>) -> SpatialEngine {
        let sos = band_sos();
        let band_zi = [
            vec![[0.0; 2]; sos[0].len()],
            vec![[0.0; 2]; sos[1].len()],
            vec![[0.0; 2]; sos[2].len()],
            vec![[0.0; 2]; sos[3].len()],
            vec![[0.0; 2]; sos[4].len()],
        ];
        let overlap = hrtf.hrir_len.saturating_sub(1);
        SpatialEngine {
            conv_overlap_l: vec![0.0; overlap],
            conv_overlap_r: vec![0.0; overlap],
            hrtf,
            speakers,
            band_sos: sos,
            band_zi,
            band_phases: BAND_PHASE_INIT,
            rot_theta: 0.0,
            live_phase: 0.0,
            sp_fir_overlap: vec![0.0; 255],
            sp_spec_cache: HashMap::new(),
            spec_cache: HashMap::new(),
            fdn: Fdn::new(),
            wet_balance: 0.0,
            planner64: FftPlanner::new(),
            planner32: FftPlanner::new(),
            taps_narrow: wfs_tap_table(15.0, 7.5),
            taps_wide: wfs_tap_table(30.0, 10.0),
        }
    }

    /// HRIR のスペクトル（Python 版 _spec のキャッシュ相当）。
    /// scipy.fft.rfft は float32 入力に対し complex64 で返すため、
    /// ここも f32 で変換してから f64 へ持ち上げる。
    fn hrir_spec(&mut self, ear: u8, y: i8, dir: usize, hrir: &[f32]) -> Vec<Complex64> {
        let key = (ear, y, dir, HRIR_FFT_LEN);
        if let Some(spec) = self.spec_cache.get(&key) {
            return spec.clone();
        }
        let spec32 = rfft32(&mut self.planner32, hrir, HRIR_FFT_LEN);
        let spec: Vec<Complex64> = spec32
            .iter()
            .map(|c| Complex64::new(f64::from(c.re), f64::from(c.im)))
            .collect();
        self.spec_cache.insert(key, spec.clone());
        spec
    }

    /// スピーカー FIR のスペクトル（n=2048 固定）。
    fn sp_spec(&mut self, key: &str, fir: &[f32]) -> Vec<Complex32> {
        if let Some(spec) = self.sp_spec_cache.get(key) {
            return spec.clone();
        }
        let spec = rfft32(&mut self.planner32, fir, SP_FFT_LEN);
        self.sp_spec_cache.insert(key.to_string(), spec.clone());
        spec
    }

    /// 1 フレーム（インターリーブ f32 ステレオ）を処理する。
    /// 元: PythonSpatialAudioSource._read_spatial の入出力に相当
    /// （入力は s16 を /32768 したものと同スケールの f32）。
    pub fn process_frame(&mut self, params: &SpatialParams, interleaved: &[f32]) -> Vec<f32> {
        let n = interleaved.len() / 2;
        if n == 0 {
            return Vec::new();
        }
        let distance = params.distance.max(0.1);
        let reverb_mix = params.room_size;
        let speaker_key = params.speaker.as_str();

        // モノラル化（Python 版: (L + R) * 0.5、f32）。
        let mut mono: Vec<f32> = (0..n)
            .map(|i| (interleaved[2 * i] + interleaved[2 * i + 1]) * 0.5)
            .collect();

        // 実測スピーカー特性: 軸上特性 FIR を帯域分割の前段で適用。
        let mut sp_dir: Option<[[f32; 72]; 3]> = None;
        if let Some(speakers) = &self.speakers {
            let speakers = speakers.clone();
            let sp = speakers.get(speaker_key);
            sp_dir = Some(sp.directivity);
            let fir = sp.fir.clone();
            let mut fir_full = if n + fir.len() - 1 <= SP_FFT_LEN {
                let spec = self.sp_spec(speaker_key, &fir);
                let in_spec = rfft32(&mut self.planner32, &mono, SP_FFT_LEN);
                let prod: Vec<Complex32> = in_spec
                    .iter()
                    .zip(spec.iter())
                    .map(|(a, b)| a * b)
                    .collect();
                let full = irfft32(&mut self.planner32, &prod, SP_FFT_LEN);
                full[..n + fir.len() - 1].to_vec()
            } else {
                convolve_full_f32(&mut self.planner32, &mono, &fir)
            };
            for (i, &v) in self.sp_fir_overlap.iter().enumerate() {
                fir_full[i] += v;
            }
            self.sp_fir_overlap = fir_full[n..].to_vec();
            mono = fir_full[..n].to_vec();
        }

        // 空気吸収（ISO 9613-1、帯域代表周波数で評価）。
        let air_gains: [f64; 5] = BAND_CENTER_HZ.map(|f| air_absorption_gain(distance, f));

        // A. 帯域分割（5帯域、f64 で sosfilt）。
        let mono64: Vec<f64> = mono.iter().map(|&v| f64::from(v)).collect();
        let mut band_signals: [Vec<f64>; 5] =
            [Vec::new(), Vec::new(), Vec::new(), Vec::new(), Vec::new()];
        for i in 0..5 {
            band_signals[i] = sosfilt(&self.band_sos[i], &mut self.band_zi[i], &mono64);
        }

        // 回転角度: 主回転（全帯域共有）＋帯域ごとの揺れ。
        let band_angles: [f64; 5] = match params.rot_mode {
            RotMode::Standard | RotMode::ThreeD => {
                self.rot_theta += 0.012;
                let mut angles = [0.0; 5];
                for i in 0..5 {
                    self.band_phases[i] += WOBBLE_RATE[i];
                    angles[i] = self.rot_theta + WOBBLE_AMP[i] * self.band_phases[i].sin();
                }
                angles
            }
            RotMode::Live => {
                self.live_phase += 0.010;
                let vocal_angle = 0.87 * self.live_phase.sin();
                [0.0, -0.18, vocal_angle, 0.21, 0.35]
            }
            RotMode::Off => [0.0; 5],
        };

        // 距離補正（1/d の減衰を一部だけ持ち上げる固定カーブ）。
        let dist_comp = (distance / 2.0).powf(0.8).max(1.0);

        let hrir_len = self.hrtf.hrir_len;
        let full_len = n + hrir_len - 1;
        let use_fft = full_len <= HRIR_FFT_LEN;
        let mut full_l = vec![0.0f32; full_len];
        let mut full_r = vec![0.0f32; full_len];

        // B. 帯域ごとの回転 ＆ 距離計算 ＆ 畳み込み。
        for i in 0..5 {
            let angle_rad = band_angles[i];
            let (angle_deg, y_key): (f64, i8) = match params.rot_mode {
                RotMode::ThreeD => {
                    let pitch = (self.rot_theta * 0.7).sin() * 0.45;
                    let x = angle_rad.sin() * pitch.cos() * distance;
                    let z = -angle_rad.cos() * pitch.cos() * distance;
                    let deg = x.atan2(-z).to_degrees().rem_euclid(360.0);
                    let target = (pitch / 0.45) * 4.0;
                    let mut best = -4.0f64;
                    for cand in [0.0, 4.0] {
                        if (cand - target).abs() < (best - target).abs() {
                            best = cand;
                        }
                    }
                    (deg, best as i8)
                }
                RotMode::Standard | RotMode::Live => {
                    (angle_rad.to_degrees().rem_euclid(360.0), BAND_Y[i])
                }
                RotMode::Off => (0.0, BAND_Y[i]),
            };
            // タップ表はループ内で self を可変借用する（スペクトル
            // キャッシュ）ため、手元へ複製してから回す。
            let taps: Vec<(f64, f64)> = if params.rot_mode == RotMode::Live {
                if i >= 2 {
                    self.taps_wide.clone()
                } else {
                    self.taps_narrow.clone()
                }
            } else {
                SINGLE_TAP.to_vec()
            };
            let sp_i = SP_BAND_MAP[i];
            let mut band_fft: Option<Vec<Complex64>> = None;
            for &(tap_deg, tap_w) in &taps {
                let t_deg = (angle_deg + tap_deg).rem_euclid(360.0);
                let dir_idx = ((t_deg / 360.0) * self.hrtf.num_directions as f64) as usize
                    % self.hrtf.num_directions;
                let speaker_gain: f64 = if let Some(dir) = &sp_dir {
                    let idx72 = ((t_deg / 360.0) * 72.0) as usize % 72;
                    f64::from(dir[sp_i][idx72])
                } else {
                    let (gains, directivity) = speaker_preset(speaker_key);
                    let cos_theta = t_deg.to_radians().cos();
                    (0.5 * (1.0 + cos_theta)).max(0.0).powf(directivity[sp_i]) * gains[sp_i]
                };
                let hrir_l: Vec<f32> = self.hrtf.hrir_l(y_key, dir_idx).to_vec();
                let hrir_r: Vec<f32> = self.hrtf.hrir_r(y_key, dir_idx).to_vec();
                let dist_atten = (1.0 / distance.max(0.5)) * dist_comp * speaker_gain;
                let scale = dist_atten * air_gains[i] * tap_w;
                if use_fft {
                    if band_fft.is_none() {
                        band_fft =
                            Some(rfft64(&mut self.planner64, &band_signals[i], HRIR_FFT_LEN));
                    }
                    let bf = band_fft.as_ref().unwrap();
                    let spec_l = self.hrir_spec(0, y_key, dir_idx, &hrir_l);
                    let prod: Vec<Complex64> = bf
                        .iter()
                        .zip(spec_l.iter())
                        .map(|(a, b)| a * b * scale)
                        .collect();
                    let conv = irfft64(&mut self.planner64, &prod, HRIR_FFT_LEN);
                    for j in 0..full_len {
                        full_l[j] += conv[j] as f32;
                    }
                    let spec_r = self.hrir_spec(1, y_key, dir_idx, &hrir_r);
                    let prod: Vec<Complex64> = bf
                        .iter()
                        .zip(spec_r.iter())
                        .map(|(a, b)| a * b * scale)
                        .collect();
                    let conv = irfft64(&mut self.planner64, &prod, HRIR_FFT_LEN);
                    for j in 0..full_len {
                        full_r[j] += conv[j] as f32;
                    }
                } else {
                    let scaled: Vec<f64> = band_signals[i].iter().map(|v| v * scale).collect();
                    let conv = convolve_full_f64(&mut self.planner64, &scaled, &hrir_l);
                    for j in 0..full_len {
                        full_l[j] += conv[j] as f32;
                    }
                    let conv = convolve_full_f64(&mut self.planner64, &scaled, &hrir_r);
                    for j in 0..full_len {
                        full_r[j] += conv[j] as f32;
                    }
                }
            }
        }

        // Overlap-Add。
        for j in 0..hrir_len - 1 {
            full_l[j] += self.conv_overlap_l[j];
            full_r[j] += self.conv_overlap_r[j];
        }
        self.conv_overlap_l = full_l[n..].to_vec();
        self.conv_overlap_r = full_r[n..].to_vec();
        let spatial_l = &full_l[..n];
        let spatial_r = &full_r[..n];

        // C. FDN リバーブ。
        let wet_val = params.fdn_wet.unwrap_or(reverb_mix * 0.6);
        let (rev_l, rev_r) = if wet_val <= 0.01 {
            (vec![0.0f32; n], vec![0.0f32; n])
        } else {
            self.fdn.reverb(spatial_l, spatial_r, params.room_m)
        };

        // 反響を音像の方向へ寄せる（ドライの左右バランスへ平滑追従）。
        let dry_l = rms_stride4(spatial_l) + 1e-9;
        let dry_r = rms_stride4(spatial_r) + 1e-9;
        let balance = (dry_l - dry_r) / (dry_l + dry_r);
        self.wet_balance = 0.85 * self.wet_balance + 0.15 * balance;
        let wet_gain_l = (1.0 + 0.6 * self.wet_balance) as f32;
        let wet_gain_r = (1.0 - 0.6 * self.wet_balance) as f32;

        // D. ミックス → 音量 → クリップ。
        let wet = wet_val as f32;
        let volume = params.volume.clamp(0.0, 2.0) as f32;
        let mut out = vec![0.0f32; n * 2];
        for i in 0..n {
            let mix_l = spatial_l[i] + (rev_l[i] * wet_gain_l) * wet;
            let mix_r = spatial_r[i] + (rev_r[i] * wet_gain_r) * wet;
            out[2 * i] = (mix_l * volume).clamp(-1.0, 1.0);
            out[2 * i + 1] = (mix_r * volume).clamp(-1.0, 1.0);
        }
        out
    }
}

/// 4 サンプルごとの RMS（元: np.sqrt(np.mean(x[::4].astype(f64)**2))）。
fn rms_stride4(x: &[f32]) -> f64 {
    let mut sum = 0.0f64;
    let mut count = 0usize;
    let mut i = 0;
    while i < x.len() {
        let v = f64::from(x[i]);
        sum += v * v;
        count += 1;
        i += 4;
    }
    if count == 0 {
        0.0
    } else {
        (sum / count as f64).sqrt()
    }
}
// ================================================================ テスト
//
// 期待値は Python 原本（core/vc/music/spatial.py / measured.py）を
// 実際に実行して得たオラクル（2026-12-05 計測）。生成手順は
// /tmp/spatial_oracle.py 相当: discord 等をスタブして原本クラスを
// 駆動し、同一の決定的入力に対するフレーム統計を記録した。

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::PI as PI64;
    use std::path::Path;

    const FRAME: usize = 960;

    /// オラクルと同じ決定的入力（ステレオ s16 → f32 スケール）。
    fn oracle_input(n_frames: usize) -> Vec<f32> {
        let total = n_frames * FRAME;
        let mut out = vec![0.0f32; total * 2];
        for n in 0..total {
            let t = n as f64;
            let left = 0.45 * (2.0 * PI64 * 440.0 * t / SR_F).sin()
                + 0.20 * (2.0 * PI64 * 997.0 * t / SR_F + 0.7).sin();
            let right = 0.38 * (2.0 * PI64 * 330.0 * t / SR_F + 0.3).sin()
                + 0.18 * (2.0 * PI64 * 1500.0 * t / SR_F).sin();
            out[2 * n] = (left * 32767.0).round() as i16 as f32 / 32768.0;
            out[2 * n + 1] = (right * 32767.0).round() as i16 as f32 / 32768.0;
        }
        out
    }

    /// Python 版の出力（s16 量子化 → /32768）と同条件のフレーム統計。
    fn frame_stats(frame: &[f32]) -> (f64, f64, f64, f64) {
        let n = frame.len() / 2;
        let (mut sl, mut sr, mut pl, mut pr) = (0.0f64, 0.0f64, 0.0f64, 0.0f64);
        for i in 0..n {
            let l = f64::from((frame[2 * i] * 32767.0) as i16) / 32768.0;
            let r = f64::from((frame[2 * i + 1] * 32767.0) as i16) / 32768.0;
            sl += l * l;
            sr += r * r;
            pl = pl.max(l.abs());
            pr = pr.max(r.abs());
        }
        ((sl / n as f64).sqrt(), (sr / n as f64).sqrt(), pl, pr)
    }

    fn assert_stats_close(got: (f64, f64, f64, f64), want: (f64, f64, f64, f64), ctx: &str) {
        for (label, g, w) in [
            ("rms_l", got.0, want.0),
            ("rms_r", got.1, want.1),
            ("peak_l", got.2, want.2),
            ("peak_r", got.3, want.3),
        ] {
            let tol = w.abs() * 0.03 + 0.002;
            assert!(
                (g - w).abs() <= tol,
                "{ctx} {label}: got {g}, want {w} (tol {tol})"
            );
        }
    }

    fn run_engine(
        engine: &mut SpatialEngine,
        params: &SpatialParams,
        input: &[f32],
        frames: &[usize],
    ) -> Vec<(usize, (f64, f64, f64, f64))> {
        let mut results = Vec::new();
        let n_frames = input.len() / (FRAME * 2);
        for f in 0..n_frames {
            let frame = &input[f * FRAME * 2..(f + 1) * FRAME * 2];
            let out = engine.process_frame(params, frame);
            if frames.contains(&f) {
                results.push((f, frame_stats(&out)));
            }
        }
        results
    }

    #[test]
    fn air_absorption_matches_python() {
        // measured.air_absorption_gain のオラクル（float64 の純関数）。
        let cases = [
            (0.5, 75.0, 0.999992757032),
            (2.0, 275.0, 0.999700240459),
            (5.0, 950.0, 0.997244401180),
            (8.0, 3000.0, 0.986316684274),
            (2.0, 9000.0, 0.978009671906),
            (3.0, 15000.0, 0.917371577087),
            (0.1, 440.0, 0.999972020240),
        ];
        for (d, f, want) in cases {
            let got = air_absorption_gain(d, f);
            assert!(
                (got - want).abs() <= 1e-9 * want.abs() + 1e-12,
                "air({d}, {f}): got {got}, want {want}"
            );
        }
    }

    #[test]
    fn wfs_taps_match_python() {
        let narrow = wfs_tap_table(15.0, 7.5);
        let want_narrow = [
            (-7.5, 0.2489260136),
            (0.0, 0.5021479728),
            (7.5, 0.2489260136),
        ];
        assert_eq!(narrow.len(), want_narrow.len());
        for ((off, w), (woff, ww)) in narrow.iter().zip(want_narrow.iter()) {
            assert!((off - woff).abs() < 1e-12);
            assert!((w - ww).abs() < 1e-9, "narrow tap {off}: {w} vs {ww}");
        }
        let wide = wfs_tap_table(30.0, 10.0);
        let want_wide = [
            (-20.0, 0.0797144678),
            (-10.0, 0.2506248027),
            (0.0, 0.3393214590),
            (10.0, 0.2506248027),
            (20.0, 0.0797144678),
        ];
        assert_eq!(wide.len(), want_wide.len());
        for ((off, w), (woff, ww)) in wide.iter().zip(want_wide.iter()) {
            assert!((off - woff).abs() < 1e-12);
            assert!((w - ww).abs() < 1e-9, "wide tap {off}: {w} vs {ww}");
        }
    }

    #[test]
    // 0.70710678 は定数ではなく scipy 実測のオラクル値（-3dB 点）。
    #[allow(clippy::approx_constant)]
    fn band_sos_response_matches_scipy() {
        // scipy.signal.sosfreqz による |H(f)| のオラクル。
        let freqs = [
            50.0, 100.0, 150.0, 300.0, 500.0, 1000.0, 1800.0, 3000.0, 5000.0, 8000.0, 12000.0,
        ];
        let want: [[f64; 11]; 5] = [
            [
                0.99388443, 0.91381693, 0.70710678, 0.24249162, 0.08957993, 0.02243157, 0.00688056,
                0.00243614, 0.00083650, 0.00028917, 0.00009639,
            ],
            [
                0.05817663, 0.27850589, 0.70710678, 0.99979267, 0.70710678, 0.14141068, 0.03924789,
                0.01349292, 0.00458399, 0.00157886, 0.00052561,
            ],
            [
                0.00525847, 0.02138397, 0.04944003, 0.22621668, 0.70710678, 0.99998412, 0.70710678,
                0.22201409, 0.06796785, 0.02250760, 0.00738793,
            ],
            [
                0.00032449, 0.00130006, 0.00293305, 0.01190488, 0.03423761, 0.16098618, 0.70710678,
                0.99999998, 0.70710678, 0.18628365, 0.05298718,
            ],
            [
                0.00009294, 0.00037176, 0.00083650, 0.00334662, 0.00930007, 0.03725586, 0.12068280,
                0.32475746, 0.70710678, 0.94512221, 0.99342651,
            ],
        ];
        let sos = band_sos();
        for (bi, sections) in sos.iter().enumerate() {
            for (fi, &f) in freqs.iter().enumerate() {
                let w = 2.0 * PI64 * f / SR_F;
                let z1 = Complex64::new(w.cos(), -w.sin()); // z^-1
                let z2 = z1 * z1;
                let mut h = Complex64::new(1.0, 0.0);
                for sec in sections {
                    let num = Complex64::new(sec.b[0], 0.0)
                        + Complex64::new(sec.b[1], 0.0) * z1
                        + Complex64::new(sec.b[2], 0.0) * z2;
                    let den = Complex64::new(1.0, 0.0)
                        + Complex64::new(sec.a1, 0.0) * z1
                        + Complex64::new(sec.a2, 0.0) * z2;
                    h *= num / den;
                }
                let got = h.norm();
                let wnt = want[bi][fi];
                assert!(
                    (got - wnt).abs() <= 1e-4 * wnt.abs() + 1e-6,
                    "band {bi} f={f}: got {got}, want {wnt}"
                );
            }
        }
    }

    #[test]
    #[allow(clippy::type_complexity)]
    fn synthetic_hrir_spot_matches_python() {
        let tables = HrtfTables::synthetic();
        // (y, idx, L の非ゼロタップ, R の非ゼロタップ) — Python 実測。
        let cases: [(i8, usize, [(usize, f32); 2], [(usize, f32); 2]); 4] = [
            (0, 0, [(12, 0.7), (18, -0.175)], [(12, 0.7), (18, -0.175)]),
            (0, 9, [(0, 1.0), (6, -0.25)], [(24, 0.4), (30, -0.1)]),
            (-4, 18, [(12, 0.7), (16, -0.175)], [(12, 0.7), (16, -0.175)]),
            (4, 27, [(24, 0.4), (31, -0.1)], [(0, 1.0), (7, -0.25)]),
        ];
        for (y, idx, want_l, want_r) in cases {
            for (ear, want) in [(0, want_l), (1, want_r)] {
                let ir = if ear == 0 {
                    tables.hrir_l(y, idx)
                } else {
                    tables.hrir_r(y, idx)
                };
                let nz: Vec<(usize, f32)> = ir
                    .iter()
                    .enumerate()
                    .filter(|(_, &v)| v != 0.0)
                    .map(|(i, &v)| (i, v))
                    .collect();
                assert_eq!(nz.len(), 2, "y={y} idx={idx} ear={ear}");
                for ((gi, gv), (wi, wv)) in nz.iter().zip(want.iter()) {
                    assert_eq!(gi, wi, "y={y} idx={idx} ear={ear}");
                    assert!(
                        (gv - wv).abs() < 1e-6,
                        "y={y} idx={idx} ear={ear} tap {wi}: {gv} vs {wv}"
                    );
                }
            }
        }
    }

    #[test]
    fn fdn_impulse_matches_python() {
        // インパルス応答: 初期反射の位置とゲイン、ブロック統計で照合。
        let mut fdn = Fdn::new();
        let mut in_l = vec![0.0f32; FRAME];
        in_l[0] = 1.0;
        let in_r = vec![0.0f32; FRAME];
        let (out_l, out_r) = fdn.reverb(&in_l, &in_r, 6.0);
        let want_blocks: [(f64, f64, f64, f64); 5] = [
            (0.0, 0.0, 0.0, 0.0),
            (0.03247595, 0.0, 0.45, 0.0),
            (0.0, 0.02453739, 0.0, 0.34),
            (0.01804220, 0.0, 0.25, 0.0),
            (0.01226869, 0.0, 0.17, 0.0),
        ];
        for b in 0..5 {
            let blk_l = &out_l[b * 192..(b + 1) * 192];
            let blk_r = &out_r[b * 192..(b + 1) * 192];
            let rms = |x: &[f32]| {
                (x.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / x.len() as f64).sqrt()
            };
            let peak = |x: &[f32]| x.iter().map(|v| v.abs()).fold(0.0f32, f32::max) as f64;
            let got = (rms(blk_l), rms(blk_r), peak(blk_l), peak(blk_r));
            let want = want_blocks[b];
            for (g, w) in [got.0, got.1, got.2, got.3]
                .iter()
                .zip([want.0, want.1, want.2, want.3].iter())
            {
                assert!(
                    (g - w).abs() <= 1e-5 + 1e-3 * w.abs(),
                    "fdn block {b}: got {got:?}, want {want:?}"
                );
            }
        }
        let first_l = out_l.iter().position(|&v| v != 0.0).unwrap();
        let first_r = out_r.iter().position(|&v| v != 0.0).unwrap();
        assert_eq!(first_l, 259);
        assert_eq!(first_r, 489);
        assert!((out_l[259] - 0.45).abs() < 1e-6);
        assert!((out_r[489] - 0.34).abs() < 1e-6);
    }

    const CHECK_FRAMES: [usize; 9] = [0, 1, 2, 10, 20, 30, 37, 38, 39];

    fn check_config(
        name: &str,
        engine: &mut SpatialEngine,
        params: &SpatialParams,
        want: [(f64, f64, f64, f64); 9],
    ) {
        let input = oracle_input(40);
        let results = run_engine(engine, params, &input, &CHECK_FRAMES);
        assert_eq!(results.len(), want.len());
        for ((f, got), w) in results.iter().zip(want.iter()) {
            assert_stats_close(*got, *w, &format!("{name} frame {f}"));
        }
    }

    #[test]
    fn engine_synthetic_standard_matches_python() {
        let mut engine = SpatialEngine::new(Arc::new(HrtfTables::synthetic()), None);
        let params = SpatialParams::default();
        check_config(
            "A",
            &mut engine,
            &params,
            [
                (0.03134758, 0.02831676, 0.07385254, 0.07492065),
                (0.03124207, 0.02853443, 0.07833862, 0.07470703),
                (0.02982443, 0.02864276, 0.07733154, 0.07363892),
                (0.03301065, 0.02844322, 0.08404541, 0.06665039),
                (0.03062724, 0.02669467, 0.06439209, 0.06604004),
                (0.02939500, 0.02276955, 0.07540894, 0.05953979),
                (0.02921199, 0.02197336, 0.10296631, 0.05825806),
                (0.02888487, 0.02178681, 0.07376099, 0.05343628),
                (0.02849335, 0.02109409, 0.07559204, 0.05322266),
            ],
        );
    }

    #[test]
    fn engine_kemar_real_speakers_matches_python() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let hrtf_bytes =
            std::fs::read(root.join("assets/hrtf/kemar_hrir_48k.npz")).expect("kemar npz");
        let tables = HrtfTables::from_kemar_npz(&hrtf_bytes).expect("kemar tables");
        assert!(tables.is_real);
        assert_eq!(tables.num_directions, 72);
        assert_eq!(tables.hrir_len, 144);
        let sp_bytes =
            std::fs::read(root.join("assets/spatial/speakers.npz")).expect("speakers npz");
        let speakers = SpeakerSet::from_npz(&sp_bytes).expect("speaker set");
        let mut engine = SpatialEngine::new(Arc::new(tables), Some(Arc::new(speakers)));
        let params = SpatialParams::default();
        check_config(
            "B",
            &mut engine,
            &params,
            [
                (0.04249415, 0.04695425, 0.10095215, 0.11560059),
                (0.04447728, 0.05113867, 0.10675049, 0.12280273),
                (0.04453596, 0.05256726, 0.10848999, 0.13717651),
                (0.02345063, 0.02898093, 0.06494141, 0.07229614),
                (0.02450011, 0.02180951, 0.05776978, 0.04824829),
                (0.02461079, 0.02434994, 0.05953979, 0.06054688),
                (0.01903122, 0.02029756, 0.07876587, 0.05050659),
                (0.01854098, 0.02044497, 0.04956055, 0.04919434),
                (0.01836681, 0.01998602, 0.04806519, 0.04763794),
            ],
        );
    }

    #[test]
    fn engine_off_far_pa_matches_python() {
        let mut engine = SpatialEngine::new(Arc::new(HrtfTables::synthetic()), None);
        let params = SpatialParams {
            distance: 5.0,
            room_size: 0.5,
            room_m: 12.0,
            speaker: "pa".to_string(),
            rot_mode: RotMode::Off,
            fdn_wet: None,
            volume: 1.0,
        };
        check_config(
            "C",
            &mut engine,
            &params,
            [
                (0.02922290, 0.02922290, 0.07217407, 0.07217407),
                (0.02933553, 0.02926157, 0.07443237, 0.07382202),
                (0.02939290, 0.02867772, 0.07437134, 0.07312012),
                (0.03086150, 0.03083143, 0.07592773, 0.07827759),
                (0.03007768, 0.03013254, 0.06768799, 0.06451416),
                (0.02987500, 0.02943000, 0.07629395, 0.07318115),
                (0.02892140, 0.02907967, 0.07458496, 0.07287598),
                (0.02845891, 0.02873236, 0.07546997, 0.07510376),
                (0.02876530, 0.02862852, 0.07440186, 0.07437134),
            ],
        );
    }

    #[test]
    fn engine_live_dry_matches_python() {
        let mut engine = SpatialEngine::new(Arc::new(HrtfTables::synthetic()), None);
        let params = SpatialParams {
            room_size: 0.0,
            rot_mode: RotMode::Live,
            ..SpatialParams::default()
        };
        check_config(
            "D",
            &mut engine,
            &params,
            [
                (0.02691079, 0.03487172, 0.06506348, 0.08154297),
                (0.02792379, 0.03578605, 0.07534790, 0.08969116),
                (0.02781303, 0.03469949, 0.06982422, 0.09060669),
                (0.02806233, 0.03564633, 0.06823730, 0.09085083),
                (0.02891029, 0.03730187, 0.07000732, 0.08383179),
                (0.02847992, 0.03699785, 0.07043457, 0.09149170),
                (0.02846891, 0.03575097, 0.07095337, 0.08886719),
                (0.02763545, 0.03541889, 0.06536865, 0.08801270),
                (0.02722013, 0.03621823, 0.06307983, 0.08959961),
            ],
        );
    }
}
