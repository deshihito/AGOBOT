//! 合成（クラフト）のレシピ定義と実行ロジックの単一の置き場。
//!
//! パンBot 資産移植 Phase 3。原典の「2アイテム合成＋確率テーブル＋
//! ハズレ素材に出口がある段階式チェーン」という構造を採る。チェーンの
//! 最終到達点は原典のロールではなく、レアアイテム「アゴコア」
//! （コレクション＋高額 buyback）に替えてある。
//!
//! 2026-11-06 の軸足合わせ（ユーザー指示）で、確率構造とチェーンの
//! 骨格を原典に寄せ直した:
//! - 同種ペアの段階登りは原典の文法（次段 65% / 飛び級 5% / ゴミ 30%）
//! - 最下位ペアは原典 ゴミ×ゴミ の配分（レア 15% / 基本素材 25% /
//!   ゴミ 60%）＝スクラップに出口と循環がある
//! - 終端ペアは「当たれば大きいが大抵は崩れる」原典の深い宝くじ型
//!   （成功 1〜10% 級＋残りは低位素材）も置く
//! - レシピはユーザーに見せない（発見が仕様）。公開/隠しの区別は
//!   内部実装だけの話で、パネルには一切出さない
//!
//! 設計の要点:
//! - レシピは宣言的定義（入力ペアは順序なし、結果は重み付きテーブル）。
//!   失敗時は主にスクラップ等の低位素材が返るので、素材が消えて
//!   終わりにならない（原典の「ゴミに出口がある」感触の再現）。
//! - 合成は ItemStore の remove → add で行い、保存則を保つ。素材不足は
//!   remove の前に所持数を数えて判定し、ItemError で何も変えない。
//! - コイン手数料は v1 では取らない。素材の消費自体がシンクになる。
//! - レシピはユーザーに一切見せない（原典も対応表を出さなかった。
//!   発見するのが仕様）。hidden=True は内部分類としてだけ残す。
//! - 委託加工（core/general/workshop/workshop.py）は同じテーブルを rare 重み倍率つきで
//!   引く。rare=True の結果行が「レア結果」で、倍率の対象になる。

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

// import datetime (mapped)

// typing import (Any) (erased)

pub use crate::core::general::items::items::ItemError;
// UNIMPLEMENTED: project import `core.general.items.items` has unresolved symbol(s): ItemStore (core/general/workshop/craft.py:37:0)

