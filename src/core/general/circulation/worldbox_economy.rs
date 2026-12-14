//! AGO WORLD BOX の経済ブリッジ（Bot 側ワーカー）。
//!
//! Web は残高を直接触らない。Web が bot_kv の名前空間 ``worldbox_economy``
//! （キー = オプID）に積んだ経済オプを、このワーカーが既存の経済機構で
//! 適用して結果を同じレコードへ書き戻す
//! （設計: ago-coin-connection-design.md 案B）。
//!
//! - spend: wallet から require_funds で引き落とす。残高不足は failed。
//! - earn: EconomyPoolStore.pay_house で原資（プール→国庫、バンクロール上限）
//!   を確保できた分だけ wallet へ入金する。部分払い・ゼロ払いも done として
//!   実際に動いた額（appliedAmount）を記録する。入金に失敗したら
//!   refund_house で原資を戻して failed（新規発行はしない）。
//! - transfer: WalletCog._transfer_atomic（transfer_coins RPC）で送金し、
//!   RPC が使えない環境では WalletCog.pay と同じ二段フォールバック。
//! - steal: fromDiscordId（被害者）→ discordId（実行者）の移転。Web 側で
//!   検証・抽選・額の算出まで済んでいるため、ここでは被害者の現在残高を
//!   上限に min(amount, 残高) だけを二段フォールバックで移し、実際に
//!   動いた額を appliedAmount に記録する（残高0なら done で 0）。
//! - gamble: カジノの1プレイ（amount = ベット、payout = 確定配当の総額）。
//!   ベットを引き落としてから配当を払う原子的な適用で、引き落としが
//!   できなければ配当も払わない。配当の利益分（payout - ベット）は
//!   pay_house でバンクロールから確保できた分だけ払い（Plan A、
//!   Discord 側ギャンブルと同じ決済）、負け（payout = 0）のベットは
//!   add_loss で還流する（70% プール / 30% 国庫）。実際に払った総額を
//!   appliedAmount に記録する。prepaid = true のときはベットが spend
//!   オプで先払い済みなので引き落としを省き、配当の払いと負けの還流
//!   だけを行う（セッション型カジノの精算）。
//!
//! 冪等性: status が "pending" のものだけを拾い、適用前に claim
//! （トークン + 時刻）を書き込んで再読込で自分の claim か確認してから
//! 適用する。二重適用はしない。claim が古い（＝適用前に死んだ）オプは
//! 再び拾える。失敗は status=failed + error コードとして記録し、
//! ループ自体は決して落とさない。接続エラーは警告1行（traceback なし）。
//!
//! さらに適用台帳（bot_kv 名前空間 ``worldbox_economy_applied``、
//! キー = オプID）で「財布への適用そのもの」を冪等化する。適用前に
//! ``applying`` を書き、適用が終わったら ``applied`` + 適用額を書く。
//! 結果の書き戻しが失敗して同じオプが再処理されても、台帳が
//! ``applied`` なら適用をスキップして結果だけ書き直す。台帳が
//! ``applying`` のまま（適用の成否が曖昧）なら再適用せず
//! failed=apply_uncertain として安全側に倒す。残高不足等の確定失敗は
//! 台帳も ``failed`` で終端化し、再処理で apply_uncertain に化けない
//! ようにする。台帳は終端オプの間引きのタイミングで一緒に消す。
//!
//! このモジュールは discord / config / economy_helpers を import しない。
//! kv・wallet・原資ストア・履歴記録は CirculationCog から差し込む
//! （テストはフェイクで差し替える）。

use std::collections::HashMap;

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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import json (mapped)

// import logging (mapped)

// import time (mapped)

// import uuid (mapped)

// typing import (Any, Awaitable, Callable, Optional) (erased)

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.circulation.worldbox_economy"))
}

pub const NAMESPACE: &str = "worldbox_economy";

pub const METRICS_NAMESPACE: &str = "worldbox_metrics_econ";

pub const APPLIED_NAMESPACE: &str = "worldbox_economy_applied";

