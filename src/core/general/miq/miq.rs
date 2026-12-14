//! MIQ（引用画像）の中核：フォント解決・絵文字フォールバック・基本描画・設定保存。元 cogs/general.py から分割。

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
fn __pypow_f64(__a: f64, __b: f64) -> f64 {
    if __a == 0.0 && __b < 0.0 {
        __xlate_raise(
            "ZeroDivisionError",
            "0.0 cannot be raised to a negative power".to_string(),
        );
    }
    __a.powf(__b)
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
fn __xlate_normpath<P: AsRef<std::path::Path>>(__p_in: P) -> String {
    let __p_cow = __p_in.as_ref().to_string_lossy();
    let __p: &str = __p_cow.as_ref();
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath<P: AsRef<std::path::Path>>(__p_in: P) -> String {
    let __p_cow = __p_in.as_ref().to_string_lossy();
    let __p: &str = __p_cow.as_ref();
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser<P: AsRef<std::path::Path>>(__p_in: P) -> String {
    let __p_cow = __p_in.as_ref().to_string_lossy();
    let __p: &str = __p_cow.as_ref();
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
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

pub use crate::core::paths::repo_root as _shared_repo_root;

pub use crate::core::support::emojis::AGO_TICKET;
pub use crate::core::support::emojis::BOOK;
pub use crate::core::support::emojis::DICE;
pub use crate::core::support::emojis::GAME;
pub use crate::core::support::emojis::MUSIC;

pub use crate::core::general::common::*;

pub use crate::core::general::exp::levelup::_levelup_pick_font;
pub use crate::core::general::exp::levelup::_levelup_safe_name;
// UNIMPLEMENTED: project import `exp.levelup` has unresolved symbol(s): _levelup_font (core/general/miq/miq.py:9:0)

pub const MIQ_MAX_CHARS: i64 = 400;

pub const MIQ_COOLDOWN: f64 = 3.0;

pub const MIQ_GIF_MAX_FRAMES: i64 = 24;

pub const MIQ_LINE_MAX_MESSAGES: i64 = 4;

pub const MIQ_LINE_MAX_IMAGES: i64 = 2;

pub fn __data_MIQ_FORMATS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("random").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ランダム").to_string()),
                            serde_json::to_value(&(DICE)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("quote").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("引用 (従来)").to_string()),
                            serde_json::Value::String(("🖼️").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("manga").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("漫画風").to_string()),
                            serde_json::Value::String(("💥").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("music").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("音楽再生風").to_string()),
                            serde_json::to_value(&(MUSIC)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("line").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("LINE風").to_string()),
                            serde_json::Value::String(("💬").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("news").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ニュース速報風").to_string()),
                            serde_json::Value::String(("📺").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("xpost").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("X投稿風").to_string()),
                            serde_json::Value::String(("🐦").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("rpg").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("RPG風").to_string()),
                            serde_json::to_value(&(GAME)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("blueprint").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("設計図風").to_string()),
                            serde_json::Value::String(("📐").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("pixel").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("レトロゲーム風").to_string()),
                            serde_json::Value::String(("👾").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("card").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("トレカ風").to_string()),
                            serde_json::Value::String(("🎴").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("neon").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ネオン風").to_string()),
                            serde_json::Value::String(("🌃").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("dark").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ダーク風").to_string()),
                            serde_json::Value::String(("🎬").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("pop").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ポップ風").to_string()),
                            serde_json::Value::String(("💛").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("pastel").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("パステル風").to_string()),
                            serde_json::Value::String(("🌸").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("ticket").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("チケット風").to_string()),
                            serde_json::to_value(&(AGO_TICKET)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("note").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ノート風").to_string()),
                            serde_json::Value::String(("📓").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("pair").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ペアハート風").to_string()),
                            serde_json::Value::String(("💞").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("versus").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("VS対決風").to_string()),
                            serde_json::Value::String(("⚔️").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("luxury").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("ゴールド縦書き風").to_string()),
                            serde_json::Value::String(("👑").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("tate").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("和風縦書き風").to_string()),
                            serde_json::Value::String(("🎋").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("novel").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("小説風").to_string()),
                            serde_json::to_value(&(BOOK)).unwrap(),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("glass").to_string(),
                    serde_json::to_value(
                        &((
                            serde_json::Value::String(("グラスカード風").to_string()),
                            serde_json::Value::String(("💠").to_string()),
                        )),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const MIQ_RANDOM_POOL: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "quote",
    "manga",
    "music",
    "news",
    "xpost",
    "rpg",
    "blueprint",
    "pixel",
    "card",
    "neon",
    "dark",
    "pop",
    "pastel",
    "ticket",
    "note",
    "luxury",
    "tate",
    "novel",
    "glass",
);

pub fn miq_resolve_format(prefs_or_format: &Value) -> String {
    let mut fmt = (if (prefs_or_format.is_object()) {
        __get(&prefs_or_format, "format")
    } else {
        prefs_or_format
    })
    .clone();
    if __xlate_value_compare("==", &fmt, &serde_json::to_value(&("random")).unwrap()) {
        return random.choice(MIQ_RANDOM_POOL);
    }
    if (__xlate_value_compare("in", &fmt, &__data_MIQ_FORMATS())
        && __xlate_value_compare("!=", &fmt, &serde_json::to_value(&("random")).unwrap()))
    {
        return __str_of(&(fmt));
    }
    "quote".to_string()
}

pub fn _miq_repo_root() -> PathBuf {
    _shared_repo_root()
}

pub fn __data__MIQ_ASSET_FONTS() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| _MIQ_REPO_ROOT.join("assets").join("fonts"))
}

pub fn _miq_af(name: String) -> String {
    __data__MIQ_ASSET_FONTS()
        .join(&name)
        .to_string_lossy()
        .into_owned()
}

pub fn __data__MIQ_REPO_FONT() -> &'static String {
    static DATA: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        _MIQ_REPO_ROOT
            .join("font.ttf")
            .to_string_lossy()
            .into_owned()
    })
}

pub const MIQ_THEMES: &[(&str, (&str, &str, (i64, i64, i64), (i64, i64, i64)))] = &[
    (
        "bw",
        ("Black/White (default)", "🖤", (0, 0, 0), (255, 255, 255)),
    ),
    ("wb", ("White/Black", "🤍", (255, 255, 255), (0, 0, 0))),
    ("navy", ("Navy/Ice", "💙", (9, 16, 38), (214, 232, 255))),
    ("rose", ("Wine/Rose", "❤️", (46, 8, 20), (255, 224, 232))),
    (
        "forest",
        ("Forest/Mint", "💚", (8, 30, 22), (212, 255, 232)),
    ),
    (
        "sepia",
        ("Paper/Brown", "🤎", (244, 235, 214), (62, 42, 22)),
    ),
];

pub fn __global__MIQ_FONTS_CACHE(
) -> &'static std::sync::Mutex<Option<Vec<(String, String, Option<String>)>>> {
    static DATA: std::sync::OnceLock<
        std::sync::Mutex<Option<Vec<(String, String, Option<String>)>>>,
    > = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub const _MIQ_JP_PROBE: &str = "あア漢字かなカナ、。ー";

pub fn _font_covers_japanese(path: String) -> bool {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<bool> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                // UNIMPLEMENTED: import `fontTools.ttLib` has no Rust mapping (core/general/miq/miq.py:162:8)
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
                            || -> Option<bool> {
                                return Some(true);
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
    {
        __xlate_install_exc_hook();
        let mut __try_ret_5: Option<bool> = None;
        let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_4 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (cmap) escape into enclosing scope (core/general/miq/miq.py:166:8)
                return Some(
                    _MIQ_JP_PROBE
                        .chars()
                        .map(|__c| __c.to_string())
                        .all(|ch| cmap.contains(&__xlate_ord(&(*ch)))),
                );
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
                            || -> Option<bool> {
                                return Some(false);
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

pub fn _miq_discover_asset_fonts() -> Vec<(String, String, String)> {
    // PIL import (subset mapped)
    if !(__data__MIQ_ASSET_FONTS().is_dir()) {
        return Vec::<(String, String, String)>::new();
    }
    let mut discovered: Vec<(String, String, String)> = Vec::<(String, String, String)>::new();
    for entry in {
        let __v = std::fs::read_dir(&__data__MIQ_ASSET_FONTS())
            .unwrap_or_else(|__e| __xlate_raise("OSError", __e.to_string()))
            .filter_map(|__e| __e.ok().map(|__e| __e.path()))
            .collect::<Vec<std::path::PathBuf>>()
            .clone();
        let __rev = false;
        let __kf = |__xlate_elem: PathBuf| {
            let p = __xlate_elem;
            p.file_name()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default()
                .to_lowercase()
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
    } {
        if (!(entry.is_file())
            || !{
                let __in_lhs = entry
                    .extension()
                    .map(|__s| format!(".{}", __s.to_string_lossy()))
                    .unwrap_or_default()
                    .to_lowercase();
                let __in_t = (".ttf".to_string(), ".otf".to_string(), ".ttc".to_string());
                __in_t.0 == __in_lhs || __in_t.1 == __in_lhs || __in_t.2 == __in_lhs
            })
        {
            continue;
        }
        let mut path = entry.to_string_lossy().into_owned();
        {
            __xlate_install_exc_hook();
            let mut __try_ret_10: Option<Vec<(String, String, String)>> = None;
            let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
            let mut __try_jump_8: u8 = 0;
            let __try_res_9 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Vec<(String, String, String)>> {
                    todo!("UNIMPLEMENTED: PIL ImageFont.truetype is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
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
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_12 =
                                std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                    || -> Option<Vec<(String, String, String)>> {
                                        crate::core::general::common::__data_logger().debug(
                                            &format!(
                                                "{}",
                                                "MIQ: フォント探索中の読み込みに失敗しました"
                                            ),
                                        );
                                        {
                                            __try_jump_8 = 2;
                                            return None;
                                        }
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
            if __try_jump_8 == 1 {
                break;
            } else if __try_jump_8 == 2 {
                continue;
            }
        }
        if !(_font_covers_japanese(path)) {
            continue;
        }
        let mut key = {
            let __v = ({
                let __chars = "_";
                __XlatePattern::new(&"[^a-z0-9]+")
                    .sub(
                        &"_",
                        &entry
                            .file_stem()
                            .map(|__s| __s.to_string_lossy().into_owned())
                            .unwrap_or_default()
                            .to_lowercase(),
                    )
                    .trim_matches(|__c: char| __chars.contains(__c))
                    .to_string()
            })
            .clone();
            if !(__v).is_empty() {
                __v
            } else {
                "asset".to_string()
            }
        };
        discovered.push((
            key,
            entry
                .file_stem()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
            path,
        ));
    }
    discovered
}

pub fn _miq_available_fonts() -> Vec<(String, String, Option<String>)> {
    if __global__MIQ_FONTS_CACHE()
        .lock()
        .unwrap()
        .clone()
        .is_some()
    {
        return (__global__MIQ_FONTS_CACHE().lock().unwrap().clone()).unwrap();
    }
    // PIL import (subset mapped)
    let mut found: Vec<(String, String, Option<String>)> =
        Vec::<(String, String, Option<String>)>::new();
    for (key, label, paths) in _MIQ_FONT_DEFS {
        for path in paths {
            if (!(path) || !(std::path::Path::new(&path).exists())) {
                continue;
            }
            {
                __xlate_install_exc_hook();
                let mut __try_ret_15: Option<Vec<(String, String, Option<String>)>> = None;
                let mut __try_pend_16: Option<Box<dyn std::any::Any + Send>> = None;
                let mut __try_jump_13: u8 = 0;
                let __try_res_14 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<Vec<(String, String, Option<String>)>> {
                        todo!("UNIMPLEMENTED: PIL ImageFont.truetype is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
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
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_17 =
                                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                        || -> Option<Vec<(String, String, Option<String>)>> {
                                            crate::core::general::common::__data_logger().debug(
                                                &format!(
                                                    "{}",
                                                    "MIQ: フォント候補の読み込みに失敗しました"
                                                ),
                                            );
                                            {
                                                __try_jump_13 = 2;
                                                return None;
                                            }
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
                if __try_jump_13 == 1 {
                    break;
                } else if __try_jump_13 == 2 {
                    continue;
                }
            }
            if !(_font_covers_japanese(path)) {
                continue;
            }
            found.push((key, label, path));
            break;
        }
    }
    let mut _seen_paths = found
        .iter()
        .filter_map(|__comp_item| {
            let (_k, _l, path) = __comp_item.clone();
            if (path).as_ref().is_some_and(|__x| !__x.is_empty()) {
                Some(path)
            } else {
                None
            }
        })
        .collect::<std::collections::HashSet<_>>();
    let mut _seen_keys = found
        .iter()
        .filter_map(|__comp_item| {
            let (key, _l, _p) = __comp_item.clone();
            Some(key)
        })
        .collect::<std::collections::HashSet<_>>();
    for (key, label, path) in _miq_discover_asset_fonts() {
        if (_seen_paths.contains(&path) || _seen_keys.contains(&key)) {
            continue;
        }
        found.push({
            let __t = ((key, label, path));
            (__t.0, __t.1, Some(__t.2))
        });
        {
            _seen_paths.insert(Some(path));
        };
        {
            _seen_keys.insert(key);
        };
    }
    if !(!(found).is_empty()) {
        let mut repo = __data__MIQ_REPO_FONT();
        if __truthy(
            &({
                let __v = (repo).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(std::path::Path::new(&repo).exists())).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_19: Option<Vec<(String, String, Option<String>)>> = None;
                let mut __try_pend_20: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_18 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<Vec<(String, String, Option<String>)>> {
                        todo!("UNIMPLEMENTED: PIL ImageFont.truetype is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
                        if _font_covers_japanese(repo) {
                            found.push({
                                let __t = ((
                                    "hachi".to_string(),
                                    ("Hachi Maru Pop (リポジトリ同梱)").to_string(),
                                    repo,
                                ));
                                (__t.0, __t.1, Some(__t.2))
                            });
                        }
                        None
                    },
                ));
                match __try_res_18 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_19 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_21 =
                                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                        || -> Option<Vec<(String, String, Option<String>)>> {
                                            crate::core::general::common::__data_logger().debug(
                                                &format!(
                                                    "{}",
                                                    "MIQ: フォント情報の読み込みに失敗しました"
                                                ),
                                            );
                                            None
                                        },
                                    ));
                                match __h_res_21 {
                                    Ok(__hr) => {
                                        __try_ret_19 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_20 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_20 = Some(__payload);
                            }
                        } else {
                            __try_pend_20 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_20 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_19 {
                    return __v;
                }
            }
        }
    }
    if !(!(found).is_empty()) {
        found.push((
            "default".to_string(),
            "Default".to_string(),
            (_levelup_pick_font()).0,
        ));
    }
    *__global__MIQ_FONTS_CACHE().lock().unwrap() = Some(found);
    found
}

// UNIMPLEMENTED: return type of `_miq_load_font` cannot be determined uniquely from its return statements (core/general/miq/miq.py:261:0)

pub const _MIQ_EMOJI_SIZE: i64 = 109;

pub const _MIQ_EMOJI_PATHS: (&str, &str, &str, &str) = (
    "assets/fonts/NotoColorEmoji.ttf",
    "assets/fonts/emoji.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji.ttf",
    "/usr/share/fonts/truetype/noto/NotoColorEmoji-Regular.ttf",
);

pub const _MIQ_SYMBOL_PATHS: (&str, &str, &str, &str) = (
    "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols-Regular.ttf",
    "/usr/share/fonts/truetype/noto/NotoSansSymbols2-Regular.ttf",
    "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
);

pub fn __global__MIQ_FONT_CMAP_CACHE() -> &'static std::sync::Mutex<Value> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::sync::Mutex::new(serde_json::Value::Object(vec![].into_iter().collect()))
    })
}

pub fn __global__MIQ_FONT_OBJ_CACHE() -> &'static std::sync::Mutex<Value> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::sync::Mutex::new(serde_json::Value::Object(vec![].into_iter().collect()))
    })
}

pub fn __global__MIQ_EMOJI_PATH_CACHE() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _miq_emoji_font_path() -> Option<String> {
    if __global__MIQ_EMOJI_PATH_CACHE()
        .lock()
        .unwrap()
        .clone()
        .is_some()
    {
        return {
            let _ = (__global__MIQ_EMOJI_PATH_CACHE().lock().unwrap().clone());
            None
        };
    }
    *__global__MIQ_EMOJI_PATH_CACHE().lock().unwrap() = "";
    let mut root = _MIQ_REPO_ROOT;
    for cand in {
        let __t = (_MIQ_EMOJI_PATHS);
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
    } {
        let mut p = if !(cand.starts_with(&"/")) {
            root.join(cand).to_string_lossy().into_owned()
        } else {
            cand.to_string()
        };
        if std::path::Path::new(&p).exists() {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_MIQ_EMOJI_PATH_CACHE) escape into enclosing scope (core/general/miq/miq.py:304:12)
        }
    }
    {
        let _ = ({
            let __v = (__global__MIQ_EMOJI_PATH_CACHE().lock().unwrap().clone()).clone();
            if {
                let _ = (__v);
                false
            } {
                __v
            } else {
                ()
            }
        });
        None
    }
}

pub fn _miq_font_cmap(path: String) -> Option<Value> {
    if __xlate_value_compare(
        "in",
        &serde_json::to_value(&(path)).unwrap(),
        &__global__MIQ_FONT_CMAP_CACHE().lock().unwrap().clone(),
    ) {
        return Some(
            (__global__MIQ_FONT_CMAP_CACHE().lock().unwrap().clone())
                .get(path.as_str())
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", path.as_str())))
                .clone(),
        );
    }
    let mut cmap = ();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_24: Option<Option<Value>> = None;
        let mut __try_pend_25: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_23 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                // UNIMPLEMENTED: import `fontTools.ttLib` has no Rust mapping (core/general/miq/miq.py:321:8)
                cmap = TTFont(path).getBestCmap();
                None
            }));
        match __try_res_23 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_24 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_26 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                crate::core::general::common::__data_logger().debug(&format!(
                                    "{}",
                                    "MIQ: フォントの cmap 取得に失敗しました"
                                ));
                                cmap = ();
                                None
                            },
                        ));
                        match __h_res_26 {
                            Ok(__hr) => {
                                __try_ret_24 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_25 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_25 = Some(__payload);
                    }
                } else {
                    __try_pend_25 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_25 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_24 {
            return __v;
        }
    }
    {
        let __k = path;
        let __v = serde_json::to_value(&(cmap)).unwrap();
        if let Some(__m) = __global__MIQ_FONT_CMAP_CACHE()
            .lock()
            .unwrap()
            .as_object_mut()
        {
            __m.insert(__k.to_string(), __v);
        } else {
            __xlate_raise(
                "TypeError",
                "object does not support item assignment".to_string(),
            );
        }
    }
    {
        let _ = (cmap);
        None
    }
}

pub fn _miq_font_has_char(path: String, ch: String) -> bool {
    let mut cmap = _miq_font_cmap(path);
    if cmap.is_none() {
        return true;
    }
    __xlate_value_compare(
        "in",
        &serde_json::to_value(&(__xlate_ord(&ch))).unwrap(),
        &cmap.clone().unwrap(),
    )
}

pub fn _miq_split_units(text: String) -> Vec<String> {
    let mut units: Vec<String> = Vec::<String>::new();
    let mut i = 0;
    let mut n = ((text).chars().count() as i64);
    while i < n {
        let mut unit = __xlate_str_index(&text, i as i64);
        i += 1;
        while i < n {
            let mut o = __xlate_ord(&__xlate_str_index(&text, i as i64));
            if ({
                let __in_lhs = o;
                let __in_t = (65039, 65038);
                __in_t.0 == __in_lhs || __in_t.1 == __in_lhs
            } || {
                let __cmp_27 = o;
                (127995 <= __cmp_27) && (__cmp_27 <= 127999)
            }) {
                unit.push_str(&__xlate_str_index(&text, i as i64));
                i += 1;
                continue;
            }
            if (o == 8205 && i + 1 < n) {
                unit.push_str(&format!(
                    "{}{}",
                    __xlate_str_index(&text, i as i64),
                    __xlate_str_index(&text, i + 1 as i64)
                ));
                i += 2;
                continue;
            }
            if o == 8419 {
                unit.push_str(&__xlate_str_index(&text, i as i64));
                i += 1;
                break;
            }
            break;
        }
        units.push(unit.clone());
    }
    units
}

pub fn _miq_unit_bases(unit: String) -> String {
    (unit
        .chars()
        .map(|__c| __c.to_string())
        .filter(|ch| {
            (!{
                let __in_lhs = __xlate_ord(&ch);
                let __in_t = (65039, 65038, 8205, 8419);
                __in_t.0 == __in_lhs
                    || __in_t.1 == __in_lhs
                    || __in_t.2 == __in_lhs
                    || __in_t.3 == __in_lhs
            } && !({
                let __cmp_28 = __xlate_ord(&ch);
                (127995 <= __cmp_28) && (__cmp_28 <= 127999)
            }))
        })
        .map(|ch| ch))
    .collect::<Vec<_>>()
    .join("")
}

pub fn _miq_is_emoji_unit(unit: String, emoji_path: Option<String>) -> bool {
    if !((emoji_path).as_ref().is_some_and(|__x| !__x.is_empty())) {
        return false;
    }
    let mut bases = _miq_unit_bases(unit);
    if !(!(bases).is_empty()) {
        return false;
    }
    let mut o = __xlate_ord(&__xlate_str_index(&bases, 0 as i64));
    if (o < 8192 && !"©®".contains(&__xlate_str_index(&bases, 0 as i64))) {
        return false;
    }
    _miq_font_has_char(
        emoji_path.clone().unwrap(),
        __xlate_str_index(&bases, 0 as i64),
    )
}

pub fn _miq_fallback_fonts(primary_path: Option<String>, size: i64) -> Vec<String> {
    let mut chain = vec![];
    // UNIMPLEMENTED: annotated assignment `seen` has an unsupported type annotation (core/general/miq/miq.py:390:4)
    // UNIMPLEMENTED: function `_add` has unannotated parameter(s): path (core/general/miq/miq.py:392:4)
    _add(primary_path);
    {
        __xlate_install_exc_hook();
        let mut __try_ret_30: Option<Vec<String>> = None;
        let mut __try_pend_31: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_29 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<String>> {
                for (_k, _l, path) in _miq_available_fonts() {
                    _add(path);
                }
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
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_32 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<String>> {
                                crate::core::general::common::__data_logger().debug(&format!(
                                    "{}",
                                    "MIQ: フォールバックフォントの収集に失敗しました"
                                ));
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
            return __v;
        }
    }
    _add(__data__MIQ_REPO_FONT());
    for cand in {
        let __t = (_MIQ_SYMBOL_PATHS);
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
    } {
        _add(cand);
    }
    chain
}

// UNIMPLEMENTED: return type of `_miq_unit_font` cannot be determined uniquely from its return statements (core/general/miq/miq.py:419:0)

pub fn _miq_emoji_width(unit: String, size: i64, emoji_path: String) -> f64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_34: Option<f64> = None;
        let mut __try_pend_35: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_33 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<f64> {
                // PIL import (subset mapped)
                let mut font = todo!("UNIMPLEMENTED: PIL ImageFont.truetype is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
                let mut tmp = __XlateImage::new(
                    "RGBA",
                    (160),
                    (160),
                    __XlatePilColor::Tuple(vec![(0), (0), (0), (0)]),
                );
                todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
                let mut bbox = (tmp).getbbox();
                if !((bbox).as_ref().is_some_and(|__x| true)) {
                    return Some(((size) as f64));
                }
                return Some(
                    ((__truediv(
                        (size * ((bbox.clone().unwrap()).2 - (bbox.clone().unwrap()).0) as f64),
                        ((bbox.clone().unwrap()).3 - (bbox.clone().unwrap()).1 as f64),
                    )) as f64),
                );
                None
            },
        ));
        match __try_res_33 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_34 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_36 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<f64> {
                                crate::core::general::common::__data_logger()
                                    .debug(&format!("{}", "MIQ: 絵文字幅の計測に失敗しました"));
                                return Some(((size) as f64));
                                None
                            },
                        ));
                        match __h_res_36 {
                            Ok(__hr) => {
                                __try_ret_34 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_35 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_35 = Some(__payload);
                    }
                } else {
                    __try_pend_35 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_35 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_34 {
            return __v;
        }
    }
    unreachable!();
}

