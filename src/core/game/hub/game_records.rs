//! ソロゲーム（フラッシュ暗算・数字当て）の個人記録。
//!
//! これまで両ゲームとも結果がその場で消え、繰り返し遊ぶ動機が無かった。
//! ここでは「自分の記録」だけを持つ軽量ストアを用意する（ランキングは持たない）。
//!
//! - フラッシュ暗算: 設定（個数・桁数・間隔）ごとに プレイ数 / 正解数 / 連続正解ベスト
//! - 数字当て: プレイ数 / 勝利数 / 総賭け額 / 総収支（残高への実際の増減の合計）
//!
//! 保存は core/support/usage_stats/usage_stats.py と同じ流儀の専用 JSON（既定 ``data/game_records.json``、
//! 環境変数 ``GAME_RECORDS_PATH`` で変更可）。毎回は書かず、一定件数ごと／一定時間
//! ごとにまとめて書き出す。記録の失敗でゲーム本体を壊さないよう、呼び出し側では
//! ``*_safely`` 系を使う。

use std::collections::HashMap;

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
fn __xlate_parse_float(s: &str) -> f64 {
    match s.trim().parse::<f64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise(
            "ValueError",
            format!("could not convert string to float: '{}'", s),
        ),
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
struct __XlateLogger {
    name: String,
}
fn __xlate_logger_levels() -> &'static std::sync::Mutex<std::collections::HashMap<String, i64>> {
    static LEVELS: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, i64>>> =
        std::sync::OnceLock::new();
    LEVELS.get_or_init(|| std::sync::Mutex::new(std::collections::HashMap::new()))
}
#[allow(dead_code)]
struct __XlateLogCapture {
    target: Option<String>,
    level: i64,
    records: Vec<(i64, String, String)>,
}
fn __xlate_log_captures() -> &'static std::sync::Mutex<Vec<__XlateLogCapture>> {
    static CAPTURES: std::sync::OnceLock<std::sync::Mutex<Vec<__XlateLogCapture>>> =
        std::sync::OnceLock::new();
    CAPTURES.get_or_init(|| std::sync::Mutex::new(Vec::new()))
}
fn __xlate_log_capture_begin(__target: Option<String>, __level: i64) {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .push(__XlateLogCapture {
            target: __target,
            level: __level,
            records: Vec::new(),
        });
}
fn __xlate_log_capture_end() -> Vec<(i64, String, String)> {
    __xlate_log_captures()
        .lock()
        .unwrap()
        .pop()
        .map(|__c| __c.records)
        .unwrap_or_default()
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
    fn new(name: impl AsRef<str>) -> Self {
        Self {
            name: name.as_ref().to_string(),
        }
    }
    fn set_level(&self, level: i64) {
        __xlate_logger_levels()
            .lock()
            .unwrap()
            .insert(self.name.clone(), level);
    }
    fn eff_level(&self) -> i64 {
        *__xlate_logger_levels()
            .lock()
            .unwrap()
            .get(&self.name)
            .unwrap_or(&30)
    }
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
                        __cap
                            .records
                            .push((lvl, self.name.clone(), msg.as_ref().to_string()));
                    }
                }
            }
        }
        if !__captured && lvl >= self.eff_level() {
            eprintln!("{}", msg.as_ref());
        }
    }
    fn debug(&self, msg: impl AsRef<str>) {
        self.emit(10, msg);
    }
    fn info(&self, msg: impl AsRef<str>) {
        self.emit(20, msg);
    }
    fn warning(&self, msg: impl AsRef<str>) {
        self.emit(30, msg);
    }
    fn error(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
    fn critical(&self, msg: impl AsRef<str>) {
        self.emit(50, msg);
    }
    fn exception(&self, msg: impl AsRef<str>) {
        self.emit(40, msg);
    }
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
fn __xlate_val_to_i64(__v: &serde_json::Value) -> i64 {
    match __v {
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __i
            } else if let Some(__f) = __n.as_f64() {
                __f as i64
            } else {
                __xlate_raise(
                    "ValueError",
                    "cannot convert JSON number to int".to_string(),
                )
            }
        }
        serde_json::Value::Bool(__b) => {
            if *__b {
                1
            } else {
                0
            }
        }
        serde_json::Value::String(__s) => __xlate_parse_int(__s),
        _ => __xlate_raise(
            "TypeError",
            "int() argument must be a string, a bytes-like object or a real number".to_string(),
        ),
    }
}
fn __xlate_val_to_f64(__v: &serde_json::Value) -> f64 {
    match __v {
        serde_json::Value::Number(__n) => __n.as_f64().unwrap_or_else(|| {
            __xlate_raise(
                "ValueError",
                "cannot convert JSON number to float".to_string(),
            )
        }),
        serde_json::Value::Bool(__b) => {
            if *__b {
                1.0
            } else {
                0.0
            }
        }
        serde_json::Value::String(__s) => __xlate_parse_float(__s),
        _ => __xlate_raise(
            "TypeError",
            "float() argument must be a string or a real number".to_string(),
        ),
    }
}

