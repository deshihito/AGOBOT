//! 大富豪: 場のカードより強いカードを同じ枚数で出していき、早く手札をなくした人ほど上の身分になる。
//!
//! - スラッシュコマンドは増やさず、/game の「大富豪」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 3〜6 人。足りないときは Bot が入る。絵文字は使わず、カードは "S5"・"HK"・"JOKER" のような文字で表す
//!   （S=スペード H=ハート D=ダイヤ C=クラブ）。場のカードと自分の手札は、共通基盤
//!   （core/game/hub/board_image.py）のカード画像でも表示する（テキスト表示は併記）。
//! - 基本ルールだけ: 1 枚・2 枚（ペア）・3 枚・4 枚を同じ数字でそろえて出す。場と同じ枚数で、より強い数字だけ出せる。
//!   強さは 3 が最弱、2 が最強、ジョーカーはさらに強い（ジョーカーは 1 枚出しだけ）。
//!   ほかの全員がパスしたら場を流し、最後に出した人から（上がっていれば次の人から）。
//! - 4 枚出しで革命（数字の強さが逆になる。ジョーカーはいつでも最強）。もう一度 4 枚出しで戻る。
//! - 出すカードは「手札から出す」で本人にだけ見えるメニューから選ぶ。
//! - 手番は 30 秒。時間切れはパス（場が空で自分が親のときは一番弱いカードを出す）。
//! - 結果は 大富豪・富豪・平民・貧民・大貧民。大富豪の勝利を core/game/hub/party_ranking.py に記録する（人間 2 人以上のときだけ）。

use serde_json::Value;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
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

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/daifugo/cog.py:21:0)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_card_hand (core/game/daifugo/cog.py:23:0)

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/game/daifugo/cog.py:24:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/daifugo/cog.py:25:0)

// project import `core.game.hub` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.daifugo.cog"))
}

pub const GAME_ID: &str = "daifugo";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const TURN_SECONDS: i64 = 30;

pub const BOT_SECONDS: i64 = 1;

pub const MIN_PLAYERS: i64 = 3;

pub const MAX_PLAYERS: i64 = 6;

pub fn __data_BOT_IDS() -> &'static (i64, i64) {
    static DATA: std::sync::OnceLock<(i64, i64)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| (-1, -2))
}

pub const JOKER: &str = "JOKER";

pub const PASS: &str = "パス";

pub const SUITS: &str = "SHDC";

pub const ORDER: (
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
    "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A", "2",
);

// UNIMPLEMENTED: function make_deck: return type annotation has no Rust equivalent in v1 (core/game/daifugo/cog.py:46:0)

pub fn rank(card: String) -> String {
    if card.as_str() == JOKER {
        JOKER
    } else {
        __xlate_slice_str(&card, Some(1 as i64), None, None)
    }
}

pub fn strength(r: String, revolution: bool) -> i64 {
    if r.as_str() == JOKER {
        return 100;
    }
    let mut i = ORDER.index(r);
    if revolution {
        ((ORDER).len() as i64) - 1 - i
    } else {
        i
    }
}

// UNIMPLEMENTED: function `sort_hand` has unannotated parameter(s): hand (core/game/daifugo/cog.py:62:0)

pub const SUIT_MARKS: &[(&str, &str)] = &[
    ("S", "スペード"),
    ("H", "ハート"),
    ("D", "ダイヤ"),
    ("C", "クラブ"),
];

pub fn card_label(card: String) -> String {
    if card.as_str() == JOKER {
        return "ジョーカー".to_string();
    }
    format!(
        "{}{}",
        SUIT_MARKS
            .iter()
            .find(|(__k, _)| *__k == __xlate_str_index(&card, 0 as i64).as_str())
            .map(|(_, __v)| *__v)
            .unwrap_or(__xlate_str_index(&card, 0 as i64)),
        __xlate_slice_str(&card, Some(1 as i64), None, None)
    )
}

// UNIMPLEMENTED: function `label` has unannotated parameter(s): play (core/game/daifugo/cog.py:80:0)

// UNIMPLEMENTED: function `legal_plays` has unannotated parameter(s): hand, table (core/game/daifugo/cog.py:84:0)

// UNIMPLEMENTED: function titles: return type annotation has no Rust equivalent in v1 (core/game/daifugo/cog.py:104:0)