// UNIMPLEMENTED: function `_miq_unit_width` has unannotated parameter(s): draw (core/general/miq/miq.py:447:0)

// UNIMPLEMENTED: function `_miq_render_emoji_unit` has unannotated parameter(s): layer, draw (core/general/miq/miq.py:461:0)

// UNIMPLEMENTED: function `_miq_draw_centered` has unannotated parameter(s): layer, fill (core/general/miq/miq.py:485:0)

// UNIMPLEMENTED: function `_miq_wrap_units` has unannotated parameter(s): draw (core/general/miq/miq.py:523:0)

// UNIMPLEMENTED: function `_miq_fit_units` has unannotated parameter(s): draw (core/general/miq/miq.py:551:0)

// UNIMPLEMENTED: function `_miq_draw_units_line` has unannotated parameter(s): layer, draw, line, fill (core/general/miq/miq.py:574:0)

// UNIMPLEMENTED: function `_miq_units_width` has unannotated parameter(s): draw (core/general/miq/miq.py:595:0)

// UNIMPLEMENTED: function `_miq_truncate_units` has unannotated parameter(s): draw (core/general/miq/miq.py:611:0)

// UNIMPLEMENTED: function `_miq_draw_name_units` has unannotated parameter(s): layer, draw (core/general/miq/miq.py:641:0)

