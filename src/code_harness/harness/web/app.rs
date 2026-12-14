//! AGO CODE HARNESS Web app (DESIGN.md §1.6).
//!
//! - Discord login is required. GitHub is connected per user (connector
//!   style): the harness only ever acts with the user's own connection.
//! - Jobs run in worker subprocesses whose environment holds no DeepAI key,
//!   no GitHub token and no Discord secret. Model calls go through the
//!   model gateway (per-run token, free-only enforced server-side).
//! - Shipping (branch push + PR) happens in the gate, server-side, only
//!   when the user approves from the run page.
//!
//! Configuration via environment:
//!   AGO_WEB_DATA            data directory (default ./web-data)
//!   AGO_WEB_BASE_URL        public base URL for OAuth callbacks
//!   DISCORD_CLIENT_ID / DISCORD_CLIENT_SECRET
//!   GITHUB_CLIENT_ID / GITHUB_CLIENT_SECRET
//!   AGO_HARNESS_DEV_LOGIN=1 enable /auth/dev (testing only, never in prod)
//!   AGO_WEB_MAX_CONCURRENT  global running jobs (default 10)
//!   AGO_WEB_PER_USER        running jobs per user (default 3)
//!   AGO_WEB_DAILY_TASKS     jobs per user per day (default 20)
//!   AGO_HARNESS_FAKE_MODEL=1 scripted fake model (tests)

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}

