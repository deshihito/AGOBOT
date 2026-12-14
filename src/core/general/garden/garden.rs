//! 植物栽培の中核（種類定義・成長計算・保存）。
//!
//! パン経済のような売買は一切なく、植えるのも収穫も無料の「純粋な育成枠」。
//! 成長は実時間の経過で進むが、バックグラウンドタスクは持たず、参照・操作の
//! たびに「前回確定した時刻からの経過」で遅延計算する（Pi の負荷配慮）。
//! 放置しても植物は枯れない（成長が止まるだけ）。
//!
//! 成長計算はすべて時刻（UNIX秒）を引数に取る純粋関数で、単体テストから
//! 時刻を注入できる。保存は data/garden.json（環境変数 GARDEN_DATA_PATH で
//! 変更可）に、メモリ主体＋バッチフラッシュ＋原子差し替え（items と同じ流儀）。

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
fn __xlate_parse_float(s: &str) -> f64 {
    match s.trim().parse::<f64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise(
            "ValueError",
            format!("could not convert string to float: '{}'", s),
        ),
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

// import copy (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import threading (mapped)

// import time (mapped)

// import dataclasses (mapped)

// import pathlib (mapped)

// typing import (Any, Callable) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.garden.garden"))
}

pub const POT_COUNT: i64 = 3;

pub fn __data_WATER_BOOST_SECONDS() -> i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *DATA.get_or_init(|| 2 * 3600)
}

pub fn __data_WATER_COOLDOWN_SECONDS() -> i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *DATA.get_or_init(|| 4 * 3600)
}

pub fn __data_PRUNE_COOLDOWN_SECONDS() -> i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    *DATA.get_or_init(|| 24 * 3600)
}

pub const PRUNE_FORM_POINTS: f64 = 10.0;

pub const WATER_FORM_POINTS: f64 = 2.0;

pub const FORM_PASSIVE_PER_DAY: f64 = 1.0;

pub fn __data_SPECIES() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("grass").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (("name").to_string(), serde_json::to_value(&("草")).unwrap()),
                            (
                                ("mature_seconds").to_string(),
                                serde_json::to_value(&(12 * 3600)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("tree").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (("name").to_string(), serde_json::to_value(&("木")).unwrap()),
                            (
                                ("mature_seconds").to_string(),
                                serde_json::to_value(&(4 * 24 * 3600)).unwrap(),
                            ),
                            (
                                ("fruit_cycle_seconds").to_string(),
                                serde_json::to_value(&(24 * 3600)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("bonsai").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("name").to_string(),
                                serde_json::to_value(&("盆栽")).unwrap(),
                            ),
                            (
                                ("mature_seconds").to_string(),
                                serde_json::to_value(&(7 * 24 * 3600)).unwrap(),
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
    })
}

pub const STAGE_SEED: &str = "seed";

pub const STAGE_SPROUT: &str = "sprout";

pub const STAGE_GROWING: &str = "growing";

pub const STAGE_MATURE: &str = "mature";

pub fn __data__STAGE_THRESHOLDS() -> &'static Vec<(f64, String)> {
    static DATA: std::sync::OnceLock<Vec<(f64, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            (0.45, STAGE_GROWING.to_string()),
            (0.12, STAGE_SPROUT.to_string()),
            (0.0, STAGE_SEED.to_string()),
        )
    })
}

pub fn __data__STAGE_LABELS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    (STAGE_SEED).to_string(),
                    serde_json::to_value(&("種")).unwrap(),
                ),
                (
                    (STAGE_SPROUT).to_string(),
                    serde_json::to_value(&("芽")).unwrap(),
                ),
                (
                    (STAGE_GROWING).to_string(),
                    serde_json::to_value(&("成長中")).unwrap(),
                ),
                (
                    (STAGE_MATURE).to_string(),
                    serde_json::to_value(&("成熟")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub fn __data_BONSAI_TRAITS() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            "直幹".to_string(),
            "斜幹".to_string(),
            "曲幹".to_string(),
            "懸崖".to_string(),
        )
    })
}