pub fn _miq_display_text(text: Option<String>) -> String {
    if !((text).as_ref().is_some_and(|__x| !__x.is_empty())) {
        return "".to_string();
    }
    let mut out = vec![];
    for ch in text.clone().unwrap().chars().map(|__c| __c.to_string()) {
        let mut o = __xlate_ord(&ch);
        if (o < 32 || o == 127) {
            out.push(" ".to_string());
        } else {
            out.push(ch.clone());
        }
    }
    out.join("").trim().to_string()
}

pub fn __data__MIQ_CUSTOM_EMOJI() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<a?:\\w+:\\d+>"))
}

pub fn _miq_clean_text(mut text: Option<String>) -> String {
    text = Some(__data__MIQ_CUSTOM_EMOJI().sub(&"", &{
        let __v = (text).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            "".to_string()
        }
    }));
    {
        __xlate_install_exc_hook();
        let mut __try_ret_38: Option<String> = None;
        let mut __try_pend_39: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_37 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                text = discord.utils.remove_markdown(text.clone().unwrap());
                None
            }));
        match __try_res_37 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_38 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_40 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<String> {
                                crate::core::general::common::__data_logger()
                                    .debug(&format!("{}", "MIQ: マークダウン除去に失敗しました"));
                                None
                            },
                        ));
                        match __h_res_40 {
                            Ok(__hr) => {
                                __try_ret_38 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_39 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_39 = Some(__payload);
                    }
                } else {
                    __try_pend_39 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_39 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_38 {
            return __v;
        }
    }
    let mut out: Vec<String> = Vec::<String>::new();
    for ch in text.into_iter() {
        let mut o = __xlate_ord(&ch);
        if ch == "\n" {
            out.push(ch);
        } else if (ch == "\t" || o < 32) {
            out.push((" ").to_string());
        } else if {
            let __in_lhs = o;
            let __in_t = (8203, 65279);
            __in_t.0 == __in_lhs || __in_t.1 == __in_lhs
        } {
            continue;
        } else {
            out.push(ch);
        }
    }
    let mut cleaned = __XlatePattern::new(&"\\n{3,}")
        .sub(&"\n\n", &out.join(""))
        .trim()
        .to_string();
    if ((cleaned).chars().count() as i64) > MIQ_MAX_CHARS {
        cleaned = format!(
            "{}{}",
            __xlate_slice_str(&cleaned, None, Some(MIQ_MAX_CHARS - 1 as i64), None)
                .trim_end()
                .to_string(),
            "…"
        );
    }
    cleaned
}

