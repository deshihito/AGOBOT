//! ボイスチェンジャーのパラメータ解決と音声整形の純粋ロジック。
//!
//! 元: `core/vc/voicechanger/common.py`（定数）、
//! `core/vc/voicechanger/shifter.py`（WSOLA ピッチシフター）、
//! `core/vc/voicechanger/source.py`（WaitAndConnectAudioSource）、
//! `core/vc/voicechanger/session.py`（_resolve_buffer）。
//!
//! 対象外: Opus デコードと DAVE 復号、Discord への接続・再生。
//! 数値演算は numpy（float32/float64 混在）を f64 に寄せているため、
//! 境界値では int16 化の切り捨てが ±1 ずれる場合がある。
//! FAILED 絵文字は core/support/emojis.py の実値。

/// サンプルレート。
pub const SAMPLE_RATE: usize = 48_000;
/// チャンネル数。
pub const CHANNELS: usize = 2;
/// サンプル幅（バイト）。
pub const SAMPLE_WIDTH: usize = 2;
/// 1 サンプルフレームのバイト数。
pub const FRAME_SIZE: usize = CHANNELS * SAMPLE_WIDTH;
/// 1 秒分のバイト数。
pub const BYTES_PER_SECOND: usize = SAMPLE_RATE * FRAME_SIZE;
/// 1 チャンクの秒数（20ms）。
pub const CHUNK_DURATION: f64 = 0.02;
/// 1 チャンクのバイト数。
pub const CHUNK_BYTES: usize = 3_840;
/// voice_recv が無音の代わりに流す Opus フレーム。
pub const OPUS_SILENCE: [u8; 3] = [0xf8, 0xff, 0xfe];

/// 目標バッファの既定値（ms）。
pub const DEFAULT_TARGET_BUFFER_MS: f64 = 20.0;
/// 上限バッファの既定値（ms）。
pub const DEFAULT_MAX_BUFFER_MS: f64 = 40.0;
/// クロスフェード長の既定値（ms）。
pub const DEFAULT_FADE_MS: f64 = 5.0;
/// FAILED カスタム絵文字。
pub const FAILED_EMOJI: &str = "<:failed:1490986584676368535>";

/// バッファ設定を解決する（session.py の _resolve_buffer）。
/// 戻り値は (目標 ms, 上限 ms)。エラー文は原本のまま。
pub fn resolve_buffer(
    current_target: f64,
    buffer_ms: Option<f64>,
    max_ms: Option<f64>,
) -> Result<(f64, f64), String> {
    let target = buffer_ms.unwrap_or(current_target);
    if target < 20.0 {
        return Err(format!(
            "{FAILED_EMOJI} 目標バッファは20ms以上を指定してください。"
        ));
    }
    let resolved_max = max_ms.unwrap_or(target * 2.0);
    if resolved_max < target {
        return Err(format!(
            "{FAILED_EMOJI} 上限バッファは目標バッファ以上にしてください。"
        ));
    }
    Ok((target, resolved_max))
}

/// ms → フレーム境界に揃えたバイト数（source.py の _ms_to_frame_bytes）。
pub fn ms_to_frame_bytes(ms: f64) -> usize {
    let raw = (ms / 1000.0 * BYTES_PER_SECOND as f64) as i64;
    let aligned = raw.div_euclid(FRAME_SIZE as i64) * FRAME_SIZE as i64;
    aligned.max(FRAME_SIZE as i64) as usize
}

/// np.linspace(0, 1, n) の i 番目（n=1 なら 0）。
fn linspace01(i: usize, n: usize) -> f64 {
    if n <= 1 {
        0.0
    } else {
        i as f64 / (n - 1) as f64
    }
}

type StereoFrame = (f64, f64);

fn bytes_to_frames(pcm: &[u8]) -> Vec<StereoFrame> {
    let n = pcm.len() / FRAME_SIZE;
    (0..n)
        .map(|i| {
            (
                i16::from_le_bytes([pcm[i * 4], pcm[i * 4 + 1]]) as f64,
                i16::from_le_bytes([pcm[i * 4 + 2], pcm[i * 4 + 3]]) as f64,
            )
        })
        .collect()
}

