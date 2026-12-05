//! 「dreaming」のゲームロジック移植（原本: web/lib/games/dreaming.ts 2,062 行と
//! web/lib/games/dreaming-model.ts 1,082 行）。
//!
//! 移植したもの:
//! - 生成モデル一式（dreaming-model.ts）: mulberry32 決定的乱数、小型ゲート付き
//!   LSTM セル（RNN_DIM=8、createRnnState / stepRnn / domainProbsFromRnn）、
//!   文字レベル n-gram LM（1/2/3-gram バックオフ補間 + 温度サンプリング、
//!   領域別ミニコーパス 30 件×6 + 断片コーパス 10 件×6 は原本から機械抽出）、
//!   2D 局所条件付きマルコフ場（computeTileLogits / sampleNextTile）、
//!   6 領域パレットと色滲み合成（blendDomainColors / rgbCss）、温度クランプ域。
//! - ゲーム状態機械一式（dreaming.ts）: createDreamGame / moveDream /
//!   driftDreamTick / pulseDream / toggleAnchor / setDreamTemperature /
//!   ambientTemperatureFor / descendDream / redriftDream /
//!   syncStalkerVisibility / findNearestSignal / getAdjacentContext /
//!   isInVisionCone / computeDread、モチーフ 12 種と変質反復（エコーキュー）、
//!   忘却（記憶窓 + 背後減衰 + 密かな再サンプル）、残響の影（DreamStalker）、
//!   レコード parseDreamRecord / mergeRecordWithSession（+ 保存用 JSON 化）。
//! - JS の 32bit 演算（Math.imul / |0 / >>>）は wrapping 演算と u32 シフトで再現。
//!
//! 原本との差異（意図的なもの）:
//! - タイル Map は挿入順 Map の代わりに BTreeMap<(x, y), DreamTile> を使う。
//!   そのため候補列挙の順序依存な抽選結果（影の出現位置など）は原本と
//!   完全一致しない（分布・規則は同一）。状態の所有権は TS のスプレッド複製の
//!   代わりに所有権ムーブで表現し、公開関数は原本と同じ名前・役割を保つ。
//! - 文字 LM の counts は JS Map の挿入順を Vec ベースの順序付き表で再現した。
//!
//! 残件: なし（本ファイルの範囲では原本の全公開関数を移植済み）。

use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::OnceLock;

// ============================================================
// 決定的乱数（mulberry32）
// ============================================================

/// 再現性のある軽量疑似乱数（mulberry32）。JS の 32bit 演算をそのまま再現する。
#[derive(Clone, Debug)]
pub struct Rng32 {
    s: i32,
}

impl Rng32 {
    pub fn new(seed: i32) -> Self {
        // JS: let s = (seed | 0) || 1;
        Rng32 {
            s: if seed == 0 { 1 } else { seed },
        }
    }

    /// 0..1 の次の乱数を返す。
    pub fn next_f64(&mut self) -> f64 {
        self.s = self.s.wrapping_add(0x6d2b79f5);
        let s = self.s;
        let mut t = (s ^ ((s as u32 >> 15) as i32)).wrapping_mul(1 | s);
        t = t.wrapping_add((t ^ ((t as u32 >> 7) as i32)).wrapping_mul(61 | t)) ^ t;
        ((t ^ ((t as u32 >> 14) as i32)) as u32) as f64 / 4294967296.0
    }
}

/// 原本 createRng(seed) 相当。
pub fn create_rng(seed: i32) -> Rng32 {
    Rng32::new(seed)
}

// ============================================================
// 夢領域とパレット
// ============================================================

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DomainId {
    Station,
    School,
    Library,
    Arcade,
    Harbor,
    Meadow,
}

pub const DOMAIN_IDS: [DomainId; 6] = [
    DomainId::Station,
    DomainId::School,
    DomainId::Library,
    DomainId::Arcade,
    DomainId::Harbor,
    DomainId::Meadow,
];

impl DomainId {
    pub fn idx(self) -> usize {
        match self {
            DomainId::Station => 0,
            DomainId::School => 1,
            DomainId::Library => 2,
            DomainId::Arcade => 3,
            DomainId::Harbor => 4,
            DomainId::Meadow => 5,
        }
    }

    pub fn from_idx(i: usize) -> DomainId {
        DOMAIN_IDS[i % 6]
    }

    pub fn id_str(self) -> &'static str {
        match self {
            DomainId::Station => "station",
            DomainId::School => "school",
            DomainId::Library => "library",
            DomainId::Arcade => "arcade",
            DomainId::Harbor => "harbor",
            DomainId::Meadow => "meadow",
        }
    }

    pub fn from_id_str(s: &str) -> Option<DomainId> {
        DOMAIN_IDS.iter().copied().find(|d| d.id_str() == s)
    }

    pub fn label(self) -> &'static str {
        DOMAIN_LABELS[self.idx()]
    }
}

/// 6 領域の確率分布（DOMAIN_IDS の順）。
pub type DomainWeights = [f64; 6];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum ColorChannel {
    Floor,
    Wall,
    Accent,
    Fog,
    Ink,
}

pub struct DomainPalette {
    pub id: DomainId,
    pub label: &'static str,
    pub floor: [i32; 3],
    pub wall: [i32; 3],
    pub accent: [i32; 3],
    pub fog: [i32; 3],
    pub ink: [i32; 3],
}

/// 原本 DOMAIN_PALETTES[id] 相当。
pub fn domain_palette(id: DomainId) -> DomainPalette {
    let i = id.idx();
    DomainPalette {
        id,
        label: DOMAIN_LABELS[i],
        floor: PALETTE_FLOOR[i],
        wall: PALETTE_WALL[i],
        accent: PALETTE_ACCENT[i],
        fog: PALETTE_FOG[i],
        ink: PALETTE_INK[i],
    }
}

pub const MIN_TEMPERATURE: f64 = 0.4;
pub const MAX_TEMPERATURE: f64 = 1.8;

pub fn clamp_temperature(temp: f64) -> f64 {
    if !temp.is_finite() {
        return 0.92;
    }
    temp.clamp(MIN_TEMPERATURE, MAX_TEMPERATURE)
}

fn sigmoid(x: f64) -> f64 {
    if x >= 0.0 {
        let z = (-x).exp();
        1.0 / (1.0 + z)
    } else {
        let z = x.exp();
        z / (1.0 + z)
    }
}

/// 温度付きソフトマックス。確率の総和は常に 1 になる。
pub fn softmax(logits: &[f64], temperature: f64) -> Vec<f64> {
    let t = temperature.max(0.05);
    let mut max_scaled = f64::NEG_INFINITY;
    let mut scaled = vec![0.0; logits.len()];
    for (i, v) in logits.iter().enumerate() {
        let s = v / t;
        scaled[i] = s;
        if s > max_scaled {
            max_scaled = s;
        }
    }
    let mut sum = 0.0;
    let mut probs = vec![0.0; logits.len()];
    for (i, s) in scaled.iter().enumerate() {
        let e = (s - max_scaled).exp();
        probs[i] = e;
        sum += e;
    }
    if sum <= 0.0 || !sum.is_finite() {
        let uniform = 1.0 / (logits.len().max(1) as f64);
        return logits.iter().map(|_| uniform).collect();
    }
    for p in probs.iter_mut() {
        *p /= sum;
    }
    probs
}

/// カテゴリ分布から 1 インデックスをサンプリングする。
pub fn sample_categorical(probs: &[f64], rng: &mut Rng32) -> usize {
    let u = rng.next_f64();
    let mut acc = 0.0;
    for (i, p) in probs.iter().enumerate() {
        acc += p;
        if u < acc {
            return i;
        }
    }
    probs.len().saturating_sub(1)
}

/// 0..1 に正規化したシャノンエントロピー（滲み度）。
pub fn normalized_entropy(probs: &[f64]) -> f64 {
    if probs.len() <= 1 {
        return 0.0;
    }
    let mut h = 0.0;
    for p in probs {
        if *p > 1e-12 {
            h -= p * p.ln();
        }
    }
    (h / (probs.len() as f64).ln()).clamp(0.0, 1.0)
}

// ============================================================
// 1. 小型ゲート付き LSTM セル（隠れ状態 8 次元）
// ============================================================

pub const RNN_DIM: usize = 8;

#[derive(Clone, Debug)]
pub struct DreamRnnState {
    /// 隠れ状態ベクトル h_t（長さ 8, -1..1）。
    pub h: [f64; RNN_DIM],
    /// 細胞状態ベクトル c_t（長さ 8）。長期記憶の担い手。
    pub c: [f64; RNN_DIM],
    /// 直近の忘却ゲート平均値（0..1）。
    pub last_forget_mean: f64,
    /// 更新ステップ数。
    pub steps: i64,
}

// 忘却ゲートの再帰重み（U_CANDIDATE は末尾のデータ表を参照）
const U_FORGET_DIAG: f64 = -0.34;
const U_INPUT_DIAG: f64 = 0.26;
const U_OUTPUT_DIAG: f64 = 0.32;

pub fn create_rnn_state(initial_domain_index: i32, rng: Option<&mut Rng32>) -> DreamRnnState {
    let mut rng = rng;
    let mut h = [0.0; RNN_DIM];
    let mut c = [0.0; RNN_DIM];
    let n = DOMAIN_IDS.len() as i32;
    let idx = ((initial_domain_index % n) + n) % n;
    for i in 0..RNN_DIM {
        let jitter = match rng.as_mut() {
            Some(r) => (r.next_f64() - 0.5) * 0.18,
            None => 0.0,
        };
        c[i] = (if i as i32 == idx { 1.15 } else { -0.12 }) + jitter;
        h[i] = c[i].tanh() * 0.72;
    }
    DreamRnnState {
        h,
        c,
        last_forget_mean: 0.76,
        steps: 0,
    }
}

/// 1ステップのゲート付き LSTM 更新。
pub fn step_rnn(
    prev: &DreamRnnState,
    input: &[f64],
    depth: i32,
    temperature: f64,
) -> DreamRnnState {
    let mut next_c = [0.0; RNN_DIM];
    let mut next_h = [0.0; RNN_DIM];
    let forget_bias = (1.18 - (depth.max(1) - 1) as f64 * 0.11).max(0.18);
    let temp_shift = (clamp_temperature(temperature) - 0.92) * 0.45;
    let mut forget_sum = 0.0;

    for i in 0..RNN_DIM {
        let xi = input.get(i).copied().unwrap_or(0.0);
        let hi = prev.h[i];
        let ci = prev.c[i];

        let mut recur = 0.0;
        let row = U_CANDIDATE[i];
        for j in 0..RNN_DIM {
            recur += row[j] * prev.h[j];
        }
        let cand = (xi * 0.95 + recur).tanh();

        let f = sigmoid(forget_bias + U_FORGET_DIAG * hi.abs() - temp_shift * 0.35 + xi * 0.18);
        let ig = sigmoid(-0.15 + temp_shift + U_INPUT_DIAG * hi + xi.abs() * 0.85);
        let og = sigmoid(0.55 + U_OUTPUT_DIAG * hi + xi * 0.25);

        let c_new = (f * ci + ig * cand).clamp(-2.6, 2.6);
        let h_new = og * c_new.tanh();

        next_c[i] = c_new;
        next_h[i] = h_new;
        forget_sum += f;
    }

    DreamRnnState {
        h: next_h,
        c: next_c,
        last_forget_mean: forget_sum / RNN_DIM as f64,
        steps: prev.steps + 1,
    }
}

/// 隠れ状態 h_t から 6 領域の確率分布 P(domain | h_t, T) を算出する。
pub fn domain_probs_from_rnn(rnn: &DreamRnnState, temperature: f64) -> DomainWeights {
    let hum = rnn.h[6];
    let wet = rnn.h[7];
    let logits = [
        rnn.h[0] * 2.5 + hum * 0.25 + wet * 0.1,
        rnn.h[1] * 2.5 - hum * 0.18 - wet * 0.12,
        rnn.h[2] * 2.5 - hum * 0.3 - wet * 0.18,
        rnn.h[3] * 2.5 + hum * 0.34 + wet * 0.24,
        rnn.h[4] * 2.5 - hum * 0.1 + wet * 0.42,
        rnn.h[5] * 2.5 - hum * 0.22 + wet * 0.14,
    ];
    let probs = softmax(&logits, (clamp_temperature(temperature) * 0.82).max(0.32));
    let mut out = [0.0; 6];
    out.copy_from_slice(&probs[..6]);
    out
}

pub fn dominant_domain_of(weights: &DomainWeights) -> DomainId {
    let mut best = DomainId::Station;
    let mut best_val = -1.0;
    for id in DOMAIN_IDS {
        if weights[id.idx()] > best_val {
            best_val = weights[id.idx()];
            best = id;
        }
    }
    best
}

/// 6 領域の確率分布に従ってパレット色を連続的に滲み合成する。
pub fn blend_domain_colors(weights: &DomainWeights, channel: ColorChannel) -> [i32; 3] {
    let (mut r, mut g, mut b) = (0.0, 0.0, 0.0);
    for id in DOMAIN_IDS {
        let w = weights[id.idx()];
        let pal = domain_palette(id);
        let c = match channel {
            ColorChannel::Floor => pal.floor,
            ColorChannel::Wall => pal.wall,
            ColorChannel::Accent => pal.accent,
            ColorChannel::Fog => pal.fog,
            ColorChannel::Ink => pal.ink,
        };
        r += c[0] as f64 * w;
        g += c[1] as f64 * w;
        b += c[2] as f64 * w;
    }
    // JS Math.round は正数では四捨五入（.5 は切り上げ）で f64::round と一致する
    [r.round() as i32, g.round() as i32, b.round() as i32]
}

pub fn rgb_css(rgb: [i32; 3], alpha: f64) -> String {
    if alpha >= 0.999 {
        format!("rgb({},{},{})", rgb[0], rgb[1], rgb[2])
    } else {
        format!("rgba({},{},{},{:.3})", rgb[0], rgb[1], rgb[2], alpha)
    }
}

// ============================================================
// 2. 文字レベル n-gram 言語モデル（1/2/3-gram バックオフ補間）
// ============================================================

const BOS: char = '\u{2}';
const EOS: char = '\u{3}';

/// 文字 n-gram モデル。counts の行は JS Map の挿入順を保つ Vec で保持する。
#[derive(Clone, Debug)]
pub struct CharNgramLM {
    /// context(長さ 0, 1, 2 の文字列) -> [(nextChar, count)]（挿入順）
    pub counts: HashMap<String, Vec<(char, i64)>>,
    /// 各コンテキストの総出現回数。
    pub totals: HashMap<String, i64>,
    /// 学習した全文字集合（EOS 含む、挿入順）。
    pub vocab: Vec<char>,
}

fn bump_count(lm: &mut CharNgramLM, ctx: &str, ch: char) {
    let row = lm.counts.entry(ctx.to_string()).or_default();
    if let Some(entry) = row.iter_mut().find(|(c, _)| *c == ch) {
        entry.1 += 1;
    } else {
        row.push((ch, 1));
    }
    *lm.totals.entry(ctx.to_string()).or_insert(0) += 1;
}

/// 文字列コーパスから 1/2/3-gram 文字遷移表を学習する。
pub fn train_char_lm(corpus: &[&str]) -> CharNgramLM {
    let mut lm = CharNgramLM {
        counts: HashMap::new(),
        totals: HashMap::new(),
        vocab: Vec::new(),
    };
    for raw in corpus {
        let chars: Vec<char> = raw.chars().collect();
        if chars.is_empty() {
            continue;
        }
        let mut seq = vec![BOS, BOS];
        seq.extend_from_slice(&chars);
        seq.push(EOS);
        for i in 2..seq.len() {
            let ch = seq[i];
            if !lm.vocab.contains(&ch) {
                lm.vocab.push(ch);
            }
            let ctx2: String = [seq[i - 2], seq[i - 1]].iter().collect();
            let ctx1: String = [seq[i - 1]].iter().collect();
            bump_count(&mut lm, &ctx2, ch);
            bump_count(&mut lm, &ctx1, ch);
            bump_count(&mut lm, "", ch);
        }
    }
    lm
}

fn add_prob(dist: &mut Vec<(char, f64)>, ch: char, p: f64) {
    if let Some(entry) = dist.iter_mut().find(|(c, _)| *c == ch) {
        entry.1 += p;
    } else {
        dist.push((ch, p));
    }
}

/// 単一モデルで直近 2 文字コンテキストから次文字のバックオフ補間確率を計算する。
fn char_probs_single(lm: &CharNgramLM, c_prev2: char, c_prev1: char) -> Vec<(char, f64)> {
    let mut out: Vec<(char, f64)> = Vec::new();
    let ctx2: String = [c_prev2, c_prev1].iter().collect();
    let ctx1: String = [c_prev1].iter().collect();
    let row2 = lm.counts.get(&ctx2);
    let tot2 = lm.totals.get(&ctx2).copied().unwrap_or(0);
    let row1 = lm.counts.get(&ctx1);
    let tot1 = lm.totals.get(&ctx1).copied().unwrap_or(0);
    let row0 = lm.counts.get("");
    let tot0 = lm.totals.get("").copied().unwrap_or(1);

    // Jelinek-Mercer 補間（原本の重みそのまま）
    let w2: f64 = if tot2 > 0 { 0.86 } else { 0.0 };
    let w1: f64 = if tot1 > 0 {
        if tot2 > 0 {
            0.132
        } else {
            0.94
        }
    } else {
        0.0
    };
    let w0: f64 = (1.0 - w2 - w1).max(0.008);

    if let (Some(row), true) = (row2, tot2 > 0) {
        for (ch, cnt) in row {
            add_prob(&mut out, *ch, (w2 * *cnt as f64) / tot2 as f64);
        }
    }
    if let (Some(row), true) = (row1, tot1 > 0) {
        for (ch, cnt) in row {
            add_prob(&mut out, *ch, (w1 * *cnt as f64) / tot1 as f64);
        }
    }
    if let Some(row) = row0 {
        for (ch, cnt) in row {
            add_prob(&mut out, *ch, (w0 * *cnt as f64) / tot0.max(1) as f64);
        }
    }
    out
}