pub fn __data__MIQ_NO_LINE_START() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        "。、，．,.!?！？」』）)］]｝}ー々ゝゞぁぃぅぇぉっゃゅょァィゥェォッャュョ…・:;：；"
            .chars()
            .map(|__c| __c.to_string())
            .collect::<std::collections::HashSet<_>>()
    })
}

// UNIMPLEMENTED: function `_miq_wrap` has unannotated parameter(s): font (core/general/miq/miq.py:733:0)

// UNIMPLEMENTED: return type of `_miq_fit` cannot be determined uniquely from its return statements (core/general/miq/miq.py:760:0)

// UNIMPLEMENTED: function `_miq_mix` has unannotated parameter(s): a, b (core/general/miq/miq.py:779:0)

// UNIMPLEMENTED: function `_miq_lum` has unannotated parameter(s): c (core/general/miq/miq.py:784:0)

// UNIMPLEMENTED: function `_miq_contrast` has unannotated parameter(s): color (core/general/miq/miq.py:788:0)

pub fn render_miq_frames(
    frames: Vec<Value>,
    text: String,
    name: String,
    username: String,
    watermark: String,
    grayscale: bool,
    color_text: bool,
    flip: bool,
    bold: bool,
    full: bool,
    font_path: Option<String>,
    theme: String,
) -> Vec<Value> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_W, MIQ_H);
    let (mut _label, mut _emoji, mut bg, mut fg) = {
        let __v = (MIQ_THEMES
            .iter()
            .find(|(__k, _)| *__k == theme)
            .map(|(_, __v)| *__v))
        .clone();
        if {
            let _ = &(__v);
            true
        } {
            __v
        } else {
            MIQ_THEMES
                .iter()
                .find(|(__k, _)| *__k == "bw")
                .map(|(_, __v)| *__v)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "bw")))
        }
    };
    let mut dark_bg = _miq_lum(bg) < 128.0;
    if __truthy(
        &({
            let __v = (color_text).clone();
            if __v {
                serde_json::to_value(&(frames)).unwrap()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        let mut avg = __xlate_index(&(frames), 0 as i64)
            .convert("RGB")
            .resize((1, 1), Image.BILINEAR)
            .getpixel((0, 0));
        fg = _miq_contrast(avg, dark_bg);
    }
    let mut sub = _miq_mix(fg, bg, 0.42);
    let mut layer = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut d = __XlateImageDraw {
        img: (layer).clone(),
    };
    if full {
        let (mut cx, mut text_w) = (__floordiv(W, 2), 960);
    } else {
        let mut side = W - H;
        let mut cx = if flip {
            __floordiv(side, 2)
        } else {
            H + __floordiv(side, 2)
        };
        let mut text_w = side - 80;
    }
    let mut _miq_can_cjk: bool = false;
    if (font_path).as_ref().is_some_and(|__x| !__x.is_empty()) {
        _miq_can_cjk = _font_covers_japanese(font_path.clone().unwrap());
    } else {
        _miq_can_cjk = (_levelup_pick_font()).1;
    }
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let (mut font, mut lines, mut lh, mut size) = _miq_fit(d, text, font_path, text_w, 350, 72, 22);
    let mut name_size = 34;
    let mut name_font = _miq_load_font(font_path, name_size);
    while (name_size > 18
        && _miq_units_width(d, format!("- {}", shown_name), font_path, name_size) > text_w)
    {
        name_size -= 2;
        name_font = _miq_load_font(font_path, name_size);
    }
    let mut user_font = _miq_load_font(font_path, 22);
    let mut wm_font = _miq_load_font(font_path, 20);
    let (mut name_lh, mut user_lh, mut gap) = ((((name_size as f64) * 1.4) as i64), 32, 26);
    let mut block_h = ((lines).len() as i64) * lh
        + gap
        + name_lh
        + (if !(shown_user).is_empty() { user_lh } else { 0 });
    let mut y = std::cmp::max(24, __floordiv(H - block_h, 2));
    let mut sw = if bold {
        std::cmp::max(1, __floordiv(size, 36))
    } else {
        0
    };
    let mut fg4 = {
        let __t = (fg);
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
    }
    .collect::<Vec<_>>()
        + (255,);
    for line in lines {
        if line {
            _miq_draw_centered(layer, d, cx, y, line, size, fg4, sw, font_path);
        }
        y += lh;
    }
    y += gap;
    let mut nsw = if bold { 1 } else { 0 };
    _miq_draw_centered(
        layer,
        d,
        cx,
        y,
        format!("- {}", shown_name),
        name_size,
        fg4,
        nsw,
        font_path,
    );
    y += name_lh;
    if !(shown_user).is_empty() {
        _miq_draw_centered(
            layer,
            d,
            cx,
            y,
            format!("@{}", shown_user),
            22,
            sub.into_iter().collect::<Vec<_>>() + (255,),
            0,
            font_path,
        );
    }
    if !(watermark).is_empty() {
        let mut wm = _levelup_safe_name(watermark, _miq_can_cjk);
        if (flip && !(full)) {
            todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        } else {
            todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        }
    }
    let mut mask = ();
    if !(full) {
        mask = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
        let mut md =
            todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
        for x in 0..H {
            let mut t = __truediv((x as f64), (H - 1 as f64));
            let mut a = if t <= 0.32 {
                255
            } else {
                ((255
                    * __pypow_f64(
                        ((0.0).max(1 - __truediv((t - 0.32 as f64), 0.68)) as f64),
                        1.15,
                    )) as i64)
            };
            let mut px = if flip { H - 1 - x } else { x };
            todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
        }
    }
    let mut out = vec![];
    for frame in frames {
        if __xlate_value_compare(
            "in",
            &frame
                .get("mode")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
            &serde_json::to_value(&(("RGBA".to_string(), "LA".to_string(), "P".to_string())))
                .unwrap(),
        ) {
            let mut rgba = frame.convert("RGBA");
            let mut av =
                todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
            todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (argument shape not proven)");
        } else {
            let mut av = frame.convert("RGB");
        }
        if grayscale {
            let mut av = (todo!(
                "UNIMPLEMENTED: PIL ImageOps.grayscale is unsupported (image type not proven)"
            ))
            .convert("RGB");
        }
        if full {
            let mut av = todo!("UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)");
            let mut base =
                todo!("UNIMPLEMENTED: PIL Image.blend is unsupported (image type not proven)");
        } else {
            let mut av = todo!("UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)");
            let mut base =
                todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
            todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
        }
        base.paste(layer, (0, 0), layer);
        out.push(base);
    }
    out
}

// UNIMPLEMENTED: return type of `_miq_open_avatar` cannot be determined uniquely from its return statements (core/general/miq/miq.py:911:0)

pub fn render_miq_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    opts: HashMap<String, Value>,
) -> Vec<u8> {
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut frame = src.convert("RGBA");
    let mut img = __xlate_index(
        &(todo!("UNIMPLEMENTED: keyword arguments are not supported")),
        0 as i64,
    );
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf, "PNG");
    buf.getvalue()
}