fn frames_to_bytes(frames: &[StereoFrame]) -> Vec<u8> {
    let mut out = Vec::with_capacity(frames.len() * FRAME_SIZE);
    for (l, r) in frames {
        out.extend_from_slice(&((*l).clamp(-32768.0, 32767.0) as i16).to_le_bytes());
        out.extend_from_slice(&((*r).clamp(-32768.0, 32767.0) as i16).to_le_bytes());
    }
    out
}

// ---------------------------------------------------------------- シフター
/// 20ms パケット単位の WSOLA ピッチシフター（shifter.py の
/// AdaptiveWSOLAPitchShifter）。窓幅 256 フレーム。
pub struct PitchShifter {
    /// 次回接続用に保持する末尾（256 フレーム）。
    prev_tail: Vec<StereoFrame>,
    /// 無音明けなどでクロスフェードを無効化するフラグ。
    pub reset_tail: bool,
}

impl Default for PitchShifter {
    fn default() -> Self {
        Self::new()
    }
}

impl PitchShifter {
    /// 窓幅（フレーム数、約 5.3ms）。
    pub const WIN_SIZE: usize = 256;

    pub fn new() -> Self {
        PitchShifter {
            prev_tail: vec![(0.0, 0.0); Self::WIN_SIZE],
            reset_tail: true,
        }
    }

    /// 長時間無音が続いた時にテールをリセットする（mark_gap）。
    pub fn mark_gap(&mut self) {
        self.reset_tail = true;
    }

    /// 1 パケット分をピッチ変換する（process）。
    /// 入力は 4 バイト境界へ切り捨て、出力は入力フレーム数に合わせる。
    /// 内部の音量スケールは ±1.0（int16 / 32768）。
    pub fn process(&mut self, pcm_bytes: &[u8], semitones: f64) -> Vec<u8> {
        if pcm_bytes.is_empty() {
            return Vec::new();
        }
        let usable = pcm_bytes.len() - pcm_bytes.len() % FRAME_SIZE;
        if usable == 0 {
            return Vec::new();
        }
        let raw = bytes_to_frames(&pcm_bytes[..usable]);
        let audio: Vec<StereoFrame> = raw
            .iter()
            .map(|(l, r)| (l / 32768.0, r / 32768.0))
            .collect();
        let n_samples = audio.len();

        let mut resampled: Vec<StereoFrame> = if semitones == 0.0 {
            audio.clone()
        } else {
            let factor = 2f64.powf(semitones / 12.0);
            let count = ((n_samples as f64) / factor).ceil() as usize;
            let mut out = Vec::new();
            for i in 0..count {
                let idx = i as f64 * factor;
                if idx >= (n_samples - 1) as f64 {
                    continue;
                }
                let floor = idx as usize;
                let frac = idx - floor as f64;
                let a = audio[floor];
                let b = audio[floor + 1];
                out.push((
                    (1.0 - frac) * a.0 + frac * b.0,
                    (1.0 - frac) * a.1 + frac * b.1,
                ));
            }
            out
        };

        // 境界クロスフェード
        if !self.reset_tail {
            let fade_len = Self::WIN_SIZE
                .min(resampled.len())
                .min(self.prev_tail.len());
            for i in 0..fade_len {
                let fade_in = linspace01(i, fade_len);
                let fade_out = 1.0 - fade_in;
                resampled[i] = (
                    resampled[i].0 * fade_in + self.prev_tail[i].0 * fade_out,
                    resampled[i].1 * fade_in + self.prev_tail[i].1 * fade_out,
                );
            }
        } else {
            self.reset_tail = false;
        }

        // 次回接続用に末尾を保持
        if resampled.len() >= Self::WIN_SIZE {
            self.prev_tail = resampled[resampled.len() - Self::WIN_SIZE..].to_vec();
        }

        // 入力フレーム数に調整
        resampled.truncate(n_samples);
        while resampled.len() < n_samples {
            resampled.push((0.0, 0.0));
        }
        let scaled: Vec<StereoFrame> = resampled
            .iter()
            .map(|(l, r)| (l * 32767.0, r * 32767.0))
            .collect();
        frames_to_bytes(&scaled)
    }
}

