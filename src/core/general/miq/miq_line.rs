//! MIQ の LINE 風レンダラ・アゴ合成・フォーマット登録表。元 cogs/general.py から分割。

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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/miq/miq_line.py:5:0)

pub use crate::core::general::miq::miq::_miq_clean_text;
pub use crate::core::general::miq::miq::_miq_display_text;
pub use crate::core::general::miq::miq::_miq_emoji_font_path;
pub use crate::core::general::miq::miq::_miq_emoji_width;
pub use crate::core::general::miq::miq::_miq_is_emoji_unit;
pub use crate::core::general::miq::miq::_miq_split_units;
pub use crate::core::general::miq::miq::_miq_unit_bases;
pub use crate::core::general::miq::miq::miq_is_refusing;
pub use crate::core::general::miq::miq::_MIQ_EMOJI_SIZE;
pub use crate::core::general::miq::miq::MIQ_LINE_MAX_IMAGES;
pub use crate::core::general::miq::miq::MIQ_LINE_MAX_MESSAGES;
// UNIMPLEMENTED: project import `miq` has unresolved symbol(s): MIQ_NEW_H, MIQ_NEW_W, _MIQ_CUSTOM_EMOJI_TOKEN, _MIQ_REPO_ROOT, _miq_draw_centered, _miq_draw_name_units, _miq_fallback_fonts, _miq_fit, _miq_fit_units, _miq_is_image_attachment, _miq_load_font, _miq_mix, _miq_open_avatar, _miq_render_emoji_unit, _miq_save_png, _miq_sticker_renderable, _miq_truncate_units, _miq_unit_font, _miq_unit_width, _miq_units_width, _miq_wrap, miq_render_options, miq_resolve_format, render_miq_png (core/general/miq/miq_line.py:6:0)

// UNIMPLEMENTED: project import `meme` has unresolved symbol(s): MEME_MAX_IMAGE_BYTES (core/general/miq/miq_line.py:18:0)

// UNIMPLEMENTED: project import `miq_styles` has unresolved symbol(s): _miq_date_str, _miq_heart, _miq_rng, render_miq_blueprint_png, render_miq_gif, render_miq_luxury_png, render_miq_manga_png, render_miq_music_png, render_miq_news_png, render_miq_novel_png, render_miq_pixel_png, render_miq_rpg_png, render_miq_tate_png, render_miq_xpost_png (core/general/miq/miq_line.py:19:0)

// UNIMPLEMENTED: project import `miq_cards` has unresolved symbol(s): render_miq_card_png, render_miq_dark_png, render_miq_glass_png, render_miq_neon_png, render_miq_note_png, render_miq_pastel_png, render_miq_pop_png, render_miq_ticket_png (core/general/miq/miq_line.py:26:0)

pub const MIQ_AGO_RARE_RATE: f64 = 0.02;

// UNIMPLEMENTED: function _miq_ago_images: return type annotation has no Rust equivalent in v1 (core/general/miq/miq_line.py:65:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_line.py:88:0)

// UNIMPLEMENTED: class MiqLineEntry: field `created_at` has no usable type annotation (from the __init__ parameter) (core/general/miq/miq_line.py:130:0)

// UNIMPLEMENTED: function `_miq_line_field` has unannotated parameter(s): entry, key, default (core/general/miq/miq_line.py:156:0)

// UNIMPLEMENTED: function `_miq_line_time_str` has unannotated parameter(s): created_at (core/general/miq/miq_line.py:162:0)

// UNIMPLEMENTED: function `_miq_line_avatar_image` has unannotated parameter(s): entry (core/general/miq/miq_line.py:183:0)

pub fn _miq_unicode_emoji_supported() -> bool {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/general/miq/miq_line.py:206:4)
    if _MIQ_UNICODE_EMOJI_SUPPORTED.is_some() {
        return _MIQ_UNICODE_EMOJI_SUPPORTED;
    }
    let mut _MIQ_UNICODE_EMOJI_SUPPORTED = false;
    let mut path = _miq_emoji_font_path();
    if (path).is_some() {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<bool> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                    // UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/miq/miq_line.py:213:12)
                    let mut font = ImageFont.truetype(path, _MIQ_EMOJI_SIZE);
                    let mut tmp = Image.new("RGBA", (160, 160), (0, 0, 0, 0));
                    ImageDraw.Draw(tmp).text((10, 10), "😀");
                    if tmp.getbbox() {
                        _MIQ_UNICODE_EMOJI_SUPPORTED = true;
                    }
                    None
                }));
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
                                || -> Option<bool> {
                                    logger.debug("MIQ: Unicode絵文字のプローブに失敗しました");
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
    }
    _MIQ_UNICODE_EMOJI_SUPPORTED
}

// UNIMPLEMENTED: function `_miq_line_media_image` has unannotated parameter(s): value (core/general/miq/miq_line.py:225:0)