// UNIMPLEMENTED: function `_miq_save_png` has unannotated parameter(s): img (core/general/miq/miq.py:931:0)

pub fn __data__MIQ_CUSTOM_EMOJI_TOKEN() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<(a?):(\\w+):(\\d+)>"))
}

// UNIMPLEMENTED: function `_miq_sticker_renderable` has unannotated parameter(s): sticker (core/general/miq/miq.py:940:0)

pub fn _miq_is_image_attachment(att: &Value) -> bool {
    let mut ct = {
        let __v = (att
            .get("content_type")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if __truthy(&(__v)) {
            __v
        } else {
            serde_json::Value::String(("").to_string())
        }
    }
    .lower();
    if ct.startswith("image/") {
        return true;
    }
    let mut fname = {
        let __v = (att
            .get("filename")
            .cloned()
            .unwrap_or(serde_json::to_value(&("")).unwrap()))
        .clone();
        if __truthy(&(__v)) {
            __v
        } else {
            serde_json::Value::String(("").to_string())
        }
    }
    .lower();
    fname.endswith((
        ".png".to_string(),
        ".jpg".to_string(),
        ".jpeg".to_string(),
        ".gif".to_string(),
        ".webp".to_string(),
        ".bmp".to_string(),
    ))
}

// UNIMPLEMENTED: function `_miq_line_message_has_media` has unannotated parameter(s): message (core/general/miq/miq.py:955:0)

pub fn __data__MIQ_STRAY_FILE() -> &'static PathBuf {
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
        .join("data")
        .join("miq.json")
    })
}

