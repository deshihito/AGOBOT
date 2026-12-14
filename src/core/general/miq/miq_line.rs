//! MIQ の LINE 風レンダラ・アゴ合成・フォーマット登録表。元 cogs/general.py から分割。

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
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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
fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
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
struct __XlateMt19937 {
    mt: [u32; 624],
    index: usize,
}
impl __XlateMt19937 {
    fn from_seed_words(key: &[u32]) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = 19650218u32;
        for i in 1..624 {
            mt[i] = 1812433253u32
                .wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30))
                .wrapping_add(i as u32);
        }
        let mut i: usize = 1;
        let mut j: usize = 0;
        let k = if 624 > key.len() { 624 } else { key.len() };
        for _ in 0..k {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1664525u32)))
                .wrapping_add(key[j])
                .wrapping_add(j as u32);
            i += 1;
            j += 1;
            if i >= 624 {
                mt[0] = mt[623];
                i = 1;
            }
            if j >= key.len() {
                j = 0;
            }
        }
        for _ in 0..623 {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1566083941u32)))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= 624 {
                mt[0] = mt[623];
                i = 1;
            }
        }
        mt[0] = 0x80000000u32;
        Self { mt, index: 624 }
    }
    fn from_u128(mut v: u128) -> Self {
        let mut key = Vec::new();
        while v > 0 {
            key.push((v & 0xffffffff) as u32);
            v >>= 32;
        }
        if key.is_empty() {
            key.push(0);
        }
        Self::from_seed_words(&key)
    }
    fn from_i64(seed: i64) -> Self {
        Self::from_u128(seed.unsigned_abs() as u128)
    }
    fn genrand_u32(&mut self) -> u32 {
        const MAG01: [u32; 2] = [0u32, 0x9908b0dfu32];
        if self.index >= 624 {
            for kk in 0..227 {
                let y = (self.mt[kk] & 0x80000000u32) | (self.mt[kk + 1] & 0x7fffffffu32);
                self.mt[kk] = self.mt[kk + 397] ^ (y >> 1) ^ MAG01[(y & 1) as usize];
            }
            for kk in 227..623 {
                let y = (self.mt[kk] & 0x80000000u32) | (self.mt[kk + 1] & 0x7fffffffu32);
                self.mt[kk] = self.mt[kk - 227] ^ (y >> 1) ^ MAG01[(y & 1) as usize];
            }
            let y = (self.mt[623] & 0x80000000u32) | (self.mt[0] & 0x7fffffffu32);
            self.mt[623] = self.mt[396] ^ (y >> 1) ^ MAG01[(y & 1) as usize];
            self.index = 0;
        }
        let mut y = self.mt[self.index];
        self.index += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c5680u32;
        y ^= (y << 15) & 0xefc60000u32;
        y ^= y >> 18;
        y
    }
    fn genrand_res53(&mut self) -> f64 {
        let a = (self.genrand_u32() >> 5) as f64;
        let b = (self.genrand_u32() >> 6) as f64;
        (a * 67108864.0 + b) * (1.0 / 9007199254740992.0)
    }
    fn getrandbits_u128(&mut self, mut k: u32) -> u128 {
        if k == 0 {
            return 0;
        }
        let mut res: u128 = 0;
        let mut shift: u32 = 0;
        while k > 32 {
            res |= (self.genrand_u32() as u128) << shift;
            shift += 32;
            k -= 32;
        }
        res |= ((self.genrand_u32() >> (32 - k)) as u128) << shift;
        res
    }
    fn randbelow_u128(&mut self, n: u128) -> u128 {
        if n <= 1 {
            return 0;
        }
        let k = 128 - n.leading_zeros();
        loop {
            let r = self.getrandbits_u128(k);
            if r < n {
                return r;
            }
        }
    }
    fn randbelow(&mut self, n: u64) -> u64 {
        self.randbelow_u128(n as u128) as u64
    }
}
fn __xlate_rng() -> &'static std::sync::Mutex<__XlateMt19937> {
    static RNG: std::sync::OnceLock<std::sync::Mutex<__XlateMt19937>> = std::sync::OnceLock::new();
    RNG.get_or_init(|| {
        let ns = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos() as i64)
            .unwrap_or(0);
        std::sync::Mutex::new(__XlateMt19937::from_i64(ns))
    })
}
fn __xlate_rand_seed(seed: i64) {
    *__xlate_rng().lock().unwrap() = __XlateMt19937::from_i64(seed);
}
fn __xlate_rand_seed_u128(seed: u128) {
    *__xlate_rng().lock().unwrap() = __XlateMt19937::from_u128(seed);
}
fn __xlate_rand_random() -> f64 {
    __xlate_rng().lock().unwrap().genrand_res53()
}
fn __xlate_rand_uniform(a: f64, b: f64) -> f64 {
    a + (b - a) * __xlate_rand_random()
}
fn __xlate_rand_randint(a: i64, b: i64) -> i64 {
    if a > b {
        __xlate_raise("ValueError", "empty range for randrange()".to_string());
    }
    let span: u128 = (b as i128 - a as i128 + 1) as u128;
    let r = __xlate_rng().lock().unwrap().randbelow_u128(span);
    (a as i128 + r as i128) as i64
}
fn __xlate_rand_randrange(start: i64, stop: i64, step: i64) -> i64 {
    if step == 0 {
        __xlate_raise("ValueError", "zero step for randrange()".to_string());
    }
    let width = stop as i128 - start as i128;
    let n = if step > 0 && width > 0 {
        (width + step as i128 - 1) / step as i128
    } else if step < 0 && width < 0 {
        (width + step as i128 + 1) / step as i128
    } else {
        __xlate_raise("ValueError", "empty range for randrange()".to_string());
    };
    let r = __xlate_rng().lock().unwrap().randbelow_u128(n as u128);
    (start as i128 + (step as i128) * (r as i128)) as i64
}
fn __xlate_rand_choice<T: Clone>(xs: &[T]) -> T {
    if xs.is_empty() {
        __xlate_raise(
            "IndexError",
            "Cannot choose from an empty sequence".to_string(),
        );
    }
    let idx = __xlate_rng().lock().unwrap().randbelow(xs.len() as u64) as usize;
    xs[idx].clone()
}
fn __xlate_rand_shuffle<T>(xs: &mut [T]) {
    let mut rng = __xlate_rng().lock().unwrap();
    for i in (1..xs.len()).rev() {
        let j = rng.randbelow((i + 1) as u64) as usize;
        xs.swap(i, j);
    }
}

