//! AGOBOT Web のビルド状態を JSON に書き出す（deploy-web.sh から呼ばれる）。
//!
//! 実行中の Web サーバー（旧リリース）がこのファイルを読み、ビルド中の PR 番号を
//! 全ページ共通バナーと /status に表示する。書き込みは一時ファイル + rename で
//! 原子的に行い、読み手が書きかけの JSON を掴まないようにする。
//!
//! 使い方:
//!   write_build_status.py --path /srv/supabase-data/agobot-web/build-status.json       --repo ~/BOT --state building [--head <sha>] [--base <sha>]
//!
//! --base..--head のコミット件名・本文から PR 番号を集める。GitHub のマージ
//! コミットは件名が "Merge pull request #123 from ..." で PR タイトルが本文に
//! 入るため、タイトルは本文の先頭行を優先する。スカッシュマージ "(#123)" 形式
//! では件名自体がタイトルになる。

use std::collections::HashSet;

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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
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

// ===== argparse runtime (CPython 3.12 semantics) =====
#[derive(Clone)]
#[allow(dead_code)]
enum __XlateArgValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Path(String),
    List(Vec<__XlateArgValue>),
    Dict(Vec<(String, __XlateArgValue)>),
    Func(fn(__XlateArgs) -> i64),
    Suppress,
}
#[allow(dead_code)]
impl __XlateArgValue {
    fn from_string(__s: String) -> Self {
        __XlateArgValue::Str(__s)
    }
    fn from_str(__s: &str) -> Self {
        __XlateArgValue::Str(__s.to_string())
    }
    fn from_i64(__v: i64) -> Self {
        __XlateArgValue::Int(__v)
    }
    fn from_f64(__v: f64) -> Self {
        __XlateArgValue::Float(__v)
    }
    fn from_bool(__v: bool) -> Self {
        __XlateArgValue::Bool(__v)
    }
    fn from_path(__p: std::path::PathBuf) -> Self {
        __XlateArgValue::Path(__xlate_arg_normalize_path(&__p.to_string_lossy()))
    }
    fn from_opt_string(__v: Option<String>) -> Self {
        match __v {
            Some(__s) => __XlateArgValue::Str(__s),
            None => __XlateArgValue::Null,
        }
    }
    fn from_opt_i64(__v: Option<i64>) -> Self {
        match __v {
            Some(__n) => __XlateArgValue::Int(__n),
            None => __XlateArgValue::Null,
        }
    }
    fn from_opt_f64(__v: Option<f64>) -> Self {
        match __v {
            Some(__n) => __XlateArgValue::Float(__n),
            None => __XlateArgValue::Null,
        }
    }
    fn from_opt_bool(__v: Option<bool>) -> Self {
        match __v {
            Some(__b) => __XlateArgValue::Bool(__b),
            None => __XlateArgValue::Null,
        }
    }
    fn from_opt_path(__v: Option<std::path::PathBuf>) -> Self {
        match __v {
            Some(__p) => __XlateArgValue::from_path(__p),
            None => __XlateArgValue::Null,
        }
    }
    fn from_vec_string(__v: Vec<String>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::Str).collect())
    }
    fn from_vec_i64(__v: Vec<i64>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::Int).collect())
    }
    fn from_vec_f64(__v: Vec<f64>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::Float).collect())
    }
    fn from_vec_bool(__v: Vec<bool>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::Bool).collect())
    }
    fn from_vec_path(__v: Vec<std::path::PathBuf>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::from_path).collect())
    }
    fn truthy(&self) -> bool {
        match self {
            __XlateArgValue::Null | __XlateArgValue::Suppress => false,
            __XlateArgValue::Bool(__b) => *__b,
            __XlateArgValue::Int(__n) => *__n != 0,
            __XlateArgValue::Float(__f) => *__f != 0.0,
            __XlateArgValue::Str(__s) | __XlateArgValue::Path(__s) => !__s.is_empty(),
            __XlateArgValue::List(__xs) => !__xs.is_empty(),
            __XlateArgValue::Dict(__xs) => !__xs.is_empty(),
            __XlateArgValue::Func(_) => true,
        }
    }
    fn py_eq(&self, __other: &__XlateArgValue) -> bool {
        use __XlateArgValue as V;
        match (self, __other) {
            (V::Null, V::Null) => true,
            (V::Suppress, V::Suppress) => true,
            (V::Str(__a), V::Str(__b)) => __a == __b,
            (V::Path(__a), V::Path(__b)) => __a == __b,
            (V::List(__a), V::List(__b)) => {
                __a.len() == __b.len()
                    && __a.iter().zip(__b.iter()).all(|(__x, __y)| __x.py_eq(__y))
            }
            (V::Dict(__a), V::Dict(__b)) => {
                __a.len() == __b.len()
                    && __a.iter().all(|(__k, __v)| {
                        __b.iter()
                            .find(|(__k2, _)| __k2 == __k)
                            .is_some_and(|(_, __v2)| __v.py_eq(__v2))
                    })
            }
            (V::Func(__a), V::Func(__b)) => std::ptr::fn_addr_eq(*__a, *__b),
            _ => match (self.as_f64_lossy(), __other.as_f64_lossy()) {
                (Some(__a), Some(__b)) => __a == __b,
                _ => false,
            },
        }
    }
    fn as_f64_lossy(&self) -> Option<f64> {
        match self {
            __XlateArgValue::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
            __XlateArgValue::Int(__n) => Some(*__n as f64),
            __XlateArgValue::Float(__f) => Some(*__f),
            _ => None,
        }
    }
    fn type_name(&self) -> &'static str {
        match self {
            __XlateArgValue::Null => "NoneType",
            __XlateArgValue::Bool(_) => "bool",
            __XlateArgValue::Int(_) => "int",
            __XlateArgValue::Float(_) => "float",
            __XlateArgValue::Str(_) => "str",
            __XlateArgValue::Path(_) => "PosixPath",
            __XlateArgValue::List(_) => "list",
            __XlateArgValue::Dict(_) => "dict",
            __XlateArgValue::Func(_) => "function",
            __XlateArgValue::Suppress => "str",
        }
    }
    fn py_repr(&self) -> String {
        match self {
            __XlateArgValue::Null => "None".to_string(),
            __XlateArgValue::Bool(__b) => {
                if *__b {
                    "True".to_string()
                } else {
                    "False".to_string()
                }
            }
            __XlateArgValue::Int(__n) => __n.to_string(),
            __XlateArgValue::Float(__f) => __xlate_arg_fmt_f64(*__f),
            __XlateArgValue::Str(__s) => __xlate_arg_repr_str(__s),
            __XlateArgValue::Path(__s) => format!("PosixPath({})", __xlate_arg_repr_str(__s)),
            __XlateArgValue::List(__xs) => {
                let __parts: Vec<String> = __xs.iter().map(|__x| __x.py_repr()).collect();
                format!("[{}]", __parts.join(", "))
            }
            __XlateArgValue::Dict(__xs) => {
                let __parts: Vec<String> = __xs
                    .iter()
                    .map(|(__k, __v)| format!("{}: {}", __xlate_arg_repr_str(__k), __v.py_repr()))
                    .collect();
                format!("{{{}}}", __parts.join(", "))
            }
            __XlateArgValue::Func(__f) => format!("<function at {:p}>", *__f as *const ()),
            __XlateArgValue::Suppress => "'==SUPPRESS=='".to_string(),
        }
    }
    fn py_str(&self) -> String {
        match self {
            __XlateArgValue::Str(__s) | __XlateArgValue::Path(__s) => __s.clone(),
            __XlateArgValue::Suppress => "==SUPPRESS==".to_string(),
            _ => self.py_repr(),
        }
    }
}
#[allow(dead_code)]
impl std::fmt::Display for __XlateArgValue {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_str())
    }
}
#[allow(dead_code)]
impl std::fmt::Debug for __XlateArgValue {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_repr())
    }
}
#[allow(dead_code)]
impl PartialEq for __XlateArgValue {
    fn eq(&self, __other: &Self) -> bool {
        self.py_eq(__other)
    }
}
#[allow(dead_code)]
fn __xlate_arg_repr_str(__s: &str) -> String {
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
#[allow(dead_code)]
fn __xlate_arg_fmt_f64(__v: f64) -> String {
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
            let __mant = if __mant.contains('.') {
                __mant.to_string()
            } else {
                format!("{}.0", __mant)
            };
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
fn __xlate_arg_normalize_path(__s: &str) -> String {
    // PurePosixPath normalization: collapse empty and '.' components,
    // keep '..', preserve a leading '//' (exactly two slashes).
    let __bytes = __s.as_bytes();
    let mut __prefix = "";
    let mut __rest = __s;
    if __s.starts_with("//") && !__s.starts_with("///") {
        __prefix = "//";
        __rest = &__s[2..];
    } else if __s.starts_with('/') {
        __prefix = "/";
        __rest = __s.trim_start_matches('/');
    }
    let _ = __bytes;
    let __parts: Vec<&str> = __rest
        .split('/')
        .filter(|__p| !__p.is_empty() && *__p != ".")
        .collect();
    if __parts.is_empty() {
        if __prefix.is_empty() {
            ".".to_string()
        } else {
            __prefix.to_string()
        }
    } else {
        format!("{}{}", __prefix, __parts.join("/"))
    }
}
#[allow(dead_code)]
fn __xlate_arg_parse_int(__s: &str) -> Option<i64> {
    let __t = __s.trim();
    if __t.is_empty() {
        return None;
    }
    let (__sign, __digits) = match __t.strip_prefix('+') {
        Some(__r) => (1i128, __r),
        None => match __t.strip_prefix('-') {
            Some(__r) => (-1i128, __r),
            None => (1i128, __t),
        },
    };
    if __digits.is_empty()
        || __digits.starts_with('_')
        || __digits.ends_with('_')
        || __digits.contains("__")
    {
        return None;
    }
    let mut __val: i128 = 0;
    for __c in __digits.chars() {
        if __c == '_' {
            continue;
        }
        let __d = __c.to_digit(10)? as i128;
        __val = __val.checked_mul(10)?.checked_add(__d)?;
        if __val > (i64::MAX as i128) + 1 {
            return None;
        }
    }
    let __val = __sign * __val;
    if __val < i64::MIN as i128 || __val > i64::MAX as i128 {
        return None;
    }
    Some(__val as i64)
}
#[allow(dead_code)]
fn __xlate_arg_parse_float(__s: &str) -> Option<f64> {
    let __t = __s.trim();
    if __t.is_empty() {
        return None;
    }
    let __lower = __t.to_ascii_lowercase();
    let __body = __lower
        .strip_prefix('+')
        .or_else(|| __lower.strip_prefix('-'))
        .unwrap_or(&__lower);
    let __neg = __lower.starts_with('-');
    match __body {
        "inf" | "infinity" => {
            return Some(if __neg {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            })
        }
        "nan" => return Some(f64::NAN),
        _ => {}
    }
    // Validate Python float grammar (digits with single underscores
    // between digits, optional fraction and exponent).
    let __valid_digits = |__part: &str| -> bool {
        !__part.is_empty()
            && !__part.starts_with('_')
            && !__part.ends_with('_')
            && !__part.contains("__")
            && __part.chars().all(|__c| __c.is_ascii_digit() || __c == '_')
    };
    let (__mant, __exp) = match __body.split_once(['e', 'E']) {
        Some((__m, __e)) => (__m, Some(__e)),
        None => (__body, None),
    };
    if let Some(__e) = __exp {
        let __e = __e
            .strip_prefix('+')
            .or_else(|| __e.strip_prefix('-'))
            .unwrap_or(__e);
        if !__valid_digits(__e) {
            return None;
        }
    }
    let __mant_ok = match __mant.split_once('.') {
        Some((__a, __b)) => {
            (__a.is_empty() || __valid_digits(__a))
                && (__b.is_empty() || __valid_digits(__b))
                && (!__a.is_empty() || !__b.is_empty())
        }
        None => __valid_digits(__mant),
    };
    if !__mant_ok {
        return None;
    }
    let __clean: String = __t.chars().filter(|__c| *__c != '_').collect();
    __clean.parse::<f64>().ok()
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateArgs {
    attrs: std::rc::Rc<std::cell::RefCell<Vec<(String, __XlateArgValue)>>>,
}
#[allow(dead_code)]
impl __XlateArgs {
    fn new(__attrs: Vec<(String, __XlateArgValue)>) -> Self {
        __XlateArgs {
            attrs: std::rc::Rc::new(std::cell::RefCell::new(__attrs)),
        }
    }
    fn empty() -> Self {
        __XlateArgs::new(Vec::new())
    }
    fn has_attr(&self, __name: &str) -> bool {
        self.attrs.borrow().iter().any(|(__k, _)| __k == __name)
    }
    fn get_value(&self, __name: &str) -> __XlateArgValue {
        match self.attrs.borrow().iter().find(|(__k, _)| __k == __name) {
            Some((_, __v)) => __v.clone(),
            None => __xlate_raise(
                "AttributeError",
                format!("'Namespace' object has no attribute '{}'", __name),
            ),
        }
    }
    fn set_value(&self, __name: &str, __value: __XlateArgValue) {
        let mut __attrs = self.attrs.borrow_mut();
        if let Some(__e) = __attrs.iter_mut().find(|(__k, _)| __k == __name) {
            __e.1 = __value;
        } else {
            __attrs.push((__name.to_string(), __value));
        }
    }
    fn del_attr(&self, __name: &str) {
        let mut __attrs = self.attrs.borrow_mut();
        if let Some(__i) = __attrs.iter().position(|(__k, _)| __k == __name) {
            __attrs.remove(__i);
        } else {
            drop(__attrs);
            __xlate_raise(
                "AttributeError",
                format!("'Namespace' object has no attribute '{}'", __name),
            );
        }
    }
    fn snapshot(&self) -> Vec<(String, __XlateArgValue)> {
        self.attrs.borrow().clone()
    }
    fn py_repr(&self) -> String {
        let __parts: Vec<String> = self
            .attrs
            .borrow()
            .iter()
            .map(|(__k, __v)| format!("{}={}", __k, __v.py_repr()))
            .collect();
        format!("Namespace({})", __parts.join(", "))
    }
    fn get_string(&self, __name: &str) -> String {
        match self.get_value(__name) {
            __XlateArgValue::Str(__s) | __XlateArgValue::Path(__s) => __s,
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not str", __name, __v.type_name()),
            ),
        }
    }
    fn get_opt_string(&self, __name: &str) -> Option<String> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __XlateArgValue::Str(__s) | __XlateArgValue::Path(__s) => Some(__s),
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not str", __name, __v.type_name()),
            ),
        }
    }
    fn get_i64(&self, __name: &str) -> i64 {
        match self.get_value(__name) {
            __XlateArgValue::Int(__n) => __n,
            __XlateArgValue::Bool(__b) => {
                if __b {
                    1
                } else {
                    0
                }
            }
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not int", __name, __v.type_name()),
            ),
        }
    }
    fn get_opt_i64(&self, __name: &str) -> Option<i64> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __XlateArgValue::Int(__n) => Some(__n),
            __XlateArgValue::Bool(__b) => Some(if __b { 1 } else { 0 }),
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not int", __name, __v.type_name()),
            ),
        }
    }
    fn get_f64(&self, __name: &str) -> f64 {
        match self.get_value(__name) {
            __XlateArgValue::Float(__f) => __f,
            __XlateArgValue::Int(__n) => __n as f64,
            __XlateArgValue::Bool(__b) => {
                if __b {
                    1.0
                } else {
                    0.0
                }
            }
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not float", __name, __v.type_name()),
            ),
        }
    }
    fn get_opt_f64(&self, __name: &str) -> Option<f64> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __XlateArgValue::Float(__f) => Some(__f),
            __XlateArgValue::Int(__n) => Some(__n as f64),
            __XlateArgValue::Bool(__b) => Some(if __b { 1.0 } else { 0.0 }),
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not float", __name, __v.type_name()),
            ),
        }
    }
    fn get_bool(&self, __name: &str) -> bool {
        self.get_value(__name).truthy()
    }
    fn get_opt_bool(&self, __name: &str) -> Option<bool> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __v => Some(__v.truthy()),
        }
    }
    fn get_path(&self, __name: &str) -> std::path::PathBuf {
        match self.get_value(__name) {
            __XlateArgValue::Path(__s) | __XlateArgValue::Str(__s) => std::path::PathBuf::from(__s),
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not Path", __name, __v.type_name()),
            ),
        }
    }
    fn get_opt_path(&self, __name: &str) -> Option<std::path::PathBuf> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __XlateArgValue::Path(__s) | __XlateArgValue::Str(__s) => {
                Some(std::path::PathBuf::from(__s))
            }
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not Path", __name, __v.type_name()),
            ),
        }
    }
    fn get_list(&self, __name: &str) -> Vec<__XlateArgValue> {
        match self.get_value(__name) {
            __XlateArgValue::List(__xs) => __xs,
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not list", __name, __v.type_name()),
            ),
        }
    }
    fn get_vec_string(&self, __name: &str) -> Vec<String> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| __v.py_str())
            .collect()
    }
    fn get_opt_vec_string(&self, __name: &str) -> Option<Vec<String>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_string(__name)),
        }
    }
    fn get_vec_i64(&self, __name: &str) -> Vec<i64> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| match __v {
                __XlateArgValue::Int(__n) => __n,
                __XlateArgValue::Bool(__b) => {
                    if __b {
                        1
                    } else {
                        0
                    }
                }
                __v => __xlate_raise(
                    "TypeError",
                    format!("element is {}, not int", __v.type_name()),
                ),
            })
            .collect()
    }
    fn get_opt_vec_i64(&self, __name: &str) -> Option<Vec<i64>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_i64(__name)),
        }
    }
    fn get_vec_f64(&self, __name: &str) -> Vec<f64> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| match __v.as_f64_lossy() {
                Some(__f) => __f,
                None => __xlate_raise(
                    "TypeError",
                    format!("element is {}, not float", __v.type_name()),
                ),
            })
            .collect()
    }
    fn get_opt_vec_f64(&self, __name: &str) -> Option<Vec<f64>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_f64(__name)),
        }
    }
    fn get_vec_bool(&self, __name: &str) -> Vec<bool> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| __v.truthy())
            .collect()
    }
    fn get_opt_vec_bool(&self, __name: &str) -> Option<Vec<bool>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_bool(__name)),
        }
    }
    fn get_vec_path(&self, __name: &str) -> Vec<std::path::PathBuf> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| match __v {
                __XlateArgValue::Path(__s) | __XlateArgValue::Str(__s) => {
                    std::path::PathBuf::from(__s)
                }
                __v => __xlate_raise(
                    "TypeError",
                    format!("element is {}, not Path", __v.type_name()),
                ),
            })
            .collect()
    }
    fn get_opt_vec_path(&self, __name: &str) -> Option<Vec<std::path::PathBuf>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_path(__name)),
        }
    }
    fn call_func(&self, __args: __XlateArgs) -> i64 {
        match self.get_value("func") {
            __XlateArgValue::Func(__f) => __f(__args),
            __v => __xlate_raise(
                "TypeError",
                format!("'{}' object is not callable", __v.type_name()),
            ),
        }
    }
    fn call_attr(&self, __name: &str, __args: __XlateArgs) -> i64 {
        match self.get_value(__name) {
            __XlateArgValue::Func(__f) => __f(__args),
            __v => __xlate_raise(
                "TypeError",
                format!("'{}' object is not callable", __v.type_name()),
            ),
        }
    }
    fn has_func(&self) -> bool {
        matches!(
            self.attrs.borrow().iter().find(|(__k, _)| __k == "func"),
            Some((_, __XlateArgValue::Func(_)))
        )
    }
}
#[allow(dead_code)]
impl std::fmt::Display for __XlateArgs {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_repr())
    }
}
#[allow(dead_code)]
impl std::fmt::Debug for __XlateArgs {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_repr())
    }
}
#[allow(dead_code)]
impl PartialEq for __XlateArgs {
    fn eq(&self, __other: &Self) -> bool {
        let __a = self.snapshot();
        let __b = __other.snapshot();
        __a.len() == __b.len()
            && __a.iter().all(|(__k, __v)| {
                __b.iter()
                    .find(|(__k2, _)| __k2 == __k)
                    .is_some_and(|(_, __v2)| __v.py_eq(__v2))
            })
    }
}
#[derive(Clone, PartialEq)]
#[allow(dead_code)]
enum __XlateNargs {
    One,
    Optional,
    ZeroOrMore,
    OneOrMore,
    Parser,
    Remainder,
    Suppress,
    Count(i64),
}
#[derive(Clone, PartialEq)]
#[allow(dead_code)]
enum __XlateActionKind {
    Store,
    StoreConst,
    StoreTrue,
    StoreFalse,
    Append,
    AppendConst,
    Count,
    Help,
    Version,
    SubParsers,
    Extend,
    BoolOptional,
}
#[derive(Clone)]
#[allow(dead_code)]
enum __XlateMetavar {
    Single(String),
    Tuple(Vec<String>),
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateParserConfig {
    prog: Option<String>,
    usage: Option<String>,
    usage_suppress: bool,
    description: Option<String>,
    description_suppress: bool,
    epilog: Option<String>,
    epilog_suppress: bool,
    prefix_chars: String,
    argument_default: Option<__XlateArgValue>,
    conflict_handler: String,
    add_help: bool,
    allow_abbrev: bool,
    exit_on_error: bool,
}
#[allow(dead_code)]
impl Default for __XlateParserConfig {
    fn default() -> Self {
        __XlateParserConfig {
            prog: None,
            usage: None,
            usage_suppress: false,
            description: None,
            description_suppress: false,
            epilog: None,
            epilog_suppress: false,
            prefix_chars: "-".to_string(),
            argument_default: None,
            conflict_handler: "error".to_string(),
            add_help: true,
            allow_abbrev: true,
            exit_on_error: true,
        }
    }
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateActionConfig {
    option_strings: Vec<String>,
    dest: Option<String>,
    dest_suppress: bool,
    dest_kwarg_given: bool,
    nargs: Option<__XlateNargs>,
    const_value: __XlateArgValue,
    default: Option<__XlateArgValue>,
    type_name: Option<String>,
    choices: Option<Vec<__XlateArgValue>>,
    required: Option<bool>,
    help: Option<String>,
    help_suppress: bool,
    metavar: Option<__XlateMetavar>,
    metavar_suppress: bool,
    kind: __XlateActionKind,
    version: Option<String>,
}
#[allow(dead_code)]
impl Default for __XlateActionConfig {
    fn default() -> Self {
        __XlateActionConfig {
            option_strings: Vec::new(),
            dest: None,
            dest_suppress: false,
            dest_kwarg_given: false,
            nargs: None,
            const_value: __XlateArgValue::Null,
            default: None,
            type_name: None,
            choices: None,
            required: None,
            help: None,
            help_suppress: false,
            metavar: None,
            metavar_suppress: false,
            kind: __XlateActionKind::Store,
            version: None,
        }
    }
}
#[derive(Clone, Default)]
#[allow(dead_code)]
struct __XlateSubParsersConfig {
    dest: Option<String>,
    dest_suppress: bool,
    required: bool,
    help: Option<String>,
    help_suppress: bool,
    metavar: Option<__XlateMetavar>,
    metavar_suppress: bool,
    title: Option<String>,
    description: Option<String>,
    prog: Option<String>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateChoiceAction {
    name: String,
    aliases: Vec<String>,
    help: Option<String>,
}
#[allow(dead_code)]
struct __XlateSubParsersInner {
    prog_prefix: String,
    action_name: Option<String>,
    name_map: Vec<(String, __XlateArgParser)>,
    choices_actions: Vec<__XlateChoiceAction>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateSubParsers {
    inner: std::rc::Rc<std::cell::RefCell<__XlateSubParsersInner>>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateArgAction {
    option_strings: Vec<String>,
    dest: Option<String>,
    nargs: __XlateNargs,
    const_value: __XlateArgValue,
    default: __XlateArgValue,
    type_name: Option<String>,
    choices: Option<Vec<__XlateArgValue>>,
    required: bool,
    help: Option<String>,
    help_suppress: bool,
    metavar: Option<__XlateMetavar>,
    metavar_suppress: bool,
    kind: __XlateActionKind,
    version: Option<String>,
    sub: Option<std::rc::Rc<std::cell::RefCell<__XlateSubParsersInner>>>,
}
#[allow(dead_code)]
impl __XlateArgAction {
    fn action_name(&self) -> Option<String> {
        if !self.option_strings.is_empty() {
            return Some(self.option_strings.join("/"));
        }
        if !self.metavar_suppress {
            if let Some(__XlateMetavar::Single(__m)) = &self.metavar {
                return Some(__m.clone());
            }
        }
        if let Some(__d) = &self.dest {
            return Some(__d.clone());
        }
        let __choices = self.effective_choices();
        if let Some(__cs) = __choices {
            if !__cs.is_empty() {
                let __names: Vec<String> = __cs.iter().map(|__c| __c.py_str()).collect();
                return Some(format!("{{{}}}", __names.join(",")));
            }
        }
        None
    }
    fn effective_choices(&self) -> Option<Vec<__XlateArgValue>> {
        if self.kind == __XlateActionKind::SubParsers {
            if let Some(__sub) = &self.sub {
                return Some(
                    __sub
                        .borrow()
                        .name_map
                        .iter()
                        .map(|(__n, _)| __XlateArgValue::Str(__n.clone()))
                        .collect(),
                );
            }
        }
        self.choices.clone()
    }
    fn argument_error(&self, __msg: String) -> String {
        match self.action_name() {
            Some(__name) => format!("argument {}: {}", __name, __msg),
            None => __msg,
        }
    }
}
#[allow(dead_code)]
struct __XlateArgGroup {
    title: String,
    description: Option<String>,
    action_idx: Vec<usize>,
}
#[allow(dead_code)]
struct __XlateParserInner {
    prog: String,
    usage: Option<String>,
    usage_suppress: bool,
    description: Option<String>,
    description_suppress: bool,
    epilog: Option<String>,
    epilog_suppress: bool,
    prefix_chars: String,
    argument_default: Option<__XlateArgValue>,
    conflict_handler: String,
    add_help: bool,
    allow_abbrev: bool,
    exit_on_error: bool,
    actions: Vec<__XlateArgAction>,
    defaults: Vec<(String, __XlateArgValue)>,
    groups: Vec<__XlateArgGroup>,
    subparsers_created: bool,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateArgParser {
    inner: std::rc::Rc<std::cell::RefCell<__XlateParserInner>>,
}
#[allow(dead_code)]
fn __xlate_arg_default_prog() -> String {
    let __argv0 = std::env::args_os()
        .next()
        .map(|__a| __a.to_string_lossy().into_owned())
        .unwrap_or_default();
    match __argv0.rfind('/') {
        Some(__i) => __argv0[__i + 1..].to_string(),
        None => __argv0,
    }
}
#[allow(dead_code)]
impl __XlateArgParser {
    fn new(__cfg: __XlateParserConfig) -> Self {
        if __cfg.conflict_handler != "error" && __cfg.conflict_handler != "resolve" {
            __xlate_raise(
                "ValueError",
                format!(
                    "invalid conflict_resolution value: {}",
                    __xlate_arg_repr_str(&__cfg.conflict_handler)
                ),
            );
        }
        let __prog = __cfg.prog.clone().unwrap_or_else(__xlate_arg_default_prog);
        let __parser = __XlateArgParser {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateParserInner {
                prog: __prog,
                usage: __cfg.usage.clone(),
                usage_suppress: __cfg.usage_suppress,
                description: __cfg.description.clone(),
                description_suppress: __cfg.description_suppress,
                epilog: __cfg.epilog.clone(),
                epilog_suppress: __cfg.epilog_suppress,
                prefix_chars: __cfg.prefix_chars.clone(),
                argument_default: __cfg.argument_default.clone(),
                conflict_handler: __cfg.conflict_handler.clone(),
                add_help: __cfg.add_help,
                allow_abbrev: __cfg.allow_abbrev,
                exit_on_error: __cfg.exit_on_error,
                actions: Vec::new(),
                defaults: Vec::new(),
                groups: vec![
                    __XlateArgGroup {
                        title: "positional arguments".to_string(),
                        description: None,
                        action_idx: Vec::new(),
                    },
                    __XlateArgGroup {
                        title: "options".to_string(),
                        description: None,
                        action_idx: Vec::new(),
                    },
                ],
                subparsers_created: false,
            })),
        };
        if __cfg.add_help {
            let __default_prefix = if __cfg.prefix_chars.contains('-') {
                '-'
            } else {
                __cfg.prefix_chars.chars().next().unwrap_or('-')
            };
            __parser.add_argument(__XlateActionConfig {
                option_strings: vec![
                    format!("{}h", __default_prefix),
                    format!("{}{}help", __default_prefix, __default_prefix),
                ],
                dest_suppress: true,
                default: Some(__XlateArgValue::Suppress),
                help: Some("show this help message and exit".to_string()),
                kind: __XlateActionKind::Help,
                ..Default::default()
            });
        }
        __parser
    }
    fn prog(&self) -> String {
        self.inner.borrow().prog.clone()
    }
    fn usage(&self) -> Option<String> {
        self.inner.borrow().usage.clone()
    }
    fn description(&self) -> Option<String> {
        self.inner.borrow().description.clone()
    }
    fn epilog(&self) -> Option<String> {
        self.inner.borrow().epilog.clone()
    }
    fn set_defaults(&self, __pairs: Vec<(String, __XlateArgValue)>) {
        let mut __inner = self.inner.borrow_mut();
        for (__k, __v) in &__pairs {
            if let Some(__e) = __inner.defaults.iter_mut().find(|(__dk, _)| __dk == __k) {
                __e.1 = __v.clone();
            } else {
                __inner.defaults.push((__k.clone(), __v.clone()));
            }
        }
        for __action in __inner.actions.iter_mut() {
            if let Some(__dest) = &__action.dest {
                if let Some((_, __v)) = __pairs.iter().find(|(__k, _)| __k == __dest) {
                    __action.default = __v.clone();
                }
            }
        }
    }
    fn get_default(&self, __dest: &str) -> __XlateArgValue {
        let __inner = self.inner.borrow();
        for __action in &__inner.actions {
            if __action.dest.as_deref() == Some(__dest)
                && !matches!(__action.default, __XlateArgValue::Null)
            {
                return __action.default.clone();
            }
        }
        __inner
            .defaults
            .iter()
            .find(|(__k, _)| __k == __dest)
            .map(|(_, __v)| __v.clone())
            .unwrap_or(__XlateArgValue::Null)
    }
    fn add_argument(&self, __cfg: __XlateActionConfig) -> __XlateArgAction {
        let mut __inner = self.inner.borrow_mut();
        let __chars: Vec<char> = __inner.prefix_chars.chars().collect();
        let __is_positional = __cfg.option_strings.is_empty()
            || (__cfg.option_strings.len() == 1
                && !__cfg.option_strings[0]
                    .chars()
                    .next()
                    .is_some_and(|__c| __chars.contains(&__c)));
        let mut __dest: Option<String> = None;
        let mut __required: bool;
        let mut __option_strings: Vec<String> = Vec::new();
        if __is_positional {
            if __cfg.dest_kwarg_given {
                __xlate_raise(
                    "ValueError",
                    "dest supplied twice for positional argument".to_string(),
                );
            }
            if __cfg.required.is_some() {
                __xlate_raise(
                    "TypeError",
                    "'required' is an invalid argument for positionals".to_string(),
                );
            }
            __dest = if __cfg.dest_suppress {
                None
            } else if !__cfg.option_strings.is_empty() {
                Some(__cfg.option_strings[0].clone())
            } else {
                __cfg.dest.clone()
            };
            __required = !matches!(
                __cfg.nargs,
                Some(__XlateNargs::Optional) | Some(__XlateNargs::ZeroOrMore)
            );
            if matches!(__cfg.nargs, Some(__XlateNargs::ZeroOrMore)) && __cfg.default.is_none() {
                __required = true;
            }
        } else {
            let mut __long: Vec<String> = Vec::new();
            for __opt in &__cfg.option_strings {
                let __first = __opt.chars().next().unwrap_or('\0');
                if !__chars.contains(&__first) {
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "invalid option string {}: must start with a character {}",
                            __xlate_arg_repr_str(__opt),
                            __xlate_arg_repr_str(&__inner.prefix_chars)
                        ),
                    );
                }
                __option_strings.push(__opt.clone());
                let __second = __opt.chars().nth(1);
                if __opt.chars().count() > 1 && __second.is_some_and(|__c| __chars.contains(&__c)) {
                    __long.push(__opt.clone());
                }
            }
            if __cfg.dest_suppress {
                __dest = None;
            } else if let Some(__d) = &__cfg.dest {
                __dest = Some(__d.clone());
            } else {
                let __src = if !__long.is_empty() {
                    __long[0].clone()
                } else {
                    __option_strings[0].clone()
                };
                let __stripped: String = __src
                    .chars()
                    .skip_while(|__c| __chars.contains(__c))
                    .collect();
                if __stripped.is_empty() {
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "dest= is required for options like {}",
                            __xlate_arg_repr_str(&__src)
                        ),
                    );
                }
                __dest = Some(__stripped.replace('-', "_"));
            }
            __required = __cfg.required.unwrap_or(false);
        }
        // Default resolution order mirrors CPython: explicit default,
        // then parser set_defaults, then argument_default, then the
        // action class default.
        let mut __default: Option<__XlateArgValue> = __cfg.default.clone();
        if __default.is_none() {
            if let Some(__d) = &__dest {
                if let Some((_, __v)) = __inner.defaults.iter().find(|(__k, _)| __k == __d) {
                    __default = Some(__v.clone());
                }
            }
        }
        if __default.is_none() {
            if let Some(__ad) = &__inner.argument_default {
                __default = Some(__ad.clone());
            }
        }
        let __kind = __cfg.kind.clone();
        let mut __nargs = __cfg.nargs.clone();
        match __kind {
            __XlateActionKind::Store | __XlateActionKind::Append | __XlateActionKind::Extend => {
                if matches!(__nargs, Some(__XlateNargs::Count(0))) {
                    let __what = if __kind == __XlateActionKind::Store {
                        "store"
                    } else {
                        "append"
                    };
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "nargs for {} actions must be != 0; if you have nothing to store, actions such as store true or store const may be more appropriate",
                            __what
                        ),
                    );
                }
                if !matches!(__cfg.const_value, __XlateArgValue::Null)
                    && !matches!(__nargs, Some(__XlateNargs::Optional))
                {
                    __xlate_raise(
                        "ValueError",
                        "nargs must be '?' to supply const".to_string(),
                    );
                }
            }
            __XlateActionKind::StoreConst
            | __XlateActionKind::StoreTrue
            | __XlateActionKind::StoreFalse
            | __XlateActionKind::AppendConst
            | __XlateActionKind::Count
            | __XlateActionKind::Help
            | __XlateActionKind::Version
            | __XlateActionKind::BoolOptional => {
                __nargs = Some(__XlateNargs::Count(0));
            }
            __XlateActionKind::SubParsers => {
                __nargs = Some(__XlateNargs::Parser);
            }
        }
        let __const_value = match __kind {
            __XlateActionKind::StoreTrue => __XlateArgValue::Bool(true),
            __XlateActionKind::StoreFalse => __XlateArgValue::Bool(false),
            _ => __cfg.const_value.clone(),
        };
        if __default.is_none() {
            __default = Some(match __kind {
                __XlateActionKind::StoreTrue => __XlateArgValue::Bool(false),
                __XlateActionKind::StoreFalse => __XlateArgValue::Bool(true),
                __XlateActionKind::Help | __XlateActionKind::Version => __XlateArgValue::Suppress,
                _ => __XlateArgValue::Null,
            });
        }
        if matches!(__kind, __XlateActionKind::Help | __XlateActionKind::Version)
            && __cfg.dest.is_none()
            && !__cfg.dest_kwarg_given
        {
            __dest = None;
        }
        if __kind == __XlateActionKind::BoolOptional {
            let mut __expanded: Vec<String> = Vec::new();
            for __opt in &__option_strings {
                __expanded.push(__opt.clone());
                if __opt.starts_with("--") {
                    __expanded.push(format!("--no-{}", &__opt[2..]));
                }
            }
            __option_strings = __expanded;
        }
        let __help =
            if __kind == __XlateActionKind::Version && __cfg.help.is_none() && !__cfg.help_suppress
            {
                Some("show program's version number and exit".to_string())
            } else {
                __cfg.help.clone()
            };
        let __action = __XlateArgAction {
            option_strings: __option_strings,
            dest: __dest,
            nargs: __nargs.unwrap_or(__XlateNargs::One),
            const_value: __const_value,
            default: __default.unwrap_or(__XlateArgValue::Null),
            type_name: __cfg.type_name.clone(),
            choices: __cfg.choices.clone(),
            required: __required,
            help: __help,
            help_suppress: __cfg.help_suppress,
            metavar: __cfg.metavar.clone(),
            metavar_suppress: __cfg.metavar_suppress,
            kind: __kind,
            version: __cfg.version.clone(),
            sub: None,
        };
        // Metavar tuple length validation (CPython _format_args probe).
        if let Some(__XlateMetavar::Tuple(__tuple)) = &__action.metavar {
            let __ok = match &__action.nargs {
                __XlateNargs::One => __tuple.len() == 1,
                __XlateNargs::Optional => __tuple.len() == 1,
                __XlateNargs::ZeroOrMore => __tuple.len() == 1 || __tuple.len() == 2,
                __XlateNargs::OneOrMore => __tuple.len() == 2,
                __XlateNargs::Count(__n) => __tuple.len() as i64 == *__n,
                __XlateNargs::Parser => __tuple.len() == 1,
                __XlateNargs::Remainder | __XlateNargs::Suppress => true,
            };
            if !__ok {
                __xlate_raise(
                    "ValueError",
                    "length of metavar tuple does not match nargs".to_string(),
                );
            }
        }
        // Conflict handling.
        let mut __conflicts: Vec<(String, usize)> = Vec::new();
        for __opt in &__action.option_strings {
            for (__i, __existing) in __inner.actions.iter().enumerate() {
                if __existing.option_strings.contains(__opt) {
                    __conflicts.push((__opt.clone(), __i));
                }
            }
        }
        if !__conflicts.is_empty() {
            if __inner.conflict_handler == "resolve" {
                let mut __remove_actions: Vec<usize> = Vec::new();
                for (__opt, __i) in &__conflicts {
                    __inner.actions[*__i]
                        .option_strings
                        .retain(|__o| __o != __opt);
                    if __inner.actions[*__i].option_strings.is_empty()
                        && !__remove_actions.contains(__i)
                    {
                        __remove_actions.push(*__i);
                    }
                }
                __remove_actions.sort_unstable_by(|__a, __b| __b.cmp(__a));
                for __i in __remove_actions {
                    __inner.actions.remove(__i);
                    for __group in __inner.groups.iter_mut() {
                        __group.action_idx.retain(|__x| *__x != __i);
                        for __x in __group.action_idx.iter_mut() {
                            if *__x > __i {
                                *__x -= 1;
                            }
                        }
                    }
                }
            } else {
                let __names: Vec<String> = __conflicts.iter().map(|(__o, _)| __o.clone()).collect();
                let __msg = if __names.len() == 1 {
                    format!("conflicting option string: {}", __names[0])
                } else {
                    format!("conflicting option strings: {}", __names.join(", "))
                };
                let __full = __action.argument_error(__msg);
                __xlate_raise("ArgumentError", __full);
            }
        }
        let __idx = __inner.actions.len();
        let __group_idx = if __action.option_strings.is_empty() {
            0
        } else {
            1
        };
        __inner.groups[__group_idx].action_idx.push(__idx);
        __inner.actions.push(__action.clone());
        __action
    }
    fn add_subparsers(&self, __cfg: __XlateSubParsersConfig) -> __XlateSubParsers {
        {
            let __inner = self.inner.borrow();
            if __inner.subparsers_created {
                drop(__inner);
                self.error("cannot have multiple subparser arguments".to_string());
            }
        }
        let __prog_prefix = match &__cfg.prog {
            Some(__p) => __p.clone(),
            None => {
                let __usage = self.format_usage_subset(true);
                __usage.trim().to_string()
            }
        };
        let __sub_inner = std::rc::Rc::new(std::cell::RefCell::new(__XlateSubParsersInner {
            prog_prefix: __prog_prefix,
            action_name: __cfg.dest.clone(),
            name_map: Vec::new(),
            choices_actions: Vec::new(),
        }));
        let __action = __XlateArgAction {
            option_strings: Vec::new(),
            dest: if __cfg.dest_suppress {
                None
            } else {
                __cfg.dest.clone()
            },
            nargs: __XlateNargs::Parser,
            const_value: __XlateArgValue::Null,
            default: __XlateArgValue::Null,
            type_name: None,
            choices: None,
            required: __cfg.required,
            help: __cfg.help.clone(),
            help_suppress: __cfg.help_suppress,
            metavar: __cfg.metavar.clone(),
            metavar_suppress: __cfg.metavar_suppress,
            kind: __XlateActionKind::SubParsers,
            version: None,
            sub: Some(__sub_inner.clone()),
        };
        let mut __inner = self.inner.borrow_mut();
        __inner.subparsers_created = true;
        // Parser-level defaults / argument_default apply to the
        // subparsers action default in CPython (dest lookup).
        let mut __action = __action;
        if let Some(__d) = &__action.dest {
            if let Some((_, __v)) = __inner.defaults.iter().find(|(__k, _)| __k == __d) {
                __action.default = __v.clone();
            } else if let Some(__ad) = &__inner.argument_default {
                __action.default = __ad.clone();
            }
        }
        let __idx = __inner.actions.len();
        if __cfg.title.is_some() || __cfg.description.is_some() {
            __inner.groups.push(__XlateArgGroup {
                title: __cfg
                    .title
                    .clone()
                    .unwrap_or_else(|| "subcommands".to_string()),
                description: __cfg.description.clone(),
                action_idx: vec![__idx],
            });
        } else {
            __inner.groups[0].action_idx.push(__idx);
        }
        __inner.actions.push(__action);
        __XlateSubParsers { inner: __sub_inner }
    }
    fn exit(&self, __status: i64, __message: Option<String>) -> ! {
        if let Some(__m) = __message {
            if !__m.is_empty() {
                eprint!("{}", __m);
            }
        }
        std::process::exit(__status as i32)
    }
    fn error(&self, __message: String) -> ! {
        eprint!("{}", self.format_usage());
        let __prog = self.prog();
        self.exit(2, Some(format!("{}: error: {}\n", __prog, __message)))
    }
    fn print_help(&self) {
        print!("{}", self.format_help());
    }
    fn print_usage(&self) {
        print!("{}", self.format_usage());
    }
}
#[allow(dead_code)]
impl __XlateSubParsers {
    fn add_parser(
        &self,
        __name: String,
        mut __cfg: __XlateParserConfig,
        __help: Option<String>,
        __help_given: bool,
        __aliases: Vec<String>,
    ) -> __XlateArgParser {
        let mut __inner = self.inner.borrow_mut();
        if __cfg.prog.is_none() {
            __cfg.prog = Some(format!("{} {}", __inner.prog_prefix, __name));
        }
        if __inner.name_map.iter().any(|(__n, _)| __n == &__name) {
            let __msg = format!("conflicting subparser: {}", __name);
            __xlate_raise(
                "ArgumentError",
                match &__inner.action_name {
                    Some(__n) => format!("argument {}: {}", __n, __msg),
                    None => __msg,
                },
            );
        }
        for __alias in &__aliases {
            if __inner.name_map.iter().any(|(__n, _)| __n == __alias) {
                let __msg = format!("conflicting subparser alias: {}", __alias);
                __xlate_raise(
                    "ArgumentError",
                    match &__inner.action_name {
                        Some(__n) => format!("argument {}: {}", __n, __msg),
                        None => __msg,
                    },
                );
            }
        }
        if __help_given {
            __inner.choices_actions.push(__XlateChoiceAction {
                name: __name.clone(),
                aliases: __aliases.clone(),
                help: __help,
            });
        }
        let __parser = __XlateArgParser::new(__cfg);
        __inner.name_map.push((__name, __parser.clone()));
        for __alias in __aliases {
            __inner.name_map.push((__alias, __parser.clone()));
        }
        __parser
    }
}
// ----- parsing -----
#[derive(Clone)]
#[allow(dead_code)]
enum __XlateTok {
    Star(Vec<char>),
    Opt(char),
    Char(char),
}
#[allow(dead_code)]
fn __xlate_arg_nargs_tokens(__action: &__XlateArgAction) -> Vec<__XlateTok> {
    use __XlateNargs as N;
    use __XlateTok as T;
    let __optional = !__action.option_strings.is_empty();
    if __optional {
        return match &__action.nargs {
            N::One => vec![T::Char('A')],
            N::Optional => vec![T::Opt('A')],
            N::ZeroOrMore => vec![T::Star(vec!['A'])],
            N::OneOrMore => vec![T::Char('A'), T::Star(vec!['A'])],
            N::Remainder => vec![T::Star(vec!['A', 'O'])],
            N::Parser => vec![T::Char('A'), T::Star(vec!['A', 'O'])],
            N::Suppress => vec![],
            N::Count(__n) => vec![T::Char('A'); (*__n).max(0) as usize],
        };
    }
    match &__action.nargs {
        N::One => vec![T::Star(vec!['-']), T::Char('A'), T::Star(vec!['-'])],
        N::Optional => vec![T::Star(vec!['-']), T::Opt('A'), T::Star(vec!['-'])],
        N::ZeroOrMore => vec![T::Star(vec!['-']), T::Star(vec!['A', '-'])],
        N::OneOrMore => vec![T::Star(vec!['-']), T::Char('A'), T::Star(vec!['A', '-'])],
        N::Remainder => vec![T::Star(vec!['A', '-', 'O'])],
        N::Parser => vec![
            T::Star(vec!['-']),
            T::Char('A'),
            T::Star(vec!['A', '-', 'O']),
        ],
        N::Suppress => vec![T::Star(vec!['-']), T::Star(vec!['-'])],
        N::Count(__n) => {
            let mut __toks = vec![T::Star(vec!['-'])];
            for _ in 0..(*__n).max(0) {
                __toks.push(T::Char('A'));
                __toks.push(T::Star(vec!['-']));
            }
            __toks
        }
    }
}
// Greedy backtracking matcher mirroring the regexes CPython builds in
// _get_nargs_pattern. Returns per-action consumed lengths.
#[allow(dead_code)]
fn __xlate_arg_match_actions(
    __actions: &[&__XlateArgAction],
    __pattern: &[char],
) -> Option<Vec<usize>> {
    let __token_lists: Vec<Vec<__XlateTok>> = __actions
        .iter()
        .map(|__a| __xlate_arg_nargs_tokens(__a))
        .collect();
    fn __rec(
        __lists: &[Vec<__XlateTok>],
        __ai: usize,
        __ti: usize,
        __pos: usize,
        __pattern: &[char],
        __starts: &mut Vec<usize>,
    ) -> Option<usize> {
        if __ai >= __lists.len() {
            return Some(__pos);
        }
        if __ti == 0 {
            __starts.push(__pos);
        }
        if __ti >= __lists[__ai].len() {
            if let Some(__end) = __rec(__lists, __ai + 1, 0, __pos, __pattern, __starts) {
                return Some(__end);
            }
            __starts.pop();
            return None;
        }
        let __result = match &__lists[__ai][__ti] {
            __XlateTok::Char(__c) => {
                if __pos < __pattern.len() && __pattern[__pos] == *__c {
                    __rec(__lists, __ai, __ti + 1, __pos + 1, __pattern, __starts)
                } else {
                    None
                }
            }
            __XlateTok::Opt(__c) => {
                let mut __r = None;
                if __pos < __pattern.len() && __pattern[__pos] == *__c {
                    __r = __rec(__lists, __ai, __ti + 1, __pos + 1, __pattern, __starts);
                }
                if __r.is_none() {
                    __r = __rec(__lists, __ai, __ti + 1, __pos, __pattern, __starts);
                }
                __r
            }
            __XlateTok::Star(__set) => {
                let mut __max = 0;
                while __pos + __max < __pattern.len() && __set.contains(&__pattern[__pos + __max]) {
                    __max += 1;
                }
                let mut __r = None;
                let mut __take = __max;
                loop {
                    __r = __rec(__lists, __ai, __ti + 1, __pos + __take, __pattern, __starts);
                    if __r.is_some() || __take == 0 {
                        break;
                    }
                    __take -= 1;
                }
                __r
            }
        };
        if __result.is_none() && __ti == 0 {
            __starts.pop();
        }
        __result
    }
    let mut __starts: Vec<usize> = Vec::new();
    let __end = __rec(&__token_lists, 0, 0, 0, __pattern, &mut __starts)?;
    let mut __lengths = Vec::new();
    for __i in 0..__starts.len() {
        let __next = if __i + 1 < __starts.len() {
            __starts[__i + 1]
        } else {
            __end
        };
        __lengths.push(__next - __starts[__i]);
    }
    Some(__lengths)
}
#[allow(dead_code)]
struct __XlateArgError {
    message: String,
}
#[allow(dead_code)]
impl __XlateArgParser {
    fn parse_args(&self, __args: Option<Vec<String>>) -> __XlateArgs {
        self.parse_args_ns(__args, None)
    }
    fn parse_args_ns(&self, __args: Option<Vec<String>>, __ns: Option<__XlateArgs>) -> __XlateArgs {
        let (__ns, __extras) = self.parse_known_args_ns(__args, __ns);
        if !__extras.is_empty() {
            self.error(format!("unrecognized arguments: {}", __extras.join(" ")));
        }
        __ns
    }
    fn parse_known_args(&self, __args: Option<Vec<String>>) -> (__XlateArgs, Vec<String>) {
        self.parse_known_args_ns(__args, None)
    }
    fn parse_known_args_ns(
        &self,
        __args: Option<Vec<String>>,
        __ns: Option<__XlateArgs>,
    ) -> (__XlateArgs, Vec<String>) {
        let __arg_strings: Vec<String> = match __args {
            Some(__a) => __a,
            None => std::env::args_os()
                .skip(1)
                .map(|__a| __a.to_string_lossy().into_owned())
                .collect(),
        };
        let __namespace = __ns.unwrap_or_else(__XlateArgs::empty);
        {
            let __inner = self.inner.borrow();
            for __action in &__inner.actions {
                if let Some(__dest) = &__action.dest {
                    if !__namespace.has_attr(__dest)
                        && !matches!(__action.default, __XlateArgValue::Suppress)
                    {
                        __namespace.set_value(__dest, __action.default.clone());
                    }
                }
            }
            for (__dest, __value) in &__inner.defaults {
                if !__namespace.has_attr(__dest) {
                    __namespace.set_value(__dest, __value.clone());
                }
            }
        }
        let __exit_on_error = self.inner.borrow().exit_on_error;
        let __result = self.parse_known_inner(__arg_strings, &__namespace);
        let (__namespace, mut __extras) = match __result {
            Ok(__r) => __r,
            Err(__err) => {
                if __exit_on_error {
                    self.error(__err.message);
                } else {
                    __xlate_raise("ArgumentError", __err.message);
                }
            }
        };
        if __namespace.has_attr("_unrecognized_args") {
            if let __XlateArgValue::List(__unrec) = __namespace.get_value("_unrecognized_args") {
                for __v in __unrec {
                    __extras.push(__v.py_str());
                }
            }
            __namespace.del_attr("_unrecognized_args");
        }
        (__namespace, __extras)
    }
    fn option_string_actions(&self) -> Vec<(String, usize)> {
        let __inner = self.inner.borrow();
        let mut __map: Vec<(String, usize)> = Vec::new();
        for (__i, __action) in __inner.actions.iter().enumerate() {
            for __opt in &__action.option_strings {
                if let Some(__e) = __map.iter_mut().find(|(__k, _)| __k == __opt) {
                    __e.1 = __i;
                } else {
                    __map.push((__opt.clone(), __i));
                }
            }
        }
        __map
    }
    fn get_option_tuples(
        &self,
        __option_string: &str,
    ) -> Vec<(usize, String, Option<String>, Option<String>)> {
        let (__prefix_chars, __allow_abbrev) = {
            let __inner = self.inner.borrow();
            (__inner.prefix_chars.clone(), __inner.allow_abbrev)
        };
        let __chars: Vec<char> = __prefix_chars.chars().collect();
        let __opt_chars: Vec<char> = __option_string.chars().collect();
        let __map = self.option_string_actions();
        let mut __result = Vec::new();
        if __opt_chars.len() >= 2
            && __chars.contains(&__opt_chars[0])
            && __chars.contains(&__opt_chars[1])
        {
            if __allow_abbrev {
                let (__prefix, __sep, __explicit) = match __option_string.split_once('=') {
                    Some((__p, __e)) => (
                        __p.to_string(),
                        Some("=".to_string()),
                        Some(__e.to_string()),
                    ),
                    None => (__option_string.to_string(), None, None),
                };
                for (__opt, __idx) in &__map {
                    if __opt.starts_with(&__prefix) {
                        __result.push((*__idx, __opt.clone(), __sep.clone(), __explicit.clone()));
                    }
                }
            }
        } else if !__opt_chars.is_empty()
            && __chars.contains(&__opt_chars[0])
            && (__opt_chars.len() == 1 || !__chars.contains(&__opt_chars[1]))
        {
            let __short_prefix: String = __opt_chars.iter().take(2).collect();
            let __short_explicit: String = __opt_chars.iter().skip(2).collect();
            for (__opt, __idx) in &__map {
                if *__opt == __short_prefix {
                    __result.push((
                        *__idx,
                        __opt.clone(),
                        Some(String::new()),
                        Some(__short_explicit.clone()),
                    ));
                } else if __opt.starts_with(__option_string) {
                    __result.push((*__idx, __opt.clone(), None, None));
                }
            }
        } else {
            self.error(format!("unexpected option string: {}", __option_string));
        }
        __result
    }
    // Returns None for positional, Some(tuple) for optional; the
    // tuple's action is None for an unrecognized optional.
    fn parse_optional(
        &self,
        __arg_string: &str,
    ) -> Option<(Option<usize>, String, Option<String>, Option<String>)> {
        if __arg_string.is_empty() {
            return None;
        }
        let __prefix_chars = self.inner.borrow().prefix_chars.clone();
        let __chars: Vec<char> = __prefix_chars.chars().collect();
        let __first = __arg_string.chars().next().unwrap_or('\0');
        if !__chars.contains(&__first) {
            return None;
        }
        let __map = self.option_string_actions();
        if let Some((_, __idx)) = __map.iter().find(|(__k, _)| __k == __arg_string) {
            return Some((Some(*__idx), __arg_string.to_string(), None, None));
        }
        if __arg_string.chars().count() == 1 {
            return None;
        }
        if let Some((__opt, __explicit)) = __arg_string.split_once('=') {
            if let Some((_, __idx)) = __map.iter().find(|(__k, _)| __k == __opt) {
                return Some((
                    Some(*__idx),
                    __opt.to_string(),
                    Some("=".to_string()),
                    Some(__explicit.to_string()),
                ));
            }
        }
        let __tuples = self.get_option_tuples(__arg_string);
        if __tuples.len() > 1 {
            let __options: Vec<String> =
                __tuples.iter().map(|(_, __o, _, _)| __o.clone()).collect();
            self.error(format!(
                "ambiguous option: {} could match {}",
                __arg_string,
                __options.join(", ")
            ));
        }
        if __tuples.len() == 1 {
            let (__idx, __opt, __sep, __explicit) = __tuples.into_iter().next().unwrap();
            return Some((Some(__idx), __opt, __sep, __explicit));
        }
        if __xlate_arg_is_negative_number(__arg_string) {
            let __has_neg = self.inner.borrow().actions.iter().any(|__a| {
                __a.option_strings
                    .iter()
                    .any(|__o| __xlate_arg_is_negative_number(__o))
            });
            if !__has_neg {
                return None;
            }
        }
        if __arg_string.contains(' ') {
            return None;
        }
        Some((None, __arg_string.to_string(), None, None))
    }
    fn match_argument(
        &self,
        __action: &__XlateArgAction,
        __pattern: &[char],
    ) -> Result<usize, __XlateArgError> {
        match __xlate_arg_match_actions(&[__action], __pattern) {
            Some(__lengths) => Ok(__lengths[0]),
            None => {
                let __msg = match &__action.nargs {
                    __XlateNargs::One => "expected one argument".to_string(),
                    __XlateNargs::Optional => "expected at most one argument".to_string(),
                    __XlateNargs::OneOrMore => "expected at least one argument".to_string(),
                    __XlateNargs::Count(1) => "expected 1 argument".to_string(),
                    __XlateNargs::Count(__n) => format!("expected {} arguments", __n),
                    _ => "expected one argument".to_string(),
                };
                Err(__XlateArgError {
                    message: __action.argument_error(__msg),
                })
            }
        }
    }
    fn convert_value(
        &self,
        __action: &__XlateArgAction,
        __arg_string: &str,
    ) -> Result<__XlateArgValue, __XlateArgError> {
        let __type_name = __action.type_name.as_deref();
        let __invalid = |__name: &str| __XlateArgError {
            message: __action.argument_error(format!(
                "invalid {} value: {}",
                __name,
                __xlate_arg_repr_str(__arg_string)
            )),
        };
        match __type_name {
            None | Some("str") => Ok(__XlateArgValue::Str(__arg_string.to_string())),
            Some("int") => match __xlate_arg_parse_int(__arg_string) {
                Some(__n) => Ok(__XlateArgValue::Int(__n)),
                None => Err(__invalid("int")),
            },
            Some("float") => match __xlate_arg_parse_float(__arg_string) {
                Some(__f) => Ok(__XlateArgValue::Float(__f)),
                None => Err(__invalid("float")),
            },
            Some("bool") => Ok(__XlateArgValue::Bool(!__arg_string.is_empty())),
            Some("Path") => Ok(__XlateArgValue::Path(__xlate_arg_normalize_path(
                __arg_string,
            ))),
            Some(__other) => Err(__invalid(__other)),
        }
    }
    fn check_value(
        &self,
        __action: &__XlateArgAction,
        __value: &__XlateArgValue,
    ) -> Result<(), __XlateArgError> {
        if let Some(__choices) = __action.effective_choices() {
            if !__choices.iter().any(|__c| __value.py_eq(__c)) {
                let __choice_strs: Vec<String> =
                    __choices.iter().map(|__c| __c.py_repr()).collect();
                return Err(__XlateArgError {
                    message: __action.argument_error(format!(
                        "invalid choice: {} (choose from {})",
                        __value.py_repr(),
                        __choice_strs.join(", ")
                    )),
                });
            }
        }
        Ok(())
    }
    fn get_values(
        &self,
        __action: &__XlateArgAction,
        __arg_strings: &[String],
    ) -> Result<__XlateArgValue, __XlateArgError> {
        let mut __arg_strings: Vec<String> = __arg_strings.to_vec();
        if __action.option_strings.is_empty()
            && !matches!(
                __action.nargs,
                __XlateNargs::Parser | __XlateNargs::Remainder
            )
        {
            if let Some(__i) = __arg_strings.iter().position(|__s| __s == "--") {
                __arg_strings.remove(__i);
            }
        }
        if __arg_strings.is_empty() && __action.nargs == __XlateNargs::Optional {
            let mut __value = if !__action.option_strings.is_empty() {
                __action.const_value.clone()
            } else {
                __action.default.clone()
            };
            if let __XlateArgValue::Str(__s) = &__value {
                __value = self.convert_value(__action, __s)?;
                self.check_value(__action, &__value)?;
            }
            return Ok(__value);
        }
        if __arg_strings.is_empty()
            && __action.nargs == __XlateNargs::ZeroOrMore
            && __action.option_strings.is_empty()
        {
            if !matches!(__action.default, __XlateArgValue::Null) {
                let __value = __action.default.clone();
                self.check_value(__action, &__value)?;
                return Ok(__value);
            }
            return Ok(__XlateArgValue::List(Vec::new()));
        }
        if __arg_strings.len() == 1
            && matches!(__action.nargs, __XlateNargs::One | __XlateNargs::Optional)
        {
            let __value = self.convert_value(__action, &__arg_strings[0])?;
            self.check_value(__action, &__value)?;
            return Ok(__value);
        }
        if __action.nargs == __XlateNargs::Remainder {
            let mut __values = Vec::new();
            for __s in &__arg_strings {
                __values.push(self.convert_value(__action, __s)?);
            }
            return Ok(__XlateArgValue::List(__values));
        }
        if __action.nargs == __XlateNargs::Parser {
            let mut __values = Vec::new();
            for __s in &__arg_strings {
                __values.push(self.convert_value(__action, __s)?);
            }
            if let Some(__first) = __values.first() {
                self.check_value(__action, __first)?;
            }
            return Ok(__XlateArgValue::List(__values));
        }
        if __action.nargs == __XlateNargs::Suppress {
            return Ok(__XlateArgValue::Suppress);
        }
        let mut __values = Vec::new();
        for __s in &__arg_strings {
            let __v = self.convert_value(__action, __s)?;
            self.check_value(__action, &__v)?;
            __values.push(__v);
        }
        Ok(__XlateArgValue::List(__values))
    }
    fn take_action(
        &self,
        __action_idx: usize,
        __namespace: &__XlateArgs,
        __arg_strings: &[String],
        __option_string: Option<&str>,
        __seen: &mut std::collections::HashSet<usize>,
    ) -> Result<(), __XlateArgError> {
        __seen.insert(__action_idx);
        let __action = self.inner.borrow().actions[__action_idx].clone();
        let __values = self.get_values(&__action, __arg_strings)?;
        if matches!(__values, __XlateArgValue::Suppress) {
            return Ok(());
        }
        let __dest = __action.dest.clone();
        let __set = |__v: __XlateArgValue| {
            if let Some(__d) = &__dest {
                __namespace.set_value(__d, __v);
            }
        };
        match __action.kind {
            __XlateActionKind::Store => __set(__values),
            __XlateActionKind::StoreConst
            | __XlateActionKind::StoreTrue
            | __XlateActionKind::StoreFalse => __set(__action.const_value.clone()),
            __XlateActionKind::BoolOptional => {
                if let Some(__opt) = __option_string {
                    if __action.option_strings.iter().any(|__o| __o == __opt) {
                        __set(__XlateArgValue::Bool(!__opt.starts_with("--no-")));
                    }
                }
            }
            __XlateActionKind::Append
            | __XlateActionKind::AppendConst
            | __XlateActionKind::Extend => {
                let __existing = match &__dest {
                    Some(__d) if __namespace.has_attr(__d) => __namespace.get_value(__d),
                    _ => __XlateArgValue::Null,
                };
                let mut __items = match __existing {
                    __XlateArgValue::Null => Vec::new(),
                    __XlateArgValue::List(__xs) => __xs,
                    __v => __xlate_raise(
                        "AttributeError",
                        format!("'{}' object has no attribute 'append'", __v.type_name()),
                    ),
                };
                match __action.kind {
                    __XlateActionKind::Append => __items.push(__values),
                    __XlateActionKind::AppendConst => __items.push(__action.const_value.clone()),
                    _ => {
                        if let __XlateArgValue::List(__xs) = __values {
                            __items.extend(__xs);
                        }
                    }
                }
                __set(__XlateArgValue::List(__items));
            }
            __XlateActionKind::Count => {
                let __existing = match &__dest {
                    Some(__d) if __namespace.has_attr(__d) => __namespace.get_value(__d),
                    _ => __XlateArgValue::Null,
                };
                let __count = match __existing {
                    __XlateArgValue::Null => 0,
                    __XlateArgValue::Int(__n) => __n,
                    __XlateArgValue::Bool(__b) => {
                        if __b {
                            1
                        } else {
                            0
                        }
                    }
                    __v => __xlate_raise(
                        "TypeError",
                        format!(
                            "unsupported operand type(s) for +: '{}' and 'int'",
                            __v.type_name()
                        ),
                    ),
                };
                __set(__XlateArgValue::Int(__count + 1));
            }
            __XlateActionKind::Help => {
                self.print_help();
                self.exit(0, None);
            }
            __XlateActionKind::Version => {
                if let Some(__version) = &__action.version {
                    let __text =
                        __xlate_arg_format_text(__version, &self.prog(), __xlate_arg_width(), 0);
                    print!("{}\n", __text.trim_end_matches('\n'));
                }
                self.exit(0, None);
            }
            __XlateActionKind::SubParsers => {
                let __values = match __values {
                    __XlateArgValue::List(__xs) => __xs,
                    _ => Vec::new(),
                };
                if __values.is_empty() {
                    return Ok(());
                }
                let __parser_name = __values[0].py_str();
                let __rest: Vec<String> = __values[1..].iter().map(|__v| __v.py_str()).collect();
                if let Some(__d) = &__dest {
                    __namespace.set_value(__d, __XlateArgValue::Str(__parser_name.clone()));
                }
                let __sub = __action.sub.clone().expect("subparsers action");
                let __parser = {
                    let __inner = __sub.borrow();
                    __inner
                        .name_map
                        .iter()
                        .find(|(__n, _)| __n == &__parser_name)
                        .map(|(_, __p)| __p.clone())
                };
                let __parser = match __parser {
                    Some(__p) => __p,
                    None => {
                        let __choices: Vec<String> = __sub
                            .borrow()
                            .name_map
                            .iter()
                            .map(|(__n, _)| __n.clone())
                            .collect();
                        return Err(__XlateArgError {
                            message: __action.argument_error(format!(
                                "unknown parser {} (choices: {})",
                                __xlate_arg_repr_str(&__parser_name),
                                __choices.join(", ")
                            )),
                        });
                    }
                };
                let (__sub_ns, __unrecognized) = __parser.parse_known_args(Some(__rest));
                for (__k, __v) in __sub_ns.snapshot() {
                    __namespace.set_value(&__k, __v);
                }
                if !__unrecognized.is_empty() {
                    let mut __existing = match __namespace
                        .attrs
                        .borrow()
                        .iter()
                        .find(|(__k, _)| __k == "_unrecognized_args")
                    {
                        Some((_, __XlateArgValue::List(__xs))) => __xs.clone(),
                        _ => Vec::new(),
                    };
                    for __u in __unrecognized {
                        __existing.push(__XlateArgValue::Str(__u));
                    }
                    __namespace.set_value("_unrecognized_args", __XlateArgValue::List(__existing));
                }
            }
        }
        Ok(())
    }
}
#[allow(dead_code)]
fn __xlate_arg_is_negative_number(__s: &str) -> bool {
    // ^-\d+$|^-\d*\.\d+$
    let __rest = match __s.strip_prefix('-') {
        Some(__r) => __r,
        None => return false,
    };
    if !__rest.is_empty() && __rest.chars().all(|__c| __c.is_ascii_digit()) {
        return true;
    }
    if let Some((__a, __b)) = __rest.split_once('.') {
        return __a.chars().all(|__c| __c.is_ascii_digit())
            && !__b.is_empty()
            && __b.chars().all(|__c| __c.is_ascii_digit());
    }
    false
}
#[allow(dead_code)]
impl __XlateArgParser {
    fn parse_known_inner(
        &self,
        __arg_strings: Vec<String>,
        __namespace: &__XlateArgs,
    ) -> Result<(__XlateArgs, Vec<String>), __XlateArgError> {
        let mut __option_indices: std::collections::HashMap<
            usize,
            (Option<usize>, String, Option<String>, Option<String>),
        > = std::collections::HashMap::new();
        let mut __pattern: Vec<char> = Vec::new();
        let mut __i = 0;
        while __i < __arg_strings.len() {
            let __arg = &__arg_strings[__i];
            if __arg == "--" {
                __pattern.push('-');
                for _ in __i + 1..__arg_strings.len() {
                    __pattern.push('A');
                }
                break;
            }
            match self.parse_optional(__arg) {
                None => __pattern.push('A'),
                Some(__tuple) => {
                    __option_indices.insert(__i, __tuple);
                    __pattern.push('O');
                }
            }
            __i += 1;
        }
        let mut __positionals: Vec<usize> = {
            let __inner = self.inner.borrow();
            __inner
                .actions
                .iter()
                .enumerate()
                .filter(|(_, __a)| __a.option_strings.is_empty())
                .map(|(__i, _)| __i)
                .collect()
        };
        let mut __seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut __extras: Vec<String> = Vec::new();
        let __max_option_index: i64 = __option_indices
            .keys()
            .max()
            .map(|__i| *__i as i64)
            .unwrap_or(-1);
        let mut __start: usize = 0;
        while (__start as i64) <= __max_option_index {
            let __next_option = __option_indices
                .keys()
                .filter(|__i| **__i >= __start)
                .min()
                .copied()
                .expect("option index");
            if __start != __next_option {
                let __end = self.consume_positionals(
                    &mut __positionals,
                    __start,
                    &__arg_strings,
                    &__pattern,
                    __namespace,
                    &mut __seen,
                )?;
                if __end > __start {
                    __start = __end;
                    continue;
                } else {
                    __start = __end;
                }
            }
            if !__option_indices.contains_key(&__start) {
                for __s in &__arg_strings[__start..__next_option] {
                    __extras.push(__s.clone());
                }
                __start = __next_option;
            }
            __start = self.consume_optional(
                __start,
                &__arg_strings,
                &__pattern,
                &__option_indices,
                __namespace,
                &mut __seen,
                &mut __extras,
            )?;
        }
        let __stop = self.consume_positionals(
            &mut __positionals,
            __start,
            &__arg_strings,
            &__pattern,
            __namespace,
            &mut __seen,
        )?;
        for __s in &__arg_strings[__stop..] {
            __extras.push(__s.clone());
        }
        // Required check and string-default conversion, in action order.
        let __actions = self.inner.borrow().actions.clone();
        let mut __required: Vec<String> = Vec::new();
        for (__idx, __action) in __actions.iter().enumerate() {
            if !__seen.contains(&__idx) {
                if __action.required {
                    if let Some(__name) = __action.action_name() {
                        __required.push(__name);
                    }
                } else if let __XlateArgValue::Str(__default_str) = &__action.default {
                    if let Some(__dest) = &__action.dest {
                        if __namespace.has_attr(__dest)
                            && __namespace.get_value(__dest).py_eq(&__action.default)
                        {
                            let __converted = self.convert_value(__action, __default_str)?;
                            __namespace.set_value(__dest, __converted);
                        }
                    }
                }
            }
        }
        if !__required.is_empty() {
            self.error(format!(
                "the following arguments are required: {}",
                __required.join(", ")
            ));
        }
        Ok((__namespace.clone(), __extras))
    }
    fn consume_positionals(
        &self,
        __positionals: &mut Vec<usize>,
        __start: usize,
        __arg_strings: &[String],
        __pattern: &[char],
        __namespace: &__XlateArgs,
        __seen: &mut std::collections::HashSet<usize>,
    ) -> Result<usize, __XlateArgError> {
        let __selected = &__pattern[__start.min(__pattern.len())..];
        let mut __counts: Vec<usize> = Vec::new();
        for __i in (1..=__positionals.len()).rev() {
            let __actions: Vec<__XlateArgAction> = {
                let __inner = self.inner.borrow();
                __positionals[..__i]
                    .iter()
                    .map(|__idx| __inner.actions[*__idx].clone())
                    .collect()
            };
            let __refs: Vec<&__XlateArgAction> = __actions.iter().collect();
            if let Some(__lengths) = __xlate_arg_match_actions(&__refs, __selected) {
                __counts = __lengths;
                break;
            }
        }
        let mut __index = __start;
        let __taken: Vec<usize> = __positionals.iter().take(__counts.len()).copied().collect();
        for (__pos, __action_idx) in __taken.iter().enumerate() {
            let __count = __counts[__pos];
            let __args = &__arg_strings[__index..__index + __count];
            __index += __count;
            self.take_action(*__action_idx, __namespace, __args, None, __seen)?;
        }
        __positionals.drain(..__counts.len());
        Ok(__index)
    }
    fn consume_optional(
        &self,
        __start: usize,
        __arg_strings: &[String],
        __pattern: &[char],
        __option_indices: &std::collections::HashMap<
            usize,
            (Option<usize>, String, Option<String>, Option<String>),
        >,
        __namespace: &__XlateArgs,
        __seen: &mut std::collections::HashSet<usize>,
        __extras: &mut Vec<String>,
    ) -> Result<usize, __XlateArgError> {
        let (__action_idx, __option_string, __sep, __explicit) = __option_indices
            .get(&__start)
            .cloned()
            .expect("option tuple");
        let mut __action_idx = __action_idx;
        let mut __option_string = __option_string;
        let mut __sep = __sep;
        let mut __explicit = __explicit;
        let mut __tuples: Vec<(usize, Vec<String>, String)> = Vec::new();
        let __stop;
        loop {
            let __idx = match __action_idx {
                None => {
                    __extras.push(__arg_strings[__start].clone());
                    return Ok(__start + 1);
                }
                Some(__idx) => __idx,
            };
            let __action = self.inner.borrow().actions[__idx].clone();
            if let Some(__explicit_arg) = __explicit.clone() {
                let __arg_count = self.match_argument(&__action, &['A'])?;
                let __prefix_chars = self.inner.borrow().prefix_chars.clone();
                let __chars: Vec<char> = __prefix_chars.chars().collect();
                let __second = __option_string.chars().nth(1).unwrap_or('\0');
                if __arg_count == 0 && !__chars.contains(&__second) && !__explicit_arg.is_empty() {
                    let __first_explicit = __explicit_arg.chars().next().unwrap_or('\0');
                    if __sep.as_deref() == Some("=") || __chars.contains(&__first_explicit) {
                        return Err(__XlateArgError {
                            message: __action.argument_error(format!(
                                "ignored explicit argument {}",
                                __xlate_arg_repr_str(&__explicit_arg)
                            )),
                        });
                    }
                    __tuples.push((__idx, Vec::new(), __option_string.clone()));
                    let __char = __option_string.chars().next().unwrap_or('-');
                    let __new_option = format!("{}{}", __char, __first_explicit);
                    let __map = self.option_string_actions();
                    if let Some((_, __next_idx)) =
                        __map.iter().find(|(__k, _)| __k == &__new_option)
                    {
                        __action_idx = Some(*__next_idx);
                        let __rest: String = __explicit_arg.chars().skip(1).collect();
                        __option_string = __new_option;
                        if __rest.is_empty() {
                            __sep = None;
                            __explicit = None;
                        } else if __rest.starts_with('=') {
                            __sep = Some("=".to_string());
                            __explicit = Some(__rest[1..].to_string());
                        } else {
                            __sep = Some(String::new());
                            __explicit = Some(__rest);
                        }
                    } else {
                        __extras.push(format!("{}{}", __char, __explicit_arg));
                        __stop = __start + 1;
                        break;
                    }
                } else if __arg_count == 1 {
                    __stop = __start + 1;
                    __tuples.push((__idx, vec![__explicit_arg], __option_string.clone()));
                    break;
                } else {
                    return Err(__XlateArgError {
                        message: __action.argument_error(format!(
                            "ignored explicit argument {}",
                            __xlate_arg_repr_str(&__explicit_arg)
                        )),
                    });
                }
            } else {
                let __sel_start = __start + 1;
                let __selected = &__pattern[__sel_start.min(__pattern.len())..];
                let __arg_count = self.match_argument(&__action, __selected)?;
                __stop = __sel_start + __arg_count;
                let __args = __arg_strings[__sel_start..__stop].to_vec();
                __tuples.push((__idx, __args, __option_string.clone()));
                break;
            }
        }
        for (__idx, __args, __opt) in &__tuples {
            self.take_action(*__idx, __namespace, __args, Some(__opt), __seen)?;
        }
        Ok(__stop)
    }
}
// ----- help formatting (HelpFormatter) -----
#[allow(dead_code)]
fn __xlate_arg_width() -> usize {
    let __columns = match std::env::var("COLUMNS") {
        Ok(__v) => match __v.trim().parse::<i64>() {
            Ok(__n) if __n > 0 => __n as usize,
            _ => 80,
        },
        Err(_) => 80,
    };
    __columns.saturating_sub(2)
}
#[allow(dead_code)]
fn __xlate_arg_collapse_ws(__text: &str) -> String {
    let mut __out = String::new();
    let mut __in_ws = false;
    for __c in __text.chars() {
        if __c.is_whitespace() {
            if !__in_ws {
                __out.push(' ');
                __in_ws = true;
            }
        } else {
            __out.push(__c);
            __in_ws = false;
        }
    }
    __out.trim().to_string()
}
// textwrap.wrap equivalent for the whitespace-collapsed text argparse
// feeds it (break_long_words and break_on_hyphens enabled).
#[allow(dead_code)]
fn __xlate_arg_wrap(__text: &str, __width: usize) -> Vec<String> {
    let __width = __width.max(1);
    // Split into chunks: words, trailing spaces kept with the word,
    // and breaks after hyphens inside words (textwrap chunk regex).
    let mut __chunks: Vec<String> = Vec::new();
    for __word in __text.split(' ') {
        if __word.is_empty() {
            continue;
        }
        let mut __cur = String::new();
        let __chars: Vec<char> = __word.chars().collect();
        for (__i, __c) in __chars.iter().enumerate() {
            __cur.push(*__c);
            if *__c == '-' && __i + 1 < __chars.len() && __chars[__i + 1].is_alphanumeric() {
                __chunks.push(std::mem::take(&mut __cur));
            }
        }
        if !__cur.is_empty() {
            __chunks.push(__cur);
        }
        __chunks.push(" ".to_string());
    }
    if __chunks.last().is_some_and(|__c| __c == " ") {
        __chunks.pop();
    }
    let mut __lines: Vec<String> = Vec::new();
    let mut __cur_line: Vec<String> = Vec::new();
    let mut __cur_len = 0usize;
    let mut __idx = 0;
    while __idx < __chunks.len() {
        let __chunk = __chunks[__idx].clone();
        let __chunk_len = __chunk.chars().count();
        if __cur_len + __chunk_len <= __width {
            __cur_line.push(__chunk);
            __cur_len += __chunk_len;
            __idx += 1;
            continue;
        }
        // Chunk does not fit.
        if __chunk == " " {
            // Whitespace at a break is dropped (drop_whitespace).
            __idx += 1;
            if !__cur_line.is_empty() {
                __lines.push(__cur_line.concat().trim_end().to_string());
                __cur_line = Vec::new();
                __cur_len = 0;
            }
            continue;
        }
        if __cur_len >= __width {
            __lines.push(__cur_line.concat().trim_end().to_string());
            __cur_line = Vec::new();
            __cur_len = 0;
            continue;
        }
        // Break a long chunk to fill the line.
        let __space_left = __width - __cur_len;
        if __space_left > 0 && __chunk_len > __space_left {
            let __head: String = __chunk.chars().take(__space_left).collect();
            let __tail: String = __chunk.chars().skip(__space_left).collect();
            __cur_line.push(__head);
            __lines.push(__cur_line.concat().trim_end().to_string());
            __cur_line = Vec::new();
            __cur_len = 0;
            __chunks[__idx] = __tail;
            continue;
        }
        if !__cur_line.is_empty() {
            __lines.push(__cur_line.concat().trim_end().to_string());
            __cur_line = Vec::new();
            __cur_len = 0;
            continue;
        }
        __cur_line.push(__chunk);
        __cur_len += __chunk_len;
        __idx += 1;
    }
    if !__cur_line.is_empty() {
        let __line = __cur_line.concat().trim_end().to_string();
        if !__line.is_empty() {
            __lines.push(__line);
        }
    }
    __lines
}
#[allow(dead_code)]
fn __xlate_arg_fill_text(__text: &str, __width: usize, __indent: usize) -> String {
    let __collapsed = __xlate_arg_collapse_ws(__text);
    let __lines = __xlate_arg_wrap(&__collapsed, __width.saturating_sub(__indent).max(1));
    let __pad = " ".repeat(__indent);
    __lines
        .iter()
        .map(|__l| format!("{}{}", __pad, __l))
        .collect::<Vec<_>>()
        .join("\n")
}
#[allow(dead_code)]
fn __xlate_arg_format_text(__text: &str, __prog: &str, __width: usize, __indent: usize) -> String {
    let mut __text = __text.to_string();
    if __text.contains("%(prog)") {
        __text = __xlate_arg_percent_format(&__text, &[("prog", __prog.to_string())]);
    }
    let __text_width = (__width.saturating_sub(__indent)).max(11);
    format!(
        "{}\n\n",
        __xlate_arg_fill_text(&__text, __text_width, __indent)
    )
}
#[allow(dead_code)]
fn __xlate_arg_percent_format(__text: &str, __params: &[(&str, String)]) -> String {
    let mut __out = String::new();
    let __chars: Vec<char> = __text.chars().collect();
    let mut __i = 0;
    while __i < __chars.len() {
        if __chars[__i] == '%' && __i + 1 < __chars.len() {
            if __chars[__i + 1] == '%' {
                __out.push('%');
                __i += 2;
                continue;
            }
            if __chars[__i + 1] == '(' {
                if let Some(__close) = __chars[__i + 2..].iter().position(|__c| *__c == ')') {
                    let __key: String = __chars[__i + 2..__i + 2 + __close].iter().collect();
                    let __after = __i + 2 + __close + 1;
                    // Optional flags/width then conversion char.
                    let mut __j = __after;
                    while __j < __chars.len()
                        && (__chars[__j].is_ascii_digit() || "#0- +".contains(__chars[__j]))
                    {
                        __j += 1;
                    }
                    if __j < __chars.len() && "srdifgGeExXo".contains(__chars[__j]) {
                        let __conv = __chars[__j];
                        if let Some((_, __value)) = __params.iter().find(|(__k, _)| *__k == __key) {
                            if __conv == 'r' {
                                __out.push_str(&__xlate_arg_repr_str(__value));
                            } else {
                                __out.push_str(__value);
                            }
                            __i = __j + 1;
                            continue;
                        }
                    }
                }
            }
        }
        __out.push(__chars[__i]);
        __i += 1;
    }
    __out
}
#[allow(dead_code)]
fn __xlate_arg_metavar(__action: &__XlateArgAction, __default_metavar: &str) -> __XlateMetavar {
    if !__action.metavar_suppress {
        if let Some(__m) = &__action.metavar {
            return __m.clone();
        }
    } else {
        return __XlateMetavar::Single("==SUPPRESS==".to_string());
    }
    if let Some(__choices) = __action.effective_choices() {
        let __strs: Vec<String> = __choices.iter().map(|__c| __c.py_str()).collect();
        return __XlateMetavar::Single(format!("{{{}}}", __strs.join(",")));
    }
    __XlateMetavar::Single(__default_metavar.to_string())
}
#[allow(dead_code)]
fn __xlate_arg_format_args(__action: &__XlateArgAction, __default_metavar: &str) -> String {
    let __metavar = __xlate_arg_metavar(__action, __default_metavar);
    let __one = |__m: &__XlateMetavar| -> String {
        match __m {
            __XlateMetavar::Single(__s) => __s.clone(),
            __XlateMetavar::Tuple(__tuple) => {
                if __tuple.len() == 1 {
                    __tuple[0].clone()
                } else {
                    __tuple.join(" ")
                }
            }
        }
    };
    match &__action.nargs {
        __XlateNargs::One => __one(&__metavar),
        __XlateNargs::Optional => format!("[{}]", __one(&__metavar)),
        __XlateNargs::ZeroOrMore => match &__metavar {
            __XlateMetavar::Tuple(__tuple) if __tuple.len() == 2 => {
                format!("[{} [{} ...]]", __tuple[0], __tuple[1])
            }
            _ => format!("[{} ...]", __one(&__metavar)),
        },
        __XlateNargs::OneOrMore => match &__metavar {
            __XlateMetavar::Tuple(__tuple) if __tuple.len() == 2 => {
                format!("{} [{} ...]", __tuple[0], __tuple[1])
            }
            _ => {
                let __m = __one(&__metavar);
                format!("{} [{} ...]", __m, __m)
            }
        },
        __XlateNargs::Remainder => "...".to_string(),
        __XlateNargs::Parser => format!("{} ...", __one(&__metavar)),
        __XlateNargs::Suppress => String::new(),
        __XlateNargs::Count(__n) => {
            if *__n <= 0 {
                String::new()
            } else {
                match &__metavar {
                    __XlateMetavar::Tuple(__tuple) => __tuple.join(" "),
                    __XlateMetavar::Single(__s) => vec![__s.clone(); *__n as usize].join(" "),
                }
            }
        }
    }
}
#[allow(dead_code)]
fn __xlate_arg_default_metavar_optional(__action: &__XlateArgAction) -> String {
    __action.dest.clone().unwrap_or_default().to_uppercase()
}
#[allow(dead_code)]
fn __xlate_arg_default_metavar_positional(__action: &__XlateArgAction) -> String {
    __action.dest.clone().unwrap_or_default()
}
#[allow(dead_code)]
fn __xlate_arg_format_actions_usage(__actions: &[&__XlateArgAction]) -> String {
    let mut __parts: Vec<String> = Vec::new();
    for __action in __actions {
        if __action.help_suppress {
            continue;
        }
        if __action.option_strings.is_empty() {
            let __default = __xlate_arg_default_metavar_positional(__action);
            __parts.push(__xlate_arg_format_args(__action, &__default));
        } else {
            let __part = if __action.nargs == __XlateNargs::Count(0) {
                if __action.kind == __XlateActionKind::BoolOptional {
                    __action.option_strings.join(" | ")
                } else {
                    __action.option_strings[0].clone()
                }
            } else {
                let __default = __xlate_arg_default_metavar_optional(__action);
                let __args_string = __xlate_arg_format_args(__action, &__default);
                format!("{} {}", __action.option_strings[0], __args_string)
            };
            if __action.required {
                __parts.push(__part);
            } else {
                __parts.push(format!("[{}]", __part));
            }
        }
    }
    __parts.join(" ")
}
#[allow(dead_code)]
fn __xlate_arg_usage_parts(__usage: &str) -> Vec<String> {
    // re.findall(r'\(.*?\)+(?=\s|$)|$$.*?$$+(?=\s|$)|\S+', usage)
    let __chars: Vec<char> = __usage.chars().collect();
    let mut __parts = Vec::new();
    let mut __i = 0;
    while __i < __chars.len() {
        if __chars[__i].is_whitespace() {
            __i += 1;
            continue;
        }
        let __open = __chars[__i];
        if __open == '(' || __open == '[' {
            let __close = if __open == '(' { ')' } else { ']' };
            let mut __found: Option<usize> = None;
            let mut __j = __i + 1;
            while __j < __chars.len() {
                if __chars[__j] == __close {
                    let mut __k = __j;
                    while __k < __chars.len() && __chars[__k] == __close {
                        __k += 1;
                    }
                    if __k >= __chars.len() || __chars[__k].is_whitespace() {
                        __found = Some(__k);
                        break;
                    }
                    __j = __k;
                } else {
                    __j += 1;
                }
            }
            if let Some(__end) = __found {
                __parts.push(__chars[__i..__end].iter().collect());
                __i = __end;
                continue;
            }
        }
        let mut __j = __i;
        while __j < __chars.len() && !__chars[__j].is_whitespace() {
            __j += 1;
        }
        __parts.push(__chars[__i..__j].iter().collect());
        __i = __j;
    }
    __parts
}
#[allow(dead_code)]
impl __XlateArgParser {
    fn format_usage(&self) -> String {
        __xlate_arg_collapse_long_breaks(&self.format_usage_raw_inner(false))
    }
    fn format_usage_subset(&self, __positionals_only: bool) -> String {
        __xlate_arg_collapse_long_breaks(&self.format_usage_raw_inner(__positionals_only))
    }
    // Raw "usage: ...\n\n" item as the formatter builds it;
    // positionals_only mirrors add_subparsers' prog-prefix computation.
    fn format_usage_raw_inner(&self, __positionals_only: bool) -> String {
        let __width = __xlate_arg_width();
        let __inner = self.inner.borrow();
        if __inner.usage_suppress {
            return String::new();
        }
        let __prefix = if __positionals_only { "" } else { "usage: " };
        let __usage = if let Some(__custom) = &__inner.usage {
            __xlate_arg_percent_format(__custom, &[("prog", __inner.prog.clone())])
        } else {
            let __actions: Vec<&__XlateArgAction> = if __positionals_only {
                __inner
                    .actions
                    .iter()
                    .filter(|__a| __a.option_strings.is_empty())
                    .collect()
            } else {
                __inner.actions.iter().collect()
            };
            if __actions.is_empty() {
                __inner.prog.clone()
            } else {
                let __optionals: Vec<&__XlateArgAction> = __actions
                    .iter()
                    .filter(|__a| !__a.option_strings.is_empty())
                    .copied()
                    .collect();
                let __positionals: Vec<&__XlateArgAction> = __actions
                    .iter()
                    .filter(|__a| __a.option_strings.is_empty())
                    .copied()
                    .collect();
                let mut __all = __optionals.clone();
                __all.extend(__positionals.iter().copied());
                let __action_usage = __xlate_arg_format_actions_usage(&__all);
                let __prog = __inner.prog.clone();
                let mut __usage = if __action_usage.is_empty() {
                    __prog.clone()
                } else {
                    format!("{} {}", __prog, __action_usage)
                };
                let __text_width = __width;
                if __prefix.chars().count() + __usage.chars().count() > __text_width {
                    let __opt_usage = __xlate_arg_format_actions_usage(&__optionals);
                    let __pos_usage = __xlate_arg_format_actions_usage(&__positionals);
                    let __opt_parts = __xlate_arg_usage_parts(&__opt_usage);
                    let __pos_parts = __xlate_arg_usage_parts(&__pos_usage);
                    fn __get_lines(
                        __parts: &[String],
                        __indent: &str,
                        __prefix: Option<&str>,
                        __text_width: usize,
                    ) -> Vec<String> {
                        let mut __lines: Vec<String> = Vec::new();
                        let mut __line: Vec<String> = Vec::new();
                        let __indent_len = __indent.chars().count();
                        let mut __line_len: i64 = match __prefix {
                            Some(__p) => __p.chars().count() as i64 - 1,
                            None => __indent_len as i64 - 1,
                        };
                        for __part in __parts {
                            let __part_len = __part.chars().count() as i64;
                            if __line_len + 1 + __part_len > __text_width as i64
                                && !__line.is_empty()
                            {
                                __lines.push(format!("{}{}", __indent, __line.join(" ")));
                                __line = Vec::new();
                                __line_len = __indent_len as i64 - 1;
                            }
                            __line.push(__part.clone());
                            __line_len += __part_len + 1;
                        }
                        if !__line.is_empty() {
                            __lines.push(format!("{}{}", __indent, __line.join(" ")));
                        }
                        if __prefix.is_some() && !__lines.is_empty() {
                            __lines[0] = __lines[0].chars().skip(__indent_len).collect();
                        }
                        __lines
                    }
                    let __lines: Vec<String> =
                        if (__prefix.chars().count() + __prog.chars().count()) as f64
                            <= 0.75 * __text_width as f64
                        {
                            let __indent =
                                " ".repeat(__prefix.chars().count() + __prog.chars().count() + 1);
                            if !__opt_parts.is_empty() {
                                let mut __first = vec![__prog.clone()];
                                __first.extend(__opt_parts.iter().cloned());
                                let mut __lines =
                                    __get_lines(&__first, &__indent, Some(__prefix), __text_width);
                                __lines.extend(__get_lines(
                                    &__pos_parts,
                                    &__indent,
                                    None,
                                    __text_width,
                                ));
                                __lines
                            } else if !__pos_parts.is_empty() {
                                let mut __first = vec![__prog.clone()];
                                __first.extend(__pos_parts.iter().cloned());
                                __get_lines(&__first, &__indent, Some(__prefix), __text_width)
                            } else {
                                vec![__prog.clone()]
                            }
                        } else {
                            let __indent = " ".repeat(__prefix.chars().count());
                            let mut __parts = __opt_parts.clone();
                            __parts.extend(__pos_parts.iter().cloned());
                            let mut __lines = __get_lines(&__parts, &__indent, None, __text_width);
                            if __lines.len() > 1 {
                                __lines = __get_lines(&__opt_parts, &__indent, None, __text_width);
                                __lines.extend(__get_lines(
                                    &__pos_parts,
                                    &__indent,
                                    None,
                                    __text_width,
                                ));
                            }
                            let mut __all_lines = vec![__prog.clone()];
                            __all_lines.extend(__lines);
                            __all_lines
                        };
                    __usage = __lines.join("\n");
                }
                __usage
            }
        };
        format!("{}{}\n\n", __prefix, __usage)
    }
    fn format_help(&self) -> String {
        let __width = __xlate_arg_width();
        let mut __parts: Vec<String> = Vec::new();
        // usage (raw, before format_help post-processing)
        {
            let __inner = self.inner.borrow();
            if !__inner.usage_suppress {
                drop(__inner);
                __parts.push(self.format_usage_raw_inner(false));
            }
        }
        let (__description, __description_suppress, __epilog, __epilog_suppress, __prog) = {
            let __inner = self.inner.borrow();
            (
                __inner.description.clone(),
                __inner.description_suppress,
                __inner.epilog.clone(),
                __inner.epilog_suppress,
                __inner.prog.clone(),
            )
        };
        if !__description_suppress {
            if let Some(__desc) = &__description {
                __parts.push(__xlate_arg_format_text(__desc, &__prog, __width, 0));
            }
        }
        // Action max length across all groups (formatter state).
        let __action_max_length = {
            let __inner = self.inner.borrow();
            let mut __max = 0usize;
            for __group in &__inner.groups {
                for __idx in &__group.action_idx {
                    let __action = &__inner.actions[*__idx];
                    if __action.help_suppress {
                        continue;
                    }
                    let mut __invocations = vec![__xlate_arg_invocation(__action)];
                    for __sub in __xlate_arg_subactions(__action) {
                        __invocations.push(__sub.0);
                    }
                    let __inv_len = __invocations
                        .iter()
                        .map(|__s| __s.chars().count())
                        .max()
                        .unwrap_or(0);
                    __max = __max.max(__inv_len + 2);
                }
            }
            __max
        };
        let __groups_snapshot: Vec<(String, Option<String>, Vec<usize>)> = {
            let __inner = self.inner.borrow();
            __inner
                .groups
                .iter()
                .map(|__g| {
                    (
                        __g.title.clone(),
                        __g.description.clone(),
                        __g.action_idx.clone(),
                    )
                })
                .collect()
        };
        for (__title, __group_desc, __action_idx) in &__groups_snapshot {
            let mut __item_help = String::new();
            if let Some(__desc) = __group_desc {
                __item_help.push_str(&__xlate_arg_format_text(__desc, &__prog, __width, 2));
            }
            for __idx in __action_idx {
                let __action = self.inner.borrow().actions[*__idx].clone();
                if __action.help_suppress {
                    continue;
                }
                __item_help.push_str(&__xlate_arg_format_action(
                    &__action,
                    2,
                    __action_max_length,
                    __width,
                    &__prog,
                ));
            }
            if __item_help.is_empty() {
                continue;
            }
            __parts.push(format!("\n{}:\n{}\n", __title, __item_help));
        }
        if !__epilog_suppress {
            if let Some(__epi) = &__epilog {
                __parts.push(__xlate_arg_format_text(__epi, &__prog, __width, 0));
            }
        }
        let __help = __parts.concat();
        __xlate_arg_collapse_long_breaks(&__help)
    }
}
#[allow(dead_code)]
fn __xlate_arg_collapse_long_breaks(__help: &str) -> String {
    if __help.is_empty() {
        return String::new();
    }
    let mut __out = String::new();
    let mut __run = 0;
    for __c in __help.chars() {
        if __c == '\n' {
            __run += 1;
            if __run <= 2 {
                __out.push(__c);
            }
        } else {
            __run = 0;
            __out.push(__c);
        }
    }
    let __trimmed = __out.trim_matches('\n');
    if __trimmed.is_empty() {
        String::new()
    } else {
        format!("{}\n", __trimmed)
    }
}
#[allow(dead_code)]
fn __xlate_arg_subactions(__action: &__XlateArgAction) -> Vec<(String, Option<String>)> {
    // (invocation, help) for subparser choices pseudo-actions.
    if __action.kind != __XlateActionKind::SubParsers {
        return Vec::new();
    }
    match &__action.sub {
        Some(__sub) => __sub
            .borrow()
            .choices_actions
            .iter()
            .map(|__ca| {
                let __metavar = if __ca.aliases.is_empty() {
                    __ca.name.clone()
                } else {
                    format!("{} ({})", __ca.name, __ca.aliases.join(", "))
                };
                (__metavar, __ca.help.clone())
            })
            .collect(),
        None => Vec::new(),
    }
}
#[allow(dead_code)]
fn __xlate_arg_invocation(__action: &__XlateArgAction) -> String {
    if __action.option_strings.is_empty() {
        let __default = __xlate_arg_default_metavar_positional(__action);
        let __metavar = __xlate_arg_metavar(__action, &__default);
        return match __metavar {
            __XlateMetavar::Single(__s) => __s,
            __XlateMetavar::Tuple(__tuple) => {
                if __tuple.len() == 1 {
                    __tuple[0].clone()
                } else {
                    __xlate_raise(
                        "ValueError",
                        "too many values to unpack (expected 1)".to_string(),
                    )
                }
            }
        };
    }
    if __action.nargs == __XlateNargs::Count(0) {
        return __action.option_strings.join(", ");
    }
    let __default = __xlate_arg_default_metavar_optional(__action);
    let __args_string = __xlate_arg_format_args(__action, &__default);
    __action
        .option_strings
        .iter()
        .map(|__opt| format!("{} {}", __opt, __args_string))
        .collect::<Vec<_>>()
        .join(", ")
}
#[allow(dead_code)]
fn __xlate_arg_expand_help(__action: &__XlateArgAction, __prog: &str) -> String {
    let __help = __action.help.clone().unwrap_or_default();
    if !__help.contains('%') {
        return __help;
    }
    let __choices = match __action.effective_choices() {
        Some(__cs) => __cs
            .iter()
            .map(|__c| __c.py_str())
            .collect::<Vec<_>>()
            .join(", "),
        None => "None".to_string(),
    };
    let __metavar = match &__action.metavar {
        Some(__XlateMetavar::Single(__s)) => __s.clone(),
        Some(__XlateMetavar::Tuple(__t)) => format!(
            "({})",
            __t.iter()
                .map(|__s| __xlate_arg_repr_str(__s))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        None => "None".to_string(),
    };
    let __params: Vec<(&str, String)> = vec![
        ("prog", __prog.to_string()),
        (
            "dest",
            __action
                .dest
                .clone()
                .unwrap_or_else(|| "==SUPPRESS==".to_string()),
        ),
        ("default", __action.default.py_str()),
        ("choices", __choices),
        ("metavar", __metavar),
        (
            "required",
            if __action.required {
                "True".to_string()
            } else {
                "False".to_string()
            },
        ),
        (
            "type",
            __action
                .type_name
                .clone()
                .unwrap_or_else(|| "None".to_string()),
        ),
        (
            "nargs",
            match &__action.nargs {
                __XlateNargs::One => "None".to_string(),
                __XlateNargs::Optional => "?".to_string(),
                __XlateNargs::ZeroOrMore => "*".to_string(),
                __XlateNargs::OneOrMore => "+".to_string(),
                __XlateNargs::Parser => "A...".to_string(),
                __XlateNargs::Remainder => "...".to_string(),
                __XlateNargs::Suppress => "==SUPPRESS==".to_string(),
                __XlateNargs::Count(__n) => __n.to_string(),
            },
        ),
        ("const", __action.const_value.py_str()),
        ("help", __help.clone()),
    ];
    __xlate_arg_percent_format(&__help, &__params)
}
#[allow(dead_code)]
fn __xlate_arg_format_action(
    __action: &__XlateArgAction,
    __indent: usize,
    __action_max_length: usize,
    __width: usize,
    __prog: &str,
) -> String {
    let __max_help_position = 24usize.min((__width.saturating_sub(20)).max(4));
    let __help_position = (__action_max_length + 2).min(__max_help_position);
    let __help_width = (__width.saturating_sub(__help_position)).max(11);
    let __action_width = __help_position.saturating_sub(__indent + 2);
    let __header = __xlate_arg_invocation(__action);
    let mut __parts: Vec<String> = Vec::new();
    let mut __indent_first = 0usize;
    if __action.help.is_none() || __action.help.as_deref() == Some("") {
        // `if not action.help` in CPython (None or empty string).
        if __action.help.as_deref().is_none_or(|__h| __h.is_empty()) {
            __parts.push(format!("{}{}\n", " ".repeat(__indent), __header));
        }
    } else if __header.chars().count() <= __action_width {
        __parts.push(format!(
            "{}{:<width$}  ",
            " ".repeat(__indent),
            __header,
            width = __action_width
        ));
        __indent_first = 0;
    } else {
        __parts.push(format!("{}{}\n", " ".repeat(__indent), __header));
        __indent_first = __help_position;
    }
    if let Some(__help) = &__action.help {
        if !__help.trim().is_empty() {
            let __help_text = __xlate_arg_expand_help(__action, __prog);
            if !__help_text.is_empty() {
                let __collapsed = __xlate_arg_collapse_ws(&__help_text);
                let __lines = __xlate_arg_wrap(&__collapsed, __help_width);
                if let Some(__first) = __lines.first() {
                    __parts.push(format!("{}{}\n", " ".repeat(__indent_first), __first));
                    for __line in &__lines[1..] {
                        __parts.push(format!("{}{}\n", " ".repeat(__help_position), __line));
                    }
                }
            }
        } else if !__parts.last().is_some_and(|__p| __p.ends_with('\n')) {
            __parts.push("\n".to_string());
        }
    }
    for (__sub_invocation, __sub_help) in __xlate_arg_subactions(__action) {
        let __sub_action = __XlateArgAction {
            option_strings: Vec::new(),
            dest: Some(__sub_invocation.clone()),
            nargs: __XlateNargs::One,
            const_value: __XlateArgValue::Null,
            default: __XlateArgValue::Null,
            type_name: None,
            choices: None,
            required: false,
            help: __sub_help,
            help_suppress: false,
            metavar: Some(__XlateMetavar::Single(__sub_invocation)),
            metavar_suppress: false,
            kind: __XlateActionKind::Store,
            version: None,
            sub: None,
        };
        __parts.push(__xlate_arg_format_action(
            &__sub_action,
            __indent + 2,
            __action_max_length,
            __width,
            __prog,
        ));
    }
    __parts.concat()
}

// from __future__ import annotations (compile-time only)

// import argparse (mapped)

// import json (mapped)

// import os (mapped)

// import re (mapped)

// import subprocess (mapped)

// import sys (mapped)

// import datetime (mapped)

pub fn __data_PR_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"#(\\d+)"))
}

