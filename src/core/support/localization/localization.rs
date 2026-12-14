//! Guild-scoped localization settings and small translation helpers.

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

// UNIMPLEMENTED: import `typing` has runtime use (Mapping) and is not erased (core/support/localization/localization.py:4:0)

// project import `core.support` resolved via crate::

pub use crate::core::support::guild_settings::get_store;

pub const LANGUAGE_SECTION: &str = "localization";

pub const DEFAULT_LOCALE: &str = "ja";

pub const SUPPORTED_LOCALES: (&str, &str, &str, &str, &str, &str, &str, &str) =
    ("en", "ja", "zh", "ko", "id", "th", "ar", "hi");

pub const LOCALE_LABELS: &[(&str, &str)] = &[
    ("en", "English"),
    ("ja", "日本語"),
    ("zh", "简体中文"),
    ("ko", "한국어"),
    ("id", "Bahasa Indonesia"),
    ("th", "ภาษาไทย"),
    ("ar", "العربية"),
    ("hi", "हिन्दी"),
];

pub const LOCALE_FLAGS: &[(&str, &str)] = &[
    ("en", "🇺🇸"),
    ("ja", "🇯🇵"),
    ("zh", "🇨🇳"),
    ("ko", "🇰🇷"),
    ("id", "🇮🇩"),
    ("th", "🇹🇭"),
    ("ar", "🇸🇦"),
    ("hi", "🇮🇳"),
];

pub const _TRANSLATIONS: &[(&str, &[(&str, &str)])] = &[("language_settings_title", &[("en", "Language settings"), ("ja", "言語設定"), ("zh", "语言设置"), ("ko", "언어 설정"), ("id", "Pengaturan bahasa"), ("th", "การตั้งค่าภาษา"), ("ar", "إعدادات اللغة"), ("hi", "भाषा सेटिंग्स")]), ("language_settings_description", &[("en", "Choose the language used by AGOBOT in this server. The setting is shared by all members."), ("ja", "このサーバーで AGOBOT が使用する言語を選択します。設定はサーバー全体で共有されます。"), ("zh", "选择 AGOBOT 在此服务器中使用的语言。设置对所有成员生效。"), ("ko", "이 서버에서 AGOBOT이 사용할 언어를 선택하세요. 모든 멤버에게 적용됩니다."), ("id", "Pilih bahasa yang digunakan AGOBOT di server ini. Pengaturan berlaku untuk semua anggota."), ("th", "เลือกภาษาที่ AGOBOT จะใช้ในเซิร์ฟเวอร์นี้ การตั้งค่านี้มีผลกับสมาชิกทุกคน"), ("ar", "اختر اللغة التي سيستخدمها AGOBOT في هذا الخادم. ينطبق الإعداد على جميع الأعضاء."), ("hi", "इस सर्वर में AGOBOT द्वारा उपयोग की जाने वाली भाषा चुनें। यह सेटिंग सभी सदस्यों पर लागू होगी।")]), ("language_saved", &[("en", "Language changed to {language}."), ("ja", "言語を {language} に変更しました。"), ("zh", "语言已更改为 {language}。"), ("ko", "언어를 {language}(으)로 변경했습니다."), ("id", "Bahasa diubah menjadi {language}."), ("th", "เปลี่ยนภาษาเป็น {language} แล้ว"), ("ar", "تم تغيير اللغة إلى {language}."), ("hi", "भाषा {language} में बदल दी गई है।")]), ("welcome_language", &[("en", "Select a language for this server by reacting below. You can change it later from `/support` → Language settings."), ("ja", "下の国旗にリアクションして、このサーバーの言語を選択してください。後から `/support` → 言語設定で変更できます。"), ("zh", "点击下方国旗为服务器选择语言。之后可以通过 `/support` → 语言设置进行更改。"), ("ko", "아래 국기 리액션으로 서버 언어를 선택하세요. 나중에 `/support` → 언어 설정에서 변경할 수 있습니다."), ("id", "Pilih bahasa server dengan memberikan reaksi bendera di bawah. Anda dapat mengubahnya nanti melalui `/support` → Pengaturan bahasa."), ("th", "เลือกภาษาของเซิร์ฟเวอร์ด้วยการกดรีแอคชันธงด้านล่าง เปลี่ยนภายหลังได้ที่ `/support` → การตั้งค่าภาษา"), ("ar", "اختر لغة الخادم بالتفاعل مع العلم أدناه. يمكنك تغييرها لاحقًا من `/support` ← إعدادات اللغة."), ("hi", "नीचे झंडे पर प्रतिक्रिया देकर सर्वर की भाषा चुनें। बाद में `/support` → भाषा सेटिंग्स से बदल सकते हैं।")])];

