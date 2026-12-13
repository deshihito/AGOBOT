//! アクションレジストリ: AGO BOT の全機能（アクション）定義の単一の真実。
//!
//! コマンド一本化（/general /vc /game /support /help のパネル方式）では、機能の
//! 定義が入口ごとに二重管理されていた（パネル用リスト、SHORTCUT_ROOTS、
//! AI tools の BLOCKED_ACTIONS など）。そのため「機能を足してもショートカットや
//! AI tools の候補に自動で増えない」というズレが起きていた。
//!
//! このモジュールがアクション定義の唯一の置き場所になる:
//!
//! - 各ルートの登録は、既存の正リスト（GENERAL_ACTIONS / SUPPORT_ACTIONS /
//!   GAME_ORDER など）から導出するビルダ関数で行う。手書きの複写は増やさない。
//! - ``build_shortcut_roots()`` が SHORTCUT_ROOTS と同形状の辞書を生成する。
//! - AI 代理実行の候補は ``surfaces`` に "aitools" を含み ``risk != "blocked"``
//!   なアクションだけにする（候補の定義はこのモジュールの surfaces / risk が正）。
//!
//! risk の意味（このモジュールでの定義）:
//! - "safe": AI tools の代理実行可
//! - "confirm": AI tools の候補に入るが、実行前に確認ビューを挟む（AI_CONFIRM_IDS が対象）
//! - "blocked": AI tools の代理実行対象外。パネル／ショートカットは surfaces で決まる
//!
//! surfaces は入口ごとの可否（"panel" / "shortcut" / "aitools" / "palette"）が正。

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

// import dataclasses (mapped)

// typing import (Any, Iterable) (erased)

pub fn __data_PARAM_TYPES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "text".to_string(),
            "int".to_string(),
            "number".to_string(),
            "bool".to_string(),
            "choice".to_string(),
            "member".to_string(),
            "user".to_string(),
            "channel".to_string(),
            "role".to_string(),
            "duration".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_SURFACE_NAMES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "panel".to_string(),
            "shortcut".to_string(),
            "aitools".to_string(),
            "palette".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_RISK_LEVELS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "safe".to_string(),
            "confirm".to_string(),
            "blocked".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub const ROOT_ORDER: (&str, &str, &str, &str, &str) = ("general", "vc", "game", "support", "help");

pub const ROOT_LABELS: &[(&str, &str)] = &[
    ("general", "/general"),
    ("vc", "/vc"),
    ("game", "/game"),
    ("support", "/support"),
    ("help", "/help"),
];