pub struct DaifugoGame {
    pub players: Value,
    pub hands: Option<Value>,
    pub finished: Vec<Value>,
    pub phase: String,
    pub turn: Option<Value>,
    pub table: Option<Value>,
    pub last_player: Option<Value>,
    pub passed: Option<Value>,
    pub revolution: bool,
    pub acted: bool,
    pub cleared: bool,
    pub eight_cut: bool,
    pub rule_eight_cut: bool,
    pub rule_spade3: bool,
    pub human_pass_streak: Value,
    pub auto_ended: bool,
}
impl DaifugoGame {
    pub fn new(channel_id: Value, guild_id: Value, host_id: Value) -> Self {
        let mut __this = Self {
            players: serde_json::Value::Null,
            hands: None,
            finished: Vec::new(),
            phase: String::new(),
            turn: None,
            table: None,
            last_player: None,
            passed: None,
            revolution: false,
            acted: false,
            cleared: false,
            eight_cut: false,
            rule_eight_cut: false,
            rule_spade3: false,
            human_pass_streak: serde_json::Value::Null,
            auto_ended: false,
        };
        // UNIMPLEMENTED: assignment target is unsupported (core/game/daifugo/cog.py:117:8)
        __this.players = serde_json::json!({});
        __this.hands = Some(serde_json::json!({}));
        __this.finished = vec![];
        __this.phase = "recruit".to_string();
        __this.turn = None;
        __this.table = None;
        __this.last_player = None;
        __this.passed = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.revolution = false;
        __this.acted = false;
        __this.cleared = false;
        __this.eight_cut = false;
        __this.rule_eight_cut = true;
        __this.rule_spade3 = false;
        __this.human_pass_streak = serde_json::json!({});
        __this.auto_ended = false;
        __this
    }
    pub fn is_bot<__T0>(&mut self, __arg0: __T0) -> bool {
        todo!("UNIMPLEMENTED: method `is_bot` has unannotated parameter `uid`")
    }
    pub fn name<__T0>(&mut self, __arg0: __T0) -> String {
        todo!("UNIMPLEMENTED: method `name` has unannotated parameter `uid`")
    }
    pub fn active(&mut self) {
        todo!("UNIMPLEMENTED: method `active` return type annotation has no Rust equivalent")
    }
    pub fn next_active<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `next_active` has unannotated parameter `uid`")
    }
    pub fn start<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `start` has unannotated parameter `rng`")
    }
    pub fn legal<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `legal` has unannotated parameter `uid`")
    }
    pub fn can_play<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> bool {
        todo!("UNIMPLEMENTED: method `can_play` has unannotated parameter `uid`")
    }
    pub fn play<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> String {
        todo!("UNIMPLEMENTED: method `play` has unannotated parameter `uid`")
    }
    pub fn pass_turn<__T0>(&mut self, __arg0: __T0) -> bool {
        todo!("UNIMPLEMENTED: method `pass_turn` has unannotated parameter `uid`")
    }
    pub const AUTO_END_HUMAN_PASSES: i64 = 2;
    pub fn _maybe_auto_end(&mut self) {
        if self.phase.as_str() != "playing" || self.auto_ended {
            return;
        }
        let mut active = self.active();
        let mut humans = active
            .into_iter()
            .filter(|u| !(self.is_bot(u)))
            .map(|u| u)
            .collect::<Vec<_>>();
        if !(humans) {
            return;
        }
        if !(humans.into_iter().all(|u| {
            __get_or(&self.human_pass_streak, *u, serde_json::json!(0))
                >= DaifugoGame::AUTO_END_HUMAN_PASSES
        })) {
            return;
        }
        let mut order = self
            .players
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .collect::<Vec<_>>();
        let mut rest = {
            let mut __v = active.clone();
            let __kf = |u| (((self.hands.get(u, vec![])).len() as i64), order.index(u));
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if false {
                __v.reverse();
            }
            __v
        };
        self.finished.extend(rest);
        self.auto_ended = true;
        self.phase = "done".to_string();
        self.turn = None;
    }
    pub fn _advance<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_advance` has unannotated parameter `uid`")
    }
    pub fn results(&mut self) {
        todo!("UNIMPLEMENTED: method `results` return type annotation has no Rust equivalent")
    }
}

pub fn table_text(g: DaifugoGame) -> String {
    let mut table = if (g.table).is_some() {
        label(g.table)
    } else {
        "（なし）"
    };
    format!(
        "{}{}",
        format!("場: {}", table),
        if g.revolution {
            "　【革命中】"
        } else {
            ""
        }
    )
}

// UNIMPLEMENTED: return type of `card_spec_of` cannot be determined uniquely from its return statements (core/game/daifugo/cog.py:280:0)

// UNIMPLEMENTED: function `cards_specs` has unannotated parameter(s): cards (core/game/daifugo/cog.py:285:0)

// UNIMPLEMENTED: return type of `table_image` cannot be determined uniquely from its return statements (core/game/daifugo/cog.py:289:0)

// UNIMPLEMENTED: function `hand_file` has unannotated parameter(s): cards, filename (core/game/daifugo/cog.py:298:0)

// UNIMPLEMENTED: class PlaySelect: inheritance from discord.ui.Select is not supported in v1 (core/game/daifugo/cog.py:306:0)

// UNIMPLEMENTED: class PlayView: inheritance from discord.ui.View is not supported in v1 (core/game/daifugo/cog.py:316:0)

// UNIMPLEMENTED: class TurnPanel: inheritance from GamePanelView is not supported in v1 (core/game/daifugo/cog.py:323:0)

// UNIMPLEMENTED: class Daifugo: inheritance from commands.Cog is not supported in v1 (core/game/daifugo/cog.py:354:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/daifugo/cog.py:636:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
        let mut TurnView = TurnPanel;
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
