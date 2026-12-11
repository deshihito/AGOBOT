//! 人狼の AI補完: 空き席を AI プレイヤーが埋める仕組み（MVP）。
//!
//! 設計の正は docs ではなく仕様書（ai-jinrou-min-spec.md）だが、要点はここにも残す:
//!
//! - 新規ゲームではなく、既存人狼の募集オプション。AI補完 ON の試合は
//!   7人固定（人間最低2人）で、不足分を仮想プレイヤー（AI席）が埋める。
//! - AI席は実在ユーザーの ID を使わない内部 ID を持つ。DM・メンション・
//!   発言制限などの Discord 権限制御の対象にはならず、私的情報（役職・
//!   占い結果など）は ``game.ai_private`` に直接書く。誰が AI かは表示名と
//!   メンション（🤖付き）で常時分かるようにする（実在ユーザーに化けない）。
//! - 生成は DeepAI Code ルート（free-only はルート側が担保）。AI ごとに
//!   個別コールして並列実行し、文脈は「公開情報＋その AI の私的情報だけ」
//!   に隔離する。一括生成（1コールで全 AI 分を書く）は情報漏洩のため禁止。
//! - LLM が失敗・タイムアウト・不正な JSON を返しても、定型フォールバック
//!   （§6.4）でその場面を済ませ、試合は止めない。
//! - 既存の d1 代打ち（core/game/hub/autoplay.py）とは別物で、混ぜない。
//!   代打ち側は AI席をスキップする（autoplay.py 側の対応参照）。

fn __pypow_i64(__a: i64, __b: u32) -> i64 {
    match __a.checked_pow(__b) {
        Some(__v) => __v,
        None => __xlate_raise("OverflowError", "integer power overflows i64".to_string()),
    }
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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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
fn __xlate_repr_str(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_repr_vec_str(__xs: &[String]) -> String {
    let __parts: Vec<String> = __xs.iter().map(|__s| __xlate_repr_str(__s)).collect();
    format!("[{}]", __parts.join(", "))
}
fn __xlate_repr_vec_bool(__xs: &[bool]) -> String {
    let __parts: Vec<&str> = __xs
        .iter()
        .map(|__b| if *__b { "True" } else { "False" })
        .collect();
    format!("[{}]", __parts.join(", "))
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import random (mapped)

// import re (mapped)

// import collections (mapped)

// project import `core.game.jinrou` resolved via crate::

pub use crate::core::game::jinrou::common::uranai_color;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.jinrou")))
}

pub const TARGET_PLAYERS: i64 = 7;

pub const MIN_HUMANS: i64 = 2;

pub const ROLE_PRESET: &[&str] = &[
    "人狼",
    "人狼",
    "占い師",
    "霊媒師",
    "騎士",
    "一般通過あごむに",
    "一般通過あごむに",
];

pub const SPEECH_MAX_CHARS: i64 = 120;

pub const MEMO_MAX_CHARS: i64 = 80;

pub const GLOBAL_CALL_LIMIT: i64 = 8;

pub const _PREFERRED_MODEL_HINT: &str = "claude-haiku";

pub fn __data_AI_ID_BASE() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| -(__pypow_i64(10 as i64, 18 as u32)))
}

pub const NIGHT_ROLES: (&str, &str, &str) = ("人狼", "占い師", "騎士");

pub const PERSONAS: &[&[(&str, &str)]] = &[
    &[
        ("name", "ルル"),
        ("style", "論理派"),
        ("tone", "冷静で簡潔。根拠を挙げて話す"),
    ],
    &[
        ("name", "ゴン"),
        ("style", "大胆"),
        ("tone", "強気で短文。早めに疑いを口にする"),
    ],
    &[
        ("name", "ミミ"),
        ("style", "感情派"),
        ("tone", "やわらかく、相手の反応をよく見る"),
    ],
    &[
        ("name", "タロ"),
        ("style", "慎重"),
        ("tone", "断定を避け、様子を見ながら話す"),
    ],
    &[
        ("name", "ハナ"),
        ("style", "論理派"),
        ("tone", "投票の流れを重視して整理する"),
    ],
    &[
        ("name", "ジロ"),
        ("style", "便乗しがち"),
        ("tone", "場の空気に乗りやすく、同意が多い"),
    ],
    &[
        ("name", "キキ"),
        ("style", "感情派"),
        ("tone", "明るく率直。思ったことをすぐ言う"),
    ],
    &[
        ("name", "ポポ"),
        ("style", "慎重"),
        ("tone", "おっとり。確認しながら進める"),
    ],
    &[
        ("name", "サブ"),
        ("style", "大胆"),
        ("tone", "自信家。リードを取りたがる"),
    ],
];

pub const _STRENGTH_PATTERN: &[&str] = &["強", "中", "弱", "中", "弱", "強", "中"];

pub struct VirtualPlayer {
    pub id: i64,
    pub display_name: String,
    pub name: String,
    pub bot: bool,
}
impl VirtualPlayer {
    pub fn new(player_id: i64, display_name: String) -> Self {
        Self {
            id: player_id,
            display_name,
            name: display_name,
            bot: false,
        }
    }
    pub fn mention(&self) -> String {
        format!("🤖{}", self.display_name)
    }
    pub fn __repr__(&self) -> String {
        format!(
            "<VirtualPlayer id={} name={}>",
            self.id,
            __xlate_repr_str(&self.display_name)
        )
    }
}