// UNIMPLEMENTED: function `_miq_line_entry_atoms` has unannotated parameter(s): entry (core/general/miq/miq_line.py:252:0)

// UNIMPLEMENTED: function `_miq_line_atom_width` has unannotated parameter(s): atom, draw, chain, emoji_path (core/general/miq/miq_line.py:294:0)

// UNIMPLEMENTED: function `_miq_line_wrap_atoms` has unannotated parameter(s): atoms, draw, chain, emoji_path (core/general/miq/miq_line.py:305:0)

// UNIMPLEMENTED: function `_miq_line_draw_atoms` has unannotated parameter(s): img, draw, line_atoms, chain, emoji_path, fill (core/general/miq/miq_line.py:325:0)

// UNIMPLEMENTED: function `_miq_line_fit_media` has unannotated parameter(s): image (core/general/miq/miq_line.py:352:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_line.py:362:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_line.py:561:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_line.py:660:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_line.py:782:0)

// UNIMPLEMENTED: function `_miq_line_split_segments` has unannotated parameter(s): emoji_images (core/general/miq/miq_line.py:842:0)

pub struct MiqLineMixin {}
impl MiqLineMixin {
    // UNIMPLEMENTED: function `_miq_render_line_file` has unannotated parameter(s): entries, prefs (core/general/miq/miq_line.py:874:4)
    // UNIMPLEMENTED: function `_miq_render_pair_file` has unannotated parameter(s): entries, prefs (core/general/miq/miq_line.py:889:4)
    // UNIMPLEMENTED: function `_miq_render_versus_file` has unannotated parameter(s): entries, prefs (core/general/miq/miq_line.py:904:4)
    // UNIMPLEMENTED: function `_miq_line_segments_for` has unannotated parameter(s): msg, emoji_cache (core/general/miq/miq_line.py:919:4)
    // UNIMPLEMENTED: function `_miq_line_image_bytes_for` has unannotated parameter(s): msg (core/general/miq/miq_line.py:942:4)
    // UNIMPLEMENTED: function `_miq_line_sticker_bytes_for` has unannotated parameter(s): msg (core/general/miq/miq_line.py:962:4)
    // UNIMPLEMENTED: function `_miq_build_line_file` has unannotated parameter(s): chain_messages, prefs (core/general/miq/miq_line.py:977:4)
    // UNIMPLEMENTED: function `_miq_build_pair_file` has unannotated parameter(s): chain_messages, prefs (core/general/miq/miq_line.py:1023:4)
    // UNIMPLEMENTED: function `_miq_build_versus_file` has unannotated parameter(s): chain_messages, prefs (core/general/miq/miq_line.py:1061:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/miq/miq_line.py:1100:4)
    // UNIMPLEMENTED: function `_miq_line_channel_resolver` has unannotated parameter(s): channel_id (core/general/miq/miq_line.py:1191:4)
    // UNIMPLEMENTED: function `_miq_line_file_for` has unannotated parameter(s): target, prefs (core/general/miq/miq_line.py:1202:4)
    // UNIMPLEMENTED: function `_miq_pair_file_for` has unannotated parameter(s): target, prefs (core/general/miq/miq_line.py:1221:4)
    // UNIMPLEMENTED: function `_miq_versus_file_for` has unannotated parameter(s): target, prefs (core/general/miq/miq_line.py:1240:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _MIQ_FORMAT_RENDERERS = serde_json::json!({ "manga": render_miq_manga_png, "music": render_miq_music_png, "news": render_miq_news_png, "xpost": render_miq_xpost_png, "rpg": render_miq_rpg_png, "blueprint": render_miq_blueprint_png, "pixel": render_miq_pixel_png, "card": render_miq_card_png, "neon": render_miq_neon_png, "dark": render_miq_dark_png, "pop": render_miq_pop_png, "pastel": render_miq_pastel_png, "ticket": render_miq_ticket_png, "note": render_miq_note_png, "luxury": render_miq_luxury_png, "tate": render_miq_tate_png, "novel": render_miq_novel_png, "glass": render_miq_glass_png });
        let mut _MIQ_DATED_FORMATS = frozenset(std::collections::HashSet::from([
            "blueprint".to_string(),
            "card".to_string(),
            "ticket".to_string(),
        ]));
        let mut _MIQ_AGO_DIR = __truediv(
            (__truediv((_MIQ_REPO_ROOT as f64), ("assets" as f64)) as f64),
            ("miq_ago" as f64),
        );
        // UNIMPLEMENTED: annotated assignment `_MIQ_AGO_CACHE` has an unsupported type annotation (core/general/miq/miq_line.py:62:0)
        let mut _MIQ_UNICODE_EMOJI_SUPPORTED = ();
        let mut _MIQ_CUSTOM_EMOJI_TOKEN = re.compile("<(a?):(\\w+):(\\d+)>");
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