pub fn __data_BONSAI_FORM_BANDS() -> &'static Vec<(f64, String)> {
    static DATA: std::sync::OnceLock<Vec<(f64, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            (100.0, "国宝級".to_string()),
            (60.0, "逸品".to_string()),
            (30.0, "名品".to_string()),
            (10.0, "佳作".to_string()),
            (0.0, "若木".to_string()),
        )
    })
}

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub const _RECORD_KEYS: (&str, &str, &str, &str, &str) = (
    "grass_harvests",
    "tree_fruits",
    "waterings",
    "prunings",
    "planted",
);

pub fn new_plant(species_id: String, now: i64, mut rng: Option<__XlateRandom>) -> Value {
    if __xlate_value_compare(
        "not-in",
        &serde_json::to_value(&(species_id)).unwrap(),
        &__data_SPECIES(),
    ) {
        __xlate_raise(
            "ValueError",
            format!("{}", format!("unknown species: {}", species_id)),
        );
    }
    rng = Some({
        let __v = (rng).clone();
        if (__v).as_ref().is_some_and(|__x| true) {
            __v.unwrap()
        } else {
            __XlateRandom::new_unseeded()
        }
    });
    serde_json::Value::Object(
        vec![
            (
                ("species").to_string(),
                serde_json::to_value(&(species_id)).unwrap(),
            ),
            (
                ("planted_at").to_string(),
                serde_json::to_value(&((now) as i64)).unwrap(),
            ),
            (
                ("growth").to_string(),
                serde_json::to_value(&(0.0)).unwrap(),
            ),
            (
                ("updated_at").to_string(),
                serde_json::to_value(&((now) as i64)).unwrap(),
            ),
            (
                ("last_watered_at").to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
            (
                ("matured_at").to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
            (
                ("fruit_ready_at").to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
            (
                ("trait").to_string(),
                serde_json::to_value(
                    &(if species_id.as_str() == "bonsai" {
                        serde_json::to_value(
                            &(rng.clone().unwrap().choice(&__data_BONSAI_TRAITS())),
                        )
                        .unwrap()
                    } else {
                        {
                            let _ = (());
                            serde_json::Value::Null
                        }
                    }),
                )
                .unwrap(),
            ),
            (("form").to_string(), serde_json::to_value(&(0.0)).unwrap()),
            (
                ("last_prune_at").to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn mature_seconds(plant: &Value) -> f64 {
    __xlate_val_to_f64(
        &((__data_SPECIES())
            .get(
                ((plant)
                    .get("species")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (plant)
                            .get("species")
                            .unwrap_or_else(|| __xlate_raise(
                                "KeyError",
                                format!("'{}'", "species")
                            ))
                            .clone()
                    ),
                )
            })
            .clone())
        .get("mature_seconds")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "mature_seconds")))
        .clone(),
    )
}

pub fn effective_growth(plant: &Value, now: i64) -> f64 {
    let mut elapsed = std::cmp::max(
        0,
        ((now) as i64)
            - __xlate_val_to_i64(
                &(plant)
                    .get("updated_at")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "updated_at")))
                    .clone(),
            ),
    );
    __xlate_val_to_f64(
        &(plant)
            .get("growth")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "growth")))
            .clone(),
    ) + (elapsed as f64)
}

pub fn stage_of(plant: &Value, now: i64) -> String {
    let mut growth = effective_growth(plant, now);
    let mut cap = mature_seconds(plant);
    if growth >= cap {
        return STAGE_MATURE.to_string();
    }
    let mut ratio = if cap > 0.0 {
        __truediv(growth, cap)
    } else {
        1.0
    };
    for (threshold, stage) in __data__STAGE_THRESHOLDS() {
        if ratio >= threshold {
            return stage;
        }
    }
    STAGE_SEED.to_string()
}

