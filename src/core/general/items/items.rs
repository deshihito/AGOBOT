//! アイテム基盤（定義・インベントリ・ショップ・宝箱）の単一の置き場。
//!
//! パンBot 資産移植 Phase 2。原典の「アイテム辞書＋所持 {count, expires}＋
//! 期限切れの自動削除＋宝箱のドロップテーブル分離」という構造を採るが、
//! 中身（名前・説明・価格）は AGO 用に新規作成し、効果が未実装のアイテムは
//! 作らない（原典で説明が「実装中」のままだった11種の轍を踏まない）。
//!
//! 設計の要点:
//! - 所持はユーザー単位・全ギルド共通。保存は core/general/market/market.py と同じ流儀:
//!   専用 JSON（既定 data/items.json、環境変数 ITEMS_DATA_PATH で変更可）に、
//!   メモリ主体＋バッチフラッシュ＋原子差し替え。市場とはファイルを分ける。
//! - AGO コインの増減そのものはここでは行わない（cogs/wallet.py の安全な
//!   残高更新経路に委ねる）。ここで扱うのは所持・効果・抽選までで、購入／売却／
//!   宝箱コインの実移動は呼び出し側（cogs/items.py）が wallet 経由で行う。
//! - 効果は2層に分ける:
//!   1. 能動効果（使うと発動）: EFFECT_HANDLERS に「効果ID → ハンドラ」を登録
//!      する方式。ハンドラは (store, user_id, item_def, now) を受け取り、
//!      発動結果の文言を返す。Phase 3 の合成・既存ゲームはこちらに登録する。
//!   2. 受動効果（発動中かどうかを他システムが引く）: has_effect(user_id, 効果ID)。
//!      市場手数料の割引（FEE_DISCOUNT_EFFECT）が最初の接続例で、cogs/market.py
//!      が売買時に引いて手数料率を決める。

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

// from __future__ import annotations (compile-time only)

// import copy (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import threading (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `typing` has runtime use (Any, Callable) and is not erased (core/general/items/items.py:35:0)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.items.items"))
}

pub fn __data_JST() -> __XlateTimezone {
    static DATA: std::sync::OnceLock<__XlateTimezone> = std::sync::OnceLock::new();
    *DATA.get_or_init(|| {
        __XlateTimezone::from_timedelta(__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 9, 0))
    })
}

pub const COIN_NAME: &str = "AGO";

pub const FEE_DISCOUNT_EFFECT: &str = "fee_discount";

pub const FEE_DISCOUNT_MULTIPLIER: f64 = 0.5;

pub const MINING_BOOST_EFFECT: &str = "mining_boost";

pub const CRAFT_CATALYST_EFFECT: &str = "craft_catalyst";

pub const CRAFT_CATALYST_MULTIPLIER: f64 = 1.5;

pub const STEAL_GUARD_EFFECT: &str = "steal_guard";

pub const CONFISCATION_GUARD_EFFECT: &str = "confiscation_guard";

pub const WORKSHOP_HASTE_EFFECT: &str = "workshop_haste";

pub const WORKSHOP_HASTE_MULTIPLIER: f64 = 2.0;

pub const TRADE_VIP_EFFECT: &str = "trade_vip";

pub const TRADE_VIP_CAP_RATIO: f64 = 0.02;

pub const THIEF_EFFECT: &str = "master_thief";

pub const THIEF_RATE_BONUS: f64 = 0.3;

pub const THIEF_AMOUNT_MULTIPLIER: f64 = 2.0;

pub const SIX_SUPPRESS_EFFECT: &str = "six_suppress";

pub const SIX_SUPPRESS_MULTIPLIER: f64 = 0.5;

pub const MINING_NO_FAIL_EFFECT: &str = "mining_no_fail";

pub const DIRECT_DIG_EFFECT: &str = "direct_dig";

pub const DEVIL_REWARD_ITEM: &str = "devil_reward";

pub const PRISON_MINER_ITEM: &str = "prison_miner";

pub const DEVIL_REWARD_RATE: f64 = 0.25;

pub const DEVIL_REWARD_MULTIPLIER: i64 = 2;

pub const MUD_HAT_ITEM: &str = "mud_hat";