pub fn __data_MIQ_DEFAULT_PREFS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("grayscale").to_string(),
                    serde_json::to_value(&(true)).unwrap(),
                ),
                (
                    ("color_text").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (
                    ("flip").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (
                    ("bold").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (
                    ("full").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (("gif").to_string(), serde_json::to_value(&(false)).unwrap()),
                (("font").to_string(), serde_json::to_value(&(())).unwrap()),
                (
                    ("theme").to_string(),
                    serde_json::to_value(&("bw")).unwrap(),
                ),
                (
                    ("format").to_string(),
                    serde_json::to_value(&("random")).unwrap(),
                ),
                (
                    ("refuse").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn __global__MIQ_DATA() -> &'static std::sync::Mutex<Option<Value>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Value>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn __global__MIQ_LOCK() -> &'static std::sync::Mutex<Option<Lock>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Lock>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _miq_lock() -> Lock {
    if __global__MIQ_LOCK().lock().unwrap().clone().is_none() {
        *__global__MIQ_LOCK().lock().unwrap() = Some(todo!("UNIMPLEMENTED: `asyncio.Lock()` requires an async runtime (tokio/async-std) and is unsupported"));
    }
    (__global__MIQ_LOCK().lock().unwrap().clone()).unwrap()
}

pub fn _miq_read_file() -> Value {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_42: Option<Value> = None;
        let mut __try_pend_43: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_41 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                let f = MIQ_FILE.to_string();
                let mut data = json.load(f);
                return Some(if (data.is_object()) {
                    data
                } else {
                    serde_json::Value::Object(vec![].into_iter().collect())
                });
                None
            }));
        match __try_res_41 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_42 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "FileNotFoundError") {
                        let __h_res_44 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Value> {
                                if (!((std::env::var(&"MIQ_DATA_PATH").ok())
                                    .as_ref()
                                    .is_some_and(|__x| !__x.is_empty()))
                                    && __data__MIQ_STRAY_FILE().is_file())
                                {
                                    {
                                        __xlate_install_exc_hook();
                                        let mut __try_ret_46: Option<Value> = None;
                                        let mut __try_pend_47: Option<
                                            Box<dyn std::any::Any + Send>,
                                        > = None;
                                        let __try_res_45 = std::panic::catch_unwind(
                                            std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                                let f = __data__MIQ_STRAY_FILE().to_string();
                                                let mut data = json.load(f);
                                                return Some(if (data.is_object()) {
                                                    data
                                                } else {
                                                    serde_json::Value::Object(
                                                        vec![].into_iter().collect(),
                                                    )
                                                });
                                                None
                                            }),
                                        );
                                        match __try_res_45 {
                                            Ok(__r) => {
                                                if __r.is_some() {
                                                    __try_ret_46 = __r;
                                                } else {
                                                }
                                            }
                                            Err(__payload) => {
                                                if let Some(__exc) =
                                                    __payload.downcast_ref::<__XlateExc>()
                                                {
                                                    let __exc = __exc.clone();
                                                    if __xlate_exc_matches(&__exc, "Exception") {
                                                        let __h_res_48 = std::panic::catch_unwind(
                                                            std::panic::AssertUnwindSafe(
                                                                || -> Option<Value> {
                                                                    crate::core::general::common::__data_logger().debug(&format!("{}", "MIQ: 旧保存先の読み込みに失敗しました"));
                                                                    None
                                                                },
                                                            ),
                                                        );
                                                        match __h_res_48 {
                                                            Ok(__hr) => {
                                                                __try_ret_46 = __hr;
                                                            }
                                                            Err(__hp) => {
                                                                __try_pend_47 = Some(__hp);
                                                            }
                                                        }
                                                    } else {
                                                        __try_pend_47 = Some(__payload);
                                                    }
                                                } else {
                                                    __try_pend_47 = Some(__payload);
                                                }
                                            }
                                        }
                                        if let Some(__p) = __try_pend_47 {
                                            std::panic::resume_unwind(__p);
                                        }
                                        if let Some(__v) = __try_ret_46 {
                                            return Some(__v);
                                        }
                                    }
                                }
                                return Some(serde_json::Value::Object(
                                    vec![].into_iter().collect(),
                                ));
                                None
                            },
                        ));
                        match __h_res_44 {
                            Ok(__hr) => {
                                __try_ret_42 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_43 = Some(__hp);
                            }
                        }
                    } else if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_49 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Value> {
                                crate::core::general::common::__data_logger().exception(&format!("MIQ: {} の読み込みに失敗しました。壊れたファイルを退避して続行します", MIQ_FILE));
                                {
                                    __xlate_install_exc_hook();
                                    let mut __try_ret_51: Option<Value> = None;
                                    let mut __try_pend_52: Option<Box<dyn std::any::Any + Send>> =
                                        None;
                                    let __try_res_50 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                            std::fs::rename(
                                                &MIQ_FILE,
                                                &MIQ_FILE.with_file_name(&format!(
                                                    "{}{}",
                                                    MIQ_FILE
                                                        .file_name()
                                                        .map(|__s| __s
                                                            .to_string_lossy()
                                                            .into_owned())
                                                        .unwrap_or_default(),
                                                    format!(
                                                        ".broken-{}",
                                                        ((std::time::SystemTime::now()
                                                            .duration_since(std::time::UNIX_EPOCH)
                                                            .unwrap()
                                                            .as_secs_f64())
                                                            as i64)
                                                    )
                                                )),
                                            )
                                            .unwrap();
                                            None
                                        }),
                                    );
                                    match __try_res_50 {
                                        Ok(__r) => {
                                            if __r.is_some() {
                                                __try_ret_51 = __r;
                                            } else {
                                            }
                                        }
                                        Err(__payload) => {
                                            if let Some(__exc) =
                                                __payload.downcast_ref::<__XlateExc>()
                                            {
                                                let __exc = __exc.clone();
                                                if __xlate_exc_matches(&__exc, "OSError") {
                                                    let __h_res_53 = std::panic::catch_unwind(
                                                        std::panic::AssertUnwindSafe(
                                                            || -> Option<Value> {
                                                                crate::core::general::common::__data_logger().debug(&format!("{}", "MIQ: 壊れたファイルの退避に失敗しました"));
                                                                None
                                                            },
                                                        ),
                                                    );
                                                    match __h_res_53 {
                                                        Ok(__hr) => {
                                                            __try_ret_51 = __hr;
                                                        }
                                                        Err(__hp) => {
                                                            __try_pend_52 = Some(__hp);
                                                        }
                                                    }
                                                } else {
                                                    __try_pend_52 = Some(__payload);
                                                }
                                            } else {
                                                __try_pend_52 = Some(__payload);
                                            }
                                        }
                                    }
                                    if let Some(__p) = __try_pend_52 {
                                        std::panic::resume_unwind(__p);
                                    }
                                    if let Some(__v) = __try_ret_51 {
                                        return Some(__v);
                                    }
                                }
                                return Some(serde_json::Value::Object(
                                    vec![].into_iter().collect(),
                                ));
                                None
                            },
                        ));
                        match __h_res_49 {
                            Ok(__hr) => {
                                __try_ret_42 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_43 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_43 = Some(__payload);
                    }
                } else {
                    __try_pend_43 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_43 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_42 {
            return __v;
        }
    }
    unreachable!();
}