pub fn __data_ALL_SURFACES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "panel".to_string(),
            "shortcut".to_string(),
            "aitools".to_string(),
            "palette".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_AI_BLOCKED_IDS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "general:pay".to_string(),
            "general:token_buy".to_string(),
            "general:token_sell".to_string(),
            "general:item_buy".to_string(),
            "general:item_use".to_string(),
            "general:box_open".to_string(),
            "general:machine_buy".to_string(),
            "general:workshop_claim".to_string(),
            "general:craft".to_string(),
            "general:mining".to_string(),
            "general:lottery_buy".to_string(),
            "general:steal".to_string(),
            "general:slot".to_string(),
            "general:double".to_string(),
            "general:blackjack".to_string(),
            "general:dice".to_string(),
            "general:bj_duel".to_string(),
            "general:daily_report".to_string(),
            "general:gacha".to_string(),
            "general:fujo_register".to_string(),
            "general:fujo_freeze".to_string(),
            "general:fujo_panic_disable".to_string(),
            "general:shortcut_manage".to_string(),
            "general:ai_default".to_string(),
            "general:reasoning_default".to_string(),
            "general:optout_settings".to_string(),
            "general:translation_settings".to_string(),
            "general:zeta_reset".to_string(),
            "general:status".to_string(),
            "general:miq_settings".to_string(),
            "general:meme_create".to_string(),
            "general:story54".to_string(),
            "general:fast_html".to_string(),
            "general:bg_cutout".to_string(),
            "general:item_sell".to_string(),
            "general:starter_claim".to_string(),
            "general:daily_bonus_claim".to_string(),
            "general:craft_commission".to_string(),
            "general:miq_refuse".to_string(),
            "general:miq_create".to_string(),
            "general:ai_chat".to_string(),
            "general:role_shop_manage".to_string(),
            "general:gacha_party".to_string(),
            "support:clear".to_string(),
            "support:role_bulk".to_string(),
            "support:muted".to_string(),
            "support:ticket".to_string(),
            "support:honeypot".to_string(),
            "support:whisper".to_string(),
            "support:binjou".to_string(),
            "support:message_log".to_string(),
            "support:moderation_log".to_string(),
            "vc:record_start".to_string(),
            "vc:transcribe_start".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_MESSAGE_SHORTCUT_BLOCKED_IDS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "general:miq_settings".to_string(),
            "general:ai_default".to_string(),
            "general:reasoning_default".to_string(),
            "general:translation_settings".to_string(),
            "general:optout_settings".to_string(),
            "general:exp_status".to_string(),
            "general:status".to_string(),
            "general:garden".to_string(),
            "general:items".to_string(),
            "general:workshop".to_string(),
            "general:money_panel".to_string(),
            "general:starter_claim".to_string(),
            "general:daily_bonus_claim".to_string(),
            "general:jailbreak".to_string(),
            "general:miq_refuse".to_string(),
            "general:fujo_status".to_string(),
            "general:daily_report".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_AI_CONFIRM_IDS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "vc:echo_start".to_string(),
            "vc:karaoke_start".to_string(),
            "vc:global_start".to_string(),
            "vc:match_start".to_string(),
            "vc:changer_start".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_SUPPORT_AI_EXCLUDED_VALUES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "sticky".to_string(),
            "giveaway".to_string(),
            "auth_panel".to_string(),
            "role_panel".to_string(),
            "language".to_string(),
            "auto_react".to_string(),
            "sns_notify".to_string(),
            "quest_notify".to_string(),
            "levelup_notify".to_string(),
            "voice_trigger".to_string(),
            "vc_auto_start".to_string(),
            "globalchat".to_string(),
            "bot_fixer".to_string(),
            "sokunuke_settings".to_string(),
            "person_analysis".to_string(),
            "server_analytics".to_string(),
            "bumprta_settings".to_string(),
            "sns_youtube".to_string(),
            "sns_x".to_string(),
            "sns_github".to_string(),
            "sns_rss".to_string(),
            "sns_youtube_live".to_string(),
            "earthquake".to_string(),
            "bot_fixer_bots".to_string(),
            "bot_fixer_rates".to_string(),
            "muted_settings".to_string(),
            "ticket_types".to_string(),
            "ticket_transcript".to_string(),
            "ticket_assign".to_string(),
            "auth_questions".to_string(),
            "globalchat_mod".to_string(),
            "worldbox_link".to_string(),
            "tempvoice_panel".to_string(),
            "levelup_card_theme".to_string(),
            "binjou_custom".to_string(),
            "quest_manual".to_string(),
            "commentgacha".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ParamSpec {
    pub name: String,
    pub label: String,
    pub r#type: String,
    pub required: bool,
    pub default: Value,
    pub min_value: Option<f64>,
    pub max_value: Option<f64>,
    pub help: String,
}
impl std::fmt::Display for ParamSpec {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "ParamSpec(")?;
        write!(
            __f,
            "name='{}'",
            self.name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "label='{}'",
            self.label.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "type='{}'",
            self.r#type.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "required={}",
            if self.required { "True" } else { "False" }
        )?;
        write!(__f, ", ")?;
        write!(__f, "default={:?}", self.default)?;
        write!(__f, ", ")?;
        write!(__f, "min_value={:?}", self.min_value)?;
        write!(__f, ", ")?;
        write!(__f, "max_value={:?}", self.max_value)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "help='{}'",
            self.help.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl ParamSpec {
    pub fn __xlate_placeholder() -> Self {
        Self {
            name: String::new(),
            label: String::new(),
            r#type: String::new(),
            required: false,
            default: serde_json::Value::Null,
            min_value: None,
            max_value: None,
            help: String::new(),
        }
    }
    pub fn new(
        name: String,
        label: String,
        r#type: String,
        required: bool,
        default: &Value,
        min_value: Option<f64>,
        max_value: Option<f64>,
        help: String,
    ) -> Self {
        Self {
            name,
            label,
            r#type,
            required,
            default,
            min_value,
            max_value,
            help,
        }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/general/action_registry.py:184:4)
    pub fn __post_init__(&self) {
        if !__data_PARAM_TYPES().contains(&self.r#type) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ParamSpec {}: 未知の型 {}",
                        __xlate_repr_str(&self.name),
                        __xlate_repr_str(&self.r#type)
                    )
                ),
            );
        }
        let mut values = if self.choices {
            self.choices
                .into_iter()
                .filter_map(|__comp_item| {
                    let (_label, value) = __comp_item.clone();
                    Some(value)
                })
                .collect::<Vec<_>>()
        } else {
            vec![]
        };
        if ((values).len() as i64)
            != ((values
                .into_iter()
                .copied()
                .collect::<std::collections::HashSet<_>>())
            .len() as i64)
        {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ParamSpec {}: choices の値が重複しています",
                        __xlate_repr_str(&self.name)
                    )
                ),
            );
        }
        if self.r#type.as_str() == "choice" && !(self.choices) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ParamSpec {}: choice 型には choices が必要です",
                        __xlate_repr_str(&self.name)
                    )
                ),
            );
        }
        if self.choices && self.r#type.as_str() != "choice" {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ParamSpec {}: choices は choice 型でのみ使えます",
                        __xlate_repr_str(&self.name)
                    )
                ),
            );
        }
        if self.min_value.is_some()
            && self.max_value.is_some()
            && __xlate_value_compare(
                ">",
                &serde_json::to_value(&(self.min_value)).unwrap(),
                &serde_json::to_value(&(self.max_value)).unwrap(),
            )
        {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ParamSpec {}: min_value が max_value を上回っています",
                        __xlate_repr_str(&self.name)
                    )
                ),
            );
        }
        if __xlate_value_compare("is-not", &self.default, &{
            let _ = (());
            serde_json::Value::Null
        }) {
            if self.r#type.as_str() == "choice" && !values.contains(&self.default) {
                __xlate_raise(
                    "ValueError",
                    format!(
                        "{}",
                        format!(
                            "ParamSpec {}: 既定値が choices に含まれていません",
                            __xlate_repr_str(&self.name)
                        )
                    ),
                );
            }
            if std::collections::HashSet::from([
                "int".to_string(),
                "number".to_string(),
                "duration".to_string(),
            ])
            .contains(&self.r#type)
            {
                if self.min_value.is_some()
                    && __xlate_value_compare(
                        "<",
                        &self.default,
                        &serde_json::to_value(&(self.min_value)).unwrap(),
                    )
                {
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "{}",
                            format!(
                                "ParamSpec {}: 既定値が min_value 未満です",
                                __xlate_repr_str(&self.name)
                            )
                        ),
                    );
                }
                if self.max_value.is_some()
                    && __xlate_value_compare(
                        ">",
                        &self.default,
                        &serde_json::to_value(&(self.max_value)).unwrap(),
                    )
                {
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "{}",
                            format!(
                                "ParamSpec {}: 既定値が max_value を超えています",
                                __xlate_repr_str(&self.name)
                            )
                        ),
                    );
                }
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct ActionSpec {
    pub id: String,
    pub root: String,
    pub value: String,
    pub label: String,
    pub genre: String,
    pub genre_label: String,
    pub description: String,
    pub permission: Option<String>,
    pub risk: String,
    pub executor: String,
}
impl std::fmt::Display for ActionSpec {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "ActionSpec(")?;
        write!(
            __f,
            "id='{}'",
            self.id.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "root='{}'",
            self.root.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "value='{}'",
            self.value.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "label='{}'",
            self.label.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "genre='{}'",
            self.genre.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "genre_label='{}'",
            self.genre_label.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "description='{}'",
            self.description.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "permission={:?}", self.permission)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "risk='{}'",
            self.risk.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "executor='{}'",
            self.executor.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl ActionSpec {
    pub fn __xlate_placeholder() -> Self {
        Self {
            id: String::new(),
            root: String::new(),
            value: String::new(),
            label: String::new(),
            genre: String::new(),
            genre_label: String::new(),
            description: String::new(),
            permission: None,
            risk: String::new(),
            executor: String::new(),
        }
    }
    pub fn new(
        id: String,
        root: String,
        value: String,
        label: String,
        genre: String,
        genre_label: String,
        description: String,
        permission: Option<String>,
        risk: String,
        executor: String,
    ) -> Self {
        Self {
            id,
            root,
            value,
            label,
            genre,
            genre_label,
            description,
            permission,
            risk,
            executor,
        }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/general/action_registry.py:222:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/general/action_registry.py:223:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/general/action_registry.py:226:4)
    pub fn __post_init__(&self) {
        if self.id != format!("{}:{}", self.root, self.value) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ActionSpec: id {} が root:value と一致しません",
                        __xlate_repr_str(&self.id)
                    )
                ),
            );
        }
        if !__data_RISK_LEVELS().contains(&self.risk) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ActionSpec {}: 未知の risk {}",
                        __xlate_repr_str(&self.id),
                        __xlate_repr_str(&self.risk)
                    )
                ),
            );
        }
        let mut unknown = self
            .surfaces
            .into_iter()
            .copied()
            .collect::<std::collections::HashSet<_>>()
            - __data_SURFACE_NAMES();
        if unknown {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ActionSpec {}: 未知の surfaces {}",
                        __xlate_repr_str(&self.id),
                        {
                            let mut __v = unknown.clone();
                            __v.sort();
                            if false {
                                __v.reverse();
                            }
                            __v
                        }
                    )
                ),
            );
        }
        if !(self.surfaces) {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ActionSpec {}: surfaces が空です",
                        __xlate_repr_str(&self.id)
                    )
                ),
            );
        }
        let mut names = self
            .params
            .into_iter()
            .map(|param| param.name)
            .collect::<Vec<_>>();
        if ((names).len() as i64)
            != ((names
                .into_iter()
                .copied()
                .collect::<std::collections::HashSet<_>>())
            .len() as i64)
        {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!(
                        "ActionSpec {}: params の名前が重複しています",
                        __xlate_repr_str(&self.id)
                    )
                ),
            );
        }
    }
}

