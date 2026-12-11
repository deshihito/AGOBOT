fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
fn __pypow_f64(__a: f64, __b: f64) -> f64 {
    if __a == 0.0 && __b < 0.0 {
        __xlate_raise(
            "ZeroDivisionError",
            "0.0 cannot be raised to a negative power".to_string(),
        );
    }
    __a.powf(__b)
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
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
}
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        if lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import re (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/tts.py:7:0)

// import subprocess (mapped)

// import tempfile (mapped)

// import time (mapped)

// import dataclasses (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `aiohttp` has no Rust mapping (core/vc/tts.py:13:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/tts.py:14:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/tts.py:15:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/tts.py:16:0)

// UNIMPLEMENTED: project import `core.support.embeds` has unresolved symbol(s): we (core/vc/tts.py:17:0)

pub use crate::core::support::emojis::FAILED;

// project import `core.general` resolved via crate::

// project import `core.general.ai` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

pub use crate::core::support::legacy::TRANSIENT_LOG_DELETE_AFTER_SECONDS;
// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/tts.py:22:0)

pub use crate::core::vc::voice_session::feature_label;
pub use crate::core::vc::voice_session::stop_hint;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): VoiceBusy, get_manager (core/vc/tts.py:23:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, remove_audio_source (core/vc/tts.py:24:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_panel_v2, as_embed_v2 (core/vc/tts.py:25:0)

// UNIMPLEMENTED: project import `core.vc.common` has unresolved symbol(s): * (core/vc/tts.py:27:0)

pub const TTS_API_BASE: &str = "https://api.tts.quest/v3/voicevox";

pub const TTS_DEFAULT_SPEAKER: i64 = 3;

pub const TTS_MAX_CHARS: i64 = 300;

pub const TTS_CHUNK_CHARS: i64 = 100;

pub const TTS_QUEUE_MAX: i64 = 10;

pub const TTS_SPEED_RANGE: (f64, f64) = (0.5, 2.0);

pub const TTS_IGNORE_PREFIXES: (&str, &str, &str) = ("/", ";", "；");

pub const TTS_ENGINE_VOICEVOX: &str = "voicevox";

pub const TTS_ENGINE_SARASHINA: &str = "sarashina";

// UNIMPLEMENTED: class TTSError: inheritance from Exception is not supported in v1 (core/vc/tts.py:74:0)

#[derive(Clone, Debug, PartialEq)]
pub struct TTSSettings {
    pub pitch: f64,
    pub speed: f64,
}
impl std::fmt::Display for TTSSettings {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "TTSSettings(")?;
        write!(__f, "pitch={}", __xlate_fmt_f64(self.pitch))?;
        write!(__f, ", ")?;
        write!(__f, "speed={}", __xlate_fmt_f64(self.speed))?;
        write!(__f, ")")
    }
}
impl TTSSettings {
    pub fn new(pitch: f64, speed: f64) -> Self {
        Self { pitch, speed }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/vc/tts.py:80:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/vc/tts.py:83:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/vc/tts.py:84:4)
}

pub fn resolve_sarashina_voice(value: String) -> String {
    value = value.trim().to_string().to_lowercase();
    if !(!(value).is_empty()) {
        __xlate_raise(
            "ValueError",
            format!("{}", "Sarashina の声の名前を入力してください。"),
        );
    }
    if sarashina_ai.VOICES.contains(&value) {
        return value;
    }
    let mut matches = sarashina_ai
        .VOICES
        .into_iter()
        .filter(|name| name.contains(&value))
        .map(|name| name)
        .collect::<Vec<_>>();
    if !(matches) {
        __xlate_raise(
            "ValueError",
            format!(
                "{}",
                format!("「{}」に当てはまる Sarashina の声がありません。", value)
            ),
        );
    }
    if ((matches).len() as i64) == 1 {
        return matches[0 as usize];
    }
    let mut listing = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported").into_iter().map(|name| format!("`{}`", name)).join(", ");
    let mut more = if ((matches).len() as i64) > 25 {
        format!(" …ほか {} 件", ((matches).len() as i64) - 25)
    } else {
        ""
    };
    __xlate_raise(
        "ValueError",
        format!(
            "{}",
            format!(
                "「{}」は {} 件あります。声の名前を正確に入力してください。\n{}{}",
                value,
                ((matches).len() as i64),
                listing,
                more
            )
        ),
    );
}

