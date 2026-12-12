//! MIQ の LINE 風レンダラ・アゴ合成・フォーマット登録表。元 cogs/general.py から分割。

use std::collections::HashSet;

use serde_json::Value;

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
fn __xlate_repr_str(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_repr_vec_str(__xs: &[String]) -> String {
    let __parts: Vec<String> = __xs.iter().map(|__s| __xlate_repr_str(__s)).collect();
    format!("[{}]", __parts.join(", "))
}
fn __xlate_py_repr_debug(__s: &str) -> String {
    // Rust Debug of a container -> Python repr shape: single
    // quotes, True/False/None. Partial for strings containing
    // escaped quotes.
    let mut __out = String::new();
    let mut __chars = __s.chars().peekable();
    let mut __in_str = false;
    while let Some(__c) = __chars.next() {
        if __in_str {
            if __c == '\\' {
                if let Some(__n) = __chars.next() {
                    if __n == '"' {
                        __out.push('"');
                    } else {
                        __out.push('\\');
                        __out.push(__n);
                    }
                }
            } else if __c == '"' {
                __out.push('\'');
                __in_str = false;
            } else if __c == '\'' {
                __out.push_str("\\'");
            } else {
                __out.push(__c);
            }
        } else if __c == '"' {
            __out.push('\'');
            __in_str = true;
        } else if __c.is_alphabetic() {
            let mut __word = String::new();
            __word.push(__c);
            while let Some(&__n) = __chars.peek() {
                if __n.is_alphanumeric() || __n == '_' {
                    __word.push(__chars.next().unwrap());
                } else {
                    break;
                }
            }
            match __word.as_str() {
                "true" => __out.push_str("True"),
                "false" => __out.push_str("False"),
                "None" => __out.push_str("None"),
                "Some" => {}
                _ => __out.push_str(&__word),
            }
        } else {
            __out.push(__c);
        }
    }
    __out
}
fn __xlate_repr_vec_bool(__xs: &[bool]) -> String {
    let __parts: Vec<&str> = __xs
        .iter()
        .map(|__b| if *__b { "True" } else { "False" })
        .collect();
    format!("[{}]", __parts.join(", "))
}
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}

// from __future__ import annotations (compile-time only)

pub use crate::core::general::common::*;

pub use crate::core::general::miq::miq::_miq_clean_text;
pub use crate::core::general::miq::miq::_miq_display_text;
pub use crate::core::general::miq::miq::_miq_emoji_font_path;
pub use crate::core::general::miq::miq::_miq_emoji_width;
pub use crate::core::general::miq::miq::_miq_fallback_fonts;
pub use crate::core::general::miq::miq::_miq_is_emoji_unit;
pub use crate::core::general::miq::miq::_miq_split_units;
pub use crate::core::general::miq::miq::_miq_unit_bases;
pub use crate::core::general::miq::miq::miq_is_refusing;
pub use crate::core::general::miq::miq::render_miq_png;
pub use crate::core::general::miq::miq::_MIQ_EMOJI_SIZE;
pub use crate::core::general::miq::miq::MIQ_LINE_MAX_IMAGES;
pub use crate::core::general::miq::miq::MIQ_LINE_MAX_MESSAGES;
// UNIMPLEMENTED: project import `miq` has unresolved symbol(s): MIQ_NEW_H, MIQ_NEW_W, _MIQ_CUSTOM_EMOJI_TOKEN, _MIQ_REPO_ROOT, _miq_draw_centered, _miq_draw_name_units, _miq_fit, _miq_fit_units, _miq_is_image_attachment, _miq_load_font, _miq_mix, _miq_open_avatar, _miq_render_emoji_unit, _miq_save_png, _miq_sticker_renderable, _miq_truncate_units, _miq_unit_font, _miq_unit_width, _miq_units_width, _miq_wrap, miq_render_options, miq_resolve_format (core/general/miq/miq_line.py:6:0)

// UNIMPLEMENTED: project import `meme` has unresolved symbol(s): MEME_MAX_IMAGE_BYTES (core/general/miq/miq_line.py:18:0)