#[allow(dead_code)]
#[derive(Clone)]
struct __XlateRandom {
    mt: std::rc::Rc<std::cell::RefCell<__XlateMt19937>>,
    gauss_next: std::rc::Rc<std::cell::RefCell<Option<f64>>>,
}
impl std::fmt::Debug for __XlateRandom {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<random.Random object>")
    }
}
impl __XlateRandom {
    fn new_seeded(__seed: i64) -> Self {
        Self {
            mt: std::rc::Rc::new(std::cell::RefCell::new(__XlateMt19937::from_i64(__seed))),
            gauss_next: std::rc::Rc::new(std::cell::RefCell::new(None)),
        }
    }
    fn new_unseeded() -> Self {
        let __ns = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|__d| __d.as_nanos() as i64)
            .unwrap_or(0);
        Self::new_seeded(__ns ^ ((std::process::id() as i64) << 32))
    }
    fn reseed_unseeded(&self) {
        let __fresh = Self::new_unseeded();
        *self.mt.borrow_mut() =
            std::mem::replace(&mut *__fresh.mt.borrow_mut(), __XlateMt19937::from_i64(0));
        *self.gauss_next.borrow_mut() = None;
    }
    fn seed(&self, __seed: i64) {
        *self.mt.borrow_mut() = __XlateMt19937::from_i64(__seed);
        *self.gauss_next.borrow_mut() = None;
    }
    fn random(&self) -> f64 {
        self.mt.borrow_mut().genrand_res53()
    }
    fn getrandbits(&self, __k: i64) -> i64 {
        if __k < 0 {
            __xlate_raise(
                "ValueError",
                "number of bits must be non-negative".to_string(),
            );
        }
        if __k == 0 {
            return 0;
        }
        self.mt.borrow_mut().getrandbits_u128(__k as u32) as i64
    }
    fn randbytes(&self, __n: i64) -> Vec<u8> {
        if __n < 0 {
            __xlate_raise("ValueError", "negative argument not allowed".to_string());
        }
        let __bits = self.getrandbits(__n * 8);
        let mut __out = Vec::with_capacity(__n as usize);
        let mut __v = __bits as u64;
        for _ in 0..__n {
            __out.push((__v & 0xff) as u8);
            __v >>= 8;
        }
        __out
    }
    fn randbelow(&self, __n: u64) -> u64 {
        self.mt.borrow_mut().randbelow(__n)
    }
    fn randint(&self, __a: i64, __b: i64) -> i64 {
        if __a > __b {
            __xlate_raise("ValueError", "empty range for randrange()".to_string());
        }
        let __span: u128 = (__b as i128 - __a as i128 + 1) as u128;
        let __r = self.mt.borrow_mut().randbelow_u128(__span);
        (__a as i128 + __r as i128) as i64
    }
    fn randrange(&self, __start: i64, __stop: i64, __step: i64) -> i64 {
        if __step == 0 {
            __xlate_raise("ValueError", "zero step for randrange()".to_string());
        }
        let __width = __stop as i128 - __start as i128;
        let __n = if __step > 0 && __width > 0 {
            (__width + __step as i128 - 1) / __step as i128
        } else if __step < 0 && __width < 0 {
            (__width + __step as i128 + 1) / __step as i128
        } else {
            __xlate_raise("ValueError", "empty range for randrange()".to_string())
        };
        let __r = self.mt.borrow_mut().randbelow_u128(__n as u128);
        (__start as i128 + (__step as i128) * (__r as i128)) as i64
    }
    fn uniform(&self, __a: f64, __b: f64) -> f64 {
        __a + (__b - __a) * self.random()
    }
    fn choice<T: Clone>(&self, __xs: &[T]) -> T {
        if __xs.is_empty() {
            __xlate_raise(
                "IndexError",
                "Cannot choose from an empty sequence".to_string(),
            );
        }
        let __idx = self.randbelow(__xs.len() as u64) as usize;
        __xs[__idx].clone()
    }
    fn shuffle<T>(&self, __xs: &mut [T]) {
        for __i in (1..__xs.len()).rev() {
            let __j = self.randbelow((__i + 1) as u64) as usize;
            __xs.swap(__i, __j);
        }
    }
    fn sample<T: Clone>(&self, __pop: &[T], __k: i64) -> Vec<T> {
        let __n = __pop.len() as i64;
        if __k < 0 || __k > __n {
            __xlate_raise(
                "ValueError",
                "Sample larger than population or is negative".to_string(),
            );
        }
        let __k = __k as usize;
        let __n = __n as usize;
        let mut __result: Vec<T> = Vec::with_capacity(__k);
        // CPython setsize threshold: pool method for small n,
        // selected-set method otherwise. The randbelow call
        // sequence differs between the two, so the switch point
        // must match CPython exactly.
        let mut __setsize: usize = 21;
        if __k > 5 {
            __setsize += 4usize.pow(((__k * 3) as f64).log(4.0).ceil() as u32);
        }
        if __n <= __setsize {
            let mut __pool: Vec<T> = __pop.to_vec();
            for __i in 0..__k {
                let __j = self.randbelow((__n - __i) as u64) as usize;
                __result.push(__pool[__j].clone());
                __pool[__j] = __pool[__n - __i - 1].clone();
            }
        } else {
            let mut __selected = std::collections::HashSet::new();
            for _ in 0..__k {
                let mut __j = self.randbelow(__n as u64) as usize;
                while __selected.contains(&__j) {
                    __j = self.randbelow(__n as u64) as usize;
                }
                __selected.insert(__j);
                __result.push(__pop[__j].clone());
            }
        }
        __result
    }
    fn sample_counts<T: Clone>(&self, __pop: &[T], __k: i64, __counts: &[i64]) -> Vec<T> {
        if __counts.len() != __pop.len() {
            __xlate_raise(
                "ValueError",
                "The number of counts does not match the population".to_string(),
            );
        }
        let mut __cum: Vec<i64> = Vec::with_capacity(__counts.len());
        let mut __acc: i64 = 0;
        for __c in __counts {
            __acc += *__c;
            __cum.push(__acc);
        }
        let __total = __cum.pop().unwrap_or(0);
        if __total <= 0 {
            __xlate_raise(
                "ValueError",
                "Total of counts must be greater than zero".to_string(),
            );
        }
        let __range: Vec<i64> = (0..__total).collect();
        let __selections = self.sample(&__range, __k);
        __selections
            .iter()
            .map(|__s| {
                let __idx = __cum.partition_point(|__c| __c <= __s);
                __pop[__idx].clone()
            })
            .collect()
    }
    fn choices<T: Clone>(
        &self,
        __pop: &[T],
        __weights: Option<&[f64]>,
        __cum_weights: Option<&[f64]>,
        __k: i64,
    ) -> Vec<T> {
        if __k < 0 {
            // CPython: repeat(None, negative) is empty.
            return Vec::new();
        }
        let __n = __pop.len();
        if __weights.is_none() && __cum_weights.is_none() {
            let __nf = __n as f64;
            return (0..__k)
                .map(|_| {
                    let __idx = (self.random() * __nf).floor() as usize;
                    __pop[__idx.min(__n - 1)].clone()
                })
                .collect();
        }
        if __weights.is_some() && __cum_weights.is_some() {
            __xlate_raise(
                "TypeError",
                "Cannot specify both weights and cumulative weights".to_string(),
            );
        }
        let __cum: Vec<f64> = match (__weights, __cum_weights) {
            (Some(__w), None) => {
                let mut __acc = 0.0f64;
                __w.iter()
                    .map(|__x| {
                        __acc += *__x;
                        __acc
                    })
                    .collect()
            }
            (None, Some(__c)) => __c.to_vec(),
            _ => unreachable!(),
        };
        if __cum.len() != __n {
            __xlate_raise(
                "ValueError",
                "The number of weights does not match the population".to_string(),
            );
        }
        let __total = __cum.last().copied().unwrap_or(0.0) + 0.0;
        if __total <= 0.0 {
            __xlate_raise(
                "ValueError",
                "Total of weights must be greater than zero".to_string(),
            );
        }
        if !__total.is_finite() {
            __xlate_raise("ValueError", "Total of weights must be finite".to_string());
        }
        (0..__k)
            .map(|_| {
                let __x = self.random() * __total;
                // bisect_right(cum, x, 0, n-1)
                let __idx = __cum[..__n - 1].partition_point(|__c| *__c <= __x);
                __pop[__idx].clone()
            })
            .collect()
    }
    fn gauss(&self, __mu: f64, __sigma: f64) -> f64 {
        let __z = {
            let mut __next = self.gauss_next.borrow_mut();
            match __next.take() {
                Some(__v) => __v,
                None => {
                    let __x2pi = self.random() * std::f64::consts::TAU;
                    let __g2rad = (-2.0 * (1.0 - self.random()).ln()).sqrt();
                    *__next = Some(__x2pi.sin() * __g2rad);
                    __x2pi.cos() * __g2rad
                }
            }
        };
        __mu + __z * __sigma
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateSystemRandom;
impl __XlateSystemRandom {
    fn new() -> Self {
        Self
    }
    fn urandom_u64(&self) -> u64 {
        use std::io::Read;
        let mut __buf = [0u8; 8];
        std::fs::File::open("/dev/urandom")
            .and_then(|mut __f| __f.read_exact(&mut __buf))
            .expect("failed to read /dev/urandom");
        u64::from_le_bytes(__buf)
    }
    fn random(&self) -> f64 {
        // 53-bit like CPython's SystemRandom.random (getrandbits(53) / 2**53
        // is not what CPython does; it uses (urandom >> ) -- the exact
        // construction is unobservable for an unseeded source.
        (self.urandom_u64() >> 11) as f64 * (1.0 / 9007199254740992.0)
    }
    fn randbelow(&self, __n: u64) -> u64 {
        if __n <= 1 {
            return 0;
        }
        let __k = 64 - (__n - 1).leading_zeros();
        loop {
            let __r = if __k >= 64 {
                self.urandom_u64()
            } else {
                self.urandom_u64() >> (64 - __k)
            };
            if __r < __n {
                return __r;
            }
        }
    }
    fn randint(&self, __a: i64, __b: i64) -> i64 {
        if __a > __b {
            __xlate_raise("ValueError", "empty range for randrange()".to_string());
        }
        let __span = (__b as i128 - __a as i128 + 1) as u64;
        __a + self.randbelow(__span) as i64
    }
    fn randrange(&self, __start: i64, __stop: i64, __step: i64) -> i64 {
        if __step == 0 {
            __xlate_raise("ValueError", "zero step for randrange()".to_string());
        }
        let __width = __stop as i128 - __start as i128;
        let __n = if __step > 0 && __width > 0 {
            (__width + __step as i128 - 1) / __step as i128
        } else if __step < 0 && __width < 0 {
            (__width + __step as i128 + 1) / __step as i128
        } else {
            __xlate_raise("ValueError", "empty range for randrange()".to_string())
        };
        __start + __step * self.randbelow(__n as u64) as i64
    }
    fn uniform(&self, __a: f64, __b: f64) -> f64 {
        __a + (__b - __a) * self.random()
    }
    fn choice<T: Clone>(&self, __xs: &[T]) -> T {
        if __xs.is_empty() {
            __xlate_raise(
                "IndexError",
                "Cannot choose from an empty sequence".to_string(),
            );
        }
        __xs[self.randbelow(__xs.len() as u64) as usize].clone()
    }
    fn shuffle<T>(&self, __xs: &mut [T]) {
        for __i in (1..__xs.len()).rev() {
            let __j = self.randbelow((__i + 1) as u64) as usize;
            __xs.swap(__i, __j);
        }
    }
    fn seed(&self, __seed: i64) {
        let _ = __seed;
    }
    fn getrandbits(&self, __k: i64) -> i64 {
        if __k < 0 {
            __xlate_raise(
                "ValueError",
                "number of bits must be non-negative".to_string(),
            );
        }
        if __k == 0 {
            return 0;
        }
        if __k >= 64 {
            return self.urandom_u64() as i64;
        }
        (self.urandom_u64() >> (64 - __k)) as i64
    }
}
#[allow(dead_code)]
fn __xlate_with_global_random<R>(__f: impl FnOnce(&__XlateRandom) -> R) -> R {
    // Run an instance method against the module-global MT state
    // by swapping it into a temporary instance and back, so the
    // randbelow/random call sequence is exactly CPython's
    // module-level one.
    let mut __guard = __xlate_rng().lock().unwrap();
    let mut __tmp = __XlateMt19937::from_i64(0);
    std::mem::swap(&mut *__guard, &mut __tmp);
    let __inst = __XlateRandom {
        mt: std::rc::Rc::new(std::cell::RefCell::new(__tmp)),
        gauss_next: std::rc::Rc::new(std::cell::RefCell::new(None)),
    };
    let __out = __f(&__inst);
    let __back = std::rc::Rc::try_unwrap(__inst.mt)
        .map(|__c| __c.into_inner())
        .unwrap_or_else(|_| __XlateMt19937::from_i64(0));
    *__guard = __back;
    __out
}
#[allow(dead_code)]
fn __xlate_rand_sample<T: Clone>(__pop: &[T], __k: i64) -> Vec<T> {
    __xlate_with_global_random(|__r| __r.sample(__pop, __k))
}
#[allow(dead_code)]
fn __xlate_rand_sample_counts<T: Clone>(__pop: &[T], __k: i64, __counts: &[i64]) -> Vec<T> {
    __xlate_with_global_random(|__r| __r.sample_counts(__pop, __k, __counts))
}
#[allow(dead_code)]
fn __xlate_rand_choices<T: Clone>(
    __pop: &[T],
    __weights: Option<&[f64]>,
    __cum_weights: Option<&[f64]>,
    __k: i64,
) -> Vec<T> {
    __xlate_with_global_random(|__r| __r.choices(__pop, __weights, __cum_weights, __k))
}
#[allow(dead_code)]
fn __xlate_rand_gauss(__mu: f64, __sigma: f64) -> f64 {
    static __NEXT: std::sync::Mutex<Option<f64>> = std::sync::Mutex::new(None);
    let __z = {
        let mut __next = __NEXT.lock().unwrap();
        match __next.take() {
            Some(__v) => __v,
            None => {
                let __x2pi = __xlate_rand_random() * std::f64::consts::TAU;
                let __g2rad = (-2.0 * (1.0 - __xlate_rand_random()).ln()).sqrt();
                *__next = Some(__x2pi.sin() * __g2rad);
                __x2pi.cos() * __g2rad
            }
        }
    };
    __mu + __z * __sigma
}

#[derive(Clone, Debug)]
enum __XlatePilColor {
    Int(i64),
    Tuple(Vec<i64>),
    Name(String),
}
#[derive(Clone)]
struct __XlateImageInner {
    mode: String,
    w: i64,
    h: i64,
    px: Vec<u8>,
    format: Option<String>,
}
#[derive(Clone)]
struct __XlateImage(std::rc::Rc<std::cell::RefCell<__XlateImageInner>>);
impl std::fmt::Debug for __XlateImage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let im = self.0.borrow();
        write!(
            f,
            "<PIL.Image.Image mode={} size={}x{} px={:?}>",
            im.mode, im.w, im.h, im.px
        )
    }
}
#[derive(Clone, Debug)]
struct __XlateImageDraw {
    img: __XlateImage,
}
fn __pil_channels(mode: &str) -> usize {
    match mode {
        "L" => 1,
        "LA" => 2,
        "RGB" => 3,
        "RGBA" => 4,
        _ => __xlate_raise("ValueError", format!("unsupported image mode {:?}", mode)),
    }
}
fn __pil_l_of(r: u8, g: u8, b: u8) -> u8 {
    ((r as u32 * 19595 + g as u32 * 38470 + b as u32 * 7471 + 0x8000) >> 16) as u8
}
fn __pil_named_color(name: &str) -> Option<(u8, u8, u8)> {
    let lower = name.to_ascii_lowercase();
    if let Some(hex) = lower.strip_prefix('#') {
        if hex.len() == 6 {
            if let Ok(v) = u32::from_str_radix(hex, 16) {
                return Some((
                    ((v >> 16) & 255) as u8,
                    ((v >> 8) & 255) as u8,
                    (v & 255) as u8,
                ));
            }
        }
        if hex.len() == 3 {
            let cs: Vec<char> = hex.chars().collect();
            let p = |c: char| c.to_digit(16).map(|d| (d * 17) as u8);
            if let (Some(r), Some(g), Some(b)) = (p(cs[0]), p(cs[1]), p(cs[2])) {
                return Some((r, g, b));
            }
        }
        return None;
    }
    Some(match lower.as_str() {
        "black" => (0, 0, 0),
        "white" => (255, 255, 255),
        "red" => (255, 0, 0),
        "green" => (0, 128, 0),
        "lime" => (0, 255, 0),
        "blue" => (0, 0, 255),
        "yellow" => (255, 255, 0),
        "cyan" | "aqua" => (0, 255, 255),
        "magenta" | "fuchsia" => (255, 0, 255),
        "gray" | "grey" => (128, 128, 128),
        "silver" => (192, 192, 192),
        "maroon" => (128, 0, 0),
        "olive" => (128, 128, 0),
        "purple" => (128, 0, 128),
        "teal" => (0, 128, 128),
        "navy" => (0, 0, 128),
        "orange" => (255, 165, 0),
        "pink" => (255, 192, 203),
        "brown" => (165, 42, 42),
        "gold" => (255, 215, 0),
        "transparent" => (0, 0, 0),
        _ => return None,
    })
}
impl __XlatePilColor {
    fn to_px(&self, mode: &str) -> Vec<u8> {
        let ch = __pil_channels(mode);
        match self {
            __XlatePilColor::Name(name) => {
                let (r, g, b) = match __pil_named_color(name) {
                    Some(c) => c,
                    None => {
                        __xlate_raise("ValueError", format!("unknown color specifier: {:?}", name))
                    }
                };
                match mode {
                    "L" => vec![__pil_l_of(r, g, b)],
                    "LA" => vec![__pil_l_of(r, g, b), 255],
                    "RGB" => vec![r, g, b],
                    _ => vec![r, g, b, 255],
                }
            }
            __XlatePilColor::Int(v) => {
                // Pillow treats an int color as a packed little-endian
                // value, clamped per channel by masking.
                let bytes = (*v as u32).to_le_bytes();
                match mode {
                    "L" => vec![if *v > 255 {
                        255
                    } else if *v < 0 {
                        0
                    } else {
                        *v as u8
                    }],
                    _ => bytes[..ch].to_vec(),
                }
            }
            __XlatePilColor::Tuple(vals) => {
                let ok = match mode {
                    "L" => vals.len() == 1,
                    "LA" => vals.len() == 1 || vals.len() == 2,
                    _ => vals.len() == 1 || vals.len() == 3 || vals.len() == 4,
                };
                if !ok {
                    __xlate_raise(
                        "TypeError",
                        "color must be int or tuple of matching length".to_string(),
                    );
                }
                let mut out: Vec<u8> = vals.iter().map(|v| (*v).clamp(0, 255) as u8).collect();
                if mode == "RGBA" && out.len() == 3 {
                    out.push(255);
                }
                out.truncate(ch);
                while out.len() < ch {
                    out.push(0);
                }
                out
            }
        }
    }
}
impl __XlateImage {
    fn new(mode: &str, w: i64, h: i64, color: __XlatePilColor) -> Self {
        let ch = __pil_channels(mode);
        if w < 0 || h < 0 {
            __xlate_raise("ValueError", "Width and height must be >= 0".to_string());
        }
        let px0 = color.to_px(mode);
        let mut px = Vec::with_capacity((w * h) as usize * ch);
        for _ in 0..(w * h) {
            px.extend_from_slice(&px0);
        }
        __XlateImage(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateImageInner {
                mode: mode.to_string(),
                w,
                h,
                px,
                format: None,
            },
        )))
    }
    fn from_inner(mode: &str, w: i64, h: i64, px: Vec<u8>) -> Self {
        __XlateImage(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateImageInner {
                mode: mode.to_string(),
                w,
                h,
                px,
                format: None,
            },
        )))
    }
    fn mode(&self) -> String {
        self.0.borrow().mode.clone()
    }
    fn format(&self) -> Option<String> {
        self.0.borrow().format.clone()
    }
    fn width(&self) -> i64 {
        self.0.borrow().w
    }
    fn height(&self) -> i64 {
        self.0.borrow().h
    }
    fn size(&self) -> (i64, i64) {
        let im = self.0.borrow();
        (im.w, im.h)
    }
    fn copy(&self) -> Self {
        let im = self.0.borrow();
        __XlateImage::from_inner(&im.mode.clone(), im.w, im.h, im.px.clone())
    }
    fn tobytes(&self) -> Vec<u8> {
        self.0.borrow().px.clone()
    }
    fn getpixel_l(&self, x: i64, y: i64) -> i64 {
        self.getpixel_px(x, y)[0] as i64
    }
    fn getpixel_rgb(&self, x: i64, y: i64) -> (i64, i64, i64) {
        let p = self.getpixel_px(x, y);
        (p[0] as i64, p[1] as i64, p[2] as i64)
    }
    fn getpixel_rgba(&self, x: i64, y: i64) -> (i64, i64, i64, i64) {
        let p = self.getpixel_px(x, y);
        (p[0] as i64, p[1] as i64, p[2] as i64, p[3] as i64)
    }
    fn getpixel_la(&self, x: i64, y: i64) -> (i64, i64) {
        let p = self.getpixel_px(x, y);
        (p[0] as i64, p[1] as i64)
    }
    fn getpixel_px(&self, x: i64, y: i64) -> Vec<u8> {
        let im = self.0.borrow();
        if x < 0 || y < 0 || x >= im.w || y >= im.h {
            __xlate_raise("IndexError", "image index out of range".to_string());
        }
        let ch = __pil_channels(&im.mode);
        let i = ((y * im.w + x) as usize) * ch;
        im.px[i..i + ch].to_vec()
    }
    fn putpixel(&self, x: i64, y: i64, color: __XlatePilColor) {
        let mut im = self.0.borrow_mut();
        if x < 0 || y < 0 || x >= im.w || y >= im.h {
            __xlate_raise("IndexError", "image index out of range".to_string());
        }
        let ch = __pil_channels(&im.mode);
        let p = color.to_px(&im.mode.clone());
        let i = ((y * im.w + x) as usize) * ch;
        im.px[i..i + ch].copy_from_slice(&p);
    }
    fn convert(&self, mode: &str) -> Self {
        let im = self.0.borrow();
        if im.mode == mode {
            return __XlateImage::from_inner(mode, im.w, im.h, im.px.clone());
        }
        let ch = __pil_channels(&im.mode);
        let mut out = Vec::with_capacity((im.w * im.h) as usize * __pil_channels(mode));
        for i in (0..im.px.len()).step_by(ch) {
            let p = &im.px[i..i + ch];
            let (r, g, b, a) = match im.mode.as_str() {
                "L" => (p[0], p[0], p[0], 255),
                "LA" => (p[0], p[0], p[0], p[1]),
                "RGB" => (p[0], p[1], p[2], 255),
                _ => (p[0], p[1], p[2], p[3]),
            };
            match mode {
                "L" => out.push(__pil_l_of(r, g, b)),
                "LA" => {
                    out.push(__pil_l_of(r, g, b));
                    out.push(a);
                }
                "RGB" => out.extend_from_slice(&[r, g, b]),
                "RGBA" => out.extend_from_slice(&[r, g, b, a]),
                _ => __xlate_raise(
                    "ValueError",
                    format!("conversion from {} to {} not supported", im.mode, mode),
                ),
            }
        }
        __XlateImage::from_inner(mode, im.w, im.h, out)
    }
    fn crop(&self, x0: i64, y0: i64, x1: i64, y1: i64) -> Self {
        let im = self.0.borrow();
        let ch = __pil_channels(&im.mode);
        let (w, h) = (x1 - x0, y1 - y0);
        let mut out = vec![0u8; (w.max(0) * h.max(0)) as usize * ch];
        for y in 0..h {
            for x in 0..w {
                let (sx, sy) = (x0 + x, y0 + y);
                if sx >= 0 && sy >= 0 && sx < im.w && sy < im.h {
                    let si = ((sy * im.w + sx) as usize) * ch;
                    let di = ((y * w + x) as usize) * ch;
                    out[di..di + ch].copy_from_slice(&im.px[si..si + ch]);
                }
            }
        }
        __XlateImage::from_inner(&im.mode.clone(), w, h, out)
    }
    fn paste(&self, src: &__XlateImage, x: i64, y: i64, mask: Option<&__XlateImage>) {
        // Convert source to destination mode first (Pillow does this
        // when modes differ and no mask is given; with a mask the
        // source must already match, except L/RGB/RGBA promotion
        // through convert is pixel-identical for the proven modes).
        let dst_mode = self.mode();
        let src_c = if src.mode() == dst_mode {
            src.copy()
        } else {
            src.convert(&dst_mode)
        };
        let (sw, sh) = src_c.size();
        if let Some(m) = mask {
            if m.size() != (sw, sh) {
                __xlate_raise("ValueError", "images do not match".to_string());
            }
        }
        let mask_px: Option<(i64, i64, Vec<u8>, usize)> = mask.map(|m| {
            let mi = m.0.borrow();
            (mi.w, mi.h, mi.px.clone(), __pil_channels(&mi.mode))
        });
        let src_px = src_c.0.borrow().px.clone();
        let mut im = self.0.borrow_mut();
        let ch = __pil_channels(&im.mode);
        for sy in 0..sh {
            for sx in 0..sw {
                let (dx, dy) = (x + sx, y + sy);
                if dx < 0 || dy < 0 || dx >= im.w || dy >= im.h {
                    continue;
                }
                let si = ((sy * sw + sx) as usize) * ch;
                let di = ((dy * im.w + dx) as usize) * ch;
                match &mask_px {
                    None => {
                        im.px[di..di + ch].copy_from_slice(&src_px[si..si + ch]);
                    }
                    Some((mw, _mh, mpx, mch)) => {
                        // Mask value: L band, or alpha band of LA/RGBA.
                        let mi = ((sy * mw + sx) as usize) * mch;
                        let mv = if *mch == 1 {
                            mpx[mi]
                        } else {
                            mpx[mi + mch - 1]
                        } as u32;
                        for c in 0..ch {
                            let s = src_px[si + c] as u32;
                            let d = im.px[di + c] as u32;
                            im.px[di + c] = ((s * mv + d * (255 - mv) + 127) / 255) as u8;
                        }
                    }
                }
            }
        }
    }
    fn putalpha_int(&self, alpha: i64) {
        let mut im = self.0.borrow_mut();
        let ch = __pil_channels(&im.mode);
        if ch < 2 {
            __xlate_raise("ValueError", "image has no alpha channel".to_string());
        }
        for i in (0..im.px.len()).step_by(ch) {
            im.px[i + ch - 1] = alpha.clamp(0, 255) as u8;
        }
    }
    fn putalpha_img(&self, alpha: &__XlateImage) {
        let (aw, ah) = alpha.size();
        let apx = alpha.convert("L").0.borrow().px.clone();
        let mut im = self.0.borrow_mut();
        if aw != im.w || ah != im.h {
            __xlate_raise("ValueError", "alpha image size does not match".to_string());
        }
        let ch = __pil_channels(&im.mode);
        if ch < 2 {
            __xlate_raise("ValueError", "image has no alpha channel".to_string());
        }
        for (n, i) in (0..im.px.len()).step_by(ch).enumerate() {
            im.px[i + ch - 1] = apx[n];
        }
    }
    fn split(&self) -> Vec<__XlateImage> {
        let im = self.0.borrow();
        let ch = __pil_channels(&im.mode);
        (0..ch)
            .map(|c| {
                let px: Vec<u8> = (0..im.px.len()).step_by(ch).map(|i| im.px[i + c]).collect();
                __XlateImage::from_inner("L", im.w, im.h, px)
            })
            .collect()
    }
    fn getbbox(&self) -> Option<(i64, i64, i64, i64)> {
        let im = self.0.borrow();
        let ch = __pil_channels(&im.mode);
        let (mut x0, mut y0, mut x1, mut y1) = (im.w, im.h, -1i64, -1i64);
        for y in 0..im.h {
            for x in 0..im.w {
                let i = ((y * im.w + x) as usize) * ch;
                if im.px[i..i + ch].iter().any(|&v| v != 0) {
                    x0 = x0.min(x);
                    y0 = y0.min(y);
                    x1 = x1.max(x);
                    y1 = y1.max(y);
                }
            }
        }
        if x1 < 0 {
            None
        } else {
            Some((x0, y0, x1 + 1, y1 + 1))
        }
    }
    fn png_bytes(&self) -> Vec<u8> {
        let im = self.0.borrow();
        let ch = __pil_channels(&im.mode);
        let color_type: u8 = match im.mode.as_str() {
            "L" => 0,
            "RGB" => 2,
            "LA" => 4,
            _ => 6,
        };
        let mut raw: Vec<u8> = Vec::new();
        let row = (im.w as usize) * ch;
        for y in 0..im.h as usize {
            raw.push(0u8);
            raw.extend_from_slice(&im.px[y * row..(y + 1) * row]);
        }
        // zlib stream of stored deflate blocks
        let mut idat: Vec<u8> = vec![0x78, 0x01];
        let mut chunks = raw.chunks(65535).peekable();
        if raw.is_empty() {
            idat.extend_from_slice(&[1, 0, 0, 0xff, 0xff]);
        }
        while let Some(chunk) = chunks.next() {
            let last = chunks.peek().is_none();
            idat.push(if last { 1 } else { 0 });
            let len = chunk.len() as u16;
            idat.extend_from_slice(&len.to_le_bytes());
            idat.extend_from_slice(&(!len).to_le_bytes());
            idat.extend_from_slice(chunk);
        }
        let mut adler: u32 = 1;
        let (mut a, mut b) = (1u32, 0u32);
        for &byte in &raw {
            a = (a + byte as u32) % 65521;
            b = (b + a) % 65521;
        }
        adler = (b << 16) | a;
        idat.extend_from_slice(&adler.to_be_bytes());
        fn crc32(data: &[u8]) -> u32 {
            let mut crc: u32 = 0xffffffff;
            for &byte in data {
                crc ^= byte as u32;
                for _ in 0..8 {
                    crc = if crc & 1 != 0 {
                        (crc >> 1) ^ 0xedb88320
                    } else {
                        crc >> 1
                    };
                }
            }
            !crc
        }
        fn chunk(out: &mut Vec<u8>, name: &[u8; 4], data: &[u8]) {
            out.extend_from_slice(&(data.len() as u32).to_be_bytes());
            out.extend_from_slice(name);
            out.extend_from_slice(data);
            let mut crc_data = name.to_vec();
            crc_data.extend_from_slice(data);
            out.extend_from_slice(&crc32(&crc_data).to_be_bytes());
        }
        let mut out: Vec<u8> = vec![137, 80, 78, 71, 13, 10, 26, 10];
        let mut ihdr: Vec<u8> = Vec::new();
        ihdr.extend_from_slice(&(im.w as u32).to_be_bytes());
        ihdr.extend_from_slice(&(im.h as u32).to_be_bytes());
        ihdr.extend_from_slice(&[8, color_type, 0, 0, 0]);
        chunk(&mut out, b"IHDR", &ihdr);
        chunk(&mut out, b"IDAT", &idat);
        chunk(&mut out, b"IEND", &[]);
        out
    }
}
fn __pil_blend(a: &__XlateImage, b: &__XlateImage, alpha: f64) -> __XlateImage {
    let (ai, bi) = (a.0.borrow(), b.0.borrow());
    if ai.mode != bi.mode || ai.w != bi.w || ai.h != bi.h {
        __xlate_raise("ValueError", "images do not match".to_string());
    }
    let px: Vec<u8> = ai
        .px
        .iter()
        .zip(bi.px.iter())
        .map(|(&x, &y)| (x as f64 * (1.0 - alpha) + y as f64 * alpha) as u8)
        .collect();
    __XlateImage::from_inner(&ai.mode.clone(), ai.w, ai.h, px)
}
fn __pil_composite(a: &__XlateImage, b: &__XlateImage, mask: &__XlateImage) -> __XlateImage {
    let out = b.copy();
    out.paste(a, 0, 0, Some(mask));
    out
}
fn __pil_merge(mode: &str, bands: Vec<__XlateImage>) -> __XlateImage {
    let ch = __pil_channels(mode);
    if bands.len() != ch {
        __xlate_raise("ValueError", "band count does not match mode".to_string());
    }
    let (w, h) = bands[0].size();
    let band_px: Vec<Vec<u8>> = bands
        .iter()
        .map(|b| b.convert("L").0.borrow().px.clone())
        .collect();
    let mut px = vec![0u8; (w * h) as usize * ch];
    for n in 0..(w * h) as usize {
        for c in 0..ch {
            px[n * ch + c] = band_px[c][n];
        }
    }
    __XlateImage::from_inner(mode, w, h, px)
}
fn __pil_difference(a: &__XlateImage, b: &__XlateImage) -> __XlateImage {
    let (ai, bi) = (a.0.borrow(), b.0.borrow());
    if ai.mode != bi.mode || ai.w != bi.w || ai.h != bi.h {
        __xlate_raise("ValueError", "images do not match".to_string());
    }
    let px: Vec<u8> = ai
        .px
        .iter()
        .zip(bi.px.iter())
        .map(|(&x, &y)| x.abs_diff(y))
        .collect();
    __XlateImage::from_inner(&ai.mode.clone(), ai.w, ai.h, px)
}
fn __pil_mirror(a: &__XlateImage) -> __XlateImage {
    let im = a.0.borrow();
    let ch = __pil_channels(&im.mode);
    let mut px = vec![0u8; im.px.len()];
    for y in 0..im.h {
        for x in 0..im.w {
            let si = ((y * im.w + (im.w - 1 - x)) as usize) * ch;
            let di = ((y * im.w + x) as usize) * ch;
            px[di..di + ch].copy_from_slice(&im.px[si..si + ch]);
        }
    }
    __XlateImage::from_inner(&im.mode.clone(), im.w, im.h, px)
}
fn __pil_flip(a: &__XlateImage) -> __XlateImage {
    let im = a.0.borrow();
    let ch = __pil_channels(&im.mode);
    let mut px = vec![0u8; im.px.len()];
    for y in 0..im.h {
        for x in 0..im.w {
            let si = (((im.h - 1 - y) * im.w + x) as usize) * ch;
            let di = ((y * im.w + x) as usize) * ch;
            px[di..di + ch].copy_from_slice(&im.px[si..si + ch]);
        }
    }
    __XlateImage::from_inner(&im.mode.clone(), im.w, im.h, px)
}
fn __pil_invert(a: &__XlateImage) -> __XlateImage {
    let im = a.0.borrow();
    if im.mode == "RGBA" || im.mode == "LA" {
        __xlate_raise("ValueError", format!("not supported for mode {}", im.mode));
    }
    let px: Vec<u8> = im.px.iter().map(|&v| 255 - v).collect();
    __XlateImage::from_inner(&im.mode.clone(), im.w, im.h, px)
}
impl __XlateImageDraw {
    fn set_px(&self, x: i64, y: i64, color: &[u8]) {
        let mut im = self.img.0.borrow_mut();
        if x < 0 || y < 0 || x >= im.w || y >= im.h {
            return;
        }
        let ch = __pil_channels(&im.mode);
        let i = ((y * im.w + x) as usize) * ch;
        im.px[i..i + ch].copy_from_slice(color);
    }
    fn rectangle(
        &self,
        x0: i64,
        y0: i64,
        x1: i64,
        y1: i64,
        fill: Option<__XlatePilColor>,
        outline: Option<__XlatePilColor>,
        width: i64,
    ) {
        if x1 < x0 {
            __xlate_raise(
                "ValueError",
                "x1 must be greater than or equal to x0".to_string(),
            );
        }
        if y1 < y0 {
            __xlate_raise(
                "ValueError",
                "y1 must be greater than or equal to y0".to_string(),
            );
        }
        let mode = self.img.mode();
        if let Some(f) = &fill {
            let c = f.to_px(&mode);
            for y in y0..=y1 {
                for x in x0..=x1 {
                    self.set_px(x, y, &c);
                }
            }
        }
        if let Some(o) = &outline {
            let c = o.to_px(&mode);
            let w = width.max(1);
            for i in 0..w {
                for x in (x0 + i)..=(x1 - i) {
                    self.set_px(x, y0 + i, &c);
                    self.set_px(x, y1 - i, &c);
                }
                for y in (y0 + i)..=(y1 - i) {
                    self.set_px(x0 + i, y, &c);
                    self.set_px(x1 - i, y, &c);
                }
            }
        }
    }
    fn line(&self, pts: &[(i64, i64)], fill: __XlatePilColor) {
        let mode = self.img.mode();
        let c = fill.to_px(&mode);
        for pair in pts.windows(2) {
            let (mut x, mut y) = pair[0];
            let (x1, y1) = pair[1];
            let dx = (x1 - x).abs();
            let dy = -(y1 - y).abs();
            let sx = if x < x1 { 1 } else { -1 };
            let sy = if y < y1 { 1 } else { -1 };
            let mut err = dx + dy;
            loop {
                self.set_px(x, y, &c);
                if x == x1 && y == y1 {
                    break;
                }
                let e2 = 2 * err;
                if e2 >= dy {
                    err += dy;
                    x += sx;
                }
                if e2 <= dx {
                    err += dx;
                    y += sy;
                }
            }
        }
        if pts.len() == 1 {
            self.set_px(pts[0].0, pts[0].1, &c);
        }
    }
    fn point(&self, pts: &[(i64, i64)], fill: __XlatePilColor) {
        let mode = self.img.mode();
        let c = fill.to_px(&mode);
        for &(x, y) in pts {
            self.set_px(x, y, &c);
        }
    }
}

