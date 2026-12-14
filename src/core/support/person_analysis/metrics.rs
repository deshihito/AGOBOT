//! 交流グラフの指標計算（純関数・表示時にギルドのグラフからその場で計算）。
//!
//! 入力は辺辞書 ``{発信者ID: {相手ID: 回数}}``（int キー）。保存形式
//! （store.py）からは独立させ、既知の小グラフで単体テストできるようにする。
//!
//! 判断メモ:
//! - PageRank は重み付き（辺の回数を遷移確率へ反映する）。damping 0.85。
//! - 媒介中心性は Brandes 法・**重みなし**・有向。重み付き最短路は「よく
//!   絡む相手ほど遠い」という逆向きの解釈になりやすいため、関係の有無
//!   だけで媒介性を測る。ノード数が ``BETWEENNESS_MAX_NODES`` を超える
//!   ギルドでは計算せず None を返し、表示側で「—」に落とす（負荷ガード）。
//! - クラスタは無向化した弱連結成分を規模順に C1, C2, … とラベルする。

use std::collections::HashMap;

use std::collections::HashSet;

use serde_json::Value;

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

#[allow(dead_code)]
#[derive(Clone, Debug)]
pub struct __XlateDeque<T> {
    items: std::collections::VecDeque<T>,
    maxlen: Option<i64>,
}
impl<T> __XlateDeque<T> {
    pub fn new(maxlen: Option<i64>) -> Self {
        if let Some(__m) = maxlen {
            if __m < 0 {
                __xlate_raise("ValueError", "maxlen must be non-negative".to_string());
            }
        }
        Self {
            items: std::collections::VecDeque::new(),
            maxlen,
        }
    }
    pub fn from_vec(__v: Vec<T>, maxlen: Option<i64>) -> Self {
        let mut __d = Self::new(maxlen);
        for __x in __v {
            __d.append(__x);
        }
        __d
    }
    pub fn append(&mut self, __x: T) {
        if self.maxlen == Some(0) {
            return;
        }
        self.items.push_back(__x);
        if let Some(__m) = self.maxlen {
            while self.items.len() as i64 > __m {
                self.items.pop_front();
            }
        }
    }
    pub fn appendleft(&mut self, __x: T) {
        if self.maxlen == Some(0) {
            return;
        }
        self.items.push_front(__x);
        if let Some(__m) = self.maxlen {
            while self.items.len() as i64 > __m {
                self.items.pop_back();
            }
        }
    }
    pub fn extend(&mut self, __v: Vec<T>) {
        for __x in __v {
            self.append(__x);
        }
    }
    pub fn extendleft(&mut self, __v: Vec<T>) {
        for __x in __v {
            self.appendleft(__x);
        }
    }
    pub fn pop(&mut self) -> T {
        match self.items.pop_back() {
            Some(__x) => __x,
            None => __xlate_raise("IndexError", "pop from an empty deque".to_string()),
        }
    }
    pub fn popleft(&mut self) -> T {
        match self.items.pop_front() {
            Some(__x) => __x,
            None => __xlate_raise("IndexError", "pop from an empty deque".to_string()),
        }
    }
    pub fn set(&mut self, __idx: i64, __x: T) {
        let __len = self.items.len() as i64;
        let __i = if __idx < 0 { __len + __idx } else { __idx };
        if __i < 0 || __i >= __len {
            __xlate_raise("IndexError", "deque index out of range".to_string());
        }
        self.items[__i as usize] = __x;
    }
    pub fn remove_at(&mut self, __idx: i64) {
        let __len = self.items.len() as i64;
        let __i = if __idx < 0 { __len + __idx } else { __idx };
        if __i < 0 || __i >= __len {
            __xlate_raise("IndexError", "deque index out of range".to_string());
        }
        self.items.remove(__i as usize);
    }
    pub fn clear(&mut self) {
        self.items.clear();
    }
    pub fn reverse(&mut self) {
        self.items.make_contiguous().reverse();
    }
    pub fn rotate(&mut self, __n: i64) {
        let __len = self.items.len() as i64;
        if __len <= 1 {
            return;
        }
        let __k = __n.rem_euclid(__len) as usize;
        self.items.rotate_right(__k);
    }
    pub fn len(&self) -> i64 {
        self.items.len() as i64
    }
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }
    pub fn maxlen(&self) -> Option<i64> {
        self.maxlen
    }
}
impl<T: Clone> __XlateDeque<T> {
    pub fn to_vec(&self) -> Vec<T> {
        self.items.iter().cloned().collect()
    }
    pub fn copy(&self) -> Self {
        self.clone()
    }
    pub fn get(&self, __idx: i64) -> T {
        let __len = self.items.len() as i64;
        let __i = if __idx < 0 { __len + __idx } else { __idx };
        if __i < 0 || __i >= __len {
            __xlate_raise("IndexError", "deque index out of range".to_string());
        }
        self.items[__i as usize].clone()
    }
}
impl<T: PartialEq> __XlateDeque<T> {
    pub fn contains(&self, __x: &T) -> bool {
        self.items.contains(__x)
    }
    pub fn count(&self, __x: &T) -> i64 {
        self.items.iter().filter(|__y| *__y == __x).count() as i64
    }
    pub fn remove(&mut self, __x: &T, __msg: String) {
        match self.items.iter().position(|__y| __y == __x) {
            Some(__i) => {
                self.items.remove(__i);
            }
            None => __xlate_raise("ValueError", __msg),
        }
    }
    pub fn index_of(&self, __x: &T, __start: i64, __stop: Option<i64>, __msg: String) -> i64 {
        let __len = self.items.len() as i64;
        let mut __s = if __start < 0 {
            __len + __start
        } else {
            __start
        };
        if __s < 0 {
            __s = 0;
        }
        let mut __e = match __stop {
            None => __len,
            Some(__v) => {
                if __v < 0 {
                    __len + __v
                } else {
                    __v
                }
            }
        };
        if __e > __len {
            __e = __len;
        }
        let mut __i = __s;
        while __i < __e {
            if &self.items[__i as usize] == __x {
                return __i;
            }
            __i += 1;
        }
        __xlate_raise("ValueError", __msg)
    }
}
impl<T: std::fmt::Debug> std::fmt::Display for __XlateDeque<T> {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // CPython repr: deque([1, 2]) / deque([1, 2], maxlen=3).
        // Element Debug matches repr for the modelled scalar
        // and container element types.
        let __items: Vec<String> = self.items.iter().map(|__x| format!("{:?}", __x)).collect();
        match self.maxlen {
            Some(__m) => write!(__f, "deque([{}], maxlen={})", __items.join(", "), __m),
            None => write!(__f, "deque([{}])", __items.join(", ")),
        }
    }
}
impl<T: PartialEq> PartialEq for __XlateDeque<T> {
    fn eq(&self, __other: &Self) -> bool {
        self.items == __other.items
    }
}
impl<T: serde::Serialize> serde::Serialize for __XlateDeque<T> {
    fn serialize<S: serde::Serializer>(&self, __serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeSeq;
        let mut __seq = __serializer.serialize_seq(Some(self.items.len()))?;
        for __x in &self.items {
            __seq.serialize_element(__x)?;
        }
        __seq.end()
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

// import collections (mapped)

// import dataclasses (mapped)

pub const DAMPING: f64 = 0.85;

pub const BETWEENNESS_MAX_NODES: i64 = 2000;

pub fn nodes_of(edges: HashMap<i64, HashMap<i64, i64>>) -> HashSet<i64> {
    let mut nodes: HashSet<i64> = (edges)
        .keys()
        .cloned()
        .collect::<Vec<_>>()
        .into_iter()
        .copied()
        .collect::<std::collections::HashSet<_>>();
    for outs in edges.values().cloned().collect::<Vec<_>>() {
        nodes.extend(outs.iter().cloned());
    }
    nodes
}

pub fn out_total(edges: HashMap<i64, HashMap<i64, i64>>, user_id: i64) -> i64 {
    edges
        .get(&user_id)
        .cloned()
        .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
        .values()
        .into_iter()
        .sum::<i64>()
}

pub fn in_total(edges: HashMap<i64, HashMap<i64, i64>>, user_id: i64) -> i64 {
    edges
        .values()
        .cloned()
        .collect::<Vec<_>>()
        .iter()
        .map(|outs| outs.get(&user_id).cloned().unwrap_or(0))
        .sum::<i64>()
}

pub fn pagerank(
    edges: HashMap<i64, HashMap<i64, i64>>,
    damping: f64,
    tol: f64,
    max_iter: i64,
) -> HashMap<i64, f64> {
    let mut nodes = {
        let mut __v = nodes_of(edges).iter().cloned().collect::<Vec<_>>();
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
    };
    let mut n = ((nodes).len() as i64);
    if n == 0 {
        return HashMap::new();
    }
    let mut out_weight = nodes
        .iter()
        .map(|u| {
            (
                (*u),
                edges
                    .get(&(*u))
                    .cloned()
                    .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
                    .values()
                    .into_iter()
                    .sum::<i64>(),
            )
        })
        .collect::<std::collections::HashMap<_, _>>();
    let mut rank = nodes
        .iter()
        .map(|u| ((*u), __truediv(1.0, (n as f64))))
        .collect::<std::collections::HashMap<_, _>>();
    let mut base = __truediv(1.0 - damping, (n as f64));
    for _ in 0..max_iter {
        let mut dangling = nodes
            .iter()
            .filter(|u| {
                out_weight
                    .get(&(**u))
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", (**u))))
                    .clone()
                    == 0
            })
            .map(|u| {
                rank.get(&(*u))
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", (*u))))
                    .clone()
            })
            .sum::<i64>();
        let mut new = nodes
            .iter()
            .map(|v| ((*v), base + __truediv(damping * dangling, (n as f64))))
            .collect::<std::collections::HashMap<_, _>>();
        for u in nodes {
            let mut weight = out_weight
                .get(&u)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", u)))
                .clone();
            if weight == 0 {
                continue;
            }
            let mut share = __truediv(
                damping
                    * rank
                        .get(&u)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", u)))
                        .clone(),
                (weight as f64),
            );
            for (v, w) in edges
                .get(&u)
                .cloned()
                .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
                .iter()
            {
                {
                    let __v = share * w;
                    let __slot = new
                        .get_mut(&v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", "key not found".to_string()));
                    *__slot += __v;
                }
            }
        }
        let mut delta = nodes
            .iter()
            .map(|v| {
                (new.get(&(*v))
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", (*v))))
                    .clone()
                    - rank
                        .get(&(*v))
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", (*v))))
                        .clone())
                .abs()
            })
            .sum::<i64>();
        rank = new;
        if delta < tol {
            break;
        }
    }
    rank
}

pub fn betweenness(
    edges: HashMap<i64, HashMap<i64, i64>>,
    max_nodes: i64,
) -> Option<HashMap<i64, f64>> {
    let mut nodes = nodes_of(edges);
    if ((nodes).len() as i64) > max_nodes {
        return { None };
    }
    let mut adjacency = nodes
        .iter()
        .map(|u| {
            ((*u), {
                let mut __v = edges
                    .get(&(*u))
                    .cloned()
                    .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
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
            })
        })
        .collect::<std::collections::HashMap<_, _>>();
    let mut centrality = nodes
        .iter()
        .map(|v| ((*v), 0.0))
        .collect::<std::collections::HashMap<_, _>>();
    for s in {
        let mut __v = nodes.iter().cloned().collect::<Vec<_>>();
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
    } {
        let mut stack: Vec<i64> = Vec::<i64>::new();
        let mut predecessors: HashMap<i64, Vec<i64>> = nodes
            .iter()
            .map(|w| ((*w), vec![]))
            .collect::<std::collections::HashMap<_, _>>(
        );
        let mut sigma = nodes
            .iter()
            .cloned()
            .map(|__k| (__k.clone(), (0).clone()))
            .collect::<std::collections::HashMap<i64, i64>>();
        sigma.insert(s, 1);
        let mut dist = nodes
            .iter()
            .cloned()
            .map(|__k| (__k.clone(), (-1).clone()))
            .collect::<std::collections::HashMap<i64, i64>>();
        dist.insert(s, 0);
        let mut queue = __XlateDeque::from_vec(vec![s].iter().cloned().collect::<Vec<i64>>(), None);
        while !(queue).is_empty() {
            let mut v = (queue).popleft();
            stack.push(v);
            for w in adjacency.get(v, ()) {
                if dist
                    .get(&w)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                    .clone()
                    < 0
                {
                    queue.push(w);
                    dist.insert(
                        w,
                        dist.get(&v)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                            .clone()
                            + 1,
                    );
                }
                if dist
                    .get(&w)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                    .clone()
                    == dist
                        .get(&v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                        .clone()
                        + 1
                {
                    {
                        let __v = sigma
                            .get(&v)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                            .clone();
                        let __slot = sigma.get_mut(&w).unwrap_or_else(|| {
                            __xlate_raise("KeyError", "key not found".to_string())
                        });
                        *__slot += __v;
                    }
                    predecessors
                        .get(&w)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                        .clone()
                        .push(v);
                }
            }
        }
        let mut delta = nodes
            .iter()
            .cloned()
            .map(|__k| (__k.clone(), (0.0).clone()))
            .collect::<std::collections::HashMap<i64, f64>>();
        while !(stack).is_empty() {
            let mut w = stack.pop().unwrap();
            for v in predecessors
                .get(&w)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                .clone()
            {
                {
                    let __v = __truediv(
                        (sigma
                            .get(&v)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", v)))
                            .clone() as f64),
                        (sigma
                            .get(&w)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                            .clone() as f64),
                    ) * (1.0
                        + delta
                            .get(&w)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                            .clone());
                    let __slot = delta
                        .get_mut(&v)
                        .unwrap_or_else(|| __xlate_raise("KeyError", "key not found".to_string()));
                    *__slot += __v;
                }
            }
            if w != s {
                {
                    let __v = delta
                        .get(&w)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", w)))
                        .clone();
                    let __slot = centrality
                        .get_mut(&w)
                        .unwrap_or_else(|| __xlate_raise("KeyError", "key not found".to_string()));
                    *__slot += __v;
                }
            }
        }
    }
    let mut n = ((nodes).len() as i64);
    if n > 2 {
        let mut scale = __truediv(1.0, ((n - 1) * (n - 2) as f64));
        centrality = centrality
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .iter()
            .filter_map(|__comp_item| {
                let (v, c) = __comp_item.clone();
                Some((v, c * scale))
            })
            .collect::<std::collections::HashMap<_, _>>();
    }
    Some(centrality)
}

pub fn components(edges: HashMap<i64, HashMap<i64, i64>>) -> HashMap<i64, (String, i64)> {
    let mut undirected: HashMap<i64, HashSet<i64>> = HashMap::new();
    for (src, outs) in edges.iter() {
        undirected
            .entry(src)
            .or_insert({
                let __src: HashSet<Value> = (std::collections::HashSet::new());
                __src
                    .into_iter()
                    .map(|__x| (__x).as_i64().unwrap())
                    .collect::<HashSet<i64>>()
            })
            .clone();
        for dst in (outs).keys().cloned().collect::<Vec<_>>().into_iter() {
            undirected
                .entry(dst)
                .or_insert({
                    let __src: HashSet<Value> = (std::collections::HashSet::new());
                    __src
                        .into_iter()
                        .map(|__x| (__x).as_i64().unwrap())
                        .collect::<HashSet<i64>>()
                })
                .clone();
            {
                undirected
                    .get(&src)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", src)))
                    .clone()
                    .insert(dst);
            };
            {
                undirected
                    .get(&dst)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", dst)))
                    .clone()
                    .insert(src);
            };
        }
    }
    let mut seen: HashSet<i64> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| (__x).as_i64().unwrap())
            .collect::<HashSet<i64>>()
    };
    let mut groups: Vec<HashSet<i64>> = Vec::<HashSet<i64>>::new();
    for start in {
        let mut __v = undirected.clone();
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
    } {
        if seen.contains(&start) {
            continue;
        }
        let mut group: HashSet<i64> = {
            let __src: HashSet<Value> = (std::collections::HashSet::new());
            __src
                .into_iter()
                .map(|__x| (__x).as_i64().unwrap())
                .collect::<HashSet<i64>>()
        };
        let mut stack = vec![start];
        {
            seen.insert(start);
        };
        while !(stack).is_empty() {
            let mut current = stack.pop().unwrap();
            {
                group.insert(current);
            };
            for neighbor in undirected
                .get(&current)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", current)))
                .clone()
                .iter()
                .cloned()
            {
                if !seen.contains(&neighbor) {
                    {
                        seen.insert(neighbor);
                    };
                    stack.push(neighbor);
                }
            }
        }
        groups.push(group.clone());
    }
    groups.sort_by_cached_key(|g| {
        (
            -((*g).len() as i64),
            (*g).iter()
                .cloned()
                .reduce(|__a: i64, __b: i64| {
                    if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Less) {
                        __b
                    } else {
                        __a
                    }
                })
                .unwrap_or_else(|| {
                    __xlate_raise("ValueError", "min() iterable argument is empty".to_string())
                }),
        )
    });
    let mut result: HashMap<i64, (String, i64)> = HashMap::new();
    for (index, group) in groups
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 1, __x))
    {
        for user_id in group.iter().cloned() {
            result.insert(user_id, (format!("C{}", index), ((group).len() as i64)));
        }
    }
    result
}