// ---------------------------------------------------------------- ソース
/// データ不足時はフェードアウトして待機し、溜まったらフェードインで
/// 復帰するソース（source.py の WaitAndConnectAudioSource）。
pub struct WaitAndConnectSource {
    buffer: Vec<u8>,
    /// 目標バッファ（ms）。
    pub target_buffer_ms: f64,
    /// 上限バッファ（ms）。
    pub max_buffer_ms: f64,
    target_prebuffer_bytes: usize,
    max_buffer_bytes: usize,
    fade_frames: usize,
    /// データ待ちかどうか。
    pub is_waiting_for_data: bool,
    last_out_tail: Vec<StereoFrame>,
    was_playing: bool,
    /// データ不足で無音へ落ちた回数。
    pub underrun_count: usize,
    /// シフターへ mark_gap を送った回数（観測用）。
    pub gap_mark_count: usize,
    has_shifter: bool,
}

impl WaitAndConnectSource {
    pub fn new(target_buffer_ms: f64, max_buffer_ms: f64, fade_ms: f64, has_shifter: bool) -> Self {
        let fade_bytes = ms_to_frame_bytes(fade_ms);
        let fade_frames = (fade_bytes / FRAME_SIZE).max(1);
        WaitAndConnectSource {
            buffer: Vec::new(),
            target_buffer_ms,
            max_buffer_ms,
            target_prebuffer_bytes: ms_to_frame_bytes(target_buffer_ms),
            max_buffer_bytes: ms_to_frame_bytes(max_buffer_ms),
            fade_frames,
            is_waiting_for_data: true,
            last_out_tail: vec![(0.0, 0.0); fade_frames],
            was_playing: false,
            underrun_count: 0,
            gap_mark_count: 0,
            has_shifter,
        }
    }

    /// 既定値（20ms / 40ms / 5ms）で作る。
    pub fn with_defaults(has_shifter: bool) -> Self {
        Self::new(
            DEFAULT_TARGET_BUFFER_MS,
            DEFAULT_MAX_BUFFER_MS,
            DEFAULT_FADE_MS,
            has_shifter,
        )
    }

    /// 目標プリバッファのバイト数。
    pub fn target_prebuffer_bytes(&self) -> usize {
        self.target_prebuffer_bytes
    }

    /// 上限バッファのバイト数。
    pub fn max_buffer_bytes(&self) -> usize {
        self.max_buffer_bytes
    }

    /// フェード長（フレーム数）。
    pub fn fade_frames(&self) -> usize {
        self.fade_frames
    }

    /// バッファ量（ms）。
    pub fn buffered_ms(&self) -> f64 {
        self.buffer.len() as f64 / BYTES_PER_SECOND as f64 * 1000.0
    }

    /// バッファのバイト数。
    pub fn buffered_len(&self) -> usize {
        self.buffer.len()
    }

    /// 設定を更新する（update_settings）。
    pub fn update_settings(&mut self, target_buffer_ms: Option<f64>, max_buffer_ms: Option<f64>) {
        if let Some(t) = target_buffer_ms {
            self.target_buffer_ms = t;
            self.target_prebuffer_bytes = ms_to_frame_bytes(t);
        }
        if let Some(m) = max_buffer_ms {
            self.max_buffer_ms = m;
            self.max_buffer_bytes = ms_to_frame_bytes(m);
        }
    }

    /// PCM を積む（feed）。上限を超えたらクロスフェード付きで切り捨てる。
    pub fn feed(&mut self, pcm: &[u8]) {
        self.buffer.extend_from_slice(pcm);
        let overflow = self.buffer.len() as isize - self.max_buffer_bytes as isize;
        if overflow > 0 {
            let trim_bytes = (overflow as usize / FRAME_SIZE) * FRAME_SIZE;
            self.crossfade_trim(trim_bytes);
        }
        if self.is_waiting_for_data && self.buffer.len() >= self.target_prebuffer_bytes {
            self.is_waiting_for_data = false;
        }
    }

