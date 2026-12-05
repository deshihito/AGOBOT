//! 背景透過の処理ページ（原本: web/app/bgcut/[token]/BgCutClient.tsx）。
//!
//! 画像/GIF の受け取り → ONNX Runtime Web（WASM）で背景除去 → α後処理 →
//! 用途別エンコード → プレビュー／ダウンロード／Discord 投稿をブラウザ内で
//! 行う。純粋ロジックは bgcut_core.rs、量子化と GIF/PNG の読み書きは
//! bgcut_encode.rs。
//!
//! ONNX Runtime Web は原本では npm パッケージをバンドルして使うが、移植版は
//! 実行時資産（/ort/ort.web.min.mjs と /models/*.onnx、原本の配備でも
//! リポ外から置かれる）を動的 import で読み込む。資産が無い環境では原本と
//! 同じくモデル読み込みエラーになる。

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::{Array, Float32Array, Function, Object, Promise, Reflect, Uint8Array};
use serde_json::json;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    Blob, CanvasRenderingContext2d, DragEvent, Element, Event, File, FormData, HtmlCanvasElement,
    HtmlImageElement, HtmlInputElement, ImageBitmap, ImageData, RequestInit, Response, Url,
};

use crate::bgcut_core::{
    apply_mask_to_rgba, detect_flat_background, emoji_gif_attempts, emoji_still_attempts,
    fit_within, format_bytes, input_guard_error, plan_frame_sampling, purpose_budget,
    purpose_filename, step_durations, sticker_gif_attempts, sticker_placement,
    sticker_still_attempts, Purpose, EMOJI_MAX_EDGE, MAX_REMOVAL_FRAMES, MODEL_INPUT_SIZE,
    STICKER_SIZE, WORK_MAX_EDGE,
};
use crate::bgcut_encode::{decode_gif, encode_gif, encode_png, WorkFrame};
use crate::util::{document, esc_html, fetch_json, query, script_json, window};

const MODEL_PREFERENCE: [&str; 2] = ["silueta", "u2netp"];
const TIME_BUDGET_MS: f64 = 90_000.0;

#[derive(Clone)]
struct Processed {
    bytes: Vec<u8>,
    filename: String,
    format: &'static str,
    width: u32,
    height: u32,
    notes: Vec<String>,
    preview_url: String,
}

#[derive(Clone, PartialEq)]
enum Phase {
    Idle,
    Busy {
        stage: String,
        done: u32,
        total: u32,
    },
    Done,
    Error(String),
}

#[derive(Clone, Copy, PartialEq)]
enum PostState {
    None,
    Sending,
    Sent,
    Failed,
}

#[derive(Clone)]
struct OrtSession {
    ort: JsValue,
    session: JsValue,
    model: String,
}

struct BgState {
    token: String,
    purpose: Purpose,
    phase: Phase,
    result: Option<Processed>,
    model_note: String,
    post: PostState,
    drag_over: bool,
    session: Option<OrtSession>,
    source: Option<(usize, u32, u32)>, // (bytes, width, height)
}

impl BgState {
    fn busy(&self) -> bool {
        matches!(self.phase, Phase::Busy { .. })
    }
}

// ------------------------------------------------------------
// Canvas 補助
// ------------------------------------------------------------

fn make_canvas(width: u32, height: u32) -> HtmlCanvasElement {
    let canvas: HtmlCanvasElement = document()
        .create_element("canvas")
        .expect("canvas")
        .dyn_into()
        .expect("canvas");
    canvas.set_width(width);
    canvas.set_height(height);
    canvas
}

fn ctx2d(canvas: &HtmlCanvasElement) -> CanvasRenderingContext2d {
    let opts = Object::new();
    let _ = Reflect::set(&opts, &"willReadFrequently".into(), &JsValue::TRUE);
    canvas
        .get_context_with_context_options("2d", &opts)
        .ok()
        .flatten()
        .and_then(|v| v.dyn_into().ok())
        .expect("2d context")
}

fn canvas_image_data(canvas: &HtmlCanvasElement) -> ImageData {
    ctx2d(canvas)
        .get_image_data(0.0, 0.0, canvas.width() as f64, canvas.height() as f64)
        .expect("get_image_data")
}

fn image_data_from_rgba(data: &[u8], width: u32, height: u32) -> ImageData {
    ImageData::new_with_u8_clamped_array_and_sh(wasm_bindgen::Clamped(data), width, height)
        .expect("ImageData")
}

fn image_data_to_canvas(data: &ImageData) -> HtmlCanvasElement {
    let canvas = make_canvas(data.width(), data.height());
    let _ = ctx2d(&canvas).put_image_data(data, 0.0, 0.0);
    canvas
}

/// ImageData を目標サイズへ描き直して新しい ImageData を返す（原本 resizeImageData）。
fn resize_image_data(data: &ImageData, width: u32, height: u32) -> ImageData {
    if data.width() == width && data.height() == height {
        return data.clone();
    }
    let out = make_canvas(width, height);
    let ctx = ctx2d(&out);
    ctx.set_image_smoothing_enabled(true);
    // imageSmoothingQuality = "high"（web-sys に型付き API が無いため Reflect）。
    let _ = Reflect::set(
        &ctx,
        &"imageSmoothingQuality".into(),
        &JsValue::from_str("high"),
    );
    let src = image_data_to_canvas(data);
    let _ = ctx.draw_image_with_html_canvas_element_and_dw_and_dh(
        &src,
        0.0,
        0.0,
        width as f64,
        height as f64,
    );
    canvas_image_data(&out)
}