pub fn stage_label(plant: &Value, now: i64) -> String {
    let mut stage = stage_of(plant, now);
    if stage.as_str() == STAGE_MATURE
        && __xlate_value_compare(
            "==",
            &(plant)
                .get("species")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
                .clone(),
            &serde_json::to_value(&("bonsai")).unwrap(),
        )
    {
        return "成木".to_string();
    }
    __str_of(
        &((__data__STAGE_LABELS())
            .get(stage.as_str())
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", stage.as_str())))
            .clone()),
    )
}

pub fn settle_plant(mut plant: &Value, mut now: i64) -> bool {
    let mut changed = false;
    now = ((now) as i64);
    let mut old_growth = __xlate_val_to_f64(
        &(plant)
            .get("growth")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "growth")))
            .clone(),
    );
    let mut old_updated = __xlate_val_to_i64(
        &(plant)
            .get("updated_at")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "updated_at")))
            .clone(),
    );
    let mut growth = old_growth + (std::cmp::max(0, now - old_updated) as f64);
    let mut cap = mature_seconds(plant);
    if __xlate_value_compare("is", &(__get(&plant, "matured_at")).clone(), &{
        let _ = (());
        serde_json::Value::Null
    }) && growth >= cap
    {
        if old_growth >= cap {
            plant["matured_at"] = serde_json::to_value(&(old_updated)).unwrap();
        } else {
            plant["matured_at"] =
                serde_json::to_value(&(old_updated + ((cap - old_growth) as i64))).unwrap();
        }
        changed = true;
        if __xlate_value_compare(
            "==",
            &(plant)
                .get("species")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
                .clone(),
            &serde_json::to_value(&("tree")).unwrap(),
        ) && __xlate_value_compare("is", &(__get(&plant, "fruit_ready_at")).clone(), &{
            let _ = (());
            serde_json::Value::Null
        }) {
            plant["fruit_ready_at"] = serde_json::to_value(
                &((plant)
                    .get("matured_at")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "matured_at")))
                    .clone()),
            )
            .unwrap();
        }
    }
    if growth != old_growth || old_updated != now {
        plant["growth"] = serde_json::to_value(&(growth)).unwrap();
        plant["updated_at"] = serde_json::to_value(&(now)).unwrap();
        changed = true;
    }
    changed
}

pub fn seconds_to_next_stage(plant: &Value, now: i64) -> Option<i64> {
    let mut growth = effective_growth(plant, now);
    let mut cap = mature_seconds(plant);
    if growth >= cap {
        return { None };
    }
    let mut ratio = if cap > 0.0 {
        __truediv(growth, cap)
    } else {
        1.0
    };
    for threshold in {
        let __t = ((0.12, 0.45, 1.0));
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
    } {
        if ratio < threshold {
            return Some(std::cmp::max(0, ((threshold * cap - growth) as i64)));
        }
    }
    {
        None
    }
}

pub fn can_water(plant: &Value, now: i64) -> bool {
    let mut last = __get(&plant, "last_watered_at");
    if __xlate_value_compare("is-not", &(last).clone(), &{
        let _ = (());
        serde_json::Value::Null
    }) && ((now) as i64) - __xlate_val_to_i64(last) < __data_WATER_COOLDOWN_SECONDS()
    {
        return false;
    }
    if stage_of(plant, now).as_str() == STAGE_MATURE
        && __xlate_value_compare(
            "!=",
            &(plant)
                .get("species")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
                .clone(),
            &serde_json::to_value(&("bonsai")).unwrap(),
        )
    {
        return false;
    }
    true
}

pub fn water_cooldown_left(plant: &Value, now: i64) -> i64 {
    let mut last = __get(&plant, "last_watered_at");
    if __xlate_value_compare("is", &(last).clone(), &{
        let _ = (());
        serde_json::Value::Null
    }) {
        return 0;
    }
    std::cmp::max(
        0,
        __data_WATER_COOLDOWN_SECONDS() - (((now) as i64) - __xlate_val_to_i64(last)),
    )
}

