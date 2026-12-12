//! meme 作成（画像＋上下テキスト）。元 cogs/general.py から分割。

use std::path::PathBuf;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(std::boxed::Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
}
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
}

// from __future__ import annotations (compile-time only)

pub use crate::core::general::common::*;

// UNIMPLEMENTED: project import `core.general.attachment_wait` has unresolved symbol(s): AttachmentWaitCancelView, edit_original_response_quietly, wait_for_attachment (core/general/meme.py:6:0)

pub use crate::core::general::miq::miq::_miq_available_fonts;
pub use crate::core::general::miq::miq::_miq_clean_text;
pub use crate::core::general::miq::miq::miq_is_refusing;
// UNIMPLEMENTED: project import `miq.miq` has unresolved symbol(s): _miq_load_font, _miq_save_png, _miq_wrap, miq_get_prefs (core/general/meme.py:11:0)

pub const MEME_MAX_EDGE: i64 = 1200;

pub const MEME_MAX_TEXT: i64 = 100;

pub fn __data_MEME_MAX_IMAGE_BYTES() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 8 * 1024 * 1024)
}

pub const MEME_WAIT_TIMEOUT: f64 = 120.0;

pub const MEME_IMAGE_EXTS: (&str, &str, &str, &str, &str, &str) =
    (".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp");

pub fn _meme_font_path() -> Option<String> {
    let mut fonts = _miq_available_fonts();
    let mut bold_file =
        crate::core::general::miq::miq::__data__MIQ_ASSET_FONTS().join("MPLUSRounded1c-Bold.ttf");
    if bold_file.exists() {
        return Some(bold_file.to_string_lossy().into_owned());
    }
    for needle in {
        let __t = ((
            "delagothic".to_string(),
            "mplus".to_string(),
            "rocknroll".to_string(),
            "reggae".to_string(),
        ));
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
    } {
        for (_key, _label, path) in fonts {
            if ({
                let __v = (path).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    Some(
                        serde_json::to_value(
                            &(std::path::PathBuf::from(path.clone().unwrap())
                                .file_name()
                                .map(|__s| __s.to_string_lossy().into_owned())
                                .unwrap_or_default()
                                .to_lowercase()
                                .replace(&"_", &"")
                                .contains(&needle)),
                        )
                        .unwrap(),
                    )
                } else {
                    (__v).map(|__x| serde_json::to_value(&(__x)).unwrap())
                }
            })
            .as_ref()
            .is_some_and(|__x| __truthy(__x))
            {
                return Some(path.clone().unwrap());
            }
        }
    }
    if !(fonts).is_empty() {
        (__xlate_index(&fonts, 0 as i64)).2
    } else {
        {
            let _ = (());
            None
        }
    }
}

// UNIMPLEMENTED: return type of `_meme_fit` cannot be determined uniquely from its return statements (core/general/meme.py:35:0)