pub fn __data_RECIPES() -> &'static Vec<Value> {
    static DATA: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("scrap").to_string()),
                                serde_json::Value::String(("scrap").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(60)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("scrap").to_string()),
                                serde_json::Value::String(("metal_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("scrap").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("scrap").to_string()),
                                serde_json::Value::String(("gold_scrap").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(60)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("metal_piece").to_string()),
                                serde_json::Value::String(("metal_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("alloy_plate").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("circuit_piece").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_board").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("alloy_plate").to_string()),
                                serde_json::Value::String(("alloy_plate").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("circuit_board").to_string()),
                                serde_json::Value::String(("circuit_board").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("precision_parts").to_string()),
                                serde_json::Value::String(("precision_parts").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(50)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_frame").to_string()),
                                serde_json::Value::String(("reinforced_frame").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("metal_piece").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_board").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("alloy_plate").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("metal_piece").to_string()),
                                serde_json::Value::String(("gold_scrap").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("alloy_plate").to_string()),
                                serde_json::Value::String(("metal_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("alloy_plate").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("alloy_plate").to_string()),
                                serde_json::Value::String(("circuit_board").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("circuit_board").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_board").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("precision_parts").to_string()),
                                serde_json::Value::String(("circuit_board").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("computing_unit").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_board").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                                serde_json::Value::String(("metal_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("alloy_plate").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_frame").to_string()),
                                serde_json::Value::String(("precision_parts").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_frame").to_string()),
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("mystery_crystal").to_string()),
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(50)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("mystery_crystal").to_string()),
                                serde_json::Value::String(("precision_parts").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("gold_scrap").to_string()),
                                serde_json::Value::String(("gold_scrap").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("platinum_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(3)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(17)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(50)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("mystery_crystal").to_string()),
                                serde_json::Value::String(("mystery_crystal").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(80)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("computing_unit").to_string()),
                                serde_json::Value::String(("ago_core").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(
                                            ("enhanced_ago_core").to_string(),
                                        ),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(50)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("computing_unit").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
        )
    })
}

pub fn recipe_key(item_a: String, item_b: String) -> (String, String) {
    if item_a <= item_b {
        (item_a, item_b)
    } else {
        (item_b, item_a)
    }
}

pub fn find_recipe(item_a: String, item_b: String) -> Option<Value> {
    _RECIPES_BY_KEY.get(&recipe_key(item_a, item_b)).cloned()
}

pub fn public_recipes() -> Vec<Value> {
    __data_RECIPES()
        .iter()
        .cloned()
        .filter(|recipe| {
            !(__truthy(
                &((recipe)
                    .get("hidden")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hidden")))
                    .clone()),
            ))
        })
        .map(|recipe| recipe)
        .iter()
        .cloned()
        .collect::<Vec<_>>()
}

pub fn hidden_recipes() -> Vec<Value> {
    __data_RECIPES()
        .iter()
        .cloned()
        .filter(|recipe| {
            __truthy(
                &((recipe)
                    .get("hidden")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hidden")))
                    .clone()),
            )
        })
        .map(|recipe| recipe)
        .iter()
        .cloned()
        .collect::<Vec<_>>()
}

pub fn craftable_item_ids() -> HashSet<String> {
    let mut ids: HashSet<String> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| __str_of(&(__x)))
            .collect::<HashSet<String>>()
    };
    for recipe in __data_RECIPES() {
        ids.extend(
            (recipe)
                .get("inputs")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "inputs")))
                .clone()
                .iter()
                .cloned(),
        );
    }
    ids.iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
}

pub const RARE_BOOST_CAP: f64 = 3.0;

pub fn combine_rare_boost(factors: Vec<f64>) -> f64 {
    let mut boost = 1.0;
    for factor in factors {
        boost *= ((factor) as f64);
    }
    (boost).min(RARE_BOOST_CAP)
}

pub fn outcome_weights(recipe: &Value, rare_boost: f64) -> Vec<f64> {
    {
        let __v = ((recipe)
            .get("outcomes")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcomes")))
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
        let (_item_id, _count, weight, rare) = __comp_item.clone();
        Some(((weight) as f64) * (if rare { rare_boost } else { 1.0 }))
    })
    .collect::<Vec<_>>()
}

pub fn roll_outcome(recipe: &Value, rng: __XlateRandom, rare_boost: f64) -> (String, i64) {
    let mut weights = outcome_weights(recipe, rare_boost);
    let mut total = weights.iter().cloned().sum::<i64>();
    let mut pick = rng.random() * total;
    let mut cumulative = 0.0;
    for ((item_id, count, _weight, _rare), effective) in {
        let __v = ((recipe)
            .get("outcomes")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcomes")))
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
    .zip(weights.iter())
    .map(|(__a, __b)| (__a.clone(), __b.clone()))
    .collect::<Vec<_>>()
    {
        cumulative += effective;
        if pick < cumulative {
            return (item_id, count);
        }
    }
    let (mut item_id, mut count, mut _w, mut _r) = {
        let __seq = &(((recipe)
            .get("outcomes")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcomes")))
            .clone())
        .get((-1) as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone());
        (
            __seq.get(0).cloned().unwrap_or(serde_json::Value::Null),
            __seq.get(1).cloned().unwrap_or(serde_json::Value::Null),
            __seq.get(2).cloned().unwrap_or(serde_json::Value::Null),
            __seq.get(3).cloned().unwrap_or(serde_json::Value::Null),
        )
    };
    (__str_of(&(item_id)), (count).as_i64().unwrap())
}

pub fn consume_inputs(
    mut store: crate::core::general::items::items::ItemStore,
    user_id: String,
    item_a: String,
    item_b: String,
    now: Option<__XlateDatetime>,
) {
    if item_a == item_b {
        if store.count(user_id, item_a, now) < 2 {
            __xlate_raise(
                "ItemError",
                format!(
                    "{}",
                    format!(
                        "{}が2個必要です。",
                        __str_of(
                            &((crate::core::general::items::items::__data_ITEM_DEFS())
                                .get(item_a.as_str())
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", item_a.as_str())
                                ))
                                .clone())
                            .get("name")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                            .clone()
                        )
                    )
                ),
            );
        }
        store.remove(user_id, item_a, 2, now);
        return;
    }
    for item_id in {
        let __t = ((item_a, item_b));
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    } {
        if store.count(user_id, item_id, now) < 1 {
            __xlate_raise(
                "ItemError",
                format!(
                    "{}",
                    format!(
                        "{}が不足しています。",
                        __str_of(
                            &((crate::core::general::items::items::__data_ITEM_DEFS())
                                .get(item_id.as_str())
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", item_id.as_str())
                                ))
                                .clone())
                            .get("name")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                            .clone()
                        )
                    )
                ),
            );
        }
    }
    let mut removed: Vec<String> = Vec::<String>::new();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<()> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                for item_id in {
                    let __t = ((item_a, item_b));
                    vec![__t.0.clone(), __t.1.clone()].into_iter()
                } {
                    store.remove(user_id, item_id, 1, now);
                    removed.push(item_id.clone());
                }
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
                    if __xlate_exc_matches(&__exc, "ItemError") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> {
                                for item_id in removed {
                                    store.add(user_id, item_id, 1, (), now);
                                }
                                __xlate_raise(&__exc.kind, __exc.msg.clone());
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
            return;
        }
    }
}

