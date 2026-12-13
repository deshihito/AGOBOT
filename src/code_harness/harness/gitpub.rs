//! Git publishing backends for the push_changes / create_pull_request tools.
//!
//! The agent holds PR authority (user decision 2026-11-30: a harness with
//! strong restrictions is one nobody uses). HOW the authority is exercised
//! depends on the deployment:
//!
//! - CLI: LocalGitBackend — the user's own git/gh credentials on their
//!   machine, exactly like the user running the commands themselves.
//! - Web: GatewayGitBackend — the worker asks the Web app server, which
//!   holds the user's GitHub OAuth token and performs the push / PR call.
//!   The token never enters the worker process or the model's environment.
//!
//! Both return result strings for the model ("OK: ..." / "ERROR: ...").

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

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import os (mapped)

// import subprocess (mapped)

// UNIMPLEMENTED: import `urllib.error` has no Rust mapping (code-harness/harness/gitpub.py:20:0)

// UNIMPLEMENTED: import `urllib.request` has no Rust mapping (code-harness/harness/gitpub.py:21:0)

// import pathlib (mapped)

pub const GIT_IDENTITY: &[&str] = &[
    "-c",
    "user.email=harness@agobot.app",
    "-c",
    "user.name=AGO CODE HARNESS",
];

pub const DEFAULT_MESSAGE: &str = "AGO CODE HARNESS changes";