pub fn convert_param_input(param: ParamSpec, mut raw: String) -> Value {
    // import re (mapped)
    if ({
        let _ = &param;
        false
    }) {
        let mut label = param.get("label") || param.get("name") || !("引数").is_empty();
        let mut ptype = param.get("type");
        let mut choices = param.get("choices") || !(vec![]).is_empty();
    } else {
        let mut label = {
            let __v = (param.label).clone();
            if !(__v).is_empty() {
                __v
            } else {
                param.name
            }
        };
        let mut ptype = param.r#type;
        let mut choices = param.choices;
    }
    raw = {
        let __v = (raw).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    }
    .trim()
    .to_string();
    if ptype == "int" {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<Value> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                    return Some(serde_json::to_value(&(__xlate_parse_int(&raw))).unwrap());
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
                        if __xlate_exc_matches(&__exc, "ValueError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Value> {
                                    let mut value: f64 = 0.0f64;
                                    {
                                        __xlate_install_exc_hook();
                                        let mut __try_ret_5: Option<Value> = None;
                                        let mut __try_pend_6: Option<
                                            Box<dyn std::any::Any + Send>,
                                        > = None;
                                        let __try_res_4 = std::panic::catch_unwind(
                                            std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                                value = __xlate_parse_float(&raw);
                                                None
                                            }),
                                        );
                                        match __try_res_4 {
                                            Ok(__r) => {
                                                if __r.is_some() {
                                                    __try_ret_5 = __r;
                                                } else {
                                                }
                                            }
                                            Err(__payload) => {
                                                if let Some(__exc) =
                                                    __payload.downcast_ref::<__XlateExc>()
                                                {
                                                    let __exc = __exc.clone();
                                                    if __xlate_exc_matches(&__exc, "ValueError") {
                                                        let __h_res_7 = std::panic::catch_unwind(
                                                            std::panic::AssertUnwindSafe(
                                                                || -> Option<Value> {
                                                                    __xlate_raise("ValueError", format!("{}", format!("{}は整数で入力してください。", label)));
                                                                    None
                                                                },
                                                            ),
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
                                            return Some(__v);
                                        }
                                    }
                                    if !(value.is_integer()) {
                                        __xlate_raise(
                                            "ValueError",
                                            format!(
                                                "{}",
                                                format!("{}は整数で入力してください。", label)
                                            ),
                                        );
                                    }
                                    return Some(serde_json::to_value(&(value as i64)).unwrap());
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
    if std::collections::HashSet::from(["number".to_string(), "duration".to_string()])
        .contains(&ptype)
    {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_9: Option<Value> = None;
            let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_8 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                    return Some(serde_json::to_value(&(__xlate_parse_float(&raw))).unwrap());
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
                        if __xlate_exc_matches(&__exc, "ValueError") {
                            let __h_res_11 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                    __xlate_raise(
                                        "ValueError",
                                        format!(
                                            "{}",
                                            format!("{}は数値で入力してください。", label)
                                        ),
                                    );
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
    if ptype == "bool" {
        let mut lowered = raw.to_lowercase();
        if std::collections::HashSet::from([
            "true".to_string(),
            "on".to_string(),
            "オン".to_string(),
            "有効".to_string(),
            "yes".to_string(),
            "1".to_string(),
        ])
        .contains(&lowered)
        {
            return serde_json::to_value(&(true)).unwrap();
        }
        if std::collections::HashSet::from([
            "false".to_string(),
            "off".to_string(),
            "オフ".to_string(),
            "無効".to_string(),
            "no".to_string(),
            "0".to_string(),
        ])
        .contains(&lowered)
        {
            return serde_json::to_value(&(false)).unwrap();
        }
        __xlate_raise(
            "ValueError",
            format!("{}", format!("{}はオン/オフで入力してください。", label)),
        );
    }
    if ptype == "choice" {
        for (choice_label, choice_value) in choices {
            if raw == format!("{}", choice_value) || raw == format!("{}", choice_label) {
                return choice_value;
            }
        }
        __xlate_raise(
            "ValueError",
            format!("{}", format!("{}は選択肢の中から入力してください。", label)),
        );
    }
    if std::collections::HashSet::from([
        "member".to_string(),
        "user".to_string(),
        "channel".to_string(),
        "role".to_string(),
    ])
    .contains(&ptype)
    {
        let mut digits = __XlatePattern::new(&"\\D").sub(&"", &raw);
        if !(!(digits).is_empty()) {
            __xlate_raise(
                "ValueError",
                format!("{}", format!("{}は対象を指定してください。", label)),
            );
        }
        return serde_json::to_value(&(__xlate_parse_int(&digits))).unwrap();
    }
    serde_json::to_value(&(raw)).unwrap()
}

pub fn validate_params(spec: ActionSpec, params: Option<Value>) -> Value {
    if !((params).as_ref().is_some_and(|__x| __truthy(__x))) {
        return serde_json::Value::Object(vec![].into_iter().collect());
    }
    if !({
        let __v = &(params.clone().unwrap());
        (__v.is_object())
    }) {
        __xlate_raise(
            "ValueError",
            format!("{}", "params は辞書で指定してください。"),
        );
    }
    let mut by_name = spec
        .params
        .into_iter()
        .map(|param| (param.name, param))
        .collect::<std::collections::HashMap<_, _>>();
    let mut cleaned: Value = serde_json::Value::Object(vec![].into_iter().collect());
    for (name, value) in params.clone().unwrap().as_object().unwrap().iter() {
        let mut param = by_name.get(name);
        if param.is_none() {
            __xlate_raise(
                "ValueError",
                format!(
                    "{}",
                    format!("{}: 未知のパラメータです: {}", spec.label, name)
                ),
            );
        }
        cleaned[name] = serde_json::to_value(&(_validate_param_value(param, value))).unwrap();
    }
    cleaned
}

// UNIMPLEMENTED: function `_validate_param_value` has unannotated parameter(s): param (core/general/action_registry.py:318:0)

// UNIMPLEMENTED: function `_check_param_range` has unannotated parameter(s): param (core/general/action_registry.py:349:0)

pub fn make_action(
    root: String,
    value: String,
    label: String,
    genre: String,
    genre_label: String,
    mut kwargs: HashMap<String, Value>,
) -> ActionSpec {
    let mut action_id = format!("{}:{}", root, value);
    if __data_AI_BLOCKED_IDS().contains(&action_id) {
        kwargs
            .entry("risk".to_string())
            .or_insert(serde_json::Value::String(("blocked").to_string()))
            .clone();
        let mut surfaces = {
            let __v = (kwargs
                .get("surfaces")
                .cloned()
                .unwrap_or(serde_json::to_value(&(__data_ALL_SURFACES())).unwrap()));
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
        .cloned()
        .collect::<std::collections::HashSet<_>>();
        {
            surfaces.remove("aitools");
        };
        kwargs.insert(
            "surfaces".to_string(),
            serde_json::to_value(
                &(surfaces
                    .iter()
                    .cloned()
                    .collect::<std::collections::HashSet<_>>()),
            )
            .unwrap(),
        );
    } else if __data_AI_CONFIRM_IDS().contains(&action_id) {
        kwargs
            .entry("risk".to_string())
            .or_insert(serde_json::Value::String(("confirm").to_string()))
            .clone();
    }
    todo!("UNIMPLEMENTED: keyword arguments are not supported")
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ActionRegistry {
    pub _by_id: HashMap<String, ActionSpec>,
}
impl ActionRegistry {
    pub fn __xlate_placeholder() -> Self {
        Self {
            _by_id: std::collections::HashMap::new(),
        }
    }
    pub fn new(specs: Vec<ActionSpec>) -> Self {
        self.register_many(specs);
        Self {
            _by_id: HashMap::new(),
        }
    }
    pub fn register(&self, spec: ActionSpec) -> ActionSpec {
        if self._by_id.contains_key(&spec.id) {
            __xlate_raise(
                "ValueError",
                format!("{}", format!("アクション id が重複しています: {}", spec.id)),
            );
        }
        self._by_id.insert(spec.id, spec);
        spec
    }
    pub fn register_many(&self, specs: Vec<ActionSpec>) {
        for spec in specs {
            self.register(spec);
        }
    }
    pub fn all(&self) -> Vec<ActionSpec> {
        self._by_id
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    }
    pub fn __len__(&self) -> i64 {
        ((self._by_id).len() as i64)
    }
    pub fn __contains__(&self, action_id: String) -> bool {
        self._by_id.contains_key(&action_id)
    }
    pub fn by_id(&self, action_id: String) -> ActionSpec {
        self._by_id
            .get(&action_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", action_id)))
            .clone()
    }
    pub fn get(&self, action_id: String, default: Option<ActionSpec>) -> Option<ActionSpec> {
        self._by_id
            .get(&action_id)
            .cloned()
            .map(|__v| Some(__v))
            .unwrap_or(default)
    }
    pub fn by_root(&self, root: String) -> Vec<ActionSpec> {
        self._by_id
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .filter(|spec| spec.root == root)
            .map(|spec| spec)
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    }
    pub fn for_surface(&self, surface: String) -> Vec<ActionSpec> {
        self._by_id
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .filter(|spec| spec.surfaces.contains(&surface))
            .map(|spec| spec)
            .iter()
            .cloned()
            .collect::<Vec<_>>()
    }
}

pub fn build_general_actions(general_actions: &Value, general_genres: &Value) -> Vec<ActionSpec> {
    let mut specs: Vec<ActionSpec> = Vec::<ActionSpec>::new();
    for (genre, items) in general_actions.as_object().unwrap().iter() {
        let (mut genre_label, mut genre_desc) = (general_genres)
            .get(genre)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", genre)))
            .clone();
        for (label, value) in {
            let __v = (items);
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
            let mut kwargs: Value = serde_json::Value::Object(
                vec![(("description").to_string(), (genre_desc).clone())]
                    .into_iter()
                    .collect(),
            );
            if value == "shortcut_manage" {
                kwargs["surfaces"] = serde_json::to_value(
                    &(std::collections::HashSet::from(["panel".to_string()])
                        .iter()
                        .cloned()
                        .collect::<std::collections::HashSet<_>>()),
                )
                .unwrap();
            }
            if __data_MESSAGE_SHORTCUT_BLOCKED_IDS().contains(&format!("general:{}", value)) {
                kwargs["surfaces"] = serde_json::to_value(
                    &(std::collections::HashSet::from([
                        "panel".to_string(),
                        "palette".to_string(),
                        "aitools".to_string(),
                    ])
                    .iter()
                    .cloned()
                    .collect::<std::collections::HashSet<_>>()),
                )
                .unwrap();
            }
            specs.push(todo!("UNIMPLEMENTED: keyword arguments are not supported"));
        }
    }
    specs
}

pub fn __data_VC_SHORTCUT_ACTIONS() -> &'static Vec<(String, String)> {
    static DATA: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            ("VC参加".to_string(), "join".to_string()),
            ("VC退出".to_string(), "leave".to_string()),
            ("VC状態".to_string(), "status".to_string()),
            ("音楽操作パネル".to_string(), "music_panel".to_string()),
            ("ラジオ".to_string(), "radio_panel".to_string()),
            ("プレイリスト管理".to_string(), "music_playlist".to_string()),
            ("立体音響設定".to_string(), "music_spatial".to_string()),
            (
                "自動再生・再生履歴管理".to_string(),
                "music_autoplay".to_string(),
            ),
            ("キュー表示".to_string(), "music_queue".to_string()),
            ("楽曲検索・追加".to_string(), "music_search".to_string()),
            ("音声ファイルID一覧".to_string(), "music_files".to_string()),
            (
                "グロチャ自動接続設定".to_string(),
                "gvc_auto_connect".to_string(),
            ),
            ("録音開始".to_string(), "record_start".to_string()),
            ("録音停止".to_string(), "record_stop".to_string()),
            ("やまびこ開始".to_string(), "echo_start".to_string()),
            ("やまびこ停止".to_string(), "echo_stop".to_string()),
            ("文字起こし開始".to_string(), "transcribe_start".to_string()),
            ("文字起こし停止".to_string(), "transcribe_stop".to_string()),
            ("カラオケ開始".to_string(), "karaoke_start".to_string()),
            ("カラオケ停止".to_string(), "karaoke_stop".to_string()),
            ("ランダム通話開始".to_string(), "match_start".to_string()),
            ("ランダム通話終了".to_string(), "match_stop".to_string()),
            ("グローバルVC開始".to_string(), "global_start".to_string()),
            ("グローバルVC終了".to_string(), "global_stop".to_string()),
            ("録音状態".to_string(), "record_status".to_string()),
            ("録音音程解析".to_string(), "record_pitch".to_string()),
            ("やまびこ状態".to_string(), "echo_status".to_string()),
            ("カラオケ採点".to_string(), "karaoke_score".to_string()),
            (
                "ボイスチェンジャー開始".to_string(),
                "changer_start".to_string(),
            ),
            (
                "ボイスチェンジャー停止".to_string(),
                "changer_stop".to_string(),
            ),
            (
                "ボイスチェンジャー状態".to_string(),
                "changer_status".to_string(),
            ),
            (
                "グローバルVCルーム一覧".to_string(),
                "gvc_room_list".to_string(),
            ),
            ("メンバー確認".to_string(), "gvc_members".to_string()),
            (
                "グロチャ接続解除".to_string(),
                "gvc_chat_disconnect".to_string(),
            ),
            (
                "グローバルVC言語設定".to_string(),
                "gvc_lang_setting".to_string(),
            ),
            ("読み上げ停止".to_string(), "tts_stop".to_string()),
            (
                "音声トリガー一覧・削除".to_string(),
                "trigger_panel".to_string(),
            ),
            (
                "グローバルVCルーム作成".to_string(),
                "gvc_room_create".to_string(),
            ),
            (
                "グローバルVC常設ルームテーマ変更".to_string(),
                "gvc_room_theme".to_string(),
            ),
            (
                "グローバルVCルーム情報".to_string(),
                "gvc_room_info".to_string(),
            ),
            (
                "グローバルVCルーム削除".to_string(),
                "gvc_room_delete".to_string(),
            ),
            ("グロチャ接続".to_string(), "gvc_chat_connect".to_string()),
            ("読み上げ開始".to_string(), "tts_start".to_string()),
            (("読み上げ: 1回だけ読む").to_string(), "tts_say".to_string()),
            ("読み上げ設定".to_string(), "tts_config".to_string()),
            (
                "音声トリガー登録".to_string(),
                "trigger_register".to_string(),
            ),
            ("やまびこ遅延変更".to_string(), "echo_delay".to_string()),
        )
    })
}

pub fn __data_VC_FORM_ACTION_VALUES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "gvc_room_create".to_string(),
            "gvc_room_theme".to_string(),
            "gvc_room_info".to_string(),
            "gvc_room_delete".to_string(),
            "gvc_lang_setting".to_string(),
            "gvc_chat_connect".to_string(),
            "tts_start".to_string(),
            "tts_say".to_string(),
            "tts_config".to_string(),
            "trigger_register".to_string(),
            "echo_delay".to_string(),
            "music_search".to_string(),
            "gvc_auto_connect".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data__CHANGER_PARAMS() -> &'static (ParamSpec, ParamSpec, ParamSpec) {
    static DATA: std::sync::OnceLock<(ParamSpec, ParamSpec, ParamSpec)> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            ParamSpec::new(
                "pitch".to_string(),
                "ピッチ（半音）".to_string(),
                "number".to_string(),
                false,
                {
                    let _ = (());
                    &serde_json::Value::Null
                },
                Some(-24.0),
                Some(24.0),
                "声の高さのずらし幅".to_string(),
            ),
            ParamSpec::new(
                "buffer_ms".to_string(),
                "目標バッファ（ms）".to_string(),
                "number".to_string(),
                false,
                {
                    let _ = (());
                    &serde_json::Value::Null
                },
                Some(20.0),
                Some(2000.0),
                "".to_string(),
            ),
            ParamSpec::new(
                "max_ms".to_string(),
                "上限バッファ（ms）".to_string(),
                "number".to_string(),
                false,
                {
                    let _ = (());
                    &serde_json::Value::Null
                },
                Some(20.0),
                Some(4000.0),
                "".to_string(),
            ),
        )
    })
}

pub fn __data_VC_ACTION_PARAMS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::Value::Object(vec![(("echo_start").to_string(), serde_json::to_value(&((ParamSpec::new("delay".to_string(), "遅延（秒）".to_string(), "number".to_string(), false, { let _ = (()); &serde_json::Value::Null }, Some(0.1), Some(30.0), "やまびこの遅延時間".to_string()),))).unwrap()), (("karaoke_start").to_string(), serde_json::to_value(&((ParamSpec::new("lyrics".to_string(), "お題の歌詞".to_string(), "text".to_string(), true, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "カラオケのお題にする歌詞".to_string()),))).unwrap()), (("changer_start").to_string(), serde_json::to_value(&(__data__CHANGER_PARAMS())).unwrap()), (("changer_status").to_string(), serde_json::to_value(&(__data__CHANGER_PARAMS())).unwrap()), (("echo_delay").to_string(), serde_json::to_value(&((ParamSpec::new("delay".to_string(), "遅延（秒）".to_string(), "number".to_string(), true, { let _ = (()); &serde_json::Value::Null }, Some(0.1), Some(30.0), "やまびこの遅延時間".to_string()),))).unwrap()), (("gvc_room_create").to_string(), serde_json::to_value(&((ParamSpec::new("name".to_string(), "ルーム名".to_string(), "text".to_string(), true, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "".to_string()), ParamSpec::new("max_servers".to_string(), "最大参加サーバー数（0=無制限）".to_string(), "int".to_string(), false, { let _ = (()); &serde_json::Value::Null }, Some(((0) as f64)), Some(((9999) as f64)), "".to_string()), ParamSpec::new("password".to_string(), "パスワード".to_string(), "text".to_string(), false, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "入力すると非公開ルーム".to_string()), ParamSpec::new("desc".to_string(), "説明".to_string(), "text".to_string(), false, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "".to_string()), ParamSpec::new("theme".to_string(), "テーマ".to_string(), "text".to_string(), false, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "話の話題（空欄でテーマなし）".to_string())))).unwrap()), (("gvc_lang_setting").to_string(), serde_json::to_value(&((ParamSpec::new("lang".to_string(), "表示言語".to_string(), "text".to_string(), false, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, ("空欄=サーバーの言語設定と同じ / all=すべて表示 / ja・en・zh・ko・id・th・ar・hi").to_string()),))).unwrap()), (("gvc_room_theme").to_string(), serde_json::to_value(&((ParamSpec::new("name".to_string(), "ルーム名".to_string(), "text".to_string(), true, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "".to_string()), ParamSpec::new("theme".to_string(), "テーマ".to_string(), "text".to_string(), true, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "「自動」で日替わり、「なし」でテーマなし、それ以外はそのテーマで固定".to_string())))).unwrap()), (("gvc_room_info").to_string(), serde_json::to_value(&((ParamSpec::new("name".to_string(), "ルーム名".to_string(), "text".to_string(), true, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "".to_string()),))).unwrap()), (("gvc_room_delete").to_string(), serde_json::to_value(&((ParamSpec::new("name".to_string(), "ルーム名".to_string(), "text".to_string(), true, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "".to_string()),))).unwrap()), (("gvc_chat_connect").to_string(), serde_json::to_value(&((ParamSpec::new("name".to_string(), "ルーム名".to_string(), "text".to_string(), true, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "".to_string()), ParamSpec::new("password".to_string(), "パスワード".to_string(), "text".to_string(), false, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "非公開ルームのみ".to_string())))).unwrap()), (("gvc_auto_connect").to_string(), serde_json::to_value(&((ParamSpec::new("name".to_string(), "ルーム名".to_string(), "text".to_string(), true, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "".to_string()),))).unwrap()), (("global_start").to_string(), serde_json::to_value(&((ParamSpec::new("room".to_string(), "ルーム名".to_string(), "text".to_string(), true, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "参加するグローバルVCルーム名".to_string()), ParamSpec::new("password".to_string(), "パスワード".to_string(), "text".to_string(), false, { let _ = (()); &serde_json::Value::Null }, { None }, { None }, "非公開ルームのパスワード".to_string())))).unwrap())].into_iter().collect()))
}

