//! おみくじの運勢データと抽選ロジック（Discord 非依存の純粋部分）。
//!
//! 運勢は実物の定番12段階（浅草寺式の降順）:
//! 大吉・中吉・小吉・吉・半吉・末吉・末小吉・凶・小凶・半凶・末凶・大凶。
//! 重みは合計100に固定する（テストで固定）。
//!
//! 札には4種のフォーマット（通常/豪華/辛口/ゲーミング）があり、引く
//! たびにまずフォーマットを抽選し、そのフォーマット専用の重みで
//! 運勢を引く。ゲーミングは枠が虹色に遷移する GIF になる別レア枠。
//! フォーマットは完全に運で決まり、ユーザーが選んだり設定したりする
//! 表面は一切持たない。文面プールは全フォーマット共通で、フォーマット
//! 差は見た目（render 側のテーマ）と運勢の重みだけである。
//!
//! 各ランクに和歌（上の句/下の句）・総合の短文・項目別運勢（10項目）の
//! 文面プールを持ち、抽選はシード付き RNG で行うため、同じ
//! (ギルド, ユーザー, JST日付) では必ず同じ結果になる。
//! 文面はランクの吉凶と矛盾しないよう、吉系は前向き・凶系は慎みを
//! 促す内容で統一している。

use std::collections::HashMap;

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

// import random (mapped)

// import dataclasses (mapped)

pub fn __data_RANKS() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            "大吉".to_string(),
            "中吉".to_string(),
            "小吉".to_string(),
            "吉".to_string(),
            "半吉".to_string(),
            "末吉".to_string(),
            "末小吉".to_string(),
            "凶".to_string(),
            "小凶".to_string(),
            "半凶".to_string(),
            "末凶".to_string(),
            "大凶".to_string(),
        )
    })
}

pub fn __data_RANK_WEIGHTS() -> &'static Vec<i64> {
    static DATA: std::sync::OnceLock<Vec<i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| (12, 18, 16, 20, 6, 9, 3, 8, 3, 2, 2, 1))
}

pub fn __data_FORMATS() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            "normal".to_string(),
            "luxury".to_string(),
            "spicy".to_string(),
            "gaming".to_string(),
        )
    })
}

pub fn __data_FORMAT_WEIGHTS() -> &'static Vec<i64> {
    static DATA: std::sync::OnceLock<Vec<i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| (55, 15, 25, 5))
}

pub fn __data_ITEMS() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            "願望".to_string(),
            "待人".to_string(),
            "失物".to_string(),
            "旅行".to_string(),
            "商売".to_string(),
            "学問".to_string(),
            "恋愛".to_string(),
            "病気".to_string(),
            "転居".to_string(),
            "縁談".to_string(),
        )
    })
}

