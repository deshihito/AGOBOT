use std::collections::HashMap;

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/common.py:1:0)

pub use crate::core::support::messages::MUSIC_VC_REQUIRED;

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2 (core/vc/music/common.py:3:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/common.py:4:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/common.py:5:0)

// import asyncio (mapped)

// import time (mapped)

// import types (types) (erased)

// import logging (mapped)

// UNIMPLEMENTED: import `string` has no Rust mapping (core/vc/music/common.py:10:0)

// import subprocess (mapped)

// import json (mapped)

// import io (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/music/common.py:15:0)

// import tempfile (mapped)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (core/vc/music/common.py:17:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/vc/music/common.py:18:0)

// import math (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/common.py:20:0)

// import threading (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/common.py:23:0)

// UNIMPLEMENTED: import `scipy` has no Rust mapping (core/vc/music/common.py:24:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/common.py:25:0)

// import re (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/music/common.py:27:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/music/common.py:28:0)

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): SHARED_FEATURES, VoiceBusy, get_manager (core/vc/music/common.py:30:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/music/common.py:31:0)

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/music/common.py:32:0)

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;

// UNIMPLEMENTED: project import `core.vc.music.music_activity` has unresolved symbol(s): build_music_activity_snapshot (core/vc/music/common.py:34:0)

pub const YTDL_OPTIONS: &[(&str, &str)] = &[
    ("format", "bestaudio[acodec!=none]/bestaudio/best"),
    ("noplaylist", true),
    ("quiet", true),
    ("no_warnings", true),
    ("default_search", "ytsearch"),
    ("source_address", "0.0.0.0"),
    (
        "extractor_args",
        &[("youtube", &[("player_client", &["android"])])],
    ),
];

pub const MAX_QUEUE_SIZE: i64 = 50;

pub const MAX_PLAYLIST_ITEMS: i64 = 50;

pub fn soundcloud_url_kind(value: String) -> Option<String> {
    let mut text = {
        let __v = (value).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }
    .strip();
    if !(SOUNDCLOUD_URL_RE.r#match(text)) {
        return None;
    }
    let mut path = text.split("soundcloud.com", 1)[-1 as usize];
    Some(
        if path.contains(&"/sets/") {
            "set"
        } else {
            "track"
        }
        .to_string(),
    )
}

pub fn niconico_url_kind(value: String) -> Option<String> {
    let mut text = {
        let __v = (value).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }
    .strip();
    Some(if NICOVIDEO_URL_RE.r#match(text) {
        "track"
    } else {
        ()
    })
}

pub const MAX_TTS_CHARS: i64 = 300;

pub const MIN_PLAYBACK_SPEED: f64 = 0.5;

pub const MAX_PLAYBACK_SPEED: f64 = 64.0;

pub const PANEL_TIMEOUT_SECONDS: i64 = 900;

pub const SNAPSHOT_INTERVAL_SECONDS: f64 = 30.0;

// UNIMPLEMENTED: function `is_same_voice_channel` has unannotated parameter(s): user, voice_client (core/vc/music/common.py:126:0)

pub fn build_atempo_filters(speed: f64) -> Vec<String> {
    let mut remaining = (MIN_PLAYBACK_SPEED).max((MAX_PLAYBACK_SPEED).min((speed as f64)));
    let mut filters: Vec<String> = vec![];
    while remaining > 2.0 {
        filters.push("atempo=2.0".to_string());
        remaining /= 2.0;
    }
    filters.push(todo!(
        "UNIMPLEMENTED: f-string format specifiers are not supported in v1"
    ));
    filters
}

pub fn is_safe_custom_audio_filter(filter_text: String) -> bool {
    if !(!(filter_text).is_empty())
        || ("\n", "\r", ";", "|")
            .into_iter()
            .any(|char| filter_text.contains(&*char))
    {
        return false;
    }
    for part in filter_text
        .split(&",")
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()
    {
        let mut name = __xlate_index(
            &{
                let __m = 1;
                if __m < 0 {
                    part.split(&"=")
                        .map(|__s| __s.to_string())
                        .collect::<Vec<String>>()
                } else {
                    part.splitn((__m + 1) as usize, &"=")
                        .map(|__s| __s.to_string())
                        .collect::<Vec<String>>()
                }
            },
            0 as i64,
        )
        .trim()
        .to_string();
        if !SAFE_CUSTOM_AUDIO_FILTERS.contains(&name) {
            return false;
        }
    }
    true
}