pub fn _git(d: &PathBuf, args: Vec<String>, timeout: i64) -> (i64, String) {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<(i64, String)> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<(i64, String)> {
                let mut proc = __xlate_subprocess_run(
                    &{
                        let mut __star_3: Vec<String> = Vec::new();
                        __star_3.push("git".to_string());
                        __star_3.push("-C".to_string());
                        __star_3.push(d.to_string_lossy().into_owned());
                        __star_3.extend(args.iter().cloned());
                        __star_3
                    },
                    true,
                    false,
                    None,
                    Some((timeout) as f64),
                    None,
                    None,
                );
                return Some((
                    proc.returncode,
                    format!("{}{}", proc.stdout, proc.stderr).trim().to_string(),
                ));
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
                    if __xlate_exc_matches(&__exc, "FileNotFoundError") {
                        let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<(i64, String)> {
                                return Some((127, ("git not found").to_string()));
                                None
                            },
                        ));
                        match __h_res_4 {
                            Ok(__hr) => {
                                __try_ret_1 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_2 = Some(__hp);
                            }
                        }
                    } else if __xlate_exc_matches(&__exc, "subprocess.TimeoutExpired") {
                        let __h_res_5 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<(i64, String)> {
                                return Some((124, ("git command timed out").to_string()));
                                None
                            },
                        ));
                        match __h_res_5 {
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

pub fn _is_repo(d: &PathBuf) -> bool {
    let (mut code, _) = _git(
        d,
        vec!["rev-parse".to_string(), "--git-dir".to_string()],
        15,
    );
    code == 0
}

// UNIMPLEMENTED: function _resolve_repo: return type annotation has no Rust equivalent in v1 (code-harness/harness/gitpub.py:45:0)

pub fn _current_branch(d: &PathBuf) -> String {
    let (mut code, mut out) = _git(
        d,
        vec!["branch".to_string(), "--show-current".to_string()],
        15,
    );
    if code == 0 {
        out.trim().to_string()
    } else {
        "".to_string()
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct LocalGitBackend {}
impl LocalGitBackend {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub fn push(&self, root: &PathBuf, message: Option<String>, repo: Option<String>) -> String {
        let mut d = _resolve_repo(&(std::path::PathBuf::from(root)), repo);
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            return d;
        }
        let mut branch = _current_branch(d);
        if !(!(branch).is_empty()) {
            return ("ERROR: not on a branch (detached HEAD); nothing to push").to_string();
        }
        let (mut code, mut status) = _git(
            d,
            vec!["status".to_string(), "--porcelain".to_string()],
            120,
        );
        let mut dirty = __xlate_splitlines(&status)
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
            .map(|ln| (*ln).clone())
            .collect::<Vec<_>>();
        let mut committed = "";
        if !(dirty).is_empty() {
            _git(
                d,
                vec![
                    "add".to_string(),
                    "-A".to_string(),
                    "--".to_string(),
                    ".".to_string(),
                    ":(exclude).ago-harness".to_string(),
                ],
                120,
            );
            let (mut code, mut out) = _git(
                d,
                todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
                "commit",
                "-q",
                "-m",
                {
                    let __v = (message).clone();
                    if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                        __v.unwrap()
                    } else {
                        DEFAULT_MESSAGE.to_string()
                    }
                },
            );
            if code != 0 {
                return format!(
                    "ERROR: commit failed: {}",
                    __xlate_slice_str(&out, None, Some(300 as i64), None)
                );
            }
            committed = " (committed pending changes first)";
        }
        let (mut code, mut out) = _git(
            d,
            vec![
                "push".to_string(),
                "origin".to_string(),
                format!("HEAD:refs/heads/{}", branch),
            ],
            120,
        );
        if code != 0 {
            return format!(
                "ERROR: push failed: {}",
                __xlate_slice_str(&out, None, Some(300 as i64), None)
            );
        }
        format!("OK: pushed branch {} to origin{}", branch, committed)
    }
    pub fn pull_request(
        &self,
        root: &PathBuf,
        mut title: Option<String>,
        body: Option<String>,
        repo: Option<String>,
    ) -> String {
        let mut d = _resolve_repo(&(std::path::PathBuf::from(root)), repo);
        if todo!("UNIMPLEMENTED: isinstance target/class is not statically known") {
            return d;
        }
        let mut pushed = self.push(root, { None }, repo);
        if pushed.starts_with(&"ERROR") {
            return pushed;
        }
        let mut branch = _current_branch(d);
        if !((title).as_ref().is_some_and(|__x| !__x.is_empty())) {
            let (_, mut subject) = _git(
                d,
                vec![
                    "log".to_string(),
                    "-1".to_string(),
                    "--pretty=%s".to_string(),
                ],
                15,
            );
            title = Some({
                let __v = (subject.trim().to_string()).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    DEFAULT_MESSAGE.to_string()
                }
            });
        }
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (proc) escape into enclosing scope (code-harness/harness/gitpub.py:116:8)
        let mut out = proc.stdout + proc.stderr.strip();
        if proc.returncode != 0 {
            return format!("ERROR: gh pr create failed: {}", todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"));
        }
        let mut url = out
            .splitlines()
            .into_iter()
            .filter(|ln| ln.strip().startswith("http"))
            .map(|ln| ln.strip())
            .into_iter()
            .next()
            .unwrap_or("");
        format!("OK: pull request created: {}", url || todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"))
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct GatewayGitBackend {
    pub base_url: String,
    pub token: String,
    pub timeout: f64,
}
impl GatewayGitBackend {
    pub fn __xlate_placeholder() -> Self {
        Self {
            base_url: String::new(),
            token: String::new(),
            timeout: 0.0f64,
        }
    }
    pub fn new(base_url: String, token: String, timeout: f64) -> Self {
        let mut __this = Self {
            base_url: String::new(),
            token: String::new(),
            timeout: 0.0f64,
        };
        __this.base_url = {
            let __chars = "/";
            base_url
                .trim_end_matches(|__c: char| __chars.contains(__c))
                .to_string()
        };
        __this.token = token;
        __this.timeout = timeout;
        __this
    }
    pub fn _post(&mut self, path: String, payload: &Value) -> (i64, Value) {
        let mut req = urllib.request.Request(format!("{}{}", self.base_url, path));
        {
            __xlate_install_exc_hook();
            let mut __try_ret_7: Option<(i64, Value)> = None;
            let mut __try_pend_8: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_6 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<(i64, Value)> {
                    // UNIMPLEMENTED: `with` context manager is unsupported (code-harness/harness/gitpub.py:154:12)
                    None
                },
            ));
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
                        if __xlate_exc_matches(&__exc, "urllib.error.HTTPError") {
                            let __h_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<(i64, Value)> {
                                    let exc: String = __exc.msg.clone();
                                    let mut raw = exc.read().decode("utf-8");
                                    {
                                        __xlate_install_exc_hook();
                                        let mut __try_ret_11: Option<(i64, Value)> = None;
                                        let mut __try_pend_12: Option<
                                            Box<dyn std::any::Any + Send>,
                                        > = None;
                                        let __try_res_10 =
                                            std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                                || -> Option<(i64, Value)> {
                                                    return Some((
                                                        exc.code,
                                                        serde_json::from_str::<serde_json::Value>(
                                                            &raw || !("{}").is_empty(),
                                                        )
                                                        .unwrap(),
                                                    ));
                                                    None
                                                },
                                            ));
                                        match __try_res_10 {
                                            Ok(__r) => {
                                                if __r.is_some() {
                                                    __try_ret_11 = __r;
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
                                                        let __h_res_13 = std::panic::catch_unwind(
                                                            std::panic::AssertUnwindSafe(
                                                                || -> Option<(i64, Value)> {
                                                                    return Some((exc.code, serde_json::Value::Object(vec![(("error").to_string(), { let _ = (todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported")); serde_json::Value::Null })].into_iter().collect())));
                                                                    None
                                                                },
                                                            ),
                                                        );
                                                        match __h_res_13 {
                                                            Ok(__hr) => {
                                                                __try_ret_11 = __hr;
                                                            }
                                                            Err(__hp) => {
                                                                __try_pend_12 = Some(__hp);
                                                            }
                                                        }
                                                    } else {
                                                        __try_pend_12 = Some(__payload);
                                                    }
                                                } else {
                                                    __try_pend_12 = Some(__payload);
                                                }
                                            }
                                        }
                                        if let Some(__p) = __try_pend_12 {
                                            std::panic::resume_unwind(__p);
                                        }
                                        if let Some(__v) = __try_ret_11 {
                                            return Some(__v);
                                        }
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
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_14 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<(i64, Value)> {
                                    let exc: String = __exc.msg.clone();
                                    return Some((
                                        0,
                                        serde_json::Value::Object(
                                            vec![(
                                                ("error").to_string(),
                                                serde_json::to_value(
                                                    &(format!(
                                                        "git gateway unreachable: {}: {}",
                                                        "str".to_string(),
                                                        exc
                                                    )),
                                                )
                                                .unwrap(),
                                            )]
                                            .into_iter()
                                            .collect(),
                                        ),
                                    ));
                                    None
                                }),
                            );
                            match __h_res_14 {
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
        }
        unreachable!();
    }
    pub fn push(
        &mut self,
        root: &PathBuf,
        message: Option<String>,
        repo: Option<String>,
    ) -> String {
        let (mut code, mut body) = self._post(
            "/internal/git/push".to_string(),
            &(serde_json::Value::Object(
                vec![
                    (
                        ("message").to_string(),
                        serde_json::to_value(&(message)).unwrap(),
                    ),
                    (("repo").to_string(), serde_json::to_value(&(repo)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        );
        if code != 200 {
            return format!(
                "ERROR: {}",
                __str_of(&{
                    let __v = (__get(&body, "error")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(&(format!("push failed (HTTP {})", code))).unwrap()
                    }
                })
            );
        }
        format!(
            "OK: pushed branch {} ({})",
            __str_of(&__get(&body, "branch")),
            {
                let __v = (__get(&body, "pushed")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::Array(vec![])
                }
            }
            .join(", ")
        )
    }
    pub fn pull_request(
        &mut self,
        root: &PathBuf,
        title: Option<String>,
        body: Option<String>,
        repo: Option<String>,
    ) -> String {
        let (mut code, mut resp) = self._post(
            "/internal/git/pull-request".to_string(),
            &(serde_json::Value::Object(
                vec![
                    (
                        ("title").to_string(),
                        serde_json::to_value(&(title)).unwrap(),
                    ),
                    (("body").to_string(), serde_json::to_value(&(body)).unwrap()),
                    (("repo").to_string(), serde_json::to_value(&(repo)).unwrap()),
                ]
                .into_iter()
                .collect(),
            )),
        );
        if code != 200 {
            return format!(
                "ERROR: {}",
                __str_of(&{
                    let __v = (__get(&resp, "error")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(&(format!("PR creation failed (HTTP {})", code)))
                            .unwrap()
                    }
                })
            );
        }
        let mut urls = {
            let __v = (__get(&resp, "pr_urls")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::Array(vec![])
            }
        };
        format!("{}{}", "OK: pull request created: ", {
            let __v = (urls.join(", ")).clone();
            if !(__v).is_empty() {
                __v
            } else {
                ("(no url returned)").to_string()
            }
        })
    }
}

fn main() {}
