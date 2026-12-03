//! カラオケ（原曲との歌詞一致採点）の純粋ロジック。
//!
//! 元: `core/vc/karaoke/common.py`（定数・歌詞整形）、
//! `core/vc/karaoke/dsp.py`（48k→16k 変換と採点）、
//! `core/vc/karaoke/sink.py`（発話蓄積の判定）、
//! `core/vc/karaoke/session.py`（1 曲分の状態）。
//!
//! 対象外: Discord 音声受信、Sarashina ASR の呼び出し、パネル描画、
//! 検索（core/search の実行）。採点の一致率は difflib の
//! SequenceMatcher.ratio() を再実装して一致させている（実測オラクルで確認）。
//! 注意: Python の `\w`（Unicode 単語文字）と Rust の char 分類の差で、
//! 特殊な記号・文字では clean_text の結果がずれる場合がある。

/// 採点対象にする最小の音声長（バイト数、16kHz 16bit モノラル）。
pub const MIN_AUDIO_BYTES: usize = 9_600; // 0.3 秒
/// 1 回の発話として蓄積する最大長（バイト数）。
pub const MAX_UTTERANCE_BYTES: usize = 16_000 * 2 * 30; // 30 秒
/// 発話とみなす RMS の下限（int16 の振幅スケール）。
pub const UTTERANCE_RMS_THRESHOLD: f64 = 350.0;
/// 無音がこの秒数を超えたら発話を切り出す。
pub const UTTERANCE_SILENCE_GAP: f64 = 0.5;
/// カラオケ用の受信音量（増幅倍率）。
pub const KARAOKE_LISTEN_VOLUME: f64 = 2.0;
/// Sarashina ASR の言語指定。
pub const ASR_LANGUAGE: &str = "ja";

/// 歌詞の比較用にテキストを正規化する（common.py の clean_text）。
/// 単語文字（英数字・`_`・かな・漢字など）以外を落として小文字化する。
/// Python の `re.sub(r"[^\w]+", "", text.lower())` 相当。
pub fn clean_text(text: &str) -> String {
    text.to_lowercase()
        .chars()
        .filter(|&c| is_python_word_char(c))
        .collect()
}

/// Python（Unicode モード）の \w 相当: 英数字と `_`、加えて
/// Unicode の Letter / Mark / Connector Punctuation / Join Control。
/// かな・漢字は Letter に含まれる。
fn is_python_word_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric() || matches!(c, '\u{200c}' | '\u{200d}') || is_unicode_mark(c)
}

/// Unicode の Mn/Mc/Me の主要ブロック（結合文字）。
fn is_unicode_mark(c: char) -> bool {
    let cp = c as u32;
    matches!(cp,
        0x0300..=0x036F | 0x0483..=0x0489 | 0x0591..=0x05BD | 0x05BF
        | 0x05C1..=0x05C2 | 0x05C4..=0x05C7 | 0x0610..=0x061A | 0x064B..=0x065F
        | 0x0670 | 0x06D6..=0x06DC | 0x06DF..=0x06E4 | 0x06E7..=0x06E8
        | 0x06EA..=0x06ED | 0x0900..=0x0902 | 0x093A | 0x093C | 0x0941..=0x0948
        | 0x094D | 0x0951..=0x0957 | 0x0962..=0x0963 | 0x3099..=0x309A
        | 0x309B..=0x309C | 0x20D0..=0x20F0 | 0xFE00..=0xFE0F | 0xFE20..=0xFE2F
        | 0x1D165..=0x1D169 | 0x1D16D..=0x1D172 | 0xE0100..=0xE01EF)
}

/// 48kHz ステレオ PCM を 16kHz モノラル int16 に落とす（dsp.py）。
/// チャンネル平均は float64 で行い、3 サンプルおきに拾い、
/// 変換は切り捨て（numpy の astype(int16) 相当）。
pub fn resample_48k_to_16k(data: &[u8]) -> Vec<i16> {
    let frames = data.len() / 4;
    let mut mono = Vec::with_capacity(frames);
    for i in 0..frames {
        let l = i16::from_le_bytes([data[i * 4], data[i * 4 + 1]]) as f64;
        let r = i16::from_le_bytes([data[i * 4 + 2], data[i * 4 + 3]]) as f64;
        mono.push((l + r) / 2.0);
    }
    let mut out = Vec::with_capacity(frames / 3 + 1);
    let mut i = 0;
    while i < mono.len() {
        out.push(mono[i] as i16);
        i += 3;
    }
    out
}

/// PCM の RMS（sink.py の _frame_rms）。numpy の float32 積算を再現するため
/// 二乗平均は f64 で求め、平方根だけ f32 の精度に落とす。
pub fn frame_rms(data: &[u8]) -> f64 {
    let n = data.len() / 2;
    if n == 0 {
        return 0.0;
    }
    let mut sum_sq = 0.0f64;
    for i in 0..n {
        let v = i16::from_le_bytes([data[i * 2], data[i * 2 + 1]]) as f64;
        sum_sq += v * v;
    }
    ((sum_sq / n as f64).sqrt() as f32) as f64
}

