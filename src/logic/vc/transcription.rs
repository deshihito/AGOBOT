//! 文字起こし（STT）の DSP と発話バッファの純粋ロジック。
//!
//! 元: `core/vc/transcription/common.py`（定数）、
//! `core/vc/transcription/dsp.py`（特徴量・リサンプル）、
//! `core/vc/transcription/buffer.py`（UserAudioBuffer）、
//! `core/vc/transcription/sink.py`（送信可否ゲート）。
//!
//! 対象外: 音声受信（voice_recv）、WebRTC VAD の実行（webrtcvad。
//! 判定結果は引数で注入する）、Sarashina ASR の呼び出し、WAV 保存。
//! リサンプルは scipy の resample_poly が無い環境向けフォールバック経路
//! （FIR ローパス＋間引き＋ハイパス＋ピーク正規化）を移植している。
//! resample_poly がある環境の Python とは出力が完全には一致しない。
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

// ---------------------------------------------------------------- DSP
/// FIR ローパスのタップ（dsp.py の _lowpass_taps）。
/// 窓付き sinc を正規化し f32 に落とす。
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
/// 元: dsp.py の resample_48k_to_16k のフォールバック経路
/// （LPF 畳み込み→間引き→ハイパス→ピーク正規化）。
/// 畳み込みの積算は f32（numpy の convolve と同じ精度）。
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
    let taps = lowpass_taps(95, 7200.0, DISCORD_SAMPLE_RATE as f64);
    // np.convolve(mono, taps, mode="same"): full の中央 len(mono) 個
    let offset = (taps.len() - 1) / 2;
    let mut filtered: Vec<f32> = Vec::with_capacity(n);
    for i in 0..n {
        let m = i + offset; // full 側の添字
        let mut acc = 0.0f32;
        for (k, &tap) in taps.iter().enumerate() {
            // full[m] = sum_k mono[k] * taps[m-k] → mono の添字は m-k
            let idx = m as isize - k as isize;
            if idx >= 0 && (idx as usize) < n {
                acc += mono[idx as usize] * tap;
            }
        }
        filtered.push(acc);
    }
    let decimated: Vec<f32> = filtered.iter().step_by(3).copied().collect();
    let mut audio = highpass(&decimated, HIGHPASS_HZ, TRANSCRIPTION_SAMPLE_RATE);
    let peak = audio.iter().map(|v| v.abs()).fold(0.0f32, f32::max) as f64;
    if peak > 0.0 {
        let gain = MAX_GAIN.min(TARGET_PEAK * 32767.0 / peak);
        if gain > 1.0 {
            let g = gain as f32;
            for v in audio.iter_mut() {
                *v *= g;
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

    #[test]
    fn resample_cases() {
        // Python 原本のオラクル（フォールバック経路）
        let out = resample_48k_to_16k(&sine_frame());
        assert_eq!(out.len(), 640);
        let head: Vec<i16> = (0..8)
            .map(|i| i16::from_le_bytes([out[i * 2], out[i * 2 + 1]]))
            .collect();
        assert_eq!(head, [-653, 3414, 8131, 12264, 16220, 19491, 22272, 24272]);
        assert_eq!(resample_48k_to_16k(&[]), Vec::<u8>::new());
        // 静かな音はピーク正規化で持ち上がる（オラクル: 最大 1739）
        let mut quiet = Vec::with_capacity(3840);
        for t in 0..960 {
            let v = (2.0 * std::f64::consts::PI * 440.0 * t as f64 / 48000.0).sin() * 10000.0;
            // numpy の // は床除算
            let s = (v as i16 as i32).div_euclid(50) as i16;
            quiet.extend_from_slice(&s.to_le_bytes());
            quiet.extend_from_slice(&s.to_le_bytes());
        }
        let outq = resample_48k_to_16k(&quiet);
        let max = (0..outq.len() / 2)
            .map(|i| (i16::from_le_bytes([outq[i * 2], outq[i * 2 + 1]]) as i32).abs())
            .max()
            .unwrap();
        assert_eq!(max, 1739);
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