    fn crossfade_trim(&mut self, trim_bytes: usize) {
        if trim_bytes == 0 {
            return;
        }
        let mut fade_bytes = self.fade_frames * FRAME_SIZE;
        fade_bytes = fade_bytes
            .min(trim_bytes)
            .min(self.buffer.len().saturating_sub(trim_bytes));
        if fade_bytes == 0 {
            self.buffer.drain(..trim_bytes);
            return;
        }
        let pre = bytes_to_frames(&self.buffer[trim_bytes - fade_bytes..trim_bytes]);
        let post = bytes_to_frames(&self.buffer[trim_bytes..trim_bytes + fade_bytes]);
        let n = pre.len().min(post.len());
        let mut blended: Vec<StereoFrame> = Vec::with_capacity(n);
        for i in 0..n {
            let fade_in = linspace01(i, n);
            let fade_out = 1.0 - fade_in;
            blended.push((
                pre[i].0 * fade_out + post[i].0 * fade_in,
                pre[i].1 * fade_out + post[i].1 * fade_in,
            ));
        }
        let blended_bytes = frames_to_bytes(&blended);
        let rest: Vec<u8> = self.buffer[trim_bytes + fade_bytes..].to_vec();
        self.buffer = blended_bytes;
        self.buffer.extend_from_slice(&rest);
    }