const SMALL_Y: [char; 3] = ['ゃ', 'ゅ', 'ょ'];
const YOON_BASE: [char; 11] = [
    'き', 'し', 'ち', 'に', 'ひ', 'み', 'り', 'ぎ', 'じ', 'び', 'ぴ',
];
const NO_START_CHARS: [char; 11] = [
    'ゃ', 'ゅ', 'ょ', 'っ', 'ー', 'ん', 'ぁ', 'ぃ', 'ぅ', 'ぇ', 'ぉ',
];

/// 日本語として発音不能な小書き・長音の並びだけを局所的に弾く。
fn is_plausible_next_char(ch: char, prev1: char, out_len: usize) -> bool {
    if out_len == 0 && NO_START_CHARS.contains(&ch) {
        return false;
    }
    if SMALL_Y.contains(&ch) && !YOON_BASE.contains(&prev1) {
        return false;
    }
    if ch == 'ー' && (prev1 == BOS || prev1 == 'ー' || prev1 == 'っ' || prev1 == 'ん') {
        return false;
    }
    if ch == 'っ' && (prev1 == 'っ' || prev1 == 'ー') {
        return false;
    }
    true
}

pub struct DreamLanguageModels {
    pub words: [CharNgramLM; 6],
    pub fragments: [CharNgramLM; 6],
}

fn build_language_models() -> DreamLanguageModels {
    let mut words = Vec::with_capacity(6);
    let mut fragments = Vec::with_capacity(6);
    for id in DOMAIN_IDS {
        words.push(train_char_lm(DOMAIN_CORPORA[id.idx()]));
        fragments.push(train_char_lm(FRAGMENT_CORPORA[id.idx()]));
    }
    DreamLanguageModels {
        words: words.try_into().expect("6 domains"),
        fragments: fragments.try_into().expect("6 domains"),
    }
}

/// 原本 getDreamLanguageModels()（遅延キャッシュ）相当。
pub fn get_dream_language_models() -> &'static DreamLanguageModels {
    static MODELS: OnceLock<DreamLanguageModels> = OnceLock::new();
    MODELS.get_or_init(build_language_models)
}

#[derive(Clone, Debug)]
pub struct SampleOpts {
    pub seed_prefix: Option<String>,
    pub min_len: usize,
    pub max_len: usize,
}

impl Default for SampleOpts {
    fn default() -> Self {
        SampleOpts {
            seed_prefix: None,
            min_len: 4,
            max_len: 12,
        }
    }
}

/// 複数ドメインの CharNgramLM を領域確率分布 weights で線形混合し、
/// 温度付きソフトマックスで 1 文字ずつ逐次サンプリングする。
pub fn sample_char_sequence(
    domain_models: &[CharNgramLM; 6],
    domain_weights: &DomainWeights,
    temperature: f64,
    rng: &mut Rng32,
    opts: &SampleOpts,
) -> String {
    let min_len = opts.min_len;
    let max_len = opts.max_len;
    // ゲーム表示温度 [0.40, 1.80] を文字生成の実効温度 [0.34, 1.04] へ写像
    let char_temp = 0.34 + (clamp_temperature(temperature) - MIN_TEMPERATURE) * 0.5;
    let prefix_chars: Vec<char> = opts.seed_prefix.as_deref().unwrap_or("").chars().collect();
    let mut out: Vec<char> = prefix_chars.clone();

    let mut prev2 = BOS;
    let mut prev1 = BOS;
    for ch in &prefix_chars {
        prev2 = prev1;
        prev1 = *ch;
    }

    let hard_max = max_len + 3;
    let mut step = out.len();
    while step < hard_max {
        step += 1;
        let mut mixed: Vec<(char, f64)> = Vec::new();
        for id in DOMAIN_IDS {
            let w = domain_weights[id.idx()];
            if w <= 0.005 {
                continue;
            }
            let dist = char_probs_single(&domain_models[id.idx()], prev2, prev1);
            for (ch, p) in dist {
                add_prob(&mut mixed, ch, w * p);
            }
        }

        let mut candidates: Vec<char> = Vec::new();
        let mut logits: Vec<f64> = Vec::new();
        for (ch, p) in &mixed {
            let ch = *ch;
            let p = *p;
            if ch == EOS {
                if out.len() < min_len || prev1 == 'っ' {
                    continue;
                }
            } else {
                if !is_plausible_next_char(ch, prev1, out.len()) {
                    continue;
                }
                // 同じ文字の 3 連続だけ抑制
                if out.len() >= 2 && ch == prev1 && ch == prev2 {
                    continue;
                }
            }
            // 1-gram のみの極小ノイズ候補は低温〜中温では足切り
            if p < 0.004 && char_temp < 0.85 {
                continue;
            }
            let prob = p.max(1e-7);
            let eos_boost = if ch == EOS {
                if out.len() >= max_len {
                    2.4
                } else if out.len() + 2 >= max_len {
                    1.1
                } else {
                    0.15
                }
            } else {
                0.0
            };
            candidates.push(ch);
            logits.push(prob.ln() + eos_boost);
        }

        if candidates.is_empty() {
            break;
        }
        let probs = softmax(&logits, char_temp);
        let chosen = candidates[sample_categorical(&probs, rng)];
        if chosen == EOS {
            break;
        }
        out.push(chosen);
        prev2 = prev1;
        prev1 = chosen;
    }

    // 末尾が促音「っ」で終わってしまった場合だけ自然に整える
    while out.last() == Some(&'っ') {
        out.pop();
    }
    out.iter().collect()
}

/// 現在の領域混合と温度から「崩れた地名・場所名」を逐次生成する。
pub fn generate_dream_place_name(
    models: &DreamLanguageModels,
    domain_weights: &DomainWeights,
    temperature: f64,
    rng: &mut Rng32,
    seed_prefix: Option<&str>,
) -> String {
    let generated = sample_char_sequence(
        &models.words,
        domain_weights,
        temperature,
        rng,
        &SampleOpts {
            seed_prefix: seed_prefix.map(|s| s.to_string()),
            min_len: 5,
            max_len: 10,
        },
    );
    if generated.chars().count() >= 3 {
        generated
    } else {
        "かすむみち".to_string()
    }
}

/// 変質反復（Mutating Recurrence）用の名前生成。
pub fn mutate_dream_name(
    models: &DreamLanguageModels,
    domain_weights: &DomainWeights,
    prev_name: &str,
    generation: i32,
    temperature: f64,
    rng: &mut Rng32,
) -> String {
    let chars: Vec<char> = prev_name.chars().collect();
    let keep_base: usize = if generation % 2 == 0 { 3 } else { 2 };
    let keep_len = chars.len().min(keep_base.max(2));
    let start_idx = if generation >= 3 && chars.len() > keep_len + 1 && rng.next_f64() < 0.35 {
        (chars.len() - keep_len).min(1)
    } else {
        0
    };
    let seed: String = chars.iter().skip(start_idx).take(keep_len).collect();
    let eff_temp = clamp_temperature(temperature + ((generation - 1) as f64 * 0.08).min(0.45));

    for _ in 0..4 {
        let candidate = sample_char_sequence(
            &models.words,
            domain_weights,
            eff_temp,
            rng,
            &SampleOpts {
                seed_prefix: Some(seed.clone()),
                min_len: 5,
                max_len: 11,
            },
        );
        if candidate != prev_name && candidate.chars().count() >= 4 {
            return candidate;
        }
    }
    let tail = sample_char_sequence(
        &models.words,
        domain_weights,
        eff_temp,
        rng,
        &SampleOpts {
            seed_prefix: None,
            min_len: 3,
            max_len: 6,
        },
    );
    format!("{seed}{tail}")
}

/// 一行の「夢の断片」を文字レベル n-gram モデルで逐次生成する。
pub fn generate_dream_fragment(
    models: &DreamLanguageModels,
    domain_weights: &DomainWeights,
    temperature: f64,
    rng: &mut Rng32,
) -> String {
    let line = sample_char_sequence(
        &models.fragments,
        domain_weights,
        clamp_temperature(temperature * 0.94),
        rng,
        &SampleOpts {
            seed_prefix: None,
            min_len: 12,
            max_len: 24,
        },
    );
    if line.chars().count() >= 6 {
        line
    } else {
        "とおいおとがまだきこえている".to_string()
    }
}

// ============================================================
// 3. 2D 局所条件付きマルコフ場（Autoregressive Tile Sampling）
// ============================================================

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum TileKind {
    Floor,
    Wall,
    Water,
    Rail,
    Shelf,
    Window,
    Lamp,
    Rift,
}

pub const TILE_KINDS: [TileKind; 8] = [
    TileKind::Floor,
    TileKind::Wall,
    TileKind::Water,
    TileKind::Rail,
    TileKind::Shelf,
    TileKind::Window,
    TileKind::Lamp,
    TileKind::Rift,
];

impl TileKind {
    pub fn idx(self) -> usize {
        match self {
            TileKind::Floor => 0,
            TileKind::Wall => 1,
            TileKind::Water => 2,
            TileKind::Rail => 3,
            TileKind::Shelf => 4,
            TileKind::Window => 5,
            TileKind::Lamp => 6,
            TileKind::Rift => 7,
        }
    }

    pub fn from_idx(i: usize) -> TileKind {
        TILE_KINDS[i % 8]
    }

    pub fn id_str(self) -> &'static str {
        match self {
            TileKind::Floor => "floor",
            TileKind::Wall => "wall",
            TileKind::Water => "water",
            TileKind::Rail => "rail",
            TileKind::Shelf => "shelf",
            TileKind::Window => "window",
            TileKind::Lamp => "lamp",
            TileKind::Rift => "rift",
        }
    }
}

pub fn is_walkable_tile(kind: TileKind) -> bool {
    matches!(
        kind,
        TileKind::Floor | TileKind::Rail | TileKind::Lamp | TileKind::Rift
    )
}

#[derive(Clone, Debug, Default)]
pub struct NeighborContext {
    pub north: Option<TileKind>,
    pub south: Option<TileKind>,
    pub east: Option<TileKind>,
    pub west: Option<TileKind>,
    /// アンカー保護域との境界など、領域が衝突している強度（0..1）。
    pub boundary_shock: f64,
    /// 現在の RNN 領域混合エントロピー（0..1）。
    pub bleed_entropy: f64,
    /// 前回の潜行からの歩数。
    pub steps_since_descend: i32,
    /// すでに視界内に rift があるか。
    pub has_nearby_rift: bool,
}

/// 局所近傍＋RNN 領域分布から各タイル種別の対数確率（ロジット）を計算する。
pub fn compute_tile_logits(domain_weights: &DomainWeights, ctx: &NeighborContext) -> [f64; 8] {
    let mut logits = [0.0; 8];

    // 1. RNN の領域混合分布による基本ロジット
    for ti in 0..TILE_KINDS.len() {
        let mut v = 0.0;
        for d in DOMAIN_IDS {
            v += domain_weights[d.idx()] * DOMAIN_TILE_BIAS[d.idx()][ti];
        }
        logits[ti] = v;
    }

    // 2. 局所 4 近傍による 2D マルコフ遷移ポテンシャル
    let neighbors = [ctx.north, ctx.south, ctx.east, ctx.west];
    let mut blocked_neighbors = 0;
    let mut known_neighbors = 0;

    for nb in neighbors.iter().flatten() {
        known_neighbors += 1;
        if !is_walkable_tile(*nb) {
            blocked_neighbors += 1;
        }
        for (ti, val) in NEIGHBOR_PAIR_POTENTIAL[nb.idx()] {
            logits[*ti] += *val;
        }
    }

    // 直線構造の局所バイアス
    let rail_idx = TileKind::Rail.idx();
    if (ctx.north == Some(TileKind::Rail) || ctx.south == Some(TileKind::Rail))
        && ctx.east != Some(TileKind::Rail)
        && ctx.west != Some(TileKind::Rail)
    {
        logits[rail_idx] += 0.55;
    }
    if (ctx.east == Some(TileKind::Rail) || ctx.west == Some(TileKind::Rail))
        && ctx.north != Some(TileKind::Rail)
        && ctx.south != Some(TileKind::Rail)
    {
        logits[rail_idx] += 0.55;
    }

    // 局所文法制約：近傍が障害物だらけになりかけたら通路（floor）へ引き戻す
    if blocked_neighbors >= 2 {
        let boost = if blocked_neighbors >= 3 { 2.4 } else { 0.95 };
        logits[TileKind::Floor.idx()] += boost;
        logits[TileKind::Wall.idx()] -= boost * 0.6;
        logits[TileKind::Water.idx()] -= boost * 0.5;
        logits[TileKind::Shelf.idx()] -= boost * 0.55;
        logits[TileKind::Window.idx()] -= boost * 0.55;
    } else if known_neighbors == 0 {
        logits[TileKind::Floor.idx()] += 0.35;
    }

    // 3. 境界の裂け目（rift）
    let rift_idx = TileKind::Rift.idx();
    if ctx.has_nearby_rift {
        logits[rift_idx] -= 4.5;
    } else {
        let step_lift = (ctx.steps_since_descend as f64 / 28.0).min(1.6);
        logits[rift_idx] += ctx.bleed_entropy * 1.45 + ctx.boundary_shock * 2.1 + step_lift;
    }

    logits
}

/// 2D 条件付きマルコフ場から 1 タイルを確率サンプリングする。
pub fn sample_next_tile(
    domain_weights: &DomainWeights,
    ctx: &NeighborContext,
    temperature: f64,
    rng: &mut Rng32,
) -> TileKind {
    let logits = compute_tile_logits(domain_weights, ctx);
    let probs = softmax(&logits, clamp_temperature(temperature));
    TILE_KINDS[sample_categorical(&probs, rng)]
}

// ============================================================
// ゲーム状態機械（dreaming.ts）
// ============================================================

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum DreamDir {
    Up,
    Down,
    Left,
    Right,
}

impl DreamDir {
    pub fn delta(self) -> (i32, i32) {
        match self {
            DreamDir::Up => (0, -1),
            DreamDir::Down => (0, 1),
            DreamDir::Left => (-1, 0),
            DreamDir::Right => (1, 0),
        }
    }

    pub fn angle(self) -> f64 {
        match self {
            DreamDir::Right => 0.0,
            DreamDir::Down => std::f64::consts::FRAC_PI_2,
            DreamDir::Left => std::f64::consts::PI,
            DreamDir::Up => -std::f64::consts::FRAC_PI_2,
        }
    }

