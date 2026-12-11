//! 合成（クラフト）のレシピ定義と実行ロジックの単一の置き場。
//!
//! パンBot 資産移植 Phase 3。原典の「2アイテム合成＋確率テーブル＋
//! ハズレ素材に出口がある段階式チェーン」という構造を採る。チェーンの
//! 最終到達点は原典のロールではなく、レアアイテム「アゴコア」
//! （コレクション＋高額 buyback）に替えてある。
//!
//! 2026-11-06 の軸足合わせ（ユーザー指示）で、確率構造とチェーンの
//! 骨格を原典に寄せ直した:
//! - 同種ペアの段階登りは原典の文法（次段 65% / 飛び級 5% / ゴミ 30%）
//! - 最下位ペアは原典 ゴミ×ゴミ の配分（レア 15% / 基本素材 25% /
//!   ゴミ 60%）＝スクラップに出口と循環がある
//! - 終端ペアは「当たれば大きいが大抵は崩れる」原典の深い宝くじ型
//!   （成功 1〜10% 級＋残りは低位素材）も置く
//! - レシピはユーザーに見せない（発見が仕様）。公開/隠しの区別は
//!   内部実装だけの話で、パネルには一切出さない
//!
//! 設計の要点:
//! - レシピは宣言的定義（入力ペアは順序なし、結果は重み付きテーブル）。
//!   失敗時は主にスクラップ等の低位素材が返るので、素材が消えて
//!   終わりにならない（原典の「ゴミに出口がある」感触の再現）。
//! - 合成は ItemStore の remove → add で行い、保存則を保つ。素材不足は
//!   remove の前に所持数を数えて判定し、ItemError で何も変えない。
//! - コイン手数料は v1 では取らない。素材の消費自体がシンクになる。
//! - レシピはユーザーに一切見せない（原典も対応表を出さなかった。
//!   発見するのが仕様）。hidden=True は内部分類としてだけ残す。
//! - 委託加工（core/general/workshop/workshop.py）は同じテーブルを rare 重み倍率つきで
//!   引く。rare=True の結果行が「レア結果」で、倍率の対象になる。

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

// from __future__ import annotations (compile-time only)

// import random (mapped)

// import datetime (mapped)

// typing import (Any) (erased)

pub use crate::core::general::items::items::ItemError;
// UNIMPLEMENTED: project import `core.general.items.items` has unresolved symbol(s): ITEM_DEFS, ItemStore (core/general/workshop/craft.py:37:0)

pub fn recipe_key(item_a: String, item_b: String) -> (String, String) {
    if item_a <= item_b {
        (item_a, item_b)
    } else {
        (item_b, item_a)
    }
}

// UNIMPLEMENTED: function find_recipe: return type annotation has no Rust equivalent in v1 (core/general/workshop/craft.py:150:0)

// UNIMPLEMENTED: function public_recipes: return type annotation has no Rust equivalent in v1 (core/general/workshop/craft.py:155:0)

// UNIMPLEMENTED: function hidden_recipes: return type annotation has no Rust equivalent in v1 (core/general/workshop/craft.py:164:0)

pub fn craftable_item_ids() -> HashSet<String> {
    let mut ids: HashSet<String> = std::collections::HashSet::new();
    for recipe in RECIPES {
        ids.extend(recipe["inputs"].iter().cloned());
    }
    ids.iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
}

pub const RARE_BOOST_CAP: f64 = 3.0;

pub fn combine_rare_boost(factors: Vec<f64>) -> f64 {
    let mut boost = 1.0;
    for factor in factors {
        boost *= (factor as f64);
    }
    (boost).min(RARE_BOOST_CAP)
}

// UNIMPLEMENTED: function `outcome_weights` has unannotated parameter(s): recipe (core/general/workshop/craft.py:189:0)

// UNIMPLEMENTED: function `roll_outcome` has unannotated parameter(s): recipe, rng (core/general/workshop/craft.py:197:0)

pub fn consume_inputs(
    store: ItemStore,
    user_id: String,
    item_a: String,
    item_b: String,
    now: Option<__XlateDatetime>,
) {
    if item_a == item_b {
        if store.count(user_id, item_a, now) < 2 {
            __xlate_raise(
                "ItemError",
                format!(
                    "{}",
                    format!("{}が2個必要です。", ITEM_DEFS[item_a]["name"])
                ),
            );
        }
        store.remove(user_id, item_a, 2, now);
        return;
    }
    for item_id in (item_a, item_b).into_iter() {
        if store.count(user_id, item_id, now) < 1 {
            __xlate_raise(
                "ItemError",
                format!(
                    "{}",
                    format!("{}が不足しています。", ITEM_DEFS[item_id]["name"])
                ),
            );
        }
    }
    let mut removed: Vec<String> = vec![];
    // UNIMPLEMENTED: except handler for unmodeled exception `ItemError` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/workshop/craft.py:224:4)
}

// UNIMPLEMENTED: function `execute_craft` has unannotated parameter(s): rng (core/general/workshop/craft.py:234:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        // UNIMPLEMENTED: annotated assignment `RECIPES` has an unsupported type annotation (core/general/workshop/craft.py:47:0)
        // UNIMPLEMENTED: annotated assignment `_RECIPES_BY_KEY` has an unsupported type annotation (core/general/workshop/craft.py:145:0)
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
