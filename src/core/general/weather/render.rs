//! 天気カードの PIL レンダラ（白基調）。
//!
//! テーマは core/leaderboard_image.py に統一（薄グレーの背景、白カード、
//! 単一アクセント）。天気アイコンは外部素材を使わず PIL で自前描画する
//! （晴れ=太陽、くもり=雲、雨=雲+雨粒、雪=雲+雪片）。
//!
//! - render_forecast_png: 1地域の予報カード（今日/明日/明後日＋週間）。
//! - render_national_png: 定時投稿用の全国概況カード（主要12地点の
//!   今日/明日）。気象庁は全国予報図の静的画像を安定URLで公開して
//!   いないため、同じ予報JSONから AGO が自前で描く（リレーではなく
//!   蒸留側の設計判断。2026-11-10 確認）。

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

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (core/general/weather/render.py:16:0)

// import io (mapped)

// import re (mapped)

// import datetime (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/weather/render.py:21:0)

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached (core/general/weather/render.py:23:0)

pub use crate::core::leaderboard_image::BG;
pub use crate::core::leaderboard_image::CARD;
pub use crate::core::leaderboard_image::CARD_BORDER;
pub use crate::core::leaderboard_image::DEFAULT_ACCENT;
pub use crate::core::leaderboard_image::INK;
pub use crate::core::leaderboard_image::MUTE;

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): _card_rect, _font, _text_w (core/general/weather/render.py:32:0)

pub const TEMP_MAX_COLOR: (i64, i64, i64) = (211, 47, 47);

pub const TEMP_MIN_COLOR: (i64, i64, i64) = (41, 101, 185);

pub const SUN_COLOR: (i64, i64, i64) = (245, 166, 35);

pub const CLOUD_COLOR: (i64, i64, i64) = (144, 158, 178);

pub const RAIN_COLOR: (i64, i64, i64) = (41, 128, 225);

pub const SNOW_COLOR: (i64, i64, i64) = (110, 175, 225);

pub const WEEKDAYS: (&str, &str, &str, &str, &str, &str, &str) =
    ("月", "火", "水", "木", "金", "土", "日");

pub fn _weekday(date_text: String) -> String {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<String> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                return Some(WEEKDAYS[datetime.strptime(date_text, "%Y-%m-%d").weekday()]);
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
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<String> {
                                return Some("".to_string());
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

pub fn _md(date_text: String) -> String {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<String> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                let mut parsed = datetime.strptime(date_text, "%Y-%m-%d");
                return Some(format!("{}/{}", parsed.month, parsed.day));
                None
            }));
        match __try_res_4 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_5 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<String> {
                                return Some(date_text);
                                None
                            },
                        ));
                        match __h_res_7 {
                            Ok(__hr) => {
                                __try_ret_5 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_6 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_6 = Some(__payload);
                    }
                } else {
                    __try_pend_6 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_6 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_5 {
            return __v;
        }
    }
    unreachable!();
}

pub fn _clean_weather_text(text: String) -> String {
    let mut cleaned = __XlatePattern::new(&"[\\u3000\\s]+")
        .sub(
            &" ",
            &format!("{}", {
                let __v = (text).clone();
                if !__v.is_empty() {
                    __v
                } else {
                    ""
                }
            }),
        )
        .trim()
        .to_string();
    cleaned
}

// UNIMPLEMENTED: function `_wrap` has unannotated parameter(s): draw, font (core/general/weather/render.py:65:0)

// UNIMPLEMENTED: function `draw_weather_icon` has unannotated parameter(s): draw (core/general/weather/render.py:98:0)

// UNIMPLEMENTED: function `_draw_sun` has unannotated parameter(s): draw (core/general/weather/render.py:131:0)

// UNIMPLEMENTED: function `_draw_cloud` has unannotated parameter(s): draw (core/general/weather/render.py:144:0)

pub const CARD_W: i64 = 1000;

// UNIMPLEMENTED: function `render_forecast_png` has unannotated parameter(s): forecast (core/general/weather/render.py:164:0)

// UNIMPLEMENTED: function `_header` has unannotated parameter(s): draw (core/general/weather/render.py:174:0)

// UNIMPLEMENTED: function `_temp_text` has unannotated parameter(s): temp_max, temp_min (core/general/weather/render.py:183:0)

// UNIMPLEMENTED: function `_draw_temp_line` has unannotated parameter(s): draw, day, font (core/general/weather/render.py:194:0)

// UNIMPLEMENTED: function `_draw_forecast` has unannotated parameter(s): forecast (core/general/weather/render.py:201:0)

// UNIMPLEMENTED: function `render_national_png` has unannotated parameter(s): entries, fetched_at (core/general/weather/render.py:292:0)

// UNIMPLEMENTED: function `_draw_national` has unannotated parameter(s): entries, fetched_at (core/general/weather/render.py:305:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ACCENT = DEFAULT_ACCENT;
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
