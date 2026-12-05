//! 背景透過の純粋ロジック（原本: web/lib/bgcut/bgcut-core.ts）。
//! サーバー側 weblib/bgcut_core.rs と同じ規則だが、クライアントクレートは
//! 独立のためこちらにも持つ。寸法・上限・α後処理・単色背景検出・
//! フレーム間引きとエンコードラダーの計画だけを置く。

pub const MAX_INPUT_BYTES: usize = 25 * 1024 * 1024;
pub const MAX_INPUT_PIXELS: u64 = 60_000_000;
pub const WORK_MAX_EDGE: u32 = 512;
pub const MODEL_INPUT_SIZE: u32 = 320;
pub const MAX_REMOVAL_FRAMES: usize = 60;

pub const EMOJI_MAX_BYTES: usize = 256 * 1024;
pub const EMOJI_MAX_EDGE: u32 = 128;
pub const STICKER_MAX_BYTES: usize = 512 * 1024;
pub const STICKER_SIZE: u32 = 320;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Purpose {
    Emoji,
    Sticker,
}

impl Purpose {
    pub fn parse(s: &str) -> Option<Purpose> {
        match s {
            "emoji" => Some(Purpose::Emoji),
            "sticker" => Some(Purpose::Sticker),
            _ => None,
        }
    }
    pub fn as_str(&self) -> &'static str {
        match self {
            Purpose::Emoji => "emoji",
            Purpose::Sticker => "sticker",
        }
    }
}

pub fn purpose_budget(purpose: Purpose) -> usize {
    match purpose {
        Purpose::Emoji => EMOJI_MAX_BYTES,
        Purpose::Sticker => STICKER_MAX_BYTES,
    }
}

pub fn purpose_filename(purpose: Purpose, format: &str) -> String {
    format!("{}.{}", purpose.as_str(), format.to_lowercase())
}

/// 入力ガード。問題があればユーザー向け文面、無ければ None。
pub fn input_guard_error(bytes: usize, width: u32, height: u32) -> Option<String> {
    if bytes > MAX_INPUT_BYTES {
        return Some(format!(
            "ファイルが大きすぎます（上限 {}MB）。",
            MAX_INPUT_BYTES / (1024 * 1024)
        ));
    }
    if width > 0 && height > 0 && (width as u64) * (height as u64) > MAX_INPUT_PIXELS {
        return Some("画像の画素数が大きすぎます（上限 6000万画素）。".to_string());
    }
    None
}

/// アスペクトを保って maxEdge 以下に収める（拡大はしない）。
pub fn fit_within(width: u32, height: u32, max_edge: u32) -> (u32, u32) {
    let scale = (max_edge as f64 / width.max(height) as f64).min(1.0);
    (
        ((width as f64 * scale).round() as u32).max(1),
        ((height as f64 * scale).round() as u32).max(1),
    )
}

/// スタンプ用: canvas（320×320）に被写体を歪ませず中央配置する寸法と位置。
pub fn sticker_placement(width: u32, height: u32, fit_edge: u32) -> (u32, u32, u32, u32) {
    let canvas = STICKER_SIZE;
    let scale = (fit_edge as f64 / width as f64).min(fit_edge as f64 / height as f64);
    let w = ((width as f64 * scale).round() as u32).max(1);
    let h = ((height as f64 * scale).round() as u32).max(1);
    (w, h, (canvas - w) / 2, (canvas - h) / 2)
}

/// フレーム間引き計画（等間隔に最大 maxFrames 枚、落とした分の時間は合算）。
pub fn plan_frame_sampling(durations: &[u32], max_frames: usize) -> (Vec<usize>, Vec<u32>, bool) {
    let n = durations.len();
    if n <= max_frames {
        return ((0..n).collect(), durations.to_vec(), false);
    }
    let indices: Vec<usize> = (0..max_frames).map(|i| (i * n) / max_frames).collect();
    let mut merged = Vec::with_capacity(max_frames);
    for k in 0..indices.len() {
        let start = indices[k];
        let end = if k + 1 < indices.len() {
            indices[k + 1]
        } else {
            n
        };
        merged.push(durations[start..end].iter().sum());
    }
    (indices, merged, true)
}

/// step 本ごとに1枚残す追加の間引き。duration は合算する。
pub fn step_durations(durations: &[u32], step: usize) -> (Vec<usize>, Vec<u32>) {
    if step <= 1 {
        return ((0..durations.len()).collect(), durations.to_vec());
    }
    let mut indices = Vec::new();
    let mut merged = Vec::new();
    let mut i = 0;
    while i < durations.len() {
        indices.push(i);
        merged.push(durations[i..(i + step).min(durations.len())].iter().sum());
        i += step;
    }
    (indices, merged)
}