pub fn apply_metric(record: &Value, op: &Value, applied: i64, bankroll: Option<i64>) -> Value {
    let mut out: Value = serde_json::Value::Object(
        vec![
            (
                ("earn").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (
                ("spend").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (
                ("bankroll").to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    if (record.is_object()) {
        if ({
            let __v = &(__get(&record, "bankroll"));
            ((__v.is_boolean() || __v.is_i64() || __v.is_u64()) || __v.is_f64())
        }) {
            out["bankroll"] = serde_json::to_value(
                &(__xlate_val_to_i64(
                    &(record)
                        .get("bankroll")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "bankroll")))
                        .clone(),
                )),
            )
            .unwrap();
        }
        if ({
            let __v = &(__get(&record, "earn"));
            (__v.is_object())
        }) {
            out["earn"] = serde_json::to_value(
                &((record)
                    .get("earn")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
                    .clone()
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<(String, serde_json::Value)>>()
                    .iter()
                    .filter_map(|__comp_item| {
                        let (k, v) = __comp_item.clone();
                        if ((v.is_boolean() || v.is_i64() || v.is_u64()) || v.is_f64()) {
                            Some((format!("{}", k), __xlate_val_to_i64(&v)))
                        } else {
                            None
                        }
                    })
                    .collect::<std::collections::HashMap<_, _>>()),
            )
            .unwrap();
        }
        if ({
            let __v = &(__get(&record, "spend"));
            (__v.is_object())
        }) {
            out["spend"] = serde_json::to_value(
                &((record)
                    .get("spend")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
                    .clone()
                    .as_object()
                    .unwrap()
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<(String, serde_json::Value)>>()
                    .iter()
                    .filter_map(|__comp_item| {
                        let (k, v) = __comp_item.clone();
                        if ((v.is_boolean() || v.is_i64() || v.is_u64()) || v.is_f64()) {
                            Some((format!("{}", k), __xlate_val_to_i64(&v)))
                        } else {
                            None
                        }
                    })
                    .collect::<std::collections::HashMap<_, _>>()),
            )
            .unwrap();
        }
    }
    let mut kind = __get(&op, "kind");
    let mut reason = __str_of(&{
        let __v = (__get(&op, "reason")).clone();
        if __truthy(&(__v)) {
            (__v).clone()
        } else {
            serde_json::Value::String(("unknown").to_string())
        }
    });
    if __xlate_value_compare(
        "==",
        &(kind).clone(),
        &serde_json::to_value(&("earn")).unwrap(),
    ) {
        (out)
            .get("earn")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
            .clone()[reason] = serde_json::to_value(
            &(__xlate_value_binop(
                "+",
                &__get_or(
                    &(out)
                        .get("earn")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
                        .clone(),
                    &reason,
                    serde_json::to_value(&(0)).unwrap(),
                ),
                &serde_json::to_value(&((applied) as i64)).unwrap(),
            )),
        )
        .unwrap();
    } else if __xlate_value_compare(
        "==",
        &(kind).clone(),
        &serde_json::to_value(&("spend")).unwrap(),
    ) {
        (out)
            .get("spend")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
            .clone()[reason] = serde_json::to_value(
            &(__xlate_value_binop(
                "+",
                &__get_or(
                    &(out)
                        .get("spend")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
                        .clone(),
                    &reason,
                    serde_json::to_value(&(0)).unwrap(),
                ),
                &serde_json::to_value(&((applied) as i64)).unwrap(),
            )),
        )
        .unwrap();
    } else if __xlate_value_compare(
        "==",
        &(kind).clone(),
        &serde_json::to_value(&("gamble")).unwrap(),
    ) {
        (out)
            .get("spend")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
            .clone()["casino_bet"] = serde_json::to_value(
            &(__xlate_value_binop(
                "+",
                &__get_or(
                    &(out)
                        .get("spend")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "spend")))
                        .clone(),
                    "casino_bet",
                    serde_json::to_value(&(0)).unwrap(),
                ),
                &serde_json::to_value(
                    &(__xlate_val_to_i64(&{
                        let __v = (__get(&op, "amount")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::to_value(&(0)).unwrap()
                        }
                    })),
                )
                .unwrap(),
            )),
        )
        .unwrap();
        (out)
            .get("earn")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
            .clone()["casino_payout"] = serde_json::to_value(
            &(__xlate_value_binop(
                "+",
                &__get_or(
                    &(out)
                        .get("earn")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "earn")))
                        .clone(),
                    "casino_payout",
                    serde_json::to_value(&(0)).unwrap(),
                ),
                &serde_json::to_value(&((applied) as i64)).unwrap(),
            )),
        )
        .unwrap();
    }
    if bankroll.is_some() {
        out["bankroll"] = serde_json::to_value(&((bankroll.unwrap()) as i64)).unwrap();
    }
    out
}

