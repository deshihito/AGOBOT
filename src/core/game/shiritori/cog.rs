//! お題しりとり: お題に合う言葉だけでしりとりをつなぐ、チャンネルで遊ぶ短いパーティーゲーム。
//!
//! - スラッシュコマンドは増やさず、/game の「お題しりとり」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 状態はチャンネルごとに ``self.games[channel_id]`` に持ち、終わったら必ず消す。
//! - 勝利数は core/game/hub/party_ranking.py 経由で Supabase の party_game_record_win に送る
//!   （関数が無いときはメモリだけで数える）。
//!
//! 判定のしくみ（純粋関数は Discord に依存しないので単体テストできる）:
//! - 答えはひらがな・カタカナだけ（漢字は読みが決められないため受け付けない）。
//! - ``normalize``: カタカナ→ひらがな、小書き文字→大きい文字（ゃ→や、っ→つ）、
//!   長音「ー」→直前の文字の母音（「らーめん」→「らあめん」）。
//! - しりとりのつながりは濁点・半濁点をゆるく見る（「か」「が」は同じ扱い）。
//!   末尾の「ー」は母音にしてから比べる（「すきー」の次は「い」から）。
//! - 脱落: 「ん」で終わる／同じ言葉をもう一度言う／制限時間切れ／お題に合わないと投票で判定される。
//! - お題の判定: 答えのあと、ほかの生存者が「OK」「NG」ボタンで投票（10秒）。
//!   NG が OK より多いときだけ脱落。同数・無投票はセーフ。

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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

// import logging (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `unicodedata` has no Rust mapping (core/game/shiritori/cog.py:22:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/game/shiritori/cog.py:24:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): GamePanelView, LobbyView, safe_delete (core/game/shiritori/cog.py:26:0)

pub use crate::core::support::messages::recruit_join_prompt;

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/game/shiritori/cog.py:28:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::support::emojis::CROCK;
pub use crate::core::support::emojis::FAILED;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.shiritori.cog"))
}

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 60;

pub const TURN_SECONDS: i64 = 20;

pub const VOTE_SECONDS: i64 = 10;

pub const MIN_PLAYERS: i64 = 3;

pub const MAX_PLAYERS: i64 = 8;

pub const TOPICS: &[(&str, &[&str])] = &[
    ("食べ物", &["りんご", "すし"]),
    ("動物", &["ねこ", "いぬ"]),
    ("国・都市", &["いたりあ", "ぱり"]),
    ("スポーツ", &["さっかー", "てにす"]),
    ("乗り物", &["くるま", "でんしゃ"]),
    ("職業", &["いしゃ", "けいさつ"]),
    ("植物", &["さくら", "ひまわり"]),
    ("学校にあるもの", &["ちょーく", "つくえ"]),
    ("家にあるもの", &["てれび", "れいぞうこ"]),
    ("色", &["あか", "みどり"]),
];

pub fn to_hiragana(text: String) -> String {
    text.chars()
        .map(|__c| __c.to_string())
        .map(|c| {
            if {
                let __cmp_0 = c;
                ("ァ" <= __cmp_0.as_str()) && (__cmp_0.as_str() <= "ヶ")
            } {
                __xlate_chr(__xlate_ord(&c) - 96)
            } else {
                c
            }
        })
        .join("")
}

pub fn is_kana_word(text: String) -> bool {
    let mut t = to_hiragana(
        {
            let __v = (text).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }
        .strip(),
    );
    ((t).chars().count() as i64) >= 2 && t.chars().map(|__c| __c.to_string()).all(|c| { let __cmp_1 = *c; ("ぁ" <= __cmp_1.as_str()) && (__cmp_1.as_str() <= "ゖ") } || *c.as_str() == "ー")
}

pub fn normalize(text: String) -> String {
    let mut out = vec![];
    for c in to_hiragana(
        {
            let __v = (text).clone();
            if !__v.is_empty() {
                __v
            } else {
                ""
            }
        }
        .strip(),
    )
    .translate(SMALL)
    {
        if c == "ー" {
            if {
                let __v = (out).clone();
                if !__v.is_empty() {
                    VOWELS.contains(&__xlate_index(&out, -1 as i64))
                } else {
                    __v
                }
            } {
                out.push(VOWELS[__xlate_index(&out, -1 as i64)]);
            } else if !(out).is_empty() {
                out.push(__xlate_index(&out, -1 as i64));
            }
            continue;
        }
        out.push(c);
    }
    out.join("")
}

