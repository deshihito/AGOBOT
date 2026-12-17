//! タイル盤面の PIL 画像描画（ラウンド4の画像盤面経路）。
//!
//! 方針（ユーザー指示 2026-11-06）: 格子/タイル状の盤面をテキストで再現すると
//! 安っぽくなるため、bot 既存の PIL 描画（将棋/チェスと同じ font.ttf 基盤）で
//! 画像化し、Components V2 では ui.File + MediaGallery で送る。
//!
//! - ``render_tiles``: (ラベル, 背景色) のタイルを行列で描く汎用描画。
//! - ``render_gauge``: 価値観ゲージの目盛り帯（中心帯・予想マーカー付き）。
//! - ``render_card`` / ``render_card_hand`` / ``render_card_rows`` /
//!   ``render_card_pile``: 共通トランプ描画（標準52枚＋ジョーカー、裏面）。
//!   スートは同梱フォントに ♠♦♣ のグリフが無いためベクタ描画する。
//! - ``render_hanafuda`` / ``render_hanafuda_hand`` / ``render_hanafuda_rows``:
//!   花札描画（48枚＋裏面）。月モチーフを幾何図形で手続き描画する。
//! - ``render_codenames_board`` / ``render_bingo_board`` / ``render_bars`` /
//!   ``render_mendou_rows`` / ``render_loveletter_cards`` / ``render_hoshi_board``:
//!   残存ギャップ対応（2026-11-08）で追加した盤面・集計・専用カード描画。
//! どちらも PNG の bytes を返す純関数で、単体テストで検証できる。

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

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k).and_then(|x| x.as_str()).map(|s| s.to_string()).unwrap_or_else(|| default.to_string())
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
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
}
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer division or modulo by zero".to_string());
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) { q - 1 } else { q }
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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
}
fn __xlate_slice_indices(__len: i64, __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 { __xlate_raise("ValueError", "slice step cannot be zero".to_string()); }
    let (__lower, __upper) = if __step > 0 { (0i64, __len) } else { (-1i64, __len - 1) };
    let mut __start = match __lo { None => if __step > 0 { __lower } else { __upper }, Some(mut __v) => { if __v < 0 { __v += __len; if __v < __lower { __v = __lower; } } else if __v > __upper { __v = __upper; } __v } };
    let __stop = match __hi { None => if __step > 0 { __upper } else { __lower }, Some(mut __v) => { if __v < 0 { __v += __len; if __v < __lower { __v = __lower; } } else if __v > __upper { __v = __upper; } __v } };
    let mut __out = Vec::new();
    if __step > 0 { while __start < __stop { __out.push(__start as usize); __start += __step; } } else { while __start > __stop { __out.push(__start as usize); __start += __step; } }
    __out
}
fn __xlate_slice_vec<T: Clone>(__xs: &[T], __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step).into_iter().map(|__i| __xs[__i].clone()).collect()
}
fn __xlate_slice_str(__s: impl AsRef<str>, __lo: Option<i64>, __hi: Option<i64>, __step: Option<i64>) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step).into_iter().map(|__i| __chars[__i]).collect()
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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
    }
}
fn __xlate_parse_float(s: &str) -> f64 {
    match s.trim().parse::<f64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("could not convert string to float: '{}'", s)),
    }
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


