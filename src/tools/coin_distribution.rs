//! コイン分布の実測（次期仕様 S0、owner 用・読み取り専用）。
//!
//! 経済系の絶対価格（プールシード、スターター額、ガチャ価格、クラン
//! 作成費など暫定値）を確定させるための実測ツール。DB の users テーブル
//! （残高）と data/market.json（トークン保有）を読み取るだけで、
//! 書き込みは一切しない。
//!
//! 使い方（Bot の設置ディレクトリで、Bot と同じ環境変数・.env を読める
//! 状態で実行する）:
//!
//!     python -m tools.coin_distribution
//!     python -m tools.coin_distribution --market-json /path/to/data/market.json
//!
//! 出力は分布の要約（総ユーザー数、残高0の割合、中央値、平均、
//! p75/p90/p99、最大値、上位10人のシェア）と、仕様書 S0 の確定式に
//! 当てはめた候補値。候補値はあくまで式の適用結果で、定数の確定は
//! この出力を確認してから別途行う（このツールは定数を変更しない）。

use std::collections::HashMap;

use std::path::PathBuf;

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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
fn __xlate_group_digits(__int_part: &str, __sep: char) -> String {
    let __neg = __int_part.starts_with('-');
    let __digits = if __neg { &__int_part[1..] } else { __int_part };
    let mut __out = String::new();
    if __neg {
        __out.push('-');
    }
    for (__i, __c) in __digits.chars().enumerate() {
        if __i > 0 && (__digits.len() - __i) % 3 == 0 {
            __out.push(__sep);
        }
        __out.push(__c);
    }
    __out
}
struct __XlateSpec {
    fill: char,
    align: Option<char>,
    sign: Option<char>,
    zero: bool,
    width: usize,
    grouping: Option<char>,
    precision: Option<usize>,
    ty: Option<char>,
}
fn __xlate_parse_spec(__spec: &str) -> __XlateSpec {
    let __chars: Vec<char> = __spec.chars().collect();
    let mut __i = 0usize;
    let mut __fill = ' ';
    let mut __align = None;
    if __chars.len() >= 2 && matches!(__chars[1], '<' | '>' | '=' | '^') {
        __fill = __chars[0];
        __align = Some(__chars[1]);
        __i = 2;
    } else if !__chars.is_empty() && matches!(__chars[0], '<' | '>' | '=' | '^') {
        __align = Some(__chars[0]);
        __i = 1;
    }
    let mut __sign = None;
    if __i < __chars.len() && matches!(__chars[__i], '+' | '-' | ' ') {
        __sign = Some(__chars[__i]);
        __i += 1;
    }
    if __i < __chars.len() && __chars[__i] == '#' {
        __i += 1;
    }
    let mut __zero = false;
    if __i < __chars.len() && __chars[__i] == '0' {
        __zero = true;
        __i += 1;
    }
    let mut __width = 0usize;
    while __i < __chars.len() && __chars[__i].is_ascii_digit() {
        __width = __width * 10 + (__chars[__i] as usize - '0' as usize);
        __i += 1;
    }
    let mut __grouping = None;
    if __i < __chars.len() && matches!(__chars[__i], ',' | '_') {
        __grouping = Some(__chars[__i]);
        __i += 1;
    }
    let mut __precision = None;
    if __i < __chars.len() && __chars[__i] == '.' {
        __i += 1;
        let mut __p = 0usize;
        while __i < __chars.len() && __chars[__i].is_ascii_digit() {
            __p = __p * 10 + (__chars[__i] as usize - '0' as usize);
            __i += 1;
        }
        __precision = Some(__p);
    }
    let __ty = if __i < __chars.len() {
        Some(__chars[__i])
    } else {
        None
    };
    __XlateSpec {
        fill: __fill,
        align: __align,
        sign: __sign,
        zero: __zero,
        width: __width,
        grouping: __grouping,
        precision: __precision,
        ty: __ty,
    }
}
fn __xlate_pad_spec(__body: String, __sp: &__XlateSpec, __numeric: bool) -> String {
    let __len = __body.chars().count();
    if __sp.width <= __len {
        return __body;
    }
    let __pad = __sp.width - __len;
    let __align = __sp.align.unwrap_or(if __numeric { '>' } else { '<' });
    if __sp.zero && __sp.align.is_none() && __numeric {
        let __sign_len =
            if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                1
            } else {
                0
            };
        return format!(
            "{}{}{}",
            &__body[..__sign_len],
            "0".repeat(__pad),
            &__body[__sign_len..]
        );
    }
    match __align {
        '<' => format!("{}{}", __body, __sp.fill.to_string().repeat(__pad)),
        '^' => {
            let __left = __pad / 2;
            format!(
                "{}{}{}",
                __sp.fill.to_string().repeat(__left),
                __body,
                __sp.fill.to_string().repeat(__pad - __left)
            )
        }
        '=' if __numeric => {
            let __sign_len =
                if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
                    1
                } else {
                    0
                };
            format!(
                "{}{}{}",
                &__body[..__sign_len],
                __sp.fill.to_string().repeat(__pad),
                &__body[__sign_len..]
            )
        }
        _ => format!("{}{}", __sp.fill.to_string().repeat(__pad), __body),
    }
}
fn __xlate_apply_sign(__body: String, __neg: bool, __sp: &__XlateSpec) -> String {
    if __neg {
        format!("-{}", __body)
    } else {
        match __sp.sign {
            Some('+') => format!("+{}", __body),
            Some(' ') => format!(" {}", __body),
            _ => __body,
        }
    }
}
fn __xlate_group_body(__body: &str, __sp: &__XlateSpec) -> String {
    if let Some(__sep) = __sp.grouping {
        let (__int, __rest) = match __body.find('.') {
            Some(__p) => (&__body[..__p], &__body[__p..]),
            None => (__body, ""),
        };
        format!("{}{}", __xlate_group_digits(__int, __sep), __rest)
    } else {
        __body.to_string()
    }
}
fn __xlate_pyformat_f64(__v: f64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('g');
    if __v.is_nan() {
        let __body = if __ty.is_uppercase() { "NAN" } else { "nan" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    if __v.is_infinite() {
        let __body = if __ty.is_uppercase() { "INF" } else { "inf" };
        let __signed = __xlate_apply_sign(__body.to_string(), __v.is_sign_negative(), &__sp);
        return __xlate_pad_spec(__signed, &__sp, true);
    }
    let __neg = __v.is_sign_negative();
    let __a = __v.abs();
    let __body = match __ty {
        'f' | 'F' => {
            let __p = __sp.precision.unwrap_or(6);
            __xlate_group_body(&format!("{:.*}", __p, __a), &__sp)
        }
        '%' => {
            let __p = __sp.precision.unwrap_or(6);
            format!(
                "{}%",
                __xlate_group_body(&format!("{:.*}", __p, __a * 100.0), &__sp)
            )
        }
        'e' | 'E' => {
            let __p = __sp.precision.unwrap_or(6);
            let __raw = format!("{:.*e}", __p, __a);
            let (__mant, __exp) = __raw.split_once('e').unwrap();
            let __exp: i32 = __exp.parse().unwrap_or(0);
            format!(
                "{}{}{}{:02}",
                __mant,
                if __ty == 'E' { 'E' } else { 'e' },
                if __exp < 0 { '-' } else { '+' },
                __exp.abs()
            )
        }
        _ => {
            // 'g' / 'G' / default
            let __p = __sp.precision.unwrap_or(6).max(1);
            if __a == 0.0 {
                "0".to_string()
            } else {
                let __exp = __a.log10().floor() as i32;
                if __exp < -4 || __exp >= __p as i32 {
                    let __raw = format!("{:.*e}", __p - 1, __a);
                    let (__mant, __e) = __raw.split_once('e').unwrap();
                    let __mant = __mant.trim_end_matches('0').trim_end_matches('.');
                    let __e: i32 = __e.parse().unwrap_or(0);
                    format!(
                        "{}{}{}{:02}",
                        __mant,
                        if __ty == 'G' { 'E' } else { 'e' },
                        if __e < 0 { '-' } else { '+' },
                        __e.abs()
                    )
                } else {
                    let __dec = (__p as i32 - 1 - __exp).max(0) as usize;
                    let __raw = format!("{:.*}", __dec, __a);
                    let __trimmed = if __raw.contains('.') {
                        __raw
                            .trim_end_matches('0')
                            .trim_end_matches('.')
                            .to_string()
                    } else {
                        __raw
                    };
                    __xlate_group_body(&__trimmed, &__sp)
                }
            }
        }
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_i64(__v: i64, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __ty = __sp.ty.unwrap_or('d');
    if matches!(__ty, 'f' | 'F' | 'e' | 'E' | 'g' | 'G' | '%') {
        return __xlate_pyformat_f64(__v as f64, __spec);
    }
    let __neg = __v < 0;
    let __a = (__v as i128).unsigned_abs() as u64;
    let __body = match __ty {
        'x' => format!("{:x}", __a),
        'X' => format!("{:X}", __a),
        'o' => format!("{:o}", __a),
        'b' => format!("{:b}", __a),
        'c' => char::from_u32(__a as u32)
            .map(|__c| __c.to_string())
            .unwrap_or_default(),
        _ => __xlate_group_body(&__a.to_string(), &__sp),
    };
    let __signed = __xlate_apply_sign(__body, __neg, &__sp);
    __xlate_pad_spec(__signed, &__sp, true)
}
fn __xlate_pyformat_str(__v: &str, __spec: &str) -> String {
    let __sp = __xlate_parse_spec(__spec);
    let __body: String = match __sp.precision {
        Some(__p) => __v.chars().take(__p).collect(),
        None => __v.to_string(),
    };
    __xlate_pad_spec(__body, &__sp, false)
}

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `argparse` has no Rust mapping (tools/coin_distribution.py:22:0)

// import json (mapped)

// import math (mapped)

// import sys (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

pub fn __data_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        )
    })
}