// UNIMPLEMENTED: function `is_ai` has unannotated parameter(s): game, player_id (core/game/jinrou/ai_fill.py:93:0)

// UNIMPLEMENTED: function `ai_seat_ids` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:97:0)

// UNIMPLEMENTED: function `has_ai_seats` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:101:0)

// UNIMPLEMENTED: function `player_name` has unannotated parameter(s): game, player_id (core/game/jinrou/ai_fill.py:105:0)

// UNIMPLEMENTED: function `_alive` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:112:0)

// UNIMPLEMENTED: function `_name_map` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:116:0)

// UNIMPLEMENTED: function `fill_seats` has unannotated parameter(s): game, rng (core/game/jinrou/ai_fill.py:128:0)

// UNIMPLEMENTED: function `assign_preset_roles` has unannotated parameter(s): game, rng (core/game/jinrou/ai_fill.py:162:0)

// UNIMPLEMENTED: function `build_context` has unannotated parameter(s): game, player_id (core/game/jinrou/ai_fill.py:176:0)

pub const _SCENE_INSTRUCTIONS: &[(&str, &str)] = &[("discussion", "昼の議論です。発言を1つ返してください。speech は120字以内、誰を怪しんでいるか・どう動くつもりかを含めてください。役職を名乗る（CO）場合は claim にその内容を書いてください。"), ("vote", "投票フェーズです。追放したい相手を target_name で1人選んでください（自分以外）。"), ("night", "夜フェーズです。自分の役職の夜行動の対象を target_name で1人選んでください（自分以外）。")];

// UNIMPLEMENTED: function `build_messages` has unannotated parameter(s): game, player_id (core/game/jinrou/ai_fill.py:235:0)

pub fn __global__semaphore() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__semaphore_loop() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

// UNIMPLEMENTED: function _global_semaphore: return type annotation has no Rust equivalent in v1 (core/game/jinrou/ai_fill.py:260:0)

pub async fn _pick_model() -> Option<String> {
    // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/game/jinrou/ai_fill.py:270:4)
    let mut ids = models
        .into_iter()
        .filter(|m| m.get("id"))
        .map(|m| format!("{}", m.get("id") || !("").is_empty()))
        .collect::<Vec<_>>();
    for model_id in ids {
        if model_id.contains(_PREFERRED_MODEL_HINT) {
            return Some(model_id);
        }
    }
    Some(if !(ids).is_empty() {
        __xlate_index(&ids, 0 as i64)
    } else {
        ()
    })
}

// UNIMPLEMENTED: function `_chat` has unannotated parameter(s): messages (core/game/jinrou/ai_fill.py:284:0)

// UNIMPLEMENTED: function `parse_response` has unannotated parameter(s): legal_names (core/game/jinrou/ai_fill.py:298:0)

// UNIMPLEMENTED: function `call_ai` has unannotated parameter(s): game, player_id (core/game/jinrou/ai_fill.py:336:0)

// UNIMPLEMENTED: function `suspicion_counts` has unannotated parameter(s): game, exclude_id (core/game/jinrou/ai_fill.py:347:0)

// UNIMPLEMENTED: function `_claimed_seer_ids` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:359:0)

// UNIMPLEMENTED: function `fallback_target` has unannotated parameter(s): game, player_id (core/game/jinrou/ai_fill.py:370:0)

pub const _SPEECH_TEMPLATES: &[&str] = &[
    "{suspect}さんの動きが少し気になっています。投票の流れを見ても引っかかりました。",
    "私は{suspect}さんが怪しいと思っています。昨日の発言と票の入り方が合っていません。",
    "{suspect}さん、もう少し自分の考えを聞かせてください。今のままだと疑います。",
    "決めきれていませんが、現時点では{suspect}さんが一番怪しく見えます。",
];

// UNIMPLEMENTED: function `fallback_speech` has unannotated parameter(s): game, player_id, rng (core/game/jinrou/ai_fill.py:409:0)

// UNIMPLEMENTED: function `_record_fallback` has unannotated parameter(s): game, player_id (core/game/jinrou/ai_fill.py:417:0)

// UNIMPLEMENTED: function `_save_memo` has unannotated parameter(s): game, player_id, memo (core/game/jinrou/ai_fill.py:425:0)

// UNIMPLEMENTED: function `_set_seer_action` has unannotated parameter(s): game, seer_id, target_id (core/game/jinrou/ai_fill.py:436:0)

// UNIMPLEMENTED: function `_set_knight_action` has unannotated parameter(s): game, knight_id, target_id (core/game/jinrou/ai_fill.py:448:0)

// UNIMPLEMENTED: function `apply_night_fallbacks` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:456:0)

// UNIMPLEMENTED: function `ai_night_actions` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:487:0)

// UNIMPLEMENTED: function `ai_discussion_round` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:533:0)

// UNIMPLEMENTED: function `apply_vote_fallbacks` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:574:0)

// UNIMPLEMENTED: function `ai_votes` has unannotated parameter(s): game (core/game/jinrou/ai_fill.py:585:0)

fn main() {}
