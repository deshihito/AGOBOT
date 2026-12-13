//! DeepAI Code client.
//!
//! Protocol (verified 2026-11-29, same as AGO BOT PR #1142/#1145):
//! - Base https://api.deepai.org/deepai_code, Api-Key header auth.
//! - X-DeepAI-Code-Theos lane probed from candidates, cached, re-probed on 426.
//! - X-DeepAI-Code-Instance: random per process.
//! - X-DeepAI-Code-Machine: sha256 hex of the machine id (raw id never sent).
//! - No redirect following (an invalid key gets a 302 to a login page).
//! - 409 session_busy: wait Retry-After (<=30s) and retry.
//! - Free-only: only models whose catalog theosPerRequest parses to 0 may be
//!   used. The guard fails closed when the catalog cannot be fetched or a
//!   model's price cannot be determined.
//!
//! Credential sources, in order:
//! 1. DEEPAI_API_KEY / DEEPAI_CODE_API_KEY environment variable.
//! 2. Muse dynamic credential surrogate for `custom.deepai-code`, when the
//!    Muse connector helpers are importable (running inside Muse).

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

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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

// import hashlib (mapped)

// import json (mapped)

// import os (mapped)

// import secrets (mapped)

// import sys (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `urllib.error` has no Rust mapping (code-harness/harness/deepai.py:27:0)

// UNIMPLEMENTED: import `urllib.request` has no Rust mapping (code-harness/harness/deepai.py:28:0)

// import pathlib (mapped)

pub const BASE: &str = "https://api.deepai.org/deepai_code";

pub const HOSTS: &[&str] = &["api.deepai.org"];

pub const LANE_CANDIDATES: (&str, &str, &str, &str, &str, &str, &str) =
    ("4", "5", "6", "8", "12", "3", "2");

pub const FALLBACK_MAX_TOKENS: i64 = 16384;

#[derive(Clone, Debug, serde::Serialize)]
pub struct DeepAIError {
    pub message: String,
}
impl DeepAIError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for DeepAIError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct NotFreeModelError {
    pub message: String,
}
impl NotFreeModelError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for NotFreeModelError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

// UNIMPLEMENTED: class _NoRedirect: inheritance from urllib.request.HTTPRedirectHandler is not supported in v1 (code-harness/harness/deepai.py:46:0)

pub fn _machine_fingerprint() -> String {
    for path in {
        let __t = ((
            "/sys/class/dmi/id/product_uuid".to_string(),
            "/etc/machine-id".to_string(),
        ));
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    } {
        let mut value: String = String::new();
        {
            __xlate_install_exc_hook();
            let mut __try_ret_2: Option<String> = None;
            let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_0: u8 = 0;
            let __try_res_1 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                    value = std::fs::read_to_string(&std::path::PathBuf::from(path))
                        .unwrap()
                        .trim()
                        .to_string();
                    None
                }));
            match __try_res_1 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_2 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "OSError") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<String> {
                                    {
                                        __try_jump_0 = 2;
                                        return None;
                                    }
                                    None
                                },
                            ));
                            match __h_res_4 {
                                Ok(__hr) => {
                                    __try_ret_2 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_3 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_3 = Some(__payload);
                        }
                    } else {
                        __try_pend_3 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_3 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_2 {
                return __v;
            }
            if __try_jump_0 == 1 {
                break;
            } else if __try_jump_0 == 2 {
                continue;
            }
        }
        if !(value).is_empty() {
            return __XlateHash::new(
                "sha256",
                &value
                    .split_whitespace()
                    .map(|__s| __s.to_string())
                    .collect::<Vec<String>>()
                    .join("")
                    .to_lowercase()
                    .as_bytes()
                    .to_vec(),
            )
            .hexdigest();
        }
    }
    "".to_string()
}

