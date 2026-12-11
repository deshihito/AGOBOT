use std::collections::HashMap;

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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/autoplay.py:1:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2, as_embed_v2, wrap_panel_view (core/vc/music/autoplay.py:2:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/music/autoplay.py:3:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/autoplay.py:4:0)

// import asyncio (mapped)

// import time (mapped)

// import types (types) (erased)

// import logging (mapped)

// UNIMPLEMENTED: import `string` has no Rust mapping (core/vc/music/autoplay.py:9:0)

// import subprocess (mapped)

// import json (mapped)

// import io (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/music/autoplay.py:14:0)

// import tempfile (mapped)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (core/vc/music/autoplay.py:16:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/vc/music/autoplay.py:17:0)

// import math (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/autoplay.py:19:0)

// import threading (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/autoplay.py:22:0)

// UNIMPLEMENTED: import `scipy` has no Rust mapping (core/vc/music/autoplay.py:23:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/autoplay.py:24:0)

// import re (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/music/autoplay.py:26:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/music/autoplay.py:27:0)

// project import `core.vc` resolved via crate::

// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): SHARED_FEATURES, VoiceBusy, get_manager (core/vc/music/autoplay.py:29:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/music/autoplay.py:30:0)

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/music/autoplay.py:31:0)

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;

// UNIMPLEMENTED: project import `core.vc.music.music_activity` has unresolved symbol(s): build_music_activity_snapshot (core/vc/music/autoplay.py:33:0)

// UNIMPLEMENTED: project import `core.vc.music.common` has unresolved symbol(s): * (core/vc/music/autoplay.py:35:0)

// project import `core.vc.music` resolved via crate::

pub const MAX_CONSECUTIVE_AUTO: i64 = 10;

pub const RELATED_FETCH_TIMEOUT_SECONDS: f64 = 25.0;

pub const RELATED_LIMIT: i64 = 25;

pub fn youtube_video_id(url: Option<String>) -> Option<String> {
    let mut r#match = _YT_ID_RE.search({
        let __v = (url).clone();
        if __v.is_some() {
            __v
        } else {
            ""
        }
    });
    Some(if r#match { r#match.group(1) } else { () })
}

pub struct AutoplayMixin {}
impl AutoplayMixin {
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/vc/music/autoplay.py:60:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/vc/music/autoplay.py:94:4)
    // UNIMPLEMENTED: function `_autoplay_toggle_impl` has unannotated parameter(s): interaction (core/vc/music/autoplay.py:108:4)
    pub async fn _autoplay_panel_impl(&self, r: Responder) {
        // UNIMPLEMENTED: project import `core.vc.music.ui` has unresolved symbol(s): AutoplayHistoryView (core/vc/music/autoplay.py:137:8)
        let mut state = self.get_state(r.guild.id);
        let mut enabled = state.get("autoplay_enabled", false);
        let mut embed = we();
        let mut view = AutoplayHistoryView(self, r.guild.id, embed);
        (r.send()).await;
    }
    // UNIMPLEMENTED: function `_history_clear_impl` has unannotated parameter(s): interaction (core/vc/music/autoplay.py:153:4)
    // UNIMPLEMENTED: function `_autoplay_exclude_keys` has unannotated parameter(s): state (core/vc/music/autoplay.py:166:4)
    pub async fn _notify_autoplay_capped(&self, guild_id: i64) {
        let mut state = self.get_state(guild_id);
        if state.get("autoplay_notice_sent") {
            return;
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/autoplay.py:184:8)
        let mut ctx_or_interaction = state.get("current_ctx") || state.get("current_interaction");
        if ctx_or_interaction.is_some() {
            (self._send_message(ctx_or_interaction)).await;
        }
        (self.update_panel(guild_id)).await;
    }
    pub async fn maybe_autoplay_refill(&self, guild_id: i64) -> bool {
        let mut state = self.get_state(guild_id);
        if !(state.get("autoplay_enabled")) || state.get("autoplay_stopped") {
            return false;
        }
        if state.get("autoplay_auto_count", 0) >= MAX_CONSECUTIVE_AUTO {
            (self._notify_autoplay_capped(guild_id)).await;
            return false;
        }
        let mut guild = self.bot.get_guild(guild_id);
        let mut vc = if guild { guild.voice_client } else { () };
        if vc.is_none() || !(vc.is_connected()) {
            return false;
        }
        let mut channel = getattr(vc, "channel", ());
        let mut members = getattr(channel, "members", ())
            || !(vec![])
                .is_empty()
                .into_iter()
                .filter(|m| !(getattr(m, "bot", false)))
                .map(|m| m)
                .collect::<Vec<_>>();
        if !(members) {
            return false;
        }
        if state["queue"].full() {
            return false;
        }
        let mut store = crate::core::vc::music::history::get_store();
        store.maybe_flush();
        let mut histories = members
            .into_iter()
            .map(|m| (m.id, store.user_tracks(m.id)))
            .collect::<std::collections::HashMap<_, _>>();
        let mut related = (self._fetch_related_tracks(guild_id, state)).await;
        let mut global_pool = store.all_tracks();
        let mut exclude = self._autoplay_exclude_keys(state);
        let mut member_names = members
            .into_iter()
            .map(|m| {
                (
                    m.id,
                    getattr(m, "display_name", ())
                        || getattr(m, "name", "")
                        || !("メンバー").is_empty(),
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        for _attempt in 0..3 {
            let mut picked = history.select_autoplay_candidate();
            if picked.is_none() {
                return false;
            }
            let (mut candidate, mut kind) = picked;
            let mut track = (self._candidate_to_queue_track(guild_id, candidate)).await;
            if track.is_none() {
                exclude.add(candidate.get("key"));
                continue;
            }
            if kind == "history" {
                let mut label = format!(
                    "{}の履歴から",
                    member_names.get(candidate.get("user_id"), "メンバー")
                );
            } else if kind == "related" {
                let mut label = "関連曲";
            } else {
                let mut label = "よく聴かれている曲";
            }
            let mut ok = (self.enqueue_track(guild_id, track)).await;
            if !(ok) {
                return false;
            }
            // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/autoplay.py:257:12)
            if candidate.get("user_id") {
                // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/autoplay.py:259:16)
            }
            return true;
        }
        false
    }
    // UNIMPLEMENTED: function `_candidate_to_queue_track` has unannotated parameter(s): candidate (core/vc/music/autoplay.py:263:4)
    pub async fn _autoplay_prefetch(&self, guild_id: i64) {
        // UNIMPLEMENTED: except handler for unmodeled exception `asyncio.CancelledError` is unsupported (inheritance hierarchy cannot be verified statically) (core/vc/music/autoplay.py:282:8)
    }
    // UNIMPLEMENTED: function `_fetch_related_tracks` has unannotated parameter(s): state (core/vc/music/autoplay.py:299:4)
    // UNIMPLEMENTED: function _extract_flat_entries: return type annotation has no Rust equivalent in v1 (core/vc/music/autoplay.py:363:4)
}

pub fn main() {
    let mut logger = __XlateLogger::new(&format!("{}", "cogs.sio_music"));
    let mut _YT_ID_RE = re.compile("(?:watch\\?v=|youtu\\.be/|/shorts/)([A-Za-z0-9_-]{6,})");
}