fn __xlate_value_type_name(__v: &serde_json::Value) -> &'static str {
    match __v {
        serde_json::Value::Null => "NoneType",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(__n) => {
            if __n.is_f64() {
                "float"
            } else {
                "int"
            }
        }
        serde_json::Value::String(_) => "str",
        serde_json::Value::Array(_) => "list",
        serde_json::Value::Object(_) => "dict",
    }
}
fn __xlate_value_as_int(__v: &serde_json::Value) -> Option<i128> {
    match __v {
        serde_json::Value::Bool(__b) => Some(if *__b { 1 } else { 0 }),
        serde_json::Value::Number(__n) => __n
            .as_i64()
            .map(|__i| __i as i128)
            .or_else(|| __n.as_u64().map(|__u| __u as i128)),
        _ => None,
    }
}
fn __xlate_value_as_float(__v: &serde_json::Value) -> Option<f64> {
    match __v {
        serde_json::Value::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
        serde_json::Value::Number(__n) => __n.as_f64(),
        _ => None,
    }
}
fn __xlate_value_from_int(__i: i128) -> serde_json::Value {
    if let Ok(__v) = i64::try_from(__i) {
        serde_json::Value::Number(__v.into())
    } else {
        __xlate_value_from_float(__i as f64)
    }
}
fn __xlate_value_from_float(__f: f64) -> serde_json::Value {
    serde_json::Number::from_f64(__f)
        .map(serde_json::Value::Number)
        .unwrap_or(serde_json::Value::Null)
}
fn __xlate_value_unsupported(__op: &str, __a: &serde_json::Value, __b: &serde_json::Value) -> ! {
    __xlate_raise(
        "TypeError",
        format!(
            "unsupported operand type(s) for {}: '{}' and '{}'",
            __op,
            __xlate_value_type_name(__a),
            __xlate_value_type_name(__b)
        ),
    )
}
fn __xlate_value_binop(
    __op: &str,
    __a: &serde_json::Value,
    __b: &serde_json::Value,
) -> serde_json::Value {
    use serde_json::Value as V;
    // Sequence concatenation / repeat and dict union.
    match (__op, __a, __b) {
        ("+", V::String(__x), V::String(__y)) => {
            return V::String(format!("{}{}", __x, __y));
        }
        ("+", V::String(_), _) => __xlate_raise(
            "TypeError",
            format!(
                "can only concatenate str (not \"{}\") to str",
                __xlate_value_type_name(__b)
            ),
        ),
        ("+", V::Array(__x), V::Array(__y)) => {
            let mut __out = __x.clone();
            __out.extend(__y.iter().cloned());
            return V::Array(__out);
        }
        ("+", V::Array(_), _) => __xlate_raise(
            "TypeError",
            format!(
                "can only concatenate list (not \"{}\") to list",
                __xlate_value_type_name(__b)
            ),
        ),
        ("|", V::Object(__x), V::Object(__y)) => {
            let mut __out = __x.clone();
            for (__k, __v) in __y {
                __out.insert(__k.clone(), __v.clone());
            }
            return V::Object(__out);
        }
        ("%", V::String(__fmt), _) => {
            return V::String(__xlate_value_percent_format(__fmt, __b));
        }
        _ => {}
    }
    if __op == "*" {
        // Sequence repeat: str/list times int, either order.
        let __seq: Option<(&V, &V)> = match (__a, __b) {
            (V::String(_), _) | (V::Array(_), _) => Some((__a, __b)),
            (_, V::String(_)) | (_, V::Array(_)) => Some((__b, __a)),
            _ => None,
        };
        if let Some((__s, __n)) = __seq {
            let Some(__count) = __xlate_value_as_int(__n) else {
                __xlate_raise(
                    "TypeError",
                    format!(
                        "can't multiply sequence by non-int of type '{}'",
                        __xlate_value_type_name(__n)
                    ),
                );
            };
            let __count = __count.max(0) as usize;
            return match __s {
                V::String(__x) => V::String(__x.repeat(__count)),
                V::Array(__x) => {
                    let mut __out = Vec::new();
                    for _ in 0..__count {
                        __out.extend(__x.iter().cloned());
                    }
                    V::Array(__out)
                }
                _ => unreachable!(),
            };
        }
    }
    // Numeric operations.  bool is an int subclass.
    let __ai = __xlate_value_as_int(__a);
    let __bi = __xlate_value_as_int(__b);
    if let (Some(__x), Some(__y)) = (__ai, __bi) {
        match __op {
            "+" => return __xlate_value_from_int(__x + __y),
            "-" => return __xlate_value_from_int(__x - __y),
            "*" => return __xlate_value_from_int(__x * __y),
            "/" => {
                if __y == 0 {
                    __xlate_raise("ZeroDivisionError", "division by zero".to_string());
                }
                return __xlate_value_from_float(__x as f64 / __y as f64);
            }
            "//" => {
                if __y == 0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "integer division or modulo by zero".to_string(),
                    );
                }
                let __q = __x / __y;
                let __r = __x % __y;
                return __xlate_value_from_int(if __r != 0 && ((__x < 0) != (__y < 0)) {
                    __q - 1
                } else {
                    __q
                });
            }
            "%" => {
                if __y == 0 {
                    __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
                }
                let __r = __x % __y;
                return __xlate_value_from_int(if __r != 0 && ((__r < 0) != (__y < 0)) {
                    __r + __y
                } else {
                    __r
                });
            }
            "**" => {
                if __y >= 0 {
                    if __y <= 127 {
                        if let Some(__v) = __x.checked_pow(__y as u32) {
                            return __xlate_value_from_int(__v);
                        }
                    }
                    return __xlate_value_from_float((__x as f64).powf(__y as f64));
                }
                if __x == 0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "0.0 cannot be raised to a negative power".to_string(),
                    );
                }
                return __xlate_value_from_float((__x as f64).powf(__y as f64));
            }
            "<<" | ">>" => {
                if __y < 0 {
                    __xlate_raise("ValueError", "negative shift count".to_string());
                }
                if __y >= 127 {
                    return __xlate_value_from_float(if __op == "<<" {
                        (__x as f64) * (2f64).powf(__y as f64)
                    } else if __x < 0 {
                        -1.0
                    } else {
                        0.0
                    });
                }
                return __xlate_value_from_int(if __op == "<<" { __x << __y } else { __x >> __y });
            }
            "&" => return __xlate_value_from_int(__x & __y),
            "|" => return __xlate_value_from_int(__x | __y),
            "^" => return __xlate_value_from_int(__x ^ __y),
            _ => {}
        }
    }
    if let (Some(__x), Some(__y)) = (__xlate_value_as_float(__a), __xlate_value_as_float(__b)) {
        match __op {
            "+" => return __xlate_value_from_float(__x + __y),
            "-" => return __xlate_value_from_float(__x - __y),
            "*" => return __xlate_value_from_float(__x * __y),
            "/" => {
                if __y == 0.0 {
                    __xlate_raise("ZeroDivisionError", "float division by zero".to_string());
                }
                return __xlate_value_from_float(__x / __y);
            }
            "//" => {
                if __y == 0.0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "float floor division by zero".to_string(),
                    );
                }
                return __xlate_value_from_float((__x / __y).floor());
            }
            "%" => {
                if __y == 0.0 {
                    __xlate_raise("ZeroDivisionError", "float modulo".to_string());
                }
                let __r = __x % __y;
                return __xlate_value_from_float(if __r != 0.0 && ((__r < 0.0) != (__y < 0.0)) {
                    __r + __y
                } else {
                    __r
                });
            }
            "**" => {
                if __x == 0.0 && __y < 0.0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "0.0 cannot be raised to a negative power".to_string(),
                    );
                }
                if __x < 0.0 && __y.fract() != 0.0 {
                    __xlate_raise(
                        "ValueError",
                        "negative number cannot be raised to a fractional power".to_string(),
                    );
                }
                return __xlate_value_from_float(__x.powf(__y));
            }
            _ => {}
        }
    }
    __xlate_value_unsupported(__op, __a, __b)
}
fn __xlate_value_unary(__op: &str, __a: &serde_json::Value) -> serde_json::Value {
    match __op {
        "-" | "+" => {
            if let Some(__i) = __xlate_value_as_int(__a) {
                return __xlate_value_from_int(if __op == "-" { -__i } else { __i });
            }
            if let Some(__f) = __xlate_value_as_float(__a) {
                return __xlate_value_from_float(if __op == "-" { -__f } else { __f });
            }
        }
        "~" => {
            if let Some(__i) = __xlate_value_as_int(__a) {
                return __xlate_value_from_int(!__i);
            }
        }
        _ => {}
    }
    __xlate_raise(
        "TypeError",
        format!(
            "bad operand type for unary {}: '{}'",
            __op,
            __xlate_value_type_name(__a)
        ),
    )
}
fn __xlate_value_eq(__a: &serde_json::Value, __b: &serde_json::Value) -> bool {
    use serde_json::Value as V;
    // Numbers compare across int/float/bool.
    if let (Some(__x), Some(__y)) = (__xlate_value_as_float(__a), __xlate_value_as_float(__b)) {
        if let (Some(__i), Some(__j)) = (__xlate_value_as_int(__a), __xlate_value_as_int(__b)) {
            return __i == __j;
        }
        return __x == __y;
    }
    match (__a, __b) {
        (V::Null, V::Null) => true,
        (V::String(__x), V::String(__y)) => __x == __y,
        (V::Array(__x), V::Array(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .zip(__y.iter())
                    .all(|(__u, __v)| __xlate_value_eq(__u, __v))
        }
        (V::Object(__x), V::Object(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .all(|(__k, __v)| __y.get(__k).is_some_and(|__w| __xlate_value_eq(__v, __w)))
        }
        _ => false,
    }
}
fn __xlate_value_order(
    __op: &str,
    __a: &serde_json::Value,
    __b: &serde_json::Value,
) -> Option<std::cmp::Ordering> {
    use serde_json::Value as V;
    if let (Some(__x), Some(__y)) = (__xlate_value_as_int(__a), __xlate_value_as_int(__b)) {
        return Some(__x.cmp(&__y));
    }
    if let (Some(__x), Some(__y)) = (__xlate_value_as_float(__a), __xlate_value_as_float(__b)) {
        return __x.partial_cmp(&__y);
    }
    match (__a, __b) {
        (V::String(__x), V::String(__y)) => Some(__x.cmp(__y)),
        (V::Array(__x), V::Array(__y)) => {
            for (__u, __v) in __x.iter().zip(__y.iter()) {
                if !__xlate_value_eq(__u, __v) {
                    return __xlate_value_order(__op, __u, __v);
                }
            }
            Some(__x.len().cmp(&__y.len()))
        }
        _ => None,
    }
}
fn __xlate_value_compare(__op: &str, __a: &serde_json::Value, __b: &serde_json::Value) -> bool {
    use serde_json::Value as V;
    match __op {
        "==" => return __xlate_value_eq(__a, __b),
        "!=" => return !__xlate_value_eq(__a, __b),
        "is" | "is-not" | "is not" => {
            // Only the singletons are identity-provable in
            // the Value model; callers restrict to those.
            let __same = matches!(
                (__a, __b),
                (V::Null, V::Null)
                    | (V::Bool(true), V::Bool(true))
                    | (V::Bool(false), V::Bool(false))
            );
            return if __op == "is" { __same } else { !__same };
        }
        "in" | "not-in" | "not in" => {
            let __found = match __b {
                V::Object(__o) => match __a {
                    V::String(__k) => __o.contains_key(__k),
                    _ => false,
                },
                V::Array(__xs) => __xs.iter().any(|__x| __xlate_value_eq(__a, __x)),
                V::String(__s) => match __a {
                    V::String(__needle) => __s.contains(__needle.as_str()),
                    _ => __xlate_raise(
                        "TypeError",
                        format!(
                            "'in <string>' requires string as left operand, not {}",
                            __xlate_value_type_name(__a)
                        ),
                    ),
                },
                _ => __xlate_raise(
                    "TypeError",
                    format!(
                        "argument of type '{}' is not iterable",
                        __xlate_value_type_name(__b)
                    ),
                ),
            };
            return if __op == "in" { __found } else { !__found };
        }
        _ => {}
    }
    match __xlate_value_order(__op, __a, __b) {
        Some(__ord) => match __op {
            "<" => __ord == std::cmp::Ordering::Less,
            "<=" => __ord != std::cmp::Ordering::Greater,
            ">" => __ord == std::cmp::Ordering::Greater,
            ">=" => __ord != std::cmp::Ordering::Less,
            _ => unreachable!(),
        },
        None => __xlate_raise(
            "TypeError",
            format!(
                "'{}' not supported between instances of '{}' and '{}'",
                __op,
                __xlate_value_type_name(__a),
                __xlate_value_type_name(__b)
            ),
        ),
    }
}
fn __xlate_value_delete(__v: &mut serde_json::Value, __key: &serde_json::Value) {
    use serde_json::Value as V;
    match __v {
        V::Object(__o) => match __key {
            V::String(__k) => {
                if __o.shift_remove(__k).is_none() {
                    __xlate_raise("KeyError", format!("'{}'", __k));
                }
            }
            V::Array(_) => __xlate_raise("TypeError", "unhashable type: 'list'".to_string()),
            V::Object(_) => __xlate_raise("TypeError", "unhashable type: 'dict'".to_string()),
            _ => {
                // JSON object keys are strings; a non-string
                // key cannot be present.
                __xlate_raise(
                    "KeyError",
                    match __key {
                        V::Null => "None".to_string(),
                        V::Bool(__b) => if *__b { "True" } else { "False" }.to_string(),
                        V::Number(__n) => __n.to_string(),
                        _ => unreachable!(),
                    },
                );
            }
        },
        V::Array(__xs) => {
            let Some(__i) = __xlate_value_as_int(__key) else {
                __xlate_raise(
                    "TypeError",
                    format!(
                        "list indices must be integers or slices, not {}",
                        __xlate_value_type_name(__key)
                    ),
                );
            };
            let __n = __xs.len() as i128;
            let __j = if __i < 0 { __i + __n } else { __i };
            if __j < 0 || __j >= __n {
                __xlate_raise(
                    "IndexError",
                    "list assignment index out of range".to_string(),
                );
            }
            __xs.remove(__j as usize);
        }
        _ => __xlate_raise(
            "TypeError",
            format!(
                "'{}' object doesn't support item deletion",
                __xlate_value_type_name(__v)
            ),
        ),
    }
}
fn __xlate_pyformat_value(__v: &serde_json::Value, __spec: &str) -> String {
    use serde_json::Value as V;
    match __v {
        V::Bool(__b) => __xlate_pyformat_i64(if *__b { 1 } else { 0 }, __spec),
        V::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __xlate_pyformat_i64(__i, __spec)
            } else if let Some(__u) = __n.as_u64() {
                __xlate_pyformat_i64(__u as i64, __spec)
            } else {
                __xlate_pyformat_f64(__n.as_f64().unwrap_or(0.0), __spec)
            }
        }
        V::String(__s) => {
            if __spec.contains(',') {
                __xlate_raise("ValueError", "Cannot specify ',' with 's'.".to_string());
            }
            __xlate_pyformat_str(__s, __spec)
        }
        _ => __xlate_raise(
            "TypeError",
            format!(
                "unsupported format string passed to {}.__format__",
                __xlate_value_type_name(__v)
            ),
        ),
    }
}
fn __xlate_value_percent_format(__fmt: &str, __arg: &serde_json::Value) -> String {
    use serde_json::Value as V;
    // CPython printf-style formatting over the Value model:
    // %s/%r/%d/%i/%f/%g/%e/%x/%X/%o/%c/%% with flags, width
    // and precision, positional tuple (Array) or mapping
    // (Object) arguments.
    let __args: Vec<V> = match __arg {
        V::Array(__xs) => __xs.clone(),
        _ => vec![__arg.clone()],
    };
    let __chars: Vec<char> = __fmt.chars().collect();
    let mut __out = String::new();
    let mut __i = 0usize;
    let mut __next = 0usize;
    let mut __used_mapping = false;
    while __i < __chars.len() {
        if __chars[__i] != '%' {
            __out.push(__chars[__i]);
            __i += 1;
            continue;
        }
        let __start = __i;
        __i += 1;
        if __i >= __chars.len() {
            __xlate_raise("ValueError", "incomplete format".to_string());
        }
        if __chars[__i] == '%' {
            __out.push('%');
            __i += 1;
            continue;
        }
        let mut __key: Option<String> = None;
        if __chars[__i] == '(' {
            let mut __k = String::new();
            __i += 1;
            while __i < __chars.len() && __chars[__i] != ')' {
                __k.push(__chars[__i]);
                __i += 1;
            }
            if __i >= __chars.len() {
                __xlate_raise("ValueError", "incomplete format key".to_string());
            }
            __i += 1;
            __used_mapping = true;
            __key = Some(__k);
        }
        let mut __flags = String::new();
        while __i < __chars.len() && matches!(__chars[__i], '#' | '0' | '-' | ' ' | '+') {
            __flags.push(__chars[__i]);
            __i += 1;
        }
        let mut __width = String::new();
        while __i < __chars.len() && __chars[__i].is_ascii_digit() {
            __width.push(__chars[__i]);
            __i += 1;
        }
        let mut __prec: Option<String> = None;
        if __i < __chars.len() && __chars[__i] == '.' {
            __i += 1;
            let mut __p = String::new();
            while __i < __chars.len() && __chars[__i].is_ascii_digit() {
                __p.push(__chars[__i]);
                __i += 1;
            }
            __prec = Some(__p);
        }
        if __i >= __chars.len() {
            __xlate_raise("ValueError", "incomplete format".to_string());
        }
        let __ty = __chars[__i];
        __i += 1;
        if !matches!(
            __ty,
            's' | 'r'
                | 'd'
                | 'i'
                | 'u'
                | 'f'
                | 'F'
                | 'g'
                | 'G'
                | 'e'
                | 'E'
                | 'x'
                | 'X'
                | 'o'
                | 'c'
                | 'a'
        ) {
            __xlate_raise(
                "ValueError",
                format!(
                    "unsupported format character '{}' (0x{:x}) at index {}",
                    __ty,
                    __ty as u32,
                    __start + 1
                ),
            );
        }
        let __val: V = if let Some(__k) = &__key {
            match __arg {
                V::Object(__o) => match __o.get(__k) {
                    Some(__v) => __v.clone(),
                    None => __xlate_raise("KeyError", format!("'{}'", __k)),
                },
                _ => __xlate_raise("TypeError", "format requires a mapping".to_string()),
            }
        } else {
            if __next >= __args.len() {
                __xlate_raise(
                    "TypeError",
                    "not enough arguments for format string".to_string(),
                );
            }
            let __v = __args[__next].clone();
            __next += 1;
            __v
        };
        // Translate to a format-spec for the pyformat helpers.
        let __align_left = __flags.contains('-');
        let __zero = __flags.contains('0') && !__align_left;
        let __sign = if __flags.contains('+') {
            "+"
        } else if __flags.contains(' ') {
            " "
        } else {
            ""
        };
        let __body = match __ty {
            's' | 'r' | 'a' => {
                let __text = __xlate_value_str(&__val);
                let __text = match __prec {
                    Some(__p) => {
                        let __n: usize = __p.parse().unwrap_or(0);
                        __text.chars().take(__n).collect::<String>()
                    }
                    None => __text,
                };
                let __spec = format!("{}{}{}", if __align_left { "<" } else { ">" }, __width, "");
                __xlate_pyformat_str(&__text, &__spec)
            }
            'c' => {
                let __ch = match &__val {
                    V::String(__s) if __s.chars().count() == 1 => __s.chars().next().unwrap(),
                    _ => match __xlate_value_as_int(&__val) {
                        Some(__n) => char::from_u32(__n as u32).unwrap_or('\u{fffd}'),
                        None => __xlate_raise("TypeError", "%c requires int or char".to_string()),
                    },
                };
                let __spec = format!("{}{}", if __align_left { "<" } else { ">" }, __width);
                __xlate_pyformat_str(&__ch.to_string(), &__spec)
            }
            'd' | 'i' | 'u' => {
                let Some(__n) = __xlate_value_as_int(&__val)
                    .or_else(|| __xlate_value_as_float(&__val).map(|__f| __f as i128))
                else {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "%{} format: a real number is required, not {}",
                            __ty,
                            __xlate_value_type_name(&__val)
                        ),
                    );
                };
                let __spec = format!(
                    "{}{}{}{}{}d",
                    if __align_left { "<" } else { "" },
                    __sign,
                    if __zero { "0" } else { "" },
                    __width,
                    __prec.map(|__p| format!(".{}", __p)).unwrap_or_default()
                );
                __xlate_pyformat_i64(__n as i64, &__spec)
            }
            'x' | 'X' | 'o' => {
                let Some(__n) = __xlate_value_as_int(&__val) else {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "%{} format: an integer is required, not {}",
                            __ty,
                            __xlate_value_type_name(&__val)
                        ),
                    );
                };
                let __digits = if __ty == 'o' {
                    format!("{:o}", __n)
                } else if __ty == 'x' {
                    format!("{:x}", __n)
                } else {
                    format!("{:X}", __n)
                };
                let __prefix = if __flags.contains('#') {
                    match __ty {
                        'o' => "0o",
                        'x' => "0x",
                        _ => "0X",
                    }
                } else {
                    ""
                };
                let __spec = format!(
                    "{}{}{}",
                    if __align_left { "<" } else { ">" },
                    if __zero { "0" } else { "" },
                    __width
                );
                // Zero padding goes after the prefix in CPython;
                // the pad helper handles sign only, so pad the
                // digit part and re-attach the prefix.
                if __zero && !__width.is_empty() {
                    let __w: usize = __width.parse().unwrap_or(0);
                    let __inner = __w.saturating_sub(__prefix.len());
                    let __spec2 = format!("0{}d", __inner);
                    let __padded =
                        __xlate_pyformat_i64(__digits.parse::<i64>().unwrap_or(0), &__spec2);
                    // __digits may contain a-f; re-pad manually.
                    let __padded = if __digits.chars().all(|__c| __c.is_ascii_digit()) {
                        __padded
                    } else if __digits.len() < __inner {
                        format!("{}{}", "0".repeat(__inner - __digits.len()), __digits)
                    } else {
                        __digits.clone()
                    };
                    format!("{}{}", __prefix, __padded)
                } else {
                    __xlate_pyformat_str(&format!("{}{}", __prefix, __digits), &__spec)
                }
            }
            _ => {
                let Some(__f) = __xlate_value_as_float(&__val) else {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "must be real number, not {}",
                            __xlate_value_type_name(&__val)
                        ),
                    );
                };
                let __spec = format!(
                    "{}{}{}{}{}{}",
                    if __align_left { "<" } else { "" },
                    __sign,
                    if __zero { "0" } else { "" },
                    __width,
                    __prec
                        .map(|__p| format!(".{}", __p))
                        .unwrap_or_else(|| ".6".to_string()),
                    __ty
                );
                __xlate_pyformat_f64(__f, &__spec)
            }
        };
        __out.push_str(&__body);
    }
    if !__used_mapping && __next < __args.len() && matches!(__arg, V::Array(_)) {
        __xlate_raise(
            "TypeError",
            "not all arguments converted during string formatting".to_string(),
        );
    }
    __out
}
fn __xlate_value_str(__v: &serde_json::Value) -> String {
    use serde_json::Value as V;
    match __v {
        V::Null => "None".to_string(),
        V::Bool(__b) => if *__b { "True" } else { "False" }.to_string(),
        V::Number(__n) => {
            if let Some(__f) = __n.as_f64().filter(|_| __n.is_f64()) {
                __xlate_fmt_f64(__f)
            } else {
                __n.to_string()
            }
        }
        V::String(__s) => __s.clone(),
        V::Array(__xs) => format!(
            "[{}]",
            __xs.iter()
                .map(__xlate_value_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        V::Object(__o) => format!(
            "{{{}}}",
            __o.iter()
                .map(|(__k, __x)| format!(
                    "{}: {}",
                    __xlate_value_repr(&V::String(__k.clone())),
                    __xlate_value_repr(__x)
                ))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}
fn __xlate_value_repr(__v: &serde_json::Value) -> String {
    use serde_json::Value as V;
    match __v {
        V::String(__s) => {
            let mut __out = String::from("'");
            for __c in __s.chars() {
                match __c {
                    '\\' => __out.push_str("\\\\"),
                    '\'' => __out.push_str("\\'"),
                    '\n' => __out.push_str("\\n"),
                    '\r' => __out.push_str("\\r"),
                    '\t' => __out.push_str("\\t"),
                    _ => __out.push(__c),
                }
            }
            __out.push('\'');
            __out
        }
        _ => __xlate_value_str(__v),
    }
}

fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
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
fn __str_of(v: &serde_json::Value) -> String {
    __xlate_value_str(v)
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
fn __xlate_slice_value(
    __v: &serde_json::Value,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> serde_json::Value {
    match __v {
        serde_json::Value::Array(__a) => serde_json::Value::Array(
            __xlate_slice_indices(__a.len() as i64, __lo, __hi, __step)
                .into_iter()
                .map(|__i| __a[__i].clone())
                .collect(),
        ),
        serde_json::Value::String(__s) => {
            serde_json::Value::String(__xlate_slice_str(__s, __lo, __hi, __step))
        }
        _ => __xlate_raise(
            "TypeError",
            "value is not subscriptable with a slice".to_string(),
        ),
    }
}
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
}
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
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
struct __XlateLock {
    state: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new(false),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while *g {
            g = self.cv.wait(g).unwrap();
        }
        *g = true;
        true
    }
    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        if !*g {
            __xlate_raise("RuntimeError", "release unlocked lock".to_string());
        }
        *g = false;
        self.cv.notify_one();
    }
    fn locked(&self) -> bool {
        *self.state.lock().unwrap()
    }
}
struct __XlateRLock {
    state: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    cv: std::sync::Condvar,
}
impl __XlateRLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new((None, 0)),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        loop {
            match g.0 {
                None => {
                    *g = (Some(me), 1);
                    return true;
                }
                Some(owner) if owner == me => {
                    g.1 += 1;
                    return true;
                }
                _ => {
                    g = self.cv.wait(g).unwrap();
                }
            }
        }
    }
    fn release(&self) {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        if g.0 != Some(me) {
            __xlate_raise(
                "RuntimeError",
                "cannot release un-acquired lock".to_string(),
            );
        }
        g.1 -= 1;
        if g.1 == 0 {
            g.0 = None;
            self.cv.notify_one();
        }
    }
    fn locked(&self) -> bool {
        self.state.lock().unwrap().0.is_some()
    }
    fn _is_owned(&self) -> bool {
        self.state.lock().unwrap().0 == Some(std::thread::current().id())
    }
}
struct __XlateLockGuard {
    lock: std::sync::Arc<__XlateLock>,
}
impl Drop for __XlateLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
struct __XlateRLockGuard {
    lock: std::sync::Arc<__XlateRLock>,
}
impl Drop for __XlateRLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct __XlateTimedelta {
    pub total_us: i128,
}
impl __XlateTimedelta {
    pub fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self {
            total_us: (days as i128) * 86_400_000_000
                + (seconds as i128) * 1_000_000
                + (microseconds as i128),
        }
    }
    pub fn from_parts(
        days: i64,
        seconds: i64,
        microseconds: i64,
        milliseconds: i64,
        minutes: i64,
        hours: i64,
        weeks: i64,
    ) -> Self {
        Self {
            total_us: (weeks as i128) * 604_800_000_000
                + (days as i128) * 86_400_000_000
                + (hours as i128) * 3_600_000_000
                + (minutes as i128) * 60_000_000
                + (seconds as i128) * 1_000_000
                + (milliseconds as i128) * 1_000
                + (microseconds as i128),
        }
    }
    pub fn from_parts_f64(
        days: f64,
        seconds: f64,
        microseconds: f64,
        milliseconds: f64,
        minutes: f64,
        hours: f64,
        weeks: f64,
    ) -> Self {
        let total_us = weeks * 604_800_000_000.0
            + days * 86_400_000_000.0
            + hours * 3_600_000_000.0
            + minutes * 60_000_000.0
            + seconds * 1_000_000.0
            + milliseconds * 1_000.0
            + microseconds;
        if !total_us.is_finite() || total_us.abs() > 86_400_000_000_000_000.0 {
            __xlate_raise(
                "OverflowError",
                "days=999999999; seconds=0; microseconds=0".to_string(),
            );
        }
        Self {
            total_us: total_us.round_ties_even() as i128,
        }
    }
    pub fn total_seconds(&self) -> f64 {
        (self.total_us as f64) / 1_000_000.0
    }
    pub fn days(&self) -> i64 {
        self.total_us.div_euclid(86_400_000_000) as i64
    }
    pub fn seconds(&self) -> i64 {
        (self.total_us.rem_euclid(86_400_000_000) / 1_000_000) as i64
    }
    pub fn microseconds(&self) -> i64 {
        (self.total_us.rem_euclid(1_000_000)) as i64
    }
}
impl std::ops::Add for __XlateTimedelta {
    type Output = Self;
    fn add(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us + rhs.total_us,
        }
    }
}
impl std::ops::Sub for __XlateTimedelta {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self {
        Self {
            total_us: self.total_us - rhs.total_us,
        }
    }
}
impl std::ops::Neg for __XlateTimedelta {
    type Output = Self;
    fn neg(self) -> Self {
        Self {
            total_us: -self.total_us,
        }
    }
}
impl std::fmt::Display for __XlateTimedelta {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let d = self.total_us.div_euclid(86_400_000_000);
        let rem = self.total_us.rem_euclid(86_400_000_000);
        let secs = rem / 1_000_000;
        let us = rem % 1_000_000;
        let hh = secs / 3600;
        let mm = (secs % 3600) / 60;
        let ss = secs % 60;
        if d != 0 {
            let unit = if d == 1 || d == -1 { "day" } else { "days" };
            if us != 0 {
                write!(f, "{} {}, {}:{:02}:{:02}.{:06}", d, unit, hh, mm, ss, us)
            } else {
                write!(f, "{} {}, {}:{:02}:{:02}", d, unit, hh, mm, ss)
            }
        } else if us != 0 {
            write!(f, "{}:{:02}:{:02}.{:06}", hh, mm, ss, us)
        } else {
            write!(f, "{}:{:02}:{:02}", hh, mm, ss)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct __XlateDate {
    pub year: i64,
    pub month: i64,
    pub day: i64,
}
impl __XlateDate {
    pub fn new(year: i64, month: i64, day: i64) -> Self {
        if year < 1 || year > 9999 || month < 1 || month > 12 {
            __xlate_raise("ValueError", "date out of range".to_string());
        }
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match month {
            1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
            4 | 6 | 9 | 11 => 30,
            2 => {
                if leap {
                    29
                } else {
                    28
                }
            }
            _ => 0,
        };
        if day < 1 || day > dim {
            __xlate_raise("ValueError", "day is out of range for month".to_string());
        }
        Self { year, month, day }
    }
    pub fn isoformat(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    pub fn strftime(&self, fmt: &str) -> String {
        __XlateDatetime::new(self.year, self.month, self.day, 0, 0, 0, 0, None).strftime(fmt)
    }
    pub fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    pub fn from_ordinal(ord: i64) -> Self {
        if ord < 1 || ord > 3652059 {
            __xlate_raise("OverflowError", "date value out of range".to_string());
        }
        let z = ord + 305;
        let era = z.div_euclid(146097);
        let doe = z - era * 146097;
        let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365;
        let y = yoe + era * 400;
        let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
        let mp = (5 * doy + 2) / 153;
        let d = doy - (153 * mp + 2) / 5 + 1;
        let m = mp + if mp < 10 { 3 } else { -9 };
        let y = y + if m <= 2 { 1 } else { 0 };
        Self {
            year: y,
            month: m,
            day: d,
        }
    }
}
impl std::ops::Sub<__XlateDate> for __XlateDate {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDate) -> __XlateTimedelta {
        __XlateTimedelta::new(self.to_ordinal() - rhs.to_ordinal(), 0, 0)
    }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() + rhs.days())
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDate {
        __XlateDate::from_ordinal(self.to_ordinal() - rhs.days())
    }
}
impl std::fmt::Display for __XlateDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct __XlateTimezone {
    pub offset_min: i64,
}
impl __XlateTimezone {
    pub fn utc() -> Self {
        Self { offset_min: 0 }
    }
    pub fn from_timedelta(td: __XlateTimedelta) -> Self {
        let mins = (td.total_us / 60_000_000) as i64;
        if mins <= -1440 || mins >= 1440 {
            __xlate_raise("ValueError", "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24)".to_string());
        }
        Self { offset_min: mins }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct __XlateDatetime {
    pub date: __XlateDate,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub microsecond: i64,
    pub offset_min: Option<i64>,
}
impl __XlateDatetime {
    pub fn new(
        year: i64,
        month: i64,
        day: i64,
        hour: i64,
        minute: i64,
        second: i64,
        microsecond: i64,
        tz: Option<__XlateTimezone>,
    ) -> Self {
        if !(0..24).contains(&hour)
            || !(0..60).contains(&minute)
            || !(0..60).contains(&second)
            || !(0..1_000_000).contains(&microsecond)
        {
            __xlate_raise("ValueError", "datetime component out of range".to_string());
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour,
            minute,
            second,
            microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    pub fn isoformat(&self) -> String {
        let base = format!(
            "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}",
            self.date.year, self.date.month, self.date.day, self.hour, self.minute, self.second
        );
        let base = if self.microsecond != 0 {
            format!("{}.{:06}", base, self.microsecond)
        } else {
            base
        };
        match self.offset_min {
            Some(off) => {
                let sign = if off < 0 { '-' } else { '+' };
                let a = off.abs();
                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)
            }
            None => base,
        }
    }
    pub fn isoformat_sep_timespec(&self, sep: &str, timespec: &str) -> String {
        let time = match timespec {
            "hours" => format!("{:02}", self.hour),

            "minutes" => format!("{:02}:{:02}", self.hour, self.minute),

            "seconds" => format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second),

            "milliseconds" => format!(
                "{:02}:{:02}:{:02}.{:03}",
                self.hour,
                self.minute,
                self.second,
                self.microsecond / 1000
            ),

            "microseconds" => format!(
                "{:02}:{:02}:{:02}.{:06}",
                self.hour, self.minute, self.second, self.microsecond
            ),

            "auto" => {
                if self.microsecond != 0 {
                    format!(
                        "{:02}:{:02}:{:02}.{:06}",
                        self.hour, self.minute, self.second, self.microsecond
                    )
                } else {
                    format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)
                }
            }

            _ => __xlate_raise(
                "ValueError",
                format!("Unknown timespec value: {}", timespec),
            ),
        };

        let base = format!(
            "{:04}-{:02}-{:02}{}{}",
            self.date.year, self.date.month, self.date.day, sep, time
        );

        match self.offset_min {
            Some(off) => {
                let sign = if off < 0 { '-' } else { '+' };

                let a = off.abs();

                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)
            }

            None => base,
        }
    }

