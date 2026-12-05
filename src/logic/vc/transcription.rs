//! 文字起こし（STT）の DSP と発話バッファの純粋ロジック。
//!
//! 元: `core/vc/transcription/common.py`（定数）、
//! `core/vc/transcription/dsp.py`（特徴量・リサンプル）、
//! `core/vc/transcription/buffer.py`（UserAudioBuffer）、
//! `core/vc/transcription/sink.py`（送信可否ゲート）。
//!
//! 対象外: 音声受信（voice_recv）、WebRTC VAD の実行（webrtcvad。
//! 判定結果は引数で注入する）、Sarashina ASR の呼び出し、WAV 保存。
//! リサンプルは scipy.signal.resample_poly（48kHz→16kHz、up=1/down=3）を
//! 移植しており、Python 原本の scipy あり経路と一致する（フィルタ設計・
//! 畳み込みは f32、検証限界は resample_poly のコメント参照）。
//! FFT は任意長対応のため Bluestein 法で実装している（f64 演算）。

use std::collections::VecDeque;

// ---------------------------------------------------------------- 定数
/// Discord 音声のサンプルレート。
pub const DISCORD_SAMPLE_RATE: usize = 48_000;
/// 文字起こしへ送る音声のサンプルレート。
pub const TRANSCRIPTION_SAMPLE_RATE: usize = 16_000;
/// チャンネル数。
pub const CHANNELS: usize = 2;
/// サンプル幅（バイト）。
pub const SAMPLE_WIDTH: usize = 2;
/// 1 サンプルフレームのバイト数。
pub const FRAME_SIZE: usize = CHANNELS * SAMPLE_WIDTH;
/// 1 フレームの秒数（20ms）。
pub const FRAME_SEC: f64 = 0.02;
/// 48kHz ステレオ 20ms 分のバイト数。
pub const BYTES_PER_FRAME: usize = 3_840;

/// 無音がこの秒数を超えたら発話を送る。
pub const SILENCE_THRESHOLD_SEC: f64 = 0.8;
/// 送信する発話の最小秒数。
pub const MIN_UTTERANCE_SECONDS: f64 = 0.4;
/// 発話の最大秒数。
pub const MAX_UTTERANCE_SECONDS: usize = 20;
/// 発話として扱うために必要な「声のあるフレーム」数。
pub const MIN_LOUD_FRAMES: usize = 10;

/// VAD の積極度（SpeechDetector へ渡す値）。
pub const VAD_AGGRESSIVENESS: u8 = 3;
/// 発話開始に必要な連続声フレーム数。
pub const ONSET_FRAMES: usize = 5;
/// 発話中に「声」と認める連続フレーム数。
pub const CONFIRM_FRAMES: usize = 2;
/// 声が途切れた後もそのまま残す長さ（秒）。
pub const HANGOVER_SEC: f64 = 0.25;
/// 送信時、最後の声のあとに残す余白（秒）。
pub const TAIL_PAD_SEC: f64 = 0.2;
/// これ未満の音量は声とみなさない（int16 換算）。
pub const MIN_VOICE_RMS: f64 = 120.0;
/// 背景ノイズ量のこの倍以上の音だけ声とみなす。
pub const VOICE_SNR_RATIO: f64 = 3.0;
/// 声の帯域（Hz）。
pub const VOICE_BAND_HZ: (f64, f64) = (120.0, 4000.0);
/// 全エネルギーのうち声の帯域が占める割合の下限。
pub const MIN_VOICE_BAND_RATIO: f64 = 0.5;
/// 送信する区間のうち声フレームが占める割合の下限。
pub const MIN_VOICE_RATIO: f64 = 0.2;
/// ハイパスのカットオフ（Hz）。
pub const HIGHPASS_HZ: f64 = 80.0;
/// 発話開始の直前から付け足す音声（秒）。
pub const PRE_ROLL_SEC: f64 = 0.3;
/// 届かなかった区間を無音で埋める上限（秒）。
pub const MAX_GAP_FILL_SEC: f64 = 1.0;
/// ピーク正規化の目標（フルスケール比）。
pub const TARGET_PEAK: f64 = 0.9;
/// 正規化の最大ゲイン。
pub const MAX_GAIN: f64 = 8.0;

/// voice_recv が無音時に渡してくる Opus パケット。
pub const OPUS_SILENCE: [u8; 3] = [0xf8, 0xff, 0xfe];

// ---------------------------------------------------------------- DFT
#[derive(Debug, Clone, Copy)]
struct Cx(f64, f64);