/// 単色背景の検出結果（spread は原本の型に合わせて保持する）。
pub struct FlatBackground {
    pub flat: bool,
    pub bg: [u8; 3],
    #[allow(dead_code)]
    pub spread: f64,
}

const FLAT_SPREAD_THRESHOLD: f64 = 8.0;

/// 四隅サンプリングで単色背景を推定する（原本 detectFlatBackground）。
pub fn detect_flat_background(rgba: &[u8], width: u32, height: u32) -> FlatBackground {
    let patch = (width.min(height) / 2).clamp(1, 16);
    let corners = [
        (0, 0),
        (width - patch, 0),
        (0, height - patch),
        (width - patch, height - patch),
    ];
    let mut samples: Vec<f64> = Vec::new();
    for (cx, cy) in corners {
        for y in cy..cy + patch {
            for x in cx..cx + patch {
                let i = ((y * width + x) * 4) as usize;
                if rgba[i + 3] >= 250 {
                    samples.push(rgba[i] as f64);
                    samples.push(rgba[i + 1] as f64);
                    samples.push(rgba[i + 2] as f64);
                }
            }
        }
    }
    if samples.len() < 12 {
        return FlatBackground {
            flat: false,
            bg: [0, 0, 0],
            spread: f64::INFINITY,
        };
    }
    let mut medians = [0f64; 3];
    let mut spread_sum = 0.0;
    for (c, slot) in medians.iter_mut().enumerate() {
        let mut channel: Vec<f64> = samples.iter().skip(c).step_by(3).copied().collect();
        channel.sort_by(|a, b| a.partial_cmp(b).expect("no NaN"));
        let median = channel[channel.len() / 2];
        *slot = median;
        let var_sum: f64 = channel.iter().map(|v| (v - median) * (v - median)).sum();
        spread_sum += (var_sum / channel.len() as f64).sqrt();
    }
    let spread = spread_sum / 3.0;
    FlatBackground {
        flat: spread <= FLAT_SPREAD_THRESHOLD,
        bg: [medians[0] as u8, medians[1] as u8, medians[2] as u8],
        spread,
    }
}

/// 低αを持ち上げずに切り捨てるリマップ（lo 以下は 0、hi 以上は 1、間は smoothstep）。
pub fn remap_alpha_value(a: f64) -> f64 {
    let (lo, hi) = (0.05, 0.95);
    if a <= lo {
        return 0.0;
    }
    if a >= hi {
        return 1.0;
    }
    let t = (a - lo) / (hi - lo);
    t * t * (3.0 - 2.0 * t)
}