    pub fn date(&self) -> __XlateDate {
        self.date
    }
    pub fn timestamp(&self) -> f64 {
        let days = self.date.to_ordinal() - 719163;
        let secs = days * 86400 + self.hour * 3600 + self.minute * 60 + self.second;
        let off = self.offset_min.unwrap_or(0) * 60;
        (secs - off) as f64 + (self.microsecond as f64) / 1_000_000.0
    }
    pub fn from_timestamp(ts: f64, tz: Option<__XlateTimezone>) -> Self {
        let off = tz.map(|t| t.offset_min).unwrap_or(0);
        let total = ts + (off * 60) as f64;
        let days = total.div_euclid(86400.0) as i64;
        let rem = total.rem_euclid(86400.0);
        let date = __XlateDate::from_ordinal(days + 719163);
        let hour = (rem / 3600.0) as i64;
        let minute = ((rem % 3600.0) / 60.0) as i64;
        let second = (rem % 60.0) as i64;
        let microsecond = ((rem.fract()) * 1_000_000.0).round() as i64 % 1_000_000;
        Self {
            date,
            hour,
            minute,
            second,
            microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    pub fn now(tz: Option<__XlateTimezone>) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self::from_timestamp(ts, tz.or(Some(__XlateTimezone::utc())))
    }
    pub fn fromisoformat(s: &str) -> Self {
        let bad =
            || -> ! { __xlate_raise("ValueError", format!("Invalid isoformat string: '{}'", s)) };
        let t = s.trim();
        let (date_part, rest) = match t.split_once(|c| c == 'T' || c == ' ') {
            Some((d, r)) => (d, Some(r)),
            None => (t, None),
        };
        let dp: Vec<&str> = date_part.split('-').collect();
        if dp.len() != 3 {
            bad();
        }
        let year: i64 = dp[0].parse().unwrap_or_else(|_| bad());
        let month: i64 = dp[1].parse().unwrap_or_else(|_| bad());
        let day: i64 = dp[2].parse().unwrap_or_else(|_| bad());
        let (mut hour, mut minute, mut second, mut microsecond) = (0i64, 0i64, 0i64, 0i64);
        let mut offset_min: Option<i64> = None;
        if let Some(rest) = rest {
            let mut time_part = rest;
            if let Some(stripped) = time_part.strip_suffix('Z') {
                offset_min = Some(0);
                time_part = stripped;
            } else if let Some(pos) = time_part.rfind(|c| c == '+' || c == '-') {
                if pos > 0 {
                    let (tp, off) = time_part.split_at(pos);
                    let sign = if off.starts_with('-') { -1 } else { 1 };
                    let off = &off[1..];
                    let parts: Vec<&str> = off.split(':').collect();
                    let oh: i64 = parts[0].parse().unwrap_or_else(|_| bad());
                    let om: i64 = if parts.len() > 1 {
                        parts[1].parse().unwrap_or_else(|_| bad())
                    } else {
                        0
                    };
                    offset_min = Some(sign * (oh * 60 + om));
                    time_part = tp;
                }
            }
            let tp: Vec<&str> = time_part.split(':').collect();
            if tp.len() < 2 || tp.len() > 3 {
                bad();
            }
            hour = tp[0].parse().unwrap_or_else(|_| bad());
            minute = tp[1].parse().unwrap_or_else(|_| bad());
            if tp.len() == 3 {
                let (sec, frac) = match tp[2].split_once('.') {
                    Some((a, b)) => (a, Some(b)),
                    None => (tp[2], None),
                };
                second = sec.parse().unwrap_or_else(|_| bad());
                if let Some(frac) = frac {
                    let mut f = frac.to_string();
                    while f.len() < 6 {
                        f.push('0');
                    }
                    microsecond = f[..6].parse().unwrap_or_else(|_| bad());
                }
            }
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour,
            minute,
            second,
            microsecond,
            offset_min,
        }
    }
    pub fn replace_tzinfo(&self, tz: Option<__XlateTimezone>) -> Self {
        let mut out = *self;
        out.offset_min = tz.map(|t| t.offset_min);
        out
    }
    pub fn astimezone(&self, tz: __XlateTimezone) -> Self {
        let ts = self.timestamp();
        Self::from_timestamp(ts, Some(tz))
    }
    pub fn strftime(&self, fmt: &str) -> String {
        let mut out = String::new();
        let mut chars = fmt.chars();
        while let Some(c) = chars.next() {
            if c != '%' {
                out.push(c);
                continue;
            }
            match chars.next() {
                Some('Y') => out.push_str(&format!("{:04}", self.date.year)),
                Some('m') => out.push_str(&format!("{:02}", self.date.month)),
                Some('d') => out.push_str(&format!("{:02}", self.date.day)),
                Some('H') => out.push_str(&format!("{:02}", self.hour)),
                Some('M') => out.push_str(&format!("{:02}", self.minute)),
                Some('S') => out.push_str(&format!("{:02}", self.second)),
                Some('f') => out.push_str(&format!("{:06}", self.microsecond)),
                Some('z') => {
                    if let Some(off) = self.offset_min {
                        let sign = if off < 0 { '-' } else { '+' };
                        let a = off.abs();
                        out.push_str(&format!("{}{:02}{:02}", sign, a / 60, a % 60));
                    }
                }
                Some('%') => out.push('%'),
                Some(other) => {
                    out.push('%');
                    out.push(other);
                }
                None => out.push('%'),
            }
        }
        out
    }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn add(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() + rhs.total_seconds();
        Self::from_timestamp(
            ts,
            self.offset_min.map(|o| __XlateTimezone { offset_min: o }),
        )
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn sub(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() - rhs.total_seconds();
        Self::from_timestamp(
            ts,
            self.offset_min.map(|o| __XlateTimezone { offset_min: o }),
        )
    }
}
impl std::ops::Sub<__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta {
        let diff_us = ((self.timestamp() - rhs.timestamp()) * 1_000_000.0).round() as i128;
        __XlateTimedelta { total_us: diff_us }
    }
}
impl std::ops::Add<__XlateTimedelta> for &__XlateDatetime {
    type Output = __XlateDatetime;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDatetime {
        *self + rhs
    }
}
impl std::ops::Sub<__XlateTimedelta> for &__XlateDatetime {
    type Output = __XlateDatetime;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDatetime {
        *self - rhs
    }
}
impl std::ops::Sub<__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta {
        *self - rhs
    }
}
impl std::ops::Sub<&__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta {
        self - *rhs
    }
}
impl std::ops::Sub<&__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta {
        *self - *rhs
    }
}
impl std::fmt::Display for __XlateDatetime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.isoformat().replace('T', " "))
    }
}