/// 採点結果（dsp.py の score_lyrics の戻り値）。
#[derive(Debug, Clone, PartialEq)]
pub struct KaraokeScore {
    /// 0.0..=100.0 のスコア（小数 1 桁）。
    pub score: f64,
    /// 順位コメント（🥇PERFECT など）。
    pub label: String,
}

/// 認識テキストと原曲歌詞の一致率で採点する（dsp.py の score_lyrics）。
/// 一致率は difflib の SequenceMatcher.ratio()（autojunk 有効）と同じ。
pub fn score_lyrics(recognized: &str, original: &str) -> KaraokeScore {
    let recognized_clean = clean_text(recognized);
    let original_clean = clean_text(original);
    if recognized_clean.is_empty() || original_clean.is_empty() {
        return KaraokeScore {
            score: 0.0,
            label: "🥉KEEP TRYING".to_string(),
        };
    }
    let ratio = sequence_matcher_ratio(&recognized_clean, &original_clean);
    let score = round1(ratio * 100.0);
    let label = if score >= 85.0 {
        "🥇PERFECT"
    } else if score >= 60.0 {
        "🥈GOOD"
    } else {
        "🥉KEEP TRYING"
    };
    KaraokeScore {
        score,
        label: label.to_string(),
    }
}

/// Python の round(x, 1)（銀行丸め）。
fn round1(x: f64) -> f64 {
    (x * 10.0).round_ties_even() / 10.0
}

/// 発話蓄積の 1 チャンク分の判定結果（sink.py の feed の意味論）。
#[derive(Debug, Clone, PartialEq)]
pub enum UtteranceEvent {
    /// まだ蓄積中。
    Accumulating,
    /// 無音が続いたので発話を切り出した（16kHz 化した音声バイト列）。
    Utterance(Vec<u8>),
    /// 蓄積が上限に達したので即時切り出した。
    Overflow(Vec<u8>),
}

/// 発話の蓄積状態（sink.py の _UserBuf 相当）。時刻は引数で注入する。
#[derive(Debug, Default)]
pub struct UtteranceBuffer {
    chunks: Vec<u8>,
    in_speech: bool,
    last_voice_at: f64,
}

impl UtteranceBuffer {
    pub fn new() -> Self {
        Self::default()
    }

    /// 蓄積中かどうか。
    pub fn is_active(&self) -> bool {
        !self.chunks.is_empty()
    }

    /// 20ms フレームを 1 つ与える。切り出しが起きたらイベントを返す。
    pub fn feed(&mut self, pcm48: &[u8], now: f64) -> Option<UtteranceEvent> {
        let rms = frame_rms(pcm48);
        if rms > UTTERANCE_RMS_THRESHOLD {
            self.chunks.extend_from_slice(pcm48);
            self.in_speech = true;
            self.last_voice_at = now;
        } else if self.in_speech {
            self.chunks.extend_from_slice(pcm48);
            if now - self.last_voice_at > UTTERANCE_SILENCE_GAP {
                let drained = std::mem::take(&mut self.chunks);
                self.in_speech = false;
                return Some(UtteranceEvent::Utterance(pcm16_bytes(&drained)));
            }
        }
        if self.chunks.len() > MAX_UTTERANCE_BYTES * 3 {
            let drained = std::mem::take(&mut self.chunks);
            self.in_speech = false;
            return Some(UtteranceEvent::Overflow(pcm16_bytes(&drained)));
        }
        Some(UtteranceEvent::Accumulating)
    }

    /// 蓄積を破棄する。
    pub fn reset(&mut self) {
        self.chunks.clear();
        self.in_speech = false;
    }
}

fn pcm16_bytes(pcm48: &[u8]) -> Vec<u8> {
    resample_48k_to_16k(pcm48)
        .iter()
        .flat_map(|v| v.to_le_bytes())
        .collect()
}

/// 切り出した発話が ASR に回す長さかどうか（sink.py の長さゲート）。
pub fn is_recognizable(audio16: &[u8]) -> bool {
    audio16.len() > MIN_AUDIO_BYTES
}

/// カラオケ 1 曲分のセッション状態（session.py の KaraokeSession の
/// スコア管理部）。経過時間は time.monotonic の差分を呼び出し側が渡す。
#[derive(Debug, Clone)]
pub struct KaraokeSessionState {
    pub guild_id: u64,
    pub user_id: u64,
    pub title: String,
    pub lyrics: String,
    /// 歌い終わった行数。
    pub sung_lines: usize,
    /// 行ごとのスコア。
    pub line_scores: Vec<f64>,
}