macro_rules! __xlate_flag_type {
    ($name:ident, $kind:literal, $(($flag:literal, $bit:expr)),+ $(,)?) => {
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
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
__xlate_flag_type!(__XlatePermissions, "permission",
    ("create_instant_invite", 1), ("kick_members", 2), ("ban_members", 4),
    ("administrator", 8), ("manage_channels", 16), ("manage_guild", 32),
    ("add_reactions", 64), ("view_audit_log", 128), ("priority_speaker", 256),
    ("stream", 512), ("read_messages", 1024), ("view_channel", 1024),
    ("send_messages", 2048), ("send_tts_messages", 4096), ("manage_messages", 8192),
    ("embed_links", 16384), ("attach_files", 32768), ("read_message_history", 65536),
    ("mention_everyone", 131072), ("external_emojis", 262144),
    ("use_external_emojis", 262144), ("view_guild_insights", 524288),
    ("connect", 1048576), ("speak", 2097152), ("mute_members", 4194304),
    ("deafen_members", 8388608), ("move_members", 16777216),
    ("use_voice_activation", 33554432), ("change_nickname", 67108864),
    ("manage_nicknames", 134217728), ("manage_roles", 268435456),
    ("manage_permissions", 268435456), ("manage_webhooks", 536870912),
    ("manage_expressions", 1073741824), ("manage_emojis", 1073741824),
    ("manage_emojis_and_stickers", 1073741824), ("use_application_commands", 2147483648),
    ("request_to_speak", 4294967296), ("manage_events", 8589934592),
    ("manage_threads", 17179869184), ("create_public_threads", 34359738368),
    ("create_private_threads", 68719476736), ("external_stickers", 137438953472),
    ("use_external_stickers", 137438953472), ("send_messages_in_threads", 274877906944),
    ("use_embedded_activities", 549755813888), ("moderate_members", 1099511627776),
    ("view_creator_monetization_analytics", 2199023255552),
    ("use_soundboard", 4398046511104), ("create_expressions", 8796093022208),
    ("create_events", 17592186044416), ("use_external_sounds", 35184372088832),
    ("send_voice_messages", 70368744177664), ("set_voice_channel_status", 281474976710656),
    ("send_polls", 562949953421312), ("create_polls", 562949953421312),
    ("use_external_apps", 1125899906842624), ("pin_messages", 2251799813685248),
    ("bypass_slowmode", 4503599627370496));
impl __XlatePermissions {
    fn all() -> Self { Self::new(8866461766385663) }
    fn none() -> Self { Self::new(0) }
    fn general() -> Self { Self::new(10996995851440) }
    fn membership() -> Self { Self::new(1099712954375) }
    fn text() -> Self { Self::new(8515152769448000) }
    fn voice() -> Self { Self::new(321607217185536) }
    fn stage() -> Self { Self::new(4294967296) }
    fn stage_moderator() -> Self { Self::new(20971536) }
    fn elevated() -> Self { Self::new(1118570553406) }
    fn apps() -> Self { Self::new(1126451810140160) }
    fn events() -> Self { Self::new(17600775979008) }
    fn advanced() -> Self { Self::new(8) }
    fn all_channel() -> Self { Self::new(8555290110197585) }
    fn is_subset(&self, __o: Self) -> bool { self.value & __o.value == self.value }
    fn is_superset(&self, __o: Self) -> bool { self.value & __o.value == __o.value }
    fn is_strict_subset(&self, __o: Self) -> bool { self.is_subset(__o) && self.value != __o.value }
    fn is_strict_superset(&self, __o: Self) -> bool { self.is_superset(__o) && self.value != __o.value }
    fn update(&mut self, __flags: Vec<(&str, bool)>) { *self = self.with_flags(__flags); }
    fn handle_overwrite(&mut self, __allow: i64, __deny: i64) {
        self.value = (self.value & !__deny) | __allow;
    }
}
__xlate_flag_type!(__XlateIntents, "flag",
    ("guilds", 1), ("members", 2), ("moderation", 4), ("bans", 4),
    ("emojis", 8), ("emojis_and_stickers", 8), ("expressions", 8),
    ("integrations", 16), ("webhooks", 32), ("invites", 64),
    ("voice_states", 128), ("presences", 256), ("messages", 4608),
    ("guild_messages", 512), ("dm_messages", 4096), ("reactions", 9216),
    ("guild_reactions", 1024), ("dm_reactions", 8192), ("typing", 18432),
    ("guild_typing", 2048), ("dm_typing", 16384), ("message_content", 32768),
    ("guild_scheduled_events", 65536), ("auto_moderation", 3145728),
    ("auto_moderation_configuration", 1048576), ("auto_moderation_execution", 2097152),
    ("polls", 50331648), ("guild_polls", 16777216), ("dm_polls", 33554432));
impl __XlateIntents {
    fn all() -> Self { Self::new(53608447) }
    fn default_intents() -> Self { Self::new(53575421) }
    fn none() -> Self { Self::new(0) }
}
__xlate_flag_type!(__XlateMessageFlags, "flag",
    ("crossposted", 1), ("is_crossposted", 2), ("suppress_embeds", 4),
    ("source_message_deleted", 8), ("urgent", 16), ("has_thread", 32),
    ("ephemeral", 64), ("loading", 128), ("failed_to_mention_some_roles_in_thread", 256),
    ("suppress_notifications", 4096), ("silent", 4096), ("voice", 8192),
    ("forwarded", 16384), ("components_v2", 32768));
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, serde::Serialize)]
struct __XlatePermissionOverwrite { allow: i64, deny: i64 }
impl __XlatePermissionOverwrite {
    fn new() -> Self { Self { allow: 0, deny: 0 } }
    fn from_flags(__flags: Vec<(&str, Option<bool>)>) -> Self {
        let mut __s = Self::new();
        __s.update(__flags);
        __s
    }
    fn from_pair(__allow: __XlatePermissions, __deny: __XlatePermissions) -> Self {
        Self { allow: __allow.value, deny: __deny.value }
    }
    fn pair(&self) -> (__XlatePermissions, __XlatePermissions) {
        (__XlatePermissions::new(self.allow), __XlatePermissions::new(self.deny))
    }
    fn is_empty(&self) -> bool { self.allow == 0 && self.deny == 0 }
    fn get_flag(&self, __n: &str) -> Option<bool> {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        if self.allow & __bit != 0 { Some(true) }
        else if self.deny & __bit != 0 { Some(false) }
        else { None }
    }
    fn set_flag(&mut self, __n: &str, __v: Option<bool>) {
        let __bit = __XlatePermissions::from_flags(vec![(__n, true)]).value;
        match __v {
            Some(true) => { self.allow |= __bit; self.deny &= !__bit; }
            Some(false) => { self.deny |= __bit; self.allow &= !__bit; }
            None => { self.allow &= !__bit; self.deny &= !__bit; }
        }
    }
    fn update(&mut self, __flags: Vec<(&str, Option<bool>)>) {
        for (__n, __v) in __flags {
            // PermissionOverwrite raises ValueError for unknown names.
            if __XlatePermissions::new(0).flag_items().iter().all(|(__f, _)| __f != __n) {
                __xlate_raise("ValueError", format!("no permission called {}.", __n));
            }
            self.set_flag(__n, __v);
        }
    }
}
impl std::fmt::Display for __XlatePermissionOverwrite {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<PermissionOverwrite allow={} deny={}>", self.allow, self.deny)
    }
}
#[derive(Clone, Debug, PartialEq, Eq, Hash, serde::Serialize)]
struct __XlateDiscordObject { id: i64 }
impl __XlateDiscordObject {
    fn new(id: i64) -> Self { Self { id } }
    fn get_id(&self) -> i64 { self.id }
}
impl std::fmt::Display for __XlateDiscordObject {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Object id={} type=<class 'discord.object.Object'>>", self.id)
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
enum __XlateMentionSet { Default, All, None_, Ids(Vec<i64>) }
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
struct __XlateAllowedMentions {
    everyone: Option<bool>,
    users: __XlateMentionSet,
    roles: __XlateMentionSet,
    replied_user: Option<bool>,
}
impl __XlateAllowedMentions {
    fn new(everyone: Option<bool>, users: __XlateMentionSet, roles: __XlateMentionSet, replied_user: Option<bool>) -> Self {
        Self { everyone, users, roles, replied_user }
    }
    fn all() -> Self {
        Self::new(Some(true), __XlateMentionSet::All, __XlateMentionSet::All, Some(true))
    }
    fn none() -> Self {
        Self::new(Some(false), __XlateMentionSet::None_, __XlateMentionSet::None_, Some(false))
    }
    fn get_everyone(&self) -> bool { self.everyone.unwrap_or(true) }
    fn get_replied_user(&self) -> bool { self.replied_user.unwrap_or(true) }
    fn merge(&self, __o: Self) -> Self {
        Self {
            everyone: if __o.everyone.is_none() { self.everyone } else { __o.everyone },
            users: if __o.users == __XlateMentionSet::Default { self.users.clone() } else { __o.users },
            roles: if __o.roles == __XlateMentionSet::Default { self.roles.clone() } else { __o.roles },
            replied_user: if __o.replied_user.is_none() { self.replied_user } else { __o.replied_user },
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __parse: Vec<serde_json::Value> = Vec::new();
        let mut __m = serde_json::Map::new();
        if self.get_everyone() { __parse.push(serde_json::json!("everyone")); }
        match &self.users {
            __XlateMentionSet::Default | __XlateMentionSet::All => __parse.push(serde_json::json!("users")),
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert("users".to_string(), serde_json::Value::Array(__ids.iter().map(|__i| serde_json::json!(__i)).collect()));
            }
        }
        match &self.roles {
            __XlateMentionSet::Default | __XlateMentionSet::All => __parse.push(serde_json::json!("roles")),
            __XlateMentionSet::None_ => {}
            __XlateMentionSet::Ids(__ids) => {
                __m.insert("roles".to_string(), serde_json::Value::Array(__ids.iter().map(|__i| serde_json::json!(__i)).collect()));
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
        write!(__f, "AllowedMentions(everyone={}, replied_user={})", self.get_everyone(), self.get_replied_user())
    }
}
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
struct __XlateDiscordFile {
    data: Vec<u8>,
    filename: String,
    spoiler: bool,
    description: Option<String>,
    original_pos: usize,
}
impl __XlateDiscordFile {
    fn __finish(__data: Vec<u8>, __filename: Option<String>, __default_name: String, __spoiler: Option<bool>, __description: Option<String>, __pos: usize) -> Self {
        let __name = __filename.unwrap_or(__default_name);
        let mut __stripped = __name.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") { __stripped = __rest; }
        let __filename_spoiler = __stripped != __name;
        Self {
            data: __data,
            filename: __stripped.to_string(),
            spoiler: __spoiler.unwrap_or(__filename_spoiler),
            description: __description,
            original_pos: __pos,
        }
    }
    fn from_bytesio(__fp: __XlateBytesIO, __filename: Option<String>, __spoiler: Option<bool>, __description: Option<String>) -> Self {
        let __pos = __fp.pos;
        Self::__finish(__fp.buf, __filename, "untitled".to_string(), __spoiler, __description, __pos)
    }
    fn from_path(__path: String, __filename: Option<String>, __spoiler: Option<bool>, __description: Option<String>) -> Self {
        let __data = match std::fs::read(&__path) {
            Ok(__d) => __d,
            Err(__e) if __e.kind() == std::io::ErrorKind::NotFound => {
                __xlate_raise("FileNotFoundError", format!("[Errno 2] No such file or directory: '{}'", __path))
            }
            Err(__e) => __xlate_raise("OSError", __e.to_string()),
        };
        let __default = __path.rsplit('/').next().unwrap_or(&__path).to_string();
        Self::__finish(__data, __filename, __default, __spoiler, __description, 0)
    }
    fn get_filename(&self) -> String {
        if self.spoiler { format!("SPOILER_{}", self.filename) } else { self.filename.clone() }
    }
    fn set_filename(&mut self, __v: String) {
        let mut __stripped = __v.as_str();
        while let Some(__rest) = __stripped.strip_prefix("SPOILER_") { __stripped = __rest; }
        self.spoiler = __stripped != __v;
        self.filename = __stripped.to_string();
    }
    fn get_uri(&self) -> String { format!("attachment://{}", self.get_filename()) }
    fn get_spoiler(&self) -> bool { self.spoiler }
    fn get_description(&self) -> Option<String> { self.description.clone() }
    fn to_dict(&self, __index: i64) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(__index));
        __m.insert("filename".to_string(), serde_json::json!(self.get_filename()));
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
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize)]
struct __XlateClientTimeout {
    total: Option<f64>,
    connect: Option<f64>,
    sock_read: Option<f64>,
    sock_connect: Option<f64>,
    ceil_threshold: f64,
}
impl __XlateClientTimeout {
    fn new(total: Option<f64>, connect: Option<f64>, sock_read: Option<f64>, sock_connect: Option<f64>, ceil_threshold: f64) -> Self {
        Self { total, connect, sock_read, sock_connect, ceil_threshold }
    }
    fn get_total(&self) -> Option<f64> { self.total }
    fn get_connect(&self) -> Option<f64> { self.connect }
    fn get_sock_read(&self) -> Option<f64> { self.sock_read }
    fn get_sock_connect(&self) -> Option<f64> { self.sock_connect }
    fn get_ceil_threshold(&self) -> f64 { self.ceil_threshold }
}
impl std::fmt::Display for __XlateClientTimeout {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "ClientTimeout(total={:?}, connect={:?}, sock_read={:?}, sock_connect={:?}, ceil_threshold={:?})",
            self.total, self.connect, self.sock_read, self.sock_connect, self.ceil_threshold)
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
fn __xlate_val_to_i64(__v: &serde_json::Value) -> i64 {
    match __v {
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() { __i }
            else if let Some(__f) = __n.as_f64() { __f as i64 }
            else { __xlate_raise("ValueError", "cannot convert JSON number to int".to_string()) }
        }
        serde_json::Value::Bool(__b) => if *__b { 1 } else { 0 },
        serde_json::Value::String(__s) => __xlate_parse_int(__s),
        _ => __xlate_raise("TypeError", "int() argument must be a string, a bytes-like object or a real number".to_string()),
    }
}
fn __xlate_val_to_f64(__v: &serde_json::Value) -> f64 {
    match __v {
        serde_json::Value::Number(__n) => __n.as_f64().unwrap_or_else(|| __xlate_raise("ValueError", "cannot convert JSON number to float".to_string())),
        serde_json::Value::Bool(__b) => if *__b { 1.0 } else { 0.0 },
        serde_json::Value::String(__s) => __xlate_parse_float(__s),
        _ => __xlate_raise("TypeError", "float() argument must be a string or a real number".to_string()),
    }
}