macro_rules! __xlate_flag_type {
    ($name:ident, $kind:literal, $(($flag:literal, $bit:expr)),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
        struct $name { value: i64 }
        impl $name {
            fn new(value: i64) -> Self { Self { value } }
            fn from_flags(__flags: Vec<(&str, bool)>) -> Self {
                let mut __v: i64 = 0;
                for (__n, __on) in __flags {
                    let __bit: i64 = match __n {
                        $($flag => $bit,)+
                        _ => __xlate_raise("TypeError", format!("'{}' is not a valid {} name.", __n, $kind)),
                    };
                    if __on { __v |= __bit; } else { __v &= !__bit; }
                }
                Self { value: __v }
            }
            fn with_flags(mut self, __flags: Vec<(&str, bool)>) -> Self {
                for (__n, __on) in __flags {
                    let __bit: i64 = match __n {
                        $($flag => $bit,)+
                        _ => __xlate_raise("TypeError", format!("'{}' is not a valid {} name.", __n, $kind)),
                    };
                    if __on { self.value |= __bit; } else { self.value &= !__bit; }
                }
                self
            }
            fn get_value(&self) -> i64 { self.value }
            fn get_flag(&self, __n: &str) -> bool {
                let __bit: i64 = match __n {
                    $($flag => $bit,)+
                    _ => __xlate_raise("AttributeError", format!("'{}' object has no attribute '{}'", stringify!($name), __n)),
                };
                self.value & __bit == __bit
            }
            fn set_flag(&mut self, __n: &str, __on: bool) {
                let __bit: i64 = match __n {
                    $($flag => $bit,)+
                    _ => __xlate_raise("AttributeError", format!("'{}' object has no attribute '{}'", stringify!($name), __n)),
                };
                if __on { self.value |= __bit; } else { self.value &= !__bit; }
            }
            fn flag_items(&self) -> Vec<(String, bool)> {
                vec![$(( $flag.to_string(), self.value & ($bit as i64) == ($bit as i64) )),+]
            }
            fn is_truthy(&self) -> bool { self.value != 0 }
        }
        impl std::ops::BitOr for $name {
            type Output = Self;
            fn bitor(self, __o: Self) -> Self { Self { value: self.value | __o.value } }
        }
        impl std::ops::BitAnd for $name {
            type Output = Self;
            fn bitand(self, __o: Self) -> Self { Self { value: self.value & __o.value } }
        }
        impl std::ops::BitXor for $name {
            type Output = Self;
            fn bitxor(self, __o: Self) -> Self { Self { value: self.value ^ __o.value } }
        }
        impl std::ops::Not for $name {
            type Output = Self;
            fn not(self) -> Self { Self { value: !self.value } }
        }
        impl std::fmt::Display for $name {
            fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(__f, "<{} value={}>", stringify!($name).trim_start_matches("__Xlate"), self.value)
            }
        }
    };
}
__xlate_flag_type!(
    __XlatePermissions,
    "permission",
    ("create_instant_invite", 1),
    ("kick_members", 2),
    ("ban_members", 4),
    ("administrator", 8),
    ("manage_channels", 16),
    ("manage_guild", 32),
    ("add_reactions", 64),
    ("view_audit_log", 128),
    ("priority_speaker", 256),
    ("stream", 512),
    ("read_messages", 1024),
    ("view_channel", 1024),
    ("send_messages", 2048),
    ("send_tts_messages", 4096),
    ("manage_messages", 8192),
    ("embed_links", 16384),
    ("attach_files", 32768),
    ("read_message_history", 65536),
    ("mention_everyone", 131072),
    ("external_emojis", 262144),
    ("use_external_emojis", 262144),
    ("view_guild_insights", 524288),
    ("connect", 1048576),
    ("speak", 2097152),
    ("mute_members", 4194304),
    ("deafen_members", 8388608),
    ("move_members", 16777216),
    ("use_voice_activation", 33554432),
    ("change_nickname", 67108864),
    ("manage_nicknames", 134217728),
    ("manage_roles", 268435456),
    ("manage_permissions", 268435456),
    ("manage_webhooks", 536870912),
    ("manage_expressions", 1073741824),
    ("manage_emojis", 1073741824),
    ("manage_emojis_and_stickers", 1073741824),
    ("use_application_commands", 2147483648),
    ("request_to_speak", 4294967296),
    ("manage_events", 8589934592),
    ("manage_threads", 17179869184),
    ("create_public_threads", 34359738368),
    ("create_private_threads", 68719476736),
    ("external_stickers", 137438953472),
    ("use_external_stickers", 137438953472),
    ("send_messages_in_threads", 274877906944),
    ("use_embedded_activities", 549755813888),
    ("moderate_members", 1099511627776),
    ("view_creator_monetization_analytics", 2199023255552),
    ("use_soundboard", 4398046511104),
    ("create_expressions", 8796093022208),
    ("create_events", 17592186044416),
    ("use_external_sounds", 35184372088832),
    ("send_voice_messages", 70368744177664),
    ("set_voice_channel_status", 281474976710656),
    ("send_polls", 562949953421312),
    ("create_polls", 562949953421312),
    ("use_external_apps", 1125899906842624),
    ("pin_messages", 2251799813685248),
    ("bypass_slowmode", 4503599627370496)
);
impl __XlatePermissions {
    fn all() -> Self {
        Self::new(8866461766385663)
    }
    fn none() -> Self {
        Self::new(0)
    }
    fn general() -> Self {
        Self::new(10996995851440)
    }
    fn membership() -> Self {
        Self::new(1099712954375)
    }
    fn text() -> Self {
        Self::new(8515152769448000)
    }
    fn voice() -> Self {
        Self::new(321607217185536)
    }
    fn stage() -> Self {
        Self::new(4294967296)
    }
    fn stage_moderator() -> Self {
        Self::new(20971536)
    }
    fn elevated() -> Self {
        Self::new(1118570553406)
    }
    fn apps() -> Self {
        Self::new(1126451810140160)
    }
    fn events() -> Self {
        Self::new(17600775979008)
    }
    fn advanced() -> Self {
        Self::new(8)
    }
    fn all_channel() -> Self {
        Self::new(8555290110197585)
    }
    fn is_subset(&self, __o: Self) -> bool {
        self.value & __o.value == self.value
    }
    fn is_superset(&self, __o: Self) -> bool {
        self.value & __o.value == __o.value
    }
    fn is_strict_subset(&self, __o: Self) -> bool {
        self.is_subset(__o) && self.value != __o.value
    }
    fn is_strict_superset(&self, __o: Self) -> bool {
        self.is_superset(__o) && self.value != __o.value
    }
    fn update(&mut self, __flags: Vec<(&str, bool)>) {
        *self = self.with_flags(__flags);
    }
    fn handle_overwrite(&mut self, __allow: i64, __deny: i64) {
        self.value = (self.value & !__deny) | __allow;
    }
}
__xlate_flag_type!(
    __XlateIntents,
    "flag",
    ("guilds", 1),
    ("members", 2),
    ("moderation", 4),
    ("bans", 4),
    ("emojis", 8),
    ("emojis_and_stickers", 8),
    ("expressions", 8),
    ("integrations", 16),
    ("webhooks", 32),
    ("invites", 64),
    ("voice_states", 128),
    ("presences", 256),
    ("messages", 4608),
    ("guild_messages", 512),
    ("dm_messages", 4096),
    ("reactions", 9216),
    ("guild_reactions", 1024),
    ("dm_reactions", 8192),
    ("typing", 18432),
    ("guild_typing", 2048),
    ("dm_typing", 16384),
    ("message_content", 32768),
    ("guild_scheduled_events", 65536),
    ("auto_moderation", 3145728),
    ("auto_moderation_configuration", 1048576),
    ("auto_moderation_execution", 2097152),
    ("polls", 50331648),
    ("guild_polls", 16777216),
    ("dm_polls", 33554432)
);
impl __XlateIntents {
    fn all() -> Self {
        Self::new(53608447)
    }
    fn default_intents() -> Self {
        Self::new(53575421)
    }
    fn none() -> Self {
        Self::new(0)
    }
}
__xlate_flag_type!(
    __XlateMessageFlags,
    "flag",
    ("crossposted", 1),
    ("is_crossposted", 2),
    ("suppress_embeds", 4),
    ("source_message_deleted", 8),
    ("urgent", 16),
    ("has_thread", 32),
    ("ephemeral", 64),
    ("loading", 128),
    ("failed_to_mention_some_roles_in_thread", 256),
    ("suppress_notifications", 4096),
    ("silent", 4096),
    ("voice", 8192),
    ("forwarded", 16384),
    ("components_v2", 32768)
);
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
struct __XlatePermissionOverwrite {
    allow: i64,
    deny: i64,
}
impl __XlatePermissionOverwrite {
    fn new() -> Self {
        Self { allow: 0, deny: 0 }
    }
    fn from_flags(__flags: Vec<(&str, Option<bool>)>) -> Self {
        let mut __s = Self::new();
        __s.update(__flags);
        __s
    }
    fn from_pair(__allow: __XlatePermissions, __deny: __XlatePermissions) -> Self {
        Self {
            allow: __allow.value,
            deny: __deny.value,
        }
    }
    fn pair(&self) -> (__XlatePermissions, __XlatePermissions) {
        (
            __XlatePermissions::new(self.allow),
            __XlatePermissions::new(self.deny),
        )
    }
    fn is_empty(&self) -> bool {
        self.allow == 0 && self.deny == 0
    }
    fn get_flag(&self, __n: &str) -> Option<bool> {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        if self.allow & __bit != 0 {
            Some(true)
        } else if self.deny & __bit != 0 {
            Some(false)
        } else {
            None
        }
    }
    fn set_flag(&mut self, __n: &str, __v: Option<bool>) {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        match __v {
            Some(true) => {
                self.allow |= __bit;
                self.deny &= !__bit;
            }
            Some(false) => {
                self.deny |= __bit;
                self.allow &= !__bit;
            }
            None => {
                self.allow &= !__bit;
                self.deny &= !__bit;
            }
        }
    }
    fn update(&mut self, __flags: Vec<(&str, Option<bool>)>) {
        for (__n, __v) in __flags {
            // PermissionOverwrite raises ValueError for unknown names.
            if __XlatePermissions::new(0)
                .flag_items()
                .iter()
                .all(|(__f, _)| __f != __n)
            {
                __xlate_raise("ValueError", format!("no permission called {}.", __n));
            }
            self.set_flag(__n, __v);
        }
    }
}
impl std::fmt::Display for __XlatePermissionOverwrite {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<PermissionOverwrite allow={} deny={}>",
            self.allow, self.deny
        )
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
struct __XlateDiscordObject {
    id: i64,
}
impl __XlateDiscordObject {
    fn new(id: i64) -> Self {
        Self { id }
    }
    fn get_id(&self) -> i64 {
        self.id
    }
}
impl std::fmt::Display for __XlateDiscordObject {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<Object id={} type=<class 'discord.object.Object'>>",
            self.id
        )
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
enum __XlateMentionSet {
    Default,
    All,
    None_,
    Ids(Vec<i64>),
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
struct __XlateAllowedMentions {
    everyone: Option<bool>,
    users: __XlateMentionSet,
    roles: __XlateMentionSet,
    replied_user: Option<bool>,
}
impl __XlateAllowedMentions {
    fn new(
        everyone: Option<bool>,
        users: __XlateMentionSet,
        roles: __XlateMentionSet,
        replied_user: Option<bool>,
    ) -> Self {
        Self {
            everyone,
            users,
            roles,
            replied_user,
        }
    }
    fn all() -> Self {
        Self::new(
            Some(true),
            __XlateMentionSet::All,
            __XlateMentionSet::All,
            Some(true),
        )
    }
    fn none() -> Self {
        Self::new(
            Some(false),
            __XlateMentionSet::None_,
            __XlateMentionSet::None_,
            Some(false),
        )
    }
    fn get_everyone(&self) -> bool {
        self.everyone.unwrap_or(true)
    }
    fn get_replied_user(&self) -> bool {
        self.replied_user.unwrap_or(true)
    }
    fn merge(&self, __o: Self) -> Self {
        Self {
            everyone: if __o.everyone.is_none() {
                self.everyone
            } else {
                __o.everyone
            },
            users: if __o.users == __XlateMentionSet::Default {
                self.users.clone()
            } else {
                __o.users
            },
            roles: if __o.roles == __XlateMentionSet::Default {
                self.roles.clone()
            } else {
                __o.roles
            },
            replied_user: if __o.replied_user.is_none() {
                self.replied_user
            } else {
                __o.replied_user
            },
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __parse: Vec<serde_json::Value> = Vec::new();
        let mut __m = serde_json::Map::new();
        if self.get_everyone() {
            __parse.push(serde_json::json!("everyone"));
        }
        match &self.users {
            __XlateMentionSet::Default | __XlateMentionSet::All => {
                __parse.push(serde_json::json!("users"))
            }
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert(
                    "users".to_string(),
                    serde_json::Value::Array(
                        __ids.iter().map(|__i| serde_json::json!(__i)).collect(),
                    ),
                );
            }
        }
        match &self.roles {
            __XlateMentionSet::Default | __XlateMentionSet::All => {
                __parse.push(serde_json::json!("roles"))
            }
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert(
                    "roles".to_string(),
                    serde_json::Value::Array(
                        __ids.iter().map(|__i| serde_json::json!(__i)).collect(),
                    ),
                );
            }
        }
        if self.get_replied_user() {
            __m.insert("replied_user".to_string(), serde_json::json!(true));
        }
        __m.insert("parse".to_string(), serde_json::Value::Array(__parse));
        serde_json::Value::Object(__m)
    }
}
impl std::fmt::Display for __XlateAllowedMentions {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "AllowedMentions(everyone={}, replied_user={})",
            self.get_everyone(),
            self.get_replied_user()
        )
    }
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateDiscordFile {
    data: Vec<u8>,
    filename: String,
    spoiler: bool,
    description: Option<String>,
    original_pos: usize,
}
impl __XlateDiscordFile {
    fn __finish(
        __data: Vec<u8>,
        __filename: Option<String>,
        __default_name: String,
        __spoiler: Option<bool>,
        __description: Option<String>,
        __pos: usize,
    ) -> Self {
        let __name = __filename.unwrap_or(__default_name);
        let mut __stripped = __name.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") {
            __stripped = __rest;
        }
        let __filename_spoiler = __stripped != __name;
        Self {
            data: __data,
            filename: __stripped.to_string(),
            spoiler: __spoiler.unwrap_or(__filename_spoiler),
            description: __description,
            original_pos: __pos,
        }
    }
    fn from_bytesio(
        __fp: __XlateBytesIO,
        __filename: Option<String>,
        __spoiler: Option<bool>,
        __description: Option<String>,
    ) -> Self {
        let __pos = __fp.pos;
        Self::__finish(
            __fp.buf,
            __filename,
            "untitled".to_string(),
            __spoiler,
            __description,
            __pos,
        )
    }
    fn from_path(
        __path: String,
        __filename: Option<String>,
        __spoiler: Option<bool>,
        __description: Option<String>,
    ) -> Self {
        let __data = match std::fs::read(&__path) {
            Ok(__d) => __d,
            Err(__e) if __e.kind() == std::io::ErrorKind::NotFound => __xlate_raise(
                "FileNotFoundError",
                format!("[Errno 2] No such file or directory: '{}'", __path),
            ),
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        };
        let __default = __path.rsplit('/').next().unwrap_or(&__path).to_string();
        Self::__finish(__data, __filename, __default, __spoiler, __description, 0)
    }
    fn get_filename(&self) -> String {
        if self.spoiler {
            format!("SPOILER_{}", self.filename)
        } else {
            self.filename.clone()
        }
    }
    fn set_filename(&mut self, __v: String) {
        let mut __stripped = __v.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") {
            __stripped = __rest;
        }
        self.spoiler = __stripped != __v;
        self.filename = __stripped.to_string();
    }
    fn get_uri(&self) -> String {
        format!("attachment://{}", self.get_filename())
    }
    fn get_spoiler(&self) -> bool {
        self.spoiler
    }
    fn get_description(&self) -> Option<String> {
        self.description.clone()
    }
    fn to_dict(&self, __index: i64) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(__index));
        __m.insert(
            "filename".to_string(),
            serde_json::json!(self.get_filename()),
        );
        if let Some(__d) = &self.description {
            __m.insert("description".to_string(), serde_json::json!(__d));
        }
        serde_json::Value::Object(__m)
    }
    fn reset(&mut self) {}
    fn close(&mut self) {}
}
impl std::fmt::Display for __XlateDiscordFile {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<File filename={:?}>", self.get_filename())
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
struct __XlateClientTimeout {
    total: Option<f64>,
    connect: Option<f64>,
    sock_read: Option<f64>,
    sock_connect: Option<f64>,
    ceil_threshold: f64,
}
impl __XlateClientTimeout {
    fn new(
        total: Option<f64>,
        connect: Option<f64>,
        sock_read: Option<f64>,
        sock_connect: Option<f64>,
        ceil_threshold: f64,
    ) -> Self {
        Self {
            total,
            connect,
            sock_read,
            sock_connect,
            ceil_threshold,
        }
    }
    fn get_total(&self) -> Option<f64> {
        self.total
    }
    fn get_connect(&self) -> Option<f64> {
        self.connect
    }
    fn get_sock_read(&self) -> Option<f64> {
        self.sock_read
    }
    fn get_sock_connect(&self) -> Option<f64> {
        self.sock_connect
    }
    fn get_ceil_threshold(&self) -> f64 {
        self.ceil_threshold
    }
}
impl std::fmt::Display for __XlateClientTimeout {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "ClientTimeout(total={:?}, connect={:?}, sock_read={:?}, sock_connect={:?}, ceil_threshold={:?})",
            self.total, self.connect, self.sock_read, self.sock_connect, self.ceil_threshold)
    }
}