fn rgba_of(data: &ImageData) -> Vec<u8> {
    data.data().to_vec()
}

// ------------------------------------------------------------
// モデル入力テンソル（純粋部分）
// ------------------------------------------------------------

/// 320×320 RGBA を CHW・ImageNet 正規化テンソルへ（原本 toModelTensor）。
pub fn tensor_from_rgba_320(rgba: &[u8]) -> Vec<f32> {
    let size = (MODEL_INPUT_SIZE * MODEL_INPUT_SIZE) as usize;
    let mean = [0.485f32, 0.456, 0.406];
    let std = [0.229f32, 0.224, 0.225];
    let mut out = vec![0f32; 3 * size];
    for i in 0..size {
        for c in 0..3 {
            out[c * size + i] = (rgba[i * 4 + c] as f32 / 255.0 - mean[c]) / std[c];
        }
    }
    out
}

/// マスク（0..1）を min-max 正規化してグレースケール RGBA にする
/// （原本 maskToWorkAlpha の前段）。
pub fn mask_to_gray_rgba(mask: &[f32]) -> Vec<u8> {
    let mut min = f32::INFINITY;
    let mut max = f32::NEG_INFINITY;
    for v in mask {
        if *v < min {
            min = *v;
        }
        if *v > max {
            max = *v;
        }
    }
    let range = (max - min).max(1e-8);
    let mut gray = vec![0u8; mask.len() * 4];
    for (i, v) in mask.iter().enumerate() {
        let g = (((v - min) / range) * 255.0).round() as u8;
        gray[i * 4] = g;
        gray[i * 4 + 1] = g;
        gray[i * 4 + 2] = g;
        gray[i * 4 + 3] = 255;
    }
    gray
}

// ------------------------------------------------------------
// 入力デコード
// ------------------------------------------------------------

async fn decode_still(file: &File) -> Result<(Vec<WorkFrame>, u32, u32), String> {
    let blob: &Blob = file;
    let bitmap = match JsFuture::from(
        window()
            .create_image_bitmap_with_blob(blob)
            .map_err(|_| "画像を読み込めませんでした。".to_string())?,
    )
    .await
    {
        Ok(v) => v
            .dyn_into::<ImageBitmap>()
            .map_err(|_| "画像を読み込めませんでした。".to_string())?,
        Err(_) => {
            // <img> 経由のフォールバック（原本 decodeStill と同じ）。
            let url = Url::create_object_url_with_blob(blob)
                .map_err(|_| "画像を読み込めませんでした。".to_string())?;
            let img: HtmlImageElement = document()
                .create_element("img")
                .map_err(|_| "画像を読み込めませんでした。".to_string())?
                .dyn_into()
                .map_err(|_| "画像を読み込めませんでした。".to_string())?;
            let loaded = Promise::new(&mut |resolve, reject| {
                let img2 = img.clone();
                let resolve2 = resolve.clone();
                let onload = Closure::once_into_js(move || {
                    let _ = resolve2.call0(&JsValue::NULL);
                    let _ = img2;
                });
                let _ = Reflect::set(&img, &"onload".into(), &onload);
                let reject2 = reject.clone();
                let onerror = Closure::once_into_js(move || {
                    let _ = reject2.call1(
                        &JsValue::NULL,
                        &JsValue::from_str("画像を読み込めませんでした。"),
                    );
                });
                let _ = Reflect::set(&img, &"onerror".into(), &onerror);
            });
            img.set_src(&url);
            let result = JsFuture::from(loaded).await;
            let _ = Url::revoke_object_url(&url);
            result.map_err(|_| "画像を読み込めませんでした。".to_string())?;
            JsFuture::from(
                window()
                    .create_image_bitmap_with_html_image_element(&img)
                    .map_err(|_| "画像を読み込めませんでした。".to_string())?,
            )
            .await
            .map_err(|_| "画像を読み込めませんでした。".to_string())?
            .dyn_into::<ImageBitmap>()
            .map_err(|_| "画像を読み込めませんでした。".to_string())?
        }
    };
    let (width, height) = (bitmap.width(), bitmap.height());
    if let Some(guard) = input_guard_error(file.size() as usize, width, height) {
        return Err(guard);
    }
    let (ww, wh) = fit_within(width, height, WORK_MAX_EDGE);
    let canvas = make_canvas(ww, wh);
    let ctx = ctx2d(&canvas);
    let _ = ctx.draw_image_with_image_bitmap_and_dw_and_dh(&bitmap, 0.0, 0.0, ww as f64, wh as f64);
    bitmap.close();
    let data = canvas_image_data(&canvas);
    Ok((
        vec![WorkFrame {
            data: rgba_of(&data),
            width: ww,
            height: wh,
            duration: 0,
        }],
        width,
        height,
    ))
}

fn decode_gif_frames(bytes: &[u8], byte_len: usize) -> Result<(Vec<WorkFrame>, u32, u32), String> {
    let decoded = decode_gif(bytes)?;
    if let Some(guard) = input_guard_error(byte_len, decoded.width, decoded.height) {
        return Err(guard);
    }
    let (ww, wh) = fit_within(decoded.width, decoded.height, WORK_MAX_EDGE);
    let mut frames = Vec::with_capacity(decoded.frames.len());
    for frame in &decoded.frames {
        let data = resize_image_data(
            &image_data_from_rgba(&frame.data, frame.width, frame.height),
            ww,
            wh,
        );
        frames.push(WorkFrame {
            data: rgba_of(&data),
            width: ww,
            height: wh,
            duration: frame.duration,
        });
    }
    Ok((frames, decoded.width, decoded.height))
}