pub fn build_vc_actions() -> Vec<ActionSpec> {
    let mut specs: Vec<ActionSpec> = Vec::<ActionSpec>::new();
    for (label, value) in __data_VC_SHORTCUT_ACTIONS() {
        let mut kwargs: Value = serde_json::Value::Object(
            vec![(
                ("params").to_string(),
                (__get_or(
                    &__data_VC_ACTION_PARAMS(),
                    &value,
                    serde_json::to_value(&(())).unwrap(),
                ))
                .clone(),
            )]
            .into_iter()
            .collect(),
        );
        if __data_VC_FORM_ACTION_VALUES().contains(&value) {
            kwargs["surfaces"] = serde_json::to_value(
                &(std::collections::HashSet::from([
                    "panel".to_string(),
                    "shortcut".to_string(),
                    "palette".to_string(),
                ])
                .iter()
                .cloned()
                .collect::<std::collections::HashSet<_>>()),
            )
            .unwrap();
        }
        specs.push(todo!("UNIMPLEMENTED: keyword arguments are not supported"));
    }
    specs
}

pub fn build_game_actions(game_order: Vec<Value>, game_guides: &Value) -> Vec<ActionSpec> {
    let mut specs = game_order
        .iter()
        .map(|game| {
            make_action(
                "game".to_string(),
                format!("game:{}", __str_of(&(*game))),
                __str_of(&__xlate_value_binop(
                    "+",
                    &serde_json::to_value(&("ゲーム開始: ")).unwrap(),
                    &((game_guides)
                        .get((*game).as_str().unwrap_or(""))
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", (*game))))
                        .clone())
                    .get("name")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                    .clone(),
                )),
                "game".to_string(),
                ROOT_LABELS
                    .iter()
                    .find(|(__k, _)| *__k == "game")
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "game")))
                    .to_string(),
                HashMap::new(),
            )
        })
        .collect::<Vec<_>>();
    specs.push(make_action(
        "game".to_string(),
        "game:monthly_king".to_string(),
        "今月のゲーム王".to_string(),
        "game".to_string(),
        ROOT_LABELS
            .iter()
            .find(|(__k, _)| *__k == "game")
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "game")))
            .to_string(),
        HashMap::from([(
            "description".to_string(),
            serde_json::Value::String(("月間のゲーム勝利数ランキング").to_string()),
        )]),
    ));
    specs
}

