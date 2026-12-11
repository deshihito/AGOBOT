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
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/vc/saito.py:5:0)

// UNIMPLEMENTED: project import `core.support.embeds` has unresolved symbol(s): we (core/vc/saito.py:6:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/saito.py:7:0)

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/saito.py:11:0)

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::LOUPE;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_saito")))
}

// UNIMPLEMENTED: project import `core.support.legacy` has unresolved symbol(s): Responder (core/vc/saito.py:18:0)

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): SHARED_FEATURES, get_manager (core/vc/saito.py:19:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_embed_v2 (core/vc/saito.py:20:0)

pub use crate::core::vc::voice_media::FRAME_BYTES;
// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, add_mixer_tap, add_receive_sink, remove_audio_source, remove_mixer_tap, remove_receive_sink (core/vc/saito.py:21:0)

pub use crate::core::vc::match_image::render_match_card;
// UNIMPLEMENTED: project import `core.vc.match_image` has unresolved symbol(s): fetch_guild_icon_bytes (core/vc/saito.py:30:0)

pub use crate::core::leaderboard_image::BoardRow;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): board_safe_name, fetch_avatar_bytes, render_leaderboard_png (core/vc/saito.py:31:0)

pub const MEMBERS_BOARD_MAX: i64 = 60;

// UNIMPLEMENTED: class _RelaySink: inheritance from voice_recv.AudioSink is not supported in v1 (core/vc/saito.py:41:0)

// UNIMPLEMENTED: class _SilenceSource: inheritance from discord.AudioSource is not supported in v1 (core/vc/saito.py:62:0)

// UNIMPLEMENTED: function `format_match_relay` has unannotated parameter(s): attachment_urls (core/vc/saito.py:76:0)

// UNIMPLEMENTED: class MatchMembersView: inheritance from discord.ui.View is not supported in v1 (core/vc/saito.py:86:0)

// UNIMPLEMENTED: class SaitoRelay: inheritance from commands.Cog is not supported in v1 (core/vc/saito.py:106:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/vc/saito.py:424:0)

fn main() {}
