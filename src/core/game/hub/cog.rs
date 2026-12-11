//! /game: パーティーゲーム（人狼・ワードウルフ・UNO・ダウト・NGワード・お題しりとり・じゃんけん・Wordle・神経衰弱・ババ抜き・数字当て・フラッシュ暗算・大富豪・オセロ・ポーカー・将棋・チェス）の入口。
//!
//! ゲームを選ぶと、人数の目安・所要時間と「ルール」「募集する」ボタンが出る。
//! 募集は各ゲームの cog の ``start_recruit(interaction)`` をそのまま呼ぶので、個別のコマンド
//! （!doubt）と同じ流れになる。案内文は core/game/hub/game_guides.py。

use std::collections::HashSet;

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
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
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
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct __XlateColor {
    value: i64,
}
impl __XlateColor {
    fn new(value: i64) -> Self {
        Self { value }
    }
    fn from_rgb(r: i64, g: i64, b: i64) -> Self {
        Self {
            value: (r << 16) + (g << 8) + b,
        }
    }
    fn teal() -> Self {
        Self::new(0x1abc9c)
    }
    fn dark_teal() -> Self {
        Self::new(0x11806a)
    }
    fn green() -> Self {
        Self::new(0x2ecc71)
    }
    fn dark_green() -> Self {
        Self::new(0x1f8b4c)
    }
    fn blue() -> Self {
        Self::new(0x3498db)
    }
    fn dark_blue() -> Self {
        Self::new(0x206694)
    }
    fn purple() -> Self {
        Self::new(0x9b59b6)
    }
    fn dark_purple() -> Self {
        Self::new(0x71368a)
    }
    fn magenta() -> Self {
        Self::new(0xe91e63)
    }
    fn dark_magenta() -> Self {
        Self::new(0xad1457)
    }
    fn gold() -> Self {
        Self::new(0xf1c40f)
    }
    fn dark_gold() -> Self {
        Self::new(0xc27c0e)
    }
    fn orange() -> Self {
        Self::new(0xe67e22)
    }
    fn dark_orange() -> Self {
        Self::new(0xa84300)
    }
    fn red() -> Self {
        Self::new(0xe74c3c)
    }
    fn dark_red() -> Self {
        Self::new(0x992d22)
    }
    fn lighter_grey() -> Self {
        Self::new(0x95a5a6)
    }
    fn dark_grey() -> Self {
        Self::new(0x607d8b)
    }
    fn light_grey() -> Self {
        Self::new(0x979c9f)
    }
    fn darker_grey() -> Self {
        Self::new(0x546e7a)
    }
    fn og_blurple() -> Self {
        Self::new(0x7289da)
    }
    fn blurple() -> Self {
        Self::new(0x5865f2)
    }
    fn greyple() -> Self {
        Self::new(0x99aab5)
    }
    fn dark_theme() -> Self {
        Self::new(0x1a1a1e)
    }
    fn fuchsia() -> Self {
        Self::new(0xeb459e)
    }
    fn yellow() -> Self {
        Self::new(0xfee75c)
    }
    fn brand_green() -> Self {
        Self::new(0x57f287)
    }
    fn brand_red() -> Self {
        Self::new(0xed4245)
    }
    fn pink() -> Self {
        Self::new(0xeb459e)
    }
    fn default() -> Self {
        Self::new(0)
    }
    fn random() -> Self {
        Self::new(0)
    }
}
impl std::fmt::Display for __XlateColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:06x}", self.value)
    }
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateEmbed {
    title: Option<String>,
    description: Option<String>,
    url: Option<String>,
    color: Option<i64>,
    timestamp: Option<String>,
    footer: Option<serde_json::Value>,
    image: Option<serde_json::Value>,
    thumbnail: Option<serde_json::Value>,
    author: Option<serde_json::Value>,
    fields: Vec<serde_json::Value>,
}
impl __XlateEmbed {
    fn new(
        title: Option<String>,
        description: Option<String>,
        url: Option<String>,
        color: Option<i64>,
        timestamp: Option<String>,
    ) -> Self {
        Self {
            title,
            description,
            url,
            color,
            timestamp,
            footer: None,
            image: None,
            thumbnail: None,
            author: None,
            fields: Vec::new(),
        }
    }
    fn add_field(&mut self, name: String, value: String, inline: bool) -> Self {
        self.fields
            .push(serde_json::json!({ "inline": inline, "name": name, "value": value }));
        self.clone()
    }
    fn insert_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index).max(0) as usize
        } else {
            (index as usize).min(self.fields.len())
        };
        self.fields.insert(
            i,
            serde_json::json!({ "inline": inline, "name": name, "value": value }),
        );
        self.clone()
    }
    fn set_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        self.fields[i] = serde_json::json!({ "inline": inline, "name": name, "value": value });
        self.clone()
    }
    fn remove_field(&mut self, index: i64) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        if i < self.fields.len() {
            self.fields.remove(i);
        }
        self.clone()
    }
    fn clear_fields(&mut self) -> Self {
        self.fields.clear();
        self.clone()
    }
    fn set_footer(&mut self, text: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        if let Some(t) = text {
            m.insert("text".to_string(), serde_json::Value::String(t));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.footer = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn set_image(&mut self, url: String) -> Self {
        self.image = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_thumbnail(&mut self, url: String) -> Self {
        self.thumbnail = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_author(&mut self, name: String, url: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        m.insert("name".to_string(), serde_json::Value::String(name));
        if let Some(u) = url {
            m.insert("url".to_string(), serde_json::Value::String(u));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.author = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        if let Some(v) = &self.footer {
            m.insert("footer".to_string(), v.clone());
        }
        if let Some(v) = &self.image {
            m.insert("image".to_string(), v.clone());
        }
        if let Some(v) = &self.thumbnail {
            m.insert("thumbnail".to_string(), v.clone());
        }
        if let Some(v) = &self.author {
            m.insert("author".to_string(), v.clone());
        }
        if !self.fields.is_empty() {
            m.insert(
                "fields".to_string(),
                serde_json::Value::Array(self.fields.clone()),
            );
        }
        m.insert("flags".to_string(), serde_json::json!(0));
        if let Some(c) = self.color {
            m.insert("color".to_string(), serde_json::json!(c));
        }
        if let Some(t) = &self.timestamp {
            m.insert(
                "timestamp".to_string(),
                serde_json::Value::String(t.clone()),
            );
        }
        m.insert(
            "type".to_string(),
            serde_json::Value::String("rich".to_string()),
        );
        if let Some(d) = &self.description {
            if !d.is_empty() {
                m.insert(
                    "description".to_string(),
                    serde_json::Value::String(d.clone()),
                );
            }
        }
        if let Some(u) = &self.url {
            if !u.is_empty() {
                m.insert("url".to_string(), serde_json::Value::String(u.clone()));
            }
        }
        if let Some(t) = &self.title {
            if !t.is_empty() {
                m.insert("title".to_string(), serde_json::Value::String(t.clone()));
            }
        }
        serde_json::Value::Object(m)
    }
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateSelectOption {
    label: String,
    value: String,
    description: Option<String>,
    emoji: Option<serde_json::Value>,
    default: bool,
}
impl __XlateSelectOption {
    fn new(
        label: String,
        value: String,
        description: Option<String>,
        emoji: Option<serde_json::Value>,
        default: bool,
    ) -> Self {
        Self {
            label,
            value,
            description,
            emoji,
            default,
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        m.insert(
            "label".to_string(),
            serde_json::Value::String(self.label.clone()),
        );
        m.insert(
            "value".to_string(),
            serde_json::Value::String(self.value.clone()),
        );
        m.insert("default".to_string(), serde_json::json!(self.default));
        if let Some(d) = &self.description {
            m.insert(
                "description".to_string(),
                serde_json::Value::String(d.clone()),
            );
        }
        if let Some(e) = &self.emoji {
            m.insert("emoji".to_string(), e.clone());
        }
        serde_json::Value::Object(m)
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
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
}

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/hub/cog.py:12:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/hub/cog.py:13:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/hub/cog.py:14:0)

// project import `core.general` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.support.usage_stats` resolved via crate::

pub use crate::core::support::emojis::BACK;

pub use crate::core::game::hub::game_guides::guide_for_discord;
pub use crate::core::game::hub::game_guides::is_preview_game;
pub use crate::core::game::hub::game_guides::GAME_ORDER;
pub use crate::core::game::hub::game_guides::PREVIEW_LABEL;
pub use crate::core::game::hub::game_guides::PREVIEW_NOTICE;
// UNIMPLEMENTED: project import `core.game.hub.game_guides` has unresolved symbol(s): GAME_GUIDES (core/game/hub/cog.py:21:0)

// UNIMPLEMENTED: project import `core.support.auto_defer` has unresolved symbol(s): defer_if_not_done (core/game/hub/cog.py:29:0)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): as_panel_v2, edit_panel_v2, track_panel_message (core/game/hub/cog.py:30:0)

// UNIMPLEMENTED: project import `core.support.public_share` has unresolved symbol(s): PublicShareView (core/game/hub/cog.py:31:0)

// UNIMPLEMENTED: project import `core.general.user_names` has unresolved symbol(s): resolve_display_names (core/game/hub/cog.py:32:0)

pub use crate::core::leaderboard_image::BoardRow;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): fetch_avatar_bytes, render_leaderboard_png (core/game/hub/cog.py:33:0)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hub.cog"))
}

pub const HUB_COLOR: i64 = 16777215;

pub const WORLDBOX_URL: &str = "https://agobot.app/games/worldbox";

pub const GAME_COGS: &[(&str, &str)] = &[
    ("jinrou", "JinrouCog"),
    ("wordwolf", "CustomWordWolf"),
    ("uno", "Uno"),
    ("doubt", "Doubt"),
    ("ngword", "NGWord"),
    ("shiritori", "OdaiShiritori"),
    ("janken", "Janken"),
    ("wordle", "Wordle"),
    ("shinkei", "Shinkei"),
    ("babanuki", "Babanuki"),
    ("guess", "Guess"),
    ("flash", "FlashMentalArithmetic"),
    ("minesweeper", "Minesweeper"),
    ("daifugo", "Daifugo"),
    ("othello", "Othello"),
    ("poker", "Poker"),
    ("shogi", "Shogi"),
    ("chess", "Chess"),
    ("quiz", "Quiz"),
    ("bingo", "Bingo"),
    ("majority", "Majority"),
    ("onenight", "OneNight"),
    ("loveletter", "LoveLetter"),
    ("codenames", "Codenames"),
    ("twochoice", "TwoChoice"),
    ("thirtyone", "ThirtyOne"),
    ("koikoi", "Koikoi"),
    ("gomoku", "Gomoku"),
    ("connect4", "Connect4"),
    ("sudoku", "Sudoku"),
    ("game2048", "Game2048Cog"),
    ("nonogram", "Nonogram"),
    ("highlow", "HighLow"),
    ("justone", "JustOne"),
    ("ito", "Ito"),
    ("insider", "Insider"),
    ("gauge", "Gauge"),
    ("ruins", "Ruins"),
    ("hanabi", "Hanabi"),
    ("hoshi", "Hoshi"),
    ("liequiz", "LieQuiz"),
    ("cipher", "Cipher"),
    ("wirecut", "WireCut"),
    ("liardice", "LiarDice"),
    ("mendou", "Mendou"),
    ("yotsuba", "Yotsuba"),
    ("nyokki", "Nyokki"),
    ("trpg", "TrpgCog"),
];

pub fn __data_RANKED_GAMES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from(["ngword".to_string(), "shiritori".to_string()])
    })
}

pub const WORDWOLF_LISTS: &[(&str, &str)] = &[
    ("standard", "標準"),
    ("starail", "崩壊：スターレイル"),
    ("genshin", "原神"),
];

pub const GAME_GENRES: &[(&str, (&str, &str))] = &[
    ("party", ("パーティーゲーム", "")),
    ("word", ("ワード・推理", "")),
    ("solo", ("ミニゲーム", "")),
    ("board", ("ボード・カードゲーム", "")),
];

pub fn select_label(game_id: String) -> String {
    let mut name = GAME_GUIDES[game_id]["name"];
    if is_preview_game(game_id) {
        format!("{}（{}）", name, PREVIEW_LABEL)
    } else {
        name
    }
}

// UNIMPLEMENTED: function `_send_preview_notice` has unannotated parameter(s): interaction (core/game/hub/cog.py:127:0)

pub fn hub_embed() -> __XlateEmbed {
    __XlateEmbed::new(
        Some("パーティーゲーム".to_string()),
        None,
        None,
        Some(HUB_COLOR),
        None,
    )
}

pub fn detail_embed(game_id: String) -> __XlateEmbed {
    let mut guide = GAME_GUIDES[game_id];
    let mut embed = __XlateEmbed::new(
        Some(format!("{}", guide["name"])),
        Some(format!("{}", guide["summary"])),
        None,
        Some(HUB_COLOR),
        None,
    );
    if is_preview_game(game_id) {
        embed.add_field(
            format!("⚠ {}", PREVIEW_LABEL),
            format!("{}", PREVIEW_NOTICE),
            false,
        );
    }
    embed.add_field(
        "人数の目安".to_string(),
        format!("{}", guide["players"]),
        true,
    );
    embed.add_field(
        "所要時間".to_string(),
        format!("{}", guide["duration"]),
        true,
    );
    embed
}

pub fn rules_embed(game_id: String) -> __XlateEmbed {
    let mut guide = GAME_GUIDES[game_id];
    let mut embed = __XlateEmbed::new(Some(format!("{} のルール", guide["name"])), Some(todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature")), None, Some(HUB_COLOR), None);
    embed.add_field(
        "人数の目安".to_string(),
        format!("{}", guide["players"]),
        true,
    );
    embed.add_field(
        "所要時間".to_string(),
        format!("{}", guide["duration"]),
        true,
    );
    embed.add_field(
        "個別コマンド".to_string(),
        guide["commands"]
            .into_iter()
            .map(|c| format!("`{}`", c))
            .join(" / "),
        false,
    );
    embed
}

pub const KING_BOARD_FILENAME: &str = "game_king.png";

pub const RANKING_BOARD_FILENAME: &str = "game_ranking.png";

pub const GAME_ACCENT: (i64, i64, i64) = (88, 101, 242);

pub const KING_ACCENT: (i64, i64, i64) = (217, 164, 32);

// UNIMPLEMENTED: function `monthly_board` has unannotated parameter(s): guild_id, bot (core/game/hub/cog.py:188:0)

// UNIMPLEMENTED: function `monthly_embed` has unannotated parameter(s): guild_id, bot (core/game/hub/cog.py:221:0)

// UNIMPLEMENTED: function `ranking_board` has unannotated parameter(s): guild_id, bot (core/game/hub/cog.py:227:0)

// UNIMPLEMENTED: function `ranking_embed` has unannotated parameter(s): guild_id, bot (core/game/hub/cog.py:271:0)

// UNIMPLEMENTED: class GameGenreSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:276:0)

pub const SELECT_PAGE_SIZE: i64 = 25;

// UNIMPLEMENTED: function game_select_pages: return type annotation has no Rust equivalent in v1 (core/game/hub/cog.py:305:0)

// UNIMPLEMENTED: class GameSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:311:0)

// UNIMPLEMENTED: class GamePageButton: inheritance from discord.ui.Button is not supported in v1 (core/game/hub/cog.py:347:0)

// UNIMPLEMENTED: class GameHistorySelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:378:0)

// UNIMPLEMENTED: class GameHubView: inheritance from discord.ui.View is not supported in v1 (core/game/hub/cog.py:403:0)

// UNIMPLEMENTED: class WordlistSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:489:0)

pub const NG_TIME_CHOICES: (i64, i64, i64) = (3, 5, 10);

pub const NG_MODES: ((&str, &str), &[&str]) = (
    ("word", "ワードモード（NGは言葉）"),
    &["char", "一文字モード（NGはひらがな1文字）"],
);

// UNIMPLEMENTED: class NGTimeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:506:0)

// UNIMPLEMENTED: class NGModeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:519:0)

pub const WORDLE_MODES: ((&str, &str), (&str, &str), (&str, &str)) = (
    ("shared", "みんなで（チャンネルの全員で推理）"),
    ("solo", "ひとりで（始めた人だけ）"),
    ("daily", "デイリー（今日の問題・全員同じ答え）"),
);

// UNIMPLEMENTED: class WordleModeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:535:0)

pub const JINROU_MODES: ((&str, &str), &[&str]) = (
    ("local", "ローカルモード（このサーバーだけ）"),
    &["global", "グローバルモード（他サーバーと合流）"],
);

pub fn __data_ENDABLE_GAMES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::collections::HashSet::from(["jinrou".to_string(), "uno".to_string()]))
}

// UNIMPLEMENTED: class JinrouModeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:552:0)

// UNIMPLEMENTED: class ChessModeSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:565:0)

// UNIMPLEMENTED: class BoardGameModeSelect: inheritance from ChessModeSelect is not supported in v1 (core/game/hub/cog.py:580:0)

// UNIMPLEMENTED: class ChessDifficultySelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:586:0)

// UNIMPLEMENTED: class DaifugoRuleSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:599:0)

pub const JANKEN_WAGER_CHOICES: (i64, i64, i64, i64, i64) = (0, 10, 50, 100, 500);

// UNIMPLEMENTED: class JankenWagerSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/hub/cog.py:625:0)

// UNIMPLEMENTED: class GameDetailView: inheritance from discord.ui.View is not supported in v1 (core/game/hub/cog.py:639:0)

// UNIMPLEMENTED: class GameHub: inheritance from commands.Cog is not supported in v1 (core/game/hub/cog.py:783:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/hub/cog.py:861:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut GAME_GENRE_BY_GAME =
            todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust");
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