// from __future__ import annotations (compile-time only)

// import copy (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import threading (mapped)

// import time (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.hub.game_records"))
}

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"GAME_RECORDS_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            _DEFAULT_PATH
        }
    })
}

pub fn flash_setting_key(count: i64, digits: i64, interval: f64) -> String {
    format!(
        "{}:{}:{}",
        ((count) as i64),
        ((digits) as i64),
        __xlate_pyformat_f64(((interval) as f64), "g")
    )
}

pub fn _clean_flash(raw: &Value) -> HashMap<String, HashMap<String, HashMap<String, i64>>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, HashMap<String, i64>>> = HashMap::new();
    for (user_id, settings) in raw.as_object().unwrap().iter() {
        if !(settings.is_object()) {
            continue;
        }
        let mut cleaned = serde_json::Value::Object(vec![].into_iter().collect());
        for (key, entry) in settings.as_object().unwrap().iter() {
            if (entry.is_object()) {
                cleaned[format!("{}", key)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("plays").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "plays")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("correct").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "correct")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("best_streak").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "best_streak")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("streak").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "streak")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
        out.insert(format!("{}", user_id), cleaned);
    }
    out
}

pub fn _clean_wordle_daily(raw: &Value) -> Value {
    if !(raw.is_object()) {
        return serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut out: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for (date_key, users) in raw.as_object().unwrap().iter() {
        if !(users.is_object()) {
            continue;
        }
        let mut cleaned = serde_json::Value::Object(vec![].into_iter().collect());
        for (user_id, entry) in users.as_object().unwrap().iter() {
            if (entry.is_object()) {
                cleaned[format!("{}", user_id)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("guild_id").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "guild_id")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("attempts").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "attempts")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("won").to_string(),
                                serde_json::to_value(&(__truthy(&(__get(&entry, "won"))))).unwrap(),
                            ),
                            (
                                ("winning_guess").to_string(),
                                serde_json::to_value(
                                    &(__truthy(&(__get(&entry, "winning_guess")))),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
        out[format!("{}", date_key)] = serde_json::to_value(&(cleaned)).unwrap();
    }
    out
}

pub fn _clean_sweeper(raw: &Value) -> Value {
    if !(raw.is_object()) {
        return serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut out: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for (user_id, difficulties) in raw.as_object().unwrap().iter() {
        if !(difficulties.is_object()) {
            continue;
        }
        let mut cleaned = serde_json::Value::Object(vec![].into_iter().collect());
        for (key, entry) in difficulties.as_object().unwrap().iter() {
            if (entry.is_object()) {
                let mut best = (__get(&entry, "best_seconds")).clone();
                cleaned[format!("{}", key)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("plays").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "plays")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("clears").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "clears")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("best_seconds").to_string(),
                                serde_json::to_value(
                                    &(if __truthy(&(best)) {
                                        serde_json::to_value(&(__xlate_val_to_f64(&best))).unwrap()
                                    } else {
                                        {
                                            let _ = (());
                                            serde_json::Value::Null
                                        }
                                    }),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
        out[format!("{}", user_id)] = serde_json::to_value(&(cleaned)).unwrap();
    }
    out
}

pub fn _clean_highlow(raw: &Value) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                serde_json::Value::Object(
                    vec![
                        (
                            ("plays").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "plays")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("best_streak").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "best_streak")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("total_correct").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "total_correct")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
            );
        }
    }
    out
}

pub fn _clean_g2048(raw: &Value) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                serde_json::Value::Object(
                    vec![
                        (
                            ("plays").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "plays")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("best_score").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "best_score")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("best_tile").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "best_tile")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("clears").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "clears")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
            );
        }
    }
    out
}