pub fn __data__KEY_CATALOG_DIR() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| _REPO_ROOT.join("locales"))
}

pub fn __global__KEY_CATALOGS(
) -> &'static std::sync::Mutex<HashMap<String, HashMap<String, String>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, HashMap<String, String>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

pub fn __data__CATALOG_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        _REPO_ROOT
            .join("core")
            .join("locales")
            .join("ja_to_en.json")
    })
}

pub fn normalize_locale(value: &Value) -> String {
    let mut value = value.clone();
    value = serde_json::to_value(
        &(__xlate_index(
            &(__str_of(&{
                let __v = (value).clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    serde_json::Value::String(("").to_string())
                }
            })
            .to_lowercase()
            .replace("-", "_")
            .split(&"_")
            .map(|__s| __s.to_string())
            .collect::<Vec<String>>()),
            0 as i64,
        )),
    )
    .unwrap();
    __str_of(
        &(if __xlate_value_compare(
            "in",
            &value,
            &serde_json::to_value(&(SUPPORTED_LOCALES)).unwrap(),
        ) {
            __str_of(&(value))
        } else {
            DEFAULT_LOCALE.to_string()
        }),
    )
}

// UNIMPLEMENTED: function `locale_settings` has unannotated parameter(s): store (core/support/localization/localization.py:92:0)

// UNIMPLEMENTED: function `guild_locale` has unannotated parameter(s): store (core/support/localization/localization.py:101:0)

pub fn text(key: String, mut locale: String, values: HashMap<String, Value>) -> String {
    locale = normalize_locale(&(serde_json::to_value(&(locale)).unwrap()));
    let mut result = (__get(
        &__global__KEY_CATALOGS()
            .lock()
            .unwrap()
            .clone()
            .get(&locale)
            .cloned()
            .map(|__v| serde_json::to_value(&(__v)).unwrap())
            .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect())),
        &key,
    ))
    .clone();
    if __xlate_value_compare("is", &result, &{
        let _ = (());
        serde_json::Value::Null
    }) {
        let mut translations = _TRANSLATIONS
            .iter()
            .find(|(__k, _)| *__k == key.as_str())
            .map(|(_, __v)| *__v)
            .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()));
        result = serde_json::Value::String(
            (translations
                .iter()
                .find(|(__k, _)| *__k == locale.as_str())
                .map(|(_, __v)| *__v)
                .unwrap_or(
                    translations
                        .iter()
                        .find(|(__k, _)| *__k == DEFAULT_LOCALE)
                        .map(|(_, __v)| *__v)
                        .unwrap_or(key),
                ))
            .to_string(),
        );
    }
    todo!("UNIMPLEMENTED: keyword arguments are not supported")
}