pub fn top_partners(
    edges: HashMap<i64, HashMap<i64, i64>>,
    user_id: i64,
    limit: i64,
) -> Vec<(i64, i64, i64)> {
    let mut partners: HashMap<i64, Vec<i64>> = HashMap::new();
    for (other, sent) in edges
        .get(&user_id)
        .cloned()
        .unwrap_or(serde_json::Value::Object(vec![].into_iter().collect()))
        .iter()
    {
        if other != user_id {
            partners.entry(other).or_insert(vec![0, 0]).clone()[0 as usize] = sent;
        }
    }
    for (other, outs) in edges.iter() {
        if other == user_id {
            continue;
        }
        let mut received = outs.get(&user_id).cloned().unwrap_or(0);
        if (received != 0) {
            partners.entry(other).or_insert(vec![0, 0]).clone()[1 as usize] = received;
        }
    }
    let mut rows = partners
        .iter()
        .map(|(__k, __v)| (__k.clone(), __v.clone()))
        .collect::<Vec<_>>()
        .iter()
        .filter_map(|__comp_item| {
            let (other, counts) = __comp_item.clone();
            Some((
                other,
                __xlate_index(&counts, 0 as i64),
                __xlate_index(&counts, 1 as i64),
            ))
        })
        .collect::<Vec<_>>();
    rows.sort_by_cached_key(|row| (-((*row).1 + (*row).2), -(*row).1, (*row).0));
    __xlate_slice_vec(&rows, None, Some(limit as i64), None)
}

