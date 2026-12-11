//! NGワード: 自分だけ知らない「NGワード」を言ったら脱落する、チャンネルで遊ぶ短いパーティーゲーム。
//!
//! - スラッシュコマンドは増やさず、/game の「NGワード」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 状態はチャンネルごとに ``self.games[channel_id]`` に持ち、終わったら必ず消す。
//! - 勝利数は core/game/hub/party_ranking.py 経由で Supabase の party_game_record_win に送る。
//!   関数がまだ無いときはメモリだけで数える（Bot を再起動すると消える）。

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
fn __xlate_round_f64(__v: f64, __ndigits: Option<i64>) -> f64 {
    // Python round(): ties to even on the exact binary value.
    match __ndigits {
        None => {
            let __f = __v.floor();
            let __diff = __v - __f;
            if __diff < 0.5 {
                __f
            } else if __diff > 0.5 {
                __f + 1.0
            } else if (__f % 2.0).abs() == 0.0 {
                __f
            } else {
                __f + 1.0
            }
        }
        Some(__n) => {
            let __p = 10f64.powi(__n as i32);
            __xlate_round_f64(__v * __p, None) / __p
        }
    }
}
fn __xlate_divmod_i64(__a: i64, __b: i64) -> (i64, i64) {
    if __b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let __q = __floordiv(__a, __b);
    (__q, __a - __q * __b)
}
fn __xlate_ord(__s: &str) -> i64 {
    let mut __chars = __s.chars();
    match (__chars.next(), __chars.next()) {
        (Some(__c), None) => __c as i64,
        _ => __xlate_raise(
            "TypeError",
            format!(
                "ord() expected a character, but string of length {} found",
                __s.chars().count()
            ),
        ),
    }
}
fn __xlate_chr(__n: i64) -> String {
    match if (0..0x110000).contains(&__n) {
        char::from_u32(__n as u32)
    } else {
        None
    } {
        Some(__c) => __c.to_string(),
        None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
    }
}

// import asyncio (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/support/ngword/cog.py:12:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/support/ngword/cog.py:14:0)

pub use crate::core::support::messages::recruit_join_prompt;

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/support/ngword/cog.py:16:0)

// project import `core.game.hub` resolved via crate::

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 60;

pub const GAME_SECONDS: i64 = 180;

pub const MIN_PLAYERS: i64 = 3;

pub const MAX_PLAYERS: i64 = 8;

pub const NG_WORDS: &[&str] = &[
    "うん",
    "ええ",
    "なるほど",
    "たしかに",
    "すごい",
    "やばい",
    "えっ",
    "まじ",
    "ほんと",
    "いいね",
    "わかる",
    "ありがとう",
    "ごめん",
    "おはよう",
    "おつかれ",
    "わたし",
    "ぼく",
    "なんで",
    "どう",
    "それ",
    "これ",
    "あれ",
    "ちょっと",
    "めっちゃ",
    "かわいい",
    "おいしい",
    "たのしい",
    "ねむい",
    "ゲーム",
    "今日",
    "明日",
    "好き",
    "笑",
    "w",
    "草",
    "はい",
    "いや",
    "でも",
    "だから",
    "とりあえず",
];

pub const TIME_CHOICES: (i64, i64, i64) = (3, 5, 10);

pub const DEFAULT_MINUTES: i64 = 3;

pub const MODES: &[(&str, &str)] = &[("word", "ワードモード"), ("char", "一文字モード")];

pub fn normalize_kana(text: String) -> String {
    let mut out = {
        let __v = (text).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }
    .into_iter()
    .map(|c| {
        if {
            let __cmp_0 = c;
            ("ァ" <= __cmp_0) && (__cmp_0 <= "ヶ")
        } {
            __xlate_chr(__xlate_ord(&c) - 96)
        } else {
            c
        }
    })
    .join("");
    out.translate(_SMALL)
}

pub fn contains_ng_char(text: String, char: String) -> bool {
    normalize_kana(text).contains(&normalize_kana(char))
}

pub fn contains_ng(text: String, word: String) -> bool {
    {
        let __v = (text).clone();
        if !__v.is_empty() {
            __v
        } else {
            ""
        }
    }
    .lower()
    .contains(&word.to_lowercase())
}

pub struct NGGame {
    pub minutes: Option<Value>,
    pub seconds: Option<Value>,
    pub mode: Option<Value>,
    pub channel_id: i64,
    pub guild_id: i64,
    pub host_id: i64,
    pub players: Value,
    pub words: Option<Value>,
    pub out: Vec<Value>,
    pub phase: String,
}
impl NGGame {
    pub fn new(channel_id: i64, guild_id: i64, host_id: i64, minutes: i64, mode: String) -> Self {
        let mut __this = Self {
            minutes: None,
            seconds: None,
            mode: None,
            channel_id: 0i64,
            guild_id: 0i64,
            host_id: 0i64,
            players: serde_json::Value::Null,
            words: None,
            out: Vec::new(),
            phase: String::new(),
        };
        __this.minutes = Some(serde_json::json!(if TIME_CHOICES.contains(&minutes) {
            minutes
        } else {
            DEFAULT_MINUTES
        }));
        __this.seconds = __this.minutes * 60;
        __this.mode = Some(serde_json::json!(
            if MODES.iter().any(|(__k, _)| *__k == mode.as_str()) {
                mode
            } else {
                "word"
            }
        ));
        __this.channel_id = channel_id;
        __this.guild_id = guild_id;
        __this.host_id = host_id;
        __this.players = serde_json::json!({});
        __this.words = Some(serde_json::json!({}));
        __this.out = vec![];
        __this.phase = "recruit".to_string();
        __this
    }
    pub fn alive(&mut self) -> Vec<Value> {
        self.players
            .as_array()
            .into_iter()
            .flat_map(|__a| __a.iter().cloned())
            .filter(|uid| !self.out.contains(&uid))
            .map(|uid| uid)
            .collect::<Vec<_>>()
    }
    pub fn hits<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> bool {
        todo!("UNIMPLEMENTED: method `hits` has unannotated parameter `uid`")
    }
    pub fn deal<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `deal` has unannotated parameter `rng`")
    }
}

// UNIMPLEMENTED: class PlayPanel: inheritance from GamePanelView is not supported in v1 (core/support/ngword/cog.py:91:0)

// UNIMPLEMENTED: class NGWord: inheritance from commands.Cog is not supported in v1 (core/support/ngword/cog.py:118:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/support/ngword/cog.py:227:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut NG_CHARS = "あうえおきくけこさすせそちつなねひふほまみむめもやゆよらりれろわ"
            .chars()
            .map(|__c| __c.to_string())
            .collect::<Vec<_>>();
        let mut _SMALL = str.maketrans("ぁぃぅぇぉっゃゅょゎゕゖ", "あいうえおつやゆよわかけ");
        let mut PlayView = PlayPanel;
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