pub fn tr(
    key: String,
    guild_id: Option<i64>,
    mut locale: Option<String>,
    values: HashMap<String, Value>,
) -> String {
    if locale.is_none() {
        locale = Some(if guild_id.is_some() {
            guild_locale(guild_id.unwrap(), ())
        } else {
            DEFAULT_LOCALE.to_string()
        });
    }
    locale = Some(normalize_locale(
        &(serde_json::to_value(&(locale.clone().unwrap())).unwrap()),
    ));
    let mut result = {
        let __v = (__get(
            &__global__KEY_CATALOGS()
                .lock()
                .unwrap()
                .clone()
                .get(&locale.clone().unwrap())
                .cloned()
                .map(|__v| serde_json::to_value(&(__v)).unwrap())
                .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect())),
            &key,
        ))
        .clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            {
                let __v = (__get(
                    &__global__KEY_CATALOGS()
                        .lock()
                        .unwrap()
                        .clone()
                        .get("en")
                        .cloned()
                        .map(|__v| serde_json::to_value(&(__v)).unwrap())
                        .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect())),
                    &key,
                ))
                .clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    {
                        let __v = (__get(
                            &__global__KEY_CATALOGS()
                                .lock()
                                .unwrap()
                                .clone()
                                .get(DEFAULT_LOCALE)
                                .cloned()
                                .map(|__v| serde_json::to_value(&(__v)).unwrap())
                                .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect())),
                            &key,
                        ))
                        .clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            {
                                let __v = (__get(
                                    &__global__KEY_CATALOGS()
                                        .lock()
                                        .unwrap()
                                        .clone()
                                        .get("ja")
                                        .cloned()
                                        .map(|__v| serde_json::to_value(&(__v)).unwrap())
                                        .unwrap_or(serde_json::Value::Object(
                                            vec![].into_iter().collect(),
                                        )),
                                    &key,
                                ))
                                .clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    {
                                        let __v = (_TRANSLATIONS
                                            .iter()
                                            .find(|(__k, _)| *__k == key.as_str())
                                            .map(|(_, __v)| *__v)
                                            .unwrap_or(serde_json::Value::Object(
                                                vec![].into_iter().collect(),
                                            ))
                                            .iter()
                                            .find(|(__k, _)| *__k == locale.clone().unwrap())
                                            .map(|(_, __v)| *__v))
                                        .clone();
                                        if !(__v).is_empty() {
                                            serde_json::Value::String((__v).to_string())
                                        } else {
                                            {
                                                let __v = (_TRANSLATIONS
                                                    .iter()
                                                    .find(|(__k, _)| *__k == key.as_str())
                                                    .map(|(_, __v)| *__v)
                                                    .unwrap_or(serde_json::Value::Object(
                                                        vec![].into_iter().collect(),
                                                    ))
                                                    .iter()
                                                    .find(|(__k, _)| *__k == DEFAULT_LOCALE)
                                                    .map(|(_, __v)| *__v))
                                                .clone();
                                                if !(__v).is_empty() {
                                                    serde_json::Value::String((__v).to_string())
                                                } else {
                                                    serde_json::to_value(&(key)).unwrap()
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    };
    todo!("UNIMPLEMENTED: keyword arguments are not supported")
}

pub fn translate_text(value: String, locale: String) -> String {
    if (!({
        let _ = &value;
        true
    }) || normalize_locale(&(serde_json::to_value(&(locale)).unwrap())).as_str() != "en"
        || !(_ENGLISH_PAIRS))
    {
        return value;
    }
    let mut result = value;
    for (source, target) in _ENGLISH_PAIRS {
        if result.contains(&source) {
            result = result.replace(&source, &target);
        }
    }
    result
}

pub fn guild_id_for_sender(sender: &Value) -> Option<i64> {
    let mut guild = sender
        .get("guild")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if (__xlate_value_compare("is-not", &guild, &{
        let _ = (());
        serde_json::Value::Null
    }) && ({
        let __v = &(guild
            .get("id")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()));
        (__v.is_boolean() || __v.is_i64() || __v.is_u64())
    })) {
        return Some(
            (guild.get("id").cloned().unwrap_or(serde_json::Value::Null))
                .as_i64()
                .unwrap(),
        );
    }
    let mut parent = sender
        .get("_parent")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if __xlate_value_compare("is-not", &parent, &{
        let _ = (());
        serde_json::Value::Null
    }) {
        let mut value = parent
            .get("guild_id")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap());
        if (value.is_boolean() || value.is_i64() || value.is_u64()) {
            return Some({
                let __v = &(value);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            });
        }
    }
    let mut value = sender
        .get("guild_id")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if (value.is_boolean() || value.is_i64() || value.is_u64()) {
        Some({
            let __v = &(value);
            if let Some(__b) = __v.as_bool() {
                __b as i64
            } else {
                __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
            }
        })
    } else {
        {
            let _ = (());
            None
        }
    }
}

pub fn _translate_embed(embed: &Value, locale: String) {
    for attribute in {
        let __t = (("title".to_string(), "description".to_string()));
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    } {
        let mut value = getattr(embed, attribute, ());
        if ({
            let _ = &value;
            false
        }) {
            setattr(embed, attribute, translate_text(value, locale));
        }
    }
    let mut footer = embed
        .get("footer")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if (__xlate_value_compare("is-not", &footer, &{
        let _ = (());
        serde_json::Value::Null
    }) && ({
        let __v = &(footer
            .get("text")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()));
        (__v.is_string())
    })) {
        embed.set_footer();
    }
    let mut author = embed
        .get("author")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if (__xlate_value_compare("is-not", &author, &{
        let _ = (());
        serde_json::Value::Null
    }) && ({
        let __v = &(author
            .get("name")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()));
        (__v.is_string())
    })) {
        embed.set_author();
    }
    for (index, field) in {
        let __v = (embed
            .get("fields")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()));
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
    }
    .enumerate()
    .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        embed.set_field_at(index);
    }
}

