//! 工房: /general のマネージャンルから使う加工機・合成・委託加工の入口。
//!
//! 本体は core/general/workshop/workshop.py（WorkshopStore: 加工機・委託・ストリーク）と
//! core/general/workshop/craft.py（レシピ・合成）。ここは Discord 側の表示と、AGO コイン
//! 残高の実移動（加工機の購入）だけを担う。コインの増減は必ず
//! cogs/wallet.py の安全な経路（CAS 更新 _change_balance と
//! transaction_history への記録）を通す（cogs/items.py と同じ組み立て）。
//! アイテムの実増減は ItemsCog が持つ ItemStore を共有して行う。
//!
//! 入口は新規スラッシュを作らず、/general パネルの action 経由
//! （general:workshop / general:machine_buy / general:workshop_claim /
//! general:craft）だけ。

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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(
    __f: F,
) -> Result<T, Box<dyn std::any::Any + Send>> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(__v)) => std::task::Poll::Ready(Ok(__v)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__payload)),
        }
    })
    .await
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct __XlateColor {
    pub value: i64,
}
impl __XlateColor {
    fn new(value: i64) -> Self {
        Self { value }
    }
    fn from_rgb(r: i64, g: i64, b: i64) -> Self {
        Self {
            value: (r << 16) + (g << 8) + b,
        }
    }
    fn teal() -> Self {
        Self::new(0x1abc9c)
    }
    fn dark_teal() -> Self {
        Self::new(0x11806a)
    }
    fn green() -> Self {
        Self::new(0x2ecc71)
    }
    fn dark_green() -> Self {
        Self::new(0x1f8b4c)
    }
    fn blue() -> Self {
        Self::new(0x3498db)
    }
    fn dark_blue() -> Self {
        Self::new(0x206694)
    }
    fn purple() -> Self {
        Self::new(0x9b59b6)
    }
    fn dark_purple() -> Self {
        Self::new(0x71368a)
    }
    fn magenta() -> Self {
        Self::new(0xe91e63)
    }
    fn dark_magenta() -> Self {
        Self::new(0xad1457)
    }
    fn gold() -> Self {
        Self::new(0xf1c40f)
    }
    fn dark_gold() -> Self {
        Self::new(0xc27c0e)
    }
    fn orange() -> Self {
        Self::new(0xe67e22)
    }
    fn dark_orange() -> Self {
        Self::new(0xa84300)
    }
    fn red() -> Self {
        Self::new(0xe74c3c)
    }
    fn dark_red() -> Self {
        Self::new(0x992d22)
    }
    fn lighter_grey() -> Self {
        Self::new(0x95a5a6)
    }
    fn dark_grey() -> Self {
        Self::new(0x607d8b)
    }
    fn light_grey() -> Self {
        Self::new(0x979c9f)
    }
    fn darker_grey() -> Self {
        Self::new(0x546e7a)
    }
    fn og_blurple() -> Self {
        Self::new(0x7289da)
    }
    fn blurple() -> Self {
        Self::new(0x5865f2)
    }
    fn greyple() -> Self {
        Self::new(0x99aab5)
    }
    fn dark_theme() -> Self {
        Self::new(0x1a1a1e)
    }
    fn fuchsia() -> Self {
        Self::new(0xeb459e)
    }
    fn yellow() -> Self {
        Self::new(0xfee75c)
    }
    fn brand_green() -> Self {
        Self::new(0x57f287)
    }
    fn brand_red() -> Self {
        Self::new(0xed4245)
    }
    fn pink() -> Self {
        Self::new(0xeb459e)
    }
    fn default() -> Self {
        Self::new(0)
    }
    fn random() -> Self {
        Self::new(0)
    }
}
impl std::fmt::Display for __XlateColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:06x}", self.value)
    }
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
    fn new(
        title: Option<String>,
        description: Option<String>,
        url: Option<String>,
        color: Option<i64>,
        timestamp: Option<String>,
    ) -> Self {
        Self {
            title,
            description,
            url,
            color,
            timestamp,
            footer: None,
            image: None,
            thumbnail: None,
            author: None,
            fields: Vec::new(),
        }
    }
    fn add_field(&mut self, name: String, value: String, inline: bool) -> Self {
        self.fields
            .push(serde_json::json!({ "inline": inline, "name": name, "value": value }));
        self.clone()
    }
    fn insert_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index).max(0) as usize
        } else {
            (index as usize).min(self.fields.len())
        };
        self.fields.insert(
            i,
            serde_json::json!({ "inline": inline, "name": name, "value": value }),
        );
        self.clone()
    }
    fn set_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        self.fields[i] = serde_json::json!({ "inline": inline, "name": name, "value": value });
        self.clone()
    }
    fn remove_field(&mut self, index: i64) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        if i < self.fields.len() {
            self.fields.remove(i);
        }
        self.clone()
    }
    fn clear_fields(&mut self) -> Self {
        self.fields.clear();
        self.clone()
    }
    fn set_footer(&mut self, text: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        if let Some(t) = text {
            m.insert("text".to_string(), serde_json::Value::String(t));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.footer = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn set_image(&mut self, url: String) -> Self {
        self.image = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_thumbnail(&mut self, url: String) -> Self {
        self.thumbnail = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_author(&mut self, name: String, url: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        m.insert("name".to_string(), serde_json::Value::String(name));
        if let Some(u) = url {
            m.insert("url".to_string(), serde_json::Value::String(u));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.author = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        if let Some(v) = &self.footer {
            m.insert("footer".to_string(), v.clone());
        }
        if let Some(v) = &self.image {
            m.insert("image".to_string(), v.clone());
        }
        if let Some(v) = &self.thumbnail {
            m.insert("thumbnail".to_string(), v.clone());
        }
        if let Some(v) = &self.author {
            m.insert("author".to_string(), v.clone());
        }
        if !self.fields.is_empty() {
            m.insert(
                "fields".to_string(),
                serde_json::Value::Array(self.fields.clone()),
            );
        }
        m.insert("flags".to_string(), serde_json::json!(0));
        if let Some(c) = self.color {
            m.insert("color".to_string(), serde_json::json!(c));
        }
        if let Some(t) = &self.timestamp {
            m.insert(
                "timestamp".to_string(),
                serde_json::Value::String(t.clone()),
            );
        }
        m.insert(
            "type".to_string(),
            serde_json::Value::String("rich".to_string()),
        );
        if let Some(d) = &self.description {
            if !d.is_empty() {
                m.insert(
                    "description".to_string(),
                    serde_json::Value::String(d.clone()),
                );
            }
        }
        if let Some(u) = &self.url {
            if !u.is_empty() {
                m.insert("url".to_string(), serde_json::Value::String(u.clone()));
            }
        }
        if let Some(t) = &self.title {
            if !t.is_empty() {
                m.insert("title".to_string(), serde_json::Value::String(t.clone()));
            }
        }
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
    fn new(
        label: String,
        value: String,
        description: Option<String>,
        emoji: Option<serde_json::Value>,
        default: bool,
    ) -> Self {
        Self {
            label,
            value,
            description,
            emoji,
            default,
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        m.insert(
            "label".to_string(),
            serde_json::Value::String(self.label.clone()),
        );
        m.insert(
            "value".to_string(),
            serde_json::Value::String(self.value.clone()),
        );
        m.insert("default".to_string(), serde_json::json!(self.default));
        if let Some(d) = &self.description {
            m.insert(
                "description".to_string(),
                serde_json::Value::String(d.clone()),
            );
        }
        if let Some(e) = &self.emoji {
            m.insert("emoji".to_string(), e.clone());
        }
        serde_json::Value::Object(m)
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
        Self {
            name: __s,
            id: None,
            animated: false,
        }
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
        __m.insert(
            "name".to_string(),
            serde_json::Value::String(self.name.clone()),
        );
        if self.animated {
            __m.insert("animated".to_string(), serde_json::json!(true));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_name(&self) -> String {
        self.name.clone()
    }
    pub fn set_name(&mut self, __v: String) {
        self.name = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.id
    }
    pub fn set_id(&mut self, __v: Option<i64>) {
        self.id = __v;
    }
    pub fn get_animated(&self) -> bool {
        self.animated
    }
    pub fn set_animated(&mut self, __v: bool) {
        self.animated = __v;
    }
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
    pub fn new(id: i64, kind: String) -> Self {
        Self { id, kind }
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(self.id));
        __m.insert(
            "type".to_string(),
            serde_json::Value::String(self.kind.clone()),
        );
        serde_json::Value::Object(__m)
    }
    pub fn get_id(&self) -> i64 {
        self.id
    }
    pub fn set_id(&mut self, __v: i64) {
        self.id = __v;
    }
    pub fn get_type(&self) -> String {
        self.kind.clone()
    }
    pub fn set_type(&mut self, __v: String) {
        self.kind = __v;
    }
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
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateButtonInner {
                style,
                label,
                disabled,
                custom_id,
                url,
                emoji,
                row,
                rendered_row: None,
                sku_id,
                id,
            },
        )))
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
                __m.insert(
                    "sku_id".to_string(),
                    serde_json::Value::String(__sku.to_string()),
                );
            }
        }
        if let Some(__label) = &__b.label {
            if !__label.is_empty() {
                __m.insert(
                    "label".to_string(),
                    serde_json::Value::String(__label.clone()),
                );
            }
        }
        if let Some(__cid) = &__b.custom_id {
            if !__cid.is_empty() {
                __m.insert(
                    "custom_id".to_string(),
                    serde_json::Value::String(__cid.clone()),
                );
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
    pub fn get_style(&self) -> i64 {
        self.0.borrow().style
    }
    pub fn set_style(&self, __v: i64) {
        self.0.borrow_mut().style = __v;
    }
    pub fn get_label(&self) -> Option<String> {
        self.0.borrow().label.clone()
    }
    pub fn set_label(&self, __v: Option<String>) {
        self.0.borrow_mut().label = __v;
    }
    pub fn get_disabled(&self) -> bool {
        self.0.borrow().disabled
    }
    pub fn set_disabled(&self, __v: bool) {
        self.0.borrow_mut().disabled = __v;
    }
    pub fn get_custom_id(&self) -> Option<String> {
        self.0.borrow().custom_id.clone()
    }
    pub fn set_custom_id(&self, __v: Option<String>) {
        self.0.borrow_mut().custom_id = __v;
    }
    pub fn get_url(&self) -> Option<String> {
        self.0.borrow().url.clone()
    }
    pub fn set_url(&self, __v: Option<String>) {
        self.0.borrow_mut().url = __v;
    }
    pub fn get_emoji(&self) -> Option<__XlatePartialEmoji> {
        self.0.borrow().emoji.clone()
    }
    pub fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) {
        self.0.borrow_mut().emoji = __v;
    }
    pub fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    pub fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    pub fn get_sku_id(&self) -> Option<i64> {
        self.0.borrow().sku_id
    }
    pub fn set_sku_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().sku_id = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    pub fn width(&self) -> i64 {
        1
    }
    pub fn get_width(&self) -> i64 {
        1
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Button(self)
    }
}
impl PartialEq for __XlateButton {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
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
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateSelectInner {
                type_value,
                custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
                placeholder,
                min_values,
                max_values,
                disabled,
                required,
                options,
                channel_types,
                default_values,
                row,
                rendered_row: None,
                values: Vec::new(),
                id,
            },
        )))
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __s = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(__s.type_value));
        __m.insert(
            "custom_id".to_string(),
            serde_json::Value::String(__s.custom_id.clone()),
        );
        __m.insert("min_values".to_string(), serde_json::json!(__s.min_values));
        __m.insert("max_values".to_string(), serde_json::json!(__s.max_values));
        __m.insert("disabled".to_string(), serde_json::json!(__s.disabled));
        __m.insert("required".to_string(), serde_json::json!(__s.required));
        if let Some(__id) = __s.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__s.placeholder {
            if !__ph.is_empty() {
                __m.insert(
                    "placeholder".to_string(),
                    serde_json::Value::String(__ph.clone()),
                );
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
                    __s.channel_types
                        .iter()
                        .map(|__t| serde_json::json!(__t))
                        .collect(),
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
    pub fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    pub fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    pub fn get_placeholder(&self) -> Option<String> {
        self.0.borrow().placeholder.clone()
    }
    pub fn set_placeholder(&self, __v: Option<String>) {
        self.0.borrow_mut().placeholder = __v;
    }
    pub fn get_min_values(&self) -> i64 {
        self.0.borrow().min_values
    }
    pub fn set_min_values(&self, __v: i64) {
        self.0.borrow_mut().min_values = __v;
    }
    pub fn get_max_values(&self) -> i64 {
        self.0.borrow().max_values
    }
    pub fn set_max_values(&self, __v: i64) {
        self.0.borrow_mut().max_values = __v;
    }
    pub fn get_disabled(&self) -> bool {
        self.0.borrow().disabled
    }
    pub fn set_disabled(&self, __v: bool) {
        self.0.borrow_mut().disabled = __v;
    }
    pub fn get_required(&self) -> bool {
        self.0.borrow().required
    }
    pub fn set_required(&self, __v: bool) {
        self.0.borrow_mut().required = __v;
    }
    pub fn get_options(&self) -> Vec<__XlateSelectOption> {
        self.0.borrow().options.clone()
    }
    pub fn set_options(&self, __v: Vec<__XlateSelectOption>) {
        self.0.borrow_mut().options = __v;
    }
    pub fn get_channel_types(&self) -> Vec<i64> {
        self.0.borrow().channel_types.clone()
    }
    pub fn set_channel_types(&self, __v: Vec<i64>) {
        self.0.borrow_mut().channel_types = __v;
    }
    pub fn get_default_values(&self) -> Vec<__XlateSelectDefaultValue> {
        self.0.borrow().default_values.clone()
    }
    pub fn set_default_values(&self, __v: Vec<__XlateSelectDefaultValue>) {
        self.0.borrow_mut().default_values = __v;
    }
    pub fn get_values(&self) -> Vec<String> {
        self.0.borrow().values.clone()
    }
    pub fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    pub fn set_row(&self, __v: Option<i64>) {
        self.0.borrow_mut().row = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Select(self)
    }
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
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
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
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateTextInputInner {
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
            },
        )))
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
        __m.insert(
            "custom_id".to_string(),
            serde_json::Value::String(__t.custom_id.clone()),
        );
        __m.insert("required".to_string(), serde_json::json!(__t.required));
        if let Some(__id) = __t.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__t.placeholder {
            if !__ph.is_empty() {
                __m.insert(
                    "placeholder".to_string(),
                    serde_json::Value::String(__ph.clone()),
                );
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
    pub fn get_label(&self) -> Option<String> {
        self.0.borrow().label.clone()
    }
    pub fn set_label(&self, __v: Option<String>) {
        self.0.borrow_mut().label = __v;
    }
    pub fn get_style(&self) -> i64 {
        self.0.borrow().style
    }
    pub fn set_style(&self, __v: i64) {
        self.0.borrow_mut().style = __v;
    }
    pub fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    pub fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    pub fn get_placeholder(&self) -> Option<String> {
        self.0.borrow().placeholder.clone()
    }
    pub fn set_placeholder(&self, __v: Option<String>) {
        self.0.borrow_mut().placeholder = __v;
    }
    pub fn get_default(&self) -> Option<String> {
        self.0.borrow().value.clone()
    }
    pub fn set_default(&self, __v: Option<String>) {
        self.0.borrow_mut().value = __v;
    }
    pub fn get_value(&self) -> Option<String> {
        self.0.borrow().value.clone()
    }
    pub fn get_required(&self) -> bool {
        self.0.borrow().required
    }
    pub fn set_required(&self, __v: bool) {
        self.0.borrow_mut().required = __v;
    }
    pub fn get_min_length(&self) -> Option<i64> {
        self.0.borrow().min_length
    }
    pub fn set_min_length(&self, __v: Option<i64>) {
        self.0.borrow_mut().min_length = __v;
    }
    pub fn get_max_length(&self) -> Option<i64> {
        self.0.borrow().max_length
    }
    pub fn set_max_length(&self, __v: Option<i64>) {
        self.0.borrow_mut().max_length = __v;
    }
    pub fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    pub fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::TextInput(self)
    }
}
impl PartialEq for __XlateTextInput {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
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
        __m.insert(
            "content".to_string(),
            serde_json::Value::String(__t.0.clone()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_content(&self) -> String {
        self.0.borrow().0.clone()
    }
    pub fn set_content(&self, __v: String) {
        self.0.borrow_mut().0 = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::TextDisplay(self)
    }
}
impl PartialEq for __XlateTextDisplay {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateTextDisplay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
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
        Self(std::rc::Rc::new(std::cell::RefCell::new((
            visible, spacing, id,
        ))))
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
    pub fn get_visible(&self) -> bool {
        self.0.borrow().0
    }
    pub fn set_visible(&self, __v: bool) {
        self.0.borrow_mut().0 = __v;
    }
    pub fn get_spacing(&self) -> i64 {
        self.0.borrow().1
    }
    pub fn set_spacing(&self, __v: i64) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().2
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().2 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Separator(self)
    }
}
impl PartialEq for __XlateSeparator {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateSeparator {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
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
        Self {
            media,
            description,
            spoiler,
        }
    }
    pub fn to_dict(&self) -> serde_json::Value {
        let mut __media = serde_json::Map::new();
        __media.insert(
            "url".to_string(),
            serde_json::Value::String(self.media.clone()),
        );
        let mut __m = serde_json::Map::new();
        __m.insert("media".to_string(), serde_json::Value::Object(__media));
        __m.insert("spoiler".to_string(), serde_json::json!(self.spoiler));
        if let Some(__d) = &self.description {
            __m.insert(
                "description".to_string(),
                serde_json::Value::String(__d.clone()),
            );
        }
        serde_json::Value::Object(__m)
    }
    pub fn get_media(&self) -> String {
        self.media.clone()
    }
    pub fn set_media(&mut self, __v: String) {
        self.media = __v;
    }
    pub fn get_description(&self) -> Option<String> {
        self.description.clone()
    }
    pub fn set_description(&mut self, __v: Option<String>) {
        self.description = __v;
    }
    pub fn get_spoiler(&self) -> bool {
        self.spoiler
    }
    pub fn set_spoiler(&mut self, __v: bool) {
        self.spoiler = __v;
    }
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
        self.0
            .borrow_mut()
            .0
            .push(__XlateMediaGalleryItem::new(media, description, spoiler));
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
    pub fn get_items(&self) -> Vec<__XlateMediaGalleryItem> {
        self.0.borrow().0.clone()
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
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
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::MediaGallery(self)
    }
}
impl PartialEq for __XlateMediaGallery {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<MediaGallery items={}>", self.0.borrow().0.len())
    }
}
#[derive(Clone)]
#[allow(dead_code)]
pub struct __XlateActionRow(std::rc::Rc<std::cell::RefCell<(Vec<__XlateUiItem>, Option<i64>)>>);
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
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().0.clone()
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
    pub fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(1));
        __m.insert(
            "components".to_string(),
            serde_json::Value::Array(__t.0.iter().map(|__c| __c.to_component_dict()).collect()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::ActionRow(self)
    }
}
impl PartialEq for __XlateActionRow {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateActionRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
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
        Self(std::rc::Rc::new(std::cell::RefCell::new((
            children, accent, spoiler, id,
        ))))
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
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().0.clone()
    }
    pub fn get_accent_colour(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn get_accent_color(&self) -> Option<i64> {
        self.0.borrow().1
    }
    pub fn set_accent_colour(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn set_accent_color(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    pub fn get_spoiler(&self) -> bool {
        self.0.borrow().2
    }
    pub fn set_spoiler(&self, __v: bool) {
        self.0.borrow_mut().2 = __v;
    }
    pub fn get_id(&self) -> Option<i64> {
        self.0.borrow().3
    }
    pub fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().3 = __v;
    }
    pub fn get_width(&self) -> i64 {
        5
    }
    pub fn width(&self) -> i64 {
        5
    }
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
            serde_json::Value::Array(__t.0.iter().map(|__c| __c.to_component_dict()).collect()),
        );
        if let Some(__id) = __t.3 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    pub fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Container(self)
    }
}
impl PartialEq for __XlateContainer {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateContainer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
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
    pub fn get_row(&self) -> Option<i64> {
        self.row()
    }
    pub fn get_width(&self) -> i64 {
        self.width()
    }
    pub fn get_value(&self) -> Option<String> {
        match self {
            __XlateUiItem::TextInput(__t) => __t.get_value(),
            _ => None,
        }
    }
    pub fn get_default(&self) -> Option<String> {
        self.get_value()
    }
    pub fn get_placeholder(&self) -> Option<String> {
        match self {
            __XlateUiItem::Select(__s) => __s.get_placeholder(),
            __XlateUiItem::TextInput(__t) => __t.get_placeholder(),
            _ => None,
        }
    }
    pub fn into_item(self) -> __XlateUiItem {
        self
    }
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
            "label" => matches!(self, __XlateUiItem::Button(_) | __XlateUiItem::TextInput(_)),
            "custom_id" => matches!(
                self,
                __XlateUiItem::Button(_) | __XlateUiItem::Select(_) | __XlateUiItem::TextInput(_)
            ),
            "placeholder" => matches!(self, __XlateUiItem::Select(_) | __XlateUiItem::TextInput(_)),
            "disabled" => matches!(self, __XlateUiItem::Button(_) | __XlateUiItem::Select(_)),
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
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateViewInner {
                timeout,
                children: Vec::new(),
                weights: [0; 5],
                layout,
                stopped: None,
                wait_started: false,
                id: __xlate_discord_auto_id(),
            },
        )))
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
    pub fn get_timeout(&self) -> Option<f64> {
        self.0.borrow().timeout
    }
    pub fn set_timeout(&self, __v: Option<f64>) {
        self.0.borrow_mut().timeout = __v;
    }
    pub fn get_id(&self) -> String {
        self.0.borrow().id.clone()
    }
    pub fn to_components(&self) -> serde_json::Value {
        let __v = self.0.borrow();
        if __v.layout {
            return serde_json::Value::Array(
                __v.children
                    .iter()
                    .map(|__c| __c.to_component_dict())
                    .collect(),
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
    pub fn is_finished(&self) -> bool {
        self.0.borrow().stopped.is_some()
    }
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
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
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
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateModalInner {
                title,
                custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
                timeout,
                children: Vec::new(),
                stopped: None,
                wait_started: false,
                id: __xlate_discord_auto_id(),
            },
        )))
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
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().children.clone()
    }
    pub fn get_title(&self) -> String {
        self.0.borrow().title.clone()
    }
    pub fn set_title(&self, __v: String) {
        self.0.borrow_mut().title = __v;
    }
    pub fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    pub fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    pub fn get_timeout(&self) -> Option<f64> {
        self.0.borrow().timeout
    }
    pub fn set_timeout(&self, __v: Option<f64>) {
        self.0.borrow_mut().timeout = __v;
    }
    pub fn get_id(&self) -> String {
        self.0.borrow().id.clone()
    }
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
    pub fn is_finished(&self) -> bool {
        self.0.borrow().stopped.is_some()
    }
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
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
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