pub const PAGE_SIZE: i64 = 1000;

pub fn _percentile(sorted_values: Vec<i64>, pct: f64) -> i64 {
    if !(!(sorted_values).is_empty()) {
        return 0;
    }
    let mut index = std::cmp::min(
        ((sorted_values).len() as i64) - 1,
        std::cmp::max(
            0,
            ((__truediv(pct, 100.0) * (((sorted_values).len() as i64) as f64) as f64).ceil()
                as i64)
                - 1,
        ),
    );
    (__xlate_index(&sorted_values, index as i64) as i64)
}

// UNIMPLEMENTED: function compute_distribution: return type annotation has no Rust equivalent in v1 (tools/coin_distribution.py:46:0)

// UNIMPLEMENTED: function `suggest_constants` has unannotated parameter(s): balance_dist (tools/coin_distribution.py:67:0)

pub fn fetch_balances() -> Vec<i64> {
    // project import `config` resolved via crate::
    let mut balances: Vec<i64> = vec![];
    let mut offset = 0;
    while true {
        let mut response = config
            .db_api
            .table("users")
            .select("balance")
            .range(offset, offset + PAGE_SIZE - 1)
            .execute();
        let mut rows = response.data || !(vec![]).is_empty();
        for row in rows {
            balances.push((row.get("balance") || (0 != 0) as i64));
        }
        if ((rows).len() as i64) < PAGE_SIZE {
            return balances;
        }
        offset += PAGE_SIZE;
    }
}

