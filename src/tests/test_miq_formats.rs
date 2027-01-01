//! MIQ の新フォーマット (漫画風/音楽再生風/LINE風/ニュース速報風/X投稿風/RPG風/
//! 設計図風/レトロゲーム風/トレカ風/ネオン風/ダーク風/ポップ風/パステル風/
//! チケット風/ノート風/ペアハート風/ゴールド縦書き風/和風縦書き風/小説風/
//! グラスカード風) のテスト。
//!
//! Discord に接続せず、生成したテスト用アバターで各レンダラが 1200x675 の
//! PNG を返すこと、prefs の format の扱い (既定はランダム)、ランダム解決で
//! LINE/ペアが選ばれないこと、LINE の返信チェーン収集 (最大4件・時系列順・循環防止)、
//! LINE のメディア合成 (写真/スタンプ/カスタム絵文字) を確認する。

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;


fn __xlate_value_type_name(__v: &serde_json::Value) -> &'static str {
    match __v {
        serde_json::Value::Null => "NoneType",
        serde_json::Value::Bool(_) => "bool",
        serde_json::Value::Number(__n) => {
            if __n.is_f64() { "float" } else { "int" }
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
                    __xlate_raise(
                        "ZeroDivisionError",
                        "division by zero".to_string(),
                    );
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
                    __xlate_raise(
                        "ZeroDivisionError",
                        "integer modulo by zero".to_string(),
                    );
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
                    __xlate_raise(
                        "ValueError",
                        "negative shift count".to_string(),
                    );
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
                return __xlate_value_from_int(if __op == "<<" {
                    __x << __y
                } else {
                    __x >> __y
                });
            }
            "&" => return __xlate_value_from_int(__x & __y),
            "|" => return __xlate_value_from_int(__x | __y),
            "^" => return __xlate_value_from_int(__x ^ __y),
            _ => {}
        }
    }
    if let (Some(__x), Some(__y)) = (
        __xlate_value_as_float(__a),
        __xlate_value_as_float(__b),
    ) {
        match __op {
            "+" => return __xlate_value_from_float(__x + __y),
            "-" => return __xlate_value_from_float(__x - __y),
            "*" => return __xlate_value_from_float(__x * __y),
            "/" => {
                if __y == 0.0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "float division by zero".to_string(),
                    );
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
                    __xlate_raise(
                        "ZeroDivisionError",
                        "float modulo".to_string(),
                    );
                }
                let __r = __x % __y;
                return __xlate_value_from_float(
                    if __r != 0.0 && ((__r < 0.0) != (__y < 0.0)) {
                        __r + __y
                    } else {
                        __r
                    },
                );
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
                        "negative number cannot be raised to a fractional power"
                            .to_string(),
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
    if let (Some(__x), Some(__y)) = (
        __xlate_value_as_float(__a),
        __xlate_value_as_float(__b),
    ) {
        if let (Some(__i), Some(__j)) = (
            __xlate_value_as_int(__a),
            __xlate_value_as_int(__b),
        ) {
            return __i == __j;
        }
        return __x == __y;
    }
    match (__a, __b) {
        (V::Null, V::Null) => true,
        (V::String(__x), V::String(__y)) => __x == __y,
        (V::Array(__x), V::Array(__y)) => {
            __x.len() == __y.len()
                && __x.iter().zip(__y.iter()).all(|(__u, __v)| __xlate_value_eq(__u, __v))
        }
        (V::Object(__x), V::Object(__y)) => {
            __x.len() == __y.len()
                && __x.iter().all(|(__k, __v)| {
                    __y.get(__k).is_some_and(|__w| __xlate_value_eq(__v, __w))
                })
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
    if let (Some(__x), Some(__y)) = (
        __xlate_value_as_int(__a),
        __xlate_value_as_int(__b),
    ) {
        return Some(__x.cmp(&__y));
    }
    if let (Some(__x), Some(__y)) = (
        __xlate_value_as_float(__a),
        __xlate_value_as_float(__b),
    ) {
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
fn __xlate_value_compare(
    __op: &str,
    __a: &serde_json::Value,
    __b: &serde_json::Value,
) -> bool {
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
                V::Array(__xs) => {
                    __xs.iter().any(|__x| __xlate_value_eq(__a, __x))
                }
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
            V::Array(_) => __xlate_raise(
                "TypeError",
                "unhashable type: 'list'".to_string(),
            ),
            V::Object(_) => __xlate_raise(
                "TypeError",
                "unhashable type: 'dict'".to_string(),
            ),
            _ => {
                // JSON object keys are strings; a non-string
                // key cannot be present.
                __xlate_raise(
                    "KeyError",
                    match __key {
                        V::Null => "None".to_string(),
                        V::Bool(__b) => {
                            if *__b { "True" } else { "False" }.to_string()
                        }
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
        V::Bool(__b) => {
            __xlate_pyformat_i64(if *__b { 1 } else { 0 }, __spec)
        }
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
                __xlate_raise(
                    "ValueError",
                    "Cannot specify ',' with 's'.".to_string(),
                );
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
            __xlate_raise(
                "ValueError",
                "incomplete format".to_string(),
            );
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
        if !matches!(__ty, 's' | 'r' | 'd' | 'i' | 'u' | 'f' | 'F' | 'g' | 'G' | 'e' | 'E' | 'x' | 'X' | 'o' | 'c' | 'a') {
            __xlate_raise(
                "ValueError",
                format!(
                    "unsupported format character '{}' (0x{:x}) at index {}",
                    __ty, __ty as u32, __start + 1
                ),
            );
        }
        let __val: V = if let Some(__k) = &__key {
            match __arg {
                V::Object(__o) => match __o.get(__k) {
                    Some(__v) => __v.clone(),
                    None => __xlate_raise("KeyError", format!("'{}'", __k)),
                },
                _ => __xlate_raise(
                    "TypeError",
                    "format requires a mapping".to_string(),
                ),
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
                let __spec = format!(
                    "{}{}{}",
                    if __align_left { "<" } else { ">" },
                    __width,
                    ""
                );
                __xlate_pyformat_str(&__text, &__spec)
            }
            'c' => {
                let __ch = match &__val {
                    V::String(__s) if __s.chars().count() == 1 => {
                        __s.chars().next().unwrap()
                    }
                    _ => match __xlate_value_as_int(&__val) {
                        Some(__n) => char::from_u32(__n as u32).unwrap_or('\u{fffd}'),
                        None => __xlate_raise(
                            "TypeError",
                            "%c requires int or char".to_string(),
                        ),
                    },
                };
                let __spec = format!(
                    "{}{}",
                    if __align_left { "<" } else { ">" },
                    __width
                );
                __xlate_pyformat_str(&__ch.to_string(), &__spec)
            }
            'd' | 'i' | 'u' => {
                let Some(__n) = __xlate_value_as_int(&__val).or_else(|| {
                    __xlate_value_as_float(&__val).map(|__f| __f as i128)
                }) else {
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
            __xs
                .iter()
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

fn __str_of(v: &serde_json::Value) -> String {
    __xlate_value_str(v)
}
fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) { r + b } else { r }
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
    std::panic::panic_any(__XlateExc { kind: kind.to_string(), msg })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => Some("UnicodeError"),
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded" | "LoginFailure" | "ConnectionClosed" | "PrivilegedIntentsRequired" | "InvalidData" => Some("ClientException"),
        "ExtensionFailed" | "ExtensionNotFound" | "NoEntryPointError" | "ExtensionAlreadyLoaded" | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => Some("ClientError"),
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError" | "ConnectionAbortedError" | "ConnectionRefusedError" | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning"
        | "Error" => Some("Exception"),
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
        let target_norm = if target == "IOError" || target == "EnvironmentError" { "OSError" } else { target };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" { "OSError" } else { cur };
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
fn __xlate_join_value(__v: &serde_json::Value, __sep: &str) -> String {
    match __v {
        serde_json::Value::Array(__a) => __a.iter().map(|__x| __x.as_str().map(|__s| __s.to_string()).unwrap_or_else(|| __xlate_raise("TypeError", "sequence item: expected str instance".to_string()))).collect::<Vec<String>>().join(__sep),
        serde_json::Value::Object(__m) => __m.keys().cloned().collect::<Vec<String>>().join(__sep),
        serde_json::Value::String(__s) => __s.chars().map(|__c| __c.to_string()).collect::<Vec<String>>().join(__sep),
        _ => __xlate_raise("TypeError", "can only join an iterable".to_string()),
    }
}
fn __xlate_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() { "-inf".to_string() } else { "inf".to_string() };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() { "-0.0".to_string() } else { "0.0".to_string() };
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
fn __xlate_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone(_: *const ()) -> RawWaker { raw() }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}
    fn raw() -> RawWaker {
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}
struct __XlateMt19937 { mt: [u32; 624], index: usize }
impl __XlateMt19937 {
    fn from_seed_words(key: &[u32]) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = 19650218u32;
        for i in 1..624 {
            mt[i] = 1812433253u32.wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_add(i as u32);
        }
        let mut i: usize = 1;
        let mut j: usize = 0;
        let k = if 624 > key.len() { 624 } else { key.len() };
        for _ in 0..k {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1664525u32)))
                .wrapping_add(key[j]).wrapping_add(j as u32);
            i += 1; j += 1;
            if i >= 624 { mt[0] = mt[623]; i = 1; }
            if j >= key.len() { j = 0; }
        }
        for _ in 0..623 {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1566083941u32)))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= 624 { mt[0] = mt[623]; i = 1; }
        }
        mt[0] = 0x80000000u32;
        Self { mt, index: 624 }
    }
    fn from_u128(mut v: u128) -> Self {
        let mut key = Vec::new();
        while v > 0 { key.push((v & 0xffffffff) as u32); v >>= 32; }
        if key.is_empty() { key.push(0); }
        Self::from_seed_words(&key)
    }
    fn from_i64(seed: i64) -> Self { Self::from_u128(seed.unsigned_abs() as u128) }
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
        if k == 0 { return 0; }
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
        if n <= 1 { return 0; }
        let k = 128 - n.leading_zeros();
        loop {
            let r = self.getrandbits_u128(k);
            if r < n { return r; }
        }
    }
    fn randbelow(&mut self, n: u64) -> u64 { self.randbelow_u128(n as u128) as u64 }
}
fn __xlate_rng() -> &'static std::sync::Mutex<__XlateMt19937> {
    static RNG: std::sync::OnceLock<std::sync::Mutex<__XlateMt19937>> = std::sync::OnceLock::new();
    RNG.get_or_init(|| {
        let ns = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as i64).unwrap_or(0);
        std::sync::Mutex::new(__XlateMt19937::from_i64(ns))
    })
}
fn __xlate_rand_seed(seed: i64) { *__xlate_rng().lock().unwrap() = __XlateMt19937::from_i64(seed); }
fn __xlate_rand_seed_u128(seed: u128) { *__xlate_rng().lock().unwrap() = __XlateMt19937::from_u128(seed); }
fn __xlate_rand_random() -> f64 { __xlate_rng().lock().unwrap().genrand_res53() }
fn __xlate_rand_uniform(a: f64, b: f64) -> f64 { a + (b - a) * __xlate_rand_random() }
fn __xlate_rand_randint(a: i64, b: i64) -> i64 {
    if a > b { __xlate_raise("ValueError", "empty range for randrange()".to_string()); }
    let span: u128 = (b as i128 - a as i128 + 1) as u128;
    let r = __xlate_rng().lock().unwrap().randbelow_u128(span);
    (a as i128 + r as i128) as i64
}
fn __xlate_rand_randrange(start: i64, stop: i64, step: i64) -> i64 {
    if step == 0 { __xlate_raise("ValueError", "zero step for randrange()".to_string()); }
    let width = stop as i128 - start as i128;
    let n = if step > 0 && width > 0 { (width + step as i128 - 1) / step as i128 }
            else if step < 0 && width < 0 { (width + step as i128 + 1) / step as i128 }
            else { __xlate_raise("ValueError", "empty range for randrange()".to_string()); };
    let r = __xlate_rng().lock().unwrap().randbelow_u128(n as u128);
    (start as i128 + (step as i128) * (r as i128)) as i64
}
fn __xlate_rand_choice<T: Clone>(xs: &[T]) -> T {
    if xs.is_empty() { __xlate_raise("IndexError", "Cannot choose from an empty sequence".to_string()); }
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
            mt: std::rc::Rc::new(std::cell::RefCell::new(
                __XlateMt19937::from_i64(__seed),
            )),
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
        *self.mt.borrow_mut() = std::mem::replace(
            &mut *__fresh.mt.borrow_mut(),
            __XlateMt19937::from_i64(0),
        );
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
            __xlate_raise(
                "ValueError",
                "empty range for randrange()".to_string(),
            );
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
            __xlate_raise(
                "ValueError",
                "empty range for randrange()".to_string(),
            )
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
    fn sample_counts<T: Clone>(
        &self,
        __pop: &[T],
        __k: i64,
        __counts: &[i64],
    ) -> Vec<T> {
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
            __xlate_raise(
                "ValueError",
                "Total of weights must be finite".to_string(),
            );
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
            __xlate_raise(
                "ValueError",
                "empty range for randrange()".to_string(),
            );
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
            __xlate_raise(
                "ValueError",
                "empty range for randrange()".to_string(),
            )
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
fn __xlate_rand_sample_counts<T: Clone>(
    __pop: &[T],
    __k: i64,
    __counts: &[i64],
) -> Vec<T> {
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
        write!(f, "<PIL.Image.Image mode={} size={}x{} px={:?}>", im.mode, im.w, im.h, im.px)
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
                return Some((((v >> 16) & 255) as u8, ((v >> 8) & 255) as u8, (v & 255) as u8));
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
                    None => __xlate_raise("ValueError", format!("unknown color specifier: {:?}", name)),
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
                    "L" => vec![if *v > 255 { 255 } else if *v < 0 { 0 } else { *v as u8 }],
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
                    __xlate_raise("TypeError", "color must be int or tuple of matching length".to_string());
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
        __XlateImage(std::rc::Rc::new(std::cell::RefCell::new(__XlateImageInner {
            mode: mode.to_string(),
            w,
            h,
            px,
            format: None,
        })))
    }
    fn from_inner(mode: &str, w: i64, h: i64, px: Vec<u8>) -> Self {
        __XlateImage(std::rc::Rc::new(std::cell::RefCell::new(__XlateImageInner {
            mode: mode.to_string(),
            w,
            h,
            px,
            format: None,
        })))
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
                _ => __xlate_raise("ValueError", format!("conversion from {} to {} not supported", im.mode, mode)),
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
        let src_c = if src.mode() == dst_mode { src.copy() } else { src.convert(&dst_mode) };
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
                        let mv = if *mch == 1 { mpx[mi] } else { mpx[mi + mch - 1] } as u32;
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
                    crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb88320 } else { crc >> 1 };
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
    let band_px: Vec<Vec<u8>> = bands.iter().map(|b| b.convert("L").0.borrow().px.clone()).collect();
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
    let px: Vec<u8> = ai.px.iter().zip(bi.px.iter()).map(|(&x, &y)| x.abs_diff(y)).collect();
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
    fn rectangle(&self, x0: i64, y0: i64, x1: i64, y1: i64, fill: Option<__XlatePilColor>, outline: Option<__XlatePilColor>, width: i64) {
        if x1 < x0 {
            __xlate_raise("ValueError", "x1 must be greater than or equal to x0".to_string());
        }
        if y1 < y0 {
            __xlate_raise("ValueError", "y1 must be greater than or equal to y0".to_string());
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


#[allow(dead_code)]
#[derive(Clone)]
struct __XlateObject(std::sync::Arc<()>);
impl __XlateObject {
    fn new() -> Self {
        Self(std::sync::Arc::new(()))
    }
}
impl PartialEq for __XlateObject {
    fn eq(&self, __other: &Self) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &__other.0)
    }
}
impl PartialEq<__XlateObject> for &__XlateObject {
    fn eq(&self, __other: &__XlateObject) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &__other.0)
    }
}
impl PartialEq<&__XlateObject> for __XlateObject {
    fn eq(&self, __other: &&__XlateObject) -> bool {
        std::sync::Arc::ptr_eq(&self.0, &__other.0)
    }
}
impl Eq for __XlateObject {}
impl std::hash::Hash for __XlateObject {
    fn hash<H: std::hash::Hasher>(&self, __state: &mut H) {
        (std::sync::Arc::as_ptr(&self.0) as usize).hash(__state);
    }
}
impl std::fmt::Debug for __XlateObject {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<object object at {:#x}>",
            std::sync::Arc::as_ptr(&self.0) as usize
        )
    }
}
impl serde::Serialize for __XlateObject {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> Result<S::Ok, S::Error> {
        // A bare object() has no JSON representation; absorbed
        // into a Value slot it becomes an empty object (identity
        // is lost, as with any object -> JSON absorption).
        use serde::ser::SerializeMap;
        serializer.serialize_map(Some(0))?.end()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct __XlateColor { pub value: i64 }
impl __XlateColor {
    fn new(value: i64) -> Self { Self { value } }
    fn from_rgb(r: i64, g: i64, b: i64) -> Self { Self { value: (r << 16) + (g << 8) + b } }
    fn teal() -> Self { Self::new(0x1abc9c) }
    fn dark_teal() -> Self { Self::new(0x11806a) }
    fn green() -> Self { Self::new(0x2ecc71) }
    fn dark_green() -> Self { Self::new(0x1f8b4c) }
    fn blue() -> Self { Self::new(0x3498db) }
    fn dark_blue() -> Self { Self::new(0x206694) }
    fn purple() -> Self { Self::new(0x9b59b6) }
    fn dark_purple() -> Self { Self::new(0x71368a) }
    fn magenta() -> Self { Self::new(0xe91e63) }
    fn dark_magenta() -> Self { Self::new(0xad1457) }
    fn gold() -> Self { Self::new(0xf1c40f) }
    fn dark_gold() -> Self { Self::new(0xc27c0e) }
    fn orange() -> Self { Self::new(0xe67e22) }
    fn dark_orange() -> Self { Self::new(0xa84300) }
    fn red() -> Self { Self::new(0xe74c3c) }
    fn dark_red() -> Self { Self::new(0x992d22) }
    fn lighter_grey() -> Self { Self::new(0x95a5a6) }
    fn dark_grey() -> Self { Self::new(0x607d8b) }
    fn light_grey() -> Self { Self::new(0x979c9f) }
    fn darker_grey() -> Self { Self::new(0x546e7a) }
    fn og_blurple() -> Self { Self::new(0x7289da) }
    fn blurple() -> Self { Self::new(0x5865f2) }
    fn greyple() -> Self { Self::new(0x99aab5) }
    fn dark_theme() -> Self { Self::new(0x1a1a1e) }
    fn fuchsia() -> Self { Self::new(0xeb459e) }
    fn yellow() -> Self { Self::new(0xfee75c) }
    fn brand_green() -> Self { Self::new(0x57f287) }
    fn brand_red() -> Self { Self::new(0xed4245) }
    fn pink() -> Self { Self::new(0xeb459e) }
    fn default() -> Self { Self::new(0) }
    fn random() -> Self { Self::new(0) }
}
impl std::fmt::Display for __XlateColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "#{:06x}", self.value) }
}
#[derive(Clone, Debug, PartialEq)]
pub struct __XlateEmbed {
    pub title: Option<String>,
    pub description: Option<String>,
    pub url: Option<String>,
    pub color: Option<i64>,
    pub timestamp: Option<String>,
    pub footer: Option<serde_json::Value>,
    pub image: Option<serde_json::Value>,
    pub thumbnail: Option<serde_json::Value>,
    pub author: Option<serde_json::Value>,
    pub fields: Vec<serde_json::Value>,
}
impl __XlateEmbed {
    fn new(title: Option<String>, description: Option<String>, url: Option<String>, color: Option<i64>, timestamp: Option<String>) -> Self {
        Self { title, description, url, color, timestamp, footer: None, image: None, thumbnail: None, author: None, fields: Vec::new() }
    }
    fn add_field(&mut self, name: String, value: String, inline: bool) -> Self {
        self.fields.push(serde_json::json!({ "inline": inline, "name": name, "value": value }));
        self.clone()
    }
    fn insert_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 { (self.fields.len() as i64 + index).max(0) as usize } else { (index as usize).min(self.fields.len()) };
        self.fields.insert(i, serde_json::json!({ "inline": inline, "name": name, "value": value }));
        self.clone()
    }
    fn set_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 { (self.fields.len() as i64 + index) as usize } else { index as usize };
        self.fields[i] = serde_json::json!({ "inline": inline, "name": name, "value": value });
        self.clone()
    }
    fn remove_field(&mut self, index: i64) -> Self {
        let i = if index < 0 { (self.fields.len() as i64 + index) as usize } else { index as usize };
        if i < self.fields.len() { self.fields.remove(i); }
        self.clone()
    }
    fn clear_fields(&mut self) -> Self { self.fields.clear(); self.clone() }
    fn set_footer(&mut self, text: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        if let Some(t) = text { m.insert("text".to_string(), serde_json::Value::String(t)); }
        if let Some(u) = icon_url { m.insert("icon_url".to_string(), serde_json::Value::String(u)); }
        self.footer = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn set_image(&mut self, url: String) -> Self { self.image = Some(serde_json::json!({ "url": url })); self.clone() }
    fn set_thumbnail(&mut self, url: String) -> Self { self.thumbnail = Some(serde_json::json!({ "url": url })); self.clone() }
    fn set_author(&mut self, name: String, url: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        m.insert("name".to_string(), serde_json::Value::String(name));
        if let Some(u) = url { m.insert("url".to_string(), serde_json::Value::String(u)); }
        if let Some(u) = icon_url { m.insert("icon_url".to_string(), serde_json::Value::String(u)); }
        self.author = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        if let Some(v) = &self.footer { m.insert("footer".to_string(), v.clone()); }
        if let Some(v) = &self.image { m.insert("image".to_string(), v.clone()); }
        if let Some(v) = &self.thumbnail { m.insert("thumbnail".to_string(), v.clone()); }
        if let Some(v) = &self.author { m.insert("author".to_string(), v.clone()); }
        if !self.fields.is_empty() { m.insert("fields".to_string(), serde_json::Value::Array(self.fields.clone())); }
        m.insert("flags".to_string(), serde_json::json!(0));
        if let Some(c) = self.color { m.insert("color".to_string(), serde_json::json!(c)); }
        if let Some(t) = &self.timestamp { m.insert("timestamp".to_string(), serde_json::Value::String(t.clone())); }
        m.insert("type".to_string(), serde_json::Value::String("rich".to_string()));
        if let Some(d) = &self.description { if !d.is_empty() { m.insert("description".to_string(), serde_json::Value::String(d.clone())); } }
        if let Some(u) = &self.url { if !u.is_empty() { m.insert("url".to_string(), serde_json::Value::String(u.clone())); } }
        if let Some(t) = &self.title { if !t.is_empty() { m.insert("title".to_string(), serde_json::Value::String(t.clone())); } }
        serde_json::Value::Object(m)
    }
}
#[derive(Clone, Debug, PartialEq)]
pub struct __XlateSelectOption {
    pub label: String,
    pub value: String,
    pub description: Option<String>,
    pub emoji: Option<serde_json::Value>,
    pub default: bool,
}
impl __XlateSelectOption {
    fn new(label: String, value: String, description: Option<String>, emoji: Option<serde_json::Value>, default: bool) -> Self {
        Self { label, value, description, emoji, default }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        m.insert("label".to_string(), serde_json::Value::String(self.label.clone()));
        m.insert("value".to_string(), serde_json::Value::String(self.value.clone()));
        m.insert("default".to_string(), serde_json::json!(self.default));
        if let Some(d) = &self.description { m.insert("description".to_string(), serde_json::Value::String(d.clone())); }
        if let Some(e) = &self.emoji { m.insert("emoji".to_string(), e.clone()); }
        serde_json::Value::Object(m)
    }
}
#[derive(Clone, Debug)]
struct __XlateLogger { name: String }
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> = std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> = std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures().lock().unwrap().push(__XlateLogCapture { target: __target, level: __level, records: Vec::new() });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures().lock().unwrap().pop().map(|__c| __c.records).unwrap_or_default()
}
fn __xlate_log_level_name(__lvl: i64) -> String {
    match __lvl {
        10 => "DEBUG".to_string(),
        20 => "INFO".to_string(),
        30 => "WARNING".to_string(),
        40 => "ERROR".to_string(),
        50 => "CRITICAL".to_string(),
        _ => format!("Level {}", __lvl),
    }
}
impl __XlateLogger {
    fn new(name: impl AsRef<str>) -> Self { Self { name: name.as_ref().to_string() } }
    fn set_level(&self, level: i64) { __xlate_logger_levels().lock().unwrap().insert(self.name.clone(), level); }
    fn eff_level(&self) -> i64 { *__xlate_logger_levels().lock().unwrap().get(&self.name).unwrap_or(&30) }
    fn emit(&self, lvl: i64, msg: impl AsRef<str>) {
        // assertLogs capture: a matching capture replaces the
        // handler chain (propagate=False in CPython), so matching
        // records are recorded and not printed.
        let mut __captured = false;
        {
            let mut __caps = __xlate_log_captures().lock().unwrap();
            for __cap in __caps.iter_mut() {
                let __matches = match &__cap.target {
                    None => true,
                    Some(__t) => &self.name == __t || self.name.starts_with(&format!("{}.", __t)),
                };
                if __matches {
                    __captured = true;
                    if lvl >= __cap.level {
                        __cap.records.push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() { eprintln!("{}", msg.as_ref()); }
    }
    fn debug(&self, msg: impl AsRef<str>) { self.emit(10, msg); }
    fn info(&self, msg: impl AsRef<str>) { self.emit(20, msg); }
    fn warning(&self, msg: impl AsRef<str>) { self.emit(30, msg); }
    fn error(&self, msg: impl AsRef<str>) { self.emit(40, msg); }
    fn critical(&self, msg: impl AsRef<str>) { self.emit(50, msg); }
    fn exception(&self, msg: impl AsRef<str>) { self.emit(40, msg); }
}

#[allow(dead_code)]
type __XlateTempFileText = __XlateTempFile;
#[allow(dead_code)]
type __XlateTempFileBin = __XlateTempFile;
#[allow(dead_code)]
fn __xlate_temp_candidate(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
) -> std::path::PathBuf {
    static __SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let __base = match __dir {
        Some(__d) => std::path::PathBuf::from(__d),
        None => std::env::temp_dir(),
    };
    let __prefix = __prefix.unwrap_or("tmp");
    let __suffix = __suffix.unwrap_or("");
    // CPython draws 8 chars from "abcdefghijklmnopqrstuvwxyz0123456789_"
    // via Random; the exact sequence is not part of the contract.
    let __n = __SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let __ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|__d| __d.as_nanos())
        .unwrap_or(0);
    let mut __x = (__ns as u64)
        ^ ((std::process::id() as u64) << 32)
        ^ __n.wrapping_mul(0x9e3779b97f4a7c15);
    const __CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789_";
    let mut __rand = String::with_capacity(8);
    for _ in 0..8 {
        // xorshift64*
        __x ^= __x >> 12;
        __x ^= __x << 25;
        __x ^= __x >> 27;
        let __v = __x.wrapping_mul(0x2545f4914f6cdd1d);
        __rand.push(__CHARS[((__v >> 59) as usize) % __CHARS.len()] as char);
    }
    __base.join(format!("{}{}{}", __prefix, __rand, __suffix))
}
#[allow(dead_code)]
fn __xlate_os_error(__e: &std::io::Error, __path: &std::path::Path) -> ! {
    let __kind = match __e.kind() {
        std::io::ErrorKind::NotFound => "FileNotFoundError",
        std::io::ErrorKind::PermissionDenied => "PermissionError",
        std::io::ErrorKind::AlreadyExists => "FileExistsError",
        _ => "OSError",
    };
    let __errno = __e.raw_os_error().unwrap_or(0);
    __xlate_raise(
        __kind,
        format!(
            "[Errno {}] {}: '{}'",
            __errno,
            __e.to_string().split(" (os error").next().unwrap_or(""),
            __path.display()
        ),
    )
}
#[allow(dead_code)]
fn __xlate_mkdtemp_args(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
) -> String {
    for _ in 0..128 {
        let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
        match std::fs::create_dir(&__p) {
            Ok(()) => return __p.to_string_lossy().into_owned(),
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    __xlate_raise(
        "FileExistsError",
        "No usable temporary directory name found".to_string(),
    )
}
#[allow(dead_code)]
fn __xlate_mkdtemp() -> String {
    __xlate_mkdtemp_args(None, None, None)
}
#[allow(dead_code)]
fn __xlate_mkstemp(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
    __text: bool,
) -> (i64, String) {
    let _ = __text;
    for _ in 0..128 {
        let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
        let mut __opts = std::fs::OpenOptions::new();
        __opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            __opts.mode(0o600);
        }
        match __opts.open(&__p) {
            Ok(__f) => {
                #[cfg(unix)]
                {
                    use std::os::unix::io::IntoRawFd;
                    return (__f.into_raw_fd() as i64, __p.to_string_lossy().into_owned());
                }
                #[cfg(not(unix))]
                {
                    let _ = __f;
                    return (0, __p.to_string_lossy().into_owned());
                }
            }
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    __xlate_raise(
        "FileExistsError",
        "No usable temporary file name found".to_string(),
    )
}
#[allow(dead_code)]
struct __XlateTempDirInner {
    name: String,
    ignore_cleanup_errors: bool,
    delete: bool,
    cleaned: bool,
}
impl __XlateTempDirInner {
    fn cleanup(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        match std::fs::remove_dir_all(&self.name) {
            Ok(()) => {}
            Err(__e) if __e.kind() == std::io::ErrorKind::NotFound => {}
            Err(__e) => {
                if !self.ignore_cleanup_errors {
                    let __p = std::path::PathBuf::from(&self.name);
                    __xlate_os_error(&__e, &__p);
                }
            }
        }
    }
}
impl Drop for __XlateTempDirInner {
    fn drop(&mut self) {
        if self.delete {
            // Finalizer: CPython warns on failure; never raise here.
            let __ignore = self.ignore_cleanup_errors;
            self.ignore_cleanup_errors = true;
            let _ = __ignore;
            self.cleanup();
        }
    }
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateTempDir {
    inner: std::rc::Rc<std::cell::RefCell<__XlateTempDirInner>>,
}
impl std::fmt::Debug for __XlateTempDir {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<TemporaryDirectory '{}'>", self.inner.borrow().name)
    }
}
impl __XlateTempDir {
    fn new(
        __suffix: Option<&str>,
        __prefix: Option<&str>,
        __dir: Option<&str>,
        __ignore_cleanup_errors: bool,
        __delete: bool,
    ) -> Self {
        let __name = __xlate_mkdtemp_args(__suffix, __prefix, __dir);
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempDirInner {
                name: __name,
                ignore_cleanup_errors: __ignore_cleanup_errors,
                delete: __delete,
                cleaned: false,
            })),
        }
    }
    fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }
    fn cleanup(&self) {
        self.inner.borrow_mut().cleanup();
    }
    fn enter(&self) -> String {
        self.name()
    }
    fn exit(&self) {
        if self.inner.borrow().delete {
            self.cleanup();
        }
    }
}
#[allow(dead_code)]
struct __XlateTempFileInner {
    name: String,
    file: Option<std::fs::File>,
    delete: bool,
    delete_on_close: bool,
    closed: bool,
    text: bool,
}
impl __XlateTempFileInner {
    fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.file = None;
        if self.delete && self.delete_on_close && !self.name.is_empty() {
            let _ = std::fs::remove_file(&self.name);
        }
    }
    fn check_open(&self) {
        if self.closed {
            __xlate_raise(
                "ValueError",
                "I/O operation on closed file.".to_string(),
            );
        }
    }
}
impl Drop for __XlateTempFileInner {
    fn drop(&mut self) {
        let __was_closed = self.closed;
        self.file = None;
        if self.delete && !self.name.is_empty() {
            // delete=True unlinks at finalization even when
            // delete_on_close=False kept it past close().
            let _ = __was_closed;
            let _ = std::fs::remove_file(&self.name);
        }
    }
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateTempFile {
    inner: std::rc::Rc<std::cell::RefCell<__XlateTempFileInner>>,
}
impl std::fmt::Debug for __XlateTempFile {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __b = self.inner.borrow();
        if __b.name.is_empty() {
            write!(__f, "<_io.BufferedRandom>")
        } else {
            write!(__f, "<_io.TextIOWrapper name='{}'>", __b.name)
        }
    }
}
impl __XlateTempFile {
    fn named(
        __mode: &str,
        __suffix: Option<&str>,
        __prefix: Option<&str>,
        __dir: Option<&str>,
        __delete: bool,
        __delete_on_close: bool,
    ) -> Self {
        let __text = !__mode.contains('b');
        for _ in 0..128 {
            let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
            let mut __opts = std::fs::OpenOptions::new();
            __opts.read(true).write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                __opts.mode(0o600);
            }
            match __opts.open(&__p) {
                Ok(__f) => {
                    return Self {
                        inner: std::rc::Rc::new(std::cell::RefCell::new(
                            __XlateTempFileInner {
                                name: __p.to_string_lossy().into_owned(),
                                file: Some(__f),
                                delete: __delete,
                                delete_on_close: __delete_on_close,
                                closed: false,
                                text: __text,
                            },
                        )),
                    };
                }
                Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(__e) => __xlate_os_error(&__e, &__p),
            }
        }
        __xlate_raise(
            "FileExistsError",
            "No usable temporary file name found".to_string(),
        )
    }
    fn anonymous(__mode: &str) -> Self {
        // TemporaryFile: unlinked immediately on POSIX.
        let __text = !__mode.contains('b');
        let __p = __xlate_temp_candidate(None, None, None);
        let mut __opts = std::fs::OpenOptions::new();
        __opts.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            __opts.mode(0o600);
        }
        match __opts.open(&__p) {
            Ok(__f) => {
                let _ = std::fs::remove_file(&__p);
                Self {
                    inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempFileInner {
                        name: String::new(),
                        file: Some(__f),
                        delete: false,
                        delete_on_close: true,
                        closed: false,
                        text: __text,
                    })),
                }
            }
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }
    fn closed(&self) -> bool {
        self.inner.borrow().closed
    }
    fn close(&self) {
        self.inner.borrow_mut().close();
    }
    fn write_text(&self, __s: &str) -> i64 {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        match __f.write_all(__s.as_bytes()) {
            Ok(()) => __s.chars().count() as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn write_bytes(&self, __data: &[u8]) -> i64 {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        match __f.write_all(__data) {
            Ok(()) => __data.len() as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn read_bytes(&self, __n: i64) -> Vec<u8> {
        use std::io::Read;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        let mut __buf = Vec::new();
        let __res = if __n < 0 {
            __f.read_to_end(&mut __buf)
        } else {
            __f.take(__n as u64).read_to_end(&mut __buf)
        };
        match __res {
            Ok(_) => __buf,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn read_text(&self, __n: i64) -> String {
        // Character-count read for text mode; partial for
        // newline translation (universal newlines not modelled).
        let __bytes = if __n < 0 {
            self.read_bytes(-1)
        } else {
            let __pos = self.tell();
            let __all = self.read_bytes(-1);
            let __s = String::from_utf8_lossy(&__all).into_owned();
            let __taken: String = __s.chars().take(__n as usize).collect();
            let __adv = __taken.len() as i64;
            self.seek(__pos + __adv, 0);
            return __taken;
        };
        String::from_utf8_lossy(&__bytes).into_owned()
    }
    fn seek(&self, __pos: i64, __whence: i64) -> i64 {
        use std::io::{Seek, SeekFrom};
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        let __from = match __whence {
            0 => SeekFrom::Start(if __pos < 0 {
                __xlate_raise("ValueError", "negative seek position".to_string())
            } else {
                __pos as u64
            }),
            1 => SeekFrom::Current(__pos),
            2 => SeekFrom::End(__pos),
            _ => __xlate_raise("ValueError", "invalid whence".to_string()),
        };
        match __f.seek(__from) {
            Ok(__p) => __p as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn tell(&self) -> i64 {
        use std::io::{Seek, SeekFrom};
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        match __b.file.as_mut().unwrap().seek(SeekFrom::Current(0)) {
            Ok(__p) => __p as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn flush(&self) {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let _ = __b.file.as_mut().unwrap().flush();
    }
    fn fileno(&self) -> i64 {
        let __b = self.inner.borrow();
        __b.check_open();
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            __b.file.as_ref().unwrap().as_raw_fd() as i64
        }
        #[cfg(not(unix))]
        {
            0
        }
    }
    fn truncate(&self, __size: Option<i64>) -> i64 {
        let __target = match __size {
            Some(__s) => {
                if __s < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                __s
            }
            None => self.tell(),
        };
        let __b = self.inner.borrow();
        __b.check_open();
        match __b.file.as_ref().unwrap().set_len(__target as u64) {
            Ok(()) => __target,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
}

#[derive(Clone, Debug, Default)]
struct __XlateStringIO { buf: Vec<char>, pos: usize }
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self { Self { buf: init.as_ref().chars().collect(), pos: 0 } }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let chars: Vec<char> = s.as_ref().chars().collect();
        if chars.is_empty() { return 0; }
        if self.pos > self.buf.len() { self.buf.resize(self.pos, '\0'); }
        for ch in &chars {
            if self.pos < self.buf.len() { self.buf[self.pos] = *ch; } else { self.buf.push(*ch); }
            self.pos += 1;
        }
        chars.len() as i64
    }
    fn getvalue(&self) -> String { self.buf.iter().collect() }
    fn read(&mut self) -> String {
        if self.pos >= self.buf.len() { return String::new(); }
        let out: String = self.buf[self.pos..].iter().collect();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> String {
        if n < 0 { return self.read(); }
        if n == 0 || self.pos >= self.buf.len() { return String::new(); }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out: String = self.buf[self.pos..end].iter().collect();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 { __xlate_raise("ValueError", "negative seek position".to_string()); }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 { self.pos as i64 }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => { if sz < 0 { __xlate_raise("ValueError", "negative size value".to_string()); } sz as usize }
            None => self.pos,
        };
        if target < self.buf.len() { self.buf.truncate(target); }
        target as i64
    }
}
#[derive(Clone, Debug, Default)]
struct __XlateBytesIO { buf: Vec<u8>, pos: usize }
impl __XlateBytesIO {
    fn new(init: Vec<u8>) -> Self { Self { buf: init, pos: 0 } }
    fn write(&mut self, b: &[u8]) -> i64 {
        if b.is_empty() { return 0; }
        if self.pos > self.buf.len() { self.buf.resize(self.pos, 0u8); }
        for &byte in b {
            if self.pos < self.buf.len() { self.buf[self.pos] = byte; } else { self.buf.push(byte); }
            self.pos += 1;
        }
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> { self.buf.clone() }
    fn read(&mut self) -> Vec<u8> {
        if self.pos >= self.buf.len() { return Vec::new(); }
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> Vec<u8> {
        if n < 0 { return self.read(); }
        if n == 0 || self.pos >= self.buf.len() { return Vec::new(); }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out = self.buf[self.pos..end].to_vec();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 { __xlate_raise("ValueError", "negative seek position".to_string()); }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 { self.pos as i64 }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => { if sz < 0 { __xlate_raise("ValueError", "negative size value".to_string()); } sz as usize }
            None => self.pos,
        };
        if target < self.buf.len() { self.buf.truncate(target); }
        target as i64
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct __XlateTimedelta { pub total_us: i128 }
impl __XlateTimedelta {
    pub fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self { total_us: (days as i128) * 86_400_000_000 + (seconds as i128) * 1_000_000 + (microseconds as i128) }
    }
    pub fn from_parts(days: i64, seconds: i64, microseconds: i64, milliseconds: i64, minutes: i64, hours: i64, weeks: i64) -> Self {
        Self { total_us: (weeks as i128) * 604_800_000_000 + (days as i128) * 86_400_000_000 + (hours as i128) * 3_600_000_000 + (minutes as i128) * 60_000_000 + (seconds as i128) * 1_000_000 + (milliseconds as i128) * 1_000 + (microseconds as i128) }
    }
    pub fn from_parts_f64(days: f64, seconds: f64, microseconds: f64, milliseconds: f64, minutes: f64, hours: f64, weeks: f64) -> Self {
        let total_us = weeks * 604_800_000_000.0 + days * 86_400_000_000.0 + hours * 3_600_000_000.0 + minutes * 60_000_000.0 + seconds * 1_000_000.0 + milliseconds * 1_000.0 + microseconds;
        if !total_us.is_finite() || total_us.abs() > 86_400_000_000_000_000.0 { __xlate_raise("OverflowError", "days=999999999; seconds=0; microseconds=0".to_string()); }
        Self { total_us: total_us.round_ties_even() as i128 }
    }
    pub fn total_seconds(&self) -> f64 { (self.total_us as f64) / 1_000_000.0 }
    pub fn days(&self) -> i64 { self.total_us.div_euclid(86_400_000_000) as i64 }
    pub fn seconds(&self) -> i64 { (self.total_us.rem_euclid(86_400_000_000) / 1_000_000) as i64 }
    pub fn microseconds(&self) -> i64 { (self.total_us.rem_euclid(1_000_000)) as i64 }
}
impl std::ops::Add for __XlateTimedelta {
    type Output = Self;
    fn add(self, rhs: Self) -> Self { Self { total_us: self.total_us + rhs.total_us } }
}
impl std::ops::Sub for __XlateTimedelta {
    type Output = Self;
    fn sub(self, rhs: Self) -> Self { Self { total_us: self.total_us - rhs.total_us } }
}
impl std::ops::Neg for __XlateTimedelta {
    type Output = Self;
    fn neg(self) -> Self { Self { total_us: -self.total_us } }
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
            if us != 0 { write!(f, "{} {}, {}:{:02}:{:02}.{:06}", d, unit, hh, mm, ss, us) }
            else { write!(f, "{} {}, {}:{:02}:{:02}", d, unit, hh, mm, ss) }
        } else if us != 0 {
            write!(f, "{}:{:02}:{:02}.{:06}", hh, mm, ss, us)
        } else {
            write!(f, "{}:{:02}:{:02}", hh, mm, ss)
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct __XlateDate { pub year: i64, pub month: i64, pub day: i64 }
impl __XlateDate {
    pub fn new(year: i64, month: i64, day: i64) -> Self {
        if year < 1 || year > 9999 || month < 1 || month > 12 { __xlate_raise("ValueError", "date out of range".to_string()); }
        let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
        let dim = match month { 1|3|5|7|8|10|12 => 31, 4|6|9|11 => 30, 2 => if leap { 29 } else { 28 }, _ => 0 };
        if day < 1 || day > dim { __xlate_raise("ValueError", "day is out of range for month".to_string()); }
        Self { year, month, day }
    }
    pub fn isoformat(&self) -> String { format!("{:04}-{:02}-{:02}", self.year, self.month, self.day) }
    pub fn strftime(&self, fmt: &str) -> String { __XlateDatetime::new(self.year, self.month, self.day, 0, 0, 0, 0, None).strftime(fmt) }
    pub fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    pub fn from_ordinal(ord: i64) -> Self {
        if ord < 1 || ord > 3652059 { __xlate_raise("OverflowError", "date value out of range".to_string()); }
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
        Self { year: y, month: m, day: d }
    }
}
impl std::ops::Sub<__XlateDate> for __XlateDate {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDate) -> __XlateTimedelta { __XlateTimedelta::new(self.to_ordinal() - rhs.to_ordinal(), 0, 0) }
}
impl std::ops::Add<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn add(self, rhs: __XlateTimedelta) -> __XlateDate { __XlateDate::from_ordinal(self.to_ordinal() + rhs.days()) }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDate {
    type Output = __XlateDate;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDate { __XlateDate::from_ordinal(self.to_ordinal() - rhs.days()) }
}
impl std::fmt::Display for __XlateDate {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day) }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, serde::Serialize)]
pub struct __XlateTimezone { pub offset_min: i64 }
impl __XlateTimezone {
    pub fn utc() -> Self { Self { offset_min: 0 } }
    pub fn from_timedelta(td: __XlateTimedelta) -> Self {
        let mins = (td.total_us / 60_000_000) as i64;
        if mins <= -1440 || mins >= 1440 {
            __xlate_raise("ValueError", "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24)".to_string());
        }
        Self { offset_min: mins }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, serde::Serialize)]
pub struct __XlateDatetime {
    pub date: __XlateDate,
    pub hour: i64,
    pub minute: i64,
    pub second: i64,
    pub microsecond: i64,
    pub offset_min: Option<i64>,
}
impl __XlateDatetime {
    pub fn new(year: i64, month: i64, day: i64, hour: i64, minute: i64, second: i64, microsecond: i64, tz: Option<__XlateTimezone>) -> Self {
        if !(0..24).contains(&hour) || !(0..60).contains(&minute) || !(0..60).contains(&second) || !(0..1_000_000).contains(&microsecond) {
            __xlate_raise("ValueError", "datetime component out of range".to_string());
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour, minute, second, microsecond,
            offset_min: tz.map(|t| t.offset_min),
        }
    }
    pub fn isoformat(&self) -> String {
        let base = format!("{:04}-{:02}-{:02}T{:02}:{:02}:{:02}", self.date.year, self.date.month, self.date.day, self.hour, self.minute, self.second);
        let base = if self.microsecond != 0 {
            format!("{}.{:06}", base, self.microsecond)
        } else { base };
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

            "milliseconds" => format!("{:02}:{:02}:{:02}.{:03}", self.hour, self.minute, self.second, self.microsecond / 1000),

            "microseconds" => format!("{:02}:{:02}:{:02}.{:06}", self.hour, self.minute, self.second, self.microsecond),

            "auto" => {

                if self.microsecond != 0 {

                    format!("{:02}:{:02}:{:02}.{:06}", self.hour, self.minute, self.second, self.microsecond)

                } else {

                    format!("{:02}:{:02}:{:02}", self.hour, self.minute, self.second)

                }

            }

            _ => __xlate_raise("ValueError", format!("Unknown timespec value: {}", timespec)),

        };

        let base = format!("{:04}-{:02}-{:02}{}{}", self.date.year, self.date.month, self.date.day, sep, time);

        match self.offset_min {

            Some(off) => {

                let sign = if off < 0 { '-' } else { '+' };

                let a = off.abs();

                format!("{}{}{:02}:{:02}", base, sign, a / 60, a % 60)

            }

            None => base,

        }

    }

    pub fn date(&self) -> __XlateDate { self.date }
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
        Self { date, hour, minute, second, microsecond, offset_min: tz.map(|t| t.offset_min) }
    }
    pub fn now(tz: Option<__XlateTimezone>) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self::from_timestamp(ts, tz.or(Some(__XlateTimezone::utc())))
    }
    pub fn fromisoformat(s: &str) -> Self {
        let bad = || -> ! { __xlate_raise("ValueError", format!("Invalid isoformat string: '{}'", s)) };
        let t = s.trim();
        let (date_part, rest) = match t.split_once(|c| c == 'T' || c == ' ') {
            Some((d, r)) => (d, Some(r)),
            None => (t, None),
        };
        let dp: Vec<&str> = date_part.split('-').collect();
        if dp.len() != 3 { bad(); }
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
                    let om: i64 = if parts.len() > 1 { parts[1].parse().unwrap_or_else(|_| bad()) } else { 0 };
                    offset_min = Some(sign * (oh * 60 + om));
                    time_part = tp;
                }
            }
            let tp: Vec<&str> = time_part.split(':').collect();
            if tp.len() < 2 || tp.len() > 3 { bad(); }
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
                    while f.len() < 6 { f.push('0'); }
                    microsecond = f[..6].parse().unwrap_or_else(|_| bad());
                }
            }
        }
        Self {
            date: __XlateDate::new(year, month, day),
            hour, minute, second, microsecond, offset_min,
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
        Self::from_timestamp(ts, self.offset_min.map(|o| __XlateTimezone { offset_min: o }))
    }
}
impl std::ops::Sub<__XlateTimedelta> for __XlateDatetime {
    type Output = Self;
    fn sub(self, rhs: __XlateTimedelta) -> Self {
        let ts = self.timestamp() - rhs.total_seconds();
        Self::from_timestamp(ts, self.offset_min.map(|o| __XlateTimezone { offset_min: o }))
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
    fn add(self, rhs: __XlateTimedelta) -> __XlateDatetime { *self + rhs }
}
impl std::ops::Sub<__XlateTimedelta> for &__XlateDatetime {
    type Output = __XlateDatetime;
    fn sub(self, rhs: __XlateTimedelta) -> __XlateDatetime { *self - rhs }
}
impl std::ops::Sub<__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: __XlateDatetime) -> __XlateTimedelta { *self - rhs }
}
impl std::ops::Sub<&__XlateDatetime> for __XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta { self - *rhs }
}
impl std::ops::Sub<&__XlateDatetime> for &__XlateDatetime {
    type Output = __XlateTimedelta;
    fn sub(self, rhs: &__XlateDatetime) -> __XlateTimedelta { *self - *rhs }
}
impl std::fmt::Display for __XlateDatetime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.isoformat().replace('T', " "))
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
fn __xlate_repr_str(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') { '"' } else { '\'' };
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
fn __xlate_glob_match(__pat: &str, __name: &str) -> bool {
    let __p: Vec<char> = __pat.chars().collect();
    let __n: Vec<char> = __name.chars().collect();
    fn __m(__p: &[char], __n: &[char]) -> bool {
        if __p.is_empty() {
            return __n.is_empty();
        }
        match __p[0] {
            '*' => {
                for __i in 0..=__n.len() {
                    if __m(&__p[1..], &__n[__i..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__n.is_empty() && __m(&__p[1..], &__n[1..]),
            '[' => {
                if __n.is_empty() {
                    return false;
                }
                let mut __i = 1usize;
                let __neg = __i < __p.len() && (__p[__i] == '!' || __p[__i] == '^');
                if __neg {
                    __i += 1;
                }
                let mut __matched = false;
                let mut __first = true;
                while __i < __p.len() && (__p[__i] != ']' || __first) {
                    __first = false;
                    if __i + 2 < __p.len() && __p[__i + 1] == '-' && __p[__i + 2] != ']' {
                        if __p[__i] <= __n[0] && __n[0] <= __p[__i + 2] {
                            __matched = true;
                        }
                        __i += 3;
                    } else {
                        if __p[__i] == __n[0] {
                            __matched = true;
                        }
                        __i += 1;
                    }
                }
                if __i >= __p.len() {
                    return __n[0] == '[' && __m(&__p[1..], &__n[1..]);
                }
                (__matched != __neg) && __m(&__p[__i + 1..], &__n[1..])
            }
            __c => !__n.is_empty() && __n[0] == __c && __m(&__p[1..], &__n[1..]),
        }
    }
    __m(&__p, &__n)
}
fn __xlate_glob(__base: &std::path::Path, __pat: &str, __recursive: bool) -> Vec<std::path::PathBuf> {
    fn __walk(
        __dir: &std::path::Path,
        __parts: &[&str],
        __out: &mut Vec<std::path::PathBuf>,
    ) {
        if __parts.is_empty() {
            return;
        }
        let __head = __parts[0];
        if __head == "**" {
            __walk(__dir, &__parts[1..], __out);
            if let Ok(__rd) = std::fs::read_dir(__dir) {
                for __e in __rd.flatten() {
                    if __e.path().is_dir() {
                        __walk(&__e.path(), __parts, __out);
                    }
                }
            }
            return;
        }
        if let Ok(__rd) = std::fs::read_dir(__dir) {
            for __e in __rd.flatten() {
                let __name = __e.file_name().to_string_lossy().into_owned();
                if __xlate_glob_match(__head, &__name) {
                    if __parts.len() == 1 {
                        __out.push(__e.path());
                    } else if __e.path().is_dir() {
                        __walk(&__e.path(), &__parts[1..], __out);
                    }
                }
            }
        }
    }
    let mut __out = Vec::new();
    if __recursive {
        let mut __parts: Vec<&str> = vec!["**"];
        __parts.extend(__pat.split('/'));
        __walk(__base, &__parts, &mut __out);
    } else {
        let __parts: Vec<&str> = __pat.split('/').collect();
        __walk(__base, &__parts, &mut __out);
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
    let __ty = if __i < __chars.len() { Some(__chars[__i]) } else { None };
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
        let __sign_len = if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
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
            let __sign_len = if __body.starts_with('-') || __body.starts_with('+') || __body.starts_with(' ') {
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
            format!("{}%", __xlate_group_body(&format!("{:.*}", __p, __a * 100.0), &__sp))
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
                        __raw.trim_end_matches('0').trim_end_matches('.').to_string()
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
        'c' => char::from_u32(__a as u32).map(|__c| __c.to_string()).unwrap_or_default(),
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

// ===== discord.py UI runtime (2.7.1 payload semantics) =====
pub fn __xlate_discord_auto_id() -> String {
    use std::io::Read;
    let mut __b = [0u8; 16];
    let __ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut __f| __f.read_exact(&mut __b))
        .is_ok();
    if !__ok {
        let __ns = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|__d| __d.as_nanos())
            .unwrap_or(0);
        __b[..16].copy_from_slice(&__ns.to_le_bytes());
    }
    __b.iter().map(|__x| format!("{:02x}", __x)).collect()
}
pub fn __xlate_discord_check_row(__row: Option<i64>) {
    if let Some(__r) = __row {
        if !(0..5).contains(&__r) {
            __xlate_raise(
                "ValueError",
                "row cannot be negative or greater than or equal to 5".to_string(),
            );
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct __XlatePartialEmoji {
    name: String,
    id: Option<i64>,
    animated: bool,
}
#[allow(dead_code)]
impl __XlatePartialEmoji {
    pub fn new(name: String, animated: bool, id: Option<i64>) -> Self {
        Self { name, id, animated }
    }
    pub fn from_str(__s: String) -> Self {
        // PartialEmoji.from_str does not parse <:name:id> in 2.7.1;
        // the whole string becomes the name (oracle-measured).
        Self { name: __s, id: None, animated: false }
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert(
            "id".to_string(),
            match self.id {
                Some(__i) => serde_json::json!(__i),
                None => serde_json::Value::Null,
            },
        );
        __m.insert("name".to_string(), serde_json::Value::String(self.name.clone()));
        if self.animated {
            __m.insert("animated".to_string(), serde_json::json!(true));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_name(&self) -> String { self.name.clone() }
    pub fn set_name(&mut self, __v: String) { self.name = __v; }
    pub fn get_id(&self) -> Option<i64> { self.id }
    pub fn set_id(&mut self, __v: Option<i64>) { self.id = __v; }
    pub fn get_animated(&self) -> bool { self.animated }
    pub fn set_animated(&mut self, __v: bool) { self.animated = __v; }
}
impl std::fmt::Display for __XlatePartialEmoji {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.id {
            Some(__i) => {
                if self.animated {
                    write!(__f, "<a:{}:{}>", self.name, __i)
                } else {
                    write!(__f, "<:{}:{}>", self.name, __i)
                }
            }
            None => write!(__f, "{}", self.name),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct __XlateSelectDefaultValue {
    id: i64,
    kind: String,
}
#[allow(dead_code)]
impl __XlateSelectDefaultValue {
    pub fn new(id: i64, kind: String) -> Self { Self { id, kind } }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(self.id));
        __m.insert("type".to_string(), serde_json::Value::String(self.kind.clone()));
        serde_json::Value::Object(__m)
    }
    pub fn get_id(&self) -> i64 { self.id }
    pub fn set_id(&mut self, __v: i64) { self.id = __v; }
    pub fn get_type(&self) -> String { self.kind.clone() }
    pub fn set_type(&mut self, __v: String) { self.kind = __v; }
}

// ---- Button ----
#[allow(dead_code)]
pub struct __XlateButtonInner {
    style: i64,
    label: Option<String>,
    disabled: bool,
    custom_id: Option<String>,
    url: Option<String>,
    emoji: Option<__XlatePartialEmoji>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    sku_id: Option<i64>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateButton(std::rc::Rc<std::cell::RefCell<__XlateButtonInner>>);
#[allow(dead_code)]
impl __XlateButton {
    pub fn new(
        mut style: i64,
        label: Option<String>,
        disabled: bool,
        mut custom_id: Option<String>,
        url: Option<String>,
        emoji: Option<__XlatePartialEmoji>,
        row: Option<i64>,
        sku_id: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        if custom_id.is_some() && (url.is_some() || sku_id.is_some()) {
            __xlate_raise(
                "TypeError",
                "cannot mix both url or sku_id and custom_id with Button".to_string(),
            );
        }
        if url.is_some() && sku_id.is_some() {
            __xlate_raise("TypeError", "cannot mix both url and sku_id".to_string());
        }
        if url.is_none() && sku_id.is_none() && custom_id.is_none() {
            custom_id = Some(__xlate_discord_auto_id());
        }
        if url.is_some() {
            style = 5;
        }
        if sku_id.is_some() {
            style = 6;
        }
        __xlate_discord_check_row(row);
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateButtonInner {
            style, label, disabled, custom_id, url, emoji, row,
            rendered_row: None, sku_id, id,
        })))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(2));
        __m.insert("style".to_string(), serde_json::json!(__b.style));
        __m.insert("disabled".to_string(), serde_json::json!(__b.disabled));
        if let Some(__id) = __b.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__sku) = __b.sku_id {
            if __sku != 0 {
                __m.insert("sku_id".to_string(), serde_json::Value::String(__sku.to_string()));
            }
        }
        if let Some(__label) = &__b.label {
            if !__label.is_empty() {
                __m.insert("label".to_string(), serde_json::Value::String(__label.clone()));
            }
        }
        if let Some(__cid) = &__b.custom_id {
            if !__cid.is_empty() {
                __m.insert("custom_id".to_string(), serde_json::Value::String(__cid.clone()));
            }
        }
        if let Some(__url) = &__b.url {
            if !__url.is_empty() {
                __m.insert("url".to_string(), serde_json::Value::String(__url.clone()));
            }
        }
        if let Some(__emoji) = &__b.emoji {
            __m.insert("emoji".to_string(), __emoji.to_dict());
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_style(&self) -> i64 { self.0.borrow().style }
    pub fn set_style(&self, __v: i64) { self.0.borrow_mut().style = __v; }
    pub fn get_label(&self) -> Option<String> { self.0.borrow().label.clone() }
    pub fn set_label(&self, __v: Option<String>) { self.0.borrow_mut().label = __v; }
    pub fn get_disabled(&self) -> bool { self.0.borrow().disabled }
    pub fn set_disabled(&self, __v: bool) { self.0.borrow_mut().disabled = __v; }
    pub fn get_custom_id(&self) -> Option<String> { self.0.borrow().custom_id.clone() }
    pub fn set_custom_id(&self, __v: Option<String>) { self.0.borrow_mut().custom_id = __v; }
    pub fn get_url(&self) -> Option<String> { self.0.borrow().url.clone() }
    pub fn set_url(&self, __v: Option<String>) { self.0.borrow_mut().url = __v; }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> { self.0.borrow().emoji.clone() }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) { self.0.borrow_mut().emoji = __v; }
    pub fn get_row(&self) -> Option<i64> { self.0.borrow().row }
    pub fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    pub fn get_sku_id(&self) -> Option<i64> { self.0.borrow().sku_id }
    pub fn set_sku_id(&self, __v: Option<i64>) { self.0.borrow_mut().sku_id = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().id }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().id = __v; }
    pub fn width(&self) -> i64 { 1 }
    pub fn get_width(&self) -> i64 { 1 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::Button(self) }
}
impl PartialEq for __XlateButton {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateButton {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateButton {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __b = self.0.borrow();
        write!(
            __f,
            "<Button style={} url={:?} disabled={} label={:?} emoji={:?} row={:?} sku_id={:?} id={:?}>",
            __b.style,
            __b.url,
            if __b.disabled { "True" } else { "False" },
            __b.label,
            __b.emoji.as_ref().map(|__e| __e.to_string()),
            __b.row,
            __b.sku_id,
            __b.id
        )
    }
}

// ---- Select (string / user / role / mentionable / channel) ----
#[allow(dead_code)]
pub struct __XlateSelectInner {
    type_value: i64,
    custom_id: String,
    placeholder: Option<String>,
    min_values: i64,
    max_values: i64,
    disabled: bool,
    required: bool,
    options: Vec<__XlateSelectOption>,
    channel_types: Vec<i64>,
    default_values: Vec<__XlateSelectDefaultValue>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    values: Vec<String>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateSelect(std::rc::Rc<std::cell::RefCell<__XlateSelectInner>>);
#[allow(dead_code)]
impl __XlateSelect {
    pub fn new(
        type_value: i64,
        custom_id: Option<String>,
        placeholder: Option<String>,
        min_values: i64,
        max_values: i64,
        disabled: bool,
        required: bool,
        options: Vec<__XlateSelectOption>,
        channel_types: Vec<i64>,
        default_values: Vec<__XlateSelectDefaultValue>,
        row: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        // discord.py Select stores row in a __slots__ attribute,
        // bypassing the Item.row validation (oracle-measured:
        // row=5 / row=-1 construct fine, add_item then errors).
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateSelectInner {
            type_value,
            custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
            placeholder, min_values, max_values, disabled, required,
            options, channel_types, default_values, row,
            rendered_row: None, values: Vec::new(), id,
        })))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __s = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(__s.type_value));
        __m.insert("custom_id".to_string(), serde_json::Value::String(__s.custom_id.clone()));
        __m.insert("min_values".to_string(), serde_json::json!(__s.min_values));
        __m.insert("max_values".to_string(), serde_json::json!(__s.max_values));
        __m.insert("disabled".to_string(), serde_json::json!(__s.disabled));
        __m.insert("required".to_string(), serde_json::json!(__s.required));
        if let Some(__id) = __s.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__s.placeholder {
            if !__ph.is_empty() {
                __m.insert("placeholder".to_string(), serde_json::Value::String(__ph.clone()));
            }
        }
        if !__s.options.is_empty() {
            __m.insert(
                "options".to_string(),
                serde_json::Value::Array(__s.options.iter().map(|__o| __o.to_dict()).collect()),
            );
        }
        if !__s.channel_types.is_empty() {
            __m.insert(
                "channel_types".to_string(),
                serde_json::Value::Array(
                    __s.channel_types.iter().map(|__t| serde_json::json!(__t)).collect(),
                ),
            );
        }
        if !__s.default_values.is_empty() {
            __m.insert(
                "default_values".to_string(),
                serde_json::Value::Array(
                    __s.default_values.iter().map(|__v| __v.to_dict()).collect(),
                ),
            );
        }
        serde_json::Value::Object(__m)
    }
    pub fn append_option(&self, __option: __XlateSelectOption) {
        let mut __s = self.0.borrow_mut();
        if __s.options.len() >= 25 {
            __xlate_raise(
                "ValueError",
                "maximum number of options already provided (25)".to_string(),
            );
        }
        __s.options.push(__option);
    }
    pub fn get_custom_id(&self) -> String { self.0.borrow().custom_id.clone() }
    pub fn set_custom_id(&self, __v: String) { self.0.borrow_mut().custom_id = __v; }
    pub fn get_placeholder(&self) -> Option<String> { self.0.borrow().placeholder.clone() }
    pub fn set_placeholder(&self, __v: Option<String>) { self.0.borrow_mut().placeholder = __v; }
    pub fn get_min_values(&self) -> i64 { self.0.borrow().min_values }
    pub fn set_min_values(&self, __v: i64) { self.0.borrow_mut().min_values = __v; }
    pub fn get_max_values(&self) -> i64 { self.0.borrow().max_values }
    pub fn set_max_values(&self, __v: i64) { self.0.borrow_mut().max_values = __v; }
    pub fn get_disabled(&self) -> bool { self.0.borrow().disabled }
    pub fn set_disabled(&self, __v: bool) { self.0.borrow_mut().disabled = __v; }
    pub fn get_required(&self) -> bool { self.0.borrow().required }
    pub fn set_required(&self, __v: bool) { self.0.borrow_mut().required = __v; }
    pub fn get_options(&self) -> Vec<__XlateSelectOption> { self.0.borrow().options.clone() }
    pub fn set_options(&self, __v: Vec<__XlateSelectOption>) { self.0.borrow_mut().options = __v; }
    pub fn get_channel_types(&self) -> Vec<i64> { self.0.borrow().channel_types.clone() }
    pub fn set_channel_types(&self, __v: Vec<i64>) { self.0.borrow_mut().channel_types = __v; }
    pub fn get_default_values(&self) -> Vec<__XlateSelectDefaultValue> {
        self.0.borrow().default_values.clone()
    }
    pub fn set_default_values(&self, __v: Vec<__XlateSelectDefaultValue>) {
        self.0.borrow_mut().default_values = __v;
    }
    pub fn get_values(&self) -> Vec<String> { self.0.borrow().values.clone() }
    pub fn get_row(&self) -> Option<i64> { self.0.borrow().row }
    pub fn set_row(&self, __v: Option<i64>) { self.0.borrow_mut().row = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().id }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().id = __v; }
    pub fn width(&self) -> i64 { 5 }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::Select(self) }
    // discord.py 2.7.1: Select/ChannelSelect/RoleSelect/
    // UserSelect/MentionableSelect are sibling BaseSelect
    // subclasses distinguished by component type value
    // (3/8/6/5/7); none is a subclass of another.
    pub fn is_ui_kind(&self, __kind: &str) -> bool {
        let __t = self.0.borrow().type_value;
        match __kind {
            "Item" | "BaseSelect" => true,
            "Select" => __t == 3,
            "UserSelect" => __t == 5,
            "RoleSelect" => __t == 6,
            "MentionableSelect" => __t == 7,
            "ChannelSelect" => __t == 8,
            _ => false,
        }
    }
}
impl PartialEq for __XlateSelect {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateSelect {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateSelect {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __s = self.0.borrow();
        write!(
            __f,
            "<Select placeholder={:?} min_values={} max_values={} disabled={} id={:?}>",
            __s.placeholder,
            __s.min_values,
            __s.max_values,
            if __s.disabled { "True" } else { "False" },
            __s.id
        )
    }
}

// ---- TextInput ----
#[allow(dead_code)]
pub struct __XlateTextInputInner {
    style: i64,
    label: Option<String>,
    custom_id: String,
    placeholder: Option<String>,
    value: Option<String>,
    required: bool,
    min_length: Option<i64>,
    max_length: Option<i64>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateTextInput(std::rc::Rc<std::cell::RefCell<__XlateTextInputInner>>);
#[allow(dead_code)]
impl __XlateTextInput {
    pub fn new(
        label: Option<String>,
        style: i64,
        custom_id: Option<String>,
        placeholder: Option<String>,
        default: Option<String>,
        required: bool,
        min_length: Option<i64>,
        max_length: Option<i64>,
        row: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        __xlate_discord_check_row(row);
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateTextInputInner {
            style,
            label,
            custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
            placeholder,
            value: default,
            required,
            min_length,
            max_length,
            row,
            rendered_row: None,
            id,
        })))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(4));
        __m.insert("style".to_string(), serde_json::json!(__t.style));
        __m.insert(
            "label".to_string(),
            match &__t.label {
                Some(__l) => serde_json::Value::String(__l.clone()),
                None => serde_json::Value::Null,
            },
        );
        __m.insert("custom_id".to_string(), serde_json::Value::String(__t.custom_id.clone()));
        __m.insert("required".to_string(), serde_json::json!(__t.required));
        if let Some(__id) = __t.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__t.placeholder {
            if !__ph.is_empty() {
                __m.insert("placeholder".to_string(), serde_json::Value::String(__ph.clone()));
            }
        }
        if let Some(__v) = &__t.value {
            if !__v.is_empty() {
                __m.insert("value".to_string(), serde_json::Value::String(__v.clone()));
            }
        }
        if let Some(__min) = __t.min_length {
            if __min != 0 {
                __m.insert("min_length".to_string(), serde_json::json!(__min));
            }
        }
        if let Some(__max) = __t.max_length {
            if __max != 0 {
                __m.insert("max_length".to_string(), serde_json::json!(__max));
            }
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_label(&self) -> Option<String> { self.0.borrow().label.clone() }
    pub fn set_label(&self, __v: Option<String>) { self.0.borrow_mut().label = __v; }
    pub fn get_style(&self) -> i64 { self.0.borrow().style }
    pub fn set_style(&self, __v: i64) { self.0.borrow_mut().style = __v; }
    pub fn get_custom_id(&self) -> String { self.0.borrow().custom_id.clone() }
    pub fn set_custom_id(&self, __v: String) { self.0.borrow_mut().custom_id = __v; }
    pub fn get_placeholder(&self) -> Option<String> { self.0.borrow().placeholder.clone() }
    pub fn set_placeholder(&self, __v: Option<String>) { self.0.borrow_mut().placeholder = __v; }
    pub fn get_default(&self) -> Option<String> { self.0.borrow().value.clone() }
    pub fn set_default(&self, __v: Option<String>) { self.0.borrow_mut().value = __v; }
    pub fn get_value(&self) -> Option<String> { self.0.borrow().value.clone() }
    pub fn get_required(&self) -> bool { self.0.borrow().required }
    pub fn set_required(&self, __v: bool) { self.0.borrow_mut().required = __v; }
    pub fn get_min_length(&self) -> Option<i64> { self.0.borrow().min_length }
    pub fn set_min_length(&self, __v: Option<i64>) { self.0.borrow_mut().min_length = __v; }
    pub fn get_max_length(&self) -> Option<i64> { self.0.borrow().max_length }
    pub fn set_max_length(&self, __v: Option<i64>) { self.0.borrow_mut().max_length = __v; }
    pub fn get_row(&self) -> Option<i64> { self.0.borrow().row }
    pub fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().id }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().id = __v; }
    pub fn width(&self) -> i64 { 5 }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::TextInput(self) }
}
impl PartialEq for __XlateTextInput {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateTextInput {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateTextInput {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __t = self.0.borrow();
        write!(
            __f,
            "<TextInput label={:?} placeholder={:?} required={} id={:?}>",
            __t.label,
            __t.placeholder,
            if __t.required { "True" } else { "False" },
            __t.id
        )
    }
}

// ---- Components V2 value objects (discord.py 2.7.1 payloads) ----
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateTextDisplay(std::rc::Rc<std::cell::RefCell<(String, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateTextDisplay {
    pub fn new(content: String, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((content, id))))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(10));
        __m.insert("content".to_string(), serde_json::Value::String(__t.0.clone()));
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_content(&self) -> String { self.0.borrow().0.clone() }
    pub fn set_content(&self, __v: String) { self.0.borrow_mut().0 = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::TextDisplay(self) }
}
impl PartialEq for __XlateTextDisplay {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateTextDisplay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateTextDisplay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<TextDisplay content={:?}>", self.0.borrow().0)
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateSeparator(std::rc::Rc<std::cell::RefCell<(bool, i64, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateSeparator {
    pub fn new(visible: bool, spacing: i64, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((visible, spacing, id))))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(14));
        __m.insert("divider".to_string(), serde_json::json!(__t.0));
        __m.insert("spacing".to_string(), serde_json::json!(__t.1));
        if let Some(__id) = __t.2 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_visible(&self) -> bool { self.0.borrow().0 }
    pub fn set_visible(&self, __v: bool) { self.0.borrow_mut().0 = __v; }
    pub fn get_spacing(&self) -> i64 { self.0.borrow().1 }
    pub fn set_spacing(&self, __v: i64) { self.0.borrow_mut().1 = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().2 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().2 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::Separator(self) }
}
impl PartialEq for __XlateSeparator {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateSeparator {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateSeparator {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __t = self.0.borrow();
        write!(__f, "<Separator visible={} spacing={}>", __t.0, __t.1)
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
pub struct __XlateMediaGalleryItem {
    media: String,
    description: Option<String>,
    spoiler: bool,
}
#[allow(dead_code)]
impl __XlateMediaGalleryItem {
    pub fn new(media: String, description: Option<String>, spoiler: bool) -> Self {
        Self { media, description, spoiler }
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __media = serde_json::Map::new();
        __media.insert("url".to_string(), serde_json::Value::String(self.media.clone()));
        let mut __m = serde_json::Map::new();
        __m.insert("media".to_string(), serde_json::Value::Object(__media));
        __m.insert("spoiler".to_string(), serde_json::json!(self.spoiler));
        if let Some(__d) = &self.description {
            __m.insert("description".to_string(), serde_json::Value::String(__d.clone()));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_media(&self) -> String { self.media.clone() }
    pub fn set_media(&mut self, __v: String) { self.media = __v; }
    pub fn get_description(&self) -> Option<String> { self.description.clone() }
    pub fn set_description(&mut self, __v: Option<String>) { self.description = __v; }
    pub fn get_spoiler(&self) -> bool { self.spoiler }
    pub fn set_spoiler(&mut self, __v: bool) { self.spoiler = __v; }
}
impl std::fmt::Display for __XlateMediaGalleryItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<MediaGalleryItem media={:?}>", self.media)
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateMediaGallery(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateMediaGalleryItem>, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateMediaGallery {
    pub fn new(items: Vec<__XlateMediaGalleryItem>, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((items, id))))
    }
    pub fn add_item(&self, media: String, description: Option<String>, spoiler: bool) -> Self {
        self.0.borrow_mut().0.push(__XlateMediaGalleryItem::new(media, description, spoiler));
        self.clone()
    }
    pub fn append_item(&self, __item: __XlateMediaGalleryItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    pub fn get_items(&self) -> Vec<__XlateMediaGalleryItem> { self.0.borrow().0.clone() }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(12));
        __m.insert(
            "items".to_string(),
            serde_json::Value::Array(__t.0.iter().map(|__i| __i.to_dict()).collect()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::MediaGallery(self) }
}
impl PartialEq for __XlateMediaGallery {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<MediaGallery items={}>", self.0.borrow().0.len())
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateActionRow(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateUiItem>, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateActionRow {
    pub fn new(children: Vec<__XlateUiItem>, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((children, id))))
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __t = self.0.borrow_mut();
        if let Some(__pos) = __t.0.iter().position(|__c| __c == __item) {
            __t.0.remove(__pos);
        }
        drop(__t);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> { self.0.borrow().0.clone() }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(1));
        __m.insert(
            "components".to_string(),
            serde_json::Value::Array(
                __t.0.iter().map(|__c| __c.to_component_dict()).collect(),
            ),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::ActionRow(self) }
}
impl PartialEq for __XlateActionRow {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateActionRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateActionRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<ActionRow children={}>", self.0.borrow().0.len())
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateContainer(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateUiItem>, Option<i64>, bool, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateContainer {
    pub fn new(
        children: Vec<__XlateUiItem>,
        accent: Option<i64>,
        spoiler: bool,
        id: Option<i64>,
    ) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((children, accent, spoiler, id))))
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __t = self.0.borrow_mut();
        if let Some(__pos) = __t.0.iter().position(|__c| __c == __item) {
            __t.0.remove(__pos);
        }
        drop(__t);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> { self.0.borrow().0.clone() }
    pub fn get_accent_colour(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn get_accent_color(&self) -> Option<i64> { self.0.borrow().1 }
    pub fn set_accent_colour(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn set_accent_color(&self, __v: Option<i64>) { self.0.borrow_mut().1 = __v; }
    pub fn get_spoiler(&self) -> bool { self.0.borrow().2 }
    pub fn set_spoiler(&self, __v: bool) { self.0.borrow_mut().2 = __v; }
    pub fn get_id(&self) -> Option<i64> { self.0.borrow().3 }
    pub fn set_id(&self, __v: Option<i64>) { self.0.borrow_mut().3 = __v; }
    pub fn get_width(&self) -> i64 { 5 }
    pub fn width(&self) -> i64 { 5 }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(17));
        __m.insert(
            "accent_color".to_string(),
            match __t.1 {
                Some(__c) => serde_json::json!(__c),
                None => serde_json::Value::Null,
            },
        );
        __m.insert("spoiler".to_string(), serde_json::json!(__t.2));
        __m.insert(
            "components".to_string(),
            serde_json::Value::Array(
                __t.0.iter().map(|__c| __c.to_component_dict()).collect(),
            ),
        );
        if let Some(__id) = __t.3 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem { __XlateUiItem::Container(self) }
}
impl PartialEq for __XlateContainer {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateContainer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(__f, "{}", self) }
}
impl std::fmt::Display for __XlateContainer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Container children={}>", self.0.borrow().0.len())
    }
}

// ---- Item union (View / Modal children) ----
#[derive(Clone)]
#[allow(dead_code)]
pub enum __XlateUiItem {
    Button(__XlateButton),
    Select(__XlateSelect),
    TextInput(__XlateTextInput),
    TextDisplay(__XlateTextDisplay),
    Separator(__XlateSeparator),
    MediaGallery(__XlateMediaGallery),
    ActionRow(__XlateActionRow),
    Container(__XlateContainer),
}
#[allow(dead_code)]
impl __XlateUiItem {
    pub fn width(&self) -> i64 {
        match self {
            __XlateUiItem::Button(__b) => __b.width(),
            __XlateUiItem::Select(__s) => __s.width(),
            __XlateUiItem::TextInput(__t) => __t.width(),
            __XlateUiItem::TextDisplay(__t) => __t.width(),
            __XlateUiItem::Separator(__t) => __t.width(),
            __XlateUiItem::MediaGallery(__t) => __t.width(),
            __XlateUiItem::ActionRow(__t) => __t.width(),
            __XlateUiItem::Container(__t) => __t.width(),
        }
    }
    pub fn row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_row(),
            __XlateUiItem::Select(__s) => __s.get_row(),
            __XlateUiItem::TextInput(__t) => __t.get_row(),
            _ => None,
        }
    }
    pub fn rendered_row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow().rendered_row,
            __XlateUiItem::Select(__s) => __s.0.borrow().rendered_row,
            __XlateUiItem::TextInput(__t) => __t.0.borrow().rendered_row,
            _ => None,
        }
    }
    pub fn set_rendered_row(&self, __v: Option<i64>) {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::Select(__s) => __s.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::TextInput(__t) => __t.0.borrow_mut().rendered_row = __v,
            _ => {}
        }
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        match self {
            __XlateUiItem::Button(__b) => __b.to_component_dict(),
            __XlateUiItem::Select(__s) => __s.to_component_dict(),
            __XlateUiItem::TextInput(__t) => __t.to_component_dict(),
            __XlateUiItem::TextDisplay(__t) => __t.to_component_dict(),
            __XlateUiItem::Separator(__t) => __t.to_component_dict(),
            __XlateUiItem::MediaGallery(__t) => __t.to_component_dict(),
            __XlateUiItem::ActionRow(__t) => __t.to_component_dict(),
            __XlateUiItem::Container(__t) => __t.to_component_dict(),
        }
    }
    pub fn get_custom_id(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_custom_id(),
            __XlateUiItem::Select(__s) => Some(__s.get_custom_id()),
            __XlateUiItem::TextInput(__t) => Some(__t.get_custom_id()),
            _ => None,
        }
    }
    pub fn get_label(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_label(),
            __XlateUiItem::Select(_) => None,
            __XlateUiItem::TextInput(__t) => __t.get_label(),
            _ => None,
        }
    }
    pub fn get_disabled(&self) -> bool {
        match self {
            __XlateUiItem::Button(__b) => __b.get_disabled(),
            __XlateUiItem::Select(__s) => __s.get_disabled(),
            _ => false,
        }
    }
    pub fn set_disabled(&self, __v: bool) {
        match self {
            __XlateUiItem::Button(__b) => __b.set_disabled(__v),
            __XlateUiItem::Select(__s) => __s.set_disabled(__v),
            _ => {}
        }
    }
    pub fn get_row(&self) -> Option<i64> { self.row() }
    pub fn get_width(&self) -> i64 { self.width() }
    pub fn get_value(&self) -> Option<String> {
        match self {
            __XlateUiItem::TextInput(__t) => __t.get_value(),
            _ => None,
        }
    }
    pub fn get_default(&self) -> Option<String> { self.get_value() }
    pub fn get_placeholder(&self) -> Option<String> {
        match self {
            __XlateUiItem::Select(__s) => __s.get_placeholder(),
            __XlateUiItem::TextInput(__t) => __t.get_placeholder(),
            _ => None,
        }
    }
    pub fn into_item(self) -> __XlateUiItem { self }
    // isinstance against a discord.ui item class, following
    // the discord.py 2.7.1 hierarchy (every variant is an
    // Item; the select family splits by type value).
    pub fn is_ui_kind(&self, __kind: &str) -> bool {
        match self {
            __XlateUiItem::Button(_) => matches!(__kind, "Button" | "Item"),
            __XlateUiItem::Select(__s) => __s.is_ui_kind(__kind),
            __XlateUiItem::TextInput(_) => matches!(__kind, "TextInput" | "Item"),
            __XlateUiItem::TextDisplay(_) => {
                matches!(__kind, "TextDisplay" | "Item")
            }
            __XlateUiItem::Separator(_) => matches!(__kind, "Separator" | "Item"),
            __XlateUiItem::MediaGallery(_) => {
                matches!(__kind, "MediaGallery" | "Item")
            }
            __XlateUiItem::ActionRow(_) => matches!(__kind, "ActionRow" | "Item"),
            __XlateUiItem::Container(_) => matches!(__kind, "Container" | "Item"),
        }
    }
    // Attribute presence per discord.py 2.7.1 (oracle-checked
    // against constructed components): label only on
    // Button/TextInput, custom_id only on
    // Button/select-family/TextInput, placeholder only on
    // select-family/TextInput, disabled only on
    // Button/select-family, value/default only on TextInput,
    // emoji only on Button; row/width/id on every item.
    pub fn has_ui_attr(&self, __attr: &str) -> bool {
        match __attr {
            "label" => matches!(
                self,
                __XlateUiItem::Button(_) | __XlateUiItem::TextInput(_)
            ),
            "custom_id" => matches!(
                self,
                __XlateUiItem::Button(_)
                    | __XlateUiItem::Select(_)
                    | __XlateUiItem::TextInput(_)
            ),
            "placeholder" => matches!(
                self,
                __XlateUiItem::Select(_) | __XlateUiItem::TextInput(_)
            ),
            "disabled" => matches!(
                self,
                __XlateUiItem::Button(_) | __XlateUiItem::Select(_)
            ),
            "value" | "default" => {
                matches!(self, __XlateUiItem::TextInput(_))
            }
            "emoji" => matches!(self, __XlateUiItem::Button(_)),
            "row" | "width" | "id" => true,
            _ => false,
        }
    }
}
impl PartialEq for __XlateUiItem {
    fn eq(&self, __other: &Self) -> bool {
        match (self, __other) {
            (__XlateUiItem::Button(__a), __XlateUiItem::Button(__b)) => __a == __b,
            (__XlateUiItem::Select(__a), __XlateUiItem::Select(__b)) => __a == __b,
            (__XlateUiItem::TextInput(__a), __XlateUiItem::TextInput(__b)) => __a == __b,
            (__XlateUiItem::TextDisplay(__a), __XlateUiItem::TextDisplay(__b)) => __a == __b,
            (__XlateUiItem::Separator(__a), __XlateUiItem::Separator(__b)) => __a == __b,
            (__XlateUiItem::MediaGallery(__a), __XlateUiItem::MediaGallery(__b)) => __a == __b,
            (__XlateUiItem::ActionRow(__a), __XlateUiItem::ActionRow(__b)) => __a == __b,
            (__XlateUiItem::Container(__a), __XlateUiItem::Container(__b)) => __a == __b,
            _ => false,
        }
    }
}
impl std::fmt::Debug for __XlateUiItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateUiItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            __XlateUiItem::Button(__b) => write!(__f, "{}", __b),
            __XlateUiItem::Select(__s) => write!(__f, "{}", __s),
            __XlateUiItem::TextInput(__t) => write!(__f, "{}", __t),
            __XlateUiItem::TextDisplay(__t) => write!(__f, "{}", __t),
            __XlateUiItem::Separator(__t) => write!(__f, "{}", __t),
            __XlateUiItem::MediaGallery(__t) => write!(__f, "{}", __t),
            __XlateUiItem::ActionRow(__t) => write!(__f, "{}", __t),
            __XlateUiItem::Container(__t) => write!(__f, "{}", __t),
        }
    }
}

// ---- View / LayoutView ----
#[allow(dead_code)]
pub struct __XlateViewInner {
    timeout: Option<f64>,
    children: Vec<__XlateUiItem>,
    weights: [i64; 5],
    layout: bool,
    stopped: Option<bool>,
    wait_started: bool,
    id: String,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateView(std::rc::Rc<std::cell::RefCell<__XlateViewInner>>);
#[allow(dead_code)]
impl __XlateView {
    pub fn new(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, false)
    }
    pub fn new_layout(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, true)
    }
    pub fn with_layout(timeout: Option<f64>, layout: bool) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateViewInner {
            timeout,
            children: Vec::new(),
            weights: [0; 5],
            layout,
            stopped: None,
            wait_started: false,
            id: __xlate_discord_auto_id(),
        })))
    }
    // Initial (decorator / class-attribute) children: discord.py
    // computes row weights over children sorted by row (None last,
    // stable), while children order stays definition order.
    pub fn init_children(&self, __items: Vec<__XlateUiItem>) {
        {
            let mut __v = self.0.borrow_mut();
            if !__v.layout && __items.len() > 25 {
                __xlate_raise(
                    "TypeError",
                    "View cannot have more than 25 children".to_string(),
                );
            }
            if __v.layout && __items.len() > 40 {
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded (40)".to_string(),
                );
            }
            __v.children = __items;
        }
        if !self.0.borrow().layout {
            let mut __sorted: Vec<__XlateUiItem> = self.0.borrow().children.clone();
            __sorted.sort_by_key(|__i| __i.row().unwrap_or(i64::MAX));
            for __item in &__sorted {
                self.weights_add(__item);
            }
        }
    }
    pub fn weights_add(&self, __item: &__XlateUiItem) {
        let mut __v = self.0.borrow_mut();
        match __item.row() {
            Some(__r) => {
                // Python list indexing: negative wraps, >=5 IndexError
                // (reachable via Select row, which skips validation).
                let __idx = if __r < 0 { __r + 5 } else { __r };
                if !(0..5).contains(&__idx) {
                    drop(__v);
                    __xlate_raise("IndexError", "list index out of range".to_string());
                }
                let __total = __v.weights[__idx as usize] + __item.width();
                if __total > 5 {
                    drop(__v);
                    __xlate_raise(
                        "ValueError",
                        format!("item would not fit at row {} ({} > 5 width)", __r, __total),
                    );
                }
                __v.weights[__idx as usize] = __total;
                drop(__v);
                __item.set_rendered_row(Some(__r));
            }
            None => {
                let mut __found: Option<usize> = None;
                for (__i, __w) in __v.weights.iter().enumerate() {
                    if __w + __item.width() <= 5 {
                        __found = Some(__i);
                        break;
                    }
                }
                match __found {
                    Some(__i) => {
                        __v.weights[__i] += __item.width();
                        drop(__v);
                        __item.set_rendered_row(Some(__i as i64));
                    }
                    None => {
                        drop(__v);
                        __xlate_raise(
                            "ValueError",
                            "could not find open space for item".to_string(),
                        );
                    }
                }
            }
        }
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        {
            let __v = self.0.borrow();
            if __v.layout {
                if __v.children.len() >= 40 {
                    drop(__v);
                    __xlate_raise(
                        "ValueError",
                        "maximum number of children exceeded (40)".to_string(),
                    );
                }
            } else if __v.children.len() >= 25 {
                drop(__v);
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded".to_string(),
                );
            }
        }
        self.0.borrow_mut().children.push(__item.clone());
        if !self.0.borrow().layout {
            // On weights error discord.py removes the item again.
            let __result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.weights_add(&__item)
            }));
            if let Err(__e) = __result {
                let mut __v = self.0.borrow_mut();
                if let Some(__pos) = __v.children.iter().position(|__c| __c == &__item) {
                    __v.children.remove(__pos);
                }
                drop(__v);
                std::panic::resume_unwind(__e);
            }
        }
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let __removed = {
            let mut __v = self.0.borrow_mut();
            match __v.children.iter().position(|__c| __c == __item) {
                Some(__pos) => {
                    __v.children.remove(__pos);
                    true
                }
                None => false,
            }
        };
        if __removed && !self.0.borrow().layout {
            if let Some(__r) = __item.rendered_row() {
                let __idx = if __r < 0 { __r + 5 } else { __r };
                if (0..5).contains(&__idx) {
                    self.0.borrow_mut().weights[__idx as usize] -= __item.width();
                }
                __item.set_rendered_row(None);
            }
        }
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        let mut __v = self.0.borrow_mut();
        __v.children.clear();
        __v.weights = [0; 5];
        drop(__v);
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().children.clone()
    }
    pub fn get_timeout(&self) -> Option<f64> { self.0.borrow().timeout }
    pub fn set_timeout(&self, __v: Option<f64>) { self.0.borrow_mut().timeout = __v; }
    pub fn get_id(&self) -> String { self.0.borrow().id.clone() }
    pub fn to_components(&self) -> serde_json::Value {
        let __v = self.0.borrow();
        if __v.layout {
            return serde_json::Value::Array(
                __v.children.iter().map(|__c| __c.to_component_dict()).collect(),
            );
        }
        let mut __children: Vec<__XlateUiItem> = __v.children.clone();
        drop(__v);
        __children.sort_by_key(|__c| __c.rendered_row().filter(|__r| *__r != 0).unwrap_or(0));
        let mut __out: Vec<serde_json::Value> = Vec::new();
        let mut __cur_row: Option<i64> = None;
        let mut __cur: Vec<serde_json::Value> = Vec::new();
        for __child in &__children {
            let __row = __child.rendered_row().filter(|__r| *__r != 0).unwrap_or(0);
            if __cur_row != Some(__row) {
                if !__cur.is_empty() {
                    let mut __m = serde_json::Map::new();
                    __m.insert("type".to_string(), serde_json::json!(1));
                    __m.insert(
                        "components".to_string(),
                        serde_json::Value::Array(std::mem::take(&mut __cur)),
                    );
                    __out.push(serde_json::Value::Object(__m));
                }
                __cur_row = Some(__row);
            }
            __cur.push(__child.to_component_dict());
        }
        if !__cur.is_empty() {
            let mut __m = serde_json::Map::new();
            __m.insert("type".to_string(), serde_json::json!(1));
            __m.insert("components".to_string(), serde_json::Value::Array(__cur));
            __out.push(serde_json::Value::Object(__m));
        }
        serde_json::Value::Array(__out)
    }
    pub fn stop(&self) {
        let mut __v = self.0.borrow_mut();
        if __v.wait_started && __v.stopped.is_none() {
            __v.stopped = Some(false);
        }
    }
    pub fn is_finished(&self) -> bool { self.0.borrow().stopped.is_some() }
    pub fn wait(&self) -> bool {
        // Partial: no transport, so the timeout task discord.py
        // starts on send is modelled by sleeping here. stop() before
        // wait() has no effect, matching discord.py without a
        // running loop future (oracle-measured).
        {
            let mut __v = self.0.borrow_mut();
            if let Some(__done) = __v.stopped {
                return __done;
            }
            __v.wait_started = true;
        }
        match self.0.borrow().timeout {
            Some(__t) => {
                if __t > 0.0 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(__t));
                }
                let mut __v = self.0.borrow_mut();
                if __v.stopped.is_none() {
                    __v.stopped = Some(true);
                }
                __v.stopped.unwrap_or(true)
            }
            None => loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            },
        }
    }
}
impl PartialEq for __XlateView {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateView {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateView {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __v = self.0.borrow();
        write!(
            __f,
            "<{} timeout={} children={}>",
            if __v.layout { "LayoutView" } else { "View" },
            match __v.timeout {
                Some(__t) => format!("{}", __t),
                None => "None".to_string(),
            },
            __v.children.len()
        )
    }
}

// ---- Modal ----
#[allow(dead_code)]
pub struct __XlateModalInner {
    title: String,
    custom_id: String,
    timeout: Option<f64>,
    children: Vec<__XlateUiItem>,
    stopped: Option<bool>,
    wait_started: bool,
    id: String,
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateModal(std::rc::Rc<std::cell::RefCell<__XlateModalInner>>);
#[allow(dead_code)]
impl __XlateModal {
    pub fn new(title: Option<String>, timeout: Option<f64>, custom_id: Option<String>) -> Self {
        let title = match title {
            Some(__t) => __t,
            None => __xlate_raise("ValueError", "Modal must have a title".to_string()),
        };
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateModalInner {
            title,
            custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
            timeout,
            children: Vec::new(),
            stopped: None,
            wait_started: false,
            id: __xlate_discord_auto_id(),
        })))
    }
    pub fn init_children(&self, __items: Vec<__XlateUiItem>) {
        self.0.borrow_mut().children = __items;
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        {
            let __m = self.0.borrow();
            if __m.children.len() >= 5 {
                drop(__m);
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded (5)".to_string(),
                );
            }
        }
        self.0.borrow_mut().children.push(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __m = self.0.borrow_mut();
        if let Some(__pos) = __m.children.iter().position(|__c| __c == __item) {
            __m.children.remove(__pos);
        }
        drop(__m);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.0.borrow_mut().children.clear();
        self.clone()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> { self.0.borrow().children.clone() }
    pub fn get_title(&self) -> String { self.0.borrow().title.clone() }
    pub fn set_title(&self, __v: String) { self.0.borrow_mut().title = __v; }
    pub fn get_custom_id(&self) -> String { self.0.borrow().custom_id.clone() }
    pub fn set_custom_id(&self, __v: String) { self.0.borrow_mut().custom_id = __v; }
    pub fn get_timeout(&self) -> Option<f64> { self.0.borrow().timeout }
    pub fn set_timeout(&self, __v: Option<f64>) { self.0.borrow_mut().timeout = __v; }
    pub fn get_id(&self) -> String { self.0.borrow().id.clone() }
    pub fn to_components(&self) -> serde_json::Value {
        let mut __children: Vec<__XlateUiItem> = self.0.borrow().children.clone();
        // key: item._rendered_row or item.row or 0 (stable sort)
        __children.sort_by_key(|__c| {
            __c.rendered_row()
                .filter(|__r| *__r != 0)
                .or_else(|| __c.row())
                .unwrap_or(0)
        });
        let mut __out: Vec<serde_json::Value> = Vec::new();
        for __child in &__children {
            match __child {
                __XlateUiItem::Select(_) | __XlateUiItem::TextInput(_) => {
                    let mut __m = serde_json::Map::new();
                    __m.insert("type".to_string(), serde_json::json!(1));
                    __m.insert(
                        "components".to_string(),
                        serde_json::Value::Array(vec![__child.to_component_dict()]),
                    );
                    __out.push(serde_json::Value::Object(__m));
                }
                _ => {
                    __out.push(__child.to_component_dict());
                }
            }
        }
        serde_json::Value::Array(__out)
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let (__cid, __title) = {
            let __m = self.0.borrow();
            (__m.custom_id.clone(), __m.title.clone())
        };
        let mut __out = serde_json::Map::new();
        __out.insert("custom_id".to_string(), serde_json::Value::String(__cid));
        __out.insert("title".to_string(), serde_json::Value::String(__title));
        __out.insert("components".to_string(), self.to_components());
        serde_json::Value::Object(__out)
    }
    pub fn stop(&self) {
        let mut __m = self.0.borrow_mut();
        if __m.wait_started && __m.stopped.is_none() {
            __m.stopped = Some(false);
        }
    }
    pub fn is_finished(&self) -> bool { self.0.borrow().stopped.is_some() }
    pub fn wait(&self) -> bool {
        {
            let mut __m = self.0.borrow_mut();
            if let Some(__done) = __m.stopped {
                return __done;
            }
            __m.wait_started = true;
        }
        match self.0.borrow().timeout {
            Some(__t) => {
                if __t > 0.0 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(__t));
                }
                let mut __m = self.0.borrow_mut();
                if __m.stopped.is_none() {
                    __m.stopped = Some(true);
                }
                __m.stopped.unwrap_or(true)
            }
            None => loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            },
        }
    }
}
impl PartialEq for __XlateModal {
    fn eq(&self, __other: &Self) -> bool { std::rc::Rc::ptr_eq(&self.0, &__other.0) }
}
impl std::fmt::Debug for __XlateModal {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateModal {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __m = self.0.borrow();
        write!(
            __f,
            "<Modal timeout={} children={}>",
            match __m.timeout {
                Some(__t) => format!("{}", __t),
                None => "None".to_string(),
            },
            __m.children.len()
        )
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlatePyVal {
    Null,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<__XlatePyVal>),
    Tuple(Vec<__XlatePyVal>),
    Set(Vec<__XlatePyVal>),
    Dict(Vec<(__XlatePyVal, __XlatePyVal)>),
    Path(String),
    Repr(String, String),
    // Modelled object value (batch27): repr, Python type name,
    // attribute fields, and base type names for isinstance.
    // Attribute reads on a value recovered from a mock call
    // (kwargs["embed"].description) resolve against the fields
    // captured when the argument was recorded.
    Object(String, String, Vec<(String, __XlatePyVal)>, Vec<String>),
}
#[allow(dead_code)]
enum __XlateCleanup {
    Named(String),
    Closure(Box<dyn FnOnce()>),
}
#[allow(dead_code)]
struct __XlateTestCase {
    cleanups: Vec<__XlateCleanup>,
    sub_failures: Vec<(String, String, String)>,
    long_message: bool,
    max_diff: Option<i64>,
    test_id: String,
}
impl __XlateTestCase {
    fn new() -> Self {
        Self { cleanups: Vec::new(), sub_failures: Vec::new(), long_message: true, max_diff: None, test_id: String::new() }
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateRaisedExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateRaisedExc {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.msg)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateExcContext {
    exception: __XlateRaisedExc,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogRecord {
    levelno: i64,
    levelname: String,
    name: String,
    msg: String,
}
impl __XlateLogRecord {
    fn get_message(&self) -> String { self.msg.clone() }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogsContext {
    output: Vec<String>,
    records: Vec<__XlateLogRecord>,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarning {
    message: String,
    category: String,
}
impl std::fmt::Display for __XlateWarning {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarnContext {
    warning: __XlateWarning,
    filename: String,
    lineno: i64,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestSummary {
    success: bool,
    tests_run: i64,
    failures: i64,
    errors: i64,
    skipped: i64,
}
impl __XlateTestSummary {
    fn was_successful(&self) -> bool { self.success }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestProgram {
    result: __XlateTestSummary,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestOpts {
    verbosity: i64,
    failfast: bool,
    buffer: bool,
    names: Vec<String>,
    patterns: Vec<String>,
}
fn __xlate_py_float_repr(__v: f64) -> String {
    if __v.is_nan() { return "nan".to_string(); }
    if __v.is_infinite() { return if __v < 0.0 { "-inf".to_string() } else { "inf".to_string() }; }
    if __v == 0.0 { return if __v.is_sign_negative() { "-0.0".to_string() } else { "0.0".to_string() }; }
    let __a = __v.abs();
    if __a >= 1e16 || __a < 1e-4 {
        let __s = format!("{:e}", __v);
        if let Some((__m, __e)) = __s.split_once('e') {
            let __exp: i64 = __e.parse().unwrap_or(0);
            let __mant = if __m.contains('.') { __m.to_string() } else { format!("{}.0", __m) };
            return format!("{}e{}{:02}", __mant, if __exp < 0 { "-" } else { "+" }, __exp.abs());
        }
        return __s;
    }
    let __s = format!("{}", __v);
    if __s.contains('.') || __s.contains('e') { __s } else { format!("{}.0", __s) }
}
fn __xlate_py_str_repr(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') { '"' } else { '\'' };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => { __out.push('\\'); __out.push(__c); }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_py_bytes_repr(__b: &[u8]) -> String {
    let mut __out = String::from("b'");
    for &__byte in __b {
        match __byte {
            b'\\' => __out.push_str("\\\\"),
            b'\'' => __out.push_str("\\'"),
            b'\n' => __out.push_str("\\n"),
            b'\r' => __out.push_str("\\r"),
            b'\t' => __out.push_str("\\t"),
            0x20..=0x7e => __out.push(__byte as char),
            _ => __out.push_str(&format!("\\x{:02x}", __byte)),
        }
    }
    __out.push('\'');
    __out
}
fn __xlate_py_repr(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "None".to_string(),
        __XlatePyVal::Bool(__b) => if *__b { "True".to_string() } else { "False".to_string() },
        __XlatePyVal::Int(__n) => format!("{}", __n),
        __XlatePyVal::Float(__f) => __xlate_py_float_repr(*__f),
        __XlatePyVal::Str(__s) => __xlate_py_str_repr(__s),
        __XlatePyVal::Bytes(__b) => __xlate_py_bytes_repr(__b),
        __XlatePyVal::List(__xs) => format!("[{}]", __xs.iter().map(__xlate_py_repr).collect::<Vec<_>>().join(", ")),
        __XlatePyVal::Tuple(__xs) => {
            if __xs.len() == 1 {
                format!("({},)", __xlate_py_repr(&__xs[0]))
            } else {
                format!("({})", __xs.iter().map(__xlate_py_repr).collect::<Vec<_>>().join(", "))
            }
        }
        __XlatePyVal::Set(__xs) => {
            if __xs.is_empty() { "set()".to_string() }
            else { format!("{{{}}}", __xs.iter().map(__xlate_py_repr).collect::<Vec<_>>().join(", ")) }
        }
        __XlatePyVal::Dict(__pairs) => format!("{{{}}}", __pairs.iter().map(|(__k, __val)| format!("{}: {}", __xlate_py_repr(__k), __xlate_py_repr(__val))).collect::<Vec<_>>().join(", ")),
        __XlatePyVal::Path(__p) => format!("PosixPath({})", __xlate_py_str_repr(__p)),
        __XlatePyVal::Repr(__r, _) => __r.clone(),
        __XlatePyVal::Object(__r, _, _, _) => __r.clone(),
    }
}
fn __xlate_py_str(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Str(__s) => __s.clone(),
        __XlatePyVal::Path(__p) => __p.clone(),
        _ => __xlate_py_repr(__v),
    }
}
fn __xlate_py_type_name(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "NoneType".to_string(),
        __XlatePyVal::Bool(_) => "bool".to_string(),
        __XlatePyVal::Int(_) => "int".to_string(),
        __XlatePyVal::Float(_) => "float".to_string(),
        __XlatePyVal::Str(_) => "str".to_string(),
        __XlatePyVal::Bytes(_) => "bytes".to_string(),
        __XlatePyVal::List(_) => "list".to_string(),
        __XlatePyVal::Tuple(_) => "tuple".to_string(),
        __XlatePyVal::Set(_) => "set".to_string(),
        __XlatePyVal::Dict(_) => "dict".to_string(),
        __XlatePyVal::Path(_) => "PosixPath".to_string(),
        __XlatePyVal::Repr(_, __t) => __t.clone(),
        __XlatePyVal::Object(_, __t, _, _) => __t.clone(),
    }
}
fn __xlate_py_num(__v: &__XlatePyVal) -> Option<f64> {
    match __v {
        __XlatePyVal::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
        __XlatePyVal::Int(__n) => Some(*__n as f64),
        __XlatePyVal::Float(__f) => Some(*__f),
        _ => None,
    }
}
fn __xlate_py_path_norm(__p: &str) -> String {
    let __abs = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__l| *__l != "..") { __parts.pop(); }
                else if !__abs { __parts.push(".."); }
            }
            __part => __parts.push(__part),
        }
    }
    let __joined = __parts.join("/");
    if __abs { format!("/{}", __joined) } else if __joined.is_empty() { ".".to_string() } else { __joined }
}
fn __xlate_py_eq(__a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    // unittest.mock.ANY compares equal to everything.
    if matches!(__a, Repr(__r, _) if __r == "<ANY>") || matches!(__b, Repr(__r, _) if __r == "<ANY>") {
        return true;
    }
    match (__a, __b) {
        (Null, Null) => true,
        (Bool(__x), Bool(__y)) => __x == __y,
        (Int(__x), Int(__y)) => __x == __y,
        (Str(__x), Str(__y)) => __x == __y,
        (Bytes(__x), Bytes(__y)) => __x == __y,
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            __x.len() == __y.len() && __x.iter().zip(__y.iter()).all(|(__u, __w)| __xlate_py_eq(__u, __w))
        }
        (Set(__x), Set(__y)) => {
            __x.len() == __y.len()
                && __x.iter().all(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)))
        }
        (Dict(__x), Dict(__y)) => {
            __x.len() == __y.len()
                && __x.iter().all(|(__k, __v)| {
                    __y.iter().any(|(__k2, __v2)| __xlate_py_eq(__k, __k2) && __xlate_py_eq(__v, __v2))
                })
        }
        (Path(__x), Path(__y)) => __xlate_py_path_norm(__x) == __xlate_py_path_norm(__y),
        (Repr(__x, _), Repr(__y, _)) => __x == __y,
        (Object(__x, _, _, _), Object(__y, _, _, _)) => __x == __y,
        (Object(__x, _, _, _), Repr(__y, _)) => __x == __y,
        (Repr(__x, _), Object(__y, _, _, _)) => __x == __y,
        _ => __xlate_py_num_cmp(__a, __b) == Some(std::cmp::Ordering::Equal),
    }
}
fn __xlate_py_truthy(__v: &__XlatePyVal) -> bool {
    match __v {
        __XlatePyVal::Null => false,
        __XlatePyVal::Bool(__b) => *__b,
        __XlatePyVal::Int(__n) => *__n != 0,
        __XlatePyVal::Float(__f) => *__f != 0.0,
        __XlatePyVal::Str(__s) => !__s.is_empty(),
        __XlatePyVal::Bytes(__b) => !__b.is_empty(),
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => !__xs.is_empty(),
        __XlatePyVal::Dict(__pairs) => !__pairs.is_empty(),
        __XlatePyVal::Path(_) | __XlatePyVal::Repr(_, _) => true,
        __XlatePyVal::Object(_, __t, __fields, _) => {
            // discord.py flag objects are bool(value); an Embed
            // is truthy exactly when it carries any content
            // (oracle-measured, discord.py 2.7.1).
            let __field = |__n: &str| {
                __fields.iter().find(|(__k, _)| __k == __n).map(|(_, __v)| __v)
            };
            match __t.as_str() {
                "Permissions" | "Intents" | "MessageFlags" => {
                    matches!(__field("value"), Some(__XlatePyVal::Int(__n)) if *__n != 0)
                }
                "Embed" => {
                    let __set = |__n: &str| {
                        matches!(__field(__n), Some(__v) if !matches!(__v, __XlatePyVal::Null))
                    };
                    let __proxy_set = |__n: &str| match __field(__n) {
                        Some(__XlatePyVal::Object(_, _, __pf, _)) => {
                            __pf.iter().any(|(_, __v)| !matches!(__v, __XlatePyVal::Null))
                        }
                        _ => false,
                    };
                    __set("title") || __set("description") || __set("url")
                        || __set("color") || __set("timestamp")
                        || __proxy_set("footer") || __proxy_set("image")
                        || __proxy_set("thumbnail") || __proxy_set("author")
                        || matches!(__field("fields"), Some(__XlatePyVal::List(__xs)) if !__xs.is_empty())
                }
                _ => true,
            }
        }
    }
}
fn __xlate_py_cmp(__a: &__XlatePyVal, __b: &__XlatePyVal) -> Option<std::cmp::Ordering> {
    use __XlatePyVal::*;
    match (__a, __b) {
        (Str(__x), Str(__y)) => Some(__x.cmp(__y)),
        (Bytes(__x), Bytes(__y)) => Some(__x.cmp(__y)),
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            for (__u, __w) in __x.iter().zip(__y.iter()) {
                if !__xlate_py_eq(__u, __w) {
                    return __xlate_py_cmp(__u, __w);
                }
            }
            Some(__x.len().cmp(&__y.len()))
        }
        _ => __xlate_py_num_cmp(__a, __b),
    }
}
fn __xlate_py_from_json(__v: &serde_json::Value) -> __XlatePyVal {
    match __v {
        serde_json::Value::Null => __XlatePyVal::Null,
        serde_json::Value::Bool(__b) => __XlatePyVal::Bool(*__b),
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __XlatePyVal::Int(__i as i128)
            } else if let Some(__u) = __n.as_u64() {
                __XlatePyVal::Int(__u as i128)
            } else {
                __XlatePyVal::Float(__n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(__s) => __XlatePyVal::Str(__s.clone()),
        serde_json::Value::Array(__xs) => {
            __XlatePyVal::List(__xs.iter().map(__xlate_py_from_json).collect())
        }
        serde_json::Value::Object(__map) => __XlatePyVal::Dict(
            __map.iter().map(|(__k, __val)| (__XlatePyVal::Str(__k.clone()), __xlate_py_from_json(__val))).collect(),
        ),
    }
}
fn __xlate_py_items(__v: __XlatePyVal) -> Vec<__XlatePyVal> {
    // Python iteration items: dict yields keys, str yields
    // one-character strings, bytes yields ints.
    match __v {
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => __xs,
        __XlatePyVal::Dict(__pairs) => __pairs.into_iter().map(|(__k, _)| __k).collect(),
        __XlatePyVal::Str(__s) => __s.chars().map(|__c| __XlatePyVal::Str(__c.to_string())).collect(),
        __XlatePyVal::Bytes(__b) => __b.into_iter().map(|__x| __XlatePyVal::Int(__x as i128)).collect(),
        __other => vec![__other],
    }
}
fn __xlate_py_set_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __out: Vec<__XlatePyVal> = Vec::new();
    for __item in __xlate_py_items(__v) {
        if !__out.iter().any(|__u| __xlate_py_eq(__u, &__item)) {
            __out.push(__item);
        }
    }
    __XlatePyVal::Set(__out)
}
fn __xlate_py_list_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::List(__xlate_py_items(__v))
}
fn __xlate_py_tuple_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::Tuple(__xlate_py_items(__v))
}
fn __xlate_py_dict_of(__v: __XlatePyVal) -> __XlatePyVal {
    match __v {
        __XlatePyVal::Dict(__pairs) => __XlatePyVal::Dict(__pairs),
        __other => {
            let mut __pairs: Vec<(__XlatePyVal, __XlatePyVal)> = Vec::new();
            for __item in __xlate_py_items(__other) {
                let __kv = __xlate_py_items(__item);
                if __kv.len() == 2 {
                    if let Some(__slot) = __pairs.iter_mut().find(|(__k, _)| __xlate_py_eq(__k, &__kv[0])) {
                        __slot.1 = __kv[1].clone();
                    } else {
                        __pairs.push((__kv[0].clone(), __kv[1].clone()));
                    }
                }
            }
            __XlatePyVal::Dict(__pairs)
        }
    }
}
fn __xlate_py_sorted_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __items = __xlate_py_items(__v);
    __items.sort_by(|__a, __b| __xlate_py_cmp(__a, __b).unwrap_or(std::cmp::Ordering::Equal));
    __XlatePyVal::List(__items)
}
fn __xlate_py_int_val(__v: &__XlatePyVal) -> Option<i128> {
    match __v {
        __XlatePyVal::Bool(__b) => Some(if *__b { 1 } else { 0 }),
        __XlatePyVal::Int(__n) => Some(*__n),
        _ => None,
    }
}
fn __xlate_py_is_num(__v: &__XlatePyVal) -> bool {
    matches!(__v, __XlatePyVal::Bool(_) | __XlatePyVal::Int(_) | __XlatePyVal::Float(_))
}
fn __xlate_py_num_cmp(__a: &__XlatePyVal, __b: &__XlatePyVal) -> Option<std::cmp::Ordering> {
    // Exact int/float comparison (CPython semantics): no f64
    // rounding of large ints.  None for NaN or non-numeric.
    use std::cmp::Ordering::*;
    let __ai = __xlate_py_int_val(__a);
    let __bi = __xlate_py_int_val(__b);
    match (__ai, __bi) {
        (Some(__x), Some(__y)) => return Some(__x.cmp(&__y)),
        _ => {}
    }
    let __int_float = |__i: i128, __f: f64| -> Option<std::cmp::Ordering> {
        if __f.is_nan() {
            return None;
        }
        if __f == f64::INFINITY {
            return Some(Less);
        }
        if __f == f64::NEG_INFINITY {
            return Some(Greater);
        }
        // 2^127: first f64 above every i128.
        if __f >= 170141183460469231731687303715884105728.0 {
            return Some(Less);
        }
        if __f < -170141183460469231731687303715884105728.0 {
            return Some(Greater);
        }
        let __fi = __f as i128;
        match __i.cmp(&__fi) {
            Equal => {
                if __f == __fi as f64 {
                    Some(Equal)
                } else if __f > 0.0 {
                    Some(Less)
                } else {
                    Some(Greater)
                }
            }
            __o => Some(__o),
        }
    };
    match (__a, __b) {
        (_, __XlatePyVal::Float(__f)) if __ai.is_some() => {
            __int_float(__ai.unwrap(), *__f)
        }
        (__XlatePyVal::Float(__f), _) if __bi.is_some() => {
            __int_float(__bi.unwrap(), *__f).map(|__o| __o.reverse())
        }
        (__XlatePyVal::Float(__x), __XlatePyVal::Float(__y)) => {
            __x.partial_cmp(__y)
        }
        _ => None,
    }
}
fn __xlate_py_compare(__op: &str, __a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    use std::cmp::Ordering::*;
    match __op {
        "==" => __xlate_py_eq(__a, __b),
        "!=" => !__xlate_py_eq(__a, __b),
        "in" => __xlate_py_contains(__b, __a),
        "not in" => !__xlate_py_contains(__b, __a),
        "is" => __xlate_py_is(__a, __b),
        "is not" => !__xlate_py_is(__a, __b),
        "<" | "<=" | ">" | ">=" => match __xlate_py_cmp(__a, __b) {
            Some(__o) => match __op {
                "<" => __o == Less,
                "<=" => __o != Greater,
                ">" => __o == Greater,
                _ => __o != Less,
            },
            None => {
                if __xlate_py_is_num(__a) && __xlate_py_is_num(__b) {
                    // NaN comparison is False, not an error.
                    false
                } else if matches!((__a, __b), (__XlatePyVal::Set(_), __XlatePyVal::Set(_))) {
                    // Set ordering is subset comparison.
                    let (__x, __y) = match (__a, __b) {
                        (__XlatePyVal::Set(__x), __XlatePyVal::Set(__y)) => (__x, __y),
                        _ => unreachable!(),
                    };
                    let __subset = __x.iter().all(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)));
                    let __superset = __y.iter().all(|__u| __x.iter().any(|__w| __xlate_py_eq(__u, __w)));
                    match __op {
                        "<=" => __subset,
                        "<" => __subset && !__superset,
                        ">=" => __superset,
                        _ => __superset && !__subset,
                    }
                } else {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "'{}' not supported between instances of '{}' and '{}'",
                            __op,
                            __xlate_py_type_name(__a),
                            __xlate_py_type_name(__b)
                        ),
                    )
                }
            }
        },
        _ => false,
    }
}
fn __xlate_py_is(__a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    // Identity is only modelled for the singletons; the
    // converter emits this only when one side is a singleton
    // literal, where identity and the checks below coincide.
    use __XlatePyVal::*;
    match (__a, __b) {
        (Null, Null) => true,
        (Bool(__x), Bool(__y)) => __x == __y,
        _ => false,
    }
}
fn __xlate_assert_fail(__long: bool, __standard: String, __msg: Option<String>) -> ! {
    let __text = match __msg {
        Some(__m) => {
            if __long && !__standard.is_empty() {
                format!("{} : {}", __standard, __m)
            } else {
                __m
            }
        }
        None => __standard,
    };
    __xlate_raise("AssertionError", __text)
}
fn __xlate_matching_blocks(__a: &[char], __b: &[char]) -> Vec<(usize, usize, usize)> {
    // difflib.SequenceMatcher matching blocks (gestalt), with
    // the autojunk heuristic for long sequences.
    use std::collections::{HashMap, HashSet};
    let mut __b2j: HashMap<char, Vec<usize>> = HashMap::new();
    for (__j, __c) in __b.iter().enumerate() {
        __b2j.entry(*__c).or_default().push(__j);
    }
    if __b.len() >= 200 {
        let __test = __b.len() / 100 + 1;
        __b2j.retain(|_, __idx| __idx.len() <= __test);
    }
    fn longest(
        __a: &[char],
        __b: &[char],
        __b2j: &std::collections::HashMap<char, Vec<usize>>,
        __alo: usize,
        __ahi: usize,
        __blo: usize,
        __bhi: usize,
    ) -> (usize, usize, usize) {
        let (mut __besti, mut __bestj, mut __bestsize) = (__alo, __blo, 0usize);
        let mut __j2len: std::collections::HashMap<usize, usize> =
            std::collections::HashMap::new();
        for __i in __alo..__ahi {
            let mut __newj2len: std::collections::HashMap<usize, usize> =
                std::collections::HashMap::new();
            if let Some(__js) = __b2j.get(&__a[__i]) {
                for &__j in __js {
                    if __j < __blo {
                        continue;
                    }
                    if __j >= __bhi {
                        break;
                    }
                    let __k = __j2len.get(&__j.wrapping_sub(1)).copied().unwrap_or(0) + 1;
                    __newj2len.insert(__j, __k);
                    if __k > __bestsize {
                        __besti = __i + 1 - __k;
                        __bestj = __j + 1 - __k;
                        __bestsize = __k;
                    }
                }
            }
            __j2len = __newj2len;
        }
        // Extend over junk-free equal elements (no junk set:
        // autojunk only removes popular elements from b2j, and
        // difflib still extends matches over them).
        while __besti > __alo
            && __bestj > __blo
            && __a[__besti - 1] == __b[__bestj - 1]
        {
            __besti -= 1;
            __bestj -= 1;
            __bestsize += 1;
        }
        while __besti + __bestsize < __ahi
            && __bestj + __bestsize < __bhi
            && __a[__besti + __bestsize] == __b[__bestj + __bestsize]
        {
            __bestsize += 1;
        }
        let _ = __b;
        (__besti, __bestj, __bestsize)
    }
    fn collect(
        __a: &[char],
        __b: &[char],
        __b2j: &std::collections::HashMap<char, Vec<usize>>,
        __alo: usize,
        __ahi: usize,
        __blo: usize,
        __bhi: usize,
        __out: &mut Vec<(usize, usize, usize)>,
    ) {
        let (__i, __j, __k) = longest(__a, __b, __b2j, __alo, __ahi, __blo, __bhi);
        if __k == 0 {
            return;
        }
        if __alo < __i && __blo < __j {
            collect(__a, __b, __b2j, __alo, __i, __blo, __j, __out);
        }
        __out.push((__i, __j, __k));
        if __i + __k < __ahi && __j + __k < __bhi {
            collect(__a, __b, __b2j, __i + __k, __ahi, __j + __k, __bhi, __out);
        }
    }
    let mut __blocks = Vec::new();
    collect(__a, __b, &__b2j, 0, __a.len(), 0, __b.len(), &mut __blocks);
    // Merge adjacent blocks.
    let mut __merged: Vec<(usize, usize, usize)> = Vec::new();
    for __blk in __blocks {
        if let Some(__last) = __merged.last_mut() {
            if __last.0 + __last.2 == __blk.0 && __last.1 + __last.2 == __blk.1 {
                __last.2 += __blk.2;
                continue;
            }
        }
        __merged.push(__blk);
    }
    let _: HashSet<char> = HashSet::new();
    __merged
}
fn __xlate_ndiff_pair(__a: &str, __b: &str) -> String {
    // difflib.ndiff([a], [b]) joined: caret marker lines only
    // when the SequenceMatcher ratio reaches 0.75 (batch23:
    // [1, True, 2.0] vs [1, 2] has no caret lines in CPython).
    let __ac: Vec<char> = __a.chars().collect();
    let __bc: Vec<char> = __b.chars().collect();
    let __blocks = __xlate_matching_blocks(&__ac, &__bc);
    let __matches: usize = __blocks.iter().map(|__blk| __blk.2).sum();
    let __ratio = if __ac.len() + __bc.len() == 0 {
        1.0
    } else {
        2.0 * __matches as f64 / (__ac.len() + __bc.len()) as f64
    };
    if __ratio < 0.75 {
        return format!("- {}\n+ {}", __a, __b);
    }
    let mut __ma = vec![' '; __ac.len()];
    let mut __mb = vec![' '; __bc.len()];
    let (mut __ai, mut __bi) = (0usize, 0usize);
    let mut __mark = |__ai: usize,
                      __aj: usize,
                      __bi: usize,
                      __bj: usize,
                      __ma: &mut Vec<char>,
                      __mb: &mut Vec<char>| {
        if __ai < __aj && __bi < __bj {
            for __x in __ma.iter_mut().take(__aj).skip(__ai) {
                *__x = '^';
            }
            for __x in __mb.iter_mut().take(__bj).skip(__bi) {
                *__x = '^';
            }
        } else if __ai < __aj {
            for __x in __ma.iter_mut().take(__aj).skip(__ai) {
                *__x = '-';
            }
        } else if __bi < __bj {
            for __x in __mb.iter_mut().take(__bj).skip(__bi) {
                *__x = '+';
            }
        }
    };
    for &(__i, __j, __k) in &__blocks {
        __mark(__ai, __i, __bi, __j, &mut __ma, &mut __mb);
        __ai = __i + __k;
        __bi = __j + __k;
    }
    __mark(__ai, __ac.len(), __bi, __bc.len(), &mut __ma, &mut __mb);
    let __trim = |__m: &[char]| -> String {
        let __s: String = __m.iter().collect();
        __s.trim_end().to_string()
    };
    let __sa = __trim(&__ma);
    let __sb = __trim(&__mb);
    let mut __out = format!("- {}", __a);
    if !__sa.trim().is_empty() {
        __out.push_str(&format!("\n? {}\n", __sa));
    }
    __out.push_str(&format!("\n+ {}", __b));
    if !__sb.trim().is_empty() {
        __out.push_str(&format!("\n? {}\n", __sb));
    }
    __out
}
fn __xlate_eq_standard_msg(__a: &__XlatePyVal, __b: &__XlatePyVal) -> String {
    use __XlatePyVal::*;
    let __ra = __xlate_py_repr(__a);
    let __rb = __xlate_py_repr(__b);
    match (__a, __b) {
        (Str(__x), Str(__y)) => {
            if __x.contains('\n') || __y.contains('\n') {
                let __xl: Vec<&str> = __x.split('\n').collect();
                let __yl: Vec<&str> = __y.split('\n').collect();
                // LCS line diff in ndiff notation (partial: difflib
                // may choose a different alignment on repeats).
                let __n = __xl.len();
                let __m = __yl.len();
                let mut __dp = vec![vec![0usize; __m + 1]; __n + 1];
                for __i in (0..__n).rev() {
                    for __j in (0..__m).rev() {
                        __dp[__i][__j] = if __xl[__i] == __yl[__j] {
                            __dp[__i + 1][__j + 1] + 1
                        } else {
                            __dp[__i + 1][__j].max(__dp[__i][__j + 1])
                        };
                    }
                }
                let mut __out = format!("{} != {}\n", __ra, __rb);
                let (mut __i, mut __j) = (0, 0);
                while __i < __n && __j < __m {
                    if __xl[__i] == __yl[__j] {
                        __out.push_str(&format!("  {}\n", __xl[__i]));
                        __i += 1;
                        __j += 1;
                    } else if __dp[__i + 1][__j] >= __dp[__i][__j + 1] {
                        __out.push_str(&format!("- {}\n", __xl[__i]));
                        __i += 1;
                    } else {
                        __out.push_str(&format!("+ {}\n", __yl[__j]));
                        __j += 1;
                    }
                }
                while __i < __n {
                    __out.push_str(&format!("- {}\n", __xl[__i]));
                    __i += 1;
                }
                while __j < __m {
                    __out.push_str(&format!("+ {}\n", __yl[__j]));
                    __j += 1;
                }
                __out
            } else {
                format!("{} != {}\n- {}\n+ {}\n", __ra, __rb, __x, __y)
            }
        }
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            let __kind = if matches!(__a, List(_)) { "Lists" } else { "Tuples" };
            let __singular = if matches!(__a, List(_)) { "list" } else { "tuple" };
            let mut __out = format!("{} differ: {} != {}\n", __kind, __ra, __rb);
            let __min = __x.len().min(__y.len());
            let mut __first: Option<usize> = None;
            for __i in 0..__min {
                if !__xlate_py_eq(&__x[__i], &__y[__i]) {
                    __first = Some(__i);
                    break;
                }
            }
            if let Some(__i) = __first {
                __out.push_str(&format!(
                    "\nFirst differing element {}:\n{}\n{}\n",
                    __i,
                    __xlate_py_repr(&__x[__i]),
                    __xlate_py_repr(&__y[__i])
                ));
            }
            if __x.len() > __y.len() {
                __out.push_str(&format!(
                    "\nFirst {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __x.len() - __y.len(),
                    __y.len(),
                    __xlate_py_repr(&__x[__y.len()])
                ));
            } else if __y.len() > __x.len() {
                __out.push_str(&format!(
                    "\nSecond {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __y.len() - __x.len(),
                    __x.len(),
                    __xlate_py_repr(&__y[__x.len()])
                ));
            }
            __out.push_str(&format!("\n{}", __xlate_ndiff_pair(&__ra, &__rb)));
            __out
        }
        (Dict(_), Dict(_)) => {
            format!("{} != {}\n{}", __ra, __rb, __xlate_ndiff_pair(&__ra, &__rb))
        }
        (Set(__x), Set(__y)) => {
            let __only_a: Vec<String> = __x.iter().filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w))).map(__xlate_py_repr).collect();
            let __only_b: Vec<String> = __y.iter().filter(|__u| !__x.iter().any(|__w| __xlate_py_eq(__u, __w))).map(__xlate_py_repr).collect();
            let mut __parts = Vec::new();
            if !__only_a.is_empty() {
                __parts.push(format!("Items in the first set but not the second:\n{}", __only_a.join("\n")));
            }
            if !__only_b.is_empty() {
                __parts.push(format!("Items in the second set but not the first:\n{}", __only_b.join("\n")));
            }
            __parts.join("\n")
        }
        _ => format!("{} != {}", __ra, __rb),
    }
}
fn __xlate_assert_eq(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_eq(&__a, &__b) {
        let __standard = __xlate_eq_standard_msg(&__a, &__b);
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_ne(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_eq(&__a, &__b) {
        __xlate_assert_fail(__long, format!("{} == {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)), __msg);
    }
}
fn __xlate_assert_true(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_truthy(&__v) {
        __xlate_assert_fail(__long, format!("{} is not true", __xlate_py_repr(&__v)), __msg);
    }
}
fn __xlate_assert_false(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_truthy(&__v) {
        __xlate_assert_fail(__long, format!("{} is not false", __xlate_py_repr(&__v)), __msg);
    }
}
fn __xlate_py_contains(__container: &__XlatePyVal, __member: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    match __container {
        Str(__s) => match __member {
            Str(__m) => __s.contains(__m.as_str()),
            _ => __xlate_raise("TypeError", format!("'in <string>' requires string as left operand, not {}", __xlate_py_type_name(__member))),
        },
        Bytes(__b) => match __member {
            Bytes(__m) => {
                if __m.is_empty() { true }
                else { __b.windows(__m.len()).any(|__w| __w == __m.as_slice()) }
            }
            Int(__n) => __n >= &0 && __n <= &255 && __b.contains(&(*__n as u8)),
            _ => __xlate_raise("TypeError", format!("a bytes-like object is required, not '{}'", __xlate_py_type_name(__member))),
        },
        List(__xs) | Tuple(__xs) | Set(__xs) => __xs.iter().any(|__x| __xlate_py_eq(__x, __member)),
        Dict(__pairs) => __pairs.iter().any(|(__k, _)| __xlate_py_eq(__k, __member)),
        _ => __xlate_raise("TypeError", format!("argument of type '{}' is not iterable", __xlate_py_type_name(__container))),
    }
}
fn __xlate_assert_in(__member: __XlatePyVal, __container: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(__long, format!("{} not found in {}", __xlate_py_repr(&__member), __xlate_py_repr(&__container)), __msg);
    }
}
fn __xlate_assert_not_in(__member: __XlatePyVal, __container: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(__long, format!("{} unexpectedly found in {}", __xlate_py_repr(&__member), __xlate_py_repr(&__container)), __msg);
    }
}
fn __xlate_assert_cmp(__a: __XlatePyVal, __b: __XlatePyVal, __op: &str, __long: bool, __msg: Option<String>) {
    let __ord = match __xlate_py_cmp(&__a, &__b) {
        Some(__o) => __o,
        None => {
            if __xlate_py_is_num(&__a) && __xlate_py_is_num(&__b) {
                // NaN: every ordering comparison is False, so
                // the assertion fails (CPython unittest checks
                // `if not first > second`).
                let __phrase = match __op {
                    "greater" => "not greater than",
                    "greater_equal" => "not greater than or equal to",
                    "less" => "not less than",
                    _ => "not less than or equal to",
                };
                __xlate_assert_fail(__long, format!("{} {} {}", __xlate_py_repr(&__a), __phrase, __xlate_py_repr(&__b)), __msg);
            }
            if matches!((&__a, &__b), (__XlatePyVal::Set(_), __XlatePyVal::Set(_))) {
                // Set ordering is subset comparison; neither
                // subset nor superset may hold.
                let __ok = __xlate_py_compare(
                    match __op {
                        "greater" => ">",
                        "greater_equal" => ">=",
                        "less" => "<",
                        _ => "<=",
                    },
                    &__a,
                    &__b,
                );
                if !__ok {
                    let __phrase = match __op {
                        "greater" => "not greater than",
                        "greater_equal" => "not greater than or equal to",
                        "less" => "not less than",
                        _ => "not less than or equal to",
                    };
                    __xlate_assert_fail(__long, format!("{} {} {}", __xlate_py_repr(&__a), __phrase, __xlate_py_repr(&__b)), __msg);
                }
                return;
            }
            let __sym = match __op { "greater" => ">", "greater_equal" => ">=", "less" => "<", _ => "<=" };
            __xlate_raise("TypeError", format!("'{}' not supported between instances of '{}' and '{}'", __sym, __xlate_py_type_name(&__a), __xlate_py_type_name(&__b)));
        }
    };
    use std::cmp::Ordering::*;
    let (__ok, __phrase) = match __op {
        "greater" => (__ord == Greater, "not greater than"),
        "greater_equal" => (__ord != Less, "not greater than or equal to"),
        "less" => (__ord == Less, "not less than"),
        _ => (__ord != Greater, "not less than or equal to"),
    };
    if !__ok {
        __xlate_assert_fail(__long, format!("{} {} {}", __xlate_py_repr(&__a), __phrase, __xlate_py_repr(&__b)), __msg);
    }
}
fn __xlate_assert_is_instance(__v: __XlatePyVal, __types: &[&str], __negate: bool, __long: bool, __msg: Option<String>) {
    let __actual = __xlate_py_type_name(&__v);
    let __bases: Vec<String> = match &__v {
        __XlatePyVal::Object(_, _, _, __b) => __b.clone(),
        _ => Vec::new(),
    };
    let __matches = |__expected: &str| -> bool {
        if __expected == "object" { return true; }
        if __expected == __actual { return true; }
        if __bases.iter().any(|__b| __b == __expected) { return true; }
        match (__actual.as_str(), __expected) {
            ("bool", "int") => true,
            ("PosixPath", "Path" | "PurePath" | "PurePosixPath") => true,
            _ => false,
        }
    };
    let __is = __types.iter().any(|__t| __matches(__t));
    let __class_repr = if __types.len() == 1 {
        format!("<class '{}'>", __types[0])
    } else {
        format!("({})", __types.iter().map(|__t| format!("<class '{}'>", __t)).collect::<Vec<_>>().join(", "))
    };
    if __is == __negate {
        let __standard = if __negate {
            format!("{} is an instance of {}", __xlate_py_repr(&__v), __class_repr)
        } else {
            format!("{} is not an instance of {}", __xlate_py_repr(&__v), __class_repr)
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_almost_eq(__a: __XlatePyVal, __b: __XlatePyVal, __places: Option<i64>, __delta: Option<f64>, __negate: bool, __long: bool, __msg: Option<String>) {
    let (__x, __y) = match (__xlate_py_num(&__a), __xlate_py_num(&__b)) {
        (Some(__x), Some(__y)) => (__x, __y),
        _ => __xlate_raise("TypeError", "assertAlmostEqual requires numeric arguments".to_string()),
    };
    let __diff = (__x - __y).abs();
    if let Some(__d) = __delta {
        let __ok = if __negate { __diff > __d } else { __diff <= __d };
        if !__ok {
            let __standard = if __negate {
                format!("{} == {} within {} delta ({} difference)", __xlate_py_repr(&__a), __xlate_py_repr(&__b), __xlate_py_float_repr(__d), __xlate_py_float_repr(__diff))
            } else {
                format!("{} != {} within {} delta ({} difference)", __xlate_py_repr(&__a), __xlate_py_repr(&__b), __xlate_py_float_repr(__d), __xlate_py_float_repr(__diff))
            };
            __xlate_assert_fail(__long, __standard, __msg);
        }
        return;
    }
    let __places = __places.unwrap_or(7);
    let __factor = 10f64.powi(__places as i32);
    let __rounded = (__diff * __factor).round() / __factor;
    let __ok = if __negate { __rounded != 0.0 } else { __rounded == 0.0 };
    if !__ok {
        let __standard = if __negate {
            format!("{} == {} within {} places", __xlate_py_repr(&__a), __xlate_py_repr(&__b), __places)
        } else {
            format!("{} != {} within {} places ({} difference)", __xlate_py_repr(&__a), __xlate_py_repr(&__b), __places, __xlate_py_float_repr(__diff))
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_regex(__text: String, __pattern: String, __negate: bool, __long: bool, __msg: Option<String>) {
    let __re = match regex::Regex::new(&__pattern) {
        Ok(__r) => __r,
        Err(__e) => __xlate_raise("error", format!("{}", __e)),
    };
    match __re.find(&__text) {
        Some(__m) => {
            if __negate {
                __xlate_assert_fail(__long, format!("Regex matched: {} matches {} in {}", __xlate_py_str_repr(&__pattern), __xlate_py_str_repr(__m.as_str()), __xlate_py_str_repr(&__text)), __msg);
            }
        }
        None => {
            if !__negate {
                __xlate_assert_fail(__long, format!("Regex didn't match: {} not found in {}", __xlate_py_str_repr(&__pattern), __xlate_py_str_repr(&__text)), __msg);
            }
        }
    }
}
fn __xlate_exc_payload(__payload: Box<dyn std::any::Any + Send>) -> (String, String) {
    if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
        let __kind = __e.kind.split('|').next().unwrap_or("Exception").to_string();
        return (__kind, __e.msg.clone());
    }
    if let Some(__s) = __payload.downcast_ref::<&str>() {
        return ("RuntimeError".to_string(), __s.to_string());
    }
    if let Some(__s) = __payload.downcast_ref::<String>() {
        let __kind = if __s.starts_with("index out of bounds") {
            "IndexError"
        } else if __s.starts_with("attempt to divide by zero") {
            "ZeroDivisionError"
        } else {
            "RuntimeError"
        };
        return (__kind.to_string(), __s.clone());
    }
    ("RuntimeError".to_string(), "unknown panic".to_string())
}
fn __xlate_catch<F: FnOnce()>(__f: F) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(__f)) {
        Ok(()) => Ok(()),
        Err(__payload) => Err(__xlate_exc_payload(__payload)),
    }
}
async fn __xlate_ut_catch_future<F: std::future::Future<Output = ()>>(__f: F) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(())) => std::task::Poll::Ready(Ok(())),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__xlate_exc_payload(__payload))),
        }
    }).await
}
fn __xlate_skip(__reason: String) -> ! {
    __xlate_raise("__XlateSkipTest", __reason)
}
fn __xlate_is_skip(__kind: &str) -> bool {
    __kind == "__XlateSkipTest" || __kind == "SkipTest"
}
fn __xlate_exc_body(__kind: &str, __msg: &str) -> String {
    // Partial traceback: header and final line match CPython, the
    // frame list is not reproduced.
    if __msg.is_empty() {
        format!("Traceback (most recent call last):\n{}: \n", __kind)
    } else {
        format!("Traceback (most recent call last):\n{}: {}\n", __kind, __msg)
    }
}
#[allow(dead_code)]
struct __XlateTestResult {
    verbosity: i64,
    failfast: bool,
    tests_run: i64,
    failures: Vec<(String, String)>,
    errors: Vec<(String, String)>,
    skipped: i64,
    expected_failures: i64,
    unexpected: Vec<String>,
    start: std::time::Instant,
}
impl __XlateTestResult {
    fn new(__opts: &__XlateTestOpts) -> Self {
        Self {
            verbosity: __opts.verbosity,
            failfast: __opts.failfast,
            tests_run: 0,
            failures: Vec::new(),
            errors: Vec::new(),
            skipped: 0,
            expected_failures: 0,
            unexpected: Vec::new(),
            start: std::time::Instant::now(),
        }
    }
    fn should_stop(&self) -> bool {
        self.failfast && (!self.failures.is_empty() || !self.errors.is_empty() || !self.unexpected.is_empty())
    }
    fn start_test(&self, __display: &str) {
        use std::io::Write;
        if self.verbosity > 1 {
            eprint!("{} ... ", __display);
            let _ = std::io::stderr().flush();
        }
    }
    fn dot(&self, __ch: char) {
        use std::io::Write;
        if self.verbosity == 1 {
            eprint!("{}", __ch);
            let _ = std::io::stderr().flush();
        }
    }
    fn verbose_word(&self, __word: &str) {
        if self.verbosity > 1 {
            eprintln!("{}", __word);
        }
    }
    // outcome: ok | fail | error | skip | xfail | xpass
    fn finish_test(&mut self, __display: &str, __id: &str, __outcome: &str, __body: &str, __skip_reason: &str, __sub_failures: &[(String, String, String)], __extra: &[(String, String, String)]) {
        self.tests_run += 1;
        let mut __sub_failed = false;
        for (__label, __kind, __msg) in __sub_failures {
            __sub_failed = true;
            let __header = if __label.is_empty() {
                __display.to_string()
            } else {
                format!("{} ({})", __display, __label)
            };
            self.failures.push((__header, __xlate_exc_body(__kind, __msg)));
        }
        // CPython: a passing / expected-failure / unexpected-success
        // outcome is suppressed when tearDown or cleanups error;
        // other outcomes are reported alongside the extra outcomes.
        let __suppress_main = (__outcome == "ok" && !__sub_failed && !__extra.is_empty())
            || ((__outcome == "xfail" || __outcome == "xpass")
                && __extra.iter().any(|(__k, _, _)| __k == "error"));
        if !__suppress_main {
        match __outcome {
            "ok" => {
                if __sub_failed {
                    for _ in __sub_failures {
                        self.dot('F');
                    }
                    if self.verbosity > 1 {
                        eprintln!();
                        for (__label, _, _) in __sub_failures {
                            if __label.is_empty() {
                                eprintln!("  {} ... FAIL", __display);
                            } else {
                                eprintln!("  {} ({}) ... FAIL", __display, __label);
                            }
                        }
                    }
                } else {
                    self.dot('.');
                    self.verbose_word("ok");
                }
            }
            "fail" => {
                self.dot('F');
                self.verbose_word("FAIL");
                self.failures.push((__display.to_string(), __body.to_string()));
            }
            "error" => {
                self.dot('E');
                self.verbose_word("ERROR");
                self.errors.push((__display.to_string(), __body.to_string()));
            }
            "skip" => {
                self.dot('s');
                self.skipped += 1;
                if self.verbosity > 1 {
                    eprintln!("skipped {}", __xlate_py_str_repr(__skip_reason));
                }
            }
            "xfail" => {
                self.dot('x');
                self.expected_failures += 1;
                self.verbose_word("expected failure");
            }
            "xpass" => {
                self.dot('u');
                self.verbose_word("unexpected success");
                self.unexpected.push(__display.to_string());
            }
            _ => {}
        }
        }
        for (__i, (__kind, __ebody, __ereason)) in __extra.iter().enumerate() {
            let __word = match __kind.as_str() {
                "error" => {
                    self.dot('E');
                    self.errors.push((__display.to_string(), __ebody.clone()));
                    "ERROR".to_string()
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    format!("skipped {}", __xlate_py_str_repr(__ereason))
                }
                _ => continue,
            };
            if self.verbosity > 1 {
                if __i == 0 && __suppress_main {
                    eprintln!("{}", __word);
                } else {
                    eprintln!("{} ... {}", __display, __word);
                }
            }
        }
        let _ = __id;
    }
    fn class_error(&mut self, __display: &str, __kind: &str, __msg: &str) {
        if __xlate_is_skip(__kind) {
            self.skipped += 1;
            if self.verbosity > 1 {
                eprintln!("{} ... skipped {}", __display, __xlate_py_str_repr(__msg));
            } else {
                self.dot('s');
            }
            return;
        }
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors.push((__display.to_string(), __xlate_exc_body(__kind, __msg)));
    }
    fn failed_test(&mut self, __name: &str, __module: &str) {
        self.tests_run += 1;
        let __display = format!("{} (unittest.loader._FailedTest.{})", __name, __name);
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors.push((
            __display,
            format!("AttributeError: module '{}' has no attribute '{}'\n", __module, __name),
        ));
    }
    fn summary(&mut self) -> bool {
        let __elapsed = self.start.elapsed().as_secs_f64();
        if self.verbosity >= 1 {
            eprintln!();
        }
        for (__title, __list) in [("ERROR", &self.errors), ("FAIL", &self.failures)] {
            for (__header, __body) in __list.iter() {
                eprintln!("{}", "=".repeat(70));
                eprintln!("{}: {}", __title, __header);
                eprintln!("{}", "-".repeat(70));
                eprint!("{}", __body);
                if !__body.ends_with('\n') {
                    eprintln!();
                }
                eprintln!();
            }
        }
        for __header in &self.unexpected {
            eprintln!("{}", "=".repeat(70));
            eprintln!("UNEXPECTED SUCCESS: {}", __header);
        }
        eprintln!("{}", "-".repeat(70));
        eprintln!(
            "Ran {} test{} in {:.3}s",
            self.tests_run,
            if self.tests_run == 1 { "" } else { "s" },
            __elapsed
        );
        eprintln!();
        let __no_tests = self.tests_run == 0 && self.skipped == 0
            && self.failures.is_empty() && self.errors.is_empty()
            && self.unexpected.is_empty();
        let __success = !__no_tests && self.failures.is_empty() && self.errors.is_empty() && self.unexpected.is_empty();
        let mut __infos: Vec<String> = Vec::new();
        if !self.failures.is_empty() {
            __infos.push(format!("failures={}", self.failures.len()));
        }
        if !self.errors.is_empty() {
            __infos.push(format!("errors={}", self.errors.len()));
        }
        if self.skipped > 0 {
            __infos.push(format!("skipped={}", self.skipped));
        }
        if self.expected_failures > 0 {
            __infos.push(format!("expected failures={}", self.expected_failures));
        }
        if !self.unexpected.is_empty() {
            __infos.push(format!("unexpected successes={}", self.unexpected.len()));
        }
        if __no_tests {
            eprintln!("NO TESTS RAN");
        } else if __success {
            if __infos.is_empty() {
                eprintln!("OK");
            } else {
                eprintln!("OK ({})", __infos.join(", "));
            }
        } else {
            eprintln!("FAILED ({})", __infos.join(", "));
        }
        __success
    }
}
fn __xlate_test_usage(__prog: &str) -> String {
    format!(
        "usage: {0} [-h] [-v] [-q] [--locals] [--durations N] [-f] [-c] [-b]\n                 [-k TESTNAMEPATTERNS]\n                 [tests ...]\n",
        __prog
    )
}
fn __xlate_parse_test_argv(__argv: Option<Vec<String>>, __verbosity: Option<i64>, __failfast: Option<bool>, __buffer: Option<bool>) -> __XlateTestOpts {
    let __raw: Vec<String> = match __argv {
        Some(__a) => __a,
        None => std::env::args().collect(),
    };
    let __prog_full = __raw.first().cloned().unwrap_or_else(|| "unittest".to_string());
    let __prog = __prog_full.rsplit('/').next().unwrap_or(&__prog_full).to_string();
    let mut __opts = __XlateTestOpts {
        verbosity: __verbosity.unwrap_or(1),
        failfast: __failfast.unwrap_or(false),
        buffer: __buffer.unwrap_or(false),
        names: Vec::new(),
        patterns: Vec::new(),
    };
    let mut __verbose = false;
    let mut __quiet = false;
    let mut __i = 1;
    let mut __positional_only = false;
    while __i < __raw.len() {
        let __arg = __raw[__i].clone();
        __i += 1;
        if __positional_only || !__arg.starts_with('-') || __arg == "-" {
            __opts.names.push(__arg);
            continue;
        }
        if __arg == "--" {
            __positional_only = true;
            continue;
        }
        if let Some(__long) = __arg.strip_prefix("--") {
            let (__name, __value) = match __long.split_once('=') {
                Some((__n, __v)) => (__n, Some(__v.to_string())),
                None => (__long, None),
            };
            match __name {
                "help" => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                "verbose" => __verbose = true,
                "quiet" => __quiet = true,
                "failfast" => __opts.failfast = true,
                "catch" => {}
                "buffer" => __opts.buffer = true,
                "locals" => {}
                "durations" => {
                    if __value.is_none() {
                        __i += 1;
                    }
                }
                _ => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: {}", __prog, __arg);
                    std::process::exit(2);
                }
            }
            continue;
        }
        // short options, possibly combined
        let __chars: Vec<char> = __arg[1..].chars().collect();
        let mut __j = 0;
        while __j < __chars.len() {
            match __chars[__j] {
                'h' => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                'v' => __verbose = true,
                'q' => __quiet = true,
                'f' => __opts.failfast = true,
                'c' => {}
                'b' => __opts.buffer = true,
                'k' => {
                    let __rest: String = __chars[__j + 1..].iter().collect();
                    if !__rest.is_empty() {
                        __opts.patterns.push(__rest);
                    } else if __i < __raw.len() {
                        __opts.patterns.push(__raw[__i].clone());
                        __i += 1;
                    } else {
                        eprint!("{}", __xlate_test_usage(&__prog));
                        eprintln!("{}: error: argument -k: expected one argument", __prog);
                        std::process::exit(2);
                    }
                    break;
                }
                __other => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: -{}", __prog, __other);
                    std::process::exit(2);
                }
            }
            __j += 1;
        }
    }
    if __verbose {
        __opts.verbosity = 2;
    }
    if __quiet {
        __opts.verbosity = 0;
    }
    __opts
}
fn __xlate_fnmatch(__pattern: &str, __text: &str) -> bool {
    // Minimal fnmatch: * and ? wildcards.
    let __p: Vec<char> = __pattern.chars().collect();
    let __t: Vec<char> = __text.chars().collect();
    fn __m(__p: &[char], __t: &[char]) -> bool {
        if __p.is_empty() {
            return __t.is_empty();
        }
        match __p[0] {
            '*' => {
                for __k in 0..=__t.len() {
                    if __m(&__p[1..], &__t[__k..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__t.is_empty() && __m(&__p[1..], &__t[1..]),
            __c => !__t.is_empty() && __t[0] == __c && __m(&__p[1..], &__t[1..]),
        }
    }
    __m(&__p, &__t)
}
fn __xlate_test_selected(__opts: &__XlateTestOpts, __module: &str, __class: &str, __method: &str) -> bool {
    let __id = format!("{}.{}.{}", __module, __class, __method);
    if !__opts.patterns.is_empty()
        && !__opts.patterns.iter().any(|__p| __id.contains(__p.as_str()) || __xlate_fnmatch(__p, &__id))
    {
        return false;
    }
    if __opts.names.is_empty() {
        return true;
    }
    __opts.names.iter().any(|__name| {
        __name == __module
            || __name == __class
            || __name == &format!("{}.{}", __module, __class)
            || __name == &format!("{}.{}", __class, __method)
            || __name == &__id
    })
}
fn __xlate_test_name_known(__opts: &__XlateTestOpts, __name: &str, __module: &str, __classes: &[(&str, &[&str])]) -> bool {
    if __name == __module {
        return true;
    }
    for (__class, __methods) in __classes {
        if __name == *__class || __name == format!("{}.{}", __module, __class) {
            return true;
        }
        for __method in __methods.iter() {
            if __name == format!("{}.{}", __class, __method)
                || __name == format!("{}.{}.{}", __module, __class, __method)
            {
                return true;
            }
        }
    }
    let _ = __opts;
    false
}
thread_local! {
    static __XLATE_WARN_CAPTURES: std::cell::RefCell<Vec<Vec<__XlateWarning>>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn __xlate_warn(__category: &str, __message: String) {
    let __warning = __XlateWarning { message: __message, category: __category.to_string() };
    let __captured = __XLATE_WARN_CAPTURES.with(|__caps| {
        let mut __caps = __caps.borrow_mut();
        if let Some(__top) = __caps.last_mut() {
            __top.push(__warning.clone());
            true
        } else {
            false
        }
    });
    if !__captured {
        eprintln!("{}: {}", __warning.category, __warning.message);
    }
}
fn __xlate_warn_capture_begin() {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().push(Vec::new()));
}
fn __xlate_warn_capture_end() -> Vec<__XlateWarning> {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().pop().unwrap_or_default())
}
fn __xlate_warning_matches(__actual: &str, __expected: &str) -> bool {
    __actual == __expected || __expected == "Warning" || __expected == "Exception"
}
fn __xlate_check_raises(__res: Result<(), (String, String)>, __match: &str, __display: &str, __regex: Option<String>, __long: bool, __msg: Option<String>) -> __XlateExcContext {
    match __res {
        Ok(()) => {
            __xlate_assert_fail(__long, format!("{} not raised", __display), __msg);
        }
        Err((__kind, __text)) => {
            let __exc = __XlateExc { kind: __kind.clone(), msg: __text.clone() };
            if !__xlate_exc_matches(&__exc, __match) {
                __xlate_raise(&__kind, __text);
            }
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__text) {
                    __xlate_assert_fail(__long, format!("{:?} does not match {:?}", __pattern, __text), __msg);
                }
            }
            __XlateExcContext { exception: __XlateRaisedExc { kind: __kind, msg: __text } }
        }
    }
}
fn __xlate_check_logs(__res: Result<(), (String, String)>, __records: Vec<(i64, String, String)>, __target_name: String, __level: i64, __no_logs: bool, __long: bool) -> __XlateLogsContext {
    if let Err((__kind, __msg)) = __res {
        __xlate_raise(&__kind, __msg);
    }
    let __output: Vec<String> = __records.iter().map(|(__lvl, __name, __msg)| format!("{}:{}:{}", __xlate_log_level_name(*__lvl), __name, __msg)).collect();
    if __no_logs {
        if !__records.is_empty() {
            __xlate_assert_fail(__long, format!("Unexpected logs found: [{}]", __output.iter().map(|__s| __xlate_py_str_repr(__s)).collect::<Vec<_>>().join(", ")), None);
        }
    } else if __records.is_empty() {
        __xlate_assert_fail(__long, format!("no logs of level {} or higher triggered on {}", __xlate_log_level_name(__level), __target_name), None);
    }
    __XlateLogsContext {
        output: __output,
        records: __records.into_iter().map(|(__lvl, __name, __msg)| __XlateLogRecord { levelno: __lvl, levelname: __xlate_log_level_name(__lvl), name: __name, msg: __msg }).collect(),
    }
}
fn __xlate_check_warns(__res: Result<(), (String, String)>, __warnings: Vec<__XlateWarning>, __expected: &str, __regex: Option<String>, __long: bool, __msg: Option<String>) -> __XlateWarnContext {
    if let Err((__kind, __text)) = __res {
        __xlate_raise(&__kind, __text);
    }
    let __found = __warnings.iter().find(|__w| __xlate_warning_matches(&__w.category, __expected));
    match __found {
        None => {
            __xlate_assert_fail(__long, format!("{} not triggered", __expected), __msg);
        }
        Some(__w) => {
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__w.message) {
                    __xlate_assert_fail(__long, format!("{:?} does not match {:?}", __pattern, __w.message), __msg);
                }
            }
            __XlateWarnContext { warning: __w.clone(), filename: String::new(), lineno: 0 }
        }
    }
}

fn __xlate_assert_count_eq(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    let __xs = match &__a {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s.chars().map(|__c| __XlatePyVal::Str(__c.to_string())).collect(),
        _ => vec![__a.clone()],
    };
    let __ys = match &__b {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s.chars().map(|__c| __XlatePyVal::Str(__c.to_string())).collect(),
        _ => vec![__b.clone()],
    };
    let mut __distinct: Vec<__XlatePyVal> = Vec::new();
    for __x in __xs.iter().chain(__ys.iter()) {
        if !__distinct.iter().any(|__d| __xlate_py_eq(__d, __x)) {
            __distinct.push(__x.clone());
        }
    }
    let mut __lines: Vec<String> = Vec::new();
    for __d in &__distinct {
        let __c1 = __xs.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        let __c2 = __ys.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        if __c1 != __c2 {
            __lines.push(format!("First has {}, Second has {}:  {}", __c1, __c2, __xlate_py_repr(__d)));
        }
    }
    if !__lines.is_empty() {
        __xlate_assert_fail(__long, format!("Element counts were not equal:\n{}", __lines.join("\n")), __msg);
    }
}
// ---- unittest.mock runtime (batch25) ----
// A mock is a shared handle (Rc<RefCell<..>>): clones alias the
// same object, as Python references do.  Child attributes are
// created once and cached (mock.foo is mock.foo), calls and
// awaits are recorded separately (AsyncMock records the call at
// call time and the await when the returned coroutine is
// awaited), and assertion messages mirror CPython 3.12
// unittest.mock wording.
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateCall {
    args: Vec<__XlatePyVal>,
    kwargs: Vec<(String, __XlatePyVal)>,
    is_none: bool,
}
impl __XlateCall {
    fn new(args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) -> Self {
        Self { args, kwargs, is_none: false }
    }
    fn none() -> Self {
        Self { args: Vec::new(), kwargs: Vec::new(), is_none: true }
    }
    fn repr_named(&self, __name: &str) -> String {
        let mut __parts: Vec<String> = self.args.iter().map(__xlate_py_repr).collect();
        for (__k, __v) in &self.kwargs {
            __parts.push(format!("{}={}", __k, __xlate_py_repr(__v)));
        }
        format!("{}({})", __name, __parts.join(", "))
    }
    fn repr(&self) -> String {
        self.repr_named("call")
    }
    fn matches(&self, __other: &__XlateCall) -> bool {
        !self.is_none
            && !__other.is_none
            && self.args.len() == __other.args.len()
            && self.args.iter().zip(__other.args.iter()).all(|(__a, __b)| __xlate_py_eq(__a, __b))
            && self.kwargs.len() == __other.kwargs.len()
            && self.kwargs.iter().all(|(__k, __v)| {
                __other.kwargs.iter().any(|(__k2, __v2)| __k == __k2 && __xlate_py_eq(__v, __v2))
            })
    }
    fn args_pyval(&self) -> __XlatePyVal {
        if self.is_none {
            __xlate_raise("AttributeError", "'NoneType' object has no attribute 'args'".to_string());
        }
        __XlatePyVal::Tuple(self.args.clone())
    }
    fn kwargs_pyval(&self) -> __XlatePyVal {
        if self.is_none {
            __xlate_raise("AttributeError", "'NoneType' object has no attribute 'kwargs'".to_string());
        }
        __XlatePyVal::Dict(
            self.kwargs.iter().map(|(__k, __v)| (__XlatePyVal::Str(__k.clone()), __v.clone())).collect(),
        )
    }
    fn pyval(&self) -> __XlatePyVal {
        if self.is_none {
            __XlatePyVal::Null
        } else {
            __XlatePyVal::Repr(self.repr(), "_Call".to_string())
        }
    }
}
impl std::fmt::Display for __XlateCall {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_none {
            write!(__f, "None")
        } else {
            write!(__f, "{}", self.repr())
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlateMockRet {
    Py(__XlatePyVal),
    Mock(__XlateMock),
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlateMockSideItem {
    Py(__XlatePyVal),
    Mock(__XlateMock),
    Exc(String, String),
    Default,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlateMockSide {
    Exc(String, String),
    List(Vec<__XlateMockSideItem>),
}
#[allow(dead_code)]
struct __XlateMockInner {
    kind: String,
    name: String,
    mock_name: String,
    parent: Option<__XlateMock>,
    attrs: std::collections::HashMap<String, __XlateMock>,
    values: std::collections::HashMap<String, __XlatePyVal>,
    return_val: Option<__XlateMockRet>,
    side: Option<__XlateMockSide>,
    calls: Vec<__XlateCall>,
    awaits: Vec<__XlateCall>,
    mock_calls: Vec<String>,
    payload: Option<__XlatePyVal>,
    pending: Option<(__XlateMock, __XlateCall)>,
    awaited_done: bool,
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateMock {
    inner: std::rc::Rc<std::cell::RefCell<__XlateMockInner>>,
}
impl std::fmt::Debug for __XlateMock {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_repr())
    }
}
impl std::fmt::Display for __XlateMock {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __payload = self.inner.borrow().payload.clone();
        match __payload {
            Some(__v) => write!(__f, "{}", __xlate_py_str(&__v)),
            None => write!(__f, "{}", self.py_repr()),
        }
    }
}
impl serde::Serialize for __XlateMock {
    fn serialize<S: serde::Serializer>(&self, __s: S) -> Result<S::Ok, S::Error> {
        let __payload = self.inner.borrow().payload.clone();
        match __payload {
            Some(__XlatePyVal::Null) => __s.serialize_none(),
            Some(__XlatePyVal::Bool(__b)) => __s.serialize_bool(__b),
            Some(__XlatePyVal::Int(__i)) => __s.serialize_i64(__i as i64),
            Some(__XlatePyVal::Float(__f)) => __s.serialize_f64(__f),
            Some(__XlatePyVal::Str(__st)) => __s.serialize_str(&__st),
            _ => __s.serialize_str(&self.py_repr()),
        }
    }
}
impl __XlateMock {
    fn new_named(kind: &str, name: &str) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockInner {
                kind: kind.to_string(),
                name: name.to_string(),
                mock_name: name.rsplit('.').next().unwrap_or(name).to_string(),
                parent: None,
                attrs: std::collections::HashMap::new(),
                values: std::collections::HashMap::new(),
                return_val: None,
                side: None,
                calls: Vec::new(),
                awaits: Vec::new(),
                mock_calls: Vec::new(),
                payload: None,
                pending: None,
                awaited_done: false,
            })),
        }
    }
    fn new(kind: &str) -> Self {
        Self::new_named(kind, "mock")
    }
    fn from_pyval(__v: __XlatePyVal) -> Self {
        let __m = Self::new_named("MagicMock", "mock");
        __m.inner.borrow_mut().payload = Some(__v);
        __m
    }
    fn pyval(&self) -> __XlatePyVal {
        let __inner = self.inner.borrow();
        match &__inner.payload {
            Some(__v) => __v.clone(),
            None => __XlatePyVal::Repr(self.py_repr_inner(&__inner), __inner.kind.clone()),
        }
    }
    fn py_repr_inner(&self, __inner: &__XlateMockInner) -> String {
        if let Some(__v) = &__inner.payload {
            return __xlate_py_repr(__v);
        }
        let __id = std::rc::Rc::as_ptr(&self.inner) as usize;
        if __inner.name == "mock" {
            format!("<{} id='{}'>", __inner.kind, __id)
        } else {
            format!("<{} name='{}' id='{}'>", __inner.kind, __inner.name, __id)
        }
    }
    fn py_repr(&self) -> String {
        let __inner = self.inner.borrow();
        self.py_repr_inner(&__inner)
    }
    fn truthy(&self) -> bool {
        let __inner = self.inner.borrow();
        match &__inner.payload {
            Some(__v) => __xlate_py_truthy(__v),
            None => true,
        }
    }
    fn is_payload_null(&self) -> bool {
        matches!(self.inner.borrow().payload, Some(__XlatePyVal::Null))
    }
    fn child_kind(kind: &str) -> &str {
        match kind {
            "AsyncMock" => "AsyncMock",
            "MagicMock" => "MagicMock",
            _ => "Mock",
        }
    }
    fn attr(&self, __attr: &str) -> __XlateMock {
        {
            let __inner = self.inner.borrow();
            if let Some(__v) = __inner.values.get(__attr) {
                return Self::from_pyval(__v.clone());
            }
            if let Some(__m) = __inner.attrs.get(__attr) {
                return __m.clone();
            }
        }
        let (kind, name) = {
            let __inner = self.inner.borrow();
            (
                Self::child_kind(&__inner.kind).to_string(),
                format!("{}.{}", __inner.name, __attr),
            )
        };
        let __child = Self::new_named(&kind, &name);
        __child.inner.borrow_mut().mock_name = __attr.to_string();
        __child.inner.borrow_mut().parent = Some(self.clone());
        self.inner
            .borrow_mut()
            .attrs
            .insert(__attr.to_string(), __child.clone());
        __child
    }
    fn set_attr_mock(&self, __attr: &str, __v: __XlateMock) {
        let mut __inner = self.inner.borrow_mut();
        __inner.values.remove(__attr);
        __inner.attrs.insert(__attr.to_string(), __v);
    }
    fn set_attr_py(&self, __attr: &str, __v: __XlatePyVal) {
        let mut __inner = self.inner.borrow_mut();
        __inner.attrs.remove(__attr);
        __inner.values.insert(__attr.to_string(), __v);
    }
    fn return_value(&self) -> __XlateMock {
        let __ret = self.inner.borrow().return_val.clone();
        match __ret {
            Some(__XlateMockRet::Py(__v)) => Self::from_pyval(__v),
            Some(__XlateMockRet::Mock(__m)) => __m,
            None => {
                if let Some(__m) = self.inner.borrow().attrs.get("return_value") {
                    return __m.clone();
                }
                let (kind, name) = {
                    let __inner = self.inner.borrow();
                    (
                        Self::child_kind(&__inner.kind).to_string(),
                        format!("{}()", __inner.name),
                    )
                };
                let __child = Self::new_named(&kind, &name);
                __child.inner.borrow_mut().parent = Some(self.clone());
                self.inner
                    .borrow_mut()
                    .attrs
                    .insert("return_value".to_string(), __child.clone());
                __child
            }
        }
    }
    fn set_return_py(&self, __v: __XlatePyVal) {
        self.inner.borrow_mut().return_val = Some(__XlateMockRet::Py(__v));
    }
    fn set_return_mock(&self, __m: __XlateMock) {
        self.inner.borrow_mut().return_val = Some(__XlateMockRet::Mock(__m));
    }
    fn set_side_exc(&self, kind: &str, msg: String) {
        self.inner.borrow_mut().side = Some(__XlateMockSide::Exc(kind.to_string(), msg));
    }
    fn set_side_list(&self, items: Vec<__XlateMockSideItem>) {
        self.inner.borrow_mut().side = Some(__XlateMockSide::List(items));
    }
    fn clear_side(&self) {
        self.inner.borrow_mut().side = None;
    }
    fn side_is_none(&self) -> bool {
        self.inner.borrow().side.is_none()
    }
    fn record_mock_call(&self, __call: &__XlateCall) {
        // Ancestors see this call in mock_calls as call.<path>(...)
        let mut __cur = self.clone();
        loop {
            let __parent = __cur.inner.borrow().parent.clone();
            match __parent {
                Some(__p) => {
                    let __path = {
                        let __self_name = self.inner.borrow().name.clone();
                        let __parent_name = __p.inner.borrow().name.clone();
                        __self_name
                            .strip_prefix(&__parent_name)
                            .map(|__s| __s.trim_start_matches('.').to_string())
                            .unwrap_or_default()
                    };
                    let __entry = if __path.is_empty() {
                        __call.repr()
                    } else {
                        __call.repr_named(&format!("call.{}", __path))
                    };
                    __p.inner.borrow_mut().mock_calls.push(__entry);
                    __cur = __p;
                }
                None => break,
            }
        }
    }
    fn apply(&self) -> __XlateMock {
        let __side = self.inner.borrow().side.clone();
        match __side {
            Some(__XlateMockSide::Exc(kind, msg)) => __xlate_raise(&kind, msg),
            Some(__XlateMockSide::List(items)) => {
                if items.is_empty() {
                    let kind = self.inner.borrow().kind.clone();
                    if kind == "AsyncMock" {
                        __xlate_raise("StopAsyncIteration", String::new());
                    } else {
                        __xlate_raise("StopIteration", String::new());
                    }
                }
                let mut __items = items;
                let __first = __items.remove(0);
                self.inner.borrow_mut().side = Some(__XlateMockSide::List(__items));
                match __first {
                    __XlateMockSideItem::Py(__v) => Self::from_pyval(__v),
                    __XlateMockSideItem::Mock(__m) => __m,
                    __XlateMockSideItem::Exc(kind, msg) => __xlate_raise(&kind, msg),
                    __XlateMockSideItem::Default => self.return_value(),
                }
            }
            None => self.return_value(),
        }
    }
    fn call(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) -> __XlateMock {
        let __call = __XlateCall::new(args, kwargs);
        self.inner.borrow_mut().calls.push(__call.clone());
        self.record_mock_call(&__call);
        let kind = self.inner.borrow().kind.clone();
        if kind == "AsyncMock" {
            let __pending = Self::new_named("AsyncMock", &format!("{}()", self.inner.borrow().name));
            __pending.inner.borrow_mut().pending = Some((self.clone(), __call));
            __pending
        } else {
            self.apply()
        }
    }
    fn call_count(&self) -> i64 {
        self.inner.borrow().calls.len() as i64
    }
    fn await_count(&self) -> i64 {
        self.inner.borrow().awaits.len() as i64
    }
    fn called(&self) -> bool {
        !self.inner.borrow().calls.is_empty()
    }
    fn call_args(&self) -> __XlateCall {
        self.inner.borrow().calls.last().cloned().unwrap_or_else(__XlateCall::none)
    }
    fn await_args(&self) -> __XlateCall {
        self.inner.borrow().awaits.last().cloned().unwrap_or_else(__XlateCall::none)
    }
    fn call_args_list(&self) -> Vec<__XlateCall> {
        self.inner.borrow().calls.clone()
    }
    fn await_args_list(&self) -> Vec<__XlateCall> {
        self.inner.borrow().awaits.clone()
    }
    fn reset_mock(&self) {
        {
            let mut __inner = self.inner.borrow_mut();
            __inner.calls.clear();
            __inner.awaits.clear();
            __inner.mock_calls.clear();
        }
        let __children: Vec<__XlateMock> =
            self.inner.borrow().attrs.values().cloned().collect();
        for __c in __children {
            __c.reset_mock();
        }
    }
    fn mock_name(&self) -> String {
        self.inner.borrow().mock_name.clone()
    }
    fn fail(&self, msg: String) -> ! {
        __xlate_raise("AssertionError", msg)
    }
    fn assert_called(&self) {
        if self.inner.borrow().calls.is_empty() {
            self.fail(format!("Expected '{}' to have been called.", self.mock_name()));
        }
    }
    fn assert_called_once(&self) {
        let __n = self.call_count();
        if __n != 1 {
            let mut __msg = format!(
                "Expected '{}' to have been called once. Called {} times.",
                self.mock_name(),
                __n
            );
            let __mc = self.inner.borrow().mock_calls.clone();
            if !__mc.is_empty() {
                __msg.push_str(&format!("\nCalls: [{}].", __mc.join(", ")));
            }
            self.fail(__msg);
        }
    }
    fn assert_not_called(&self) {
        let __calls = self.inner.borrow().calls.clone();
        if !__calls.is_empty() {
            self.fail(format!(
                "Expected '{}' to not have been called. Called {} times.\nCalls: [{}].",
                self.mock_name(),
                __calls.len(),
                __calls.iter().map(|__c| __c.repr()).collect::<Vec<_>>().join(", ")
            ));
        }
    }
    fn assert_called_with(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        let __actual = self.call_args();
        if __actual.is_none || !__expected.matches(&__actual) {
            self.fail(format!(
                "expected call not found.\nExpected: {}\n  Actual: {}",
                __expected.repr_named(&self.mock_name()),
                if __actual.is_none {
                    "not called.".to_string()
                } else {
                    __actual.repr_named(&self.mock_name())
                }
            ));
        }
    }
    fn assert_called_once_with(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __n = self.call_count();
        if __n != 1 {
            self.fail(format!(
                "Expected '{}' to be called once. Called {} times.",
                self.mock_name(),
                __n
            ));
        }
        self.assert_called_with(args, kwargs);
    }
    fn assert_any_call(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        if !self.inner.borrow().calls.iter().any(|__c| __expected.matches(__c)) {
            self.fail(format!("{} call not found", __expected.repr_named(&self.mock_name())));
        }
    }
    fn assert_awaited(&self) {
        if self.inner.borrow().awaits.is_empty() {
            self.fail(format!("Expected {} to have been awaited.", self.mock_name()));
        }
    }
    fn assert_awaited_once(&self) {
        let __n = self.await_count();
        if __n != 1 {
            self.fail(format!(
                "Expected {} to have been awaited once. Awaited {} times.",
                self.mock_name(),
                __n
            ));
        }
    }
    fn assert_not_awaited(&self) {
        let __n = self.await_count();
        if __n != 0 {
            self.fail(format!(
                "Expected {} to not have been awaited. Awaited {} times.",
                self.mock_name(),
                __n
            ));
        }
    }
    fn assert_awaited_with(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        let __actual = self.await_args();
        if __actual.is_none {
            self.fail(format!(
                "Expected await: {}\nNot awaited",
                __expected.repr_named(&self.mock_name())
            ));
        }
        if !__expected.matches(&__actual) {
            self.fail(format!(
                "expected await not found.\nExpected: {}\n  Actual: {}",
                __expected.repr_named(&self.mock_name()),
                __actual.repr_named(&self.mock_name())
            ));
        }
    }
    fn assert_awaited_once_with(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        self.assert_awaited_once();
        self.assert_awaited_with(args, kwargs);
    }
    fn assert_any_await(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        if !self.inner.borrow().awaits.iter().any(|__c| __expected.matches(__c)) {
            self.fail(format!("{} await not found", __expected.repr_named(&self.mock_name())));
        }
    }
    fn assert_has_calls(&self, __expected: Vec<__XlateCall>, __any_order: bool) {
        let __actual = self.inner.borrow().calls.clone();
        let __ok = if __any_order {
            __expected.len() == __actual.len()
                && __expected.iter().all(|__e| __actual.iter().any(|__a| __e.matches(__a)))
        } else {
            __expected.len() <= __actual.len()
                && __actual.windows(__expected.len().max(1)).any(|__w| {
                    __expected.iter().zip(__w.iter()).all(|(__e, __a)| __e.matches(__a))
                })
                && (__expected.is_empty() || __actual.len() >= __expected.len())
        };
        if !__ok {
            self.fail(format!(
                "Calls not found.\nExpected: [{}]",
                __expected.iter().map(|__c| __c.repr()).collect::<Vec<_>>().join(", ")
            ));
        }
    }
    fn assert_has_awaits(&self, __expected: Vec<__XlateCall>, __any_order: bool) {
        let __actual = self.inner.borrow().awaits.clone();
        let __ok = if __any_order {
            __expected.len() == __actual.len()
                && __expected.iter().all(|__e| __actual.iter().any(|__a| __e.matches(__a)))
        } else {
            !__expected.is_empty()
                && __actual.windows(__expected.len()).any(|__w| {
                    __expected.iter().zip(__w.iter()).all(|(__e, __a)| __e.matches(__a))
                })
        };
        if !__ok {
            self.fail(format!(
                "Awaits not found.\nExpected: [{}]",
                __expected.iter().map(|__c| __c.repr()).collect::<Vec<_>>().join(", ")
            ));
        }
    }
}
impl std::future::Future for __XlateMock {
    type Output = __XlateMock;
    fn poll(
        self: std::pin::Pin<&mut Self>,
        __cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let _ = __cx;
        let __pending = self.inner.borrow_mut().pending.take();
        match __pending {
            Some((__source, __call)) => {
                self.inner.borrow_mut().awaited_done = true;
                __source.inner.borrow_mut().awaits.push(__call);
                std::task::Poll::Ready(__source.apply())
            }
            None => {
                if self.inner.borrow().awaited_done {
                    __xlate_raise(
                        "RuntimeError",
                        "cannot reuse already awaited coroutine".to_string(),
                    );
                }
                let kind = self.inner.borrow().kind.clone();
                __xlate_raise(
                    "TypeError",
                    format!("object {} can't be used in 'await' expression", kind),
                );
            }
        }
    }
}
// patch.object / patch.dict patchers over modelled targets: a
// mock attribute, or os.environ.  start() installs and returns
// the replacement (the environ mapping for patch.dict is
// represented by its snapshot value), stop() restores exactly
// what was there before, in LIFO order via addCleanup.
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateMockPatcher {
    inner: std::rc::Rc<std::cell::RefCell<__XlateMockPatcherInner>>,
}
#[allow(dead_code)]
struct __XlateMockPatcherInner {
    target: Option<__XlateMock>,
    attr: String,
    replacement: Option<__XlateMock>,
    replacement_py: Option<__XlatePyVal>,
    env_values: Option<Vec<(String, String)>>,
    env_clear: bool,
    saved_env: Option<Vec<(String, String)>>,
    saved_mock: Option<Option<__XlateMock>>,
    saved_py: Option<Option<__XlatePyVal>>,
    active: bool,
}
impl std::fmt::Debug for __XlateMockPatcher {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<unittest.mock._patch object>")
    }
}
impl __XlateMockPatcher {
    fn for_mock_attr(target: __XlateMock, attr: &str, replacement: __XlateMock) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockPatcherInner {
                target: Some(target),
                attr: attr.to_string(),
                replacement: Some(replacement),
                replacement_py: None,
                env_values: None,
                env_clear: false,
                saved_env: None,
                saved_mock: None,
                saved_py: None,
                active: false,
            })),
        }
    }
    fn for_mock_attr_py(target: __XlateMock, attr: &str, replacement: __XlatePyVal) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockPatcherInner {
                target: Some(target),
                attr: attr.to_string(),
                replacement: None,
                replacement_py: Some(replacement),
                env_values: None,
                env_clear: false,
                saved_env: None,
                saved_mock: None,
                saved_py: None,
                active: false,
            })),
        }
    }
    fn for_env(values: Vec<(String, String)>, clear: bool) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockPatcherInner {
                target: None,
                attr: String::new(),
                replacement: None,
                replacement_py: None,
                env_values: Some(values),
                env_clear: clear,
                saved_env: None,
                saved_mock: None,
                saved_py: None,
                active: false,
            })),
        }
    }
    fn start(&self) -> __XlateMock {
        let mut __inner = self.inner.borrow_mut();
        if __inner.active {
            __xlate_raise("RuntimeError", "Patch is already started".to_string());
        }
        __inner.active = true;
        if let Some(__values) = __inner.env_values.clone() {
            let __saved: Vec<(String, String)> = std::env::vars().collect();
            if __inner.env_clear {
                for (__k, _) in &__saved {
                    std::env::remove_var(__k);
                }
            }
            for (__k, __v) in &__values {
                std::env::set_var(__k, __v);
            }
            __inner.saved_env = Some(__saved);
            let __now: Vec<(String, String)> = std::env::vars().collect();
            return __XlateMock::from_pyval(__XlatePyVal::Dict(
                __now
                    .into_iter()
                    .map(|(__k, __v)| (__XlatePyVal::Str(__k), __XlatePyVal::Str(__v)))
                    .collect(),
            ));
        }
        let __target = __inner.target.clone().unwrap();
        {
            let __t = __target.inner.borrow();
            __inner.saved_mock = Some(__t.attrs.get(&__inner.attr).cloned());
            __inner.saved_py = Some(__t.values.get(&__inner.attr).cloned());
        }
        let __attr = __inner.attr.clone();
        if let Some(__repl) = __inner.replacement.clone() {
            drop(__inner);
            __target.set_attr_mock(&__attr, __repl.clone());
            return __repl;
        }
        let __repl_py = __inner.replacement_py.clone().unwrap_or(__XlatePyVal::Null);
        drop(__inner);
        __target.set_attr_py(&__attr, __repl_py.clone());
        __XlateMock::from_pyval(__repl_py)
    }
    fn stop(&self) {
        let mut __inner = self.inner.borrow_mut();
        if !__inner.active {
            return;
        }
        __inner.active = false;
        if __inner.env_values.is_some() {
            if let Some(__saved) = __inner.saved_env.take() {
                let __current: Vec<String> = std::env::vars().map(|(__k, _)| __k).collect();
                for __k in &__current {
                    std::env::remove_var(__k);
                }
                for (__k, __v) in &__saved {
                    std::env::set_var(__k, __v);
                }
            }
            return;
        }
        let __target = __inner.target.clone().unwrap();
        let __attr = __inner.attr.clone();
        let __saved_mock = __inner.saved_mock.take().unwrap_or(None);
        let __saved_py = __inner.saved_py.take().unwrap_or(None);
        drop(__inner);
        {
            let mut __t = __target.inner.borrow_mut();
            match __saved_mock {
                Some(__m) => {
                    __t.attrs.insert(__attr.clone(), __m);
                }
                None => {
                    __t.attrs.remove(&__attr);
                }
            }
            match __saved_py {
                Some(__v) => {
                    __t.values.insert(__attr.clone(), __v);
                }
                None => {
                    __t.values.remove(&__attr);
                }
            }
        }
    }
}
#[allow(dead_code)]
struct __XlatePatchGuard {
    patcher: __XlateMockPatcher,
}
impl Drop for __XlatePatchGuard {
    fn drop(&mut self) {
        self.patcher.stop();
    }
}



fn __xlate_py_op_type_error(__op: &str, __a: &__XlatePyVal, __b: &__XlatePyVal) -> ! {
    __xlate_raise(
        "TypeError",
        format!(
            "unsupported operand type(s) for {}: '{}' and '{}'",
            __op,
            __xlate_py_type_name(__a),
            __xlate_py_type_name(__b)
        ),
    )
}
fn __xlate_py_floor_divmod_i128(__a: i128, __b: i128) -> (i128, i128) {
    // Python floor division/modulo (sign of the divisor).
    let __q = __a / __b;
    let __r = __a % __b;
    if __r != 0 && ((__r < 0) != (__b < 0)) {
        (__q - 1, __r + __b)
    } else {
        (__q, __r)
    }
}
fn __xlate_py_float_mod(__a: f64, __b: f64) -> f64 {
    // CPython float_rem: sign of the divisor.
    let mut __r = __a % __b;
    if __r != 0.0 && ((__r < 0.0) != (__b < 0.0)) {
        __r += __b;
    }
    if __r == 0.0 {
        __r = 0.0f64.copysign(__b);
    }
    __r
}
fn __xlate_py_float_floordiv(__a: f64, __b: f64) -> f64 {
    // CPython float_floor_div.
    let __m = __xlate_py_float_mod(__a, __b);
    let __div = (__a - __m) / __b;
    let mut __q = __div.floor();
    if __div - __q > 0.5 {
        __q += 1.0;
    }
    if __q == 0.0 {
        __q = 0.0f64.copysign(__a / __b);
    }
    __q
}
fn __xlate_py_repeat<T: Clone>(__xs: &[T], __n: i128) -> Vec<T> {
    if __n <= 0 || __xs.is_empty() {
        return Vec::new();
    }
    let __total = (__xs.len() as i128).checked_mul(__n);
    match __total {
        Some(__t) if __t <= 100_000_000 => {
            let mut __out = Vec::with_capacity(__t as usize);
            for _ in 0..__n {
                __out.extend_from_slice(__xs);
            }
            __out
        }
        _ => __xlate_raise(
            "OverflowError",
            "repeated sequence is too long".to_string(),
        ),
    }
}
fn __xlate_py_binop(__op: &str, __a: __XlatePyVal, __b: __XlatePyVal) -> __XlatePyVal {
    use __XlatePyVal::*;
    // Numeric operations.
    if __xlate_py_is_num(&__a) && __xlate_py_is_num(&__b) {
        let __ai = __xlate_py_int_val(&__a);
        let __bi = __xlate_py_int_val(&__b);
        if let (Some(__x), Some(__y)) = (__ai, __bi) {
            let __both_bool = matches!(&__a, Bool(_)) && matches!(&__b, Bool(_));
            match __op {
                "+" | "-" | "*" | "<<" | ">>" | "|" | "&" | "^" => {
                    let __r = match __op {
                        "+" => __x.checked_add(__y),
                        "-" => __x.checked_sub(__y),
                        "*" => __x.checked_mul(__y),
                        "<<" => {
                            if __y < 0 {
                                __xlate_raise("ValueError", "negative shift count".to_string());
                            }
                            if __y > 10000 {
                                __xlate_raise("OverflowError", "shift count too large".to_string());
                            }
                            __x.checked_shl(__y as u32)
                        }
                        ">>" => {
                            if __y < 0 {
                                __xlate_raise("ValueError", "negative shift count".to_string());
                            }
                            if __y >= 128 {
                                Some(if __x < 0 { -1 } else { 0 })
                            } else {
                                Some(__x >> __y)
                            }
                        }
                        "|" => Some(__x | __y),
                        "&" => Some(__x & __y),
                        _ => Some(__x ^ __y),
                    };
                    return match __r {
                        Some(__v) => {
                            if __both_bool && matches!(__op, "|" | "&" | "^") {
                                Bool(__v != 0)
                            } else {
                                Int(__v)
                            }
                        }
                        None => __xlate_raise(
                            "OverflowError",
                            "integer result exceeds the modelled range".to_string(),
                        ),
                    };
                }
                "//" | "%" => {
                    if __y == 0 {
                        __xlate_raise(
                            "ZeroDivisionError",
                            if __op == "//" {
                                "integer division or modulo by zero".to_string()
                            } else {
                                "integer modulo by zero".to_string()
                            },
                        );
                    }
                    let (__q, __r) = __xlate_py_floor_divmod_i128(__x, __y);
                    return Int(if __op == "//" { __q } else { __r });
                }
                "/" => {
                    if __y == 0 {
                        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
                    }
                    return Float(__x as f64 / __y as f64);
                }
                "**" => {
                    if __y >= 0 {
                        if __y > 10000 {
                            __xlate_raise("OverflowError", "exponent too large".to_string());
                        }
                        return match __x.checked_pow(__y as u32) {
                            Some(__v) => Int(__v),
                            None => __xlate_raise(
                                "OverflowError",
                                "integer result exceeds the modelled range".to_string(),
                            ),
                        };
                    }
                    if __x == 0 {
                        __xlate_raise(
                            "ZeroDivisionError",
                            "0.0 cannot be raised to a negative power".to_string(),
                        );
                    }
                    return Float((__x as f64).powf(__y as f64));
                }
                _ => {}
            }
        }
        // Float path (at least one float operand).
        let __x = __xlate_py_num(&__a).unwrap();
        let __y = __xlate_py_num(&__b).unwrap();
        return match __op {
            "+" => Float(__x + __y),
            "-" => Float(__x - __y),
            "*" => Float(__x * __y),
            "/" => {
                if __y == 0.0 {
                    __xlate_raise("ZeroDivisionError", "float division by zero".to_string());
                }
                Float(__x / __y)
            }
            "//" => {
                if __y == 0.0 {
                    __xlate_raise("ZeroDivisionError", "float floor division by zero".to_string());
                }
                Float(__xlate_py_float_floordiv(__x, __y))
            }
            "%" => {
                if __y == 0.0 {
                    __xlate_raise("ZeroDivisionError", "float modulo".to_string());
                }
                Float(__xlate_py_float_mod(__x, __y))
            }
            "**" => {
                if __x == 0.0 && __y < 0.0 {
                    __xlate_raise(
                        "ZeroDivisionError",
                        "0.0 cannot be raised to a negative power".to_string(),
                    );
                }
                let __r = __x.powf(__y);
                if __r.is_nan() && !__x.is_nan() && !__y.is_nan() {
                    // Negative base, fractional exponent: CPython
                    // returns a complex number, which PyVal does
                    // not model.
                    __xlate_raise(
                        "ValueError",
                        "negative number cannot be raised to a fractional power in the modelled value domain".to_string(),
                    );
                }
                Float(__r)
            }
            _ => __xlate_py_op_type_error(__op, &__a, &__b),
        };
    }
    match (__op, &__a, &__b) {
        ("+", Str(__x), Str(__y)) => return Str(format!("{}{}", __x, __y)),
        ("+", Bytes(__x), Bytes(__y)) => {
            let mut __out = __x.clone();
            __out.extend_from_slice(__y);
            return Bytes(__out);
        }
        ("+", List(__x), List(__y)) => {
            let mut __out = __x.clone();
            __out.extend(__y.iter().cloned());
            return List(__out);
        }
        ("+", Tuple(__x), Tuple(__y)) => {
            let mut __out = __x.clone();
            __out.extend(__y.iter().cloned());
            return Tuple(__out);
        }
        ("*", Str(__x), _) if __xlate_py_int_val(&__b).is_some() => {
            let __chars: Vec<char> = __x.chars().collect();
            return Str(__xlate_py_repeat(&__chars, __xlate_py_int_val(&__b).unwrap()).into_iter().collect());
        }
        ("*", _, Str(__y)) if __xlate_py_int_val(&__a).is_some() => {
            let __chars: Vec<char> = __y.chars().collect();
            return Str(__xlate_py_repeat(&__chars, __xlate_py_int_val(&__a).unwrap()).into_iter().collect());
        }
        ("*", Bytes(__x), _) if __xlate_py_int_val(&__b).is_some() => {
            return Bytes(__xlate_py_repeat(__x, __xlate_py_int_val(&__b).unwrap()));
        }
        ("*", _, Bytes(__y)) if __xlate_py_int_val(&__a).is_some() => {
            return Bytes(__xlate_py_repeat(__y, __xlate_py_int_val(&__a).unwrap()));
        }
        ("*", List(__x), _) if __xlate_py_int_val(&__b).is_some() => {
            return List(__xlate_py_repeat(__x, __xlate_py_int_val(&__b).unwrap()));
        }
        ("*", _, List(__y)) if __xlate_py_int_val(&__a).is_some() => {
            return List(__xlate_py_repeat(__y, __xlate_py_int_val(&__a).unwrap()));
        }
        ("*", Tuple(__x), _) if __xlate_py_int_val(&__b).is_some() => {
            return Tuple(__xlate_py_repeat(__x, __xlate_py_int_val(&__b).unwrap()));
        }
        ("*", _, Tuple(__y)) if __xlate_py_int_val(&__a).is_some() => {
            return Tuple(__xlate_py_repeat(__y, __xlate_py_int_val(&__a).unwrap()));
        }
        ("|", Set(__x), Set(__y)) => {
            let mut __out = __x.clone();
            for __item in __y {
                if !__out.iter().any(|__u| __xlate_py_eq(__u, __item)) {
                    __out.push(__item.clone());
                }
            }
            return Set(__out);
        }
        ("&", Set(__x), Set(__y)) => {
            return Set(__x.iter().filter(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w))).cloned().collect());
        }
        ("-", Set(__x), Set(__y)) => {
            return Set(__x.iter().filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w))).cloned().collect());
        }
        ("^", Set(__x), Set(__y)) => {
            let mut __out: Vec<__XlatePyVal> = __x.iter().filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w))).cloned().collect();
            for __item in __y {
                if !__x.iter().any(|__u| __xlate_py_eq(__u, __item)) {
                    __out.push(__item.clone());
                }
            }
            return Set(__out);
        }
        ("|", Dict(__x), Dict(__y)) => {
            let mut __out = __x.clone();
            for (__k, __v) in __y {
                if let Some(__slot) = __out.iter_mut().find(|(__k2, _)| __xlate_py_eq(__k2, __k)) {
                    __slot.1 = __v.clone();
                } else {
                    __out.push((__k.clone(), __v.clone()));
                }
            }
            return Dict(__out);
        }
        ("/", Path(__x), Str(__y)) => {
            return Path(if __y.starts_with('/') {
                __y.clone()
            } else if __x.ends_with('/') {
                format!("{}{}", __x, __y)
            } else {
                format!("{}/{}", __x, __y)
            });
        }
        ("/", Path(__x), Path(__y)) => {
            return Path(if __y.starts_with('/') {
                __y.clone()
            } else if __x.ends_with('/') {
                format!("{}{}", __x, __y)
            } else {
                format!("{}/{}", __x, __y)
            });
        }
        ("%", Str(__fmt), _) => {
            return Str(__xlate_py_percent_format(__fmt, &__b));
        }
        _ => {}
    }
    __xlate_py_op_type_error(__op, &__a, &__b)
}
fn __xlate_py_percent_format(__fmt: &str, __arg: &__XlatePyVal) -> String {
    // CPython printf-style % formatting, common spec subset.
    let __args: Vec<__XlatePyVal> = match __arg {
        __XlatePyVal::Tuple(__xs) => __xs.clone(),
        __other => vec![__other.clone()],
    };
    let __chars: Vec<char> = __fmt.chars().collect();
    let mut __out = String::new();
    let mut __i = 0usize;
    let mut __ai = 0usize;
    while __i < __chars.len() {
        if __chars[__i] != '%' {
            __out.push(__chars[__i]);
            __i += 1;
            continue;
        }
        __i += 1;
        if __i >= __chars.len() {
            __xlate_raise("ValueError", "incomplete format".to_string());
        }
        if __chars[__i] == '%' {
            __out.push('%');
            __i += 1;
            continue;
        }
        // %(name) mapping key
        let mut __named: Option<String> = None;
        if __chars[__i] == '(' {
            let mut __name = String::new();
            __i += 1;
            while __i < __chars.len() && __chars[__i] != ')' {
                __name.push(__chars[__i]);
                __i += 1;
            }
            if __i >= __chars.len() {
                __xlate_raise("ValueError", "incomplete format key".to_string());
            }
            __i += 1;
            __named = Some(__name);
        }
        let mut __flags = String::new();
        while __i < __chars.len() && "#0- +".contains(__chars[__i]) {
            __flags.push(__chars[__i]);
            __i += 1;
        }
        let mut __width: Option<i128> = None;
        if __i < __chars.len() && __chars[__i] == '*' {
            __i += 1;
            match __args.get(__ai).and_then(__xlate_py_int_val) {
                Some(__w) => {
                    __width = Some(__w);
                    __ai += 1;
                }
                None => __xlate_raise("TypeError", "* wants int".to_string()),
            }
        } else {
            let mut __w = String::new();
            while __i < __chars.len() && __chars[__i].is_ascii_digit() {
                __w.push(__chars[__i]);
                __i += 1;
            }
            if !__w.is_empty() {
                __width = __w.parse::<i128>().ok();
            }
        }
        let mut __prec: Option<i128> = None;
        if __i < __chars.len() && __chars[__i] == '.' {
            __i += 1;
            if __i < __chars.len() && __chars[__i] == '*' {
                __i += 1;
                match __args.get(__ai).and_then(__xlate_py_int_val) {
                    Some(__p) => {
                        __prec = Some(__p);
                        __ai += 1;
                    }
                    None => __xlate_raise("TypeError", "* wants int".to_string()),
                }
            } else {
                let mut __p = String::new();
                while __i < __chars.len() && __chars[__i].is_ascii_digit() {
                    __p.push(__chars[__i]);
                    __i += 1;
                }
                __prec = Some(if __p.is_empty() { 0 } else { __p.parse::<i128>().unwrap_or(0) });
            }
        }
        if __i >= __chars.len() {
            __xlate_raise("ValueError", "incomplete format".to_string());
        }
        let __conv = __chars[__i];
        __i += 1;
        let __val: __XlatePyVal = match &__named {
            Some(__name) => match __arg {
                __XlatePyVal::Dict(__pairs) => match __pairs.iter().find(|(__k, _)| matches!(__k, __XlatePyVal::Str(__s) if __s == __name)) {
                    Some((_, __v)) => __v.clone(),
                    None => __xlate_raise("KeyError", __xlate_py_str_repr(__name)),
                },
                _ => __xlate_raise("TypeError", "format requires a mapping".to_string()),
            },
            None => match __args.get(__ai) {
                Some(__v) => {
                    __ai += 1;
                    __v.clone()
                }
                None => __xlate_raise("TypeError", "not enough arguments for format string".to_string()),
            },
        };
        let __left = __flags.contains('-') || __width.is_some_and(|__w| __w < 0);
        let __width_abs = __width.map(|__w| __w.unsigned_abs() as usize).unwrap_or(0);
        let __zero = __flags.contains('0') && !__left;
        let __body: String = match __conv {
            's' => {
                let mut __s = __xlate_py_str(&__val);
                if let Some(__p) = __prec {
                    if __p >= 0 {
                        __s = __s.chars().take(__p as usize).collect();
                    }
                }
                __s
            }
            'r' | 'a' => {
                let mut __s = __xlate_py_repr(&__val);
                if let Some(__p) = __prec {
                    if __p >= 0 {
                        __s = __s.chars().take(__p as usize).collect();
                    }
                }
                __s
            }
            'd' | 'i' | 'u' => {
                let __n = match __xlate_py_int_val(&__val) {
                    Some(__n) => __n,
                    None => match &__val {
                        __XlatePyVal::Float(__f) => *__f as i128,
                        _ => __xlate_raise("TypeError", format!("%{} format: a real number is required, not {}", __conv, __xlate_py_type_name(&__val))),
                    },
                };
                let __sign = if __n < 0 {
                    "-"
                } else if __flags.contains('+') {
                    "+"
                } else if __flags.contains(' ') {
                    " "
                } else {
                    ""
                };
                let mut __digits = format!("{}", __n.unsigned_abs());
                if let Some(__p) = __prec {
                    if __p >= 0 {
                        if __n == 0 && __p == 0 {
                            __digits = String::new();
                        } else {
                            while (__digits.len() as i128) < __p {
                                __digits = format!("0{}", __digits);
                            }
                        }
                    }
                }
                format!("{}{}", __sign, __digits)
            }
            'x' | 'X' | 'o' => {
                let __n = match __xlate_py_int_val(&__val) {
                    Some(__n) => __n,
                    None => __xlate_raise("TypeError", format!("%{} format: an integer is required, not {}", __conv, __xlate_py_type_name(&__val))),
                };
                let __digits = match __conv {
                    'x' => format!("{:x}", __n.unsigned_abs()),
                    'X' => format!("{:X}", __n.unsigned_abs()),
                    _ => format!("{:o}", __n.unsigned_abs()),
                };
                let __prefix = if __flags.contains('#') && __n != 0 {
                    match __conv {
                        'x' => "0x",
                        'X' => "0X",
                        _ => "0o",
                    }
                } else {
                    ""
                };
                let __sign = if __n < 0 {
                    "-"
                } else if __flags.contains('+') {
                    "+"
                } else if __flags.contains(' ') {
                    " "
                } else {
                    ""
                };
                format!("{}{}{}", __sign, __prefix, __digits)
            }
            'f' | 'F' | 'e' | 'E' | 'g' | 'G' => {
                let __x = match __xlate_py_num(&__val) {
                    Some(__x) => __x,
                    None => __xlate_raise("TypeError", format!("must be real number, not {}", __xlate_py_type_name(&__val))),
                };
                let __p = __prec.filter(|__p| *__p >= 0).map(|__p| __p as usize);
                let __s = match __conv {
                    'f' | 'F' => format!("{:.*}", __p.unwrap_or(6), __x),
                    'e' | 'E' => {
                        let __raw = format!("{:.*e}", __p.unwrap_or(6), __x);
                        let __fixed = match __raw.split_once('e') {
                            Some((__m, __e)) => {
                                let __exp: i64 = __e.parse().unwrap_or(0);
                                format!("{}e{}{:02}", __m, if __exp < 0 { "-" } else { "+" }, __exp.abs())
                            }
                            None => __raw,
                        };
                        if __conv == 'E' { __fixed.to_uppercase() } else { __fixed }
                    }
                    _ => {
                        // %g: significant digits, strip trailing zeros.
                        let __sig = __p.unwrap_or(6).max(1);
                        if __x == 0.0 {
                            "0".to_string()
                        } else {
                            let __exp = __x.abs().log10().floor() as i64;
                            if __exp < -4 || __exp >= __sig as i64 {
                                let __raw = format!("{:.*e}", __sig - 1, __x);
                                match __raw.split_once('e') {
                                    Some((__m, __e)) => {
                                        let __m = __m.trim_end_matches('0').trim_end_matches('.');
                                        let __exp2: i64 = __e.parse().unwrap_or(0);
                                        format!("{}e{}{:02}", __m, if __exp2 < 0 { "-" } else { "+" }, __exp2.abs())
                                    }
                                    None => __raw,
                                }
                            } else {
                                let __dec = (__sig as i64 - 1 - __exp).max(0) as usize;
                                let __raw = format!("{:.*}", __dec, __x);
                                if __raw.contains('.') {
                                    __raw.trim_end_matches('0').trim_end_matches('.').to_string()
                                } else {
                                    __raw
                                }
                            }
                        }
                    }
                };
                let __s = if __conv == 'G' { __s.to_uppercase() } else { __s };
                if !__s.starts_with('-') && __flags.contains('+') {
                    format!("+{}", __s)
                } else if !__s.starts_with('-') && __flags.contains(' ') {
                    format!(" {}", __s)
                } else {
                    __s
                }
            }
            'c' => match &__val {
                __XlatePyVal::Str(__s) if __s.chars().count() == 1 => __s.clone(),
                _ => match __xlate_py_int_val(&__val) {
                    Some(__n) if __n >= 0 && __n <= 0x10FFFF => match char::from_u32(__n as u32) {
                        Some(__c) => __c.to_string(),
                        None => __xlate_raise("OverflowError", "%c arg not in range(0x110000)".to_string()),
                    },
                    _ => __xlate_raise("TypeError", "%c requires int or char".to_string()),
                },
            },
            _ => __xlate_raise("ValueError", format!("unsupported format character '{}'", __conv)),
        };
        let __pad = __width_abs.saturating_sub(__body.chars().count());
        if __pad == 0 {
            __out.push_str(&__body);
        } else if __left {
            __out.push_str(&__body);
            __out.push_str(&" ".repeat(__pad));
        } else if __zero && matches!(__conv, 'd' | 'i' | 'u' | 'x' | 'X' | 'o' | 'f' | 'F' | 'e' | 'E' | 'g' | 'G') {
            // Zero-pad after any sign/prefix.
            let __split = __body.find(|__c: char| __c.is_ascii_digit() || __c == '.').unwrap_or(__body.len());
            let (__head, __tail) = __body.split_at(__split);
            __out.push_str(__head);
            __out.push_str(&"0".repeat(__pad));
            __out.push_str(__tail);
        } else {
            __out.push_str(&" ".repeat(__pad));
            __out.push_str(&__body);
        }
    }
    if __named_is_none(&__fmt) && __ai < __args.len() && !matches!(__arg, __XlatePyVal::Tuple(_)) {
        // Single non-tuple argument consumed exactly once is fine;
        // extra tuple items are an error in CPython.
    }
    if matches!(__arg, __XlatePyVal::Tuple(_)) && __ai < __args.len() {
        __xlate_raise("TypeError", "not all arguments converted during string formatting".to_string());
    }
    __out
}
fn __named_is_none(__fmt: &str) -> bool {
    !__fmt.contains("%(")
}
fn __xlate_py_unary(__op: &str, __a: __XlatePyVal) -> __XlatePyVal {
    use __XlatePyVal::*;
    match __op {
        "not" => Bool(!__xlate_py_truthy(&__a)),
        "-" | "+" => match &__a {
            Bool(__b) => Int(if __op == "-" { -(*__b as i128) } else { *__b as i128 }),
            Int(__n) => {
                if __op == "-" {
                    match __n.checked_neg() {
                        Some(__v) => Int(__v),
                        None => __xlate_raise("OverflowError", "integer result exceeds the modelled range".to_string()),
                    }
                } else {
                    Int(*__n)
                }
            }
            Float(__f) => Float(if __op == "-" { -*__f } else { *__f }),
            _ => __xlate_raise("TypeError", format!("bad operand type for unary {}: '{}'", __op, __xlate_py_type_name(&__a))),
        },
        "~" => match __xlate_py_int_val(&__a) {
            Some(__n) => Int(!__n),
            None => __xlate_raise("TypeError", format!("bad operand type for unary ~: '{}'", __xlate_py_type_name(&__a))),
        },
        _ => __xlate_raise("TypeError", format!("bad operand type for unary {}: '{}'", __op, __xlate_py_type_name(&__a))),
    }
}
fn __xlate_py_index_of(__v: &__XlatePyVal, __len: usize, __kind: &str) -> usize {
    let __n = match __xlate_py_int_val(__v) {
        Some(__n) => __n,
        None => __xlate_raise(
            "TypeError",
            format!("{} indices must be integers or slices, not {}", __kind, __xlate_py_type_name(__v)),
        ),
    };
    let __idx = if __n < 0 { __n + __len as i128 } else { __n };
    if __idx < 0 || __idx >= __len as i128 {
        __xlate_raise("IndexError", format!("{} index out of range", __kind));
    }
    __idx as usize
}
fn __xlate_py_subscript(__container: __XlatePyVal, __index: __XlatePyVal) -> __XlatePyVal {
    use __XlatePyVal::*;
    match &__container {
        List(__xs) => {
            let __i = __xlate_py_index_of(&__index, __xs.len(), "list");
            __xs[__i].clone()
        }
        Tuple(__xs) => {
            let __i = __xlate_py_index_of(&__index, __xs.len(), "tuple");
            __xs[__i].clone()
        }
        Str(__s) => {
            let __chars: Vec<char> = __s.chars().collect();
            let __i = __xlate_py_index_of(&__index, __chars.len(), "string");
            Str(__chars[__i].to_string())
        }
        Bytes(__b) => {
            let __i = __xlate_py_index_of(&__index, __b.len(), "index");
            Int(__b[__i] as i128)
        }
        Dict(__pairs) => match __pairs.iter().find(|(__k, _)| __xlate_py_eq(__k, &__index)) {
            Some((_, __v)) => __v.clone(),
            None => __xlate_raise("KeyError", __xlate_py_repr(&__index)),
        },
        _ => __xlate_raise(
            "TypeError",
            format!("'{}' object is not subscriptable", __xlate_py_type_name(&__container)),
        ),
    }
}

fn __xlate_py_attr(__recv: __XlatePyVal, __name: &str) -> __XlatePyVal {
    // Attribute read on a modelled value (batch27).  Object
    // fields were captured at recording/conversion time; a
    // missing field is an AttributeError, as in CPython, except
    // that a modelled pure method name yields a bound-method
    // placeholder (truthy, never equal to a data value).
    use __XlatePyVal::*;
    let __no_attr = |__recv: &__XlatePyVal| -> ! {
        __xlate_raise(
            "AttributeError",
            format!("'{}' object has no attribute '{}'", __xlate_py_type_name(__recv), __name),
        )
    };
    match &__recv {
        Object(_, __t, __fields, _) => {
            if let Some((_, __v)) = __fields.iter().find(|(__k, _)| __k == __name) {
                return __v.clone();
            }
            if __name == "__class__" {
                return Repr(format!("<class '{}'>", __t), "type".to_string());
            }
            if __name == "__dict__" {
                return Dict(
                    __fields.iter()
                        .filter(|(__k, _)| !__k.starts_with("__xlate_"))
                        .map(|(__k, __v)| (Str(__k.clone()), __v.clone()))
                        .collect(),
                );
            }
            match __name {
                "to_dict" | "copy" | "pair" | "is_subset" | "is_superset"
                | "is_strict_subset" | "is_strict_superset" | "is_empty"
                | "keys" | "values" | "items" | "get" => {
                    Repr(format!("<bound method {}.{}>", __t, __name), "method".to_string())
                }
                _ => __no_attr(&__recv),
            }
        }
        Dict(_) => match __name {
            "get" | "keys" | "values" | "items" | "copy" | "pop" | "setdefault" => {
                Repr(format!("<built-in method {} of dict object>", __name), "builtin_function_or_method".to_string())
            }
            _ => __no_attr(&__recv),
        },
        List(_) => match __name {
            "count" | "index" | "copy" | "append" | "extend" | "insert" | "pop" | "remove" | "clear" | "sort" | "reverse" => {
                Repr(format!("<built-in method {} of list object>", __name), "builtin_function_or_method".to_string())
            }
            _ => __no_attr(&__recv),
        },
        Tuple(_) => match __name {
            "count" | "index" => {
                Repr(format!("<built-in method {} of tuple object>", __name), "builtin_function_or_method".to_string())
            }
            _ => __no_attr(&__recv),
        },
        Set(_) => match __name {
            "union" | "intersection" | "difference" | "symmetric_difference" | "issubset" | "issuperset" | "isdisjoint" | "copy" | "add" | "discard" | "remove" | "clear" | "pop" => {
                Repr(format!("<built-in method {} of set object>", __name), "builtin_function_or_method".to_string())
            }
            _ => __no_attr(&__recv),
        },
        Str(_) => match __name {
            "upper" | "lower" | "title" | "capitalize" | "swapcase" | "strip" | "lstrip" | "rstrip"
            | "split" | "rsplit" | "splitlines" | "join" | "replace" | "startswith" | "endswith"
            | "find" | "rfind" | "index" | "rindex" | "count" | "format" | "encode" | "zfill"
            | "ljust" | "rjust" | "center" | "isdigit" | "isdecimal" | "isalpha" | "isalnum"
            | "isspace" | "isupper" | "islower" | "istitle" | "isidentifier" | "casefold" => {
                Repr(format!("<built-in method {} of str object>", __name), "builtin_function_or_method".to_string())
            }
            _ => __no_attr(&__recv),
        },
        Bytes(_) => Repr(format!("<built-in method {} of bytes object>", __name), "builtin_function_or_method".to_string()),
        Int(__n) => match __name {
            "real" | "numerator" => Int(*__n),
            "imag" => Int(0),
            "denominator" => Int(1),
            "bit_length" | "to_bytes" => {
                Repr(format!("<built-in method {} of int object>", __name), "builtin_function_or_method".to_string())
            }
            _ => __no_attr(&__recv),
        },
        Bool(__b) => match __name {
            "real" | "numerator" => Int(if *__b { 1 } else { 0 }),
            "imag" => Int(0),
            "denominator" => Int(1),
            _ => __no_attr(&__recv),
        },
        Float(__f) => match __name {
            "real" => Float(*__f),
            "imag" => Float(0.0),
            "is_integer" | "hex" => {
                Repr(format!("<built-in method {} of float object>", __name), "builtin_function_or_method".to_string())
            }
            _ => __no_attr(&__recv),
        },
        Path(__p) => {
            let __base = __p.rsplit('/').next().unwrap_or(__p.as_str());
            match __name {
                "name" => Str(__base.to_string()),
                "stem" => Str(match __base.rfind('.') {
                    Some(__i) if __i > 0 => __base[..__i].to_string(),
                    _ => __base.to_string(),
                }),
                "suffix" => Str(match __base.rfind('.') {
                    Some(__i) if __i > 0 => __base[__i..].to_string(),
                    _ => String::new(),
                }),
                "parent" => Path(match __p.rfind('/') {
                    Some(0) => "/".to_string(),
                    Some(__i) => __p[..__i].to_string(),
                    None => ".".to_string(),
                }),
                _ => __no_attr(&__recv),
            }
        }
        _ => __no_attr(&__recv),
    }
}
fn __xlate_py_slice_indices(__len: i128, __start: Option<i128>, __stop: Option<i128>, __step: i128) -> Vec<usize> {
    // CPython slice index computation.
    let mut __out = Vec::new();
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    if __step > 0 {
        let __lo = match __start {
            None => 0,
            Some(__s) if __s < 0 => (__s + __len).max(0),
            Some(__s) => __s.min(__len),
        };
        let __hi = match __stop {
            None => __len,
            Some(__s) if __s < 0 => (__s + __len).max(0),
            Some(__s) => __s.min(__len),
        };
        let mut __i = __lo;
        while __i < __hi {
            __out.push(__i as usize);
            __i += __step;
        }
    } else {
        let __lo = match __start {
            None => __len - 1,
            Some(__s) if __s < 0 => __s + __len,
            Some(__s) => __s.min(__len - 1),
        };
        let __hi = match __stop {
            None => -1,
            Some(__s) if __s < 0 => __s + __len,
            Some(__s) => __s.min(__len - 1),
        };
        let mut __i = __lo;
        while __i > __hi {
            if __i >= 0 {
                __out.push(__i as usize);
            }
            __i += __step;
        }
    }
    __out
}
fn __xlate_py_slice(
    __container: __XlatePyVal,
    __start: Option<__XlatePyVal>,
    __stop: Option<__XlatePyVal>,
    __step: Option<__XlatePyVal>,
) -> __XlatePyVal {
    use __XlatePyVal::*;
    let __bound = |__v: &Option<__XlatePyVal>| -> Option<i128> {
        match __v {
            None => None,
            Some(Null) => None,
            Some(__other) => match __xlate_py_int_val(__other) {
                Some(__n) => Some(__n),
                None => __xlate_raise(
                    "TypeError",
                    format!("slice indices must be integers or None or have an __index__ method"),
                ),
            },
        }
    };
    let __start = __bound(&__start);
    let __stop = __bound(&__stop);
    let __step = __bound(&__step).unwrap_or(1);
    match &__container {
        List(__xs) => List(
            __xlate_py_slice_indices(__xs.len() as i128, __start, __stop, __step)
                .into_iter()
                .map(|__i| __xs[__i].clone())
                .collect(),
        ),
        Tuple(__xs) => Tuple(
            __xlate_py_slice_indices(__xs.len() as i128, __start, __stop, __step)
                .into_iter()
                .map(|__i| __xs[__i].clone())
                .collect(),
        ),
        Str(__s) => {
            let __chars: Vec<char> = __s.chars().collect();
            Str(__xlate_py_slice_indices(__chars.len() as i128, __start, __stop, __step)
                .into_iter()
                .map(|__i| __chars[__i])
                .collect())
        }
        Bytes(__b) => Bytes(
            __xlate_py_slice_indices(__b.len() as i128, __start, __stop, __step)
                .into_iter()
                .map(|__i| __b[__i])
                .collect(),
        ),
        _ => __xlate_raise(
            "TypeError",
            format!("'{}' object is not subscriptable", __xlate_py_type_name(&__container)),
        ),
    }
}
fn __xlate_py_len(__v: &__XlatePyVal) -> i128 {
    use __XlatePyVal::*;
    match __v {
        Str(__s) => __s.chars().count() as i128,
        Bytes(__b) => __b.len() as i128,
        List(__xs) | Tuple(__xs) | Set(__xs) => __xs.len() as i128,
        Dict(__pairs) => __pairs.len() as i128,
        Object(_, __t, __fields, _) if __t == "Embed" => {
            // discord.py Embed.__len__: total characters of
            // title, description, footer text, author name and
            // every field name/value.
            let __chars = |__v: Option<&__XlatePyVal>| match __v {
                Some(Str(__s)) => __s.chars().count() as i128,
                _ => 0,
            };
            let __field = |__n: &str| {
                __fields.iter().find(|(__k, _)| __k == __n).map(|(_, __v)| __v)
            };
            let __proxy = |__n: &str, __sub: &str| match __field(__n) {
                Some(Object(_, _, __pf, _)) => {
                    __chars(__pf.iter().find(|(__k, _)| __k == __sub).map(|(_, __v)| __v))
                }
                _ => 0,
            };
            let mut __total = __chars(__field("title")) + __chars(__field("description"))
                + __proxy("footer", "text") + __proxy("author", "name");
            if let Some(List(__xs)) = __field("fields") {
                for __f in __xs {
                    if let Object(_, _, __pf, _) = __f {
                        for __sub in ["name", "value"] {
                            __total += __chars(
                                __pf.iter().find(|(__k, _)| __k == __sub).map(|(_, __v)| __v),
                            );
                        }
                    }
                }
            }
            __total
        }
        _ => __xlate_raise(
            "TypeError",
            format!("object of type '{}' has no len()", __xlate_py_type_name(__v)),
        ),
    }
}
fn __xlate_py_to_int(__v: &__XlatePyVal) -> i128 {
    use __XlatePyVal::*;
    match __v {
        Bool(__b) => *__b as i128,
        Int(__n) => *__n,
        Float(__f) => {
            if __f.is_nan() {
                __xlate_raise("ValueError", "cannot convert float NaN to integer".to_string());
            }
            if __f.is_infinite() {
                __xlate_raise("OverflowError", "cannot convert float infinity to integer".to_string());
            }
            *__f as i128
        }
        Str(__s) => {
            let __t = __s.trim().replace('_', "");
            let (__sign, __digits) = if let Some(__rest) = __t.strip_prefix('-') {
                (-1i128, __rest)
            } else if let Some(__rest) = __t.strip_prefix('+') {
                (1i128, __rest)
            } else {
                (1i128, __t.as_str())
            };
            if __digits.is_empty() || !__digits.chars().all(|__c| __c.is_ascii_digit()) {
                __xlate_raise(
                    "ValueError",
                    format!("invalid literal for int() with base 10: {}", __xlate_py_str_repr(__s)),
                );
            }
            match __digits.parse::<i128>() {
                Ok(__n) => __sign * __n,
                Err(_) => __xlate_raise(
                    "OverflowError",
                    "integer literal exceeds the modelled range".to_string(),
                ),
            }
        }
        Bytes(__b) => match std::str::from_utf8(__b) {
            Ok(__s) => __xlate_py_to_int(&Str(__s.to_string())),
            Err(_) => __xlate_raise("ValueError", "invalid literal for int()".to_string()),
        },
        _ => __xlate_raise(
            "TypeError",
            format!(
                "int() argument must be a string, a bytes-like object or a real number, not '{}'",
                __xlate_py_type_name(__v)
            ),
        ),
    }
}
fn __xlate_py_to_float(__v: &__XlatePyVal) -> f64 {
    use __XlatePyVal::*;
    match __v {
        Bool(__b) => *__b as i128 as f64,
        Int(__n) => *__n as f64,
        Float(__f) => *__f,
        Str(__s) => {
            let __t = __s.trim().replace('_', "");
            let __low = __t.to_lowercase();
            match __low.as_str() {
                "inf" | "+inf" | "infinity" | "+infinity" => return f64::INFINITY,
                "-inf" | "-infinity" => return f64::NEG_INFINITY,
                "nan" | "+nan" | "-nan" => return f64::NAN,
                _ => {}
            }
            match __t.parse::<f64>() {
                Ok(__f) => __f,
                Err(_) => __xlate_raise(
                    "ValueError",
                    format!("could not convert string to float: {}", __xlate_py_str_repr(__s)),
                ),
            }
        }
        Bytes(__b) => match std::str::from_utf8(__b) {
            Ok(__s) => __xlate_py_to_float(&Str(__s.to_string())),
            Err(_) => __xlate_raise("ValueError", "could not convert bytes to float".to_string()),
        },
        _ => __xlate_raise(
            "TypeError",
            format!(
                "float() argument must be a string or a real number, not '{}'",
                __xlate_py_type_name(__v)
            ),
        ),
    }
}
fn __xlate_py_builtin(__name: &str, __args: Vec<__XlatePyVal>) -> __XlatePyVal {
    use __XlatePyVal::*;
    let __arity = |__lo: usize, __hi: usize| {
        if __args.len() < __lo || __args.len() > __hi {
            __xlate_raise(
                "TypeError",
                format!("{}() takes from {} to {} positional arguments but {} were given", __name, __lo, __hi, __args.len()),
            );
        }
    };
    match __name {
        "len" => {
            __arity(1, 1);
            Int(__xlate_py_len(&__args[0]))
        }
        "bool" => {
            __arity(0, 1);
            Bool(__args.first().is_some_and(__xlate_py_truthy))
        }
        "int" => {
            __arity(0, 2);
            if __args.is_empty() {
                return Int(0);
            }
            if __args.len() == 2 {
                let __base = __xlate_py_to_int(&__args[1]);
                let __s = match &__args[0] {
                    Str(__s) => __s.trim().replace('_', ""),
                    Bytes(__b) => String::from_utf8_lossy(__b).trim().replace('_', ""),
                    _ => __xlate_raise("TypeError", "int() can't convert non-string with explicit base".to_string()),
                };
                if __base == 0 {
                    let __t = __s.trim_start_matches(['+', '-']);
                    let __detected = if __t.starts_with("0x") || __t.starts_with("0X") {
                        16
                    } else if __t.starts_with("0o") || __t.starts_with("0O") {
                        8
                    } else if __t.starts_with("0b") || __t.starts_with("0B") {
                        2
                    } else {
                        10
                    };
                    return __xlate_py_builtin("int", vec![Str(__s), Int(__detected)]);
                }
                if !(2..=36).contains(&__base) {
                    __xlate_raise("ValueError", "int() base must be >= 2 and <= 36, or 0".to_string());
                }
                let (__sign, __digits) = if let Some(__r) = __s.strip_prefix('-') {
                    (-1i128, __r)
                } else if let Some(__r) = __s.strip_prefix('+') {
                    (1i128, __r)
                } else {
                    (1i128, __s.as_str())
                };
                let __digits = match __base {
                    16 => __digits.strip_prefix("0x").or_else(|| __digits.strip_prefix("0X")).unwrap_or(__digits),
                    8 => __digits.strip_prefix("0o").or_else(|| __digits.strip_prefix("0O")).unwrap_or(__digits),
                    2 => __digits.strip_prefix("0b").or_else(|| __digits.strip_prefix("0B")).unwrap_or(__digits),
                    _ => __digits,
                };
                return match i128::from_str_radix(__digits, __base as u32) {
                    Ok(__n) => Int(__sign * __n),
                    Err(_) => __xlate_raise(
                        "ValueError",
                        format!("invalid literal for int() with base {}: {}", __base, __xlate_py_repr(&__args[0])),
                    ),
                };
            }
            Int(__xlate_py_to_int(&__args[0]))
        }
        "float" => {
            __arity(0, 1);
            if __args.is_empty() {
                return Float(0.0);
            }
            Float(__xlate_py_to_float(&__args[0]))
        }
        "str" => {
            __arity(0, 1);
            if __args.is_empty() {
                return Str(String::new());
            }
            Str(__xlate_py_str(&__args[0]))
        }
        "repr" => {
            __arity(1, 1);
            Str(__xlate_py_repr(&__args[0]))
        }
        "abs" => {
            __arity(1, 1);
            match &__args[0] {
                Bool(__b) => Int(*__b as i128),
                Int(__n) => match __n.checked_abs() {
                    Some(__v) => Int(__v),
                    None => __xlate_raise("OverflowError", "integer result exceeds the modelled range".to_string()),
                },
                Float(__f) => Float(__f.abs()),
                _ => __xlate_raise("TypeError", format!("bad operand type for abs(): '{}'", __xlate_py_type_name(&__args[0]))),
            }
        }
        "round" => {
            __arity(1, 2);
            let __ndigits: Option<i128> = match __args.get(1) {
                None | Some(Null) => None,
                Some(__v) => Some(__xlate_py_to_int(__v)),
            };
            match (&__args[0], __ndigits) {
                (Bool(__b), None) => Int(*__b as i128),
                (Int(__n), None) => Int(*__n),
                (Int(__n), Some(__d)) => {
                    if __d >= 0 {
                        Int(*__n)
                    } else {
                        let __factor = 10i128.checked_pow((-__d) as u32);
                        match __factor {
                            Some(__f) => {
                                let (__q, __r) = __xlate_py_floor_divmod_i128(*__n, __f);
                                let __half = __f / 2;
                                let __rounded = if __r > __half || (__r == __half && __q % 2 != 0) {
                                    __q + 1
                                } else {
                                    __q
                                };
                                Int(__rounded * __f)
                            }
                            None => Int(0),
                        }
                    }
                }
                _ => {
                    let __x = __xlate_py_to_float(&__args[0]);
                    match __ndigits {
                        None => {
                            if __x.is_nan() {
                                __xlate_raise("ValueError", "cannot convert float NaN to integer".to_string());
                            }
                            if __x.is_infinite() {
                                __xlate_raise("OverflowError", "cannot convert float infinity to integer".to_string());
                            }
                            Int(__x.round_ties_even() as i128)
                        }
                        Some(__d) => {
                            // CPython round uses correct decimal
                            // rounding of the binary value; the
                            // scale-and-ties-even form matches for
                            // the common range.
                            let __factor = 10f64.powi(__d.clamp(-300, 300) as i32);
                            Float((__x * __factor).round_ties_even() / __factor)
                        }
                    }
                }
            }
        }
        "divmod" => {
            __arity(2, 2);
            let __q = __xlate_py_binop("//", __args[0].clone(), __args[1].clone());
            let __r = __xlate_py_binop("%", __args[0].clone(), __args[1].clone());
            Tuple(vec![__q, __r])
        }
        "chr" => {
            __arity(1, 1);
            let __n = __xlate_py_to_int(&__args[0]);
            if __n < 0 || __n > 0x10FFFF {
                __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string());
            }
            match char::from_u32(__n as u32) {
                Some(__c) => Str(__c.to_string()),
                None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
            }
        }
        "ord" => {
            __arity(1, 1);
            match &__args[0] {
                Str(__s) if __s.chars().count() == 1 => Int(__s.chars().next().unwrap() as i128),
                Bytes(__b) if __b.len() == 1 => Int(__b[0] as i128),
                Str(__s) => __xlate_raise(
                    "TypeError",
                    format!("ord() expected a character, but string of length {} found", __s.chars().count()),
                ),
                _ => __xlate_raise("TypeError", format!("ord() expected string of length 1, but {} found", __xlate_py_type_name(&__args[0]))),
            }
        }
        "hex" | "oct" | "bin" => {
            __arity(1, 1);
            let __n = match __xlate_py_int_val(&__args[0]) {
                Some(__n) => __n,
                None => __xlate_raise("TypeError", format!("'{}' object cannot be interpreted as an integer", __xlate_py_type_name(&__args[0]))),
            };
            let (__prefix, __digits) = match __name {
                "hex" => ("0x", format!("{:x}", __n.unsigned_abs())),
                "oct" => ("0o", format!("{:o}", __n.unsigned_abs())),
                _ => ("0b", format!("{:b}", __n.unsigned_abs())),
            };
            Str(format!("{}{}{}", if __n < 0 { "-" } else { "" }, __prefix, __digits))
        }
        "min" | "max" => {
            if __args.is_empty() {
                __xlate_raise("TypeError", format!("{} expected at least 1 argument, got 0", __name));
            }
            let __items: Vec<__XlatePyVal> = if __args.len() == 1 {
                __xlate_py_items(__args[0].clone())
            } else {
                __args.clone()
            };
            if __items.is_empty() {
                __xlate_raise("ValueError", format!("{}() iterable argument is empty", __name));
            }
            let mut __best = __items[0].clone();
            for __item in &__items[1..] {
                let __ord = match __xlate_py_cmp(__item, &__best) {
                    Some(__o) => __o,
                    None => {
                        if __xlate_py_is_num(__item) && __xlate_py_is_num(&__best) {
                            continue;
                        }
                        __xlate_raise(
                            "TypeError",
                            format!(
                                "'<' not supported between instances of '{}' and '{}'",
                                __xlate_py_type_name(__item),
                                __xlate_py_type_name(&__best)
                            ),
                        );
                    }
                };
                let __take = if __name == "min" {
                    __ord == std::cmp::Ordering::Less
                } else {
                    __ord == std::cmp::Ordering::Greater
                };
                if __take {
                    __best = __item.clone();
                }
            }
            __best
        }
        "sum" => {
            __arity(1, 2);
            let mut __acc = __args.get(1).cloned().unwrap_or(Int(0));
            for __item in __xlate_py_items(__args[0].clone()) {
                __acc = __xlate_py_binop("+", __acc, __item);
            }
            __acc
        }
        "sorted" => {
            __arity(1, 1);
            __xlate_py_sorted_of(__args[0].clone())
        }
        "reversed" => {
            __arity(1, 1);
            match &__args[0] {
                Str(__s) => Str(__s.chars().rev().collect()),
                Bytes(__b) => Bytes(__b.iter().rev().cloned().collect()),
                List(__xs) | Tuple(__xs) => List(__xs.iter().rev().cloned().collect()),
                Dict(__pairs) => List(__pairs.iter().rev().map(|(__k, _)| __k.clone()).collect()),
                _ => __xlate_raise("TypeError", format!("'{}' object is not reversible", __xlate_py_type_name(&__args[0]))),
            }
        }
        "any" | "all" => {
            __arity(1, 1);
            let __items = __xlate_py_items(__args[0].clone());
            Bool(if __name == "any" {
                __items.iter().any(__xlate_py_truthy)
            } else {
                __items.iter().all(__xlate_py_truthy)
            })
        }
        "bytes" => {
            __arity(0, 1);
            if __args.is_empty() {
                return Bytes(Vec::new());
            }
            match &__args[0] {
                Bytes(__b) => Bytes(__b.clone()),
                Str(__s) => Bytes(__s.as_bytes().to_vec()),
                Int(__n) => {
                    if *__n < 0 {
                        __xlate_raise("ValueError", "negative count".to_string());
                    }
                    Bytes(vec![0u8; (*__n).min(100_000_000) as usize])
                }
                __other => {
                    let mut __out = Vec::new();
                    for __item in __xlate_py_items(__other.clone()) {
                        match __xlate_py_int_val(&__item) {
                            Some(__n) if (0..=255).contains(&__n) => __out.push(__n as u8),
                            _ => __xlate_raise("ValueError", "bytes must be in range(0, 256)".to_string()),
                        }
                    }
                    Bytes(__out)
                }
            }
        }
        _ => __xlate_raise("NameError", format!("name '{}' is not defined", __name)),
    }
}
fn __xlate_py_method(__recv: __XlatePyVal, __name: &str, __args: Vec<__XlatePyVal>) -> __XlatePyVal {
    // Pure methods on modelled values (no mutation: the
    // converter only emits this for methods whose result is a
    // new value, so cloning the receiver is exact).
    use __XlatePyVal::*;
    let __no_attr = |__recv: &__XlatePyVal| -> ! {
        __xlate_raise(
            "AttributeError",
            format!("'{}' object has no attribute '{}'", __xlate_py_type_name(__recv), __name),
        )
    };
    match (&__recv, __name) {
        (Dict(__pairs), "get") => {
            if __args.is_empty() || __args.len() > 2 {
                __xlate_raise("TypeError", format!("get expected at most 2 arguments, got {}", __args.len()));
            }
            match __pairs.iter().find(|(__k, _)| __xlate_py_eq(__k, &__args[0])) {
                Some((_, __v)) => __v.clone(),
                None => __args.get(1).cloned().unwrap_or(Null),
            }
        }
        (Dict(__pairs), "keys") => List(__pairs.iter().map(|(__k, _)| __k.clone()).collect()),
        (Dict(__pairs), "values") => List(__pairs.iter().map(|(_, __v)| __v.clone()).collect()),
        (Dict(__pairs), "items") => List(__pairs.iter().map(|(__k, __v)| Tuple(vec![__k.clone(), __v.clone()])).collect()),
        (Dict(_), "copy") => __recv.clone(),
        (List(_), "copy") => __recv.clone(),
        (Set(_), "copy") => __recv.clone(),
        (List(__xs), "count") | (Tuple(__xs), "count") => {
            if __args.len() != 1 {
                __xlate_raise("TypeError", format!("count() takes exactly one argument ({} given)", __args.len()));
            }
            Int(__xs.iter().filter(|__x| __xlate_py_eq(__x, &__args[0])).count() as i128)
        }
        (List(__xs), "index") | (Tuple(__xs), "index") => {
            let __start = __args.get(1).map(|__v| __xlate_py_to_int(__v)).unwrap_or(0);
            let __stop = __args.get(2).map(|__v| __xlate_py_to_int(__v)).unwrap_or(__xs.len() as i128);
            let __lo = if __start < 0 { (__start + __xs.len() as i128).max(0) } else { __start.min(__xs.len() as i128) };
            let __hi = if __stop < 0 { (__stop + __xs.len() as i128).max(0) } else { __stop.min(__xs.len() as i128) };
            let mut __i = __lo;
            while __i < __hi {
                if __xlate_py_eq(&__xs[__i as usize], &__args[0]) {
                    return Int(__i);
                }
                __i += 1;
            }
            __xlate_raise("ValueError", format!("{} is not in list", __xlate_py_repr(&__args[0])))
        }
        (Set(__xs), "union") => {
            let mut __out = __xs.clone();
            for __arg in &__args {
                for __item in __xlate_py_items(__arg.clone()) {
                    if !__out.iter().any(|__u| __xlate_py_eq(__u, &__item)) {
                        __out.push(__item);
                    }
                }
            }
            Set(__out)
        }
        (Set(__xs), "intersection") => {
            let mut __out = __xs.clone();
            for __arg in &__args {
                let __items = __xlate_py_items(__arg.clone());
                __out.retain(|__u| __items.iter().any(|__w| __xlate_py_eq(__u, __w)));
            }
            Set(__out)
        }
        (Set(__xs), "difference") => {
            let mut __out = __xs.clone();
            for __arg in &__args {
                let __items = __xlate_py_items(__arg.clone());
                __out.retain(|__u| !__items.iter().any(|__w| __xlate_py_eq(__u, __w)));
            }
            Set(__out)
        }
        (Set(__xs), "symmetric_difference") => {
            let __items = __xlate_py_items(__args[0].clone());
            let mut __out: Vec<__XlatePyVal> = __xs.iter().filter(|__u| !__items.iter().any(|__w| __xlate_py_eq(__u, __w))).cloned().collect();
            for __item in __items {
                if !__xs.iter().any(|__u| __xlate_py_eq(__u, &__item)) {
                    __out.push(__item);
                }
            }
            Set(__out)
        }
        (Set(__xs), "issubset") => {
            let __items = __xlate_py_items(__args[0].clone());
            Bool(__xs.iter().all(|__u| __items.iter().any(|__w| __xlate_py_eq(__u, __w))))
        }
        (Set(__xs), "issuperset") => {
            let __items = __xlate_py_items(__args[0].clone());
            Bool(__items.iter().all(|__u| __xs.iter().any(|__w| __xlate_py_eq(__u, __w))))
        }
        (Set(__xs), "isdisjoint") => {
            let __items = __xlate_py_items(__args[0].clone());
            Bool(!__xs.iter().any(|__u| __items.iter().any(|__w| __xlate_py_eq(__u, __w))))
        }
        (Str(__s), _) => __xlate_py_str_method(__s, __name, &__args),
        (Bytes(__b), _) => __xlate_py_bytes_method(__b, __name, &__args),
        (Int(__n), "bit_length") => Int(if *__n == 0 { 0 } else { 128 - __n.unsigned_abs().leading_zeros() as i128 }),
        (Float(__f), "is_integer") => Bool(__f.fract() == 0.0 && __f.is_finite()),
        (Object(_, __t, __fields, _), __m) => {
            // Modelled object methods (batch27): the payload
            // dict captured at conversion time backs to_dict();
            // flag objects answer subset questions from their
            // value field; PermissionOverwrite.pair() rebuilds
            // the two Permissions objects from the captured
            // allow/deny bitfields.
            let __field = |__n: &str| {
                __fields.iter().find(|(__k, _)| __k == __n).map(|(_, __v)| __v.clone())
            };
            match __m {
                "to_dict" => match __field("__xlate_dict") {
                    Some(__d) => __d,
                    None => __no_attr(&__recv),
                },
                "copy" => __recv.clone(),
                "pair" => {
                    let __bits = |__n: &str| match __field(__n) {
                        Some(Int(__v)) => __v,
                        _ => 0,
                    };
                    let __perm = |__v: i128| {
                        Object(
                            format!("<Permissions value={}>", __v),
                            "Permissions".to_string(),
                            vec![("value".to_string(), Int(__v))],
                            vec!["Permissions".to_string()],
                        )
                    };
                    Tuple(vec![__perm(__bits("__xlate_allow")), __perm(__bits("__xlate_deny"))])
                }
                "is_subset" | "is_superset" | "is_strict_subset" | "is_strict_superset" => {
                    let __mine = match __field("value") {
                        Some(Int(__v)) => __v,
                        _ => __no_attr(&__recv),
                    };
                    let __other = match __args.first() {
                        Some(Object(_, _, __of, _)) => {
                            match __of.iter().find(|(__k, _)| __k == "value") {
                                Some((_, Int(__v))) => *__v,
                                _ => __xlate_raise("TypeError", "expected a flag object".to_string()),
                            }
                        }
                        _ => __xlate_raise("TypeError", "expected a flag object".to_string()),
                    };
                    Bool(match __m {
                        "is_subset" => __mine & __other == __mine,
                        "is_superset" => __mine & __other == __other,
                        "is_strict_subset" => __mine & __other == __mine && __mine != __other,
                        _ => __mine & __other == __other && __mine != __other,
                    })
                }
                "is_empty" => {
                    let __bits = |__n: &str| match __field(__n) {
                        Some(Int(__v)) => __v,
                        _ => 0,
                    };
                    Bool(__bits("__xlate_allow") == 0 && __bits("__xlate_deny") == 0)
                }
                "get" | "keys" | "values" | "items" => {
                    // SimpleNamespace-style objects: delegate to
                    // the captured __dict__.
                    let __d = Dict(
                        __fields.iter()
                            .filter(|(__k, _)| !__k.starts_with("__xlate_"))
                            .map(|(__k, __v)| (Str(__k.clone()), __v.clone()))
                            .collect(),
                    );
                    __xlate_py_method(__d, __m, __args)
                }
                _ => __no_attr(&__recv),
            }
        }
        _ => __no_attr(&__recv),
    }
}
fn __xlate_py_str_arg(__args: &[__XlatePyVal], __i: usize, __name: &str) -> String {
    match __args.get(__i) {
        Some(__XlatePyVal::Str(__s)) => __s.clone(),
        Some(__other) => __xlate_raise(
            "TypeError",
            format!("{} arg must be str, not {}", __name, __xlate_py_type_name(__other)),
        ),
        None => __xlate_raise("TypeError", format!("{} expected at least {} argument(s)", __name, __i + 1)),
    }
}
fn __xlate_py_str_method(__s: &str, __name: &str, __args: &[__XlatePyVal]) -> __XlatePyVal {
    use __XlatePyVal::*;
    let __chars: Vec<char> = __s.chars().collect();
    match __name {
        "lower" => Str(__s.to_lowercase()),
        "upper" => Str(__s.to_uppercase()),
        "title" => {
            let mut __out = String::new();
            let mut __prev_alpha = false;
            for __c in __s.chars() {
                if __c.is_alphabetic() {
                    if __prev_alpha {
                        __out.extend(__c.to_lowercase());
                    } else {
                        __out.extend(__c.to_uppercase());
                    }
                    __prev_alpha = true;
                } else {
                    __out.push(__c);
                    __prev_alpha = false;
                }
            }
            Str(__out)
        }
        "capitalize" => {
            let mut __it = __s.chars();
            match __it.next() {
                None => Str(String::new()),
                Some(__first) => Str(
                    __first.to_uppercase().collect::<String>()
                        + &__it.as_str().to_lowercase(),
                ),
            }
        }
        "swapcase" => Str(__s
            .chars()
            .flat_map(|__c| {
                if __c.is_uppercase() {
                    __c.to_lowercase().collect::<Vec<_>>()
                } else {
                    __c.to_uppercase().collect::<Vec<_>>()
                }
            })
            .collect()),
        "strip" | "lstrip" | "rstrip" => {
            let __set: Option<Vec<char>> = match __args.first() {
                None | Some(Null) => None,
                Some(Str(__c)) => Some(__c.chars().collect()),
                Some(__other) => __xlate_raise("TypeError", format!("strip arg must be str or None, not {}", __xlate_py_type_name(__other))),
            };
            let __is_stripped = |__c: char| match &__set {
                None => __c.is_whitespace(),
                Some(__set) => __set.contains(&__c),
            };
            let __start = if __name == "rstrip" {
                0
            } else {
                __chars.iter().position(|__c| !__is_stripped(*__c)).unwrap_or(__chars.len())
            };
            let __end = if __name == "lstrip" {
                __chars.len()
            } else {
                __chars.iter().rposition(|__c| !__is_stripped(*__c)).map(|__i| __i + 1).unwrap_or(0)
            };
            if __start >= __end {
                Str(String::new())
            } else {
                Str(__chars[__start..__end].iter().collect())
            }
        }
        "split" | "rsplit" => {
            let __maxsplit = __args.get(1).map(|__v| __xlate_py_to_int(__v)).unwrap_or(-1);
            match __args.first() {
                None | Some(Null) => {
                    // Whitespace split: runs of whitespace, no empties.
                    let mut __parts: Vec<String> = Vec::new();
                    let mut __cur = String::new();
                    let mut __splits = 0i128;
                    let mut __idx = 0usize;
                    let __total = __chars.len();
                    while __idx < __total {
                        if __maxsplit >= 0 && __splits >= __maxsplit {
                            // Remainder, stripped of leading whitespace
                            // only when a split already happened.
                            let __rest: String = __chars[__idx..].iter().collect();
                            let __rest = if __parts.is_empty() && __cur.is_empty() {
                                __rest.trim_start().to_string()
                            } else {
                                __rest
                            };
                            if !__rest.is_empty() || !__cur.is_empty() {
                                __parts.push(format!("{}{}", __cur, __rest));
                            }
                            __cur = String::new();
                            break;
                        }
                        let __c = __chars[__idx];
                        if __c.is_whitespace() {
                            if !__cur.is_empty() {
                                __parts.push(std::mem::take(&mut __cur));
                                __splits += 1;
                            }
                            __idx += 1;
                        } else {
                            __cur.push(__c);
                            __idx += 1;
                        }
                    }
                    if !__cur.is_empty() {
                        __parts.push(__cur);
                    }
                    if __name == "rsplit" && __maxsplit >= 0 {
                        // Recompute from the right for bounded rsplit.
                        let __all: Vec<String> = __s.split_whitespace().map(|__p| __p.to_string()).collect();
                        if (__all.len() as i128) > __maxsplit {
                            let __cut = __all.len() - __maxsplit as usize;
                            let __head = __all[..__cut].join(" ");
                            // Head must be the original text up to the
                            // cut point; approximate with single spaces
                            // only when the original used them.  Exact
                            // reconstruction: find the byte offset.
                            let _ = __head;
                            let mut __seen = 0usize;
                            let mut __pos = __s.len();
                            let mut __in_word = false;
                            for (__bi, __c) in __s.char_indices().rev() {
                                if __c.is_whitespace() {
                                    if __in_word {
                                        __seen += 1;
                                        if __seen == __maxsplit as usize {
                                            __pos = __bi;
                                            break;
                                        }
                                        __in_word = false;
                                    }
                                } else {
                                    __in_word = true;
                                }
                            }
                            let mut __out = vec![__s[..__pos].trim_end().to_string()];
                            __out.extend(__all[__cut..].iter().cloned());
                            return List(__out.into_iter().map(Str).collect());
                        }
                        return List(__all.into_iter().map(Str).collect());
                    }
                    List(__parts.into_iter().map(Str).collect())
                }
                Some(Str(__sep)) => {
                    if __sep.is_empty() {
                        __xlate_raise("ValueError", "empty separator".to_string());
                    }
                    let __parts: Vec<String> = if __maxsplit < 0 {
                        __s.split(__sep.as_str()).map(|__p| __p.to_string()).collect()
                    } else if __name == "split" {
                        __s.splitn(__maxsplit as usize + 1, __sep.as_str()).map(|__p| __p.to_string()).collect()
                    } else {
                        let mut __rev: Vec<String> = __s.rsplitn(__maxsplit as usize + 1, __sep.as_str()).map(|__p| __p.to_string()).collect();
                        __rev.reverse();
                        __rev
                    };
                    List(__parts.into_iter().map(Str).collect())
                }
                Some(__other) => __xlate_raise("TypeError", format!("must be str or None, not {}", __xlate_py_type_name(__other))),
            }
        }
        "splitlines" => {
            let __keep = __args.first().is_some_and(__xlate_py_truthy);
            let mut __out: Vec<__XlatePyVal> = Vec::new();
            let mut __cur = String::new();
            let mut __it = __s.chars().peekable();
            while let Some(__c) = __it.next() {
                if __c == '\n' || __c == '\r' {
                    if __c == '\r' && __it.peek() == Some(&'\n') {
                        __it.next();
                        if __keep {
                            __cur.push_str("\r\n");
                        }
                    } else if __keep {
                        __cur.push(__c);
                    }
                    __out.push(Str(std::mem::take(&mut __cur)));
                } else {
                    __cur.push(__c);
                }
            }
            if !__cur.is_empty() {
                __out.push(Str(__cur));
            }
            List(__out)
        }
        "join" => {
            let __items = __xlate_py_items(__args[0].clone());
            let mut __parts: Vec<String> = Vec::new();
            for (__i, __item) in __items.iter().enumerate() {
                match __item {
                    Str(__p) => __parts.push(__p.clone()),
                    __other => __xlate_raise(
                        "TypeError",
                        format!("sequence item {}: expected str instance, {} found", __i, __xlate_py_type_name(__other)),
                    ),
                }
            }
            Str(__parts.join(__s))
        }
        "replace" => {
            let __old = __xlate_py_str_arg(__args, 0, "replace");
            let __new = __xlate_py_str_arg(__args, 1, "replace");
            let __count = __args.get(2).map(|__v| __xlate_py_to_int(__v)).unwrap_or(-1);
            if __count < 0 {
                Str(__s.replace(&__old, &__new))
            } else {
                Str(__s.replacen(&__old, &__new, __count as usize))
            }
        }
        "startswith" | "endswith" => {
            let __prefixes: Vec<String> = match __args.first() {
                Some(Str(__p)) => vec![__p.clone()],
                Some(Tuple(__xs)) => __xs
                    .iter()
                    .map(|__x| match __x {
                        Str(__p) => __p.clone(),
                        __other => __xlate_raise("TypeError", format!("tuple for {} must only contain str, not {}", __name, __xlate_py_type_name(__other))),
                    })
                    .collect(),
                Some(__other) => __xlate_raise("TypeError", format!("{} first arg must be str or a tuple of str, not {}", __name, __xlate_py_type_name(__other))),
                None => __xlate_raise("TypeError", format!("{} expected at least 1 argument", __name)),
            };
            // Optional start/end bounds.
            let __start = __args.get(1).map(|__v| __xlate_py_to_int(__v));
            let __end = __args.get(2).map(|__v| __xlate_py_to_int(__v));
            let __len = __chars.len() as i128;
            let __lo = match __start {
                None => 0,
                Some(__v) if __v < 0 => (__v + __len).max(0),
                Some(__v) => __v.min(__len),
            };
            let __hi = match __end {
                None => __len,
                Some(__v) if __v < 0 => (__v + __len).max(0),
                Some(__v) => __v.min(__len),
            };
            let __sub: String = if __lo >= __hi {
                String::new()
            } else {
                __chars[__lo as usize..__hi as usize].iter().collect()
            };
            Bool(__prefixes.iter().any(|__p| {
                if __name == "startswith" {
                    __sub.starts_with(__p.as_str())
                } else {
                    __sub.ends_with(__p.as_str())
                }
            }))
        }
        "find" | "rfind" | "index" | "rindex" | "count" => {
            let __sub = __xlate_py_str_arg(__args, 0, __name);
            let __start = __args.get(1).map(|__v| __xlate_py_to_int(__v));
            let __end = __args.get(2).map(|__v| __xlate_py_to_int(__v));
            let __len = __chars.len() as i128;
            let __lo = match __start {
                None => 0,
                Some(__v) if __v < 0 => (__v + __len).max(0),
                Some(__v) => __v.min(__len),
            };
            let __hi = match __end {
                None => __len,
                Some(__v) if __v < 0 => (__v + __len).max(0),
                Some(__v) => __v.min(__len),
            };
            let __hay: String = if __lo >= __hi {
                String::new()
            } else {
                __chars[__lo as usize..__hi as usize].iter().collect()
            };
            let __char_pos = |__byte_pos: usize| -> i128 {
                __lo + __hay[..__byte_pos].chars().count() as i128
            };
            match __name {
                "count" => {
                    if __sub.is_empty() {
                        Int(__hay.chars().count() as i128 + 1)
                    } else {
                        Int(__hay.matches(&__sub).count() as i128)
                    }
                }
                "find" => Int(__hay.find(&__sub).map(__char_pos).unwrap_or(-1)),
                "rfind" => Int(__hay.rfind(&__sub).map(__char_pos).unwrap_or(-1)),
                "index" => match __hay.find(&__sub) {
                    Some(__p) => Int(__char_pos(__p)),
                    None => __xlate_raise("ValueError", "substring not found".to_string()),
                },
                _ => match __hay.rfind(&__sub) {
                    Some(__p) => Int(__char_pos(__p)),
                    None => __xlate_raise("ValueError", "substring not found".to_string()),
                },
            }
        }
        "isdigit" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_numeric())),
        "isdecimal" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_ascii_digit())),
        "isalpha" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_alphabetic())),
        "isalnum" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_alphanumeric())),
        "isspace" => Bool(!__s.is_empty() && __s.chars().all(|__c| __c.is_whitespace())),
        "isupper" => Bool(__s.chars().any(|__c| __c.is_alphabetic()) && !__s.chars().any(|__c| __c.is_lowercase())),
        "islower" => Bool(__s.chars().any(|__c| __c.is_alphabetic()) && !__s.chars().any(|__c| __c.is_uppercase())),
        "istitle" => {
            let mut __prev_alpha = false;
            let mut __any = false;
            for __c in __s.chars() {
                if __c.is_alphabetic() {
                    __any = true;
                    if __prev_alpha && __c.is_uppercase() {
                        return Bool(false);
                    }
                    if !__prev_alpha && __c.is_lowercase() {
                        return Bool(false);
                    }
                    __prev_alpha = true;
                } else {
                    __prev_alpha = false;
                }
            }
            Bool(__any)
        }
        "isidentifier" => {
            let mut __it = __s.chars();
            match __it.next() {
                None => Bool(false),
                Some(__first) => Bool(
                    (__first.is_alphabetic() || __first == '_')
                        && __it.all(|__c| __c.is_alphanumeric() || __c == '_'),
                ),
            }
        }
        "zfill" => {
            let __width = __xlate_py_to_int(&__args[0]);
            let __len = __chars.len() as i128;
            if __width <= __len {
                Str(__s.to_string())
            } else {
                let __pad = (__width - __len) as usize;
                if __s.starts_with(['+', '-']) {
                    Str(format!("{}{}{}", &__s[..1], "0".repeat(__pad), &__s[1..]))
                } else {
                    Str(format!("{}{}", "0".repeat(__pad), __s))
                }
            }
        }
        "ljust" | "rjust" | "center" => {
            let __width = __xlate_py_to_int(&__args[0]);
            let __fill = match __args.get(1) {
                None => ' ',
                Some(Str(__f)) if __f.chars().count() == 1 => __f.chars().next().unwrap(),
                _ => __xlate_raise("TypeError", "The fill character must be exactly one character long".to_string()),
            };
            let __len = __chars.len() as i128;
            if __width <= __len {
                Str(__s.to_string())
            } else {
                let __pad = (__width - __len) as usize;
                match __name {
                    "ljust" => Str(format!("{}{}", __s, __fill.to_string().repeat(__pad))),
                    "rjust" => Str(format!("{}{}", __fill.to_string().repeat(__pad), __s)),
                    _ => {
                        let __left = __pad / 2 + (__pad & __width as usize & 1);
                        let __right = __pad - __left;
                        Str(format!(
                            "{}{}{}",
                            __fill.to_string().repeat(__left),
                            __s,
                            __fill.to_string().repeat(__right)
                        ))
                    }
                }
            }
        }
        "encode" => {
            let __enc = match __args.first() {
                None => "utf-8".to_string(),
                Some(Str(__e)) => __e.to_lowercase().replace('_', "-"),
                Some(__other) => __xlate_raise("TypeError", format!("encode() argument 1 must be str, not {}", __xlate_py_type_name(__other))),
            };
            match __enc.as_str() {
                "utf-8" | "utf8" => Bytes(__s.as_bytes().to_vec()),
                "ascii" | "us-ascii" => {
                    if __s.is_ascii() {
                        Bytes(__s.as_bytes().to_vec())
                    } else {
                        __xlate_raise("UnicodeEncodeError", "'ascii' codec can't encode characters in position 0: ordinal not in range(128)".to_string())
                    }
                }
                _ => __xlate_raise("LookupError", format!("unknown encoding: {}", __enc)),
            }
        }
        "format" => {
            // str.format with positional {} / {0} and attribute /
            // index access is not modelled here; the converter
            // does not emit this method.
            __xlate_raise("AttributeError", "'str' object has no attribute 'format'".to_string())
        }
        _ => __xlate_raise(
            "AttributeError",
            format!("'str' object has no attribute '{}'", __name),
        ),
    }
}
fn __xlate_py_bytes_method(__b: &[u8], __name: &str, __args: &[__XlatePyVal]) -> __XlatePyVal {
    use __XlatePyVal::*;
    match __name {
        "decode" => {
            let __enc = match __args.first() {
                None => "utf-8".to_string(),
                Some(Str(__e)) => __e.to_lowercase().replace('_', "-"),
                Some(__other) => __xlate_raise("TypeError", format!("decode() argument 1 must be str, not {}", __xlate_py_type_name(__other))),
            };
            let __errors = match __args.get(1) {
                None => "strict".to_string(),
                Some(Str(__e)) => __e.clone(),
                _ => "strict".to_string(),
            };
            match __enc.as_str() {
                "utf-8" | "utf8" => match __errors.as_str() {
                    "replace" => Str(String::from_utf8_lossy(__b).to_string()),
                    "ignore" => Str(String::from_utf8_lossy(__b).replace('\u{fffd}', "")),
                    _ => match std::str::from_utf8(__b) {
                        Ok(__s) => Str(__s.to_string()),
                        Err(__e) => __xlate_raise(
                            "UnicodeDecodeError",
                            format!("'utf-8' codec can't decode byte 0x{:02x} in position {}: invalid start byte", __b[__e.valid_up_to()], __e.valid_up_to()),
                        ),
                    },
                },
                "ascii" | "us-ascii" => {
                    if __b.is_ascii() {
                        Str(String::from_utf8_lossy(__b).to_string())
                    } else if __errors == "replace" {
                        Str(__b.iter().map(|__c| if *__c < 128 { *__c as char } else { '\u{fffd}' }).collect())
                    } else if __errors == "ignore" {
                        Str(__b.iter().filter(|__c| **__c < 128).map(|__c| *__c as char).collect())
                    } else {
                        __xlate_raise("UnicodeDecodeError", "'ascii' codec can't decode byte in position 0: ordinal not in range(128)".to_string())
                    }
                }
                "latin-1" | "latin1" | "iso-8859-1" => {
                    Str(__b.iter().map(|__c| *__c as char).collect())
                }
                _ => __xlate_raise("LookupError", format!("unknown encoding: {}", __enc)),
            }
        }
        "hex" => Str(__b.iter().map(|__c| format!("{:02x}", __c)).collect()),
        "startswith" | "endswith" => {
            let __prefixes: Vec<Vec<u8>> = match __args.first() {
                Some(Bytes(__p)) => vec![__p.clone()],
                Some(Tuple(__xs)) => __xs
                    .iter()
                    .map(|__x| match __x {
                        Bytes(__p) => __p.clone(),
                        __other => __xlate_raise("TypeError", format!("tuple for {} must only contain bytes, not {}", __name, __xlate_py_type_name(__other))),
                    })
                    .collect(),
                _ => __xlate_raise("TypeError", format!("{} first arg must be bytes or a tuple of bytes", __name)),
            };
            Bool(__prefixes.iter().any(|__p| {
                if __name == "startswith" {
                    __b.starts_with(__p.as_slice())
                } else {
                    __b.ends_with(__p.as_slice())
                }
            }))
        }
        "strip" | "lstrip" | "rstrip" => {
            let __set: Option<Vec<u8>> = match __args.first() {
                None | Some(Null) => None,
                Some(Bytes(__c)) => Some(__c.clone()),
                _ => __xlate_raise("TypeError", "strip arg must be bytes or None".to_string()),
            };
            let __is_stripped = |__c: u8| match &__set {
                None => __c.is_ascii_whitespace(),
                Some(__set) => __set.contains(&__c),
            };
            let __start = if __name == "rstrip" {
                0
            } else {
                __b.iter().position(|__c| !__is_stripped(*__c)).unwrap_or(__b.len())
            };
            let __end = if __name == "lstrip" {
                __b.len()
            } else {
                __b.iter().rposition(|__c| !__is_stripped(*__c)).map(|__i| __i + 1).unwrap_or(0)
            };
            if __start >= __end {
                Bytes(Vec::new())
            } else {
                Bytes(__b[__start..__end].to_vec())
            }
        }
        "lower" => Bytes(__b.to_ascii_lowercase()),
        "upper" => Bytes(__b.to_ascii_uppercase()),
        "split" | "rsplit" => {
            let __maxsplit = __args.get(1).map(|__v| __xlate_py_to_int(__v)).unwrap_or(-1);
            match __args.first() {
                None | Some(Null) => {
                    let __parts: Vec<__XlatePyVal> = __b
                        .split(|__c| __c.is_ascii_whitespace())
                        .filter(|__p| !__p.is_empty())
                        .map(|__p| Bytes(__p.to_vec()))
                        .collect();
                    List(__parts)
                }
                Some(Bytes(__sep)) => {
                    if __sep.is_empty() {
                        __xlate_raise("ValueError", "empty separator".to_string());
                    }
                    let mut __parts: Vec<Vec<u8>> = Vec::new();
                    let mut __rest: &[u8] = __b;
                    let mut __splits = 0i128;
                    if __name == "split" {
                        loop {
                            if __maxsplit >= 0 && __splits >= __maxsplit {
                                break;
                            }
                            match __rest.windows(__sep.len()).position(|__w| __w == __sep.as_slice()) {
                                Some(__pos) => {
                                    __parts.push(__rest[..__pos].to_vec());
                                    __rest = &__rest[__pos + __sep.len()..];
                                    __splits += 1;
                                }
                                None => break,
                            }
                        }
                        __parts.push(__rest.to_vec());
                    } else {
                        let mut __rev: Vec<Vec<u8>> = Vec::new();
                        loop {
                            if __maxsplit >= 0 && __splits >= __maxsplit {
                                break;
                            }
                            match __rest.windows(__sep.len()).rposition(|__w| __w == __sep.as_slice()) {
                                Some(__pos) => {
                                    __rev.push(__rest[__pos + __sep.len()..].to_vec());
                                    __rest = &__rest[..__pos];
                                    __splits += 1;
                                }
                                None => break,
                            }
                        }
                        __rev.push(__rest.to_vec());
                        __rev.reverse();
                        __parts = __rev;
                    }
                    List(__parts.into_iter().map(Bytes).collect())
                }
                _ => __xlate_raise("TypeError", "must be bytes or None".to_string()),
            }
        }
        "join" => {
            let __items = __xlate_py_items(__args[0].clone());
            let mut __out: Vec<u8> = Vec::new();
            for (__i, __item) in __items.iter().enumerate() {
                if __i > 0 {
                    __out.extend_from_slice(__b);
                }
                match __item {
                    Bytes(__p) => __out.extend_from_slice(__p),
                    __other => __xlate_raise(
                        "TypeError",
                        format!("sequence item {}: expected a bytes-like object, {} found", __i, __xlate_py_type_name(__other)),
                    ),
                }
            }
            Bytes(__out)
        }
        "replace" => {
            let __old = match __args.first() {
                Some(Bytes(__v)) => __v.clone(),
                _ => __xlate_raise("TypeError", "replace arg must be bytes".to_string()),
            };
            let __new = match __args.get(1) {
                Some(Bytes(__v)) => __v.clone(),
                _ => __xlate_raise("TypeError", "replace arg must be bytes".to_string()),
            };
            let __count = __args.get(2).map(|__v| __xlate_py_to_int(__v)).unwrap_or(-1);
            let mut __out: Vec<u8> = Vec::new();
            let mut __rest: &[u8] = __b;
            let mut __done = 0i128;
            if __old.is_empty() {
                // CPython inserts between every byte.
                let mut __positions = __b.len() + 1;
                if __count >= 0 {
                    __positions = __positions.min(__count as usize);
                }
                for __i in 0..__positions {
                    __out.extend_from_slice(&__new);
                    if __i < __b.len() {
                        __out.push(__b[__i]);
                    }
                }
                if __count >= 0 && (__count as usize) < __b.len() + 1 {
                    __out.extend_from_slice(&__b[__count as usize..]);
                }
                return Bytes(__out);
            }
            loop {
                if __count >= 0 && __done >= __count {
                    break;
                }
                match __rest.windows(__old.len()).position(|__w| __w == __old.as_slice()) {
                    Some(__pos) => {
                        __out.extend_from_slice(&__rest[..__pos]);
                        __out.extend_from_slice(&__new);
                        __rest = &__rest[__pos + __old.len()..];
                        __done += 1;
                    }
                    None => break,
                }
            }
            __out.extend_from_slice(__rest);
            Bytes(__out)
        }
        "find" | "rfind" | "index" | "rindex" | "count" => {
            let __sub = match __args.first() {
                Some(Bytes(__v)) => __v.clone(),
                Some(__other) => match __xlate_py_int_val(__other) {
                    Some(__n) if (0..=255).contains(&__n) => vec![__n as u8],
                    _ => __xlate_raise("TypeError", "argument should be bytes-like or int".to_string()),
                },
                None => __xlate_raise("TypeError", format!("{} expected at least 1 argument", __name)),
            };
            if __sub.is_empty() {
                return Int(match __name {
                    "count" => __b.len() as i128 + 1,
                    "rfind" | "rindex" => __b.len() as i128,
                    _ => 0,
                });
            }
            let __positions: Vec<usize> = __b
                .windows(__sub.len())
                .enumerate()
                .filter(|(_, __w)| *__w == __sub.as_slice())
                .map(|(__i, _)| __i)
                .collect();
            match __name {
                "count" => {
                    // Non-overlapping count.
                    let mut __n = 0i128;
                    let mut __next = 0usize;
                    for __p in __positions {
                        if __p >= __next {
                            __n += 1;
                            __next = __p + __sub.len();
                        }
                    }
                    Int(__n)
                }
                "find" => Int(__positions.first().map(|__p| *__p as i128).unwrap_or(-1)),
                "rfind" => Int(__positions.last().map(|__p| *__p as i128).unwrap_or(-1)),
                "index" => match __positions.first() {
                    Some(__p) => Int(*__p as i128),
                    None => __xlate_raise("ValueError", "subsection not found".to_string()),
                },
                _ => match __positions.last() {
                    Some(__p) => Int(*__p as i128),
                    None => __xlate_raise("ValueError", "subsection not found".to_string()),
                },
            }
        }
        _ => __xlate_raise(
            "AttributeError",
            format!("'bytes' object has no attribute '{}'", __name),
        ),
    }
}


// import asyncio (mapped)

// import io (mapped)

// import json (mapped)

// import os (mapped)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import unittest (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// PIL import (subset mapped)

// project import `core.general.entry` resolved via crate::

pub fn _avatar_bytes(color: (i64, i64, i64)) -> Vec<u8> {
    let mut img = __XlateImage::new("RGB", (300), (300), { let __pilcol_0 = color; __XlatePilColor::Tuple(vec![__pilcol_0.0, __pilcol_0.1, __pilcol_0.2]) });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    (draw).rectangle((0), (0), (300), (60), Some(__XlatePilColor::Tuple(vec![(240), (220), (90)])), None, 1);
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

pub fn _font_path() -> Option<String> {
    let mut fonts = crate::core::general::miq::miq::_miq_available_fonts();
    if !(fonts).is_empty() { (__xlate_index(&(fonts), 0 as i64)).2 } else { { let _ = (()); None } }
}

// UNIMPLEMENTED: function `_entry` has unannotated parameter(s): avatar (tests/test_miq_formats.py:46:0)

pub struct MiqRendererTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqRendererTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new(), avatar: Vec::new(), font_path: None } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), avatar: Vec::new(), font_path: None };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| { self.setUp(); }),
                        "test_manga_renderer" => __xlate_catch(|| { self.test_manga_renderer(); }),
                        "test_manga_renderer_without_avatar" => __xlate_catch(|| { self.test_manga_renderer_without_avatar(); }),
                        "test_music_renderer" => __xlate_catch(|| { self.test_music_renderer(); }),
                        "test_music_renderer_is_deterministic" => __xlate_catch(|| { self.test_music_renderer_is_deterministic(); }),
                        "test_line_renderer_single" => __xlate_catch(|| { self.test_line_renderer_single(); }),
                        "test_line_renderer_two_authors_has_green_bubble" => __xlate_catch(|| { self.test_line_renderer_two_authors_has_green_bubble(); }),
                        "test_line_renderer_four_entries" => __xlate_catch(|| { self.test_line_renderer_four_entries(); }),
                        "test_line_renderer_dataclass_entry" => __xlate_catch(|| { self.test_line_renderer_dataclass_entry(); }),
                        "test_line_renderer_long_conversation_fits" => __xlate_catch(|| { self.test_line_renderer_long_conversation_fits(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&self, __arg0: __T0) -> ! {
        todo!("UNIMPLEMENTED: return type of `_check_png` cannot be determined uniquely from its return statements (tests/test_miq_formats.py:61:4)")
    }
    pub fn test_manga_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_manga_png(Some(self.avatar), "これはテストのセリフです".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        self._check_png(data);
    }
    pub fn test_manga_renderer_without_avatar(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_manga_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        self._check_png(data);
    }
    pub fn test_music_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_music_png(Some(self.avatar), "再生中の曲みたいな本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        self._check_png(data);
    }
    pub fn test_music_renderer_is_deterministic(&mut self) {
        let mut a = crate::core::general::miq::miq_styles::render_miq_music_png(Some(self.avatar), "同じ本文".to_string(), "名前".to_string(), "user".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        let mut b = crate::core::general::miq::miq_styles::render_miq_music_png(Some(self.avatar), "同じ本文".to_string(), "名前".to_string(), "user".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        __xlate_assert_eq(__XlatePyVal::Bytes((a).clone()), __XlatePyVal::Bytes((b).clone()), self.__base.long_message, None);
    }
    pub fn test_line_renderer_single(&mut self) {
        let mut data = crate::core::general::miq::miq_line::render_miq_line_png(vec![_entry("一人".to_string(), "ひとりだけのメッセージ".to_string(), 1, 39, ())], (self.font_path).clone().map(|__x| __str_of(&(__x))));
        self._check_png(data);
    }
    pub fn test_line_renderer_two_authors_has_green_bubble(&mut self) {
        let mut entries = vec![_entry("相手".to_string(), "質問のメッセージです".to_string(), 1, 39, ()), _entry("対象".to_string(), "返事のメッセージです".to_string(), 2, 40, ())];
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
        let mut raw = match img {};
        let mut green = { let __t = ((131, 226, 79)); vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter() }.map(|__x| { let __v = __x as i64; if !(0..256).contains(&__v) { __xlate_raise("ValueError", "bytes must be in range(0, 256)".to_string()); } __v as u8 }).collect::<Vec<u8>>();
        __xlate_assert_true(__xlate_py_builtin("any", vec![__XlatePyVal::List((({ let __start = 0; let __stop = match raw {}; let __step = 3; if __step == 0 { __xlate_raise("ValueError", "range() arg 3 must not be zero".to_string()); } let mut __v = Vec::new(); let mut __i = __start; while (__step > 0 && __i < __stop) || (__step < 0 && __i > __stop) { __v.push(__i); __i += __step; } __v }.iter().cloned().map(|i| match raw {})).collect::<Vec<_>>()).iter().map(|__pyv_3| __XlatePyVal::Bool(*(__pyv_3))).collect())]), self.__base.long_message, None);
    }
    pub fn test_line_renderer_four_entries(&mut self) {
        let mut entries = vec![_entry("A".to_string(), "1件目".to_string(), 1, 36, ()), _entry("B".to_string(), "2件目".to_string(), 2, 37, ()), _entry("A".to_string(), "3件目".to_string(), 1, 38, ()), _entry("B".to_string(), ("4件目 (対象)").to_string(), 2, 39, ())];
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_line_renderer_dataclass_entry(&mut self) {
        let mut entry = crate::core::general::miq::miq_line::MiqLineEntry::new("データクラス".to_string(), ("dataclass でも描ける").to_string(), __XlateDatetime::new(2026, 11, 5, 3, 39, 0, 0, Some(__XlateTimezone::utc())), Some(self.avatar), (), 9, (), (), ());
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(vec![entry], (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_line_renderer_long_conversation_fits(&mut self) {
        let mut entries = (0..4).collect::<Vec<i64>>().iter().map(|i| _entry(format!("作者{}", (*i)), ("長い会話のテストです。").repeat(((4)).max(0) as usize), __pymod((*i), 2), 30 + (*i), ())).collect::<Vec<_>>();
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
}

pub struct MiqFormatPrefsTest {
    pub __base: __XlateTestCase,
    pub _orig_file: PathBuf,
    pub _orig_data: Option<Value>,
    pub _tmp: __XlateTempDir,
}
impl MiqFormatPrefsTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new(), _orig_file: std::path::PathBuf::new(), _orig_data: None, _tmp: __XlateTempDir::new(None, None, None, true, true) } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), _orig_file: std::path::PathBuf::new(), _orig_data: None, _tmp: __XlateTempDir::new(None, None, None, true, true) };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| { self.setUp(); }),
                        "tearDown" => __xlate_catch(|| { self.tearDown(); }),
                        "test_default_format_is_random" => __xlate_catch(|| { self.test_default_format_is_random(); }),
                        "test_invalid_format_falls_back_to_default" => __xlate_catch(|| { self.test_invalid_format_falls_back_to_default(); }),
                        "test_format_roundtrip" => __xlate_catch(|| { self.test_format_roundtrip(); }),
                        "test_each_format_roundtrips" => __xlate_catch(|| { self.test_each_format_roundtrips(); }),
                        "test_render_options_include_format" => __xlate_catch(|| { self.test_render_options_include_format(); }),
                        "test_formats_constant" => __xlate_catch(|| { self.test_formats_constant(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._orig_file = g.MIQ_FILE;
        self._orig_data = crate::core::general::miq::miq::__global__MIQ_DATA().lock().unwrap().clone();
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        g.MIQ_FILE = std::path::PathBuf::from(self._tmp.name()).join("miq.json");
        { let __v = None; *crate::core::general::miq::miq::__global__MIQ_DATA().lock().unwrap() = __v; }
    }
    pub fn tearDown(&mut self) {
        g.MIQ_FILE = self._orig_file;
        { let __v = self._orig_data; *crate::core::general::miq::miq::__global__MIQ_DATA().lock().unwrap() = __v; }
        self._tmp.cleanup();
    }
    pub fn test_default_format_is_random(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(111);
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_from_json(&(prefs)), __XlatePyVal::Str(("format").to_string())), __XlatePyVal::Str(("random").to_string()), self.__base.long_message, None);
    }
    pub fn test_invalid_format_falls_back_to_default(&mut self) {
        { let __s = &serde_json::to_string(&serde_json::Value::Object(vec![(("users").to_string(), (serde_json::Value::Object(vec![(("222").to_string(), (serde_json::Value::Object(vec![(("format").to_string(), serde_json::to_value(&("bogus-format")).unwrap())].into_iter().collect())).clone())].into_iter().collect())).clone())].into_iter().collect())).unwrap(); std::fs::write(&g.MIQ_FILE, __s).unwrap(); __s.chars().count() as i64 };
        { let __v = None; *crate::core::general::miq::miq::__global__MIQ_DATA().lock().unwrap() = __v; }
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_from_json(&(crate::core::general::miq::miq::miq_get_prefs(222))), __XlatePyVal::Str(("format").to_string())), __XlatePyVal::Str(("random").to_string()), self.__base.long_message, None);
    }
    pub fn test_format_roundtrip(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(333);
        prefs["format"] = serde_json::to_value(&("line")).unwrap();
        __xlate_assert_true(__XlatePyVal::Bool((__xlate_block_on(crate::core::general::miq::miq::miq_save_prefs(333, &(prefs))))), self.__base.long_message, None);
        { let __v = None; *crate::core::general::miq::miq::__global__MIQ_DATA().lock().unwrap() = __v; }
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_from_json(&(crate::core::general::miq::miq::miq_get_prefs(333))), __XlatePyVal::Str(("format").to_string())), __XlatePyVal::Str(("line").to_string()), self.__base.long_message, None);
    }
    pub fn test_each_format_roundtrips(&mut self) {
        for (i, fmt) in { let __t = (("quote".to_string(), "manga".to_string(), "music".to_string(), "line".to_string(), "news".to_string(), "xpost".to_string(), "rpg".to_string(), "random".to_string(), "blueprint".to_string(), "pixel".to_string(), "card".to_string(), "neon".to_string(), "dark".to_string(), "pop".to_string(), "pastel".to_string(), "ticket".to_string(), "note".to_string(), "pair".to_string(), "luxury".to_string(), "tate".to_string(), "novel".to_string(), "glass".to_string(), "versus".to_string())); vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone(), __t.4.clone(), __t.5.clone(), __t.6.clone(), __t.7.clone(), __t.8.clone(), __t.9.clone(), __t.10.clone(), __t.11.clone(), __t.12.clone(), __t.13.clone(), __t.14.clone(), __t.15.clone(), __t.16.clone(), __t.17.clone(), __t.18.clone(), __t.19.clone(), __t.20.clone(), __t.21.clone(), __t.22.clone()].into_iter() }.enumerate().map(|(__i, __x)| (__i as i64 + 0, __x)) {
            let mut prefs = crate::core::general::miq::miq::miq_get_prefs(400 + i);
            prefs["format"] = serde_json::to_value(&(fmt)).unwrap();
            __xlate_assert_true(__XlatePyVal::Bool((__xlate_block_on(crate::core::general::miq::miq::miq_save_prefs(400 + i, &(prefs))))), self.__base.long_message, None);
            { let __v = None; *crate::core::general::miq::miq::__global__MIQ_DATA().lock().unwrap() = __v; }
            __xlate_assert_eq(__xlate_py_subscript(__xlate_py_from_json(&(crate::core::general::miq::miq::miq_get_prefs(400 + i))), __XlatePyVal::Str(("format").to_string())), __XlatePyVal::Str((fmt).to_string()), self.__base.long_message, None);
        }
    }
    pub fn test_render_options_include_format(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(555);
        prefs["format"] = serde_json::to_value(&("manga")).unwrap();
        let mut opts = crate::core::general::miq::miq::miq_render_options(&(prefs), ());
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_from_json(&(opts)), __XlatePyVal::Str(("format").to_string())), __XlatePyVal::Str(("manga").to_string()), self.__base.long_message, None);
        prefs["format"] = serde_json::to_value(&("unknown")).unwrap();
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_from_json(&(crate::core::general::miq::miq::miq_render_options(&(prefs), ()))), __XlatePyVal::Str(("format").to_string())), __XlatePyVal::Str(("quote").to_string()), self.__base.long_message, None);
    }
    pub fn test_formats_constant(&mut self) {
        __xlate_assert_eq(__xlate_py_builtin("len", vec![__xlate_py_from_json(&(crate::core::general::miq::miq::__data_MIQ_FORMATS()))]), __XlatePyVal::Int(((23)) as i128), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_set_of(__xlate_py_from_json(&(crate::core::general::miq::miq::__data_MIQ_FORMATS()))), __XlatePyVal::Set(vec![__XlatePyVal::Str(("random").to_string()), __XlatePyVal::Str(("quote").to_string()), __XlatePyVal::Str(("manga").to_string()), __XlatePyVal::Str(("music").to_string()), __XlatePyVal::Str(("line").to_string()), __XlatePyVal::Str(("news").to_string()), __XlatePyVal::Str(("xpost").to_string()), __XlatePyVal::Str(("rpg").to_string()), __XlatePyVal::Str(("blueprint").to_string()), __XlatePyVal::Str(("pixel").to_string()), __XlatePyVal::Str(("card").to_string()), __XlatePyVal::Str(("neon").to_string()), __XlatePyVal::Str(("dark").to_string()), __XlatePyVal::Str(("pop").to_string()), __XlatePyVal::Str(("pastel").to_string()), __XlatePyVal::Str(("ticket").to_string()), __XlatePyVal::Str(("note").to_string()), __XlatePyVal::Str(("pair").to_string()), __XlatePyVal::Str(("luxury").to_string()), __XlatePyVal::Str(("tate").to_string()), __XlatePyVal::Str(("novel").to_string()), __XlatePyVal::Str(("glass").to_string()), __XlatePyVal::Str(("versus").to_string())]), self.__base.long_message, None);
        for __row_4 in crate::core::general::miq::miq::__data_MIQ_FORMATS().as_object().unwrap().values() {
            let (label, emoji) = (__row_4.get(0).cloned().unwrap_or(serde_json::Value::Null), __row_4.get(1).cloned().unwrap_or(serde_json::Value::Null));
            __xlate_assert_true(__xlate_py_from_json(&(label)), self.__base.long_message, None);
            __xlate_assert_true(__xlate_py_from_json(&(emoji)), self.__base.long_message, None);
        }
    }
}

pub struct MiqResolveFormatTest {
    pub __base: __XlateTestCase,
}
impl MiqResolveFormatTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new() } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new() };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_random_never_picks_line_or_random" => __xlate_catch(|| { self.test_random_never_picks_line_or_random(); }),
                        "test_random_pool_composition" => __xlate_catch(|| { self.test_random_pool_composition(); }),
                        "test_concrete_formats_pass_through" => __xlate_catch(|| { self.test_concrete_formats_pass_through(); }),
                        "test_invalid_falls_back_to_quote" => __xlate_catch(|| { self.test_invalid_falls_back_to_quote(); }),
                        "test_random_from_prefs_dict" => __xlate_catch(|| { self.test_random_from_prefs_dict(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn test_random_never_picks_line_or_random(&mut self) {
        let mut seen = (0..300).collect::<Vec<i64>>().iter().map(|_| crate::core::general::miq::miq::miq_resolve_format(&(serde_json::Value::String(("random").to_string())))).collect::<std::collections::HashSet<_>>();
        __xlate_assert_not_in(__XlatePyVal::Str(("line").to_string()), __XlatePyVal::Set((seen).iter().map(|__pyv_6| __XlatePyVal::Str((__pyv_6).to_string())).collect()), self.__base.long_message, None);
        __xlate_assert_not_in(__XlatePyVal::Str(("pair").to_string()), __XlatePyVal::Set((seen).iter().map(|__pyv_8| __XlatePyVal::Str((__pyv_8).to_string())).collect()), self.__base.long_message, None);
        __xlate_assert_not_in(__XlatePyVal::Str(("versus").to_string()), __XlatePyVal::Set((seen).iter().map(|__pyv_10| __XlatePyVal::Str((__pyv_10).to_string())).collect()), self.__base.long_message, None);
        __xlate_assert_not_in(__XlatePyVal::Str(("random").to_string()), __XlatePyVal::Set((seen).iter().map(|__pyv_12| __XlatePyVal::Str((__pyv_12).to_string())).collect()), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool({ let __pyc_17 = __XlatePyVal::Set((seen).iter().map(|__pyv_16| __XlatePyVal::Str((__pyv_16).to_string())).collect()); let __pyc_21 = __xlate_py_set_of({ let __pyt_20 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL).clone(); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_20.0).to_string()), __XlatePyVal::Str((&__pyt_20.1).to_string()), __XlatePyVal::Str((&__pyt_20.2).to_string()), __XlatePyVal::Str((&__pyt_20.3).to_string()), __XlatePyVal::Str((&__pyt_20.4).to_string()), __XlatePyVal::Str((&__pyt_20.5).to_string()), __XlatePyVal::Str((&__pyt_20.6).to_string()), __XlatePyVal::Str((&__pyt_20.7).to_string()), __XlatePyVal::Str((&__pyt_20.8).to_string()), __XlatePyVal::Str((&__pyt_20.9).to_string()), __XlatePyVal::Str((&__pyt_20.10).to_string()), __XlatePyVal::Str((&__pyt_20.11).to_string()), __XlatePyVal::Str((&__pyt_20.12).to_string()), __XlatePyVal::Str((&__pyt_20.13).to_string()), __XlatePyVal::Str((&__pyt_20.14).to_string()), __XlatePyVal::Str((&__pyt_20.15).to_string()), __XlatePyVal::Str((&__pyt_20.16).to_string()), __XlatePyVal::Str((&__pyt_20.17).to_string()), __XlatePyVal::Str((&__pyt_20.18).to_string())]) }); __xlate_py_compare("<=", &__pyc_17, &__pyc_21) }), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Set((seen).iter().map(|__pyv_23| __XlatePyVal::Str((__pyv_23).to_string())).collect()), self.__base.long_message, None);
    }
    pub fn test_random_pool_composition(&mut self) {
        __xlate_assert_not_in(__XlatePyVal::Str(("line").to_string()), { let __pyt_25 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL).clone(); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_25.0).to_string()), __XlatePyVal::Str((&__pyt_25.1).to_string()), __XlatePyVal::Str((&__pyt_25.2).to_string()), __XlatePyVal::Str((&__pyt_25.3).to_string()), __XlatePyVal::Str((&__pyt_25.4).to_string()), __XlatePyVal::Str((&__pyt_25.5).to_string()), __XlatePyVal::Str((&__pyt_25.6).to_string()), __XlatePyVal::Str((&__pyt_25.7).to_string()), __XlatePyVal::Str((&__pyt_25.8).to_string()), __XlatePyVal::Str((&__pyt_25.9).to_string()), __XlatePyVal::Str((&__pyt_25.10).to_string()), __XlatePyVal::Str((&__pyt_25.11).to_string()), __XlatePyVal::Str((&__pyt_25.12).to_string()), __XlatePyVal::Str((&__pyt_25.13).to_string()), __XlatePyVal::Str((&__pyt_25.14).to_string()), __XlatePyVal::Str((&__pyt_25.15).to_string()), __XlatePyVal::Str((&__pyt_25.16).to_string()), __XlatePyVal::Str((&__pyt_25.17).to_string()), __XlatePyVal::Str((&__pyt_25.18).to_string())]) }, self.__base.long_message, None);
        __xlate_assert_not_in(__XlatePyVal::Str(("pair").to_string()), { let __pyt_27 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL).clone(); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_27.0).to_string()), __XlatePyVal::Str((&__pyt_27.1).to_string()), __XlatePyVal::Str((&__pyt_27.2).to_string()), __XlatePyVal::Str((&__pyt_27.3).to_string()), __XlatePyVal::Str((&__pyt_27.4).to_string()), __XlatePyVal::Str((&__pyt_27.5).to_string()), __XlatePyVal::Str((&__pyt_27.6).to_string()), __XlatePyVal::Str((&__pyt_27.7).to_string()), __XlatePyVal::Str((&__pyt_27.8).to_string()), __XlatePyVal::Str((&__pyt_27.9).to_string()), __XlatePyVal::Str((&__pyt_27.10).to_string()), __XlatePyVal::Str((&__pyt_27.11).to_string()), __XlatePyVal::Str((&__pyt_27.12).to_string()), __XlatePyVal::Str((&__pyt_27.13).to_string()), __XlatePyVal::Str((&__pyt_27.14).to_string()), __XlatePyVal::Str((&__pyt_27.15).to_string()), __XlatePyVal::Str((&__pyt_27.16).to_string()), __XlatePyVal::Str((&__pyt_27.17).to_string()), __XlatePyVal::Str((&__pyt_27.18).to_string())]) }, self.__base.long_message, None);
        __xlate_assert_not_in(__XlatePyVal::Str(("versus").to_string()), { let __pyt_29 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL).clone(); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_29.0).to_string()), __XlatePyVal::Str((&__pyt_29.1).to_string()), __XlatePyVal::Str((&__pyt_29.2).to_string()), __XlatePyVal::Str((&__pyt_29.3).to_string()), __XlatePyVal::Str((&__pyt_29.4).to_string()), __XlatePyVal::Str((&__pyt_29.5).to_string()), __XlatePyVal::Str((&__pyt_29.6).to_string()), __XlatePyVal::Str((&__pyt_29.7).to_string()), __XlatePyVal::Str((&__pyt_29.8).to_string()), __XlatePyVal::Str((&__pyt_29.9).to_string()), __XlatePyVal::Str((&__pyt_29.10).to_string()), __XlatePyVal::Str((&__pyt_29.11).to_string()), __XlatePyVal::Str((&__pyt_29.12).to_string()), __XlatePyVal::Str((&__pyt_29.13).to_string()), __XlatePyVal::Str((&__pyt_29.14).to_string()), __XlatePyVal::Str((&__pyt_29.15).to_string()), __XlatePyVal::Str((&__pyt_29.16).to_string()), __XlatePyVal::Str((&__pyt_29.17).to_string()), __XlatePyVal::Str((&__pyt_29.18).to_string())]) }, self.__base.long_message, None);
        __xlate_assert_not_in(__XlatePyVal::Str(("random").to_string()), { let __pyt_31 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL).clone(); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_31.0).to_string()), __XlatePyVal::Str((&__pyt_31.1).to_string()), __XlatePyVal::Str((&__pyt_31.2).to_string()), __XlatePyVal::Str((&__pyt_31.3).to_string()), __XlatePyVal::Str((&__pyt_31.4).to_string()), __XlatePyVal::Str((&__pyt_31.5).to_string()), __XlatePyVal::Str((&__pyt_31.6).to_string()), __XlatePyVal::Str((&__pyt_31.7).to_string()), __XlatePyVal::Str((&__pyt_31.8).to_string()), __XlatePyVal::Str((&__pyt_31.9).to_string()), __XlatePyVal::Str((&__pyt_31.10).to_string()), __XlatePyVal::Str((&__pyt_31.11).to_string()), __XlatePyVal::Str((&__pyt_31.12).to_string()), __XlatePyVal::Str((&__pyt_31.13).to_string()), __XlatePyVal::Str((&__pyt_31.14).to_string()), __XlatePyVal::Str((&__pyt_31.15).to_string()), __XlatePyVal::Str((&__pyt_31.16).to_string()), __XlatePyVal::Str((&__pyt_31.17).to_string()), __XlatePyVal::Str((&__pyt_31.18).to_string())]) }, self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_builtin("len", vec![{ let __pyt_34 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL).clone(); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_34.0).to_string()), __XlatePyVal::Str((&__pyt_34.1).to_string()), __XlatePyVal::Str((&__pyt_34.2).to_string()), __XlatePyVal::Str((&__pyt_34.3).to_string()), __XlatePyVal::Str((&__pyt_34.4).to_string()), __XlatePyVal::Str((&__pyt_34.5).to_string()), __XlatePyVal::Str((&__pyt_34.6).to_string()), __XlatePyVal::Str((&__pyt_34.7).to_string()), __XlatePyVal::Str((&__pyt_34.8).to_string()), __XlatePyVal::Str((&__pyt_34.9).to_string()), __XlatePyVal::Str((&__pyt_34.10).to_string()), __XlatePyVal::Str((&__pyt_34.11).to_string()), __XlatePyVal::Str((&__pyt_34.12).to_string()), __XlatePyVal::Str((&__pyt_34.13).to_string()), __XlatePyVal::Str((&__pyt_34.14).to_string()), __XlatePyVal::Str((&__pyt_34.15).to_string()), __XlatePyVal::Str((&__pyt_34.16).to_string()), __XlatePyVal::Str((&__pyt_34.17).to_string()), __XlatePyVal::Str((&__pyt_34.18).to_string())]) }]), __XlatePyVal::Int(((19)) as i128), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_set_of({ let __pyt_37 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL).clone(); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_37.0).to_string()), __XlatePyVal::Str((&__pyt_37.1).to_string()), __XlatePyVal::Str((&__pyt_37.2).to_string()), __XlatePyVal::Str((&__pyt_37.3).to_string()), __XlatePyVal::Str((&__pyt_37.4).to_string()), __XlatePyVal::Str((&__pyt_37.5).to_string()), __XlatePyVal::Str((&__pyt_37.6).to_string()), __XlatePyVal::Str((&__pyt_37.7).to_string()), __XlatePyVal::Str((&__pyt_37.8).to_string()), __XlatePyVal::Str((&__pyt_37.9).to_string()), __XlatePyVal::Str((&__pyt_37.10).to_string()), __XlatePyVal::Str((&__pyt_37.11).to_string()), __XlatePyVal::Str((&__pyt_37.12).to_string()), __XlatePyVal::Str((&__pyt_37.13).to_string()), __XlatePyVal::Str((&__pyt_37.14).to_string()), __XlatePyVal::Str((&__pyt_37.15).to_string()), __XlatePyVal::Str((&__pyt_37.16).to_string()), __XlatePyVal::Str((&__pyt_37.17).to_string()), __XlatePyVal::Str((&__pyt_37.18).to_string())]) }), __XlatePyVal::Set(vec![__XlatePyVal::Str(("quote").to_string()), __XlatePyVal::Str(("manga").to_string()), __XlatePyVal::Str(("music").to_string()), __XlatePyVal::Str(("news").to_string()), __XlatePyVal::Str(("xpost").to_string()), __XlatePyVal::Str(("rpg").to_string()), __XlatePyVal::Str(("blueprint").to_string()), __XlatePyVal::Str(("pixel").to_string()), __XlatePyVal::Str(("card").to_string()), __XlatePyVal::Str(("neon").to_string()), __XlatePyVal::Str(("dark").to_string()), __XlatePyVal::Str(("pop").to_string()), __XlatePyVal::Str(("pastel").to_string()), __XlatePyVal::Str(("ticket").to_string()), __XlatePyVal::Str(("note").to_string()), __XlatePyVal::Str(("luxury").to_string()), __XlatePyVal::Str(("tate").to_string()), __XlatePyVal::Str(("novel").to_string()), __XlatePyVal::Str(("glass").to_string())]), self.__base.long_message, None);
    }
    pub fn test_concrete_formats_pass_through(&mut self) {
        for fmt in { let __t = (("quote".to_string(), "manga".to_string(), "music".to_string(), "line".to_string(), "news".to_string(), "xpost".to_string(), "rpg".to_string(), "blueprint".to_string(), "pixel".to_string(), "card".to_string(), "neon".to_string(), "dark".to_string(), "pop".to_string(), "pastel".to_string(), "ticket".to_string(), "note".to_string(), "pair".to_string(), "luxury".to_string(), "tate".to_string(), "novel".to_string(), "glass".to_string(), "versus".to_string())); vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone(), __t.4.clone(), __t.5.clone(), __t.6.clone(), __t.7.clone(), __t.8.clone(), __t.9.clone(), __t.10.clone(), __t.11.clone(), __t.12.clone(), __t.13.clone(), __t.14.clone(), __t.15.clone(), __t.16.clone(), __t.17.clone(), __t.18.clone(), __t.19.clone(), __t.20.clone(), __t.21.clone()].into_iter() } {
            __xlate_assert_eq(__XlatePyVal::Str((crate::core::general::miq::miq::miq_resolve_format(&(serde_json::to_value(&(fmt)).unwrap()))).to_string()), __XlatePyVal::Str((fmt).to_string()), self.__base.long_message, None);
            __xlate_assert_eq(__XlatePyVal::Str((crate::core::general::miq::miq::miq_resolve_format(&(serde_json::Value::Object(vec![(("format").to_string(), serde_json::to_value(&(fmt)).unwrap())].into_iter().collect())))).to_string()), __XlatePyVal::Str((fmt).to_string()), self.__base.long_message, None);
        }
    }
    pub fn test_invalid_falls_back_to_quote(&mut self) {
        __xlate_assert_eq(__XlatePyVal::Str((crate::core::general::miq::miq::miq_resolve_format(&(serde_json::Value::String(("bogus").to_string())))).to_string()), __XlatePyVal::Str(("quote").to_string()), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::Str((crate::core::general::miq::miq::miq_resolve_format({ let _ = (()); &serde_json::Value::Null })).to_string()), __XlatePyVal::Str(("quote").to_string()), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::Str((crate::core::general::miq::miq::miq_resolve_format(&(serde_json::Value::Object(vec![].into_iter().collect())))).to_string()), __XlatePyVal::Str(("quote").to_string()), self.__base.long_message, None);
    }
    pub fn test_random_from_prefs_dict(&mut self) {
        for _ in 0..50 {
            __xlate_assert_in(__XlatePyVal::Str((crate::core::general::miq::miq::miq_resolve_format(&(serde_json::Value::Object(vec![(("format").to_string(), serde_json::to_value(&("random")).unwrap())].into_iter().collect())))).to_string()), { let __pyt_39 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL).clone(); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_39.0).to_string()), __XlatePyVal::Str((&__pyt_39.1).to_string()), __XlatePyVal::Str((&__pyt_39.2).to_string()), __XlatePyVal::Str((&__pyt_39.3).to_string()), __XlatePyVal::Str((&__pyt_39.4).to_string()), __XlatePyVal::Str((&__pyt_39.5).to_string()), __XlatePyVal::Str((&__pyt_39.6).to_string()), __XlatePyVal::Str((&__pyt_39.7).to_string()), __XlatePyVal::Str((&__pyt_39.8).to_string()), __XlatePyVal::Str((&__pyt_39.9).to_string()), __XlatePyVal::Str((&__pyt_39.10).to_string()), __XlatePyVal::Str((&__pyt_39.11).to_string()), __XlatePyVal::Str((&__pyt_39.12).to_string()), __XlatePyVal::Str((&__pyt_39.13).to_string()), __XlatePyVal::Str((&__pyt_39.14).to_string()), __XlatePyVal::Str((&__pyt_39.15).to_string()), __XlatePyVal::Str((&__pyt_39.16).to_string()), __XlatePyVal::Str((&__pyt_39.17).to_string()), __XlatePyVal::Str((&__pyt_39.18).to_string())]) }, self.__base.long_message, None);
        }
    }
}

pub struct MiqNewRendererTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqNewRendererTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new(), avatar: Vec::new(), font_path: None } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), avatar: Vec::new(), font_path: None };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| { self.setUp(); }),
                        "test_news_renderer" => __xlate_catch(|| { self.test_news_renderer(); }),
                        "test_news_renderer_without_avatar" => __xlate_catch(|| { self.test_news_renderer_without_avatar(); }),
                        "test_xpost_renderer" => __xlate_catch(|| { self.test_xpost_renderer(); }),
                        "test_xpost_renderer_is_deterministic" => __xlate_catch(|| { self.test_xpost_renderer_is_deterministic(); }),
                        "test_rpg_renderer" => __xlate_catch(|| { self.test_rpg_renderer(); }),
                        "test_rpg_renderer_without_avatar" => __xlate_catch(|| { self.test_rpg_renderer_without_avatar(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&self, __arg0: __T0) -> ! {
        todo!("UNIMPLEMENTED: return type of `_check_png` cannot be determined uniquely from its return statements (tests/test_miq_formats.py:245:4)")
    }
    pub fn test_news_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_news_png(Some(self.avatar), "大きなニュースが入りました".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        let mut img = self._check_png(data);
        let mut raw = match img {};
        let mut red = { let __t = ((208, 28, 38)); vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter() }.map(|__x| { let __v = __x as i64; if !(0..256).contains(&__v) { __xlate_raise("ValueError", "bytes must be in range(0, 256)".to_string()); } __v as u8 }).collect::<Vec<u8>>();
        __xlate_assert_true(__xlate_py_builtin("any", vec![__XlatePyVal::List((({ let __start = 0; let __stop = match raw {}; let __step = 3; if __step == 0 { __xlate_raise("ValueError", "range() arg 3 must not be zero".to_string()); } let mut __v = Vec::new(); let mut __i = __start; while (__step > 0 && __i < __stop) || (__step < 0 && __i > __stop) { __v.push(__i); __i += __step; } __v }.iter().cloned().map(|i| match raw {})).collect::<Vec<_>>()).iter().map(|__pyv_42| __XlatePyVal::Bool(*(__pyv_42))).collect())]), self.__base.long_message, None);
    }
    pub fn test_news_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_news_png({ None }, "アバターなし速報".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_xpost_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_xpost_png(Some(self.avatar), "これはX投稿風の本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        self._check_png(data);
    }
    pub fn test_xpost_renderer_is_deterministic(&mut self) {
        let mut a = crate::core::general::miq::miq_styles::render_miq_xpost_png(Some(self.avatar), "同じ本文".to_string(), "名前".to_string(), "user".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        let mut b = crate::core::general::miq::miq_styles::render_miq_xpost_png(Some(self.avatar), "同じ本文".to_string(), "名前".to_string(), "user".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        __xlate_assert_eq(__XlatePyVal::Bytes((a).clone()), __XlatePyVal::Bytes((b).clone()), self.__base.long_message, None);
    }
    pub fn test_rpg_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_rpg_png(Some(self.avatar), ("ぼうけんの しょを開いた").to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        self._check_png(data);
    }
    pub fn test_rpg_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_rpg_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
}

pub struct MiqExtraRendererTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqExtraRendererTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new(), avatar: Vec::new(), font_path: None } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), avatar: Vec::new(), font_path: None };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| { self.setUp(); }),
                        "test_blueprint_renderer" => __xlate_catch(|| { self.test_blueprint_renderer(); }),
                        "test_blueprint_renderer_without_avatar" => __xlate_catch(|| { self.test_blueprint_renderer_without_avatar(); }),
                        "test_pixel_renderer" => __xlate_catch(|| { self.test_pixel_renderer(); }),
                        "test_pixel_renderer_is_deterministic" => __xlate_catch(|| { self.test_pixel_renderer_is_deterministic(); }),
                        "test_card_renderer" => __xlate_catch(|| { self.test_card_renderer(); }),
                        "test_card_renderer_without_avatar" => __xlate_catch(|| { self.test_card_renderer_without_avatar(); }),
                        "test_neon_renderer" => __xlate_catch(|| { self.test_neon_renderer(); }),
                        "test_dark_renderer" => __xlate_catch(|| { self.test_dark_renderer(); }),
                        "test_dark_renderer_without_avatar" => __xlate_catch(|| { self.test_dark_renderer_without_avatar(); }),
                        "test_pop_renderer" => __xlate_catch(|| { self.test_pop_renderer(); }),
                        "test_pastel_renderer" => __xlate_catch(|| { self.test_pastel_renderer(); }),
                        "test_ticket_renderer" => __xlate_catch(|| { self.test_ticket_renderer(); }),
                        "test_ticket_renderer_is_deterministic" => __xlate_catch(|| { self.test_ticket_renderer_is_deterministic(); }),
                        "test_note_renderer" => __xlate_catch(|| { self.test_note_renderer(); }),
                        "test_note_renderer_without_avatar" => __xlate_catch(|| { self.test_note_renderer_without_avatar(); }),
                        "test_renderer_table_covers_all_single_formats" => __xlate_catch(|| { self.test_renderer_table_covers_all_single_formats(); }),
                        "test_date_str_converts_to_jst" => __xlate_catch(|| { self.test_date_str_converts_to_jst(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&self, __arg0: __T0) -> ! {
        todo!("UNIMPLEMENTED: return type of `_check_png` cannot be determined uniquely from its return statements (tests/test_miq_formats.py:292:4)")
    }
    pub fn test_blueprint_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_blueprint_png(Some(self.avatar), "設計図風の本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))), Some("2026.11.05".to_string()));
        let mut img = self._check_png(data);
        __xlate_assert_true(__XlatePyVal::Bool((_has_color(match img {}, (27, 90, 190)))), self.__base.long_message, None);
    }
    pub fn test_blueprint_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_blueprint_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))), { None }));
    }
    pub fn test_pixel_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_pixel_png(Some(self.avatar), "レトロな本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_pixel_renderer_is_deterministic(&mut self) {
        let mut a = crate::core::general::miq::miq_styles::render_miq_pixel_png(Some(self.avatar), "同じ本文".to_string(), "名前".to_string(), "user".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        let mut b = crate::core::general::miq::miq_styles::render_miq_pixel_png(Some(self.avatar), "同じ本文".to_string(), "名前".to_string(), "user".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
        __xlate_assert_eq(__XlatePyVal::Bytes((a).clone()), __XlatePyVal::Bytes((b).clone()), self.__base.long_message, None);
    }
    pub fn test_card_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_card_png(Some(self.avatar), "トレカ風の本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))), Some("2026.11.05".to_string())));
    }
    pub fn test_card_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_card_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))), { None }));
    }
    pub fn test_neon_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_neon_png(Some(self.avatar), "ネオンな本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_dark_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_dark_png(Some(self.avatar), "ダークな本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_dark_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_dark_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_pop_renderer(&mut self) {
        let mut img = self._check_png(crate::core::general::miq::miq_cards::render_miq_pop_png(Some(self.avatar), "ポップな本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
        __xlate_assert_true(__XlatePyVal::Bool((_has_color(match img {}, (255, 208, 40)))), self.__base.long_message, None);
    }
    pub fn test_pastel_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_pastel_png(Some(self.avatar), "パステルな本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_ticket_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_ticket_png(Some(self.avatar), "チケット風の本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))), Some("2026.11.05".to_string())));
    }
    pub fn test_ticket_renderer_is_deterministic(&mut self) {
        let mut a = crate::core::general::miq::miq_cards::render_miq_ticket_png(Some(self.avatar), "同じ本文".to_string(), "名前".to_string(), "user".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))), { None });
        let mut b = crate::core::general::miq::miq_cards::render_miq_ticket_png(Some(self.avatar), "同じ本文".to_string(), "名前".to_string(), "user".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))), { None });
        self._check_png(a);
        self._check_png(b);
    }
    pub fn test_note_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_note_png(Some(self.avatar), "ノート風の本文です".to_string(), "サンプル".to_string(), "sample".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_note_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_note_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_renderer_table_covers_all_single_formats(&mut self) {
        __xlate_assert_eq(__xlate_py_set_of(__xlate_py_from_json(&(crate::core::general::miq::miq_line::__data__MIQ_FORMAT_RENDERERS()))), __xlate_py_binop("-", __xlate_py_set_of(__xlate_py_from_json(&(crate::core::general::miq::miq::__data_MIQ_FORMATS()))), __XlatePyVal::Set(vec![__XlatePyVal::Str(("random").to_string()), __XlatePyVal::Str(("quote").to_string()), __XlatePyVal::Str(("line").to_string()), __XlatePyVal::Str(("pair").to_string()), __XlatePyVal::Str(("versus").to_string())])), self.__base.long_message, None);
    }
    pub fn test_date_str_converts_to_jst(&mut self) {
        let mut dt = __XlateDatetime::new(2026, 11, 4, 15, 30, 0, 0, Some(__XlateTimezone::utc()));
        __xlate_assert_eq(__XlatePyVal::Str((crate::core::general::miq::miq_styles::_miq_date_str(Some(dt))).to_string()), __XlatePyVal::Str(("2026.11.05").to_string()), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::Str((crate::core::general::miq::miq_styles::_miq_date_str({ None })).to_string()), __XlatePyVal::Str((crate::core::general::miq::miq_styles::_miq_date_str({ None })).to_string()), self.__base.long_message, None);
    }
}

pub struct MiqMoreFormatsTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqMoreFormatsTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new(), avatar: Vec::new(), font_path: None } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), avatar: Vec::new(), font_path: None };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| { self.setUp(); }),
                        "_pair_entry" => __xlate_catch(|| { self._pair_entry(todo!("UNIMPLEMENTED: cleanup method argument"), todo!("UNIMPLEMENTED: cleanup method argument"), todo!("UNIMPLEMENTED: cleanup method argument"), todo!("UNIMPLEMENTED: cleanup method argument"), todo!("UNIMPLEMENTED: cleanup method argument")); }),
                        "test_pair_renderer_two_entries" => __xlate_catch(|| { self.test_pair_renderer_two_entries(); }),
                        "test_pair_renderer_single_entry" => __xlate_catch(|| { self.test_pair_renderer_single_entry(); }),
                        "test_pair_renderer_uses_latest_two_of_chain" => __xlate_catch(|| { self.test_pair_renderer_uses_latest_two_of_chain(); }),
                        "test_pair_renderer_empty_text_omits_bubble" => __xlate_catch(|| { self.test_pair_renderer_empty_text_omits_bubble(); }),
                        "test_pair_renderer_without_avatar" => __xlate_catch(|| { self.test_pair_renderer_without_avatar(); }),
                        "test_versus_renderer_two_entries" => __xlate_catch(|| { self.test_versus_renderer_two_entries(); }),
                        "test_versus_renderer_single_entry" => __xlate_catch(|| { self.test_versus_renderer_single_entry(); }),
                        "test_versus_renderer_uses_latest_two_of_chain" => __xlate_catch(|| { self.test_versus_renderer_uses_latest_two_of_chain(); }),
                        "test_versus_renderer_empty_text_omits_bubble" => __xlate_catch(|| { self.test_versus_renderer_empty_text_omits_bubble(); }),
                        "test_versus_renderer_without_avatar" => __xlate_catch(|| { self.test_versus_renderer_without_avatar(); }),
                        "test_luxury_renderer" => __xlate_catch(|| { self.test_luxury_renderer(); }),
                        "test_luxury_renderer_long_text" => __xlate_catch(|| { self.test_luxury_renderer_long_text(); }),
                        "test_luxury_renderer_without_avatar" => __xlate_catch(|| { self.test_luxury_renderer_without_avatar(); }),
                        "test_tate_renderer" => __xlate_catch(|| { self.test_tate_renderer(); }),
                        "test_tate_renderer_without_avatar" => __xlate_catch(|| { self.test_tate_renderer_without_avatar(); }),
                        "test_novel_renderer" => __xlate_catch(|| { self.test_novel_renderer(); }),
                        "test_novel_renderer_without_avatar" => __xlate_catch(|| { self.test_novel_renderer_without_avatar(); }),
                        "test_glass_renderer" => __xlate_catch(|| { self.test_glass_renderer(); }),
                        "test_glass_renderer_without_avatar" => __xlate_catch(|| { self.test_glass_renderer_without_avatar(); }),
                        "test_glass_renderer_long_text" => __xlate_catch(|| { self.test_glass_renderer_long_text(); }),
                        "test_vertical_columns_split_into_columns" => __xlate_catch(|| { self.test_vertical_columns_split_into_columns(); }),
                        "test_vertical_columns_newline_breaks_column" => __xlate_catch(|| { self.test_vertical_columns_newline_breaks_column(); }),
                        "test_fit_vertical_fits_width" => __xlate_catch(|| { self.test_fit_vertical_fits_width(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&self, __arg0: __T0) -> ! {
        todo!("UNIMPLEMENTED: return type of `_check_png` cannot be determined uniquely from its return statements (tests/test_miq_formats.py:396:4)")
    }
    pub fn _pair_entry(&mut self, name: String, username: String, text: String, author_key: i64, minute: i64) -> Value {
        let mut entry = _entry(name, text, author_key, minute, ());
        entry["username"] = serde_json::to_value(&(username)).unwrap();
        entry
    }
    pub fn test_pair_renderer_two_entries(&mut self) {
        let mut entries = vec![self._pair_entry("あな".to_string(), "anag2bgod".to_string(), "人間の作り方を教えて".to_string(), 1, 39), self._pair_entry("いる科のCちゃん".to_string(), "ciajo08".to_string(), "おしえてあげよっか".to_string(), 2, 40)];
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_pair_renderer_single_entry(&mut self) {
        let mut entries = vec![self._pair_entry("ひとり".to_string(), "solo".to_string(), "単独モードの発言です".to_string(), 1, 39)];
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_pair_renderer_uses_latest_two_of_chain(&mut self) {
        let mut entries = vec![self._pair_entry("A".to_string(), "a".to_string(), "古い発言".to_string(), 1, 36), self._pair_entry("B".to_string(), "b".to_string(), "前の発言".to_string(), 2, 37), self._pair_entry("A".to_string(), "a".to_string(), "対象の発言".to_string(), 1, 38)];
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_pair_renderer_empty_text_omits_bubble(&mut self) {
        let mut entries = vec![self._pair_entry("あな".to_string(), "anag2bgod".to_string(), "".to_string(), 1, 39), self._pair_entry("いる科のCちゃん".to_string(), "ciajo08".to_string(), "テキストあり".to_string(), 2, 40)];
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_pair_renderer_without_avatar(&mut self) {
        let mut entries = vec![self._pair_entry("あな".to_string(), "anag2bgod".to_string(), "アバターなし".to_string(), 1, 39), self._pair_entry("Cちゃん".to_string(), "ciajo08".to_string(), "こちらもなし".to_string(), 2, 40)];
        for entry in entries.iter().cloned() {
            entry["avatar_bytes"] = serde_json::to_value(&(())).unwrap();
        }
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_versus_renderer_two_entries(&mut self) {
        let mut entries = vec![self._pair_entry("StudioYebisu".to_string(), "studioyebisu_71733".to_string(), "モテる漢は辛いンゴねぇ…".to_string(), 1, 39), self._pair_entry("きのこの山".to_string(), "fafrotski_es".to_string(), ("しっし どっかいけ").to_string(), 2, 40)];
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
        let mut px = match img {};
        let __never_43 = match px {};
        let mut lr = match __never_43 {};
        let mut _lg = match __never_43 {};
        let mut lb = match __never_43 {};
        __xlate_assert_cmp(match lr {}, __XlatePyVal::Int(((150)) as i128), "greater", self.__base.long_message, None);
        __xlate_assert_cmp(match lb {}, __XlatePyVal::Int(((120)) as i128), "less", self.__base.long_message, None);
        let __never_44 = match px {};
        let mut rr = match __never_44 {};
        let mut _rg = match __never_44 {};
        let mut rb = match __never_44 {};
        __xlate_assert_cmp(match rb {}, __XlatePyVal::Int(((140)) as i128), "greater", self.__base.long_message, None);
        __xlate_assert_cmp(match rr {}, __XlatePyVal::Int(((120)) as i128), "less", self.__base.long_message, None);
    }
    pub fn test_versus_renderer_single_entry(&mut self) {
        let mut entries = vec![self._pair_entry("ひとり".to_string(), "solo".to_string(), "単独モードの発言です".to_string(), 1, 39)];
        self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_versus_renderer_uses_latest_two_of_chain(&mut self) {
        let mut entries = vec![self._pair_entry("A".to_string(), "a".to_string(), "古い発言".to_string(), 1, 36), self._pair_entry("B".to_string(), "b".to_string(), "前の発言".to_string(), 2, 37), self._pair_entry("A".to_string(), "a".to_string(), "対象の発言".to_string(), 1, 38)];
        self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_versus_renderer_empty_text_omits_bubble(&mut self) {
        let mut entries = vec![self._pair_entry("あな".to_string(), "anag2bgod".to_string(), "".to_string(), 1, 39), self._pair_entry("いる科のCちゃん".to_string(), "ciajo08".to_string(), "テキストあり".to_string(), 2, 40)];
        self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_versus_renderer_without_avatar(&mut self) {
        let mut entries = vec![self._pair_entry("あな".to_string(), "anag2bgod".to_string(), "アバターなし".to_string(), 1, 39), self._pair_entry("Cちゃん".to_string(), "ciajo08".to_string(), "こちらもなし".to_string(), 2, 40)];
        for entry in entries.iter().cloned() {
            entry["avatar_bytes"] = serde_json::to_value(&(())).unwrap();
        }
        self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_luxury_renderer(&mut self) {
        let mut img = self._check_png(crate::core::general::miq::miq_styles::render_miq_luxury_png(Some(self.avatar), ("あっ イク あう").to_string(), "sahen".to_string(), "lln_hen".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
        __xlate_assert_true(__XlatePyVal::Bool((_has_color(match img {}, (232, 201, 128)))), self.__base.long_message, None);
    }
    pub fn test_luxury_renderer_long_text(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_luxury_png(Some(self.avatar), ("長い文章も縦書きで収まるはずです。").repeat(((6)).max(0) as usize), "sahen".to_string(), "lln_hen".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_luxury_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_luxury_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_tate_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_tate_png(Some(self.avatar), "オイシマサヨシにもたまねこさんにも負けた".to_string(), "いる科のCちゃん".to_string(), "ciajo08".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_tate_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_tate_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_novel_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_novel_png(Some(self.avatar), "ちいかわの世界で草むしり検定に落ち続けて、滑るのが得意、ということからフィギュアスケーターを志すも、オリンピック出場のかかった選手権でオイシマサヨシがトリプルアクセルを成功させてスタンディングオベーションが起きるって夢を見ました".to_string(), "いる科のCちゃん".to_string(), "ciajo08".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_novel_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_novel_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_glass_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_glass_png(Some(self.avatar), "イクぅぅぅ❤️❤️❤️❤️".to_string(), "sahen".to_string(), "karld114514".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_glass_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_glass_png({ None }, "アバターなし".to_string(), "名無し".to_string(), "noname".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_glass_renderer_long_text(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_glass_png(Some(self.avatar), ("長い本文でもカードの中に収まります。").repeat(((8)).max(0) as usize), "sahen".to_string(), "karld114514".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_vertical_columns_split_into_columns(&mut self) {
        let mut font = crate::core::general::miq::miq::_miq_load_font((self.font_path).clone().map(|__x| __str_of(&(__x))), 40);
        let mut text = "あいうえおかきくけこさしすせそたちつてと";
        let (mut columns, mut adv) = crate::core::general::miq::miq_styles::_miq_vertical_columns(text.to_string(), font, 200);
        __xlate_assert_cmp(__xlate_py_builtin("len", vec![__XlatePyVal::List((columns).iter().map(|__pyv_47| __xlate_py_from_json((__pyv_47))).collect())]), __XlatePyVal::Int(((2)) as i128), "greater_equal", self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_method(__XlatePyVal::Str(("").to_string()), "join", vec![__XlatePyVal::List(((columns.iter().cloned().map(|col| __xlate_join_value(&(col), ""))).collect::<Vec<_>>()).iter().map(|__pyv_50| __XlatePyVal::Str((__pyv_50).to_string())).collect())]), __XlatePyVal::Str((text).to_string()), self.__base.long_message, None);
        for col in columns.iter().cloned() {
            __xlate_assert_cmp(__xlate_py_binop("*", __xlate_py_builtin("len", vec![__xlate_py_from_json(&(col))]), __XlatePyVal::Int(((adv)) as i128)), __XlatePyVal::Int(((200)) as i128), "less_equal", self.__base.long_message, None);
        }
    }
    pub fn test_vertical_columns_newline_breaks_column(&mut self) {
        let mut font = crate::core::general::miq::miq::_miq_load_font((self.font_path).clone().map(|__x| __str_of(&(__x))), 40);
        let (mut columns, mut _adv) = crate::core::general::miq::miq_styles::_miq_vertical_columns("あっ\nイク\nあう".to_string(), font, 1000);
        __xlate_assert_eq(__XlatePyVal::List((columns.iter().map(|col| __xlate_join_value(&((*col)), "")).collect::<Vec<_>>()).iter().map(|__pyv_52| __XlatePyVal::Str((__pyv_52).to_string())).collect()), __XlatePyVal::List(vec![__XlatePyVal::Str(("あっ").to_string()), __XlatePyVal::Str(("イク").to_string()), __XlatePyVal::Str(("あう").to_string())]), self.__base.long_message, None);
    }
    pub fn test_fit_vertical_fits_width(&mut self) {
        let (mut font, mut columns, mut adv_y, mut adv_x, mut _size) = crate::core::general::miq::miq_styles::_miq_fit_vertical(("長い文章を縦書きにすると列が増えていきます").repeat(((4)).max(0) as usize), (self.font_path).clone().map(|__x| __str_of(&(__x))), 300, 400, 50, 20);
        todo!("UNIMPLEMENTED: assertLessEqual: argument type cannot be proven for assertion comparison");
    }
}

pub struct MiqHiddenVariationTest {
    pub __base: __XlateTestCase,
}
impl MiqHiddenVariationTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new() } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new() };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_ticket_palettes_are_weighted_with_standard_first" => __xlate_catch(|| { self.test_ticket_palettes_are_weighted_with_standard_first(); }),
                        "test_card_rarities_are_weighted_descending" => __xlate_catch(|| { self.test_card_rarities_are_weighted_descending(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn test_ticket_palettes_are_weighted_with_standard_first(&mut self) {
        let mut weights = { let __t = (crate::core::general::miq::miq_cards::_MIQ_TICKET_PALETTES); vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone(), __t.4.clone(), __t.5.clone()].into_iter() }.map(|p| (p).0).collect::<Vec<_>>();
        __xlate_assert_cmp(__xlate_py_builtin("len", vec![{ let __pyt_115 = (crate::core::general::miq::miq_cards::_MIQ_TICKET_PALETTES).clone(); __XlatePyVal::Tuple(vec![{ let __pyt_116 = (&__pyt_115.0); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_116.0)) as i128), { let __pyt_117 = (&__pyt_116.1); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_117.0)) as i128), __XlatePyVal::Int((*(&__pyt_117.1)) as i128), __XlatePyVal::Int((*(&__pyt_117.2)) as i128)]) }, { let __pyt_118 = (&__pyt_116.2); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_118.0)) as i128), __XlatePyVal::Int((*(&__pyt_118.1)) as i128), __XlatePyVal::Int((*(&__pyt_118.2)) as i128)]) }, { let __pyt_119 = (&__pyt_116.3); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_119.0)) as i128), __XlatePyVal::Int((*(&__pyt_119.1)) as i128), __XlatePyVal::Int((*(&__pyt_119.2)) as i128)]) }, { let __pyt_120 = (&__pyt_116.4); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_120.0)) as i128), __XlatePyVal::Int((*(&__pyt_120.1)) as i128), __XlatePyVal::Int((*(&__pyt_120.2)) as i128)]) }]) }, { let __pyt_121 = (&__pyt_115.1); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_121.0)) as i128), { let __pyt_122 = (&__pyt_121.1); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_122.0)) as i128), __XlatePyVal::Int((*(&__pyt_122.1)) as i128), __XlatePyVal::Int((*(&__pyt_122.2)) as i128)]) }, { let __pyt_123 = (&__pyt_121.2); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_123.0)) as i128), __XlatePyVal::Int((*(&__pyt_123.1)) as i128), __XlatePyVal::Int((*(&__pyt_123.2)) as i128)]) }, { let __pyt_124 = (&__pyt_121.3); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_124.0)) as i128), __XlatePyVal::Int((*(&__pyt_124.1)) as i128), __XlatePyVal::Int((*(&__pyt_124.2)) as i128)]) }, { let __pyt_125 = (&__pyt_121.4); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_125.0)) as i128), __XlatePyVal::Int((*(&__pyt_125.1)) as i128), __XlatePyVal::Int((*(&__pyt_125.2)) as i128)]) }]) }, { let __pyt_126 = (&__pyt_115.2); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_126.0)) as i128), { let __pyt_127 = (&__pyt_126.1); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_127.0)) as i128), __XlatePyVal::Int((*(&__pyt_127.1)) as i128), __XlatePyVal::Int((*(&__pyt_127.2)) as i128)]) }, { let __pyt_128 = (&__pyt_126.2); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_128.0)) as i128), __XlatePyVal::Int((*(&__pyt_128.1)) as i128), __XlatePyVal::Int((*(&__pyt_128.2)) as i128)]) }, { let __pyt_129 = (&__pyt_126.3); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_129.0)) as i128), __XlatePyVal::Int((*(&__pyt_129.1)) as i128), __XlatePyVal::Int((*(&__pyt_129.2)) as i128)]) }, { let __pyt_130 = (&__pyt_126.4); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_130.0)) as i128), __XlatePyVal::Int((*(&__pyt_130.1)) as i128), __XlatePyVal::Int((*(&__pyt_130.2)) as i128)]) }]) }, { let __pyt_131 = (&__pyt_115.3); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_131.0)) as i128), { let __pyt_132 = (&__pyt_131.1); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_132.0)) as i128), __XlatePyVal::Int((*(&__pyt_132.1)) as i128), __XlatePyVal::Int((*(&__pyt_132.2)) as i128)]) }, { let __pyt_133 = (&__pyt_131.2); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_133.0)) as i128), __XlatePyVal::Int((*(&__pyt_133.1)) as i128), __XlatePyVal::Int((*(&__pyt_133.2)) as i128)]) }, { let __pyt_134 = (&__pyt_131.3); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_134.0)) as i128), __XlatePyVal::Int((*(&__pyt_134.1)) as i128), __XlatePyVal::Int((*(&__pyt_134.2)) as i128)]) }, { let __pyt_135 = (&__pyt_131.4); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_135.0)) as i128), __XlatePyVal::Int((*(&__pyt_135.1)) as i128), __XlatePyVal::Int((*(&__pyt_135.2)) as i128)]) }]) }, { let __pyt_136 = (&__pyt_115.4); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_136.0)) as i128), { let __pyt_137 = (&__pyt_136.1); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_137.0)) as i128), __XlatePyVal::Int((*(&__pyt_137.1)) as i128), __XlatePyVal::Int((*(&__pyt_137.2)) as i128)]) }, { let __pyt_138 = (&__pyt_136.2); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_138.0)) as i128), __XlatePyVal::Int((*(&__pyt_138.1)) as i128), __XlatePyVal::Int((*(&__pyt_138.2)) as i128)]) }, { let __pyt_139 = (&__pyt_136.3); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_139.0)) as i128), __XlatePyVal::Int((*(&__pyt_139.1)) as i128), __XlatePyVal::Int((*(&__pyt_139.2)) as i128)]) }, { let __pyt_140 = (&__pyt_136.4); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_140.0)) as i128), __XlatePyVal::Int((*(&__pyt_140.1)) as i128), __XlatePyVal::Int((*(&__pyt_140.2)) as i128)]) }]) }, { let __pyt_141 = (&__pyt_115.5); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_141.0)) as i128), { let __pyt_142 = (&__pyt_141.1); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_142.0)) as i128), __XlatePyVal::Int((*(&__pyt_142.1)) as i128), __XlatePyVal::Int((*(&__pyt_142.2)) as i128)]) }, { let __pyt_143 = (&__pyt_141.2); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_143.0)) as i128), __XlatePyVal::Int((*(&__pyt_143.1)) as i128), __XlatePyVal::Int((*(&__pyt_143.2)) as i128)]) }, { let __pyt_144 = (&__pyt_141.3); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_144.0)) as i128), __XlatePyVal::Int((*(&__pyt_144.1)) as i128), __XlatePyVal::Int((*(&__pyt_144.2)) as i128)]) }, { let __pyt_145 = (&__pyt_141.4); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_145.0)) as i128), __XlatePyVal::Int((*(&__pyt_145.1)) as i128), __XlatePyVal::Int((*(&__pyt_145.2)) as i128)]) }]) }]) }]), __XlatePyVal::Int(((5)) as i128), "greater_equal", self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_subscript(__XlatePyVal::List((weights).iter().map(|__pyv_148| __XlatePyVal::Int((*(__pyv_148)) as i128)).collect()), __XlatePyVal::Int(((0)) as i128)), __xlate_py_builtin("max", vec![__XlatePyVal::List((weights).iter().map(|__pyv_151| __XlatePyVal::Int((*(__pyv_151)) as i128)).collect())]), self.__base.long_message, None);
        let mut rng = __XlateRandom::new_seeded(42);
        for _ in 0..50 {
            todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_card_rarities_are_weighted_descending(&mut self) {
        let mut weights = { let __t = (crate::core::general::miq::miq_cards::_MIQ_CARD_RARITIES); vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter() }.map(|p| (p).0).collect::<Vec<_>>();
        __xlate_assert_eq(__XlatePyVal::List((weights).iter().map(|__pyv_153| __XlatePyVal::Int((*(__pyv_153)) as i128)).collect()), __XlatePyVal::List(({ let mut __v = weights.clone(); let __rev = true; __v.sort_by(|__a, __b| { let __o = __a.cmp(__b); if __rev { __o.reverse() } else { __o } }); __v }).iter().map(|__pyv_155| __XlatePyVal::Int((*(__pyv_155)) as i128)).collect()), self.__base.long_message, None);
        __xlate_assert_cmp(__xlate_py_binop("/", __xlate_py_builtin("min", vec![__XlatePyVal::List((weights).iter().map(|__pyv_160| __XlatePyVal::Int((*(__pyv_160)) as i128)).collect())]), __xlate_py_builtin("sum", vec![__XlatePyVal::List((weights).iter().map(|__pyv_163| __XlatePyVal::Int((*(__pyv_163)) as i128)).collect())])), __XlatePyVal::Float((0.05)), "less_equal", self.__base.long_message, None);
        for (_w, (lo, hi), mult, key) in { let __t = (crate::core::general::miq::miq_cards::_MIQ_CARD_RARITIES); vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter() } {
            __xlate_assert_in(__XlatePyVal::Str((key).to_string()), __XlatePyVal::List(((crate::core::general::miq::miq_cards::_MIQ_CARD_FRAME_STOPS)).iter().map(|__pyv_168| { let __pyt_169 = (__pyv_168); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_169.0).to_string()), __XlatePyVal::List(((&__pyt_169.1)).iter().map(|__pyv_170| { let __pyt_171 = (__pyv_170); __XlatePyVal::Tuple(vec![__XlatePyVal::Int((*(&__pyt_171.0)) as i128), __XlatePyVal::Int((*(&__pyt_171.1)) as i128), __XlatePyVal::Int((*(&__pyt_171.2)) as i128)]) }).collect())]) }).collect()), self.__base.long_message, None);
            __xlate_assert_cmp(__XlatePyVal::Int(((lo)) as i128), __XlatePyVal::Int(((hi)) as i128), "less_equal", self.__base.long_message, None);
            __xlate_assert_cmp(__XlatePyVal::Float((mult)), __XlatePyVal::Float((1.0)), "greater_equal", self.__base.long_message, None);
        }
        let mut rng = __XlateRandom::new_seeded(1);
        for _ in 0..50 {
            todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        }
    }
}

pub fn __data__AGO_DIR() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::path::PathBuf::from(g.__file__).canonicalize().unwrap_or_else(|_| std::path::PathBuf::from(g.__file__).to_path_buf()).parent().unwrap_or(std::path::Path::new("")).to_path_buf().parent().unwrap_or(std::path::Path::new("")).to_path_buf().join("assets").join("miq_ago"))
}

pub struct MiqAgoOverlayTest {
    pub __base: __XlateTestCase,
    pub font_path: Option<Value>,
    pub base: Vec<u8>,
}
impl MiqAgoOverlayTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new(), font_path: None, base: Vec::new() } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), font_path: None, base: Vec::new() };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| { self.setUp(); }),
                        "test_no_hit_returns_input_unchanged" => __xlate_catch(|| { self.test_no_hit_returns_input_unchanged(); }),
                        "test_rare_rate_is_two_percent" => __xlate_catch(|| { self.test_rare_rate_is_two_percent(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
        { let __v = None; *crate::core::general::miq::miq_line::__global__MIQ_AGO_CACHE().lock().unwrap() = __v; }
        self.base = crate::core::general::miq::miq_cards::render_miq_dark_png(Some(_avatar_bytes((200, 80, 120))), "テスト本文".to_string(), "名前".to_string(), "user".to_string(), (self.font_path).clone().map(|__x| __str_of(&(__x))));
    }
    pub fn test_assets_are_five_transparent_pngs(&self) {
        todo!("UNIMPLEMENTED: decorator `@_needs_ago_assets` on method `test_assets_are_five_transparent_pngs` is unsupported (mock patching is not modelled)")
    }
    pub fn test_force_overlay_changes_image(&self) {
        todo!("UNIMPLEMENTED: decorator `@_needs_ago_assets` on method `test_force_overlay_changes_image` is unsupported (mock patching is not modelled)")
    }
    pub fn test_no_hit_returns_input_unchanged(&mut self) {
        #[derive(Clone, Debug, serde::Serialize)]
        pub struct _MissRng {
        }
        impl _MissRng {
            pub fn __xlate_placeholder() -> Self { Self {  } }
            pub fn random(&self) -> f64 {
                0.99
            }
            // UNIMPLEMENTED: function `choice` has unannotated parameter(s): seq (tests/test_miq_formats.py:625:12)
            // UNIMPLEMENTED: function `uniform` has unannotated parameter(s): a, b (tests/test_miq_formats.py:628:12)
        }
        __xlate_assert_eq(__XlatePyVal::Bytes((crate::core::general::miq::miq_line::apply_ago_overlay(self.base, false, _MissRng())).clone()), __XlatePyVal::Bytes((self.base).clone()), self.__base.long_message, None);
    }
    pub fn test_rare_rate_is_two_percent(&mut self) {
        __xlate_assert_eq(__XlatePyVal::Float((crate::core::general::miq::miq_line::MIQ_AGO_RARE_RATE)), __XlatePyVal::Float((0.02)), self.__base.long_message, None);
    }
    pub fn test_hit_ratio_roughly_matches_rate(&self) {
        todo!("UNIMPLEMENTED: decorator `@_needs_ago_assets` on method `test_hit_ratio_roughly_matches_rate` is unsupported (mock patching is not modelled)")
    }
}

pub fn _solid_bytes(color: (i64, i64, i64), size: (i64, i64)) -> Vec<u8> {
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (color shape not proven)");
    let mut buf = __XlateBytesIO::new(Vec::new());
    match img {};
    buf.getvalue()
}

// UNIMPLEMENTED: function `_has_color` has unannotated parameter(s): img (tests/test_miq_formats.py:671:0)

pub struct MiqLineMediaTest {
    pub __base: __XlateTestCase,
    pub font_path: Option<Value>,
}
impl MiqLineMediaTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new(), font_path: None } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), font_path: None };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| { self.setUp(); }),
                        "test_image_only_entry_renders" => __xlate_catch(|| { self.test_image_only_entry_renders(); }),
                        "test_custom_emoji_segment_renders_inline" => __xlate_catch(|| { self.test_custom_emoji_segment_renders_inline(); }),
                        "test_sticker_entry_renders_without_bubble" => __xlate_catch(|| { self.test_sticker_entry_renders_without_bubble(); }),
                        "test_mixed_conversation_with_media" => __xlate_catch(|| { self.test_mixed_conversation_with_media(); }),
                        "test_unicode_emoji_text_renders" => __xlate_catch(|| { self.test_unicode_emoji_text_renders(); }),
                        "test_split_segments_with_and_without_image" => __xlate_catch(|| { self.test_split_segments_with_and_without_image(); }),
                        "test_sticker_renderable" => __xlate_catch(|| { self.test_sticker_renderable(); }),
                        "test_has_media_detection" => __xlate_catch(|| { self.test_has_media_detection(); }),
                        "test_unicode_emoji_probe" => __xlate_catch(|| { self.test_unicode_emoji_probe(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&self, __arg0: __T0) -> ! {
        todo!("UNIMPLEMENTED: return type of `_check_png` cannot be determined uniquely from its return statements (tests/test_miq_formats.py:681:4)")
    }
    pub fn test_image_only_entry_renders(&mut self) {
        let mut color = (255, 0, 128);
        let mut entry = _entry("写真家".to_string(), "".to_string(), 1, 39, ());
        entry["images"] = serde_json::to_value(&(vec![_solid_bytes(color, (120, 90))])).unwrap();
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(vec![entry], (self.font_path).clone().map(|__x| __str_of(&(__x)))));
        __xlate_assert_true(__XlatePyVal::Bool((_has_color(match img {}, color))), self.__base.long_message, None);
    }
    pub fn test_custom_emoji_segment_renders_inline(&mut self) {
        let mut color = (10, 200, 90);
        let mut entry = _entry("絵文字".to_string(), "".to_string(), 1, 39, ());
        entry["segments"] = serde_json::to_value(&(vec![serde_json::Value::Object(vec![(("type").to_string(), serde_json::to_value(&("text")).unwrap()), (("text").to_string(), serde_json::to_value(&("すごい")).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("type").to_string(), serde_json::to_value(&("emoji")).unwrap()), (("name").to_string(), serde_json::to_value(&("party")).unwrap()), (("image").to_string(), serde_json::to_value(&(_solid_bytes(color, (64, 64)))).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("type").to_string(), serde_json::to_value(&("text")).unwrap()), (("text").to_string(), serde_json::to_value(&("！")).unwrap())].into_iter().collect())])).unwrap();
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(vec![entry], (self.font_path).clone().map(|__x| __str_of(&(__x)))));
        __xlate_assert_true(__XlatePyVal::Bool((_has_color(match img {}, color))), self.__base.long_message, None);
    }
    pub fn test_sticker_entry_renders_without_bubble(&mut self) {
        let mut color = (255, 140, 0);
        let mut entry = _entry("スタンプ".to_string(), "".to_string(), 1, 39, ());
        entry["stickers"] = serde_json::to_value(&(vec![_solid_bytes(color, (160, 160))])).unwrap();
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(vec![entry], (self.font_path).clone().map(|__x| __str_of(&(__x)))));
        __xlate_assert_true(__XlatePyVal::Bool((_has_color(match img {}, color))), self.__base.long_message, None);
    }
    pub fn test_mixed_conversation_with_media(&mut self) {
        let mut entries = vec![_entry("相手".to_string(), "写真送るね".to_string(), 1, 36, ()), { let mut __dict_173 = serde_json::Map::new(); match &(_entry("相手".to_string(), "".to_string(), 1, 37, ())) { serde_json::Value::Object(__dm) => { for (__dk, __dv) in __dm { __dict_173.insert(__dk.clone(), __dv.clone()); } } __other => { __xlate_raise("TypeError", format!("'{}' object is not a mapping", match __other { serde_json::Value::Null => "NoneType", serde_json::Value::Bool(_) => "bool", serde_json::Value::Number(__n) => if __n.is_i64() || __n.is_u64() { "int" } else { "float" }, serde_json::Value::String(_) => "str", serde_json::Value::Array(_) => "list", serde_json::Value::Object(_) => "dict" })); } } __dict_173.insert(("images").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::to_value(&(_solid_bytes((0, 128, 255), (120, 90)))).unwrap()]))).unwrap()); serde_json::Value::Object(__dict_173) }, { let mut __dict_174 = serde_json::Map::new(); match &(_entry("自分".to_string(), "".to_string(), 2, 38, ())) { serde_json::Value::Object(__dm) => { for (__dk, __dv) in __dm { __dict_174.insert(__dk.clone(), __dv.clone()); } } __other => { __xlate_raise("TypeError", format!("'{}' object is not a mapping", match __other { serde_json::Value::Null => "NoneType", serde_json::Value::Bool(_) => "bool", serde_json::Value::Number(__n) => if __n.is_i64() || __n.is_u64() { "int" } else { "float" }, serde_json::Value::String(_) => "str", serde_json::Value::Array(_) => "list", serde_json::Value::Object(_) => "dict" })); } } __dict_174.insert(("stickers").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::to_value(&(_solid_bytes((255, 0, 0), (160, 160)))).unwrap()]))).unwrap()); serde_json::Value::Object(__dict_174) }, _entry("自分".to_string(), "ありがとう！".to_string(), 2, 39, ())];
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(entries, (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_unicode_emoji_text_renders(&mut self) {
        let mut entry = _entry("絵文字".to_string(), "テスト😀です🎉".to_string(), 1, 39, ());
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(vec![entry], (self.font_path).clone().map(|__x| __str_of(&(__x)))));
    }
    pub fn test_split_segments_with_and_without_image(&mut self) {
        let mut raw = "前<:party:123>後<a:live:456>";
        let mut segs = crate::core::general::miq::miq_line::_miq_line_split_segments(raw.to_string(), &(serde_json::to_value(&(serde_json::Value::Object(vec![((123).to_string(), serde_json::to_value(&(vec![105u8, 109u8, 103u8, 98u8, 121u8, 116u8, 101u8, 115u8])).unwrap())].into_iter().collect()))).unwrap()));
        __xlate_assert_eq(__xlate_py_subscript(__XlatePyVal::List((segs).iter().map(|__pyv_177| __xlate_py_from_json((__pyv_177))).collect()), __XlatePyVal::Int(((0)) as i128)), __XlatePyVal::Dict(vec![(__XlatePyVal::Str(("type").to_string()), __XlatePyVal::Str(("text").to_string())), (__XlatePyVal::Str(("text").to_string()), __XlatePyVal::Str(("前").to_string()))]), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_subscript(__XlatePyVal::List((segs).iter().map(|__pyv_181| __xlate_py_from_json((__pyv_181))).collect()), __XlatePyVal::Int(((1)) as i128)), __XlatePyVal::Str(("type").to_string())), __XlatePyVal::Str(("emoji").to_string()), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_subscript(__XlatePyVal::List((segs).iter().map(|__pyv_185| __xlate_py_from_json((__pyv_185))).collect()), __XlatePyVal::Int(((1)) as i128)), __XlatePyVal::Str(("image").to_string())), __XlatePyVal::Bytes((vec![105u8, 109u8, 103u8, 98u8, 121u8, 116u8, 101u8, 115u8]).clone()), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_subscript(__XlatePyVal::List((segs).iter().map(|__pyv_188| __xlate_py_from_json((__pyv_188))).collect()), __XlatePyVal::Int(((2)) as i128)), __XlatePyVal::Dict(vec![(__XlatePyVal::Str(("type").to_string()), __XlatePyVal::Str(("text").to_string())), (__XlatePyVal::Str(("text").to_string()), __XlatePyVal::Str(("後").to_string()))]), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_subscript(__XlatePyVal::List((segs).iter().map(|__pyv_191| __xlate_py_from_json((__pyv_191))).collect()), __XlatePyVal::Int(((3)) as i128)), __XlatePyVal::Dict(vec![(__XlatePyVal::Str(("type").to_string()), __XlatePyVal::Str(("text").to_string())), (__XlatePyVal::Str(("text").to_string()), __XlatePyVal::Str((":live:").to_string()))]), self.__base.long_message, None);
    }
    pub fn test_sticker_renderable(&mut self) {
        // UNIMPLEMENTED: class _S: field `format_type` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:737:8)
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::_miq_sticker_renderable(_S(1)))), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::_miq_sticker_renderable(_S(2)))), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::_miq_sticker_renderable(_S(4)))), self.__base.long_message, None);
        __xlate_assert_false(__XlatePyVal::Bool((crate::core::general::miq::miq::_miq_sticker_renderable(_S(3)))), self.__base.long_message, None);
    }
    pub fn test_has_media_detection(&mut self) {
        // UNIMPLEMENTED: class _Att: field `content_type` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:747:8)
        // UNIMPLEMENTED: class _Msg: field `attachments` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:752:8)
        __xlate_assert_false(__XlatePyVal::Bool((crate::core::general::miq::miq::_miq_line_message_has_media(_Msg("ただの文章")))), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::_miq_line_message_has_media(_Msg("")))), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::_miq_line_message_has_media(_Msg("")))), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::_miq_line_message_has_media(_Msg("やった<:party:123>")))), self.__base.long_message, None);
        __xlate_assert_false(__XlatePyVal::Bool((crate::core::general::miq::miq::_miq_line_message_has_media(_Msg("")))), self.__base.long_message, None);
    }
    pub fn test_unicode_emoji_probe(&mut self) {
        __xlate_assert_in(__XlatePyVal::Bool((crate::core::general::miq::miq_line::_miq_unicode_emoji_supported())), __XlatePyVal::Tuple(vec![__XlatePyVal::Bool((true)), __XlatePyVal::Bool((false))]), self.__base.long_message, None);
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeAuthor {
    pub id: Option<Value>,
    pub display_name: String,
    pub name: String,
}
impl _FakeAuthor {
    pub fn __xlate_placeholder() -> Self { Self { id: None, display_name: String::new(), name: String::new() } }
    pub fn new(user_id: Value) -> Self {
        let mut __this = Self { id: None, display_name: String::new(), name: String::new() };
        __this.id = Some(user_id);
        __this.display_name = format!("user{}", __str_of(&user_id));
        __this.name = format!("user{}", __str_of(&user_id));
        __this
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeReference {
    pub message_id: Option<Value>,
    pub resolved: Option<Value>,
    pub channel_id: Option<Value>,
}
impl _FakeReference {
    pub fn __xlate_placeholder() -> Self { Self { message_id: None, resolved: None, channel_id: None } }
    pub fn new(message_id: Value, resolved: Value, channel_id: Value) -> Self {
        let mut __this = Self { message_id: None, resolved: None, channel_id: None };
        __this.message_id = Some(message_id);
        __this.resolved = Some(resolved);
        __this.channel_id = Some(channel_id);
        __this
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeMessage {
    pub id: Option<Value>,
    pub content: String,
    pub clean_content: String,
    pub author: _FakeAuthor,
    pub reference: Option<Value>,
    pub channel: Option<Value>,
    pub created_at: __XlateDatetime,
}
impl _FakeMessage {
    pub fn __xlate_placeholder() -> Self { Self { id: None, content: String::new(), clean_content: String::new(), author: _FakeAuthor::__xlate_placeholder(), reference: None, channel: None, created_at: __XlateDatetime::from_timestamp(0.0, None) } }
    pub fn new(message_id: Value, text: String, reference: Value) -> Self {
        let mut __this = Self { id: None, content: String::new(), clean_content: String::new(), author: _FakeAuthor::__xlate_placeholder(), reference: None, channel: None, created_at: __XlateDatetime::from_timestamp(0.0, None) };
        __this.id = Some(message_id);
        __this.content = text;
        __this.clean_content = text;
        __this.author = _FakeAuthor::new(message_id);
        __this.reference = Some(reference);
        __this.channel = None;
        __this.created_at = __XlateDatetime::new(2026, 11, 5, 3, 39, 0, 0, Some(__XlateTimezone::utc()));
        __this
    }
}

pub struct MiqLineChainTest {
    pub __base: __XlateTestCase,
}
impl MiqLineChainTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new() } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new() };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_build_chain" => __xlate_catch(|| { self._build_chain(todo!("UNIMPLEMENTED: cleanup method argument")); }),
                        "test_chain_is_capped_at_four_and_chronological" => __xlate_catch(|| { self.test_chain_is_capped_at_four_and_chronological(); }),
                        "test_chain_single_message_without_reference" => __xlate_catch(|| { self.test_chain_single_message_without_reference(); }),
                        "test_chain_full_when_short" => __xlate_catch(|| { self.test_chain_full_when_short(); }),
                        "test_chain_cycle_does_not_loop" => __xlate_catch(|| { self.test_chain_cycle_does_not_loop(); }),
                        "test_chain_unresolved_reference_stops_quietly" => __xlate_catch(|| { self.test_chain_unresolved_reference_stops_quietly(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn _build_chain(&mut self, count: i64) -> Vec<_FakeMessage> {
        let mut msgs = (0..count).collect::<Vec<i64>>().iter().map(|i| _FakeMessage::new(serde_json::to_value(&((*i) + 1)).unwrap(), format!("msg{}", (*i) + 1), serde_json::Value::Null)).collect::<Vec<_>>();
        for i in 1..count {
            msgs[i as usize].reference = Some(serde_json::to_value(&(_FakeReference::new(serde_json::to_value(&(__xlate_index(&(msgs), i - 1 as i64).id)).unwrap(), serde_json::to_value(&(__xlate_index(&(msgs), i - 1 as i64))).unwrap(), serde_json::Value::Null))).unwrap());
        }
        msgs
    }
    pub fn test_chain_is_capped_at_four_and_chronological(&mut self) {
        let mut msgs = self._build_chain(6);
        let mut chain = __xlate_block_on(crate::core::general::miq::miq_line::miq_collect_line_chain(__xlate_index(&(msgs), -1 as i64), 4, ()));
        __xlate_assert_eq(__xlate_py_builtin("len", vec![__XlatePyVal::List((chain).iter().map(|__pyv_194| __xlate_py_from_json((__pyv_194))).collect())]), __XlatePyVal::Int(((crate::core::general::miq::miq::MIQ_LINE_MAX_MESSAGES)) as i128), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::Int(((crate::core::general::miq::miq::MIQ_LINE_MAX_MESSAGES)) as i128), __XlatePyVal::Int(((4)) as i128), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::List((chain.iter().map(|m| ((*m).get("id").cloned().unwrap_or(serde_json::Value::Null)).clone()).collect::<Vec<_>>()).iter().map(|__pyv_196| __xlate_py_from_json((__pyv_196))).collect()), __XlatePyVal::List(vec![__XlatePyVal::Int(((3)) as i128), __XlatePyVal::Int(((4)) as i128), __XlatePyVal::Int(((5)) as i128), __XlatePyVal::Int(((6)) as i128)]), self.__base.long_message, None);
    }
    pub fn test_chain_single_message_without_reference(&mut self) {
        let mut msg = _FakeMessage::new(serde_json::to_value(&(1)).unwrap(), "msg".to_string(), serde_json::Value::Null);
        let mut chain = __xlate_block_on(crate::core::general::miq::miq_line::miq_collect_line_chain(msg, 4, ()));
        __xlate_assert_eq(__XlatePyVal::List((chain.iter().map(|m| ((*m).get("id").cloned().unwrap_or(serde_json::Value::Null)).clone()).collect::<Vec<_>>()).iter().map(|__pyv_198| __xlate_py_from_json((__pyv_198))).collect()), __XlatePyVal::List(vec![__XlatePyVal::Int(((1)) as i128)]), self.__base.long_message, None);
    }
    pub fn test_chain_full_when_short(&mut self) {
        let mut msgs = self._build_chain(3);
        let mut chain = __xlate_block_on(crate::core::general::miq::miq_line::miq_collect_line_chain(__xlate_index(&(msgs), -1 as i64), 4, ()));
        __xlate_assert_eq(__XlatePyVal::List((chain.iter().map(|m| ((*m).get("id").cloned().unwrap_or(serde_json::Value::Null)).clone()).collect::<Vec<_>>()).iter().map(|__pyv_200| __xlate_py_from_json((__pyv_200))).collect()), __XlatePyVal::List(vec![__XlatePyVal::Int(((1)) as i128), __XlatePyVal::Int(((2)) as i128), __XlatePyVal::Int(((3)) as i128)]), self.__base.long_message, None);
    }
    pub fn test_chain_cycle_does_not_loop(&mut self) {
        let mut a = _FakeMessage::new(serde_json::to_value(&(1)).unwrap(), "a".to_string(), serde_json::Value::Null);
        let mut b = _FakeMessage::new(serde_json::to_value(&(2)).unwrap(), "b".to_string(), serde_json::Value::Null);
        a.reference = Some(serde_json::to_value(&(_FakeReference::new(serde_json::to_value(&(2)).unwrap(), serde_json::to_value(&(b)).unwrap(), serde_json::Value::Null))).unwrap());
        b.reference = Some(serde_json::to_value(&(_FakeReference::new(serde_json::to_value(&(1)).unwrap(), serde_json::to_value(&(a)).unwrap(), serde_json::Value::Null))).unwrap());
        let mut chain = __xlate_block_on(crate::core::general::miq::miq_line::miq_collect_line_chain(a, 4, ()));
        __xlate_assert_eq(__xlate_py_sorted_of(__XlatePyVal::List(((chain.iter().cloned().map(|m| m.get("id").cloned().unwrap_or(serde_json::Value::Null))).collect::<Vec<_>>()).iter().map(|__pyv_203| __xlate_py_from_json((__pyv_203))).collect())), __XlatePyVal::List(vec![__XlatePyVal::Int(((1)) as i128), __XlatePyVal::Int(((2)) as i128)]), self.__base.long_message, None);
    }
    pub fn test_chain_unresolved_reference_stops_quietly(&mut self) {
        #[derive(Clone, Debug, serde::Serialize)]
        pub struct _Channel {
        }
        impl _Channel {
            pub fn __xlate_placeholder() -> Self { Self {  } }
            // UNIMPLEMENTED: function `fetch_message` has unannotated parameter(s): message_id (tests/test_miq_formats.py:829:12)
        }
        #[derive(Clone, Debug, serde::Serialize)]
        pub struct _Resp {
        }
        impl _Resp {
            pub fn __xlate_placeholder() -> Self { Self {  } }
            pub const status: i64 = 404;
            pub const reason: &'static str = "Not Found";
        }
        let mut msg = _FakeMessage::new(serde_json::to_value(&(5)).unwrap(), "top".to_string(), serde_json::Value::Null);
        msg.reference = Some(serde_json::to_value(&(_FakeReference::new(serde_json::to_value(&(4)).unwrap(), serde_json::Value::Null, serde_json::Value::Null))).unwrap());
        msg.channel = Some(serde_json::to_value(&(_Channel())).unwrap());
        let mut chain = __xlate_block_on(crate::core::general::miq::miq_line::miq_collect_line_chain(msg, 4, ()));
        __xlate_assert_eq(__XlatePyVal::List((chain.iter().map(|m| ((*m).get("id").cloned().unwrap_or(serde_json::Value::Null)).clone()).collect::<Vec<_>>()).iter().map(|__pyv_205| __xlate_py_from_json((__pyv_205))).collect()), __XlatePyVal::List(vec![__XlatePyVal::Int(((5)) as i128)]), self.__base.long_message, None);
    }
}

// from unittest import mock (mapped)

// project import `core.general.miq.miq` resolved via crate::

// project import `core.general.miq.miq_line` resolved via crate::

// project import `core.general.miq.miq_styles` resolved via crate::

pub struct MiqFontPathRegressionTest {
    pub __base: __XlateTestCase,
}
impl MiqFontPathRegressionTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new() } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new() };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_asset_fonts_dir_is_bundled_dir" => __xlate_catch(|| { self.test_asset_fonts_dir_is_bundled_dir(); }),
                        "test_repo_font_points_at_existing_file" => __xlate_catch(|| { self.test_repo_font_points_at_existing_file(); }),
                        "test_special_font_path_finds_bundled_dela" => __xlate_catch(|| { self.test_special_font_path_finds_bundled_dela(); }),
                        "test_emoji_font_path_prefers_bundled" => __xlate_catch(|| { self.test_emoji_font_path_prefers_bundled(); }),
                        "test_ago_dir_resolves_under_repo_assets" => __xlate_catch(|| { self.test_ago_dir_resolves_under_repo_assets(); }),
                        "test_miq_file_default_is_repo_data_dir" => __xlate_catch(|| { self.test_miq_file_default_is_repo_data_dir(); }),
                        "test_read_file_falls_back_to_stray" => __xlate_catch(|| { self.test_read_file_falls_back_to_stray(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn test_asset_fonts_dir_is_bundled_dir(&mut self) {
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::__data__MIQ_ASSET_FONTS().is_dir())), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::__data__MIQ_ASSET_FONTS().join("DelaGothicOne-Regular.ttf").is_file())), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::Path((crate::core::general::miq::miq::__data__MIQ_ASSET_FONTS()).display().to_string()), __xlate_py_binop("/", __xlate_py_binop("/", __XlatePyVal::Path((std::path::PathBuf::from(ROOT)).display().to_string()), __XlatePyVal::Str(("assets").to_string())), __XlatePyVal::Str(("fonts").to_string())), self.__base.long_message, None);
    }
    pub fn test_repo_font_points_at_existing_file(&mut self) {
        __xlate_assert_true(__XlatePyVal::Bool((std::path::PathBuf::from(crate::core::general::miq::miq::__data__MIQ_REPO_FONT()).is_file())), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::Path((std::path::PathBuf::from(crate::core::general::miq::miq::__data__MIQ_REPO_FONT())).display().to_string()), __xlate_py_binop("/", __XlatePyVal::Path((std::path::PathBuf::from(ROOT)).display().to_string()), __XlatePyVal::Str(("font.ttf").to_string())), self.__base.long_message, None);
    }
    pub fn test_special_font_path_finds_bundled_dela(&mut self) {
        let mut found = crate::core::general::miq::miq_styles::_miq_special_font_path(vec!["DelaGothicOne".to_string()]);
        { let __v = match &(found) { Some(__pyv_207) => __XlatePyVal::Str((__pyv_207).to_string()), None => __XlatePyVal::Null }; if matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, "unexpectedly None".to_string(), None); } };
        __xlate_assert_true(__XlatePyVal::Bool((std::path::PathBuf::from(found).is_file())), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::_font_covers_japanese((found).clone().unwrap()))), self.__base.long_message, None);
    }
    pub fn test_emoji_font_path_prefers_bundled(&mut self) {
        let mut orig = crate::core::general::miq::miq::__global__MIQ_EMOJI_PATH_CACHE().lock().unwrap().clone();
        { let __v = None; *crate::core::general::miq::miq::__global__MIQ_EMOJI_PATH_CACHE().lock().unwrap() = __v; }
        let mut found: Option<String> = None;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_209: Option<()> = None;
            let mut __try_pend_210: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_208 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                found = crate::core::general::miq::miq::_miq_emoji_font_path();
                None
            }));
            match __try_res_208 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_209 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    __try_pend_210 = Some(__payload);
                }
            }
            { let __v = orig; *crate::core::general::miq::miq::__global__MIQ_EMOJI_PATH_CACHE().lock().unwrap() = __v; }
            if let Some(__p) = __try_pend_210 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_209 {
                return;
            }
        }
        __xlate_assert_eq(match &(found) { Some(__pyv_212) => __XlatePyVal::Str((__pyv_212).to_string()), None => __XlatePyVal::Null }, __xlate_py_builtin("str", vec![__xlate_py_binop("/", __xlate_py_binop("/", __xlate_py_binop("/", __XlatePyVal::Path((std::path::PathBuf::from(ROOT)).display().to_string()), __XlatePyVal::Str(("assets").to_string())), __XlatePyVal::Str(("fonts").to_string())), __XlatePyVal::Str(("NotoColorEmoji.ttf").to_string()))]), self.__base.long_message, None);
    }
    pub fn test_ago_dir_resolves_under_repo_assets(&mut self) {
        __xlate_assert_eq(__XlatePyVal::Path((crate::core::general::miq::miq_line::__data__MIQ_AGO_DIR()).display().to_string()), __xlate_py_binop("/", __xlate_py_binop("/", __XlatePyVal::Path((std::path::PathBuf::from(ROOT)).display().to_string()), __XlatePyVal::Str(("assets").to_string())), __XlatePyVal::Str(("miq_ago").to_string())), self.__base.long_message, None);
        if crate::core::general::miq::miq_line::__data__MIQ_AGO_DIR().is_dir() {
            __xlate_assert_eq(__xlate_py_builtin("len", vec![__xlate_py_list_of(__XlatePyVal::List((__xlate_glob(&crate::core::general::miq::miq_line::__data__MIQ_AGO_DIR(), &"ago_*.png", false)).iter().map(|__pyv_216| __XlatePyVal::Path((__pyv_216).display().to_string())).collect()))]), __XlatePyVal::Int(((5)) as i128), self.__base.long_message, None);
        }
    }
    pub fn test_miq_file_default_is_repo_data_dir(&mut self) {
        if (std::env::var(&"MIQ_DATA_PATH").ok()).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __xlate_skip(format!("{}", "MIQ_DATA_PATH 指定時は既定パスの対象外"));
        }
        __xlate_assert_eq(__XlatePyVal::Path((_miq_mod.MIQ_FILE).display().to_string()), __xlate_py_binop("/", __xlate_py_binop("/", __XlatePyVal::Path((std::path::PathBuf::from(ROOT)).display().to_string()), __XlatePyVal::Str(("data").to_string())), __XlatePyVal::Str(("miq.json").to_string())), self.__base.long_message, None);
    }
    pub fn test_read_file_falls_back_to_stray(&mut self) {
        let __td_217 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_217.name();
        let mut main = std::path::PathBuf::from(tmp).join("miq.json");
        let mut stray = std::path::PathBuf::from(tmp).join("stray.json");
        { let __s = &serde_json::to_string(&serde_json::Value::Object(vec![(("users").to_string(), (serde_json::Value::Object(vec![(("42").to_string(), (serde_json::Value::Object(vec![(("format").to_string(), serde_json::to_value(&("pop")).unwrap())].into_iter().collect())).clone())].into_iter().collect())).clone())].into_iter().collect())).unwrap(); std::fs::write(&stray, __s).unwrap(); __s.chars().count() as i64 };
        // UNIMPLEMENTED: unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) (tests/test_miq_formats.py:901:12)
        __td_217.exit();
    }
}

pub struct MiqBundledOnlyRenderTest {
    pub __base: __XlateTestCase,
    pub _orig_defs: Option<Value>,
    pub _orig_symbols: (&str, &str, &str, &str),
}
impl MiqBundledOnlyRenderTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new(), _orig_defs: None, _orig_symbols: ("", "", "", "") } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), _orig_defs: None, _orig_symbols: ("", "", "", "") };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| { self.setUp(); }),
                        "_restore" => __xlate_catch(|| { self._restore(); }),
                        "test_available_fonts_are_bundled_and_cover_japanese" => __xlate_catch(|| { self.test_available_fonts_are_bundled_and_cover_japanese(); }),
                        "test_unit_chain_covers_japanese_text" => __xlate_catch(|| { self.test_unit_chain_covers_japanese_text(); }),
                        "test_pop_renders_body_and_name" => __xlate_catch(|| { self.test_pop_renders_body_and_name(); }),
                        "test_quote_renders_japanese" => __xlate_catch(|| { self.test_quote_renders_japanese(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._orig_defs = Some(serde_json::to_value(&(_miq_mod._MIQ_FONT_DEFS)).unwrap());
        self._orig_symbols = crate::core::general::miq::miq::_MIQ_SYMBOL_PATHS;
        let mut root = std::path::PathBuf::from(ROOT);
        // UNIMPLEMENTED: function `_bundled` has unannotated parameter(s): paths (tests/test_miq_formats.py:924:8)
        _miq_mod._MIQ_FONT_DEFS = { let __v = &((self._orig_defs).as_ref().expect("NoneType is not iterable")); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() }.filter_map(|__comp_item| { let __arr = __comp_item.as_array(); let key = __arr.and_then(|__a| __a.get(0)).cloned().unwrap_or(serde_json::Value::Null); let label = __arr.and_then(|__a| __a.get(1)).cloned().unwrap_or(serde_json::Value::Null); let paths = __arr.and_then(|__a| __a.get(2)).cloned().unwrap_or(serde_json::Value::Null); Some((key, label, _bundled(paths))) }).collect::<Vec<_>>();
        _miq_mod._MIQ_SYMBOL_PATHS = ();
        { let __v = None; *crate::core::general::miq::miq::__global__MIQ_FONTS_CACHE().lock().unwrap() = __v; }
        self.__base.cleanups.push(__XlateCleanup::Named("_restore".to_string()));
    }
    pub fn _restore(&mut self) {
        _miq_mod._MIQ_FONT_DEFS = self._orig_defs;
        _miq_mod._MIQ_SYMBOL_PATHS = self._orig_symbols;
        { let __v = None; *crate::core::general::miq::miq::__global__MIQ_FONTS_CACHE().lock().unwrap() = __v; }
    }
    pub fn _dark_pixels<__T0, __T1>(&self, __arg0: __T0, __arg1: __T1) -> ! {
        todo!("UNIMPLEMENTED: method `_dark_pixels` has unannotated parameter `img`")
    }
    pub fn test_available_fonts_are_bundled_and_cover_japanese(&mut self) {
        let mut fonts = crate::core::general::miq::miq::_miq_available_fonts();
        __xlate_assert_true(__XlatePyVal::List((fonts).iter().map(|__pyv_221| { let __pyt_222 = (__pyv_221); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_222.0).to_string()), __XlatePyVal::Str((&__pyt_222.1).to_string()), match (&__pyt_222.2) { Some(__pyv_223) => __XlatePyVal::Str((__pyv_223).to_string()), None => __XlatePyVal::Null }]) }).collect()), self.__base.long_message, None);
        for (_key, _label, path) in fonts.iter().cloned() {
            if (path).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __xlate_assert_true(__XlatePyVal::Bool(((std::path::PathBuf::from(path.clone().unwrap())).starts_with(&std::path::PathBuf::from(ROOT)))), self.__base.long_message, None);
            }
        }
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::_font_covers_japanese(((__xlate_index(&(fonts), 0 as i64)).2).clone().unwrap()))), self.__base.long_message, None);
    }
    pub fn test_unit_chain_covers_japanese_text(&mut self) {
        let mut font_path = (__xlate_index(&(crate::core::general::miq::miq::_miq_available_fonts()), 0 as i64)).2;
        let mut chain = crate::core::general::miq::miq::_miq_fallback_fonts(font_path, 40);
        let mut emoji_path = crate::core::general::miq::miq::_miq_emoji_font_path();
        for unit in crate::core::general::miq::miq::_miq_split_units("アミノともうします".to_string()).iter().cloned() {
            let (mut kind, mut _font) = crate::core::general::miq::miq::_miq_unit_font(unit, chain, emoji_path);
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_pop_renders_body_and_name(&mut self) {
        let mut font_path = (__xlate_index(&(crate::core::general::miq::miq::_miq_available_fonts()), 0 as i64)).2;
        let mut data = crate::core::general::miq::miq_cards::render_miq_pop_png(Some(_avatar_bytes((200, 80, 120))), "アミノともうします".to_string(), "アミノ".to_string(), "amino".to_string(), font_path);
        let mut img = todo!("UNIMPLEMENTED: method `convert` has no rule");
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        __xlate_assert_cmp(__XlatePyVal::Int(((self._dark_pixels(match img {}, (60, 110, 760, 590)))) as i128), __XlatePyVal::Int(((300)) as i128), "greater", self.__base.long_message, None);
        __xlate_assert_cmp(__XlatePyVal::Int(((self._dark_pixels(match img {}, (860, 428, 1128, 476)))) as i128), __XlatePyVal::Int(((50)) as i128), "greater", self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq::_font_covers_japanese((font_path).clone().unwrap()))), self.__base.long_message, None);
    }
    pub fn test_quote_renders_japanese(&mut self) {
        let mut font_path = (__xlate_index(&(crate::core::general::miq::miq::_miq_available_fonts()), 0 as i64)).2;
        let mut data = crate::core::general::miq::miq::render_miq_png(Some(_avatar_bytes((200, 80, 120))), "アミノともうします".to_string(), "アミノ".to_string(), "amino".to_string(), HashMap::from([("font_path".to_string(), serde_json::to_value(&((font_path).clone().unwrap())).unwrap())]));
        let mut img = todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
}

// import types (SimpleNamespace mapped)

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeCogForRegen {
    pub __base: crate::core::general::miq::miq::MiqMixin,
    pub calls: Vec<String>,
    pub bot: (),
    pub line_refused: bool,
}
impl _FakeCogForRegen {
    pub fn __xlate_placeholder() -> Self { Self { __base: crate::core::general::miq::miq::MiqMixin::__xlate_placeholder(), calls: Vec::new(), bot: (), line_refused: false } }
    pub fn new() -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.calls = vec![];
        __this.bot = ();
        __this.line_refused = false;
        __this
    }
    // UNIMPLEMENTED: function `_miq_build_file` has unannotated parameter(s): author, text, prefs, size_limit, created_at (tests/test_miq_formats.py:998:4)
    // UNIMPLEMENTED: function `_miq_line_file_for` has unannotated parameter(s): target, requester_id, prefs, size_limit (tests/test_miq_formats.py:1002:4)
    // UNIMPLEMENTED: function `_miq_pair_file_for` has unannotated parameter(s): target, requester_id, prefs, size_limit (tests/test_miq_formats.py:1006:4)
    // UNIMPLEMENTED: function `_miq_versus_file_for` has unannotated parameter(s): target, requester_id, prefs, size_limit (tests/test_miq_formats.py:1010:4)
}

pub struct MiqRegenerateDispatchTest {
    pub __base: __XlateTestCase,
    pub _orig_file: PathBuf,
    pub _orig_data: Option<Value>,
    pub _tmp: __XlateTempDir,
    pub cog: _FakeCogForRegen,
}
impl MiqRegenerateDispatchTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new(), _orig_file: std::path::PathBuf::new(), _orig_data: None, _tmp: __XlateTempDir::new(None, None, None, true, true), cog: _FakeCogForRegen::__xlate_placeholder() } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new(), _orig_file: std::path::PathBuf::new(), _orig_data: None, _tmp: __XlateTempDir::new(None, None, None, true, true), cog: _FakeCogForRegen::__xlate_placeholder() };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| { self.setUp(); }),
                        "tearDown" => __xlate_catch(|| { self.tearDown(); }),
                        "_target" => __xlate_catch(|| { self._target(todo!("UNIMPLEMENTED: cleanup method argument"), todo!("UNIMPLEMENTED: cleanup method argument")); }),
                        "test_single_format_dispatches_to_build_file" => __xlate_catch(|| { self.test_single_format_dispatches_to_build_file(); }),
                        "test_line_dispatches_to_chain_builder" => __xlate_catch(|| { self.test_line_dispatches_to_chain_builder(); }),
                        "test_pair_dispatches_to_chain_builder" => __xlate_catch(|| { self.test_pair_dispatches_to_chain_builder(); }),
                        "test_versus_dispatches_to_chain_builder" => __xlate_catch(|| { self.test_versus_dispatches_to_chain_builder(); }),
                        "test_random_resolves_into_pool_each_time" => __xlate_catch(|| { self.test_random_resolves_into_pool_each_time(); }),
                        "test_regenerate_rereads_requester_prefs" => __xlate_catch(|| { self.test_regenerate_rereads_requester_prefs(); }),
                        "test_refusing_author_blocks_regeneration" => __xlate_catch(|| { self.test_refusing_author_blocks_regeneration(); }),
                        "test_own_message_allowed_even_when_refusing" => __xlate_catch(|| { self.test_own_message_allowed_even_when_refusing(); }),
                        "test_chain_refusal_blocks_regeneration" => __xlate_catch(|| { self.test_chain_refusal_blocks_regeneration(); }),
                        "test_textless_target_rejected_for_single_format" => __xlate_catch(|| { self.test_textless_target_rejected_for_single_format(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn setUp(&mut self) {
        self._orig_file = _miq_mod.MIQ_FILE;
        self._orig_data = crate::core::general::miq::miq::__global__MIQ_DATA().lock().unwrap().clone();
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        _miq_mod.MIQ_FILE = std::path::PathBuf::from(self._tmp.name()).join("miq.json");
        { let __v = None; *crate::core::general::miq::miq::__global__MIQ_DATA().lock().unwrap() = __v; }
        self.cog = _FakeCogForRegen::new();
    }
    pub fn tearDown(&mut self) {
        _miq_mod.MIQ_FILE = self._orig_file;
        { let __v = self._orig_data; *crate::core::general::miq::miq::__global__MIQ_DATA().lock().unwrap() = __v; }
        self._tmp.cleanup();
    }
    pub fn _target(&mut self, author_id: i64, text: String) -> _FakeMessage {
        _FakeMessage::new(serde_json::to_value(&(author_id)).unwrap(), text, serde_json::Value::Null)
    }
    pub fn _regen<__T0, __T1, __T2>(&self, __arg0: __T0, __arg1: __T1, __arg2: __T2) -> ! {
        todo!("UNIMPLEMENTED: return type of `_regen` cannot be determined uniquely from its return statements (tests/test_miq_formats.py:1033:4)")
    }
    pub fn test_single_format_dispatches_to_build_file(&mut self) {
        let __never_224 = self._regen(self._target(42, "引用したい本文です".to_string()), 999, "manga".to_string());
        let mut file = match __never_224 {};
        let mut resolved = match __never_224 {};
        let mut error = match __never_224 {};
        { let __v = match error {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        { let __v = match file {}; if matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, "unexpectedly None".to_string(), None); } };
        __xlate_assert_eq(match resolved {}, __XlatePyVal::Str(("manga").to_string()), self.__base.long_message, None);
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_line_dispatches_to_chain_builder(&mut self) {
        let __never_225 = self._regen(self._target(42, "引用したい本文です".to_string()), 999, "line".to_string());
        let mut file = match __never_225 {};
        let mut resolved = match __never_225 {};
        let mut error = match __never_225 {};
        { let __v = match error {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        __xlate_assert_eq(match resolved {}, __XlatePyVal::Str(("line").to_string()), self.__base.long_message, None);
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_pair_dispatches_to_chain_builder(&mut self) {
        let __never_226 = self._regen(self._target(42, "引用したい本文です".to_string()), 999, "pair".to_string());
        let mut file = match __never_226 {};
        let mut resolved = match __never_226 {};
        let mut error = match __never_226 {};
        { let __v = match error {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        __xlate_assert_eq(match resolved {}, __XlatePyVal::Str(("pair").to_string()), self.__base.long_message, None);
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_versus_dispatches_to_chain_builder(&mut self) {
        let __never_227 = self._regen(self._target(42, "引用したい本文です".to_string()), 999, "versus".to_string());
        let mut file = match __never_227 {};
        let mut resolved = match __never_227 {};
        let mut error = match __never_227 {};
        { let __v = match error {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        __xlate_assert_eq(match resolved {}, __XlatePyVal::Str(("versus").to_string()), self.__base.long_message, None);
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_random_resolves_into_pool_each_time(&mut self) {
        let __never_228 = self._regen(self._target(42, "引用したい本文です".to_string()), 999, "random".to_string());
        let mut file = match __never_228 {};
        let mut resolved = match __never_228 {};
        let mut error = match __never_228 {};
        { let __v = match error {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        __xlate_assert_in(match resolved {}, { let __pyt_230 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL).clone(); __XlatePyVal::Tuple(vec![__XlatePyVal::Str((&__pyt_230.0).to_string()), __XlatePyVal::Str((&__pyt_230.1).to_string()), __XlatePyVal::Str((&__pyt_230.2).to_string()), __XlatePyVal::Str((&__pyt_230.3).to_string()), __XlatePyVal::Str((&__pyt_230.4).to_string()), __XlatePyVal::Str((&__pyt_230.5).to_string()), __XlatePyVal::Str((&__pyt_230.6).to_string()), __XlatePyVal::Str((&__pyt_230.7).to_string()), __XlatePyVal::Str((&__pyt_230.8).to_string()), __XlatePyVal::Str((&__pyt_230.9).to_string()), __XlatePyVal::Str((&__pyt_230.10).to_string()), __XlatePyVal::Str((&__pyt_230.11).to_string()), __XlatePyVal::Str((&__pyt_230.12).to_string()), __XlatePyVal::Str((&__pyt_230.13).to_string()), __XlatePyVal::Str((&__pyt_230.14).to_string()), __XlatePyVal::Str((&__pyt_230.15).to_string()), __XlatePyVal::Str((&__pyt_230.16).to_string()), __XlatePyVal::Str((&__pyt_230.17).to_string()), __XlatePyVal::Str((&__pyt_230.18).to_string())]) }, self.__base.long_message, None);
        __xlate_assert_not_in(match resolved {}, __XlatePyVal::Tuple(vec![__XlatePyVal::Str(("line").to_string()), __XlatePyVal::Str(("pair").to_string()), __XlatePyVal::Str(("versus").to_string()), __XlatePyVal::Str(("random").to_string())]), self.__base.long_message, None);
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_regenerate_rereads_requester_prefs(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(999);
        prefs["font"] = serde_json::to_value(&("gothic")).unwrap();
        __xlate_block_on(crate::core::general::miq::miq::miq_save_prefs(999, &(prefs)));
        let __never_231 = self._regen(self._target(42, "引用したい本文です".to_string()), 999, "manga".to_string());
        let mut file = match __never_231 {};
        let mut resolved = match __never_231 {};
        let mut error = match __never_231 {};
        { let __v = match error {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_subscript(__xlate_py_subscript(__XlatePyVal::List((self.cog.calls).iter().map(|__pyv_236| __XlatePyVal::Str((__pyv_236).to_string())).collect()), __XlatePyVal::Int(((0)) as i128)), __XlatePyVal::Int(((1)) as i128)), __XlatePyVal::Str(("font").to_string())), __XlatePyVal::Str(("gothic").to_string()), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_subscript(__xlate_py_subscript(__XlatePyVal::List((self.cog.calls).iter().map(|__pyv_241| __XlatePyVal::Str((__pyv_241).to_string())).collect()), __XlatePyVal::Int(((0)) as i128)), __XlatePyVal::Int(((1)) as i128)), __XlatePyVal::Str(("format").to_string())), __XlatePyVal::Str(("manga").to_string()), self.__base.long_message, None);
    }
    pub fn test_refusing_author_blocks_regeneration(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(42);
        prefs["refuse"] = serde_json::to_value(&(true)).unwrap();
        __xlate_block_on(crate::core::general::miq::miq::miq_save_prefs(42, &(prefs)));
        let __never_242 = self._regen(self._target(42, "引用したい本文です".to_string()), 999, "manga".to_string());
        let mut file = match __never_242 {};
        let mut resolved = match __never_242 {};
        let mut error = match __never_242 {};
        { let __v = match file {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        { let __v = match error {}; if matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, "unexpectedly None".to_string(), None); } };
        __xlate_assert_eq(__XlatePyVal::List((self.cog.calls).iter().map(|__pyv_244| __XlatePyVal::Str((__pyv_244).to_string())).collect()), __XlatePyVal::List(vec![]), self.__base.long_message, None);
    }
    pub fn test_own_message_allowed_even_when_refusing(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(42);
        prefs["refuse"] = serde_json::to_value(&(true)).unwrap();
        __xlate_block_on(crate::core::general::miq::miq::miq_save_prefs(42, &(prefs)));
        let __never_245 = self._regen(self._target(42, "引用したい本文です".to_string()), 42, "manga".to_string());
        let mut file = match __never_245 {};
        let mut resolved = match __never_245 {};
        let mut error = match __never_245 {};
        { let __v = match error {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_chain_refusal_blocks_regeneration(&mut self) {
        self.cog.line_refused = true;
        let __never_246 = self._regen(self._target(42, "引用したい本文です".to_string()), 999, "line".to_string());
        let mut file = match __never_246 {};
        let mut resolved = match __never_246 {};
        let mut error = match __never_246 {};
        { let __v = match file {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        { let __v = match error {}; if matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, "unexpectedly None".to_string(), None); } };
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_textless_target_rejected_for_single_format(&mut self) {
        let __never_247 = self._regen(self._target(42, "".to_string()), 999, "manga".to_string());
        let mut file = match __never_247 {};
        let mut resolved = match __never_247 {};
        let mut error = match __never_247 {};
        { let __v = match file {}; if !matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, format!("{} is not None", __xlate_py_repr(&__v)), None); } };
        { let __v = match error {}; if matches!(__v, __XlatePyVal::Null) { __xlate_assert_fail(self.__base.long_message, "unexpectedly None".to_string(), None); } };
        __xlate_assert_eq(__XlatePyVal::List((self.cog.calls).iter().map(|__pyv_249| __XlatePyVal::Str((__pyv_249).to_string())).collect()), __XlatePyVal::List(vec![]), self.__base.long_message, None);
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeViewMessage {
    pub edits: Vec<HashMap<String, Value>>,
    pub delete_calls: i64,
}
impl _FakeViewMessage {
    pub fn __xlate_placeholder() -> Self { Self { edits: Vec::new(), delete_calls: 0i64 } }
    pub fn new() -> Self {
        let mut __this = Self { edits: Vec::new(), delete_calls: 0i64 };
        __this.edits = Vec::<HashMap<String, Value>>::new();
        __this.delete_calls = 0;
        __this
    }
    pub async fn edit(&mut self, kwargs: HashMap<String, Value>) {
        self.edits.push(kwargs.clone());
    }
    pub async fn delete(&mut self) {
        self.delete_calls += 1;
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeInteractionResponse {
    pub messages: Vec<Value>,
    pub deferred: bool,
}
impl _FakeInteractionResponse {
    pub fn __xlate_placeholder() -> Self { Self { messages: Vec::new(), deferred: false } }
    pub fn new() -> Self {
        let mut __this = Self { messages: Vec::new(), deferred: false };
        __this.messages = Vec::<serde_json::Value>::new();
        __this.deferred = false;
        __this
    }
    pub async fn send_message<__T0, __T1>(&self, __arg0: __T0, __arg1: __T1) -> ! {
        todo!("UNIMPLEMENTED: method `send_message` has unannotated parameter `content`")
    }
    pub async fn defer(&mut self, kwargs: HashMap<String, Value>) {
        self.deferred = true;
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeInteractionFollowup {
    pub messages: Vec<Value>,
}
impl _FakeInteractionFollowup {
    pub fn __xlate_placeholder() -> Self { Self { messages: Vec::new() } }
    pub fn new() -> Self {
        let mut __this = Self { messages: Vec::new() };
        __this.messages = Vec::<serde_json::Value>::new();
        __this
    }
    pub async fn send<__T0, __T1>(&self, __arg0: __T0, __arg1: __T1) -> ! {
        todo!("UNIMPLEMENTED: method `send` has unannotated parameter `content`")
    }
}

// UNIMPLEMENTED: class _FakeInteraction: field `message` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1142:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeChannel {
    pub _target: Option<Value>,
    pub _error: Option<Value>,
}
impl _FakeChannel {
    pub fn __xlate_placeholder() -> Self { Self { _target: None, _error: None } }
    pub fn new(target: Value, error: Value) -> Self {
        let mut __this = Self { _target: None, _error: None };
        __this._target = Some(target);
        __this._error = Some(error);
        __this
    }
    pub async fn fetch_message<__T0>(&self, __arg0: __T0) -> ! {
        todo!("UNIMPLEMENTED: method `fetch_message` has unannotated parameter `message_id`")
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeBotForOutput {
    pub _channel: Option<Value>,
}
impl _FakeBotForOutput {
    pub fn __xlate_placeholder() -> Self { Self { _channel: None } }
    pub fn new(channel: Value) -> Self {
        let mut __this = Self { _channel: None };
        __this._channel = Some(channel);
        __this
    }
    pub fn get_channel<__T0>(&self, __arg0: __T0) -> ! {
        todo!("UNIMPLEMENTED: method `get_channel` has unannotated parameter `channel_id`")
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _FakeCogForOutputView {
    pub bot: _FakeBotForOutput,
    pub regen_result: Option<Value>,
    pub regen_calls: Vec<Value>,
}
impl _FakeCogForOutputView {
    pub fn __xlate_placeholder() -> Self { Self { bot: _FakeBotForOutput::__xlate_placeholder(), regen_result: None, regen_calls: Vec::new() } }
    pub fn new(channel: Value, regen_result: Value) -> Self {
        let mut __this = Self { bot: _FakeBotForOutput::__xlate_placeholder(), regen_result: None, regen_calls: Vec::new() };
        __this.bot = _FakeBotForOutput::new(channel);
        __this.regen_result = Some(serde_json::to_value(&(if __xlate_value_compare("is-not", &regen_result, &{ let _ = (()); serde_json::Value::Null }) { regen_result } else { (__XlateObject::new(), "neon".to_string(), ()) })).unwrap());
        __this.regen_calls = Vec::<serde_json::Value>::new();
        __this
    }
    pub async fn _miq_regenerate_file<__T0, __T1, __T2, __T3>(&self, __arg0: __T0, __arg1: __T1, __arg2: __T2, __arg3: __T3) -> ! {
        todo!("UNIMPLEMENTED: method `_miq_regenerate_file` has unannotated parameter `target`")
    }
}

pub struct MiqOutputViewTest {
    pub __base: __XlateTestCase,
}
impl MiqOutputViewTest {
    pub fn __xlate_placeholder() -> Self { Self { __base: __XlateTestCase::new() } }
    pub fn new() -> Self {
        let mut __this = Self { __base: __XlateTestCase::new() };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_view" => __xlate_catch(|| { self._view(todo!("UNIMPLEMENTED: cleanup method argument"), todo!("UNIMPLEMENTED: cleanup method argument")); }),
                        "_select_of" => __xlate_catch(|| { self._select_of(todo!("UNIMPLEMENTED: cleanup method argument")); }),
                        "test_can_manage_helper" => __xlate_catch(|| { self.test_can_manage_helper(); }),
                        "test_select_options_cover_all_formats_within_limit" => __xlate_catch(|| { self.test_select_options_cover_all_formats_within_limit(); }),
                        "test_delete_by_requester" => __xlate_catch(|| { self.test_delete_by_requester(); }),
                        "test_delete_by_target_author" => __xlate_catch(|| { self.test_delete_by_target_author(); }),
                        "test_delete_denied_for_third_party" => __xlate_catch(|| { self.test_delete_denied_for_third_party(); }),
                        "test_format_change_edits_message_with_new_file" => __xlate_catch(|| { self.test_format_change_edits_message_with_new_file(); }),
                        "test_format_change_failure_keeps_message" => __xlate_catch(|| { self.test_format_change_failure_keeps_message(); }),
                        "test_format_change_missing_target_keeps_message" => __xlate_catch(|| { self.test_format_change_missing_target_keeps_message(); }),
                        "test_format_change_denied_for_third_party" => __xlate_catch(|| { self.test_format_change_denied_for_third_party(); }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res { __errs.push(__e); }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) { __errs.push(__e); }
                }
            }
        }
        __errs
    }
    pub fn _view(&mut self, cog: Option<_FakeCogForOutputView>, over: HashMap<String, Value>) -> crate::core::general::miq::miq_ui::MiqOutputView {
        let mut kwargs = serde_json::Value::Object(vec![("requester_id".to_string(), serde_json::to_value(&(100)).unwrap()), ("target_author_id".to_string(), serde_json::to_value(&(200)).unwrap()), ("channel_id".to_string(), serde_json::to_value(&(555)).unwrap()), ("target_message_id".to_string(), serde_json::to_value(&(777)).unwrap()), ("current_format".to_string(), serde_json::to_value(&("quote")).unwrap())].into_iter().collect());
        { let __src = serde_json::to_value(&(over)).unwrap(); if let Some(__o) = __src.as_object() { for (__k, __v) in __o { (kwargs).as_object_mut().unwrap().insert(__k.clone(), __v.clone()); } } };
        todo!("UNIMPLEMENTED: keyword arguments are not supported")
    }
    pub fn _select_of(&mut self, view: crate::core::general::miq::miq_ui::MiqOutputView) -> __XlateUiItem {
        view.clone().get_children().iter().cloned().filter(|item| todo!("UNIMPLEMENTED: isinstance target/class is not statically known")).map(|item| item).next().unwrap_or_else(|| __xlate_raise("StopIteration", String::new()))
    }
    pub fn test_can_manage_helper(&mut self) {
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq_ui::miq_output_can_manage(100, 100, 200))), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq_ui::miq_output_can_manage(200, 100, 200))), self.__base.long_message, None);
        __xlate_assert_false(__XlatePyVal::Bool((crate::core::general::miq::miq_ui::miq_output_can_manage(300, 100, 200))), self.__base.long_message, None);
        __xlate_assert_true(__XlatePyVal::Bool((crate::core::general::miq::miq_ui::miq_output_can_manage(100, 100, 100))), self.__base.long_message, None);
        __xlate_assert_false(__XlatePyVal::Bool((crate::core::general::miq::miq_ui::miq_output_can_manage((), 100, 200))), self.__base.long_message, None);
    }
    pub fn test_select_options_cover_all_formats_within_limit(&mut self) {
        let mut view = self._view({ None }, HashMap::new());
        let mut select = self._select_of(view);
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        __xlate_assert_eq(__XlatePyVal::Int(((((select.options).len() as i64))) as i128), __XlatePyVal::Int(((23)) as i128), self.__base.long_message, None);
        __xlate_assert_cmp(__XlatePyVal::Int(((((select.options).len() as i64))) as i128), __XlatePyVal::Int(((25)) as i128), "less_equal", self.__base.long_message, None);
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_delete_by_requester(&mut self) {
        let mut view = self._view({ None }, HashMap::new());
        let mut msg = _FakeViewMessage::new();
        __xlate_block_on(view.handle_delete(_FakeInteraction::new(100, msg)));
        __xlate_assert_eq(__XlatePyVal::Int(((msg.delete_calls)) as i128), __XlatePyVal::Int(((1)) as i128), self.__base.long_message, None);
    }
    pub fn test_delete_by_target_author(&mut self) {
        let mut view = self._view({ None }, HashMap::new());
        let mut msg = _FakeViewMessage::new();
        __xlate_block_on(view.handle_delete(_FakeInteraction::new(200, msg)));
        __xlate_assert_eq(__XlatePyVal::Int(((msg.delete_calls)) as i128), __XlatePyVal::Int(((1)) as i128), self.__base.long_message, None);
    }
    pub fn test_delete_denied_for_third_party(&mut self) {
        let mut view = self._view({ None }, HashMap::new());
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(300, msg);
        __xlate_block_on(view.handle_delete(inter));
        __xlate_assert_eq(__XlatePyVal::Int(((msg.delete_calls)) as i128), __XlatePyVal::Int(((0)) as i128), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_builtin("len", vec![__XlatePyVal::List((inter.response.messages).iter().map(|__pyv_252| __xlate_py_from_json((__pyv_252))).collect())]), __XlatePyVal::Int(((1)) as i128), self.__base.long_message, None);
        __xlate_assert_true(__xlate_py_method(__xlate_py_subscript(__xlate_py_subscript(__XlatePyVal::List((inter.response.messages).iter().map(|__pyv_257| __xlate_py_from_json((__pyv_257))).collect()), __XlatePyVal::Int(((0)) as i128)), __XlatePyVal::Int(((1)) as i128)), "get", vec![__XlatePyVal::Str(("ephemeral").to_string())]), self.__base.long_message, None);
    }
    pub fn test_format_change_edits_message_with_new_file(&mut self) {
        let mut sentinel = __XlateObject::new();
        let mut cog = _FakeCogForOutputView::new(serde_json::to_value(&(_FakeChannel::new(serde_json::to_value(&(_FakeMessage::new(serde_json::to_value(&(200)).unwrap(), "本文です".to_string(), serde_json::Value::Null))).unwrap(), serde_json::Value::Null))).unwrap(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::to_value(&(sentinel)).unwrap(), serde_json::Value::String(("neon").to_string()), { let _ = (()); serde_json::Value::Null }]))).unwrap());
        let mut view = self._view(Some(cog), HashMap::new());
        let mut msg = _FakeViewMessage::new();
        __xlate_block_on(view.handle_format(_FakeInteraction::new(200, msg), "neon".to_string()));
        __xlate_assert_eq(__xlate_py_builtin("len", vec![__XlatePyVal::List((cog.regen_calls).iter().map(|__pyv_260| __xlate_py_from_json((__pyv_260))).collect())]), __XlatePyVal::Int(((1)) as i128), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_subscript(__XlatePyVal::List((cog.regen_calls).iter().map(|__pyv_264| __xlate_py_from_json((__pyv_264))).collect()), __XlatePyVal::Int(((0)) as i128)), __XlatePyVal::Int(((1)) as i128)), __XlatePyVal::Int(((100)) as i128), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_subscript(__xlate_py_subscript(__XlatePyVal::List((cog.regen_calls).iter().map(|__pyv_268| __xlate_py_from_json((__pyv_268))).collect()), __XlatePyVal::Int(((0)) as i128)), __XlatePyVal::Int(((2)) as i128)), __XlatePyVal::Str(("neon").to_string()), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_builtin("len", vec![__XlatePyVal::List((msg.edits).iter().map(|__pyv_275| __XlatePyVal::Dict((__pyv_275).iter().map(|(__pyk_276, __pyv_277)| (__XlatePyVal::Str((__pyk_276).to_string()), __xlate_py_from_json((__pyv_277)))).collect())).collect())]), __XlatePyVal::Int(((1)) as i128), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_from_json(&((__xlate_index(&(msg.edits), 0 as i64)).get("attachments").unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "attachments"))).clone())), __XlatePyVal::List(vec![__XlatePyVal::Repr(format!("{:?}", (sentinel)), "object".to_string())]), self.__base.long_message, None);
        todo!("UNIMPLEMENTED: assertIs: argument type cannot be proven for assertion comparison");
        __xlate_assert_eq(__XlatePyVal::Str((view.current_format).to_string()), __XlatePyVal::Str(("neon").to_string()), self.__base.long_message, None);
        todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
    }
    pub fn test_format_change_failure_keeps_message(&mut self) {
        let mut cog = _FakeCogForOutputView::new(serde_json::to_value(&(_FakeChannel::new(serde_json::to_value(&(_FakeMessage::new(serde_json::to_value(&(200)).unwrap(), "本文です".to_string(), serde_json::Value::Null))).unwrap(), serde_json::Value::Null))).unwrap(), serde_json::to_value(&(serde_json::Value::Array(vec![{ let _ = (()); serde_json::Value::Null }, { let _ = (()); serde_json::Value::Null }, serde_json::Value::String(("作れませんでした理由").to_string())]))).unwrap());
        let mut view = self._view(Some(cog), HashMap::new());
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(100, msg);
        __xlate_block_on(view.handle_format(inter, "neon".to_string()));
        __xlate_assert_eq(__XlatePyVal::List((msg.edits).iter().map(|__pyv_282| __XlatePyVal::Dict((__pyv_282).iter().map(|(__pyk_283, __pyv_284)| (__XlatePyVal::Str((__pyk_283).to_string()), __xlate_py_from_json((__pyv_284)))).collect())).collect()), __XlatePyVal::List(vec![]), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::Str((view.current_format).to_string()), __XlatePyVal::Str(("quote").to_string()), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_builtin("len", vec![__XlatePyVal::List((inter.followup.messages).iter().map(|__pyv_287| __xlate_py_from_json((__pyv_287))).collect())]), __XlatePyVal::Int(((1)) as i128), self.__base.long_message, None);
        __xlate_assert_true(__xlate_py_method(__xlate_py_subscript(__xlate_py_subscript(__XlatePyVal::List((inter.followup.messages).iter().map(|__pyv_292| __xlate_py_from_json((__pyv_292))).collect()), __XlatePyVal::Int(((0)) as i128)), __XlatePyVal::Int(((1)) as i128)), "get", vec![__XlatePyVal::Str(("ephemeral").to_string())]), self.__base.long_message, None);
    }
    pub fn test_format_change_missing_target_keeps_message(&mut self) {
        #[derive(Clone, Debug, serde::Serialize)]
        pub struct _Resp {
        }
        impl _Resp {
            pub fn __xlate_placeholder() -> Self { Self {  } }
            pub const status: i64 = 404;
            pub const reason: &'static str = "Not Found";
        }
        let mut error = g.discord.NotFound();
        let mut cog = _FakeCogForOutputView::new(serde_json::to_value(&(_FakeChannel::new(serde_json::Value::Null, serde_json::to_value(&(error)).unwrap()))).unwrap(), serde_json::Value::Null);
        let mut view = self._view(Some(cog), HashMap::new());
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(100, msg);
        __xlate_block_on(view.handle_format(inter, "neon".to_string()));
        __xlate_assert_eq(__XlatePyVal::List((cog.regen_calls).iter().map(|__pyv_294| __xlate_py_from_json((__pyv_294))).collect()), __XlatePyVal::List(vec![]), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::List((msg.edits).iter().map(|__pyv_298| __XlatePyVal::Dict((__pyv_298).iter().map(|(__pyk_299, __pyv_300)| (__XlatePyVal::Str((__pyk_299).to_string()), __xlate_py_from_json((__pyv_300)))).collect())).collect()), __XlatePyVal::List(vec![]), self.__base.long_message, None);
        __xlate_assert_eq(__xlate_py_builtin("len", vec![__XlatePyVal::List((inter.followup.messages).iter().map(|__pyv_303| __xlate_py_from_json((__pyv_303))).collect())]), __XlatePyVal::Int(((1)) as i128), self.__base.long_message, None);
    }
    pub fn test_format_change_denied_for_third_party(&mut self) {
        let mut cog = _FakeCogForOutputView::new(serde_json::to_value(&(_FakeChannel::new(serde_json::to_value(&(_FakeMessage::new(serde_json::to_value(&(200)).unwrap(), "本文です".to_string(), serde_json::Value::Null))).unwrap(), serde_json::Value::Null))).unwrap(), serde_json::Value::Null);
        let mut view = self._view(Some(cog), HashMap::new());
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(300, msg);
        __xlate_block_on(view.handle_format(inter, "neon".to_string()));
        __xlate_assert_eq(__XlatePyVal::List((cog.regen_calls).iter().map(|__pyv_305| __xlate_py_from_json((__pyv_305))).collect()), __XlatePyVal::List(vec![]), self.__base.long_message, None);
        __xlate_assert_eq(__XlatePyVal::List((msg.edits).iter().map(|__pyv_309| __XlatePyVal::Dict((__pyv_309).iter().map(|(__pyk_310, __pyv_311)| (__XlatePyVal::Str((__pyk_310).to_string()), __xlate_py_from_json((__pyv_311)))).collect())).collect()), __XlatePyVal::List(vec![]), self.__base.long_message, None);
        __xlate_assert_true(__xlate_py_method(__xlate_py_subscript(__xlate_py_subscript(__XlatePyVal::List((inter.response.messages).iter().map(|__pyv_316| __xlate_py_from_json((__pyv_316))).collect()), __XlatePyVal::Int(((0)) as i128)), __XlatePyVal::Int(((1)) as i128)), "get", vec![__XlatePyVal::Str(("ephemeral").to_string())]), self.__base.long_message, None);
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::path::Path::new(&std::path::Path::new(&__xlate_abspath(&std::path::PathBuf::from(file!()))).parent().map(|__s| __s.to_string_lossy().into_owned()).unwrap_or_default()).parent().map(|__s| __s.to_string_lossy().into_owned()).unwrap_or_default();
        if !Vec::<String>::new().contains(&(ROOT)) {
            { let _ = 0; let _ = ROOT; };
        }
        let mut _AGO_PRESENT = (__data__AGO_DIR().is_dir() && ((__xlate_glob(&__data__AGO_DIR(), &"ago_*.png", false).iter().cloned().collect::<Vec<_>>()).len() as i64) == 5);
        let mut _needs_ago_assets = todo!("UNIMPLEMENTED: unittest.skipUnless() is unsupported");
        {
let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
let mut __ut_result = __XlateTestResult::new(&__ut_opts);
for __ut_name in __ut_opts.names.clone() { if !__xlate_test_name_known(&__ut_opts, &__ut_name, "tests.test_miq_formats", &[("MiqRendererTest", &["test_line_renderer_dataclass_entry", "test_line_renderer_four_entries", "test_line_renderer_long_conversation_fits", "test_line_renderer_single", "test_line_renderer_two_authors_has_green_bubble", "test_manga_renderer", "test_manga_renderer_without_avatar", "test_music_renderer", "test_music_renderer_is_deterministic"]), ("MiqFormatPrefsTest", &["test_default_format_is_random", "test_each_format_roundtrips", "test_format_roundtrip", "test_formats_constant", "test_invalid_format_falls_back_to_default", "test_render_options_include_format"]), ("MiqResolveFormatTest", &["test_concrete_formats_pass_through", "test_invalid_falls_back_to_quote", "test_random_from_prefs_dict", "test_random_never_picks_line_or_random", "test_random_pool_composition"]), ("MiqNewRendererTest", &["test_news_renderer", "test_news_renderer_without_avatar", "test_rpg_renderer", "test_rpg_renderer_without_avatar", "test_xpost_renderer", "test_xpost_renderer_is_deterministic"]), ("MiqExtraRendererTest", &["test_blueprint_renderer", "test_blueprint_renderer_without_avatar", "test_card_renderer", "test_card_renderer_without_avatar", "test_dark_renderer", "test_dark_renderer_without_avatar", "test_date_str_converts_to_jst", "test_neon_renderer", "test_note_renderer", "test_note_renderer_without_avatar", "test_pastel_renderer", "test_pixel_renderer", "test_pixel_renderer_is_deterministic", "test_pop_renderer", "test_renderer_table_covers_all_single_formats", "test_ticket_renderer", "test_ticket_renderer_is_deterministic"]), ("MiqMoreFormatsTest", &["test_fit_vertical_fits_width", "test_glass_renderer", "test_glass_renderer_long_text", "test_glass_renderer_without_avatar", "test_luxury_renderer", "test_luxury_renderer_long_text", "test_luxury_renderer_without_avatar", "test_novel_renderer", "test_novel_renderer_without_avatar", "test_pair_renderer_empty_text_omits_bubble", "test_pair_renderer_single_entry", "test_pair_renderer_two_entries", "test_pair_renderer_uses_latest_two_of_chain", "test_pair_renderer_without_avatar", "test_tate_renderer", "test_tate_renderer_without_avatar", "test_versus_renderer_empty_text_omits_bubble", "test_versus_renderer_single_entry", "test_versus_renderer_two_entries", "test_versus_renderer_uses_latest_two_of_chain", "test_versus_renderer_without_avatar", "test_vertical_columns_newline_breaks_column", "test_vertical_columns_split_into_columns"]), ("MiqHiddenVariationTest", &["test_card_rarities_are_weighted_descending", "test_ticket_palettes_are_weighted_with_standard_first"]), ("MiqAgoOverlayTest", &["test_assets_are_five_transparent_pngs", "test_force_overlay_changes_image", "test_hit_ratio_roughly_matches_rate", "test_no_hit_returns_input_unchanged", "test_rare_rate_is_two_percent"]), ("MiqLineMediaTest", &["test_custom_emoji_segment_renders_inline", "test_has_media_detection", "test_image_only_entry_renders", "test_mixed_conversation_with_media", "test_split_segments_with_and_without_image", "test_sticker_entry_renders_without_bubble", "test_sticker_renderable", "test_unicode_emoji_probe", "test_unicode_emoji_text_renders"]), ("MiqLineChainTest", &["test_chain_cycle_does_not_loop", "test_chain_full_when_short", "test_chain_is_capped_at_four_and_chronological", "test_chain_single_message_without_reference", "test_chain_unresolved_reference_stops_quietly"]), ("MiqFontPathRegressionTest", &["test_ago_dir_resolves_under_repo_assets", "test_asset_fonts_dir_is_bundled_dir", "test_emoji_font_path_prefers_bundled", "test_miq_file_default_is_repo_data_dir", "test_read_file_falls_back_to_stray", "test_repo_font_points_at_existing_file", "test_special_font_path_finds_bundled_dela"]), ("MiqBundledOnlyRenderTest", &["test_available_fonts_are_bundled_and_cover_japanese", "test_pop_renders_body_and_name", "test_quote_renders_japanese", "test_unit_chain_covers_japanese_text"]), ("MiqRegenerateDispatchTest", &["test_chain_refusal_blocks_regeneration", "test_line_dispatches_to_chain_builder", "test_own_message_allowed_even_when_refusing", "test_pair_dispatches_to_chain_builder", "test_random_resolves_into_pool_each_time", "test_refusing_author_blocks_regeneration", "test_regenerate_rereads_requester_prefs", "test_single_format_dispatches_to_build_file", "test_textless_target_rejected_for_single_format", "test_versus_dispatches_to_chain_builder"]), ("MiqOutputViewTest", &["test_can_manage_helper", "test_delete_by_requester", "test_delete_by_target_author", "test_delete_denied_for_third_party", "test_format_change_denied_for_third_party", "test_format_change_edits_message_with_new_file", "test_format_change_failure_keeps_message", "test_format_change_missing_target_keeps_message", "test_select_options_cover_all_formats_within_limit"])]) { __ut_result.failed_test(&__ut_name, "tests.test_miq_formats"); } }
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_assets_are_five_transparent_pngs") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_force_overlay_changes_image") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_hit_ratio_roughly_matches_rate") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_no_hit_returns_input_unchanged") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_rare_rate_is_two_percent")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_assets_are_five_transparent_pngs") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_assets_are_five_transparent_pngs (tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_assets_are_five_transparent_pngs (tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs)", "tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqAgoOverlayTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_assets_are_five_transparent_pngs(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_assets_are_five_transparent_pngs (tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs)", "tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_force_overlay_changes_image") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_force_overlay_changes_image (tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_force_overlay_changes_image (tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image)", "tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqAgoOverlayTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_force_overlay_changes_image(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_force_overlay_changes_image (tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image)", "tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_hit_ratio_roughly_matches_rate") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_hit_ratio_roughly_matches_rate (tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_hit_ratio_roughly_matches_rate (tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate)", "tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqAgoOverlayTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_hit_ratio_roughly_matches_rate(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_hit_ratio_roughly_matches_rate (tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate)", "tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_no_hit_returns_input_unchanged") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_no_hit_returns_input_unchanged (tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_no_hit_returns_input_unchanged (tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged)", "tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqAgoOverlayTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_no_hit_returns_input_unchanged(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_no_hit_returns_input_unchanged (tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged)", "tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqAgoOverlayTest", "test_rare_rate_is_two_percent") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_rare_rate_is_two_percent (tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_rare_rate_is_two_percent (tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent)", "tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqAgoOverlayTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_rare_rate_is_two_percent(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_rare_rate_is_two_percent (tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent)", "tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqBundledOnlyRenderTest", "test_available_fonts_are_bundled_and_cover_japanese") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqBundledOnlyRenderTest", "test_pop_renders_body_and_name") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqBundledOnlyRenderTest", "test_quote_renders_japanese") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqBundledOnlyRenderTest", "test_unit_chain_covers_japanese_text")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqBundledOnlyRenderTest", "test_available_fonts_are_bundled_and_cover_japanese") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_available_fonts_are_bundled_and_cover_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_available_fonts_are_bundled_and_cover_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqBundledOnlyRenderTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_available_fonts_are_bundled_and_cover_japanese(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_available_fonts_are_bundled_and_cover_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqBundledOnlyRenderTest", "test_pop_renders_body_and_name") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pop_renders_body_and_name (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pop_renders_body_and_name (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqBundledOnlyRenderTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pop_renders_body_and_name(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pop_renders_body_and_name (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqBundledOnlyRenderTest", "test_quote_renders_japanese") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_quote_renders_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_quote_renders_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqBundledOnlyRenderTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_quote_renders_japanese(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_quote_renders_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqBundledOnlyRenderTest", "test_unit_chain_covers_japanese_text") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_unit_chain_covers_japanese_text (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_unit_chain_covers_japanese_text (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqBundledOnlyRenderTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_unit_chain_covers_japanese_text(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_unit_chain_covers_japanese_text (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_blueprint_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_blueprint_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_card_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_card_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_dark_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_dark_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_date_str_converts_to_jst") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_neon_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_note_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_note_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_pastel_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_pixel_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_pixel_renderer_is_deterministic") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_pop_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_renderer_table_covers_all_single_formats") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_ticket_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_ticket_renderer_is_deterministic")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_blueprint_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_blueprint_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_blueprint_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_blueprint_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_blueprint_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_blueprint_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_blueprint_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_blueprint_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_blueprint_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_blueprint_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_card_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_card_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_card_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_card_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_card_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_card_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_card_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_card_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_card_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_card_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_dark_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_dark_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_dark_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_dark_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_dark_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_dark_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_dark_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_dark_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_dark_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_dark_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_date_str_converts_to_jst") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_date_str_converts_to_jst (tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_date_str_converts_to_jst (tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst)", "tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_date_str_converts_to_jst(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_date_str_converts_to_jst (tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst)", "tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_neon_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_neon_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_neon_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_neon_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_neon_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_note_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_note_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_note_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_note_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_note_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_note_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_note_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_note_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_note_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_note_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_pastel_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pastel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pastel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pastel_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pastel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_pixel_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pixel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pixel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pixel_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pixel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_pixel_renderer_is_deterministic") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pixel_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pixel_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pixel_renderer_is_deterministic(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pixel_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_pop_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pop_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pop_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pop_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pop_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_renderer_table_covers_all_single_formats") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_renderer_table_covers_all_single_formats (tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_renderer_table_covers_all_single_formats (tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats)", "tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_renderer_table_covers_all_single_formats(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_renderer_table_covers_all_single_formats (tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats)", "tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_ticket_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_ticket_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_ticket_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_ticket_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_ticket_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqExtraRendererTest", "test_ticket_renderer_is_deterministic") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_ticket_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_ticket_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqExtraRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_ticket_renderer_is_deterministic(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_ticket_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_ago_dir_resolves_under_repo_assets") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_asset_fonts_dir_is_bundled_dir") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_emoji_font_path_prefers_bundled") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_miq_file_default_is_repo_data_dir") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_read_file_falls_back_to_stray") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_repo_font_points_at_existing_file") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_special_font_path_finds_bundled_dela")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_ago_dir_resolves_under_repo_assets") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_ago_dir_resolves_under_repo_assets (tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_ago_dir_resolves_under_repo_assets (tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFontPathRegressionTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_ago_dir_resolves_under_repo_assets(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_ago_dir_resolves_under_repo_assets (tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_asset_fonts_dir_is_bundled_dir") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_asset_fonts_dir_is_bundled_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_asset_fonts_dir_is_bundled_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFontPathRegressionTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_asset_fonts_dir_is_bundled_dir(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_asset_fonts_dir_is_bundled_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_emoji_font_path_prefers_bundled") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_emoji_font_path_prefers_bundled (tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_emoji_font_path_prefers_bundled (tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFontPathRegressionTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_emoji_font_path_prefers_bundled(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_emoji_font_path_prefers_bundled (tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_miq_file_default_is_repo_data_dir") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_miq_file_default_is_repo_data_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_miq_file_default_is_repo_data_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFontPathRegressionTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_miq_file_default_is_repo_data_dir(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_miq_file_default_is_repo_data_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_read_file_falls_back_to_stray") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_read_file_falls_back_to_stray (tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_read_file_falls_back_to_stray (tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFontPathRegressionTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_read_file_falls_back_to_stray(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_read_file_falls_back_to_stray (tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_repo_font_points_at_existing_file") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_repo_font_points_at_existing_file (tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_repo_font_points_at_existing_file (tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFontPathRegressionTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_repo_font_points_at_existing_file(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_repo_font_points_at_existing_file (tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFontPathRegressionTest", "test_special_font_path_finds_bundled_dela") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_special_font_path_finds_bundled_dela (tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_special_font_path_finds_bundled_dela (tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFontPathRegressionTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_special_font_path_finds_bundled_dela(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_special_font_path_finds_bundled_dela (tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_default_format_is_random") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_each_format_roundtrips") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_format_roundtrip") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_formats_constant") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_invalid_format_falls_back_to_default") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_render_options_include_format")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_default_format_is_random") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_default_format_is_random (tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_default_format_is_random (tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random)", "tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFormatPrefsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_default_format_is_random(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_default_format_is_random (tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random)", "tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_each_format_roundtrips") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_each_format_roundtrips (tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_each_format_roundtrips (tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips)", "tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFormatPrefsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_each_format_roundtrips(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_each_format_roundtrips (tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips)", "tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_format_roundtrip") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_format_roundtrip (tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_format_roundtrip (tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip)", "tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFormatPrefsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_format_roundtrip(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_format_roundtrip (tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip)", "tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_formats_constant") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_formats_constant (tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_formats_constant (tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant)", "tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFormatPrefsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_formats_constant(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_formats_constant (tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant)", "tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_invalid_format_falls_back_to_default") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_invalid_format_falls_back_to_default (tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_invalid_format_falls_back_to_default (tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default)", "tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFormatPrefsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_invalid_format_falls_back_to_default(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_invalid_format_falls_back_to_default (tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default)", "tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqFormatPrefsTest", "test_render_options_include_format") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_render_options_include_format (tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_render_options_include_format (tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format)", "tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqFormatPrefsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_render_options_include_format(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_render_options_include_format (tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format)", "tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqHiddenVariationTest", "test_card_rarities_are_weighted_descending") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqHiddenVariationTest", "test_ticket_palettes_are_weighted_with_standard_first")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqHiddenVariationTest", "test_card_rarities_are_weighted_descending") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_card_rarities_are_weighted_descending (tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_card_rarities_are_weighted_descending (tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending)", "tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqHiddenVariationTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_card_rarities_are_weighted_descending(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_card_rarities_are_weighted_descending (tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending)", "tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqHiddenVariationTest", "test_ticket_palettes_are_weighted_with_standard_first") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_ticket_palettes_are_weighted_with_standard_first (tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_ticket_palettes_are_weighted_with_standard_first (tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first)", "tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqHiddenVariationTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_ticket_palettes_are_weighted_with_standard_first(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_ticket_palettes_are_weighted_with_standard_first (tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first)", "tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_cycle_does_not_loop") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_full_when_short") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_is_capped_at_four_and_chronological") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_single_message_without_reference") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_unresolved_reference_stops_quietly")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_cycle_does_not_loop") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_chain_cycle_does_not_loop (tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_chain_cycle_does_not_loop (tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop)", "tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineChainTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_chain_cycle_does_not_loop(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_chain_cycle_does_not_loop (tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop)", "tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_full_when_short") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_chain_full_when_short (tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_chain_full_when_short (tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short)", "tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineChainTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_chain_full_when_short(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_chain_full_when_short (tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short)", "tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_is_capped_at_four_and_chronological") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_chain_is_capped_at_four_and_chronological (tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_chain_is_capped_at_four_and_chronological (tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological)", "tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineChainTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_chain_is_capped_at_four_and_chronological(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_chain_is_capped_at_four_and_chronological (tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological)", "tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_single_message_without_reference") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_chain_single_message_without_reference (tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_chain_single_message_without_reference (tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference)", "tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineChainTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_chain_single_message_without_reference(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_chain_single_message_without_reference (tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference)", "tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineChainTest", "test_chain_unresolved_reference_stops_quietly") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_chain_unresolved_reference_stops_quietly (tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_chain_unresolved_reference_stops_quietly (tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly)", "tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineChainTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_chain_unresolved_reference_stops_quietly(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_chain_unresolved_reference_stops_quietly (tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly)", "tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_custom_emoji_segment_renders_inline") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_has_media_detection") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_image_only_entry_renders") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_mixed_conversation_with_media") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_split_segments_with_and_without_image") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_sticker_entry_renders_without_bubble") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_sticker_renderable") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_unicode_emoji_probe") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_unicode_emoji_text_renders")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_custom_emoji_segment_renders_inline") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_custom_emoji_segment_renders_inline (tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_custom_emoji_segment_renders_inline (tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline)", "tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineMediaTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_custom_emoji_segment_renders_inline(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_custom_emoji_segment_renders_inline (tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline)", "tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_has_media_detection") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_has_media_detection (tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_has_media_detection (tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection)", "tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineMediaTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_has_media_detection(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_has_media_detection (tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection)", "tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_image_only_entry_renders") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_image_only_entry_renders (tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_image_only_entry_renders (tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineMediaTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_image_only_entry_renders(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_image_only_entry_renders (tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_mixed_conversation_with_media") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_mixed_conversation_with_media (tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_mixed_conversation_with_media (tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media)", "tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineMediaTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_mixed_conversation_with_media(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_mixed_conversation_with_media (tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media)", "tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_split_segments_with_and_without_image") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_split_segments_with_and_without_image (tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_split_segments_with_and_without_image (tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image)", "tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineMediaTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_split_segments_with_and_without_image(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_split_segments_with_and_without_image (tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image)", "tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_sticker_entry_renders_without_bubble") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_sticker_entry_renders_without_bubble (tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_sticker_entry_renders_without_bubble (tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineMediaTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_sticker_entry_renders_without_bubble(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_sticker_entry_renders_without_bubble (tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_sticker_renderable") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_sticker_renderable (tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_sticker_renderable (tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineMediaTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_sticker_renderable(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_sticker_renderable (tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_unicode_emoji_probe") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_unicode_emoji_probe (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_unicode_emoji_probe (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineMediaTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_unicode_emoji_probe(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_unicode_emoji_probe (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqLineMediaTest", "test_unicode_emoji_text_renders") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_unicode_emoji_text_renders (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_unicode_emoji_text_renders (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqLineMediaTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_unicode_emoji_text_renders(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_unicode_emoji_text_renders (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_fit_vertical_fits_width") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_glass_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_glass_renderer_long_text") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_glass_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_luxury_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_luxury_renderer_long_text") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_luxury_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_novel_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_novel_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_empty_text_omits_bubble") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_single_entry") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_two_entries") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_uses_latest_two_of_chain") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_tate_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_tate_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_empty_text_omits_bubble") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_single_entry") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_two_entries") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_uses_latest_two_of_chain") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_vertical_columns_newline_breaks_column") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_vertical_columns_split_into_columns")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_fit_vertical_fits_width") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_fit_vertical_fits_width (tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_fit_vertical_fits_width (tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width)", "tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_fit_vertical_fits_width(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_fit_vertical_fits_width (tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width)", "tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_glass_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_glass_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_glass_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_glass_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_glass_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_glass_renderer_long_text") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_glass_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_glass_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_glass_renderer_long_text(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_glass_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_glass_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_glass_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_glass_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_glass_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_glass_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_luxury_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_luxury_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_luxury_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_luxury_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_luxury_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_luxury_renderer_long_text") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_luxury_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_luxury_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_luxury_renderer_long_text(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_luxury_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_luxury_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_luxury_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_luxury_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_luxury_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_luxury_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_novel_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_novel_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_novel_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_novel_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_novel_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_novel_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_novel_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_novel_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_novel_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_novel_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_empty_text_omits_bubble") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pair_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pair_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pair_renderer_empty_text_omits_bubble(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pair_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_single_entry") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pair_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pair_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pair_renderer_single_entry(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pair_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_two_entries") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pair_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pair_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pair_renderer_two_entries(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pair_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_uses_latest_two_of_chain") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pair_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pair_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pair_renderer_uses_latest_two_of_chain(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pair_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_pair_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pair_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pair_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pair_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pair_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_tate_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_tate_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_tate_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_tate_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_tate_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_tate_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_tate_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_tate_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_tate_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_tate_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_empty_text_omits_bubble") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_versus_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_versus_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_versus_renderer_empty_text_omits_bubble(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_versus_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_single_entry") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_versus_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_versus_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_versus_renderer_single_entry(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_versus_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_two_entries") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_versus_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_versus_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_versus_renderer_two_entries(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_versus_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_uses_latest_two_of_chain") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_versus_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_versus_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_versus_renderer_uses_latest_two_of_chain(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_versus_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_versus_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_versus_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_versus_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_versus_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_versus_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_vertical_columns_newline_breaks_column") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_vertical_columns_newline_breaks_column (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_vertical_columns_newline_breaks_column (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_vertical_columns_newline_breaks_column(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_vertical_columns_newline_breaks_column (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqMoreFormatsTest", "test_vertical_columns_split_into_columns") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_vertical_columns_split_into_columns (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_vertical_columns_split_into_columns (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqMoreFormatsTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_vertical_columns_split_into_columns(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_vertical_columns_split_into_columns (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_news_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_news_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_rpg_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_rpg_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_xpost_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_xpost_renderer_is_deterministic")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_news_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_news_renderer (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_news_renderer (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqNewRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_news_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_news_renderer (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_news_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_news_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_news_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqNewRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_news_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_news_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_rpg_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_rpg_renderer (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_rpg_renderer (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqNewRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_rpg_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_rpg_renderer (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_rpg_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_rpg_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_rpg_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqNewRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_rpg_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_rpg_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_xpost_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_xpost_renderer (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_xpost_renderer (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqNewRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_xpost_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_xpost_renderer (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqNewRendererTest", "test_xpost_renderer_is_deterministic") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_xpost_renderer_is_deterministic (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_xpost_renderer_is_deterministic (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqNewRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_xpost_renderer_is_deterministic(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_xpost_renderer_is_deterministic (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_can_manage_helper") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_delete_by_requester") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_delete_by_target_author") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_delete_denied_for_third_party") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_format_change_denied_for_third_party") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_format_change_edits_message_with_new_file") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_format_change_failure_keeps_message") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_format_change_missing_target_keeps_message") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_select_options_cover_all_formats_within_limit")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_can_manage_helper") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_can_manage_helper (tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_can_manage_helper (tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper)", "tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqOutputViewTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_can_manage_helper(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_can_manage_helper (tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper)", "tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_delete_by_requester") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_delete_by_requester (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_delete_by_requester (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqOutputViewTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_delete_by_requester(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_delete_by_requester (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_delete_by_target_author") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_delete_by_target_author (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_delete_by_target_author (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqOutputViewTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_delete_by_target_author(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_delete_by_target_author (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_delete_denied_for_third_party") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_delete_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_delete_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqOutputViewTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_delete_denied_for_third_party(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_delete_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_format_change_denied_for_third_party") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_format_change_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_format_change_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqOutputViewTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_format_change_denied_for_third_party(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_format_change_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_format_change_edits_message_with_new_file") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_format_change_edits_message_with_new_file (tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_format_change_edits_message_with_new_file (tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqOutputViewTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_format_change_edits_message_with_new_file(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_format_change_edits_message_with_new_file (tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_format_change_failure_keeps_message") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_format_change_failure_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_format_change_failure_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqOutputViewTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_format_change_failure_keeps_message(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_format_change_failure_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_format_change_missing_target_keeps_message") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_format_change_missing_target_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_format_change_missing_target_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqOutputViewTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_format_change_missing_target_keeps_message(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_format_change_missing_target_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqOutputViewTest", "test_select_options_cover_all_formats_within_limit") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_select_options_cover_all_formats_within_limit (tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_select_options_cover_all_formats_within_limit (tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit)", "tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqOutputViewTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_select_options_cover_all_formats_within_limit(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_select_options_cover_all_formats_within_limit (tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit)", "tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_chain_refusal_blocks_regeneration") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_line_dispatches_to_chain_builder") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_own_message_allowed_even_when_refusing") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_pair_dispatches_to_chain_builder") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_random_resolves_into_pool_each_time") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_refusing_author_blocks_regeneration") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_regenerate_rereads_requester_prefs") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_single_format_dispatches_to_build_file") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_textless_target_rejected_for_single_format") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_versus_dispatches_to_chain_builder")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_chain_refusal_blocks_regeneration") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_chain_refusal_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_chain_refusal_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_chain_refusal_blocks_regeneration(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_chain_refusal_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_line_dispatches_to_chain_builder") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_line_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_line_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_line_dispatches_to_chain_builder(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_line_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_own_message_allowed_even_when_refusing") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_own_message_allowed_even_when_refusing (tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_own_message_allowed_even_when_refusing (tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_own_message_allowed_even_when_refusing(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_own_message_allowed_even_when_refusing (tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_pair_dispatches_to_chain_builder") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_pair_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_pair_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_pair_dispatches_to_chain_builder(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_pair_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_random_resolves_into_pool_each_time") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_random_resolves_into_pool_each_time (tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_random_resolves_into_pool_each_time (tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_random_resolves_into_pool_each_time(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_random_resolves_into_pool_each_time (tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_refusing_author_blocks_regeneration") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_refusing_author_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_refusing_author_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_refusing_author_blocks_regeneration(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_refusing_author_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_regenerate_rereads_requester_prefs") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_regenerate_rereads_requester_prefs (tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_regenerate_rereads_requester_prefs (tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_regenerate_rereads_requester_prefs(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_regenerate_rereads_requester_prefs (tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_single_format_dispatches_to_build_file") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_single_format_dispatches_to_build_file (tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_single_format_dispatches_to_build_file (tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_single_format_dispatches_to_build_file(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_single_format_dispatches_to_build_file (tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_textless_target_rejected_for_single_format") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_textless_target_rejected_for_single_format (tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_textless_target_rejected_for_single_format (tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_textless_target_rejected_for_single_format(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_textless_target_rejected_for_single_format (tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRegenerateDispatchTest", "test_versus_dispatches_to_chain_builder") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_versus_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_versus_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRegenerateDispatchTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_versus_dispatches_to_chain_builder(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
let __ut_res = __xlate_catch(|| { __ut_case.tearDown(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_versus_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_dataclass_entry") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_four_entries") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_long_conversation_fits") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_single") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_two_authors_has_green_bubble") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_manga_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_manga_renderer_without_avatar") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_music_renderer") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_music_renderer_is_deterministic")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_dataclass_entry") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_line_renderer_dataclass_entry (tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_line_renderer_dataclass_entry (tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_line_renderer_dataclass_entry(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_line_renderer_dataclass_entry (tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_four_entries") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_line_renderer_four_entries (tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_line_renderer_four_entries (tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_line_renderer_four_entries(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_line_renderer_four_entries (tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_long_conversation_fits") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_line_renderer_long_conversation_fits (tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_line_renderer_long_conversation_fits (tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_line_renderer_long_conversation_fits(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_line_renderer_long_conversation_fits (tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_single") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_line_renderer_single (tests.test_miq_formats.MiqRendererTest.test_line_renderer_single)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_line_renderer_single (tests.test_miq_formats.MiqRendererTest.test_line_renderer_single)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_single", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_single".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_line_renderer_single(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_line_renderer_single (tests.test_miq_formats.MiqRendererTest.test_line_renderer_single)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_single", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_line_renderer_two_authors_has_green_bubble") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_line_renderer_two_authors_has_green_bubble (tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_line_renderer_two_authors_has_green_bubble (tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_line_renderer_two_authors_has_green_bubble(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_line_renderer_two_authors_has_green_bubble (tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_manga_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_manga_renderer (tests.test_miq_formats.MiqRendererTest.test_manga_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_manga_renderer (tests.test_miq_formats.MiqRendererTest.test_manga_renderer)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_manga_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_manga_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_manga_renderer (tests.test_miq_formats.MiqRendererTest.test_manga_renderer)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_manga_renderer_without_avatar") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_manga_renderer_without_avatar (tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_manga_renderer_without_avatar (tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_manga_renderer_without_avatar(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_manga_renderer_without_avatar (tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_music_renderer") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_music_renderer (tests.test_miq_formats.MiqRendererTest.test_music_renderer)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_music_renderer (tests.test_miq_formats.MiqRendererTest.test_music_renderer)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_music_renderer".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_music_renderer(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_music_renderer (tests.test_miq_formats.MiqRendererTest.test_music_renderer)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqRendererTest", "test_music_renderer_is_deterministic") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_music_renderer_is_deterministic (tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_music_renderer_is_deterministic (tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqRendererTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
let __ut_res = __xlate_catch(|| { __ut_case.setUp(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_music_renderer_is_deterministic(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_music_renderer_is_deterministic (tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
if (__xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_concrete_formats_pass_through") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_invalid_falls_back_to_quote") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_random_from_prefs_dict") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_random_never_picks_line_or_random") || __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_random_pool_composition")) && !__ut_result.should_stop() {
let __ut_class_skip: Option<String> = None;
let mut __ut_class_ok = true;
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_concrete_formats_pass_through") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_concrete_formats_pass_through (tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_concrete_formats_pass_through (tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through)", "tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqResolveFormatTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_concrete_formats_pass_through(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_concrete_formats_pass_through (tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through)", "tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_invalid_falls_back_to_quote") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_invalid_falls_back_to_quote (tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_invalid_falls_back_to_quote (tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote)", "tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqResolveFormatTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_invalid_falls_back_to_quote(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_invalid_falls_back_to_quote (tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote)", "tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_random_from_prefs_dict") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_random_from_prefs_dict (tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_random_from_prefs_dict (tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqResolveFormatTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_random_from_prefs_dict(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_random_from_prefs_dict (tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_random_never_picks_line_or_random") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_random_never_picks_line_or_random (tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_random_never_picks_line_or_random (tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqResolveFormatTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_random_never_picks_line_or_random(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_random_never_picks_line_or_random (tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
if __ut_class_ok && !__ut_result.should_stop() && __xlate_test_selected(&__ut_opts, "tests.test_miq_formats", "MiqResolveFormatTest", "test_random_pool_composition") {
let __ut_skip: Option<String> = __ut_class_skip.clone();
__ut_result.start_test("test_random_pool_composition (tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition)");
if let Some(__ut_reason) = __ut_skip {
__ut_result.finish_test("test_random_pool_composition (tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition", "skip", "", &__ut_reason, &[], &[]);
} else {
let mut __ut_case = MiqResolveFormatTest::new();
__ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition".to_string();
let mut __ut_outcome: &str = "ok";
let mut __ut_body = String::new();
let mut __ut_skip_reason = String::new();
let mut __ut_setup_ok = true;
let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
if __ut_outcome != "ok" { __ut_setup_ok = false; }
if __ut_setup_ok {
if __ut_outcome != "ok" { __ut_setup_ok = false; }
}
if __ut_setup_ok {
let __ut_res = __xlate_catch(|| { __ut_case.test_random_pool_composition(); });
if let Err((__kind, __msg)) = __ut_res {
if __xlate_is_skip(&__kind) { __ut_outcome = "skip"; __ut_skip_reason = __msg; } else if __kind == "AssertionError" { __ut_outcome = "fail"; __ut_body = __xlate_exc_body(&__kind, &__msg); } else { __ut_outcome = "error"; __ut_body = __xlate_exc_body(&__kind, &__msg); }
}
}
if __ut_setup_ok {
let __ut_saved_outcome = __ut_outcome;
let __ut_saved_body = __ut_body.clone();
let __ut_saved_skip = __ut_skip_reason.clone();
__ut_outcome = "ok"; __ut_body = String::new();
if __ut_outcome == "ok" {
}
if __ut_outcome == "error" { __ut_extra.push(("error".to_string(), __ut_body.clone(), String::new())); } else if __ut_outcome == "skip" { __ut_extra.push(("skip".to_string(), String::new(), __ut_skip_reason.clone())); } __ut_outcome = __ut_saved_outcome; __ut_body = __ut_saved_body; __ut_skip_reason = __ut_saved_skip;
}
let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
for (__kind, __msg) in __ut_cleanup_errs { __ut_extra.push(("error".to_string(), __xlate_exc_body(&__kind, &__msg), String::new())); }
let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
__ut_result.finish_test("test_random_pool_composition (tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
}
}
}
let __ut_success = __ut_result.summary();
if true { std::process::exit(if __ut_result.tests_run == 0 && __ut_result.skipped == 0 && __ut_result.failures.is_empty() && __ut_result.errors.is_empty() { 5 } else if __ut_success { 0 } else { 1 }); }
__XlateTestProgram { result: __XlateTestSummary { success: __ut_success, tests_run: __ut_result.tests_run, failures: __ut_result.failures.len() as i64, errors: __ut_result.errors.len() as i64, skipped: __ut_result.skipped } }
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