pub fn _translate_view(view: &Value, locale: String) {
    let mut visited: HashSet<i64> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| (__x).as_i64().unwrap())
            .collect::<HashSet<i64>>()
    };
    fn visit(item: &Value) {
        if (__xlate_value_compare("is", &(item).clone(), &{
            let _ = (());
            serde_json::Value::Null
        }) || (item.is_string()
            || false
            || (item.is_boolean() || item.is_i64() || item.is_u64())
            || item.is_f64()
            || item.is_boolean())
            || visited.contains(&id(item)))
        {
            return;
        }
        {
            visited.insert(id(item));
        };
        for attribute in {
            let __t = ((
                "label".to_string(),
                "placeholder".to_string(),
                "title".to_string(),
                "description".to_string(),
                "content".to_string(),
            ));
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
            ]
            .into_iter()
        } {
            let mut value = getattr(item, attribute, ());
            if ({
                let _ = &value;
                false
            }) {
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_1: Option<()> = None;
                    let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_0 =
                        std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                            setattr(item, attribute, translate_text(value, locale));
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
                                if __xlate_exc_matches(&__exc, "AttributeError|TypeError") {
                                    let __h_res_3 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<()> { None }),
                                    );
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
                        return;
                    }
                }
            }
        }
        for option in {
            let __v = (item
                .get("options")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap()))
            .clone();
            if __truthy(&(__v)) {
                Some(__v)
            } else {
                {
                    let _ = (());
                    None
                }
            }
        }
        .into_iter()
        {
            visit(option);
        }
        let mut accessory = item
            .get("accessory")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap());
        if __xlate_value_compare("is-not", &accessory, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            visit(&(accessory));
        }
        for attribute in {
            let __t = ((
                "children".to_string(),
                "items".to_string(),
                "components".to_string(),
            ));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        } {
            let mut children = getattr(item, attribute, ());
            if {
                let _ = (children);
                false
            } {
                for child in children.into_iter() {
                    visit(child);
                }
            }
        }
    }
    visit(view);
}

pub fn localize_kwargs(sender: &Value, kwargs: &Value) -> Value {
    if __truthy(&(__get(&kwargs, "_agobot_skip_localization"))) {
        return (kwargs).clone();
    }
    let mut guild_id = guild_id_for_sender(sender);
    if guild_id.is_none() {
        return (kwargs).clone();
    }
    let mut locale: String = String::new();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<Value> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                locale = guild_locale(guild_id.unwrap(), ());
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
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Value> {
                                return Some((kwargs).clone());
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
    if normalize_locale(&(serde_json::to_value(&(locale)).unwrap())).as_str() != "en" {
        return (kwargs).clone();
    }
    let mut result = serde_json::to_value(&(kwargs)).unwrap_or(serde_json::Value::Null);
    if ({
        let __v = &(__get(&result, "content"));
        (__v.is_string())
    }) {
        result["content"] = serde_json::to_value(
            &(translate_text(
                __str_of(
                    &((result)
                        .get("content")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "content")))
                        .clone()),
                ),
                locale,
            )),
        )
        .unwrap();
    }
    let mut embeds = (__get(&result, "embeds")).clone();
    if __truthy(&(embeds)) {
        for embed in {
            let __v = (embeds);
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
            _translate_embed(&(embed), locale);
        }
    }
    let mut embed = (__get(&result, "embed")).clone();
    if __xlate_value_compare("is-not", &embed, &{
        let _ = (());
        serde_json::Value::Null
    }) {
        _translate_embed(&(embed), locale);
    }
    let mut view = (__get(&result, "view")).clone();
    if __xlate_value_compare("is-not", &view, &{
        let _ = (());
        serde_json::Value::Null
    }) {
        _translate_view(&(view), locale);
    }
    result
}