// ------------------------------------------------------------
// エンコード（原本の encode* 群）
// ------------------------------------------------------------

struct EncodeOutcome {
    bytes: Vec<u8>,
    format: &'static str,
    width: u32,
    height: u32,
    notes: Vec<String>,
}

fn resize_frame(frame: &WorkFrame, width: u32, height: u32) -> Vec<u8> {
    let data = resize_image_data(
        &image_data_from_rgba(&frame.data, frame.width, frame.height),
        width,
        height,
    );
    rgba_of(&data)
}

/// 被写体を 320×320 の透明キャンバスへ中央配置する（putImageData 相当の上書き）。
fn place_on_sticker_canvas(subject: &[u8], sw: u32, sh: u32, x: u32, y: u32) -> Vec<u8> {
    let mut out = vec![0u8; (STICKER_SIZE * STICKER_SIZE * 4) as usize];
    for row in 0..sh {
        let src = (row * sw * 4) as usize;
        let dst = (((y + row) * STICKER_SIZE + x) * 4) as usize;
        let len = (sw * 4) as usize;
        out[dst..dst + len].copy_from_slice(&subject[src..src + len]);
    }
    out
}

fn encode_still_emoji(frame: &WorkFrame) -> Result<EncodeOutcome, String> {
    let (dw, dh) = fit_within(frame.width, frame.height, EMOJI_MAX_EDGE);
    let data = resize_frame(frame, dw, dh);
    for colors in emoji_still_attempts() {
        let bytes = encode_png(&data, dw, dh, colors);
        if bytes.len() <= purpose_budget(Purpose::Emoji) {
            return Ok(EncodeOutcome {
                bytes,
                format: "PNG",
                width: dw,
                height: dh,
                notes: if colors > 0 {
                    vec!["サイズに収めるため色数を減らしました".to_string()]
                } else {
                    Vec::new()
                },
            });
        }
    }
    Err("256KB 以内に収められませんでした。もっと小さい画像でお試しください。".to_string())
}

fn encode_still_sticker(frame: &WorkFrame) -> Result<EncodeOutcome, String> {
    for (fit_edge, colors) in sticker_still_attempts() {
        let (pw, ph, x, y) = sticker_placement(frame.width, frame.height, fit_edge);
        let subject = resize_frame(frame, pw, ph);
        let data = place_on_sticker_canvas(&subject, pw, ph, x, y);
        let bytes = encode_png(&data, STICKER_SIZE, STICKER_SIZE, colors);
        if bytes.len() <= purpose_budget(Purpose::Sticker) {
            let mut notes = Vec::new();
            if fit_edge < STICKER_SIZE {
                notes.push("サイズに収めるため被写体を縮小しました".to_string());
            }
            if colors > 0 {
                notes.push("サイズに収めるため色数を減らしました".to_string());
            }
            return Ok(EncodeOutcome {
                bytes,
                format: "PNG",
                width: STICKER_SIZE,
                height: STICKER_SIZE,
                notes,
            });
        }
    }
    Err("512KB 以内に収められませんでした。もっと小さい画像でお試しください。".to_string())
}

fn encode_anim_emoji(frames: &[WorkFrame], durations: &[u32]) -> Result<EncodeOutcome, String> {
    for attempt in emoji_gif_attempts() {
        let (indices, picked_durations) = step_durations(durations, attempt.step);
        let mut picked = Vec::with_capacity(indices.len());
        let mut dims = (0, 0);
        for (k, idx) in indices.iter().enumerate() {
            let frame = &frames[*idx];
            let (dw, dh) = fit_within(frame.width, frame.height, attempt.max_edge);
            dims = (dw, dh);
            picked.push(WorkFrame {
                data: resize_frame(frame, dw, dh),
                width: dw,
                height: dh,
                duration: picked_durations[k],
            });
        }
        let bytes = encode_gif(&picked, attempt.colors);
        if bytes.len() <= purpose_budget(Purpose::Emoji) {
            let mut notes = Vec::new();
            if attempt.max_edge < EMOJI_MAX_EDGE {
                notes.push("サイズに収めるため画像を縮小しました".to_string());
            }
            if attempt.step > 1 {
                notes.push("サイズに収めるためフレームを間引きました".to_string());
            }
            if attempt.colors < 256 {
                notes.push("サイズに収めるため色数を減らしました".to_string());
            }
            return Ok(EncodeOutcome {
                bytes,
                format: "GIF",
                width: dims.0,
                height: dims.1,
                notes,
            });
        }
    }
    Err("256KB 以内に収められませんでした。短い・小さい GIF でお試しください。".to_string())
}

fn encode_anim_sticker(frames: &[WorkFrame], durations: &[u32]) -> Result<EncodeOutcome, String> {
    for attempt in sticker_gif_attempts() {
        let (indices, picked_durations) = step_durations(durations, attempt.step);
        let mut picked = Vec::with_capacity(indices.len());
        for (k, idx) in indices.iter().enumerate() {
            let frame = &frames[*idx];
            let (pw, ph, x, y) = sticker_placement(frame.width, frame.height, attempt.fit_edge);
            let subject = resize_frame(frame, pw, ph);
            picked.push(WorkFrame {
                data: place_on_sticker_canvas(&subject, pw, ph, x, y),
                width: STICKER_SIZE,
                height: STICKER_SIZE,
                duration: picked_durations[k],
            });
        }
        let bytes = encode_gif(&picked, attempt.colors);
        if bytes.len() <= purpose_budget(Purpose::Sticker) {
            let mut notes = Vec::new();
            if attempt.fit_edge < STICKER_SIZE {
                notes.push("サイズに収めるため被写体を縮小しました".to_string());
            }
            if attempt.step > 1 {
                notes.push("サイズに収めるためフレームを間引きました".to_string());
            }
            if attempt.colors < 256 {
                notes.push("サイズに収めるため色数を減らしました".to_string());
            }
            return Ok(EncodeOutcome {
                bytes,
                format: "GIF",
                width: STICKER_SIZE,
                height: STICKER_SIZE,
                notes,
            });
        }
    }
    Err("512KB 以内に収められませんでした。短い・小さい GIF でお試しください。".to_string())
}

