//! 背景透過（Web 一時リンク版）の純粋ロジック。
//!
//! 原本: deshihito/BOT web/lib/bgcut/bgcut-core.ts
//! 寸法・上限・α後処理・単色背景検出・GIF フレーム間引きとラダーの計画だけを
//! ここに置き、ブラウザ API（canvas / ORT / fetch）はクライアント側に置く。
//! 仕様の正は移行前の bot 側エンジン（PR #803/#810）:
//! - 絵文字: PNG ≤256KB・最大128×128 / アニメ GIF ≤256KB
//! - スタンプ: 320×320 ちょうど PNG ≤512KB / アニメ GIF ≤512KB
//! - 入力ガード: 25MB / 6000万画素、除去フレーム上限 60
//!
//! α後処理（カットオフ＋smoothstep リマップ＋背景色デコンタミネーション）は
//! 実測で全モデル・全指標を改善した方式（収縮は AA 輪郭を壊すため入れない）。

pub const MAX_INPUT_BYTES: u64 = 25 * 1024 * 1024;
pub const MAX_INPUT_PIXELS: u64 = 60_000_000;
pub const WORK_MAX_EDGE: u32 = 512;
pub const MODEL_INPUT_SIZE: u32 = 320;
pub const MAX_REMOVAL_FRAMES: usize = 60;

pub const EMOJI_MAX_BYTES: u64 = 256 * 1024;
pub const EMOJI_MAX_EDGE: u32 = 128;
pub const STICKER_MAX_BYTES: u64 = 512 * 1024;
pub const STICKER_SIZE: u32 = 320;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgCutPurpose {
    Emoji,
    Sticker,
}

impl BgCutPurpose {
    pub fn as_str(&self) -> &'static str {
        match self {
            BgCutPurpose::Emoji => "emoji",
            BgCutPurpose::Sticker => "sticker",
        }
    }
}

