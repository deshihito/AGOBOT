//! bgcut の画像コーデック（原本の gifenc / gifuct-js / UPNG 相当）。
//!
//! 量子化はメディアンカット（gifenc・UPNG と同じ方式の再現で、パレットの
//! 中身そのものは実装依存）。GIF の読み書きは gif クレート、PNG は
//! png クレートを使う。作業フレームの合成（disposal 処理）は原本
//! BgCutClient の decodeGif と同じ手順。

use std::borrow::Cow;
use std::collections::HashMap;

/// 作業フレーム（RGBA、作業解像度）。
#[derive(Clone)]
pub struct WorkFrame {
    pub data: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// 表示時間（ミリ秒）。静止画は 0。
    pub duration: u32,
}

// ------------------------------------------------------------
// メディアンカット量子化
// ------------------------------------------------------------

/// 重み付きメディアンカット。entries は (色, 出現数)。
/// 戻り値は重み付き平均色のパレット（最大 max_colors 色）。
fn median_cut<const N: usize>(entries: Vec<([u8; N], u32)>, max_colors: usize) -> Vec<[u8; N]> {
    if entries.is_empty() || max_colors == 0 {
        return Vec::new();
    }
    if entries.len() <= max_colors {
        let mut palette: Vec<[u8; N]> = entries.iter().map(|(c, _)| *c).collect();
        palette.sort();
        return palette;
    }
    let mut boxes: Vec<Vec<([u8; N], u32)>> = vec![entries];
    while boxes.len() < max_colors {
        // 最も色域の広い箱を選ぶ。
        let mut best: Option<(usize, usize, u32)> = None; // (box idx, channel, range)
        for (bi, b) in boxes.iter().enumerate() {
            if b.len() < 2 {
                continue;
            }
            for c in 0..N {
                let min = b.iter().map(|(col, _)| col[c]).min().unwrap_or(0) as u32;
                let max = b.iter().map(|(col, _)| col[c]).max().unwrap_or(0) as u32;
                let range = max - min;
                if best.map(|(_, _, r)| range > r).unwrap_or(true) && range > 0 {
                    best = Some((bi, c, range));
                }
            }
        }
        let Some((bi, channel, _)) = best else { break };
        let mut b = boxes.remove(bi);
        b.sort_by_key(|(col, _)| col[channel]);
        let total: u64 = b.iter().map(|(_, n)| *n as u64).sum();
        let mut acc = 0u64;
        let mut split = b.len() - 1;
        for (i, (_, n)) in b.iter().enumerate() {
            acc += *n as u64;
            if acc >= total / 2 {
                split = i + 1;
                break;
            }
        }
        let right = b.split_off(split.min(b.len() - 1).max(1));
        boxes.push(b);
        boxes.push(right);
    }
    boxes
        .iter()
        .map(|b| {
            let total: u64 = b.iter().map(|(_, n)| *n as u64).sum();
            let mut out = [0u8; N];
            for c in 0..N {
                let sum: u64 = b.iter().map(|(col, n)| col[c] as u64 * *n as u64).sum();
                out[c] = (sum / total.max(1)) as u8;
            }
            out
        })
        .collect()
}

fn nearest<const N: usize>(palette: &[[u8; N]], color: &[u8; N]) -> usize {
    let mut best = 0usize;
    let mut best_dist = i64::MAX;
    for (i, p) in palette.iter().enumerate() {
        let mut dist = 0i64;
        for c in 0..N {
            let d = p[c] as i64 - color[c] as i64;
            dist += d * d;
        }
        if dist < best_dist {
            best_dist = dist;
            best = i;
        }
    }
    best
}

// ------------------------------------------------------------
// PNG（UPNG 相当: colors=0 は無劣化 RGBA、>0 はパレット＋tRNS）
// ------------------------------------------------------------