pub const DAI_MUD_HAT_ITEM: &str = "dai_mud_hat";

pub const BATON_ITEM: &str = "baton";

pub const DAI_BATON_ITEM: &str = "dai_baton";

pub const MASTER_THIEF_ITEM: &str = "master_thief";

pub const MUD_HAT_BONUS_MIN_RATE: f64 = 0.1;

pub const MUD_HAT_BONUS_MAX_RATE: f64 = 1.0;

pub const DAI_MUD_HAT_BONUS_MIN_RATE: f64 = 0.3;

pub const DAI_MUD_HAT_BONUS_MAX_RATE: f64 = 1.5;

pub const DAI_MUD_HAT_RATE_BONUS: f64 = 0.2;

pub const BATON_REPEL_RATE: f64 = 0.5;

pub const BOX_PRICE: i64 = 1000;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub fn __data_ITEM_DEFS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| serde_json::Value::Object(vec![(("scrap").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("スクラップ")).unwrap()), (("desc").to_string(), serde_json::to_value(&("最下位の素材。合成の材料。")).unwrap()), (("price").to_string(), serde_json::to_value(&(50)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("metal_piece").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("金属片")).unwrap()), (("desc").to_string(), serde_json::to_value(&("合成の材料になる金属素材。")).unwrap()), (("price").to_string(), serde_json::to_value(&(400)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("circuit_piece").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("回路片")).unwrap()), (("desc").to_string(), serde_json::to_value(&("合成の材料になる電子部品。")).unwrap()), (("price").to_string(), serde_json::to_value(&(1200)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("reinforced_alloy").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("強化合金")).unwrap()), (("desc").to_string(), serde_json::to_value(&("上位素材。合成でのみ作れる。")).unwrap()), (("price").to_string(), serde_json::to_value(&(5000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("mystery_crystal").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("謎の結晶")).unwrap()), (("desc").to_string(), serde_json::to_value(&("レア素材。宝箱や合成で手に入る。")).unwrap()), (("price").to_string(), serde_json::to_value(&(20000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("alloy_plate").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("合金プレート")).unwrap()), (("desc").to_string(), serde_json::to_value(&("中間素材。合成で作る。")).unwrap()), (("price").to_string(), serde_json::to_value(&(2500)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("circuit_board").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("電子基板")).unwrap()), (("desc").to_string(), serde_json::to_value(&("中間素材。合成で作る。")).unwrap()), (("price").to_string(), serde_json::to_value(&(3500)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("precision_parts").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("精密部品")).unwrap()), (("desc").to_string(), serde_json::to_value(&("上位素材。合成で作る。")).unwrap()), (("price").to_string(), serde_json::to_value(&(6000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("reinforced_frame").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("強化フレーム")).unwrap()), (("desc").to_string(), serde_json::to_value(&("上位素材。合成で作る。")).unwrap()), (("price").to_string(), serde_json::to_value(&(9000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("ago_core").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("アゴコア")).unwrap()), (("desc").to_string(), serde_json::to_value(&("合成チェーンの最終素材。売却額が高い。")).unwrap()), (("price").to_string(), serde_json::to_value(&(100000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("collectible")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("gold_scrap").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("金のスクラップ")).unwrap()), (("desc").to_string(), serde_json::to_value(&("換金用コレクション。")).unwrap()), (("price").to_string(), serde_json::to_value(&(10000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("collectible")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("silver_scrap").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("銀のスクラップ")).unwrap()), (("desc").to_string(), serde_json::to_value(&("換金用コレクション。")).unwrap()), (("price").to_string(), serde_json::to_value(&(2000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("collectible")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("platinum_scrap").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("プラチナスクラップ")).unwrap()), (("desc").to_string(), serde_json::to_value(&("換金用コレクション。滅多に出ない。")).unwrap()), (("price").to_string(), serde_json::to_value(&(50000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("collectible")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("computing_unit").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("演算ユニット")).unwrap()), (("desc").to_string(), serde_json::to_value(&("上位素材。合成で作る。")).unwrap()), (("price").to_string(), serde_json::to_value(&(12000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("material")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("enhanced_ago_core").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("強化アゴコア")).unwrap()), (("desc").to_string(), serde_json::to_value(&("アゴコアの上位。売却額が最も高い。")).unwrap()), (("price").to_string(), serde_json::to_value(&(300000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("collectible")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(false)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("mining_drink").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("採掘ドリンク")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと1時間、採掘で追加でもう1回掘れる。")).unwrap()), (("price").to_string(), serde_json::to_value(&(500)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(1)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(MINING_BOOST_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("craft_catalyst").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("合成触媒")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと2時間、合成でレアな結果が出やすくなる。")).unwrap()), (("price").to_string(), serde_json::to_value(&(1500)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(2)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(CRAFT_CATALYST_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("steal_charm").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("防犯チャーム")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと24時間、自分への盗みが自動で失敗する。")).unwrap()), (("price").to_string(), serde_json::to_value(&(2000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(24)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(STEAL_GUARD_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("confiscation_guard").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("没収ガード")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと24時間、スロットの全額没収を1回だけ防ぐ。")).unwrap()), (("price").to_string(), serde_json::to_value(&(5000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(24)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(CONFISCATION_GUARD_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("workshop_oil").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("加速オイル")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと4時間、工房の生産が速く貯まる。")).unwrap()), (("price").to_string(), serde_json::to_value(&(2000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(4)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(WORKSHOP_HASTE_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("trade_vip").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("優待パス")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと24時間、市場の取引上限が広がる。")).unwrap()), (("price").to_string(), serde_json::to_value(&(4000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(24)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(TRADE_VIP_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("fee_pass").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("手数料パス")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと24時間、市場の売買手数料が半額になる。")).unwrap()), (("price").to_string(), serde_json::to_value(&(3000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(24)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(FEE_DISCOUNT_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("mud_hat").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("泥帽")).unwrap()), (("desc").to_string(), serde_json::to_value(&("持って盗むと成功時に大きく上乗せして奪える。失敗すると逮捕される。盗み1回で消滅。")).unwrap()), (("price").to_string(), serde_json::to_value(&(8000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("dai_mud_hat").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("大泥帽")).unwrap()), (("desc").to_string(), serde_json::to_value(&("泥帽の上位。成功時の上乗せと成功率がさらに上がる。失敗時の逮捕も長い。盗み1回で消滅。")).unwrap()), (("price").to_string(), serde_json::to_value(&(80000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("baton").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("警棒")).unwrap()), (("desc").to_string(), serde_json::to_value(&("持っていると、盗みに来た相手を撃退して逮捕できることがある。発動で消滅。")).unwrap()), (("price").to_string(), serde_json::to_value(&(5000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("dai_baton").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("大警棒")).unwrap()), (("desc").to_string(), serde_json::to_value(&("警棒の上位。盗みに来た相手を必ず撃退し、長く逮捕する。発動で消滅。")).unwrap()), (("price").to_string(), serde_json::to_value(&(100000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("master_thief").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("大怪盗")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと12時間、盗みの成功率と奪える額が上がる。")).unwrap()), (("price").to_string(), serde_json::to_value(&(50000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(12)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(THIEF_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("oharai_bou").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("お祓い棒")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと1時間、スロットで不穏な数字が出にくくなる。")).unwrap()), (("price").to_string(), serde_json::to_value(&(2000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(1)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(SIX_SUPPRESS_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("devil_reward").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("悪魔的な報酬")).unwrap()), (("desc").to_string(), serde_json::to_value(&("持っていると、全額没収のときに一度だけ思いがけない見返りがあるかもしれない。")).unwrap()), (("price").to_string(), serde_json::to_value(&(5000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("anti_cavein").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("落盤対策")).unwrap()), (("desc").to_string(), serde_json::to_value(&("使うと1時間、採掘で空振りしなくなる。")).unwrap()), (("price").to_string(), serde_json::to_value(&(1500)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(1)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(MINING_NO_FAIL_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(true)).unwrap())].into_iter().collect())).clone()), (("direct_dig").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("直下掘り")).unwrap()), (("desc").to_string(), serde_json::to_value(&("次の採掘1回だけ真下へ一気に掘る。大きく当たるか、大きく外すか。")).unwrap()), (("price").to_string(), serde_json::to_value(&(2000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(24)).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(DIRECT_DIG_EFFECT)).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("prison_miner").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("プリズンマイナー")).unwrap()), (("desc").to_string(), serde_json::to_value(&("逮捕中でも採掘だけはできる不思議な許可証。採掘1回ごとに1枚使う。")).unwrap()), (("price").to_string(), serde_json::to_value(&(3000)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("consumable")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone()), (("treasure_box").to_string(), (serde_json::Value::Object(vec![(("name").to_string(), serde_json::to_value(&("宝箱")).unwrap()), (("desc").to_string(), serde_json::to_value(&("開けるとコインや素材が出る。")).unwrap()), (("price").to_string(), serde_json::to_value(&(BOX_PRICE)).unwrap()), (("duration_hours").to_string(), serde_json::to_value(&(())).unwrap()), (("kind").to_string(), serde_json::to_value(&("box")).unwrap()), (("purchasable").to_string(), serde_json::to_value(&(true)).unwrap()), (("effect").to_string(), serde_json::to_value(&(())).unwrap()), (("box_drop").to_string(), serde_json::to_value(&(false)).unwrap())].into_iter().collect())).clone())].into_iter().collect()))
}

pub fn __data_BOX_NEVER_DROP() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from(["treasure_box".to_string()])
            .iter()
            .cloned()
            .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_BOX_DROPS() -> &'static Vec<Value> {
    static DATA: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("coins")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(1.0)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(30)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(300)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("scrap")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.35)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(3)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("metal_piece")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.15)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("circuit_piece")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.06)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("fee_pass")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.04)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("gold_scrap")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.02)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("reinforced_alloy")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.015)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("mystery_crystal")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.003)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("silver_scrap")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.01)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("platinum_scrap")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.0005)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("mining_drink")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.02)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("craft_catalyst")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.015)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("workshop_oil")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.01)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("baton")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.01)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("mud_hat")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.005)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("oharai_bou")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.01)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("item")).unwrap(),
                    ),
                    (
                        ("item").to_string(),
                        serde_json::to_value(&("anti_cavein")).unwrap(),
                    ),
                    (
                        ("chance").to_string(),
                        serde_json::to_value(&(0.01)).unwrap(),
                    ),
                    (("min").to_string(), serde_json::to_value(&(1)).unwrap()),
                    (("max").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ),
        )
    })
}