// ===== discord.py Cog/Bot registration runtime (2.7.1 metadata) =====
#[derive(Clone, Debug)]
#[allow(dead_code)]
struct __XlateCog {
    meta: serde_json::Value,
}
#[allow(dead_code)]
impl __XlateCog {
    fn new(meta: serde_json::Value) -> Self {
        Self { meta }
    }
    fn placeholder() -> Self {
        Self {
            meta: serde_json::Value::Null,
        }
    }
    fn get_qualified_name(&self) -> String {
        self.meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
    fn get_description(&self) -> String {
        self.meta
            .get("description")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
}
impl PartialEq for __XlateCog {
    fn eq(&self, __other: &Self) -> bool {
        self.meta == __other.meta
    }
}
impl std::fmt::Display for __XlateCog {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Cog {}>", self.get_qualified_name())
    }
}
// Merge a base Cog's registration metadata with a subclass's own:
// qualified_name/description come from the subclass; prefix and
// app commands are inherited and overridden by name (keeping the
// base position, as discord.py collects them through the MRO);
// listeners accumulate base-first.
#[allow(dead_code)]
fn __xlate_cog_meta_merge(
    __base: serde_json::Value,
    __own: serde_json::Value,
) -> serde_json::Value {
    if __base.is_null() {
        return __own;
    }
    let __merge_named = |__key: &str| -> serde_json::Value {
        let mut __out: Vec<serde_json::Value> = Vec::new();
        if let Some(__arr) = __base.get(__key).and_then(|__v| __v.as_array()) {
            __out.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __own.get(__key).and_then(|__v| __v.as_array()) {
            for __item in __arr {
                let __name = __item
                    .get("name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default();
                if let Some(__pos) = __out.iter().position(|__e| {
                    __e.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        == __name
                }) {
                    __out[__pos] = __item.clone();
                } else {
                    __out.push(__item.clone());
                }
            }
        }
        serde_json::Value::Array(__out)
    };
    let mut __listeners: Vec<serde_json::Value> = Vec::new();
    if let Some(__arr) = __base.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    if let Some(__arr) = __own.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    let mut __m = serde_json::Map::new();
    __m.insert(
        "qualified_name".to_string(),
        __own
            .get("qualified_name")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert(
        "description".to_string(),
        __own
            .get("description")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert("commands".to_string(), __merge_named("commands"));
    __m.insert("app_commands".to_string(), __merge_named("app_commands"));
    __m.insert(
        "listeners".to_string(),
        serde_json::Value::Array(__listeners),
    );
    serde_json::Value::Object(__m)
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateCommandTree(std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>);
#[allow(dead_code)]
impl __XlateCommandTree {
    fn add_command(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __cmds = self.0.borrow_mut();
        if __cmds.iter().any(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__cmds);
            __xlate_raise(
                "CommandAlreadyRegistered",
                format!("Command '{}' already registered.", __name),
            );
        }
        __cmds.push(__meta);
    }
    fn remove_command(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __cmds = self.0.borrow_mut();
        if let Some(__pos) = __cmds.iter().position(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            Some(__cmds.remove(__pos))
        } else {
            None
        }
    }
    fn get_commands(&self) -> Vec<serde_json::Value> {
        self.0.borrow().clone()
    }
}
impl PartialEq for __XlateCommandTree {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<CommandTree commands={}>", self.0.borrow().len())
    }
}
#[allow(dead_code)]
struct __XlateBotInner {
    command_prefix: serde_json::Value,
    cogs: Vec<serde_json::Value>,
    commands: Vec<serde_json::Value>,
    app_commands: std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>,
    listeners: Vec<serde_json::Value>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateBot(std::rc::Rc<std::cell::RefCell<__XlateBotInner>>);
#[allow(dead_code)]
impl __XlateBot {
    fn new(command_prefix: serde_json::Value, help_command: bool) -> Self {
        let mut __commands: Vec<serde_json::Value> = Vec::new();
        if help_command {
            // discord.py's default help command, registered before
            // any cog command (oracle-measured metadata).
            let mut __m = serde_json::Map::new();
            __m.insert("name".to_string(), serde_json::json!("help"));
            __m.insert("aliases".to_string(), serde_json::json!([]));
            __m.insert("help".to_string(), serde_json::json!("Shows this message"));
            __m.insert("brief".to_string(), serde_json::Value::Null);
            __m.insert("description".to_string(), serde_json::json!(""));
            __m.insert("usage".to_string(), serde_json::Value::Null);
            __m.insert("hidden".to_string(), serde_json::json!(false));
            __m.insert("enabled".to_string(), serde_json::json!(true));
            __m.insert(
                "params".to_string(),
                serde_json::json!([{
                    "name": "command",
                    "annotation": "Optional[str]",
                    "required": false,
                    "has_default": true,
                    "default": null,
                }]),
            );
            __commands.push(serde_json::Value::Object(__m));
        }
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateBotInner {
            command_prefix,
            cogs: Vec::new(),
            commands: __commands,
            app_commands: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            listeners: Vec::new(),
        })))
    }
    fn placeholder() -> Self {
        Self::new(serde_json::Value::Null, false)
    }
    fn add_cog(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __b = self.0.borrow_mut();
        if __b.cogs.iter().any(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__b);
            __xlate_raise(
                "ClientException",
                format!("Cog named '{}' already loaded", __name),
            );
        }
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            __b.commands.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            __b.app_commands.borrow_mut().extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("listeners").and_then(|__v| __v.as_array()) {
            for __l in __arr {
                let mut __m = serde_json::Map::new();
                __m.insert("cog".to_string(), serde_json::Value::String(__name.clone()));
                __m.insert("event".to_string(), __l.clone());
                __b.listeners.push(serde_json::Value::Object(__m));
            }
        }
        __b.cogs.push(__meta);
    }
    fn remove_cog(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __b = self.0.borrow_mut();
        let __pos = __b.cogs.iter().position(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        })?;
        let __meta = __b.cogs.remove(__pos);
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.commands.retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.app_commands.borrow_mut().retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        __b.listeners.retain(|__l| {
            __l.get("cog")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                != __name
        });
        Some(__meta)
    }
    fn get_cog_meta(&self, __name: &str) -> Option<serde_json::Value> {
        self.0
            .borrow()
            .cogs
            .iter()
            .find(|__c| {
                __c.get("qualified_name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default()
                    == __name
            })
            .cloned()
    }
    fn get_cogs(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        for __c in &__b.cogs {
            let __name = __c
                .get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                .to_string();
            __m.insert(__name, __c.clone());
        }
        serde_json::Value::Object(__m)
    }
    fn get_command_prefix(&self) -> serde_json::Value {
        self.0.borrow().command_prefix.clone()
    }
    fn get_tree(&self) -> __XlateCommandTree {
        __XlateCommandTree(self.0.borrow().app_commands.clone())
    }
    fn registration_snapshot(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("command_prefix".to_string(), __b.command_prefix.clone());
        __m.insert(
            "cogs".to_string(),
            serde_json::Value::Array(
                __b.cogs
                    .iter()
                    .map(|__c| {
                        __c.get("qualified_name")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null)
                    })
                    .collect(),
            ),
        );
        __m.insert(
            "commands".to_string(),
            serde_json::Value::Array(__b.commands.clone()),
        );
        __m.insert(
            "app_commands".to_string(),
            serde_json::Value::Array(__b.app_commands.borrow().clone()),
        );
        __m.insert(
            "listeners".to_string(),
            serde_json::Value::Array(__b.listeners.clone()),
        );
        serde_json::Value::Object(__m)
    }
}
impl PartialEq for __XlateBot {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Bot cogs={}>", self.0.borrow().cogs.len())
    }
}
// Opaque transport values: only their identity as command
// callback parameters is modelled.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateContext;
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateInteraction;
impl std::fmt::Display for __XlateContext {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Context>")
    }
}
impl std::fmt::Display for __XlateInteraction {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Interaction>")
    }
}

