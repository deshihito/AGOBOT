//! ラウンド4以降の新規ゲーム用 Components V2 パネル基盤。
//!
//! 方針（ユーザー指示 2026-11-06）:
//! - ゲーム系は基本 Components V2 で実装する。V2 メッセージに旧来 embed を混ぜない。
//! - 1メッセージのボタン数・行数は Discord 上限に余裕を持って収める
//!   （このモジュールの上限チェックで担保する: ActionRow は最大5行、各行最大5ボタン）。
//! - 格子状にボタンを並べる場合はラベル幅を均一にする前提で設計する
//!   （盤面そのものは表示側＝テキスト描画/画像に分離し、操作はボタン/セレクトで行う）。
//!
//! ``PanelLayoutView``（core/support/panel_v2.py）は /game ハブ等の既存 View を包むための
//! もので、ゲーム単体のセッションパネルはこの ``GamePanelView``（ネイティブ
//! LayoutView）を使う。秘匿情報の ephemeral ビューも同じ流儀で作る。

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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

// import logging (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/hub/game_v2.py:18:0)

pub use crate::core::game::hub::game_guides::preview_notice_line;

pub const __all__: &[&str] = &[
    "GamePanelView",
    "LobbyView",
    "preview_notice_line",
    "text_panel",
];

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hub.game_v2"))
}

pub const MAX_ROWS: i64 = 5;

pub const MAX_BUTTONS_PER_ROW: i64 = 5;

pub const PANEL_COOLDOWN_SECONDS: f64 = 1.0;

#[derive(Debug)]
pub struct InteractionCooldown {
    pub window: f64,
    pub _last: HashMap<i64, f64>,
}
impl InteractionCooldown {
    pub fn new(window: f64) -> Self {
        let mut __this = Self {
            window: 0.0f64,
            _last: std::collections::HashMap::new(),
        };
        __this.window = (window as f64);
        __this._last = HashMap::new();
        __this
    }
    pub fn check(&mut self, user_id: i64, now: Option<f64>) -> bool {
        now = if now.is_none() {
            __xlate_monotonic()
        } else {
            (now as f64)
        };
        let mut last = self._last.get(&user_id).cloned();
        if last.is_some() && now - last < self.window {
            return false;
        }
        self._last.insert(user_id, now);
        true
    }
    pub fn remaining(&mut self, user_id: i64, now: Option<f64>) -> f64 {
        now = if now.is_none() {
            __xlate_monotonic()
        } else {
            (now as f64)
        };
        let mut last = self._last.get(&user_id).cloned();
        if last.is_none() {
            return 0.0;
        }
        (0.0).max(self.window - (now - last))
    }
}

// UNIMPLEMENTED: function `count_buttons` has unannotated parameter(s): view (core/game/hub/game_v2.py:69:0)

// UNIMPLEMENTED: function `assert_within_limits` has unannotated parameter(s): view (core/game/hub/game_v2.py:78:0)

// UNIMPLEMENTED: class GamePanelView: inheritance from discord.ui.LayoutView is not supported in v1 (core/game/hub/game_v2.py:91:0)

// UNIMPLEMENTED: function `board_image_panel` has unannotated parameter(s): timeout (core/game/hub/game_v2.py:184:0)

pub fn lobby_auto_start_text(seconds: i64) -> String {
    format!(
        "ホストが「開始する」を押すか、{}秒たつと開始します。",
        seconds
    )
}

pub fn lobby_not_enough_text(min_players: i64) -> String {
    format!(
        "人数不足（{}名以上必要）のため、開始できませんでした。",
        min_players
    )
}

pub fn text_panel(title: String, body: String) -> GamePanelView {
    GamePanelView::new(title, body, (), None)
}

// UNIMPLEMENTED: function `safe_delete` has unannotated parameter(s): message (core/game/hub/game_v2.py:212:0)

// UNIMPLEMENTED: function `original_response_or_none` has unannotated parameter(s): interaction (core/game/hub/game_v2.py:229:0)

// UNIMPLEMENTED: function `refresh_panel` has unannotated parameter(s): interaction (core/game/hub/game_v2.py:245:0)

pub const LOBBY_MSG_ALREADY_JOINED: &str = "すでに参加しています。";

pub const LOBBY_MSG_NOT_JOINED: &str = "参加していません。";

pub const LOBBY_MSG_HOST_CANNOT_LEAVE: &str =
    "主催者は退出できません。募集をやめる場合は「募集をやめる」を押してください。";

pub const LOBBY_MSG_NOT_HOST: &str = "開始できるのは主催者だけです。";

pub const LOBBY_MSG_ALREADY_STARTED: &str = "すでに開始しています。";

pub const GAME_MSG_NOT_YOUR_TURN: &str = "あなたの番ではありません。";

pub const GAME_MSG_ONLY_CURRENT_PLAYER: &str = "現在の手番のプレイヤーだけが選択できます。";

pub const GAME_MSG_NOT_JOINED: &str = "このゲームに参加していません。";

pub fn game_msg_already_running(game_name: String) -> String {
    format!("このチャンネルでは既に{}が進行中です。", game_name)
}

pub fn lobby_msg_full(max_players: i64) -> String {
    format!("定員（{}人）に達しました。", max_players)
}

pub fn lobby_msg_not_enough(min_players: i64, current: i64) -> String {
    format!(
        "参加者が足りません（{}人以上必要です）。現在 {}人です。",
        min_players, current
    )
}

// UNIMPLEMENTED: class LobbyView: inheritance from GamePanelView is not supported in v1 (core/game/hub/game_v2.py:284:0)

pub const SELECT_PAGE_SIZE: i64 = 24;

pub fn _page_starts(total: i64) -> Vec<i64> {
    let mut starts = vec![0];
    while total - __xlate_index(&starts, -1 as i64) > SELECT_PAGE_SIZE {
        let mut capacity = if ((starts).len() as i64) == 1 {
            SELECT_PAGE_SIZE
        } else {
            SELECT_PAGE_SIZE - 1
        };
        starts.push(__xlate_index(&starts, -1 as i64) + capacity);
    }
    starts
}

// UNIMPLEMENTED: function `paginate_labels` has unannotated parameter(s): labels, page (core/game/hub/game_v2.py:451:0)

fn main() {}
