use serde_json::Value;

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
fn __xlate_monotonic() -> f64 {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    START
        .get_or_init(std::time::Instant::now)
        .elapsed()
        .as_secs_f64()
}
fn __xlate_time_sleep(secs: f64) {
    if secs < 0.0 {
        __xlate_raise(
            "ValueError",
            "sleep length must be non-negative".to_string(),
        );
    }
    std::thread::sleep(std::time::Duration::from_secs_f64(secs));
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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// UNIMPLEMENTED: import `functools` has no Rust mapping (core/vc/transcription/buffer.py:3:0)

// import io (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/transcription/buffer.py:9:0)

// import collections (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/transcription/buffer.py:11:0)

// import aiohttp (subset mapped)

// import discord (subset mapped)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/transcription/buffer.py:14:0)

// import discord.ext (subset mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/transcription/buffer.py:16:0)

pub use crate::core::support::legacy::Responder;

// project import `core.vc` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/transcription/buffer.py:19:0)

pub use crate::core::vc::voice_recv_patch::patch_voice_recv_client;

// UNIMPLEMENTED: project import `core.support.messages` has unresolved symbol(s): voice_connection_failed (core/vc/transcription/buffer.py:21:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_receive_sink, remove_receive_sink (core/vc/transcription/buffer.py:22:0)

pub use crate::core::vc::transcription::speech_vad::SpeechDetector;

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::LOADING;
pub use crate::core::support::emojis::LOUPE;
pub use crate::core::support::emojis::PAUSE;

pub use crate::core::vc::transcription::common::*;

pub use crate::core::vc::transcription::common::CHANNELS;
pub use crate::core::vc::transcription::common::CONFIRM_FRAMES;
pub use crate::core::vc::transcription::common::DISCORD_SAMPLE_RATE;
pub use crate::core::vc::transcription::common::FRAME_SEC;
pub use crate::core::vc::transcription::common::HANGOVER_SEC;
pub use crate::core::vc::transcription::common::MAX_GAP_FILL_SEC;
pub use crate::core::vc::transcription::common::MAX_UTTERANCE_SECONDS;
pub use crate::core::vc::transcription::common::MIN_VOICE_BAND_RATIO;
pub use crate::core::vc::transcription::common::MIN_VOICE_RMS;
pub use crate::core::vc::transcription::common::ONSET_FRAMES;
pub use crate::core::vc::transcription::common::PRE_ROLL_SEC;
pub use crate::core::vc::transcription::common::SILENCE_THRESHOLD_SEC;
pub use crate::core::vc::transcription::common::TAIL_PAD_SEC;
pub use crate::core::vc::transcription::common::VAD_AGGRESSIVENESS;
pub use crate::core::vc::transcription::common::VOICE_SNR_RATIO;

pub use crate::core::vc::transcription::dsp::_frame_features;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_transcription")))
}

