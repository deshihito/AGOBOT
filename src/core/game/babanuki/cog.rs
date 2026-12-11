//! ババ抜き: 同じ数字のペアを捨てていき、最後にジョーカーを持っていた人が負け。
//!
//! - スラッシュコマンドは増やさず、/game の「ババ抜き」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 2〜6 人。1 人だけなら Bot が相手をする。絵文字は使わず、カードは "S5"・"HK"・"JOKER" のような文字で表す
//!   （S=スペード H=ハート D=ダイヤ C=クラブ）。
//! - 配ったらペアを自動で捨てる。手番の人は、次の人（手札が残っている人）の手札から位置のボタンで 1 枚引く。
//!   引く前に相手の手札は混ぜるので、ボタンは位置だけで中身は分からない。そろったら自動で捨てる。
//! - 自分の手札は「手札を見る」で本人にだけ表示する。手札と、引く相手の手札
//!   （裏面の並びだけ）は共通基盤（core/game/hub/board_image.py）のカード画像でも表示する。
//! - 手番は 30 秒。時間切れは core/autoplay.take_idle_turn で代わりに引く（代打ちがオフでもゲームが止まらないよう
//!   ランダムに引く）。
//! - 最初に手札がなくなった人の勝ち。勝利数は core/game/hub/party_ranking.py に記録する（人間 2 人以上のときだけ）。

use serde_json::Value;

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

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/babanuki/cog.py:20:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_card_hand (core/game/babanuki/cog.py:22:0)

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/game/babanuki/cog.py:23:0)

pub use crate::core::support::emojis::strip_leading_clock;

pub use crate::core::support::messages::recruit_join_prompt;

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/babanuki/cog.py:26:0)

// project import `core.game.hub` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.babanuki.cog"))
}

pub const GAME_ID: &str = "babanuki";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const TURN_SECONDS: i64 = 30;

pub const BOT_SECONDS: i64 = 1;

pub const MIN_PLAYERS: i64 = 2;

pub const MAX_PLAYERS: i64 = 6;

pub const BOT_ID: i64 = 0;

pub const JOKER: &str = "JOKER";

pub const SUITS: &str = "SHDC";

pub const RANKS: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
);

// UNIMPLEMENTED: function make_deck: return type annotation has no Rust equivalent in v1 (core/game/babanuki/cog.py:46:0)

pub fn rank(card: String) -> String {
    if card.as_str() == JOKER {
        JOKER
    } else {
        __xlate_slice_str(&card, Some(1 as i64), None, None)
    }
}

// UNIMPLEMENTED: return type of `card_spec_of` cannot be determined uniquely from its return statements (core/game/babanuki/cog.py:55:0)

// UNIMPLEMENTED: function `hand_file` has unannotated parameter(s): cards, filename (core/game/babanuki/cog.py:60:0)

// UNIMPLEMENTED: function `backs_file` has unannotated parameter(s): filename (core/game/babanuki/cog.py:65:0)

// UNIMPLEMENTED: function `discard_pairs` has unannotated parameter(s): hand (core/game/babanuki/cog.py:72:0)

// UNIMPLEMENTED: function `deal` has unannotated parameter(s): player_ids, rng (core/game/babanuki/cog.py:91:0)

pub struct BabanukiGame {
    pub players: Value,
    pub hands: Option<Value>,
    pub finished: Vec<Value>,
    pub loser: Option<Value>,
    pub phase: String,
    pub turn_index: Option<Value>,
    pub drawn: Option<Value>,
    pub last_notice: Option<Value>,
}
impl BabanukiGame {
    pub fn new(channel_id: Value, guild_id: Value, host_id: Value) -> Self {
        let mut __this = Self {
            players: serde_json::Value::Null,
            hands: None,
            finished: Vec::new(),
            loser: None,
            phase: String::new(),
            turn_index: None,
            drawn: None,
            last_notice: None,
        };
        // UNIMPLEMENTED: assignment target is unsupported (core/game/babanuki/cog.py:102:8)
        __this.players = serde_json::json!({});
        __this.hands = Some(serde_json::json!({}));
        __this.finished = vec![];
        __this.loser = None;
        __this.phase = "recruit".to_string();
        __this.turn_index = Some(serde_json::json!(0));
        __this.drawn = None;
        __this.last_notice = None;
        __this
    }
    pub fn name<__T0>(&mut self, __arg0: __T0) -> String {
        todo!("UNIMPLEMENTED: method `name` has unannotated parameter `uid`")
    }
    pub fn active(&mut self) {
        todo!("UNIMPLEMENTED: method `active` return type annotation has no Rust equivalent")
    }
    // UNIMPLEMENTED: return type of `current` cannot be determined uniquely from its return statements (core/game/babanuki/cog.py:120:4)
    pub fn target_of<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `target_of` has unannotated parameter `uid`")
    }
    pub fn start<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `start` has unannotated parameter `rng`")
    }
    pub fn draw<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `draw` has unannotated parameter `uid`")
    }
    pub fn _check_done(&mut self) {
        for uid in self
            .players
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
        {
            if !(self.hands.get(uid)) && !self.finished.contains(&uid) {
                self.finished.push(uid);
            }
        }
        if ((self.active()).len() as i64) <= 1 {
            self.loser = Some(serde_json::json!(if self.active() {
                self.active()[0 as usize]
            } else {
                ()
            }));
            self.phase = "done".to_string();
        }
    }
}

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (core/game/babanuki/cog.py:169:0)

// UNIMPLEMENTED: class PickButton: inheritance from discord.ui.Button is not supported in v1 (core/game/babanuki/cog.py:191:0)

// UNIMPLEMENTED: class HandButton: inheritance from discord.ui.Button is not supported in v1 (core/game/babanuki/cog.py:200:0)

// UNIMPLEMENTED: class TurnView: inheritance from GamePanelView is not supported in v1 (core/game/babanuki/cog.py:209:0)

// UNIMPLEMENTED: class Babanuki: inheritance from commands.Cog is not supported in v1 (core/game/babanuki/cog.py:237:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/babanuki/cog.py:469:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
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