pub use crate::core::general::miq::miq_styles::render_miq_blueprint_png;
pub use crate::core::general::miq::miq_styles::render_miq_gif;
pub use crate::core::general::miq::miq_styles::render_miq_luxury_png;
pub use crate::core::general::miq::miq_styles::render_miq_manga_png;
pub use crate::core::general::miq::miq_styles::render_miq_music_png;
pub use crate::core::general::miq::miq_styles::render_miq_news_png;
pub use crate::core::general::miq::miq_styles::render_miq_novel_png;
pub use crate::core::general::miq::miq_styles::render_miq_pixel_png;
pub use crate::core::general::miq::miq_styles::render_miq_rpg_png;
pub use crate::core::general::miq::miq_styles::render_miq_tate_png;
pub use crate::core::general::miq::miq_styles::render_miq_xpost_png;
// UNIMPLEMENTED: project import `miq_styles` has unresolved symbol(s): _miq_date_str, _miq_heart, _miq_rng (core/general/miq/miq_line.py:19:0)

pub use crate::core::general::miq::miq_cards::render_miq_card_png;
pub use crate::core::general::miq::miq_cards::render_miq_dark_png;
pub use crate::core::general::miq::miq_cards::render_miq_glass_png;
pub use crate::core::general::miq::miq_cards::render_miq_neon_png;
pub use crate::core::general::miq::miq_cards::render_miq_note_png;
pub use crate::core::general::miq::miq_cards::render_miq_pastel_png;
pub use crate::core::general::miq::miq_cards::render_miq_pop_png;
pub use crate::core::general::miq::miq_cards::render_miq_ticket_png;

pub const MIQ_AGO_RARE_RATE: f64 = 0.02;

pub fn __global__MIQ_AGO_CACHE() -> &'static std::sync::Mutex<Option<Vec<Value>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Vec<Value>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

// UNIMPLEMENTED: function _miq_ago_images: return type annotation has no Rust equivalent in v1 (core/general/miq/miq_line.py:65:0)

// UNIMPLEMENTED: function `apply_ago_overlay` has unannotated parameter(s): rng (core/general/miq/miq_line.py:88:0)

pub struct MiqLineEntry {
    pub name: String,
    pub text: String,
    pub created_at: Option<Value>,
    pub avatar_bytes: Option<Vec<u8>>,
    pub avatar_image: Option<Value>,
    pub author_key: Option<Value>,
    pub segments: Option<Value>,
    pub images: Option<Value>,
    pub stickers: Option<Value>,
}
impl MiqLineEntry {
    pub fn new(
        name: String,
        text: String,
        created_at: Value,
        avatar_bytes: Option<Vec<u8>>,
        avatar_image: Value,
        author_key: Value,
        segments: Value,
        images: Value,
        stickers: Value,
    ) -> Self {
        let mut __this = Self {
            name: String::new(),
            text: String::new(),
            created_at: None,
            avatar_bytes: None,
            avatar_image: None,
            author_key: None,
            segments: None,
            images: None,
            stickers: None,
        };
        __this.name = name;
        __this.text = text;
        __this.created_at = Some(created_at);
        __this.avatar_bytes = avatar_bytes;
        __this.avatar_image = Some(avatar_image);
        __this.author_key = Some(author_key);
        __this.segments = Some(segments);
        __this.images = Some(images);
        __this.stickers = Some(stickers);
        __this
    }
    pub fn __repr__(&mut self) -> String {
        format!(
            "MiqLineEntry(name={}, text={}, author_key={})",
            __xlate_repr_str(&self.name),
            __xlate_repr_str(&self.text),
            format!("{:?}", self.author_key)
        )
    }
}

// UNIMPLEMENTED: function `_miq_line_field` has unannotated parameter(s): entry, key, default (core/general/miq/miq_line.py:156:0)

// UNIMPLEMENTED: function `_miq_line_time_str` has unannotated parameter(s): created_at (core/general/miq/miq_line.py:162:0)