pub fn _miq_write_file(payload: String) {
    {
        let __r = if true {
            std::fs::create_dir_all(
                &MIQ_FILE
                    .parent()
                    .unwrap_or(std::path::Path::new(""))
                    .to_path_buf(),
            )
        } else {
            std::fs::create_dir(
                &MIQ_FILE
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
    let mut tmp = MIQ_FILE.with_file_name(&format!(
        "{}{}",
        MIQ_FILE
            .file_name()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
        ".tmp"
    ));
    let mut f = std::fs::File::create(&tmp).unwrap();
    {
        use std::io::Write;
        write!(f, "{}", payload).unwrap();
    };
    f.flush();
    os.fsync(f.fileno());
    std::fs::rename(&tmp, &MIQ_FILE).unwrap();
}

pub fn _miq_root() -> Value {
    if __global__MIQ_DATA().lock().unwrap().clone().is_none() {
        let mut data = _miq_read_file();
        if !({
            let __v = &(__get(&data, "users"));
            (__v.is_object())
        }) {
            data["users"] =
                serde_json::to_value(&(serde_json::Value::Object(vec![].into_iter().collect())))
                    .unwrap();
        }
        *__global__MIQ_DATA().lock().unwrap() = Some(data);
    }
    (__global__MIQ_DATA().lock().unwrap().clone()).unwrap()
}

pub fn miq_get_prefs(user_id: i64) -> Value {
    let mut raw = (__get(
        &(_miq_root())
            .get("users")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "users")))
            .clone(),
        &format!("{}", user_id),
    ))
    .clone();
    let mut prefs =
        serde_json::to_value(&(__data_MIQ_DEFAULT_PREFS())).unwrap_or(serde_json::Value::Null);
    if (raw.is_object()) {
        for (key, default) in __data_MIQ_DEFAULT_PREFS().as_object().unwrap().iter() {
            let mut value = (__get(&raw, key)).clone();
            if (default.is_boolean()) {
                if (value.is_boolean()) {
                    prefs[key] = serde_json::to_value(&(value.as_bool().unwrap())).unwrap();
                }
            } else if key == "theme" {
                if __xlate_value_compare(
                    "in",
                    &value,
                    &serde_json::to_value(&(MIQ_THEMES)).unwrap(),
                ) {
                    prefs[key] = serde_json::to_value(&(value)).unwrap();
                }
            } else if key == "format" {
                if __xlate_value_compare("in", &value, &__data_MIQ_FORMATS()) {
                    prefs[key] = serde_json::to_value(&(value)).unwrap();
                }
            } else if key == "font" {
                if (value.is_string()) {
                    prefs[key] =
                        serde_json::to_value(&(value.as_str().unwrap().to_string())).unwrap();
                }
            }
        }
    }
    prefs
}

pub fn miq_is_refusing(user_id: Option<i64>) -> bool {
    if user_id.is_none() {
        return false;
    }
    __truthy(
        &((miq_get_prefs(user_id.unwrap()))
            .get("refuse")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "refuse")))
            .clone()),
    )
}

pub async fn miq_save_prefs(user_id: i64, prefs: &Value) -> bool {
    let mut users = (_miq_root())
        .get("users")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "users")))
        .clone();
    let mut clean = serde_json::Value::Object(
        __data_MIQ_DEFAULT_PREFS()
            .as_object()
            .unwrap()
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<(String, serde_json::Value)>>()
            .iter()
            .filter_map(|__comp_item| {
                let (key, default) = __comp_item.clone();
                Some((key, (__get_or(&prefs, &key, default)).clone()))
            })
            .collect::<serde_json::Map<_, _>>(),
    );
    if __xlate_value_compare(
        "not-in",
        &(__get(&clean, "format")).clone(),
        &__data_MIQ_FORMATS(),
    ) {
        clean["format"] = serde_json::to_value(
            &((__data_MIQ_DEFAULT_PREFS())
                .get("format")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "format")))
                .clone()),
        )
        .unwrap();
    }
    if __xlate_value_compare("==", &clean, &__data_MIQ_DEFAULT_PREFS()) {
        (users)
            .as_object_mut()
            .unwrap()
            .shift_remove(&format!("{}", user_id))
            .unwrap_or(serde_json::to_value(&(())).unwrap());
    } else {
        users[format!("{}", user_id)] = serde_json::to_value(&(clean)).unwrap();
    }
    // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/general/miq/miq.py:1085:4)
}