impl Cx {
    fn add(self, o: Cx) -> Cx {
        Cx(self.0 + o.0, self.1 + o.1)
    }
    fn mul(self, o: Cx) -> Cx {
        Cx(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn conj(self) -> Cx {
        Cx(self.0, -self.1)
    }
}

fn fft_pow2(a: &mut [Cx], invert: bool) {
    let n = a.len();
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            a.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = 2.0 * std::f64::consts::PI / len as f64 * if invert { 1.0 } else { -1.0 };
        let wlen = Cx(ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let mut w = Cx(1.0, 0.0);
            for k in 0..len / 2 {
                let u = a[i + k];
                let v = a[i + k + len / 2].mul(w);
                a[i + k] = u.add(v);
                a[i + k + len / 2] = Cx(u.0 - v.0, u.1 - v.1);
                w = w.mul(wlen);
            }
        }
        len <<= 1;
    }
    if invert {
        for x in a.iter_mut() {
            x.0 /= n as f64;
            x.1 /= n as f64;
        }
    }
}

/// 任意長の DFT（Bluestein 法）。invert=true で逆変換（1/n 付き）。
fn dft(x: &[Cx], invert: bool) -> Vec<Cx> {
    let n = x.len();
    if n == 0 {
        return Vec::new();
    }
    if n.is_power_of_two() {
        let mut a = x.to_vec();
        fft_pow2(&mut a, invert);
        return a;
    }
    let sign = if invert { 1.0 } else { -1.0 };
    let mut size = 1usize;
    while size < 2 * n - 1 {
        size <<= 1;
    }
    let chirp = |i: usize| -> Cx {
        // exp(sign * iπ * (i² mod 2n) / n)
        let m = ((i as u128 * i as u128) % (2 * n as u128)) as f64;
        let ang = sign * std::f64::consts::PI * m / n as f64;
        Cx(ang.cos(), ang.sin())
    };
    let mut fa = vec![Cx(0.0, 0.0); size];
    for i in 0..n {
        fa[i] = x[i].mul(chirp(i).conj());
    }
    let mut fb = vec![Cx(0.0, 0.0); size];
    for i in 0..n {
        fb[i] = chirp(i);
        if i > 0 {
            fb[size - i] = chirp(i);
        }
    }
    fft_pow2(&mut fa, false);
    fft_pow2(&mut fb, false);
    for i in 0..size {
        fa[i] = fa[i].mul(fb[i]);
    }
    fft_pow2(&mut fa, true);
    let mut out = Vec::with_capacity(n);
    for (k, item) in fa.iter().enumerate().take(n) {
        let mut v = item.mul(chirp(k).conj());
        if invert {
            v.0 /= n as f64;
            v.1 /= n as f64;
        }
        out.push(v);
    }
    out
}

// ---------------------------------------------------------------- resample_poly
/// 修正 Bessel 関数 I0(x)（Kaiser 窓の np.i0 相当）。級数
/// I0(x) = Σ_k (x²/4)^k / (k!)² を f64 で評価する（|x| ≤ 5 で収束）。
fn bessel_i0(x: f64) -> f64 {
    let q = x * x / 4.0;
    let mut sum = 1.0f64;
    let mut term = 1.0f64;
    for k in 1..=100u32 {
        term *= q / (k as f64 * k as f64);
        sum += term;
        if term < sum * 1e-18 {
            break;
        }
    }
    sum
}

/// Kaiser 窓（scipy.signal.get_window(('kaiser', beta), N, fftbins=False)、
/// すなわち対称窓）。w[n] = I0(beta * sqrt(1 - ((n-alpha)/alpha)²)) / I0(beta)。
fn kaiser_window(numtaps: usize, beta: f64) -> Vec<f64> {
    let alpha = (numtaps - 1) as f64 / 2.0;
    let denom = bessel_i0(beta);
    (0..numtaps)
        .map(|i| {
            let r = (i as f64 - alpha) / alpha;
            bessel_i0(beta * (1.0 - r * r).max(0.0).sqrt()) / denom
        })
        .collect()
}

/// scipy.signal.firwin(numtaps, cutoff, window=('kaiser', beta)) の移植。
/// cutoff は Nyquist 比（fs=2.0 前提）、pass_zero=True（ローパス）、
/// scale=True（DC ゲインを 1 に正規化）。h = cutoff*sinc(cutoff*m) に
/// 窓を掛け、合計で割る（scale_frequency=0 のため）。
fn firwin_lowpass_kaiser(numtaps: usize, cutoff: f64, beta: f64) -> Vec<f64> {
    let alpha = (numtaps - 1) as f64 / 2.0;
    let win = kaiser_window(numtaps, beta);
    let mut h: Vec<f64> = (0..numtaps)
        .map(|i| {
            let m = i as f64 - alpha;
            let x = cutoff * m;
            let sinc = if x == 0.0 {
                1.0
            } else {
                (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
            };
            cutoff * sinc * win[i]
        })
        .collect();
    let s: f64 = h.iter().sum();
    for v in h.iter_mut() {
        *v /= s;
    }
    h
}

fn gcd_u(a: usize, b: usize) -> usize {
    let (mut a, mut b) = (a, b);
    while b != 0 {
        let t = a % b;
        a = b;
        b = t;
    }
    a
}

/// scipy.signal.resample_poly(x, up, down, window=('kaiser', 5.0),
/// padtype='constant', cval=0) の移植（汎用 up/down 対応）。
///
/// scipy 1.11 の手順どおり: up/down を gcd で約分し、max_rate = max(up, down)、
/// f_c = 1/max_rate、half_len = 10*max_rate として firwin(2*half_len+1, f_c)
/// でフィルタを設計し、先頭に (down - half_len % down) 個の 0 を詰めて
/// 中心を合わせ、upfirdn（ゼロ埋め畳み込み＋間引き）後に先頭
/// (half_len + n_pre_pad) / down サンプルを取り除く。
/// Python 側の入力は float32 のため、フィルタ係数は f64 で設計してから
/// f32 に落とし（firwin(...).astype(x.dtype)）、畳み込みも f32 で積算する。
/// そのため scipy の出力とは f32 丸めの範囲（実測で最大 0.005 程度、
/// int16 化後は最大 1 LSB）で一致する。
pub fn resample_poly(x: &[f32], up: usize, down: usize) -> Vec<f32> {
    if x.is_empty() || up == 0 || down == 0 {
        return Vec::new();
    }
    let g = gcd_u(up, down);
    let (up, down) = (up / g, down / g);
    if up == 1 && down == 1 {
        return x.to_vec();
    }
    let n_in = x.len();
    let n_out = (n_in * up) / down + usize::from(!(n_in * up).is_multiple_of(down));
    let max_rate = up.max(down);
    let f_c = 1.0 / max_rate as f64;
    let half_len = 10 * max_rate;
    let mut h: Vec<f32> = firwin_lowpass_kaiser(2 * half_len + 1, f_c, 5.0)
        .iter()
        .map(|&v| v as f32)
        .collect();
    for v in h.iter_mut() {
        *v *= up as f32;
    }
    // フィルタ先頭へのゼロ詰め（出力サンプルを中心に合わせる）
    let n_pre_pad = down - half_len % down;
    let n_pre_remove = (half_len + n_pre_pad) / down;
    let output_len = |h_len: usize| ((n_in - 1) * up + h_len - 1) / down + 1;
    let mut n_post_pad = 0usize;
    while output_len(h.len() + n_pre_pad + n_post_pad) < n_out + n_pre_remove {
        n_post_pad += 1;
    }
    let mut hpad = vec![0.0f32; n_pre_pad];
    hpad.extend_from_slice(&h);
    hpad.extend(std::iter::repeat_n(0.0f32, n_post_pad));
    // upfirdn(hpad, x, up, down) の [n_pre_remove, n_pre_remove + n_out) 区間
    let mut out = Vec::with_capacity(n_out);
    for i in 0..n_out {
        let base = ((n_pre_remove + i) * down) as isize;
        let mut acc = 0.0f32;
        for (j, &tap) in hpad.iter().enumerate() {
            let mm = base - j as isize;
            if mm >= 0 && (mm as usize).is_multiple_of(up) {
                let xi = (mm as usize) / up;
                if xi < n_in {
                    acc += tap * x[xi];
                }
            }
        }
        out.push(acc);
    }
    out
}

// ---------------------------------------------------------------- DSP
/// FIR ローパスのタップ（dsp.py の _lowpass_taps）。
/// 窓付き sinc を正規化し f32 に落とす。Python 側で scipy が無い場合の
/// フォールバック経路専用で、現行の resample_48k_to_16k は使わないが、
/// 原本の関数として残す。
pub fn lowpass_taps(num_taps: usize, cutoff_hz: f64, fs: f64) -> Vec<f32> {
    let center = (num_taps - 1) as f64 / 2.0;
    let mut taps: Vec<f64> = (0..num_taps)
        .map(|i| {
            let n = i as f64 - center;
            let x = 2.0 * cutoff_hz / fs * n;
            let sinc = if x == 0.0 {
                1.0
            } else {
                (std::f64::consts::PI * x).sin() / (std::f64::consts::PI * x)
            };
            let hamming =
                0.54 - 0.46 * (2.0 * std::f64::consts::PI * i as f64 / (num_taps - 1) as f64).cos();
            sinc * hamming
        })
        .collect();
    let sum: f64 = taps.iter().sum();
    for t in taps.iter_mut() {
        *t /= sum;
    }
    taps.iter().map(|t| *t as f32).collect()
}

/// 1 フレーム（20ms, 48kHz ステレオ）の (RMS, 声帯域のエネルギー割合)。
/// 元: dsp.py の _frame_features。モノラル化と窓掛けは f32、
/// スペクトル計算は f64（numpy の rfft と同じ昇格）。
pub fn frame_features(pcm_data: &[u8]) -> (f64, f64) {
    let total_samples = pcm_data.len() / 2;
    let usable = total_samples - (total_samples % CHANNELS);
    if usable == 0 {
        return (0.0, 0.0);
    }
    let n = usable / CHANNELS;
    let mut mono: Vec<f32> = Vec::with_capacity(n);
    for i in 0..n {
        let l = i16::from_le_bytes([pcm_data[i * 4], pcm_data[i * 4 + 1]]) as f32;
        let r = i16::from_le_bytes([pcm_data[i * 4 + 2], pcm_data[i * 4 + 3]]) as f32;
        mono.push((l + r) / 2.0);
    }
    let mean_sq: f64 = mono.iter().map(|&v| (v as f64) * (v as f64)).sum::<f64>() / n as f64;
    let rms = mean_sq.sqrt();
    // Hanning 窓（f32）と帯域マスク
    let windowed: Vec<Cx> = (0..n)
        .map(|i| {
            let w = if n > 1 {
                (0.5 - 0.5 * (2.0 * std::f64::consts::PI * i as f64 / (n - 1) as f64).cos()) as f32
            } else {
                1.0f32
            };
            Cx((mono[i] * w) as f64, 0.0)
        })
        .collect();
    let spec = dft(&windowed, false);
    let half = n / 2;
    let (lo, hi) = VOICE_BAND_HZ;
    let mut total = 0.0f64;
    let mut band = 0.0f64;
    for (k, bin) in spec.iter().enumerate().take(half + 1) {
        let freq = k as f64 * DISCORD_SAMPLE_RATE as f64 / n as f64;
        let power = bin.0 * bin.0 + bin.1 * bin.1;
        if freq >= 50.0 {
            total += power;
        }
        if (lo..=hi).contains(&freq) {
            band += power;
        }
    }
    if total <= 0.0 {
        return (rms, 0.0);
    }
    (rms, band / total)
}

/// 低域の雑音を落とす（dsp.py の _highpass、16kHz 前提）。
fn highpass(x: &[f32], cutoff_hz: f64, fs: usize) -> Vec<f32> {
    if x.len() < 8 {
        return x.to_vec();
    }
    let n = x.len();
    let spec_in: Vec<Cx> = x.iter().map(|&v| Cx(v as f64, 0.0)).collect();
    let full = dft(&spec_in, false);
    // rfft の半分だけ残し、残りは共役対称で復元する代わりに
    // 全スペクトルへ同じマスク（|freq| < cutoff）を掛ける
    let mut masked: Vec<Cx> = full;
    for (k, bin) in masked.iter_mut().enumerate() {
        let freq = if k <= n / 2 {
            k as f64 * fs as f64 / n as f64
        } else {
            (n - k) as f64 * fs as f64 / n as f64
        };
        if freq < cutoff_hz {
            *bin = Cx(0.0, 0.0);
        }
    }
    let back = dft(&masked, true);
    back.iter().map(|c| c.0 as f32).collect()
}

/// 48kHz ステレオ 16bit PCM → 16kHz モノラル 16bit PCM。
/// 元: dsp.py の resample_48k_to_16k の scipy あり経路
/// （resample_poly(up=1, down=3) → ハイパス → ピーク正規化）。
/// ゲイン適用は Python の float32 配列 × float64 スカラ（float64 へ昇格）
/// に合わせ f64 で行い、最後に切り捨てで int16 化する。
pub fn resample_48k_to_16k(pcm_data: &[u8]) -> Vec<u8> {
    let total_samples = pcm_data.len() / 2;
    let usable = total_samples - (total_samples % CHANNELS);
    if usable == 0 {
        return Vec::new();
    }
    let n = usable / CHANNELS;
    let mut mono: Vec<f32> = Vec::with_capacity(n);
    for i in 0..n {
        let l = i16::from_le_bytes([pcm_data[i * 4], pcm_data[i * 4 + 1]]) as f32;
        let r = i16::from_le_bytes([pcm_data[i * 4 + 2], pcm_data[i * 4 + 3]]) as f32;
        mono.push((l + r) / 2.0);
    }
    let resampled = resample_poly(&mono, 1, 3);
    let audio32 = highpass(&resampled, HIGHPASS_HZ, TRANSCRIPTION_SAMPLE_RATE);
    let mut audio: Vec<f64> = audio32.iter().map(|&v| v as f64).collect();
    let peak = audio.iter().map(|v| v.abs()).fold(0.0f64, f64::max);
    if peak > 0.0 {
        let gain = MAX_GAIN.min(TARGET_PEAK * 32767.0 / peak);
        if gain > 1.0 {
            for v in audio.iter_mut() {
                *v *= gain;
            }
        }
    }
    let mut out = Vec::with_capacity(audio.len() * 2);
    for v in audio {
        let clipped = v.clamp(-32768.0, 32767.0);
        out.extend_from_slice(&(clipped as i16).to_le_bytes());
    }
    out
}

// ---------------------------------------------------------------- バッファ
/// ユーザーごとの発話バッファ（buffer.py の UserAudioBuffer）。
/// 時刻と VAD 判定は引数で注入する。特徴量は append_with_features で
/// 差し替え可能（通常は frame_features を使う）。
pub struct UserAudioBuffer {
    pub user_id: u64,
    pub display_name: String,
    buffer: Vec<u8>,
    pre_roll: VecDeque<Vec<u8>>,
    /// 最後に声があった時刻（単調時計）。
    pub last_speech_time: f64,
    pub is_speaking: bool,
    pub loud_frames: usize,
    /// 背景ノイズの大きさ（RMS）。学習前は None。
    pub noise_floor: Option<f64>,
    voice_run: usize,
    voiced_end: usize,
    last_rtp_end: Option<u32>,
    last_arrival: Option<f64>,
    /// パケット欠落時に VAD をリセットした回数（観測用）。
    pub detector_resets: usize,
}

impl UserAudioBuffer {
    pub fn new(user_id: u64, display_name: &str, now: f64) -> Self {
        UserAudioBuffer {
            user_id,
            display_name: display_name.to_string(),
            buffer: Vec::new(),
            pre_roll: VecDeque::new(),
            last_speech_time: now,
            is_speaking: false,
            loud_frames: 0,
            noise_floor: None,
            voice_run: 0,
            voiced_end: 0,
            last_rtp_end: None,
            last_arrival: None,
            detector_resets: 0,
        }
    }

    /// 蓄積中の音声バイト数。
    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }

    /// 頭出し用に保持しているフレーム数。
    pub fn pre_roll_len(&self) -> usize {
        self.pre_roll.len()
    }

    /// 直前のパケットから今回までに届かなかったサンプル数（48kHz 基準）。
    fn missing_samples(&mut self, n_samples: usize, rtp_timestamp: Option<u32>, now: f64) -> usize {
        let mut missing = 0usize;
        if let Some(rtp) = rtp_timestamp {
            if let Some(last_end) = self.last_rtp_end {
                let diff = rtp.wrapping_sub(last_end);
                missing = if diff < 0x8000_0000 { diff as usize } else { 0 };
            }
            self.last_rtp_end = Some(rtp.wrapping_add(n_samples as u32));
        } else if let Some(last) = self.last_arrival {
            let gap = now - last - FRAME_SEC;
            if gap > 0.06 {
                missing = (gap * DISCORD_SAMPLE_RATE as f64) as usize;
            }
        }
        self.last_arrival = Some(now);
        missing.min((MAX_GAP_FILL_SEC * DISCORD_SAMPLE_RATE as f64) as usize)
    }

    /// VAD・音量（背景ノイズ比）・声帯域の 3 条件で「声」フレームを判定し、
    /// 背景ノイズ量を学習する。元: _is_voice_frame。
    fn is_voice_frame(&mut self, rms: f64, band_ratio: f64, vad_speech: bool) -> bool {
        let floor = match self.noise_floor {
            Some(f) => f,
            None => rms.clamp(20.0, 300.0),
        };
        let is_voice = vad_speech
            && rms >= MIN_VOICE_RMS.max(floor * VOICE_SNR_RATIO)
            && band_ratio >= MIN_VOICE_BAND_RATIO;
        let floor = if rms < floor {
            floor * 0.8 + rms * 0.2
        } else {
            floor + (rms - floor) * if is_voice { 0.0002 } else { 0.002 }
        };
        self.noise_floor = Some(floor.max(20.0));
        is_voice
    }

    /// 実特徴量で 1 フレームを追加する。
    pub fn append(
        &mut self,
        pcm_data: &[u8],
        rtp_timestamp: Option<u32>,
        vad_speech: bool,
        now: f64,
    ) {
        let features = frame_features(pcm_data);
        self.append_with_features(pcm_data, rtp_timestamp, vad_speech, features, now);
    }

    /// 特徴量を差し替えて 1 フレームを追加する（buffer.py の append）。
    pub fn append_with_features(
        &mut self,
        pcm_data: &[u8],
        rtp_timestamp: Option<u32>,
        vad_speech: bool,
        features: (f64, f64),
        now: f64,
    ) {
        if pcm_data.is_empty() {
            return;
        }
        let n_samples = (pcm_data.len() / 2) / CHANNELS;
        let missing = self.missing_samples(n_samples, rtp_timestamp, now);
        if missing > 0 {
            self.detector_resets += 1;
            self.voice_run = 0;
        }
        let is_voice = self.is_voice_frame(features.0, features.1, vad_speech);
        self.voice_run = if is_voice { self.voice_run + 1 } else { 0 };

        if !self.is_speaking {
            if self.voice_run < ONSET_FRAMES {
                if missing > 0 {
                    self.pre_roll.clear();
                }
                self.pre_roll.push_back(pcm_data.to_vec());
                let maxlen = ((PRE_ROLL_SEC / FRAME_SEC) as usize).max(1);
                while self.pre_roll.len() > maxlen {
                    self.pre_roll.pop_front();
                }
                return;
            }
            self.is_speaking = true;
            self.loud_frames = self.voice_run - 1;
            self.last_speech_time = now;
            for chunk in self.pre_roll.drain(..) {
                self.buffer.extend_from_slice(&chunk);
            }
            self.voiced_end = self.buffer.len();
        } else if missing > 0 {
            let fill = missing * FRAME_SIZE;
            self.buffer.resize(self.buffer.len() + fill, 0);
        }

        if is_voice && self.voice_run >= CONFIRM_FRAMES {
            self.last_speech_time = now;
            self.loud_frames += 1;
            self.buffer.extend_from_slice(pcm_data);
            self.voiced_end = self.buffer.len();
        } else if now - self.last_speech_time <= HANGOVER_SEC {
            self.buffer.extend_from_slice(pcm_data);
        } else {
            let len = pcm_data.len();
            self.buffer.resize(self.buffer.len() + len, 0);
        }
    }

    /// 発話を送信すべき状態か（should_transcribe）。
    pub fn should_transcribe(&self, now: f64) -> bool {
        if !self.is_speaking || self.buffer.is_empty() {
            return false;
        }
        now - self.last_speech_time > SILENCE_THRESHOLD_SEC
            || self.buffer.len() >= DISCORD_SAMPLE_RATE * FRAME_SIZE * MAX_UTTERANCE_SECONDS
    }

    /// 溜めた 48kHz PCM と声フレーム数を取り出す（pop_audio）。
    /// 最後の声より後ろは余白（TAIL_PAD）だけ残して切り捨てる。
    pub fn pop_audio(&mut self) -> Option<(Vec<u8>, usize)> {
        if self.buffer.is_empty() {
            self.is_speaking = false;
            self.loud_frames = 0;
            self.voiced_end = 0;
            return None;
        }
        let pad = (TAIL_PAD_SEC / FRAME_SEC) as usize * BYTES_PER_FRAME;
        let keep = (self.voiced_end + pad).min(self.buffer.len());
        let pcm: Vec<u8> = self.buffer[..keep].to_vec();
        let loud = self.loud_frames;
        self.buffer.clear();
        self.is_speaking = false;
        self.loud_frames = 0;
        self.voiced_end = 0;
        Some((pcm, loud))
    }
}

/// 送信可否ゲート（sink.py の _run_transcription の判定部）。
/// 声フレームが MIN_LOUD_FRAMES 以上かつ全体の MIN_VOICE_RATIO 以上で、
/// 16kHz 化した音声が MIN_UTTERANCE_SECONDS 分以上あること。
pub fn passes_transcription_gate(loud_frames: usize, pcm48_len: usize, pcm16_len: usize) -> bool {
    let total_frames = pcm48_len as f64 / BYTES_PER_FRAME as f64;
    if (loud_frames as f64) < MIN_LOUD_FRAMES as f64
        || (loud_frames as f64) < total_frames * MIN_VOICE_RATIO
    {
        return false;
    }
    pcm16_len as f64
        >= TRANSCRIPTION_SAMPLE_RATE as f64 * SAMPLE_WIDTH as f64 * MIN_UTTERANCE_SECONDS
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine_frame() -> Vec<u8> {
        // 440Hz サイン（振幅 10000、両チャンネル同値）960 フレーム
        let mut out = Vec::with_capacity(3840);
        for t in 0..960 {
            let v = (2.0 * std::f64::consts::PI * 440.0 * t as f64 / 48000.0).sin() * 10000.0;
            let s = v as i16;
            out.extend_from_slice(&s.to_le_bytes());
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn frame_features_cases() {
        // Python 原本のオラクル
        let (rms, ratio) = frame_features(&sine_frame());
        assert!((rms - 7086.05029296875).abs() < 0.05, "rms={rms}");
        assert!((ratio - 0.9999996368694923).abs() < 1e-4, "ratio={ratio}");
        assert_eq!(frame_features(&[]), (0.0, 0.0));
        assert_eq!(frame_features(&vec![0u8; 3840]), (0.0, 0.0));
    }

    /// バイト列を i32 サンプル列へ。
    fn to_samples(bytes: &[u8]) -> Vec<i32> {
        bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| i16::from_le_bytes(*c) as i32)
            .collect()
    }

    /// オラクル全サンプルと比較する。f32/f64 演算順の差で ±1 LSB の
    /// ずれはありうるため、各サンプル |差| ≤ 1 かつ不一致数 ≤ 8 を合格とする
    /// （シミュレーション実測: 不一致は最大 4 サンプル）。
    fn assert_full_oracle(got: &[i32], want: &[i32]) {
        assert_eq!(got.len(), want.len());
        let mut ndiff = 0usize;
        for (g, w) in got.iter().zip(want.iter()) {
            assert!((g - w).abs() <= 1, "got {g}, want {w}");
            if g != w {
                ndiff += 1;
            }
        }
        assert!(ndiff <= 8, "ndiff={ndiff}");
    }

    /// 長い波形向け: 長さ・min・max・合計・二乗和・先頭/末尾 16 サンプルで
    /// オラクルと比較する（許容誤差はシミュレーション実測の数倍に設定）。
    #[allow(clippy::too_many_arguments)]
    fn assert_stats_oracle(
        got: &[i32],
        len: usize,
        min: i32,
        max: i32,
        sum: i64,
        sumsq: i64,
        head: &[i32],
        tail: &[i32],
    ) {
        assert_eq!(got.len(), len);
        assert!((got.iter().min().copied().unwrap_or(0) - min).abs() <= 1);
        assert!((got.iter().max().copied().unwrap_or(0) - max).abs() <= 1);
        let gsum: i64 = got.iter().map(|&v| v as i64).sum();
        assert!((gsum - sum).abs() <= 16, "sum got {gsum}, want {sum}");
        let gsumsq: i64 = got.iter().map(|&v| (v as i64) * (v as i64)).sum();
        let tol = sumsq / 100_000 + 1024;
        assert!(
            (gsumsq - sumsq).abs() <= tol,
            "sumsq got {gsumsq}, want {sumsq}"
        );
        for (g, w) in got.iter().zip(head.iter()) {
            assert!((g - w).abs() <= 1, "head got {g}, want {w}");
        }
        for (g, w) in got.iter().rev().zip(tail.iter().rev()) {
            assert!((g - w).abs() <= 1, "tail got {g}, want {w}");
        }
    }

    #[test]
    fn lowpass_taps_cases() {
        // Python 原本 _lowpass_taps(95, 7200.0, 48000.0) のオラクル
        let taps = lowpass_taps(95, 7200.0, 48000.0);
        assert_eq!(taps.len(), 95);
        assert!((taps[0] as f64 - 0.00016756393597461283).abs() <= 1e-9);
        assert!((taps[47] as f64 - 0.3002459704875946).abs() <= 1e-6);
        assert!((taps[46] as f64 - 0.2574644982814789).abs() <= 1e-6);
        assert!((taps[94] as f64 - 0.00016756393597461283).abs() <= 1e-9);
    }

    #[test]
    fn firwin_taps_match_scipy() {
        // scipy.signal.firwin(61, 1/3, window=('kaiser', 5.0)) の f32 値
        let want: [f64; 61] = [
            -4.773070465844962e-19,
            -0.0005075758090242743,
            -0.0007171615143306553,
            1.2363095201957368e-18,
            0.001275830902159214,
            0.0016363257309421897,
            -2.32963673560862e-18,
            -0.002551690209656954,
            -0.003121165791526437,
            3.7379654952199655e-18,
            0.0045264228247106075,
            0.005382746923714876,
            -5.394486902495703e-18,
            -0.00746728852391243,
            -0.008729113265872002,
            7.188058902381676e-18,
            0.011807636357843876,
            0.013690670020878315,
            -8.973913720742836e-18,
            -0.01839848794043064,
            -0.021385829895734787,
            1.0590672969563456e-17,
            0.029341038316488266,
            0.03484134003520012,
            -1.188119135761255e-17,
            -0.051828090101480484,
            -0.06626323610544205,
            1.2713991835247262e-17,
            0.13655221462249756,
            0.2751477360725403,
            0.33353540301322937,
            0.2751477360725403,
            0.13655221462249756,
            1.2713991835247262e-17,
            -0.06626323610544205,
            -0.051828090101480484,
            -1.188119135761255e-17,
            0.03484134003520012,
            0.029341038316488266,
            1.0590672969563456e-17,
            -0.021385829895734787,
            -0.01839848794043064,
            -8.973913720742836e-18,
            0.013690670020878315,
            0.011807636357843876,
            7.188058902381676e-18,
            -0.008729113265872002,
            -0.00746728852391243,
            -5.394486902495703e-18,
            0.005382746923714876,
            0.0045264228247106075,
            3.7379654952199655e-18,
            -0.003121165791526437,
            -0.002551690209656954,
            -2.32963673560862e-18,
            0.0016363257309421897,
            0.001275830902159214,
            1.2363095201957368e-18,
            -0.0007171615143306553,
            -0.0005075758090242743,
            -4.773070465844962e-19,
        ];
        let h = firwin_lowpass_kaiser(61, 1.0 / 3.0, 5.0);
        assert_eq!(h.len(), 61);
        for (g, w) in h.iter().zip(want.iter()) {
            assert!((g - w).abs() <= 1e-6, "tap got {g}, want {w}");
        }
    }

    #[test]
    fn resample_poly_matches_scipy() {
        // scipy.signal.resample_poly(mono, 1, 3) の生出力（440Hz サイン 1 フレーム）
        let frame = sine_frame();
        let mut mono = Vec::with_capacity(960);
        for i in 0..960 {
            let l = i16::from_le_bytes([frame[i * 4], frame[i * 4 + 1]]) as f32;
            let r = i16::from_le_bytes([frame[i * 4 + 2], frame[i * 4 + 3]]) as f32;
            mono.push((l + r) / 2.0);
        }
        let out = resample_poly(&mono, 1, 3);
        assert_eq!(out.len(), 320);
        let head_want: [f64; 8] = [
            156.6688690185547,
            1695.9764404296875,
            3394.407470703125,
            4950.7451171875,
            6378.5498046875,
            7605.2060546875,
            8612.62890625,
            9358.3701171875,
        ];
        for (g, w) in out.iter().zip(head_want.iter()) {
            assert!((*g as f64 - w).abs() <= 0.01, "got {g}, want {w}");
        }
        // 約分と恒等変換
        assert_eq!(resample_poly(&[1.0, 2.0, 3.0], 2, 2), vec![1.0, 2.0, 3.0]);
        assert_eq!(resample_poly(&[1.0, 2.0, 3.0], 2, 1).len(), 6);
        assert_eq!(resample_poly(&[], 1, 3), Vec::<f32>::new());
    }

    // scipy あり経路の Python オラクル（scipy 1.11.4 / numpy 1.26.4 で生成）
    static SINE440_ORACLE: [i32; 320] = [
        -697, 3407, 7937, 12088, 15897, 19170, 21859, 23851, 25109, 25582, 25264, 24159, 22304,
        19752, 16580, 12883, 8772, 4367, -195, -4782, -9260, -13491, -17351, -20722, -23507,
        -25620, -27000, -27603, -27413, -26434, -24697, -22250, -19169, -15544, -11482, -7104,
        -2541, 2069, 6595, 10901, 14855, 18344, 21262, 23525, 25061, 25831, 25807, 24992, 23413,
        21113, 18165, 14655, 10686, 6382, 1868, -2719, -7246, -11575, -15577, -19133, -22136,
        -24496, -26141, -27026, -27120, -26420, -24949, -22749, -19884, -16440, -12519, -8238,
        -3723, 890, 5466, 9869, 13970, 17644, 20783, 23295, 25104, 26159, 26426, 25900, 24595,
        22552, 19832, 16514, 12701, 8506, 4052, -524, -5088, -9505, -13641, -17373, -20590, -23194,
        -25108, -26274, -26659, -26249, -25057, -23117, -20488, -17246, -13489, -9328, -4885, -296,
        4305, 8784, 13004, 16842, 20184, 22929, 24997, 26326, 26876, 26632, 25601, 23815, 21327,
        18211, 14560, 10481, 6100, 1547, -3045, -7538, -11797, -15698, -19120, -21966, -24145,
        -25597, -26276, -26163, -25260, -23597, -21218, -18197, -14624, -10604, -6258, -1715, 2888,
        7417, 11737, 15720, 19245, 22207, 24520, 26113, 26939, 26976, 26218, 24693, 22442, 19533,
        16055, 12110, 7813, 3296, -1306, -5862, -10232, -14288, -17907, -20982, -23423, -25156,
        -26131, -26317, -25710, -24328, -22213, -19426, -16054, -12193, -7961, -3484, 1102, 5663,
        10066, 14175, 17870, 21038, 23587, 25437, 26538, 26853, 26373, 25114, 23111, 20424, 17132,
        13334, 9142, 4680, 84, -4512, -8974, -13167, -16967, -20260, -22949, -24954, -26216,
        -26699, -26387, -25290, -23443, -20899, -17735, -14046, -9942, -5545, -990, 3590, 8061,
        12285, 16139, 19503, 22282, 24389, 25763, 26361, 26166, 25181, 23439, 20988, 17902, 14273,
        10206, 5824, 1257, -3356, -7885, -12195, -16152, -19643, -22564, -24829, -26367, -27139,
        -27116, -26304, -24725, -22426, -19479, -15969, -12001, -7697, -3183, 1405, 5932, 10262,
        14265, 17822, 20827, 23189, 24836, 25722, 25819, 25122, 23653, 21457, 18594, 15154, 11236,
        6959, 2449, -2160, -6731, -11130, -15226, -18895, -22029, -24535, -26339, -27387, -27649,
        -27117, -25806, -23756, -21028, -17704, -13884, -9682, -5220, -635, 3936, 8361, 12505,
        16245, 19470, 22083, 24006, 25181, 25575, 25174, 23991, 22061, 19441, 16208, 12461, 8309,
        3877, -701, -5293, -9792, -13927, -17897, -20977, -24120, -25530, -27853, -26769, -29490,
    ];
    static IMPULSE_ORACLE: [i32; 320] = [
        -404, -407, -410, -413, -416, -418, -421, -423, -425, -427, -429, -430, -432, -433, -434,
        -435, -436, -436, -437, -437, -437, -437, -437, -436, -514, -257, -773, 151, -1381, 1057,
        -2754, 3360, -7629, 29490, 14424, -6053, 2773, -2413, 873, -1219, 87, -678, -258, -448,
        -389, -385, -381, -377, -372, -368, -363, -358, -353, -348, -343, -338, -332, -326, -321,
        -315, -309, -303, -296, -290, -284, -277, -270, -264, -257, -250, -243, -235, -228, -221,
        -213, -206, -198, -190, -183, -175, -167, -159, -151, -143, -135, -126, -118, -110, -102,
        -93, -85, -76, -68, -59, -51, -42, -34, -25, -17, -8, 0, 8, 17, 25, 34, 42, 51, 59, 68, 76,
        85, 93, 102, 110, 118, 126, 135, 143, 151, 159, 167, 175, 183, 190, 198, 206, 213, 221,
        228, 235, 243, 250, 257, 264, 270, 277, 284, 290, 296, 303, 309, 315, 321, 326, 332, 338,
        343, 348, 353, 358, 363, 368, 372, 377, 381, 385, 389, 448, 258, 678, -87, 1219, -873,
        2413, -2773, 6053, -14424, -29490, 7629, -3360, 2754, -1057, 1381, -151, 773, 257, 514,
        436, 437, 437, 437, 437, 437, 436, 436, 435, 434, 433, 432, 430, 429, 427, 425, 423, 421,
        418, 416, 413, 410, 407, 404, 400, 397, 393, 389, 385, 381, 377, 372, 368, 363, 358, 353,
        348, 343, 338, 332, 326, 321, 315, 309, 303, 296, 290, 284, 277, 270, 264, 257, 250, 243,
        235, 228, 221, 213, 206, 198, 190, 183, 175, 167, 159, 151, 143, 135, 126, 118, 110, 102,
        93, 85, 76, 68, 59, 51, 42, 34, 25, 17, 8, 0, -8, -17, -25, -34, -42, -51, -59, -68, -76,
        -85, -93, -102, -110, -118, -126, -135, -143, -151, -159, -167, -175, -183, -190, -198,
        -206, -213, -221, -228, -235, -243, -250, -257, -264, -270, -277, -284, -290, -296, -303,
        -309, -315, -321, -326, -332, -338, -343, -348, -353, -358, -363, -368, -372, -377, -381,
        -385, -389, -393, -397, -400,
    ];

    #[test]
    fn resample_cases() {
        // 440Hz サイン 1 フレーム（全サンプル比較）
        let out = resample_48k_to_16k(&sine_frame());
        assert_eq!(out.len(), 640);
        assert_full_oracle(&to_samples(&out), &SINE440_ORACLE);
        assert_eq!(resample_48k_to_16k(&[]), Vec::<u8>::new());

        // インパルス列（フィルタの過渡応答、全サンプル比較）
        let mut imp = Vec::with_capacity(3840);
        for i in 0..960 {
            let v: i16 = match i {
                100 => 30000,
                500 => -30000,
                _ => 0,
            };
            imp.extend_from_slice(&v.to_le_bytes());
            imp.extend_from_slice(&v.to_le_bytes());
        }
        assert_full_oracle(&to_samples(&resample_48k_to_16k(&imp)), &IMPULSE_ORACLE);

        // 5 フレームの微小入力（ハイパス素通し区間）
        let mut tiny = Vec::new();
        for i in 0..5i16 {
            tiny.extend_from_slice(&(i * 1000 - 2000).to_le_bytes());
            tiny.extend_from_slice(&(2000 - i * 1000).to_le_bytes());
        }
        assert_eq!(to_samples(&resample_48k_to_16k(&tiny)), vec![0, 0]);

        // 静かな音（ピーク正規化のゲイン経路、440Hz 振幅 200）
        let mut quiet = Vec::with_capacity(3840);
        for t in 0..960 {
            let v = (2.0 * std::f64::consts::PI * 440.0 * t as f64 / 48000.0).sin() * 200.0;
            let s = v as i16;
            quiet.extend_from_slice(&s.to_le_bytes());
            quiet.extend_from_slice(&s.to_le_bytes());
        }
        assert_stats_oracle(
            &to_samples(&resample_48k_to_16k(&quiet)),
            320,
            -1767,
            1615,
            -2,
            407984446,
            &[
                -43, 199, 471, 721, 951, 1149, 1310, 1426, 1503, 1531, 1513, 1447, 1336, 1183, 991,
                771,
            ],
            &[
                1165, 967, 742, 494, 228, -41, -312, -582, -833, -1070, -1257, -1444, -1526, -1666,
                -1601, -1767,
            ],
        );

        // マルチトーン 0.1 秒（300/1200/5000Hz、右は半分）
        let mut multi = Vec::with_capacity(4800 * 4);
        for t in 0..4800 {
            let tf = t as f64;
            let v = (2.0 * std::f64::consts::PI * 300.0 * tf / 48000.0).sin() * 8000.0
                + (2.0 * std::f64::consts::PI * 1200.0 * tf / 48000.0).sin() * 5000.0
                + (2.0 * std::f64::consts::PI * 5000.0 * tf / 48000.0).sin() * 2000.0;
            multi.extend_from_slice(&(v as i16).to_le_bytes());
            multi.extend_from_slice(&((v * 0.5) as i16).to_le_bytes());
        }
        assert_stats_oracle(
            &to_samples(&resample_48k_to_16k(&multi)),
            1600,
            -29490,
            29479,
            6,
            327337726872,
            &[
                1535, 10331, 9531, 14479, 21812, 15088, 11168, 14525, 7401, 1394, 7965, 8395, 6196,
                16718, 22923, 19983,
            ],
            &[
                -25949, -20011, -22952, -16746, -6225, -8424, -7994, -1423, -7430, -14554, -11197,
                -15117, -21841, -14508, -9560, -10361,
            ],
        );

        // xorshift32 擬似ノイズ 0.1 秒（広帯域の最悪ケース）
        let mut state: u32 = 0x12345678;
        let mut next_sample = || {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            ((state % 40001) as i32 - 20000) as i16
        };
        let mut noise = Vec::with_capacity(4800 * 4);
        for _ in 0..4800 {
            let l = next_sample();
            let r = next_sample();
            noise.extend_from_slice(&l.to_le_bytes());
            noise.extend_from_slice(&r.to_le_bytes());
        }
        assert_stats_oracle(
            &to_samples(&resample_48k_to_16k(&noise)),
            1600,
            -28977,
            29490,
            0,
            137383688238,
            &[
                -13166, 16255, 2439, 14353, 8429, -5486, -4371, -1271, 6890, -14852, -7393, -2392,
                14427, 4126, -9054, 16905,
            ],
            &[
                -687, -14447, 909, -280, -15325, -629, -2661, -14598, -9319, -8699, -2279, 941,
                897, -1721, -18213, -6165,
            ],
        );
    }

    #[test]
    fn buffer_onset_gap_and_pop() {
        // Python 原本のオラクル（特徴量スタブ (1000.0, 0.9)、VAD スクリプト）
        let frame = vec![0u8; 3840];
        let mut buf = UserAudioBuffer::new(42, "Tester", 100.0);
        for i in 0..4u32 {
            buf.append_with_features(&frame, Some(1000 + i * 960), true, (1000.0, 0.9), 100.0);
        }
        assert!(!buf.is_speaking);
        assert_eq!(buf.loud_frames, 0);
        assert_eq!(buf.buffered_len(), 0);
        assert_eq!(buf.pre_roll_len(), 4);
        buf.append_with_features(&frame, Some(1000 + 4 * 960), true, (1000.0, 0.9), 100.0);
        assert!(buf.is_speaking);
        assert_eq!(buf.loud_frames, 5);
        assert_eq!(buf.buffered_len(), 19200);
        // RTP ジャンプで 4800 サンプル欠落 → 無音で埋める
        buf.append_with_features(
            &frame,
            Some(1000 + 4 * 960 + 960 + 4800),
            true,
            (1000.0, 0.9),
            100.0,
        );
        assert_eq!(buf.buffered_len(), 42240);
        assert_eq!(buf.loud_frames, 5);
        assert!(buf.should_transcribe(101.0));
        let (pcm, loud) = buf.pop_audio().expect("audio");
        assert_eq!(pcm.len(), 42240);
        assert_eq!(loud, 5);
        assert!(!buf.is_speaking);
        assert_eq!(buf.loud_frames, 0);
        assert!(buf.pop_audio().is_none());
    }

    #[test]
    fn buffer_arrival_gap_fill() {
        // Python 原本のオラクル（RTP 無し・到着間隔からの推定）
        let frame = vec![0u8; 3840];
        let mut buf = UserAudioBuffer::new(43, "T2", 101.0);
        for _ in 0..5 {
            buf.append_with_features(&frame, None, true, (1000.0, 0.9), 101.0);
        }
        assert!(buf.is_speaking);
        buf.append_with_features(&frame, None, false, (1000.0, 0.9), 101.5);
        assert_eq!(buf.buffered_len(), 115200);
    }

    #[test]
    fn gate_cases() {
        // loud 10 / 全体 50 フレーム = 0.2 ちょうどは通る
        assert!(passes_transcription_gate(10, 50 * 3840, 12800));
        assert!(!passes_transcription_gate(9, 50 * 3840, 12800));
        assert!(!passes_transcription_gate(10, 100 * 3840, 12800));
        assert!(!passes_transcription_gate(10, 50 * 3840, 12799));
    }
}