pub const WORLDBOX_ID: &str = "WORLD_BOX";

pub fn __data_EARN_REASONS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "harvest".to_string(),
            "guild_shop_sale".to_string(),
            "arena_prize".to_string(),
            "arena_pvp_prize".to_string(),
            "arena_pvp_fee_refund".to_string(),
            "arena_tournament_prize".to_string(),
            "arena_tournament_refund".to_string(),
            "casino_tournament_prize".to_string(),
            "casino_tournament_refund".to_string(),
            "shop_sale".to_string(),
            "guild_request_reward".to_string(),
            "guild_request_refund".to_string(),
            "ruins_complete".to_string(),
            "dungeon_clear".to_string(),
            "nation_treasury_withdraw".to_string(),
            "token_sell".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_GAMBLE_REASONS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "casino_slot".to_string(),
            "casino_roulette".to_string(),
            "casino_dice".to_string(),
            "casino_slot7".to_string(),
            "casino_blackjack".to_string(),
            "casino_double".to_string(),
            "horse_racing".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub fn __data_OP_KINDS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "spend".to_string(),
            "earn".to_string(),
            "transfer".to_string(),
            "steal".to_string(),
            "gamble".to_string(),
        ])
        .iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
    })
}

pub const AMOUNT_MIN: i64 = 1;

pub const AMOUNT_MAX: i64 = 1000000;

pub const PAYOUT_MAX: i64 = 300000000;

pub const REASON_MAX: i64 = 40;

pub const POLL_SECONDS: f64 = 1.0;

pub const FULL_SCAN_INTERVAL_MS: i64 = 600000;

pub const PRUNE_KEEP_TERMINAL: i64 = 1000;

pub const METRIC_FLUSH_OPS: i64 = 20;

pub const METRIC_FLUSH_SECONDS: f64 = 10.0;

pub const POLL_BUSY_SECONDS: f64 = 0.4;

pub const MAX_BATCH: i64 = 100;

pub const CLAIM_STALE_SECONDS: f64 = 90.0;

pub fn __data_RPC_FALLBACK_CODES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from(["RPC_NOT_ALLOWED".to_string(), "42883".to_string()])
            .iter()
            .cloned()
            .collect::<std::collections::HashSet<_>>()
    })
}

pub fn _now_ms() -> i64 {
    ((std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs_f64()
        * 1000.0) as i64)
}

pub fn _is_discord_id(value: &Value) -> bool {
    (value.is_string())
        && (!value.as_str().unwrap().to_string().is_empty()
            && value
                .as_str()
                .unwrap()
                .to_string()
                .chars()
                .all(|__c| __c.is_numeric()))
        && {
            let __cmp_0 = ((value.as_str().unwrap().to_string()).chars().count() as i64);
            (5 <= __cmp_0) && (__cmp_0 <= 25)
        }
}

