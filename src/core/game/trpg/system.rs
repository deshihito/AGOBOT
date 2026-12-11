//! AI TRPG のコアシステム（d100 技能％型、Discord 非依存の純ロジック）。
//!
//! 作法は d100 汎用 TRPG の範囲（技能値以下で成功）に留め、特定システムの
//! 固有名・固有データは使わない。能力値・技能・成功度はすべて AGO 独自の
//! 設計値。ダイスと成功度はコードが確定し、GM（LLM）は覆せない。

use std::collections::HashMap;

fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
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

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const ABILITIES: (&str, &str, &str, &str, &str, &str) =
    ("筋力", "敏捷", "体力", "知力", "精神", "魅力");

pub fn __data_CORE_SKILLS() -> &'static HashMap<String, (String, i64)> {
    static DATA: std::sync::OnceLock<HashMap<String, (String, i64)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("観察".to_string(), ("知覚".to_string(), 25)),
            ("聞き耳".to_string(), ("知覚".to_string(), 20)),
            ("追跡".to_string(), ("知覚".to_string(), 10)),
            ("第六感".to_string(), ("知覚".to_string(), 10)),
            ("説得".to_string(), ("対人".to_string(), 10)),
            ("交渉".to_string(), ("対人".to_string(), 5)),
            ("威圧".to_string(), ("対人".to_string(), 15)),
            ("嘘を見抜く".to_string(), ("対人".to_string(), 5)),
            ("変装".to_string(), ("対人".to_string(), 5)),
            ("医学".to_string(), ("知識・技術".to_string(), 5)),
            ("応急手当".to_string(), ("知識・技術".to_string(), 30)),
            ("機械修理".to_string(), ("知識・技術".to_string(), 10)),
            ("電子機器".to_string(), ("知識・技術".to_string(), 5)),
            ("運転".to_string(), ("知識・技術".to_string(), 20)),
            ("学問".to_string(), ("知識・技術".to_string(), 5)),
            ("運動".to_string(), ("身体・戦闘".to_string(), 20)),
            ("隠れる".to_string(), ("身体・戦闘".to_string(), 20)),
            ("鍵開け".to_string(), ("知識・技術".to_string(), 5)),
            ("近接戦闘".to_string(), ("身体・戦闘".to_string(), 25)),
            ("射撃".to_string(), ("身体・戦闘".to_string(), 20)),
            ("水泳".to_string(), ("身体・戦闘".to_string(), 20)),
        ])
    })
}

pub const OCCUPATION_BONUS: i64 = 30;

pub const INTEREST_BONUS: i64 = 20;

pub const SKILL_CAP: i64 = 85;

pub const MAX_REROLLS: i64 = 1;

pub const LEVEL_LABELS: &[(&str, &str)] = &[
    ("critical", "決定的成功"),
    ("hard", "難しい成功"),
    ("success", "成功"),
    ("failure", "失敗"),
    ("fumble", "決定的失敗"),
];

pub const SUCCESS_LEVELS: (&str, &str, &str) = ("critical", "hard", "success");

// UNIMPLEMENTED: function `roll_d100` has unannotated parameter(s): rng (core/game/trpg/system.py:60:0)

// UNIMPLEMENTED: function `roll_dice` has unannotated parameter(s): rng (core/game/trpg/system.py:64:0)

pub fn success_level(roll: i64, effective: i64, require_hard: bool) -> String {
    if roll == 1 {
        let mut level = "critical";
    } else if roll >= 96 && roll > effective {
        let mut level = "fumble";
    } else if roll <= __floordiv(effective, 5) {
        let mut level = "hard";
    } else if roll <= effective {
        let mut level = "success";
    } else {
        let mut level = "failure";
    }
    if require_hard && level == "success" {
        let mut level = "failure";
    }
    level
}

pub fn is_success(level: String) -> bool {
    SUCCESS_LEVELS.contains(&level)
}

// UNIMPLEMENTED: function `roll_abilities` has unannotated parameter(s): rng (core/game/trpg/system.py:90:0)

pub fn max_hp_for(abilities: HashMap<String, i64>) -> i64 {
    __floordiv((abilities.get("体力").cloned().unwrap_or(50) as i64), 5) + 10
}

pub fn dodge_for(abilities: HashMap<String, i64>) -> i64 {
    __floordiv((abilities.get("敏捷").cloned().unwrap_or(50) as i64), 2)
}

// UNIMPLEMENTED: function `skill_table_for_pack` has unannotated parameter(s): pack (core/game/trpg/system.py:104:0)

// UNIMPLEMENTED: function `create_character` has unannotated parameter(s): pack, interest_skills, rng (core/game/trpg/system.py:114:0)

// UNIMPLEMENTED: function `abilities_text` has unannotated parameter(s): abilities (core/game/trpg/system.py:155:0)

// UNIMPLEMENTED: function `full_sheet_text` has unannotated parameter(s): character (core/game/trpg/system.py:160:0)

// UNIMPLEMENTED: function `sheet_text` has unannotated parameter(s): character (core/game/trpg/system.py:190:0)

fn main() {}