// import io (mapped)

// import collections (mapped)

// import pathlib (mapped)

// project import `core.paths` resolved via crate::

// PIL import (subset mapped)

pub fn __data_FONT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| crate::core::paths::__data_DEFAULT_FONT_PATH().clone())
}

pub const TILE: i64 = 64;

pub const GAP: i64 = 6;

pub const PAD: i64 = 12;

pub const BG: (i64, i64, i64) = (24, 26, 32);

pub const FG: (i64, i64, i64) = (245, 245, 245);

// UNIMPLEMENTED: return type of `_font` cannot be determined uniquely from its return statements (core/game/hub/board_image.py:38:0)

pub const _CACHE_MAX: i64 = 32;

pub fn __data__render_cache() -> &'static OrderedDict {
    static DATA: std::sync::OnceLock<OrderedDict> = std::sync::OnceLock::new();
    DATA.get_or_init(|| Vec::new())
}

// UNIMPLEMENTED: function `render_cached` has unannotated parameter(s): key, producer (core/game/hub/board_image.py:55:0)

// UNIMPLEMENTED: function `_centered` has unannotated parameter(s): cx, cy, text, font, fill (core/game/hub/board_image.py:67:0)

pub fn render_tiles(rows: Vec<Vec<(String, (i64, i64, i64))>>, tile: i64, title: Option<String>) -> Vec<u8> {
    let mut cols = rows.iter().cloned().map(|r| ((r).len() as i64)).reduce(|__a: i64, __b: i64| if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) { __b } else { __a }).unwrap_or_else(|| 0);
    let mut title_h = if (title).as_ref().is_some_and(|__x| !__x.is_empty()) { 34 } else { 0 };
    let mut width = PAD * 2 + cols * tile + std::cmp::max(0, cols - 1) * GAP;
    let mut height = PAD * 2 + title_h + ((rows).len() as i64) * tile + std::cmp::max(0, ((rows).len() as i64) - 1) * GAP;
    let mut img = __XlateImage::new("RGB", (std::cmp::max(width, 120)), (std::cmp::max(height, 80)), { let __pilcol_0 = BG; __XlatePilColor::Tuple(vec![__pilcol_0.0, __pilcol_0.1, __pilcol_0.2]) });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut y = PAD;
    if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += title_h;
    }
    let mut font = _font(22);
    for row in rows.iter().cloned() {
        let mut x = PAD;
        for (label, color) in row.iter().cloned() {
            todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
            if !(label).is_empty() {
                let mut bbox = todo!("UNIMPLEMENTED: PIL ImageDraw.textbbox is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
                let __never_1 = (match bbox {}, match bbox {});
                let mut tw = match __never_1 {};
                let mut th = match __never_1 {};
                todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
            }
            x += tile + GAP;
        }
        y += tile + GAP;
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

pub fn render_gauge(center: Option<i64>, guess: Option<i64>, scale: i64, left: String, right: String) -> Vec<u8> {
    let mut cell = 52;
    let mut width = PAD * 2 + (scale + 1) * cell;
    let mut height = 150;
    let mut img = __XlateImage::new("RGB", (width), (height), { let __pilcol_2 = BG; __XlatePilColor::Tuple(vec![__pilcol_2.0, __pilcol_2.1, __pilcol_2.2]) });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut font = _font(18);
    let (mut y0, mut y1) = (44, 96);
    for pos in 0..scale + 1 {
        let mut x = PAD + pos * cell;
        let mut color: (i64, i64, i64) = (0i64, 0i64, 0i64);
        if center.is_none() {
            color = (70, 76, 90);
        } else {
            let mut d = (pos - center.unwrap()).abs();
            color = HashMap::from([(0, (255, 193, 7)), (1, (255, 152, 0)), (2, (255, 213, 79))]).get(&d).cloned().unwrap_or((70, 76, 90));
        }
        todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
        let mut label = format!("{}", pos);
        let mut bbox = todo!("UNIMPLEMENTED: PIL ImageDraw.textbbox is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    if guess.is_some() {
        let mut x = PAD + guess.unwrap() * cell + __floordiv(cell, 2);
        todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    if center.is_some() {
        let mut x = PAD + center.unwrap() * cell + __floordiv(cell, 2);
        todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    }
    if !(left).is_empty() {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    if !(right).is_empty() {
        let mut bbox = todo!("UNIMPLEMENTED: PIL ImageDraw.textbbox is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

pub const MS_NUMBER_COLORS: &[(i64, (i64, i64, i64))] = &[(1, (37, 99, 235)), (2, (22, 163, 74)), (3, (220, 38, 38)), (4, (30, 58, 138)), (5, (154, 52, 18)), (6, (13, 148, 136)), (7, (30, 30, 30)), (8, (107, 114, 128))];

pub const MS_HIDDEN: (i64, i64, i64) = (172, 182, 198);

pub const MS_HIDDEN_LIGHT: (i64, i64, i64) = (226, 232, 240);

pub const MS_HIDDEN_DARK: (i64, i64, i64) = (100, 110, 128);

pub const MS_OPEN_BG: (i64, i64, i64) = (224, 227, 232);

// UNIMPLEMENTED: function `_ms_flag` has unannotated parameter(s): x, y (core/game/hub/board_image.py:164:0)

// UNIMPLEMENTED: function `_ms_mine` has unannotated parameter(s): x, y (core/game/hub/board_image.py:176:0)

// UNIMPLEMENTED: function `render_minesweeper` has unannotated parameter(s): selected (core/game/hub/board_image.py:186:0)

pub const TILE2048_COLORS: &[(i64, (i64, i64, i64))] = &[(0, (205, 193, 180)), (2, (238, 228, 218)), (4, (237, 224, 200)), (8, (242, 177, 121)), (16, (245, 149, 99)), (32, (246, 124, 95)), (64, (246, 94, 59)), (128, (237, 207, 114)), (256, (237, 204, 97)), (512, (237, 200, 80)), (1024, (237, 197, 63)), (2048, (237, 194, 46))];

pub const TILE2048_SUPER: (i64, i64, i64) = (62, 58, 50);

pub fn render_2048(board: Option<Value>, tile: i64, gap: i64, pad: i64) -> Vec<u8> {
    let mut n = __len((board).as_ref().expect("object of type 'NoneType' has no len()"));
    let mut size = pad * 2 + n * tile + (n - 1) * gap;
    let mut img = __XlateImage::new("RGB", (size), (size), __XlatePilColor::Tuple(vec![(187), (173), (160)]));
    let mut draw = __XlateImageDraw { img: (img).clone() };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    for r in 0..n {
        for c in 0..n {
            let mut v = { let __v = &({ let __v = &((board).as_ref().expect("NoneType is not subscriptable")); let __i: i64 = (r) as i64; let __arr = __v.as_array().unwrap_or_else(|| __xlate_raise("TypeError", "object is not subscriptable".to_string())); let __u = if __i < 0 { (__arr.len() as i64 + __i) } else { __i }; if __u < 0 { __xlate_raise("IndexError", "list index out of range".to_string()) } else { __arr.get(__u as usize).unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string())).clone() } }); let __i: i64 = (c) as i64; let __arr = __v.as_array().unwrap_or_else(|| __xlate_raise("TypeError", "object is not subscriptable".to_string())); let __u = if __i < 0 { (__arr.len() as i64 + __i) } else { __i }; if __u < 0 { __xlate_raise("IndexError", "list index out of range".to_string()) } else { __arr.get(__u as usize).unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string())).clone() } };
            let (mut x, mut y) = (pad + c * (tile + gap), pad + r * (tile + gap));
            let mut color = TILE2048_COLORS.iter().find(|(__k, _)| *__k == v).map(|(_, __v)| *__v).unwrap_or(TILE2048_SUPER);
            todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
            if __truthy(&(v)) {
                let mut digits = ((__str_of(&v)).chars().count() as i64);
                let mut font = _font(if digits <= 2 { 44 } else { if digits == 3 { 36 } else { if digits == 4 { 29 } else { 24 } } });
                let mut fill = if __xlate_value_compare("<=", &v, &serde_json::to_value(&(4)).unwrap()) { (119, 110, 101) } else { (249, 246, 242) };
                _centered(draw, x + __floordiv(tile, 2), y + __floordiv(tile, 2), __str_of(&v), font, fill);
            }
        }
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

// UNIMPLEMENTED: function `render_sudoku` has unannotated parameter(s): board, givens, selected (core/game/hub/board_image.py:271:0)

// UNIMPLEMENTED: function `render_nonogram` has unannotated parameter(s): selected (core/game/hub/board_image.py:319:0)

pub const WIRE_HIDDEN: (i64, i64, i64) = (96, 110, 130);

pub const WIRE_CUT: (i64, i64, i64) = (129, 199, 132);

pub const WIRE_RED: (i64, i64, i64) = (183, 28, 28);

pub fn render_wirecut_board(players: Vec<Value>, remaining: i64, fuse_left: i64, fuse_max: i64) -> Vec<u8> {
    let mut max_tiles = players.iter().cloned().map(|p| __len(&(p).get("slots").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "slots"))).clone())).reduce(|__a: i64, __b: i64| if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) { __b } else { __a }).unwrap_or_else(|| 0);
    let mut tile = if max_tiles <= 12 { 56 } else { if max_tiles <= 18 { 46 } else { 38 } };
    let mut label_h = 28;
    let mut row_gap = 16;
    let mut title_h = 38;
    let mut width = PAD * 2 + max_tiles * tile + std::cmp::max(0, max_tiles - 1) * GAP;
    let mut height = PAD + title_h + ((players).len() as i64) * (label_h + tile) + std::cmp::max(0, ((players).len() as i64) - 1) * row_gap + PAD;
    let mut img = __XlateImage::new("RGB", (std::cmp::max(width, 200)), (std::cmp::max(height, 120)), { let __pilcol_3 = BG; __XlatePilColor::Tuple(vec![__pilcol_3.0, __pilcol_3.1, __pilcol_3.2]) });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut title_font = _font(21);
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut label_font = _font(19);
    let mut pos_font = _font(std::cmp::max(11, __floordiv(tile, 4)));
    let mut main_font = _font(((((tile) as f64) * 0.44) as i64));
    let mut sub_font = _font(std::cmp::max(11, __floordiv(tile, 4)));
    let mut y = PAD + title_h;
    for player in players.iter().cloned() {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += label_h;
        let mut x = PAD;
        for (i, slot) in { let __v = &((player).get("slots").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "slots"))).clone()); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() }.enumerate().map(|(__i, __x)| (__i as i64 + 0, __x)) {
            if __xlate_value_compare("==", &{ let __v = &(slot); let __i: i64 = (0) as i64; let __arr = __v.as_array().unwrap_or_else(|| __xlate_raise("TypeError", "object is not subscriptable".to_string())); let __u = if __i < 0 { (__arr.len() as i64 + __i) } else { __i }; if __u < 0 { __xlate_raise("IndexError", "list index out of range".to_string()) } else { __arr.get(__u as usize).unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string())).clone() } }, &serde_json::to_value(&("cut")).unwrap()) {
                let (mut color, mut main, mut main_fill) = (WIRE_CUT, __str_of(&{ let __v = &(slot); let __i: i64 = (1) as i64; let __arr = __v.as_array().unwrap_or_else(|| __xlate_raise("TypeError", "object is not subscriptable".to_string())); let __u = if __i < 0 { (__arr.len() as i64 + __i) } else { __i }; if __u < 0 { __xlate_raise("IndexError", "list index out of range".to_string()) } else { __arr.get(__u as usize).unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string())).clone() } }), (20, 20, 20));
            } else {
                let mut parity = if __len(&slot) > 1 { Some({ let __v = &(slot); let __i: i64 = (1) as i64; let __arr = __v.as_array().unwrap_or_else(|| __xlate_raise("TypeError", "object is not subscriptable".to_string())); let __u = if __i < 0 { (__arr.len() as i64 + __i) } else { __i }; if __u < 0 { __xlate_raise("IndexError", "list index out of range".to_string()) } else { __arr.get(__u as usize).unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string())).clone() } }) } else { { let _ = (()); None } };
                if __xlate_value_compare("==", &(parity).clone().unwrap_or(serde_json::Value::Null), &serde_json::to_value(&("red")).unwrap()) {
                    let (mut color, mut main, mut main_fill) = (WIRE_RED, "赤".to_string(), (255, 255, 255));
                } else if __xlate_value_compare("==", &(parity).clone().unwrap_or(serde_json::Value::Null), &serde_json::to_value(&("even")).unwrap()) {
                    let (mut color, mut main, mut main_fill) = (WIRE_HIDDEN, "偶".to_string(), FG);
                } else if __xlate_value_compare("==", &(parity).clone().unwrap_or(serde_json::Value::Null), &serde_json::to_value(&("odd")).unwrap()) {
                    let (mut color, mut main, mut main_fill) = (WIRE_HIDDEN, "奇".to_string(), FG);
                } else {
                    let (mut color, mut main, mut main_fill) = (WIRE_HIDDEN, "？".to_string(), FG);
                }
            }
            todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
            todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
            _centered(draw, x + __floordiv(tile, 2), y + __floordiv(tile, 2) + 3, main, main_font, main_fill);
            if (__xlate_value_compare("==", &{ let __v = &(slot); let __i: i64 = (0) as i64; let __arr = __v.as_array().unwrap_or_else(|| __xlate_raise("TypeError", "object is not subscriptable".to_string())); let __u = if __i < 0 { (__arr.len() as i64 + __i) } else { __i }; if __u < 0 { __xlate_raise("IndexError", "list index out of range".to_string()) } else { __arr.get(__u as usize).unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string())).clone() } }, &serde_json::to_value(&("hidden")).unwrap()) && __len(&slot) > 2 && __truthy(&({ let __v = &(slot); let __i: i64 = (2) as i64; let __arr = __v.as_array().unwrap_or_else(|| __xlate_raise("TypeError", "object is not subscriptable".to_string())); let __u = if __i < 0 { (__arr.len() as i64 + __i) } else { __i }; if __u < 0 { __xlate_raise("IndexError", "list index out of range".to_string()) } else { __arr.get(__u as usize).unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string())).clone() } }))) {
                let mut note = format!("{}{}", "≠", ({ let __v = &({ let __v = &(slot); let __i: i64 = (2) as i64; let __arr = __v.as_array().unwrap_or_else(|| __xlate_raise("TypeError", "object is not subscriptable".to_string())); let __u = if __i < 0 { (__arr.len() as i64 + __i) } else { __i }; if __u < 0 { __xlate_raise("IndexError", "list index out of range".to_string()) } else { __arr.get(__u as usize).unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string())).clone() } }); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() }.map(|n| __str_of(&n))).collect::<Vec<_>>().join(","));
                _centered(draw, x + __floordiv(tile, 2), y + tile - 9, note, sub_font, (255, 213, 79));
            }
            x += tile + GAP;
        }
        y += tile + row_gap;
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

