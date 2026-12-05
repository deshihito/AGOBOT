//! 録音（rec）の状態管理と音階解析の純粋ロジック。
//!
//! 元: `core/vc/rec/common.py`（定数・音名表）、
//! `core/vc/rec/sink.py`（RecordingSink の位置解決・蓄積・スナップショット、
//! やまびこの連続再生ソース）、`core/vc/rec/pitch.py`（音階解析）、
//! `core/vc/rec/deliver.py`（WAV 化・ファイル計画・時間表記）、
//! `core/vc/rec/session.py`（STOP_REASONS）、`core/vc/rec/echo.py`（遅延検証）。
//!
//! 対象外: Opus デコードと DAVE 復号、FFmpeg での MP3 変換、
//! Discord への送信。MP3/WAV の符号化結果は build_files の引数で注入する。
//! FFT は任意長対応のため Bluestein 法で実装している（f64 演算）。
//! find_peaks は scipy.signal.find_peaks の height/distance 意味論を
//! 再実装している（実測で確認）。

use std::collections::HashMap;

// ---------------------------------------------------------------- 定数
/// サンプルレート（48kHz 固定）。
pub const SAMPLE_RATE: usize = 48_000;
/// チャンネル数（ステレオ）。
pub const CHANNELS: usize = 2;
/// サンプル幅（バイト）。
pub const SAMPLE_WIDTH: usize = 2;
/// 1 サンプルフレームのバイト数。
pub const FRAME_SIZE: usize = CHANNELS * SAMPLE_WIDTH;
/// 1 秒分のバイト数。
pub const BYTES_PER_SECOND: usize = SAMPLE_RATE * FRAME_SIZE;
/// これより短い録音は出力しない（0.2 秒分）。
pub const MIN_SAVE_BYTES: usize = 38_400;
/// ステータス更新間隔（秒）。
pub const STATUS_UPDATE_INTERVAL: f64 = 5.0;
/// 録音の上限時間（秒）。
pub const RECORD_LIMIT_SECONDS: usize = 30 * 60;
/// 位置の再同期閾値（バイト）。
pub const RESYNC_THRESHOLD_BYTES: usize = 5 * BYTES_PER_SECOND;
/// voice_recv が無音の代わりに流す Opus フレーム。
pub const OPUS_SILENCE: [u8; 3] = [0xf8, 0xff, 0xfe];
/// CLOCK カスタム絵文字（core/support/emojis.py）。
pub const CLOCK_EMOJI: &str = "<:clock:1563559483257655306>";
/// やまびこの既定の遅延（秒）。
pub const DEFAULT_ECHO_DELAY: f64 = 2.0;

/// 録音開始の告知文（session.py の _announce_recording）。
/// mention は開始者のメンション文字列（`<@id>`）。
/// Python 版は AllowedMentions.none() で送るためメンションは通知化しないが、
/// 文面には開始者のメンションがそのまま入る。
pub fn recording_announcement(mention: &str, channel_name: &str) -> String {
    format!(
        "🔴 **録音を開始しました**（開始: {mention}）\nボイスチャンネル **{channel_name}** の音声が録音されます（最長 {} 分）。録音されたくない人は退出してください。",
        RECORD_LIMIT_SECONDS / 60
    )
}

/// 録音再開の告知文（restore.py の再開通知）。
pub fn recording_resume_announcement(channel_name: &str) -> String {
    format!(
        "🔴 **録音を再開しました**（Bot の再起動による自動再開）\nボイスチャンネル **{channel_name}** の音声が録音されます（最長 {} 分）。録音されたくない人は退出してください。\n※ 再起動前に録音していた音声は失われています。新規の録音として開始します。",
        RECORD_LIMIT_SECONDS / 60
    )
}

