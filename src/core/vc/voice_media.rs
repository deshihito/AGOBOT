//! Shared voice-client media paths for compatible voice features.
//!
//! Discord VoiceClient allows one playback source and one receive sink. This module
//! multiplexes per-feature PCM sources and fans received VoiceData out to registered
//! feature sinks without introducing external audio processing services.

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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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
#[derive(Clone, Debug)]
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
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
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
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
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}
fn __xlate_bytes_hex(__b: &[u8]) -> String {
    __b.iter().map(|__c| format!("{:02x}", __c)).collect()
}
fn __xlate_bytes_decode(__b: &[u8]) -> String {
    match std::str::from_utf8(__b) {
        Ok(__s) => __s.to_string(),
        Err(__e) => __xlate_raise(
            "UnicodeDecodeError",
            format!("'utf-8' codec can't decode bytes: {}", __e),
        ),
    }
}
fn __xlate_bytes_decode_replace(__b: &[u8]) -> String {
    String::from_utf8_lossy(__b).into_owned()
}
fn __xlate_bytes_decode_ignore(__b: &[u8]) -> String {
    let mut __out = String::new();
    let mut __rest = __b;
    loop {
        match std::str::from_utf8(__rest) {
            Ok(__s) => {
                __out.push_str(__s);
                return __out;
            }
            Err(__e) => {
                let __valid = __e.valid_up_to();
                __out.push_str(unsafe { std::str::from_utf8_unchecked(&__rest[..__valid]) });
                let __skip = __e.error_len().unwrap_or(__rest.len() - __valid);
                __rest = &__rest[__valid + __skip..];
            }
        }
    }
}
fn __xlate_bytes_pad(__b: &[u8], __width: i64, __fill: &[u8], __mode: &str) -> Vec<u8> {
    let __fill_b = __fill.first().copied().unwrap_or(b' ');
    if __width <= __b.len() as i64 {
        return __b.to_vec();
    }
    let __pad = (__width - __b.len() as i64) as usize;
    match __mode {
        "ljust" => {
            let mut __out = __b.to_vec();
            __out.extend(std::iter::repeat(__fill_b).take(__pad));
            __out
        }
        "rjust" => {
            let mut __out: Vec<u8> = std::iter::repeat(__fill_b).take(__pad).collect();
            __out.extend_from_slice(__b);
            __out
        }
        "zfill" => {
            let __sign_len = if __b.first().is_some_and(|__c| *__c == b'+' || *__c == b'-') {
                1
            } else {
                0
            };
            let mut __out = __b[..__sign_len].to_vec();
            __out.extend(std::iter::repeat(b'0').take(__pad));
            __out.extend_from_slice(&__b[__sign_len..]);
            __out
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let mut __out: Vec<u8> = std::iter::repeat(__fill_b).take(__left).collect();
            __out.extend_from_slice(__b);
            __out.extend(std::iter::repeat(__fill_b).take(__pad - __left));
            __out
        }
    }
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `array` has no Rust mapping (core/vc/voice_media.py:9:0)

// import logging (mapped)

// import threading (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/voice_media.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/voice_media.py:14:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.vc.voice_media"))
}

pub const FRAME_BYTES: i64 = 3840;

pub fn _mix_frames(mut frames: Vec<Vec<u8>>) -> Vec<u8> {
    frames = frames
        .iter()
        .filter(|frame| !(**frame).is_empty())
        .map(|frame| {
            __xlate_bytes_pad(
                &__xlate_slice_vec(&(*frame), None, Some(FRAME_BYTES as i64), None),
                FRAME_BYTES,
                &vec![0u8],
                "ljust",
            )
        })
        .collect::<Vec<_>>();
    if !(!(frames).is_empty()) {
        return {
            let __seq = (vec![0u8]);
            let __n = (FRAME_BYTES).max(0) as usize;
            __seq
                .iter()
                .cloned()
                .cycle()
                .take(__seq.len() * __n)
                .collect::<Vec<_>>()
        };
    }
    if ((frames).len() as i64) == 1 {
        return __xlate_index(&(frames), 0 as i64);
    }
    let mut accum = array.array("i", {
        let __seq = (vec![0]);
        let __n = (__floordiv(FRAME_BYTES, 2)).max(0) as usize;
        __seq
            .iter()
            .cloned()
            .cycle()
            .take(__seq.len() * __n)
            .collect::<Vec<_>>()
    });
    for frame in frames {
        let mut samples = array.array("h");
        samples.frombytes(frame);
        for (index, sample) in samples
            .into_iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            accum[(index) as usize] += sample;
        }
    }
    let mut gain = __pypow_f64((((frames).len() as i64) as f64), -0.5);
    let mut output = array.array("h");
    output.extend(
        accum
            .into_iter()
            .map(|sample| std::cmp::max(-32768, std::cmp::min(32767, ((sample * gain) as i64)))),
    );
    output.tobytes()
}

// UNIMPLEMENTED: class SharedAudioSource: inheritance from discord.AudioSource is not supported in v1 (core/vc/voice_media.py:39:0)

// UNIMPLEMENTED: class SharedReceiveSink: inheritance from voice_recv.AudioSink is not supported in v1 (core/vc/voice_media.py:143:0)

// UNIMPLEMENTED: function `get_audio_mixer` has unannotated parameter(s): vc (core/vc/voice_media.py:192:0)

// UNIMPLEMENTED: function `add_audio_source` has unannotated parameter(s): vc, source, after (core/vc/voice_media.py:200:0)

// UNIMPLEMENTED: function `remove_audio_source` has unannotated parameter(s): vc, error (core/vc/voice_media.py:208:0)

// UNIMPLEMENTED: function `has_audio_source` has unannotated parameter(s): vc (core/vc/voice_media.py:213:0)

// UNIMPLEMENTED: function `add_mixer_tap` has unannotated parameter(s): vc, callback (core/vc/voice_media.py:218:0)

// UNIMPLEMENTED: function `remove_mixer_tap` has unannotated parameter(s): vc (core/vc/voice_media.py:225:0)

// UNIMPLEMENTED: function `add_receive_sink` has unannotated parameter(s): vc (core/vc/voice_media.py:230:0)

// UNIMPLEMENTED: function `remove_receive_sink` has unannotated parameter(s): vc (core/vc/voice_media.py:242:0)

fn main() {}