pub fn loose(c: String) -> String {
    unicodedata.normalize(
        "NFC",
        unicodedata
            .normalize("NFD", c)
            .into_iter()
            .filter(|ch| !("゙", "゚").contains(&ch))
            .map(|ch| ch)
            .join(""),
    )
}

pub fn first_kana(word: String) -> String {
    loose(__xlate_slice_str(
        &normalize(word),
        None,
        Some(1 as i64),
        None,
    ))
}

pub fn last_kana(word: String) -> String {
    loose(__xlate_slice_str(
        &normalize(word),
        Some(-1 as i64),
        None,
        None,
    ))
}

// UNIMPLEMENTED: function `check_answer` has unannotated parameter(s): prev, used (core/game/shiritori/cog.py:102:0)

pub struct ShiritoriGame {
    pub channel_id: i64,
    pub guild_id: i64,
    pub host_id: i64,
    pub players: Value,
    pub out: Vec<Value>,
    pub phase: String,
    pub topic: Option<Value>,
    pub last_word: Option<Value>,
    pub used: Option<Value>,
    pub history: Vec<Value>,
    pub turn_index: Option<Value>,
    pub current: Option<Value>,
    pub answer: Option<Value>,
    pub last_notice: Option<Value>,
}
impl ShiritoriGame {
    pub fn new(channel_id: i64, guild_id: i64, host_id: i64) -> Self {
        let mut __this = Self {
            channel_id: 0i64,
            guild_id: 0i64,
            host_id: 0i64,
            players: serde_json::Value::Null,
            out: Vec::new(),
            phase: String::new(),
            topic: None,
            last_word: None,
            used: None,
            history: Vec::new(),
            turn_index: None,
            current: None,
            answer: None,
            last_notice: None,
        };
        __this.channel_id = channel_id;
        __this.guild_id = guild_id;
        __this.host_id = host_id;
        __this.players = serde_json::json!({});
        __this.out = vec![];
        __this.phase = "recruit".to_string();
        __this.topic = None;
        __this.last_word = None;
        __this.used = Some(serde_json::json!(std::collections::HashSet::new()));
        __this.history = vec![];
        __this.turn_index = Some(serde_json::json!(0));
        __this.current = None;
        __this.answer = None;
        __this.last_notice = None;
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
    // UNIMPLEMENTED: return type of `next_player` cannot be determined uniquely from its return statements (core/game/shiritori/cog.py:140:4)
    pub fn eliminate<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `eliminate` has unannotated parameter `uid`")
    }
    pub fn accept<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `accept` has unannotated parameter `uid`")
    }
}

pub fn topic_verdict(ok_votes: i64, ng_votes: i64) -> bool {
    ng_votes <= ok_votes
}

// UNIMPLEMENTED: class JoinView: inheritance from LobbyView is not supported in v1 (core/game/shiritori/cog.py:171:0)

// UNIMPLEMENTED: class VoteView: inheritance from GamePanelView is not supported in v1 (core/game/shiritori/cog.py:191:0)

// UNIMPLEMENTED: class OdaiShiritori: inheritance from commands.Cog is not supported in v1 (core/game/shiritori/cog.py:225:0)

// UNIMPLEMENTED: function `setup` has unannotated parameter(s): bot (core/game/shiritori/cog.py:445:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut SMALL = str.maketrans("ぁぃぅぇぉっゃゅょゎゕゖ", "あいうえおつやゆよわかけ");
        let mut VOWELS = serde_json::json!({});
        for (_vowel, _row) in (
            ("あ", "あかさたなはまやらわがざだばぱ"),
            ("い", "いきしちにひみりぎじぢびぴ"),
            ("う", "うくすつぬふむゆるぐずづぶぷゔ"),
            ("え", "えけせてねへめれげぜでべぺ"),
            ("お", "おこそとのほもよろをごぞどぼぽ"),
        )
            .into_iter()
        {
            for _c in _row {
                VOWELS[_c] = serde_json::json!(_vowel);
            }
        }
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
