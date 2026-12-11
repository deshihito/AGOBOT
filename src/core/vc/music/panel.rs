use std::collections::HashMap;

fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
}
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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/panel.py:1:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_embed_v2, edit_message_v2, wrap_panel_view (core/vc/music/panel.py:2:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/panel.py:3:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/panel.py:4:0)

// import asyncio (mapped)

// import time (mapped)

// import types (types) (erased)

// import logging (mapped)

// UNIMPLEMENTED: import `string` has no Rust mapping (core/vc/music/panel.py:9:0)

// import subprocess (mapped)

// import json (mapped)

// import io (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/music/panel.py:14:0)

// import tempfile (mapped)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (core/vc/music/panel.py:16:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/vc/music/panel.py:17:0)

// import math (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/panel.py:19:0)

// import threading (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/panel.py:22:0)

// UNIMPLEMENTED: import `scipy` has no Rust mapping (core/vc/music/panel.py:23:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/panel.py:24:0)

// import re (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/music/panel.py:26:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/music/panel.py:27:0)

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): SHARED_FEATURES, VoiceBusy, get_manager (core/vc/music/panel.py:29:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/music/panel.py:30:0)

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/music/panel.py:31:0)

pub use crate::core::support::emojis::CROCK;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::GEAR;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::PAUSE;
pub use crate::core::support::emojis::RESET;
pub use crate::core::support::emojis::SUCCESS;
pub use crate::core::support::emojis::THU;
pub use crate::core::support::emojis::VOL;

// UNIMPLEMENTED: project import `core.vc.music.music_activity` has unresolved symbol(s): build_music_activity_snapshot (core/vc/music/panel.py:33:0)

// UNIMPLEMENTED: project import `core.vc.music.common` has unresolved symbol(s): * (core/vc/music/panel.py:35:0)

// UNIMPLEMENTED: project import `core.vc.music.spatial` has unresolved symbol(s): SpatialControlView (core/vc/music/panel.py:36:0)

// UNIMPLEMENTED: project import `core.vc.music.ui` has unresolved symbol(s): build_music_panel_layout (core/vc/music/panel.py:37:0)

pub struct PanelMixin {}
impl PanelMixin {
    // UNIMPLEMENTED: function `_delete_superseded_panel` has unannotated parameter(s): message (core/vc/music/panel.py:43:4)
    pub async fn update_panel(&self, guild_id: i64) {
        let mut state = self.get_state(guild_id);
        let mut msg = state["panel_message"];
        if !(msg) {
            return;
        }
        if state["is_paused"] {
            let mut status_icon = PAUSE + " 一時停止中";
        } else if state["current_track"] {
            let mut status_icon = "▶️ 再生中";
        } else {
            let mut status_icon = RESET + " 停止中";
        }
        if state["current_track"] {
            let (_, mut filename, mut duration, _, _) = state["current_track"];
            let (mut m, mut s) = divmod((duration as i64), 60);
            let mut duration_str = if duration {
                todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1")
            } else {
                "不明"
            };
            let mut elapsed = state.get("elapsed_offset", 0.0);
            if !(state.get("is_paused")) {
                elapsed += (0.0).max(
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap()
                        .as_secs_f64()
                        - state.get(
                            "start_time",
                            std::time::SystemTime::now()
                                .duration_since(std::time::UNIX_EPOCH)
                                .unwrap()
                                .as_secs_f64(),
                        ),
                ) * state.get("speed", 1.0);
            }
            elapsed = if duration {
                std::cmp::min(elapsed, duration)
            } else {
                elapsed
            };
            let (mut elapsed_m, mut elapsed_s) = divmod((elapsed as i64), 60);
            if duration {
                let mut ratio = (1.0).min(__truediv((elapsed as f64), (duration as f64)));
                let mut filled = round(ratio * 16);
                let mut progress_bar = format!("{}{}", "█" * filled, "░" * (16 - filled));
                let mut progress_info =
                    todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1");
            } else {
                let mut progress_info =
                    todo!("UNIMPLEMENTED: f-string format specifiers are not supported in v1");
            }
            let mut track_info = format!("**{}** `[{}]`", filename, duration_str);
            if state.get("current_auto") {
                track_info.push_str(&format!(
                    "（自動再生: {}）",
                    state["current_auto"].get("label", "")
                ));
            }
        } else {
            let mut track_info = "*楽曲が再生されていません*";
            let mut progress_info = "*進捗は再生開始後に表示されます*";
        }
        let mut queue_size = state["queue"].qsize();
        let mut queue_info = if queue_size > 0 {
            format!("`{} 件` の楽曲が待機中", queue_size)
        } else {
            "待機中の楽曲はありません"
        };
        let mut current_eq = state["eq"];
        let mut eq_label = if current_eq == "custom" {
            format!("Custom (`{}`)", state["custom_eq_filter"])
        } else {
            current_eq.capitalize()
        };
        let mut panel_text = format!("# {} ボイスコントロールパネル\n**状態:** {}\n**オーディオ:** {} `{}%`　{} `{}x`　🎬 `{}`\n**再生中:** {}\n**進捗:** {}\n", MUSIC, status_icon, VOL, (state["volume"] * 100 as i64), THU, state["speed"], eq_label, track_info, progress_info);
        let mut loop_label = __get_str(
            &HashMap::from([
                ("off".to_string(), "OFF"),
                ("track".to_string(), "1曲"),
                ("queue".to_string(), "キュー"),
            ]),
            state.get("loop_mode"),
            "OFF",
        );
        let mut shuffle_label = if state.get("shuffle_enabled") {
            "ON"
        } else {
            "OFF"
        };
        let mut autoplay_label = if state.get("autoplay_enabled") {
            "ON"
        } else {
            "OFF"
        };
        panel_text.push_str(&format!(
            "**再生モード:** ループ `{}` / シャッフル `{}` / 自動再生 `{}`\n**予約キュー:** {}",
            loop_label, shuffle_label, autoplay_label, queue_info
        ));
        if state.get("autoplay_enabled") {
            panel_text.push_str("\n自動再生は、VCにいる人のリクエスト履歴をもとに選曲します（履歴は自動再生のために保存されます）。");
        }
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/vc/music/panel.py:125:8)
    }
    // UNIMPLEMENTED: function `apply_immediate_setting` has unannotated parameter(s): ctx_or_interaction (core/vc/music/panel.py:133:4)
    // UNIMPLEMENTED: function `_eq_impl` has unannotated parameter(s): interaction (core/vc/music/panel.py:173:4)
    // UNIMPLEMENTED: decorator `@staticmethod` is unsupported by default (core/vc/music/panel.py:194:4)
    // UNIMPLEMENTED: function _eq_choices: return type annotation has no Rust equivalent in v1 (core/vc/music/panel.py:194:4)
    // UNIMPLEMENTED: return type of `_volume_impl` cannot be determined uniquely from its return statements (core/vc/music/panel.py:206:4)
    // UNIMPLEMENTED: return type of `_speed_impl` cannot be determined uniquely from its return statements (core/vc/music/panel.py:217:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/vc/music/panel.py:229:4)
    pub async fn _spatial_panel(&self, r: Responder, guild_id: i64) {
        let mut view = SpatialControlView(self, guild_id);
        (r.send()).await;
    }
    // UNIMPLEMENTED: return type of `build_queue_embed` cannot be determined uniquely from its return statements (core/vc/music/panel.py:264:4)
    // UNIMPLEMENTED: function `_queue_impl` has unannotated parameter(s): interaction (core/vc/music/panel.py:293:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_music"));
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
