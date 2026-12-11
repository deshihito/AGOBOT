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

// UNIMPLEMENTED: import `array` has no Rust mapping (core/vc/voice_media.py:9:0)

// import logging (mapped)

// import threading (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/voice_media.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/voice_media.py:14:0)

pub const FRAME_BYTES: i64 = 3840;

pub fn _mix_frames(frames: Vec<Vec<u8>>) -> Vec<u8> {
    frames = frames
        .iter()
        .filter(|frame| !**frame.is_empty())
        .map(|frame| {
            __xlate_index(
                &*frame,
                todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64,
            )
            .ljust(
                FRAME_BYTES,
                todo!("UNIMPLEMENTED: literal of type bytes is not supported in v1"),
            )
        })
        .collect();
    if !(!frames.is_empty()) {
        return todo!("UNIMPLEMENTED: literal of type bytes is not supported in v1") * FRAME_BYTES;
    }
    if (frames.len() as i64) == 1 {
        return __xlate_index(&frames, 0 as i64);
    }
    let mut accum = array.array("i", vec![0] * __floordiv(FRAME_BYTES, 2));
    for frame in frames {
        let mut samples = array.array("h");
        samples.frombytes(frame);
        for (index, sample) in samples
            .into_iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            accum[index as usize] += sample;
        }
    }
    let mut gain = __pypow_f64(((frames.len() as i64) as f64), -0.5);
    let mut output = array.array("h");
    output.extend(
        accum
            .into_iter()
            .map(|sample| std::cmp::max(-32768, std::cmp::min(32767, (sample * gain as i64)))),
    );
    output.tobytes()
}

// UNIMPLEMENTED: class SharedAudioSource: inheritance from discord.AudioSource is not supported in v1 (core/vc/voice_media.py:39:0)

// UNIMPLEMENTED: class SharedReceiveSink: inheritance from voice_recv.AudioSink is not supported in v1 (core/vc/voice_media.py:143:0)

// UNIMPLEMENTED: function `get_audio_mixer` has unannotated parameter(s): vc (core/vc/voice_media.py:192:0)

// UNIMPLEMENTED: function `add_audio_source` has unannotated parameter(s): vc, source, after (core/vc/voice_media.py:200:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/vc/voice_media.py:208:0)

// UNIMPLEMENTED: function `has_audio_source` has unannotated parameter(s): vc (core/vc/voice_media.py:213:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/vc/voice_media.py:218:0)

// UNIMPLEMENTED: function `remove_mixer_tap` has unannotated parameter(s): vc (core/vc/voice_media.py:225:0)

// UNIMPLEMENTED: function `add_receive_sink` has unannotated parameter(s): vc, sink (core/vc/voice_media.py:230:0)

// UNIMPLEMENTED: function `remove_receive_sink` has unannotated parameter(s): vc (core/vc/voice_media.py:242:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new("core.vc.voice_media");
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