// from __future__ import annotations (compile-time only)

pub use crate::core::support::emojis::SUCCESS;

// import asyncio (mapped)

// import io (mapped)

// import logging (mapped)

// import datetime (mapped)

// import discord (subset mapped)

// import discord.ext (subset mapped)

// project import `config` resolved via crate::

// project import `core.general` resolved via crate::

pub use crate::core::economy_image::PanelRow;
// UNIMPLEMENTED: project import `core.economy_image` has unresolved symbol(s): render_panel_png (core/general/workshop/cog.py:28:0)

// project import `core.game.clan` resolved via crate::

// project import `core.general.workshop` resolved via crate::

// project import `core.general.items` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.general.workshop` resolved via crate::

pub use crate::core::support::messages::craft_action_failed;
pub use crate::core::support::messages::workshop_action_failed;
pub use crate::core::support::messages::COIN_UPDATE_FAILED_RETRY;
pub use crate::core::support::messages::PURCHASE_FAILED_RETRY;
pub use crate::core::support::messages::REFUND_FAILED_CONTACT;

pub use crate::core::support::panel_v2::as_panel_v2;
// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_panel_v2, edit_panel_view, wrap_panel_view (core/general/workshop/cog.py:41:0)

// project import `cogs` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.workshop")))
}

pub const WORKSHOP_COLOR: i64 = 9807270;

pub const WORKSHOP_ACCENT: (i64, i64, i64) = (96, 125, 139);

pub const WORKSHOP_FILENAME: &str = "workshop_panel.png";

pub const CRAFT_FILENAME: &str = "craft_panel.png";

pub const _CRAFT_FOOTER: &str = "組み合わせは試して見つけてください。";

pub const WORKSHOP_ID: &str = "WORKSHOP";

