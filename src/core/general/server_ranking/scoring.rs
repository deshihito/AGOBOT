//! サーバー対抗ランキングの期間集計とスコア計算（純関数）。
//!
//! 入力はサーバー分析ストアのスナップショット
//! （``ServerAnalyticsStore.guild_snapshot`` の形: {"started_at", "days"}。
//! days は "YYYY-MM-DD" → {messages, users{uid:件数}, vc_seconds{uid:秒}, …}）。
//!
//! スコアは発言・VC・活動人数の複合 pt。重みとキャップは内部定数として
//! ここにだけ持ち、ユーザー向け文面には出さない（水増し対策を兼ねる）。
//! キャップは「1日あたり」に掛ける: 単日の異常なスパイクで期間合計が
//! 跳ねるのを抑えつつ、継続した活動はそのまま積み上がる形にする。
//!
//! - 発言: 1件 = 1pt（上限 10,000件/日 ≒ 毎分7件ペースの継続発言まで素直に数える）
//! - VC: 延べ1分 = 1pt（上限 6,000分/日 = 延べ100人時間/日）
//! - 活動人数: その日に発言または VC 参加した distinct ユーザー 1人 = 5pt
//!   （上限 300人/日。「人数が集まる活動」に重みを置くための係数）

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __truthy(v: &serde_json::Value) -> bool {
    match v {
        serde_json::Value::Null => false,
        serde_json::Value::Bool(b) => *b,
        serde_json::Value::Number(n) => n.as_f64().map(|f| f != 0.0).unwrap_or(false),
        serde_json::Value::String(s) => !s.is_empty(),
        serde_json::Value::Array(a) => !a.is_empty(),
        serde_json::Value::Object(o) => !o.is_empty(),
    }
}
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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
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

// from __future__ import annotations (compile-time only)

// import datetime (mapped)

// UNIMPLEMENTED: import `typing` has runtime use (Mapping) and is not erased (core/general/server_ranking/scoring.py:21:0)

pub const PERIODS: (&str, &str, &str) = ("today", "week", "month");

pub const PERIOD_DAYS: &[(&str, i64)] = &[("today", 1), ("week", 7), ("month", 30)];

pub const PERIOD_LABELS: &[(&str, &str)] = &[("today", "今日"), ("week", "7日"), ("month", "30日")];

pub const MESSAGE_WEIGHT: i64 = 1;

pub const VC_MINUTE_WEIGHT: i64 = 1;

pub const ACTIVE_WEIGHT: i64 = 5;

pub const MESSAGE_CAP_PER_DAY: i64 = 10000;

pub const VC_MINUTES_CAP_PER_DAY: i64 = 6000;

pub const ACTIVE_CAP_PER_DAY: i64 = 300;

pub const PAGE_SIZE: i64 = 10;

pub fn _as_int(value: &Value) -> i64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<i64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                return Some((value as i64));
                None
            }));
        match __try_res_0 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_1 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<i64> {
                                return Some(0);
                                None
                            },
                        ));
                        match __h_res_3 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                } else {
                    __try_pend_2 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_2 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_1 {
            return __v;
        }
    }
    unreachable!();
}