pub fn apply_water(mut plant: &Value, now: i64) -> bool {
    if !(can_water(plant, now)) {
        return false;
    }
    let mut was_mature = stage_of(plant, now).as_str() == STAGE_MATURE;
    settle_plant(plant, now);
    plant["growth"] = serde_json::to_value(
        &(__xlate_val_to_f64(
            &(plant)
                .get("growth")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "growth")))
                .clone(),
        ) + (__data_WATER_BOOST_SECONDS() as f64)),
    )
    .unwrap();
    plant["last_watered_at"] = serde_json::to_value(&((now) as i64)).unwrap();
    if __xlate_value_compare(
        "==",
        &(plant)
            .get("species")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
            .clone(),
        &serde_json::to_value(&("bonsai")).unwrap(),
    ) && was_mature
    {
        plant["form"] = serde_json::to_value(
            &(__xlate_val_to_f64(
                &(plant)
                    .get("form")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "form")))
                    .clone(),
            ) + WATER_FORM_POINTS),
        )
        .unwrap();
    }
    settle_plant(plant, now);
    true
}

pub fn form_points(plant: &Value, now: i64) -> f64 {
    if __xlate_value_compare(
        "!=",
        &(plant)
            .get("species")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
            .clone(),
        &serde_json::to_value(&("bonsai")).unwrap(),
    ) {
        return 0.0;
    }
    let mut points = __xlate_val_to_f64(
        &(plant)
            .get("form")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "form")))
            .clone(),
    );
    let mut growth = effective_growth(plant, now);
    let mut beyond = growth - mature_seconds(plant);
    if beyond > 0.0 {
        points += __truediv(beyond, 86400.0) * FORM_PASSIVE_PER_DAY;
    }
    points
}

pub fn form_band(points: f64) -> (String, Option<f64>) {
    for (index, (threshold, label)) in __data_BONSAI_FORM_BANDS()
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        if points >= threshold {
            if index == 0 {
                return (label, { None });
            }
            return (
                label,
                Some((__xlate_index(&__data_BONSAI_FORM_BANDS(), index - 1 as i64)).0 - points),
            );
        }
    }
    (
        (__xlate_index(&__data_BONSAI_FORM_BANDS(), -1 as i64)).1,
        Some((__xlate_index(&__data_BONSAI_FORM_BANDS(), -2 as i64)).0 - points),
    )
}

pub fn can_prune(plant: &Value, now: i64) -> bool {
    if __xlate_value_compare(
        "!=",
        &(plant)
            .get("species")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
            .clone(),
        &serde_json::to_value(&("bonsai")).unwrap(),
    ) {
        return false;
    }
    if stage_of(plant, now).as_str() != STAGE_MATURE {
        return false;
    }
    let mut last = __get(&plant, "last_prune_at");
    __xlate_value_compare("is", &(last).clone(), &{
        let _ = (());
        serde_json::Value::Null
    }) || ((now) as i64) - __xlate_val_to_i64(last) >= __data_PRUNE_COOLDOWN_SECONDS()
}

pub fn prune_cooldown_left(plant: &Value, now: i64) -> i64 {
    let mut last = __get(&plant, "last_prune_at");
    if __xlate_value_compare("is", &(last).clone(), &{
        let _ = (());
        serde_json::Value::Null
    }) {
        return 0;
    }
    std::cmp::max(
        0,
        __data_PRUNE_COOLDOWN_SECONDS() - (((now) as i64) - __xlate_val_to_i64(last)),
    )
}

pub fn apply_prune(mut plant: &Value, now: i64) -> bool {
    if !(can_prune(plant, now)) {
        return false;
    }
    settle_plant(plant, now);
    plant["form"] = serde_json::to_value(
        &(__xlate_val_to_f64(
            &(plant)
                .get("form")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "form")))
                .clone(),
        ) + PRUNE_FORM_POINTS),
    )
    .unwrap();
    plant["last_prune_at"] = serde_json::to_value(&((now) as i64)).unwrap();
    true
}

