//! meme 作成（画像＋上下テキスト）。元 cogs/general.py から分割。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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
        std::panic::set_hook(Box::new(move |info| {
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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/meme.py:5:0)

// UNIMPLEMENTED: project import `core.general.attachment_wait` has unresolved symbol(s): AttachmentWaitCancelView, edit_original_response_quietly, wait_for_attachment (core/general/meme.py:6:0)

pub use crate::core::general::miq::miq::_miq_available_fonts;
pub use crate::core::general::miq::miq::_miq_clean_text;
pub use crate::core::general::miq::miq::miq_is_refusing;
// UNIMPLEMENTED: project import `miq.miq` has unresolved symbol(s): _MIQ_ASSET_FONTS, _miq_load_font, _miq_save_png, _miq_wrap, miq_get_prefs (core/general/meme.py:11:0)

pub const MEME_MAX_EDGE: i64 = 1200;

pub const MEME_MAX_TEXT: i64 = 100;

pub const MEME_WAIT_TIMEOUT: f64 = 120.0;

pub const MEME_IMAGE_EXTS: (&str, &str, &str, &str, &str, &str) =
    (".png", ".jpg", ".jpeg", ".gif", ".webp", ".bmp");

pub fn _meme_font_path() -> Option<String> {
    let mut fonts = _miq_available_fonts();
    let mut bold_file = __truediv(
        (_MIQ_ASSET_FONTS as f64),
        ("MPLUSRounded1c-Bold.ttf" as f64),
    );
    if bold_file.exists() {
        return Some(format!("{}", bold_file));
    }
    for needle in ("delagothic", "mplus", "rocknroll", "reggae").into_iter() {
        for (_key, _label, path) in fonts {
            if path
                && std::path::PathBuf::from(path)
                    .file_name()
                    .map(|__s| __s.to_string_lossy().into_owned())
                    .unwrap_or_default()
                    .to_lowercase()
                    .replace(&"_", &"")
                    .contains(&needle)
            {
                return Some(path);
            }
        }
    }
    Some(if !(fonts).is_empty() {
        (__xlate_index(&fonts, 0 as i64)).2
    } else {
        ()
    })
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/meme.py:35:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/meme.py:55:0)

// UNIMPLEMENTED: function `_meme_image_attachment` has unannotated parameter(s): message (core/general/meme.py:111:0)

// UNIMPLEMENTED: class MemeTextModal: inheritance from discord.ui.Modal is not supported in v1 (core/general/meme.py:130:0)

// UNIMPLEMENTED: class MemeCancelView: inheritance from AttachmentWaitCancelView is not supported in v1 (core/general/meme.py:161:0)

pub struct MemeMixin {}
impl MemeMixin {
    pub fn _meme_font_for(&self, user_id: i64) -> Option<String> {
        let mut prefs = miq_get_prefs(user_id);
        if prefs.get("font") {
            let mut path = next(
                _miq_available_fonts()
                    .iter()
                    .cloned()
                    .filter_map(|__comp_item| {
                        let (k, _label, p) = __comp_item.clone();
                        if k == prefs["font"] {
                            Some(p)
                        } else {
                            None
                        }
                    }),
                (),
            );
            if path {
                return Some(path);
            }
        }
        _meme_font_path()
    }
    // UNIMPLEMENTED: decorator `@staticmethod` is unsupported by default (core/general/meme.py:188:4)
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
                                    logger.debug("meme: URLからの画像取得に失敗しました");
                                    return Some(None);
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

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut MEME_MAX_IMAGE_BYTES = 8 * 1024 * 1024;
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