pub fn box_expected_value() -> f64 {
    let mut total = 0.0;
    for row in __data_BOX_DROPS() {
        if __xlate_value_compare(
            "==",
            &(row)
                .get("kind")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kind")))
                .clone(),
            &serde_json::to_value(&("coins")).unwrap(),
        ) {
            total += (__xlate_value_binop(
                "/",
                &__xlate_value_binop(
                    "*",
                    &(row)
                        .get("chance")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "chance")))
                        .clone(),
                    &__xlate_value_binop(
                        "+",
                        &(row)
                            .get("min")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "min")))
                            .clone(),
                        &(row)
                            .get("max")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "max")))
                            .clone(),
                    ),
                ),
                &serde_json::to_value(&(2)).unwrap(),
            ))
            .as_f64()
            .unwrap();
        } else {
            let mut item = (__data_ITEM_DEFS())
                .get(
                    ((row)
                        .get("item")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "item")))
                        .clone())
                    .as_str()
                    .unwrap_or(""),
                )
                .unwrap_or_else(|| {
                    __xlate_raise(
                        "KeyError",
                        format!(
                            "'{}'",
                            (row)
                                .get("item")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "item")
                                ))
                                .clone()
                        ),
                    )
                })
                .clone();
            let mut value = if __xlate_value_compare(
                "is-not",
                &(item)
                    .get("sell_price")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "sell_price")))
                    .clone(),
                &{
                    let _ = (());
                    serde_json::Value::Null
                },
            ) {
                (item)
                    .get("sell_price")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "sell_price")))
                    .clone()
            } else {
                (item)
                    .get("price")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "price")))
                    .clone()
            };
            total += (__xlate_value_binop(
                "*",
                &__xlate_value_binop(
                    "/",
                    &__xlate_value_binop(
                        "*",
                        &(row)
                            .get("chance")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "chance")))
                            .clone(),
                        &__xlate_value_binop(
                            "+",
                            &(row)
                                .get("min")
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("'{}'", "min"))
                                })
                                .clone(),
                            &(row)
                                .get("max")
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("'{}'", "max"))
                                })
                                .clone(),
                        ),
                    ),
                    &serde_json::to_value(&(2)).unwrap(),
                ),
                &value,
            ))
            .as_f64()
            .unwrap();
        }
    }
    total
}