// UNIMPLEMENTED: function `_miq_line_avatar_image` has unannotated parameter(s): entry (core/general/miq/miq_line.py:183:0)

pub fn __global__MIQ_UNICODE_EMOJI_SUPPORTED() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _miq_unicode_emoji_supported() -> bool {
    if __global__MIQ_UNICODE_EMOJI_SUPPORTED()
        .lock()
        .unwrap()
        .clone()
        .is_some()
    {
        return __global__MIQ_UNICODE_EMOJI_SUPPORTED()
            .lock()
            .unwrap()
            .clone();
    }
    *__global__MIQ_UNICODE_EMOJI_SUPPORTED().lock().unwrap() = false;
    let mut path = _miq_emoji_font_path();
    if (path).is_some() {
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_MIQ_UNICODE_EMOJI_SUPPORTED) escape into enclosing scope (core/general/miq/miq_line.py:212:8)
    }
    __global__MIQ_UNICODE_EMOJI_SUPPORTED()
        .lock()
        .unwrap()
        .clone()
}

// UNIMPLEMENTED: function `_miq_line_media_image` has unannotated parameter(s): value (core/general/miq/miq_line.py:225:0)

// UNIMPLEMENTED: function `_miq_line_entry_atoms` has unannotated parameter(s): entry (core/general/miq/miq_line.py:252:0)

// UNIMPLEMENTED: function `_miq_line_atom_width` has unannotated parameter(s): atom, draw, chain, emoji_path (core/general/miq/miq_line.py:294:0)

// UNIMPLEMENTED: function `_miq_line_wrap_atoms` has unannotated parameter(s): atoms, draw, chain, emoji_path (core/general/miq/miq_line.py:305:0)

// UNIMPLEMENTED: function `_miq_line_draw_atoms` has unannotated parameter(s): img, draw, line_atoms, chain, emoji_path, fill (core/general/miq/miq_line.py:325:0)

// UNIMPLEMENTED: function `_miq_line_fit_media` has unannotated parameter(s): image (core/general/miq/miq_line.py:352:0)

// UNIMPLEMENTED: function `render_miq_line_png` has unannotated parameter(s): entries (core/general/miq/miq_line.py:362:0)

// UNIMPLEMENTED: function `render_miq_pair_png` has unannotated parameter(s): entries (core/general/miq/miq_line.py:561:0)

// UNIMPLEMENTED: function `render_miq_versus_png` has unannotated parameter(s): entries (core/general/miq/miq_line.py:660:0)

// UNIMPLEMENTED: function `miq_collect_line_chain` has unannotated parameter(s): message, channel_resolver (core/general/miq/miq_line.py:782:0)

pub fn __data__MIQ_CUSTOM_EMOJI_TOKEN() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<(a?):(\\w+):(\\d+)>"))
}

// UNIMPLEMENTED: function `_miq_line_split_segments` has unannotated parameter(s): emoji_images (core/general/miq/miq_line.py:842:0)