#[derive(Clone, serde::Serialize)]
pub struct UserAudioBuffer {
    pub user_id: i64,
    pub display_name: String,
    pub avatar_url: Option<String>,
    pub buffer: Vec<u8>,
    pub pre_roll: Option<Value>,
    pub last_speech_time: Option<Value>,
    pub is_speaking: bool,
    pub loud_frames: i64,
    pub speech_detector: crate::core::vc::transcription::speech_vad::SpeechDetector,
    pub noise_floor: Option<f64>,
    pub voice_run: i64,
    pub voiced_end: i64,
    pub _last_rtp_end: Option<i64>,
    pub _last_arrival: Option<f64>,
}
impl UserAudioBuffer {
    pub fn __xlate_placeholder() -> Self {
        Self {
            user_id: 0i64,
            display_name: String::new(),
            avatar_url: None,
            buffer: Vec::new(),
            pre_roll: None,
            last_speech_time: None,
            is_speaking: false,
            loud_frames: 0i64,
            speech_detector: SpeechDetector::__xlate_placeholder(),
            noise_floor: None,
            voice_run: 0i64,
            voiced_end: 0i64,
            _last_rtp_end: None,
            _last_arrival: None,
        }
    }
    pub fn new(user_id: i64, display_name: String, avatar_url: Option<String>) -> Self {
        let mut __this = Self {
            user_id: 0i64,
            display_name: String::new(),
            avatar_url: None,
            buffer: Vec::new(),
            pre_roll: None,
            last_speech_time: None,
            is_speaking: false,
            loud_frames: 0i64,
            speech_detector: SpeechDetector::__xlate_placeholder(),
            noise_floor: None,
            voice_run: 0i64,
            voiced_end: 0i64,
            _last_rtp_end: None,
            _last_arrival: None,
        };
        __this.user_id = user_id;
        __this.display_name = display_name;
        __this.avatar_url = avatar_url;
        __this.buffer = bytearray();
        __this.pre_roll = Some(serde_json::to_value(&(deque())).unwrap());
        __this.last_speech_time = Some(serde_json::to_value(&(__xlate_monotonic())).unwrap());
        __this.is_speaking = false;
        __this.loud_frames = 0;
        __this.speech_detector = SpeechDetector::new(VAD_AGGRESSIVENESS);
        __this.noise_floor = None;
        __this.voice_run = 0;
        __this.voiced_end = 0;
        __this._last_rtp_end = None;
        __this._last_arrival = None;
        __this
    }
    pub fn _missing_samples(&mut self, n_samples: i64, rtp_timestamp: Option<i64>) -> i64 {
        let mut now = __xlate_monotonic();
        let mut missing = 0;
        if rtp_timestamp.is_some() {
            if self._last_rtp_end.is_some() {
                let mut diff = rtp_timestamp.unwrap() - self._last_rtp_end & 4294967295;
                missing = if diff < 2147483648 { diff } else { 0 };
            }
            self._last_rtp_end = Some(rtp_timestamp.unwrap() + n_samples & 4294967295);
        } else if self._last_arrival.is_some() {
            let mut gap = now - self._last_arrival - FRAME_SEC;
            if gap > 0.06 {
                missing = (gap * DISCORD_SAMPLE_RATE as i64);
            }
        }
        self._last_arrival = Some(now);
        std::cmp::min(
            missing,
            (MAX_GAP_FILL_SEC * (DISCORD_SAMPLE_RATE as f64) as i64),
        )
    }
    pub fn _is_voice_frame(&mut self, pcm_data: Vec<u8>, vad_speech: bool) -> bool {
        let (mut rms, mut band_ratio) = _frame_features(pcm_data);
        let mut floor = if self.noise_floor.is_some() {
            self.noise_floor
        } else {
            Some(((rms).max(20.0)).min(300.0))
        };
        let mut is_voice = vad_speech
            && rms >= std::cmp::max(MIN_VOICE_RMS, floor * VOICE_SNR_RATIO)
            && band_ratio >= MIN_VOICE_BAND_RATIO;
        if rms < floor {
            floor = floor * 0.8 + rms * 0.2;
        } else {
            floor += (rms - floor) * (if is_voice { 0.0002 } else { 0.002 });
        }
        self.noise_floor = Some(std::cmp::max(floor, 20.0));
        is_voice
    }
    pub fn append(&mut self, pcm_data: Vec<u8>, rtp_timestamp: Option<i64>) {
        let mut audio_np = np.frombuffer(pcm_data);
        if ((audio_np).len() as i64) == 0 {
            return;
        }
        let mut n_samples = __floordiv(((audio_np).len() as i64), CHANNELS);
        let mut missing = self._missing_samples(n_samples, rtp_timestamp);
        if (missing != 0) {
            self.speech_detector.reset();
            self.voice_run = 0;
        }
        let mut vad_speech = self.speech_detector.has_speech(pcm_data);
        let mut is_voice = self._is_voice_frame(pcm_data, vad_speech);
        self.voice_run = if is_voice { self.voice_run + 1 } else { 0 };
        let mut now = __xlate_monotonic();
        if !(self.is_speaking) {
            if self.voice_run < ONSET_FRAMES {
                if (missing != 0) {
                    self.pre_roll.clear();
                }
                self.pre_roll.push(pcm_data.clone());
                return;
            }
            self.is_speaking = true;
            self.loud_frames = self.voice_run - 1;
            self.last_speech_time = Some(serde_json::to_value(&(now)).unwrap());
            for chunk in self.pre_roll.into_iter() {
                self.buffer.extend(chunk);
            }
            self.pre_roll.clear();
            self.voiced_end = ((self.buffer).len() as i64);
        } else if (missing != 0) {
            self.buffer.extend(bytes(
                missing * crate::core::vc::transcription::common::__data_FRAME_SIZE(),
            ));
        }
        if is_voice && self.voice_run >= CONFIRM_FRAMES {
            self.last_speech_time = Some(serde_json::to_value(&(now)).unwrap());
            self.loud_frames += 1;
            self.buffer.extend(pcm_data);
            self.voiced_end = ((self.buffer).len() as i64);
        } else if now - self.last_speech_time <= HANGOVER_SEC {
            self.buffer.extend(pcm_data);
        } else {
            self.buffer.extend(bytes(((pcm_data).len() as i64)));
        }
    }
    pub fn should_transcribe(&mut self) -> bool {
        if !(self.is_speaking) || ((self.buffer).len() as i64) == 0 {
            return false;
        }
        __xlate_monotonic() - self.last_speech_time > SILENCE_THRESHOLD_SEC
            || ((self.buffer).len() as i64)
                >= DISCORD_SAMPLE_RATE
                    * crate::core::vc::transcription::common::__data_FRAME_SIZE()
                    * MAX_UTTERANCE_SECONDS
    }
    pub fn pop_audio(&mut self) -> Option<(Vec<u8>, i64)> {
        if ((self.buffer).len() as i64) == 0 {
            self.is_speaking = false;
            self.loud_frames = 0;
            self.voiced_end = 0;
            return { None };
        }
        let mut keep = std::cmp::min(
            ((self.buffer).len() as i64),
            self.voiced_end
                + (__truediv(TAIL_PAD_SEC, FRAME_SEC) as i64)
                    * crate::core::vc::transcription::common::__data_BYTES_PER_FRAME(),
        );
        let mut pcm = bytes(__xlate_slice_vec(
            &self.buffer,
            None,
            Some(keep as i64),
            None,
        ));
        let mut loud_frames = self.loud_frames;
        self.buffer.clear();
        self.is_speaking = false;
        self.loud_frames = 0;
        self.voiced_end = 0;
        Some((pcm, loud_frames))
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    // UNIMPLEMENTED: import `scipy.signal` has no Rust mapping (core/vc/transcription/buffer.py:26:4)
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
                                || -> Option<()> {
                                    let mut resample_poly = ();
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
                return;
            }
        }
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