pub fn execute_craft(
    mut store: crate::core::general::items::items::ItemStore,
    user_id: String,
    item_a: String,
    item_b: String,
    rng: Option<__XlateRandom>,
    now: Option<__XlateDatetime>,
    rare_boost: f64,
) -> Value {
    if __xlate_value_compare(
        "not-in",
        &serde_json::to_value(&(item_a)).unwrap(),
        &crate::core::general::items::items::__data_ITEM_DEFS(),
    ) || __xlate_value_compare(
        "not-in",
        &serde_json::to_value(&(item_b)).unwrap(),
        &crate::core::general::items::items::__data_ITEM_DEFS(),
    ) {
        __xlate_raise("ItemError", format!("{}", "そのアイテムは存在しません。"));
    }
    let mut recipe = find_recipe(item_a, item_b);
    if recipe.is_none() {
        __xlate_raise(
            "ItemError",
            format!("{}", "その組み合わせでは何も作れません。"),
        );
    }
    consume_inputs(store, user_id, item_a, item_b, now);
    let (mut item_id, mut count) = roll_outcome(
        &(recipe.clone().unwrap()),
        {
            let __v = (rng).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                __XlateRandom::new_unseeded()
            }
        },
        rare_boost,
    );
    store.add(user_id, item_id, count, (), now);
    let mut rare = {
        let __v = ((recipe.clone().unwrap())
            .get("outcomes")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcomes")))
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
    .any(|(row_item, _c, _w, row_rare)| row_item == item_id && row_rare);
    serde_json::Value::Object(
        vec![
            (
                ("inputs").to_string(),
                serde_json::to_value(&(recipe_key(item_a, item_b))).unwrap(),
            ),
            (
                ("item").to_string(),
                serde_json::to_value(&(item_id)).unwrap(),
            ),
            (
                ("count").to_string(),
                serde_json::to_value(&(count)).unwrap(),
            ),
            (("rare").to_string(), serde_json::to_value(&(rare)).unwrap()),
            (("recipe").to_string(), (recipe.clone().unwrap()).clone()),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _RECIPES_BY_KEY: HashMap<(String, String), Value> = __data_RECIPES().iter().map(|recipe| (todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature"), ((*recipe)).clone())).collect::<std::collections::HashMap<_, _>>();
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