// ------------------------------------------------------------
// モデル読み込み（ONNX Runtime Web）
// ------------------------------------------------------------

fn js_error_message(err: &JsValue) -> String {
    Reflect::get(err, &"message".into())
        .ok()
        .and_then(|m| m.as_string())
        .unwrap_or_else(|| "背景除去モデルを読み込めませんでした。".to_string())
}

/// 進捗つき fetch（原本 fetchWithProgress）。
async fn fetch_bytes_with_progress(
    url: &str,
    on_progress: &dyn Fn(f64),
) -> Result<Vec<u8>, String> {
    let resp: Response = JsFuture::from(window().fetch_with_str(url))
        .await
        .map_err(|e| js_error_message(&e))?
        .dyn_into()
        .map_err(|_| "モデルを取得できませんでした".to_string())?;
    if !resp.ok() {
        return Err(format!("モデルを取得できませんでした ({})", resp.status()));
    }
    let body = resp
        .body()
        .ok_or_else(|| format!("モデルを取得できませんでした ({})", resp.status()))?;
    let total = resp
        .headers()
        .get("content-length")
        .ok()
        .flatten()
        .and_then(|v| v.parse::<f64>().ok())
        .unwrap_or(0.0);
    let reader: JsValue = Reflect::get(&body, &"getReader".into())
        .ok()
        .and_then(|f| f.dyn_into::<Function>().ok())
        .and_then(|f| f.call0(&body).ok())
        .ok_or_else(|| "モデルを取得できませんでした".to_string())?;
    let read_fn: Function = Reflect::get(&reader, &"read".into())
        .map_err(|_| "モデルを取得できませんでした".to_string())?
        .dyn_into()
        .map_err(|_| "モデルを取得できませんでした".to_string())?;
    let mut out: Vec<u8> = Vec::new();
    loop {
        let promise: Promise = read_fn
            .call0(&reader)
            .map_err(|e| js_error_message(&e))?
            .dyn_into()
            .map_err(|_| "モデルを取得できませんでした".to_string())?;
        let result = JsFuture::from(promise)
            .await
            .map_err(|e| js_error_message(&e))?;
        let done = Reflect::get(&result, &"done".into())
            .ok()
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        if done {
            break;
        }
        if let Ok(value) = Reflect::get(&result, &"value".into()) {
            if !value.is_undefined() {
                let chunk = Uint8Array::new(&value);
                let start = out.len();
                out.resize(start + chunk.length() as usize, 0);
                chunk.copy_to(&mut out[start..]);
                if total > 0.0 {
                    on_progress(out.len() as f64 / total);
                }
            }
        }
    }
    Ok(out)
}

async fn available_models() -> Vec<String> {
    if let Ok((ok, _status, data)) = fetch_json("GET", "/models/manifest.json", None).await {
        if ok {
            let names: Vec<String> = data
                .get("models")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|m| m.get("name").and_then(|n| n.as_str()).map(String::from))
                        .collect()
                })
                .unwrap_or_default();
            if !names.is_empty() {
                return MODEL_PREFERENCE
                    .iter()
                    .filter(|name| names.iter().any(|n| n == *name))
                    .map(|s| s.to_string())
                    .collect();
            }
        }
    }
    MODEL_PREFERENCE.iter().map(|s| s.to_string()).collect()
}