#[derive(Clone, Debug, Default)]
struct __XlateStringIO {
    buf: Vec<char>,
    pos: usize,
}
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self {
        Self {
            buf: init.as_ref().chars().collect(),
            pos: 0,
        }
    }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let chars: Vec<char> = s.as_ref().chars().collect();
        if chars.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, '\0');
        }
        for ch in &chars {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = *ch;
            } else {
                self.buf.push(*ch);
            }
            self.pos += 1;
        }
        chars.len() as i64
    }
    fn getvalue(&self) -> String {
        self.buf.iter().collect()
    }
    fn read(&mut self) -> String {
        if self.pos >= self.buf.len() {
            return String::new();
        }
        let out: String = self.buf[self.pos..].iter().collect();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> String {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return String::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out: String = self.buf[self.pos..end].iter().collect();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}
#[derive(Clone, Debug, Default)]
struct __XlateBytesIO {
    buf: Vec<u8>,
    pos: usize,
}
impl __XlateBytesIO {
    fn new(init: Vec<u8>) -> Self {
        Self { buf: init, pos: 0 }
    }
    fn write(&mut self, b: &[u8]) -> i64 {
        if b.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, 0u8);
        }
        for &byte in b {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = byte;
            } else {
                self.buf.push(byte);
            }
            self.pos += 1;
        }
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> {
        self.buf.clone()
    }
    fn read(&mut self) -> Vec<u8> {
        if self.pos >= self.buf.len() {
            return Vec::new();
        }
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> Vec<u8> {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return Vec::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out = self.buf[self.pos..end].to_vec();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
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
fn __xlate_py_repr_debug(__s: &str) -> String {
    // Rust Debug of a container -> Python repr shape: single
    // quotes, True/False/None. Partial for strings containing
    // escaped quotes.
    let mut __out = String::new();
    let mut __chars = __s.chars().peekable();
    let mut __in_str = false;
    while let Some(__c) = __chars.next() {
        if __in_str {
            if __c == '\\' {
                if let Some(__n) = __chars.next() {
                    if __n == '"' {
                        __out.push('"');
                    } else {
                        __out.push('\\');
                        __out.push(__n);
                    }
                }
            } else if __c == '"' {
                __out.push('\'');
                __in_str = false;
            } else if __c == '\'' {
                __out.push_str("\\'");
            } else {
                __out.push(__c);
            }
        } else if __c == '"' {
            __out.push('\'');
            __in_str = true;
        } else if __c.is_alphabetic() {
            let mut __word = String::new();
            __word.push(__c);
            while let Some(&__n) = __chars.peek() {
                if __n.is_alphanumeric() || __n == '_' {
                    __word.push(__chars.next().unwrap());
                } else {
                    break;
                }
            }
            match __word.as_str() {
                "true" => __out.push_str("True"),
                "false" => __out.push_str("False"),
                "None" => __out.push_str("None"),
                "Some" => {}
                _ => __out.push_str(&__word),
            }
        } else {
            __out.push(__c);
        }
    }
    __out
}
fn __xlate_repr_vec_bool(__xs: &[bool]) -> String {
    let __parts: Vec<&str> = __xs
        .iter()
        .map(|__b| if *__b { "True" } else { "False" })
        .collect();
    format!("[{}]", __parts.join(", "))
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

// from __future__ import annotations (compile-time only)

pub use crate::core::general::common::*;

pub use crate::core::general::miq::miq::_miq_clean_text;
pub use crate::core::general::miq::miq::_miq_display_text;
pub use crate::core::general::miq::miq::_miq_emoji_font_path;
pub use crate::core::general::miq::miq::_miq_emoji_width;
pub use crate::core::general::miq::miq::_miq_fallback_fonts;
pub use crate::core::general::miq::miq::_miq_fit;
pub use crate::core::general::miq::miq::_miq_is_emoji_unit;
pub use crate::core::general::miq::miq::_miq_is_image_attachment;
pub use crate::core::general::miq::miq::_miq_split_units;
pub use crate::core::general::miq::miq::_miq_sticker_renderable;
pub use crate::core::general::miq::miq::_miq_unit_bases;
pub use crate::core::general::miq::miq::_miq_unit_font;
pub use crate::core::general::miq::miq::_miq_units_width;
pub use crate::core::general::miq::miq::miq_is_refusing;
pub use crate::core::general::miq::miq::miq_resolve_format;
pub use crate::core::general::miq::miq::render_miq_png;
pub use crate::core::general::miq::miq::_MIQ_EMOJI_SIZE;
pub use crate::core::general::miq::miq::MIQ_LINE_MAX_IMAGES;
pub use crate::core::general::miq::miq::MIQ_LINE_MAX_MESSAGES;
// UNIMPLEMENTED: project import `miq` has unresolved symbol(s): MIQ_NEW_H, MIQ_NEW_W, _MIQ_REPO_ROOT, _miq_draw_centered, _miq_draw_name_units, _miq_fit_units, _miq_load_font, _miq_mix, _miq_open_avatar, _miq_render_emoji_unit, _miq_save_png, _miq_truncate_units, _miq_unit_width, _miq_wrap, miq_render_options (core/general/miq/miq_line.py:6:0)

// project import `meme` resolved via crate::

pub use crate::core::general::miq::miq_styles::_miq_date_str;
pub use crate::core::general::miq::miq_styles::_miq_heart;
pub use crate::core::general::miq::miq_styles::_miq_rng;
pub use crate::core::general::miq::miq_styles::render_miq_blueprint_png;
pub use crate::core::general::miq::miq_styles::render_miq_gif;
pub use crate::core::general::miq::miq_styles::render_miq_luxury_png;
pub use crate::core::general::miq::miq_styles::render_miq_manga_png;
pub use crate::core::general::miq::miq_styles::render_miq_music_png;
pub use crate::core::general::miq::miq_styles::render_miq_news_png;
pub use crate::core::general::miq::miq_styles::render_miq_novel_png;
pub use crate::core::general::miq::miq_styles::render_miq_pixel_png;
pub use crate::core::general::miq::miq_styles::render_miq_rpg_png;
pub use crate::core::general::miq::miq_styles::render_miq_tate_png;
pub use crate::core::general::miq::miq_styles::render_miq_xpost_png;

pub use crate::core::general::miq::miq_cards::render_miq_card_png;
pub use crate::core::general::miq::miq_cards::render_miq_dark_png;
pub use crate::core::general::miq::miq_cards::render_miq_glass_png;
pub use crate::core::general::miq::miq_cards::render_miq_neon_png;
pub use crate::core::general::miq::miq_cards::render_miq_note_png;
pub use crate::core::general::miq::miq_cards::render_miq_pastel_png;
pub use crate::core::general::miq::miq_cards::render_miq_pop_png;
pub use crate::core::general::miq::miq_cards::render_miq_ticket_png;

pub fn __data__MIQ_FORMAT_RENDERERS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("manga").to_string(),
                    serde_json::to_value(&(render_miq_manga_png)).unwrap(),
                ),
                (
                    ("music").to_string(),
                    serde_json::to_value(&(render_miq_music_png)).unwrap(),
                ),
                (
                    ("news").to_string(),
                    serde_json::to_value(&(render_miq_news_png)).unwrap(),
                ),
                (
                    ("xpost").to_string(),
                    serde_json::to_value(&(render_miq_xpost_png)).unwrap(),
                ),
                (
                    ("rpg").to_string(),
                    serde_json::to_value(&(render_miq_rpg_png)).unwrap(),
                ),
                (
                    ("blueprint").to_string(),
                    serde_json::to_value(&(render_miq_blueprint_png)).unwrap(),
                ),
                (
                    ("pixel").to_string(),
                    serde_json::to_value(&(render_miq_pixel_png)).unwrap(),
                ),
                (
                    ("card").to_string(),
                    serde_json::to_value(&(render_miq_card_png)).unwrap(),
                ),
                (
                    ("neon").to_string(),
                    serde_json::to_value(&(render_miq_neon_png)).unwrap(),
                ),
                (
                    ("dark").to_string(),
                    serde_json::to_value(&(render_miq_dark_png)).unwrap(),
                ),
                (
                    ("pop").to_string(),
                    serde_json::to_value(&(render_miq_pop_png)).unwrap(),
                ),
                (
                    ("pastel").to_string(),
                    serde_json::to_value(&(render_miq_pastel_png)).unwrap(),
                ),
                (
                    ("ticket").to_string(),
                    serde_json::to_value(&(render_miq_ticket_png)).unwrap(),
                ),
                (
                    ("note").to_string(),
                    serde_json::to_value(&(render_miq_note_png)).unwrap(),
                ),
                (
                    ("luxury").to_string(),
                    serde_json::to_value(&(render_miq_luxury_png)).unwrap(),
                ),
                (
                    ("tate").to_string(),
                    serde_json::to_value(&(render_miq_tate_png)).unwrap(),
                ),
                (
                    ("novel").to_string(),
                    serde_json::to_value(&(render_miq_novel_png)).unwrap(),
                ),
                (
                    ("glass").to_string(),
                    serde_json::to_value(&(render_miq_glass_png)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn __data__MIQ_DATED_FORMATS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "blueprint".to_string(),
            "card".to_string(),
            "ticket".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub const MIQ_AGO_RARE_RATE: f64 = 0.02;

pub fn __data__MIQ_AGO_DIR() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| _MIQ_REPO_ROOT.join("assets").join("miq_ago"))
}

pub fn __global__MIQ_AGO_CACHE() -> &'static std::sync::Mutex<Option<Vec<Value>>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Vec<Value>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _miq_ago_images() -> Vec<Value> {
    if __global__MIQ_AGO_CACHE().lock().unwrap().clone().is_some() {
        return (__global__MIQ_AGO_CACHE().lock().unwrap().clone()).unwrap();
    }
    // PIL import (subset mapped)
    let mut found = vec![];
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (paths) escape into enclosing scope (core/general/miq/miq_line.py:73:4)
    for path in paths {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Vec<Value>> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<Value>> {
                    // UNIMPLEMENTED: `with` context manager is unsupported (core/general/miq/miq_line.py:80:12)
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
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Vec<Value>> {
                                    crate::core::general::common::__data_logger().debug(&format!(
                                        "{}",
                                        "MIQ: アゴアセットの読み込みに失敗しました"
                                    ));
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
    }
    *__global__MIQ_AGO_CACHE().lock().unwrap() = Some(found);
    found
}

// UNIMPLEMENTED: function `apply_ago_overlay` has unannotated parameter(s): rng (core/general/miq/miq_line.py:88:0)

#[derive(Clone, serde::Serialize)]
pub struct MiqLineEntry {
    pub name: String,
    pub text: String,
    pub created_at: Option<Value>,
    pub avatar_bytes: Option<Vec<u8>>,
    pub avatar_image: Option<Value>,
    pub author_key: Option<Value>,
    pub segments: Option<Value>,
    pub images: Option<Value>,
    pub stickers: Option<Value>,
}
impl MiqLineEntry {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            text: String::new(),
            created_at: None,
            avatar_bytes: None,
            avatar_image: None,
            author_key: None,
            segments: None,
            images: None,
            stickers: None,
        }
    }
    pub fn new(
        name: String,
        text: String,
        created_at: Value,
        avatar_bytes: Option<Vec<u8>>,
        avatar_image: Value,
        author_key: Value,
        segments: Value,
        images: Value,
        stickers: Value,
    ) -> Self {
        let mut __this = Self {
            name: String::new(),
            text: String::new(),
            created_at: None,
            avatar_bytes: None,
            avatar_image: None,
            author_key: None,
            segments: None,
            images: None,
            stickers: None,
        };
        __this.name = name;
        __this.text = text;
        __this.created_at = Some(created_at);
        __this.avatar_bytes = avatar_bytes;
        __this.avatar_image = Some(avatar_image);
        __this.author_key = Some(author_key);
        __this.segments = Some(segments);
        __this.images = Some(images);
        __this.stickers = Some(stickers);
        __this
    }
    pub fn __repr__(&mut self) -> String {
        format!(
            "MiqLineEntry(name={}, text={}, author_key={})",
            __xlate_repr_str(&self.name),
            __xlate_repr_str(&self.text),
            format!("{:?}", self.author_key)
        )
    }
}

// UNIMPLEMENTED: function `_miq_line_field` has unannotated parameter(s): entry, default (core/general/miq/miq_line.py:156:0)

// UNIMPLEMENTED: function `_miq_line_time_str` has unannotated parameter(s): created_at (core/general/miq/miq_line.py:162:0)

// UNIMPLEMENTED: function `_miq_line_avatar_image` has unannotated parameter(s): entry (core/general/miq/miq_line.py:183:0)

pub fn __global__MIQ_UNICODE_EMOJI_SUPPORTED() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _miq_unicode_emoji_supported() -> bool {
    if __global__MIQ_UNICODE_EMOJI_SUPPORTED()
        .lock()
        .unwrap()
        .clone()
        .is_some()
    {
        return __global__MIQ_UNICODE_EMOJI_SUPPORTED()
            .lock()
            .unwrap()
            .clone();
    }
    *__global__MIQ_UNICODE_EMOJI_SUPPORTED().lock().unwrap() = false;
    let mut path = _miq_emoji_font_path();
    if (path).as_ref().is_some_and(|__x| !__x.is_empty()) {
        // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_MIQ_UNICODE_EMOJI_SUPPORTED) escape into enclosing scope (core/general/miq/miq_line.py:212:8)
    }
    __global__MIQ_UNICODE_EMOJI_SUPPORTED()
        .lock()
        .unwrap()
        .clone()
}

// UNIMPLEMENTED: function `_miq_line_media_image` has unannotated parameter(s): value (core/general/miq/miq_line.py:225:0)

// UNIMPLEMENTED: function `_miq_line_entry_atoms` has unannotated parameter(s): entry (core/general/miq/miq_line.py:252:0)

pub fn _miq_line_atom_width(
    atom: String,
    draw: __XlateImageDraw,
    chain: Vec<String>,
    size: i64,
    emoji_path: Option<String>,
) -> f64 {
    let (mut kind, mut payload) = atom;
    if kind.as_str() == "cemoji" {
        return ((size) as f64);
    }
    if kind.as_str() == "uemoji" {
        return if (emoji_path).as_ref().is_some_and(|__x| !__x.is_empty()) {
            _miq_emoji_width(payload, size, emoji_path.clone().unwrap())
        } else {
            ((size) as f64)
        };
    }
    if kind.as_str() == "newline" {
        return 0.0;
    }
    _miq_unit_width(payload, draw, chain, size, emoji_path)
}

pub fn _miq_line_wrap_atoms(
    atoms: String,
    draw: __XlateImageDraw,
    chain: Vec<String>,
    size: i64,
    emoji_path: Option<String>,
    max_w: f64,
) -> Vec<Value> {
    let mut lines: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut line: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut line_w = 0.0;
    for atom in atoms.chars().map(|__c| __c.to_string()) {
        if __xlate_str_index(&atom, 0 as i64).as_str() == "newline" {
            lines.push(serde_json::to_value(&(line.clone())).unwrap());
            let (mut line, mut line_w) = (vec![], 0.0);
            continue;
        }
        let mut w = _miq_line_atom_width(atom, draw, chain, size, emoji_path);
        if __truthy(
            &({
                let __v = (line).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(line_w + w > max_w)).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            lines.push(serde_json::to_value(&(line.clone())).unwrap());
            let (mut line, mut line_w) = (vec![], 0.0);
        }
        line.push(serde_json::to_value(&((atom, w))).unwrap());
        line_w += w;
    }
    lines.push(serde_json::to_value(&(line.clone())).unwrap());
    lines
}

// UNIMPLEMENTED: function `_miq_line_draw_atoms` has unannotated parameter(s): img, line_atoms (core/general/miq/miq_line.py:325:0)

pub fn _miq_line_fit_media(image: String, max_w: i64, max_h: i64, scale: f64) -> (i64, i64) {
    let mut w = std::cmp::min(max_w, image.width);
    let mut h = __truediv(
        (image.height * w as f64),
        (std::cmp::max(1, image.width) as f64),
    );
    if h > max_h {
        w = ((__truediv((w * max_h as f64), (h as f64))) as i64);
        h = max_h;
    }
    (
        std::cmp::max(1, ((w * scale) as i64)),
        std::cmp::max(1, ((h * scale) as i64)),
    )
}

// UNIMPLEMENTED: function `render_miq_line_png` has unannotated parameter(s): entries (core/general/miq/miq_line.py:362:0)

pub fn render_miq_pair_png(entries: Vec<Value>, font_path: Option<String>) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut items = __xlate_slice_vec(
        &{
            let __v = (entries).clone();
            if !(__v).is_empty() {
                __v
            } else {
                {
                    let __src: Vec<String> = (vec![]);
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<Vec<Value>>()
                }
            }
        }
        .iter()
        .cloned()
        .collect::<Vec<_>>(),
        Some(-2 as i64),
        None,
        None,
    );
    let mut grad = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    for yy in 0..H {
        todo!("UNIMPLEMENTED: PIL Image.putpixel is unsupported (color shape not proven)");
    }
    let mut img = todo!("UNIMPLEMENTED: PIL Image.resize is unsupported (resampling filter is not proven pixel-identical)");
    let mut seed_text = (items.iter().cloned().map(|e| {
        format!(
            "{}",
            (_miq_line_field(e, "text".to_string(), ()) || !("").is_empty())
        )
    }))
    .collect::<Vec<_>>()
    .join("");
    let mut hearts = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut hd = __XlateImageDraw {
        img: (hearts).clone(),
    };
    let mut hrng = _miq_rng(seed_text, "pair-hearts".to_string());
    for _ in 0..30 {
        let (mut hx, mut hy) = (hrng.randrange(20, W - 20, 1), hrng.randrange(16, H - 16, 1));
        let mut hs = hrng.choice(&vec![13, 18, 24, 30]);
        let mut hc = hrng.choice(&vec![
            (244, 114, 182, 110),
            (249, 168, 212, 130),
            (236, 72, 153, 80),
            (255, 255, 255, 120),
        ]);
        _miq_heart(hd, serde_json::to_value(&(hx)).unwrap(), hy, hs, hc);
    }
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
    let mut d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let mut pink = (219, 39, 119);
    let mut ink = (74, 34, 54);
    let mut sub = (156, 110, 130);
    // UNIMPLEMENTED: function `draw_person` has unannotated parameter(s): entry (core/general/miq/miq_line.py:597:4)
    // UNIMPLEMENTED: return type of `draw_heart` cannot be determined uniquely from its return statements (core/general/miq/miq_line.py:613:4)
    // UNIMPLEMENTED: function `draw_bubble` has unannotated parameter(s): box, entry (core/general/miq/miq_line.py:626:4)
    if ((items).len() as i64) >= 2 {
        let (mut left, mut right) = (
            __xlate_index(&(items), 0 as i64),
            __xlate_index(&(items), 1 as i64),
        );
        draw_person(300, 196, 190, left);
        draw_person(900, 196, 190, right);
        img = draw_heart(600, 208, 235);
        d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
        draw_bubble(vec![56, 452, 566, 586], left);
        draw_bubble(vec![634, 452, 1144, 586], right);
    } else if !(items).is_empty() {
        let mut entry = __xlate_index(&(items), 0 as i64);
        draw_person(600, 190, 200, entry);
        img = draw_heart(806, 118, 118);
        d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
        draw_bubble(vec![250, 452, 950, 586], entry);
    }
    _miq_save_png(img)
}

pub fn render_miq_versus_png(entries: Vec<Value>, font_path: Option<String>) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut items = __xlate_slice_vec(
        &{
            let __v = (entries).clone();
            if !(__v).is_empty() {
                __v
            } else {
                {
                    let __src: Vec<String> = (vec![]);
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<Vec<Value>>()
                }
            }
        }
        .iter()
        .cloned()
        .collect::<Vec<_>>(),
        Some(-2 as i64),
        None,
        None,
    );
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut d = __XlateImageDraw { img: (img).clone() };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    let mut seed_text = (items.iter().cloned().map(|e| {
        format!(
            "{}",
            (_miq_line_field(e, "text".to_string(), ()) || !("").is_empty())
        )
    }))
    .collect::<Vec<_>>()
    .join("");
    let mut lines_layer =
        todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut ld = __XlateImageDraw {
        img: (lines_layer).clone(),
    };
    let mut lrng = _miq_rng(seed_text, "versus-lines".to_string());
    let (mut cx, mut cy) = (__floordiv(W, 2), __floordiv(H, 2));
    for deg in (0..360).step_by(9 as usize) {
        let mut jitter = lrng.uniform(-3.5, 3.5);
        let mut rad = ((deg as f64) + jitter as f64).to_radians();
        let mut r0 = lrng.uniform((120 as f64), (210 as f64));
        let (mut x0, mut y0) = (cx + r0 * (rad as f64).cos(), cy + r0 * (rad as f64).sin());
        let (mut x1, mut y1) = (
            cx + 900.0 * (rad as f64).cos(),
            cy + 900.0 * (rad as f64).sin(),
        );
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    }
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let mut bolt_pts = vec![];
    let mut step = 84;
    for (i, yy) in {
        let __start = -20;
        let __stop = H + step;
        let __step = step;
        if __step == 0 {
            __xlate_raise("ValueError", "range() arg 3 must not be zero".to_string());
        }
        let mut __v = Vec::new();
        let mut __i = __start;
        while (__step > 0 && __i < __stop) || (__step < 0 && __i > __stop) {
            __v.push(__i);
            __i += __step;
        }
        __v
    }
    .iter()
    .cloned()
    .enumerate()
    .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        bolt_pts.push((cx + (if __pymod(i, 2) == 0 { -26 } else { 30 }), yy));
    }
    let mut bolt = bolt_pts
        .iter()
        .filter_map(|__comp_item| {
            let (x, y) = __comp_item.clone();
            Some((x - 21, y))
        })
        .collect::<Vec<_>>()
        + {
            let mut __v = bolt_pts.clone();
            __v.reverse();
            __v
        }
        .iter()
        .filter_map(|__comp_item| {
            let (x, y) = __comp_item.clone();
            Some((x + 21, y))
        })
        .collect::<Vec<_>>();
    let mut glow_layer =
        todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    let mut glow = todo!(
        "UNIMPLEMENTED: PIL Image.filter is unsupported (operation is not proven pixel-identical)"
    );
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    let mut ink = (30, 30, 34);
    let mut sub = (232, 236, 248);
    // UNIMPLEMENTED: function `draw_avatar_square` has unannotated parameter(s): entry (core/general/miq/miq_line.py:710:4)
    // UNIMPLEMENTED: function `draw_name` has unannotated parameter(s): entry (core/general/miq/miq_line.py:722:4)
    // UNIMPLEMENTED: function `draw_bubble` has unannotated parameter(s): entry (core/general/miq/miq_line.py:735:4)
    let mut left = if !(items).is_empty() {
        Some(__xlate_index(&(items), 0 as i64))
    } else {
        {
            let _ = (());
            None
        }
    };
    let mut right = if ((items).len() as i64) >= 2 {
        Some(__xlate_index(&(items), 1 as i64))
    } else {
        {
            let _ = (());
            None
        }
    };
    if left.is_some() {
        draw_avatar_square(48, 48, 150, left.clone().unwrap());
        draw_name(224, 66, left.clone().unwrap());
    }
    draw_avatar_square(1002, 48, 150, right);
    draw_name(976, 66, right);
    draw_bubble(30, 545, 292, 618, 123, left);
    draw_bubble(660, 1170, 392, 636, 1077, right);
    let mut vs_font = _miq_load_font(font_path, 148);
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    _miq_save_png(img)
}