pub fn _implied_matured_at(plant: &Value, now: i64) -> Option<i64> {
    if __xlate_value_compare("is-not", &(__get(&plant, "matured_at")).clone(), &{
        let _ = (());
        serde_json::Value::Null
    }) {
        return Some(__xlate_val_to_i64(
            &(plant)
                .get("matured_at")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "matured_at")))
                .clone(),
        ));
    }
    let mut cap = mature_seconds(plant);
    if effective_growth(plant, now) < cap {
        return { None };
    }
    let mut growth = __xlate_val_to_f64(
        &(plant)
            .get("growth")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "growth")))
            .clone(),
    );
    let mut updated = __xlate_val_to_i64(
        &(plant)
            .get("updated_at")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "updated_at")))
            .clone(),
    );
    if growth >= cap {
        return Some(updated);
    }
    Some(updated + ((cap - growth) as i64))
}

pub fn _fruit_ready_at(plant: &Value, now: i64) -> Option<i64> {
    if __xlate_value_compare("is-not", &(__get(&plant, "fruit_ready_at")).clone(), &{
        let _ = (());
        serde_json::Value::Null
    }) {
        return Some(__xlate_val_to_i64(
            &(plant)
                .get("fruit_ready_at")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "fruit_ready_at")))
                .clone(),
        ));
    }
    _implied_matured_at(plant, now)
}

pub fn fruit_ready(plant: &Value, now: i64) -> bool {
    if __xlate_value_compare(
        "!=",
        &(plant)
            .get("species")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
            .clone(),
        &serde_json::to_value(&("tree")).unwrap(),
    ) {
        return false;
    }
    let mut ready_at = _fruit_ready_at(plant, now);
    ready_at.is_some() && ((now) as i64) >= ready_at.unwrap()
}

pub fn fruit_in_seconds(plant: &Value, now: i64) -> Option<i64> {
    if __xlate_value_compare(
        "!=",
        &(plant)
            .get("species")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
            .clone(),
        &serde_json::to_value(&("tree")).unwrap(),
    ) || fruit_ready(plant, now)
    {
        return { None };
    }
    let mut ready_at = _fruit_ready_at(plant, now);
    if ready_at.is_none() {
        return { None };
    }
    Some(std::cmp::max(0, ready_at.unwrap() - ((now) as i64)))
}

pub fn apply_pick_fruit(mut plant: &Value, now: i64) -> bool {
    settle_plant(plant, now);
    if !(fruit_ready(plant, now)) {
        return false;
    }
    let mut cycle = __xlate_val_to_i64(
        &((__data_SPECIES())
            .get("tree")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "tree")))
            .clone())
        .get("fruit_cycle_seconds")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "fruit_cycle_seconds")))
        .clone(),
    );
    plant["fruit_ready_at"] = serde_json::to_value(&(((now) as i64) + cycle)).unwrap();
    true
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PlantStatus {
    pub species: String,
    pub species_name: String,
    pub stage: String,
    pub stage_label: String,
    pub seconds_to_next_stage: Option<i64>,
    pub can_water: bool,
    pub water_cooldown_left: i64,
    pub fruit_ready: bool,
    pub fruit_in_seconds: Option<i64>,
    pub form_points: f64,
    pub form_band: Option<String>,
    pub points_to_next_band: Option<f64>,
    pub can_prune: bool,
    pub prune_cooldown_left: i64,
    pub r#trait: Option<String>,
}
impl std::fmt::Display for PlantStatus {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "PlantStatus(")?;
        write!(
            __f,
            "species='{}'",
            self.species.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "species_name='{}'",
            self.species_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "stage='{}'",
            self.stage.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "stage_label='{}'",
            self.stage_label.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "seconds_to_next_stage={:?}",
            self.seconds_to_next_stage
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "can_water={}",
            if self.can_water { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "water_cooldown_left={}", self.water_cooldown_left)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "fruit_ready={}",
            if self.fruit_ready { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "fruit_in_seconds={:?}", self.fruit_in_seconds)?;
        write!(__f, ", ")?;
        write!(__f, "form_points={}", __xlate_fmt_f64(self.form_points))?;
        write!(__f, ", ")?;
        write!(__f, "form_band={:?}", self.form_band)?;
        write!(__f, ", ")?;
        write!(__f, "points_to_next_band={:?}", self.points_to_next_band)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "can_prune={}",
            if self.can_prune { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "prune_cooldown_left={}", self.prune_cooldown_left)?;
        write!(__f, ", ")?;
        write!(__f, "trait={:?}", self.r#trait)?;
        write!(__f, ")")
    }
}
impl PlantStatus {
    pub fn __xlate_placeholder() -> Self {
        Self {
            species: String::new(),
            species_name: String::new(),
            stage: String::new(),
            stage_label: String::new(),
            seconds_to_next_stage: None,
            can_water: false,
            water_cooldown_left: 0i64,
            fruit_ready: false,
            fruit_in_seconds: None,
            form_points: 0.0f64,
            form_band: None,
            points_to_next_band: None,
            can_prune: false,
            prune_cooldown_left: 0i64,
            r#trait: None,
        }
    }
    pub fn new(
        species: String,
        species_name: String,
        stage: String,
        stage_label: String,
        seconds_to_next_stage: Option<i64>,
        can_water: bool,
        water_cooldown_left: i64,
        fruit_ready: bool,
        fruit_in_seconds: Option<i64>,
        form_points: f64,
        form_band: Option<String>,
        points_to_next_band: Option<f64>,
        can_prune: bool,
        prune_cooldown_left: i64,
        r#trait: Option<String>,
    ) -> Self {
        Self {
            species,
            species_name,
            stage,
            stage_label,
            seconds_to_next_stage,
            can_water,
            water_cooldown_left,
            fruit_ready,
            fruit_in_seconds,
            form_points,
            form_band,
            points_to_next_band,
            can_prune,
            prune_cooldown_left,
            r#trait,
        }
    }
}

