//! 背景透過・絵文字/スタンプ化（make_image ジャンルのアクション）。
//!
//! 処理はユーザーのブラウザ側で実行する（クライアントサイド処理）。
//! このモジュールが担うのは次の3つだけ:
//!
//! 1. 用途（絵文字用／スタンプ用）を選ぶ開始パネル（公開）。
//! 2. 署名付き一時リンクの発行。fastHTML と同じ方式で、BOT_API_KEY を
//!    HMAC 鍵にした署名付きトークン（TTL 60分）に、発行ユーザー・用途・
//!    発行元ギルド/チャンネル・ジョブID を包む。Web 側が同じ鍵で検証する。
//! 3. Web で処理された結果の受け取りと公開投稿。Web が bot_kv の
//!    ``bgcut_results`` 名前空間へ結果（base64＋メタ）を書き、Bot が
//!    30秒ポーリングで拾って発行元チャンネルへ投稿し、投稿後に消す。
//!
//! リンク自体は発行者本人だけに見せる（エフェメラル）。パネル側には
//! 「リンクを発行した」旨だけを公開表示し、存在感と秘匿を両立させる。

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
fn __pymod(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise("ZeroDivisionError", "integer modulo by zero".to_string());
    }
    let r = a % b;
    if r != 0 && ((r < 0) != (b < 0)) {
        r + b
    } else {
        r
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
        std::panic::set_hook(Box::new(move |info| {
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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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

// UNIMPLEMENTED: import `base64` has no Rust mapping (core/general/bg_cutout.py:20:0)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (core/general/bg_cutout.py:21:0)

// UNIMPLEMENTED: import `hmac` has no Rust mapping (core/general/bg_cutout.py:22:0)

// UNIMPLEMENTED: import `secrets` has no Rust mapping (core/general/bg_cutout.py:23:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/general/bg_cutout.py:25:0)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/bg_cutout.py:27:0)

// UNIMPLEMENTED: project import `core.support.storage` has unresolved symbol(s): KVStore (core/general/bg_cutout.py:28:0)

pub const BG_CUTOUT_COOLDOWN_SECONDS: f64 = 10.0;

pub const BG_CUTOUT_POLL_SECONDS: f64 = 30.0;

pub const BG_CUTOUT_RESULTS_NAMESPACE: &str = "bgcut_results";

pub const BG_CUTOUT_TOKEN_VERSION: &str = "v1";

pub const BG_CUTOUT_PURPOSES: &[(&str, &str)] = &[
    ("emoji", "絵文字用（256KB以下・最大128×128）"),
    ("sticker", "スタンプ用（512KB以下・320×320）"),
];

// UNIMPLEMENTED: return type of `_get_results_kv` cannot be determined uniquely from its return statements (core/general/bg_cutout.py:49:0)

// UNIMPLEMENTED: function `set_kv_factory` has unannotated parameter(s): factory (core/general/bg_cutout.py:55:0)

pub fn _fmt_bytes(n: i64) -> String {
    if n >= 1024 * 1024 {
        return format!(
            "{} MB",
            __xlate_pyformat_f64(__truediv((n as f64), (1024 * 1024 as f64)), ".1f")
        );
    }
    if n >= 10 * 1024 {
        return format!(
            "{} KB",
            __xlate_pyformat_f64(__truediv((n as f64), 1024.0), ".0f")
        );
    }
    format!(
        "{} KB",
        __xlate_pyformat_f64(__truediv((n as f64), 1024.0), ".1f")
    )
}

// UNIMPLEMENTED: function `bgcut_result_text` has unannotated parameter(s): meta (core/general/bg_cutout.py:69:0)

pub fn _b64url_encode(raw: Vec<u8>) -> String {
    base64
        .urlsafe_b64encode(raw)
        .rstrip(vec![61u8])
        .decode("ascii")
}

pub fn _b64url_decode(text: String) -> Vec<u8> {
    base64.urlsafe_b64decode(format!(
        "{}{}",
        text,
        "=" * __pymod(-((text).chars().count() as i64), 4)
    ))
}

pub fn _bgcut_signing_key() -> Option<Vec<u8>> {
    let mut key = {
        let __v = (std::env::var(&"BOT_API_KEY").ok()).clone();
        if __v.is_some() {
            __v
        } else {
            ""
        }
    }
    .strip();
    Some(if key { key.encode("utf-8") } else { () })
}

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/bg_cutout.py:102:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/bg_cutout.py:134:0)

pub fn bgcut_public_url(token: String) -> String {
    format!("{}/bgcut/{}", BG_CUTOUT_PUBLIC_BASE, token)
}

pub const _RESULT_INT_FIELDS: (&str, &str, &str, &str, &str, &str, &str, &str) = (
    "user_id",
    "channel_id",
    "width",
    "height",
    "out_bytes",
    "in_bytes",
    "in_width",
    "in_height",
);

// UNIMPLEMENTED: function `_result_record_ok` has unannotated parameter(s): record (core/general/bg_cutout.py:180:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/bg_cutout.py:203:0)

// UNIMPLEMENTED: class BgCutoutStartView: inheritance from discord.ui.View is not supported in v1 (core/general/bg_cutout.py:228:0)

// UNIMPLEMENTED: class BgCutoutLinkView: inheritance from discord.ui.View is not supported in v1 (core/general/bg_cutout.py:254:0)

pub struct BgCutoutMixin {}
impl BgCutoutMixin {
    // UNIMPLEMENTED: function `_bgcut_start` has unannotated parameter(s): interaction (core/general/bg_cutout.py:269:4)
    // UNIMPLEMENTED: function `_bgcut_choose` has unannotated parameter(s): interaction (core/general/bg_cutout.py:292:4)
    // UNIMPLEMENTED: decorator `@tasks.loop(seconds=BG_CUTOUT_POLL_SECONDS)` is unsupported by default (core/general/bg_cutout.py:337:4)
    pub async fn _bgcut_result_poll(&self) {
        // UNIMPLEMENTED: `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) (core/general/bg_cutout.py:338:8)
    }
    // UNIMPLEMENTED: decorator `@_bgcut_result_poll.before_loop` is unsupported by default (core/general/bg_cutout.py:344:4)
    pub async fn _bgcut_result_poll_before(&self) {
        (self.bot.wait_until_ready()).await;
    }
    // UNIMPLEMENTED: return type of `_bgcut_result_channel` cannot be determined uniquely from its return statements (core/general/bg_cutout.py:347:4)
    // UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/general/bg_cutout.py:359:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut BG_CUTOUT_TTL_SECONDS = 60 * 60;
        let mut BG_CUTOUT_RESULT_TTL_SECONDS = (BG_CUTOUT_TTL_SECONDS as f64) + 300.0;
        let mut BG_CUTOUT_PUBLIC_BASE = {
            let __v = (std::env::var(&"BGCUT_PUBLIC_BASE_URL").ok()).clone();
            if __v.is_some() {
                __v
            } else {
                "https://agobot.app"
            }
        }
        .rstrip("/");
        let mut _kv_factory = ();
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