#[derive(Clone, Debug)]
struct __XlateCompletedProcess {
    returncode: i64,
    stdout: String,
    stderr: String,
}
#[derive(Clone, Debug)]
struct __XlateCompletedProcessNone {
    returncode: i64,
    stdout: Option<String>,
    stderr: Option<String>,
}
fn __xlate_subprocess_io_err(__e: std::io::Error) -> ! {
    match __e.kind() {
        std::io::ErrorKind::NotFound => __xlate_raise("FileNotFoundError", __e.to_string()),
        std::io::ErrorKind::PermissionDenied => __xlate_raise("PermissionError", __e.to_string()),
        _ => __xlate_raise("OSError", __e.to_string()),
    }
}
#[allow(dead_code)]
fn __xlate_subprocess_run(
    __args: &[String],
    __capture: bool,
    __check: bool,
    __cwd: Option<&str>,
    __timeout: Option<f64>,
    __env: Option<&std::collections::HashMap<String, String>>,
    __input: Option<String>,
) -> __XlateCompletedProcess {
    use std::io::{Read, Write};
    if __args.is_empty() {
        __xlate_raise("ValueError", "empty command".to_string());
    }
    let mut __cmd = std::process::Command::new(&__args[0]);
    __cmd.args(&__args[1..]);
    if let Some(__d) = __cwd {
        __cmd.current_dir(__d);
    }
    if let Some(__env) = __env {
        __cmd.env_clear();
        __cmd.envs(__env.iter());
    }
    if __input.is_some() {
        __cmd.stdin(std::process::Stdio::piped());
    }
    if __capture {
        __cmd.stdout(std::process::Stdio::piped());
        __cmd.stderr(std::process::Stdio::piped());
    }
    let mut __child = __cmd
        .spawn()
        .unwrap_or_else(|__e| __xlate_subprocess_io_err(__e));
    if let Some(__data) = __input {
        if let Some(mut __stdin) = __child.stdin.take() {
            let _ = __stdin.write_all(__data.as_bytes());
        }
    }
    // Drain pipes concurrently: waiting first would deadlock
    // once output exceeds the pipe buffer.
    let __out_thread = __child.stdout.take().map(|mut __so| {
        std::thread::spawn(move || {
            let mut __buf = Vec::new();
            let _ = __so.read_to_end(&mut __buf);
            __buf
        })
    });
    let __err_thread = __child.stderr.take().map(|mut __se| {
        std::thread::spawn(move || {
            let mut __buf = Vec::new();
            let _ = __se.read_to_end(&mut __buf);
            __buf
        })
    });
    let __deadline = __timeout
        .map(|__t| std::time::Instant::now() + std::time::Duration::from_secs_f64(__t.max(0.0)));
    let __status = loop {
        match __child.try_wait() {
            Ok(Some(__s)) => break __s,
            Ok(None) => {
                if let Some(__dl) = __deadline {
                    if std::time::Instant::now() >= __dl {
                        let _ = __child.kill();
                        let _ = __child.wait();
                        __xlate_raise(
                            "TimeoutExpired",
                            format!(
                                "Command '{}' timed out after {} seconds",
                                __args.join(" "),
                                __timeout.unwrap_or(0.0)
                            ),
                        );
                    }
                }
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Err(__e) => __xlate_subprocess_io_err(__e),
        }
    };
    let __rc = __status.code().unwrap_or(-1) as i64;
    let __out = __out_thread
        .and_then(|__t| __t.join().ok())
        .map(|__buf| String::from_utf8_lossy(&__buf).into_owned())
        .unwrap_or_default();
    let __err = __err_thread
        .and_then(|__t| __t.join().ok())
        .map(|__buf| String::from_utf8_lossy(&__buf).into_owned())
        .unwrap_or_default();
    if __check && __rc != 0 {
        __xlate_raise(
            "CalledProcessError",
            format!("Command returned non-zero exit status {}", __rc),
        );
    }
    __XlateCompletedProcess {
        returncode: __rc,
        stdout: __out,
        stderr: __err,
    }
}
#[allow(dead_code)]
fn __xlate_subprocess_run_uncaptured(
    __args: &[String],
    __check: bool,
    __cwd: Option<&str>,
    __timeout: Option<f64>,
    __env: Option<&std::collections::HashMap<String, String>>,
    __input: Option<String>,
) -> __XlateCompletedProcessNone {
    let __r = __xlate_subprocess_run(__args, false, __check, __cwd, __timeout, __env, __input);
    __XlateCompletedProcessNone {
        returncode: __r.returncode,
        stdout: None,
        stderr: None,
    }
}

fn __xlate_splitlines(__s: &str) -> Vec<String> {
    let mut __out: Vec<String> = Vec::new();
    let mut __cur = String::new();
    let mut __chars = __s.chars().peekable();
    while let Some(__c) = __chars.next() {
        match __c {
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => {
                __out.push(std::mem::take(&mut __cur));
            }
            '\r' => {
                if __chars.peek() == Some(&'\n') {
                    __chars.next();
                }
                __out.push(std::mem::take(&mut __cur));
            }
            _ => __cur.push(__c),
        }
    }
    if !__cur.is_empty() {
        __out.push(__cur);
    }
    __out
}
fn __xlate_str_find(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return 0;
    }
    match __s.find(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_rfind(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64;
    }
    match __s.rfind(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_count(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64 + 1;
    }
    __s.matches(__sub).count() as i64
}
fn __xlate_str_pad(__s: &str, __width: i64, __fill: &str, __mode: &str) -> String {
    let __fill_c = __fill.chars().next().unwrap_or(' ');
    let __len = __s.chars().count() as i64;
    if __width <= __len {
        return __s.to_string();
    }
    let __pad = (__width - __len) as usize;
    match __mode {
        "ljust" => format!("{}{}", __s, __fill_c.to_string().repeat(__pad)),
        "rjust" => format!("{}{}", __fill_c.to_string().repeat(__pad), __s),
        "zfill" => {
            let __sign_len = if __s.starts_with('+') || __s.starts_with('-') {
                1
            } else {
                0
            };
            format!(
                "{}{}{}",
                &__s[..__sign_len],
                "0".repeat(__pad),
                &__s[__sign_len..]
            )
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let __right = __pad - __left;
            format!(
                "{}{}{}",
                __fill_c.to_string().repeat(__left),
                __s,
                __fill_c.to_string().repeat(__right)
            )
        }
    }
}
fn __xlate_partition(__s: &str, __sep: &str, __right: bool) -> (String, String, String) {
    if __sep.is_empty() {
        __xlate_raise("ValueError", "empty separator".to_string());
    }
    let __pos = if __right {
        __s.rfind(__sep)
    } else {
        __s.find(__sep)
    };
    match __pos {
        Some(__b) => (
            __s[..__b].to_string(),
            __sep.to_string(),
            __s[__b + __sep.len()..].to_string(),
        ),
        None => {
            if __right {
                (String::new(), String::new(), __s.to_string())
            } else {
                (__s.to_string(), String::new(), String::new())
            }
        }
    }
}
fn __xlate_casefold(__s: &str) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '\u{df}' | '\u{1e9e}' => __out.push_str("ss"),
            '\u{fb00}' => __out.push_str("ff"),
            '\u{fb01}' => __out.push_str("fi"),
            '\u{fb02}' => __out.push_str("fl"),
            '\u{fb03}' => __out.push_str("ffi"),
            '\u{fb04}' => __out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => __out.push_str("st"),
            _ => __out.extend(__c.to_lowercase()),
        }
    }
    __out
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
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
    }
}
fn __xlate_sha256(__data: &[u8]) -> Vec<u8> {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha512(__data: &[u8]) -> Vec<u8> {
    const K: [u64; 80] = [
        0x428a2f98d728ae22,
        0x7137449123ef65cd,
        0xb5c0fbcfec4d3b2f,
        0xe9b5dba58189dbbc,
        0x3956c25bf348b538,
        0x59f111f1b605d019,
        0x923f82a4af194f9b,
        0xab1c5ed5da6d8118,
        0xd807aa98a3030242,
        0x12835b0145706fbe,
        0x243185be4ee4b28c,
        0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f,
        0x80deb1fe3b1696b1,
        0x9bdc06a725c71235,
        0xc19bf174cf692694,
        0xe49b69c19ef14ad2,
        0xefbe4786384f25e3,
        0x0fc19dc68b8cd5b5,
        0x240ca1cc77ac9c65,
        0x2de92c6f592b0275,
        0x4a7484aa6ea6e483,
        0x5cb0a9dcbd41fbd4,
        0x76f988da831153b5,
        0x983e5152ee66dfab,
        0xa831c66d2db43210,
        0xb00327c898fb213f,
        0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2,
        0xd5a79147930aa725,
        0x06ca6351e003826f,
        0x142929670a0e6e70,
        0x27b70a8546d22ffc,
        0x2e1b21385c26c926,
        0x4d2c6dfc5ac42aed,
        0x53380d139d95b3df,
        0x650a73548baf63de,
        0x766a0abb3c77b2a8,
        0x81c2c92e47edaee6,
        0x92722c851482353b,
        0xa2bfe8a14cf10364,
        0xa81a664bbc423001,
        0xc24b8b70d0f89791,
        0xc76c51a30654be30,
        0xd192e819d6ef5218,
        0xd69906245565a910,
        0xf40e35855771202a,
        0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8,
        0x1e376c085141ab53,
        0x2748774cdf8eeb99,
        0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63,
        0x4ed8aa4ae3418acb,
        0x5b9cca4f7763e373,
        0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc,
        0x78a5636f43172f60,
        0x84c87814a1f0ab72,
        0x8cc702081a6439ec,
        0x90befffa23631e28,
        0xa4506cebde82bde9,
        0xbef9a3f7b2c67915,
        0xc67178f2e372532b,
        0xca273eceea26619c,
        0xd186b8c721c0c207,
        0xeada7dd6cde0eb1e,
        0xf57d4f7fee6ed178,
        0x06f067aa72176fba,
        0x0a637dc5a2c898a6,
        0x113f9804bef90dae,
        0x1b710b35131c471b,
        0x28db77f523047d84,
        0x32caab7b40c72493,
        0x3c9ebe0a15c9bebc,
        0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6,
        0x597f299cfc657e2a,
        0x5fcb6fab3ad6faec,
        0x6c44198c4a475817,
    ];
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908,
        0xbb67ae8584caa73b,
        0x3c6ef372fe94f82b,
        0xa54ff53a5f1d36f1,
        0x510e527fade682d1,
        0x9b05688c2b3e6c1f,
        0x1f83d9abfb41bd6b,
        0x5be0cd19137e2179,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u128) * 8;
    msg.push(0x80);
    while msg.len() % 128 != 112 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(128) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            let mut b = [0u8; 8];
            b.copy_from_slice(&chunk[i * 8..i * 8 + 8]);
            w[i] = u64::from_be_bytes(b);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha1(__data: &[u8]) -> Vec<u8> {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_md5(__data: &[u8]) -> Vec<u8> {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let (mut a0, mut b0, mut c0, mut d0) =
        (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect()
}
fn __xlate_hash_digest(__algo: &str, __data: &[u8]) -> Vec<u8> {
    match __algo {
        "sha256" => __xlate_sha256(__data),
        "sha512" => __xlate_sha512(__data),
        "sha1" => __xlate_sha1(__data),
        "md5" => __xlate_md5(__data),
        _ => panic!("unsupported hash algorithm: {}", __algo),
    }
}
#[derive(Clone, Debug)]
struct __XlateHash {
    algo: String,
    data: Vec<u8>,
    precomputed: Option<Vec<u8>>,
}
impl __XlateHash {
    fn new(__algo: &str, __data: &[u8]) -> Self {
        Self {
            algo: __algo.to_string(),
            data: __data.to_vec(),
            precomputed: None,
        }
    }
    fn update(&mut self, __data: &[u8]) {
        self.data.extend_from_slice(__data);
    }
    fn digest(&self) -> Vec<u8> {
        if let Some(__d) = &self.precomputed {
            return __d.clone();
        }
        __xlate_hash_digest(&self.algo, &self.data)
    }
    fn hexdigest(&self) -> String {
        self.digest().iter().map(|b| format!("{:02x}", b)).collect()
    }
}
fn __xlate_hmac_digest(__algo: &str, __key: &[u8], __msg: &[u8]) -> Vec<u8> {
    let __block = if __algo == "sha512" { 128 } else { 64 };
    let mut __k = if __key.len() > __block {
        __xlate_hash_digest(__algo, __key)
    } else {
        __key.to_vec()
    };
    __k.resize(__block, 0);
    let __ipad: Vec<u8> = __k.iter().map(|b| b ^ 0x36).collect();
    let __opad: Vec<u8> = __k.iter().map(|b| b ^ 0x5c).collect();
    let mut __inner = __ipad;
    __inner.extend_from_slice(__msg);
    let __inner_hash = __xlate_hash_digest(__algo, &__inner);
    let mut __outer = __opad;
    __outer.extend_from_slice(&__inner_hash);
    __xlate_hash_digest(__algo, &__outer)
}
fn __xlate_b64encode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    const STD: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const URL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let __table = if __urlsafe { URL } else { STD };
    let mut __out = Vec::new();
    for __chunk in __data.chunks(3) {
        let __b = [
            __chunk[0] as u32,
            *__chunk.get(1).unwrap_or(&0) as u32,
            *__chunk.get(2).unwrap_or(&0) as u32,
        ];
        let __n = (__b[0] << 16) | (__b[1] << 8) | __b[2];
        __out.push(__table[(__n >> 18) as usize & 63]);
        __out.push(__table[(__n >> 12) as usize & 63]);
        __out.push(if __chunk.len() > 1 {
            __table[(__n >> 6) as usize & 63]
        } else {
            b'='
        });
        __out.push(if __chunk.len() > 2 {
            __table[__n as usize & 63]
        } else {
            b'='
        });
    }
    __out
}
fn __xlate_b64decode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    let __val = |__c: u8| -> Option<u32> {
        match __c {
            b'A'..=b'Z' => Some((__c - b'A') as u32),
            b'a'..=b'z' => Some((__c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((__c - b'0' + 52) as u32),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    };
    let _ = __urlsafe;
    let __clean: Vec<u8> = __data
        .iter()
        .copied()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    let mut __out = Vec::new();
    for __chunk in __clean.chunks(4) {
        let mut __vals = [0u32; 4];
        let mut __pad = 0usize;
        for (i, c) in __chunk.iter().enumerate() {
            if *c == b'=' {
                __pad += 1;
            } else {
                __vals[i] = __val(*c).unwrap_or(0);
            }
        }
        let __n = (__vals[0] << 18) | (__vals[1] << 12) | (__vals[2] << 6) | __vals[3];
        __out.push((__n >> 16) as u8);
        if __pad < 2 {
            __out.push((__n >> 8) as u8);
        }
        if __pad < 1 {
            __out.push(__n as u8);
        }
    }
    __out
}
fn __xlate_random_bytes(__n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut __buf = vec![0u8; __n];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut __buf))
        .expect("failed to read /dev/urandom");
    __buf
}
fn __xlate_uuid4() -> String {
    let mut __b = __xlate_random_bytes(16);
    __b[6] = (__b[6] & 0x0f) | 0x40;
    __b[8] = (__b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        __b[0], __b[1], __b[2], __b[3], __b[4], __b[5], __b[6], __b[7], __b[8], __b[9], __b[10],
        __b[11], __b[12], __b[13], __b[14], __b[15]
    )
}

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import re (mapped)

// import secrets (mapped)

// import shutil (mapped)

// import subprocess (mapped)

// import sys (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `urllib.parse` has no Rust mapping (code-harness/harness/web/app.py:33:0)

// UNIMPLEMENTED: import `urllib.request` has no Rust mapping (code-harness/harness/web/app.py:34:0)

// import datetime (mapped)

// UNIMPLEMENTED: import `http.server` has no Rust mapping (code-harness/harness/web/app.py:36:0)

// import pathlib (mapped)

pub use crate::code_harness::harness::agent::child_repos;

pub use crate::code_harness::harness::config::load_config;
pub use crate::code_harness::harness::config::save_config;
pub use crate::code_harness::harness::config::HarnessConfig;

pub use crate::code_harness::harness::deepai::DeepAIError;

pub use crate::code_harness::harness::web::gateway::ModelGateway;

pub use crate::code_harness::harness::web::pages::app_html;

pub use crate::code_harness::harness::web::store::Store;

pub fn __data_ROOT() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __xlate_index(
            &(std::env::current_exe()
                .unwrap()
                .ancestors()
                .skip(1)
                .map(|__p| __p.to_path_buf())
                .collect::<Vec<std::path::PathBuf>>()),
            2 as i64,
        )
    })
}

pub fn __data_SECRET_PATTERNS() -> &'static Vec<__XlatePattern> {
    static DATA: std::sync::OnceLock<Vec<__XlatePattern>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| vec![__XlatePattern::new(&format!("(?i){}", "(api[_-]?key|secret|password|access[_-]?token)\\s*[:=]\\s*['\\\"][A-Za-z0-9_\\-]{16,}['\\\"]")), __XlatePattern::new(&"-----BEGIN (RSA |EC |OPENSSH )?PRIVATE KEY-----"), __XlatePattern::new(&"\\bgh[pousr]_[A-Za-z0-9]{30,}\\b"), __XlatePattern::new(&"\\bsk-[A-Za-z0-9]{20,}\\b")])
}

pub fn project_repos(project: &Value) -> Vec<String> {
    let mut raw = (__get(&project, "github_repos")).clone();
    if __truthy(&(raw)) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Vec<String>> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Vec<String>> {
                    let mut repos = serde_json::from_str::<serde_json::Value>(&raw).unwrap();
                    if __truthy(
                        &({
                            let __v = (repos.is_array()).clone();
                            if __v {
                                repos.as_array().unwrap().clone()
                            } else {
                                serde_json::to_value(&(__v)).unwrap()
                            }
                        }),
                    ) {
                        return Some(
                            repos
                                .as_array()
                                .unwrap()
                                .clone()
                                .iter()
                                .map(|r| __str_of(&(*r)))
                                .collect::<Vec<_>>(),
                        );
                    }
                    None
                },
            ));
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
                        if __xlate_exc_matches(&__exc, "json.JSONDecodeError|TypeError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Vec<String>> { None },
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
    }
    {
        let __src: Vec<Value> = (if __truthy(&(__get(&project, "github_full_name"))) {
            {
                let __src: Vec<Value> = (vec![(project)
                    .get("github_full_name")
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("'{}'", "github_full_name"))
                    })
                    .clone()]);
                __src
                    .into_iter()
                    .map(|__x| __str_of(&(__x)))
                    .collect::<Vec<String>>()
            }
        } else {
            vec![]
        });
        __src
            .into_iter()
            .map(|__x| __str_of(&(__x)))
            .collect::<Vec<String>>()
    }
}

pub fn project_json(project: &Value) -> Value {
    let mut out = serde_json::to_value(&(project)).unwrap_or(serde_json::Value::Null);
    out["repos"] = serde_json::to_value(&(project_repos(project))).unwrap();
    out
}