pub fn plant_status(plant: &Value, now: i64) -> PlantStatus {
    let mut species = (plant)
        .get("species")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "species")))
        .clone();
    let mut points = form_points(plant, now);
    let (mut band, mut to_next) =
        if __xlate_value_compare("==", &species, &serde_json::to_value(&("bonsai")).unwrap()) {
            {
                let __t = (form_band(points));
                (Some(__t.0), __t.1)
            }
        } else {
            {
                let __t = (((), ()));
                (
                    {
                        let _ = (__t.0);
                        None
                    },
                    {
                        let _ = (__t.1);
                        None
                    },
                )
            }
        };
    PlantStatus::new(
        __str_of(&(species)),
        __str_of(
            &(((__data_SPECIES())
                .get((species).as_str().unwrap_or(""))
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", species)))
                .clone())
            .get("name")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
            .clone()),
        ),
        stage_of(plant, now),
        stage_label(plant, now),
        seconds_to_next_stage(plant, now),
        can_water(plant, now),
        water_cooldown_left(plant, now),
        fruit_ready(plant, now),
        fruit_in_seconds(plant, now),
        points,
        band,
        to_next,
        can_prune(plant, now),
        prune_cooldown_left(plant, now),
        __get(&plant, "trait"),
    )
}

pub fn format_duration(mut seconds: &Value) -> String {
    seconds = __xlate_val_to_i64(seconds);
    if __xlate_value_compare(
        "<",
        &(seconds).clone(),
        &serde_json::to_value(&(60)).unwrap(),
    ) {
        return "まもなく".to_string();
    }
    if __xlate_value_compare(
        "<",
        &(seconds).clone(),
        &serde_json::to_value(&(3600)).unwrap(),
    ) {
        return format!(
            "約{}分",
            std::cmp::max(
                1,
                __xlate_round_f64(
                    __xlate_value_binop(
                        "/",
                        &(seconds).clone(),
                        &serde_json::to_value(&(60)).unwrap()
                    ),
                    None
                ) as i64
            )
        );
    }
    if __xlate_value_compare(
        "<",
        &(seconds).clone(),
        &serde_json::to_value(&(86400)).unwrap(),
    ) {
        let mut hours = __xlate_value_binop(
            "/",
            &(seconds).clone(),
            &serde_json::to_value(&(3600)).unwrap(),
        );
        return if __xlate_value_compare(">=", &hours, &serde_json::to_value(&(2)).unwrap()) {
            format!("約{}時間", __xlate_pyformat_value(&hours, ".0f"))
        } else {
            format!("約{}時間", __xlate_pyformat_value(&hours, ".1f"))
        };
    }
    let mut days = __xlate_value_binop(
        "/",
        &(seconds).clone(),
        &serde_json::to_value(&(86400)).unwrap(),
    );
    if __xlate_value_compare(">=", &days, &serde_json::to_value(&(2)).unwrap()) {
        format!("約{}日", __xlate_pyformat_value(&days, ".0f"))
    } else {
        format!("約{}日", __xlate_pyformat_value(&days, ".1f"))
    }
}