pub fn _clean_sudoku(raw: &Value) -> Value {
    if !(raw.is_object()) {
        return serde_json::Value::Object(vec![].into_iter().collect());
    }
    let mut out: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for (user_id, difficulties) in raw.as_object().unwrap().iter() {
        if !(difficulties.is_object()) {
            continue;
        }
        let mut cleaned = serde_json::Value::Object(vec![].into_iter().collect());
        for (key, entry) in difficulties.as_object().unwrap().iter() {
            if (entry.is_object()) {
                let mut best = (__get(&entry, "best_seconds")).clone();
                cleaned[format!("{}", key)] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("plays").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "plays")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("clears").to_string(),
                                serde_json::to_value(
                                    &(__xlate_val_to_i64(&{
                                        let __v = (__get(&entry, "clears")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    })),
                                )
                                .unwrap(),
                            ),
                            (
                                ("best_seconds").to_string(),
                                serde_json::to_value(
                                    &(if __truthy(&(best)) {
                                        serde_json::to_value(&(__xlate_val_to_f64(&best))).unwrap()
                                    } else {
                                        {
                                            let _ = (());
                                            serde_json::Value::Null
                                        }
                                    }),
                                )
                                .unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
        }
        out[format!("{}", user_id)] = serde_json::to_value(&(cleaned)).unwrap();
    }
    out
}

pub fn _clean_twochoice(raw: &Value) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                serde_json::Value::Object(
                    vec![
                        (
                            ("sessions").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "sessions")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("votes").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "votes")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("minority").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "minority")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
            );
        }
    }
    out
}

pub fn _clean_coop(raw: &Value, fields: Vec<String>) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                fields
                    .iter()
                    .map(|f| {
                        (
                            (*f).clone(),
                            __xlate_val_to_i64(&{
                                let __v = (__get(&entry, &(*f))).clone();
                                if __truthy(&(__v)) {
                                    (__v).clone()
                                } else {
                                    serde_json::to_value(&(0)).unwrap()
                                }
                            }),
                        )
                    })
                    .collect::<std::collections::HashMap<_, _>>(),
            );
        }
    }
    out
}

pub fn _clean_guess(raw: &Value) -> HashMap<String, HashMap<String, i64>> {
    if !(raw.is_object()) {
        return HashMap::new();
    }
    let mut out: HashMap<String, HashMap<String, i64>> = HashMap::new();
    for (user_id, entry) in raw.as_object().unwrap().iter() {
        if (entry.is_object()) {
            out.insert(
                format!("{}", user_id),
                serde_json::Value::Object(
                    vec![
                        (
                            ("plays").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "plays")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("wins").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "wins")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("total_bet").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "total_bet")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("net").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&entry, "net")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
            );
        }
    }
    out
}