pub fn _tier_rows() -> Vec<crate::core::economy_image::PanelRow> {
    let mut rows: Vec<PanelRow> = Vec::new();
    for (tier_id, tier) in crate::core::general::workshop::workshop::__data_MACHINE_TIERS()
        .as_object()
        .unwrap()
        .iter()
    {
        let mut materials = ({
            let __v = ((tier)
                .get("production")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "production")))
                .clone());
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
        .filter_map(|__comp_item| {
            let (item_id, _w) = __comp_item.clone();
            Some(
                ((crate::core::general::items::items::__data_ITEM_DEFS())
                    .get((item_id) as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone())
                .get("name")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                .clone(),
            )
        }))
        .collect::<Vec<_>>()
        .join("・");
        rows.push(PanelRow::new(__str_of(&((tier).get("name").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name"))).clone())), format!("{} AGO", __xlate_pyformat_value(&(tier).get("price").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "price"))).clone(), ",")), format!("{}時間ごとに {} を生産、貯蔵は{}時間分まで、寿命{}サイクル（満稼働で約{}日）で消える使い捨て", __str_of(&(tier).get("cycle_hours").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "cycle_hours"))).clone()), materials, __str_of(&(tier).get("storage_hours").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "storage_hours"))).clone()), __str_of(&(tier).get("lifespan_cycles").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lifespan_cycles"))).clone()), __xlate_pyformat_f64(crate::core::general::workshop::workshop::lifetime_days(tier_id.to_string()), ".0f")), { None }));
    }
    rows
}

pub fn _tier_lines() -> Vec<String> {
    _tier_rows()
        .iter()
        .map(|row| {
            format!(
                "・**{}** — {}（{}）",
                (*row).label,
                (*row).value,
                (*row).sub
            )
        })
        .collect::<Vec<_>>()
}

pub fn workshop_panel_content(cog: WorkshopCog, user_id: i64) -> (String, Vec<Value>) {
    let mut uid = format!("{}", user_id);
    let mut now = __XlateDatetime::now(Some(crate::config::__data_JST()));
    let mut store = cog.workshop_store;
    let mut machine_rows: Vec<PanelRow> = Vec::<PanelRow>::new();
    for machine in (store)
        .as_mut()
        .expect("NoneType has no attribute")
        .machines(uid)
    {
        let mut tier = (crate::core::general::workshop::workshop::__data_MACHINE_TIERS())
            .get(
                ((machine)
                    .get("tier")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "tier")))
                    .clone())
                .as_str()
                .unwrap_or(""),
            )
            .unwrap_or_else(|| {
                __xlate_raise(
                    "KeyError",
                    format!(
                        "'{}'",
                        (machine)
                            .get("tier")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "tier")))
                            .clone()
                    ),
                )
            })
            .clone();
        let mut pending = (store)
            .as_mut()
            .expect("NoneType has no attribute")
            .pending_cycles(&(machine), now, 1.0);
        let mut max_cycles = __xlate_value_binop(
            "//",
            &(tier)
                .get("storage_hours")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "storage_hours")))
                .clone(),
            &(tier)
                .get("cycle_hours")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "cycle_hours")))
                .clone(),
        );
        let mut state = format!("生産完了 {} サイクル分", pending);
        if __xlate_value_compare(
            ">=",
            &serde_json::to_value(&(pending)).unwrap(),
            &max_cycles,
        ) {
            state.push_str("（貯蔵上限で停止中）");
        }
        if pending
            >= __xlate_val_to_i64(&__get_or(
                &machine,
                "cycles_left",
                serde_json::to_value(&(0)).unwrap(),
            ))
        {
            state.push_str("（受け取ると寿命が尽きます）");
        }
        let mut lifespan = {
            let __v = (__xlate_val_to_i64(
                &(tier)
                    .get("lifespan_cycles")
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("'{}'", "lifespan_cycles"))
                    })
                    .clone(),
            ))
            .clone();
            if (__v != 0) {
                __v
            } else {
                1
            }
        };
        machine_rows.push(PanelRow::new(
            __str_of(
                &((tier)
                    .get("name")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                    .clone()),
            ),
            format!(
                "残り寿命 {} サイクル",
                __str_of(&__get_or(
                    &machine,
                    "cycles_left",
                    serde_json::to_value(&(0)).unwrap()
                ))
            ),
            state,
            Some((0.0).max((1.0).min(__truediv(
                (__xlate_val_to_i64(&__get_or(
                    &machine,
                    "cycles_left",
                    serde_json::to_value(&(0)).unwrap(),
                )) as f64),
                (lifespan as f64),
            )))),
        ));
    }
    let mut sections: Vec<Value> = vec![serde_json::to_value(
        &((
            serde_json::Value::String(("所有加工機").to_string()),
            serde_json::to_value(&(machine_rows)).unwrap(),
        )),
    )
    .unwrap()];
    let mut streak = (store)
        .as_mut()
        .expect("NoneType has no attribute")
        .streak_status(uid, Some(now));
    let mut banner = "";
    if __truthy(
        &((streak)
            .get("days")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "days")))
            .clone()),
    ) {
        banner = format!(
            "連続稼働ストリーク {} 日（受け取り続けると生産ボーナスが付きます）",
            __str_of(
                &(streak)
                    .get("days")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "days")))
                    .clone()
            )
        );
    }
    let mut jobs = (store)
        .as_mut()
        .expect("NoneType has no attribute")
        .commissions(uid);
    if !(jobs).is_empty() {
        let mut job_rows: Vec<PanelRow> = Vec::new();
        for job in jobs {
            let mut ready_at = __XlateDatetime::fromisoformat(
                &(job)
                    .get("ready_at")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "ready_at")))
                    .clone(),
            );
            let mut names = format!(
                "{} ＋ {}",
                _item_name(
                    (job)
                        .get("a")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "a")))
                        .clone()
                ),
                _item_name(
                    (job)
                        .get("b")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "b")))
                        .clone()
                )
            );
            if ready_at <= now {
                job_rows.push(PanelRow::new(
                    names,
                    "受け取り可能".to_string(),
                    "".to_string(),
                    { None },
                ));
            } else {
                let mut seconds = ((ready_at) - (now)).total_seconds();
                job_rows.push(PanelRow::new(
                    names,
                    format!(
                        "完了まで{}",
                        crate::core::game::hub::prison::format_remaining(seconds)
                    ),
                    "".to_string(),
                    { None },
                ));
            }
        }
        sections.push(serde_json::to_value(&(("委託加工".to_string(), job_rows))).unwrap());
    }
    sections.push(serde_json::to_value(&(("加工機（購入）".to_string(), _tier_rows()))).unwrap());
    (banner.to_string(), sections)
}

pub fn workshop_panel_png(cog: WorkshopCog, user_id: i64) -> Vec<u8> {
    let (mut banner, mut sections) = workshop_panel_content(cog, user_id);
    render_panel_png(
        "工房",
        sections,
        WORKSHOP_ACCENT,
        "",
        banner,
        (),
        (),
        "データがありません。",
        "workshop-panel",
    )
}

pub fn craft_panel_rows(
    cog: WorkshopCog,
    user_id: i64,
) -> Vec<crate::core::economy_image::PanelRow> {
    let mut store = cog._item_store();
    let mut inventory = store.inventory(format!("{}", user_id), { None });
    {
        let mut __v = inventory
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .clone();
        let __rev = false;
        __v.sort_by(|__a, __b| {
            let __o = __a.cmp(__b);
            if __rev {
                __o.reverse()
            } else {
                __o
            }
        });
        __v
    }
    .iter()
    .filter_map(|__comp_item| {
        let (item_id, count) = __comp_item.clone();
        if crate::core::general::workshop::craft::craftable_item_ids().contains(&item_id)
            && count > 0
        {
            Some(PanelRow::new(
                _item_name(item_id),
                format!("×{}", count),
                "".to_string(),
                { None },
            ))
        } else {
            None
        }
    })
    .collect::<Vec<_>>()
}

pub fn craft_panel_png(cog: WorkshopCog, user_id: i64) -> Vec<u8> {
    let mut rows = craft_panel_rows(cog, user_id);
    render_panel_png(
        "合成",
        vec![("合成に使える所持素材".to_string(), rows)],
        WORKSHOP_ACCENT,
        "",
        "",
        (),
        (),
        "データがありません。",
        "craft-panel",
    )
}

pub fn _workshop_embed(cog: WorkshopCog, user_id: i64, image: bool) -> __XlateEmbed {
    let mut embed = __XlateEmbed::new(
        Some("工房".to_string()),
        None,
        None,
        Some(WORKSHOP_COLOR),
        None,
    );
    if image {
        embed.set_image(format!("attachment://{}", WORKSHOP_FILENAME));
        return embed;
    }
    let (mut banner, mut sections) = workshop_panel_content(cog, user_id);
    let mut section_map = sections
        .iter()
        .filter_map(|__comp_item| {
            let (title, rows) = __comp_item.clone();
            Some((title, rows))
        })
        .collect::<std::collections::HashMap<_, _>>();
    let mut machine_rows = section_map
        .get("所有加工機")
        .cloned()
        .unwrap_or(serde_json::Value::Array(vec![]));
    if __truthy(&(machine_rows)) {
        let mut lines = {
            let __v = (machine_rows);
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
        .map(|row| {
            if __truthy(&(row.get("sub").cloned().unwrap_or(serde_json::Value::Null))) {
                format!(
                    "・{} — {}／{}",
                    __str_of(&row.get("label").cloned().unwrap_or(serde_json::Value::Null)),
                    __str_of(&row.get("sub").cloned().unwrap_or(serde_json::Value::Null)),
                    __str_of(&row.get("value").cloned().unwrap_or(serde_json::Value::Null))
                )
            } else {
                format!(
                    "・{} — {}",
                    __str_of(&row.get("label").cloned().unwrap_or(serde_json::Value::Null)),
                    __str_of(&row.get("value").cloned().unwrap_or(serde_json::Value::Null))
                )
            }
        })
        .collect::<Vec<_>>();
        embed.add_field("所有加工機".to_string(), lines.join("\n"), false);
    } else {
        embed.add_field("所有加工機".to_string(), "（なし）".to_string(), false);
    }
    if !(banner).is_empty() {
        embed.add_field(
            "連続稼働ストリーク".to_string(),
            {
                let __s = &banner;
                __s.strip_prefix(&"連続稼働ストリーク ")
                    .unwrap_or(__s)
                    .to_string()
            },
            false,
        );
    }
    let mut job_rows = section_map
        .get("委託加工")
        .cloned()
        .unwrap_or(serde_json::Value::Array(vec![]));
    if __truthy(&(job_rows)) {
        let mut lines = {
            let __v = (job_rows);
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
        .map(|row| {
            format!(
                "・{} — {}",
                __str_of(&row.get("label").cloned().unwrap_or(serde_json::Value::Null)),
                __str_of(&row.get("value").cloned().unwrap_or(serde_json::Value::Null))
            )
        })
        .collect::<Vec<_>>();
        embed.add_field("委託加工".to_string(), lines.join("\n"), false);
    }
    embed.add_field(
        "加工機（購入）".to_string(),
        _tier_lines().join("\n"),
        false,
    );
    embed
}

pub fn _craft_embed(cog: WorkshopCog, user_id: i64, image: bool) -> __XlateEmbed {
    let mut embed = __XlateEmbed::new(
        Some("合成".to_string()),
        None,
        None,
        Some(WORKSHOP_COLOR),
        None,
    );
    if image {
        embed.set_image(format!("attachment://{}", CRAFT_FILENAME));
        embed.set_footer(Some(_CRAFT_FOOTER.to_string()), None);
        return embed;
    }
    let mut owned = craft_panel_rows(cog, user_id)
        .iter()
        .map(|row| format!("・{} {}", (*row).label, (*row).value))
        .collect::<Vec<_>>();
    embed.add_field(
        "合成に使える所持素材".to_string(),
        if !(owned).is_empty() {
            owned.join("\n")
        } else {
            "（なし）".to_string()
        },
        false,
    );
    embed.set_footer(Some(_CRAFT_FOOTER.to_string()), None);
    embed
}

#[derive(Clone)]
pub struct BuyMachineView {
    pub __base: __XlateView,
    pub cog: WorkshopCog,
    pub user_id: i64,
}
impl BuyMachineView {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateView::new(Some(180.0f64)),
            cog: WorkshopCog::__xlate_placeholder(),
            user_id: 0i64,
        }
    }
    pub fn new(cog: WorkshopCog, user_id: i64) -> Self {
        let __base: __XlateView = __XlateView::new(Some(180.0f64));
        let mut __this = Self {
            __base,
            cog: WorkshopCog::__xlate_placeholder(),
            user_id: 0i64,
        };
        __this.__base = {
            let __ui_0 = Some(180 as f64);
            __XlateView::new(__ui_0)
        };
        __this.cog = cog.clone();
        __this.user_id = user_id;
        for (tier_id, tier) in crate::core::general::workshop::workshop::__data_MACHINE_TIERS()
            .as_object()
            .unwrap()
            .iter()
        {
            let mut button = {
                let __ui_1 = Some(format!(
                    "{}（{} AGO）",
                    __str_of(
                        &(tier)
                            .get("name")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                            .clone()
                    ),
                    __xlate_pyformat_value(
                        &(tier)
                            .get("price")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "price")))
                            .clone(),
                        ","
                    )
                ));
                let __ui_2 = 3i64;
                __XlateButton::new(__ui_2, __ui_1, false, None, None, None, None, None, None)
            };
            // UNIMPLEMENTED: assignment to discord UI .callback attribute is unsupported (core/general/workshop/cog.py:229:12)
            __this.clone().add_item(button.clone().into_item());
        }
        __this
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.__base.add_item(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        self.__base.remove_item(__item);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.__base.clear_items();
        self.clone()
    }
    pub fn to_components(&self) -> serde_json::Value {
        self.__base.to_components()
    }
    pub fn stop(&self) {
        self.__base.stop()
    }
    pub fn is_finished(&self) -> bool {
        self.__base.is_finished()
    }
    pub fn wait(&self) -> bool {
        self.__base.wait()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.__base.get_children()
    }
    pub fn get_timeout(&self) -> Option<f64> {
        self.__base.get_timeout()
    }
    pub fn set_timeout(&self, __v: Option<f64>) {
        self.__base.set_timeout(__v)
    }
    pub fn get_id(&self) -> String {
        self.__base.get_id()
    }
    // UNIMPLEMENTED: function `interaction_check` has unannotated parameter(s): interaction (core/general/workshop/cog.py:232:4)
    pub fn embed(&self) -> __XlateEmbed {
        __XlateEmbed::new(
            Some("加工機を買う".to_string()),
            None,
            None,
            Some(WORKSHOP_COLOR),
            None,
        )
    }
    // UNIMPLEMENTED: return type of `_make_callback` cannot be determined uniquely from its return statements (core/general/workshop/cog.py:241:4)
}