pub fn default_path() -> PathBuf {
    let mut r#override = {
        let __v = (std::env::var(&"GARDEN_DATA_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            "".to_string()
        }
    }
    .trim()
    .to_string();
    if !(r#override).is_empty() {
        return std::path::PathBuf::from(r#override);
    }
    crate::core::support::data_paths::data_path("garden.json".to_string())
}

pub fn _empty_records() -> HashMap<String, i64> {
    {
        let __t = (_RECORD_KEYS);
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
        ]
        .into_iter()
    }
    .map(|key| (key.to_string(), 0))
    .collect::<std::collections::HashMap<_, _>>()
}

pub fn _empty_user() -> Value {
    serde_json::Value::Object(
        vec![
            (
                ("pots").to_string(),
                serde_json::to_value(
                    &({
                        let __seq = (vec![()]);
                        let __n = (POT_COUNT).max(0) as usize;
                        __seq
                            .iter()
                            .cloned()
                            .cycle()
                            .take(__seq.len() * __n)
                            .collect::<Vec<_>>()
                    }),
                )
                .unwrap(),
            ),
            (
                ("records").to_string(),
                serde_json::to_value(&(_empty_records())).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _clean_plant(raw: &Value) -> Option<Value> {
    if !(raw.is_object()) {
        return { None };
    }
    let mut species = __get(&raw, "species");
    if __xlate_value_compare("not-in", &(species).clone(), &__data_SPECIES()) {
        return { None };
    }
    let mut plant: Value = serde_json::Value::Null;
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Option<Value>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                plant = serde_json::Value::Object(
                    vec![
                        (("species").to_string(), (species).clone()),
                        (
                            ("planted_at").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&raw, "planted_at")).clone();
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
                            ("growth").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_f64(&{
                                    let __v = (__get(&raw, "growth")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0.0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("updated_at").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_i64(&{
                                    let __v = (__get(&raw, "updated_at")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        {
                                            let __v = (__get(&raw, "planted_at")).clone();
                                            if __truthy(&(__v)) {
                                                (__v).clone()
                                            } else {
                                                serde_json::to_value(&(0)).unwrap()
                                            }
                                        }
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("last_watered_at").to_string(),
                            (__get(&raw, "last_watered_at")).clone(),
                        ),
                        (
                            ("matured_at").to_string(),
                            (__get(&raw, "matured_at")).clone(),
                        ),
                        (
                            ("fruit_ready_at").to_string(),
                            (__get(&raw, "fruit_ready_at")).clone(),
                        ),
                        (("trait").to_string(), serde_json::to_value(&(())).unwrap()),
                        (
                            ("form").to_string(),
                            serde_json::to_value(
                                &(__xlate_val_to_f64(&{
                                    let __v = (__get(&raw, "form")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0.0)).unwrap()
                                    }
                                })),
                            )
                            .unwrap(),
                        ),
                        (
                            ("last_prune_at").to_string(),
                            (__get(&raw, "last_prune_at")).clone(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                );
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
                            || -> Option<Option<Value>> {
                                return Some({ None });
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
    if __xlate_value_compare(
        "==",
        &(species).clone(),
        &serde_json::to_value(&("bonsai")).unwrap(),
    ) {
        plant["trait"] = serde_json::to_value(
            &(if __xlate_value_compare(
                "in",
                &(__get(&raw, "trait")).clone(),
                &serde_json::to_value(&(__data_BONSAI_TRAITS())).unwrap(),
            ) {
                (__get(&raw, "trait")).clone()
            } else {
                serde_json::to_value(&(__xlate_index(&__data_BONSAI_TRAITS(), 0 as i64))).unwrap()
            }),
        )
        .unwrap();
    }
    for key in {
        let __t = ((
            "last_watered_at".to_string(),
            "matured_at".to_string(),
            "fruit_ready_at".to_string(),
            "last_prune_at".to_string(),
        ));
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
    } {
        if __xlate_value_compare(
            "is-not",
            &(plant)
                .get(key.as_str())
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", key.as_str())))
                .clone(),
            &{
                let _ = (());
                serde_json::Value::Null
            },
        ) {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_5: Option<Option<Value>> = None;
                let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<Option<Value>> {
                        plant[key] = serde_json::to_value(
                            &(__xlate_val_to_i64(
                                &(plant)
                                    .get(key.as_str())
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", key.as_str()))
                                    })
                                    .clone(),
                            )),
                        )
                        .unwrap();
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
                            if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                let __h_res_7 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Option<Value>> {
                                        plant[key] = serde_json::to_value(&(())).unwrap();
                                        None
                                    }),
                                );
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
        }
    }
    Some(plant)
}

pub fn _clean_user(raw: &Value) -> Value {
    let mut user = _empty_user();
    if !(raw.is_object()) {
        return user;
    }
    let mut pots = __get(&raw, "pots");
    if (pots.is_array()) {
        let mut cleaned = __xlate_slice_vec(
            &pots.as_array().unwrap().clone(),
            None,
            Some(POT_COUNT as i64),
            None,
        )
        .iter()
        .map(|p| _clean_plant(&(*p)))
        .collect::<Vec<_>>();
        cleaned.extend({
            let __seq = (vec![()]);
            let __n = (POT_COUNT - ((cleaned).len() as i64)).max(0) as usize;
            __seq
                .iter()
                .cloned()
                .cycle()
                .take(__seq.len() * __n)
                .collect::<Vec<_>>()
        });
        user["pots"] = serde_json::to_value(&(cleaned)).unwrap();
    }
    let mut records = __get(&raw, "records");
    if (records.is_object()) {
        for key in {
            let __t = (_RECORD_KEYS);
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
            ]
            .into_iter()
        } {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_9: Option<Value> = None;
                let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_8 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                        (user)
                            .get("records")
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", "records"))
                            })
                            .clone()[key] = serde_json::to_value(
                            &(std::cmp::max(
                                0,
                                __xlate_val_to_i64(&{
                                    let __v = (__get(&records, key)).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::to_value(&(0)).unwrap()
                                    }
                                }),
                            )),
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
                            if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                let __h_res_11 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                        (user)
                                            .get("records")
                                            .unwrap_or_else(|| {
                                                __xlate_raise(
                                                    "KeyError",
                                                    format!("'{}'", "records"),
                                                )
                                            })
                                            .clone()[key] = serde_json::to_value(&(0)).unwrap();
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
                    return __v;
                }
            }
        }
    }
    user
}

pub fn _clean_state(raw: &Value) -> Value {
    let mut state: Value = serde_json::Value::Object(
        vec![
            (("version").to_string(), serde_json::to_value(&(1)).unwrap()),
            (
                ("users").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    if (raw.is_object())
        && ({
            let __v = &(__get(&raw, "users"));
            (__v.is_object())
        })
    {
        for (user_id, entry) in (raw)
            .get("users")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "users")))
            .clone()
            .as_object()
            .unwrap()
            .iter()
        {
            (state)
                .get("users")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "users")))
                .clone()[format!("{}", user_id)] =
                serde_json::to_value(&(_clean_user(entry))).unwrap();
        }
    }
    state
}

// UNIMPLEMENTED: class GardenStore: inheritance from DirtyFlushMixin is not supported in v1 (core/general/garden/garden.py:485:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _DEFAULT_PATH = default_path();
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