pub fn _day_activity(day: &Value) -> (i64, i64, HashSet<Value>) {
    let mut messages = std::cmp::max(0, _as_int(__get(&day, "messages")));
    let mut users = {
        let __v = (__get(&day, "users")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    };
    let mut vc = {
        let __v = (__get(&day, "vc_seconds")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    };
    let mut vc_seconds = if (vc.is_object()) {
        vc.as_object()
            .unwrap()
            .values()
            .map(|v| std::cmp::max(0, _as_int(v)))
            .sum::<i64>()
    } else {
        0
    };
    let mut active_ids = std::collections::HashSet::new();
    if (users.is_object()) {
        active_ids.extend(
            users
                .as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<String>>()
                .iter()
                .cloned(),
        );
    }
    if (vc.is_object()) {
        active_ids.extend(
            vc.as_object()
                .unwrap()
                .keys()
                .cloned()
                .collect::<Vec<String>>()
                .iter()
                .cloned(),
        );
    }
    (messages, vc_seconds, active_ids)
}

pub fn _day_points(messages: i64, vc_seconds: i64, active_count: i64) -> i64 {
    let mut vc_minutes = __floordiv(vc_seconds, 60);
    std::cmp::min(messages, MESSAGE_CAP_PER_DAY) * MESSAGE_WEIGHT
        + std::cmp::min(vc_minutes, VC_MINUTES_CAP_PER_DAY) * VC_MINUTE_WEIGHT
        + std::cmp::min(active_count, ACTIVE_CAP_PER_DAY) * ACTIVE_WEIGHT
}

pub fn aggregate_guild(snapshot: &Value, period: String, today: __XlateDate) -> Value {
    let mut days = PERIOD_DAYS
        .iter()
        .find(|(__k, _)| *__k == period.as_str())
        .map(|(_, __v)| *__v)
        .unwrap_or(
            PERIOD_DAYS
                .iter()
                .find(|(__k, _)| *__k == "today")
                .map(|(_, __v)| *__v)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "today"))),
        );
    let mut start = ((today) - (timedelta()));
    let mut raw_days = if (snapshot.is_object()) {
        Some((__get(&snapshot, "days")).clone())
    } else {
        {
            let _ = (());
            None
        }
    };
    let mut points = 0;
    let mut messages_total = 0;
    let mut vc_total = 0;
    // UNIMPLEMENTED: annotated assignment `active_union` has an unsupported type annotation (core/general/server_ranking/scoring.py:88:4)
    if (raw_days).as_ref().map_or(false, |__v| (__v.is_object())) {
        for (key, day) in raw_days.iter() {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (day_date) escape into enclosing scope (core/general/server_ranking/scoring.py:91:12)
            if day_date < start || day_date > today {
                continue;
            }
            if !(todo!("UNIMPLEMENTED: isinstance target/class is not statically known")) {
                continue;
            }
            let (mut messages, mut vc_seconds, mut active_ids) = _day_activity(day);
            points += _day_points(messages, vc_seconds, ((active_ids).len() as i64));
            messages_total += messages;
            vc_total += vc_seconds;
            active_union.update(active_ids);
        }
    }
    serde_json::Value::Object(
        vec![
            (
                ("points").to_string(),
                serde_json::to_value(&(points)).unwrap(),
            ),
            (
                ("messages").to_string(),
                serde_json::to_value(&(messages_total)).unwrap(),
            ),
            (
                ("vc_seconds").to_string(),
                serde_json::to_value(&(vc_total)).unwrap(),
            ),
            (
                ("actives").to_string(),
                serde_json::to_value(&((active_union).len() as i64)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn build_rows(
    snapshots: &Value,
    period: String,
    today: __XlateDate,
    opted_out: Vec<Value>,
) -> Vec<Value> {
    let mut excluded = std::collections::HashSet::new();
    for guild_id in opted_out {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_7: Option<Vec<Value>> = None;
            let mut __try_pend_8: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_5: u8 = 0;
            let __try_res_6 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<Value>> {
                    {
                        excluded.insert(serde_json::to_value(&(guild_id as i64)).unwrap());
                    };
                    None
                }));
            match __try_res_6 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_7 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                            let __h_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Vec<Value>> {
                                    {
                                        __try_jump_5 = 2;
                                        return None;
                                    }
                                    None
                                },
                            ));
                            match __h_res_9 {
                                Ok(__hr) => {
                                    __try_ret_7 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_8 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_8 = Some(__payload);
                        }
                    } else {
                        __try_pend_8 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_8 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_7 {
                return __v;
            }
            if __try_jump_5 == 1 {
                break;
            } else if __try_jump_5 == 2 {
                continue;
            }
        }
    }
    let mut rows: Vec<Value> = Vec::<serde_json::Value>::new();
    for (raw_id, snapshot) in {
        let __v = (snapshots).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::Object(vec![].into_iter().collect())
        }
    }
    .as_object()
    .unwrap()
    .iter()
    {
        let mut guild_id: i64 = 0i64;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_12: Option<Vec<Value>> = None;
            let mut __try_pend_13: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_10: u8 = 0;
            let __try_res_11 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<Value>> {
                    guild_id = __xlate_parse_int(raw_id);
                    None
                }));
            match __try_res_11 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_12 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                            let __h_res_14 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Vec<Value>> {
                                    {
                                        __try_jump_10 = 2;
                                        return None;
                                    }
                                    None
                                }),
                            );
                            match __h_res_14 {
                                Ok(__hr) => {
                                    __try_ret_12 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_13 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_13 = Some(__payload);
                        }
                    } else {
                        __try_pend_13 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_13 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_12 {
                return __v;
            }
            if __try_jump_10 == 1 {
                break;
            } else if __try_jump_10 == 2 {
                continue;
            }
        }
        if excluded.contains(&guild_id) || !(snapshot.is_object()) {
            continue;
        }
        let mut agg = aggregate_guild(snapshot, period, today);
        if (agg)
            .get("points")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "points")))
            .clone()
            <= 0
        {
            continue;
        }
        rows.push({
            let mut __dict_15 = serde_json::Map::new();
            __dict_15.insert(
                ("guild_id").to_string(),
                serde_json::to_value(&(guild_id)).unwrap(),
            );
            match &(agg) {
                serde_json::Value::Object(__dm) => {
                    for (__dk, __dv) in __dm {
                        __dict_15.insert(__dk.clone(), __dv.clone());
                    }
                }
                __other => {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "'{}' object is not a mapping",
                            match __other {
                                serde_json::Value::Null => "NoneType",
                                serde_json::Value::Bool(_) => "bool",
                                serde_json::Value::Number(__n) =>
                                    if __n.is_i64() || __n.is_u64() {
                                        "int"
                                    } else {
                                        "float"
                                    },
                                serde_json::Value::String(_) => "str",
                                serde_json::Value::Array(_) => "list",
                                serde_json::Value::Object(_) => "dict",
                            }
                        ),
                    );
                }
            }
            serde_json::Value::Object(__dict_15)
        });
    }
    rows.sort_by_cached_key(|r| {
        (
            -(*r)
                .get("points")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "points")))
                .clone(),
            -(*r)
                .get("messages")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "messages")))
                .clone(),
            (*r).get("guild_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guild_id")))
                .clone(),
        )
    });
    for (i, row) in rows
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 1, __x))
    {
        row["rank"] = serde_json::to_value(&(i)).unwrap();
    }
    rows
}