async fn create_session(
    state: &Rc<RefCell<BgState>>,
    area: &Element,
) -> Result<OrtSession, String> {
    // onnxruntime-web の ESM を動的 import する（配備資産 /ort/）。
    let import_promise: Promise = js_sys::eval("import('/ort/ort.web.min.mjs')")
        .map_err(|e| js_error_message(&e))?
        .dyn_into()
        .map_err(|_| "背景除去モデルを読み込めませんでした。".to_string())?;
    let ort = JsFuture::from(import_promise)
        .await
        .map_err(|e| js_error_message(&e))?;
    let env = Reflect::get(&ort, &"env".into()).map_err(|e| js_error_message(&e))?;
    let wasm = Reflect::get(&env, &"wasm".into()).map_err(|e| js_error_message(&e))?;
    let _ = Reflect::set(&wasm, &"wasmPaths".into(), &JsValue::from_str("/ort/"));
    let isolated = Reflect::get(&window(), &"crossOriginIsolated".into())
        .ok()
        .and_then(|v| v.as_bool())
        .unwrap_or(false);
    let threads = if isolated {
        let cores = window().navigator().hardware_concurrency() as u32;
        cores.clamp(1, 4)
    } else {
        1
    };
    let _ = Reflect::set(
        &wasm,
        &"numThreads".into(),
        &JsValue::from_f64(threads as f64),
    );

    let inference_session =
        Reflect::get(&ort, &"InferenceSession".into()).map_err(|e| js_error_message(&e))?;
    let create_fn: Function = Reflect::get(&inference_session, &"create".into())
        .map_err(|e| js_error_message(&e))?
        .dyn_into()
        .map_err(|_| "背景除去モデルを読み込めませんでした。".to_string())?;

    let models = available_models().await;
    let mut last_error: Option<JsValue> = None;
    for model in &models {
        let stage = format!("背景除去モデル（{model}）を読み込んでいます");
        set_busy(state, area, &stage, 0, 100);
        let bytes_result = {
            let state2 = state.clone();
            let area2 = area.clone();
            let stage2 = stage.clone();
            fetch_bytes_with_progress(&format!("/models/{model}.onnx"), &move |ratio| {
                set_busy(
                    &state2,
                    &area2,
                    &stage2,
                    (ratio * 100.0).round() as u32,
                    100,
                );
            })
            .await
        };
        let bytes = match bytes_result {
            Ok(b) => b,
            Err(e) => {
                last_error = Some(JsValue::from_str(&e));
                continue;
            }
        };
        let options = Object::new();
        let providers = Array::new();
        providers.push(&JsValue::from_str("wasm"));
        let _ = Reflect::set(&options, &"executionProviders".into(), &providers);
        let bytes_js = Uint8Array::from(&bytes[..]).into();
        let args = Array::new();
        args.push(&bytes_js);
        args.push(&options);
        let created = create_fn.apply(&inference_session, &args);
        let mut session = None;
        if let Ok(p) = created {
            if let Ok(promise) = p.dyn_into::<Promise>() {
                session = JsFuture::from(promise).await.ok();
            }
        }
        let session = match session {
            Some(s) => s,
            None => {
                // プロキシ実行が使えない環境ではメインスレッド実行で再試行する。
                let _ = Reflect::set(&wasm, &"proxy".into(), &JsValue::FALSE);
                let args = Array::new();
                args.push(&bytes_js);
                args.push(&options);
                match create_fn.apply(&inference_session, &args) {
                    Ok(p) => match p.dyn_into::<Promise>() {
                        Ok(promise) => match JsFuture::from(promise).await {
                            Ok(s) => s,
                            Err(e) => {
                                last_error = Some(e);
                                continue;
                            }
                        },
                        Err(_) => continue,
                    },
                    Err(e) => {
                        last_error = Some(e);
                        continue;
                    }
                }
            }
        };
        return Ok(OrtSession {
            ort,
            session,
            model: model.clone(),
        });
    }
    Err(last_error
        .as_ref()
        .map(js_error_message)
        .unwrap_or_else(|| "背景除去モデルを読み込めませんでした。".to_string()))
}

async fn run_inference(ort_session: &OrtSession, frame: &WorkFrame) -> Result<Vec<f32>, String> {
    let input_data = resize_image_data(
        &image_data_from_rgba(&frame.data, frame.width, frame.height),
        MODEL_INPUT_SIZE,
        MODEL_INPUT_SIZE,
    );
    let tensor = tensor_from_rgba_320(&rgba_of(&input_data));
    let session = &ort_session.session;
    let input_names =
        Reflect::get(session, &"inputNames".into()).map_err(|e| js_error_message(&e))?;
    let output_names =
        Reflect::get(session, &"outputNames".into()).map_err(|e| js_error_message(&e))?;
    let input_name = Reflect::get_u32(&input_names, 0).map_err(|e| js_error_message(&e))?;
    let output_name = Reflect::get_u32(&output_names, 0).map_err(|e| js_error_message(&e))?;

    let tensor_ctor =
        Reflect::get(&ort_session.ort, &"Tensor".into()).map_err(|e| js_error_message(&e))?;
    let dims = Array::new();
    for d in [1, 3, MODEL_INPUT_SIZE, MODEL_INPUT_SIZE] {
        dims.push(&JsValue::from_f64(d as f64));
    }
    let tensor_args = Array::new();
    tensor_args.push(&JsValue::from_str("float32"));
    tensor_args.push(&Float32Array::from(&tensor[..]));
    tensor_args.push(&dims);
    let tensor_js = Reflect::construct(tensor_ctor.unchecked_ref(), &tensor_args)
        .map_err(|e| js_error_message(&e))?;

    let feeds = Object::new();
    let _ = Reflect::set(&feeds, &input_name, &tensor_js);
    let run_fn: Function = Reflect::get(session, &"run".into())
        .map_err(|e| js_error_message(&e))?
        .dyn_into()
        .map_err(|_| "推論に失敗しました。".to_string())?;
    let promise: Promise = run_fn
        .call1(session, &feeds)
        .map_err(|e| js_error_message(&e))?
        .dyn_into()
        .map_err(|_| "推論に失敗しました。".to_string())?;
    let outputs = JsFuture::from(promise)
        .await
        .map_err(|e| js_error_message(&e))?;
    let output = Reflect::get(&outputs, &output_name).map_err(|e| js_error_message(&e))?;
    let data = Reflect::get(&output, &"data".into()).map_err(|e| js_error_message(&e))?;
    Ok(Float32Array::new(&data).to_vec())
}

fn mask_alpha(mask: &[f32], work_width: u32, work_height: u32) -> Vec<f32> {
    let gray = mask_to_gray_rgba(mask);
    let data = resize_image_data(
        &image_data_from_rgba(&gray, MODEL_INPUT_SIZE, MODEL_INPUT_SIZE),
        work_width,
        work_height,
    );
    let rgba = rgba_of(&data);
    (0..(work_width * work_height) as usize)
        .map(|i| rgba[i * 4] as f32 / 255.0)
        .collect()
}

fn sleep_ms(ms: i32) -> Promise {
    Promise::new(&mut |resolve, _reject| {
        let _ = window().set_timeout_with_callback_and_timeout_and_arguments_0(&resolve, ms);
    })
}