pub fn _env_int(name: String, default: i64) -> i64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<i64> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                return Some(__xlate_parse_int(&{
                    let __d = default.to_string();
                    std::env::var(&name).unwrap_or(__d)
                }));
                None
            }));
        match __try_res_4 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_5 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "ValueError") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<i64> {
                                return Some(default);
                                None
                            },
                        ));
                        match __h_res_7 {
                            Ok(__hr) => {
                                __try_ret_5 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_6 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_6 = Some(__payload);
                    }
                } else {
                    __try_pend_6 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_6 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_5 {
            return __v;
        }
    }
    unreachable!();
}

pub fn _http_json(
    url: String,
    method: String,
    token: Option<String>,
    data: Option<Value>,
    form: Option<Value>,
    accept: String,
) -> (i64, Value) {
    let mut headers = serde_json::Value::Object(
        vec![
            (
                ("Accept").to_string(),
                serde_json::to_value(&(accept)).unwrap(),
            ),
            (
                ("User-Agent").to_string(),
                serde_json::to_value(&("AGO-CODE-HARNESS")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    let mut body = ();
    if (token).as_ref().is_some_and(|__x| !__x.is_empty()) {
        headers["Authorization"] =
            serde_json::to_value(&(format!("Bearer {}", token.clone().unwrap()))).unwrap();
    }
    if data.is_some() {
        body = serde_json::to_string(&data.clone().unwrap())
            .unwrap()
            .as_bytes()
            .to_vec();
        headers["Content-Type"] = serde_json::to_value(&("application/json")).unwrap();
    } else if form.is_some() {
        body = urllib.parse.urlencode(form.clone().unwrap()).encode();
        headers["Content-Type"] =
            serde_json::to_value(&("application/x-www-form-urlencoded")).unwrap();
    }
    let mut req = urllib.request.Request(url);
    {
        __xlate_install_exc_hook();
        let mut __try_ret_9: Option<(i64, Value)> = None;
        let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_8 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<(i64, Value)> {
                // UNIMPLEMENTED: `with` context manager is unsupported (code-harness/harness/web/app.py:96:8)
                None
            }));
        match __try_res_8 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_9 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "urllib.error.HTTPError") {
                        let __h_res_11 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<(i64, Value)> {
                                let exc: String = __exc.msg.clone();
                                let mut raw = exc.read().decode("utf-8");
                                {
                                    __xlate_install_exc_hook();
                                    let mut __try_ret_13: Option<(i64, Value)> = None;
                                    let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> =
                                        None;
                                    let __try_res_12 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<(i64, Value)> {
                                            return Some((
                                                exc.code,
                                                serde_json::from_str::<serde_json::Value>(
                                                    &(raw || !("{}").is_empty()),
                                                )
                                                .unwrap(),
                                            ));
                                            None
                                        }),
                                    );
                                    match __try_res_12 {
                                        Ok(__r) => {
                                            if __r.is_some() {
                                                __try_ret_13 = __r;
                                            } else {
                                            }
                                        }
                                        Err(__payload) => {
                                            if let Some(__exc) =
                                                __payload.downcast_ref::<__XlateExc>()
                                            {
                                                let __exc = __exc.clone();
                                                if __xlate_exc_matches(
                                                    &__exc,
                                                    "json.JSONDecodeError",
                                                ) {
                                                    let __h_res_15 = std::panic::catch_unwind(
                                                        std::panic::AssertUnwindSafe(
                                                            || -> Option<(i64, Value)> {
                                                                return Some((exc.code, serde_json::Value::Object(vec![(("raw").to_string(), { let _ = (todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")); serde_json::Value::Null })].into_iter().collect())));
                                                                None
                                                            },
                                                        ),
                                                    );
                                                    match __h_res_15 {
                                                        Ok(__hr) => {
                                                            __try_ret_13 = __hr;
                                                        }
                                                        Err(__hp) => {
                                                            __try_pend_14 = Some(__hp);
                                                        }
                                                    }
                                                } else {
                                                    __try_pend_14 = Some(__payload);
                                                }
                                            } else {
                                                __try_pend_14 = Some(__payload);
                                            }
                                        }
                                    }
                                    if let Some(__p) = __try_pend_14 {
                                        std::panic::resume_unwind(__p);
                                    }
                                    if let Some(__v) = __try_ret_13 {
                                        return Some(__v);
                                    }
                                }
                                None
                            },
                        ));
                        match __h_res_11 {
                            Ok(__hr) => {
                                __try_ret_9 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_10 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_10 = Some(__payload);
                    }
                } else {
                    __try_pend_10 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_10 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_9 {
            return __v;
        }
    }
    unreachable!();
}

pub fn _git(cwd: &PathBuf, args: Vec<String>, timeout: i64) -> (i64, String) {
    let mut proc = __xlate_subprocess_run(
        &{
            let mut __star_16: Vec<String> = Vec::new();
            __star_16.push("git".to_string());
            __star_16.push("-C".to_string());
            __star_16.push(cwd.to_string_lossy().into_owned());
            __star_16.extend(args.iter().cloned());
            __star_16
        },
        true,
        false,
        None,
        Some((timeout) as f64),
        None,
        None,
    );
    (
        proc.returncode,
        format!(
            "{}{}",
            {
                let __v = (proc.stdout).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "".to_string()
                }
            },
            {
                let __v = (proc.stderr).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "".to_string()
                }
            }
        ),
    )
}

pub struct WebApp {
    pub port: i64,
    pub data: PathBuf,
    pub store: crate::code_harness::harness::web::store::Store,
    pub gateway: crate::code_harness::harness::web::gateway::ModelGateway,
    pub base_url: String,
    pub base_path: String,
    pub dev_login: bool,
    pub max_concurrent: i64,
    pub per_user: i64,
    pub daily_tasks: i64,
    pub config_file: String,
    pub _procs: HashMap<String, Popen>,
    pub _tokens: HashMap<String, String>,
    pub _oauth_states: HashMap<String, f64>,
    pub _lock: std::sync::Arc<__XlateLock>,
    pub _stop: bool,
}
impl WebApp {
    pub fn __xlate_placeholder() -> Self {
        Self {
            port: 0i64,
            data: std::path::PathBuf::new(),
            store: Store::__xlate_placeholder(),
            gateway: ModelGateway::__xlate_placeholder(),
            base_url: String::new(),
            base_path: String::new(),
            dev_login: false,
            max_concurrent: 0i64,
            per_user: 0i64,
            daily_tasks: 0i64,
            config_file: String::new(),
            _procs: std::collections::HashMap::new(),
            _tokens: std::collections::HashMap::new(),
            _oauth_states: std::collections::HashMap::new(),
            _lock: __XlateLock::new(),
            _stop: false,
        }
    }
    pub fn new(port: i64) -> Self {
        let mut __this = Self {
            port: 0i64,
            data: std::path::PathBuf::new(),
            store: Store::__xlate_placeholder(),
            gateway: ModelGateway::__xlate_placeholder(),
            base_url: String::new(),
            base_path: String::new(),
            dev_login: false,
            max_concurrent: 0i64,
            per_user: 0i64,
            daily_tasks: 0i64,
            config_file: String::new(),
            _procs: std::collections::HashMap::new(),
            _tokens: std::collections::HashMap::new(),
            _oauth_states: std::collections::HashMap::new(),
            _lock: __XlateLock::new(),
            _stop: false,
        };
        __this.port = port;
        __this.data = std::path::PathBuf::from({
            let __d = "./web-data".to_string();
            std::env::var(&"AGO_WEB_DATA").unwrap_or(__d)
        })
        .canonicalize()
        .unwrap_or_else(|_| {
            std::path::PathBuf::from({
                let __d = "./web-data".to_string();
                std::env::var(&"AGO_WEB_DATA").unwrap_or(__d)
            })
            .to_path_buf()
        });
        {
            let __r = if true {
                std::fs::create_dir_all(&__this.data)
            } else {
                std::fs::create_dir(&__this.data)
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        {
            let __r = if false {
                std::fs::create_dir_all(&__this.data.join("jobs"))
            } else {
                std::fs::create_dir(&__this.data.join("jobs"))
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        {
            let __r = if false {
                std::fs::create_dir_all(&__this.data.join("projects"))
            } else {
                std::fs::create_dir(&__this.data.join("projects"))
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        __this.store = Store::new(serde_json::to_value(&(__this.data.join("app.db"))).unwrap());
        __this.gateway = ModelGateway::new();
        __this.base_url = {
            let __d = format!("http://127.0.0.1:{}", port).to_string();
            std::env::var(&"AGO_WEB_BASE_URL").unwrap_or(__d)
        };
        let mut bp = {
            let __d = "".to_string();
            std::env::var(&"AGO_WEB_BASE_PATH").unwrap_or(__d)
        }
        .trim()
        .to_string();
        __this.base_path = if !({
            let __chars = "/";
            bp.trim_matches(|__c: char| __chars.contains(__c))
                .to_string()
        })
        .is_empty()
        {
            format!("{}{}", "/", {
                let __chars = "/";
                bp.trim_matches(|__c: char| __chars.contains(__c))
                    .to_string()
            })
        } else {
            "".to_string()
        };
        __this.dev_login = (std::env::var(&"AGO_HARNESS_DEV_LOGIN").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty());
        __this.max_concurrent = _env_int("AGO_WEB_MAX_CONCURRENT".to_string(), 10);
        __this.per_user = _env_int("AGO_WEB_PER_USER".to_string(), 3);
        __this.daily_tasks = _env_int("AGO_WEB_DAILY_TASKS".to_string(), 20);
        __this.config_file = __this
            .data
            .join("harness-config.json")
            .to_string_lossy()
            .into_owned();
        __this._procs = HashMap::new();
        __this._tokens = HashMap::new();
        __this._oauth_states = HashMap::new();
        __this._lock = __XlateLock::new();
        __this._stop = false;
        __this
    }
    pub fn public_url(&mut self, path: String) -> String {
        format!("{}{}{}", self.base_url, self.base_path, path)
    }
    pub fn harness_config(&mut self) -> crate::code_harness::harness::config::HarnessConfig {
        let (mut cfg, _) = load_config(Some(self.config_file));
        cfg
    }
    pub fn repo_units(&mut self, project: &Value) -> Vec<Value> {
        let mut ws = std::path::PathBuf::from(
            (project)
                .get("workspace")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "workspace")))
                .clone(),
        );
        if ws.join(".git").exists() {
            return vec![serde_json::Value::Object(
                vec![
                    (("dir").to_string(), serde_json::to_value(&(ws)).unwrap()),
                    (
                        ("full").to_string(),
                        (__get(&project, "github_full_name")).clone(),
                    ),
                ]
                .into_iter()
                .collect(),
            )];
        }
        let mut by_name: HashMap<String, String> = HashMap::new();
        for full in project_repos(project) {
            by_name
                .entry(__xlate_index(
                    &(full
                        .split(&"/")
                        .map(|__s| __s.to_string())
                        .collect::<Vec<String>>()),
                    -1 as i64,
                ))
                .or_insert(full)
                .clone();
        }
        let mut units: Vec<Value> = Vec::new();
        for sub in child_repos(&(ws)) {
            let mut full = by_name
                .get(
                    &sub.file_name()
                        .map(|__s| __s.to_string_lossy().into_owned())
                        .unwrap_or_default(),
                )
                .cloned();
            if full.is_none() {
                for (cand, f) in by_name.iter() {
                    if sub
                        .file_name()
                        .map(|__s| __s.to_string_lossy().into_owned())
                        .unwrap_or_default()
                        .starts_with(&format!("{}{}", cand, "-"))
                    {
                        full = Some(f);
                        break;
                    }
                }
            }
            units.push(serde_json::Value::Object(
                vec![
                    (("dir").to_string(), serde_json::to_value(&(sub)).unwrap()),
                    (("full").to_string(), serde_json::to_value(&(full)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ));
        }
        units
    }
    pub fn submit_job(
        &mut self,
        user: &Value,
        project: &Value,
        task: String,
        profile: String,
        mode: String,
    ) -> Value {
        let mut since = ((datetime
            .combine(__XlateDatetime::now(None).date(), dtime.min)
            .timestamp()) as i64);
        if self.store.count_user_jobs_since(
            ((user)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone())
            .as_i64()
            .unwrap(),
            since,
        ) >= self.daily_tasks
        {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "daily task limit reached ({}/day; provisional quota)",
                        self.daily_tasks
                    )
                ),
            );
        }
        self.store.create_job(
            ((user)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone())
            .as_i64()
            .unwrap(),
            __str_of(
                &((project)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone()),
            ),
            task,
            profile,
            mode,
        )
    }
    pub fn _start_job(&mut self, job: &Value) {
        let mut project = self.store.project(__str_of(
            &((job)
                .get("project_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "project_id")))
                .clone()),
        ));
        let mut workspace = std::path::PathBuf::from(
            ((project).as_ref().expect("NoneType is not subscriptable"))
                .get("workspace")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "workspace")))
                .clone(),
        );
        let mut job_dir = self.data.join("jobs").join(
            (job)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone(),
        );
        {
            let __r = if true {
                std::fs::create_dir_all(&job_dir)
            } else {
                std::fs::create_dir(&job_dir)
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        let mut branch = format!(
            "harness/{}",
            __str_of(
                &(job)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone()
            )
        );
        let mut units = {
            let __v = (self.repo_units(&(serde_json::to_value(&(project)).unwrap()))).clone();
            if !(__v).is_empty() {
                __v
            } else {
                vec![serde_json::Value::Object(
                    vec![
                        (
                            ("dir").to_string(),
                            serde_json::to_value(&(workspace)).unwrap(),
                        ),
                        (
                            ("full").to_string(),
                            (match &(project) {
                                Some(__xlate_dict) => __get(&__xlate_dict, "github_full_name"),
                                None => __xlate_raise(
                                    "AttributeError",
                                    "'NoneType' object has no attribute 'get'".to_string(),
                                ),
                            })
                            .clone(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                )]
            }
        };
        let mut git_units = units
            .iter()
            .filter(|u| {
                __xlate_value_binop(
                    "/",
                    &(**u)
                        .get("dir")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dir")))
                        .clone(),
                    &serde_json::to_value(&(".git")).unwrap(),
                )
                .exists()
            })
            .map(|u| (*u).clone())
            .collect::<Vec<_>>();
        let mut run_workspace = workspace;
        if !(git_units).is_empty() {
            let mut wt_root = job_dir.join("wt");
            for unit in git_units {
                let mut d = (unit)
                    .get("dir")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dir")))
                    .clone();
                let mut target = if ((git_units).len() as i64) == 1 {
                    wt_root
                } else {
                    wt_root.join(d.get("name").cloned().unwrap_or(serde_json::Value::Null))
                };
                let (_, mut st) = _git(
                    d,
                    vec!["status".to_string(), "--porcelain".to_string()],
                    300,
                );
                if !(!(__xlate_splitlines(&st)
                    .iter()
                    .filter(|ln| {
                        __truthy(
                            &({
                                let __v = ((**ln).trim().to_string()).clone();
                                if !(__v).is_empty() {
                                    serde_json::to_value(&(!(**ln).contains(".ago-harness")))
                                        .unwrap()
                                } else {
                                    serde_json::to_value(&(__v)).unwrap()
                                }
                            }),
                        )
                    })
                    .map(|ln| (*ln).clone())
                    .collect::<Vec<_>>())
                .is_empty())
                {
                    for cand in {
                        let __t = (("main".to_string(), "master".to_string()));
                        vec![__t.0.clone(), __t.1.clone()].into_iter()
                    } {
                        let (mut code, _) =
                            _git(d, vec!["checkout".to_string(), "-q".to_string(), cand], 300);
                        if code == 0 {
                            break;
                        }
                    }
                }
                if target.exists() {
                    _git(
                        d,
                        vec![
                            "worktree".to_string(),
                            "remove".to_string(),
                            "--force".to_string(),
                            target.to_string_lossy().into_owned(),
                        ],
                        300,
                    );
                    {
                        let _ = std::fs::remove_dir_all(&target);
                    };
                }
                {
                    let __r = if true {
                        std::fs::create_dir_all(
                            &target
                                .parent()
                                .unwrap_or(std::path::Path::new(""))
                                .to_path_buf(),
                        )
                    } else {
                        std::fs::create_dir(
                            &target
                                .parent()
                                .unwrap_or(std::path::Path::new(""))
                                .to_path_buf(),
                        )
                    };
                    match __r {
                        Ok(()) => (),
                        Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                        Err(__e) => __xlate_raise("OSError", __e.to_string()),
                    }
                };
                let (mut code, mut out) = _git(
                    d,
                    vec![
                        "worktree".to_string(),
                        "add".to_string(),
                        "-B".to_string(),
                        branch,
                        target.to_string_lossy().into_owned(),
                        "HEAD".to_string(),
                    ],
                    300,
                );
                if code != 0 {
                    self.store.update_job(
                        __str_of(
                            &((job)
                                .get("id")
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                                .clone()),
                        ),
                        HashMap::from([
                            (
                                "status".to_string(),
                                serde_json::Value::String(("failed").to_string()),
                            ),
                            (
                                "error".to_string(),
                                serde_json::to_value(
                                    &(format!(
                                        "worktree creation failed in {}: {}",
                                        __str_of(
                                            &d.get("name")
                                                .cloned()
                                                .unwrap_or(serde_json::Value::Null)
                                        ),
                                        __xlate_slice_str(&out, None, Some(300 as i64), None)
                                    )),
                                )
                                .unwrap(),
                            ),
                        ]),
                    );
                    return;
                }
            }
            run_workspace = wt_root;
        } else {
            for unit in units {
                let mut d = (unit)
                    .get("dir")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dir")))
                    .clone();
                let (mut code, mut status_out) = _git(
                    d,
                    vec!["status".to_string(), "--porcelain".to_string()],
                    300,
                );
                let mut dirty = __xlate_splitlines(&status_out)
                    .iter()
                    .filter(|ln| {
                        __truthy(
                            &({
                                let __v = ((**ln).trim().to_string()).clone();
                                if !(__v).is_empty() {
                                    serde_json::to_value(&(!(**ln).contains(".ago-harness")))
                                        .unwrap()
                                } else {
                                    serde_json::to_value(&(__v)).unwrap()
                                }
                            }),
                        )
                    })
                    .map(|ln| (*ln).clone())
                    .collect::<Vec<_>>();
                if __truthy(
                    &({
                        let __v = (code == 0).clone();
                        if __v {
                            serde_json::to_value(&(dirty)).unwrap()
                        } else {
                            serde_json::to_value(&(__v)).unwrap()
                        }
                    }),
                ) {
                    self.store.update_job(__str_of(&((job).get("id").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id"))).clone())), HashMap::from([("status".to_string(), serde_json::Value::String(("failed").to_string())), ("error".to_string(), serde_json::to_value(&(format!("workspace has unshipped changes in {}; ship or discard the previous run first", __str_of(&d.get("name").cloned().unwrap_or(serde_json::Value::Null))))).unwrap())]));
                    return;
                }
                let (mut code, mut out) = _git(
                    d,
                    vec![
                        "checkout".to_string(),
                        "-q".to_string(),
                        "-B".to_string(),
                        branch,
                    ],
                    300,
                );
                if code != 0 {
                    self.store.update_job(
                        __str_of(
                            &((job)
                                .get("id")
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                                .clone()),
                        ),
                        HashMap::from([
                            (
                                "status".to_string(),
                                serde_json::Value::String(("failed").to_string()),
                            ),
                            (
                                "error".to_string(),
                                serde_json::to_value(
                                    &(format!(
                                        "branch creation failed in {}: {}",
                                        __str_of(
                                            &d.get("name")
                                                .cloned()
                                                .unwrap_or(serde_json::Value::Null)
                                        ),
                                        __xlate_slice_str(&out, None, Some(300 as i64), None)
                                    )),
                                )
                                .unwrap(),
                            ),
                        ]),
                    );
                    return;
                }
            }
        }
        let mut token = self.gateway.register(__str_of(
            &((job)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone()),
        ));
        self._tokens.insert(
            __str_of(
                &((job)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone()),
            ),
            token,
        );
        let mut spec = serde_json::Value::Object(
            vec![
                (
                    ("task").to_string(),
                    ((job)
                        .get("task")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "task")))
                        .clone())
                    .clone(),
                ),
                (
                    ("profile_name").to_string(),
                    ((job)
                        .get("profile")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "profile")))
                        .clone())
                    .clone(),
                ),
                (
                    ("mode").to_string(),
                    ((job)
                        .get("mode")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "mode")))
                        .clone())
                    .clone(),
                ),
                (
                    ("session_id").to_string(),
                    serde_json::to_value(
                        &(format!(
                            "web-{}-{}",
                            __str_of(
                                &((project).as_ref().expect("NoneType is not subscriptable"))
                                    .get("id")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "id")
                                    ))
                                    .clone()
                            ),
                            __str_of(
                                &(job)
                                    .get("profile")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "profile")
                                    ))
                                    .clone()
                            )
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("resume").to_string(),
                    serde_json::to_value(&(true)).unwrap(),
                ),
                (
                    ("workspace").to_string(),
                    serde_json::to_value(&(run_workspace.to_string_lossy().into_owned())).unwrap(),
                ),
                (
                    ("state_dir").to_string(),
                    serde_json::to_value(
                        &(workspace
                            .join(".ago-harness")
                            .to_string_lossy()
                            .into_owned()),
                    )
                    .unwrap(),
                ),
                (
                    ("config").to_string(),
                    (self.harness_config().to_dict()).clone(),
                ),
                (
                    ("gateway_url").to_string(),
                    serde_json::to_value(
                        &(format!("http://127.0.0.1:{}{}", self.port, self.base_path)),
                    )
                    .unwrap(),
                ),
                (
                    ("gateway_token").to_string(),
                    serde_json::to_value(&(token)).unwrap(),
                ),
                (
                    ("log_path").to_string(),
                    serde_json::to_value(&(job_dir.join("log.txt").to_string_lossy().into_owned()))
                        .unwrap(),
                ),
                (
                    ("result_path").to_string(),
                    serde_json::to_value(
                        &(job_dir.join("result.json").to_string_lossy().into_owned()),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut spec_path = job_dir.join("spec.json");
        {
            let __s = &serde_json::to_string(&spec).unwrap();
            std::fs::write(&spec_path, __s).unwrap();
            __s.chars().count() as i64
        };
        let mut env = serde_json::Value::Object(
            vec![
                (
                    ("PATH").to_string(),
                    serde_json::to_value(
                        &({
                            let __d = "/usr/bin:/bin".to_string();
                            std::env::var(&"PATH").unwrap_or(__d)
                        }),
                    )
                    .unwrap(),
                ),
                (
                    ("HOME").to_string(),
                    serde_json::to_value(&(self.data.to_string_lossy().into_owned())).unwrap(),
                ),
                (
                    ("LANG").to_string(),
                    serde_json::to_value(&("C.UTF-8")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut out_fh = job_dir.join("worker.out").open("ab");
        let mut proc = subprocess.Popen(vec![
            std::env::current_exe()
                .map(|__p| __p.to_string_lossy().into_owned())
                .unwrap_or_default(),
            "-m".to_string(),
            "harness.web.worker".to_string(),
            spec_path.to_string_lossy().into_owned(),
        ]);
        self._procs.insert(
            __str_of(
                &((job)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone()),
            ),
            proc,
        );
        self.store.update_job(
            __str_of(
                &((job)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone()),
            ),
            HashMap::from([
                (
                    "status".to_string(),
                    serde_json::Value::String(("running").to_string()),
                ),
                (
                    "branch".to_string(),
                    serde_json::to_value(&(branch)).unwrap(),
                ),
            ]),
        );
    }
    pub fn _poll_jobs(&mut self) {
        for (jid, proc) in self
            ._procs
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
        {
            if proc.poll().is_none() {
                continue;
            }
            {
                let __k = jid;
                if self._procs.remove(&__k).is_none() {
                    __xlate_raise("KeyError", format!("'{}'", __k));
                }
            }
            let mut token = self._tokens.remove(&jid).map(|__v| Some(__v)).unwrap_or({
                let _ = (());
                None
            });
            if (token).as_ref().is_some_and(|__x| !__x.is_empty()) {
                self.gateway.revoke(token.clone().unwrap());
            }
            let mut result_path = self.data.join("jobs").join(&jid).join("result.json");
            let mut result = serde_json::Value::Object(vec![].into_iter().collect());
            if result_path.exists() {
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_18: Option<()> = None;
                    let mut __try_pend_19: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_17 =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                            result = serde_json::from_str::<serde_json::Value>(
                                &std::fs::read_to_string(&result_path).unwrap(),
                            )
                            .unwrap();
                            None
                        }));
                    match __try_res_17 {
                        Ok(__r) => {
                            if __r.is_some() {
                                __try_ret_18 = __r;
                            } else {
                            }
                        }
                        Err(__payload) => {
                            if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                let __exc = __exc.clone();
                                if __xlate_exc_matches(&__exc, "json.JSONDecodeError") {
                                    let __h_res_20 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<()> {
                                            result = serde_json::Value::Object(
                                                vec![].into_iter().collect(),
                                            );
                                            None
                                        }),
                                    );
                                    match __h_res_20 {
                                        Ok(__hr) => {
                                            __try_ret_18 = __hr;
                                        }
                                        Err(__hp) => {
                                            __try_pend_19 = Some(__hp);
                                        }
                                    }
                                } else {
                                    __try_pend_19 = Some(__payload);
                                }
                            } else {
                                __try_pend_19 = Some(__payload);
                            }
                        }
                    }
                    if let Some(__p) = __try_pend_19 {
                        std::panic::resume_unwind(__p);
                    }
                    if let Some(__v) = __try_ret_18 {
                        return;
                    }
                }
            }
            if __xlate_value_compare(
                "==",
                &(__get(&result, "status")).clone(),
                &serde_json::to_value(&("completed")).unwrap(),
            ) {
                self.store.update_job(
                    jid,
                    HashMap::from([
                        (
                            "status".to_string(),
                            serde_json::Value::String(("done").to_string()),
                        ),
                        ("run_dir".to_string(), (__get(&result, "run_dir")).clone()),
                        (
                            "diff_stat".to_string(),
                            (__get(&result, "diff_stat")).clone(),
                        ),
                        (
                            "final_text".to_string(),
                            (__get(&result, "final_text")).clone(),
                        ),
                    ]),
                );
            } else if __truthy(&(result)) {
                let mut note = {
                    let __v = (__get(&result, "error")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(
                            &(format!("runner status: {}", __str_of(&__get(&result, "status")))),
                        )
                        .unwrap()
                    }
                };
                self.store.update_job(
                    jid,
                    HashMap::from([
                        (
                            "status".to_string(),
                            serde_json::Value::String(
                                (if __truthy(&(__get(&result, "final_text"))) {
                                    serde_json::Value::String(("done").to_string())
                                } else {
                                    serde_json::Value::String(("failed").to_string())
                                })
                                .to_string(),
                            ),
                        ),
                        ("run_dir".to_string(), (__get(&result, "run_dir")).clone()),
                        (
                            "diff_stat".to_string(),
                            (__get(&result, "diff_stat")).clone(),
                        ),
                        (
                            "final_text".to_string(),
                            (__get(&result, "final_text")).clone(),
                        ),
                        ("error".to_string(), note),
                    ]),
                );
            } else {
                self.store.update_job(
                    jid,
                    HashMap::from([
                        (
                            "status".to_string(),
                            serde_json::Value::String(("failed").to_string()),
                        ),
                        (
                            "error".to_string(),
                            serde_json::Value::String(
                                ("worker exited without a result (see worker.out)").to_string(),
                            ),
                        ),
                    ]),
                );
            }
        }
    }
    pub fn dispatcher(&mut self) {
        while !(self._stop) {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_22: Option<()> = None;
                let mut __try_pend_23: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_21 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        self._poll_jobs();
                        let mut active = self.store.active_jobs();
                        if ((active).len() as i64) < self.max_concurrent {
                            let mut user_counts: HashMap<i64, i64> = HashMap::new();
                            let mut busy_projects: HashSet<String> = {
                                let __src: HashSet<Value> = (std::collections::HashSet::new());
                                __src
                                    .into_iter()
                                    .map(|__x| __str_of(&(__x)))
                                    .collect::<HashSet<String>>()
                            };
                            let mut par_cache: HashMap<String, bool> = HashMap::new();
                            let mut parallel_ok = |pid: String| -> bool {
                                if !par_cache.contains_key(&pid) {
                                    par_cache.insert(pid, self._project_parallel_ok(pid));
                                }
                                (par_cache)
                                    .get(&pid)
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("{:?}", pid))
                                    })
                                    .clone()
                            };
                            for j in active {
                                user_counts.insert(
                                    ((j).get("user_id")
                                        .unwrap_or_else(|| {
                                            __xlate_raise("KeyError", format!("'{}'", "user_id"))
                                        })
                                        .clone())
                                    .as_i64()
                                    .unwrap(),
                                    user_counts
                                        .get(
                                            &(j).get("user_id")
                                                .unwrap_or_else(|| {
                                                    __xlate_raise(
                                                        "KeyError",
                                                        format!("'{}'", "user_id"),
                                                    )
                                                })
                                                .clone(),
                                        )
                                        .cloned()
                                        .unwrap_or(0)
                                        + 1,
                                );
                                if !(parallel_ok(__str_of(
                                    &((j)
                                        .get("project_id")
                                        .unwrap_or_else(|| {
                                            __xlate_raise("KeyError", format!("'{}'", "project_id"))
                                        })
                                        .clone()),
                                ))) {
                                    {
                                        busy_projects.insert(__str_of(
                                            &((j)
                                                .get("project_id")
                                                .unwrap_or_else(|| {
                                                    __xlate_raise(
                                                        "KeyError",
                                                        format!("'{}'", "project_id"),
                                                    )
                                                })
                                                .clone()),
                                        ));
                                    };
                                }
                            }
                            for job in self.store.queued_jobs() {
                                if ((active).len() as i64) >= self.max_concurrent {
                                    break;
                                }
                                if user_counts
                                    .get(
                                        &(job)
                                            .get("user_id")
                                            .unwrap_or_else(|| {
                                                __xlate_raise(
                                                    "KeyError",
                                                    format!("'{}'", "user_id"),
                                                )
                                            })
                                            .clone(),
                                    )
                                    .cloned()
                                    .unwrap_or(0)
                                    >= self.per_user
                                {
                                    continue;
                                }
                                if busy_projects.contains(
                                    &(job)
                                        .get("project_id")
                                        .unwrap_or_else(|| {
                                            __xlate_raise("KeyError", format!("'{}'", "project_id"))
                                        })
                                        .clone(),
                                ) {
                                    continue;
                                }
                                self._start_job(&(job));
                                active.push(job.clone());
                                user_counts.insert(
                                    ((job)
                                        .get("user_id")
                                        .unwrap_or_else(|| {
                                            __xlate_raise("KeyError", format!("'{}'", "user_id"))
                                        })
                                        .clone())
                                    .as_i64()
                                    .unwrap(),
                                    user_counts
                                        .get(
                                            &(job)
                                                .get("user_id")
                                                .unwrap_or_else(|| {
                                                    __xlate_raise(
                                                        "KeyError",
                                                        format!("'{}'", "user_id"),
                                                    )
                                                })
                                                .clone(),
                                        )
                                        .cloned()
                                        .unwrap_or(0)
                                        + 1,
                                );
                                if !(parallel_ok(__str_of(
                                    &((job)
                                        .get("project_id")
                                        .unwrap_or_else(|| {
                                            __xlate_raise("KeyError", format!("'{}'", "project_id"))
                                        })
                                        .clone()),
                                ))) {
                                    {
                                        busy_projects.insert(__str_of(
                                            &((job)
                                                .get("project_id")
                                                .unwrap_or_else(|| {
                                                    __xlate_raise(
                                                        "KeyError",
                                                        format!("'{}'", "project_id"),
                                                    )
                                                })
                                                .clone()),
                                        ));
                                    };
                                }
                            }
                        }
                        None
                    }));
                match __try_res_21 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_22 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_24 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> { None }),
                                );
                                match __h_res_24 {
                                    Ok(__hr) => {
                                        __try_ret_22 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_23 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_23 = Some(__payload);
                            }
                        } else {
                            __try_pend_23 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_23 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_22 {
                    return;
                }
            }
            __xlate_time_sleep(1.0);
        }
    }
    pub fn _project_parallel_ok(&mut self, project_id: String) -> bool {
        let mut project = self.store.project(project_id);
        if !((project).as_ref().is_some_and(|__x| __truthy(__x))) {
            return false;
        }
        self.repo_units(&(project.clone().unwrap()))
            .iter()
            .any(|u| {
                __xlate_value_binop(
                    "/",
                    &(*u)
                        .get("dir")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dir")))
                        .clone(),
                    &serde_json::to_value(&(".git")).unwrap(),
                )
                .exists()
            })
    }
    pub fn _job_units(&mut self, job: &Value, project: &Value) -> Vec<Value> {
        let mut wt = self
            .data
            .join("jobs")
            .join(
                (job)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone(),
            )
            .join("wt");
        if wt.exists() {
            let mut view = serde_json::to_value(&(project.clone().unwrap()))
                .unwrap_or(serde_json::Value::Null);
            view["workspace"] = serde_json::to_value(&(wt.to_string_lossy().into_owned())).unwrap();
            return self.repo_units(&(view));
        }
        self.repo_units(&(project.clone().unwrap()))
    }
    pub fn _unit_changes(&mut self, d: &PathBuf) -> Vec<String> {
        let (_, mut status_out) = _git(
            d,
            vec!["status".to_string(), "--porcelain".to_string()],
            300,
        );
        __xlate_splitlines(&status_out)
            .iter()
            .filter(|ln| {
                __truthy(
                    &({
                        let __v = ((**ln).trim().to_string()).clone();
                        if !(__v).is_empty() {
                            serde_json::to_value(&(!(**ln).contains(".ago-harness"))).unwrap()
                        } else {
                            serde_json::to_value(&(__v)).unwrap()
                        }
                    }),
                )
            })
            .map(|ln| {
                __xlate_slice_str(&(*ln), Some(3 as i64), None, None)
                    .trim()
                    .to_string()
            })
            .collect::<Vec<_>>()
    }
    pub fn _guard_push(&mut self, d: &PathBuf, changed: Vec<String>) {
        for path in changed {
            if path.starts_with(&".github/workflows/") {
                __xlate_raise(
                    "ValueError",
                    format!(
                        "{}",
                        format!("refused: {} is under .github/workflows/ (gate rule)", path)
                    ),
                );
            }
        }
        let (_, mut default) = _git(
            d,
            vec![
                "symbolic-ref".to_string(),
                "--short".to_string(),
                "refs/remotes/origin/HEAD".to_string(),
            ],
            300,
        );
        let mut base = {
            let __s = &default.trim().to_string();
            __s.strip_prefix(&"origin/").unwrap_or(__s).to_string()
        };
        let mut diffs = vec![(_git(d, vec!["diff".to_string(), "HEAD".to_string()], 300)).1];
        if !(base).is_empty() {
            diffs.push(
                (_git(
                    d,
                    vec!["diff".to_string(), format!("origin/{}...HEAD", base)],
                    300,
                ))
                .1,
            );
        }
        for diff in diffs {
            for ln in __xlate_splitlines(&diff) {
                if (ln.starts_with(&"+") && !(ln.starts_with(&"+++"))) {
                    for pat in __data_SECRET_PATTERNS() {
                        if (pat.search(&ln)).as_ref().is_some_and(|__x| true) {
                            __xlate_raise(
                                "ValueError",
                                format!(
                                    "{}",
                                    "refused: the diff looks like it contains a secret (gate rule)"
                                ),
                            );
                        }
                    }
                }
            }
        }
    }
    pub fn _push_unit(
        &mut self,
        token: String,
        unit: &Value,
        branch: String,
        commit_message: String,
    ) -> bool {
        let (mut d, mut full) = (
            (unit)
                .get("dir")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dir")))
                .clone(),
            (unit)
                .get("full")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "full")))
                .clone(),
        );
        let mut changed = self._unit_changes(d);
        self._guard_push(d, changed);
        if !(changed).is_empty() {
            _git(
                d,
                vec![
                    "add".to_string(),
                    "-A".to_string(),
                    "--".to_string(),
                    ".".to_string(),
                    ":(exclude).ago-harness".to_string(),
                ],
                300,
            );
            let (mut code, mut out) = _git(
                d,
                vec![
                    "-c".to_string(),
                    "user.email=harness@agobot.app".to_string(),
                    "-c".to_string(),
                    ("user.name=AGO CODE HARNESS").to_string(),
                    "commit".to_string(),
                    "-q".to_string(),
                    "-m".to_string(),
                    commit_message,
                ],
                300,
            );
            if code != 0 {
                __xlate_raise(
                    "ValueError",
                    format!(
                        "{}",
                        format!(
                            "commit failed in {}: {}",
                            __str_of(&full),
                            __xlate_slice_str(&out, None, Some(300 as i64), None)
                        )
                    ),
                );
            }
        }
        let mut authed = format!(
            "https://x-access-token:{}@github.com/{}.git",
            token,
            __str_of(&full)
        );
        let (mut code, mut out) = _git(
            d,
            vec![
                "push".to_string(),
                authed,
                format!("HEAD:refs/heads/{}", branch),
            ],
            300,
        );
        if code != 0 {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("push failed for {} (see server log)", __str_of(&full))
                ),
            );
        }
        !(changed).is_empty()
    }
    pub fn _create_pr(
        &mut self,
        token: String,
        conn: &Value,
        unit: &Value,
        branch: String,
        title: String,
        body: String,
    ) -> String {
        let mut full = (unit)
            .get("full")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "full")))
            .clone();
        let (_, mut repo_info) = _http_json(
            format!("https://api.github.com/repos/{}", __str_of(&full)),
            "GET".to_string(),
            Some(token),
            { None },
            { None },
            "application/json".to_string(),
        );
        let mut base = __get_str(&repo_info, "default_branch", "main");
        let (mut code, mut pr) = _http_json(
            format!("https://api.github.com/repos/{}/pulls", __str_of(&full)),
            "POST".to_string(),
            Some(token),
            Some(serde_json::Value::Object(
                vec![
                    (
                        ("title").to_string(),
                        serde_json::to_value(
                            &(__xlate_slice_str(&title, None, Some(70 as i64), None)),
                        )
                        .unwrap(),
                    ),
                    (
                        ("head").to_string(),
                        serde_json::to_value(&(branch)).unwrap(),
                    ),
                    (("base").to_string(), serde_json::to_value(&(base)).unwrap()),
                    (
                        ("body").to_string(),
                        serde_json::to_value(
                            &(format!(
                                "{}{}",
                                __xlate_slice_str(&body, None, Some(3000 as i64), None),
                                "\n\n— AGO CODE HARNESS"
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
            { None },
            "application/json".to_string(),
        );
        if code == 422 {
            let (_, mut prs) = _http_json(
                format!(
                    "https://api.github.com/repos/{}/pulls?head={}",
                    __str_of(&full),
                    urllib.parse.quote(format!(
                        "{}{}",
                        __str_of(&__xlate_value_binop(
                            "+",
                            &(conn)
                                .get("github_login")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "github_login")
                                ))
                                .clone(),
                            &serde_json::to_value(&(":")).unwrap()
                        )),
                        branch
                    ))
                ),
                "GET".to_string(),
                Some(token),
                { None },
                { None },
                "application/json".to_string(),
            );
            if __truthy(
                &({
                    let __v = (prs.is_array()).clone();
                    if __v {
                        prs.as_array().unwrap().clone()
                    } else {
                        serde_json::to_value(&(__v)).unwrap()
                    }
                }),
            ) {
                pr = __xlate_index(&(prs.as_array().unwrap().clone()), 0 as i64);
                code = 200;
            }
        }
        if (!{
            let __in_lhs = code;
            let __in_t = (200, 201);
            __in_t.0 == __in_lhs || __in_t.1 == __in_lhs
        } || !(__truthy(&(__get(&pr, "html_url")))))
        {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("PR creation failed for {}: HTTP {}", __str_of(&full), code)
                ),
            );
        }
        __str_of(
            &((pr)
                .get("html_url")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "html_url")))
                .clone()),
        )
    }
    pub fn ship(&mut self, user: &Value, job: &Value) -> Value {
        let mut project = self.store.project(__str_of(
            &((job)
                .get("project_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "project_id")))
                .clone()),
        ));
        if (!((project).as_ref().is_some_and(|__x| __truthy(__x)))
            || __xlate_value_compare(
                "!=",
                &(project.clone().unwrap())
                    .get("user_id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "user_id")))
                    .clone(),
                &(user)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone(),
            ))
        {
            __xlate_raise("ValueError", format!("{}", "project not found"));
        }
        if __xlate_value_compare(
            "!=",
            &(project.clone().unwrap())
                .get("source")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "source")))
                .clone(),
            &serde_json::to_value(&("github")).unwrap(),
        ) {
            __xlate_raise(
                "ValueError",
                format!("{}", "only GitHub projects can ship a PR"),
            );
        }
        let mut conn = self.store.github(
            ((user)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone())
            .as_i64()
            .unwrap(),
        );
        if !((conn).as_ref().is_some_and(|__x| __truthy(__x))) {
            __xlate_raise("ValueError", format!("{}", "GitHub is not connected"));
        }
        let mut token = (conn.clone().unwrap())
            .get("access_token")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "access_token")))
            .clone();
        let mut branch = {
            let __v = ((job)
                .get("branch")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "branch")))
                .clone())
            .clone();
            if __truthy(&(__v)) {
                __v
            } else {
                serde_json::to_value(
                    &(format!(
                        "harness/{}",
                        __str_of(
                            &(job)
                                .get("id")
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                                .clone()
                        )
                    )),
                )
                .unwrap()
            }
        };
        let mut units = self
            ._job_units(job, &(project.clone().unwrap()))
            .iter()
            .filter(|u| {
                __truthy(
                    &((**u)
                        .get("full")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "full")))
                        .clone()),
                )
            })
            .map(|u| (*u).clone())
            .collect::<Vec<_>>();
        if !(!(units).is_empty()) {
            __xlate_raise(
                "ValueError",
                format!("{}", "no GitHub repository in this project"),
            );
        }
        let mut pr_urls: Vec<String> = Vec::<String>::new();
        for unit in units {
            if !(!(self._unit_changes(
                (unit)
                    .get("dir")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dir")))
                    .clone(),
            ))
            .is_empty())
            {
                continue;
            }
            self._push_unit(
                __str_of(&(token)),
                &(unit),
                __str_of(&(branch)),
                format!(
                    "AGO CODE HARNESS: {}",
                    __str_of(&__xlate_slice_value(
                        &(job)
                            .get("task")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "task")))
                            .clone(),
                        None,
                        Some(60 as i64),
                        None
                    ))
                ),
            );
            pr_urls.push(
                self._create_pr(
                    __str_of(&(token)),
                    &(conn.clone().unwrap()),
                    &(unit),
                    __str_of(&(branch)),
                    __str_of(
                        &((job)
                            .get("task")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "task")))
                            .clone()),
                    ),
                    __str_of(
                        &({
                            let __v = (__get(&job, "final_text")).clone();
                            if __truthy(&(__v)) {
                                (__v).clone()
                            } else {
                                serde_json::Value::String(("").to_string())
                            }
                        }),
                    ),
                ),
            );
        }
        if !(!(pr_urls).is_empty()) {
            __xlate_raise("ValueError", format!("{}", "no changes to ship"));
        }
        self.store.update_job(
            __str_of(
                &((job)
                    .get("id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                    .clone()),
            ),
            HashMap::from([
                (
                    "pr_url".to_string(),
                    serde_json::to_value(&(__xlate_index(&(pr_urls), 0 as i64))).unwrap(),
                ),
                (
                    "pr_urls".to_string(),
                    serde_json::to_value(&(serde_json::to_string(&pr_urls).unwrap())).unwrap(),
                ),
            ]),
        );
        serde_json::Value::Object(
            vec![
                (
                    ("pr_url").to_string(),
                    serde_json::to_value(&(__xlate_index(&(pr_urls), 0 as i64))).unwrap(),
                ),
                (
                    ("pr_urls").to_string(),
                    serde_json::to_value(&(pr_urls)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn agent_git(
        &mut self,
        run_token: Option<String>,
        payload: &Value,
        make_pr: bool,
    ) -> (i64, Value) {
        let mut job_id = self.gateway.job_id_for(run_token);
        if !((job_id).as_ref().is_some_and(|__x| !__x.is_empty())) {
            return (
                401,
                serde_json::Value::Object(
                    vec![(
                        ("error").to_string(),
                        serde_json::to_value(&("invalid run token")).unwrap(),
                    )]
                    .into_iter()
                    .collect(),
                ),
            );
        }
        let mut job = self.store.job(job_id.clone().unwrap());
        let mut project = if (job).as_ref().is_some_and(|__x| __truthy(__x)) {
            self.store.project(__str_of(
                &((job.clone().unwrap())
                    .get("project_id")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "project_id")))
                    .clone()),
            ))
        } else {
            {
                let _ = (());
                None
            }
        };
        if !((project).as_ref().is_some_and(|__x| __truthy(__x))) {
            return (
                404,
                serde_json::Value::Object(
                    vec![(
                        ("error").to_string(),
                        serde_json::to_value(&("job or project not found")).unwrap(),
                    )]
                    .into_iter()
                    .collect(),
                ),
            );
        }
        if __xlate_value_compare(
            "!=",
            &(project.clone().unwrap())
                .get("source")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "source")))
                .clone(),
            &serde_json::to_value(&("github")).unwrap(),
        ) {
            return (
                400,
                serde_json::Value::Object(
                    vec![(
                        ("error").to_string(),
                        serde_json::to_value(&("only GitHub projects can publish")).unwrap(),
                    )]
                    .into_iter()
                    .collect(),
                ),
            );
        }
        let mut conn = self.store.github(
            ((project.clone().unwrap())
                .get("user_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "user_id")))
                .clone())
            .as_i64()
            .unwrap(),
        );
        if !((conn).as_ref().is_some_and(|__x| __truthy(__x))) {
            return (
                400,
                serde_json::Value::Object(
                    vec![(
                        ("error").to_string(),
                        serde_json::to_value(&("GitHub is not connected")).unwrap(),
                    )]
                    .into_iter()
                    .collect(),
                ),
            );
        }
        let mut token = (conn.clone().unwrap())
            .get("access_token")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "access_token")))
            .clone();
        let mut branch = {
            let __v = (((job).as_ref().expect("NoneType is not subscriptable"))
                .get("branch")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "branch")))
                .clone())
            .clone();
            if __truthy(&(__v)) {
                __v
            } else {
                serde_json::to_value(
                    &(format!(
                        "harness/{}",
                        __str_of(
                            &((job).as_ref().expect("NoneType is not subscriptable"))
                                .get("id")
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                                .clone()
                        )
                    )),
                )
                .unwrap()
            }
        };
        let mut units = self
            ._job_units(
                &(serde_json::to_value(&(job)).unwrap()),
                &(project.clone().unwrap()),
            )
            .iter()
            .filter(|u| {
                __truthy(
                    &((**u)
                        .get("full")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "full")))
                        .clone()),
                )
            })
            .map(|u| (*u).clone())
            .collect::<Vec<_>>();
        let mut want = (__get(&payload, "repo")).clone();
        if __truthy(&(want)) {
            units = units
                .iter()
                .filter(|u| {
                    (__xlate_value_compare(
                        "==",
                        &(**u)
                            .get("dir")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dir")))
                            .clone()
                            .get("name")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null),
                        &want,
                    ) || {
                        let __v = ((**u)
                            .get("full")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "full")))
                            .clone())
                        .clone();
                        if __truthy(&(__v)) {
                            __v
                        } else {
                            serde_json::Value::String(("").to_string())
                        }
                    }
                    .split("/")[(-1) as usize]
                        == want)
                })
                .map(|u| (*u).clone())
                .collect::<Vec<_>>();
            if !(!(units).is_empty()) {
                return (
                    400,
                    serde_json::Value::Object(
                        vec![(
                            ("error").to_string(),
                            serde_json::to_value(
                                &(format!("repository not in this project: {}", __str_of(&want))),
                            )
                            .unwrap(),
                        )]
                        .into_iter()
                        .collect(),
                    ),
                );
            }
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_26: Option<(i64, Value)> = None;
            let mut __try_pend_27: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_25 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<(i64, Value)> {
                    let mut pushed: Vec<String> = Vec::<String>::new();
                    let mut pr_urls: Vec<String> = Vec::<String>::new();
                    for unit in units {
                        let mut had = self._push_unit(
                            __str_of(&(token)),
                            &(unit),
                            __str_of(&(branch)),
                            __str_of(&{
                                let __v = (__get(&payload, "message")).clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    serde_json::to_value(
                                        &(format!(
                                            "AGO CODE HARNESS: {}",
                                            __str_of(&__xlate_slice_value(
                                                &((job)
                                                    .as_ref()
                                                    .expect("NoneType is not subscriptable"))
                                                .get("task")
                                                .unwrap_or_else(|| __xlate_raise(
                                                    "KeyError",
                                                    format!("'{}'", "task")
                                                ))
                                                .clone(),
                                                None,
                                                Some(60 as i64),
                                                None
                                            ))
                                        )),
                                    )
                                    .unwrap()
                                }
                            }),
                        );
                        if had {
                            pushed.push(__str_of(
                                &((unit)
                                    .get("full")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "full"))
                                    })
                                    .clone()),
                            ));
                        }
                        if make_pr {
                            pr_urls.push(self._create_pr(
                                __str_of(&(token)),
                                &(conn.clone().unwrap()),
                                &(unit),
                                __str_of(&(branch)),
                                __str_of(&{
                                    let __v = (__get(&payload, "title")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        ((job).as_ref().expect("NoneType is not subscriptable"))
                                            .get("task")
                                            .unwrap_or_else(|| {
                                                __xlate_raise("KeyError", format!("'{}'", "task"))
                                            })
                                            .clone()
                                    }
                                }),
                                __str_of(&{
                                    let __v = (__get(&payload, "body")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        {
                                            let __v = (match &(job) {
                                                Some(__xlate_dict) => {
                                                    __get(&__xlate_dict, "final_text")
                                                }
                                                None => __xlate_raise(
                                                    "AttributeError",
                                                    "'NoneType' object has no attribute 'get'"
                                                        .to_string(),
                                                ),
                                            })
                                            .clone();
                                            if __truthy(&(__v)) {
                                                (__v).clone()
                                            } else {
                                                serde_json::Value::String(("").to_string())
                                            }
                                        }
                                    }
                                }),
                            ));
                        }
                    }
                    if __truthy(
                        &({
                            let __v = (make_pr).clone();
                            if __v {
                                serde_json::to_value(&(pr_urls)).unwrap()
                            } else {
                                serde_json::to_value(&(__v)).unwrap()
                            }
                        }),
                    ) {
                        self.store.update_job(
                            __str_of(
                                &(((job).as_ref().expect("NoneType is not subscriptable"))
                                    .get("id")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "id"))
                                    })
                                    .clone()),
                            ),
                            HashMap::from([
                                (
                                    "pr_url".to_string(),
                                    serde_json::to_value(&(__xlate_index(&(pr_urls), 0 as i64)))
                                        .unwrap(),
                                ),
                                (
                                    "pr_urls".to_string(),
                                    serde_json::to_value(
                                        &(serde_json::to_string(&pr_urls).unwrap()),
                                    )
                                    .unwrap(),
                                ),
                            ]),
                        );
                    }
                    return Some((
                        200,
                        serde_json::Value::Object(
                            vec![
                                (("ok").to_string(), serde_json::to_value(&(true)).unwrap()),
                                (("branch").to_string(), (branch).clone()),
                                (
                                    ("pushed").to_string(),
                                    serde_json::to_value(&(pushed)).unwrap(),
                                ),
                                (
                                    ("pr_urls").to_string(),
                                    serde_json::to_value(&(pr_urls)).unwrap(),
                                ),
                            ]
                            .into_iter()
                            .collect(),
                        ),
                    ));
                    None
                },
            ));
            match __try_res_25 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_26 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "ValueError") {
                            let __h_res_28 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<(i64, Value)> {
                                    let exc: String = __exc.msg.clone();
                                    return Some((
                                        400,
                                        serde_json::Value::Object(
                                            vec![(
                                                ("error").to_string(),
                                                serde_json::to_value(&(format!("{}", exc)))
                                                    .unwrap(),
                                            )]
                                            .into_iter()
                                            .collect(),
                                        ),
                                    ));
                                    None
                                }),
                            );
                            match __h_res_28 {
                                Ok(__hr) => {
                                    __try_ret_26 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_27 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_27 = Some(__payload);
                        }
                    } else {
                        __try_pend_27 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_27 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_26 {
                return __v;
            }
        }
        unreachable!();
    }
}