pub fn render_meme_png(
    image_bytes: Option<Vec<u8>>,
    top_text: String,
    bottom_text: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let mut top = __xlate_slice_str(
        &_miq_clean_text(Some(top_text)),
        None,
        Some(MEME_MAX_TEXT as i64),
        None,
    )
    .trim()
    .to_string();
    let mut bottom = __xlate_slice_str(
        &_miq_clean_text(Some(bottom_text)),
        None,
        Some(MEME_MAX_TEXT as i64),
        None,
    )
    .trim()
    .to_string();
    if !(!(top).is_empty()) && !(!(bottom).is_empty()) {
        __xlate_raise(
            "ValueError",
            format!("{}", "上テキストと下テキストのどちらかは必要です"),
        );
    }
    if !((image_bytes).as_ref().is_some_and(|__x| !__x.is_empty())) {
        __xlate_raise("ValueError", format!("{}", "ベース画像がありません"));
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (img) escape into enclosing scope (core/general/meme.py:69:4)
    if img.width * img.height > 60000000 {
        __xlate_raise(
            "ValueError",
            format!("{}", "画像のピクセル数が大きすぎます"),
        );
    }
    let mut scale = std::cmp::min(
        __truediv((MEME_MAX_EDGE as f64), (img.width as f64)),
        __truediv((MEME_MAX_EDGE as f64), (img.height as f64)),
    );
    if scale < 1.0 {
        let mut img = img.resize(
            (
                std::cmp::max(1, (img.width * scale as i64)),
                std::cmp::max(1, (img.height * scale as i64)),
            ),
            Image.LANCZOS,
        );
    } else if scale > 2.0 {
        let mut img = img.resize((img.width * 2, img.height * 2), Image.LANCZOS);
    }
    let (mut W, mut H) = img.size;
    let mut d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let mut margin_x = std::cmp::max(10, (W * 0.04 as i64));
    let mut margin_y = std::cmp::max(8, (H * 0.03 as i64));
    let mut max_w = W - margin_x * 2;
    let mut band_h = (H * 0.3 as i64);
    let mut max_size = std::cmp::max(16, __floordiv(W, 9));
    fn draw_block(text: String, at_top: bool) {
        let (mut font, mut lines, mut lh, mut size) =
            _meme_fit(d, text, font_path, max_w, band_h, max_size, 12);
        let mut block_h = ((lines).len() as i64) * lh;
        let mut y = if at_top {
            margin_y
        } else {
            H - margin_y - block_h
        };
        let mut sw = std::cmp::max(2, __floordiv(size, 9));
        for line in lines {
            if line {
                todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
            }
            y += lh;
        }
    }
    if !(top).is_empty() {
        draw_block(top);
    }
    if !(bottom).is_empty() {
        draw_block(bottom);
    }
    _miq_save_png(img)
}

// UNIMPLEMENTED: function `_meme_image_attachment` has unannotated parameter(s): message (core/general/meme.py:111:0)

// UNIMPLEMENTED: class MemeTextModal: inheritance from discord.ui.Modal is not supported in v1 (core/general/meme.py:130:0)

// UNIMPLEMENTED: class MemeCancelView: inheritance from AttachmentWaitCancelView is not supported in v1 (core/general/meme.py:161:0)

#[derive(Clone)]
pub struct MemeMixin {}
impl MemeMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub fn _meme_font_for(&self, user_id: i64) -> Option<String> {
        let mut prefs = miq_get_prefs(user_id);
        if __truthy(&(__get(&prefs, "font"))) {
            let mut path = _miq_available_fonts()
                .iter()
                .cloned()
                .filter_map(|__comp_item| {
                    let (k, _label, p) = __comp_item.clone();
                    if k == (prefs)
                        .get("font")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "font")))
                        .clone()
                    {
                        Some(p)
                    } else {
                        None
                    }
                })
                .into_iter()
                .next()
                .unwrap_or(());
            if path {
                return path;
            }
        }
        _meme_font_path()
    }
    // UNIMPLEMENTED: function `_meme_size_limit` has unannotated parameter(s): guild (core/general/meme.py:188:4)
    // UNIMPLEMENTED: function _meme_build_file: return type annotation has no Rust equivalent in v1 (core/general/meme.py:193:4)
    // UNIMPLEMENTED: function `_meme_panel_texts_done` has unannotated parameter(s): interaction (core/general/meme.py:214:4)
    // UNIMPLEMENTED: function `_meme_wait_for_image` has unannotated parameter(s): interaction, key, event (core/general/meme.py:237:4)
    pub async fn _meme_fetch_url_image(&self, url: String, limit: i64) -> Option<Vec<u8>> {
        // UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/general/meme.py:289:8)
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Option<Vec<u8>>> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<Vec<u8>>> {
                    let mut timeout = aiohttp.ClientTimeout();
                    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/meme.py:293:12)
                    None
                },
            ));
            match __try_res_0 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_1 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<Vec<u8>>> {
                                    crate::core::general::common::__data_logger().debug(&format!(
                                        "{}",
                                        "meme: URLからの画像取得に失敗しました"
                                    ));
                                    return Some({ None });
                                    None
                                },
                            ));
                            match __h_res_3 {
                                Ok(__hr) => {
                                    __try_ret_1 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_2 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_2 = Some(__payload);
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_2 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_1 {
                return __v;
            }
        }
        unreachable!();
    }
    // UNIMPLEMENTED: function `meme_context` has unannotated parameter(s): interaction, message (core/general/meme.py:306:4)
}

fn main() {}