    /// 20ms 分を読む（read）。不足時はフェードアウトした無音を返す。
    pub fn read(&mut self) -> Vec<u8> {
        if !self.is_waiting_for_data && self.buffer.len() >= CHUNK_BYTES {
            let chunk: Vec<u8> = self.buffer.drain(..CHUNK_BYTES).collect();
            let mut out = bytes_to_frames(&chunk);
            if !self.was_playing {
                // 待機からの復帰時: フェードイン
                let n = self.fade_frames.min(out.len());
                for (i, frame) in out.iter_mut().enumerate().take(n) {
                    let f = linspace01(i, n);
                    *frame = (frame.0 * f, frame.1 * f);
                }
            }
            self.was_playing = true;
            if out.len() >= self.fade_frames {
                self.last_out_tail = out[out.len() - self.fade_frames..].to_vec();
            } else {
                let pad = self.fade_frames - out.len();
                let mut tail = vec![(0.0, 0.0); pad];
                tail.extend_from_slice(&out);
                self.last_out_tail = tail;
            }
            return frames_to_bytes(&out);
        }

        if self.has_shifter {
            self.gap_mark_count += 1;
        }
        let frames_total = CHUNK_BYTES / FRAME_SIZE;
        let mut silence = vec![(0.0, 0.0); frames_total];
        if self.was_playing {
            // 再生から無音への突入時: 末尾をフェードアウト
            self.underrun_count += 1;
            let n = self.fade_frames.min(frames_total);
            for i in 0..n {
                let fade_out = 1.0 - linspace01(i, n);
                let tail = self.last_out_tail[self.fade_frames - n + i];
                silence[i] = (tail.0 * fade_out, tail.1 * fade_out);
            }
        }
        self.is_waiting_for_data = true;
        self.was_playing = false;
        frames_to_bytes(&silence)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pattern_pcm() -> Vec<u8> {
        // (1000, -1000), (2000, -2000) を繰り返す 960 フレーム
        let mut out = Vec::with_capacity(3840);
        for i in 0..960 {
            let (l, r) = if i % 2 == 0 {
                (1000, -1000)
            } else {
                (2000, -2000)
            };
            out.extend_from_slice(&(l as i16).to_le_bytes());
            out.extend_from_slice(&(r as i16).to_le_bytes());
        }
        out
    }

    fn head_samples(pcm: &[u8], n: usize) -> Vec<i16> {
        (0..n)
            .map(|i| i16::from_le_bytes([pcm[i * 2], pcm[i * 2 + 1]]))
            .collect()
    }

    #[test]
    fn ms_conversion_and_resolve() {
        // Python 原本のオラクル
        let cases = [
            (20.0, 3840),
            (40.0, 7680),
            (5.0, 960),
            (1.0, 192),
            (0.0, 4),
            (33.3, 6392),
        ];
        for (ms, want) in cases {
            assert_eq!(ms_to_frame_bytes(ms), want, "{ms}");
        }
        assert_eq!(resolve_buffer(20.0, None, None), Ok((20.0, 40.0)));
        assert_eq!(resolve_buffer(20.0, Some(30.0), None), Ok((30.0, 60.0)));
        assert_eq!(
            resolve_buffer(20.0, Some(40.0), Some(100.0)),
            Ok((40.0, 100.0))
        );
        let err = resolve_buffer(20.0, Some(30.0), Some(10.0)).unwrap_err();
        assert!(
            err.ends_with("上限バッファは目標バッファ以上にしてください。"),
            "{err}"
        );
        let err = resolve_buffer(20.0, Some(10.0), None).unwrap_err();
        assert!(
            err.ends_with("目標バッファは20ms以上を指定してください。"),
            "{err}"
        );
    }

    #[test]
    fn shifter_cases() {
        // Python 原本のオラクル
        let pcm = pattern_pcm();
        let mut sh = PitchShifter::new();
        let out = sh.process(&pcm, 0.0);
        assert_eq!(out.len(), 3840);
        assert_eq!(
            head_samples(&out, 8),
            [999, -999, 1999, -1999, 999, -999, 1999, -1999]
        );
        let mut sh = PitchShifter::new();
        let out = sh.process(&pcm, 12.0);
        assert_eq!(
            head_samples(&out, 8),
            [999, -999, 999, -999, 999, -999, 999, -999]
        );
        // 2 回目も同じ（周期信号なのでテールが一致）
        let out2 = sh.process(&pcm, 12.0);
        assert_eq!(
            head_samples(&out2, 8),
            [999, -999, 999, -999, 999, -999, 999, -999]
        );
        let mut sh = PitchShifter::new();
        let out = sh.process(&pcm, -12.0);
        assert_eq!(
            head_samples(&out, 8),
            [999, -999, 1499, -1499, 1999, -1999, 1499, -1499]
        );
        assert!(sh.process(&[], 0.0).is_empty());
        // 4 バイト境界に切り捨て
        assert_eq!(sh.process(&[1, 2, 3], 0.0).len(), 0);
        assert_eq!(sh.process(&[1, 2, 3, 4, 5, 6], 0.0).len(), 4);
        sh.mark_gap();
        assert!(sh.reset_tail);
    }

    #[test]
    fn source_flow() {
        // Python 原本のオラクル
        let mut src = WaitAndConnectSource::with_defaults(true);
        assert_eq!(src.target_prebuffer_bytes(), 3840);
        assert_eq!(src.max_buffer_bytes(), 7680);
        assert_eq!(src.fade_frames(), 240);
        assert!(src.is_waiting_for_data);
        // 待機中の read は無音（mark_gap は不足経路のたびに呼ばれる）
        let out = src.read();
        assert_eq!(out.len(), 3840);
        assert!(out.iter().all(|&b| b == 0));
        assert!(src.is_waiting_for_data);
        assert_eq!(src.gap_mark_count, 1);
        // 20ms 分たまると待機解除
        src.feed(&pattern_pcm());
        assert!(!src.is_waiting_for_data);
        assert_eq!(src.buffered_ms(), 20.0);
        let out = src.read();
        assert_eq!(out.len(), 3840);
        assert!(!src.is_waiting_for_data);
        assert_eq!(src.underrun_count, 0);
        // 枯渇するとフェードアウトして待機へ戻る
        let out = src.read();
        assert_eq!(out.len(), 3840);
        assert!(src.is_waiting_for_data);
        assert_eq!(src.underrun_count, 1);
        assert_eq!(src.gap_mark_count, 2);
        // 上限を超えたらトリム（40ms = 7680 バイトに収まる）
        let mut src2 = WaitAndConnectSource::with_defaults(false);
        src2.feed(&vec![0u8; 20000]);
        assert_eq!(src2.buffered_len(), 7680);
        assert_eq!(src2.buffered_ms(), 40.0);
        // 設定更新
        src2.update_settings(Some(30.0), None);
        assert_eq!(src2.target_prebuffer_bytes(), 5760);
    }
}