pub const BINGO_LETTERS: &str = "BINGO";

pub const BINGO_MARKED: (i64, i64, i64) = (255, 152, 0);

pub const BINGO_FREE: (i64, i64, i64) = (255, 193, 7);

pub const BINGO_UNMARKED: (i64, i64, i64) = (236, 239, 241);

// UNIMPLEMENTED: function `render_bingo_card` has unannotated parameter(s): grid, marked (core/game/hub/board_image.py:446:0)

pub const CARD_RANKS: (&str, &str, &str, &str, &str, &str, &str, &str, &str, &str, &str, &str, &str) = ("A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K");

pub const CARD_SUITS: (&str, &str, &str, &str) = ("S", "H", "D", "C");

pub const CARD_JOKER: (&str, &str) = ("JOKER", "");

pub const CARD_RED: (i64, i64, i64) = (198, 34, 44);

pub const CARD_BLACK: (i64, i64, i64) = (28, 30, 38);

pub const CARD_FACE_BG: (i64, i64, i64) = (250, 249, 245);

pub const CARD_FACE_EDGE: (i64, i64, i64) = (110, 114, 128);

pub const CARD_BACK_BG: (i64, i64, i64) = (33, 47, 112);

pub const CARD_BACK_INNER: (i64, i64, i64) = (55, 75, 148);