pub fn encode_png(rgba: &[u8], width: u32, height: u32, colors: usize) -> Vec<u8> {
    let mut out = Vec::new();
    if colors == 0 {
        let mut encoder = png::Encoder::new(&mut out, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        if let Ok(mut writer) = encoder.write_header() {
            let _ = writer.write_image_data(rgba);
            let _ = writer.finish();
        }
        return out;
    }
    // RGBA ヒストグラム → メディアンカット。
    let mut hist: HashMap<[u8; 4], u32> = HashMap::new();
    for px in rgba.as_chunks::<4>().0 {
        *hist.entry([px[0], px[1], px[2], px[3]]).or_default() += 1;
    }
    let palette = median_cut(hist.into_iter().collect(), colors);
    let palette_rgb: Vec<u8> = palette.iter().flat_map(|c| [c[0], c[1], c[2]]).collect();
    let trns: Vec<u8> = palette.iter().map(|c| c[3]).collect();
    let mut cache: HashMap<[u8; 4], u8> = HashMap::new();
    let mut indices = Vec::with_capacity(rgba.len() / 4);
    for px in rgba.as_chunks::<4>().0 {
        let key = [px[0], px[1], px[2], px[3]];
        let idx = *cache
            .entry(key)
            .or_insert_with(|| nearest(&palette, &key) as u8);
        indices.push(idx);
    }
    let mut encoder = png::Encoder::new(&mut out, width, height);
    encoder.set_color(png::ColorType::Indexed);
    encoder.set_depth(png::BitDepth::Eight);
    encoder.set_palette(Cow::Owned(palette_rgb));
    encoder.set_trns(Cow::Owned(trns));
    if let Ok(mut writer) = encoder.write_header() {
        let _ = writer.write_image_data(&indices);
        let _ = writer.finish();
    }
    out
}

// ------------------------------------------------------------
// GIF（gifenc 相当: パレット量子化＋透過インデックス）
// ------------------------------------------------------------

/// 1フレームを量子化して (パレットRGB, インデックス列) を作る。
/// インデックス 0 は透過専用（α<128 の画素）。
fn quantize_frame_gif(rgba: &[u8], colors: usize) -> (Vec<u8>, Vec<u8>) {
    let mut hist: HashMap<[u8; 3], u32> = HashMap::new();
    for px in rgba.as_chunks::<4>().0 {
        if px[3] >= 128 {
            *hist.entry([px[0], px[1], px[2]]).or_default() += 1;
        }
    }
    let color_slots = colors.saturating_sub(1).max(1);
    let palette_colors = median_cut(hist.into_iter().collect(), color_slots);
    let mut palette_rgb = vec![0u8, 0, 0];
    for c in &palette_colors {
        palette_rgb.extend_from_slice(c);
    }
    let mut cache: HashMap<[u8; 3], u8> = HashMap::new();
    let mut indices = Vec::with_capacity(rgba.len() / 4);
    for px in rgba.as_chunks::<4>().0 {
        if px[3] < 128 {
            indices.push(0);
            continue;
        }
        let key = [px[0], px[1], px[2]];
        let idx = *cache
            .entry(key)
            .or_insert_with(|| (nearest(&palette_colors, &key) + 1) as u8);
        indices.push(idx);
    }
    (palette_rgb, indices)
}

/// フレーム列をアニメ GIF にする（無限ループ、原本 gifenc と同じ）。
pub fn encode_gif(frames: &[WorkFrame], colors: usize) -> Vec<u8> {
    let mut out = Vec::new();
    if frames.is_empty() {
        return out;
    }
    let (width, height) = (frames[0].width as u16, frames[0].height as u16);
    let mut encoder = match gif::Encoder::new(&mut out, width, height, &[]) {
        Ok(e) => e,
        Err(_) => return Vec::new(),
    };
    let _ = encoder.set_repeat(gif::Repeat::Infinite);
    for frame in frames {
        let (palette, indices) = quantize_frame_gif(&frame.data, colors);
        let gif_frame = gif::Frame {
            width: frame.width as u16,
            height: frame.height as u16,
            delay: (frame.duration / 10).min(u16::MAX as u32) as u16,
            palette: Some(palette),
            transparent: Some(0),
            buffer: Cow::Owned(indices),
            ..gif::Frame::default()
        };
        let _ = encoder.write_frame(&gif_frame);
    }
    drop(encoder);
    out
}

// ------------------------------------------------------------
// GIF 読み取り（gifuct-js の decompressFrames ＋合成 相当）
// ------------------------------------------------------------

pub struct DecodedGif {
    pub frames: Vec<WorkFrame>,
    pub width: u32,
    pub height: u32,
}

fn blend_over(dst: &mut [u8], di: usize, src: &[u8], si: usize) {
    let sa = src[si + 3] as f64 / 255.0;
    if sa <= 0.0 {
        return;
    }
    if sa >= 1.0 {
        dst[di..di + 4].copy_from_slice(&src[si..si + 4]);
        return;
    }
    let da = dst[di + 3] as f64 / 255.0;
    let out_a = sa + da * (1.0 - sa);
    if out_a <= 0.0 {
        dst[di..di + 4].copy_from_slice(&[0, 0, 0, 0]);
        return;
    }
    for c in 0..3 {
        let v = (src[si + c] as f64 * sa + dst[di + c] as f64 * da * (1.0 - sa)) / out_a;
        dst[di + c] = v.round() as u8;
    }
    dst[di + 3] = (out_a * 255.0).round() as u8;
}

pub fn decode_gif(bytes: &[u8]) -> Result<DecodedGif, String> {
    let mut options = gif::DecodeOptions::new();
    options.set_color_output(gif::ColorOutput::RGBA);
    let mut decoder = options
        .read_info(std::io::Cursor::new(bytes))
        .map_err(|_| "GIF のフレームを読み取れませんでした。".to_string())?;
    let width = decoder.width() as u32;
    let height = decoder.height() as u32;
    let mut canvas = vec![0u8; (width * height * 4) as usize];
    let mut snapshot: Option<Vec<u8>> = None;
    let mut prev: Option<(gif::DisposalMethod, u32, u32, u32, u32)> = None;
    let mut frames = Vec::new();
    while let Some(frame) = decoder
        .read_next_frame()
        .map_err(|_| "GIF のフレームを読み取れませんでした。".to_string())?
    {
        if let Some((dispose, px, py, pw, ph)) = prev.take() {
            match dispose {
                gif::DisposalMethod::Background => {
                    for y in py..(py + ph).min(height) {
                        for x in px..(px + pw).min(width) {
                            let i = ((y * width + x) * 4) as usize;
                            canvas[i..i + 4].copy_from_slice(&[0, 0, 0, 0]);
                        }
                    }
                }
                gif::DisposalMethod::Previous => {
                    if let Some(snap) = &snapshot {
                        canvas.copy_from_slice(snap);
                    }
                }
                _ => {}
            }
        }
        if frame.dispose == gif::DisposalMethod::Previous {
            snapshot = Some(canvas.clone());
        }
        let (fx, fy) = (frame.left as u32, frame.top as u32);
        let (fw, fh) = (frame.width as u32, frame.height as u32);
        for y in 0..fh {
            for x in 0..fw {
                let (cx, cy) = (fx + x, fy + y);
                if cx >= width || cy >= height {
                    continue;
                }
                let si = ((y * fw + x) * 4) as usize;
                let di = ((cy * width + cx) * 4) as usize;
                if si + 4 <= frame.buffer.len() {
                    blend_over(&mut canvas, di, &frame.buffer, si);
                }
            }
        }
        let duration = {
            let ms = frame.delay as u32 * 10;
            if ms == 0 {
                100
            } else {
                ms.max(20)
            }
        };
        frames.push(WorkFrame {
            data: canvas.clone(),
            width,
            height,
            duration,
        });
        prev = Some((frame.dispose, fx, fy, fw, fh));
    }
    if frames.is_empty() {
        return Err("GIF のフレームを読み取れませんでした。".to_string());
    }
    Ok(DecodedGif {
        frames,
        width,
        height,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn solid_frame(r: u8, g: u8, b: u8, duration: u32) -> WorkFrame {
        let mut data = Vec::new();
        for _ in 0..(4 * 4) {
            data.extend_from_slice(&[r, g, b, 255]);
        }
        WorkFrame {
            data,
            width: 4,
            height: 4,
            duration,
        }
    }

    #[test]
    fn gif_roundtrip() {
        let frames = vec![solid_frame(255, 0, 0, 100), solid_frame(0, 0, 255, 200)];
        let bytes = encode_gif(&frames, 256);
        assert_eq!(&bytes[0..3], b"GIF");
        let decoded = decode_gif(&bytes).expect("decode");
        assert_eq!(decoded.frames.len(), 2);
        assert_eq!(decoded.frames[0].data[0..4], [255, 0, 0, 255]);
        assert_eq!(decoded.frames[1].data[0..4], [0, 0, 255, 255]);
        assert_eq!(decoded.frames[0].duration, 100);
        assert_eq!(decoded.frames[1].duration, 200);
    }

    #[test]
    fn png_lossless_roundtrip_header() {
        let frame = solid_frame(10, 20, 30, 0);
        let bytes = encode_png(&frame.data, 4, 4, 0);
        assert_eq!(&bytes[1..4], b"PNG");
        // パレット版も PNG として書ける。
        let bytes = encode_png(&frame.data, 4, 4, 16);
        assert_eq!(&bytes[1..4], b"PNG");
        assert!(bytes.len() > 30);
    }

    #[test]
    fn median_cut_caps_colors() {
        let entries: Vec<([u8; 3], u32)> = (0..100u8)
            .map(|i| ([i, i.wrapping_mul(2), i.wrapping_mul(3)], 1))
            .collect();
        let palette = median_cut(entries, 8);
        assert!(palette.len() <= 8);
        assert!(!palette.is_empty());
    }
}