// UNIMPLEMENTED: function `build_ffmpeg_headers` has unannotated parameter(s): headers (core/vc/music/common.py:207:0)

// UNIMPLEMENTED: class FFmpegPCMAudioDiagnostics: inheritance from discord.FFmpegPCMAudio is not supported in v1 (core/vc/music/common.py:221:0)

pub fn encode_full_id(guild_id: i64, channel_id: i64, message_id: i64) -> String {
    let mut combined = guild_id << 128 | channel_id << 64 | message_id;
    if combined == 0 {
        return BASE62[0 as usize];
    }
    let mut arr = vec![];
    let mut base = ((BASE62).len() as i64);
    while (combined != 0) {
        let (mut combined, mut rem) = divmod(combined, base);
        arr.push(BASE62[rem]);
    }
    arr.reverse();
    arr.join("")
}

// UNIMPLEMENTED: return type of `decode_full_id` cannot be determined uniquely from its return statements (core/vc/music/common.py:281:0)

// UNIMPLEMENTED: project import `core.support.embeds` has unresolved symbol(s): we (core/vc/music/common.py:292:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_music"));
        let mut YTDL_COOKIE_FILE = std::env::var(&"YTDLP_COOKIE_FILE").ok();
        if (YTDL_COOKIE_FILE).is_some() {
            // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/common.py:59:4)
        }
        let mut BASE62 = string.digits + string.ascii_lowercase + string.ascii_uppercase;
        let mut SPOTIFY_PLAYLIST_RE = re.compile(
            "https?://open\\.spotify\\.com/(?:intl-[^/]+/)?playlist/([A-Za-z0-9]+)",
            re.IGNORECASE,
        );
        let mut SOUNDCLOUD_URL_RE = re.compile(
            "https?://(?:[a-z0-9-]+\\.)?soundcloud\\.com/",
            re.IGNORECASE,
        );
        let mut NICOVIDEO_URL_RE = re.compile(
            "https?://(?:www\\.nicovideo\\.jp/watch/|nico\\.ms/)([a-z]{0,2}\\d+)",
            re.IGNORECASE,
        );
        let mut LOOP_CHOICES = vec![
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
        ];
        let mut PLAYLIST_ACTION_CHOICES = vec![
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
            app_commands.Choice(),
        ];
        let mut PLAYLIST_SCOPE_CHOICES = vec![app_commands.Choice(), app_commands.Choice()];
        let mut SAFE_CUSTOM_AUDIO_FILTERS = std::collections::HashSet::from([
            "acompressor".to_string(),
            "aecho".to_string(),
            "alimiter".to_string(),
            "apulsator".to_string(),
            "bass".to_string(),
            "dynaudnorm".to_string(),
            "equalizer".to_string(),
            "extrastereo".to_string(),
            "highpass".to_string(),
            "lowpass".to_string(),
            "loudnorm".to_string(),
            "treble".to_string(),
            "tremolo".to_string(),
            "vibrato".to_string(),
            "volume".to_string(),
        ]);
        let mut MUSIC_VC_REQUIRED_MESSAGE = MUSIC_VC_REQUIRED;
        let mut EQ_SETTINGS = serde_json::json!({ "flat": (), "wfs": "wfs", "bass": "bass=g=10,dynaudnorm", "echo": "aecho=0.8:0.8:200:0.4", "hall": "extrastereo=m=2.5", "vocal": "firequalizer=gain_entry='entry(100, -5); entry(1000, 5); entry(4000, 5); entry(8000, 0)'", "superbass": "firequalizer=gain_entry='entry(31, 15); entry(62, 10); entry(125, 5)'", "live": "aecho=0.8:0.88:60:0.4,lowpass=f=15000,surround,extrastereo=m=1.5", "rotate": "apulsator=hz=0.125:amount=1", "reverb": "afir", "spatial": "asplit=2[main][hrir_dummy];[hrir_dummy]pan=4c|c0=c0|c1=c1|c2=c0|c3=c1[hrirs];[main][hrirs]headphone=map=FL|FR:hrir=multich:type=freq" });
        let mut FFMPEG_REALTIME_PRESETS = (
            "bass",
            "echo",
            "hall",
            "vocal",
            "superbass",
            "live",
            "rotate",
        )
            .into_iter()
            .map(|key| {
                (
                    key,
                    EQ_SETTINGS
                        .get(key as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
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