pub const CARD_BACK_LINE: (i64, i64, i64) = (205, 216, 245);

pub const CARD_W: i64 = 104;

pub const CARD_H: i64 = 146;

pub fn suited_card_spec(card: String, joker: String) -> (String, String) {
    if card == joker {
        return { let __t = (CARD_JOKER); (__t.0.to_string(), __t.1.to_string()) };
    }
    card_spec(__xlate_slice_str(&card, Some(1 as i64), None, None), __xlate_str_index(&card, 0 as i64))
}

pub fn card_hand_file(cache_ns: String, specs: Vec<(String, String)>, filename: String, title: String) -> __XlateDiscordFile {
    // import io (mapped)
    // import discord (subset mapped)
    let mut data = render_cached((cache_ns, specs.iter().cloned().collect::<Vec<_>>()), || render_card_hand(specs.iter().cloned().collect::<Vec<_>>(), Some(title), 104, 1024));
    __XlateDiscordFile::from_bytesio(__XlateBytesIO::new(data), Some(filename.clone()), None, None)
}

// UNIMPLEMENTED: function `card_spec` has unannotated parameter(s): rank, suit (core/game/hub/board_image.py:519:0)

// UNIMPLEMENTED: function `_draw_suit` has unannotated parameter(s): suit (core/game/hub/board_image.py:528:0)

pub fn _card_stem(draw: __XlateImageDraw, cx: f64, cy: f64, size: f64, color: (i64, i64, i64)) {
    let mut top = cy + size * 0.08;
    let mut bottom = cy + size * 0.5;
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
}