pub fn parse_op(raw: &Value) -> Option<Value> {
    let mut value = raw;
    if (value.is_string()) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_2: Option<Option<Value>> = None;
            let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_1 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                || -> Option<Option<Value>> {
                    value = serde_json::from_str::<serde_json::Value>(
                        &value.as_str().unwrap().to_string(),
                    )
                    .unwrap();
                    None
                },
            ));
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
                        if __xlate_exc_matches(&__exc, "ValueError|TypeError") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<Option<Value>> {
                                    return Some({ None });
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
    if !(value.is_object()) {
        return { None };
    }
    let mut op_id = __get(&value, "id");
    let mut kind = __get(&value, "kind");
    let mut discord_id = __get(&value, "discordId");
    let mut amount = __get(&value, "amount");
    let mut reason = __get(&value, "reason");
    let mut created_at = __get(&value, "createdAt");
    if !(op_id.is_string()) || !(!(op_id.as_str().unwrap().to_string()).is_empty()) {
        return { None };
    }
    if !__data_OP_KINDS().contains(&kind) {
        return { None };
    }
    if !(_is_discord_id(discord_id)) {
        return { None };
    }
    if (amount.is_boolean()) || !(amount.is_boolean() || amount.is_i64() || amount.is_u64()) {
        return { None };
    }
    if !({
        let __cmp_5 = {
            let __v = &(amount);
            if let Some(__b) = __v.as_bool() {
                __b as i64
            } else {
                __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
            }
        };
        (AMOUNT_MIN <= __cmp_5) && (__cmp_5 <= AMOUNT_MAX)
    }) {
        return { None };
    }
    if !(reason.is_string())
        || !({
            let __cmp_6 = ((reason.as_str().unwrap().to_string().trim().to_string())
                .chars()
                .count() as i64);
            (1 <= __cmp_6) && (__cmp_6 <= REASON_MAX)
        })
    {
        return { None };
    }
    if (created_at.is_boolean())
        || !((created_at.is_boolean() || created_at.is_i64() || created_at.is_u64())
            || created_at.is_f64())
    {
        return { None };
    }
    let mut op: Value = serde_json::Value::Object(
        vec![
            (
                ("id").to_string(),
                serde_json::to_value(&(op_id.as_str().unwrap().to_string())).unwrap(),
            ),
            (("kind").to_string(), (kind).clone()),
            (
                ("userKey").to_string(),
                (if ({
                    let __v = &(__get(&value, "userKey"));
                    (__v.is_string())
                }) {
                    (__get(&value, "userKey")).clone()
                } else {
                    serde_json::Value::String(("").to_string())
                })
                .clone(),
            ),
            (("discordId").to_string(), (discord_id).clone()),
            (
                ("amount").to_string(),
                serde_json::to_value(
                    &({
                        let __v = &(amount);
                        if let Some(__b) = __v.as_bool() {
                            __b as i64
                        } else {
                            __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                        }
                    }),
                )
                .unwrap(),
            ),
            (
                ("reason").to_string(),
                serde_json::to_value(&(reason.as_str().unwrap().to_string().trim().to_string()))
                    .unwrap(),
            ),
            (("status").to_string(), (__get(&value, "status")).clone()),
            (
                ("createdAt").to_string(),
                serde_json::to_value(&(__xlate_val_to_i64(created_at))).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    if __xlate_value_compare(
        "==",
        &(kind).clone(),
        &serde_json::to_value(&("transfer")).unwrap(),
    ) {
        let mut to_id = __get(&value, "toDiscordId");
        if !(_is_discord_id(to_id))
            || __xlate_value_compare("==", &(to_id).clone(), &(discord_id).clone())
        {
            return { None };
        }
        op["toDiscordId"] = serde_json::to_value(&(to_id)).unwrap();
    }
    if __xlate_value_compare(
        "==",
        &(kind).clone(),
        &serde_json::to_value(&("steal")).unwrap(),
    ) {
        let mut from_id = __get(&value, "fromDiscordId");
        if !(_is_discord_id(from_id))
            || __xlate_value_compare("==", &(from_id).clone(), &(discord_id).clone())
        {
            return { None };
        }
        op["fromDiscordId"] = serde_json::to_value(&(from_id)).unwrap();
    }
    if __xlate_value_compare(
        "==",
        &(kind).clone(),
        &serde_json::to_value(&("gamble")).unwrap(),
    ) {
        let mut payout = __get(&value, "payout");
        if (payout.is_boolean()) || !(payout.is_boolean() || payout.is_i64() || payout.is_u64()) {
            return { None };
        }
        if !({
            let __cmp_7 = {
                let __v = &(payout);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            };
            (0 <= __cmp_7) && (__cmp_7 <= PAYOUT_MAX)
        }) {
            return { None };
        }
        op["payout"] = serde_json::to_value(
            &({
                let __v = &(payout);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            }),
        )
        .unwrap();
        if __xlate_value_compare(
            "is",
            &(__get(&value, "prepaid")).clone(),
            &serde_json::to_value(&(true)).unwrap(),
        ) {
            op["prepaid"] = serde_json::to_value(&(true)).unwrap();
        }
    }
    Some(op)
}

pub fn select_pending(records: &Value, now_ms: i64, limit: i64) -> Vec<(String, Value)> {
    let mut candidates: Vec<(String, Value, i64)> = Vec::<(String, Value, i64)>::new();
    for (key, raw) in records.as_object().unwrap().iter() {
        let mut value = raw;
        if (value.is_string()) {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_9: Option<Vec<(String, Value)>> = None;
                let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<Vec<(String, Value)>> {
                        value = serde_json::from_str::<serde_json::Value>(
                            &value.as_str().unwrap().to_string(),
                        )
                        .unwrap();
                        None
                    },
                ));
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
                            if __xlate_exc_matches(&__exc, "ValueError|TypeError") {
                                let __h_res_11 =
                                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                        || -> Option<Vec<(String, Value)>> {
                                            value = {
                                                let _ = (());
                                                &serde_json::Value::Null
                                            };
                                            None
                                        },
                                    ));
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
        if !(value.is_object()) {
            candidates.push({
                let __t = ((key.to_string(), raw, 0));
                (__t.0, (__t.1).clone(), __t.2)
            });
            continue;
        }
        if __xlate_value_compare(
            "!=",
            &(__get(&value, "status")).clone(),
            &serde_json::to_value(&("pending")).unwrap(),
        ) {
            continue;
        }
        let mut claim = __get(&value, "claim");
        if (claim.is_object()) {
            let mut claimed_at = __get(&claim, "at");
            if ((claimed_at.is_boolean() || claimed_at.is_i64() || claimed_at.is_u64())
                || claimed_at.is_f64())
                && (now_ms - __xlate_val_to_i64(claimed_at) as f64) < CLAIM_STALE_SECONDS * 1000.0
            {
                continue;
            }
        }
        let mut created = __get(&value, "createdAt");
        let mut sort_key = if ((created.is_boolean() || created.is_i64() || created.is_u64())
            || created.is_f64())
            && !(created.is_boolean())
        {
            __xlate_val_to_i64(created)
        } else {
            0
        };
        candidates.push({
            let __t = ((key.to_string(), raw, sort_key));
            (__t.0, (__t.1).clone(), __t.2)
        });
    }
    candidates.sort_by_cached_key(|item| ((*item).2, (*item).0));
    __xlate_slice_vec(&candidates, None, Some(limit as i64), None)
        .iter()
        .filter_map(|__comp_item| {
            let (key, raw, _) = __comp_item.clone();
            Some((key, raw))
        })
        .collect::<Vec<_>>()
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct _OpFailed {
    pub message: String,
}
impl _OpFailed {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for _OpFailed {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

// UNIMPLEMENTED: class WorldBoxEconomyWorker: field `_wallet_provider` has no usable type annotation (from the __init__ parameter) (core/general/circulation/worldbox_economy.py:261:0)

pub fn next_poll_delay(handled: i64, previous: f64) -> f64 {
    if handled >= MAX_BATCH {
        return 0.0;
    }
    if handled > 0 {
        return POLL_BUSY_SECONDS;
    }
    (POLL_SECONDS).min((POLL_BUSY_SECONDS).max(previous * 2.0))
}

// UNIMPLEMENTED: class AdaptiveEconomyLoop: field `_before` has no usable type annotation (from the __init__ parameter) (core/general/circulation/worldbox_economy.py:876:0)

fn main() {}