pub fn __data_WAKA() -> &'static HashMap<String, Vec<(String, String)>> {
    static DATA: std::sync::OnceLock<HashMap<String, Vec<(String, String)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "大吉".to_string(),
                (
                    (
                        ("春の野に 若菜つむ袖 露ながら").to_string(),
                        ("仰ぐ空には 日の出づる見ゆ").to_string(),
                    ),
                    (
                        ("雲晴れて 峰に光の さしにけり").to_string(),
                        ("行く手に花の 香ぞ匂ひける").to_string(),
                    ),
                    (
                        ("舟出する 沖の白波 静かにて").to_string(),
                        ("追ひ風受けて 港を離る").to_string(),
                    ),
                ),
            ),
            (
                "中吉".to_string(),
                (
                    (
                        ("山深く 分け入る道の 細けれど").to_string(),
                        ("越えれば里の 灯ぞ見えける").to_string(),
                    ),
                    (
                        ("雨のちの 虹のかかれる 空見れば").to_string(),
                        ("心も晴れて 歩み軽やか").to_string(),
                    ),
                    (
                        ("種まきし 田に雨降りて 実のる秋").to_string(),
                        ("待つ身に嬉し 豊作の知らせ").to_string(),
                    ),
                ),
            ),
            (
                "小吉".to_string(),
                (
                    (
                        ("軒端なる 梅一輪の ほころびて").to_string(),
                        ("小さき幸の 春を知らせる").to_string(),
                    ),
                    (
                        ("せせらぎに 魚の跳ねける 朝まだき").to_string(),
                        ("ささやかなれど 喜びぞある").to_string(),
                    ),
                    (
                        ("庭の隅 千草の花の 咲きそめて").to_string(),
                        ("踏まれずにいる 強さを持てり").to_string(),
                    ),
                ),
            ),
            (
                "吉".to_string(),
                (
                    (
                        ("東風吹きて 柳の糸の なびくころ").to_string(),
                        ("物事すべて 順に流れる").to_string(),
                    ),
                    (
                        ("月澄みて 影も清らの 夜半かな").to_string(),
                        ("迷ひなければ 道は開ける").to_string(),
                    ),
                    (
                        ("耕せる 田畑に恵み 雨降りて").to_string(),
                        ("実りの秋は 近づきにけり").to_string(),
                    ),
                ),
            ),
            (
                "半吉".to_string(),
                (
                    (
                        ("半ば開く 蕾は色の 定まらず").to_string(),
                        ("焦らず待てば やがては咲かむ").to_string(),
                    ),
                    (
                        ("山路にて 霧の晴れ間の 見ゆる時").to_string(),
                        ("足元照らす 日影ぞ嬉し").to_string(),
                    ),
                    (
                        ("川の瀬に 半ば渡りて 立ち止まる").to_string(),
                        ("流れ見極め 進めば良からむ").to_string(),
                    ),
                ),
            ),
            (
                "末吉".to_string(),
                (
                    (
                        ("冬の間 雪の下なる 芽吹き草").to_string(),
                        ("春の来るをば 黙して待てり").to_string(),
                    ),
                    (
                        ("長き夜の 果てに東の 白む見ゆ").to_string(),
                        ("苦労の末に 光ぞ差す").to_string(),
                    ),
                    (
                        ("遅咲きの 桜は花の 盛りをば").to_string(),
                        ("人の知らぬ間 静かに誇る").to_string(),
                    ),
                ),
            ),
            (
                "末小吉".to_string(),
                (
                    (
                        ("野辺の隅 小さき花の ひっそりと").to_string(),
                        ("咲くを見つけて 心安らぐ").to_string(),
                    ),
                    (
                        ("暮れ方の 空に一番 星瞬く").to_string(),
                        ("大きからねど 確かな光").to_string(),
                    ),
                    (
                        ("浅き瀬に 小魚群れて 遊ぶ見ゆ").to_string(),
                        ("ささやかな幸 日々にありけり").to_string(),
                    ),
                ),
            ),
            (
                "凶".to_string(),
                (
                    (
                        ("夕立に 濡れる旅路の 険しくて").to_string(),
                        ("宿を求めて 歩みを止める").to_string(),
                    ),
                    (
                        ("風強く 木の葉散りゆく 庭の隅").to_string(),
                        ("落ち着く先の また見え分かず").to_string(),
                    ),
                    (
                        ("霧深く 行く先見えぬ 山路かな").to_string(),
                        ("無理に進まず 足を止めよ").to_string(),
                    ),
                ),
            ),
            (
                "小凶".to_string(),
                (
                    (
                        ("小雨降る 傘も無き身の 帰り道").to_string(),
                        ("濡れつつも行く 家は近けれ").to_string(),
                    ),
                    (
                        ("石につまづき 転びかけてぞ 立ち直る").to_string(),
                        ("小さき難は 戒めと知れ").to_string(),
                    ),
                    (
                        ("曇り空 鳥の声さへ 遠ざかり").to_string(),
                        ("胸騒ぎする 日和なりけり").to_string(),
                    ),
                ),
            ),
            (
                "半凶".to_string(),
                (
                    (
                        ("嵐吹く 海は荒れて 舟出せず").to_string(),
                        ("港に留まり 時を待つべし").to_string(),
                    ),
                    (
                        ("稲妻の 光に驚く 夜半かな").to_string(),
                        ("半ば憂ひの 影ぞ差しける").to_string(),
                    ),
                    (
                        ("実らざる 木の枝折れて 落ちにけり").to_string(),
                        ("根は確かなれど 花は遠かり").to_string(),
                    ),
                ),
            ),
            (
                "末凶".to_string(),
                (
                    (
                        ("日暮れて なお遠くある 宿の灯").to_string(),
                        ("足は重くて 進みかねつつ").to_string(),
                    ),
                    (
                        ("枯れ枝に 烏の鳴くは 夕間暮れ").to_string(),
                        ("末の頼みも 薄くなりゆく").to_string(),
                    ),
                    (
                        ("底冷えの 夜半に夢の 覚め果てて").to_string(),
                        ("明けぬ夜長く 暁は遠し").to_string(),
                    ),
                ),
            ),
            (
                "大凶".to_string(),
                (
                    (
                        ("闇深く 星の影さへ 見えぬ夜に").to_string(),
                        ("ただ静まりて 時を待つべし").to_string(),
                    ),
                    (
                        ("吹雪く野に 道も絶え果て 立ち尽くす").to_string(),
                        ("春の便りの 来るを待つ身に").to_string(),
                    ),
                    (
                        ("底なしの 淵を覗けば 身の震ふ").to_string(),
                        ("退くも勇気 進むなかれ").to_string(),
                    ),
                ),
            ),
        ])
    })
}