/// 停止理由 → 表示文（session.py の STOP_REASONS）。
/// 未知の理由は "stop" に落とす（deliver.py の .get の既定値）。
pub fn stop_reason(reason: &str) -> String {
    match reason {
        "time_limit" => format!(
            "{CLOCK_EMOJI} 録音が上限の {} 分に達したため自動で停止しました",
            RECORD_LIMIT_SECONDS / 60
        ),
        "takeover" => "💾 別の機能に切り替わったため録音を停止しました".to_string(),
        "leave" => "💾 VC退出のため録音を停止しました".to_string(),
        "idle" => "💾 ボイスチャンネルに誰もいなくなったため録音を停止しました".to_string(),
        "disconnected" => "💾 ボイスチャンネルから切断されたため録音を停止しました".to_string(),
        _ => "💾 録音を停止しました".to_string(),
    }
}

/// 経過秒数の表記（deliver.py の format_time）。
/// 1 時間未満は MM:SS、以上は HH:MM:SS。
pub fn format_time(seconds: i64) -> String {
    let m_total = seconds.div_euclid(60);
    let s = seconds.rem_euclid(60);
    let h = m_total.div_euclid(60);
    let m = m_total.rem_euclid(60);
    if h != 0 {
        format!("{h:02}:{m:02}:{s:02}")
    } else {
        format!("{m:02}:{s:02}")
    }
}