#[derive(Clone)]
pub struct WorkshopView {
    pub __base: __XlateView,
    pub buy: __XlateButton,
    pub claim: __XlateButton,
    pub claim_commission: __XlateButton,
    pub cog: WorkshopCog,
    pub user_id: i64,
    pub _png: Option<Vec<u8>>,
    pub _png_ready: bool,
}
impl WorkshopView {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateView::new(Some(180.0f64)),
            buy: __XlateButton::new(2i64, None, false, None, None, None, None, None, None),
            claim: __XlateButton::new(2i64, None, false, None, None, None, None, None, None),
            claim_commission: __XlateButton::new(
                2i64, None, false, None, None, None, None, None, None,
            ),
            cog: WorkshopCog::__xlate_placeholder(),
            user_id: 0i64,
            _png: None,
            _png_ready: false,
        }
    }
    pub fn new(cog: WorkshopCog, user_id: i64) -> Self {
        let __item_buy: __XlateButton = {
            let __ui_3 = Some("加工機を買う".to_string());
            let __ui_4 = 3i64;
            __XlateButton::new(__ui_4, __ui_3, false, None, None, None, None, None, None)
        };
        let __item_claim: __XlateButton = {
            let __ui_5 = Some("生産物を受け取る".to_string());
            let __ui_6 = 1i64;
            __XlateButton::new(__ui_6, __ui_5, false, None, None, None, None, None, None)
        };
        let __item_claim_commission: __XlateButton = {
            let __ui_7 = Some("委託を受け取る".to_string());
            let __ui_8 = 1i64;
            __XlateButton::new(__ui_8, __ui_7, false, None, None, None, None, None, None)
        };
        let __base: __XlateView = __XlateView::new(Some(180.0f64));
        let mut __this = Self {
            __base,
            buy: __item_buy.clone(),
            claim: __item_claim.clone(),
            claim_commission: __item_claim_commission.clone(),
            cog: WorkshopCog::__xlate_placeholder(),
            user_id: 0i64,
            _png: None,
            _png_ready: false,
        };
        __this.__base = {
            let __ui_9 = Some(180 as f64);
            __XlateView::new(__ui_9)
        };
        __this.__base.init_children(vec![
            __item_buy.clone().into_item(),
            __item_claim.clone().into_item(),
            __item_claim_commission.clone().into_item(),
        ]);
        __this.cog = cog.clone();
        __this.user_id = user_id;
        __this._png = {
            let _ = (());
            None
        };
        __this._png_ready = false;
        __this
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.__base.add_item(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        self.__base.remove_item(__item);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.__base.clear_items();
        self.clone()
    }
    pub fn to_components(&self) -> serde_json::Value {
        self.__base.to_components()
    }
    pub fn stop(&self) {
        self.__base.stop()
    }
    pub fn is_finished(&self) -> bool {
        self.__base.is_finished()
    }
    pub fn wait(&self) -> bool {
        self.__base.wait()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.__base.get_children()
    }
    pub fn get_timeout(&self) -> Option<f64> {
        self.__base.get_timeout()
    }
    pub fn set_timeout(&self, __v: Option<f64>) {
        self.__base.set_timeout(__v)
    }
    pub fn get_id(&self) -> String {
        self.__base.get_id()
    }
    // UNIMPLEMENTED: function `interaction_check` has unannotated parameter(s): interaction (core/general/workshop/cog.py:258:4)
    pub fn panel_png(&self) -> Option<Vec<u8>> {
        if !(self._png_ready) {
            self._png_ready = true;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_11: Option<Option<Vec<u8>>> = None;
                let mut __try_pend_12: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_10 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<Option<Vec<u8>>> {
                        self._png = Some(workshop_panel_png(self.cog, self.user_id));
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
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_13 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Option<Vec<u8>>> {
                                        __data_logger().exception(&format!(
                                            "{}",
                                            "workshop: パネル画像の生成に失敗しました"
                                        ));
                                        self._png = {
                                            let _ = (());
                                            None
                                        };
                                        None
                                    }),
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
                    return __v;
                }
            }
        }
        self._png.clone()
    }
    pub async fn prepare_png(&self) {
        if !(self._png_ready) {
            self._png_ready = true;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_15: Option<()> = None;
                let mut __try_pend_16: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_14 = __xlate_catch_future((async || -> Option<()> {
                    self._png = (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
                    None
                })()).await;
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
                                let __h_res_17 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "{}",
                                            "workshop: パネル画像の生成に失敗しました"
                                        ));
                                        self._png = {
                                            let _ = (());
                                            None
                                        };
                                        None
                                    }),
                                );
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
                    return;
                }
            }
        }
    }
    pub fn panel_files(&self) -> Option<Vec<__XlateDiscordFile>> {
        let mut png = self.panel_png();
        if png.is_none() {
            return { None };
        }
        Some(vec![__XlateDiscordFile::from_bytesio(
            __XlateBytesIO::new(png.clone().unwrap()),
            Some(WORKSHOP_FILENAME.to_string()),
            None,
            None,
        )])
    }
    pub fn embed(&self) -> __XlateEmbed {
        _workshop_embed(self.cog, self.user_id, self.panel_png().is_some())
    }
    // UNIMPLEMENTED: function `buy` has unannotated parameter(s): interaction (core/general/workshop/cog.py:301:4)
    // UNIMPLEMENTED: function `claim` has unannotated parameter(s): interaction (core/general/workshop/cog.py:306:4)
    // UNIMPLEMENTED: function `claim_commission` has unannotated parameter(s): interaction (core/general/workshop/cog.py:312:4)
}

