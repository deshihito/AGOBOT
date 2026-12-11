//! 「価値観ゲージ」（Wavelength 系のチーム対戦）。
//!
//! 盤面表現: 目盛りとターゲット帯は空間情報なので、PIL で描いたゲージ画像
//! （core/board_image.render_gauge）を MediaGallery で見せる。公開タイミングが
//! ラウンドに数回だけなので画像再生成・添付コストは小さい。結果発表は毎回
//! 新しいメッセージで送り、編集時の添付落ち（panel_v2 の既知問題）を避ける。
//! 操作は目盛りボタン（ラベルは 00〜10 のゼロ埋めで幅均一）＋モーダル＋ボタン。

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

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/general/gauge/cog.py:14:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/general/gauge/cog.py:15:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::board_image::render_gauge;

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView (core/general/gauge/cog.py:19:0)

pub use crate::core::general::gauge::gauge::SCALE;
pub use crate::core::general::gauge::gauge::TARGET_SCORE;
// UNIMPLEMENTED: project import `core.general.gauge.gauge` has unresolved symbol(s): GaugeGame (core/general/gauge/cog.py:20:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.gauge.cog"))
}

pub const GAME_ID: &str = "gauge";

pub const RECRUIT_SECONDS: i64 = 60;

pub const HINT_SECONDS: i64 = 90;

pub const GUESS_SECONDS: i64 = 90;

pub const COUNTER_SECONDS: i64 = 20;

pub const MIN_PLAYERS: i64 = 4;

pub const MAX_PLAYERS: i64 = 12;

pub fn gauge_panel(title: String, body: String, png: Vec<u8>, filename: String) -> GamePanelView {
    let mut panel = GamePanelView(title, body);
    panel.add_extra(
        discord
            .ui
            .MediaGallery(discord.MediaGalleryItem(format!("attachment://{}", filename))),
    );
    panel
}

// UNIMPLEMENTED: class HintModal: inheritance from discord.ui.Modal is not supported in v1 (core/general/gauge/cog.py:41:0)

// UNIMPLEMENTED: class Gauge: inheritance from commands.Cog is not supported in v1 (core/general/gauge/cog.py:57:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/general/gauge/cog.py:269:0)

pub fn main() {
    crate::core::game::hub::party_ranking::register("gauge".to_string());
}