pub fn build_support_actions(
    support_actions: Vec<Value>,
    actions_by_genre: &Value,
    support_genres: &Value,
) -> Vec<ActionSpec> {
    let mut genre_by_value = {
        let mut __out: std::collections::HashMap<_, _> = std::collections::HashMap::new();
        for __comp_item in actions_by_genre
            .as_object()
            .unwrap()
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<(String, serde_json::Value)>>()
            .iter()
        {
            let (genre, items) = __comp_item.clone();
            for __comp_item in {
                let __v = (items);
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
                let (_label, value) = __comp_item.clone();
                __out.insert(value, genre);
            }
        }
        __out
    };
    let mut assist_descriptions: Option<HashMap<String, String>> = { None };
    let mut specs: Vec<ActionSpec> = Vec::<ActionSpec>::new();
    for choice in support_actions {
        let mut value = choice.value;
        let mut genre = genre_by_value.get(value, "");
        let (mut genre_label, mut genre_desc) = __get_or(
            &support_genres,
            genre,
            serde_json::to_value(&(("".to_string(), "".to_string()))).unwrap(),
        );
        let mut kwargs: Value = serde_json::Value::Object(
            vec![(("description").to_string(), (genre_desc).clone())]
                .into_iter()
                .collect(),
        );
        if __data_SUPPORT_AI_EXCLUDED_VALUES().contains(&value) {
            kwargs["surfaces"] = serde_json::to_value(
                &(std::collections::HashSet::from([
                    "panel".to_string(),
                    "shortcut".to_string(),
                    "palette".to_string(),
                ])
                .iter()
                .cloned()
                .collect::<std::collections::HashSet<_>>()),
            )
            .unwrap();
        }
        if value.startswith("assist_") {
            kwargs["surfaces"] = serde_json::to_value(
                &(std::collections::HashSet::from([
                    "panel".to_string(),
                    "shortcut".to_string(),
                    "palette".to_string(),
                ])
                .iter()
                .cloned()
                .collect::<std::collections::HashSet<_>>()),
            )
            .unwrap();
            if assist_descriptions.is_none() {
                use crate::core::support::server_assist::discover_features;
                assist_descriptions = Some(
                    discover_features(false)
                        .iter()
                        .map(|feature| {
                            (
                                format!("assist_{}", (*feature).key),
                                ((*feature).description).clone(),
                            )
                        })
                        .collect::<std::collections::HashMap<_, _>>(),
                );
            }
            kwargs["description"] = serde_json::to_value(
                &(assist_descriptions
                    .clone()
                    .unwrap()
                    .get(&value)
                    .cloned()
                    .map(|__v| serde_json::to_value(&(__v)).unwrap())
                    .unwrap_or(genre_desc)),
            )
            .unwrap();
        }
        specs.push(todo!("UNIMPLEMENTED: keyword arguments are not supported"));
    }
    specs
}