#[derive(Clone)]
pub struct CraftView {
    pub __base: __XlateView,
    pub craft_now: __XlateButton,
    pub craft_commission: __XlateButton,
    pub cog: WorkshopCog,
    pub user_id: i64,
    pub commission: bool,
    pub _png: Option<Vec<u8>>,
    pub _png_ready: bool,
    pub first: Option<String>,
    pub second: Option<String>,
}
impl CraftView {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateView::new(Some(180.0f64)),
            craft_now: __XlateButton::new(2i64, None, false, None, None, None, None, None, None),
            craft_commission: __XlateButton::new(
                2i64, None, false, None, None, None, None, None, None,
            ),
            cog: WorkshopCog::__xlate_placeholder(),
            user_id: 0i64,
            commission: false,
            _png: None,
            _png_ready: false,
            first: None,
            second: None,
        }
    }
    pub fn new(cog: WorkshopCog, user_id: i64, commission: bool) -> Self {
        let __item_craft_now: __XlateButton = {
            let __ui_18 = Some("合成する".to_string());
            let __ui_19 = 3i64;
            let __ui_20 = Some(2);
            __XlateButton::new(
                __ui_19, __ui_18, false, None, None, None, __ui_20, None, None,
            )
        };
        let __item_craft_commission: __XlateButton = {
            let __ui_21 = Some("委託する".to_string());
            let __ui_22 = 1i64;
            let __ui_23 = Some(2);
            __XlateButton::new(
                __ui_22, __ui_21, false, None, None, None, __ui_23, None, None,
            )
        };
        let __base: __XlateView = __XlateView::new(Some(180.0f64));
        let mut __this = Self {
            __base,
            craft_now: __item_craft_now.clone(),
            craft_commission: __item_craft_commission.clone(),
            cog: WorkshopCog::__xlate_placeholder(),
            user_id: 0i64,
            commission: false,
            _png: None,
            _png_ready: false,
            first: None,
            second: None,
        };
        __this.__base = {
            let __ui_24 = Some(180 as f64);
            __XlateView::new(__ui_24)
        };
        __this.__base.init_children(vec![
            __item_craft_now.clone().into_item(),
            __item_craft_commission.clone().into_item(),
        ]);
        __this.cog = cog.clone();
        __this.user_id = user_id;
        __this.commission = commission;
        __this._png = {
            let _ = (());
            None
        };
        __this._png_ready = false;
        __this.first = {
            let _ = (());
            None
        };
        __this.second = {
            let _ = (());
            None
        };
        let mut inventory = cog
            ._item_store()
            .inventory(format!("{}", user_id), { None });
        let mut options = __xlate_slice_vec(
            &{
                let mut __v = inventory
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<_>>()
                    .clone();
                let __rev = false;
                __v.sort_by(|__a, __b| {
                    let __o = __a.cmp(__b);
                    if __rev {
                        __o.reverse()
                    } else {
                        __o
                    }
                });
                __v
            }
            .iter()
            .filter_map(|__comp_item| {
                let (item_id, count) = __comp_item.clone();
                if crate::core::general::workshop::craft::craftable_item_ids().contains(&item_id)
                    && count > 0
                {
                    Some(__XlateSelectOption::new(
                        format!("{} ×{}", _item_name(item_id), count),
                        item_id,
                        None,
                        None,
                        false,
                    ))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>(),
            None,
            Some(25 as i64),
            None,
        );
        if !(!(options).is_empty()) {
            options = vec![__XlateSelectOption::new(
                "（素材がありません）".to_string(),
                "__none__".to_string(),
                None,
                None,
                false,
            )];
        }
        let mut first_select = {
            let __ui_25 = Some("素材1を選ぶ".to_string());
            let __ui_26 = options.clone();
            let __ui_27 = Some(0);
            __XlateSelect::new(
                3i64,
                None,
                __ui_25,
                1i64,
                1i64,
                false,
                true,
                __ui_26,
                Vec::new(),
                Vec::new(),
                __ui_27,
                None,
            )
        };
        let mut second_select = {
            let __ui_28 = Some("素材2を選ぶ".to_string());
            let __ui_29 = options.iter().cloned().collect::<Vec<_>>();
            let __ui_30 = Some(1);
            __XlateSelect::new(
                3i64,
                None,
                __ui_28,
                1i64,
                1i64,
                false,
                true,
                __ui_29,
                Vec::new(),
                Vec::new(),
                __ui_30,
                None,
            )
        };
        // UNIMPLEMENTED: assignment to discord UI .callback attribute is unsupported (core/general/workshop/cog.py:344:8)
        // UNIMPLEMENTED: assignment to discord UI .callback attribute is unsupported (core/general/workshop/cog.py:345:8)
        __this.clone().add_item(first_select.clone().into_item());
        __this.clone().add_item(second_select.clone().into_item());
        __this
    }
    pub fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.__base.add_item(__item);
        self.clone()
    }
    pub fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        self.__base.remove_item(__item);
        self.clone()
    }
    pub fn clear_items(&self) -> Self {
        self.__base.clear_items();
        self.clone()
    }
    pub fn to_components(&self) -> serde_json::Value {
        self.__base.to_components()
    }
    pub fn stop(&self) {
        self.__base.stop()
    }
    pub fn is_finished(&self) -> bool {
        self.__base.is_finished()
    }
    pub fn wait(&self) -> bool {
        self.__base.wait()
    }
    pub fn get_children(&self) -> Vec<__XlateUiItem> {
        self.__base.get_children()
    }
    pub fn get_timeout(&self) -> Option<f64> {
        self.__base.get_timeout()
    }
    pub fn set_timeout(&self, __v: Option<f64>) {
        self.__base.set_timeout(__v)
    }
    pub fn get_id(&self) -> String {
        self.__base.get_id()
    }
    // UNIMPLEMENTED: function `interaction_check` has unannotated parameter(s): interaction (core/general/workshop/cog.py:349:4)
    pub fn panel_png(&self) -> Option<Vec<u8>> {
        if !(self._png_ready) {
            self._png_ready = true;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_32: Option<Option<Vec<u8>>> = None;
                let mut __try_pend_33: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_31 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<Option<Vec<u8>>> {
                        self._png = Some(craft_panel_png(self.cog, self.user_id));
                        None
                    },
                ));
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
                                let __h_res_34 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Option<Vec<u8>>> {
                                        __data_logger().exception(&format!(
                                            "{}",
                                            "workshop: 合成パネル画像の生成に失敗しました"
                                        ));
                                        self._png = {
                                            let _ = (());
                                            None
                                        };
                                        None
                                    }),
                                );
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
        }
        self._png.clone()
    }
    pub async fn prepare_png(&self) {
        if !(self._png_ready) {
            self._png_ready = true;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_36: Option<()> = None;
                let mut __try_pend_37: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_35 = __xlate_catch_future((async || -> Option<()> {
                    self._png = (todo!("UNIMPLEMENTED: `asyncio.to_thread()` requires an async runtime (tokio/async-std) and is unsupported")).await;
                    None
                })()).await;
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
                                let __h_res_38 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "{}",
                                            "workshop: 合成パネル画像の生成に失敗しました"
                                        ));
                                        self._png = {
                                            let _ = (());
                                            None
                                        };
                                        None
                                    }),
                                );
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
                    return;
                }
            }
        }
    }
    pub fn panel_files(&self) -> Option<Vec<__XlateDiscordFile>> {
        let mut png = self.panel_png();
        if png.is_none() {
            return { None };
        }
        Some(vec![__XlateDiscordFile::from_bytesio(
            __XlateBytesIO::new(png.clone().unwrap()),
            Some(CRAFT_FILENAME.to_string()),
            None,
            None,
        )])
    }
    pub fn embed(&self) -> __XlateEmbed {
        let mut embed = _craft_embed(self.cog, self.user_id, self.panel_png().is_some());
        if self.commission {
            embed.description = Some(("委託加工: 素材を2つ選んで「委託する」を押してください。時間をかけて、通常の合成よりレアな結果が出やすくなります。").to_string());
        }
        embed
    }
    // UNIMPLEMENTED: return type of `_make_select_callback` cannot be determined uniquely from its return statements (core/general/workshop/cog.py:393:4)
    // UNIMPLEMENTED: function `craft_now` has unannotated parameter(s): interaction (core/general/workshop/cog.py:402:4)
    // UNIMPLEMENTED: function `craft_commission` has unannotated parameter(s): interaction (core/general/workshop/cog.py:411:4)
}

