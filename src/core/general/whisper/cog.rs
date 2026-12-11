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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/general/whisper/cog.py:1:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/general/whisper/cog.py:2:0)

// import logging (mapped)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.whisper.cog"))
}

// UNIMPLEMENTED: function whisper_panel_embed: return type annotation has no Rust equivalent in v1 (core/general/whisper/cog.py:8:0)

// UNIMPLEMENTED: class WhisperModal: inheritance from discord.ui.Modal is not supported in v1 (core/general/whisper/cog.py:13:0)

// UNIMPLEMENTED: class WhisperView: inheritance from discord.ui.View is not supported in v1 (core/general/whisper/cog.py:51:0)

// UNIMPLEMENTED: class WhisperCog: inheritance from commands.Cog is not supported in v1 (core/general/whisper/cog.py:62:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/general/whisper/cog.py:88:0)

fn main() {}