/// 原本: purposeBudget。
pub fn purpose_budget(purpose: BgCutPurpose) -> u64 {
    match purpose {
        BgCutPurpose::Emoji => EMOJI_MAX_BYTES,
        BgCutPurpose::Sticker => STICKER_MAX_BYTES,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BgCutFormat {
    Png,
    Gif,
}

/// 原本: purposeFilename（例: "emoji.png"）。
pub fn purpose_filename(purpose: BgCutPurpose, format: BgCutFormat) -> String {
    let ext = match format {
        BgCutFormat::Png => "png",
        BgCutFormat::Gif => "gif",
    };
    format!("{}.{}", purpose.as_str(), ext)
}

/// JS の Math.round（正の値では floor(x + 0.5)）。
fn js_round(x: f64) -> f64 {
    (x + 0.5).floor()
}

/// 入力ガード。問題があればユーザー向け文面、無ければ None。
/// 原本: inputGuardError。
pub fn input_guard_error(bytes: u64, width: u64, height: u64) -> Option<String> {
    if bytes > MAX_INPUT_BYTES {
        return Some(format!(
            "ファイルが大きすぎます（上限 {}MB）。",
            MAX_INPUT_BYTES / (1024 * 1024)
        ));
    }
    if width > 0 && height > 0 && width * height > MAX_INPUT_PIXELS {
        return Some("画像の画素数が大きすぎます（上限 6000万画素）。".to_string());
    }
    None
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dimensions {
    pub width: u32,
    pub height: u32,
}

/// アスペクトを保って maxEdge 以下に収める（拡大はしない）。
/// 原本: fitWithin。
pub fn fit_within(width: u32, height: u32, max_edge: u32) -> Dimensions {
    let scale = (1.0f64).min(max_edge as f64 / width.max(height) as f64);
    Dimensions {
        width: (js_round(width as f64 * scale) as u32).max(1),
        height: (js_round(height as f64 * scale) as u32).max(1),
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placement {
    pub width: u32,
    pub height: u32,
    pub x: i64,
    pub y: i64,
}

/// スタンプ用: canvas（320×320）に被写体を歪ませず中央配置する寸法と位置。
/// 原本: stickerPlacement（fitEdge / canvas の既定値は STICKER_SIZE）。
pub fn sticker_placement(width: u32, height: u32, fit_edge: u32, canvas: u32) -> Placement {
    let scale = (fit_edge as f64 / width as f64).min(fit_edge as f64 / height as f64);
    let w = (js_round(width as f64 * scale) as u32).max(1);
    let h = (js_round(height as f64 * scale) as u32).max(1);
    Placement {
        width: w,
        height: h,
        x: js_round((canvas as f64 - w as f64) / 2.0) as i64,
        y: js_round((canvas as f64 - h as f64) / 2.0) as i64,
    }
}

/// スタンプ配置（既定値版）。原本のデフォルト引数に相当。
pub fn sticker_placement_default(width: u32, height: u32) -> Placement {
    sticker_placement(width, height, STICKER_SIZE, STICKER_SIZE)
}

#[derive(Debug, Clone, PartialEq)]
pub struct FrameSampling {
    pub indices: Vec<usize>,
    pub durations: Vec<f64>,
    pub sampled: bool,
}

/// フレーム間引き計画。等間隔に最大 maxFrames 枚を残し、落としたフレームの
/// 表示時間は直前の残フレームへ合算する（総時間は変わらない）。
/// 原本: planFrameSampling（maxFrames 既定は MAX_REMOVAL_FRAMES）。
pub fn plan_frame_sampling(durations: &[f64], max_frames: usize) -> FrameSampling {
    let n = durations.len();
    if n <= max_frames {
        return FrameSampling {
            indices: (0..n).collect(),
            durations: durations.to_vec(),
            sampled: false,
        };
    }
    let indices: Vec<usize> = (0..max_frames).map(|i| (i * n) / max_frames).collect();
    let mut merged = Vec::with_capacity(max_frames);
    for (k, &start) in indices.iter().enumerate() {
        let end = if k + 1 < indices.len() {
            indices[k + 1]
        } else {
            n
        };
        merged.push(durations[start..end].iter().sum());
    }
    FrameSampling {
        indices,
        durations: merged,
        sampled: true,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StepSampling {
    pub indices: Vec<usize>,
    pub durations: Vec<f64>,
}

/// step 本ごとに1枚残す追加の間引き（処理時間対策）。duration は合算する。
/// 原本: stepDurations。
pub fn step_durations(durations: &[f64], step: usize) -> StepSampling {
    if step <= 1 {
        return StepSampling {
            indices: (0..durations.len()).collect(),
            durations: durations.to_vec(),
        };
    }
    let mut indices = Vec::new();
    let mut merged = Vec::new();
    let mut i = 0;
    while i < durations.len() {
        indices.push(i);
        let end = (i + step).min(durations.len());
        merged.push(durations[i..end].iter().sum());
        i += step;
    }
    StepSampling {
        indices,
        durations: merged,
    }
}

// ------------------------------------------------------------
// 単色背景の検出（四隅サンプリング）
// ------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub struct FlatBackground {
    pub flat: bool,
    /// 推定背景色 [r, g, b]（0-255）。
    pub bg: [u8; 3],
    /// 四隅ピクセルのばらつき（チャンネルごとの標準偏差の平均）。小さいほど単色。
    pub spread: f64,
}

const FLAT_SPREAD_THRESHOLD: f64 = 8.0;

/// 原本: detectFlatBackground。rgba は RGBA8（width*height*4 バイト）。
pub fn detect_flat_background(rgba: &[u8], width: usize, height: usize) -> FlatBackground {
    let not_flat = FlatBackground {
        flat: false,
        bg: [0, 0, 0],
        spread: f64::INFINITY,
    };
    if width == 0 || height == 0 || rgba.len() < width * height * 4 {
        return not_flat;
    }
    let patch = (width.min(height) / 2).clamp(1, 16);
    let corners = [
        (0usize, 0usize),
        (width - patch, 0),
        (0, height - patch),
        (width - patch, height - patch),
    ];
    let mut samples: Vec<u8> = Vec::new();
    for (cx, cy) in corners {
        for y in cy..cy + patch {
            for x in cx..cx + patch {
                let i = (y * width + x) * 4;
                if rgba[i + 3] >= 250 {
                    samples.extend_from_slice(&rgba[i..i + 3]);
                }
            }
        }
    }
    if samples.len() < 12 {
        // 四隅がほぼ透明な画像は「単色背景」とは扱わない（デコンタミネーションしない）
        return not_flat;
    }
    let mut medians = [0u8; 3];
    let mut spread_sum = 0.0f64;
    for (c, median_slot) in medians.iter_mut().enumerate() {
        let mut channel: Vec<u8> = samples.iter().skip(c).step_by(3).copied().collect();
        channel.sort_unstable();
        let median = channel[channel.len() / 2];
        *median_slot = median;
        let var_sum: f64 = channel
            .iter()
            .map(|&v| {
                let d = v as f64 - median as f64;
                d * d
            })
            .sum();
        spread_sum += (var_sum / channel.len() as f64).sqrt();
    }
    let spread = spread_sum / 3.0;
    FlatBackground {
        flat: spread <= FLAT_SPREAD_THRESHOLD,
        bg: medians,
        spread,
    }
}

// ------------------------------------------------------------
// α後処理: リマップ＋デコンタミネーション
// ------------------------------------------------------------

/// 低αを持ち上げずに切り捨てるリマップ（lo 以下は 0、hi 以上は 1、間は smoothstep）。
/// 原本: remapAlphaValue（lo / hi 既定は 0.05 / 0.95）。
pub fn remap_alpha_value(a: f64) -> f64 {
    remap_alpha_value_with(a, 0.05, 0.95)
}

/// 原本: remapAlphaValue（境界指定版）。
pub fn remap_alpha_value_with(a: f64, lo: f64, hi: f64) -> f64 {
    if a <= lo {
        return 0.0;
    }
    if a >= hi {
        return 1.0;
    }
    let t = (a - lo) / (hi - lo);
    t * t * (3.0 - 2.0 * t)
}

/// マスク（0..1 の f32 配列相当）を RGBA に適用する。
/// - α は remapAlphaValue で締め直す。
/// - 既存α（透過入力）とは乗算する（元の切り抜きを壊さない）。
/// - bg が与えられた画素（単色背景と判定できた場合）では、半透明画素の色から背景色を引き剥がす（fg = (rgb - (1-a)*bg) / a）＝ハロ除去。
///
/// rgba は破壊的に書き換える。mask の長さは作業解像度の画素数と一致させること。
/// 原本: applyMaskToRgba。
pub fn apply_mask_to_rgba(rgba: &mut [u8], mask: &[f32], bg: Option<[u8; 3]>) {
    for (p, &m) in mask.iter().enumerate() {
        let i = p * 4;
        if i + 3 >= rgba.len() {
            break;
        }
        let source_alpha = rgba[i + 3] as f64 / 255.0;
        let a = remap_alpha_value(m as f64) * source_alpha;
        if a <= 0.003 {
            rgba[i + 3] = 0;
            continue;
        }
        if a >= 0.999 {
            rgba[i + 3] = 255;
            continue;
        }
        if let Some(bg) = bg {
            for c in 0..3 {
                let fg = (rgba[i + c] as f64 - (1.0 - a) * bg[c] as f64) / a;
                rgba[i + c] = js_round(fg).clamp(0.0, 255.0) as u8;
            }
        }
        rgba[i + 3] = js_round(a * 255.0) as u8;
    }
}

// ------------------------------------------------------------
// エンコードのラダー（試行順序の計画）
// ------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GifAttempt {
    pub max_edge: u32,
    pub step: usize,
    pub colors: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickerGifAttempt {
    pub fit_edge: u32,
    pub step: usize,
    pub colors: u32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StickerStillAttempt {
    pub fit_edge: u32,
    pub colors: u32,
}

const GIF_FRAME_STEPS: [usize; 4] = [1, 2, 3, 4];
const GIF_COLOR_STEPS: [u32; 4] = [256, 128, 64, 32];

/// 絵文字アニメ GIF の試行順（寸法→間引き→色数の優先順リスト）。
/// 原本: emojiGifAttempts。
pub fn emoji_gif_attempts() -> Vec<GifAttempt> {
    let mut attempts = Vec::new();
    for max_edge in [128, 96, 80, 64, 48, 32] {
        for step in GIF_FRAME_STEPS {
            for colors in GIF_COLOR_STEPS {
                attempts.push(GifAttempt {
                    max_edge,
                    step,
                    colors,
                });
            }
        }
    }
    attempts
}

/// スタンプアニメ GIF の試行順（キャンバスは 320 固定、被写体フィットを落とす）。
/// 原本: stickerGifAttempts。
pub fn sticker_gif_attempts() -> Vec<StickerGifAttempt> {
    let mut attempts = Vec::new();
    for fit_edge in [320, 256, 192, 128, 96] {
        for step in GIF_FRAME_STEPS {
            for colors in GIF_COLOR_STEPS {
                attempts.push(StickerGifAttempt {
                    fit_edge,
                    step,
                    colors,
                });
            }
        }
    }
    attempts
}

/// 静止画スタンプの試行順（被写体スケール×量子化色数。0 は無劣化 PNG）。
/// 原本: stickerStillAttempts。
pub fn sticker_still_attempts() -> Vec<StickerStillAttempt> {
    let mut attempts = vec![StickerStillAttempt {
        fit_edge: 320,
        colors: 0,
    }];
    for fit_edge in [320, 256, 192, 128, 96] {
        for colors in [256, 128, 64, 32] {
            attempts.push(StickerStillAttempt { fit_edge, colors });
        }
    }
    attempts
}

/// 静止画絵文字の試行順（寸法は固定で量子化だけ落とす。0 は無劣化 PNG）。
/// 原本: emojiStillAttempts（colors の列だけを返す）。
pub fn emoji_still_attempts() -> Vec<u32> {
    vec![0, 256, 128, 64, 32, 16]
}

/// bot 側の _fmt_bytes と同じ表記。原本: formatBytes。
pub fn format_bytes(n: f64) -> String {
    if n >= 1024.0 * 1024.0 {
        format!("{:.1} MB", n / (1024.0 * 1024.0))
    } else if n >= 10.0 * 1024.0 {
        format!("{} KB", js_round(n / 1024.0) as i64)
    } else {
        format!("{:.1} KB", n / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_and_fit() {
        assert_eq!(input_guard_error(MAX_INPUT_BYTES, 10, 10), None);
        assert!(input_guard_error(MAX_INPUT_BYTES + 1, 10, 10)
            .unwrap()
            .contains("25MB"));
        assert!(input_guard_error(1, 8000, 8000).is_some());
        assert_eq!(input_guard_error(1, 0, 999_999), None);
        assert_eq!(
            fit_within(1000, 500, 512),
            Dimensions {
                width: 512,
                height: 256
            }
        );
        assert_eq!(
            fit_within(100, 50, 512),
            Dimensions {
                width: 100,
                height: 50
            }
        );
        let p = sticker_placement_default(640, 320);
        assert_eq!((p.width, p.height, p.x, p.y), (320, 160, 0, 80));
    }

    #[test]
    fn frame_sampling() {
        let durations: Vec<f64> = (0..120).map(|_| 10.0).collect();
        let plan = plan_frame_sampling(&durations, 60);
        assert!(plan.sampled);
        assert_eq!(plan.indices.len(), 60);
        assert_eq!(plan.indices[1], 2);
        assert!(plan.durations.iter().all(|&d| d == 20.0));
        let small = plan_frame_sampling(&[10.0, 20.0], 60);
        assert!(!small.sampled);
        let stepped = step_durations(&[10.0, 10.0, 10.0, 10.0, 10.0], 2);
        assert_eq!(stepped.indices, vec![0, 2, 4]);
        assert_eq!(stepped.durations, vec![20.0, 20.0, 10.0]);
    }

    #[test]
    fn flat_background_detection() {
        // 16x16 の単色（不透明）画像。
        let mut rgba = vec![0u8; 16 * 16 * 4];
        let (pixels, _) = rgba.as_chunks_mut::<4>();
        for px in pixels {
            *px = [200, 100, 50, 255];
        }
        let flat = detect_flat_background(&rgba, 16, 16);
        assert!(flat.flat);
        assert_eq!(flat.bg, [200, 100, 50]);
        assert_eq!(flat.spread, 0.0);
        // 四隅が透明なら単色扱いしない。
        let clear = vec![0u8; 16 * 16 * 4];
        let not_flat = detect_flat_background(&clear, 16, 16);
        assert!(!not_flat.flat);
        assert!(not_flat.spread.is_infinite());
    }

    #[test]
    fn alpha_remap_and_apply() {
        assert_eq!(remap_alpha_value(0.05), 0.0);
        assert_eq!(remap_alpha_value(0.95), 1.0);
        assert!((remap_alpha_value(0.5) - 0.5).abs() < 1e-9);
        // 不透明入力・中間マスク・背景あり: fg = (rgb - (1-a)*bg)/a
        let mut rgba = vec![100u8, 100, 100, 255];
        apply_mask_to_rgba(&mut rgba, &[0.5], Some([0, 0, 0]));
        assert_eq!(rgba[3], 128); // round(0.5 * 255) = 128（JS Math.round は .5 を切り上げ）
        assert_eq!(rgba[0], 200);
        // マスク 0 は完全透過に倒す（RGB はそのまま）。
        let mut rgba2 = vec![10u8, 20, 30, 255];
        apply_mask_to_rgba(&mut rgba2, &[0.0], None);
        assert_eq!(rgba2, vec![10, 20, 30, 0]);
    }

    #[test]
    fn ladders_and_format() {
        assert_eq!(emoji_gif_attempts().len(), 6 * 4 * 4);
        assert_eq!(sticker_gif_attempts().len(), 5 * 4 * 4);
        assert_eq!(sticker_still_attempts().len(), 21);
        assert_eq!(sticker_still_attempts()[0].colors, 0);
        assert_eq!(emoji_still_attempts(), vec![0, 256, 128, 64, 32, 16]);
        assert_eq!(format_bytes(2.0 * 1024.0 * 1024.0), "2.0 MB");
        assert_eq!(format_bytes(20.0 * 1024.0), "20 KB");
        assert_eq!(format_bytes(1024.0), "1.0 KB");
        assert_eq!(purpose_budget(BgCutPurpose::Emoji), 256 * 1024);
        assert_eq!(
            purpose_filename(BgCutPurpose::Sticker, BgCutFormat::Gif),
            "sticker.gif"
        );
    }
}