pub fn _tempo_filters(tempo: f64) -> Vec<String> {
    let mut filters: Vec<String> = vec![];
    while tempo > 2.0 {
        filters.push("atempo=2.0".to_string());
        tempo /= 2.0;
    }
    while tempo < 0.5 {
        filters.push("atempo=0.5".to_string());
        tempo /= 0.5;
    }
    filters.push(todo!(
        "UNIMPLEMENTED: f-string format specifiers are not supported in v1"
    ));
    filters
}

pub fn build_tts_filters(pitch: f64, speed: f64) -> String {
    let mut factor = if (pitch).abs() >= 0.01 {
        __pypow_f64(2.0, __truediv(pitch, 12.0))
    } else {
        1.0
    };
    let mut filters: Vec<String> = vec![];
    if factor != 1.0 {
        filters += vec![
            "aresample=48000".to_string(),
            format!("asetrate={}", round(48000.0 * factor)),
            "aresample=48000".to_string(),
        ];
    }
    let mut tempo = __truediv(speed, factor);
    if (tempo - 1.0).abs() >= 0.001 {
        filters += _tempo_filters(tempo);
    }
    filters.join(",")
}

pub fn split_tts_text(text: String, limit: i64) -> Vec<String> {
    let mut chunks: Vec<String> = vec![];
    let mut current = "";
    for part in regex::Regex::new(&"(?<=[。！？!?\\n])")
        .unwrap()
        .split(&__xlate_slice_str(
            &text,
            None,
            Some(TTS_MAX_CHARS as i64),
            None,
        ))
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()
    {
        part = part.trim().to_string();
        if !(!(part).is_empty()) {
            continue;
        }
        while ((part).chars().count() as i64) > limit {
            if !(current).is_empty() {
                chunks.push(current.to_string());
                current = "";
            }
            chunks.push(__xlate_slice_str(&part, None, Some(limit as i64), None));
            part = __xlate_slice_str(&part, Some(limit as i64), None, None);
        }
        if ((current).chars().count() as i64) + ((part).chars().count() as i64) <= limit {
            current += part;
        } else {
            chunks.push(current.to_string());
            current = part;
        }
    }
    if !(current).is_empty() {
        chunks.push(current.to_string());
    }
    chunks
}

// UNIMPLEMENTED: function `clean_message_text` has unannotated parameter(s): message (core/vc/tts.py:150:0)

// UNIMPLEMENTED: class TTSCog: inheritance from commands.Cog is not supported in v1 (core/vc/tts.py:162:0)

// UNIMPLEMENTED: class TTSSettingsModal: inheritance from discord.ui.Modal is not supported in v1 (core/vc/tts.py:567:0)

// UNIMPLEMENTED: class TTSSayModal: inheritance from discord.ui.Modal is not supported in v1 (core/vc/tts.py:609:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_voice"));
        let mut TTS_API_KEY = std::env::var(&"TTSQUEST_API_KEY").ok();
        let mut TTS_PITCH_RANGE = (-12.0, 12.0);
        let mut TTS_SETTINGS_PATH = std::path::PathBuf::from(
            std::env::var(&"TTS_SETTINGS_PATH")
                .unwrap_or_else(|_| "data/tts_settings.json".to_string()),
        );
        let mut TTS_ENGINES = (TTS_ENGINE_VOICEVOX, TTS_ENGINE_SARASHINA);
        let mut TTS_SARASHINA_DEFAULT_VOICE = sarashina_ai.DEFAULT_VOICE;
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
