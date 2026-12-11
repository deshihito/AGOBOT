//! 経済リセット（インフレ対策A案のデプロイ後に1回だけ行う初期化、owner 用）。
//!
//! A案（ギャンブル配当のバンクロール原資化）のデプロイ確認後に、Bot を
//! 止めた状態で実行する。やること:
//!
//! - users テーブル（config.db_api）の全行を balance=RESET_BALANCE / debt=0 に
//! - data/economy_pool.json を pool=RESET_POOL / treasury=0 / 累計カウンタ全0 /
//!   last_release_date=実行日 に
//! - data/gambling.json の sessions と duels を空に（進行中ベットは残高
//!   リセット自体が精算に代わるため返金せず破棄する。users 側の内部状態は保持）
//!
//! コイン以外の資産（トークン保有・アイテム等）は触らない。
//!
//! 使い方（Bot の設置ディレクトリで、Bot と同じ環境変数・.env を読める状態で）:
//!
//!     python -m tools.economy_reset            # dry-run（既定、書き込みなし）
//!     python -m tools.economy_reset --apply    # バックアップを取って適用
//!     python -m tools.economy_reset --restore <backup-dir>  # バックアップから復元
//!
//! --apply は冪等: 既にリセット後の状態なら何も書かずにその旨を表示する。
//! バックアップは --backup-dir で指定でき、既定は
//! ~/BOT-backups/economy-reset-<日時>/ に users.json（全行）/
//! economy_pool.json / gambling.json / meta.json を保存する。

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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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

// UNIMPLEMENTED: import `argparse` has no Rust mapping (tools/economy_reset.py:28:0)

// import json (mapped)

// import sys (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `typing` has runtime use (Protocol) and is not erased (tools/economy_reset.py:33:0)

pub const RESET_BALANCE: i64 = 10000;

pub const RESET_POOL: i64 = 100000;

pub const PAGE_SIZE: i64 = 1000;

pub const _POOL_RESET_KEYS: (&str, &str, &str, &str, &str, &str, &str) = (
    "treasury",
    "total_recycled",
    "total_paid",
    "total_released",
    "total_boosted",
    "lottery_boost_pending",
    "total_house_paid",
);

// UNIMPLEMENTED: function reset_pool_state: return type annotation has no Rust equivalent in v1 (tools/economy_reset.py:57:0)

// UNIMPLEMENTED: function `clear_gambling_sessions` has unannotated parameter(s): raw (tools/economy_reset.py:66:0)

// UNIMPLEMENTED: function `summarize_users` has unannotated parameter(s): rows (tools/economy_reset.py:74:0)

// UNIMPLEMENTED: function `is_reset_state` has unannotated parameter(s): rows, pool_raw (tools/economy_reset.py:83:0)

// UNIMPLEMENTED: class UsersIO: inheritance from Protocol is not supported in v1 (tools/economy_reset.py:101:0)

// UNIMPLEMENTED: class DbApiUsersIO: field `_db` has no usable type annotation (from the __init__ parameter) (tools/economy_reset.py:113:0)

pub fn build_users_io() -> UsersIO {
    // project import `config` resolved via crate::
    DbApiUsersIO::new(config.db_api)
}

// UNIMPLEMENTED: function _read_json: return type annotation has no Rust equivalent in v1 (tools/economy_reset.py:153:0)

// UNIMPLEMENTED: function `_write_json` has unannotated parameter(s): payload (tools/economy_reset.py:160:0)

// UNIMPLEMENTED: function describe_current: return type annotation has no Rust equivalent in v1 (tools/economy_reset.py:171:0)

// UNIMPLEMENTED: function apply_reset: return type annotation has no Rust equivalent in v1 (tools/economy_reset.py:184:0)

// UNIMPLEMENTED: function restore_backup: return type annotation has no Rust equivalent in v1 (tools/economy_reset.py:227:0)

// UNIMPLEMENTED: function `_print_summary` has unannotated parameter(s): summary (tools/economy_reset.py:250:0)

pub fn __py_main(
    argv: Option<Vec<String>>,
    users_io: Option<UsersIO>,
    data_dir: Option<PathBuf>,
) -> i64 {
    let mut parser = argparse.ArgumentParser();
    parser.add_argument("--apply");
    parser.add_argument("--restore");
    parser.add_argument("--backup-dir");
    parser.add_argument("--data-dir");
    let mut args = parser.parse_args(argv);
    if args.apply && args.restore.is_some() {
        parser.error("--apply と --restore は同時に指定できません");
    }
    let mut io = {
        let __v = (users_io).clone();
        if __v.is_some() {
            __v
        } else {
            build_users_io()
        }
    };
    let mut data =
        (data_dir).is_some() || args.data_dir || __truediv((ROOT as f64), ("data" as f64));
    if args.restore.is_some() {
        let mut summary = restore_backup(io, data, args.restore);
        _print_summary("復元後の状態".to_string(), summary);
        return 0;
    }
    let mut current = describe_current(io, data);
    _print_summary("現在の状態".to_string(), current);
    if !(args.apply) {
        println!();
        println!("dry-run: 書き込みは行いません。--apply で全 {} 人を balance={} / debt=0 にし、プールを {}（国庫0）にします。", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"), __xlate_pyformat_i64(RESET_BALANCE, ","), __xlate_pyformat_i64(RESET_POOL, ","));
        return 0;
    }
    if current["already_reset"] {
        println!(
            "{}",
            "既にリセット後の状態です（冪等ガード）。何も書きませんでした。"
        );
        return 0;
    }
    let mut backup_dir = args.backup_dir
        || __truediv(
            (__truediv((Path.home() as f64), ("BOT-backups" as f64)) as f64),
            (format!("economy-reset-{}", datetime.now().strftime("%Y%m%d-%H%M%S")) as f64),
        );
    let mut result = apply_reset(io, data, backup_dir, date.today().isoformat());
    println!();
    println!("バックアップ: {}", result["backup_dir"]);
    _print_summary("リセット後の状態".to_string(), result);
    let mut expected = result["users"] * RESET_BALANCE;
    if result["total_balance"] != expected {
        println!("警告: 総残高 {} が期待値 {} と一致しません", todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"), todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"));
        return 1;
    }
    0
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = __xlate_index(
            &std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>(),
            1 as i64,
        );
        if !sys.path.contains(&ROOT.to_string_lossy().into_owned()) {
            {
                let _ = 0;
                let _ = ROOT.to_string_lossy().into_owned();
            };
        }
        __xlate_raise("SystemExit", format!("{}", __py_main((), (), ())));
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