pub fn peak_hours(hist: Option<Vec<i64>>, limit: i64) -> Vec<i64> {
    let mut indexed = {
        let __v = (hist).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            {
                let __src: Vec<i64> = (__v.unwrap());
                __src
                    .into_iter()
                    .map(|__x| serde_json::to_value(&(__x)).unwrap())
                    .collect::<Vec<Value>>()
            }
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
    .enumerate()
    .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
    .collect::<Vec<_>>()
    .iter()
    .filter_map(|__comp_item| {
        let (hour, count) = __comp_item.clone();
        if __xlate_value_compare(">", &count, &serde_json::to_value(&(0)).unwrap()) {
            Some((count, hour))
        } else {
            None
        }
    })
    .collect::<Vec<_>>();
    indexed.sort_by_cached_key(|item| (__xlate_value_unary("-", &(*item).0), (*item).1));
    __xlate_slice_vec(&indexed, None, Some(limit as i64), None)
        .iter()
        .filter_map(|__comp_item| {
            let (_count, hour) = __comp_item.clone();
            Some(hour)
        })
        .collect::<Vec<_>>()
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct PersonMetrics {
    pub sent: i64,
    pub received: i64,
    pub pagerank: f64,
    pub betweenness: Option<f64>,
    pub cluster_label: Option<String>,
    pub cluster_size: i64,
    pub partners: Vec<(i64, i64, i64)>,
}
impl std::fmt::Display for PersonMetrics {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "PersonMetrics(")?;
        write!(__f, "sent={}", self.sent)?;
        write!(__f, ", ")?;
        write!(__f, "received={}", self.received)?;
        write!(__f, ", ")?;
        write!(__f, "pagerank={}", __xlate_fmt_f64(self.pagerank))?;
        write!(__f, ", ")?;
        write!(__f, "betweenness={:?}", self.betweenness)?;
        write!(__f, ", ")?;
        write!(__f, "cluster_label={:?}", self.cluster_label)?;
        write!(__f, ", ")?;
        write!(__f, "cluster_size={}", self.cluster_size)?;
        write!(__f, ", ")?;
        write!(__f, "partners={:?}", self.partners)?;
        write!(__f, ")")
    }
}
impl PersonMetrics {
    pub fn __xlate_placeholder() -> Self {
        Self {
            sent: 0i64,
            received: 0i64,
            pagerank: 0.0f64,
            betweenness: None,
            cluster_label: None,
            cluster_size: 0i64,
            partners: Vec::new(),
        }
    }
    pub fn new(
        sent: i64,
        received: i64,
        pagerank: f64,
        betweenness: Option<f64>,
        cluster_label: Option<String>,
        cluster_size: i64,
        partners: Vec<(i64, i64, i64)>,
    ) -> Self {
        Self {
            sent,
            received,
            pagerank,
            betweenness,
            cluster_label,
            cluster_size,
            partners,
        }
    }
}

pub fn analyze(edges: HashMap<i64, HashMap<i64, i64>>, user_id: i64) -> PersonMetrics {
    let mut ranks = pagerank(edges, 0.85, 0.000001, 100);
    let mut centrality = betweenness(edges, 2000);
    let mut clusters = components(edges);
    let (mut label, mut size) = clusters
        .get(&user_id)
        .cloned()
        .map(|__v| {
            let __t = (__v);
            (Some(__t.0), __t.1)
        })
        .unwrap_or({
            let __t = (((), 0));
            (
                {
                    let _ = (__t.0);
                    None
                },
                __t.1,
            )
        });
    PersonMetrics::new(
        out_total(edges, user_id),
        in_total(edges, user_id),
        ranks.get(&user_id).cloned().unwrap_or(0.0),
        if centrality.is_some() {
            Some(
                centrality
                    .clone()
                    .unwrap()
                    .get(&user_id)
                    .cloned()
                    .unwrap_or(0.0),
            )
        } else {
            {
                let _ = (());
                None
            }
        },
        label,
        size,
        top_partners(edges, user_id, 6),
    )
}

fn main() {}