#[derive(Clone)]
pub struct GameRecordsStore {
    pub _path: PathBuf,
    pub _flush_every: i64,
    pub _flush_interval: f64,
    pub _lock: std::sync::Arc<__XlateLock>,
    pub _dirty: i64,
    pub _last_flush: f64,
    pub _data: Value,
}
impl GameRecordsStore {
    pub fn __xlate_placeholder() -> Self {
        Self {
            _path: std::path::PathBuf::new(),
            _flush_every: 0i64,
            _flush_interval: 0.0f64,
            _lock: __XlateLock::new(),
            _dirty: 0i64,
            _last_flush: 0.0f64,
            _data: serde_json::Value::Null,
        }
    }
    // UNIMPLEMENTED: function `__init__` has unannotated parameter(s): path (core/game/hub/game_records.py:199:4)
    pub fn _load(&self) -> Value {
        let mut empty = serde_json::Value::Object(
            vec![
                (
                    ("flash").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("guess").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("sweeper").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("wordle_daily").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("highlow").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("g2048").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("sudoku").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("nonogram").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("twochoice").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("justone").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("ito").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("hanabi").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("wirecut").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("yotsuba").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut raw = self._read_raw();
        if !(raw.is_object()) {
            return empty;
        }
        serde_json::Value::Object(
            vec![
                (
                    ("flash").to_string(),
                    serde_json::to_value(&(_clean_flash(__get(&raw, "flash")))).unwrap(),
                ),
                (
                    ("guess").to_string(),
                    serde_json::to_value(&(_clean_guess(__get(&raw, "guess")))).unwrap(),
                ),
                (
                    ("sweeper").to_string(),
                    (_clean_sweeper(__get(&raw, "sweeper"))).clone(),
                ),
                (
                    ("wordle_daily").to_string(),
                    (_clean_wordle_daily(__get(&raw, "wordle_daily"))).clone(),
                ),
                (
                    ("highlow").to_string(),
                    serde_json::to_value(&(_clean_highlow(__get(&raw, "highlow")))).unwrap(),
                ),
                (
                    ("g2048").to_string(),
                    serde_json::to_value(&(_clean_g2048(__get(&raw, "g2048")))).unwrap(),
                ),
                (
                    ("sudoku").to_string(),
                    (_clean_sudoku(__get(&raw, "sudoku"))).clone(),
                ),
                (
                    ("nonogram").to_string(),
                    (_clean_sudoku(__get(&raw, "nonogram"))).clone(),
                ),
                (
                    ("twochoice").to_string(),
                    serde_json::to_value(&(_clean_twochoice(__get(&raw, "twochoice")))).unwrap(),
                ),
                (
                    ("justone").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "justone"),
                            (
                                "plays".to_string(),
                                "best_successes".to_string(),
                                "total_successes".to_string(),
                            ),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("ito").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "ito"),
                            ("plays".to_string(), "clears".to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("hanabi").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "hanabi"),
                            (
                                "plays".to_string(),
                                "best_score".to_string(),
                                "total_score".to_string(),
                            ),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("wirecut").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "wirecut"),
                            ("plays".to_string(), "clears".to_string()),
                        )),
                    )
                    .unwrap(),
                ),
                (
                    ("yotsuba").to_string(),
                    serde_json::to_value(
                        &(_clean_coop(
                            __get(&raw, "yotsuba"),
                            (
                                "plays".to_string(),
                                "best_score".to_string(),
                                "total_score".to_string(),
                            ),
                        )),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn _read_raw(&self) -> Value {
        if self._path == _DEFAULT_PATH {
            return (crate::core::support::data_paths::load_migrated(
                &(self._path),
                &(_STRAY_PATH),
                true,
            ))
            .unwrap();
        }
        (crate::core::support::data_paths::read_json(&(self._path))).unwrap()
    }
    pub fn flush(&self) {
        let __lock_0 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut payload = self._data.clone();
        self._dirty = 0;
        self._last_flush = __xlate_monotonic();
        drop(__lock_0);
        {
            let __r = if true {
                std::fs::create_dir_all(
                    &self
                        ._path
                        .parent()
                        .unwrap_or(std::path::Path::new(""))
                        .to_path_buf(),
                )
            } else {
                std::fs::create_dir(
                    &self
                        ._path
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
        let mut tmp = self._path.with_extension(
            format!(
                "{}{}",
                self._path
                    .extension()
                    .map(|__s| format!(".{}", __s.to_string_lossy()))
                    .unwrap_or_default(),
                ".tmp"
            )
            .trim_start_matches('.'),
        );
        {
            let __s = &serde_json::to_string(&payload).unwrap();
            std::fs::write(&tmp, __s).unwrap();
            __s.chars().count() as i64
        };
        std::fs::rename(&tmp, &self._path).unwrap();
    }
    pub fn _maybe_flush(&self) {
        if (self._dirty >= self._flush_every
            || (self._dirty > 0 && __xlate_monotonic() - self._last_flush >= self._flush_interval))
        {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_2: Option<()> = None;
                let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_1 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        self.flush();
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
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_4 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger()
                                            .debug(&format!("{}", "game records flush failed"));
                                        None
                                    }),
                                );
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
                    return;
                }
            }
        }
    }
    // UNIMPLEMENTED: function `record_flash` has unannotated parameter(s): user_id (core/game/hub/game_records.py:266:4)
    pub fn get_flash(
        &self,
        user_id: i64,
        count: i64,
        digits: i64,
        interval: f64,
    ) -> Option<HashMap<String, i64>> {
        let mut key = flash_setting_key(count, digits, interval);
        let __lock_5 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &__get_or(
                &(self._data)
                    .get("flash")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "flash")))
                    .clone(),
                &format!("{}", user_id),
                serde_json::Value::Object(vec![].into_iter().collect()),
            ),
            &key,
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_5);
    }
    pub fn record_guess(
        &self,
        user_id: &Value,
        bet: i64,
        won: bool,
        delta: i64,
    ) -> HashMap<String, i64> {
        let __lock_6 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("guess")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guess")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(__str_of(&user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("wins").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("total_bet").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
                (("net").to_string(), serde_json::to_value(&(0)).unwrap()),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("wins")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "wins")))
            .clone() += if won { 1 } else { 0 };
        (entry)
            .get("total_bet")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "total_bet")))
            .clone() += ((bet) as i64);
        (entry)
            .get("net")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "net")))
            .clone() += ((delta) as i64);
        self._dirty += 1;
        let mut result = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
        drop(__lock_6);
        self._maybe_flush();
        result
    }
    // UNIMPLEMENTED: function `record_highlow` has unannotated parameter(s): user_id (core/game/hub/game_records.py:311:4)
    pub fn get_highlow(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_7 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &(self._data)
                .get("highlow")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "highlow")))
                .clone(),
            &format!("{}", user_id),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_7);
    }
    // UNIMPLEMENTED: function `record_2048` has unannotated parameter(s): user_id (core/game/hub/game_records.py:333:4)
    pub fn get_2048(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_8 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &(self._data)
                .get("g2048")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "g2048")))
                .clone(),
            &format!("{}", user_id),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_8);
    }
    // UNIMPLEMENTED: function `_record_timed` has unannotated parameter(s): user_id (core/game/hub/game_records.py:358:4)
    // UNIMPLEMENTED: function `record_sudoku` has unannotated parameter(s): user_id (core/game/hub/game_records.py:376:4)
    pub fn get_sudoku(&self, user_id: i64, difficulty: String) -> Option<Value> {
        let __lock_9 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &__get_or(
                &(self._data)
                    .get("sudoku")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "sudoku")))
                    .clone(),
                &format!("{}", user_id),
                serde_json::Value::Object(vec![].into_iter().collect()),
            ),
            &format!("{}", difficulty),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_9);
    }
    // UNIMPLEMENTED: function `record_nonogram` has unannotated parameter(s): user_id (core/game/hub/game_records.py:384:4)
    pub fn get_nonogram(&self, user_id: i64, size: String) -> Option<Value> {
        let __lock_10 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &__get_or(
                &(self._data)
                    .get("nonogram")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "nonogram")))
                    .clone(),
                &format!("{}", user_id),
                serde_json::Value::Object(vec![].into_iter().collect()),
            ),
            &format!("{}", size),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_10);
    }
    // UNIMPLEMENTED: function `record_twochoice` has unannotated parameter(s): user_id (core/game/hub/game_records.py:393:4)
    pub fn get_twochoice(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_11 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &(self._data)
                .get("twochoice")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "twochoice")))
                .clone(),
            &format!("{}", user_id),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_11);
    }
    // UNIMPLEMENTED: function `record_sweeper` has unannotated parameter(s): user_id (core/game/hub/game_records.py:413:4)
    pub fn get_sweeper(&self, user_id: i64, difficulty: String) -> Option<Value> {
        let __lock_12 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &__get_or(
                &(self._data)
                    .get("sweeper")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "sweeper")))
                    .clone(),
                &format!("{}", user_id),
                serde_json::Value::Object(vec![].into_iter().collect()),
            ),
            &format!("{}", difficulty),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_12);
    }
    pub fn _daily_better(new: &Value, old: &Value) -> bool {
        if __xlate_value_compare(
            "!=",
            &(new)
                .get("won")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "won")))
                .clone(),
            &(old)
                .get("won")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "won")))
                .clone(),
        ) {
            return ((new)
                .get("won")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "won")))
                .clone())
            .as_bool()
            .unwrap();
        }
        __xlate_value_compare(
            "<",
            &(new)
                .get("attempts")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "attempts")))
                .clone(),
            &(old)
                .get("attempts")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "attempts")))
                .clone(),
        )
    }
    // UNIMPLEMENTED: function `record_wordle_daily` has unannotated parameter(s): user_id, guild_id (core/game/hub/game_records.py:444:4)
    // UNIMPLEMENTED: function `wordle_daily_for` has unannotated parameter(s): guild_id (core/game/hub/game_records.py:461:4)
    pub fn get_guess(&self, user_id: &Value) -> Option<HashMap<String, i64>> {
        let __lock_13 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &(self._data)
                .get("guess")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "guess")))
                .clone(),
            &__str_of(&user_id),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_13);
    }
    pub fn record_justone(&self, user_id: i64, successes: i64) -> Value {
        let __lock_14 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("justone")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "justone")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("best_successes").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
                (
                    ("total_successes").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("total_successes")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "total_successes")))
            .clone() += ((successes) as i64);
        let mut best_updated = __xlate_value_compare(
            ">",
            &serde_json::to_value(&((successes) as i64)).unwrap(),
            &(entry)
                .get("best_successes")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "best_successes")))
                .clone(),
        );
        if best_updated {
            entry["best_successes"] = serde_json::to_value(&((successes) as i64)).unwrap();
        }
        self._dirty += 1;
        let mut result = {
            let mut __d = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
            if let serde_json::Value::Object(__m) = &mut __d {
                __m.insert(
                    "best_updated".to_string(),
                    serde_json::to_value(&(best_updated)).unwrap(),
                );
            }
            __d
        };
        drop(__lock_14);
        self._maybe_flush();
        result
    }
    pub fn get_justone(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_15 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &(self._data)
                .get("justone")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "justone")))
                .clone(),
            &format!("{}", user_id),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_15);
    }
    pub fn record_ito(&self, user_id: i64, clears: i64, rounds: i64) -> Value {
        let __lock_16 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("ito")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "ito")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("clears").to_string(), serde_json::to_value(&(0)).unwrap()),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("clears")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "clears")))
            .clone() += ((clears) as i64);
        self._dirty += 1;
        let mut result = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
        drop(__lock_16);
        self._maybe_flush();
        result
    }
    // UNIMPLEMENTED: function `get_ito` has unannotated parameter(s): user_id (core/game/hub/game_records.py:506:4)
    pub fn record_hanabi(&self, user_id: i64, score: i64) -> Value {
        let __lock_17 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("hanabi")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hanabi")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("best_score").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
                (
                    ("total_score").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("total_score")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "total_score")))
            .clone() += ((score) as i64);
        let mut best_updated = __xlate_value_compare(
            ">",
            &serde_json::to_value(&((score) as i64)).unwrap(),
            &(entry)
                .get("best_score")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "best_score")))
                .clone(),
        );
        if best_updated {
            entry["best_score"] = serde_json::to_value(&((score) as i64)).unwrap();
        }
        self._dirty += 1;
        let mut result = {
            let mut __d = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
            if let serde_json::Value::Object(__m) = &mut __d {
                __m.insert(
                    "best_updated".to_string(),
                    serde_json::to_value(&(best_updated)).unwrap(),
                );
            }
            __d
        };
        drop(__lock_17);
        self._maybe_flush();
        result
    }
    pub fn get_hanabi(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_18 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &(self._data)
                .get("hanabi")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hanabi")))
                .clone(),
            &format!("{}", user_id),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_18);
    }
    pub fn record_wirecut(&self, user_id: i64, cleared: bool) -> Value {
        let __lock_19 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("wirecut")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "wirecut")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("clears").to_string(), serde_json::to_value(&(0)).unwrap()),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        if cleared {
            (entry)
                .get("clears")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "clears")))
                .clone() += 1;
        }
        self._dirty += 1;
        let mut result = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
        drop(__lock_19);
        self._maybe_flush();
        result
    }
    pub fn get_wirecut(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_20 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &(self._data)
                .get("wirecut")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "wirecut")))
                .clone(),
            &format!("{}", user_id),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_20);
    }
    pub fn record_yotsuba(&self, user_id: i64, score: i64) -> Value {
        let __lock_21 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = ((self._data)
            .get("yotsuba")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "yotsuba")))
            .clone())
        .as_object_mut()
        .unwrap()
        .entry(format!("{}", user_id))
        .or_insert(serde_json::Value::Object(
            vec![
                (("plays").to_string(), serde_json::to_value(&(0)).unwrap()),
                (
                    ("best_score").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
                (
                    ("total_score").to_string(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ))
        .clone();
        (entry)
            .get("plays")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "plays")))
            .clone() += 1;
        (entry)
            .get("total_score")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "total_score")))
            .clone() += ((score) as i64);
        let mut best_updated = __xlate_value_compare(
            ">",
            &serde_json::to_value(&((score) as i64)).unwrap(),
            &(entry)
                .get("best_score")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "best_score")))
                .clone(),
        );
        if best_updated {
            entry["best_score"] = serde_json::to_value(&((score) as i64)).unwrap();
        }
        self._dirty += 1;
        let mut result = {
            let mut __d = serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null);
            if let serde_json::Value::Object(__m) = &mut __d {
                __m.insert(
                    "best_updated".to_string(),
                    serde_json::to_value(&(best_updated)).unwrap(),
                );
            }
            __d
        };
        drop(__lock_21);
        self._maybe_flush();
        result
    }
    pub fn get_yotsuba(&self, user_id: i64) -> Option<HashMap<String, i64>> {
        let __lock_22 = {
            let __l = (self._lock).clone();
            __l.acquire();
            __XlateLockGuard { lock: __l }
        };
        let mut entry = (__get(
            &(self._data)
                .get("yotsuba")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "yotsuba")))
                .clone(),
            &format!("{}", user_id),
        ))
        .clone();
        return if __xlate_value_compare("is-not", &entry, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            Some(serde_json::to_value(&(entry)).unwrap_or(serde_json::Value::Null))
        } else {
            {
                let _ = (());
                None
            }
        };
        drop(__lock_22);
    }
}