#[derive(Clone)]
pub struct MiqLineMixin {}
impl MiqLineMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `_miq_render_line_file` has unannotated parameter(s): entries, prefs (core/general/miq/miq_line.py:874:4)
    // UNIMPLEMENTED: function `_miq_render_pair_file` has unannotated parameter(s): entries, prefs (core/general/miq/miq_line.py:889:4)
    // UNIMPLEMENTED: function `_miq_render_versus_file` has unannotated parameter(s): entries, prefs (core/general/miq/miq_line.py:904:4)
    // UNIMPLEMENTED: function `_miq_line_segments_for` has unannotated parameter(s): msg, emoji_cache (core/general/miq/miq_line.py:919:4)
    // UNIMPLEMENTED: function `_miq_line_image_bytes_for` has unannotated parameter(s): msg (core/general/miq/miq_line.py:942:4)
    // UNIMPLEMENTED: function `_miq_line_sticker_bytes_for` has unannotated parameter(s): msg (core/general/miq/miq_line.py:962:4)
    // UNIMPLEMENTED: function `_miq_build_line_file` has unannotated parameter(s): chain_messages, prefs (core/general/miq/miq_line.py:977:4)
    // UNIMPLEMENTED: function `_miq_build_pair_file` has unannotated parameter(s): chain_messages, prefs (core/general/miq/miq_line.py:1023:4)
    // UNIMPLEMENTED: function `_miq_build_versus_file` has unannotated parameter(s): chain_messages, prefs (core/general/miq/miq_line.py:1061:4)
    // UNIMPLEMENTED: function `_miq_build_file` has unannotated parameter(s): author, prefs, created_at (core/general/miq/miq_line.py:1100:4)
    // UNIMPLEMENTED: function `_miq_line_channel_resolver` has unannotated parameter(s): channel_id (core/general/miq/miq_line.py:1191:4)
    // UNIMPLEMENTED: function `_miq_line_file_for` has unannotated parameter(s): target, prefs (core/general/miq/miq_line.py:1202:4)
    // UNIMPLEMENTED: function `_miq_pair_file_for` has unannotated parameter(s): target, prefs (core/general/miq/miq_line.py:1221:4)
    // UNIMPLEMENTED: function `_miq_versus_file_for` has unannotated parameter(s): target, prefs (core/general/miq/miq_line.py:1240:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _MIQ_FORMAT_RENDERERS = serde_json::Value::Object(
            vec![
                (
                    ("manga").to_string(),
                    serde_json::to_value(&(render_miq_manga_png)).unwrap(),
                ),
                (
                    ("music").to_string(),
                    serde_json::to_value(&(render_miq_music_png)).unwrap(),
                ),
                (
                    ("news").to_string(),
                    serde_json::to_value(&(render_miq_news_png)).unwrap(),
                ),
                (
                    ("xpost").to_string(),
                    serde_json::to_value(&(render_miq_xpost_png)).unwrap(),
                ),
                (
                    ("rpg").to_string(),
                    serde_json::to_value(&(render_miq_rpg_png)).unwrap(),
                ),
                (
                    ("blueprint").to_string(),
                    serde_json::to_value(&(render_miq_blueprint_png)).unwrap(),
                ),
                (
                    ("pixel").to_string(),
                    serde_json::to_value(&(render_miq_pixel_png)).unwrap(),
                ),
                (
                    ("card").to_string(),
                    serde_json::to_value(&(render_miq_card_png)).unwrap(),
                ),
                (
                    ("neon").to_string(),
                    serde_json::to_value(&(render_miq_neon_png)).unwrap(),
                ),
                (
                    ("dark").to_string(),
                    serde_json::to_value(&(render_miq_dark_png)).unwrap(),
                ),
                (
                    ("pop").to_string(),
                    serde_json::to_value(&(render_miq_pop_png)).unwrap(),
                ),
                (
                    ("pastel").to_string(),
                    serde_json::to_value(&(render_miq_pastel_png)).unwrap(),
                ),
                (
                    ("ticket").to_string(),
                    serde_json::to_value(&(render_miq_ticket_png)).unwrap(),
                ),
                (
                    ("note").to_string(),
                    serde_json::to_value(&(render_miq_note_png)).unwrap(),
                ),
                (
                    ("luxury").to_string(),
                    serde_json::to_value(&(render_miq_luxury_png)).unwrap(),
                ),
                (
                    ("tate").to_string(),
                    serde_json::to_value(&(render_miq_tate_png)).unwrap(),
                ),
                (
                    ("novel").to_string(),
                    serde_json::to_value(&(render_miq_novel_png)).unwrap(),
                ),
                (
                    ("glass").to_string(),
                    serde_json::to_value(&(render_miq_glass_png)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut _MIQ_DATED_FORMATS = std::collections::HashSet::from([
            "blueprint".to_string(),
            "card".to_string(),
            "ticket".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>();
        let mut _MIQ_AGO_DIR = __truediv(
            (__truediv((_MIQ_REPO_ROOT as f64), ("assets" as f64)) as f64),
            ("miq_ago" as f64),
        );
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