pub fn paginate(rows: Vec<Value>, mut page: i64, per_page: i64) -> (Vec<Value>, i64, i64) {
    let mut total_pages = std::cmp::max(
        1,
        __floordiv(((rows).len() as i64) + per_page - 1, per_page),
    );
    page = std::cmp::min(std::cmp::max((page as i64), 0), total_pages - 1);
    let mut start = page * per_page;
    (
        __xlate_slice_vec(
            &rows,
            Some(start as i64),
            Some(start + per_page as i64),
            None,
        ),
        total_pages,
        page,
    )
}

// UNIMPLEMENTED: function `find_row` has unannotated parameter(s): guild_id (core/general/server_ranking/scoring.py:153:0)

// UNIMPLEMENTED: function `rival_info` has unannotated parameter(s): guild_id (core/general/server_ranking/scoring.py:165:0)

pub fn format_vc(seconds: i64) -> String {
    let mut total_minutes = __floordiv(
        std::cmp::max(0, _as_int(&(serde_json::to_value(&(seconds)).unwrap()))),
        60,
    );
    let (mut hours, mut minutes) = __xlate_divmod_i64(total_minutes, 60);
    if (hours != 0) {
        return format!("{}時間{}分", hours, minutes);
    }
    format!("{}分", minutes)
}

pub fn format_vc_compact(seconds: i64) -> String {
    let mut total_minutes = __floordiv(
        std::cmp::max(0, _as_int(&(serde_json::to_value(&(seconds)).unwrap()))),
        60,
    );
    let (mut hours, mut minutes) = __xlate_divmod_i64(total_minutes, 60);
    if (hours != 0) {
        return format!("{}h", hours);
    }
    format!("{}m", minutes)
}

fn main() {}