pub fn build_help_actions() -> Vec<ActionSpec> {
    vec![make_action(
        "help".to_string(),
        "overview".to_string(),
        "ヘルプを表示".to_string(),
        "help".to_string(),
        ROOT_LABELS
            .iter()
            .find(|(__k, _)| *__k == "help")
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "help")))
            .to_string(),
        HashMap::from([(
            "surfaces".to_string(),
            serde_json::to_value(
                &(std::collections::HashSet::from([
                    "panel".to_string(),
                    "shortcut".to_string(),
                    "aitools".to_string(),
                ])
                .iter()
                .cloned()
                .collect::<std::collections::HashSet<_>>()),
            )
            .unwrap(),
        )]),
    )]
}

pub fn default_action_specs() -> Vec<ActionSpec> {
    use crate::core::general::common::GENERAL_ACTIONS;
    use crate::core::general::common::GENERAL_GENRES;
    use crate::core::support::common::SUPPORT_GENRES;
    // UNIMPLEMENTED: project import `cogs.support` has unresolved symbol(s): SUPPORT_ACTIONS_BY_GENRE (core/general/action_registry.py:653:4)
    use crate::core::game::hub::game_guides::GAME_ORDER;
    let mut specs: Vec<ActionSpec> = Vec::<ActionSpec>::new();
    specs.extend(build_general_actions(
        &(serde_json::to_value(&(GENERAL_ACTIONS)).unwrap()),
        &(serde_json::to_value(&(GENERAL_GENRES)).unwrap()),
    ));
    specs.extend(build_vc_actions());
    specs.extend(build_game_actions(
        (GAME_ORDER)
            .iter()
            .map(|__x| serde_json::Value::String((*__x).to_string()))
            .collect::<Vec<_>>(),
        &(crate::core::game::hub::game_guides::__global_GAME_GUIDES()
            .lock()
            .unwrap()
            .clone()),
    ));
    specs.extend(build_support_actions(
        crate::core::support::common::__data_SUPPORT_ACTIONS(),
        SUPPORT_ACTIONS_BY_GENRE,
        &(serde_json::to_value(&(SUPPORT_GENRES)).unwrap()),
    ));
    specs.extend(build_help_actions());
    specs
}