pub fn __data_SUMMARIES() -> &'static HashMap<String, Vec<String>> {
    static DATA: std::sync::OnceLock<HashMap<String, Vec<String>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::from([("大吉".to_string(), ("何事も心のままに運ぶ時運の盛り。ただし驕れば運は逃げるゆえ、謙虚さを忘れるな。".to_string(), "長年の願いも叶う絶好の運気。人への感謝を忘れず、思い切って進むが良い。".to_string(), "運気は頂点にある。新しい事に挑む好機なれど、足元を固める慎重さも持て。".to_string())), ("中吉".to_string(), ("物事は順調に整いゆく運気。あと一押しの努力が実を結ぶであろう。".to_string(), "望みは高く持って良い時運。ただし油断すれば小吉にも劣る、気を引き締めよ。".to_string(), "周囲の助けも得られる良い運気。焦らず着実に進めば望み叶う。".to_string())), ("小吉".to_string(), ("大きな実りではないが、確かな幸が積み重なる運気。日々の小さな喜びを大切に。".to_string(), "運気は上向き。欲張らず、今あるものを守り育てれば次第に開ける。".to_string(), "ささやかな願いが叶う時運。感謝の心が更なる幸を呼ぶであろう。".to_string())), ("吉".to_string(), ("運気は平穏にして良好。普段通りの努力が実を結ぶ穏やかな時運である。".to_string(), "物事は滞りなく運ぶであろう。新しい事も試みて良い時期。".to_string(), "心安らかに過ごせる運気。周囲との和を大切にすれば更に良くなる。".to_string())), ("半吉".to_string(), ("運気は半ば開きつつある。焦って動けば損をし、落ち着いて進めば実る。".to_string(), "良い芽はあるが、まだ形にならぬ時運。準備を怠らなければ吉に転じる。".to_string(), "望みの半ばは叶う運気。残りは自らの努力と忍耐次第である。".to_string())), ("末吉".to_string(), ("初めは思い通りに運ばないが、終わりには良い結果が待つ運気。諦めるな。".to_string(), "苦労は多いが、末に報われる時運。辛抱強く進めば道は開ける。".to_string(), "今は実らなくとも、やがて実る兆しあり。種を蒔き続けることが大切。".to_string())), ("末小吉".to_string(), ("末に小さな幸が訪れる運気。大きな期待はせず、身近な喜びを見つけよ。".to_string(), "運気は控えめながら上向き。無理をしなければ小さな望みは叶うであろう。".to_string(), "目立つ幸ではないが、穏やかな日々が待つ時運。足るを知るが吉。".to_string())), ("凶".to_string(), ("運気は低く、物事は滞りがち。無理に動かず、静かに時を待つが賢明。".to_string(), "思わぬ障りが出やすい時運。大事な決断は先に延ばし、身の回りを整えよ。".to_string(), "今は忍耐の時期。焦れば傷は深くなる。慎重に日々を過ごすべし。".to_string())), ("小凶".to_string(), ("小さな災いが降りかかりやすい運気。油断をしなければ大事には至らない。".to_string(), "運気はやや下り坂。確認を怠ると小さな綻びが広がるゆえ注意せよ。".to_string(), "些細な行き違いに気を付けよ。冷静に対処すれば難は小さく済む。".to_string())), ("半凶".to_string(), ("運気は半ば塞がり、思うように進まぬ時運。計画の見直しが必要である。".to_string(), "良い兆しと悪い兆しが交錯する。欲を出せば凶に傾くゆえ控えめに。".to_string(), "障りが多く、心労の絶えぬ時期。助けを求める勇気も必要である。".to_string())), ("末凶".to_string(), ("運気は低く、好転の兆しは遠い。末に至るまで用心を怠るな。".to_string(), "初め良く見えても油断は禁物。終わりに難が待ち受けやすい時運。".to_string(), "今は雌伏の時。無理な挑戦は避け、来るべき時に備えて力を蓄えよ。".to_string())), ("大凶".to_string(), ("運気は最も低く、何事も思うに任せぬ時運。動かず、静かに嵐の過ぎるを待て。".to_string(), "災いが重なりやすい時期。大事な事は全て先延ばしにし、身を守るを第一とせよ。".to_string(), "今は耐えるほか無い運気。しかしいつまでも続く冬は無い。希望を捨てるな。".to_string()))]))
}