// ------------------------------------------------------------
// 描画
// ------------------------------------------------------------

fn set_busy(state: &Rc<RefCell<BgState>>, area: &Element, stage: &str, done: u32, total: u32) {
    {
        let mut st = state.borrow_mut();
        st.phase = Phase::Busy {
            stage: stage.to_string(),
            done,
            total,
        };
    }
    render(area, state);
}

fn render(area: &Element, state: &Rc<RefCell<BgState>>) {
    let st = state.borrow();
    // ドロップゾーンの文言とドラッグ状態。
    if let Some(page) = area.parent_element() {
        if let Some(drop) = query(&page, ".bgcut-drop") {
            if let Some(p) = query(&drop, "p") {
                p.set_text_content(Some(if st.busy() {
                    "処理中です…"
                } else {
                    "タップして画像／GIFを選ぶ（ドラッグ＆ドロップも可）"
                }));
            }
            let _ = drop
                .class_list()
                .toggle_with_force("bgcut-drop-over", st.drag_over);
        }
    }
    let html = match &st.phase {
        Phase::Idle => String::new(),
        Phase::Busy { stage, done, total } => format!(
            "<div class=\"bgcut-progress\"><p>{}</p><progress value=\"{done}\" max=\"{}\"></progress></div>",
            esc_html(stage),
            (*total).max(1)
        ),
        Phase::Error(message) => format!(
            "<p class=\"bgcut-error\" role=\"alert\">{}</p>",
            esc_html(message)
        ),
        Phase::Done => {
            let Some(result) = &st.result else {
                return;
            };
            let mut meta = format!(
                "<li>形式：{}</li><li>サイズ：{}（上限 {}）</li><li>寸法：{}×{}</li>",
                result.format,
                format_bytes(result.bytes.len()),
                format_bytes(purpose_budget(st.purpose)),
                result.width,
                result.height
            );
            if !st.model_note.is_empty() {
                meta.push_str(&format!("<li>{}</li>", esc_html(&st.model_note)));
            }
            for note in &result.notes {
                meta.push_str(&format!("<li>※ {}</li>", esc_html(note)));
            }
            let post_label = match st.post {
                PostState::Sent => "Discord へ投稿しました",
                PostState::Sending => "投稿しています…",
                _ => "Discord のチャンネルへ投稿",
            };
            let post_disabled = if matches!(st.post, PostState::Sending | PostState::Sent) {
                " disabled"
            } else {
                ""
            };
            let mut out = format!(
                "<div class=\"bgcut-result\"><div class=\"bgcut-preview\"><img src=\"{}\" alt=\"背景透過の結果\"></div>\
<ul class=\"bgcut-meta\">{meta}</ul>\
<div class=\"bgcut-actions\"><a class=\"bgcut-button\" href=\"{}\" download=\"{}\">ダウンロード</a>\
<button type=\"button\" class=\"bgcut-button\" data-act=\"post\"{post_disabled}>{post_label}</button></div>",
                esc_html(&result.preview_url),
                esc_html(&result.preview_url),
                esc_html(&result.filename)
            );
            if st.post == PostState::Sent {
                out.push_str(
                    "<p class=\"muted\">投稿を受け付けました。数十秒以内に、リンクを発行したチャンネルへ表示されます。</p>",
                );
            }
            if st.post == PostState::Failed {
                out.push_str(
                    "<p class=\"bgcut-error\" role=\"alert\">投稿に失敗しました。ダウンロードはそのまま使えます。</p>",
                );
            }
            out.push_str("</div>");
            out
        }
    };
    area.set_inner_html(&html);
}

// ------------------------------------------------------------
// 処理本体
// ------------------------------------------------------------

async fn handle_file(state: Rc<RefCell<BgState>>, area: Element, file: File) {
    {
        let mut st = state.borrow_mut();
        st.post = PostState::None;
    }
    let outcome = process_file(&state, &area, &file).await;
    if let Err(message) = outcome {
        let mut st = state.borrow_mut();
        st.phase = Phase::Error(message);
        drop(st);
        render(&area, &state);
    }
}