// UNIMPLEMENTED: function `miq_render_options` has unannotated parameter(s): bot_user (core/general/miq/miq.py:1095:0)

// UNIMPLEMENTED: function `is_miq_trigger` has unannotated parameter(s): message, bot_user (core/general/miq/miq.py:1112:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct MiqMixin {}
impl MiqMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub fn _miq_cooldown_ok(&self, user_id: i64) -> bool {
        let mut now = __xlate_monotonic();
        if now - self._miq_last.get(user_id, 0.0) < MIQ_COOLDOWN {
            return false;
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/general/miq/miq.py:1138:8)
        if ((self._miq_last).len() as i64) > 500 {
            self._miq_last = self
                ._miq_last
                .items()
                .into_iter()
                .filter_map(|__comp_item| {
                    let (k, v) = __comp_item.clone();
                    if now - v < 60 {
                        Some((k, v))
                    } else {
                        None
                    }
                })
                .collect::<std::collections::HashMap<_, _>>();
        }
        true
    }
    pub fn _miq_pillow_missing(&self) {
        if !(self._levelup_pillow_warned) {
            self._levelup_pillow_warned = true;
            crate::core::general::common::__data_logger().warning(&format!(
                "{}",
                "MIQ: Pillow が未インストールです (pip install pillow)"
            ));
        }
    }
    // UNIMPLEMENTED: function `_miq_fetch_avatar_bytes` has unannotated parameter(s): author (core/general/miq/miq.py:1150:4)
    // UNIMPLEMENTED: function `_miq_output_view` has unannotated parameter(s): target (core/general/miq/miq.py:1158:4)
    // UNIMPLEMENTED: function `_miq_regenerate_file` has unannotated parameter(s): target, size_limit (core/general/miq/miq.py:1173:4)
    // UNIMPLEMENTED: function `_miq_create_done` has unannotated parameter(s): interaction (core/general/miq/miq.py:1217:4)
    // UNIMPLEMENTED: function `miq_context` has unannotated parameter(s): interaction, message (core/general/miq/miq.py:1246:4)
    // UNIMPLEMENTED: function `_miq_from_reply` has unannotated parameter(s): message (core/general/miq/miq.py:1297:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (mut MIQ_W, mut MIQ_H) = (1200, 630);
        let (mut MIQ_NEW_W, mut MIQ_NEW_H) = (1200, 675);
        let mut _MIQ_REPO_ROOT = _miq_repo_root();
        let mut _MIQ_FONT_DEFS = (
            (
                "mplus".to_string(),
                ("M PLUS Rounded 1c").to_string(),
                (
                    {
                        let __v = (std::env::var(&"MIQ_FONT_MPLUS").ok()).clone();
                        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                            __v.unwrap()
                        } else {
                            "".to_string()
                        }
                    },
                    _miq_af("MPLUSRounded1c-Medium.ttf".to_string()),
                    _miq_af("MPLUSRounded1c-Regular.ttf".to_string()),
                    _miq_af("MPLUSRounded1c-Bold.ttf".to_string()),
                    _miq_af("mplus.ttf".to_string()),
                    "/usr/share/fonts/truetype/mplus/MPLUSRounded1c-Medium.ttf".to_string(),
                    "/usr/share/fonts/truetype/mplus/MPLUSRounded1c-Regular.ttf".to_string(),
                    "/usr/share/fonts/truetype/google-fonts/MPLUSRounded1c-Medium.ttf".to_string(),
                    "C:/Windows/Fonts/MPLUSRounded1c-Medium.ttf".to_string(),
                    __xlate_expandvars(
                        &"%LOCALAPPDATA%/Microsoft/Windows/Fonts/MPLUSRounded1c-Medium.ttf",
                    ),
                    __xlate_expanduser(&"~/.local/share/fonts/MPLUSRounded1c-Medium.ttf"),
                ),
            ),
            (
                "notosans".to_string(),
                ("Noto Sans JP").to_string(),
                (
                    {
                        let __v = (std::env::var(&"MIQ_FONT_NOTOSANS").ok()).clone();
                        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                            __v.unwrap()
                        } else {
                            "".to_string()
                        }
                    },
                    _miq_af("NotoSansJP-Regular.ttf".to_string()),
                    _miq_af("NotoSansJP-Medium.ttf".to_string()),
                    _miq_af("NotoSansJP[wght].ttf".to_string()),
                    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/truetype/noto/NotoSansCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/noto-cjk/NotoSansCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/google-noto-cjk/NotoSansCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/opentype/noto/NotoSansCJKjp-Regular.otf".to_string(),
                ),
            ),
            (
                "notoserif".to_string(),
                ("Noto Serif JP").to_string(),
                (
                    {
                        let __v = (std::env::var(&"MIQ_FONT_NOTOSERIF").ok()).clone();
                        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                            __v.unwrap()
                        } else {
                            "".to_string()
                        }
                    },
                    _miq_af("NotoSerifJP-Regular.ttf".to_string()),
                    _miq_af("NotoSerifJP-Medium.ttf".to_string()),
                    _miq_af("NotoSerifJP[wght].ttf".to_string()),
                    "/usr/share/fonts/opentype/noto/NotoSerifCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/opentype/noto/NotoSerifCJK-Bold.ttc".to_string(),
                    "/usr/share/fonts/truetype/noto/NotoSerifCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/noto-cjk/NotoSerifCJK-Regular.ttc".to_string(),
                    "/usr/share/fonts/opentype/noto/NotoSerifCJKjp-Regular.otf".to_string(),
                ),
            ),
            (
                "yugothic".to_string(),
                "游ゴシック".to_string(),
                (
                    "C:/Windows/Fonts/YuGothM.ttc".to_string(),
                    "C:/Windows/Fonts/YuGothR.ttc".to_string(),
                    "/System/Library/Fonts/Supplemental/YuGothic.ttc".to_string(),
                ),
            ),
            (
                "meiryo".to_string(),
                "メイリオ".to_string(),
                ("C:/Windows/Fonts/meiryo.ttc".to_string(),),
            ),
            (
                "hiragino".to_string(),
                "ヒラギノ角ゴ".to_string(),
                (
                    ("/System/Library/Fonts/ヒラギノ角ゴシック W3.ttc").to_string(),
                    ("/System/Library/Fonts/ヒラギノ角ゴシック W6.ttc").to_string(),
                ),
            ),
            (
                "hachi".to_string(),
                ("Hachi Maru Pop (リポジトリ同梱)").to_string(),
                (
                    {
                        let __v = (std::env::var(&"MIQ_FONT_HACHI").ok()).clone();
                        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                            __v.unwrap()
                        } else {
                            "".to_string()
                        }
                    },
                    __data__MIQ_REPO_FONT(),
                ),
            ),
        );
        let mut MIQ_FILE = std::path::PathBuf::from({
            let __v = (std::env::var(&"MIQ_DATA_PATH").ok()).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                _MIQ_REPO_ROOT.join("data").join("miq.json")
            }
        });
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