pub fn format_flash_line(entry: &Value, count: i64, digits: i64, interval: f64) -> String {
    let mut plays = __xlate_val_to_i64(&{
        let __v = (__get(&entry, "plays")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    });
    let mut correct = __xlate_val_to_i64(&{
        let __v = (__get(&entry, "correct")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    });
    let mut rate = if (plays != 0) {
        __truediv((correct as f64) * 100.0, (plays as f64))
    } else {
        0.0
    };
    let mut line = format!(
        "📊 この設定（{}個・{}桁・{}秒）の記録: {}回中{}回正解（正答率 {}%）／連続正解ベスト {}回",
        count,
        digits,
        __xlate_pyformat_f64(interval, "g"),
        plays,
        correct,
        __xlate_pyformat_f64(rate, ".0f"),
        __xlate_val_to_i64(&{
            let __v = (__get(&entry, "best_streak")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        })
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 連続正解の自己ベスト更新！");
    }
    line
}

pub fn format_guess_stats(entry: &Value) -> String {
    let mut plays = __xlate_val_to_i64(&{
        let __v = (__get(&entry, "plays")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    });
    let mut wins = __xlate_val_to_i64(&{
        let __v = (__get(&entry, "wins")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    });
    let mut rate = if (plays != 0) {
        __truediv((wins as f64) * 100.0, (plays as f64))
    } else {
        0.0
    };
    format!(
        "{}回中{}勝（勝率 {}%）／総収支 {} ago／総賭け額 {} ago",
        plays,
        wins,
        __xlate_pyformat_f64(rate, ".0f"),
        __xlate_pyformat_i64(
            __xlate_val_to_i64(&{
                let __v = (__get(&entry, "net")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::to_value(&(0)).unwrap()
                }
            }),
            "+,"
        ),
        __xlate_pyformat_i64(
            __xlate_val_to_i64(&{
                let __v = (__get(&entry, "total_bet")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::to_value(&(0)).unwrap()
                }
            }),
            ","
        )
    )
}

pub fn __global__shared() -> &'static std::sync::Mutex<Option<GameRecordsStore>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<GameRecordsStore>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn shared() -> GameRecordsStore {
    if __global__shared().lock().unwrap().clone().is_none() {
        *__global__shared().lock().unwrap() = Some(GameRecordsStore::new((), 20, 60.0));
    }
    (__global__shared().lock().unwrap().clone()).unwrap()
}

// UNIMPLEMENTED: function `record_flash_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:607:0)

// UNIMPLEMENTED: function `record_sweeper_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:616:0)

pub fn format_sweeper_line(entry: &Value, difficulty_label: String) -> String {
    let mut plays = __xlate_val_to_i64(&{
        let __v = (__get(&entry, "plays")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    });
    let mut clears = __xlate_val_to_i64(&{
        let __v = (__get(&entry, "clears")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    });
    let mut best = (__get(&entry, "best_seconds")).clone();
    let mut best_text = if __truthy(&(best)) {
        format!("{}秒", __xlate_pyformat_value(&best, ".1f"))
    } else {
        "―".to_string()
    };
    let mut line = format!(
        "📊 {}の記録: {}回中{}回クリア／ベストタイム {}",
        difficulty_label, plays, clears, best_text
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 ベストタイム更新！");
    }
    line
}

// UNIMPLEMENTED: function `record_wordle_daily_safely` has unannotated parameter(s): user_id, guild_id (core/game/hub/game_records.py:637:0)

// UNIMPLEMENTED: function `record_highlow_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:647:0)

pub fn format_highlow_line(entry: &Value, streak: i64) -> String {
    let mut line = format!(
        "📊 今回: 連続{}回正解／通算 {}プレイ・連続正解ベスト {}回",
        streak,
        __xlate_val_to_i64(&{
            let __v = (__get(&entry, "plays")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        }),
        __xlate_val_to_i64(&{
            let __v = (__get(&entry, "best_streak")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        })
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 連続正解の自己ベスト更新！");
    }
    line
}

// UNIMPLEMENTED: function `record_2048_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:665:0)

pub fn format_2048_line(entry: &Value, score: i64, max_tile: i64) -> String {
    let mut line = format!(
        "📊 今回: スコア {}・最大タイル {}／ベストスコア {}・最大タイル記録 {}（{}プレイ）",
        score,
        max_tile,
        __xlate_val_to_i64(&{
            let __v = (__get(&entry, "best_score")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        }),
        __xlate_val_to_i64(&{
            let __v = (__get(&entry, "best_tile")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        }),
        __xlate_val_to_i64(&{
            let __v = (__get(&entry, "plays")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        })
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 スコアの自己ベスト更新！");
    }
    line
}

// UNIMPLEMENTED: function `record_sudoku_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:682:0)

// UNIMPLEMENTED: function `record_nonogram_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:690:0)

pub fn format_timed_line(entry: &Value, label: String) -> String {
    let mut plays = __xlate_val_to_i64(&{
        let __v = (__get(&entry, "plays")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    });
    let mut clears = __xlate_val_to_i64(&{
        let __v = (__get(&entry, "clears")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    });
    let mut best = (__get(&entry, "best_seconds")).clone();
    let mut best_text = if __truthy(&(best)) {
        format!("{}秒", __xlate_pyformat_value(&best, ".1f"))
    } else {
        "―".to_string()
    };
    let mut line = format!(
        "📊 {}の記録: {}回中{}回クリア／ベストタイム {}",
        label, plays, clears, best_text
    );
    if __truthy(&(__get(&entry, "best_updated"))) {
        line.push_str(" 🎉 ベストタイム更新！");
    }
    line
}

// UNIMPLEMENTED: function `record_twochoice_safely` has unannotated parameter(s): user_id (core/game/hub/game_records.py:710:0)

pub fn record_justone_safely(user_id: i64, successes: i64) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_24: Option<Option<Value>> = None;
        let mut __try_pend_25: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_23 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_justone(user_id, successes)));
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
                                __data_logger().debug(&format!("{}", "justone record failed"));
                                return Some({ None });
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
    unreachable!();
}

pub fn record_ito_safely(user_id: i64, clears: i64, rounds: i64) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_28: Option<Option<Value>> = None;
        let mut __try_pend_29: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_27 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_ito(user_id, clears, rounds)));
                None
            }));
        match __try_res_27 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_28 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_30 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "ito record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_30 {
                            Ok(__hr) => {
                                __try_ret_28 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_29 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_29 = Some(__payload);
                    }
                } else {
                    __try_pend_29 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_29 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_28 {
            return __v;
        }
    }
    unreachable!();
}

pub fn record_hanabi_safely(user_id: i64, score: i64) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_32: Option<Option<Value>> = None;
        let mut __try_pend_33: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_31 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_hanabi(user_id, score)));
                None
            }));
        match __try_res_31 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_32 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_34 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "hanabi record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_34 {
                            Ok(__hr) => {
                                __try_ret_32 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_33 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_33 = Some(__payload);
                    }
                } else {
                    __try_pend_33 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_33 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_32 {
            return __v;
        }
    }
    unreachable!();
}