async fn process_file(
    state: &Rc<RefCell<BgState>>,
    area: &Element,
    file: &File,
) -> Result<(), String> {
    if file.size() > 25.0 * 1024.0 * 1024.0 {
        return Err("ファイルが大きすぎます（上限 25MB）。".to_string());
    }
    set_busy(state, area, "画像を読み込んでいます", 0, 1);
    let buffer = JsFuture::from(file.array_buffer())
        .await
        .map_err(|_| "画像を読み込めませんでした。".to_string())?;
    let bytes = Uint8Array::new(&buffer).to_vec();
    let is_gif = file.type_() == "image/gif" || bytes.starts_with(b"GIF");
    let (mut work_frames, src_w, src_h) = if is_gif {
        decode_gif_frames(&bytes, file.size() as usize)?
    } else {
        decode_still(file).await?
    };
    let animated = work_frames.len() > 1;
    {
        let mut st = state.borrow_mut();
        st.source = Some((file.size() as usize, src_w, src_h));
    }

    // フレーム間引き（上限 60 フレーム、超過分は duration 合算）。
    let durations_in: Vec<u32> = work_frames.iter().map(|f| f.duration).collect();
    let (indices, mut durations, sampled) = plan_frame_sampling(&durations_in, MAX_REMOVAL_FRAMES);
    let mut removal_notes: Vec<String> = Vec::new();
    if sampled {
        removal_notes.push(format!(
            "フレーム数が多いため {MAX_REMOVAL_FRAMES} 枚に間引きました"
        ));
    }
    work_frames = indices.iter().map(|i| work_frames[*i].clone()).collect();

    // モデルセッション（初回だけ読み込む）。借用は await の前に落とす。
    let existing_session = { state.borrow().session.clone() };
    let ort_session = match existing_session {
        Some(s) => s,
        None => {
            let created = create_session(state, area).await?;
            state.borrow_mut().session = Some(created.clone());
            created
        }
    };
    {
        let mut st = state.borrow_mut();
        st.model_note = if ort_session.model == "u2netp" {
            "軽量モデル（u2netp）で処理しました".to_string()
        } else {
            "高精度モデル（silueta）で処理しました".to_string()
        };
    }

    // 単色背景の検出（デコンタミネーション用。最初のフレームで判定）。
    let flat = detect_flat_background(
        &work_frames[0].data,
        work_frames[0].width,
        work_frames[0].height,
    );
    let bg = if flat.flat { Some(flat.bg) } else { None };

    let total_frames = work_frames.len();
    let mut processed: Vec<WorkFrame> = Vec::new();
    let mut out_durations: Vec<u32> = Vec::new();
    let mut stride = 1usize;
    let mut i = 0usize;
    while i < total_frames {
        let frame = work_frames[i].clone();
        let started = window().performance().map(|p| p.now()).unwrap_or(0.0);
        let mask = run_inference(&ort_session, &frame).await?;
        let alpha = mask_alpha(&mask, frame.width, frame.height);
        let mut rgba = frame.data.clone();
        apply_mask_to_rgba(&mut rgba, &alpha, bg);
        processed.push(WorkFrame {
            data: rgba,
            duration: frame.duration,
            ..frame
        });
        let end = (i + stride).min(total_frames);
        let merged: u32 = durations[i..end].iter().sum();
        out_durations.push(merged);
        let elapsed = window().performance().map(|p| p.now()).unwrap_or(0.0) - started;
        if i == 0 && total_frames > 1 {
            let remaining = (total_frames - 1) as f64;
            if elapsed * remaining > TIME_BUDGET_MS {
                stride = ((elapsed * remaining / TIME_BUDGET_MS).ceil() as usize).min(4);
                if stride > 1 {
                    removal_notes.push("処理時間短縮のためフレームを間引きました".to_string());
                }
            }
        }
        i += stride;
        let total_steps = total_frames.div_ceil(stride);
        set_busy(
            state,
            area,
            &format!(
                "背景を透過しています（{} / {} フレーム）",
                processed.len(),
                total_steps
            ),
            processed.len() as u32,
            total_steps as u32,
        );
    }
    durations = out_durations;

    set_busy(state, area, "仕上げ（圧縮）を行っています", 1, 1);
    // 重いエンコードの前に一度描画を挟む。
    let _ = JsFuture::from(sleep_ms(30)).await;
    let purpose = state.borrow().purpose;
    let mut outcome = if !animated {
        match purpose {
            Purpose::Emoji => encode_still_emoji(&processed[0])?,
            Purpose::Sticker => encode_still_sticker(&processed[0])?,
        }
    } else {
        match purpose {
            Purpose::Emoji => encode_anim_emoji(&processed, &durations)?,
            Purpose::Sticker => encode_anim_sticker(&processed, &durations)?,
        }
    };
    outcome.notes = [removal_notes, outcome.notes].concat();
    let blob = make_blob(&outcome.bytes, outcome.format);
    let preview_url = Url::create_object_url_with_blob(&blob)
        .map_err(|_| "プレビューを作成できませんでした。".to_string())?;
    let mut st = state.borrow_mut();
    st.result = Some(Processed {
        filename: purpose_filename(purpose, outcome.format),
        bytes: outcome.bytes,
        format: outcome.format,
        width: outcome.width,
        height: outcome.height,
        notes: outcome.notes,
        preview_url,
    });
    st.phase = Phase::Done;
    drop(st);
    render(area, state);
    Ok(())
}

fn make_blob(bytes: &[u8], format: &str) -> Blob {
    let array = Uint8Array::from(bytes);
    let parts = Array::new();
    parts.push(&array);
    let opts = web_sys::BlobPropertyBag::new();
    opts.set_type(if format == "PNG" {
        "image/png"
    } else {
        "image/gif"
    });
    Blob::new_with_u8_array_sequence_and_options(&parts, &opts).expect("blob")
}

async fn post_to_discord(state: Rc<RefCell<BgState>>, area: Element) {
    let (token, result, source) = {
        let st = state.borrow();
        match (&st.result, &st.source) {
            (Some(r), Some(s)) => (st.token.clone(), r.clone(), *s),
            _ => return,
        }
    };
    {
        state.borrow_mut().post = PostState::Sending;
        render(&area, &state);
    }
    let meta = json!({
        "format": result.format,
        "filename": result.filename,
        "width": result.width,
        "height": result.height,
        "inBytes": source.0,
        "inWidth": source.1,
        "inHeight": source.2,
        "notes": result.notes,
    });
    let form = FormData::new().expect("formdata");
    let _ = form.set_with_str("token", &token);
    let _ = form.set_with_str("meta", &meta.to_string());
    let blob = make_blob(&result.bytes, result.format);
    let _ = form.set_with_blob_and_filename("file", &blob, &result.filename);
    let init = RequestInit::new();
    init.set_method("POST");
    init.set_body(&form);
    let ok =
        match JsFuture::from(window().fetch_with_str_and_init("/api/bgcut/result", &init)).await {
            Ok(resp) => resp.dyn_into::<Response>().map(|r| r.ok()).unwrap_or(false),
            Err(_) => false,
        };
    state.borrow_mut().post = if ok {
        PostState::Sent
    } else {
        PostState::Failed
    };
    render(&area, &state);
}