// UNIMPLEMENTED: return type of `make_handler` cannot be determined uniquely from its return statements (code-harness/harness/web/app.py:486:0)

pub fn serve(port: i64) {
    let mut app = WebApp::new(port);
    threading.Thread().start();
    let mut server = ThreadingHTTPServer(("127.0.0.1".to_string(), port), make_handler(app));
    println!(
        "AGO CODE HARNESS Web: http://127.0.0.1:{}{}/  (data: {})",
        port,
        app.base_path,
        app.data.display()
    );
    println!(
        "Discord login: {} / GitHub: {} / dev login: {} / fake model: {}",
        if (std::env::var(&"DISCORD_CLIENT_ID").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty())
        {
            "configured"
        } else {
            "NOT configured"
        },
        if (std::env::var(&"GITHUB_CLIENT_ID").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty())
        {
            "configured"
        } else {
            "NOT configured"
        },
        if app.dev_login { "ON" } else { "off" },
        if (std::env::var(&"AGO_HARNESS_FAKE_MODEL").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty())
        {
            "ON"
        } else {
            "off"
        }
    );
    {
        __xlate_install_exc_hook();
        let mut __try_ret_30: Option<()> = None;
        let mut __try_pend_31: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_29 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                server.serve_forever();
                None
            }));
        match __try_res_29 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_30 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "KeyboardInterrupt") {
                        let __h_res_32 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                app._stop = true;
                                None
                            },
                        ));
                        match __h_res_32 {
                            Ok(__hr) => {
                                __try_ret_30 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_31 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_31 = Some(__payload);
                    }
                } else {
                    __try_pend_31 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_31 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_30 {
            return;
        }
    }
}