#[derive(Clone)]
pub struct WorkshopCog {
    pub __base: __XlateCog,
    pub bot: __XlateBot,
    pub workshop_store: Option<crate::core::general::workshop::workshop::WorkshopStore>,
    pub _injected_item_store: Option<crate::core::general::items::items::ItemStore>,
}
impl WorkshopCog {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateCog::new({
                let mut __m = serde_json::Map::new();
                __m.insert(
                    "qualified_name".to_string(),
                    serde_json::Value::String("WorkshopCog".to_string()),
                );
                __m.insert(
                    "description".to_string(),
                    serde_json::Value::String("".to_string()),
                );
                __m.insert("commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("app_commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("listeners".to_string(), serde_json::Value::Array(vec![]));
                serde_json::Value::Object(__m)
            }),
            bot: __XlateBot::placeholder(),
            workshop_store: None,
            _injected_item_store: None,
        }
    }
    pub fn new(
        bot: __XlateBot,
        workshop_store: Option<WorkshopStore>,
        item_store: Option<ItemStore>,
    ) -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.bot = bot.clone();
        __this.workshop_store = Some(if workshop_store.is_some() {
            workshop_store.clone().unwrap()
        } else {
            crate::core::general::workshop::workshop::WorkshopStore::new((), { None }, 20, 60.0)
        });
        __this._injected_item_store = item_store.clone();
        __this
    }
    pub fn __xlate_cog_meta(&self) -> serde_json::Value {
        self.__base.meta.clone()
    }
    pub fn get_qualified_name(&self) -> String {
        "WorkshopCog".to_string()
    }
    pub fn get_description(&self) -> String {
        "".to_string()
    }
    pub fn _item_store(&self) -> crate::core::general::items::items::ItemStore {
        if self._injected_item_store.is_some() {
            return (self._injected_item_store).unwrap();
        }
        let mut items_cog = self.bot.get_cog_meta("ItemsCog");
        if items_cog.is_none() {
            __xlate_raise(
                "Exception",
                format!(
                    "{}",
                    crate::core::general::items::items::ItemError::new(
                        "アイテム機能が読み込まれていません。"
                    )
                ),
            );
        }
        items_cog
            .clone()
            .unwrap()
            .get("store")
            .cloned()
            .unwrap_or(serde_json::Value::Null)
    }
    pub async fn cog_load(&self) {
        if !(self.flush_loop.is_running()) {
            self.flush_loop.start();
        }
    }
    pub async fn cog_unload(&self) {
        if self.flush_loop.is_running() {
            self.flush_loop.cancel();
        }
        (self.workshop_store)
            .as_ref()
            .expect("NoneType has no attribute")
            .flush();
    }
    // UNIMPLEMENTED: decorator `@tasks.loop(seconds=workshop_core.FLUSH_INTERVAL_SECONDS)` is unsupported by default (core/general/workshop/cog.py:449:4)
    pub async fn flush_loop(&self) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_40: Option<()> = None;
            let mut __try_pend_41: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_39 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    self.workshop_store.maybe_flush();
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
                            let __h_res_42 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "workshop: 定期フラッシュに失敗しました"
                                    ));
                                    None
                                }),
                            );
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
                return;
            }
        }
    }
    // UNIMPLEMENTED: decorator `@flush_loop.before_loop` is unsupported by default (core/general/workshop/cog.py:456:4)
    pub async fn _before_flush_loop(&self) {
        (todo!("UNIMPLEMENTED: discord transport method .wait_until_ready() is unsupported")).await;
    }
    // UNIMPLEMENTED: function `show_workshop` has unannotated parameter(s): interaction (core/general/workshop/cog.py:460:4)
    // UNIMPLEMENTED: function `open_buy_machine` has unannotated parameter(s): interaction (core/general/workshop/cog.py:470:4)
    // UNIMPLEMENTED: function `open_claim` has unannotated parameter(s): interaction (core/general/workshop/cog.py:474:4)
    // UNIMPLEMENTED: function `show_craft` has unannotated parameter(s): interaction (core/general/workshop/cog.py:479:4)
    // UNIMPLEMENTED: function `open_commission` has unannotated parameter(s): interaction (core/general/workshop/cog.py:495:4)
    pub fn _wallet(&self) -> Option<Value> {
        crate::core::general::economy_helpers::wallet_cog(
            self.bot,
            crate::core::general::items::items::ItemError,
        )
    }
    pub async fn _record_history(
        &self,
        sender_id: String,
        receiver_id: String,
        amount: i64,
        reason: String,
    ) {
        (crate::core::general::economy_helpers::record_transaction_history(
            sender_id,
            receiver_id,
            amount,
            reason,
            "workshop".to_string(),
        ))
        .await;
    }
    pub async fn execute_buy_machine(&self, user_id: i64, tier_id: String) -> String {
        let mut uid = format!("{}", user_id);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_44: Option<String> = None;
            let mut __try_pend_45: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_43 = __xlate_catch_future((async || -> Option<String> {
                let mut blocked = crate::core::game::hub::prison::block_message(uid, { None }, { None });
                if (blocked).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    return Some(workshop_action_failed(&(serde_json::to_value(&(blocked.clone().unwrap())).unwrap())));
                }
                let mut tier = __get(&crate::core::general::workshop::workshop::__data_MACHINE_TIERS(), &tier_id);
                if __xlate_value_compare("is", &(tier).clone(), &{ let _ = (()); serde_json::Value::Null }) {
                    return Some(workshop_action_failed(&(serde_json::Value::String(("その加工機は存在しません。").to_string()))));
                }
                let mut price = __xlate_val_to_i64(&(tier).get("price").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "price"))).clone());
                let mut wallet = self._wallet();
                let mut debit = (wallet._change_balance(uid, -price)).await;
                if debit == crate::core::general::wallet::cog::__data_INSUFFICIENT() {
                    return Some(workshop_action_failed(&(serde_json::Value::String(("コインが不足しています。").to_string()))));
                }
                if debit.is_none() {
                    return Some(workshop_action_failed(&(serde_json::to_value(&(COIN_UPDATE_FAILED_RETRY)).unwrap())));
                }
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_47: Option<String> = None;
                    let mut __try_pend_48: Option<Box<dyn std::any::Any + Send>> = None;
                    let __try_res_46 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<String> {
                        (self.workshop_store).as_ref().expect("NoneType has no attribute").add_machine(uid, tier_id, { None });
                        None
                    }));
                    match __try_res_46 {
                        Ok(__r) => {
                            if __r.is_some() {
                                __try_ret_47 = __r;
                            } else {
                            }
                        }
                        Err(__payload) => {
                            if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                let __exc = __exc.clone();
                                if __xlate_exc_matches(&__exc, "items_core.ItemError") {
                                    let __h_res_49 = __xlate_catch_future((async || -> Option<String> {
                                        let exc: String = __exc.msg.clone();
                                        let mut refund = (wallet._change_balance(uid, price)).await;
                                        if refund.is_none() {
                                            __data_logger().critical(&format!("workshop: 加工機購入の返金に失敗しました。手動で戻してください user={} amount={}", uid, price));
                                            return Some(workshop_action_failed(&(serde_json::to_value(&(format!("{}\n{}", exc, REFUND_FAILED_CONTACT))).unwrap())));
                                        }
                                        return Some(workshop_action_failed(&(serde_json::to_value(&(exc)).unwrap())));
                                        None
                                    })()).await;
                                    match __h_res_49 {
                                        Ok(__hr) => { __try_ret_47 = __hr; }
                                        Err(__hp) => { __try_pend_48 = Some(__hp); }
                                    }
                                } else {
                                    __try_pend_48 = Some(__payload);
                                }
                            } else {
                                __try_pend_48 = Some(__payload);
                            }
                        }
                    }
                    if let Some(__p) = __try_pend_48 {
                        std::panic::resume_unwind(__p);
                    }
                    if let Some(__v) = __try_ret_47 {
                        return Some(__v);
                    }
                }
                (self._record_history(uid, WORKSHOP_ID.to_string(), price, "machine_buy".to_string())).await;
                return Some(format!("{} **{}を購入しました**\n{} AGO（{}時間ごとに素材を生産します）\n寿命は{}サイクル分（満稼働で約{}日）の使い捨てです\nコイン残高: {} AGO", SUCCESS, __str_of(&(tier).get("name").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name"))).clone()), __xlate_pyformat_i64(price, ","), __str_of(&(tier).get("cycle_hours").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "cycle_hours"))).clone()), __str_of(&(tier).get("lifespan_cycles").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lifespan_cycles"))).clone()), __xlate_pyformat_f64(crate::core::general::workshop::workshop::lifetime_days(tier_id), ".0f"), todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported")));
                None
            })()).await;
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
                        if __xlate_exc_matches(&__exc, "items_core.ItemError") {
                            let __h_res_50 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    let exc: String = __exc.msg.clone();
                                    return Some(workshop_action_failed(
                                        &(serde_json::to_value(&(exc)).unwrap()),
                                    ));
                                    None
                                }),
                            );
                            match __h_res_50 {
                                Ok(__hr) => {
                                    __try_ret_44 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_45 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_51 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    __data_logger().exception(&format!(
                                        "workshop: 加工機の購入に失敗 user={} tier={}",
                                        uid, tier_id
                                    ));
                                    return Some(workshop_action_failed(
                                        &(serde_json::to_value(&(PURCHASE_FAILED_RETRY)).unwrap()),
                                    ));
                                    None
                                }),
                            );
                            match __h_res_51 {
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
    pub fn execute_claim(&self, user_id: i64) -> String {
        let mut uid = format!("{}", user_id);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_53: Option<String> = None;
            let mut __try_pend_54: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_52 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<String> {
                    let mut blocked =
                        crate::core::game::hub::prison::block_message(uid, { None }, { None });
                    if (blocked).as_ref().is_some_and(|__x| !__x.is_empty()) {
                        return Some(workshop_action_failed(
                            &(serde_json::to_value(&(blocked.clone().unwrap())).unwrap()),
                        ));
                    }
                    let mut time_scale = 1.0;
                    {
                        __xlate_install_exc_hook();
                        let mut __try_ret_56: Option<String> = None;
                        let mut __try_pend_57: Option<Box<dyn std::any::Any + Send>> = None;
                        let __try_res_55 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<String> {
                                if self._item_store().has_effect(
                                    uid,
                                    crate::core::general::items::items::WORKSHOP_HASTE_EFFECT,
                                    { None },
                                ) {
                                    time_scale = crate::core::general::items::items::WORKSHOP_HASTE_MULTIPLIER;
                                }
                                None
                            },
                        ));
                        match __try_res_55 {
                            Ok(__r) => {
                                if __r.is_some() {
                                    __try_ret_56 = __r;
                                } else {
                                }
                            }
                            Err(__payload) => {
                                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                    let __exc = __exc.clone();
                                    if __xlate_exc_matches(&__exc, "Exception") {
                                        let __h_res_58 = std::panic::catch_unwind(
                                            std::panic::AssertUnwindSafe(|| -> Option<String> {
                                                time_scale = 1.0;
                                                None
                                            }),
                                        );
                                        match __h_res_58 {
                                            Ok(__hr) => {
                                                __try_ret_56 = __hr;
                                            }
                                            Err(__hp) => {
                                                __try_pend_57 = Some(__hp);
                                            }
                                        }
                                    } else {
                                        __try_pend_57 = Some(__payload);
                                    }
                                } else {
                                    __try_pend_57 = Some(__payload);
                                }
                            }
                        }
                        if let Some(__p) = __try_pend_57 {
                            std::panic::resume_unwind(__p);
                        }
                        if let Some(__v) = __try_ret_56 {
                            return Some(__v);
                        }
                    }
                    let mut result = (self.workshop_store)
                        .as_ref()
                        .expect("NoneType has no attribute")
                        .claim_production(uid, { None }, time_scale);
                    if __xlate_value_compare(
                        "<=",
                        &(result)
                            .get("cycles")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "cycles")))
                            .clone(),
                        &serde_json::to_value(&(0)).unwrap(),
                    ) {
                        return Some(workshop_action_failed(
                            &(serde_json::Value::String(
                                ("まだ受け取れる生産物がありません。").to_string(),
                            )),
                        ));
                    }
                    let mut store = self._item_store();
                    for (item_id, count) in (result)
                        .get("items")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "items")))
                        .clone()
                        .as_object()
                        .unwrap()
                        .iter()
                    {
                        store.add(uid, item_id.to_string(), count, (), { None });
                    }
                    let mut lines = vec![format!(
                        "{} **生産物を {} サイクル分受け取りました**",
                        SUCCESS,
                        __str_of(
                            &(result)
                                .get("cycles")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "cycles")
                                ))
                                .clone()
                        )
                    )];
                    for (item_id, count) in {
                        let mut __v = (result)
                            .get("items")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "items")))
                            .clone()
                            .as_object()
                            .unwrap()
                            .iter()
                            .map(|(__k, __v)| (__k.clone(), __v.clone()))
                            .collect::<Vec<(String, serde_json::Value)>>()
                            .clone();
                        let __rev = false;
                        __v.sort_by(|__a, __b| {
                            let __o = __a.0.cmp(&__b.0);
                            if __rev {
                                __o.reverse()
                            } else {
                                __o
                            }
                        });
                        __v
                    } {
                        lines.push(format!("・{} ×{}", _item_name(item_id), __str_of(&count)));
                    }
                    for tier_id in {
                        let __v =
                            (__get_or(&result, "exhausted", serde_json::Value::Array(vec![])));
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
                        lines.push(format!(
                            "・{} は寿命が尽きて使えなくなりました（使い捨て）",
                            __str_of(
                                &((crate::core::general::workshop::workshop::__data_MACHINE_TIERS(
                                ))
                                .get((tier_id).as_str().unwrap_or(""))
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", tier_id)
                                ))
                                .clone())
                                .get("name")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "name")
                                ))
                                .clone()
                            )
                        ));
                    }
                    if __xlate_value_compare(
                        ">",
                        &(result)
                            .get("bonus_rate")
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", "bonus_rate"))
                            })
                            .clone(),
                        &serde_json::to_value(&(0)).unwrap(),
                    ) {
                        lines.push(format!(
                            "連続稼働ストリーク {} 日（生産ボーナスが付きました）",
                            __str_of(
                                &(result)
                                    .get("streak_days")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "streak_days")
                                    ))
                                    .clone()
                            )
                        ));
                    }
                    return Some(lines.join("\n"));
                    None
                },
            ));
            match __try_res_52 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_53 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "items_core.ItemError") {
                            let __h_res_59 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    let exc: String = __exc.msg.clone();
                                    return Some(workshop_action_failed(
                                        &(serde_json::to_value(&(exc)).unwrap()),
                                    ));
                                    None
                                }),
                            );
                            match __h_res_59 {
                                Ok(__hr) => {
                                    __try_ret_53 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_54 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_60 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    __data_logger().exception(&format!(
                                        "workshop: 生産物の受け取りに失敗 user={}",
                                        uid
                                    ));
                                    return Some(workshop_action_failed(&(serde_json::Value::String(("受け取り中にエラーが発生しました。時間をおいて再試行してください。").to_string()))));
                                    None
                                }),
                            );
                            match __h_res_60 {
                                Ok(__hr) => {
                                    __try_ret_53 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_54 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_54 = Some(__payload);
                        }
                    } else {
                        __try_pend_54 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_54 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_53 {
                return __v;
            }
        }
        unreachable!();
    }
    pub fn execute_craft(&self, user_id: i64, item_a: String, item_b: String) -> String {
        let mut uid = format!("{}", user_id);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_62: Option<String> = None;
            let mut __try_pend_63: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_61 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<String> {
                    let mut blocked =
                        crate::core::game::hub::prison::block_message(uid, { None }, { None });
                    if (blocked).as_ref().is_some_and(|__x| !__x.is_empty()) {
                        return Some(craft_action_failed(
                            &(serde_json::to_value(&(blocked.clone().unwrap())).unwrap()),
                        ));
                    }
                    let mut rare_boost = 1.0;
                    {
                        __xlate_install_exc_hook();
                        let mut __try_ret_65: Option<String> = None;
                        let mut __try_pend_66: Option<Box<dyn std::any::Any + Send>> = None;
                        let __try_res_64 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<String> {
                                if self._item_store().has_effect(
                                    uid,
                                    crate::core::general::items::items::CRAFT_CATALYST_EFFECT,
                                    { None },
                                ) {
                                    rare_boost = crate::core::general::items::items::CRAFT_CATALYST_MULTIPLIER;
                                }
                                None
                            },
                        ));
                        match __try_res_64 {
                            Ok(__r) => {
                                if __r.is_some() {
                                    __try_ret_65 = __r;
                                } else {
                                }
                            }
                            Err(__payload) => {
                                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                    let __exc = __exc.clone();
                                    if __xlate_exc_matches(&__exc, "Exception") {
                                        let __h_res_67 = std::panic::catch_unwind(
                                            std::panic::AssertUnwindSafe(|| -> Option<String> {
                                                rare_boost = 1.0;
                                                None
                                            }),
                                        );
                                        match __h_res_67 {
                                            Ok(__hr) => {
                                                __try_ret_65 = __hr;
                                            }
                                            Err(__hp) => {
                                                __try_pend_66 = Some(__hp);
                                            }
                                        }
                                    } else {
                                        __try_pend_66 = Some(__payload);
                                    }
                                } else {
                                    __try_pend_66 = Some(__payload);
                                }
                            }
                        }
                        if let Some(__p) = __try_pend_66 {
                            std::panic::resume_unwind(__p);
                        }
                        if let Some(__v) = __try_ret_65 {
                            return Some(__v);
                        }
                    }
                    let mut result = crate::core::general::workshop::craft::execute_craft(
                        self._item_store(),
                        uid,
                        item_a,
                        item_b,
                        { None },
                        { None },
                        rare_boost,
                    );
                    let mut names = format!("{} ＋ {}", _item_name(item_a), _item_name(item_b));
                    let mut outcome = format!(
                        "{} ×{}",
                        _item_name(
                            (result)
                                .get("item")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "item")
                                ))
                                .clone()
                        ),
                        __str_of(
                            &(result)
                                .get("count")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "count")
                                ))
                                .clone()
                        )
                    );
                    crate::core::game::clan::clan::award_points(
                        uid,
                        crate::core::game::clan::clan::POINTS_CRAFT,
                        Some("craft".to_string()),
                    );
                    if __truthy(
                        &((result)
                            .get("rare")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "rare")))
                            .clone()),
                    ) {
                        return Some(format!("✨ **大成功！** {} → **{}**", names, outcome));
                    }
                    return Some(format!(
                        "{} **合成しました** {} → **{}**",
                        SUCCESS, names, outcome
                    ));
                    None
                },
            ));
            match __try_res_61 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_62 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "items_core.ItemError") {
                            let __h_res_68 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    let exc: String = __exc.msg.clone();
                                    return Some(craft_action_failed(
                                        &(serde_json::to_value(&(exc)).unwrap()),
                                    ));
                                    None
                                }),
                            );
                            match __h_res_68 {
                                Ok(__hr) => {
                                    __try_ret_62 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_63 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_69 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    __data_logger().exception(&format!(
                                        "workshop: 合成に失敗 user={} a={} b={}",
                                        uid, item_a, item_b
                                    ));
                                    return Some(craft_action_failed(&(serde_json::Value::String(("合成中にエラーが発生しました。時間をおいて再試行してください。").to_string()))));
                                    None
                                }),
                            );
                            match __h_res_69 {
                                Ok(__hr) => {
                                    __try_ret_62 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_63 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_63 = Some(__payload);
                        }
                    } else {
                        __try_pend_63 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_63 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_62 {
                return __v;
            }
        }
        unreachable!();
    }
    pub fn execute_commission(&self, user_id: i64, item_a: String, item_b: String) -> String {
        let mut uid = format!("{}", user_id);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_71: Option<String> = None;
            let mut __try_pend_72: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_70 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<String> {
                    let mut blocked =
                        crate::core::game::hub::prison::block_message(uid, { None }, { None });
                    if (blocked).as_ref().is_some_and(|__x| !__x.is_empty()) {
                        return Some(craft_action_failed(
                            &(serde_json::to_value(&(blocked.clone().unwrap())).unwrap()),
                        ));
                    }
                    (self.workshop_store)
                        .as_ref()
                        .expect("NoneType has no attribute")
                        .start_commission(self._item_store(), uid, item_a, item_b, { None });
                    let mut names = format!("{} ＋ {}", _item_name(item_a), _item_name(item_b));
                    return Some(format!("{} **委託加工を開始しました** {}\n約{}時間後に工房から受け取れます。通常の合成よりレアな結果が出やすくなります。", SUCCESS, names, __xlate_pyformat_f64(crate::core::general::workshop::workshop::COMMISSION_HOURS, ".0f")));
                    None
                },
            ));
            match __try_res_70 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_71 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "items_core.ItemError") {
                            let __h_res_73 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    let exc: String = __exc.msg.clone();
                                    return Some(craft_action_failed(
                                        &(serde_json::to_value(&(exc)).unwrap()),
                                    ));
                                    None
                                }),
                            );
                            match __h_res_73 {
                                Ok(__hr) => {
                                    __try_ret_71 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_72 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_74 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    __data_logger().exception(&format!(
                                        "workshop: 委託加工の開始に失敗 user={} a={} b={}",
                                        uid, item_a, item_b
                                    ));
                                    return Some(craft_action_failed(&(serde_json::Value::String(("委託加工の開始中にエラーが発生しました。時間をおいて再試行してください。").to_string()))));
                                    None
                                }),
                            );
                            match __h_res_74 {
                                Ok(__hr) => {
                                    __try_ret_71 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_72 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_72 = Some(__payload);
                        }
                    } else {
                        __try_pend_72 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_72 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_71 {
                return __v;
            }
        }
        unreachable!();
    }
    pub fn execute_claim_commissions(&self, user_id: i64) -> String {
        let mut uid = format!("{}", user_id);
        {
            __xlate_install_exc_hook();
            let mut __try_ret_76: Option<String> = None;
            let mut __try_pend_77: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_75 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<String> {
                    let mut blocked =
                        crate::core::game::hub::prison::block_message(uid, { None }, { None });
                    if (blocked).as_ref().is_some_and(|__x| !__x.is_empty()) {
                        return Some(workshop_action_failed(
                            &(serde_json::to_value(&(blocked.clone().unwrap())).unwrap()),
                        ));
                    }
                    let mut jobs = (self.workshop_store)
                        .as_ref()
                        .expect("NoneType has no attribute")
                        .commissions(uid);
                    if !(!(jobs).is_empty()) {
                        return Some(workshop_action_failed(
                            &(serde_json::Value::String(
                                ("委託加工中の品目がありません。").to_string(),
                            )),
                        ));
                    }
                    let mut extra_boost = 1.0;
                    {
                        __xlate_install_exc_hook();
                        let mut __try_ret_79: Option<String> = None;
                        let mut __try_pend_80: Option<Box<dyn std::any::Any + Send>> = None;
                        let __try_res_78 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<String> {
                                if self._item_store().has_effect(
                                    uid,
                                    crate::core::general::items::items::CRAFT_CATALYST_EFFECT,
                                    { None },
                                ) {
                                    extra_boost = crate::core::general::items::items::CRAFT_CATALYST_MULTIPLIER;
                                }
                                None
                            },
                        ));
                        match __try_res_78 {
                            Ok(__r) => {
                                if __r.is_some() {
                                    __try_ret_79 = __r;
                                } else {
                                }
                            }
                            Err(__payload) => {
                                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                    let __exc = __exc.clone();
                                    if __xlate_exc_matches(&__exc, "Exception") {
                                        let __h_res_81 = std::panic::catch_unwind(
                                            std::panic::AssertUnwindSafe(|| -> Option<String> {
                                                extra_boost = 1.0;
                                                None
                                            }),
                                        );
                                        match __h_res_81 {
                                            Ok(__hr) => {
                                                __try_ret_79 = __hr;
                                            }
                                            Err(__hp) => {
                                                __try_pend_80 = Some(__hp);
                                            }
                                        }
                                    } else {
                                        __try_pend_80 = Some(__payload);
                                    }
                                } else {
                                    __try_pend_80 = Some(__payload);
                                }
                            }
                        }
                        if let Some(__p) = __try_pend_80 {
                            std::panic::resume_unwind(__p);
                        }
                        if let Some(__v) = __try_ret_79 {
                            return Some(__v);
                        }
                    }
                    let mut results = (self.workshop_store)
                        .as_ref()
                        .expect("NoneType has no attribute")
                        .claim_commissions(self._item_store(), uid, { None }, extra_boost);
                    if !(!(results).is_empty()) {
                        return Some(workshop_action_failed(
                            &(serde_json::Value::String(
                                ("まだ完了した委託加工がありません。").to_string(),
                            )),
                        ));
                    }
                    let mut lines = vec![format!(
                        "{} **委託加工を {} 件受け取りました**",
                        SUCCESS,
                        ((results).len() as i64)
                    )];
                    for result in results {
                        let (mut a, mut b) = {
                            let __seq = &((result)
                                .get("inputs")
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("'{}'", "inputs"))
                                })
                                .clone());
                            (
                                __seq.get(0).cloned().unwrap_or(serde_json::Value::Null),
                                __seq.get(1).cloned().unwrap_or(serde_json::Value::Null),
                            )
                        };
                        let mut names = format!("{} ＋ {}", _item_name(a), _item_name(b));
                        let mut outcome = format!(
                            "{} ×{}",
                            _item_name(
                                (result)
                                    .get("item")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "item")
                                    ))
                                    .clone()
                            ),
                            __str_of(
                                &(result)
                                    .get("count")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "count")
                                    ))
                                    .clone()
                            )
                        );
                        let mut mark = if __truthy(
                            &((result)
                                .get("rare")
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("'{}'", "rare"))
                                })
                                .clone()),
                        ) {
                            "✨ "
                        } else {
                            ""
                        };
                        lines.push(format!("・{}{} → **{}**", mark, names, outcome));
                    }
                    return Some(lines.join("\n"));
                    None
                },
            ));
            match __try_res_75 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_76 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "items_core.ItemError") {
                            let __h_res_82 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    let exc: String = __exc.msg.clone();
                                    return Some(workshop_action_failed(
                                        &(serde_json::to_value(&(exc)).unwrap()),
                                    ));
                                    None
                                }),
                            );
                            match __h_res_82 {
                                Ok(__hr) => {
                                    __try_ret_76 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_77 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_83 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<String> {
                                    __data_logger().exception(&format!(
                                        "workshop: 委託加工の受け取りに失敗 user={}",
                                        uid
                                    ));
                                    return Some(workshop_action_failed(&(serde_json::Value::String(("受け取り中にエラーが発生しました。時間をおいて再試行してください。").to_string()))));
                                    None
                                }),
                            );
                            match __h_res_83 {
                                Ok(__hr) => {
                                    __try_ret_76 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_77 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_77 = Some(__payload);
                        }
                    } else {
                        __try_pend_77 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_77 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_76 {
                return __v;
            }
        }
        unreachable!();
    }
}

pub async fn setup(bot: __XlateBot) {
    {
        let __bot = bot.clone();
        __bot.add_cog(WorkshopCog::new(bot, { None }, { None }).__xlate_cog_meta())
    };
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _item_name = crate::core::general::economy_helpers::item_name;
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