pub fn record_wirecut_safely(user_id: i64, cleared: bool) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_36: Option<Option<Value>> = None;
        let mut __try_pend_37: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_35 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_wirecut(user_id, cleared)));
                None
            }));
        match __try_res_35 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_36 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_38 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "wirecut record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_38 {
                            Ok(__hr) => {
                                __try_ret_36 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_37 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_37 = Some(__payload);
                    }
                } else {
                    __try_pend_37 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_37 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_36 {
            return __v;
        }
    }
    unreachable!();
}

pub fn record_yotsuba_safely(user_id: i64, score: i64) -> Option<Value> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_40: Option<Option<Value>> = None;
        let mut __try_pend_41: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_39 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                return Some(Some(shared().record_yotsuba(user_id, score)));
                None
            }));
        match __try_res_39 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_40 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_42 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<Value>> {
                                __data_logger().debug(&format!("{}", "yotsuba record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_42 {
                            Ok(__hr) => {
                                __try_ret_40 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_41 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_41 = Some(__payload);
                    }
                } else {
                    __try_pend_41 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_41 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_40 {
            return __v;
        }
    }
    unreachable!();
}

pub fn record_guess_safely(
    user_id: String,
    bet: i64,
    won: bool,
    delta: i64,
) -> Option<HashMap<String, i64>> {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_44: Option<Option<HashMap<String, i64>>> = None;
        let mut __try_pend_45: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_43 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<Option<HashMap<String, i64>>> {
                return Some(Some(shared().record_guess(
                    &(serde_json::to_value(&(user_id)).unwrap()),
                    bet,
                    won,
                    delta,
                )));
                None
            },
        ));
        match __try_res_43 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_44 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_46 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<HashMap<String, i64>>> {
                                __data_logger().debug(&format!("{}", "guess record failed"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_46 {
                            Ok(__hr) => {
                                __try_ret_44 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_45 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_45 = Some(__payload);
                    }
                } else {
                    __try_pend_45 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_45 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_44 {
            return __v;
        }
    }
    unreachable!();
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("game_records.json".to_string());
        let mut _STRAY_PATH = crate::core::support::data_paths::stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("game_records.py"),
            "game_records.json".to_string(),
        );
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