pub fn __global__default_registry() -> &'static std::sync::Mutex<Option<ActionRegistry>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Option<ActionRegistry>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn default_registry() -> ActionRegistry {
    if __global__default_registry()
        .lock()
        .unwrap()
        .clone()
        .is_none()
    {
        *__global__default_registry().lock().unwrap() =
            Some(ActionRegistry::new(default_action_specs()));
    }
    (__global__default_registry().lock().unwrap().clone()).unwrap()
}

pub fn build_shortcut_roots(
    mut specs: Option<Vec<ActionSpec>>,
) -> HashMap<String, (String, Vec<Value>)> {
    if specs.is_none() {
        specs = Some(default_registry().all());
    }
    let mut by_root: HashMap<String, Vec<Value>> = {
        let __t = (ROOT_ORDER);
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
        ]
        .into_iter()
    }
    .map(|root| (root.to_string(), vec![]))
    .collect::<std::collections::HashMap<_, _>>();
    for spec in specs.clone().unwrap() {
        if spec.surfaces.contains(&"shortcut") && by_root.contains_key(&spec.root) {
            by_root
                .get(&spec.root)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", spec.root)))
                .clone()
                .push(serde_json::to_value(&((spec.label, spec.value))).unwrap());
        }
    }
    {
        let __t = (ROOT_ORDER);
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
        ]
        .into_iter()
    }
    .map(|root| {
        (
            root.to_string(),
            (
                ROOT_LABELS
                    .iter()
                    .find(|(__k, _)| *__k == root)
                    .map(|(_, __v)| *__v)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", root)))
                    .to_string(),
                by_root
                    .get(root)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", root)))
                    .clone(),
            ),
        )
    })
    .collect::<std::collections::HashMap<_, _>>()
}

fn main() {}