pub fn fetch_token_balances(market_json: &PathBuf) -> HashMap<String, f64> {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (raw) escape into enclosing scope (tools/coin_distribution.py:109:4)
    let mut balances = if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
        raw.get("balances")
    } else {
        ()
    };
    if !(todo!("UNIMPLEMENTED: isinstance target/class is not statically known")) {
        return HashMap::new();
    }
    balances
        .items()
        .into_iter()
        .filter_map(|__comp_item| {
            let (uid, amount) = __comp_item.clone();
            if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") && amount > 0
            {
                Some((format!("{}", uid), (amount as f64)))
            } else {
                None
            }
        })
        .collect::<std::collections::HashMap<_, _>>()
}

pub fn __py_main(argv: Option<Vec<String>>) -> i64 {
    let mut parser = argparse.ArgumentParser();
    parser.add_argument("--market-json");
    let mut args = parser.parse_args(argv);
    let mut balances = fetch_balances();
    let mut dist = compute_distribution(balances);
    let mut tokens = fetch_token_balances(args.market_json);
    let mut token_values = tokens
        .values()
        .cloned()
        .collect::<Vec<_>>()
        .iter()
        .map(|amount| (*amount as i64))
        .collect::<Vec<_>>();
    let mut token_dist = compute_distribution(token_values);
    let mut suggestions = suggest_constants(dist, ((tokens).len() as i64));
    println!("{}", "=== コイン残高の分布 ===");
    println!("総ユーザー数: {}", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"));
    println!("総残高: {} AGO", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"));
    println!("残高0の割合: {}", todo!("UNIMPLEMENTED: f-string format spec `.1%` on a value whose type is not statically known is unsupported"));
    println!("中央値: {} / 平均: {}", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"), todo!("UNIMPLEMENTED: f-string format spec `,.0f` on a value whose type is not statically known is unsupported"));
    println!("p75: {} / p90: {} / p99: {} / 最大: {}", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"), todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"), todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"), todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"));
    println!("上位10人のシェア: {}", todo!("UNIMPLEMENTED: f-string format spec `.1%` on a value whose type is not statically known is unsupported"));
    println!();
    println!("{}", "=== トークン保有の分布 ===");
    println!("保有者数: {}", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"));
    if token_dist["users"] {
        println!("中央値: {} AGA / 最大: {} AGA", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"), todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"));
    }
    println!();
    println!(
        "{}",
        "=== S0 確定式による候補値（定数はまだ変更しない） ==="
    );
    println!("POOL_SEED_AGO の上限: {} AGO（現行 1,000,000）", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"));
    println!("スターター額の目安: {} AGO（現行 3,000）", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"));
    let (mut low, mut high) = suggestions["clan_create_cost_range"];
    println!("クラン作成費の範囲: {}〜{} AGO（現行 10,000）", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"), todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"));
    println!("備考: {}", suggestions["note"]);
    0
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if !Vec::<String>::new().contains(&__data_ROOT().to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = __data_ROOT().to_string_lossy().into_owned();
            };
        }
        __xlate_raise("SystemExit", format!("{}", __py_main(())));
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