pub fn item_def(item_id: String) -> Option<Value> {
    Some((__get(&__data_ITEM_DEFS(), &item_id)).clone())
}

pub fn resolve_item_id(mut text: String) -> Option<String> {
    text = {
        let __v = (text).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    }
    .trim()
    .to_string();
    if __xlate_value_compare(
        "in",
        &serde_json::to_value(&(text)).unwrap(),
        &__data_ITEM_DEFS(),
    ) {
        return Some(text);
    }
    for (item_id, definition) in __data_ITEM_DEFS().as_object().unwrap().iter() {
        if __xlate_value_compare(
            "==",
            &(definition)
                .get("name")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                .clone(),
            &serde_json::to_value(&(text)).unwrap(),
        ) {
            return Some(item_id.to_string());
        }
    }
    {
        None
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ItemError {
    pub message: String,
}
impl ItemError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for ItemError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"ITEMS_DATA_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            _DEFAULT_PATH
        }
    })
}

pub fn _empty_state() -> Value {
    serde_json::Value::Object(
        vec![
            (
                ("users").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (
                ("effects").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _clean_state(raw: &Value) -> Value {
    let mut state = _empty_state();
    if !(raw.is_object()) {
        return state;
    }
    let mut users = (__get(&raw, "users")).clone();
    if (users.is_object()) {
        for (uid, entries) in users.as_object().unwrap().iter() {
            if !(entries.is_object()) {
                continue;
            }
            let mut cleaned = serde_json::Value::Object(vec![].into_iter().collect());
            for (item_id, entry) in entries.as_object().unwrap().iter() {
                if (__xlate_value_compare(
                    "not-in",
                    &serde_json::to_value(&(item_id)).unwrap(),
                    &__data_ITEM_DEFS(),
                ) || !(entry.is_object()))
                {
                    continue;
                }
                let mut count = (__get(&entry, "count")).clone();
                if (!((count.is_boolean() || count.is_i64() || count.is_u64()) || count.is_f64())
                    || __xlate_val_to_i64(&count) <= 0)
                {
                    continue;
                }
                let mut expires = (__get(&entry, "expires")).clone();
                cleaned[item_id] = serde_json::to_value(
                    &(serde_json::Value::Object(
                        vec![
                            (
                                ("count").to_string(),
                                serde_json::to_value(&(__xlate_val_to_i64(&count))).unwrap(),
                            ),
                            (
                                ("expires").to_string(),
                                serde_json::to_value(
                                    &(if (expires.is_string()) {
                                        serde_json::to_value(
                                            &(expires.as_str().unwrap().to_string()),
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
                        ]
                        .into_iter()
                        .collect(),
                    )),
                )
                .unwrap();
            }
            if __truthy(&(cleaned)) {
                (state)
                    .get("users")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "users")))
                    .clone()[format!("{}", uid)] = serde_json::to_value(&(cleaned)).unwrap();
            }
        }
    }
    let mut effects = (__get(&raw, "effects")).clone();
    if (effects.is_object()) {
        for (uid, user_effects) in effects.as_object().unwrap().iter() {
            if !(user_effects.is_object()) {
                continue;
            }
            let mut cleaned = serde_json::Value::Object(
                user_effects
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<(String, serde_json::Value)>>()
                    .iter()
                    .filter_map(|__comp_item| {
                        let (k, v) = __comp_item.clone();
                        if (v.is_string()) {
                            Some((format!("{}", k), (v).clone()))
                        } else {
                            None
                        }
                    })
                    .collect::<serde_json::Map<_, _>>(),
            );
            if __truthy(&(cleaned)) {
                (state)
                    .get("effects")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "effects")))
                    .clone()[format!("{}", uid)] = serde_json::to_value(&(cleaned)).unwrap();
            }
        }
    }
    state
}

pub fn __global_EFFECT_HANDLERS() -> &'static std::sync::Mutex<HashMap<String, EffectHandler>> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<HashMap<String, EffectHandler>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(HashMap::new()))
}

// UNIMPLEMENTED: function register_effect: return type annotation has no Rust equivalent in v1 (core/general/items/items.py:610:0)

// UNIMPLEMENTED: decorator `@register_effect(FEE_DISCOUNT_EFFECT)` is unsupported by default (core/general/items/items.py:619:0)
pub fn _fee_discount_handler(
    store: ItemStore,
    user_id: String,
    definition: &Value,
    now: __XlateDatetime,
) -> String {
    let mut hours = {
        let __v = (__get(&definition, "duration_hours")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::to_value(&(0)).unwrap()
        }
    };
    format!(
        "{}を使いました。{}時間、市場の売買手数料が半額になります。",
        __str_of(
            &(definition)
                .get("name")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                .clone()
        ),
        __str_of(&hours)
    )
}

pub fn _timed_effect_handler(verb: String) -> EffectHandler {
    let mut handler =
        |store: ItemStore, user_id: String, definition: &Value, now: __XlateDatetime| -> String {
            let mut hours = {
                let __v = (__get(&definition, "duration_hours")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::to_value(&(0)).unwrap()
                }
            };
            format!(
                "{}を使いました。{}時間、{}。",
                __str_of(
                    &(definition)
                        .get("name")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                        .clone()
                ),
                __str_of(&hours),
                verb
            )
        };
    handler
}

// UNIMPLEMENTED: class ItemStore: inheritance from DirtyFlushMixin is not supported in v1 (core/general/items/items.py:657:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        for _definition in __data_ITEM_DEFS().as_object().unwrap().values() {
            _definition["sell_price"] = serde_json::to_value(
                &(__floordiv(
                    __xlate_val_to_i64(
                        &(_definition)
                            .get("price")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "price")))
                            .clone(),
                    ),
                    2,
                )),
            )
            .unwrap();
        }
        // del _definition
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("items.json".to_string());
        let mut _STRAY_PATH = crate::core::support::data_paths::stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("items.py"),
            "items.json".to_string(),
        );
        let mut EffectHandler = Callable[(vec!["ItemStore", str, dict[(str, Any)], datetime], str)];
        (register_effect(MINING_BOOST_EFFECT.to_string()))(_timed_effect_handler(
            "採掘で追加でもう一掘りできます".to_string(),
        ));
        (register_effect(CRAFT_CATALYST_EFFECT.to_string()))(_timed_effect_handler(
            "合成でレアな結果が出やすくなります".to_string(),
        ));
        (register_effect(STEAL_GUARD_EFFECT.to_string()))(_timed_effect_handler(
            "盗みから自分のコインを守れます".to_string(),
        ));
        (register_effect(CONFISCATION_GUARD_EFFECT.to_string()))(_timed_effect_handler(
            "スロットの全額没収を1回だけ防げます".to_string(),
        ));
        (register_effect(WORKSHOP_HASTE_EFFECT.to_string()))(_timed_effect_handler(
            "工房の加工機の生産が速く進みます".to_string(),
        ));
        (register_effect(TRADE_VIP_EFFECT.to_string()))(_timed_effect_handler(
            "市場で一度に取引できる上限が広がります".to_string(),
        ));
        (register_effect(THIEF_EFFECT.to_string()))(_timed_effect_handler(
            "盗みの成功率と奪える額が上がります".to_string(),
        ));
        (register_effect(SIX_SUPPRESS_EFFECT.to_string()))(_timed_effect_handler(
            "スロットで不穏な数字が出にくくなります".to_string(),
        ));
        (register_effect(MINING_NO_FAIL_EFFECT.to_string()))(_timed_effect_handler(
            "採掘で空振りしなくなります".to_string(),
        ));
        (register_effect(DIRECT_DIG_EFFECT.to_string()))(_timed_effect_handler(
            "次の採掘1回だけ真下へ一気に掘れます".to_string(),
        ));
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