impl KaraokeSessionState {
    pub fn new(guild_id: u64, user_id: u64, title: &str, lyrics: &str) -> Self {
        KaraokeSessionState {
            guild_id,
            user_id,
            title: title.to_string(),
            lyrics: lyrics.to_string(),
            sung_lines: 0,
            line_scores: Vec::new(),
        }
    }

    /// 1 行分のスコアを加える。
    pub fn add_line_score(&mut self, score: f64) {
        self.line_scores.push(score);
        self.sung_lines += 1;
    }

    /// 全行の平均スコア（行が無ければ 0.0）。
    pub fn average_score(&self) -> f64 {
        if self.line_scores.is_empty() {
            return 0.0;
        }
        self.line_scores.iter().sum::<f64>() / self.line_scores.len() as f64
    }
}

// ------------------------------------------------- difflib SequenceMatcher
/// difflib の SequenceMatcher.ratio() の再実装。
/// b の要素頻度で junk（autojunk: 要素数が全体の 1% 超かつ長さ 200 以上で
/// 人気要素を一致候補から外す）を決め、最長一致ブロックを再帰的に数える。
pub fn sequence_matcher_ratio(a: &str, b: &str) -> f64 {
    let a_chars: Vec<char> = a.chars().collect();
    let b_chars: Vec<char> = b.chars().collect();
    let matcher = SequenceMatcher::new(&a_chars, &b_chars);
    matcher.ratio()
}

struct SequenceMatcher<'a> {
    a: &'a [char],
    b: &'a [char],
    b2j: std::collections::HashMap<char, Vec<usize>>,
}

impl<'a> SequenceMatcher<'a> {
    fn new(a: &'a [char], b: &'a [char]) -> Self {
        let mut b2j: std::collections::HashMap<char, Vec<usize>> = Default::default();
        for (i, &c) in b.iter().enumerate() {
            b2j.entry(c).or_default().push(i);
        }
        // autojunk: len(b) >= 200 のとき、出現数が len/100+1 以上の要素を外す
        if b.len() >= 200 {
            let ntest = b.len() / 100 + 1;
            let popular: Vec<char> = b2j
                .iter()
                .filter(|(_, idxs)| idxs.len() > ntest)
                .map(|(c, _)| *c)
                .collect();
            for c in popular {
                b2j.remove(&c);
            }
        }
        SequenceMatcher { a, b, b2j }
    }

    fn ratio(&self) -> f64 {
        let total = self.a.len() + self.b.len();
        if total == 0 {
            return 1.0;
        }
        2.0 * self.matching_len(0, self.a.len(), 0, self.b.len()) as f64 / total as f64
    }

    /// [alo, ahi) × [blo, bhi) の最長一致ブロック長を再帰的に合計する
    /// （difflib の get_matching_blocks の合計長）。
    fn matching_len(&self, alo: usize, ahi: usize, blo: usize, bhi: usize) -> usize {
        let (bi, bj, size) = self.longest_match(alo, ahi, blo, bhi);
        if size == 0 {
            return 0;
        }
        let left = if alo < bi && blo < bj {
            self.matching_len(alo, bi, blo, bj)
        } else {
            0
        };
        let right = if bi + size < ahi && bj + size < bhi {
            self.matching_len(bi + size, ahi, bj + size, bhi)
        } else {
            0
        };
        size + left + right
    }