pub fn _create_project_impl(app: WebApp, user: &Value, body: &Value) -> Value {
    let mut name = {
        let __v = (format!("{}", __get_str(&body, "name", "project"))
            .trim()
            .to_string())
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            "project".to_string()
        }
    };
    let mut source = format!("{}", __get_str(&body, "source", "blank"));
    let mut workspace_root = app.data.join("projects").join(&__str_of(
        &(user)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone(),
    ));
    {
        let __r = if true {
            std::fs::create_dir_all(&workspace_root)
        } else {
            std::fs::create_dir(&workspace_root)
        };
        match __r {
            Ok(()) => (),
            Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        }
    };
    let mut tmp_ws = workspace_root.join(&format!(
        "tmp-{}",
        __xlate_random_bytes(4 as usize)
            .iter()
            .map(|__b| format!("{:02x}", __b))
            .collect::<String>()
    ));
    let mut project: Value = serde_json::Value::Null;
    if source.as_str() == "github" {
        let mut conn = app.store.github(
            ((user)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone())
            .as_i64()
            .unwrap(),
        );
        if !((conn).as_ref().is_some_and(|__x| __truthy(__x))) {
            __xlate_raise("ValueError", format!("{}", "GitHub is not connected"));
        }
        let mut repos_in = {
            let __v = (__get(&body, "github_full_names")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(vec![__get_str(&body, "github_full_name", "")])).unwrap()
            }
        };
        let mut repos: Vec<String> = Vec::<String>::new();
        for item in {
            let __v = (repos_in);
            let mut __items: Vec<Value> = Vec::new();
            if let Some(__o) = __v.as_object() {
                __items = __o.keys().map(|__k| Value::String(__k.clone())).collect();
            } else if let Some(__a) = __v.as_array() {
                __items = __a.clone();
            } else if let Some(__s) = __v.as_str() {
                __items = __s
                    .chars()
                    .map(|__c| Value::String(__c.to_string()))
                    .collect();
            }
            __items.into_iter()
        } {
            let mut full = __str_of(&{
                let __v = (item).clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    serde_json::Value::String(("").to_string())
                }
            });
            if !((__XlatePattern::new(&"[A-Za-z0-9_.-]+/[A-Za-z0-9_.-]+").fullmatch(&full))
                .as_ref()
                .is_some_and(|__x| true))
            {
                __xlate_raise(
                    "ValueError",
                    format!("{}", format!("invalid repository name: {}", full)),
                );
            }
            if !repos.contains(&(full)) {
                repos.push(full.clone());
            }
        }
        if !(!(repos).is_empty()) {
            __xlate_raise("ValueError", format!("{}", "no repository selected"));
        }
        if ((repos).len() as i64) > 5 {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    "at most 5 repositories per project (provisional limit)"
                ),
            );
        }
        let mut _clone = |full: String, dest: &PathBuf| {
            let mut authed = format!(
                "https://x-access-token:{}@github.com/{}.git",
                __str_of(
                    &((conn).as_ref().expect("NoneType is not subscriptable"))
                        .get("access_token")
                        .unwrap_or_else(|| __xlate_raise(
                            "KeyError",
                            format!("'{}'", "access_token")
                        ))
                        .clone()
                ),
                full
            );
            let mut proc = __xlate_subprocess_run(
                &vec![
                    "git".to_string(),
                    "clone".to_string(),
                    "-q".to_string(),
                    authed,
                    dest.to_string_lossy().into_owned(),
                ],
                true,
                false,
                None,
                Some((600) as f64),
                None,
                None,
            );
            if proc.returncode != 0 {
                __xlate_raise(
                    "ValueError",
                    format!("{}", format!("git clone failed: {}", full)),
                );
            }
            _git(
                dest,
                vec![
                    "remote".to_string(),
                    "set-url".to_string(),
                    "origin".to_string(),
                    format!("https://github.com/{}.git", full),
                ],
                300,
            );
        };
        if ((repos).len() as i64) == 1 {
            _clone(__xlate_index(&(repos), 0 as i64), &(tmp_ws));
        } else {
            {
                let __r = if true {
                    std::fs::create_dir_all(&tmp_ws)
                } else {
                    std::fs::create_dir(&tmp_ws)
                };
                match __r {
                    Ok(()) => (),
                    Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                    Err(__e) => __xlate_raise("OSError", __e.to_string()),
                }
            };
            let mut used: HashSet<String> = {
                let __src: HashSet<Value> = (std::collections::HashSet::new());
                __src
                    .into_iter()
                    .map(|__x| __str_of(&(__x)))
                    .collect::<HashSet<String>>()
            };
            for full in repos {
                let mut sub = __xlate_index(
                    &(full
                        .split(&"/")
                        .map(|__s| __s.to_string())
                        .collect::<Vec<String>>()),
                    -1 as i64,
                );
                let (mut base_name, mut n) = (sub, 2);
                while used.contains(&sub) {
                    sub = format!("{}-{}", base_name, n);
                    n += 1;
                }
                {
                    used.insert(sub);
                };
                _clone(full, &(tmp_ws.join(&sub)));
            }
            let mut listing = (repos.iter().cloned().map(|r| format!("- {}", r)))
                .collect::<Vec<_>>()
                .join("\n");
            {
                let __s = &format!("# {}\n\nMulti-repo project:\n{}\n", name, listing);
                std::fs::write(&tmp_ws.join("README.md"), __s).unwrap();
                __s.chars().count() as i64
            };
        }
        project = app.store.create_project(
            ((user)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone())
            .as_i64()
            .unwrap(),
            name,
            "github".to_string(),
            Some(__xlate_index(&(repos), 0 as i64)),
            tmp_ws.to_string_lossy().into_owned(),
            Some(repos),
        );
    } else {
        {
            let __r = if true {
                std::fs::create_dir_all(&tmp_ws)
            } else {
                std::fs::create_dir(&tmp_ws)
            };
            match __r {
                Ok(()) => (),
                Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => (),
                Err(__e) => __xlate_raise("OSError", __e.to_string()),
            }
        };
        __xlate_subprocess_run_uncaptured(
            &vec![
                "git".to_string(),
                "init".to_string(),
                "-q".to_string(),
                tmp_ws.to_string_lossy().into_owned(),
            ],
            true,
            None,
            Some((60) as f64),
            None,
            None,
        );
        {
            let __s = &format!("# {}\n", name);
            std::fs::write(&tmp_ws.join("README.md"), __s).unwrap();
            __s.chars().count() as i64
        };
        _git(&(tmp_ws), vec!["add".to_string(), "-A".to_string()], 300);
        _git(
            &(tmp_ws),
            vec![
                "-c".to_string(),
                "user.email=harness@agobot.app".to_string(),
                "-c".to_string(),
                ("user.name=AGO CODE HARNESS").to_string(),
                "commit".to_string(),
                "-q".to_string(),
                "-m".to_string(),
                ("Initial commit").to_string(),
            ],
            300,
        );
        project = app.store.create_project(
            ((user)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone())
            .as_i64()
            .unwrap(),
            name,
            "blank".to_string(),
            { None },
            tmp_ws.to_string_lossy().into_owned(),
            { None },
        );
    }
    let mut final_ws = workspace_root.join(
        (project)
            .get("id")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
            .clone(),
    );
    {
        std::fs::rename(&tmp_ws, &final_ws).unwrap();
        std::path::PathBuf::from(&final_ws)
    };
    app.store._exec(
        ("UPDATE projects SET workspace=? WHERE id=?").to_string(),
        (
            final_ws.to_string_lossy().into_owned(),
            (project)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone(),
        ),
    );
    project["workspace"] =
        serde_json::to_value(&(final_ws.to_string_lossy().into_owned())).unwrap();
    project
}

fn main() {}