pub fn _draw_star(draw: __XlateImageDraw, cx: &Value, cy: &Value, r: f64, color: (i64, i64, i64)) {
    // import math (mapped)
    let mut pts = vec![];
    for i in 0..10 {
        let mut ang = __truediv(-std::f64::consts::PI, 2.0) + __truediv(((i) as f64) * std::f64::consts::PI, 5.0);
        let mut rad = if __pymod(i, 2) == 0 { r } else { r * 0.45 };
        pts.push(((__xlate_value_binop("+", &(cx).clone(), &serde_json::to_value(&(rad * (ang as f64).cos())).unwrap())).as_f64().unwrap(), (__xlate_value_binop("+", &(cy).clone(), &serde_json::to_value(&(rad * (ang as f64).sin())).unwrap())).as_f64().unwrap()));
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
}

// UNIMPLEMENTED: function `_card_corner` has unannotated parameter(s): spec (core/game/hub/board_image.py:581:0)

// UNIMPLEMENTED: function `_paint_card` has unannotated parameter(s): spec (core/game/hub/board_image.py:600:0)

// UNIMPLEMENTED: function `render_card` has unannotated parameter(s): spec (core/game/hub/board_image.py:652:0)

// UNIMPLEMENTED: function `render_card_hand` has unannotated parameter(s): cards (core/game/hub/board_image.py:663:0)

// UNIMPLEMENTED: function `render_card_rows` has unannotated parameter(s): rows (core/game/hub/board_image.py:703:0)

pub fn render_card_pile(count: i64, label: Option<String>, card_w: i64) -> Vec<u8> {
    let mut w = card_w;
    let mut h = ((__truediv(((w * CARD_H) as f64), ((CARD_W) as f64))) as i64);
    let mut fan = 14;
    let mut width = w + fan * 2 + 190 + PAD * 2;
    let mut height = h + fan + PAD * 2;
    let mut img = __XlateImage::new("RGB", (width), (std::cmp::max(height, 120)), { let __pilcol_4 = BG; __XlatePilColor::Tuple(vec![__pilcol_4.0, __pilcol_4.1, __pilcol_4.2]) });
    for i in 0..3 {
        _paint_card(img, PAD + i * fan, PAD + (2 - i) * __floordiv(fan, 2), w, h, ());
    }
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut tx = PAD + w + fan * 2 + 22;
    _centered(draw, tx + 80, PAD + __floordiv(h, 2) - 18, format!("{}枚", count), _font(40), FG);
    if (label).as_ref().is_some_and(|__x| !__x.is_empty()) {
        _centered(draw, tx + 80, PAD + __floordiv(h, 2) + 26, label.clone().unwrap(), _font(19), (170, 178, 195));
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

// UNIMPLEMENTED: function `render_yotsuba` has unannotated parameter(s): words, hints (core/game/hub/board_image.py:766:0)

// import math (mapped)

// UNIMPLEMENTED: project import `core.game.koikoi.koikoi` has unresolved symbol(s): CARDS (core/game/hub/board_image.py:819:0)

pub const HANA_W: i64 = 88;

pub const HANA_H: i64 = 140;

pub const HANA_FACE: (i64, i64, i64) = (248, 244, 231);

pub const HANA_EDGE: (i64, i64, i64) = (96, 74, 52);

pub const HANA_GOLD: (i64, i64, i64) = (206, 156, 44);

pub const HANA_BAND: (i64, i64, i64) = (197, 48, 49);

pub const HANA_BACK_BG: (i64, i64, i64) = (146, 38, 34);

pub const HANA_BACK_EDGE: (i64, i64, i64) = (70, 22, 20);

pub const HANA_BACK_INNER: (i64, i64, i64) = (110, 26, 24);

pub const HANA_TAN_COLORS: &[(&str, (i64, i64, i64))] = &[("redtan", (203, 44, 44)), ("bluetan", (72, 82, 178))];

pub const HANA_TAN_PLAIN: (i64, i64, i64) = (238, 228, 196);

// UNIMPLEMENTED: function `_hana_fade` has unannotated parameter(s): color, f (core/game/hub/board_image.py:834:0)

// UNIMPLEMENTED: function `_hana_lens` has unannotated parameter(s): draw, cx, cy, length, width, ang_deg (core/game/hub/board_image.py:839:0)

// UNIMPLEMENTED: function `_hana_blossom` has unannotated parameter(s): draw, cx, cy, r (core/game/hub/board_image.py:858:0)

// UNIMPLEMENTED: function `_hana_bird` has unannotated parameter(s): draw, cx, cy, s (core/game/hub/board_image.py:869:0)

// UNIMPLEMENTED: function `_motif_pine` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:892:0)

// UNIMPLEMENTED: function `_motif_plum` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:935:0)

// UNIMPLEMENTED: function `_motif_cherry` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:952:0)

// UNIMPLEMENTED: function `_motif_wisteria` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:979:0)

// UNIMPLEMENTED: function `_motif_iris` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:999:0)

// UNIMPLEMENTED: function `_motif_peony` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1029:0)

// UNIMPLEMENTED: function `_motif_hagi` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1060:0)

// UNIMPLEMENTED: function `_motif_susuki` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1098:0)

// UNIMPLEMENTED: function `_motif_chrysanth` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1135:0)

// UNIMPLEMENTED: function `_motif_maple` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1168:0)

// UNIMPLEMENTED: function `_motif_rain` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1208:0)

// UNIMPLEMENTED: function `_motif_paulownia` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1249:0)

pub fn __data__HANA_MOTIFS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::Value::Object(vec![((1).to_string(), serde_json::to_value(&(_motif_pine)).unwrap()), ((2).to_string(), serde_json::to_value(&(_motif_plum)).unwrap()), ((3).to_string(), serde_json::to_value(&(_motif_cherry)).unwrap()), ((4).to_string(), serde_json::to_value(&(_motif_wisteria)).unwrap()), ((5).to_string(), serde_json::to_value(&(_motif_iris)).unwrap()), ((6).to_string(), serde_json::to_value(&(_motif_peony)).unwrap()), ((7).to_string(), serde_json::to_value(&(_motif_hagi)).unwrap()), ((8).to_string(), serde_json::to_value(&(_motif_susuki)).unwrap()), ((9).to_string(), serde_json::to_value(&(_motif_chrysanth)).unwrap()), ((10).to_string(), serde_json::to_value(&(_motif_maple)).unwrap()), ((11).to_string(), serde_json::to_value(&(_motif_rain)).unwrap()), ((12).to_string(), serde_json::to_value(&(_motif_paulownia)).unwrap())].into_iter().collect()))
}

// UNIMPLEMENTED: function `_paint_hanafuda` has unannotated parameter(s): x, w, h, card_id (core/game/hub/board_image.py:1302:0)

pub fn hanafuda_size(card_w: i64) -> (i64, i64) {
    (card_w, ((__truediv(((card_w * HANA_H) as f64), ((HANA_W) as f64))) as i64))
}

pub fn render_hanafuda(card_id: Option<i64>, card_w: i64) -> Vec<u8> {
    if (card_id.is_some() && !_HANAFUDA_CARDS.contains_key(&card_id.unwrap())) {
        __xlate_raise("ValueError", format!("{}", format!("不正な花札 id: {}", format!("{:?}", card_id.unwrap()))));
    }
    let (mut w, mut h) = hanafuda_size(card_w);
    let mut img = __XlateImage::new("RGB", (w + PAD * 2), (h + PAD * 2), { let __pilcol_5 = BG; __XlatePilColor::Tuple(vec![__pilcol_5.0, __pilcol_5.1, __pilcol_5.2]) });
    _paint_hanafuda(img, PAD, PAD, w, h, card_id);
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

// UNIMPLEMENTED: function `render_hanafuda_hand` has unannotated parameter(s): cards, highlight (core/game/hub/board_image.py:1374:0)

pub fn render_hanafuda_rows(rows: Vec<Value>, title: Option<String>, card_w: i64, max_width: i64) -> Vec<u8> {
    let (mut w, mut h) = hanafuda_size(card_w);
    let mut label_h = 26;
    let mut title_h = if (title).as_ref().is_some_and(|__x| !__x.is_empty()) { 32 } else { 0 };
    let mut per_row = std::cmp::max(1, __floordiv(max_width - PAD * 2 + GAP, w + GAP));
    let mut chunks = vec![];
    let mut height = PAD + title_h + PAD;
    for __row_6 in rows.iter().cloned() {
        let (label, cards) = (__row_6.get(0).cloned().unwrap_or(serde_json::Value::Null), __row_6.get(1).cloned().unwrap_or(serde_json::Value::Null));
        cards = serde_json::to_value(&({ let __v = &(cards); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() }.collect::<Vec<_>>())).unwrap();
        let mut n_chunks = std::cmp::max(1, -(__floordiv(-__len(&cards), per_row)));
        chunks.push((label, cards, n_chunks));
        height += label_h + n_chunks * h + (n_chunks - 1) * GAP + GAP;
    }
    height -= GAP;
    let mut img = __XlateImage::new("RGB", (std::cmp::max(max_width, 200)), (std::cmp::max(height, 100)), { let __pilcol_7 = BG; __XlatePilColor::Tuple(vec![__pilcol_7.0, __pilcol_7.1, __pilcol_7.2]) });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    let mut label_font = _font(19);
    let mut y = PAD + title_h;
    for (label, cards, n_chunks) in chunks.iter().cloned() {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += label_h;
        for ci in 0..n_chunks {
            let mut x = PAD;
            {
                let __never_8 = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
                let mut cid = match __never_8 {};
                _paint_hanafuda(img, x, y, w, h, match cid {});
                x += w + GAP;
            }
            y += h + GAP;
        }
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

// UNIMPLEMENTED: function `_fit_font` has unannotated parameter(s): text (core/game/hub/board_image.py:1468:0)

pub const CODENAMES_COLORS: &[(&str, (i64, i64, i64))] = &[("red", (198, 52, 60)), ("blue", (44, 96, 196)), ("neutral", (196, 178, 138)), ("assassin", (38, 38, 46))];

pub const CODENAMES_FACE: (i64, i64, i64) = (238, 233, 218);

// UNIMPLEMENTED: function `render_codenames_board` has unannotated parameter(s): cells (core/game/hub/board_image.py:1488:0)

pub fn codenames_public_cells(key: Vec<String>, revealed: Vec<bool>) -> Vec<(Option<String>, bool)> {
    (0..25).collect::<Vec<i64>>().iter().map(|i| (if __xlate_index(&(revealed), (*i) as i64) { Some(__xlate_index(&(key), (*i) as i64)) } else { { let _ = (()); None } }, __xlate_index(&(revealed), (*i) as i64))).collect::<Vec<_>>()
}

pub fn codenames_key_cells(key: Vec<String>, revealed: Vec<bool>) -> Vec<(String, bool)> {
    (0..25).collect::<Vec<i64>>().iter().map(|i| (__xlate_index(&(key), (*i) as i64), __xlate_index(&(revealed), (*i) as i64))).collect::<Vec<_>>()
}

pub const BINGO_DRAWN: (i64, i64, i64) = (232, 126, 32);

pub const BINGO_UNDRAWN: (i64, i64, i64) = (52, 56, 68);

pub fn render_bingo_board(drawn: &Value, cell: i64) -> Vec<u8> {
    let mut drawn = drawn.clone();
    drawn = serde_json::to_value(&({ let __v = &(drawn); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() }.map(|n| __xlate_val_to_i64(&n)).collect::<std::collections::HashSet<_>>())).unwrap();
    let mut header_h = 34;
    let mut width = PAD * 2 + 5 * cell + 4 * GAP;
    let mut height = PAD * 2 + header_h + 15 * cell + 14 * GAP;
    let mut img = __XlateImage::new("RGB", (width), (height), { let __pilcol_9 = BG; __XlatePilColor::Tuple(vec![__pilcol_9.0, __pilcol_9.1, __pilcol_9.2]) });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut head_font = _font(24);
    let mut num_font = _font(21);
    for (col, letter) in "BINGO".chars().map(|__c| __c.to_string()).enumerate().map(|(__i, __x)| (__i as i64 + 0, __x)) {
        let mut x = PAD + col * (cell + GAP);
        _centered(draw, x + __floordiv(cell, 2), PAD + __floordiv(header_h, 2), letter, head_font, FG);
        for row in 0..15 {
            let mut n = col * 15 + row + 1;
            let mut y = PAD + header_h + row * (cell + GAP);
            let mut color: (i64, i64, i64) = (0i64, 0i64, 0i64);
            if __xlate_value_compare("in", &serde_json::to_value(&(n)).unwrap(), &drawn) {
                todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
                color = (255, 255, 255);
            } else {
                todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
                color = (148, 154, 168);
            }
            _centered(draw, x + __floordiv(cell, 2), y + __floordiv(cell, 2), format!("{}", n), num_font, color);
        }
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

pub const BAR_BG: (i64, i64, i64) = (246, 247, 250);

pub const BAR_INK: (i64, i64, i64) = (27, 31, 42);

pub const BAR_TRACK: (i64, i64, i64) = (231, 234, 241);

pub const BAR_DEFAULT: (i64, i64, i64) = (66, 110, 210);

// UNIMPLEMENTED: function `render_bars` has unannotated parameter(s): rows, bar_color (core/game/hub/board_image.py:1587:0)

pub const MENDOU_COLORS: &[(&str, (i64, i64, i64))] = &[("宿題", (64, 110, 190)), ("残業", (96, 84, 170)), ("掃除当番", (38, 148, 120)), ("ゴミ出し", (110, 140, 60)), ("買い出し", (200, 130, 40)), ("プレゼン", (178, 74, 92)), ("修理", (90, 100, 116)), ("洗濯", (52, 140, 178))];

pub const MENDOU_TILE_W: i64 = 104;
pub const MENDOU_TILE_H: i64 = 64;

// UNIMPLEMENTED: function `_mendou_tiles_height` has unannotated parameter(s): rows (core/game/hub/board_image.py:1641:0)

pub fn render_mendou_rows(mut rows: Vec<Value>, title: Option<String>, max_width: i64) -> Vec<u8> {
    rows = { let __src: Vec<(String, Vec<(String, i64)>)> = (rows.iter().filter_map(|__comp_item| { let __arr = __comp_item.as_array(); let label = __arr.and_then(|__a| __a.get(0)).cloned().unwrap_or(serde_json::Value::Null); let kinds = __arr.and_then(|__a| __a.get(1)).cloned().unwrap_or(serde_json::Value::Null); Some((__str_of(&label), { let __v = &(kinds); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() }.filter_map(|__comp_item| { let __arr = __comp_item.as_array(); let k = __arr.and_then(|__a| __a.get(0)).cloned().unwrap_or(serde_json::Value::Null); let c = __arr.and_then(|__a| __a.get(1)).cloned().unwrap_or(serde_json::Value::Null); if __xlate_val_to_i64(&c) > 0 { Some((__str_of(&k), __xlate_val_to_i64(&c))) } else { None } }).collect::<Vec<_>>())) }).collect::<Vec<_>>()); __src.into_iter().map(|__x| serde_json::to_value(&(__x)).unwrap()).collect::<Vec<Value>>() };
    let mut per_row = std::cmp::max(1, __floordiv(max_width - PAD * 2 + GAP, MENDOU_TILE_W + GAP));
    let mut title_h = if (title).as_ref().is_some_and(|__x| !__x.is_empty()) { 34 } else { 0 };
    let mut height = _mendou_tiles_height(rows, per_row) + title_h;
    let mut img = __XlateImage::new("RGB", (max_width), (std::cmp::max(height, 80)), { let __pilcol_10 = BG; __XlatePilColor::Tuple(vec![__pilcol_10.0, __pilcol_10.1, __pilcol_10.2]) });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut y = PAD;
    if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += title_h;
    }
    let mut label_font = _font(19);
    let mut tile_font = _font(20);
    for __row_11 in rows.iter().cloned() {
        let (label, kinds) = (__row_11.get(0).cloned().unwrap_or(serde_json::Value::Null), __row_11.get(1).cloned().unwrap_or(serde_json::Value::Null));
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += 26;
        let mut x = PAD;
        let mut col = 0;
        for __row_12 in { let __v = &(kinds); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() } {
            let (kind, count) = (__row_12.get(0).cloned().unwrap_or(serde_json::Value::Null), __row_12.get(1).cloned().unwrap_or(serde_json::Value::Null));
            for _ in 0..count {
                if col >= per_row {
                    col = 0;
                    x = PAD;
                    y += MENDOU_TILE_H + GAP;
                }
                let mut color = MENDOU_COLORS.iter().find(|(__k, _)| *__k == kind).map(|(_, __v)| *__v).unwrap_or((100, 104, 118));
                todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
                let mut font = _fit_font(draw, kind, MENDOU_TILE_W - 10, 20, 10);
                _centered(draw, x + __floordiv(MENDOU_TILE_W, 2), y + __floordiv(MENDOU_TILE_H, 2), kind, font, (255, 255, 255));
                x += MENDOU_TILE_W + GAP;
                col += 1;
            }
        }
        y += MENDOU_TILE_H + GAP;
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

pub const LOVELETTER_COLORS: &[(i64, (i64, i64, i64))] = &[(1, (96, 104, 118)), (2, (64, 110, 190)), (3, (178, 74, 92)), (4, (64, 158, 120)), (5, (150, 96, 190)), (6, (200, 140, 40)), (7, (190, 84, 150)), (8, (210, 170, 60))];

pub const LOVELETTER_W: i64 = 132;
pub const LOVELETTER_H: i64 = 184;

pub fn render_loveletter_cards(mut cards: Vec<(Value, String)>, title: Option<String>) -> Vec<u8> {
    cards = { let __src: Vec<(i64, String)> = (cards.iter().filter_map(|__comp_item| { let (rank, name) = __comp_item.clone(); Some((__xlate_val_to_i64(&rank), format!("{}", name))) }).collect::<Vec<_>>()); __src.into_iter().map(|__x| { let __t = (__x); (serde_json::to_value(&(__t.0)).unwrap(), __t.1) }).collect::<Vec<(Value, String)>>() };
    let mut title_h = if (title).as_ref().is_some_and(|__x| !__x.is_empty()) { 34 } else { 0 };
    let mut width = PAD * 2 + ((cards).len() as i64) * LOVELETTER_W + std::cmp::max(0, ((cards).len() as i64) - 1) * GAP;
    let mut height = PAD * 2 + title_h + LOVELETTER_H;
    let mut img = __XlateImage::new("RGB", (std::cmp::max(width, 120)), (height), { let __pilcol_13 = BG; __XlatePilColor::Tuple(vec![__pilcol_13.0, __pilcol_13.1, __pilcol_13.2]) });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut y = PAD;
    if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += title_h;
    }
    let mut rank_font = _font(52);
    for (i, (rank, name)) in cards.iter().cloned().enumerate().map(|(__i, __x)| (__i as i64 + 0, __x)) {
        let mut x = PAD + i * (LOVELETTER_W + GAP);
        let mut color = LOVELETTER_COLORS.iter().find(|(__k, _)| *__k == rank).map(|(_, __v)| *__v).unwrap_or((100, 104, 118));
        todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
        todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
        (draw).rectangle((x), (y + 30), (x + LOVELETTER_W), (y + 44), Some({ let __pilcol_14 = color; __XlatePilColor::Tuple(vec![__pilcol_14.0, __pilcol_14.1, __pilcol_14.2]) }), None, 1);
        _centered(draw, x + __floordiv(LOVELETTER_W, 2), y + 22, format!("{}", rank), _font(26), (255, 255, 255));
        _centered(draw, x + __floordiv(LOVELETTER_W, 2), y + 96, format!("{}", rank), rank_font, color);
        let mut font = _fit_font(draw, name, LOVELETTER_W - 12, 24, 10);
        _centered(draw, x + __floordiv(LOVELETTER_W, 2), y + 148, name, font, (43, 45, 56));
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

pub fn render_hoshi_board(rows: Vec<Value>, title: Option<String>) -> Vec<u8> {
    let mut disc = 46;
    let mut label_w = 250;
    let mut row_h = 62;
    let mut title_h = if (title).as_ref().is_some_and(|__x| !__x.is_empty()) { 36 } else { 0 };
    let mut max_discs = rows.iter().cloned().map(|r| __xlate_val_to_i64(&__get_or(&r, "stack", serde_json::to_value(&(0)).unwrap())) + __len(&__get_or(&r, "flipped", serde_json::Value::Array(vec![])))).reduce(|__a: i64, __b: i64| if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) { __b } else { __a }).unwrap_or_else(|| 0);
    let mut width = PAD * 2 + label_w + std::cmp::max(1, max_discs) * (disc + GAP);
    let mut height = PAD * 2 + title_h + std::cmp::max(1, ((rows).len() as i64)) * row_h;
    let mut img = __XlateImage::new("RGB", (std::cmp::min(width, 1024)), (std::cmp::max(height, 80)), { let __pilcol_15 = BG; __XlatePilColor::Tuple(vec![__pilcol_15.0, __pilcol_15.1, __pilcol_15.2]) });
    let mut draw = __XlateImageDraw { img: (img).clone() };
    let mut y = PAD;
    if (title).as_ref().is_some_and(|__x| !__x.is_empty()) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        y += title_h;
    }
    let mut label_font = _font(19);
    for row in rows.iter().cloned() {
        let mut label = format!("{}", __get_str(&row, "label", ""));
        let mut font = _fit_font(draw, label, label_w - 10, 19, 10);
        let mut color = if __truthy(&(__get(&row, "active"))) { (250, 204, 21) } else { FG };
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        let mut x = PAD + label_w;
        let mut cy = y + __floordiv(row_h, 2);
        for kind in { let __v = &(__get_or(&row, "flipped", serde_json::Value::Array(vec![]))); let mut __items: Vec<Value> = Vec::new(); if let Some(__o) = __v.as_object() { __items = __o.keys().map(|__k| Value::String(__k.clone())).collect(); } else if let Some(__a) = __v.as_array() { __items = __a.clone(); } else if let Some(__s) = __v.as_str() { __items = __s.chars().map(|__c| Value::String(__c.to_string())).collect(); } __items.into_iter() } {
            if __xlate_value_compare("==", &kind, &serde_json::to_value(&("star")).unwrap()) {
                todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
                _draw_star(draw, &(serde_json::to_value(&(x + __floordiv(disc, 2))).unwrap()), &(serde_json::to_value(&(cy)).unwrap()), ((disc) as f64) * 0.3, (120, 84, 8));
            } else {
                todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
                todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
            }
            x += disc + GAP;
        }
        for _ in 0..__xlate_val_to_i64(&__get_or(&row, "stack", serde_json::to_value(&(0)).unwrap())) {
            todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
            _centered(draw, x + __floordiv(disc, 2), cy, "?", _font(22), (220, 214, 250));
            x += disc + GAP;
        }
        y += row_h;
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    { let __pil_png = (img).png_bytes(); (buf).write(&__pil_png); };
    buf.getvalue()
}

fn main() {}