pub fn __data_MERGE_SUBJECT_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"^Merge pull request #\\d+ from \\S+\\s*$"))
}

pub fn _git(repo: String, args: Vec<String>) -> String {
    let mut result = __xlate_subprocess_run(
        &{
            let mut __star_0: Vec<String> = Vec::new();
            __star_0.push("git".to_string());
            __star_0.push("-C".to_string());
            __star_0.push(repo);
            __star_0.extend(args.iter().cloned());
            __star_0
        },
        true,
        false,
        None,
        Some((30) as f64),
        None,
        None,
    );
    if result.returncode != 0 {
        __xlate_raise(
            "RuntimeError",
            format!("{}", {
                let __v = (result.stderr.trim().to_string()).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    ("git failed").to_string()
                }
            }),
        );
    }
    result.stdout.clone()
}

pub fn collect_prs(repo: String, head: String, base: String) -> Vec<Value> {
    let mut fmt = "%s%x1f%b%x1e";
    let mut log = "";
    if !(base).is_empty() {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_2: Option<Vec<Value>> = None;
            let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_1 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<Value>> {
                    log = _git(
                        repo,
                        vec![
                            "log".to_string(),
                            format!("--pretty=format:{}", fmt),
                            format!("{}..{}", base, head),
                        ],
                    );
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
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Vec<Value>> {
                                    log = "";
                                    None
                                },
                            ));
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
                return __v;
            }
        }
    }
    if !(!(log.trim().to_string()).is_empty()) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_6: Option<Vec<Value>> = None;
            let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_5 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<Value>> {
                    log = _git(
                        repo,
                        vec![
                            "log".to_string(),
                            "-1".to_string(),
                            format!("--pretty=format:{}", fmt),
                            head,
                        ],
                    );
                    None
                }));
            match __try_res_5 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_6 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Vec<Value>> {
                                    return Some(Vec::<serde_json::Value>::new());
                                    None
                                },
                            ));
                            match __h_res_8 {
                                Ok(__hr) => {
                                    __try_ret_6 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_7 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_7 = Some(__payload);
                        }
                    } else {
                        __try_pend_7 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_7 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_6 {
                return __v;
            }
        }
    }
    let mut prs: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut seen: HashSet<i64> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| (__x).as_i64().unwrap())
            .collect::<HashSet<i64>>()
    };
    for record in log
        .split(&"")
        .map(|__s| __s.to_string())
        .collect::<Vec<String>>()
    {
        record = {
            let __chars = "\n";
            record
                .trim_matches(|__c: char| __chars.contains(__c))
                .to_string()
        };
        if !(!(record.trim().to_string()).is_empty()) {
            continue;
        }
        let (mut subject, _, mut body) = __xlate_partition(&record, &"", false);
        subject = subject.trim().to_string();
        let mut body_lines = __xlate_splitlines(&body)
            .iter()
            .filter(|line| !((**line).trim().to_string()).is_empty())
            .map(|line| (*line).trim().to_string())
            .collect::<Vec<_>>();
        let mut r#match = __data_PR_RE().search(&subject);
        if !((r#match).as_ref().is_some_and(|__x| true)) {
            continue;
        }
        let mut number = __xlate_parse_int(&r#match.clone().unwrap().group(1));
        if seen.contains(&number) {
            continue;
        }
        {
            seen.insert(number);
        };
        if {
            let __v = (__data_MERGE_SUBJECT_RE().match_(&subject)).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                body_lines
            } else {
                __v
            }
        } {
            let mut title = __xlate_index(&(body_lines), 0 as i64);
        } else {
            let mut title = {
                let __v = (__XlatePattern::new(&"\\s*\\(#\\d+\\)\\s*$")
                    .sub(&"", &subject)
                    .trim()
                    .to_string())
                .clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    subject
                }
            };
        }
        prs.push(serde_json::Value::Object(
            vec![
                (
                    ("number").to_string(),
                    serde_json::to_value(&(number)).unwrap(),
                ),
                (
                    ("title").to_string(),
                    serde_json::to_value(&(title)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
    }
    prs
}

pub fn __py_main() -> i64 {
    let mut parser = __XlateArgParser::new(Default::default());
    parser.clone().add_argument(__XlateActionConfig {
        option_strings: vec!["--path".to_string()],
        required: Some(true),
        ..Default::default()
    });
    parser.clone().add_argument(__XlateActionConfig {
        option_strings: vec!["--repo".to_string()],
        required: Some(true),
        ..Default::default()
    });
    parser.clone().add_argument(__XlateActionConfig {
        option_strings: vec!["--state".to_string()],
        required: Some(true),
        choices: Some(vec![
            __XlateArgValue::Str("building".to_string()),
            __XlateArgValue::Str("deployed".to_string()),
            __XlateArgValue::Str("failed".to_string()),
        ]),
        ..Default::default()
    });
    parser.clone().add_argument(__XlateActionConfig {
        option_strings: vec!["--head".to_string()],
        default: Some(__XlateArgValue::Str("".to_string())),
        ..Default::default()
    });
    parser.clone().add_argument(__XlateActionConfig {
        option_strings: vec!["--base".to_string()],
        default: Some(__XlateArgValue::Str("".to_string())),
        ..Default::default()
    });
    let mut args = parser.clone().parse_args_ns(None, None);
    let mut head = args.clone().get_string("head");
    if !(!(head).is_empty()) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_10: Option<i64> = None;
            let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_9 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                    head = _git(
                        args.clone().get_string("repo"),
                        vec!["rev-parse".to_string(), "HEAD".to_string()],
                    )
                    .trim()
                    .to_string();
                    None
                }));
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
                            let __h_res_12 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<i64> {
                                    head = "".to_string();
                                    None
                                }),
                            );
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
        }
    }
    let mut base = args.clone().get_string("base");
    if __truthy(
        &({
            let __v = (base).clone();
            if !(__v).is_empty() {
                serde_json::to_value(&(base == head)).unwrap()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        base = "".to_string();
    }
    let mut now =
        __XlateDatetime::now(Some(__XlateTimezone::utc())).isoformat_sep_timespec("T", "seconds");
    let mut started_at = now;
    let mut existing: Value = serde_json::Value::Object(vec![].into_iter().collect());
    {
        __xlate_install_exc_hook();
        let mut __try_ret_14: Option<i64> = None;
        let mut __try_pend_15: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_13 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                let fh = args.clone().get_string("path").to_string();
                existing = json.load(fh);
                if (__xlate_value_compare(
                    "==",
                    &(__get(&existing, "commit")).clone(),
                    &serde_json::to_value(&(head)).unwrap(),
                ) && ({
                    let __v = &(__get(&existing, "started_at"));
                    (__v.is_string())
                })) {
                    started_at = __str_of(
                        &((existing)
                            .get("started_at")
                            .unwrap_or_else(|| {
                                __xlate_raise("KeyError", format!("'{}'", "started_at"))
                            })
                            .clone()),
                    );
                }
                None
            }));
        match __try_res_13 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_14 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_16 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<i64> {
                                existing = serde_json::Value::Object(vec![].into_iter().collect());
                                None
                            },
                        ));
                        match __h_res_16 {
                            Ok(__hr) => {
                                __try_ret_14 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_15 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_15 = Some(__payload);
                    }
                } else {
                    __try_pend_15 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_15 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_14 {
            return __v;
        }
    }
    let mut prs = if !(head).is_empty() {
        collect_prs(args.clone().get_string("repo"), head, base)
    } else {
        {
            let __src: Vec<String> = (vec![]);
            __src
                .into_iter()
                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                .collect::<Vec<Value>>()
        }
    };
    if (!(!(prs).is_empty())
        && ({
            let __v = &(__get(&existing, "prs"));
            (__v.is_array())
        })
        && __xlate_value_compare(
            "==",
            &(__get(&existing, "commit")).clone(),
            &serde_json::to_value(&(head)).unwrap(),
        ))
    {
        prs = (existing)
            .get("prs")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "prs")))
            .clone();
    }
    let mut payload = serde_json::Value::Object(
        vec![
            (
                ("state").to_string(),
                serde_json::to_value(&(args.clone().get_string("state"))).unwrap(),
            ),
            (
                ("commit").to_string(),
                serde_json::to_value(&(head)).unwrap(),
            ),
            (("prs").to_string(), serde_json::to_value(&(prs)).unwrap()),
            (
                ("started_at").to_string(),
                serde_json::to_value(&(started_at)).unwrap(),
            ),
            (
                ("finished_at").to_string(),
                serde_json::to_value(
                    &(if args.clone().get_string("state").as_str() == "building" {
                        {
                            let _ = (());
                            serde_json::Value::Null
                        }
                    } else {
                        serde_json::to_value(&(now)).unwrap()
                    }),
                )
                .unwrap(),
            ),
            (
                ("updated_at").to_string(),
                serde_json::to_value(&(now)).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    std::fs::create_dir_all(
        &std::path::Path::new(&args.clone().get_string("path"))
            .parent()
            .map(|__s| __s.to_string_lossy().into_owned())
            .unwrap_or_default(),
    )
    .unwrap();
    let mut tmp = format!("{}.tmp{}", args.clone().get_string("path"), os.getpid());
    let mut fh = std::fs::File::create(&tmp).unwrap();
    json.dump(payload, fh);
    {
        use std::io::Write;
        write!(fh, "{}", "\n").unwrap();
    };
    std::fs::rename(&tmp, &args.clone().get_string("path")).unwrap();
    0
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        std::process::exit(__py_main() as i32);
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