/// PCM を WAV バイト列にする（deliver.py の _pcm_to_wav。
/// Python の wave モジュールが出す 44 バイトヘッダ）。
pub fn pcm_to_wav(pcm: &[u8]) -> Vec<u8> {
    let data_len = pcm.len() as u32;
    let mut out = Vec::with_capacity(44 + pcm.len());
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVE");
    out.extend_from_slice(b"fmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&(CHANNELS as u16).to_le_bytes());
    out.extend_from_slice(&(SAMPLE_RATE as u32).to_le_bytes());
    out.extend_from_slice(&(BYTES_PER_SECOND as u32).to_le_bytes());
    out.extend_from_slice(&(FRAME_SIZE as u16).to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    out.extend_from_slice(pcm);
    out
}

// ---------------------------------------------------------------- 音階
/// シャープ表記の音名。
pub const NOTE_NAMES_SHARP: [&str; 12] = [
    "C", "C♯", "D", "D♯", "E", "F", "F♯", "G", "G♯", "A", "A♯", "B",
];
/// フラット表記の音名。
pub const NOTE_NAMES_FLAT: [&str; 12] = [
    "C", "D♭", "D", "E♭", "E", "F", "G♭", "G", "A♭", "A", "B♭", "B",
];

/// MIDI ノート番号 → 周波数（pitch.py の midi_to_freq）。
pub fn midi_to_freq(midi_num: i64) -> f64 {
    440.0 * 2f64.powf((midi_num - 69) as f64 / 12.0)
}

/// 周波数 → (シャープ表記, フラット表記, MIDI 番号)。
/// A0（27.5Hz）〜 C8（4186Hz）の範囲外は None（pitch.py の freq_to_notes）。
/// 丸めは Python の round（銀行丸め）。
pub fn freq_to_notes(freq: f64) -> Option<(String, String, i64)> {
    if !(27.5..=4186.0).contains(&freq) {
        return None;
    }
    let midi_num = (69.0 + 12.0 * (freq / 440.0).log2()).round_ties_even() as i64;
    let idx = midi_num.rem_euclid(12) as usize;
    let octave = midi_num.div_euclid(12) - 1;
    Some((
        format!("{}{}", NOTE_NAMES_SHARP[idx], octave),
        format!("{}{}", NOTE_NAMES_FLAT[idx], octave),
        midi_num,
    ))
}

/// 検出結果を「C♯4/D♭4」表記にする（同じなら片方だけ）。
pub fn format_notes(detected: &[(String, String, i64)]) -> Vec<String> {
    detected
        .iter()
        .map(|(sharp, flat, _)| {
            if sharp == flat {
                sharp.clone()
            } else {
                format!("{sharp}/{flat}")
            }
        })
        .collect()
}

// ------------------------------------------------- DFT（Bluestein 法）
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

/// scipy.signal.find_peaks の再実装（height と distance のみ）。
/// 局所最大（プラトーは中央）を拾い、高さ未満を落とし、
/// 高さ降順に distance 未満の近傍ピークを除去する。
pub fn find_peaks(x: &[f64], height: f64, distance: usize) -> Vec<usize> {
    let n = x.len();
    let mut peaks: Vec<usize> = Vec::new();
    if n < 3 {
        return peaks;
    }
    let mut i = 1usize;
    while i < n - 1 {
        if x[i - 1] < x[i] {
            // 上昇の開始。プラトーをたどる
            let left = i;
            let mut right = i;
            while right + 1 < n && x[right + 1] == x[right] {
                right += 1;
            }
            if right < n - 1 && x[right] > x[right + 1] {
                peaks.push((left + right) / 2);
            }
            i = right + 1;
        } else {
            i += 1;
        }
    }
    // height: x[p] >= height のものだけ
    peaks.retain(|&p| x[p] >= height);
    // distance: 高さ降順（同点は添字順）に、近すぎるものを落とす
    let mut order: Vec<usize> = (0..peaks.len()).collect();
    order.sort_by(|&a, &b| {
        x[peaks[b]]
            .partial_cmp(&x[peaks[a]])
            .unwrap_or(std::cmp::Ordering::Equal)
            .then(a.cmp(&b))
    });
    let mut keep = vec![true; peaks.len()];
    let mut kept_positions: Vec<usize> = Vec::new();
    for &oi in &order {
        let p = peaks[oi];
        if kept_positions.iter().all(|&kp| p.abs_diff(kp) >= distance) {
            kept_positions.push(p);
        } else {
            keep[oi] = false;
        }
    }
    peaks
        .iter()
        .enumerate()
        .filter(|(i, _)| keep[*i])
        .map(|(_, &p)| p)
        .collect()
}

/// PCM から複数音階（和音・倍音層）を検出する（pitch.py の
/// analyze_pitch_layers）。左チャンネルだけを使い、Hamming 窓＋rfft。
pub fn analyze_pitch_layers(pcm_bytes: &[u8], top_k: usize) -> Vec<(String, String, i64)> {
    if pcm_bytes.len() < 3840 {
        return Vec::new();
    }
    let total = pcm_bytes.len() / 2;
    let n = total / 2; // 左チャンネル（audio_data[::2]）
    let mut windowed: Vec<Cx> = Vec::with_capacity(n);
    for i in 0..n {
        let s = i16::from_le_bytes([pcm_bytes[i * 4], pcm_bytes[i * 4 + 1]]) as f64;
        let w = if n > 1 {
            0.54 - 0.46 * (2.0 * std::f64::consts::PI * i as f64 / (n - 1) as f64).cos()
        } else {
            1.0
        };
        windowed.push(Cx(s * w, 0.0));
    }
    let spec = dft(&windowed, false);
    let half = n / 2;
    let spectrum: Vec<f64> = (0..=half)
        .map(|k| (spec[k].0 * spec[k].0 + spec[k].1 * spec[k].1).sqrt())
        .collect();
    let max_val = spectrum.iter().copied().fold(0.0f64, f64::max);
    if max_val < 500.0 {
        return Vec::new();
    }
    let bin_hz = SAMPLE_RATE as f64 / n as f64;
    let distance = ((30.0 / bin_hz) as usize).max(1);
    let peaks = find_peaks(&spectrum, max_val * 0.18, distance);
    if peaks.is_empty() {
        return Vec::new();
    }
    let mut sorted = peaks;
    sorted.sort_by(|&a, &b| {
        spectrum[b]
            .partial_cmp(&spectrum[a])
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    let mut results = Vec::new();
    let mut seen: Vec<i64> = Vec::new();
    for p in sorted.into_iter().take(top_k) {
        let freq = p as f64 * bin_hz;
        if let Some(note) = freq_to_notes(freq) {
            if !seen.contains(&note.2) {
                seen.push(note.2);
                results.push(note);
            }
        }
    }
    results
}

// ---------------------------------------------------------------- 蓄積
/// 話者の識別（sink.py の _identify）。
/// 戻り値は (キー, ラベル, ユーザー ID)。
pub fn identify_speaker(
    user: Option<(u64, Option<&str>, Option<&str>)>,
    ssrc: Option<i64>,
) -> (i64, String, i64) {
    if let Some((id, display_name, name)) = user {
        let shown = display_name
            .filter(|s| !s.is_empty())
            .or(name)
            .unwrap_or("user");
        return (id as i64, format!("{shown}_{id}"), id as i64);
    }
    if let Some(s) = ssrc {
        if s != 0 {
            return (s, format!("Speaker_{s}"), s);
        }
    }
    (0, "Unknown_Speaker".to_string(), 0)
}

/// 録音バッファの状態管理（sink.py の RecordingSink の _write_inner 経路）。
/// 時刻は引数で注入する（perf_counter 相当の単調時計）。
pub struct RecordingStore {
    start_time: f64,
    buffers: Vec<(i64, Vec<u8>)>,
    labels: Vec<(i64, String)>,
    base_offset: HashMap<i64, usize>,
    first_ts: HashMap<i64, Option<u32>>,
    last_update: f64,
    /// 受け取ったパケット数。
    pub packet_count: usize,
}

impl RecordingStore {
    pub fn new(start_time: f64) -> Self {
        RecordingStore {
            start_time,
            buffers: Vec::new(),
            labels: Vec::new(),
            base_offset: HashMap::new(),
            first_ts: HashMap::new(),
            last_update: start_time,
            packet_count: 0,
        }
    }

    /// パケットの書き込み位置を決める（_resolve_position）。
    /// RTP タイムスタンプ由来の位置を優先し、壁時計と大きく離れたら再同期。
    pub fn resolve_position(&mut self, key: i64, ts: Option<u32>, now: f64) -> usize {
        let mut wall_pos = ((now - self.start_time) * BYTES_PER_SECOND as f64) as i64;
        wall_pos -= wall_pos.rem_euclid(FRAME_SIZE as i64);
        let wall_pos = wall_pos.max(0) as usize;
        let Some(&base) = self.base_offset.get(&key) else {
            self.base_offset.insert(key, wall_pos);
            self.first_ts.insert(key, ts);
            return wall_pos;
        };
        let first_ts = self.first_ts.get(&key).copied().flatten();
        let (Some(ts), Some(first)) = (ts, first_ts) else {
            return wall_pos;
        };
        let mut delta = ts.wrapping_sub(first);
        if delta >= 0x8000_0000 {
            delta = 0;
        }
        let pos = base as i64 + delta as i64 * FRAME_SIZE as i64;
        if (pos - wall_pos as i64).abs() > RESYNC_THRESHOLD_BYTES as i64 {
            self.base_offset.insert(key, wall_pos);
            self.first_ts.insert(key, Some(ts));
            return wall_pos;
        }
        pos.max(0) as usize
    }

    /// 位置を指定して PCM を書き込む（_store）。隙間はゼロ埋め。
    pub fn store(&mut self, key: i64, label: &str, position: usize, pcm: &[u8]) {
        let position = position - position % FRAME_SIZE;
        let idx = match self.buffers.iter().position(|(k, _)| *k == key) {
            Some(i) => i,
            None => {
                self.buffers.push((key, Vec::new()));
                self.labels.push((key, label.to_string()));
                self.buffers.len() - 1
            }
        };
        let buf = &mut self.buffers[idx].1;
        let end = position + pcm.len();
        if position >= buf.len() {
            buf.resize(position, 0);
            buf.extend_from_slice(pcm);
        } else {
            if end > buf.len() {
                buf.resize(end, 0);
            }
            buf[position..end].copy_from_slice(pcm);
        }
    }

    /// identify → resolve → store の 1 パケット分（_write_inner の中核）。
    pub fn write_packet(
        &mut self,
        key: i64,
        label: &str,
        ts: Option<u32>,
        pcm: &[u8],
        now: f64,
    ) -> bool {
        if pcm.is_empty() {
            return false;
        }
        let position = self.resolve_position(key, ts, now);
        self.store(key, label, position, pcm);
        self.packet_count += 1;
        self.maybe_notify(now)
    }

    /// ステータス更新のタイミング判定（_maybe_notify）。
    /// 更新すべきなら true を返し、最終更新時刻を進める。
    pub fn maybe_notify(&mut self, now: f64) -> bool {
        if now - self.last_update < STATUS_UPDATE_INTERVAL {
            return false;
        }
        self.last_update = now;
        true
    }

    /// 全話者の音声を最長に合わせてゼロ埋めしたスナップショット。
    pub fn snapshot(&self) -> Vec<(String, Vec<u8>)> {
        if self.buffers.is_empty() {
            return Vec::new();
        }
        let mut total = self.buffers.iter().map(|(_, b)| b.len()).max().unwrap_or(0);
        total -= total % FRAME_SIZE;
        self.buffers
            .iter()
            .map(|(k, pcm)| {
                let label = self
                    .labels
                    .iter()
                    .find(|(lk, _)| lk == k)
                    .map(|(_, l)| l.clone())
                    .unwrap_or_else(|| k.to_string());
                let mut padded = pcm.clone();
                padded.resize(total, 0);
                padded.truncate(total);
                (label, padded)
            })
            .collect()
    }
}

// ---------------------------------------------------------------- やまびこ
/// やまびこの連続再生ソース（sink.py の _EchoAudioSource）。
/// 20ms 分たまっていればそれを、足りなければ無音を返す。
pub struct EchoAudioSource {
    buffer: Vec<u8>,
}

impl Default for EchoAudioSource {
    fn default() -> Self {
        Self::new()
    }
}

impl EchoAudioSource {
    /// 20ms 分のバイト数。
    pub const CHUNK_BYTES: usize = 3_840;

    pub fn new() -> Self {
        EchoAudioSource { buffer: Vec::new() }
    }

    pub fn feed(&mut self, pcm: &[u8]) {
        self.buffer.extend_from_slice(pcm);
    }

    pub fn read(&mut self) -> Vec<u8> {
        if self.buffer.len() >= Self::CHUNK_BYTES {
            let chunk: Vec<u8> = self.buffer.drain(..Self::CHUNK_BYTES).collect();
            chunk
        } else {
            vec![0; Self::CHUNK_BYTES]
        }
    }
}

/// やまびこの遅延キュー（sink.py の packet_queue と _process_echo）。
/// 期限が来た先頭パケットを 1 つだけ取り出す（原本の挙動）。
pub struct EchoQueue {
    queue: VecDeque<(f64, Vec<u8>)>,
}

use std::collections::VecDeque;

impl Default for EchoQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl EchoQueue {
    pub fn new() -> Self {
        EchoQueue {
            queue: VecDeque::new(),
        }
    }

    /// 再生予定時刻つきで積む。
    pub fn push(&mut self, play_at: f64, pcm: Vec<u8>) {
        self.queue.push_back((play_at, pcm));
    }

    /// 先頭が期限を過ぎていたら 1 つ取り出す（_process_echo）。
    pub fn process_one(&mut self, now: f64) -> Option<Vec<u8>> {
        let (play_at, _) = self.queue.front()?;
        if now >= *play_at {
            self.queue.pop_front().map(|(_, pcm)| pcm)
        } else {
            None
        }
    }

    /// 期限が来たものをすべて取り出す（_echo_loop の経路）。
    pub fn drain_due(&mut self, now: f64) -> Vec<Vec<u8>> {
        let mut out = Vec::new();
        while let Some((play_at, _)) = self.queue.front() {
            if *play_at <= now {
                out.push(self.queue.pop_front().unwrap().1);
            } else {
                break;
            }
        }
        out
    }

    pub fn clear(&mut self) {
        self.queue.clear();
    }

    pub fn len(&self) -> usize {
        self.queue.len()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }
}

/// やまびこの遅延が有効か（echo.py の検証: 0 より大きいこと）。
pub fn is_valid_echo_delay(delay: f64) -> bool {
    delay > 0.0
}

// ---------------------------------------------------------------- 配送計画
/// ファイル名に使うラベルの無害化（deliver.py の build_files）。
/// `[\/*?:"<>|` と空白の連続を `_` に置換し 60 文字で切り、
/// 空なら "speaker"。
pub fn sanitize_rec_label(label: &str) -> String {
    let mut out = String::new();
    let mut in_run = false;
    for c in label.chars() {
        let bad =
            matches!(c, '\\' | '/' | '*' | '?' | ':' | '"' | '<' | '>' | '|') || c.is_whitespace();
        if bad {
            if !in_run {
                out.push('_');
                in_run = true;
            }
        } else {
            out.push(c);
            in_run = false;
        }
    }
    let truncated: String = out.chars().take(60).collect();
    if truncated.is_empty() {
        "speaker".to_string()
    } else {
        truncated
    }
}

/// 配送するファイル 1 件。
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedFile {
    pub filename: String,
    pub data: Vec<u8>,
}

/// build_files の純粋部。ラベル辞書順に処理し、MIN_SAVE_BYTES 未満を除き、
/// encode（注入）で符号化し、limit 超過を skipped に回す。
/// 戻り値: (files, skipped=(名前, サイズ))。
pub fn build_files(
    audio: &[(String, Vec<u8>)],
    limit: usize,
    stamp: i64,
    mut encode: impl FnMut(&[u8]) -> Option<(Vec<u8>, String)>,
) -> (Vec<PlannedFile>, Vec<(String, usize)>) {
    let mut sorted: Vec<&(String, Vec<u8>)> = audio.iter().collect();
    sorted.sort_by(|a, b| a.0.cmp(&b.0));
    let mut files = Vec::new();
    let mut skipped = Vec::new();
    for (label, pcm) in sorted {
        if pcm.len() < MIN_SAVE_BYTES {
            continue;
        }
        let Some((data, ext)) = encode(pcm) else {
            continue;
        };
        let safe = sanitize_rec_label(label);
        if data.len() > limit {
            skipped.push((safe, data.len()));
            continue;
        }
        files.push(PlannedFile {
            filename: format!("rec_{safe}_{stamp}.{ext}"),
            data,
        });
    }
    (files, skipped)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn time_and_reasons() {
        // Python 原本のオラクル
        let cases = [
            (0, "00:00"),
            (5, "00:05"),
            (65, "01:05"),
            (600, "10:00"),
            (3600, "01:00:00"),
            (3661, "01:01:01"),
            (86399, "23:59:59"),
        ];
        for (sec, want) in cases {
            assert_eq!(format_time(sec), want, "{sec}");
        }
        assert_eq!(stop_reason("stop"), "💾 録音を停止しました");
        assert_eq!(
            stop_reason("time_limit"),
            "<:clock:1563559483257655306> 録音が上限の 30 分に達したため自動で停止しました"
        );
        assert_eq!(stop_reason("unknown"), "💾 録音を停止しました");
        assert_eq!(stop_reason("leave"), "💾 VC退出のため録音を停止しました");
    }

    #[test]
    fn announcement_texts_match_python() {
        // オラクル: session.py の _announce_recording / restore.py の再開通知
        assert_eq!(
            recording_announcement("<@42>", "会議室"),
            "🔴 **録音を開始しました**（開始: <@42>）\nボイスチャンネル **会議室** の音声が録音されます（最長 30 分）。録音されたくない人は退出してください。"
        );
        assert_eq!(
            recording_resume_announcement("会議室"),
            "🔴 **録音を再開しました**（Bot の再起動による自動再開）\nボイスチャンネル **会議室** の音声が録音されます（最長 30 分）。録音されたくない人は退出してください。\n※ 再起動前に録音していた音声は失われています。新規の録音として開始します。"
        );
    }

    #[test]
    fn wav_header() {
        // Python 原本のオラクル（wave モジュールの出力）
        let wav = pcm_to_wav(&vec![0u8; 1920]);
        assert_eq!(wav.len(), 1964);
        assert_eq!(
            &wav[..44],
            &[
                82, 73, 70, 70, 164, 7, 0, 0, 87, 65, 86, 69, 102, 109, 116, 32, 16, 0, 0, 0, 1, 0,
                2, 0, 128, 187, 0, 0, 0, 238, 2, 0, 4, 0, 16, 0, 100, 97, 116, 97, 128, 7, 0, 0
            ][..]
        );
    }

    #[test]
    #[allow(clippy::type_complexity)]
    fn notes_cases() {
        // Python 原本のオラクル
        assert_eq!(midi_to_freq(69), 440.0);
        assert!((midi_to_freq(60) - 261.6255653005986).abs() < 1e-9);
        assert!((midi_to_freq(21) - 27.5).abs() < 1e-9);
        assert!((midi_to_freq(108) - 4186.009044809578).abs() < 1e-6);
        let cases: [(f64, Option<(&str, &str, i64)>); 7] = [
            (440.0, Some(("A4", "A4", 69))),
            (261.63, Some(("C4", "C4", 60))),
            (27.4, None),
            (27.5, Some(("A0", "A0", 21))),
            (4186.0, Some(("C8", "C8", 108))),
            (4187.0, None),
            (100.0, Some(("G2", "G2", 43))),
        ];
        for (freq, want) in cases {
            let want_owned = want.map(|(s, f, m)| (s.to_string(), f.to_string(), m));
            assert_eq!(freq_to_notes(freq), want_owned, "{freq}");
        }
        assert_eq!(
            format_notes(&[
                ("C♯4".to_string(), "D♭4".to_string(), 61),
                ("A4".to_string(), "A4".to_string(), 69),
            ]),
            ["C♯4/D♭4", "A4"]
        );
    }

    fn sine_stereo(freq: f64, amp: f64, extra: Option<(f64, f64)>) -> Vec<u8> {
        // numpy の astype(int16)（切り捨て）と int16 加算（ラップ）を再現
        let mut out = Vec::with_capacity(96000);
        for t in 0..24000 {
            let s1 = ((2.0 * std::f64::consts::PI * freq * t as f64 / 48000.0).sin() * amp) as i16;
            let s = match extra {
                Some((f2, a2)) => {
                    let s2 =
                        ((2.0 * std::f64::consts::PI * f2 * t as f64 / 48000.0).sin() * a2) as i16;
                    s1.wrapping_add(s2)
                }
                None => s1,
            };
            out.extend_from_slice(&s.to_le_bytes());
            out.extend_from_slice(&s.to_le_bytes());
        }
        out
    }

    #[test]
    fn pitch_cases() {
        // Python 原本のオラクル
        let pcm = sine_stereo(440.0, 20000.0, None);
        let notes = analyze_pitch_layers(&pcm, 4);
        assert_eq!(notes.len(), 1);
        assert_eq!(notes[0], ("A4".to_string(), "A4".to_string(), 69));
        let chord = sine_stereo(440.0, 20000.0, Some((660.0, 15000.0)));
        let notes = analyze_pitch_layers(&chord, 4);
        let labels: Vec<(String, i64)> = notes.iter().map(|(s, _, m)| (s.clone(), *m)).collect();
        assert_eq!(
            labels,
            [
                ("A4".to_string(), 69),
                ("E5".to_string(), 76),
                ("A6".to_string(), 93),
                ("G6".to_string(), 91),
            ]
        );
        assert!(analyze_pitch_layers(&[0u8; 96000], 4).is_empty());
        assert!(analyze_pitch_layers(&[0u8; 100], 4).is_empty());
    }

    #[test]
    fn store_positions_and_snapshot() {
        let mut store = RecordingStore::new(1000.0);
        // 初回は壁時計位置（1 秒後 = 192000 バイト）
        let pos = store.resolve_position(7, Some(48000), 1001.0);
        assert_eq!(pos, 192000);
        store.store(7, "Alice_7", pos, &[1u8; 3840]);
        // RTP 差分で進む（+960 サンプル = 3840 バイト）
        let pos2 = store.resolve_position(7, Some(48000 + 960), 1001.02);
        assert_eq!(pos2, 192000 + 3840);
        store.store(7, "Alice_7", pos2, &[2u8; 3840]);
        // 大きくずれたら壁時計へ再同期（10 秒後）
        let pos3 = store.resolve_position(7, Some(48000 + 1920), 1010.0);
        assert_eq!(pos3, 10 * 192000);
        // 別話者は短い
        store.store(9, "Bob_9", 0, &[3u8; 3840]);
        let snap = store.snapshot();
        assert_eq!(snap.len(), 2);
        assert_eq!(snap[0].0, "Alice_7");
        // 最長（pos2 終端 199680）に合わせてフレーム整列
        assert_eq!(snap[0].1.len(), 199680);
        assert_eq!(snap[1].1.len(), 199680);
        assert_eq!(snap[0].1[192000], 1);
        assert_eq!(snap[0].1[195840], 2);
        // 通知は 5 秒間隔
        let mut s2 = RecordingStore::new(0.0);
        assert!(!s2.maybe_notify(4.9));
        assert!(s2.maybe_notify(5.0));
        assert!(!s2.maybe_notify(9.9));
        // identify
        assert_eq!(
            identify_speaker(Some((42, Some("Alice"), Some("alice"))), None),
            (42, "Alice_42".to_string(), 42)
        );
        assert_eq!(
            identify_speaker(None, Some(1234)),
            (1234, "Speaker_1234".to_string(), 1234)
        );
        assert_eq!(
            identify_speaker(None, None),
            (0, "Unknown_Speaker".to_string(), 0)
        );
    }

    #[test]
    fn echo_source_and_queue() {
        let mut src = EchoAudioSource::new();
        assert_eq!(src.read(), vec![0u8; 3840]);
        src.feed(&[7u8; 2000]);
        assert_eq!(src.read(), vec![0u8; 3840]); // 足りなければ無音
        src.feed(&[7u8; 2000]);
        assert_eq!(src.read(), vec![7u8; 3840]);
        let mut q = EchoQueue::new();
        q.push(10.0, vec![1]);
        q.push(10.5, vec![2]);
        assert_eq!(q.process_one(9.9), None);
        assert_eq!(q.process_one(10.0), Some(vec![1])); // 1 つだけ
        assert_eq!(q.len(), 1);
        assert_eq!(q.drain_due(11.0), vec![vec![2]]);
        assert!(is_valid_echo_delay(0.5));
        assert!(!is_valid_echo_delay(0.0));
        assert!(!is_valid_echo_delay(-1.0));
    }

    #[test]
    fn build_files_plan() {
        let audio = vec![
            ("Bob/9".to_string(), vec![0u8; MIN_SAVE_BYTES]),
            ("Alice".to_string(), vec![0u8; 100]), // 短すぎる
            ("Carol".to_string(), vec![0u8; MIN_SAVE_BYTES]),
        ];
        let (files, skipped) = build_files(&audio, 1000, 1700000000, |pcm| {
            Some((pcm.to_vec(), "wav".to_string()))
        });
        assert_eq!(files.len(), 0);
        assert_eq!(skipped.len(), 2);
        assert_eq!(skipped[0].0, "Bob_9");
        let (files2, skipped2) = build_files(&audio, 1_000_000, 1700000000, |pcm| {
            Some((pcm.to_vec(), "wav".to_string()))
        });
        assert_eq!(files2.len(), 2);
        assert!(skipped2.is_empty());
        assert_eq!(files2[0].filename, "rec_Bob_9_1700000000.wav");
        assert_eq!(sanitize_rec_label(""), "speaker");
        assert_eq!(
            sanitize_rec_label("a/b\\c:d*e?f\"g<h>i|j k"),
            "a_b_c_d_e_f_g_h_i_j_k"
        );
        assert_eq!(sanitize_rec_label(&"x".repeat(70)).chars().count(), 60);
    }
}