// ------------------------------------------------------------
// 初期化
// ------------------------------------------------------------

pub fn init() {
    let Some(page) = document().query_selector(".bgcut-page").ok().flatten() else {
        return;
    };
    let Some(config_el) = document().get_element_by_id("bgcut-config") else {
        return;
    };
    let Some(config) = script_json(&config_el) else {
        return;
    };
    let token = config
        .get("token")
        .and_then(|v| v.as_str())
        .unwrap_or("")
        .to_string();
    let Some(purpose) = config
        .get("purpose")
        .and_then(|v| v.as_str())
        .and_then(Purpose::parse)
    else {
        return;
    };
    let Some(drop) = query(&page, ".bgcut-drop") else {
        return;
    };
    let Some(input_el) = query(&page, "input[type=\"file\"]") else {
        return;
    };
    let input: HtmlInputElement = input_el.dyn_into().expect("file input");

    // 状態表示エリア（進捗・エラー・結果）をページ末尾に置く。
    let area = document().create_element("div").expect("div");
    let _ = area.set_attribute("style", "display:contents");
    let _ = page.append_child(&area);

    let state = Rc::new(RefCell::new(BgState {
        token,
        purpose,
        phase: Phase::Idle,
        result: None,
        model_note: String::new(),
        post: PostState::None,
        drag_over: false,
        session: None,
        source: None,
    }));

    // ドロップゾーンのクリックでファイル選択を開く。
    {
        let input = input.clone();
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            input.click();
        }) as Box<dyn FnMut(Event)>);
        let _ = drop.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // ファイルが選ばれたら処理する。
    {
        let state = state.clone();
        let area = area.clone();
        let input2 = input.clone();
        let cb = Closure::wrap(Box::new(move |_ev: Event| {
            let file = input2.files().and_then(|list| list.item(0));
            input2.set_value("");
            if let Some(file) = file {
                if state.borrow().busy() {
                    return;
                }
                let state = state.clone();
                let area = area.clone();
                spawn_local(async move {
                    handle_file(state, area, file).await;
                });
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = input.add_event_listener_with_callback("change", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // ドラッグ＆ドロップ。
    {
        let state = state.clone();
        let area = area.clone();
        let drop2 = drop.clone();
        let over = Closure::wrap(Box::new(move |ev: Event| {
            ev.prevent_default();
            state.borrow_mut().drag_over = true;
            render(&area, &state);
        }) as Box<dyn FnMut(Event)>);
        let _ = drop2.add_event_listener_with_callback("dragover", over.as_ref().unchecked_ref());
        over.forget();
    }
    {
        let state = state.clone();
        let area = area.clone();
        let drop2 = drop.clone();
        let leave = Closure::wrap(Box::new(move |_ev: Event| {
            state.borrow_mut().drag_over = false;
            render(&area, &state);
        }) as Box<dyn FnMut(Event)>);
        let _ = drop2.add_event_listener_with_callback("dragleave", leave.as_ref().unchecked_ref());
        leave.forget();
    }
    {
        let state = state.clone();
        let area = area.clone();
        let drop2 = drop.clone();
        let on_drop = Closure::wrap(Box::new(move |ev: Event| {
            ev.prevent_default();
            state.borrow_mut().drag_over = false;
            render(&area, &state);
            let drag: DragEvent = ev.dyn_into().expect("drag event");
            let file = drag
                .data_transfer()
                .and_then(|dt| dt.files())
                .and_then(|list| list.item(0));
            if let Some(file) = file {
                if state.borrow().busy() {
                    return;
                }
                let state = state.clone();
                let area = area.clone();
                spawn_local(async move {
                    handle_file(state, area, file).await;
                });
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = drop2.add_event_listener_with_callback("drop", on_drop.as_ref().unchecked_ref());
        on_drop.forget();
    }

    // Discord へ投稿ボタン（結果エリアへの委譲）。
    {
        let state = state.clone();
        let area_ev = area.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            if crate::util::closest_act(&target, "post").is_some() {
                if state.borrow().post == PostState::Sending
                    || state.borrow().post == PostState::Sent
                {
                    return;
                }
                let state = state.clone();
                let area = area_ev.clone();
                spawn_local(async move {
                    post_to_discord(state, area).await;
                });
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = area.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tensor_normalizes() {
        // 320×320 の白画像: (1 - mean) / std。
        let rgba = vec![255u8; 320 * 320 * 4];
        let tensor = tensor_from_rgba_320(&rgba);
        assert_eq!(tensor.len(), 3 * 320 * 320);
        assert!((tensor[0] - (1.0 - 0.485) / 0.229).abs() < 1e-5);
        let size = 320 * 320;
        assert!((tensor[size] - (1.0 - 0.456) / 0.224).abs() < 1e-5);
        assert!((tensor[2 * size] - (1.0 - 0.406) / 0.225).abs() < 1e-5);
    }

    #[test]
    fn mask_gray_normalizes_range() {
        let gray = mask_to_gray_rgba(&[0.2, 0.6, 1.0]);
        assert_eq!(gray[0], 0);
        assert_eq!(gray[4], 128); // (0.6-0.2)/0.8*255 = 127.5 → 128
        assert_eq!(gray[8], 255);
        assert_eq!(gray[3], 255);
    }
}