    pub fn id_str(self) -> &'static str {
        match self {
            DreamDir::Up => "up",
            DreamDir::Down => "down",
            DreamDir::Left => "left",
            DreamDir::Right => "right",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum MotifId {
    Payphone,
    Clock,
    Vending,
    Aquarium,
    Crossing,
    Chalkboard,
    Bookshelf,
    Umbrella,
    Ticketgate,
    Lighthouse,
    Mirror,
    Stairwell,
}

pub const DREAM_MOTIFS: [MotifId; 12] = [
    MotifId::Payphone,
    MotifId::Clock,
    MotifId::Vending,
    MotifId::Aquarium,
    MotifId::Crossing,
    MotifId::Chalkboard,
    MotifId::Bookshelf,
    MotifId::Umbrella,
    MotifId::Ticketgate,
    MotifId::Lighthouse,
    MotifId::Mirror,
    MotifId::Stairwell,
];

pub struct MotifSpec {
    pub id: MotifId,
    /// 標本帳で束ねる原型ラベル。
    pub archetype_label: &'static str,
    /// 第 1 世代の文字 n-gram 基準語。
    pub seed_word: &'static str,
    /// 親和性の高い夢領域。
    pub home_domain: DomainId,
    /// 共鳴時に RNN 隠れ状態へ注入される 8 次元入力ベクトル。
    pub impulse: [f64; 8],
}

impl MotifId {
    pub fn idx(self) -> usize {
        match self {
            MotifId::Payphone => 0,
            MotifId::Clock => 1,
            MotifId::Vending => 2,
            MotifId::Aquarium => 3,
            MotifId::Crossing => 4,
            MotifId::Chalkboard => 5,
            MotifId::Bookshelf => 6,
            MotifId::Umbrella => 7,
            MotifId::Ticketgate => 8,
            MotifId::Lighthouse => 9,
            MotifId::Mirror => 10,
            MotifId::Stairwell => 11,
        }
    }

    pub fn from_idx(i: usize) -> MotifId {
        DREAM_MOTIFS[i % 12]
    }

    pub fn id_str(self) -> &'static str {
        MOTIF_TABLE[self.idx()].0
    }

    pub fn from_id_str(s: &str) -> Option<MotifId> {
        DREAM_MOTIFS.iter().copied().find(|m| m.id_str() == s)
    }

    /// 原本 MOTIF_BY_ID[id] 相当。
    pub fn spec(self) -> MotifSpec {
        let (_, label, seed, home_idx, impulse) = MOTIF_TABLE[self.idx()];
        MotifSpec {
            id: self,
            archetype_label: label,
            seed_word: seed,
            home_domain: DomainId::from_idx(home_idx),
            impulse,
        }
    }
}

pub const MAX_ANCHORS: usize = 3;
pub const ANCHOR_RADIUS: i32 = 2;
pub const VIEW_RADIUS: i32 = 7;
pub const MAX_ECHO_QUEUE: usize = 5;
pub const MAX_ARCHIVE_ENTRIES: usize = 60;

#[derive(Clone, Debug)]
pub struct TileMotif {
    pub id: MotifId,
    /// 変質世代（1 = 原型に近い、2+ = 変質反復で戻ってきた個体）。
    pub generation: i32,
    /// 文字レベル n-gram モデルが生成した崩れた名前。
    pub name: String,
    /// 前回出会った領域。
    pub origin_domain: DomainId,
    /// 出現した時点の支配領域。
    pub domain: DomainId,
}

#[derive(Clone, Debug)]
pub struct DreamTile {
    pub x: i32,
    pub y: i32,
    pub kind: TileKind,
    pub domain: DomainId,
    /// タイル生成時点の領域確率分布スナップショット。
    pub domain_blend: DomainWeights,
    /// 記憶残量 0..1。
    pub memory: f64,
    pub born_step: i32,
    /// 忘却しかけたときに浮かび上がる文字残滓（char-LM 由来）。
    pub glyph: String,
    /// 境界干渉度 0..1。
    pub bleed_shock: f64,
    pub motif: Option<TileMotif>,
}

#[derive(Clone, Debug)]
pub struct DreamAnchor {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    pub domain: DomainId,
    pub label: String,
    pub placed_step: i32,
}

#[derive(Clone, Debug)]
pub struct EchoSeed {
    pub motif_id: MotifId,
    pub generation: i32,
    pub prev_name: String,
    pub prev_domain: DomainId,
    pub due_step: i32,
}

#[derive(Clone, Debug)]
pub struct ArchiveEntry {
    pub motif_id: MotifId,
    pub archetype_label: String,
    pub generation: i32,
    pub name: String,
    pub domain: DomainId,
    pub origin_domain: DomainId,
    pub depth: i32,
    pub step: i32,
    pub fragment: String,
}

#[derive(Clone, Debug)]
pub struct DreamStalker {
    pub id: i32,
    pub x: i32,
    pub y: i32,
    /// char-RNN が変質生成した不気味な呼び名。
    pub name: String,
    pub origin_motif_id: Option<MotifId>,
    pub generation: i32,
    pub domain: DomainId,
    /// 懐中電灯の光錐内に捉えられているか。
    pub seen: bool,
    /// 見つめ合い続けている累積ティック。
    pub stare_ticks: i32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DreamEventKind {
    Init,
    Move,
    Blocked,
    Collect,
    Reunion,
    Anchor,
    AnchorEvict,
    AnchorRemove,
    Pulse,
    Descend,
    Consumed,
    Temp,
    Drift,
}

impl DreamEventKind {
    pub fn id_str(self) -> &'static str {
        match self {
            DreamEventKind::Init => "init",
            DreamEventKind::Move => "move",
            DreamEventKind::Blocked => "blocked",
            DreamEventKind::Collect => "collect",
            DreamEventKind::Reunion => "reunion",
            DreamEventKind::Anchor => "anchor",
            DreamEventKind::AnchorEvict => "anchor_evict",
            DreamEventKind::AnchorRemove => "anchor_remove",
            DreamEventKind::Pulse => "pulse",
            DreamEventKind::Descend => "descend",
            DreamEventKind::Consumed => "consumed",
            DreamEventKind::Temp => "temp",
            DreamEventKind::Drift => "drift",
        }
    }
}

#[derive(Clone, Debug)]
pub struct DreamEvent {
    pub kind: DreamEventKind,
    pub step: i32,
    pub x: i32,
    pub y: i32,
    pub detail: Option<String>,
    pub generation: Option<i32>,
}

impl DreamEvent {
    fn simple(kind: DreamEventKind, step: i32, x: i32, y: i32) -> Self {
        DreamEvent {
            kind,
            step,
            x,
            y,
            detail: None,
            generation: None,
        }
    }
}

#[derive(Clone, Debug)]
pub struct DreamWhisper {
    pub text: String,
    pub sub: Option<String>,
    pub step: i32,
}

#[derive(Clone, Copy, Debug)]
pub struct PlayerPos {
    pub x: i32,
    pub y: i32,
    pub facing: DreamDir,
}

pub type DreamTiles = BTreeMap<(i32, i32), DreamTile>;

#[derive(Clone, Debug)]
pub struct DreamState {
    pub seed: i32,
    pub rng_tick: i32,
    pub step: i32,
    pub depth: i32,
    pub steps_since_descend: i32,
    pub player: PlayerPos,
    pub temperature: f64,
    pub rnn: DreamRnnState,
    pub domain_weights: DomainWeights,
    pub dominant_domain: DomainId,
    pub bleed_entropy: f64,
    pub place_name: String,
    pub tiles: DreamTiles,
    pub anchors: Vec<DreamAnchor>,
    pub next_anchor_id: i32,
    /// 視線の裏から忍び寄る変質残響の影。
    pub stalkers: Vec<DreamStalker>,
    pub next_stalker_id: i32,
    /// 現在の恐怖・狂気度（0..1）。
    pub dread: f64,
    /// 影に呑み込まれて深層へ引きずり込まれた累計回数。
    pub consumed_count: i32,
    pub echo_queue: Vec<EchoSeed>,
    pub echo_chain: i32,
    pub max_generation: i32,
    pub forgotten_count: i32,
    pub archive: Vec<ArchiveEntry>,
    pub discovered_motifs: Vec<MotifId>,
    pub whisper: Option<DreamWhisper>,
    pub last_event: DreamEvent,
}

pub fn tile_key(x: i32, y: i32) -> String {
    format!("{x},{y}")
}

pub fn chebyshev(ax: i32, ay: i32, bx: i32, by: i32) -> i32 {
    (ax - bx).abs().max((ay - by).abs())
}

/// 深度に応じた記憶窓（歩数）。深いほど過去の景色を早く忘れる。
pub fn memory_window_for_depth(depth: i32) -> i32 {
    // JS Math.round は .5 を切り上げるため f64::round で一致する
    (21.0 - (depth.max(1) - 1) as f64 * 1.4).round().max(8.0) as i32
}

fn next_step_rng(seed: i32, tick: i32) -> (Rng32, i32) {
    let mixed = (seed ^ tick.wrapping_add(1).wrapping_mul(2654435761u32 as i32)) as u32;
    (create_rng(mixed as i32), tick + 1)
}

fn is_protected_by_anchor(x: i32, y: i32, anchors: &[DreamAnchor]) -> Option<&DreamAnchor> {
    anchors
        .iter()
        .find(|a| chebyshev(x, y, a.x, a.y) <= ANCHOR_RADIUS)
}

/// 懐中電灯の向きの指定（原本は DreamDir | number の union）。
#[derive(Clone, Copy, Debug)]
pub enum VisionFacing {
    Dir(DreamDir),
    Angle(f64),
}

impl From<DreamDir> for VisionFacing {
    fn from(d: DreamDir) -> Self {
        VisionFacing::Dir(d)
    }
}

/// プレイヤーの懐中電灯光錐（距離 5.8 以内・角度 ±0.64 rad）に対象が入っているか。
pub fn is_in_vision_cone(px: i32, py: i32, facing: VisionFacing, tx: i32, ty: i32) -> bool {
    let dx = (tx - px) as f64;
    let dy = (ty - py) as f64;
    let dist = dx.hypot(dy);
    if dist < 0.01 {
        return true;
    }
    if dist > 5.8 {
        return false;
    }
    let look = match facing {
        VisionFacing::Dir(d) => d.angle(),
        VisionFacing::Angle(a) => a,
    };
    let mut diff = dy.atan2(dx) - look;
    while diff > std::f64::consts::PI {
        diff -= std::f64::consts::PI * 2.0;
    }
    while diff < -std::f64::consts::PI {
        diff += std::f64::consts::PI * 2.0;
    }
    diff.abs() <= 0.64
}

/// 影との距離・見つめ合い・深度・しおり保護から現在の恐怖度 dread（0..1）を算出する。
pub fn compute_dread(
    px: i32,
    py: i32,
    depth: i32,
    stalkers: &[DreamStalker],
    anchors: &[DreamAnchor],
) -> f64 {
    let base = ((depth - 1).max(0) as f64 * 0.065).min(0.28);
    let mut peak = 0.0;
    for st in stalkers {
        let dist = ((st.x - px) as f64).hypot((st.y - py) as f64);
        if dist > 7.5 {
            continue;
        }
        let prox = (1.0 - dist / 7.0).max(0.0);
        let stare_bonus = if st.seen {
            (0.08 + st.stare_ticks as f64 * 0.04).min(0.28)
        } else {
            0.0
        };
        let local = prox.powf(1.35) * 0.86 + stare_bonus;
        if local > peak {
            peak = local;
        }
    }
    let in_sanctuary = is_protected_by_anchor(px, py, anchors).is_some();
    let raw = (base + peak).min(1.0);
    ((if in_sanctuary { raw * 0.48 } else { raw }) * 1000.0).round() / 1000.0
}

const STALKER_SEED_NAMES: [&str; 4] = [
    "うしろのかげ",
    "だれかのあしおと",
    "みているひと",
    "かえれないかげ",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AdvanceMode {
    Move,
    Drift,
}

pub struct StalkerAdvance {
    pub stalkers: Vec<DreamStalker>,
    pub next_stalker_id: i32,
    pub consumed_by: Option<DreamStalker>,
}

/// 残響の影（DreamStalker）の出現・視線凍結・背後接近・しおり境界ブロックを 1 ステップ進める。
#[allow(clippy::too_many_arguments)]
fn advance_stalkers(
    prev_stalkers: &[DreamStalker],
    next_stalker_id_start: i32,
    tiles: &DreamTiles,
    anchors: &[DreamAnchor],
    px: i32,
    py: i32,
    facing: VisionFacing,
    depth: i32,
    step: i32,
    domain_weights: &DomainWeights,
    dominant: DomainId,
    temperature: f64,
    archive: &[ArchiveEntry],
    mode: AdvanceMode,
    rng: &mut Rng32,
) -> StalkerAdvance {
    let models = get_dream_language_models();
    let mut next_id = next_stalker_id_start;
    let mut result: Vec<DreamStalker> = Vec::new();
    let mut consumed_by: Option<DreamStalker> = None;

    let mut occupied: HashSet<(i32, i32)> = HashSet::new();
    let player_protected = is_protected_by_anchor(px, py, anchors).is_some();

    // 1. 既存の影を更新（遠すぎるものは霧へ忘却）
    for raw in prev_stalkers {
        if chebyshev(px, py, raw.x, raw.y) > VIEW_RADIUS + 2 {
            continue;
        }

        let mut st = raw.clone();
        let seen_now = is_in_vision_cone(px, py, facing, st.x, st.y);
        st.seen = seen_now;

        if st.x == px && st.y == py {
            if !player_protected {
                consumed_by = Some(st.clone());
            }
            result.push(st);
            continue;
        }

        if seen_now {
            // 光を向けられている間はピタッと静止し、見つめ合い続けると言葉が崩れる
            st.stare_ticks += 1;
            if st.stare_ticks % 3 == 0 {
                st.name = mutate_dream_name(
                    models,
                    domain_weights,
                    &st.name.clone(),
                    st.generation + 1,
                    (temperature + 0.25).min(1.8),
                    rng,
                );
            }
        } else {
            st.stare_ticks = 0;
            let move_chance = match mode {
                AdvanceMode::Drift => (0.64 + (depth - 1) as f64 * 0.06).min(0.88),
                AdvanceMode::Move => (0.56 + (depth - 1) as f64 * 0.06).min(0.84),
            };

            if rng.next_f64() < move_chance {
                const DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
                let mut best_x = st.x;
                let mut best_y = st.y;
                let mut best_dist = ((px - st.x) as f64).hypot((py - st.y) as f64);

                for (dx, dy) in DIRS {
                    let nx = st.x + dx;
                    let ny = st.y + dy;
                    if occupied.contains(&(nx, ny)) {
                        continue;
                    }
                    // しおり（Anchor）の 5×5 記憶結界には絶対に踏み込めない
                    if is_protected_by_anchor(nx, ny, anchors).is_some() {
                        continue;
                    }
                    let tile = tiles.get(&(nx, ny));
                    let walkable = tile
                        .map(|t| is_walkable_tile(t.kind) && t.kind != TileKind::Rift)
                        .unwrap_or(false);
                    // 第 3 層以降では非アンカー壁を低確率ですり抜ける
                    let can_phase =
                        depth >= 3 && tile.is_some() && !walkable && rng.next_f64() < 0.28;
                    if !walkable && !can_phase {
                        continue;
                    }

                    let d =
                        ((px - nx) as f64).hypot((py - ny) as f64) + (rng.next_f64() - 0.5) * 0.14;
                    if d < best_dist {
                        best_dist = d;
                        best_x = nx;
                        best_y = ny;
                    }
                }
                st.x = best_x;
                st.y = best_y;
                st.seen = is_in_vision_cone(px, py, facing, st.x, st.y);
            }
        }

        occupied.insert((st.x, st.y));
        result.push(st.clone());

        if st.x == px && st.y == py && !player_protected && consumed_by.is_none() {
            consumed_by = Some(st);
        }
    }

    // 2. 視線の裏（光錐の外・距離 5..7・非アンカー）から新たな残響の影が滲み出る
    let max_stalkers: usize = if depth == 1 {
        1
    } else if depth <= 3 {
        2
    } else {
        3
    };
    let eligible = step >= 4 || depth >= 2 || !archive.is_empty();
    let spawn_chance = match mode {
        AdvanceMode::Drift => 0.26,
        AdvanceMode::Move => 0.22,
    };

    if consumed_by.is_none()
        && eligible
        && result.len() < max_stalkers
        && rng.next_f64() < spawn_chance
    {
        let mut candidates: Vec<&DreamTile> = Vec::new();
        for tile in tiles.values() {
            let dist = chebyshev(px, py, tile.x, tile.y);
            if !(5..=VIEW_RADIUS).contains(&dist) {
                continue;
            }
            if !is_walkable_tile(tile.kind) || tile.kind == TileKind::Rift {
                continue;
            }
            if is_protected_by_anchor(tile.x, tile.y, anchors).is_some() {
                continue;
            }
            if is_in_vision_cone(px, py, facing, tile.x, tile.y) {
                continue;
            }
            if occupied.contains(&(tile.x, tile.y)) {
                continue;
            }
            candidates.push(tile);
        }
        if !candidates.is_empty() {
            let spot = candidates[(rng.next_f64() * candidates.len() as f64).floor() as usize];
            let (sx, sy) = (spot.x, spot.y);
            let recent = archive.first();
            let base_word = match recent {
                Some(r) => r.name.clone(),
                None => STALKER_SEED_NAMES
                    [(rng.next_f64() * STALKER_SEED_NAMES.len() as f64).floor() as usize]
                    .to_string(),
            };
            let gen = recent.map(|r| r.generation).unwrap_or(1) + (depth - 1).max(0);
            let mutated = mutate_dream_name(
                models,
                domain_weights,
                &base_word,
                gen,
                (temperature + 0.2).min(1.8),
                rng,
            );
            result.push(DreamStalker {
                id: next_id,
                x: sx,
                y: sy,
                name: mutated,
                origin_motif_id: recent.map(|r| r.motif_id),
                generation: gen,
                domain: dominant,
                seen: false,
                stare_ticks: 0,
            });
            next_id += 1;
        }
    }

    StalkerAdvance {
        stalkers: result,
        next_stalker_id: next_id,
        consumed_by,
    }
}

/// リアルタイムで懐中電灯の向きが変わった瞬間、影の可視状態と恐怖度 dread を即時同期する。
/// 戻り値は (新状態, 新たに光錐へ捉えた影があったか)。変化が無ければ状態はそのまま返る。
pub fn sync_stalker_visibility(state: DreamState, look_angle: f64) -> (DreamState, bool) {
    if state.stalkers.is_empty() {
        return (state, false);
    }
    let mut changed = false;
    let mut newly_spotted = false;
    let mut next_stalkers = state.stalkers.clone();
    for st in next_stalkers.iter_mut() {
        let seen = is_in_vision_cone(
            state.player.x,
            state.player.y,
            VisionFacing::Angle(look_angle),
            st.x,
            st.y,
        );
        if seen != st.seen {
            changed = true;
            if seen {
                newly_spotted = true;
            }
            st.seen = seen;
        }
    }
    if !changed {
        return (state, false);
    }
    let next_dread = compute_dread(
        state.player.x,
        state.player.y,
        state.depth,
        &next_stalkers,
        &state.anchors,
    );
    let mut next = state;
    next.stalkers = next_stalkers;
    next.dread = next_dread;
    (next, newly_spotted)
}

/// 指定座標の近傍に別領域（特にアンカー保護された過去領域）が接している強度（0..1）。
fn compute_boundary_shock(
    x: i32,
    y: i32,
    current_domain: DomainId,
    tiles: &DreamTiles,
    anchors: &[DreamAnchor],
) -> f64 {
    const DIRS: [(i32, i32); 4] = [(0, -1), (0, 1), (1, 0), (-1, 0)];
    let mut shock: f64 = 0.0;
    for (dx, dy) in DIRS {
        let Some(nb) = tiles.get(&(x + dx, y + dy)) else {
            continue;
        };
        if nb.domain != current_domain {
            let anchored = is_protected_by_anchor(nb.x, nb.y, anchors).is_some();
            shock += if anchored { 0.45 } else { 0.18 };
        }
    }
    shock.min(1.0)
}

fn has_nearby_rift(x: i32, y: i32, tiles: &DreamTiles, radius: i32) -> bool {
    tiles
        .values()
        .any(|t| t.kind == TileKind::Rift && chebyshev(x, y, t.x, t.y) <= radius)
}

fn has_nearby_motif(x: i32, y: i32, tiles: &DreamTiles, radius: i32) -> bool {
    tiles
        .values()
        .any(|t| t.motif.is_some() && chebyshev(x, y, t.x, t.y) <= radius)
}

/// 現在の領域混合に合わせて、原型モチーフを確率選択する。
fn pick_motif_spec(
    domain_weights: &DomainWeights,
    discovered: &[MotifId],
    rng: &mut Rng32,
) -> MotifSpec {
    let weights: Vec<f64> = DREAM_MOTIFS
        .iter()
        .map(|m| {
            let spec = m.spec();
            let affinity = 0.25 + domain_weights[spec.home_domain.idx()] * 1.9;
            let novelty = if discovered.contains(m) { 1.0 } else { 1.55 };
            affinity * novelty
        })
        .collect();
    let total: f64 = weights.iter().sum();
    let mut u = rng.next_f64() * total;
    for (i, w) in weights.iter().enumerate() {
        u -= w;
        if u <= 0.0 {
            return DREAM_MOTIFS[i].spec();
        }
    }
    DREAM_MOTIFS[DREAM_MOTIFS.len() - 1].spec()
}

fn sample_glyph(domain_weights: &DomainWeights, temperature: f64, rng: &mut Rng32) -> String {
    let models = get_dream_language_models();
    let s = sample_char_sequence(
        &models.words,
        domain_weights,
        temperature,
        rng,
        &SampleOpts {
            seed_prefix: None,
            min_len: 1,
            max_len: 2,
        },
    );
    s.chars()
        .next()
        .map(|c| c.to_string())
        .unwrap_or_else(|| "の".to_string())
}

fn build_fresh_motif(
    spec: &MotifSpec,
    domain_weights: &DomainWeights,
    dominant: DomainId,
    temperature: f64,
    rng: &mut Rng32,
) -> TileMotif {
    let models = get_dream_language_models();
    let keep = if temperature < 0.7 {
        4
    } else if temperature < 1.15 {
        3
    } else {
        2
    };
    let seed_chars: Vec<char> = spec.seed_word.chars().collect();
    let name = if temperature <= 0.55 && dominant == spec.home_domain {
        spec.seed_word.to_string()
    } else {
        let prefix: String = seed_chars.iter().take(keep.min(seed_chars.len())).collect();
        sample_char_sequence(
            &models.words,
            domain_weights,
            clamp_temperature(temperature * 0.95),
            rng,
            &SampleOpts {
                seed_prefix: Some(prefix),
                min_len: 5,
                max_len: 10,
            },
        )
    };
    TileMotif {
        id: spec.id,
        generation: 1,
        name: if name.chars().count() >= 3 {
            name
        } else {
            spec.seed_word.to_string()
        },
        origin_domain: spec.home_domain,
        domain: dominant,
    }
}

/// プレイヤー周囲の未生成タイルを、近い順に自己回帰（2D マルコフ逐次生成）で埋める。
#[allow(clippy::too_many_arguments)]
fn populate_vision_tiles(
    tiles: &mut DreamTiles,
    px: i32,
    py: i32,
    step: i32,
    steps_since_descend: i32,
    domain_weights: &DomainWeights,
    dominant: DomainId,
    bleed_entropy: f64,
    temperature: f64,
    anchors: &[DreamAnchor],
    discovered: &[MotifId],
    rng: &mut Rng32,
) {
    let mut coords: Vec<(i32, i32, i32)> = Vec::new();
    for dy in -VIEW_RADIUS..=VIEW_RADIUS {
        for dx in -VIEW_RADIUS..=VIEW_RADIUS {
            let x = px + dx;
            let y = py + dy;
            if tiles.contains_key(&(x, y)) {
                continue;
            }
            coords.push((x, y, dx.abs() + dy.abs()));
        }
    }
    // プレイヤーに近い既知領域の縁から外側へ向けて逐次サンプリング（原本の sort と同じキー）
    coords.sort_by(|a, b| a.2.cmp(&b.2).then(a.1.cmp(&b.1)).then(a.0.cmp(&b.0)));

    let blend_copy = *domain_weights;
    let rift_already = has_nearby_rift(px, py, tiles, VIEW_RADIUS);
    let mut spawned_rift_this_step = rift_already;

    for (x, y, dist) in coords {
        let north = tiles.get(&(x, y - 1)).map(|t| t.kind);
        let south = tiles.get(&(x, y + 1)).map(|t| t.kind);
        let east = tiles.get(&(x + 1, y)).map(|t| t.kind);
        let west = tiles.get(&(x - 1, y)).map(|t| t.kind);
        let shock = compute_boundary_shock(x, y, dominant, tiles, anchors);

        let kind = if dist <= 1 {
            TileKind::Floor
        } else {
            sample_next_tile(
                domain_weights,
                &NeighborContext {
                    north,
                    south,
                    east,
                    west,
                    boundary_shock: shock,
                    bleed_entropy,
                    steps_since_descend,
                    has_nearby_rift: spawned_rift_this_step || dist <= 2,
                },
                temperature,
                rng,
            )
        };

        if kind == TileKind::Rift {
            spawned_rift_this_step = true;
        }

        let mut motif = None;
        if is_walkable_tile(kind)
            && kind != TileKind::Rift
            && (3..=VIEW_RADIUS - 1).contains(&dist)
            && !has_nearby_motif(x, y, tiles, 4)
        {
            let spawn_chance =
                0.042 + bleed_entropy * 0.03 + shock * 0.08 + (temperature - 0.8) * 0.015;
            if rng.next_f64() < spawn_chance.clamp(0.025, 0.18) {
                let spec = pick_motif_spec(domain_weights, discovered, rng);
                motif = Some(build_fresh_motif(
                    &spec,
                    domain_weights,
                    dominant,
                    temperature,
                    rng,
                ));
            }
        }

        tiles.insert(
            (x, y),
            DreamTile {
                x,
                y,
                kind,
                domain: dominant,
                domain_blend: blend_copy,
                memory: 1.0,
                born_step: step,
                glyph: sample_glyph(domain_weights, temperature, rng),
                bleed_shock: shock,
                motif,
            },
        );
    }
}

/// 忘却処理：記憶窓から外れた非アンカー保護タイルを減衰させ、0 以下になったものを忘却（evict）する。
#[allow(clippy::too_many_arguments)]
fn apply_forgetting(
    tiles: &mut DreamTiles,
    px: i32,
    py: i32,
    facing: DreamDir,
    step: i32,
    depth: i32,
    anchors: &[DreamAnchor],
    domain_weights: &DomainWeights,
    dominant: DomainId,
    bleed_entropy: f64,
    steps_since_descend: i32,
    temperature: f64,
    rng: &mut Rng32,
) -> i32 {
    let window_steps = memory_window_for_depth(depth);
    let (fx, fy) = facing.delta();
    let mut forgotten = 0;
    let mut misremembered = 0;

    let keys: Vec<(i32, i32)> = tiles.keys().copied().collect();
    for key in keys {
        let Some(snapshot) = tiles.get(&key).cloned() else {
            continue;
        };
        let tile = snapshot;
        let dist = chebyshev(px, py, tile.x, tile.y);
        let anchored = is_protected_by_anchor(tile.x, tile.y, anchors).is_some();

        if anchored {
            if let Some(t) = tiles.get_mut(&key) {
                t.memory = 1.0;
            }
            continue;
        }

        let dx = tile.x - px;
        let dy = tile.y - py;
        let behind_dot = dx * fx + dy * fy;

        if dist <= 3 {
            // 薄れかけていた非保護タイルを振り返って見直すと密かに記憶違いを起こす
            if dist >= 2
                && tile.memory < 0.56
                && tile.motif.is_none()
                && tile.kind != TileKind::Rift
                && misremembered < 2
            {
                let shift_prob =
                    (0.16 + (temperature - 0.65) * 0.28 + bleed_entropy * 0.22).clamp(0.08, 0.65);
                if rng.next_f64() < shift_prob {
                    let ctx = NeighborContext {
                        north: tiles.get(&(tile.x, tile.y - 1)).map(|t| t.kind),
                        south: tiles.get(&(tile.x, tile.y + 1)).map(|t| t.kind),
                        east: tiles.get(&(tile.x + 1, tile.y)).map(|t| t.kind),
                        west: tiles.get(&(tile.x - 1, tile.y)).map(|t| t.kind),
                        boundary_shock: 0.0,
                        bleed_entropy,
                        steps_since_descend,
                        has_nearby_rift: true,
                    };
                    let resampled = sample_next_tile(domain_weights, &ctx, temperature, rng);
                    let glyph = sample_glyph(domain_weights, temperature, rng);
                    if let Some(t) = tiles.get_mut(&key) {
                        t.kind = resampled;
                        t.domain = dominant;
                        t.domain_blend = *domain_weights;
                        t.glyph = glyph;
                        t.born_step = step;
                        t.memory = 0.84;
                    }
                    misremembered += 1;
                    continue;
                }
            }
            // 足元の直接視界は鮮明さを取り戻す
            if let Some(t) = tiles.get_mut(&key) {
                t.memory = (t.memory + 0.16).min(1.0);
            }
            continue;
        }

        let age = step - tile.born_step;
        let mut decay = 0.0;
        if dist > VIEW_RADIUS {
            decay =
                0.3 + ((depth - 1) as f64 * 0.035).min(0.24) + (dist - VIEW_RADIUS) as f64 * 0.08;
        } else if dist >= 5 {
            decay = (if age > window_steps { 0.16 } else { 0.06 })
                + if behind_dot < 0 { 0.07 } else { 0.0 };
        } else if behind_dot < 0 && dist >= 4 {
            decay = if age as f64 > window_steps as f64 * 0.7 {
                0.13
            } else {
                0.07
            };
        } else if age as f64 > window_steps as f64 * 1.2 {
            decay = 0.04;
        }

        let mut memory = tile.memory;
        if decay > 0.0 {
            memory = (memory - decay).max(0.0);
            if let Some(t) = tiles.get_mut(&key) {
                t.memory = memory;
            }
        }

        // 視界外かつ記憶ゼロ、または記憶窓を大きく超えた遠方タイルを忘却（evict）
        if (dist > VIEW_RADIUS && memory <= 0.02) || (dist >= 6 && memory <= 0.01) {
            tiles.remove(&key);
            forgotten += 1;
        }
    }
    forgotten
}

/// 反響キューに待機中の変質モチーフを、進行方向の視界内へ再出現させる。
#[allow(clippy::too_many_arguments)]
fn manifest_due_echoes(
    echo_queue: Vec<EchoSeed>,
    tiles: &mut DreamTiles,
    px: i32,
    py: i32,
    facing: DreamDir,
    step: i32,
    domain_weights: &DomainWeights,
    dominant: DomainId,
    temperature: f64,
    rng: &mut Rng32,
) -> (Vec<EchoSeed>, Option<String>) {
    let mut remaining: Vec<EchoSeed> = Vec::new();
    let mut manifested_name: Option<String> = None;
    let models = get_dream_language_models();
    let (fx, fy) = facing.delta();

    for echo in echo_queue {
        if echo.due_step > step || manifested_name.is_some() {
            remaining.push(echo);
            continue;
        }
        // 進行方向前方（距離 3..6）の通行可能＆モチーフ無しタイルを優先探索
        let mut candidates: Vec<((i32, i32), f64)> = Vec::new();
        for tile in tiles.values() {
            if !is_walkable_tile(tile.kind) || tile.kind == TileKind::Rift || tile.motif.is_some() {
                continue;
            }
            let dx = tile.x - px;
            let dy = tile.y - py;
            let dist = chebyshev(px, py, tile.x, tile.y);
            if !(3..=VIEW_RADIUS - 1).contains(&dist) {
                continue;
            }
            let dot = dx * fx + dy * fy;
            let score = dot as f64 * 1.4 - (dist as f64 - 4.5).abs()
                + tile.bleed_shock * 2.0
                + rng.next_f64() * 0.6;
            candidates.push(((tile.x, tile.y), score));
        }
        if candidates.is_empty() {
            remaining.push(echo);
            continue;
        }
        candidates.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
        let target_key = candidates[0].0;
        let mutated = mutate_dream_name(
            models,
            domain_weights,
            &echo.prev_name,
            echo.generation,
            temperature,
            rng,
        );
        if let Some(target) = tiles.get_mut(&target_key) {
            target.motif = Some(TileMotif {
                id: echo.motif_id,
                generation: echo.generation,
                name: mutated.clone(),
                origin_domain: echo.prev_domain,
                domain: dominant,
            });
            target.memory = 1.0;
        }
        manifested_name = Some(mutated);
    }

    (remaining, manifested_name)
}

/// 歩行 1 ステップ分の RNN 外部入力ベクトルを構築する。
fn build_walk_input(
    dir: DreamDir,
    tile: &DreamTile,
    bleed_entropy: f64,
    rng: &mut Rng32,
) -> [f64; 8] {
    let mut vec = [0.0; 8];
    vec[tile.domain.idx()] += 0.22;

    let (dx, dy) = dir.delta();
    for (i, v) in vec.iter_mut().take(6).enumerate() {
        let phase = (i as f64 * 1.05 + dx as f64 * 0.7 + dy as f64 * 1.1) * 1.3;
        *v += phase.sin() * 0.14 + (rng.next_f64() - 0.48) * 0.36;
    }
    if tile.kind == TileKind::Rail {
        vec[0] += 0.28; // station
        vec[5] += 0.16; // meadow
    } else if tile.kind == TileKind::Lamp {
        vec[6] += 0.28;
        vec[3] += 0.16;
    } else if tile.bleed_shock > 0.2 {
        vec[7] += 0.22 * tile.bleed_shock;
    }
    vec[6] += (rng.next_f64() - 0.5) * 0.24;
    vec[7] += (rng.next_f64() - 0.5) * 0.24 + bleed_entropy * 0.08;
    vec
}

/// モチーフ採集の共通処理（歩行で踏んだとき・記憶パルスで共鳴したとき両方）。
/// state.tiles 内の (tx, ty) のモチーフを消費する。モチーフが無ければ state をそのまま返す。
fn collect_motif_on_tile(
    mut state: DreamState,
    tx: i32,
    ty: i32,
    rng: &mut Rng32,
    next_tick: i32,
) -> DreamState {
    let motif = {
        let Some(tile) = state.tiles.get_mut(&(tx, ty)) else {
            return state;
        };
        let Some(m) = tile.motif.take() else {
            return state;
        };
        tile.memory = 1.0;
        m
    };
    let spec = motif.id.spec();
    let models = get_dream_language_models();

    // モチーフ固有ベクトル＋元領域と現領域の混交を RNN 隠れ状態へ強く注入
    let mut impulse = spec.impulse;
    let cur_idx = state.dominant_domain.idx();
    let orig_idx = motif.origin_domain.idx();
    impulse[cur_idx] += 0.25;
    if orig_idx != cur_idx {
        impulse[orig_idx] += 0.35;
    }

    let next_rnn = step_rnn(&state.rnn, &impulse, state.depth, state.temperature);
    let next_weights = domain_probs_from_rnn(&next_rnn, state.temperature);
    let next_dom = dominant_domain_of(&next_weights);
    let next_entropy = normalized_entropy(&next_weights);

    let is_reunion = motif.generation >= 2;
    let next_echo_chain = if is_reunion {
        state.echo_chain + 1
    } else {
        state.echo_chain
    };
    let next_max_gen = state.max_generation.max(motif.generation);
    if !state.discovered_motifs.contains(&motif.id) {
        state.discovered_motifs.push(motif.id);
    }

    let fragment = generate_dream_fragment(models, &next_weights, state.temperature, rng);
    let entry = ArchiveEntry {
        motif_id: motif.id,
        archetype_label: spec.archetype_label.to_string(),
        generation: motif.generation,
        name: motif.name.clone(),
        domain: motif.domain,
        origin_domain: motif.origin_domain,
        depth: state.depth,
        step: state.step,
        fragment,
    };
    let mut next_archive = vec![entry];
    next_archive.extend(state.archive.iter().cloned());
    next_archive.truncate(MAX_ARCHIVE_ENTRIES);

    // 変質反復キューへ次の世代を積む（最大件数を超えたら古い残響から忘却）
    let next_seed = EchoSeed {
        motif_id: motif.id,
        generation: motif.generation + 1,
        prev_name: motif.name.clone(),
        prev_domain: next_dom,
        due_step: state.step + 6 + (rng.next_f64() * 6.0).floor() as i32,
    };
    let mut next_echo_queue = state.echo_queue.clone();
    next_echo_queue.push(next_seed);
    if next_echo_queue.len() > MAX_ECHO_QUEUE {
        let cut = next_echo_queue.len() - MAX_ECHO_QUEUE;
        next_echo_queue.drain(..cut);
    }

    let next_place_name = if is_reunion {
        mutate_dream_name(
            models,
            &next_weights,
            &state.place_name.clone(),
            motif.generation,
            state.temperature,
            rng,
        )
    } else {
        state.place_name.clone()
    };

    let sub = if is_reunion {
        format!(
            "{} · 第{}変質「{}」（再会 {}）",
            spec.archetype_label, motif.generation, motif.name, next_echo_chain
        )
    } else {
        format!("{}「{}」を記憶に刻んだ", spec.archetype_label, motif.name)
    };

    state.rng_tick = next_tick;
    state.rnn = next_rnn;
    state.domain_weights = next_weights;
    state.dominant_domain = next_dom;
    state.bleed_entropy = next_entropy;
    state.place_name = next_place_name;
    state.echo_queue = next_echo_queue;
    state.echo_chain = next_echo_chain;
    state.max_generation = next_max_gen;
    state.archive = next_archive;
    state.whisper = Some(DreamWhisper {
        text: state.archive[0].fragment.clone(),
        sub: Some(sub),
        step: state.step,
    });
    state.last_event = DreamEvent {
        kind: if is_reunion {
            DreamEventKind::Reunion
        } else {
            DreamEventKind::Collect
        },
        step: state.step,
        x: tx,
        y: ty,
        detail: Some(motif.name.clone()),
        generation: Some(motif.generation),
    };
    state
}

/// 初期の夢世界を生成する。初回から視界内に 2 つのモチーフを置く。
pub fn create_dream_game(seed: i32) -> DreamState {
    let safe_seed = if seed == 0 { 1 } else { seed };
    let mut rng = create_rng(safe_seed);
    let start_domain_idx = (rng.next_f64() * DOMAIN_IDS.len() as f64).floor() as i32;
    let rnn = create_rnn_state(start_domain_idx, Some(&mut rng));
    let temperature = 0.92;
    let domain_weights = domain_probs_from_rnn(&rnn, temperature);
    let dominant_domain = dominant_domain_of(&domain_weights);
    let bleed_entropy = normalized_entropy(&domain_weights);
    let models = get_dream_language_models();
    let place_name =
        generate_dream_place_name(models, &domain_weights, temperature, &mut rng, None);
    let mut tiles = DreamTiles::new();

    // 開始地点 (0, 0) は必ず通行可能な床
    tiles.insert(
        (0, 0),
        DreamTile {
            x: 0,
            y: 0,
            kind: TileKind::Floor,
            domain: dominant_domain,
            domain_blend: domain_weights,
            memory: 1.0,
            born_step: 0,
            glyph: sample_glyph(&domain_weights, temperature, &mut rng),
            bleed_shock: 0.0,
            motif: None,
        },
    );

    populate_vision_tiles(
        &mut tiles,
        0,
        0,
        0,
        0,
        &domain_weights,
        dominant_domain,
        bleed_entropy,
        temperature,
        &[],
        &[],
        &mut rng,
    );

    // 最初の視界内に少なくとも 1〜2 個のモチーフを保証配置（初動の導線）
    let mut motif_count = tiles.values().filter(|t| t.motif.is_some()).count();
    let mut ring_candidates: Vec<(i32, i32)> = tiles
        .values()
        .filter(|t| {
            is_walkable_tile(t.kind)
                && t.kind != TileKind::Rift
                && t.motif.is_none()
                && (2..=4).contains(&chebyshev(0, 0, t.x, t.y))
        })
        .map(|t| (t.x, t.y))
        .collect();
    while motif_count < 2 && !ring_candidates.is_empty() {
        let pick_idx = (rng.next_f64() * ring_candidates.len() as f64).floor() as usize;
        let chosen = ring_candidates.remove(pick_idx);
        if has_nearby_motif(chosen.0, chosen.1, &tiles, 2) {
            continue;
        }
        let spec = pick_motif_spec(&domain_weights, &[], &mut rng);
        let motif = build_fresh_motif(
            &spec,
            &domain_weights,
            dominant_domain,
            temperature,
            &mut rng,
        );
        if let Some(t) = tiles.get_mut(&chosen) {
            t.motif = Some(motif);
        }
        motif_count += 1;
    }

    let opening_line = generate_dream_fragment(models, &domain_weights, temperature, &mut rng);

    DreamState {
        seed: safe_seed,
        rng_tick: 1,
        step: 0,
        depth: 1,
        steps_since_descend: 0,
        player: PlayerPos {
            x: 0,
            y: 0,
            facing: DreamDir::Right,
        },
        temperature,
        rnn,
        domain_weights,
        dominant_domain,
        bleed_entropy,
        place_name: place_name.clone(),
        tiles,
        anchors: Vec::new(),
        next_anchor_id: 1,
        stalkers: Vec::new(),
        next_stalker_id: 1,
        dread: 0.0,
        consumed_count: 0,
        echo_queue: Vec::new(),
        echo_chain: 0,
        max_generation: 0,
        forgotten_count: 0,
        archive: Vec::new(),
        discovered_motifs: Vec::new(),
        whisper: Some(DreamWhisper {
            text: opening_line,
            sub: Some(format!(
                "第1層「{}」— {}",
                place_name,
                domain_palette(dominant_domain).label
            )),
            step: 0,
        }),
        last_event: DreamEvent {
            kind: DreamEventKind::Init,
            step: 0,
            x: 0,
            y: 0,
            detail: Some(place_name),
            generation: None,
        },
    }
}

/// 境界の裂け目（rift）から 1 つ深い夢層へ潜行する。
pub fn descend_dream(mut state: DreamState) -> DreamState {
    let (mut rng, next_tick) = next_step_rng(state.seed, state.rng_tick);
    let next_depth = state.depth + 1;
    let models = get_dream_language_models();

    // 潜行ショックを隠れ状態へ注入
    let mut shock = [0.0; 8];
    for (i, v) in shock.iter_mut().enumerate() {
        *v = if i < 6 {
            (rng.next_f64() - 0.42) * 0.95
        } else {
            (rng.next_f64() - 0.5) * 0.5
        };
    }
    let next_rnn = step_rnn(&state.rnn, &shock, next_depth, state.temperature);
    let next_weights = domain_probs_from_rnn(&next_rnn, state.temperature);
    let next_dom = dominant_domain_of(&next_weights);
    let next_entropy = normalized_entropy(&next_weights);

    // 前の層のタイルはすべて背後に忘却される
    let forgotten_here = state.tiles.len() as i32;
    let mut tiles = DreamTiles::new();
    tiles.insert(
        (0, 0),
        DreamTile {
            x: 0,
            y: 0,
            kind: TileKind::Floor,
            domain: next_dom,
            domain_blend: next_weights,
            memory: 1.0,
            born_step: state.step,
            glyph: sample_glyph(&next_weights, state.temperature, &mut rng),
            bleed_shock: 0.0,
            motif: None,
        },
    );

    let discovered = state.discovered_motifs.clone();
    populate_vision_tiles(
        &mut tiles,
        0,
        0,
        state.step,
        0,
        &next_weights,
        next_dom,
        next_entropy,
        state.temperature,
        &[],
        &discovered,
        &mut rng,
    );

    // 前の層から引き継いだエコーキューは新しい層でも早めに出会えるよう調整
    let step_now = state.step;
    let adjusted_echoes: Vec<EchoSeed> = state
        .echo_queue
        .iter()
        .enumerate()
        .map(|(idx, e)| {
            let mut e = e.clone();
            e.due_step = e.due_step.min(step_now + 3 + idx as i32 * 3);
            e
        })
        .collect();

    let next_place_name = mutate_dream_name(
        models,
        &next_weights,
        &state.place_name.clone(),
        next_depth,
        state.temperature,
        &mut rng,
    );
    let line = generate_dream_fragment(models, &next_weights, state.temperature, &mut rng);
    let base_dread = compute_dread(0, 0, next_depth, &[], &[]);

    state.rng_tick = next_tick;
    state.depth = next_depth;
    state.steps_since_descend = 0;
    state.player = PlayerPos {
        x: 0,
        y: 0,
        facing: state.player.facing,
    };
    state.rnn = next_rnn;
    state.domain_weights = next_weights;
    state.dominant_domain = next_dom;
    state.bleed_entropy = next_entropy;
    state.place_name = next_place_name.clone();
    state.tiles = tiles;
    state.anchors = Vec::new();
    state.stalkers = Vec::new();
    state.dread = base_dread;
    state.echo_queue = adjusted_echoes;
    state.forgotten_count += forgotten_here;
    state.whisper = Some(DreamWhisper {
        text: line,
        sub: Some(format!(
            "第{next_depth}層「{next_place_name}」へ潜行（忘却がさらに速まる）"
        )),
        step: state.step,
    });
    state.last_event = DreamEvent {
        kind: DreamEventKind::Descend,
        step: state.step,
        x: 0,
        y: 0,
        detail: Some(next_place_name),
        generation: None,
    };
    state
}

/// 残響の影に呑み込まれたときの処理。終了せず、一段深い層へ引きずり込まれる。
fn consume_by_stalker(state: DreamState, stalker: &DreamStalker) -> DreamState {
    let consumed_before = state.consumed_count;
    let mut dropped = descend_dream(state);
    let (mut rng, next_tick) = next_step_rng(dropped.seed, dropped.rng_tick);
    let models = get_dream_language_models();
    let eerie_line = mutate_dream_name(
        models,
        &dropped.domain_weights,
        &stalker.name,
        stalker.generation + 1,
        1.65,
        &mut rng,
    );
    let frag = generate_dream_fragment(models, &dropped.domain_weights, 1.58, &mut rng);
    let depth = dropped.depth;
    dropped.rng_tick = next_tick;
    dropped.temperature = clamp_temperature(dropped.temperature.max(1.38));
    dropped.dread = dropped.dread.max(0.72);
    dropped.consumed_count = consumed_before + 1;
    dropped.whisper = Some(DreamWhisper {
        text: format!("{eerie_line} …… {frag}"),
        sub: Some(format!("影に呑まれ第{depth}層へ落ちた")),
        step: dropped.step,
    });
    dropped.last_event = DreamEvent {
        kind: DreamEventKind::Consumed,
        step: dropped.step,
        x: 0,
        y: 0,
        detail: Some(stalker.name.clone()),
        generation: Some(stalker.generation),
    };
    dropped
}

/// 1 歩移動する。移動 → RNN 更新 → 視界の逐次マルコフ生成 → 変質反復出現 → 忘却。
pub fn move_dream(mut state: DreamState, dir: DreamDir) -> DreamState {
    let (dx, dy) = dir.delta();
    let nx = state.player.x + dx;
    let ny = state.player.y + dy;
    let target_kind = state.tiles.get(&(nx, ny)).map(|t| t.kind);

    if target_kind.map(|k| !is_walkable_tile(k)).unwrap_or(true) {
        // 壁・水・書架などにぶつかった場合も向きだけ変える
        state.player.facing = dir;
        state.last_event = DreamEvent::simple(DreamEventKind::Blocked, state.step, nx, ny);
        return state;
    }

    let (mut rng, next_tick) = next_step_rng(state.seed, state.rng_tick);
    let next_step = state.step + 1;
    let next_since_descend = state.steps_since_descend + 1;

    let stepped_tile = state.tiles.get(&(nx, ny)).expect("target exists").clone();

    // 1. 小型 LSTM 隠れ状態を 1 ステップ更新
    let walk_input = build_walk_input(dir, &stepped_tile, state.bleed_entropy, &mut rng);
    let next_rnn = step_rnn(&state.rnn, &walk_input, state.depth, state.temperature);
    let next_weights = domain_probs_from_rnn(&next_rnn, state.temperature);
    let next_dom = dominant_domain_of(&next_weights);
    let next_entropy = normalized_entropy(&next_weights);

    // 2. 進行方向の新規視界を 2D 条件付きマルコフ場で逐次生成
    let anchors = state.anchors.clone();
    let discovered = state.discovered_motifs.clone();
    populate_vision_tiles(
        &mut state.tiles,
        nx,
        ny,
        next_step,
        next_since_descend,
        &next_weights,
        next_dom,
        next_entropy,
        state.temperature,
        &anchors,
        &discovered,
        &mut rng,
    );

    // 3. 記憶窓から外れた背後タイルを忘却（evict）＋薄れた記憶の密かな書き換わり
    let forgotten_now = apply_forgetting(
        &mut state.tiles,
        nx,
        ny,
        dir,
        next_step,
        state.depth,
        &anchors,
        &next_weights,
        next_dom,
        next_entropy,
        next_since_descend,
        state.temperature,
        &mut rng,
    );

    // 4. 反響キューの満期モチーフを変質させて進行方向に出現させる
    let (next_echo_queue, manifested_name) = manifest_due_echoes(
        std::mem::take(&mut state.echo_queue),
        &mut state.tiles,
        nx,
        ny,
        dir,
        next_step,
        &next_weights,
        next_dom,
        state.temperature,
        &mut rng,
    );

    // 5. 領域が変わったり一定歩数進んだら、現在地名を文字 n-gram で変質させる
    let models = get_dream_language_models();
    let mut next_place_name = state.place_name.clone();
    let mut next_whisper = state.whisper.clone();
    let domain_shifted = next_dom != state.dominant_domain;
    if domain_shifted || next_step % 14 == 0 {
        next_place_name = mutate_dream_name(
            models,
            &next_weights,
            &state.place_name.clone(),
            if domain_shifted { 2 } else { 1 },
            state.temperature,
            &mut rng,
        );
        if domain_shifted {
            next_whisper = Some(DreamWhisper {
                text: generate_dream_fragment(models, &next_weights, state.temperature, &mut rng),
                sub: Some(format!(
                    "景色が「{}」へ滲む — {}",
                    domain_palette(next_dom).label,
                    next_place_name
                )),
                step: next_step,
            });
        }
    } else if let Some(name) = &manifested_name {
        next_whisper = Some(DreamWhisper {
            text: format!("どこかで見覚えのある気配 — 「{name}」"),
            sub: Some("変質した記憶が近くに現れた".to_string()),
            step: next_step,
        });
    }

    // 6. 残響の影（Stalker）の背後接近・視線凍結・接触判定
    let archive_snapshot = state.archive.clone();
    let stalk_res = advance_stalkers(
        &state.stalkers,
        state.next_stalker_id,
        &state.tiles,
        &anchors,
        nx,
        ny,
        VisionFacing::Dir(dir),
        state.depth,
        next_step,
        &next_weights,
        next_dom,
        state.temperature,
        &archive_snapshot,
        AdvanceMode::Move,
        &mut rng,
    );
    let next_dread = compute_dread(nx, ny, state.depth, &stalk_res.stalkers, &anchors);

    state.rng_tick = next_tick;
    state.step = next_step;
    state.steps_since_descend = next_since_descend;
    state.player = PlayerPos {
        x: nx,
        y: ny,
        facing: dir,
    };
    state.rnn = next_rnn;
    state.domain_weights = next_weights;
    state.dominant_domain = next_dom;
    state.bleed_entropy = next_entropy;
    state.place_name = next_place_name;
    state.stalkers = stalk_res.stalkers;
    state.next_stalker_id = stalk_res.next_stalker_id;
    state.dread = next_dread;
    state.echo_queue = next_echo_queue;
    state.forgotten_count += forgotten_now;
    state.whisper = next_whisper;
    state.last_event = DreamEvent::simple(DreamEventKind::Move, next_step, nx, ny);

    // 7. 残響の影に呑まれた場合：一段深い悪夢層へ引きずり込まれる
    if let Some(consumed) = &stalk_res.consumed_by {
        return consume_by_stalker(state, consumed);
    }

    // 8. 踏んだマスが境界の裂け目（rift）ならそのまま深層へ潜行
    if stepped_tile.kind == TileKind::Rift {
        return descend_dream(state);
    }

    // 9. 踏んだマスにモチーフがあれば共鳴採集
    let has_motif = state
        .tiles
        .get(&(nx, ny))
        .map(|t| t.motif.is_some())
        .unwrap_or(false);
    if has_motif {
        return collect_motif_on_tile(state, nx, ny, &mut rng, next_tick);
    }

    state
}

/// 記憶パルス（Space / Enter / 足元タップ）。
pub fn pulse_dream(mut state: DreamState) -> DreamState {
    let (mut rng, next_tick) = next_step_rng(state.seed, state.rng_tick);
    let (px, py) = (state.player.x, state.player.y);

    // 1. 周囲 1 マスのモチーフに共鳴
    for dy in -1..=1 {
        for dx in -1..=1 {
            let has = state
                .tiles
                .get(&(px + dx, py + dy))
                .map(|t| t.motif.is_some())
                .unwrap_or(false);
            if has {
                return collect_motif_on_tile(state, px + dx, py + dy, &mut rng, next_tick);
            }
        }
    }

    // 2. 周囲 1 マスの境界裂け目（rift）へ潜行
    for dy in -1..=1 {
        for dx in -1..=1 {
            let is_rift = state
                .tiles
                .get(&(px + dx, py + dy))
                .map(|t| t.kind == TileKind::Rift)
                .unwrap_or(false);
            if is_rift {
                state.rng_tick = next_tick;
                return descend_dream(state);
            }
        }
    }

    // 3. 周囲の壁・障害物を局所再サンプルして道を拓く
    let mut reshaped = 0;
    const CARDINAL_DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
    let mut blocked_cardinals: Vec<(i32, i32)> = Vec::new();
    for (dx, dy) in CARDINAL_DIRS {
        if let Some(t) = state.tiles.get(&(px + dx, py + dy)) {
            if !is_walkable_tile(t.kind) {
                blocked_cardinals.push((t.x, t.y));
            }
        }
    }

    let weights = state.domain_weights;
    let entropy = state.bleed_entropy;
    let since = state.steps_since_descend;
    let anchors_snapshot = state.anchors.clone();
    let mut resample_targets: Vec<(i32, i32)> = Vec::new();
    for dy in -2..=2 {
        for dx in -2..=2 {
            if dx == 0 && dy == 0 {
                continue;
            }
            if let Some(t) = state.tiles.get(&(px + dx, py + dy)) {
                if is_walkable_tile(t.kind) {
                    continue;
                }
                if is_protected_by_anchor(t.x, t.y, &anchors_snapshot).is_some() {
                    continue;
                }
                resample_targets.push((t.x, t.y));
            }
        }
    }
    for (tx, ty) in resample_targets {
        let ctx = NeighborContext {
            north: state.tiles.get(&(tx, ty - 1)).map(|t| t.kind),
            south: state.tiles.get(&(tx, ty + 1)).map(|t| t.kind),
            east: state.tiles.get(&(tx + 1, ty)).map(|t| t.kind),
            west: state.tiles.get(&(tx - 1, ty)).map(|t| t.kind),
            boundary_shock: 0.0,
            bleed_entropy: entropy,
            steps_since_descend: since,
            has_nearby_rift: true,
        };
        let resampled = sample_next_tile(&weights, &ctx, 0.52, &mut rng);
        if let Some(t) = state.tiles.get_mut(&(tx, ty)) {
            if resampled != t.kind {
                t.kind = resampled;
                t.domain = state.dominant_domain;
                t.domain_blend = weights;
                t.memory = 1.0;
                reshaped += 1;
            }
        }
    }

    // 4近傍が 3 方向以上塞がっていたら、そのうち 1 方向は確実に床へ開く（詰みゼロ保証）
    if blocked_cardinals.len() >= 3 {
        let idx = (rng.next_f64() * blocked_cardinals.len() as f64).floor() as usize;
        let key = blocked_cardinals[idx];
        if let Some(t) = state.tiles.get_mut(&key) {
            t.kind = TileKind::Floor;
            t.memory = 1.0;
        }
        reshaped += 1;
    }

    // 周囲の視界内にモチーフが 1 つも無ければ、距離 3..5 の床に 1 つ滲み出させる
    let any_visible_motif = state
        .tiles
        .values()
        .any(|t| t.motif.is_some() && chebyshev(px, py, t.x, t.y) <= VIEW_RADIUS);
    let mut called_motif_name: Option<String> = None;
    if !any_visible_motif {
        let candidates: Vec<(i32, i32)> = state
            .tiles
            .values()
            .filter(|t| {
                is_walkable_tile(t.kind)
                    && t.kind != TileKind::Rift
                    && t.motif.is_none()
                    && (3..=5).contains(&chebyshev(px, py, t.x, t.y))
            })
            .map(|t| (t.x, t.y))
            .collect();
        if !candidates.is_empty() {
            let target = candidates[(rng.next_f64() * candidates.len() as f64).floor() as usize];
            let spec = pick_motif_spec(
                &state.domain_weights,
                &state.discovered_motifs.clone(),
                &mut rng,
            );
            let motif = build_fresh_motif(
                &spec,
                &state.domain_weights,
                state.dominant_domain,
                state.temperature,
                &mut rng,
            );
            called_motif_name = Some(motif.name.clone());
            if let Some(t) = state.tiles.get_mut(&target) {
                t.motif = Some(motif);
            }
        }
    }

    // 周囲 4 マス以内の残響の影を波紋で 2 マス押し返す
    let mut next_stalkers = state.stalkers.clone();
    for st in next_stalkers.iter_mut() {
        let dist = chebyshev(px, py, st.x, st.y);
        if dist > 4 {
            continue;
        }
        let dxs = (st.x - px).signum();
        let dx = if dxs != 0 {
            dxs
        } else if rng.next_f64() < 0.5 {
            1
        } else {
            -1
        };
        let dy = (st.y - py).signum();
        st.x += dx * 2;
        st.y += dy * 2;
        st.stare_ticks = 0;
    }
    let next_dread = compute_dread(px, py, state.depth, &next_stalkers, &state.anchors);

    let models = get_dream_language_models();
    let fragment = if let Some(name) = &called_motif_name {
        format!("遠くで「{name}」の輪郭が結ばれた")
    } else if reshaped > 0 {
        "記憶の波紋が周囲の輪郭を編み直した".to_string()
    } else {
        generate_dream_fragment(models, &state.domain_weights, state.temperature, &mut rng)
    };

    state.rng_tick = next_tick;
    state.stalkers = next_stalkers;
    state.dread = next_dread;
    state.whisper = Some(DreamWhisper {
        text: fragment,
        sub: Some(if reshaped > 0 {
            format!("周囲の地形 {reshaped} マスを再想起")
        } else {
            "波紋が静かに広がった".to_string()
        }),
        step: state.step,
    });
    state.last_event = DreamEvent {
        kind: DreamEventKind::Pulse,
        step: state.step,
        x: px,
        y: py,
        detail: called_motif_name,
        generation: None,
    };
    state
}

/// 記憶のしおり（Anchor）を足元に打つ／外す。最大 3 枠 FIFO。
pub fn toggle_anchor(mut state: DreamState) -> DreamState {
    let (px, py) = (state.player.x, state.player.y);

    // すでに足元（距離 1 以内）にしおりがあれば外す
    let existing_idx = state
        .anchors
        .iter()
        .position(|a| chebyshev(a.x, a.y, px, py) <= 1);
    if let Some(idx) = existing_idx {
        let removed = state.anchors.remove(idx);
        let next_dread = compute_dread(px, py, state.depth, &state.stalkers, &state.anchors);
        state.dread = next_dread;
        state.whisper = Some(DreamWhisper {
            text: format!("「{}」のしおりを外した", removed.label),
            sub: Some("この場所はふたたび忘却へ溶けていく".to_string()),
            step: state.step,
        });
        state.last_event = DreamEvent {
            kind: DreamEventKind::AnchorRemove,
            step: state.step,
            x: removed.x,
            y: removed.y,
            detail: Some(removed.label.clone()),
            generation: None,
        };
        return state;
    }

    let new_anchor = DreamAnchor {
        id: state.next_anchor_id,
        x: px,
        y: py,
        domain: state.dominant_domain,
        label: state.place_name.clone(),
        placed_step: state.step,
    };

    let mut evicted: Option<DreamAnchor> = None;
    state.anchors.push(new_anchor.clone());
    if state.anchors.len() > MAX_ANCHORS {
        evicted = Some(state.anchors.remove(0));
    }
    let next_anchors = state.anchors.clone();

    // 新しいアンカー保護域の記憶を 1.0 に固定する
    for tile in state.tiles.values_mut() {
        if chebyshev(tile.x, tile.y, px, py) <= ANCHOR_RADIUS {
            tile.memory = 1.0;
        }
    }
    // 結界内に入りかけていた影を外縁へ押し出す
    let mut pushed_stalkers = state.stalkers.clone();
    for st in pushed_stalkers.iter_mut() {
        if chebyshev(st.x, st.y, px, py) > ANCHOR_RADIUS {
            continue;
        }
        let dxs = (st.x - px).signum();
        let dx = if dxs != 0 { dxs } else { 1 };
        let dy = (st.y - py).signum();
        st.x = px + dx * (ANCHOR_RADIUS + 1);
        st.y = py + dy * (ANCHOR_RADIUS + 1);
    }

    // FIFO で押し出された最古のしおりが遠くにあれば即座に忘却を開始
    let mut forgotten_now = 0;
    if let Some(ev) = &evicted {
        let doomed: Vec<(i32, i32)> = state
            .tiles
            .keys()
            .copied()
            .filter(|(tx, ty)| {
                chebyshev(*tx, *ty, ev.x, ev.y) <= ANCHOR_RADIUS
                    && chebyshev(*tx, *ty, px, py) > VIEW_RADIUS
                    && is_protected_by_anchor(*tx, *ty, &next_anchors).is_none()
            })
            .collect();
        for key in doomed {
            state.tiles.remove(&key);
            forgotten_now += 1;
        }
    }

    let dread = compute_dread(px, py, state.depth, &pushed_stalkers, &next_anchors);
    state.stalkers = pushed_stalkers;
    state.dread = dread;
    state.next_anchor_id += 1;
    state.forgotten_count += forgotten_now;
    state.whisper = Some(if let Some(ev) = &evicted {
        DreamWhisper {
            text: format!(
                "「{}」を留め、「{}」の記憶が押し出された",
                new_anchor.label, ev.label
            ),
            sub: Some(format!(
                "記憶のしおり {}/{MAX_ANCHORS}（最古のしおりを忘却）",
                next_anchors.len()
            )),
            step: state.step,
        }
    } else {
        DreamWhisper {
            text: format!("「{}」にしおりを挟んだ", new_anchor.label),
            sub: Some(format!(
                "記憶のしおり {}/{MAX_ANCHORS}（周囲5×5は忘却されない）",
                next_anchors.len()
            )),
            step: state.step,
        }
    });
    state.last_event = DreamEvent {
        kind: if evicted.is_some() {
            DreamEventKind::AnchorEvict
        } else {
            DreamEventKind::Anchor
        },
        step: state.step,
        x: px,
        y: py,
        detail: Some(new_anchor.label.clone()),
        generation: None,
    };
    state
}

/// サンプリング温度 T を変更し、現在隠れ状態からの領域確率分布を再計算する。
pub fn set_dream_temperature(mut state: DreamState, temperature: f64) -> DreamState {
    let next_temp = (clamp_temperature(temperature) * 100.0).round() / 100.0;
    let next_weights = domain_probs_from_rnn(&state.rnn, next_temp);
    let next_dom = dominant_domain_of(&next_weights);
    let next_entropy = normalized_entropy(&next_weights);
    state.temperature = next_temp;
    state.domain_weights = next_weights;
    state.dominant_domain = next_dom;
    state.bleed_entropy = next_entropy;
    let (px, py, step) = (state.player.x, state.player.y, state.step);
    state.last_event = DreamEvent::simple(DreamEventKind::Temp, step, px, py);
    state
}

/// 深度・LSTM 経過ステップ・恐怖度 dread から環境温度 T を算出する。
pub fn ambient_temperature_for(depth: i32, rnn_steps: i64, dread: f64) -> f64 {
    let base = 0.82 + ((depth - 1).max(0) as f64 * 0.08).min(0.42);
    let wave = (rnn_steps as f64 * 0.16).sin() * 0.22 + (rnn_steps as f64 * 0.07).cos() * 0.07;
    let fear_boost = dread.clamp(0.0, 1.0) * 0.62;
    (clamp_temperature(base + wave + fear_boost) * 100.0).round() / 100.0
}

/// リアルタイム自律夢遊ティック（プレイヤーの歩数やアンカー保護域は変えない）。
pub fn drift_dream_tick(mut state: DreamState, look_angle: Option<f64>) -> DreamState {
    let (mut rng, next_tick) = next_step_rng(state.seed, state.rng_tick);
    let (px, py) = (state.player.x, state.player.y);
    let temp = state.temperature;

    // 1. 隠れ状態へ微かな自律ゆらぎ入力を与える
    let wave_scale = 0.14 + (temp - 0.5).max(0.0) * 0.22;
    let phase = state.rnn.steps as f64 * 0.37;
    let mut drift_input = [0.0; 8];
    for (i, v) in drift_input.iter_mut().take(6).enumerate() {
        let gentle_wave = (phase + i as f64 * 1.15).sin() * 0.45 + (rng.next_f64() - 0.48) * 0.9;
        *v = gentle_wave * wave_scale;
    }
    drift_input[6] = (rng.next_f64() - 0.5) * wave_scale * 0.8;
    drift_input[7] = (state.bleed_entropy - 0.5) * 0.25 + (rng.next_f64() - 0.5) * wave_scale;

    let next_rnn = step_rnn(&state.rnn, &drift_input, state.depth, temp);
    let next_weights = domain_probs_from_rnn(&next_rnn, temp);
    let next_dom = dominant_domain_of(&next_weights);
    let next_entropy = normalized_entropy(&next_weights);

    // 2. 視界内の非アンカー周辺タイルを 1〜3 マス確率再サンプルする
    let anchors_snapshot = state.anchors.clone();
    let mut candidates: Vec<(i32, i32)> = Vec::new();
    let mut motif_candidates: Vec<(i32, i32)> = Vec::new();
    for tile in state.tiles.values() {
        let dist = chebyshev(px, py, tile.x, tile.y);
        if !(2..=VIEW_RADIUS).contains(&dist) {
            continue;
        }
        if is_protected_by_anchor(tile.x, tile.y, &anchors_snapshot).is_some() {
            continue;
        }
        if tile.motif.is_some() {
            motif_candidates.push((tile.x, tile.y));
            continue;
        }
        if tile.kind == TileKind::Rift {
            continue;
        }
        candidates.push((tile.x, tile.y));
    }

    let morph_budget = if temp >= 1.3 {
        3
    } else if temp >= 0.78 {
        2
    } else {
        1
    };
    let has_rift = has_nearby_rift(px, py, &state.tiles, VIEW_RADIUS);

    for _ in 0..morph_budget {
        if candidates.is_empty() {
            break;
        }
        let idx = (rng.next_f64() * candidates.len() as f64).floor() as usize;
        let (tx, ty) = candidates.remove(idx);
        let shock = compute_boundary_shock(tx, ty, next_dom, &state.tiles, &anchors_snapshot);
        let ctx = NeighborContext {
            north: state.tiles.get(&(tx, ty - 1)).map(|t| t.kind),
            south: state.tiles.get(&(tx, ty + 1)).map(|t| t.kind),
            east: state.tiles.get(&(tx + 1, ty)).map(|t| t.kind),
            west: state.tiles.get(&(tx - 1, ty)).map(|t| t.kind),
            boundary_shock: shock,
            bleed_entropy: next_entropy,
            steps_since_descend: state.steps_since_descend,
            has_nearby_rift: has_rift || chebyshev(px, py, tx, ty) <= 2,
        };
        let resampled = sample_next_tile(&next_weights, &ctx, temp, &mut rng);
        let glyph = sample_glyph(&next_weights, temp, &mut rng);
        if let Some(target) = state.tiles.get_mut(&(tx, ty)) {
            target.kind = resampled;
            target.domain = next_dom;
            target.domain_blend = next_weights;
            target.glyph = glyph;
            target.bleed_shock = shock;
            target.memory = target.memory.clamp(0.55, 1.0);
        }
    }

    // 3. 高温時または領域変遷時、未採集モチーフ名や地名が揺らぐ
    let models = get_dream_language_models();
    if !motif_candidates.is_empty() && rng.next_f64() < ((temp - 0.72) * 0.28).max(0.05) {
        let key =
            motif_candidates[(rng.next_f64() * motif_candidates.len() as f64).floor() as usize];
        if let Some(mt) = state.tiles.get_mut(&key) {
            if let Some(motif) = &mt.motif {
                let new_name = mutate_dream_name(
                    models,
                    &next_weights,
                    &motif.name.clone(),
                    motif.generation,
                    temp,
                    &mut rng,
                );
                if let Some(m) = &mut mt.motif {
                    m.name = new_name;
                    m.domain = next_dom;
                }
            }
        }
    }

    let domain_shifted = next_dom != state.dominant_domain;
    let mut next_place_name = state.place_name.clone();
    let mut next_whisper = state.whisper.clone();

    if domain_shifted || (temp >= 1.18 && rng.next_f64() < 0.24) {
        next_place_name = mutate_dream_name(
            models,
            &next_weights,
            &state.place_name.clone(),
            if domain_shifted { 2 } else { 1 },
            temp,
            &mut rng,
        );
    }
    if domain_shifted {
        next_whisper = Some(DreamWhisper {
            text: generate_dream_fragment(models, &next_weights, temp, &mut rng),
            sub: Some(format!(
                "佇むうちに「{}」へ滲んでいく — {}",
                domain_palette(next_dom).label,
                next_place_name
            )),
            step: state.step,
        });
    }

    // 4. 立ち止まっている間も、視線光錐の外にいる残響の影が背後から忍び寄る
    let facing = match look_angle {
        Some(a) => VisionFacing::Angle(a),
        None => VisionFacing::Dir(state.player.facing),
    };
    let archive_snapshot = state.archive.clone();
    let stalk_res = advance_stalkers(
        &state.stalkers,
        state.next_stalker_id,
        &state.tiles,
        &anchors_snapshot,
        px,
        py,
        facing,
        state.depth,
        state.step,
        &next_weights,
        next_dom,
        temp,
        &archive_snapshot,
        AdvanceMode::Drift,
        &mut rng,
    );
    let next_dread = compute_dread(px, py, state.depth, &stalk_res.stalkers, &anchors_snapshot);

    state.rng_tick = next_tick;
    state.rnn = next_rnn;
    state.domain_weights = next_weights;
    state.dominant_domain = next_dom;
    state.bleed_entropy = next_entropy;
    state.place_name = next_place_name;
    state.stalkers = stalk_res.stalkers;
    state.next_stalker_id = stalk_res.next_stalker_id;
    state.dread = next_dread;
    state.whisper = next_whisper;
    state.last_event = DreamEvent::simple(DreamEventKind::Drift, state.step, px, py);

    if let Some(consumed) = &stalk_res.consumed_by {
        return consume_by_stalker(state, consumed);
    }

    state
}

/// 現在の標本帳・記録を保ったまま、別シードの浅い夢へ漂い直す。
pub fn redrift_dream(state: &DreamState, new_seed: i32) -> DreamState {
    let mut fresh = create_dream_game(new_seed);
    fresh.archive = state.archive.clone();
    fresh.discovered_motifs = state.discovered_motifs.clone();
    fresh.max_generation = state.max_generation;
    fresh.forgotten_count = state.forgotten_count + state.tiles.len() as i32;
    fresh
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum SignalKind {
    Reunion,
    Rift,
    Motif,
}

pub struct DreamSignal {
    pub kind: SignalKind,
    pub dx: i32,
    pub dy: i32,
    pub label: String,
}

/// 視界内にある最も近い変質モチーフまたは裂け目への方向気配を返す（描画コンパス用）。
pub fn find_nearest_signal(state: &DreamState) -> Option<DreamSignal> {
    let (px, py) = (state.player.x, state.player.y);
    let mut best: Option<(SignalKind, i32, i32, f64, i32, String)> = None;
    for t in state.tiles.values() {
        let dist = ((t.x - px) as f64).hypot((t.y - py) as f64);
        if dist < 0.5 {
            continue;
        }
        let cand = if let Some(m) = &t.motif {
            if m.generation >= 2 {
                Some((
                    SignalKind::Reunion,
                    t.x - px,
                    t.y - py,
                    dist,
                    3,
                    m.name.clone(),
                ))
            } else if t.kind == TileKind::Rift {
                Some((
                    SignalKind::Rift,
                    t.x - px,
                    t.y - py,
                    dist,
                    2,
                    "深層への裂け目".to_string(),
                ))
            } else {
                Some((
                    SignalKind::Motif,
                    t.x - px,
                    t.y - py,
                    dist,
                    1,
                    m.name.clone(),
                ))
            }
        } else if t.kind == TileKind::Rift {
            Some((
                SignalKind::Rift,
                t.x - px,
                t.y - py,
                dist,
                2,
                "深層への裂け目".to_string(),
            ))
        } else {
            None
        };
        if let Some(c) = cand {
            let better = match &best {
                None => true,
                Some(b) => c.4 > b.4 || (c.4 == b.4 && c.3 < b.3),
            };
            if better {
                best = Some(c);
            }
        }
    }
    best.map(|(kind, dx, dy, _, _, label)| DreamSignal {
        kind,
        dx,
        dy,
        label,
    })
}

pub struct AdjacentContext {
    pub motif: Option<TileMotif>,
    pub has_rift: bool,
    pub has_anchor: bool,
}

/// プレイヤー周囲 1 マスの共鳴対象・裂け目・しおり有無を返す。
pub fn get_adjacent_context(state: &DreamState) -> AdjacentContext {
    let (px, py) = (state.player.x, state.player.y);
    let mut motif: Option<TileMotif> = None;
    let mut has_rift = false;
    for dy in -1..=1 {
        for dx in -1..=1 {
            let Some(t) = state.tiles.get(&(px + dx, py + dy)) else {
                continue;
            };
            if motif.is_none() && t.motif.is_some() {
                motif = t.motif.clone();
            }
            if t.kind == TileKind::Rift {
                has_rift = true;
            }
        }
    }
    let has_anchor = state
        .anchors
        .iter()
        .any(|a| chebyshev(a.x, a.y, px, py) <= 1);
    AdjacentContext {
        motif,
        has_rift,
        has_anchor,
    }
}

// ============================================================
// 端末内永続記録（緩い指標：最深深度・累計歩数・忘却数・標本）
// ============================================================

pub const DREAMING_RECORD_KEY: &str = "ago-dreaming-record";

#[derive(Clone, Debug)]
pub struct DreamRecord {
    pub max_depth: i64,
    pub total_steps: i64,
    pub total_forgotten: i64,
    pub max_generation: i64,
    pub max_echo_chain: i64,
    pub discovered_motifs: Vec<MotifId>,
    pub recent_archive: Vec<ArchiveEntry>,
}

pub fn empty_dream_record() -> DreamRecord {
    DreamRecord {
        max_depth: 1,
        total_steps: 0,
        total_forgotten: 0,
        max_generation: 0,
        max_echo_chain: 0,
        discovered_motifs: Vec::new(),
        recent_archive: Vec::new(),
    }
}

fn record_num(v: Option<&serde_json::Value>, min: i64) -> i64 {
    match v.and_then(|x| x.as_f64()) {
        Some(n) if n.is_finite() && n >= min as f64 => n.floor() as i64,
        _ => min,
    }
}

fn truncate_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// 原本 parseDreamRecord(raw) 相当。raw は JSON パース済みの値（Null で空レコード）。
pub fn parse_dream_record(raw: &serde_json::Value) -> DreamRecord {
    let Some(obj) = raw.as_object() else {
        return empty_dream_record();
    };

    let mut discovered: Vec<MotifId> = Vec::new();
    if let Some(arr) = obj.get("discoveredMotifs").and_then(|v| v.as_array()) {
        for item in arr {
            if let Some(s) = item.as_str() {
                if let Some(m) = MotifId::from_id_str(s) {
                    if !discovered.contains(&m) {
                        discovered.push(m);
                    }
                }
            }
        }
    }

    let mut recent_archive: Vec<ArchiveEntry> = Vec::new();
    if let Some(arr) = obj.get("recentArchive").and_then(|v| v.as_array()) {
        for item in arr.iter().take(MAX_ARCHIVE_ENTRIES) {
            let Some(e) = item.as_object() else { continue };
            let (Some(motif_id), Some(name), Some(fragment), Some(domain), Some(origin_domain)) = (
                e.get("motifId")
                    .and_then(|v| v.as_str())
                    .and_then(MotifId::from_id_str),
                e.get("name").and_then(|v| v.as_str()),
                e.get("fragment").and_then(|v| v.as_str()),
                e.get("domain")
                    .and_then(|v| v.as_str())
                    .and_then(DomainId::from_id_str),
                e.get("originDomain")
                    .and_then(|v| v.as_str())
                    .and_then(DomainId::from_id_str),
            ) else {
                continue;
            };
            recent_archive.push(ArchiveEntry {
                motif_id,
                archetype_label: motif_id.spec().archetype_label.to_string(),
                generation: record_num(e.get("generation"), 1).max(1) as i32,
                name: truncate_chars(name, 32),
                domain,
                origin_domain,
                depth: record_num(e.get("depth"), 1).max(1) as i32,
                step: record_num(e.get("step"), 0) as i32,
                fragment: truncate_chars(fragment, 64),
            });
        }
    }

    DreamRecord {
        max_depth: record_num(obj.get("maxDepth"), 1).max(1),
        total_steps: record_num(obj.get("totalSteps"), 0),
        total_forgotten: record_num(obj.get("totalForgotten"), 0),
        max_generation: record_num(obj.get("maxGeneration"), 0),
        max_echo_chain: record_num(obj.get("maxEchoChain"), 0),
        discovered_motifs: discovered,
        recent_archive,
    }
}

/// レコードを localStorage 保存用 JSON へ変換する（原本の JSON.stringify(rec) 相当の形）。
pub fn dream_record_to_json(rec: &DreamRecord) -> serde_json::Value {
    serde_json::json!({
        "maxDepth": rec.max_depth,
        "totalSteps": rec.total_steps,
        "totalForgotten": rec.total_forgotten,
        "maxGeneration": rec.max_generation,
        "maxEchoChain": rec.max_echo_chain,
        "discoveredMotifs": rec.discovered_motifs.iter().map(|m| m.id_str()).collect::<Vec<_>>(),
        "recentArchive": rec.recent_archive.iter().map(|e| serde_json::json!({
            "motifId": e.motif_id.id_str(),
            "archetypeLabel": e.archetype_label,
            "generation": e.generation,
            "name": e.name,
            "domain": e.domain.id_str(),
            "originDomain": e.origin_domain.id_str(),
            "depth": e.depth,
            "step": e.step,
            "fragment": e.fragment,
        })).collect::<Vec<_>>(),
    })
}

pub fn merge_record_with_session(
    base: &DreamRecord,
    state: &DreamState,
    session_step_delta: i64,
    session_forgotten_delta: i64,
) -> DreamRecord {
    let mut discovered: Vec<MotifId> = base.discovered_motifs.clone();
    for m in &state.discovered_motifs {
        if !discovered.contains(m) {
            discovered.push(*m);
        }
    }
    // 標本ログは新しい順、同一 (motifId, generation, name, depth) の重複だけ省く
    let mut seen: HashSet<String> = HashSet::new();
    let mut merged_archive: Vec<ArchiveEntry> = Vec::new();
    for entry in state.archive.iter().chain(base.recent_archive.iter()) {
        let sig = format!(
            "{}:{}:{}:{}",
            entry.motif_id.id_str(),
            entry.generation,
            entry.name,
            entry.depth
        );
        if !seen.insert(sig) {
            continue;
        }
        merged_archive.push(entry.clone());
        if merged_archive.len() >= MAX_ARCHIVE_ENTRIES {
            break;
        }
    }
    DreamRecord {
        max_depth: base.max_depth.max(state.depth as i64),
        total_steps: base.total_steps + session_step_delta.max(0),
        total_forgotten: base.total_forgotten + session_forgotten_delta.max(0),
        max_generation: base.max_generation.max(state.max_generation as i64),
        max_echo_chain: base.max_echo_chain.max(state.echo_chain as i64),
        discovered_motifs: discovered,
        recent_archive: merged_archive,
    }
}
// ---- 以下は原本 TS から機械抽出したデータ表（転記ミス防止のため生成） ----
pub const DOMAIN_LABELS: [&str; 6] = [
    "深夜駅",
    "夜の旧校舎",
    "閉館後の書庫",
    "シャッター街",
    "霧の防波堤",
    "深夜の踏切",
];
pub const PALETTE_FLOOR: [[i32; 3]; 6] = [
    [24, 34, 46],
    [48, 32, 25],
    [38, 27, 22],
    [21, 30, 34],
    [17, 31, 42],
    [20, 36, 28],
];
pub const PALETTE_WALL: [[i32; 3]; 6] = [
    [10, 16, 25],
    [18, 30, 27],
    [16, 11, 9],
    [10, 15, 19],
    [8, 17, 26],
    [10, 20, 16],
];
pub const PALETTE_ACCENT: [[i32; 3]; 6] = [
    [176, 212, 206],
    [206, 132, 74],
    [198, 148, 80],
    [202, 82, 68],
    [136, 188, 204],
    [204, 190, 116],
];
pub const PALETTE_FOG: [[i32; 3]; 6] = [
    [5, 8, 13],
    [12, 7, 7],
    [8, 6, 5],
    [5, 9, 12],
    [4, 8, 14],
    [6, 11, 9],
];
pub const PALETTE_INK: [[i32; 3]; 6] = [
    [204, 218, 226],
    [226, 206, 182],
    [222, 208, 180],
    [198, 214, 210],
    [196, 214, 224],
    [210, 222, 198],
];
pub const U_CANDIDATE: [[f64; 8]; 8] = [
    [0.54, 0.08, 0.14, 0.24, 0.12, 0.18, 0.06, 0.04],
    [0.1, 0.56, 0.24, 0.08, 0.04, 0.2, -0.06, -0.04],
    [0.14, 0.24, 0.58, 0.1, 0.06, 0.04, -0.1, -0.06],
    [0.24, 0.08, 0.1, 0.54, 0.22, 0.06, 0.12, 0.14],
    [0.14, 0.04, 0.06, 0.22, 0.56, 0.2, -0.04, 0.22],
    [0.2, 0.2, 0.06, 0.06, 0.18, 0.56, -0.08, 0.08],
    [0.1, -0.08, -0.12, 0.16, -0.04, -0.08, 0.48, 0.06],
    [0.06, -0.06, -0.08, 0.18, 0.24, 0.1, 0.04, 0.52],
];
pub const DOMAIN_TILE_BIAS: [[f64; 8]; 6] = [
    [1.55, 0.42, -1.45, 0.98, -1.65, 0.25, 0.45, -3.6],
    [1.65, 0.58, -1.65, -1.75, 0.05, 0.85, 0.22, -3.6],
    [1.48, 0.28, -1.9, -2.0, 1.15, -0.55, 0.52, -3.6],
    [1.52, 0.46, 0.15, -1.1, -0.25, 0.45, 0.72, -3.6],
    [1.38, -0.1, 1.12, -0.95, -1.85, -0.85, 0.48, -3.6],
    [1.72, -0.45, 0.28, 0.78, -2.1, -1.25, 0.08, -3.6],
];
pub const NEIGHBOR_PAIR_POTENTIAL: [&[(usize, f64)]; 8] = [
    &[
        (0, 0.36),
        (6, 0.16),
        (3, 0.08),
        (1, -0.14),
        (2, -0.12),
        (4, -0.08),
    ],
    &[
        (1, 0.62),
        (5, 0.48),
        (0, 0.1),
        (2, -0.4),
        (3, -0.55),
        (4, 0.12),
    ],
    &[(2, 0.92), (0, 0.05), (1, -0.45), (4, -0.7), (5, -0.6)],
    &[(3, 0.96), (0, 0.14), (1, -0.55), (4, -0.75), (2, -0.45)],
    &[(4, 0.78), (0, 0.18), (6, 0.14), (2, -0.65), (3, -0.7)],
    &[(1, 0.52), (5, 0.42), (0, 0.16), (2, -0.4)],
    &[(0, 0.46), (6, -0.95), (1, -0.15), (4, 0.1)],
    &[(0, 0.6), (7, -2.2), (1, -0.5), (2, -0.4)],
];
pub static DOMAIN_CORPORA: [&[&str]; 6] = [
    &[
        "きさらぎえき",
        "しゅうでんほーむ",
        "むじんかいさつ",
        "よるののりば",
        "あおいけいこうとう",
        "とけいのないほーむ",
        "しろいはくせん",
        "みらいゆきでんしゃ",
        "かすむじこくひょう",
        "あめのこせんきょう",
        "からっぽのまちあいしつ",
        "とおいあなうんす",
        "さびたべんち",
        "ながいちかつうろ",
        "わすれたきっぷうりば",
        "にばんせんのかぜ",
        "あかいじゅわき",
        "よあけのしはつえき",
        "ていしゃしないでんしゃ",
        "ゆれるつりかわ",
        "ほーむのはしっこ",
        "しずかなふみきり",
        "だれもいないえきまえ",
        "みずたまりのれーる",
        "きりのほーむ",
        "うみへつづくえき",
        "うしろののりば",
        "かえれないちかつうろ",
        "だれかのあしおと",
        "こっちをみているまど",
    ],
    &[
        "ほうかごのろうか",
        "ゆうやけのきょうしつ",
        "こくばんのうた",
        "ちいさなすいそう",
        "ならないちゃいむ",
        "ひらかないまど",
        "あめいろのゆかいた",
        "おどりばのかいだん",
        "わすれもののつくえ",
        "しろいちょーくのこな",
        "だれかのうわばき",
        "かーてんのゆれるまど",
        "しずかなおんがくしつ",
        "とおいぴあののおと",
        "あかいらんどせる",
        "ほけんしつのかーてん",
        "ながいわたりろうか",
        "かぎのかかったおくじょう",
        "かがみのまえのてあらい",
        "よるのりかしつ",
        "あめのおとのきょうしつ",
        "すいそうのきんぎょ",
        "とまったかべどけい",
        "くつばこのすみっこ",
        "ゆうぐれのろうか",
        "だれもいないかいだん",
        "みているかがみ",
        "うしろのろうか",
        "おなじおどりば",
        "よばれたきょうしつ",
    ],
    &[
        "ふるいほんだな",
        "むげんのしょこ",
        "かみのにおいのろうか",
        "きいろいどくしょとう",
        "よめないもくろく",
        "ぺーじのないほん",
        "しずかなえつらんしつ",
        "はしごのかかるたな",
        "うすあかりのしょさい",
        "しおりのはさまったほん",
        "ながいらせんかいだん",
        "ほこりのまうてんじょう",
        "こわれたかーどばこ",
        "いんくのにじむのーと",
        "だれかのゆめにっき",
        "とじられたずかん",
        "あおいせびょうし",
        "ふかいちかしょこ",
        "かすれたばんごうふだ",
        "おとのないとしょしつ",
        "まどべのまるつくえ",
        "しろいしおりのいと",
        "ねむるふるほんのかべ",
        "わすれられたさくいん",
        "あめいろのほんだな",
        "よるのとしょしつ",
        "たなのすきまのかげ",
        "なまえのないさくいん",
        "みられているえつらんしつ",
        "とじこめられたしょこ",
    ],
    &[
        "あめのしょうてんがい",
        "ひかるじはんき",
        "さびたあーけーど",
        "あかいおきがさ",
        "ぬれたほどう",
        "ねむるしゃったー",
        "かすむかんばん",
        "よるのきっさてん",
        "あおいらんぷのかけら",
        "ふるいれこーどや",
        "こうしゅうでんわばこ",
        "あたたかいかんこーひー",
        "まがりかどのろじうら",
        "しずくのおちるひさし",
        "とけいやのしょうまど",
        "ゆれるちょうちん",
        "あめやどりののきした",
        "だれもいないろじうら",
        "かすかならじおのこえ",
        "しろいゆげののれん",
        "みずたまりのうつるそら",
        "ふるほんやのいりぐち",
        "かいてんとびらのかげ",
        "よふけのまがりかど",
        "あかいこうしゅうでんわ",
        "ぬれたあーけーど",
        "しゃったーのうしろ",
        "なりつづけるでんわ",
        "まがりかどのかげ",
        "かえれないろじうら",
    ],
    &[
        "きりのぼうはてい",
        "とおいとうだいのひ",
        "しおのかぜのさんばし",
        "ねむるふなつきば",
        "くらいうみのすいめん",
        "ひびくむてきのおと",
        "しろいぶいのゆらぎ",
        "さびたろーぷのくい",
        "なみおとのていぼう",
        "かすむすいへいせん",
        "よるのかもめのこえ",
        "ぬれたいしだたみ",
        "ちいさなわたしば",
        "あかりのもれるそうこ",
        "しずかなうみぞいみち",
        "みずうみのようなみなと",
        "うかぶあおいらんぷ",
        "しおのみちるかいだん",
        "きりのなかのでんわ",
        "ふねのないさんばし",
        "あわいみなとのけむり",
        "ながいぼうはていのはし",
        "みずのそこのとけい",
        "うみへつづくほーむ",
        "あおいなみのさんばし",
        "よるのとうだい",
        "きりのなかのひと",
        "しずむかいだん",
        "みなもにうつるかげ",
        "ぬれたあしあと",
    ],
    &[
        "ふみきりのくさち",
        "つきしろのあぜみち",
        "あめのせんろぞい",
        "かぜのわたるすすき",
        "とおいけいほうき",
        "しずかなのっぱら",
        "ほたるびのやぶみち",
        "くさにうもれたべんち",
        "よるのくさむら",
        "あわいきりのほそみち",
        "ふるいまくらぎのかず",
        "むしのこえのつづくみち",
        "しろいさくのむこう",
        "みずたまりのくさむら",
        "うたうでんせんのかぜ",
        "くものながれるほしぞら",
        "ひくいおかのうえ",
        "あかいぽすとのくさみち",
        "とぎれたじゃりみち",
        "だれもこないばすてい",
        "つめたいつゆのくさば",
        "ひかるみずのほそみち",
        "よあけまえのふみきり",
        "はてのないはらっぱ",
        "しずかなせんろみち",
        "つきあかりのふみきり",
        "くさむらのかげ",
        "ふみきりのうしろ",
        "だれかのみちづれ",
        "とぎれたあしあと",
    ],
];
pub static FRAGMENT_CORPORA: [&[&str]; 6] = [
    &[
        "つぎのでんしゃはもうきのうについた",
        "ほーむのはしでだれかのあしおとがとまった",
        "ふりかえるとさっきとおったかいさつがきえていた",
        "じこくひょうのもじがこっちのなまえにかわっていく",
        "はくせんのむこうにしろいかげがたっている",
        "けいこうとうがてんめつするたびにかげがちかづく",
        "にばんせんのかぜがうしろからなまえをよぶ",
        "まちあいしつのべんちにだれかのめがうつる",
        "ここはさっきもとおったほーむのはずなのに",
        "しゅうでんのおとにまじってあしおとがふたつなる",
    ],
    &[
        "ちゃいむがなりおわるまえにろうかがくらくなる",
        "こくばんのもじがまばたきのあいだにふえている",
        "ろうかのさきがまたおなじおどりばだった",
        "かがみのなかだけいっしゅんおくれてうごいた",
        "かーてんのうしろにだれかのくつさきがみえる",
        "だれかのわすれたとけいがうしろへまわりだす",
        "まどのそとからこっちをのぞいているかげがある",
        "とびらをあけたのにまたおなじきょうしつだった",
        "おんがくしつのかいだんをおりるとうしろにだれかいる",
        "しろいちょーくのあしあとがここまでつづいている",
    ],
    &[
        "ほんだなのすきまからつめたいしせんがする",
        "しおりをはずすとぺーじのなまえがぜんぶきえる",
        "きのうまであったでぐちをもうおもいだせない",
        "らせんかいだんをおりるとまたうしろにおなじかげ",
        "ふるいかみのあいだからだれかのいきづかいがする",
        "もくろくのばんごうがぜんぶおなじひづけになっている",
        "どくしょとうがきえるまえにうしろをふりむくな",
        "いんくのにじんだのーとにじぶんのなまえがかいてある",
        "としょしつのまどからとおいとうだいがこっちをてる",
        "とじられたほんのむこうでだれかがでんわをとる",
    ],
    &[
        "じはんきのあかりだけがみずたまりにうつらない",
        "あめやどりをしているうちにうしろのみちがふさがった",
        "こうしゅうでんわのむこうでじぶんのあしおとがきこえる",
        "かんばんのよみかたをおもいだせそうでこわくなる",
        "しゃったーのむこうからだれかがたたいている",
        "ぬれたあーけーどをふりかえるとかげがひとつおおかった",
        "あかいおきがさのしたにだれかがたったままうごかない",
        "ろじうらをまがるとさっきみたかげがさきまわりしていた",
        "ひさしからしずくがおちるたびになまえがくずれていく",
        "だれもいないきっさてんでらじおがこっちをよんでいる",
    ],
    &[
        "きりのむこうでふみきりのようなおとがちかづく",
        "さんばしのさきにいつのまにかだれかがたっている",
        "すいめんにうつるかげがじぶんのかたちをしていない",
        "とうだいのひかりがまわるとうしろのみちがきえる",
        "なみうちぎわにあかいおきがさがたたずんでいる",
        "うみのかぜにまじってぬれたあしおとがついてくる",
        "ぼうはていのはしにむじんかいさつがぽつんとある",
        "しおのみちるかいだんをおりるとまたくらいろうか",
        "むてきのおとがやんだしゅんかんうしろがきしんだ",
        "くらいすいめんのそこにしろいかおがうかんでいる",
    ],
    &[
        "くさむらのなかにうすいほーむのはくせんがある",
        "ふみきりがしまってもでんしゃはとおらない",
        "じゃりみちをふりかえるともうろうかだった",
        "すすきのかげにだれかがたったままこっちをみている",
        "つきあかりのしたでばしょのなまえがくずれていく",
        "ばすていのひょうしきがよめないかたちにかわる",
        "つめたいつゆのくさみちでうしろのでんわがなりだす",
        "せんろぞいをあるくうちにうしろのあしおとがはやくなる",
        "とおいけいほうきがしんぞうのおとみたいにひびく",
        "だれもいないのっぱらにほそながいかげがたっている",
    ],
];
pub const MOTIF_TABLE: [(&str, &str, &str, usize, [f64; 8]); 12] = [
    (
        "payphone",
        "公衆電話",
        "あかいでんわ",
        3,
        [0.35, 0.0, 0.05, 0.85, 0.2, 0.0, 0.35, 0.25],
    ),
    (
        "clock",
        "止まった時計",
        "とまったとけい",
        0,
        [0.85, 0.35, 0.2, 0.0, 0.0, 0.05, -0.2, -0.1],
    ),
    (
        "vending",
        "光る自販機",
        "ひかるじはんき",
        3,
        [0.3, 0.0, 0.0, 0.9, 0.1, 0.25, 0.5, 0.3],
    ),
    (
        "aquarium",
        "水槽",
        "くらいすいそう",
        1,
        [0.0, 0.75, 0.15, 0.1, 0.55, 0.0, -0.35, 0.75],
    ),
    (
        "crossing",
        "踏切",
        "あめのふみきり",
        5,
        [0.55, 0.05, 0.0, 0.1, 0.05, 0.85, 0.2, 0.3],
    ),
    (
        "chalkboard",
        "黒板",
        "こくばんのうた",
        1,
        [0.0, 0.9, 0.35, 0.0, 0.0, 0.15, -0.3, -0.2],
    ),
    (
        "bookshelf",
        "無限の書架",
        "ふるいほんだな",
        2,
        [0.1, 0.25, 0.92, 0.0, 0.0, 0.0, -0.45, -0.25],
    ),
    (
        "umbrella",
        "置き傘",
        "あかいおきがさ",
        3,
        [0.25, 0.25, 0.0, 0.75, 0.4, 0.2, 0.1, 0.65],
    ),
    (
        "ticketgate",
        "無人改札",
        "むじんかいさつ",
        0,
        [0.92, 0.05, 0.1, 0.3, 0.1, 0.15, 0.3, 0.05],
    ),
    (
        "lighthouse",
        "霧の灯台",
        "きりのとうだい",
        4,
        [0.1, 0.0, 0.1, 0.15, 0.95, 0.25, -0.2, 0.7],
    ),
    (
        "mirror",
        "歪んだ鏡",
        "ゆがんだかがみ",
        2,
        [0.15, 0.45, 0.7, 0.2, 0.25, 0.0, -0.25, 0.15],
    ),
    (
        "stairwell",
        "踊り場の階段",
        "おわりないかいだん",
        1,
        [0.25, 0.75, 0.55, 0.1, 0.15, 0.0, -0.15, 0.0],
    ),
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rng_matches_mulberry32() {
        // Python で再計算した mulberry32 の既知列（seed=1）
        let mut rng = create_rng(1);
        let expected = [0.6270739405881613, 0.002735721180215478, 0.5274470399599522];
        for e in expected {
            assert!((rng.next_f64() - e).abs() < 1e-12);
        }
        let mut rng2 = create_rng(20261119);
        assert!((rng2.next_f64() - 0.5820677196606994).abs() < 1e-12);
        // seed 0 は 1 に寄せる
        let mut a = create_rng(0);
        let mut b = create_rng(1);
        assert_eq!(a.next_f64(), b.next_f64());
    }

    #[test]
    fn temperature_clamps() {
        assert_eq!(clamp_temperature(0.1), MIN_TEMPERATURE);
        assert_eq!(clamp_temperature(9.0), MAX_TEMPERATURE);
        assert_eq!(clamp_temperature(f64::NAN), 0.92);
        assert_eq!(clamp_temperature(1.0), 1.0);
    }

    #[test]
    fn softmax_sums_to_one() {
        let probs = softmax(&[1.0, 2.0, 3.0, -5.0], 0.7);
        let sum: f64 = probs.iter().sum();
        assert!((sum - 1.0).abs() < 1e-9);
        assert!(probs.iter().all(|p| *p >= 0.0));
        assert_eq!(normalized_entropy(&[0.5, 0.5]), 1.0);
        assert_eq!(normalized_entropy(&[1.0, 0.0]), 0.0);
    }

    #[test]
    fn rnn_probs_are_distribution() {
        let mut rng = create_rng(42);
        let state = create_rnn_state(0, Some(&mut rng));
        let next = step_rnn(&state, &[0.1; 8], 1, 0.92);
        assert_eq!(next.steps, 1);
        let probs = domain_probs_from_rnn(&next, 0.92);
        let sum: f64 = probs.iter().sum();
        assert!((sum - 1.0).abs() < 1e-9);
        let _ = dominant_domain_of(&probs);
    }

    #[test]
    fn palette_blend_pure_domain() {
        let mut w = [0.0; 6];
        w[DomainId::Station.idx()] = 1.0;
        assert_eq!(blend_domain_colors(&w, ColorChannel::Floor), [24, 34, 46]);
        assert_eq!(rgb_css([1, 2, 3], 1.0), "rgb(1,2,3)");
        assert_eq!(rgb_css([1, 2, 3], 0.5), "rgba(1,2,3,0.500)");
    }

    #[test]
    fn corpora_sizes_match_original() {
        for d in DOMAIN_IDS {
            assert_eq!(DOMAIN_CORPORA[d.idx()].len(), 30);
            assert_eq!(FRAGMENT_CORPORA[d.idx()].len(), 10);
        }
        assert_eq!(DREAM_MOTIFS.len(), 12);
        assert_eq!(MotifId::Payphone.spec().archetype_label, "公衆電話");
        assert_eq!(MotifId::Stairwell.spec().home_domain, DomainId::School);
    }

    #[test]
    fn char_lm_generates_plausible_text() {
        let models = get_dream_language_models();
        let mut w = [0.0; 6];
        w[DomainId::Station.idx()] = 1.0;
        let mut rng = create_rng(7);
        let name = generate_dream_place_name(models, &w, 0.92, &mut rng, None);
        let n = name.chars().count();
        assert!((3..=13).contains(&n), "name={name}");
        assert!(!name.starts_with('っ'));
        let frag = generate_dream_fragment(models, &w, 0.92, &mut rng);
        assert!(frag.chars().count() >= 6, "frag={frag}");
        let mutated = mutate_dream_name(models, &w, &name, 2, 0.92, &mut rng);
        assert!(mutated.chars().count() >= 3);
    }

    #[test]
    fn tile_sampling_respects_blocked_neighbors() {
        let mut w = [0.0; 6];
        w[DomainId::Library.idx()] = 1.0;
        let mut rng = create_rng(3);
        // 近傍がすべて壁なら floor へ強く引き戻される（少なくとも一度は floor が出る）
        let ctx = NeighborContext {
            north: Some(TileKind::Wall),
            south: Some(TileKind::Wall),
            east: Some(TileKind::Wall),
            west: Some(TileKind::Wall),
            bleed_entropy: 0.0,
            steps_since_descend: 0,
            has_nearby_rift: true,
            boundary_shock: 0.0,
        };
        let mut floors = 0;
        for _ in 0..40 {
            if sample_next_tile(&w, &ctx, 0.4, &mut rng) == TileKind::Floor {
                floors += 1;
            }
        }
        assert!(floors > 10, "floors={floors}");
        assert!(is_walkable_tile(TileKind::Floor));
        assert!(!is_walkable_tile(TileKind::Wall));
    }

    #[test]
    fn vision_cone_matches_original_geometry() {
        // 右向き・距離 5 以内は入る、背後は入らない、距離 6 は入らない
        assert!(is_in_vision_cone(
            0,
            0,
            VisionFacing::Dir(DreamDir::Right),
            5,
            0
        ));
        assert!(!is_in_vision_cone(
            0,
            0,
            VisionFacing::Dir(DreamDir::Right),
            -3,
            0
        ));
        assert!(!is_in_vision_cone(
            0,
            0,
            VisionFacing::Dir(DreamDir::Right),
            6,
            0
        ));
        assert!(is_in_vision_cone(0, 0, VisionFacing::Angle(0.0), 0, 0));
        assert!(is_in_vision_cone(
            0,
            0,
            VisionFacing::Dir(DreamDir::Down),
            0,
            4
        ));
    }

    #[test]
    fn memory_window_shrinks_with_depth() {
        assert_eq!(memory_window_for_depth(1), 21);
        assert_eq!(memory_window_for_depth(2), 20);
        assert_eq!(memory_window_for_depth(30), 8);
    }

    #[test]
    fn create_game_is_deterministic() {
        let a = create_dream_game(12345);
        let b = create_dream_game(12345);
        assert_eq!(a.place_name, b.place_name);
        assert_eq!(a.tiles.len(), b.tiles.len());
        assert_eq!(a.dominant_domain, b.dominant_domain);
        assert_eq!(a.step, 0);
        assert_eq!(a.depth, 1);
        // 視界 15x15 がすべて生成され、モチーフが最低 2 つ保証される
        assert_eq!(a.tiles.len(), 225);
        let motifs = a.tiles.values().filter(|t| t.motif.is_some()).count();
        assert!(motifs >= 2, "motifs={motifs}");
        assert_eq!(a.tiles.get(&(0, 0)).unwrap().kind, TileKind::Floor);
    }

    #[test]
    fn move_and_blocked() {
        let s = create_dream_game(999);
        // 4 方向すべて試し、少なくとも 1 回は歩ける（直近は floor 保証）
        let mut moved = false;
        for dir in [
            DreamDir::Right,
            DreamDir::Down,
            DreamDir::Left,
            DreamDir::Up,
        ] {
            let next = move_dream(s.clone(), dir);
            if next.last_event.kind == DreamEventKind::Move {
                assert_eq!(next.step, s.step + 1);
                moved = true;
                break;
            } else {
                assert_eq!(next.last_event.kind, DreamEventKind::Blocked);
                assert_eq!(next.player.facing, dir);
            }
        }
        assert!(moved);
    }

    #[test]
    fn drift_keeps_step_and_anchor_flow() {
        let mut s = create_dream_game(5150);
        s = move_dream(s, DreamDir::Right);
        let step_before = s.step;
        let drifted = drift_dream_tick(s.clone(), None);
        assert_eq!(drifted.step, step_before);
        assert_eq!(drifted.last_event.kind, DreamEventKind::Drift);

        let anchored = toggle_anchor(s.clone());
        assert_eq!(anchored.anchors.len(), 1);
        assert_eq!(anchored.last_event.kind, DreamEventKind::Anchor);
        // 足元のしおりは再度トグルで外れる
        let removed = toggle_anchor(anchored);
        assert_eq!(removed.anchors.len(), 0);
        assert_eq!(removed.last_event.kind, DreamEventKind::AnchorRemove);
    }

    #[test]
    fn pulse_and_temperature() {
        let s = create_dream_game(777);
        let pulsed = pulse_dream(s.clone());
        assert_eq!(pulsed.last_event.kind, DreamEventKind::Pulse);
        let warmed = set_dream_temperature(s.clone(), 5.0);
        assert_eq!(warmed.temperature, MAX_TEMPERATURE);
        assert_eq!(warmed.last_event.kind, DreamEventKind::Temp);
        assert_eq!(ambient_temperature_for(1, 0, 0.0), 0.89);
    }

    #[test]
    fn descend_increments_depth() {
        let s = create_dream_game(31337);
        let d = descend_dream(s);
        assert_eq!(d.depth, 2);
        assert_eq!(d.player.x, 0);
        assert_eq!(d.player.y, 0);
        assert_eq!(d.last_event.kind, DreamEventKind::Descend);
        assert!(d.forgotten_count >= 225);
    }

    #[test]
    fn record_parse_and_merge() {
        let raw = serde_json::json!({
            "maxDepth": 3.9,
            "totalSteps": 120,
            "discoveredMotifs": ["clock", "bogus", "clock", "mirror"],
            "recentArchive": [
                {"motifId": "clock", "name": "とまったとけい", "fragment": "ちゃいむ", "domain": "station", "originDomain": "school", "generation": 2, "depth": 2, "step": 40},
                {"motifId": "bogus", "name": "x", "fragment": "y", "domain": "station", "originDomain": "school"}
            ]
        });
        let rec = parse_dream_record(&raw);
        assert_eq!(rec.max_depth, 3);
        assert_eq!(rec.total_steps, 120);
        assert_eq!(rec.discovered_motifs, vec![MotifId::Clock, MotifId::Mirror]);
        assert_eq!(rec.recent_archive.len(), 1);
        assert_eq!(rec.recent_archive[0].archetype_label, "止まった時計");
        assert_eq!(parse_dream_record(&serde_json::Value::Null).max_depth, 1);

        let s = create_dream_game(4242);
        let merged = merge_record_with_session(&rec, &s, 10, 5);
        assert_eq!(merged.total_steps, 130);
        assert_eq!(merged.total_forgotten, 5);
        // JSON 往復で形が保たれる
        let json = dream_record_to_json(&merged);
        let back = parse_dream_record(&json);
        assert_eq!(back.total_steps, merged.total_steps);
        assert_eq!(back.discovered_motifs, merged.discovered_motifs);
        assert_eq!(back.recent_archive.len(), merged.recent_archive.len());
    }

    #[test]
    fn nearest_signal_and_adjacent_context() {
        let s = create_dream_game(2024);
        // 初期視界にはモチーフ保証があるためシグナルが返る
        let sig = find_nearest_signal(&s);
        assert!(sig.is_some());
        let ctx = get_adjacent_context(&s);
        assert!(!ctx.has_anchor);
    }
}