// UNIMPLEMENTED: function `miq_collect_line_chain` has unannotated parameter(s): message, channel_resolver (core/general/miq/miq_line.py:782:0)

pub fn __data__MIQ_CUSTOM_EMOJI_TOKEN() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<(a?):(\\w+):(\\d+)>"))
}

pub fn _miq_line_split_segments(mut raw: String, emoji_images: &Value) -> Vec<Value> {
    raw = {
        let __v = (raw).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    };
    let mut segments: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut pos = 0;
    for m in __data__MIQ_CUSTOM_EMOJI_TOKEN().finditer(raw) {
        if m.start() > pos {
            segments.push(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("text")).unwrap(),
                    ),
                    (
                        ("text").to_string(),
                        serde_json::to_value(
                            &(__xlate_slice_str(
                                &raw,
                                Some(pos as i64),
                                Some(m.start() as i64),
                                None,
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        let mut eid = ((m.group(3)) as i64);
        let mut img = (__get(
            &{
                let __v = (emoji_images).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                }
            },
            eid,
        ))
        .clone();
        if __truthy(&(img)) {
            segments.push(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("emoji")).unwrap(),
                    ),
                    (
                        ("name").to_string(),
                        serde_json::to_value(&(m.group(2))).unwrap(),
                    ),
                    (("image").to_string(), (img).clone()),
                ]
                .into_iter()
                .collect(),
            ));
        } else {
            segments.push(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("text")).unwrap(),
                    ),
                    (
                        ("text").to_string(),
                        serde_json::to_value(&(format!(":{}:", m.group(2)))).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        pos = m.end();
    }
    if pos < ((raw).chars().count() as i64) {
        segments.push(serde_json::Value::Object(
            vec![
                (
                    ("type").to_string(),
                    serde_json::to_value(&("text")).unwrap(),
                ),
                (
                    ("text").to_string(),
                    serde_json::to_value(&(__xlate_slice_str(&raw, Some(pos as i64), None, None)))
                        .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    segments
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct MiqLineMixin {}
impl MiqLineMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub async fn _miq_render_line_file(
        &self,
        entries: Vec<Value>,
        prefs: &Value,
    ) -> Option<__XlateDiscordFile> {
        let mut opts = miq_render_options(prefs, self.bot.user);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_5: Option<Option<__XlateDiscordFile>> = None;
            let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<__XlateDiscordFile>> {
                    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/miq/miq_line.py:878:12)
                    return Some(Some(__XlateDiscordFile::from_bytesio(
                        io.BytesIO(data),
                        Some("quote-line.png".to_string()),
                        None,
                        None,
                    )));
                    None
                },
            ));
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
                        if __xlate_exc_matches(&__exc, "ImportError") {
                            let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<__XlateDiscordFile>> {
                                    self._miq_pillow_missing();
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
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<__XlateDiscordFile>> {
                                    crate::core::general::common::__data_logger().exception(
                                        &format!("{}", "MIQ: LINE風引用画像の生成に失敗しました"),
                                    );
                                    None
                                },
                            ));
                            match __h_res_8 {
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
        {
            None
        }
    }
    pub async fn _miq_render_pair_file(
        &self,
        entries: Vec<Value>,
        prefs: &Value,
    ) -> Option<__XlateDiscordFile> {
        let mut opts = miq_render_options(prefs, self.bot.user);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_10: Option<Option<__XlateDiscordFile>> = None;
            let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<__XlateDiscordFile>> {
                    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/miq/miq_line.py:893:12)
                    return Some(Some(__XlateDiscordFile::from_bytesio(
                        io.BytesIO(data),
                        Some("quote-pair.png".to_string()),
                        None,
                        None,
                    )));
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
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "ImportError") {
                            let __h_res_12 =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                    || -> Option<Option<__XlateDiscordFile>> {
                                        self._miq_pillow_missing();
                                        None
                                    },
                                ));
                            match __h_res_12 {
                                Ok(__hr) => {
                                    __try_ret_10 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_11 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_13 =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                    || -> Option<Option<__XlateDiscordFile>> {
                                        crate::core::general::common::__data_logger().exception(
                                            &format!(
                                                "{}",
                                                "MIQ: ペアハート風引用画像の生成に失敗しました"
                                            ),
                                        );
                                        None
                                    },
                                ));
                            match __h_res_13 {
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
                return __v;
            }
        }
        {
            None
        }
    }
    pub async fn _miq_render_versus_file(
        &self,
        entries: Vec<Value>,
        prefs: &Value,
    ) -> Option<__XlateDiscordFile> {
        let mut opts = miq_render_options(prefs, self.bot.user);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_15: Option<Option<__XlateDiscordFile>> = None;
            let mut __try_pend_16: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_14 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<__XlateDiscordFile>> {
                    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/miq/miq_line.py:908:12)
                    return Some(Some(__XlateDiscordFile::from_bytesio(
                        io.BytesIO(data),
                        Some("quote-versus.png".to_string()),
                        None,
                        None,
                    )));
                    None
                },
            ));
            match __try_res_14 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_15 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "ImportError") {
                            let __h_res_17 =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                    || -> Option<Option<__XlateDiscordFile>> {
                                        self._miq_pillow_missing();
                                        None
                                    },
                                ));
                            match __h_res_17 {
                                Ok(__hr) => {
                                    __try_ret_15 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_16 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_18 =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                    || -> Option<Option<__XlateDiscordFile>> {
                                        crate::core::general::common::__data_logger().exception(
                                            &format!(
                                                "{}",
                                                "MIQ: VS対決風引用画像の生成に失敗しました"
                                            ),
                                        );
                                        None
                                    },
                                ));
                            match __h_res_18 {
                                Ok(__hr) => {
                                    __try_ret_15 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_16 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_16 = Some(__payload);
                        }
                    } else {
                        __try_pend_16 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_16 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_15 {
                return __v;
            }
        }
        {
            None
        }
    }
    pub async fn _miq_line_segments_for(
        &self,
        msg: &Value,
        emoji_cache: &Value,
        limit: i64,
    ) -> Vec<Value> {
        let mut emoji_cache = emoji_cache.clone();
        let mut raw = {
            let __v = (msg
                .get("content")
                .cloned()
                .unwrap_or(serde_json::to_value(&("")).unwrap()))
            .clone();
            if __truthy(&(__v)) {
                __v
            } else {
                serde_json::Value::String(("").to_string())
            }
        };
        for user in {
            let __v = ({
                let __v = (msg
                    .get("mentions")
                    .cloned()
                    .unwrap_or(serde_json::to_value(&(())).unwrap()))
                .clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    serde_json::Value::Array(vec![])
                }
            });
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
            let mut uname = {
                let __v = (user
                    .get("display_name")
                    .cloned()
                    .unwrap_or(serde_json::to_value(&(())).unwrap()))
                .clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    {
                        let __v = (user
                            .get("name")
                            .cloned()
                            .unwrap_or(serde_json::to_value(&("")).unwrap()))
                        .clone();
                        if __truthy(&(__v)) {
                            __v
                        } else {
                            serde_json::Value::String(("").to_string())
                        }
                    }
                }
            };
            raw = raw
                .replace(
                    format!(
                        "<@{}>",
                        __str_of(&user.get("id").cloned().unwrap_or(serde_json::Value::Null))
                    ),
                    format!("@{}", __str_of(&uname)),
                )
                .replace(
                    format!(
                        "<@!{}>",
                        __str_of(&user.get("id").cloned().unwrap_or(serde_json::Value::Null))
                    ),
                    format!("@{}", __str_of(&uname)),
                );
        }
        raw = serde_json::to_value(&(__XlatePattern::new(&"<@&?\\d+>").sub(&"", &raw))).unwrap();
        raw = serde_json::to_value(&(__XlatePattern::new(&"<#\\d+>").sub(&"", &raw))).unwrap();
        for m in __data__MIQ_CUSTOM_EMOJI_TOKEN().finditer(raw) {
            let mut eid = ((m.group(3)) as i64);
            if __xlate_value_compare(
                "not-in",
                &serde_json::to_value(&(eid)).unwrap(),
                &emoji_cache,
            ) {
                let mut ext = if m.group(1) { "gif" } else { "png" };
                emoji_cache[eid] = serde_json::to_value(
                    &((self._meme_fetch_url_image(
                        format!("https://cdn.discordapp.com/emojis/{}.{}?size=64", eid, ext),
                        limit,
                    ))
                    .await),
                )
                .unwrap();
            }
        }
        _miq_line_split_segments(__str_of(&(raw)), &(emoji_cache))
    }
    pub async fn _miq_line_image_bytes_for(&self, msg: &Value, limit: i64) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::<serde_json::Value>::new();
        for att in {
            let __v = ({
                let __v = (msg
                    .get("attachments")
                    .cloned()
                    .unwrap_or(serde_json::to_value(&(())).unwrap()))
                .clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    serde_json::Value::Array(vec![])
                }
            });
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
            if ((out).len() as i64) >= MIQ_LINE_MAX_IMAGES {
                break;
            }
            if !(_miq_is_image_attachment(__str_of(&(att)))) {
                continue;
            }
            if __truthy(
                &({
                    let __v = (att
                        .get("size")
                        .cloned()
                        .unwrap_or(serde_json::to_value(&(0)).unwrap()))
                    .clone();
                    if __truthy(&(__v)) {
                        serde_json::to_value(
                            &(__xlate_value_compare(
                                ">",
                                &att.get("size").cloned().unwrap_or(serde_json::Value::Null),
                                &serde_json::to_value(&(limit)).unwrap(),
                            )),
                        )
                        .unwrap()
                    } else {
                        __v
                    }
                }),
            ) {
                continue;
            }
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (data) escape into enclosing scope (core/general/miq/miq_line.py:952:12)
            if (data && ((data).len() as i64) <= limit) {
                out.push(data);
            }
        }
        out
    }
    pub async fn _miq_line_sticker_bytes_for(&self, msg: &Value, limit: i64) -> Vec<Value> {
        let mut out: Vec<Value> = Vec::<serde_json::Value>::new();
        for sticker in {
            let __v = ({
                let __v = (msg
                    .get("stickers")
                    .cloned()
                    .unwrap_or(serde_json::to_value(&(())).unwrap()))
                .clone();
                if __truthy(&(__v)) {
                    __v
                } else {
                    serde_json::Value::Array(vec![])
                }
            });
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
            if !(_miq_sticker_renderable(__str_of(&(sticker)))) {
                continue;
            }
            let mut url = sticker
                .get("url")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            if !(__truthy(&(url))) {
                continue;
            }
            let mut data = (self._meme_fetch_url_image(url, limit)).await;
            if data {
                out.push(data);
            }
        }
        out
    }
    pub async fn _miq_build_line_file(
        &self,
        chain_messages: Vec<Value>,
        prefs: &Value,
        size_limit: Option<i64>,
    ) -> Option<__XlateDiscordFile> {
        let mut limit = std::cmp::min(
            (({
                let __v = (size_limit).clone();
                if (__v).as_ref().is_some_and(|__x| (*__x != 0)) {
                    __v.unwrap()
                } else {
                    crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES()
                }
            }) as i64),
            crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES(),
        );
        let mut entries: Vec<Value> = Vec::<serde_json::Value>::new();
        let mut avatar_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut emoji_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        for msg in chain_messages {
            let mut segments = (self._miq_line_segments_for(&(msg), &(emoji_cache), limit)).await;
            let mut images = (self._miq_line_image_bytes_for(&(msg), limit)).await;
            let mut stickers = (self._miq_line_sticker_bytes_for(&(msg), limit)).await;
            let mut text = _miq_clean_text(Some(
                (segments.iter().cloned().map(|seg| {
                    if __xlate_value_compare(
                        "==",
                        &(__get(&seg, "type")).clone(),
                        &serde_json::to_value(&("text")).unwrap(),
                    ) {
                        __get_str(&seg, "text", "")
                    } else {
                        format!(
                            ":{}:",
                            __str_of(&{
                                let __v = (__get(&seg, "name")).clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    serde_json::Value::String(("emoji").to_string())
                                }
                            })
                        )
                    }
                }))
                .collect::<Vec<_>>()
                .join(""),
            ));
            let mut has_emoji_image = segments.iter().any(|seg| {
                __truthy(
                    &({
                        let __v = (__xlate_value_compare(
                            "==",
                            &(__get(&(*seg), "type")).clone(),
                            &serde_json::to_value(&("emoji")).unwrap(),
                        ))
                        .clone();
                        if __v {
                            (__get(&(*seg), "image")).clone()
                        } else {
                            serde_json::to_value(&(__v)).unwrap()
                        }
                    }),
                )
            });
            if (!(!(text).is_empty())
                && !(has_emoji_image)
                && !(!(images).is_empty())
                && !(!(stickers).is_empty()))
            {
                continue;
            }
            let mut author = msg
                .get("author")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            let mut author_key = author
                .get("id")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            if __xlate_value_compare("not-in", &author_key, &avatar_cache) {
                avatar_cache[author_key] = serde_json::to_value(
                    &(if __xlate_value_compare("is-not", &author, &{
                        let _ = (());
                        serde_json::Value::Null
                    }) {
                        (self._miq_fetch_avatar_bytes(author)).await
                    } else {
                        ()
                    }),
                )
                .unwrap();
            }
            entries.push(serde_json::Value::Object(
                vec![
                    (
                        ("name").to_string(),
                        ({
                            let __v = (author
                                .get("display_name")
                                .cloned()
                                .unwrap_or(serde_json::to_value(&(())).unwrap()))
                            .clone();
                            if __truthy(&(__v)) {
                                __v
                            } else {
                                {
                                    let __v = (author
                                        .get("name")
                                        .cloned()
                                        .unwrap_or(serde_json::to_value(&("")).unwrap()))
                                    .clone();
                                    if __truthy(&(__v)) {
                                        __v
                                    } else {
                                        serde_json::Value::String(("").to_string())
                                    }
                                }
                            }
                        })
                        .clone(),
                    ),
                    (("text").to_string(), serde_json::to_value(&(text)).unwrap()),
                    (
                        ("created_at").to_string(),
                        (msg.get("created_at")
                            .cloned()
                            .unwrap_or(serde_json::to_value(&(())).unwrap()))
                        .clone(),
                    ),
                    (
                        ("avatar_bytes").to_string(),
                        ((avatar_cache)
                            .get((author_key).as_str().unwrap_or(""))
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", author_key))
                            })
                            .clone())
                        .clone(),
                    ),
                    (("author_key").to_string(), (author_key).clone()),
                    (
                        ("segments").to_string(),
                        serde_json::to_value(&(segments)).unwrap(),
                    ),
                    (
                        ("images").to_string(),
                        serde_json::to_value(&(images)).unwrap(),
                    ),
                    (
                        ("stickers").to_string(),
                        serde_json::to_value(&(stickers)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        if !(!(entries).is_empty()) {
            return { None };
        }
        (self._miq_render_line_file(entries, prefs)).await
    }
    pub async fn _miq_build_pair_file(
        &self,
        chain_messages: Vec<Value>,
        prefs: &Value,
        size_limit: Option<i64>,
    ) -> Option<__XlateDiscordFile> {
        let mut entries: Vec<Value> = Vec::<serde_json::Value>::new();
        let mut avatar_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut emoji_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut limit = std::cmp::min(
            (({
                let __v = (size_limit).clone();
                if (__v).as_ref().is_some_and(|__x| (*__x != 0)) {
                    __v.unwrap()
                } else {
                    crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES()
                }
            }) as i64),
            crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES(),
        );
        for msg in chain_messages {
            let mut segments = (self._miq_line_segments_for(&(msg), &(emoji_cache), limit)).await;
            let mut text = _miq_clean_text(Some(
                (segments.iter().cloned().map(|seg| {
                    if __xlate_value_compare(
                        "==",
                        &(__get(&seg, "type")).clone(),
                        &serde_json::to_value(&("text")).unwrap(),
                    ) {
                        __get_str(&seg, "text", "")
                    } else {
                        format!(
                            ":{}:",
                            __str_of(&{
                                let __v = (__get(&seg, "name")).clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    serde_json::Value::String(("emoji").to_string())
                                }
                            })
                        )
                    }
                }))
                .collect::<Vec<_>>()
                .join(""),
            ));
            let mut author = msg
                .get("author")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            let mut author_key = author
                .get("id")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            if __xlate_value_compare("not-in", &author_key, &avatar_cache) {
                avatar_cache[author_key] = serde_json::to_value(
                    &(if __xlate_value_compare("is-not", &author, &{
                        let _ = (());
                        serde_json::Value::Null
                    }) {
                        (self._miq_fetch_avatar_bytes(author)).await
                    } else {
                        ()
                    }),
                )
                .unwrap();
            }
            entries.push(serde_json::Value::Object(
                vec![
                    (
                        ("name").to_string(),
                        ({
                            let __v = (author
                                .get("display_name")
                                .cloned()
                                .unwrap_or(serde_json::to_value(&(())).unwrap()))
                            .clone();
                            if __truthy(&(__v)) {
                                __v
                            } else {
                                {
                                    let __v = (author
                                        .get("name")
                                        .cloned()
                                        .unwrap_or(serde_json::to_value(&("")).unwrap()))
                                    .clone();
                                    if __truthy(&(__v)) {
                                        __v
                                    } else {
                                        serde_json::Value::String(("").to_string())
                                    }
                                }
                            }
                        })
                        .clone(),
                    ),
                    (
                        ("username").to_string(),
                        ({
                            let __v = (author
                                .get("name")
                                .cloned()
                                .unwrap_or(serde_json::to_value(&("")).unwrap()))
                            .clone();
                            if __truthy(&(__v)) {
                                __v
                            } else {
                                serde_json::Value::String(("").to_string())
                            }
                        })
                        .clone(),
                    ),
                    (("text").to_string(), serde_json::to_value(&(text)).unwrap()),
                    (
                        ("created_at").to_string(),
                        (msg.get("created_at")
                            .cloned()
                            .unwrap_or(serde_json::to_value(&(())).unwrap()))
                        .clone(),
                    ),
                    (
                        ("avatar_bytes").to_string(),
                        ((avatar_cache)
                            .get((author_key).as_str().unwrap_or(""))
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", author_key))
                            })
                            .clone())
                        .clone(),
                    ),
                    (("author_key").to_string(), (author_key).clone()),
                ]
                .into_iter()
                .collect(),
            ));
        }
        entries = __xlate_slice_vec(&entries, Some(-2 as i64), None, None);
        if !(!(entries).is_empty()) {
            return { None };
        }
        (self._miq_render_pair_file(entries, prefs)).await
    }
    pub async fn _miq_build_versus_file(
        &self,
        chain_messages: Vec<Value>,
        prefs: &Value,
        size_limit: Option<i64>,
    ) -> Option<__XlateDiscordFile> {
        let mut entries: Vec<Value> = Vec::<serde_json::Value>::new();
        let mut avatar_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut emoji_cache: Value = serde_json::Value::Object(vec![].into_iter().collect());
        let mut limit = std::cmp::min(
            (({
                let __v = (size_limit).clone();
                if (__v).as_ref().is_some_and(|__x| (*__x != 0)) {
                    __v.unwrap()
                } else {
                    crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES()
                }
            }) as i64),
            crate::core::general::meme::__data_MEME_MAX_IMAGE_BYTES(),
        );
        for msg in chain_messages {
            let mut segments = (self._miq_line_segments_for(&(msg), &(emoji_cache), limit)).await;
            let mut text = _miq_clean_text(Some(
                (segments.iter().cloned().map(|seg| {
                    if __xlate_value_compare(
                        "==",
                        &(__get(&seg, "type")).clone(),
                        &serde_json::to_value(&("text")).unwrap(),
                    ) {
                        __get_str(&seg, "text", "")
                    } else {
                        format!(
                            ":{}:",
                            __str_of(&{
                                let __v = (__get(&seg, "name")).clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    serde_json::Value::String(("emoji").to_string())
                                }
                            })
                        )
                    }
                }))
                .collect::<Vec<_>>()
                .join(""),
            ));
            let mut author = msg
                .get("author")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            let mut author_key = author
                .get("id")
                .cloned()
                .unwrap_or(serde_json::to_value(&(())).unwrap());
            if __xlate_value_compare("not-in", &author_key, &avatar_cache) {
                avatar_cache[author_key] = serde_json::to_value(
                    &(if __xlate_value_compare("is-not", &author, &{
                        let _ = (());
                        serde_json::Value::Null
                    }) {
                        (self._miq_fetch_avatar_bytes(author)).await
                    } else {
                        ()
                    }),
                )
                .unwrap();
            }
            entries.push(serde_json::Value::Object(
                vec![
                    (
                        ("name").to_string(),
                        ({
                            let __v = (author
                                .get("display_name")
                                .cloned()
                                .unwrap_or(serde_json::to_value(&(())).unwrap()))
                            .clone();
                            if __truthy(&(__v)) {
                                __v
                            } else {
                                {
                                    let __v = (author
                                        .get("name")
                                        .cloned()
                                        .unwrap_or(serde_json::to_value(&("")).unwrap()))
                                    .clone();
                                    if __truthy(&(__v)) {
                                        __v
                                    } else {
                                        serde_json::Value::String(("").to_string())
                                    }
                                }
                            }
                        })
                        .clone(),
                    ),
                    (
                        ("username").to_string(),
                        ({
                            let __v = (author
                                .get("name")
                                .cloned()
                                .unwrap_or(serde_json::to_value(&("")).unwrap()))
                            .clone();
                            if __truthy(&(__v)) {
                                __v
                            } else {
                                serde_json::Value::String(("").to_string())
                            }
                        })
                        .clone(),
                    ),
                    (("text").to_string(), serde_json::to_value(&(text)).unwrap()),
                    (
                        ("created_at").to_string(),
                        (msg.get("created_at")
                            .cloned()
                            .unwrap_or(serde_json::to_value(&(())).unwrap()))
                        .clone(),
                    ),
                    (
                        ("avatar_bytes").to_string(),
                        ((avatar_cache)
                            .get((author_key).as_str().unwrap_or(""))
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", author_key))
                            })
                            .clone())
                        .clone(),
                    ),
                    (("author_key").to_string(), (author_key).clone()),
                ]
                .into_iter()
                .collect(),
            ));
        }
        entries = __xlate_slice_vec(&entries, Some(-2 as i64), None, None);
        if !(!(entries).is_empty()) {
            return { None };
        }
        (self._miq_render_versus_file(entries, prefs)).await
    }
    // UNIMPLEMENTED: function `_miq_build_file` has unannotated parameter(s): author, created_at (core/general/miq/miq_line.py:1100:4)
    // UNIMPLEMENTED: function `_miq_line_channel_resolver` has unannotated parameter(s): channel_id (core/general/miq/miq_line.py:1191:4)
    // UNIMPLEMENTED: function `_miq_line_file_for` has unannotated parameter(s): target (core/general/miq/miq_line.py:1202:4)
    // UNIMPLEMENTED: function `_miq_pair_file_for` has unannotated parameter(s): target (core/general/miq/miq_line.py:1221:4)
    // UNIMPLEMENTED: function `_miq_versus_file_for` has unannotated parameter(s): target (core/general/miq/miq_line.py:1240:4)
}

fn main() {}