pub fn __data_ITEM_FORTUNES() -> &'static HashMap<String, HashMap<String, Vec<String>>> {
    static DATA: std::sync::OnceLock<HashMap<String, HashMap<String, Vec<String>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "大吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "思いのままに叶う".to_string(),
                            "長年の望みも叶う時".to_string(),
                            "願えば叶う絶好の運気".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る。嬉しい知らせを携えて".to_string(),
                            "来る。遅れることなし".to_string(),
                            "来る。思いがけぬ再会あり".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出る。手近な所にあり".to_string(),
                            "出る。探すまでもなく見つかる".to_string(),
                            "出る。人の手を借りて戻る".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "大いに良し。何処へでも".to_string(),
                            "良し。思わぬ幸に恵まれる".to_string(),
                            "良し。連れとの旅が吉".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "大いに利あり。攻めるべし".to_string(),
                            "利益大。信用が実を結ぶ".to_string(),
                            "繁盛する。新しい取引も吉".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "努力は必ず実る。安心して励め".to_string(),
                            "大いに進む。目標を高く持て".to_string(),
                            "実力以上が出せる運気".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "思いは実る。勇気を出せ".to_string(),
                            "良縁あり。進展は早い".to_string(),
                            "心は通じ合う。迷うな".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "速やかに治る。心配なし".to_string(),
                            "回復に向かう。養生が効く".to_string(),
                            "軽く済む。安心して良い".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "大いに良し。急いでも良い".to_string(),
                            "良し。良い住まいが見つかる".to_string(),
                            "良し。新生活は順調".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "整う。良縁に恵まれる".to_string(),
                            "まとまる。周囲も喜ぶ縁".to_string(),
                            "進めて良し。吉日を選べ".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "中吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶う。焦らなければ確実".to_string(),
                            "叶う兆し十分にあり".to_string(),
                            "努力次第で大きく叶う".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る。少し遅れるであろう".to_string(),
                            "来る。音信が先に届く".to_string(),
                            "来る。夕方以降が濃厚".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出る。探し方を変えれば見つかる".to_string(),
                            "出る。身近な人の近くにあり".to_string(),
                            "出る。諦めかけた頃に".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "良し。計画通りに進め".to_string(),
                            "良し。道中の小難はあれど無事".to_string(),
                            "良し。西の方角が特に吉".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "利あり。着実に伸びる".to_string(),
                            "利益は確実。焦るな".to_string(),
                            "良い取引に恵まれる".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "励めば実る。手を抜くな".to_string(),
                            "進歩あり。復習が実を結ぶ".to_string(),
                            "集中すれば成果は大きい".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "進展あり。一歩踏み出せ".to_string(),
                            "良い兆し。素直になれば実る".to_string(),
                            "縁は深まる。焦らずに".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "治る。少し時を要する".to_string(),
                            "回復は順調。無理はするな".to_string(),
                            "養生すれば確実に良くなる".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "良し。じっくり選べば吉".to_string(),
                            "良し。急がなければ良い物件あり".to_string(),
                            "進めて良い。東が吉".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "まとまる方向。話を進めよ".to_string(),
                            "良縁。周囲の後押しあり".to_string(),
                            "整いゆく。焦らずとも良い".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "小吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "小さな望みから叶い始める".to_string(),
                            "叶うが欲張れば逃げる".to_string(),
                            "時を待てば少しずつ叶う".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る。気長に待てば来る".to_string(),
                            "来る。予定より遅れるであろう".to_string(),
                            "音信あり。来訪はその後".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出る。意外な場所から".to_string(),
                            "出る。家族に尋ねてみよ".to_string(),
                            "出る。高い所を探せ".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "良し。近場が特に吉".to_string(),
                            "小旅行が吉。大事には至らず".to_string(),
                            "良し。土産運あり".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "小さい利が積み重なる".to_string(),
                            "利は薄いが確実にある".to_string(),
                            "焦らなければ損はなし".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "少しずつ進む。継続が力".to_string(),
                            "小さな成果が積み上がる".to_string(),
                            "基礎を固めれば伸びる".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "小さな進展あり。焦るな".to_string(),
                            "縁は細くとも繋がっている".to_string(),
                            "優しさが実を結ぶ兆し".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "治る。長引かぬよう養生せよ".to_string(),
                            "回復に向かう。小さな不調のみ".to_string(),
                            "心配は少ない。休息が薬".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "良し。ただし急ぐな".to_string(),
                            "小規模な移転が吉".to_string(),
                            "良し。身近な場所に良縁".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "少しずつ整う。急ぐな".to_string(),
                            "まとまる兆しあり。待て".to_string(),
                            "良縁は近い。見逃すな".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶う。普段の行いが実る".to_string(),
                            "叶う方向。誠実に進め".to_string(),
                            "望みは届く。焦らずに".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る。約束通りに".to_string(),
                            "来る。昼頃が目安".to_string(),
                            "来る。手土産を持って".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出る。置いた場所を思い出せ".to_string(),
                            "出る。引き出しの中を探せ".to_string(),
                            "出る。諦めず探せば見つかる".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "良し。無事に往き帰る".to_string(),
                            "良し。同行者と和せよ".to_string(),
                            "良し。北の方角が吉".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "利あり。誠実な商いが実る".to_string(),
                            "順調。いつも通りに進め".to_string(),
                            "利益は標準。安定する".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "励めば伸びる。油断するな".to_string(),
                            "成果は出る。復習を怠るな".to_string(),
                            "着実に進む。焦る必要なし".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "穏やかに進展する".to_string(),
                            "縁は続く。誠実さが鍵".to_string(),
                            "良い関係が築ける時期".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "治る。医師の言う通りに".to_string(),
                            "回復する。焦らず養生せよ".to_string(),
                            "軽快に向かう。心配するな".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "良し。時期を選べば吉".to_string(),
                            "進めて良い。南が吉".to_string(),
                            "良し。家族の同意が鍵".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "整う。順調に進むであろう".to_string(),
                            "まとまる。良い縁である".to_string(),
                            "話は進む。誠意を見せよ".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "半吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "半ば叶う。残りは努力次第".to_string(),
                            "叶いかけるが油断すれば逸れる".to_string(),
                            "焦れば遠のく。落ち着けば叶う".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来るか来ないか半々。音信はある".to_string(),
                            "来るが大いに遅れる".to_string(),
                            "半ば諦めかけた頃に来る".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出るか出ないか際どい所".to_string(),
                            "出る可能性は半ば。人に聞け".to_string(),
                            "手間はかかるが出る兆しあり".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "行くなら慎重に。計画を練れ".to_string(),
                            "近場なら良し。遠方は控えめに".to_string(),
                            "連れ次第。準備が運を分ける".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "利は半ば。欲を出せば損する".to_string(),
                            "持ち直す兆し。焦るな".to_string(),
                            "良い話と悪い話が半々に見極めよ".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "怠れば落ち、励めば伸びる境目".to_string(),
                            "半分は届いている。詰めが甘い".to_string(),
                            "努力の方向を正せば実る".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "気持ちは半ば通じている".to_string(),
                            "進むも退くも自分次第".to_string(),
                            "縁はあるが育てる努力が要る".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "治るが長引く恐れ。養生せよ".to_string(),
                            "良くなりかけて油断すると戻る".to_string(),
                            "半ば回復。無理は禁物".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "急ぐな。半ば整ってから動け".to_string(),
                            "良い話は半々。条件を確かめよ".to_string(),
                            "時期尚早。下調べを重ねよ".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "半ば整う。あと一押しが要る".to_string(),
                            "話は出るが決め手に欠ける".to_string(),
                            "相手の気持ちを確かめてから".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "末吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "今は叶わずとも末に叶う".to_string(),
                            "遅れて叶う。諦めるな".to_string(),
                            "初めは難しく末に望みあり".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "遅れて来る。気長に待て".to_string(),
                            "来るが季節が変わる頃".to_string(),
                            "音信が遅いが来訪はある".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "すぐには出ないが末に見つかる".to_string(),
                            "出る。忘れた頃にひょっこりと".to_string(),
                            "出る。人の手に渡って戻る".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "初めの障りはあれど末は順調".to_string(),
                            "出発を遅らせれば吉".to_string(),
                            "帰り道に幸あり。計画は慎重に".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "初めは苦しく末に利が出る".to_string(),
                            "今は種まき。収穫は後になる".to_string(),
                            "焦れば損。末に持ち直す".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "今は伸び悩むが末に開ける".to_string(),
                            "苦労の末に理解が深まる".to_string(),
                            "諦めず続ければ末に実る".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "今は実らずとも末に縁が結ばれる".to_string(),
                            "遅れて進展する。焦るな".to_string(),
                            "すれ違いの末に心が通じる".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "長引くが末には回復する".to_string(),
                            "今は辛いが次第に軽くなる".to_string(),
                            "完治は先だが希望はある".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "急げば損。末の時期が吉".to_string(),
                            "今は動くな。機を待てば好機あり".to_string(),
                            "遅らせるほど良い物件に当たる".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "今は整わずとも末にまとまる".to_string(),
                            "遅れて良縁が訪れる".to_string(),
                            "焦れば壊れる。時を待てば整う".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "末小吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "末に小さく叶う。多くは望むな".to_string(),
                            "大きな望みは遠いが小望みは叶う".to_string(),
                            "今は叶わず。末に兆しあり".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来るが大いに遅れるであろう".to_string(),
                            "音信のみ先に。来訪は末になる".to_string(),
                            "来る可能性は薄いが零ではない".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出にくい。出れば僥倖と思え".to_string(),
                            "末に見つかるかも知れない".to_string(),
                            "探す手間ほどの価値は薄い".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "末に小さな楽しみ。無理は避けよ".to_string(),
                            "近場で十分。遠出は控えめに".to_string(),
                            "帰路に小さな幸あり".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "利は薄い。末に少し戻る".to_string(),
                            "大きな取引は避け小さく守れ".to_string(),
                            "損はせぬが儲けも少ない".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "末に少し伸びる。今は基礎を守れ".to_string(),
                            "成果は望めずとも前進はする".to_string(),
                            "怠れば落ちる。現状維持が目標".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "末に小さな進展があるやも知れぬ".to_string(),
                            "縁は細い。今は育てる時期".to_string(),
                            "期待し過ぎるな。自然に任せよ".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "回復は遅いが末に軽くなる".to_string(),
                            "長引く。焦らず養生に徹せよ".to_string(),
                            "大事には至らずとも油断するな".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "急ぐな。末の方が条件は良い".to_string(),
                            "今の場所でもう少し様子を見よ".to_string(),
                            "動くなら小規模に留めよ".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "末に話が出るかも知れない".to_string(),
                            "今は整わない。時を待て".to_string(),
                            "小さな縁から始まる兆し".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶い難い。今は望みを変えよ".to_string(),
                            "叶わない。時を改めよ".to_string(),
                            "障害が多く望みは遠い".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来ない。音信も途絶えがち".to_string(),
                            "来ない。他を当たれ".to_string(),
                            "待てど来ず。諦めが肝心".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出ない。人の手に渡ったか".to_string(),
                            "出にくい。探すだけ無駄足".to_string(),
                            "出ない。新しく買い直せ".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "控えよ。道中に障りあり".to_string(),
                            "今は旅立つ時期ではない".to_string(),
                            "行けば災いが寄る。延期せよ".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "損が出る。手を広げるな".to_string(),
                            "利なし。新しい話には乗るな".to_string(),
                            "焦れば大損。守りに徹せよ".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "実らない。やり方を変えよ".to_string(),
                            "怠りが祟る。立て直しが必要".to_string(),
                            "集中できず落ちる。環境を整えよ".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "実らない。すれ違いが続く".to_string(),
                            "縁は薄い。今は引くが吉".to_string(),
                            "思いは届かない。時を改めよ".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "長引く。養生に専念せよ".to_string(),
                            "重くなる恐れ。早めに医師へ".to_string(),
                            "油断すれば悪化する。用心せよ".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "控えよ。今の場所に留まれ".to_string(),
                            "動けば損。時期を改めよ".to_string(),
                            "悪い話に乗りやすい。断れ".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "まとまらない。無理に進めるな".to_string(),
                            "破談の恐れ。今は話を出すな".to_string(),
                            "縁が遠い。時を待て".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "小凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶いにくい。小さな望みに絞れ".to_string(),
                            "今は届かない。準備に徹せよ".to_string(),
                            "邪魔が入る。一旦引け".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る気配は薄い。音信を待て".to_string(),
                            "来ないか大いに遅れる".to_string(),
                            "期待外れに終わる恐れ".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出にくい。隅々まで探し直せ".to_string(),
                            "出る可能性は低い".to_string(),
                            "出ても傷んでいるかも知れぬ".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "小さな障りあり。用心して行け".to_string(),
                            "予定の変更を覚悟せよ".to_string(),
                            "無理な日程は災いの元".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "小さい損が出る。見極めよ".to_string(),
                            "利は薄く障りあり。慎重に".to_string(),
                            "良い話ほど疑ってかかれ".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "伸び悩む。油断すると落ちる".to_string(),
                            "小さな躓きが響く。復習せよ".to_string(),
                            "集中が続かない。工夫が必要".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "小さな行き違いが起きやすい".to_string(),
                            "縁はあるが今は曇りがち".to_string(),
                            "言葉足らずが誤解を招く".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "長引き気味。無理をすれば悪化".to_string(),
                            "小さな不調が続く。休め".to_string(),
                            "回復は遅い。焦るな".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "小さい障りあり。急ぐな".to_string(),
                            "条件をよく確かめないと損する".to_string(),
                            "時期を少し遅らせよ".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "小さな障りで止まりやすい".to_string(),
                            "話は出ても進みにくい".to_string(),
                            "焦れば壊れる。様子を見よ".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "半凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "半ば障りに遮られる。望みは遠い".to_string(),
                            "叶う見込み薄し。引き際を考えよ".to_string(),
                            "邪魔が多く今は進むな".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来ない可能性が高い".to_string(),
                            "音信はあるが来訪は遠い".to_string(),
                            "半ば諦めるが賢明".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出ない可能性が高い。諦めも必要".to_string(),
                            "人の手に渡り戻り難い".to_string(),
                            "出ても半ば傷んでいるであろう".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "障りが多い。延期が無難".to_string(),
                            "行くなら覚悟が要る。無理するな".to_string(),
                            "道中の難を覚悟せよ".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "損の方が多い。手を出すな".to_string(),
                            "半ば騙されやすい。契約は見直せ".to_string(),
                            "利は遠い。守りを固めよ".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "落ちる恐れが強い。猛省せよ".to_string(),
                            "努力が空回りする。助言を求めよ".to_string(),
                            "このままでは実らない".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "すれ違いが深まる。距離を置け".to_string(),
                            "縁は曇り切っている。今は退け".to_string(),
                            "思いが空回りする時期".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "悪化の恐れ。医師を変えるも手".to_string(),
                            "半ば重い。用心に用心を重ねよ".to_string(),
                            "回復は遠い。養生に専念せよ".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "動けば障りが多い。今は留まれ".to_string(),
                            "悪い条件に当たりやすい。断れ".to_string(),
                            "時期が悪い。先延ばしにせよ".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "半ば壊れかけている。無理は禁物".to_string(),
                            "まとまる見込みは薄い".to_string(),
                            "話が進んでも障りが出る".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "末凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "初め良く見えても末に叶わない".to_string(),
                            "望みは末に遠のく。今は進むな".to_string(),
                            "叶う兆しは末に消える。用心せよ".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "末まで待てど来ない恐れ".to_string(),
                            "音信はあれど来訪は末に絶える".to_string(),
                            "来る話が流れる恐れあり".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "末まで出ない可能性が高い".to_string(),
                            "出る話が途中で消える。諦めよ".to_string(),
                            "見つかる見込みは末に絶たれる".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "帰路に障りあり。計画は見送れ".to_string(),
                            "末に難が待つ旅。今は行くな".to_string(),
                            "初め順調でも末に崩れる".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "初めの儲け話は末に損へ転ぶ".to_string(),
                            "末に資金が詰まる。用心せよ".to_string(),
                            "利は末に消える。契約を急ぐな".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "末に落ちる恐れ。気を抜くな".to_string(),
                            "詰めの甘さが末に祟る".to_string(),
                            "今のやり方では末に実らない".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "末にすれ違う。深追いはするな".to_string(),
                            "初めの熱は末に冷める恐れ".to_string(),
                            "縁は末に途切れやすい".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "末に重くなる恐れ。早めの対処を".to_string(),
                            "長引き末に悪化する兆し".to_string(),
                            "油断が末に祟る。養生せよ".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "末に障りが出る。今は動くな".to_string(),
                            "良い話が末に流れる恐れ".to_string(),
                            "移った先で難が出やすい".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "末に破談の恐れ。慎重に進めよ".to_string(),
                            "まとまりかけても末に崩れる".to_string(),
                            "話は末に流れる。時を改めよ".to_string(),
                        ),
                    ),
                ]),
            ),
            (
                "大凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶わない。今は全てを止めよ".to_string(),
                            "望むだけ傷が深くなる。諦めよ".to_string(),
                            "望んでも障りばかり。時を待て".to_string(),
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来ない。待ち続けるな".to_string(),
                            "音信絶え来訪なし".to_string(),
                            "来ない。期待を持つな".to_string(),
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出ない。二度と戻らないと思え".to_string(),
                            "出ない。諦めて次へ進め".to_string(),
                            "人の手に渡り既に遠くにある".to_string(),
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "絶対に控えよ。災いが待つ".to_string(),
                            "行けば難に遭う。今は旅立つな".to_string(),
                            "全ての旅は見送るが身のため".to_string(),
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "大損の恐れ。一切の取引を止めよ".to_string(),
                            "手を出せば破綻しかねない".to_string(),
                            "誘いは全て罠と思え。断れ".to_string(),
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "全く実らない。休んで立て直せ".to_string(),
                            "落ちる。無理をすれば心身を壊す".to_string(),
                            "勉強どころではない。休息が先".to_string(),
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "縁は無い。一人で静かに過ごせ".to_string(),
                            "近づけば傷つく。離れるが良い".to_string(),
                            "思いは災いを呼ぶ。忘れる努力を".to_string(),
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "重くなる恐れ。直ちに医師の元へ".to_string(),
                            "命に関わる恐れ。用心せよ".to_string(),
                            "長く重い。周囲の助けを借りよ".to_string(),
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "絶対に動くな。今の場所が安全".to_string(),
                            "移れば災いが付いて来る".to_string(),
                            "話は全て断れ。時期が最悪".to_string(),
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "破談が身のため。今は話を出すな".to_string(),
                            "結べば不幸を招く縁。避けよ".to_string(),
                            "まとまる見込みなし。時を待て".to_string(),
                        ),
                    ),
                ]),
            ),
        ])
    })
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Fortune {
    pub number: i64,
    pub rank: String,
    pub waka: (String, String),
    pub summary: String,
    pub items: Vec<(String, String)>,
    pub format: String,
}
impl std::fmt::Display for Fortune {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Fortune(")?;
        write!(__f, "number={}", self.number)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "rank='{}'",
            self.rank.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "waka={:?}", self.waka)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "summary='{}'",
            self.summary.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "items={:?}", self.items)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "format='{}'",
            self.format.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl Fortune {
    pub fn __xlate_placeholder() -> Self {
        Self {
            number: 0i64,
            rank: String::new(),
            waka: (String::new(), String::new()),
            summary: String::new(),
            items: Vec::new(),
            format: String::new(),
        }
    }
    pub fn new(
        number: i64,
        rank: String,
        waka: (String, String),
        summary: String,
        items: Vec<(String, String)>,
        format: String,
    ) -> Self {
        Self {
            number,
            rank,
            waka,
            summary,
            items,
            format,
        }
    }
    pub fn to_dict(&self) -> Value {
        serde_json::Value::Object(
            vec![
                (
                    ("number").to_string(),
                    serde_json::to_value(&(self.number)).unwrap(),
                ),
                (
                    ("rank").to_string(),
                    serde_json::to_value(&(self.rank)).unwrap(),
                ),
                (
                    ("waka").to_string(),
                    serde_json::to_value(
                        &({
                            let __t = (self.waka);
                            vec![__t.0.clone(), __t.1.clone()].into_iter()
                        }
                        .collect::<Vec<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("summary").to_string(),
                    serde_json::to_value(&(self.summary)).unwrap(),
                ),
                (
                    ("items").to_string(),
                    serde_json::to_value(
                        &(self
                            .items
                            .iter()
                            .filter_map(|__comp_item| {
                                let (name, text) = __comp_item.clone();
                                Some(vec![
                                    serde_json::to_value(&(name)).unwrap(),
                                    serde_json::to_value(&(text)).unwrap(),
                                ])
                            })
                            .collect::<Vec<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("format").to_string(),
                    serde_json::to_value(&(self.format)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn from_dict(raw: &Value) -> Fortune {
        let mut fmt = __str_of(&{
            let __v = (__get(&raw, "format")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::String(("normal").to_string())
            }
        });
        if !__data_FORMATS().contains(&(fmt)) {
            fmt = "normal".to_string();
        }
        cls()
    }
}

pub fn _weighted_pick(rng: __XlateRandom, options: Vec<String>, weights: Vec<i64>) -> String {
    let mut roll = rng.randint(1, weights.iter().cloned().sum::<i64>());
    let mut cumulative = 0;
    for (option, weight) in options
        .iter()
        .zip(weights.iter())
        .map(|(__a, __b)| (__a.clone(), __b.clone()))
        .collect::<Vec<_>>()
    {
        cumulative += weight;
        if roll <= cumulative {
            return option;
        }
    }
    __xlate_index(&options, -1 as i64)
}

pub fn pick_format(rng: __XlateRandom) -> String {
    _weighted_pick(rng, __data_FORMATS(), __data_FORMAT_WEIGHTS())
}

pub fn pick_rank(rng: __XlateRandom, fmt: String) -> String {
    let mut weights = FORMAT_RANK_WEIGHTS
        .get(&fmt)
        .cloned()
        .unwrap_or(__data_RANK_WEIGHTS());
    _weighted_pick(rng, __data_RANKS(), weights)
}

pub fn draw_fortune(rng: __XlateRandom) -> Fortune {
    let mut fmt = pick_format(rng);
    let mut rank = pick_rank(rng, fmt);
    let mut number = rng.randint(1, 100);
    let mut waka = __xlate_index(
        &__data_WAKA()
            .get(&rank)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
            .clone(),
        rng.randrange(
            0,
            ((__data_WAKA()
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone())
            .len() as i64),
            1,
        ) as i64,
    );
    let mut summary = __xlate_index(
        &__data_SUMMARIES()
            .get(&rank)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
            .clone(),
        rng.randrange(
            0,
            ((__data_SUMMARIES()
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone())
            .len() as i64),
            1,
        ) as i64,
    );
    let mut pools = __data_ITEM_FORTUNES()
        .get(&rank)
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
        .clone();
    let mut items = __data_ITEMS()
        .iter()
        .cloned()
        .map(|name| {
            (
                name.clone(),
                __xlate_index(
                    &pools
                        .get(&name)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name)))
                        .clone(),
                    rng.randrange(
                        0,
                        ((pools
                            .get(&name)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name)))
                            .clone())
                        .len() as i64),
                        1,
                    ) as i64,
                ),
            )
        })
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    Fortune::new(number, rank, waka, summary, items, fmt)
}

pub fn seeded_rng(guild_id: i64, user_id: i64, day: String) -> __XlateRandom {
    random.Random(format!("omikuji-v1:{}:{}:{}", guild_id, user_id, day))
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FORMAT_RANK_WEIGHTS: HashMap<String, Vec<i64>> = HashMap::from([
            ("normal".to_string(), __data_RANK_WEIGHTS()),
            (
                "luxury".to_string(),
                (22, 22, 18, 22, 5, 6, 2, 2, 1, 0, 0, 0),
            ),
            (
                "spicy".to_string(),
                (4, 8, 10, 16, 8, 12, 6, 16, 7, 5, 4, 4),
            ),
            (
                "gaming".to_string(),
                (18, 20, 16, 22, 6, 8, 3, 4, 1, 1, 0, 1),
            ),
        ]);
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