    /// difflib の find_longest_match。同点は a 側・b 側とも小さい方。
    /// b2j から外された popular 要素は、見つけた一致の前後を同じ文字で
    /// 伸ばす拡張フェーズで拾われる（difflib の仕様）。
    fn longest_match(
        &self,
        alo: usize,
        ahi: usize,
        blo: usize,
        bhi: usize,
    ) -> (usize, usize, usize) {
        let mut best_i = alo;
        let mut best_j = blo;
        let mut best_size = 0usize;
        // j2len: 前の行で「a[i-1] と b[j] で終わる一致長」
        let mut j2len: std::collections::HashMap<usize, usize> = Default::default();
        for i in alo..ahi {
            let mut new_j2len: std::collections::HashMap<usize, usize> = Default::default();
            if let Some(indices) = self.b2j.get(&self.a[i]) {
                for &j in indices {
                    if j < blo {
                        continue;
                    }
                    if j >= bhi {
                        break;
                    }
                    let k = j2len.get(&(j.wrapping_sub(1))).copied().unwrap_or(0) + 1;
                    new_j2len.insert(j, k);
                    if k > best_size {
                        best_i = i + 1 - k;
                        best_j = j + 1 - k;
                        best_size = k;
                    }
                }
            }
            j2len = new_j2len;
        }
        // junk は使わない（isjunk=None）ので、popular を含む全要素で拡張する
        while best_i > alo && best_j > blo && self.a[best_i - 1] == self.b[best_j - 1] {
            best_size += 1;
            best_i -= 1;
            best_j -= 1;
        }
        while best_i + best_size < ahi
            && best_j + best_size < bhi
            && self.a[best_i + best_size] == self.b[best_j + best_size]
        {
            best_size += 1;
        }
        (best_i, best_j, best_size)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame_bytes(samples: &[(i16, i16)]) -> Vec<u8> {
        samples
            .iter()
            .flat_map(|(l, r)| [l.to_le_bytes(), r.to_le_bytes()].concat())
            .collect()
    }

    #[test]
    fn clean_text_cases() {
        // Python 原本のオラクル
        let cases = [
            ("Hello, World!", "helloworld"),
            (" アイウエオ! かきくけこ。", "アイウエオかきくけこ"),
            ("a_b-c", "a_bc"),
            ("🎤カラオケ🎶", "カラオケ"),
            ("１２３abc", "１２３abc"),
            ("", ""),
            ("カタカナと漢字とひらがな", "カタカナと漢字とひらがな"),
        ];
        for (input, want) in cases {
            assert_eq!(clean_text(input), want, "{input}");
        }
    }

    #[test]
    fn resample_cases() {
        // 6 フレーム（12 サンプル）→ 2 サンプル
        let mut samples = Vec::new();
        for i in 0..6i16 {
            samples.push((i * 100, i * 100));
        }
        assert_eq!(resample_48k_to_16k(&frame_bytes(&samples)), vec![0, 300]);
        // ステレオ平均と切り捨て（平均 -0.5 → 0）
        let odd = frame_bytes(&[(-1, 0), (0, 0), (0, 0)]);
        assert_eq!(resample_48k_to_16k(&odd), vec![0]);
        // 末尾の端数バイトは捨てる
        let mut data = frame_bytes(&[(100, 100)]);
        data.push(0xFF);
        assert_eq!(resample_48k_to_16k(&data), vec![100]);
        assert_eq!(resample_48k_to_16k(&[]), Vec::<i16>::new());
    }

    #[test]
    fn score_cases() {
        // Python 原本のオラクル（difflib ratio）
        let same = score_lyrics("あいうえお", "あいうえお");
        assert_eq!(same.score, 100.0);
        assert_eq!(same.label, "🥇PERFECT");
        let diff = score_lyrics("abcdefg", "abcxefg");
        assert_eq!(diff.score, 85.7);
        assert_eq!(diff.label, "🥇PERFECT");
        let zero = score_lyrics("", "lyrics");
        assert_eq!(zero.score, 0.0);
        assert_eq!(zero.label, "🥉KEEP TRYING");
        let mid = score_lyrics("あいうえおかきくけこ", "あいうえおさしすせそ");
        assert_eq!(mid.score, 50.0);
        assert_eq!(mid.label, "🥉KEEP TRYING");
        // autojunk が効く長文でも原本と一致（オラクル採取値）
        let long_a = "あ".repeat(150) + "いうえお" + &"か".repeat(100);
        let long_b = "あ".repeat(150) + "きくけこ" + &"か".repeat(100);
        assert_eq!(score_lyrics(&long_a, &long_b).score, 59.1);
    }

    #[test]
    fn utterance_buffer_flow() {
        let loud = frame_bytes(&[(2000, 2000); 480]);
        let quiet = frame_bytes(&[(10, 10); 480]);
        assert!(frame_rms(&loud) > UTTERANCE_RMS_THRESHOLD);
        assert!(frame_rms(&quiet) < UTTERANCE_RMS_THRESHOLD);
        let mut buf = UtteranceBuffer::new();
        // 静かなフレームだけでは何も起きない
        assert_eq!(buf.feed(&quiet, 0.0), Some(UtteranceEvent::Accumulating));
        // 大きな声 → 蓄積
        assert_eq!(buf.feed(&loud, 0.02), Some(UtteranceEvent::Accumulating));
        assert!(buf.is_active());
        // 無音 0.5 秒超で切り出し（48k 3840 バイト → 16k 640 バイト）
        match buf.feed(&quiet, 0.02 + UTTERANCE_SILENCE_GAP + 0.01) {
            Some(UtteranceEvent::Utterance(audio)) => {
                assert_eq!(audio.len(), 640);
                assert!(!is_recognizable(&audio)); // 9600 バイト以下は ASR 対象外
            }
            other => panic!("expected utterance, got {other:?}"),
        }
        assert!(!buf.is_active());
        buf.reset();
    }

    #[test]
    fn session_average() {
        let mut s = KaraokeSessionState::new(1, 2, "title", "lyrics");
        assert_eq!(s.average_score(), 0.0);
        s.add_line_score(80.0);
        s.add_line_score(100.0);
        assert_eq!(s.sung_lines, 2);
        assert_eq!(s.average_score(), 90.0);
    }
}