// UNIMPLEMENTED: function `_is_free` has unannotated parameter(s): value (code-harness/harness/deepai.py:62:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct DeepAIClient {
    pub _api_key: Option<String>,
    pub _timeout: f64,
    pub _instance: String,
    pub _lane: Option<String>,
    pub _catalog: Option<Vec<Value>>,
    pub _surrogate_helper: Option<Value>,
}
impl DeepAIClient {
    pub fn __xlate_placeholder() -> Self {
        Self {
            _api_key: None,
            _timeout: 0.0f64,
            _instance: String::new(),
            _lane: None,
            _catalog: None,
            _surrogate_helper: None,
        }
    }
    pub fn new(api_key: Option<String>, timeout: f64) -> Self {
        let mut __this = Self {
            _api_key: None,
            _timeout: 0.0f64,
            _instance: String::new(),
            _lane: None,
            _catalog: None,
            _surrogate_helper: None,
        };
        __this._api_key = {
            let __v = (api_key).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                Some(__v.unwrap())
            } else {
                {
                    let __v = (std::env::var(&"DEEPAI_CODE_API_KEY").ok()).clone();
                    if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                        Some(__v.unwrap())
                    } else {
                        std::env::var(&"DEEPAI_API_KEY").ok()
                    }
                }
            }
        };
        __this._timeout = timeout;
        __this._instance = __xlate_random_bytes(16 as usize)
            .iter()
            .map(|__b| format!("{:02x}", __b))
            .collect::<String>();
        __this._lane = None;
        __this._catalog = None;
        __this._surrogate_helper = None;
        if !((__this._api_key)
            .as_ref()
            .is_some_and(|__x| !__x.is_empty()))
        {
            __this._surrogate_helper = Some(
                serde_json::to_value(
                    &({
                        let _ = &__this;
                        DeepAIClient::_load_surrogate_helper()
                    }),
                )
                .unwrap(),
            );
        }
        __this
    }
    // UNIMPLEMENTED: return type of `_load_surrogate_helper` cannot be determined uniquely from its return statements (code-harness/harness/deepai.py:82:4)
    pub fn _apply_auth(&mut self, req: Request) {
        if (self._api_key).as_ref().is_some_and(|__x| !__x.is_empty()) {
            req.add_header("Api-Key", self._api_key);
            return;
        }
        if self._surrogate_helper.is_some() {
            self._surrogate_helper
                .add_surrogate_to_request(req, "custom.deepai-code");
            return;
        }
        __xlate_raise("DeepAIError|RuntimeError|Exception", format!("{}", "no DeepAI credential: set DEEPAI_API_KEY or run inside Muse with the custom.deepai-code connector registered"));
    }
    pub fn _call(
        &mut self,
        path: String,
        lane: String,
        payload: Option<Value>,
        timeout: Option<f64>,
    ) -> (i64, Value, Value) {
        let mut headers = serde_json::Value::Object(
            vec![
                (
                    ("User-Agent").to_string(),
                    serde_json::to_value(&("AGO-HARNESS/0.1")).unwrap(),
                ),
                (
                    ("X-DeepAI-Code-Instance").to_string(),
                    serde_json::to_value(&(self._instance)).unwrap(),
                ),
                (
                    ("X-DeepAI-Code-Theos").to_string(),
                    serde_json::to_value(&(lane)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut fp = _machine_fingerprint();
        if !(fp).is_empty() {
            headers["X-DeepAI-Code-Machine"] = serde_json::to_value(&(fp)).unwrap();
        }
        let mut data = ();
        if payload.is_some() {
            data = serde_json::to_string(&payload.clone().unwrap())
                .unwrap()
                .as_bytes()
                .to_vec();
            headers["Content-Type"] = serde_json::to_value(&("application/json")).unwrap();
        }
        let mut req = urllib.request.Request(format!("{}{}", BASE, path));
        self._apply_auth(req);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_6: Option<(i64, Value, Value)> = None;
            let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_5 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<(i64, Value, Value)> {
                    // UNIMPLEMENTED: `with` context manager is unsupported (code-harness/harness/deepai.py:128:12)
                    None
                },
            ));
            match __try_res_5 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_6 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "urllib.error.HTTPError") {
                            let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<(i64, Value, Value)> {
                                    let exc: String = __exc.msg.clone();
                                    let mut body_raw = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
                                    let mut body: Value = serde_json::Value::Null;
                                    {
                                        __xlate_install_exc_hook();
                                        let mut __try_ret_10: Option<(i64, Value, Value)> = None;
                                        let mut __try_pend_11: Option<
                                            Box<dyn std::any::Any + Send>,
                                        > = None;
                                        let __try_res_9 =
                                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                                || -> Option<(i64, Value, Value)> {
                                                    body =
                                                        serde_json::from_str::<serde_json::Value>(
                                                            &body_raw,
                                                        )
                                                        .unwrap();
                                                    None
                                                },
                                            ));
                                        match __try_res_9 {
                                            Ok(__r) => {
                                                if __r.is_some() {
                                                    __try_ret_10 = __r;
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
                                                        let __h_res_12 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<(i64, Value, Value)> {
                                                        body = serde_json::Value::Object(vec![(("error_body").to_string(), serde_json::to_value(&(body_raw)).unwrap())].into_iter().collect());
                                                        None
                                                    }));
                                                        match __h_res_12 {
                                                            Ok(__hr) => {
                                                                __try_ret_10 = __hr;
                                                            }
                                                            Err(__hp) => {
                                                                __try_pend_11 = Some(__hp);
                                                            }
                                                        }
                                                    } else {
                                                        __try_pend_11 = Some(__payload);
                                                    }
                                                } else {
                                                    __try_pend_11 = Some(__payload);
                                                }
                                            }
                                        }
                                        if let Some(__p) = __try_pend_11 {
                                            std::panic::resume_unwind(__p);
                                        }
                                        if let Some(__v) = __try_ret_10 {
                                            return Some(__v);
                                        }
                                    }
                                    return Some((
                                        exc.code,
                                        body,
                                        if exc.headers {
                                            dict(exc.headers.items())
                                        } else {
                                            serde_json::Value::Object(vec![].into_iter().collect())
                                        },
                                    ));
                                    None
                                },
                            ));
                            match __h_res_8 {
                                Ok(__hr) => {
                                    __try_ret_6 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_7 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_7 = Some(__payload);
                        }
                    } else {
                        __try_pend_7 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_7 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_6 {
                return __v;
            }
        }
        unreachable!();
    }
    pub fn _resolve_lane(&mut self) -> String {
        if (self._lane).as_ref().is_some_and(|__x| !__x.is_empty()) {
            return (self._lane).unwrap();
        }
        for cand in {
            let __t = (LANE_CANDIDATES);
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
                __t.5.clone(),
                __t.6.clone(),
            ]
            .into_iter()
        } {
            let (mut status, mut _body, mut _h) = self._call(
                "/models".to_string(),
                cand.to_string(),
                { None },
                Some(((30) as f64)),
            );
            if status == 426 {
                continue;
            }
            if (301, 302).contains(&status) {
                __xlate_raise(
                    "DeepAIError|RuntimeError|Exception",
                    format!("{}", "authentication failed (redirect from /models)"),
                );
            }
            if status != 200 {
                __xlate_raise(
                    "DeepAIError|RuntimeError|Exception",
                    format!("{}", format!("/models probe failed: HTTP {}", status)),
                );
            }
            self._lane = Some(cand.to_string());
            return cand.to_string();
        }
        __xlate_raise(
            "DeepAIError|RuntimeError|Exception",
            format!("{}", "no Theos lane candidate was accepted"),
        );
    }
    pub fn _request(
        &mut self,
        path: String,
        payload: Option<Value>,
        timeout: Option<f64>,
    ) -> (i64, Value) {
        let mut lane = self._resolve_lane();
        let (mut status, mut body, mut headers) = self._call(path, lane, payload, timeout);
        if status == 426 {
            self._lane = None;
            lane = self._resolve_lane();
            let (mut status, mut body, mut headers) = self._call(path, lane, payload, timeout);
        }
        if status == 409 {
            for _ in 0..2 {
                let mut wait = {
                    let __v = (__get(&headers, "Retry-After")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        {
                            let __v = (__get(&headers, "retry-after")).clone();
                            if __truthy(&(__v)) {
                                (__v).clone()
                            } else {
                                serde_json::Value::String(("5").to_string())
                            }
                        }
                    }
                };
                let mut wait_s: f64 = 0.0f64;
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_14: Option<(i64, Value)> = None;
                    let mut __try_pend_15: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_13 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                        || -> Option<(i64, Value)> {
                            wait_s = (wait as f64).min(30.0);
                            None
                        },
                    ));
                    match __try_res_13 {
                        Ok(__r) => {
                            if __r.is_some() {
                                __try_ret_14 = __r;
                            } else {
                            }
                        }
                        Err(__payload) => {
                            if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                let __exc = __exc.clone();
                                if __xlate_exc_matches(&__exc, "ValueError") {
                                    let __h_res_16 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<(i64, Value)> {
                                            wait_s = 5.0;
                                            None
                                        }),
                                    );
                                    match __h_res_16 {
                                        Ok(__hr) => {
                                            __try_ret_14 = __hr;
                                        }
                                        Err(__hp) => {
                                            __try_pend_15 = Some(__hp);
                                        }
                                    }
                                } else {
                                    __try_pend_15 = Some(__payload);
                                }
                            } else {
                                __try_pend_15 = Some(__payload);
                            }
                        }
                    }
                    if let Some(__p) = __try_pend_15 {
                        std::panic::resume_unwind(__p);
                    }
                    if let Some(__v) = __try_ret_14 {
                        return __v;
                    }
                }
                __xlate_time_sleep(wait_s);
                let (mut status, mut body, mut headers) = self._call(path, lane, payload, timeout);
                if status != 409 {
                    break;
                }
            }
        }
        (status, body)
    }
    pub fn catalog(&mut self, refresh: bool) -> Vec<Value> {
        if self._catalog.is_none() || refresh {
            let (mut status, mut body) = self._request("/models".to_string(), { None }, { None });
            if status != 200 || !(body.is_object()) {
                __xlate_raise(
                    "DeepAIError|RuntimeError|Exception",
                    format!("{}", format!("model catalog fetch failed: HTTP {}", status)),
                );
            }
            let mut raw = __get_or(
                &body,
                "data",
                __get_or(&body, "models", serde_json::Value::Array(vec![])),
            );
            self._catalog = Some(if (raw.is_array()) {
                Some(
                    raw.as_array()
                        .unwrap()
                        .clone()
                        .iter()
                        .filter(|m| {
                            ({
                                let __v = &(**m);
                                (__v.is_object())
                            })
                        })
                        .map(|m| (*m).clone())
                        .collect::<Vec<_>>(),
                )
            } else {
                Some({
                    let __src: Vec<String> = (vec![]);
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<Vec<Value>>()
                })
            });
        }
        (self._catalog).unwrap()
    }
    pub fn free_models(&mut self) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::new();
        for m in self.catalog(false) {
            if __xlate_value_compare(
                "==",
                &(__get(&m, "api")).clone(),
                &serde_json::to_value(&("openai-responses")).unwrap(),
            ) {
                continue;
            }
            if _is_free(__get(&m, "theosPerRequest")) {
                out.push(m.clone());
            }
        }
        out
    }
    pub fn ensure_free(&mut self, model: String) {
        for m in self.catalog(false) {
            if __xlate_value_compare(
                "==",
                &(__get(&m, "id")).clone(),
                &serde_json::to_value(&(model)).unwrap(),
            ) {
                if __xlate_value_compare(
                    "==",
                    &(__get(&m, "api")).clone(),
                    &serde_json::to_value(&("openai-responses")).unwrap(),
                ) {
                    __xlate_raise(
                        "NotFreeModelError|DeepAIError|RuntimeError|Exception",
                        format!(
                            "{}",
                            format!("{} is a Responses-only model, not supported", model)
                        ),
                    );
                }
                if _is_free(__get(&m, "theosPerRequest")) {
                    return;
                }
                __xlate_raise("NotFreeModelError|DeepAIError|RuntimeError|Exception", format!("{}", format!("{} is a premier model (theosPerRequest={}); AGO CODE HARNESS is free-only", model, __str_of(&__get(&m, "theosPerRequest")))));
            }
        }
        __xlate_raise(
            "NotFreeModelError|DeepAIError|RuntimeError|Exception",
            format!(
                "{}",
                format!("{} not found in catalog; refusing (fail closed)", model)
            ),
        );
    }
    pub fn _catalog_int(&mut self, model: String, field: String) -> Option<i64> {
        for m in self.catalog(false) {
            if __xlate_value_compare(
                "==",
                &(__get(&m, "id")).clone(),
                &serde_json::to_value(&(model)).unwrap(),
            ) {
                let mut value: i64 = 0i64;
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_18: Option<Option<i64>> = None;
                    let mut __try_pend_19: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_17 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                        || -> Option<Option<i64>> {
                            value =
                                __xlate_parse_int(&__str_of(&__get(&m, &field)).trim().to_string());
                            None
                        },
                    ));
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
                                if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                    let __h_res_20 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<Option<i64>> {
                                            return Some({ None });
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
                        return __v;
                    }
                }
                return if value > 0 {
                    Some(value)
                } else {
                    {
                        let _ = (());
                        None
                    }
                };
            }
        }
        {
            None
        }
    }
    pub fn model_max_tokens(&mut self, model: String) -> Option<i64> {
        self._catalog_int(model, "maxTokens".to_string())
    }
    pub fn model_context_window(&mut self, model: String) -> Option<i64> {
        self._catalog_int(model, "contextWindow".to_string())
    }
    pub fn resolve_max_tokens(
        &mut self,
        model: String,
        messages: Vec<Value>,
        requested: Option<i64>,
    ) -> i64 {
        let mut cap = self.model_max_tokens(model);
        let mut base = if requested.is_some() {
            Some(requested.unwrap())
        } else {
            if cap.is_some() {
                cap.unwrap()
            } else {
                FALLBACK_MAX_TOKENS
            }
        };
        let mut window = self.model_context_window(model);
        if (window).as_ref().is_some_and(|__x| (*__x != 0)) {
            let mut est_in: i64 = 0i64;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_22: Option<i64> = None;
                let mut __try_pend_23: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_21 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                        est_in = __floordiv(
                            ((serde_json::to_string(&messages).unwrap()).chars().count() as i64),
                            3,
                        );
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
                            if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                let __h_res_24 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<i64> {
                                        est_in = 0;
                                        None
                                    }),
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
                    return __v;
                }
            }
            let mut room = window.unwrap() - est_in - 512;
            base = std::cmp::min(base, std::cmp::max(room, 1024));
        }
        std::cmp::max(1, base)
    }
    pub fn chat(
        &mut self,
        model: String,
        mut messages: Vec<Value>,
        tools: Option<Vec<Value>>,
        mut max_tokens: Option<i64>,
        tool_choice: String,
    ) -> Value {
        self.ensure_free(model);
        max_tokens = Some(self.resolve_max_tokens(model, messages, max_tokens));
        if !(!(messages).is_empty())
            || __xlate_value_compare(
                "not-in",
                &(__get(&__xlate_index(&messages, 0 as i64), "role")).clone(),
                &serde_json::to_value(&(("system".to_string(), "developer".to_string()))).unwrap(),
            )
        {
            messages = (vec![serde_json::Value::Object(
                vec![
                    (
                        ("role").to_string(),
                        serde_json::to_value(&("system")).unwrap(),
                    ),
                    (
                        ("content").to_string(),
                        serde_json::to_value(&("You are a coding assistant.")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )])
            .iter()
            .cloned()
            .chain(
                (messages.iter().cloned().collect::<Vec<_>>())
                    .iter()
                    .cloned(),
            )
            .collect::<Vec<_>>();
        }
        let mut payload: Value = serde_json::Value::Object(
            vec![
                (
                    ("model").to_string(),
                    serde_json::to_value(&(model)).unwrap(),
                ),
                (
                    ("messages").to_string(),
                    serde_json::to_value(&(messages)).unwrap(),
                ),
                (
                    ("max_tokens").to_string(),
                    serde_json::to_value(&(max_tokens.unwrap())).unwrap(),
                ),
                (
                    ("stream").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        if (tools).as_ref().is_some_and(|__x| !__x.is_empty()) {
            payload["tools"] = serde_json::to_value(&(tools.clone().unwrap())).unwrap();
            payload["tool_choice"] = serde_json::to_value(&(tool_choice)).unwrap();
        }
        let (mut status, mut body) =
            self._request("/chat/completions".to_string(), Some(payload), { None });
        if (301, 302).contains(&status) {
            __xlate_raise(
                "DeepAIError|RuntimeError|Exception",
                format!("{}", "authentication failed (redirect from chat endpoint)"),
            );
        }
        if status == 403 {
            __xlate_raise(
                "DeepAIError|RuntimeError|Exception",
                format!(
                    "{}",
                    format!(
                        "HTTP 403 from DeepAI Code: {}",
                        __xlate_slice_str(
                            &serde_json::to_string(&body).unwrap(),
                            None,
                            Some(300 as i64),
                            None
                        )
                    )
                ),
            );
        }
        if status != 200 || !(body.is_object()) {
            __xlate_raise(
                "DeepAIError|RuntimeError|Exception",
                format!(
                    "{}",
                    format!(
                        "chat failed: HTTP {}: {}",
                        status,
                        __xlate_slice_str(
                            &serde_json::to_string(&body).unwrap(),
                            None,
                            Some(500 as i64),
                            None
                        )
                    )
                ),
            );
        }
        body
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct GatewayClient {
    pub base_url: String,
    pub token: String,
    pub timeout: f64,
    pub _models_cache: Option<Vec<Value>>,
}
impl GatewayClient {
    pub fn __xlate_placeholder() -> Self {
        Self {
            base_url: String::new(),
            token: String::new(),
            timeout: 0.0f64,
            _models_cache: None,
        }
    }
    pub fn new(base_url: String, token: String, timeout: f64) -> Self {
        let mut __this = Self {
            base_url: String::new(),
            token: String::new(),
            timeout: 0.0f64,
            _models_cache: None,
        };
        __this.base_url = {
            let __chars = "/";
            base_url
                .trim_end_matches(|__c: char| __chars.contains(__c))
                .to_string()
        };
        __this.token = token;
        __this.timeout = timeout;
        __this._models_cache = None;
        __this
    }
    pub fn _post(&mut self, path: String, payload: &Value) -> Value {
        let mut req = urllib.request.Request(format!("{}{}", self.base_url, path));
        {
            __xlate_install_exc_hook();
            let mut __try_ret_26: Option<Value> = None;
            let mut __try_pend_27: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_25 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                    // UNIMPLEMENTED: `with` context manager is unsupported (code-harness/harness/deepai.py:306:12)
                    None
                }));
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
                        if __xlate_exc_matches(&__exc, "urllib.error.HTTPError") {
                            let __h_res_28 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                    let exc: String = __exc.msg.clone();
                                    let mut raw = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
                                    __xlate_raise(
                                        "DeepAIError|RuntimeError|Exception",
                                        format!(
                                            "{}",
                                            format!("model gateway HTTP {}: {}", exc.code, raw)
                                        ),
                                    );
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
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_29 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                    let exc: String = __exc.msg.clone();
                                    __xlate_raise(
                                        "DeepAIError|RuntimeError|Exception",
                                        format!(
                                            "{}",
                                            format!(
                                                "model gateway unreachable: {}: {}",
                                                "str".to_string(),
                                                exc
                                            )
                                        ),
                                    );
                                    None
                                }),
                            );
                            match __h_res_29 {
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
    pub fn ensure_free(&mut self, model: String) {
        let mut body = self._post(
            "/internal/model/check".to_string(),
            &(serde_json::Value::Object(
                vec![(
                    ("model").to_string(),
                    serde_json::to_value(&(model)).unwrap(),
                )]
                .into_iter()
                .collect(),
            )),
        );
        if !(__truthy(&(__get(&body, "free")))) {
            __xlate_raise(
                "NotFreeModelError|DeepAIError|RuntimeError|Exception",
                format!("{}", {
                    let __v = (__get(&body, "error")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(&(format!("{} is not a free model", model))).unwrap()
                    }
                }),
            );
        }
    }
    pub fn free_models(&mut self) -> Vec<Value> {
        if self._models_cache.is_none() {
            let mut req = urllib
                .request
                .Request(format!("{}{}", self.base_url, "/internal/model/models"));
            // UNIMPLEMENTED: `with` context manager is unsupported (code-harness/harness/deepai.py:324:12)
        }
        (self._models_cache).unwrap()
    }
    pub fn _catalog_int(&mut self, model: String, field: String) -> Option<i64> {
        for m in self.free_models() {
            if __xlate_value_compare(
                "==",
                &(__get(&m, "id")).clone(),
                &serde_json::to_value(&(model)).unwrap(),
            ) {
                let mut value: i64 = 0i64;
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_31: Option<Option<i64>> = None;
                    let mut __try_pend_32: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_30 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                        || -> Option<Option<i64>> {
                            value =
                                __xlate_parse_int(&__str_of(&__get(&m, &field)).trim().to_string());
                            None
                        },
                    ));
                    match __try_res_30 {
                        Ok(__r) => {
                            if __r.is_some() {
                                __try_ret_31 = __r;
                            } else {
                            }
                        }
                        Err(__payload) => {
                            if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                let __exc = __exc.clone();
                                if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                    let __h_res_33 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<Option<i64>> {
                                            return Some({ None });
                                            None
                                        }),
                                    );
                                    match __h_res_33 {
                                        Ok(__hr) => {
                                            __try_ret_31 = __hr;
                                        }
                                        Err(__hp) => {
                                            __try_pend_32 = Some(__hp);
                                        }
                                    }
                                } else {
                                    __try_pend_32 = Some(__payload);
                                }
                            } else {
                                __try_pend_32 = Some(__payload);
                            }
                        }
                    }
                    if let Some(__p) = __try_pend_32 {
                        std::panic::resume_unwind(__p);
                    }
                    if let Some(__v) = __try_ret_31 {
                        return __v;
                    }
                }
                return if value > 0 {
                    Some(value)
                } else {
                    {
                        let _ = (());
                        None
                    }
                };
            }
        }
        {
            None
        }
    }
    pub fn model_max_tokens(&mut self, model: String) -> Option<i64> {
        self._catalog_int(model, "maxTokens".to_string())
    }
    pub fn model_context_window(&mut self, model: String) -> Option<i64> {
        self._catalog_int(model, "contextWindow".to_string())
    }
    pub fn chat(
        &mut self,
        model: String,
        messages: Vec<Value>,
        tools: Option<Vec<Value>>,
        max_tokens: Option<i64>,
        tool_choice: String,
    ) -> Value {
        self._post(
            "/internal/model/chat".to_string(),
            &(serde_json::Value::Object(
                vec![
                    (
                        ("model").to_string(),
                        serde_json::to_value(&(model)).unwrap(),
                    ),
                    (
                        ("messages").to_string(),
                        serde_json::to_value(&(messages)).unwrap(),
                    ),
                    (
                        ("tools").to_string(),
                        serde_json::to_value(&(tools)).unwrap(),
                    ),
                    (
                        ("max_tokens").to_string(),
                        serde_json::to_value(&(max_tokens)).unwrap(),
                    ),
                    (
                        ("tool_choice").to_string(),
                        serde_json::to_value(&(tool_choice)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            )),
        )
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeDeepAIClient {
    pub calls: i64,
}
impl FakeDeepAIClient {
    pub fn __xlate_placeholder() -> Self {
        Self { calls: 0i64 }
    }
    pub fn new() -> Self {
        Self { calls: 0 }
    }
    pub fn catalog(&self) -> Vec<Value> {
        vec![serde_json::Value::Object(
            vec![
                (
                    ("id").to_string(),
                    serde_json::to_value(&("fake-1")).unwrap(),
                ),
                (
                    ("name").to_string(),
                    serde_json::to_value(&("Fake Model")).unwrap(),
                ),
                (
                    ("theosPerRequest").to_string(),
                    serde_json::to_value(&("0")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )]
    }
    pub fn free_models(&self) -> Vec<Value> {
        self.catalog()
    }
    pub fn ensure_free(&self, model: String) {
        if model.as_str() != "fake-1" && !(!(model).is_empty()) {
            __xlate_raise(
                "NotFreeModelError|DeepAIError|RuntimeError|Exception",
                format!("{}", "fake client only serves fake-1"),
            );
        }
    }
    pub fn chat(
        &self,
        model: String,
        messages: Vec<Value>,
        tools: Option<Vec<Value>>,
        max_tokens: Option<i64>,
        tool_choice: String,
    ) -> Value {
        self.calls += 1;
        if ({
            let __v = (self.calls == 1).clone();
            if __v {
                (tools).map(|__x| serde_json::to_value(&(__x)).unwrap())
            } else {
                Some(serde_json::to_value(&(__v)).unwrap())
            }
        })
        .as_ref()
        .is_some_and(|__x| __truthy(__x))
        {
            let mut msg = serde_json::Value::Object(
                vec![
                    (
                        ("role").to_string(),
                        serde_json::to_value(&("assistant")).unwrap(),
                    ),
                    (
                        ("content").to_string(),
                        serde_json::to_value(&(())).unwrap(),
                    ),
                    (
                        ("tool_calls").to_string(),
                        serde_json::to_value(
                            &(vec![serde_json::Value::Object(
                                vec![
                                    (
                                        ("id").to_string(),
                                        serde_json::to_value(&("fake1")).unwrap(),
                                    ),
                                    (
                                        ("type").to_string(),
                                        serde_json::to_value(&("function")).unwrap(),
                                    ),
                                    (
                                        ("function").to_string(),
                                        (serde_json::Value::Object(
                                            vec![
                                                (
                                                    ("name").to_string(),
                                                    serde_json::to_value(&("edit_file")).unwrap(),
                                                ),
                                                (
                                                    ("arguments").to_string(),
                                                    serde_json::to_value(
                                                        &(serde_json::to_string(
                                                            &serde_json::Value::Object(
                                                                vec![
                                                                    (
                                                                        ("path").to_string(),
                                                                        serde_json::to_value(
                                                                            &("calc.py"),
                                                                        )
                                                                        .unwrap(),
                                                                    ),
                                                                    (
                                                                        ("old_text").to_string(),
                                                                        serde_json::to_value(
                                                                            &("return a - b"),
                                                                        )
                                                                        .unwrap(),
                                                                    ),
                                                                    (
                                                                        ("new_text").to_string(),
                                                                        serde_json::to_value(
                                                                            &("return a + b"),
                                                                        )
                                                                        .unwrap(),
                                                                    ),
                                                                ]
                                                                .into_iter()
                                                                .collect(),
                                                            ),
                                                        )
                                                        .unwrap()),
                                                    )
                                                    .unwrap(),
                                                ),
                                            ]
                                            .into_iter()
                                            .collect(),
                                        ))
                                        .clone(),
                                    ),
                                ]
                                .into_iter()
                                .collect(),
                            )]),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            );
            return serde_json::Value::Object(
                vec![
                    (
                        ("choices").to_string(),
                        serde_json::to_value(
                            &(vec![serde_json::Value::Object(
                                vec![
                                    (("message").to_string(), (msg).clone()),
                                    (
                                        ("finish_reason").to_string(),
                                        serde_json::to_value(&("tool_calls")).unwrap(),
                                    ),
                                ]
                                .into_iter()
                                .collect(),
                            )]),
                        )
                        .unwrap(),
                    ),
                    (
                        ("usage").to_string(),
                        (serde_json::Value::Object(
                            vec![
                                (
                                    ("prompt_tokens").to_string(),
                                    serde_json::to_value(&(10)).unwrap(),
                                ),
                                (
                                    ("completion_tokens").to_string(),
                                    serde_json::to_value(&(5)).unwrap(),
                                ),
                                (
                                    ("total_tokens").to_string(),
                                    serde_json::to_value(&(15)).unwrap(),
                                ),
                            ]
                            .into_iter()
                            .collect(),
                        ))
                        .clone(),
                    ),
                ]
                .into_iter()
                .collect(),
            );
        }
        let mut msg = serde_json::Value::Object(
            vec![
                (
                    ("role").to_string(),
                    serde_json::to_value(&("assistant")).unwrap(),
                ),
                (
                    ("content").to_string(),
                    serde_json::to_value(&("Fake run finished.")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        serde_json::Value::Object(
            vec![
                (
                    ("choices").to_string(),
                    serde_json::to_value(
                        &(vec![serde_json::Value::Object(
                            vec![
                                (("message").to_string(), (msg).clone()),
                                (
                                    ("finish_reason").to_string(),
                                    serde_json::to_value(&("stop")).unwrap(),
                                ),
                            ]
                            .into_iter()
                            .collect(),
                        )]),
                    )
                    .unwrap(),
                ),
                (
                    ("usage").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("prompt_tokens").to_string(),
                                serde_json::to_value(&(8)).unwrap(),
                            ),
                            (
                                ("completion_tokens").to_string(),
                                serde_json::to_value(&(3)).unwrap(),
                            ),
                            (
                                ("total_tokens").to_string(),
                                serde_json::to_value(&(11)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
}

fn main() {}