pub fn localize_object(value: &Value, locale: String) -> Value {
    if (normalize_locale(&(serde_json::to_value(&(locale)).unwrap())).as_str() == "en"
        && value.get("children").is_some())
    {
        _translate_view(value, locale);
    }
    (value).clone()
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FLAG_TO_LOCALE = LOCALE_FLAGS
            .to_vec()
            .iter()
            .filter_map(|__comp_item| {
                let (locale, flag) = __comp_item.clone();
                Some((flag.to_string(), locale))
            })
            .collect::<std::collections::HashMap<_, _>>();
        let mut _REPO_ROOT = crate::core::support::data_paths::repo_root();
        for _locale in {
            let __t = (SUPPORTED_LOCALES);
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
                __t.5.clone(),
                __t.6.clone(),
                __t.7.clone(),
            ]
            .into_iter()
        } {
            let mut _data: Value = serde_json::Value::Null;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_9: Option<()> = None;
                let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_8 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        _data = serde_json::from_str::<serde_json::Value>(
                            &std::fs::read_to_string(
                                &__data__KEY_CATALOG_DIR().join(&format!("{}.json", _locale)),
                            )
                            .unwrap(),
                        )
                        .unwrap();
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
                            if __xlate_exc_matches(&__exc, "FileNotFoundError|OSError|ValueError") {
                                let __h_res_11 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        _data =
                                            serde_json::Value::Object(vec![].into_iter().collect());
                                        None
                                    }),
                                );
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
                    return;
                }
            }
            if (_data.is_object()) {
                {
                    let __k = _locale.to_string();
                    let __v = _data
                        .as_object()
                        .unwrap()
                        .iter()
                        .map(|(__k, __v)| (__k.clone(), __v.clone()))
                        .collect::<Vec<(String, serde_json::Value)>>()
                        .iter()
                        .filter_map(|__comp_item| {
                            let (k, v) = __comp_item.clone();
                            Some((format!("{}", k), __str_of(&v)))
                        })
                        .collect::<std::collections::HashMap<_, _>>();
                    __global__KEY_CATALOGS().lock().unwrap().insert(__k, __v);
                }
            }
        }
        let mut _ENGLISH_CATALOG: Value = serde_json::Value::Null;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_13: Option<()> = None;
            let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_12 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    let mut _ENGLISH_CATALOG: HashMap<String, String> =
                        serde_json::from_str::<serde_json::Value>(
                            &std::fs::read_to_string(&__data__CATALOG_PATH()).unwrap(),
                        )
                        .unwrap();
                    None
                }));
            match __try_res_12 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_13 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "FileNotFoundError|OSError|ValueError") {
                            let __h_res_15 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    _ENGLISH_CATALOG =
                                        serde_json::Value::Object(vec![].into_iter().collect());
                                    None
                                }),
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
                return;
            }
        }
        let mut _ENGLISH_PAIRS = {
            let __v = _ENGLISH_CATALOG
                .as_object()
                .unwrap()
                .iter()
                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                .collect::<Vec<(String, serde_json::Value)>>()
                .iter()
                .cloned()
                .filter_map(|__comp_item| {
                    let (source, target) = __comp_item.clone();
                    if __truthy(
                        &({
                            let __v = (source).clone();
                            if !(__v).is_empty() {
                                {
                                    let __v = (target).clone();
                                    if __truthy(&(__v)) {
                                        serde_json::to_value(
                                            &(__xlate_value_compare(
                                                "!=",
                                                &serde_json::to_value(&(source)).unwrap(),
                                                &target,
                                            )),
                                        )
                                        .unwrap()
                                    } else {
                                        __v
                                    }
                                }
                            } else {
                                serde_json::to_value(&(__v)).unwrap()
                            }
                        }),
                    ) {
                        Some((source, target))
                    } else {
                        None
                    }
                })
                .clone();
            let __rev = true;
            let __kf = |__xlate_elem: (String, Value)| {
                let pair = __xlate_elem;
                (((pair).0).chars().count() as i64)
            };
            let mut __d: Vec<_> = __v
                .into_iter()
                .map(|__x| (__kf(__x.clone()), __x))
                .collect();
            __d.sort_by(|__a, __b| {
                let __o = __a
                    .0
                    .partial_cmp(&__b.0)
                    .unwrap_or(std::cmp::Ordering::Equal);
                if __rev {
                    __o.reverse()
                } else {
                    __o
                }
            });
            __d.into_iter().map(|__p| __p.1).collect::<Vec<_>>()
        };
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