/// マスク（0..1）を RGBA に適用する（原本 applyMaskToRgba）。
/// bg がある画素では半透明画素から背景色を引き剥がす（ハロ除去）。
pub fn apply_mask_to_rgba(rgba: &mut [u8], mask: &[f32], bg: Option<[u8; 3]>) {
    for (p, m) in mask.iter().enumerate() {
        let i = p * 4;
        let source_alpha = rgba[i + 3] as f64 / 255.0;
        let a = remap_alpha_value(*m as f64) * source_alpha;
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
                rgba[i + c] = fg.round().clamp(0.0, 255.0) as u8;
            }
        }
        rgba[i + 3] = (a * 255.0).round() as u8;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GifAttempt {
    pub max_edge: u32,
    pub step: usize,
    pub colors: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StickerGifAttempt {
    pub fit_edge: u32,
    pub step: usize,
    pub colors: usize,
}

const GIF_FRAME_STEPS: [usize; 4] = [1, 2, 3, 4];
const GIF_COLOR_STEPS: [usize; 4] = [256, 128, 64, 32];

/// 絵文字アニメ GIF の試行順。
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

/// スタンプアニメ GIF の試行順。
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

/// 静止画スタンプの試行順（0 は無劣化 PNG）。
pub fn sticker_still_attempts() -> Vec<(u32, usize)> {
    let mut attempts = vec![(320, 0)];
    for fit_edge in [320, 256, 192, 128, 96] {
        for colors in [256, 128, 64, 32] {
            attempts.push((fit_edge, colors));
        }
    }
    attempts
}

/// 静止画絵文字の試行順（0 は無劣化 PNG）。
pub fn emoji_still_attempts() -> Vec<usize> {
    vec![0, 256, 128, 64, 32, 16]
}

/// bot 側の _fmt_bytes と同じ表記（原本 formatBytes）。
pub fn format_bytes(n: usize) -> String {
    if n >= 1024 * 1024 {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    } else if n >= 10 * 1024 {
        format!("{} KB", (n as f64 / 1024.0).round() as i64)
    } else {
        format!("{:.1} KB", n as f64 / 1024.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn guard_rules() {
        assert!(input_guard_error(MAX_INPUT_BYTES + 1, 10, 10)
            .unwrap()
            .contains("25MB"));
        assert!(input_guard_error(1, 8000, 8000)
            .unwrap()
            .contains("6000万画素"));
        assert!(input_guard_error(1, 100, 100).is_none());
    }

    #[test]
    fn fit_and_placement() {
        assert_eq!(fit_within(1000, 500, 512), (512, 256));
        assert_eq!(fit_within(100, 50, 512), (100, 50));
        assert_eq!(sticker_placement(640, 320, 320), (320, 160, 0, 80));
        assert_eq!(sticker_placement(100, 100, 320), (320, 320, 0, 0));
    }

    #[test]
    fn sampling_merges_durations() {
        let durations = vec![100u32; 120];
        let (indices, merged, sampled) = plan_frame_sampling(&durations, 60);
        assert!(sampled);
        assert_eq!(indices.len(), 60);
        assert_eq!(merged.iter().sum::<u32>(), 12000);
        let (indices, merged, sampled) = plan_frame_sampling(&[100, 100], 60);
        assert!(!sampled);
        assert_eq!(indices, vec![0, 1]);
        assert_eq!(merged, vec![100, 100]);
        let (indices, merged) = step_durations(&[10, 20, 30, 40, 50], 2);
        assert_eq!(indices, vec![0, 2, 4]);
        assert_eq!(merged, vec![30, 70, 50]);
    }

    #[test]
    fn remap_curve() {
        assert_eq!(remap_alpha_value(0.05), 0.0);
        assert_eq!(remap_alpha_value(0.95), 1.0);
        assert!((remap_alpha_value(0.5) - 0.5).abs() < 1e-9);
        assert_eq!(remap_alpha_value(0.0), 0.0);
        assert_eq!(remap_alpha_value(1.0), 1.0);
    }

    #[test]
    fn flat_detection() {
        // 全面不透明な単色 → flat。
        let mut rgba = vec![0u8; 32 * 32 * 4];
        for i in 0..32 * 32 {
            rgba[i * 4] = 200;
            rgba[i * 4 + 1] = 210;
            rgba[i * 4 + 2] = 220;
            rgba[i * 4 + 3] = 255;
        }
        let flat = detect_flat_background(&rgba, 32, 32);
        assert!(flat.flat);
        assert_eq!(flat.bg, [200, 210, 220]);
        // 四隅がすべて透明 → サンプル不足で flat ではない。
        let mut rgba2 = vec![0u8; 32 * 32 * 4];
        for i in 0..32 * 32 {
            rgba2[i * 4 + 3] = 255;
        }
        for (cx, cy) in [(0usize, 0usize), (16, 0), (0, 16), (16, 16)] {
            for y in cy..cy + 16 {
                for x in cx..cx + 16 {
                    rgba2[(y * 32 + x) * 4 + 3] = 0;
                }
            }
        }
        assert!(!detect_flat_background(&rgba2, 32, 32).flat);
    }

    #[test]
    fn mask_application() {
        // マスク 0 → 透明化。マスク 1 → 不透明維持。
        let mut rgba = vec![100, 150, 200, 255, 100, 150, 200, 255];
        apply_mask_to_rgba(&mut rgba, &[0.0, 1.0], None);
        assert_eq!(rgba[3], 0);
        assert_eq!(rgba[7], 255);
        // 半透明＋背景色ありはデコンタミネーションされる。
        let mut rgba = vec![150, 150, 150, 255];
        apply_mask_to_rgba(&mut rgba, &[0.5], Some([100, 100, 100]));
        // a = remap(0.5)=0.5 → fg = (150 - 0.5*100)/0.5 = 200
        assert_eq!(rgba[0], 200);
        assert_eq!(rgba[3], 128);
    }

    #[test]
    fn ladders() {
        assert_eq!(emoji_gif_attempts().len(), 6 * 4 * 4);
        assert_eq!(
            emoji_gif_attempts()[0],
            GifAttempt {
                max_edge: 128,
                step: 1,
                colors: 256
            }
        );
        assert_eq!(sticker_gif_attempts().len(), 5 * 4 * 4);
        assert_eq!(sticker_still_attempts().len(), 1 + 5 * 4);
        assert_eq!(sticker_still_attempts()[0], (320, 0));
        assert_eq!(emoji_still_attempts(), vec![0, 256, 128, 64, 32, 16]);
        assert_eq!(format_bytes(2048), "2.0 KB");
        assert_eq!(format_bytes(20 * 1024), "20 KB");
        assert_eq!(format_bytes(3 * 1024 * 1024), "3.0 MB");
        assert_eq!(purpose_filename(Purpose::Emoji, "PNG"), "emoji.png");
        assert_eq!(purpose_budget(Purpose::Sticker), 512 * 1024);
    }
}
