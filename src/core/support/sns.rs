//! SNS新着通知 (X / YouTube / GitHub / 汎用RSS) の取得・UI。元 cogs/support.py から分割。

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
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
fn __xlate_bytes_hex(__b: &[u8]) -> String {
    __b.iter().map(|__c| format!("{:02x}", __c)).collect()
}
fn __xlate_bytes_decode(__b: &[u8]) -> String {
    match std::str::from_utf8(__b) {
        Ok(__s) => __s.to_string(),
        Err(__e) => __xlate_raise(
            "UnicodeDecodeError",
            format!("'utf-8' codec can't decode bytes: {}", __e),
        ),
    }
}
fn __xlate_bytes_decode_replace(__b: &[u8]) -> String {
    String::from_utf8_lossy(__b).into_owned()
}
fn __xlate_bytes_decode_ignore(__b: &[u8]) -> String {
    let mut __out = String::new();
    let mut __rest = __b;
    loop {
        match std::str::from_utf8(__rest) {
            Ok(__s) => {
                __out.push_str(__s);
                return __out;
            }
            Err(__e) => {
                let __valid = __e.valid_up_to();
                __out.push_str(unsafe { std::str::from_utf8_unchecked(&__rest[..__valid]) });
                let __skip = __e.error_len().unwrap_or(__rest.len() - __valid);
                __rest = &__rest[__valid + __skip..];
            }
        }
    }
}
fn __xlate_bytes_pad(__b: &[u8], __width: i64, __fill: &[u8], __mode: &str) -> Vec<u8> {
    let __fill_b = __fill.first().copied().unwrap_or(b' ');
    if __width <= __b.len() as i64 {
        return __b.to_vec();
    }
    let __pad = (__width - __b.len() as i64) as usize;
    match __mode {
        "ljust" => {
            let mut __out = __b.to_vec();
            __out.extend(std::iter::repeat(__fill_b).take(__pad));
            __out
        }
        "rjust" => {
            let mut __out: Vec<u8> = std::iter::repeat(__fill_b).take(__pad).collect();
            __out.extend_from_slice(__b);
            __out
        }
        "zfill" => {
            let __sign_len = if __b.first().is_some_and(|__c| *__c == b'+' || *__c == b'-') {
                1
            } else {
                0
            };
            let mut __out = __b[..__sign_len].to_vec();
            __out.extend(std::iter::repeat(b'0').take(__pad));
            __out.extend_from_slice(&__b[__sign_len..]);
            __out
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let mut __out: Vec<u8> = std::iter::repeat(__fill_b).take(__left).collect();
            __out.extend_from_slice(__b);
            __out.extend(std::iter::repeat(__fill_b).take(__pad - __left));
            __out
        }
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

pub use crate::core::support::common::*;

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): _html, _support_int (core/support/sns.py:6:0)

pub use crate::core::support::emojis::FAILED;

pub use crate::core::support::messages::SETTINGS_UPDATE_FAILED;

pub const SNS_SECTION: &str = "sns_notify";

pub const SNS_MAX_SUBS: i64 = 10;

pub const SNS_MAX_SEEN: i64 = 100;

pub const SNS_MAX_SEND_PER_CYCLE: i64 = 5;

pub fn _sns_env_int(name: String, default: i64, minimum: i64) -> i64 {
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<i64> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<i64> {
                return Some(std::cmp::max(
                    minimum,
                    ({
                        let __v = (std::env::var(&name).unwrap_or_else(|_| "".to_string())).clone();
                        if !(__v).is_empty() {
                            serde_json::to_value(&(__v)).unwrap()
                        } else {
                            serde_json::to_value(&(default)).unwrap()
                        }
                    } as i64),
                ));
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
                            || -> Option<i64> {
                                return Some(default);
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
    unreachable!();
}

pub const SNS_USER_AGENT: &str = "Mozilla/5.0 (X11; Linux aarch64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/124.0 Safari/537.36";

pub const SNS_PLATFORMS: &[(&str, &[(&str, &str)])] = &[
    (
        "youtube",
        &[
            ("label", "YouTube"),
            ("emoji", "▶️"),
            ("color", 16711680),
            ("noun", "動画"),
            ("open", "YouTubeで開く"),
        ],
    ),
    (
        "x",
        &[
            ("label", "X"),
            ("emoji", "𝕏"),
            ("color", 16777215),
            ("noun", "ポスト"),
            ("open", "Xで開く"),
        ],
    ),
    (
        "github",
        &[
            ("label", "GitHub"),
            ("emoji", "🐙"),
            ("color", 2369839),
            ("noun", "更新"),
            ("open", "GitHubで開く"),
        ],
    ),
    (
        "rss",
        &[
            ("label", "RSS"),
            ("emoji", "📰"),
            ("color", 15885602),
            ("noun", "記事"),
            ("open", "記事を開く"),
        ],
    ),
];

pub const _SNS_NS: &[(&str, &str)] = &[
    ("a", "http://www.w3.org/2005/Atom"),
    ("yt", "http://www.youtube.com/xml/schemas/2015"),
    ("media", "http://search.yahoo.com/mrss/"),
];

pub fn __data__YT_ID_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"UC[0-9A-Za-z_-]{22}"))
}

pub fn __data__X_USER_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"[A-Za-z0-9_]{1,15}"))
}

pub fn __data__GH_OWNER_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"[A-Za-z0-9](?:[A-Za-z0-9-]{0,37}[A-Za-z0-9])?"))
}

pub fn __data__GH_REPO_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"[A-Za-z0-9._-]{1,100}"))
}

pub const SNS_GITHUB_KINDS: &[(&str, &str)] =
    &[("prs", "PR"), ("issues", "Issue"), ("commits", "コミット")];

// UNIMPLEMENTED: function default_github_options: return type annotation has no Rust equivalent in v1 (core/support/sns.py:50:0)

// UNIMPLEMENTED: function `normalize_github_options` has unannotated parameter(s): raw (core/support/sns.py:54:0)

pub fn parse_github_repo(raw: String) -> String {
    let mut text = {
        let __v = (raw).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    }
    .trim()
    .to_string();
    let mut r#match = re.r#match(
        "^(?:https?://)?(?:www\\.)?github\\.com/([^/\\s]+)/([^/\\s#?]+)(?:[/?#].*)?$",
        text,
        re.I,
    );
    if (r#match).as_ref().is_some_and(|__x| true) {
        let (mut owner, mut repo) = (
            r#match.clone().unwrap().group(1),
            r#match.clone().unwrap().group(2),
        );
    } else {
        let mut parts = text
            .split(&"/")
            .map(|__s| __s.to_string())
            .collect::<Vec<String>>();
        if ((parts).len() as i64) != 2 {
            __xlate_raise(
                "SnsError|Exception|Exception",
                format!(
                    "{}",
                    "リポジトリを owner/repo の形式か、GitHubのリポジトリURLで入力してください。"
                ),
            );
        }
        let (mut owner, mut repo) = parts;
    }
    let mut repo = repo.removesuffix(".git");
    if !((__data__GH_OWNER_RE().fullmatch(&owner))
        .as_ref()
        .is_some_and(|__x| true))
        || !((__data__GH_REPO_RE().fullmatch(&repo))
            .as_ref()
            .is_some_and(|__x| true))
        || std::collections::HashSet::from([".".to_string(), "..".to_string()]).contains(&repo)
    {
        __xlate_raise(
            "SnsError|Exception|Exception",
            format!(
                "{}",
                "リポジトリ名の形式が正しくありません（例: deshihito/BOT）。"
            ),
        );
    }
    format!("{}/{}", owner, repo)
}

// UNIMPLEMENTED: function `github_items_from_pulls` has unannotated parameter(s): pulls (core/support/sns.py:85:0)

// UNIMPLEMENTED: function `github_items_from_issues` has unannotated parameter(s): issues (core/support/sns.py:105:0)

// UNIMPLEMENTED: function `github_items_from_commits` has unannotated parameter(s): commits (core/support/sns.py:125:0)

pub fn _sns_github_token() -> String {
    {
        let __v = (std::env::var(&"GITHUB_TOKEN").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            {
                let __v = (std::env::var(&"GH_TOKEN").ok()).clone();
                if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                    __v.unwrap()
                } else {
                    "".to_string()
                }
            }
        }
    }
    .trim()
    .to_string()
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct SnsError {
    pub message: String,
}
impl SnsError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for SnsError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct SnsMedia {
    pub kind: String,
    pub url: String,
    pub thumbnail: Option<String>,
}
impl std::fmt::Display for SnsMedia {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "SnsMedia(")?;
        write!(
            __f,
            "kind='{}'",
            self.kind.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "url='{}'",
            self.url.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "thumbnail={:?}", self.thumbnail)?;
        write!(__f, ")")
    }
}
impl SnsMedia {
    pub fn __xlate_placeholder() -> Self {
        Self {
            kind: String::new(),
            url: String::new(),
            thumbnail: None,
        }
    }
    pub fn new(kind: String, url: String, thumbnail: Option<String>) -> Self {
        Self {
            kind,
            url,
            thumbnail,
        }
    }
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct SnsItem {
    pub id: String,
    pub title: String,
    pub url: String,
    pub author: String,
    pub published: Option<String>,
    pub thumbnail: Option<String>,
    pub live: bool,
    pub views: Option<i64>,
    pub likes: Option<i64>,
    pub reposts: Option<i64>,
    pub media: Vec<SnsMedia>,
}
impl std::fmt::Display for SnsItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "SnsItem(")?;
        write!(
            __f,
            "id='{}'",
            self.id.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "title='{}'",
            self.title.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "url='{}'",
            self.url.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "author='{}'",
            self.author.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "published={:?}", self.published)?;
        write!(__f, ", ")?;
        write!(__f, "thumbnail={:?}", self.thumbnail)?;
        write!(__f, ", ")?;
        write!(__f, "live={}", if self.live { "True" } else { "False" })?;
        write!(__f, ", ")?;
        write!(__f, "views={:?}", self.views)?;
        write!(__f, ", ")?;
        write!(__f, "likes={:?}", self.likes)?;
        write!(__f, ", ")?;
        write!(__f, "reposts={:?}", self.reposts)?;
        write!(__f, ", ")?;
        write!(__f, "media={:?}", self.media)?;
        write!(__f, ")")
    }
}
impl SnsItem {
    pub fn __xlate_placeholder() -> Self {
        Self {
            id: String::new(),
            title: String::new(),
            url: String::new(),
            author: String::new(),
            published: None,
            thumbnail: None,
            live: false,
            views: None,
            likes: None,
            reposts: None,
            media: Vec::new(),
        }
    }
    pub fn new(
        id: String,
        title: String,
        url: String,
        author: String,
        published: Option<String>,
        thumbnail: Option<String>,
        live: bool,
        views: Option<i64>,
        likes: Option<i64>,
        reposts: Option<i64>,
        media: Vec<SnsMedia>,
    ) -> Self {
        Self {
            id,
            title,
            url,
            author,
            published,
            thumbnail,
            live,
            views,
            likes,
            reposts,
            media,
        }
    }
}

pub fn _sns_text(value: Option<String>) -> String {
    let mut text = __XlatePattern::new(&"<br\\s*/?>").sub(&"\n", &{
        let __v = (value).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            "".to_string()
        }
    });
    text = __XlatePattern::new(&"<[^>]+>").sub(&"", &text);
    _html.unescape(text).strip()
}

pub fn sns_epoch(value: Option<String>) -> Option<i64> {
    if !((value).as_ref().is_some_and(|__x| !__x.is_empty())) {
        return { None };
    }
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (parsed) escape into enclosing scope (core/support/sns.py:194:4)
    if parsed.tzinfo.is_none() {
        let mut parsed = parsed.replace();
    }
    Some((parsed.timestamp() as i64))
}

pub fn parse_youtube_feed(data: Vec<u8>) -> (String, Vec<SnsItem>) {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (root) escape into enclosing scope (core/support/sns.py:207:4)
    let mut name = root.findtext("a:author/a:name") || root.findtext("a:title").strip();
    let mut items: Vec<SnsItem> = Vec::<SnsItem>::new();
    for entry in root.findall("a:entry", _SNS_NS) {
        let mut video_id = entry.findtext("yt:videoId") || !("").is_empty().strip();
        if !(video_id) {
            continue;
        }
        let mut link = entry.find("a:link[@rel='alternate']", _SNS_NS);
        let mut thumb = entry.find("media:group/media:thumbnail", _SNS_NS);
        let mut thumb_url = if thumb.is_some() {
            thumb.get("url")
        } else {
            ()
        } || !("").is_empty();
        let mut star = entry.find("media:group/media:community/media:starRating", _SNS_NS);
        let mut is_live = thumb_url.contains(&"_live") || star.is_none();
        items.push(SnsItem::new(
            video_id,
            entry.findtext("a:title") || !("").is_empty().strip(),
            if link.is_some() { link.get("href") } else { () }
                || !(format!("https://www.youtube.com/watch?v={}", video_id)).is_empty(),
            name,
            entry.findtext("a:published"),
            thumb_url || !(format!("https://i.ytimg.com/vi/{}/hqdefault.jpg", video_id)).is_empty(),
            is_live,
            { None },
            { None },
            { None },
            (),
        ));
    }
    (name, items)
}

pub fn sns_youtube_kind_allowed(item: SnsItem, settings: &Value) -> bool {
    if item.live {
        return __truthy(
            &(__get_or(
                &settings,
                "live_enabled",
                serde_json::to_value(&(true)).unwrap(),
            )),
        );
    }
    __truthy(
        &(__get_or(
            &settings,
            "uploads_enabled",
            serde_json::to_value(&(true)).unwrap(),
        )),
    )
}

pub fn parse_rss_feed(data: Vec<u8>) -> (String, Vec<SnsItem>) {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (root) escape into enclosing scope (core/support/sns.py:250:4)
    let mut channel_title = _sns_text(root.findtext("channel/title"));
    let mut items: Vec<SnsItem> = Vec::<SnsItem>::new();
    for node in root.iter("item") {
        let mut link = node.findtext("link") || !("").is_empty().strip();
        let mut guid = node.findtext("guid") || link.strip();
        let mut r#match = {
            let __v = (__XlatePattern::new(&"/status/(\\d+)").search(&link)).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                Some(__v.unwrap())
            } else {
                __XlatePattern::new(&"/status/(\\d+)").search(&guid)
            }
        };
        let mut item_id = if (r#match).as_ref().is_some_and(|__x| true) {
            r#match.clone().unwrap().group(1)
        } else {
            guid
        };
        if !(item_id) {
            continue;
        }
        let mut text = {
            let __v = (_sns_text(node.findtext("description"))).clone();
            if !(__v).is_empty() {
                __v
            } else {
                _sns_text(node.findtext("title"))
            }
        };
        items.push(SnsItem::new(
            item_id,
            text,
            link,
            channel_title,
            node.findtext("pubDate"),
            { None },
            false,
            { None },
            { None },
            { None },
            (),
        ));
    }
    (channel_title, items)
}

pub fn normalize_rss_url(raw: String) -> String {
    let mut text = {
        let __v = (raw).clone();
        if !(__v).is_empty() {
            __v
        } else {
            "".to_string()
        }
    }
    .trim()
    .to_string();
    if ((text).chars().count() as i64) > 500 {
        __xlate_raise(
            "SnsError|Exception|Exception",
            format!("{}", "URLが長すぎます。"),
        );
    }
    let mut parsed = urlparse(text);
    if !("http".to_string(), "https".to_string()).contains(&parsed.scheme) || !(parsed.hostname) {
        __xlate_raise(
            "SnsError|Exception|Exception",
            format!("{}", "フィードのURL (http/https) を入力してください。"),
        );
    }
    text
}

pub fn parse_generic_feed(data: Vec<u8>) -> (String, Vec<SnsItem>) {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (root) escape into enclosing scope (core/support/sns.py:290:4)
    if root.tag.endswith("}feed") || root.tag == "feed" {
        let mut title = root.findtext("a:title") || !("").is_empty().strip();
        let mut items: Vec<SnsItem> = Vec::<SnsItem>::new();
        for entry in root.findall("a:entry", _SNS_NS) {
            let mut link_el = entry.find("a:link[@rel='alternate']", _SNS_NS);
            if link_el.is_none() {
                link_el = entry.find("a:link", _SNS_NS);
            }
            let mut link = if link_el.is_some() {
                link_el.get("href")
            } else {
                ""
            } || !("").is_empty();
            let mut item_id = entry.findtext("a:id") || link.strip();
            if !(item_id) {
                continue;
            }
            items.push(SnsItem::new(todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"), { let __v = (__xlate_slice_str(&_sns_text(entry.findtext("a:title")), None, Some(300 as i64), None)).clone(); if !(__v).is_empty() { __v } else { __xlate_slice_str(&_sns_text(entry.findtext("a:summary")), None, Some(300 as i64), None) } }, link, title, entry.findtext("a:published") || entry.findtext("a:updated"), { None }, false, { None }, { None }, { None }, ()));
        }
        return (title, items);
    }
    let mut channel_title = _sns_text(root.findtext("channel/title"));
    let mut items: Vec<SnsItem> = Vec::new();
    for node in root.iter("item") {
        let mut link = node.findtext("link") || !("").is_empty().strip();
        let mut guid = node.findtext("guid") || link.strip();
        if !(guid) {
            continue;
        }
        let mut item_title = {
            let __v = (_sns_text(node.findtext("title"))).clone();
            if !(__v).is_empty() {
                __v
            } else {
                _sns_text(node.findtext("description"))
            }
        };
        items.push(SnsItem::new(todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported"), __xlate_slice_str(&item_title, None, Some(300 as i64), None), link, channel_title, node.findtext("pubDate"), { None }, false, { None }, { None }, { None }, ()));
    }
    (channel_title, items)
}

pub fn parse_x_username(mut raw: String) -> String {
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
    let mut r#match = re.r#match("^(?:https?://)?(?:www\\.|mobile\\.)?(?:x|twitter)\\.com/@?([A-Za-z0-9_]{1,15})(?:[/?#].*)?$", raw, re.I);
    let mut name = if (r#match).as_ref().is_some_and(|__x| true) {
        r#match.clone().unwrap().group(1)
    } else {
        {
            let __chars = "@";
            raw.trim_start_matches(|__c: char| __chars.contains(__c))
                .to_string()
        }
    };
    if !((__data__X_USER_RE().fullmatch(&name))
        .as_ref()
        .is_some_and(|__x| true))
    {
        __xlate_raise(
            "SnsError|Exception|Exception",
            format!(
                "{}",
                "Xのユーザー名（@名前）またはプロフィールURLを入力してください。"
            ),
        );
    }
    name
}

pub fn sns_x_since_id(seen: Vec<String>) -> Option<String> {
    let mut ids = seen
        .iter()
        .filter(|s| (!(**s).is_empty() && (**s).chars().all(|__c| __c.is_numeric())))
        .map(|s| (*s).clone())
        .collect::<Vec<_>>();
    if !(ids).is_empty() {
        Some(max(ids))
    } else {
        {
            let _ = (());
            None
        }
    }
}

pub fn _sns_fx_base() -> String {
    {
        let __chars = "/";
        {
            let __v = (std::env::var(&"FXTWITTER_API_BASE").ok()).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                "https://api.fxtwitter.com".to_string()
            }
        }
        .trim()
        .to_string()
        .trim_end_matches(|__c: char| __chars.contains(__c))
        .to_string()
    }
}

// UNIMPLEMENTED: function `parse_fx_profile` has unannotated parameter(s): payload (core/support/sns.py:364:0)

// UNIMPLEMENTED: function `_fx_count` has unannotated parameter(s): row (core/support/sns.py:378:0)

// UNIMPLEMENTED: function `_fx_media` has unannotated parameter(s): row (core/support/sns.py:386:0)

pub fn sns_metrics_text(item: SnsItem) -> Option<String> {
    let mut parts = { let __t = ((("👁".to_string(), item.views), ("❤️".to_string(), item.likes), ("🔁".to_string(), item.reposts))); vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter() }.filter_map(|__comp_item| { let (emoji, value) = __comp_item.clone(); if value.is_some() { Some(format!("{} {}", emoji, todo!("UNIMPLEMENTED: f-string format spec `,` on a value whose type is not statically known is unsupported"))) } else { None } }).collect::<Vec<_>>();
    if !(!(parts).is_empty())
        || !(({
            let __v = (item.views).clone();
            if (__v).as_ref().is_some_and(|__x| (*__x != 0)) {
                Some(__v.unwrap())
            } else {
                {
                    let __v = (item.likes).clone();
                    if (__v).as_ref().is_some_and(|__x| (*__x != 0)) {
                        Some(__v.unwrap())
                    } else {
                        item.reposts
                    }
                }
            }
        })
        .as_ref()
        .is_some_and(|__x| (*__x != 0)))
    {
        return { None };
    }
    Some(format!("{}{}", "-# ", parts.join(" · ")))
}

// UNIMPLEMENTED: function `parse_fx_statuses` has unannotated parameter(s): payload (core/support/sns.py:435:0)

pub struct SnsFetcher {
    pub session: ClientSession,
}
impl SnsFetcher {
    pub fn new(session: ClientSession) -> Self {
        Self { session }
    }
    // UNIMPLEMENTED: function `_get` has unannotated parameter(s): params, headers (core/support/sns.py:493:4)
    pub async fn resolve_youtube(&self, mut raw: String) -> String {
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
        if !(!(raw).is_empty()) {
            __xlate_raise(
                "SnsError|Exception|Exception",
                format!(
                    "{}",
                    "チャンネルのURL・@ハンドル・チャンネルIDのいずれかを入力してください。"
                ),
            );
        }
        if (__data__YT_ID_RE().fullmatch(&raw))
            .as_ref()
            .is_some_and(|__x| true)
        {
            return raw;
        }
        let mut r#match =
            __XlatePattern::new(&"youtube\\.com/channel/(UC[0-9A-Za-z_-]{22})").search(&raw);
        if (r#match).as_ref().is_some_and(|__x| true) {
            return r#match.clone().unwrap().group(1);
        }
        let mut page_url: String = String::new();
        if (raw.to_lowercase().starts_with(&"http://")
            || raw.to_lowercase().starts_with(&"https://"))
        {
            let mut host = urlparse(raw).hostname || !("").is_empty().lower();
            if !(host == "youtube.com" || host.endswith(".youtube.com")) {
                __xlate_raise(
                    "SnsError|Exception|Exception",
                    format!("{}", "YouTubeのURLではありません。"),
                );
            }
            if raw.contains("/watch") || host.contains(&"youtu.be") {
                __xlate_raise(
                    "SnsError|Exception|Exception",
                    format!(
                        "{}",
                        "動画ではなく、チャンネルのURLまたは@ハンドルを入力してください。"
                    ),
                );
            }
            page_url = __xlate_index(
                &__xlate_index(
                    &raw.split(&"?")
                        .map(|__s| __s.to_string())
                        .collect::<Vec<String>>(),
                    0 as i64,
                )
                .split(&"#")
                .map(|__s| __s.to_string())
                .collect::<Vec<String>>(),
                0 as i64,
            );
        } else {
            let mut handle = {
                let __chars = "@";
                raw.trim_start_matches(|__c: char| __chars.contains(__c))
                    .to_string()
            };
            if !((__XlatePattern::new(&"[\\w.\\-]{1,100}").fullmatch(&handle))
                .as_ref()
                .is_some_and(|__x| true))
            {
                __xlate_raise(
                    "SnsError|Exception|Exception",
                    format!("{}", "@ハンドルの形式が正しくありません。"),
                );
            }
            page_url = format!("https://www.youtube.com/@{}", quote(handle));
        }
        let (mut status, mut body) = (self._get(
            page_url,
            (),
            serde_json::Value::Object(
                vec![
                    (
                        ("Accept-Language").to_string(),
                        serde_json::to_value(&("ja,en;q=0.8")).unwrap(),
                    ),
                    (
                        ("Cookie").to_string(),
                        serde_json::to_value(&("CONSENT=YES+1; SOCS=CAI")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
        ))
        .await;
        if status == 404 {
            __xlate_raise(
                "SnsError|Exception|Exception",
                format!("{}", "チャンネルが見つかりませんでした。"),
            );
        }
        if status != 200 {
            __xlate_raise(
                "SnsError|Exception|Exception",
                format!(
                    "{}",
                    format!("チャンネルページの取得に失敗しました（HTTP {}）。", status)
                ),
            );
        }
        let mut text = __xlate_bytes_decode_ignore(&body);
        for pattern in {
            let __t = ((("<link rel=\"canonical\" href=\"https://www\\.youtube\\.com/channel/(UC[0-9A-Za-z_-]{22})\"").to_string(), "\"externalId\":\"(UC[0-9A-Za-z_-]{22})\"".to_string(), "\"channelId\":\"(UC[0-9A-Za-z_-]{22})\"".to_string()));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
        } {
            let mut found = __XlatePattern::new(&pattern).search(&text);
            if (found).as_ref().is_some_and(|__x| true) {
                return found.clone().unwrap().group(1);
            }
        }
        __xlate_raise(
            "SnsError|Exception|Exception",
            format!(
                "{}",
                "チャンネルIDを特定できませんでした。チャンネルID（UC…）を直接入力してください。"
            ),
        );
    }
    pub async fn youtube_feed(&self, channel_id: String) -> (String, Vec<SnsItem>) {
        let (mut status, mut body) = (self._get(
            "https://www.youtube.com/feeds/videos.xml".to_string(),
            serde_json::Value::Object(
                vec![(
                    ("channel_id").to_string(),
                    serde_json::to_value(&(channel_id)).unwrap(),
                )]
                .into_iter()
                .collect(),
            ),
            (),
        ))
        .await;
        if status == 404 {
            __xlate_raise(
                "SnsError|Exception|Exception",
                format!("{}", "チャンネルのフィードが見つかりませんでした。"),
            );
        }
        if status != 200 {
            __xlate_raise(
                "SnsError|Exception|Exception",
                format!(
                    "{}",
                    format!("YouTubeフィードの取得に失敗しました（HTTP {}）。", status)
                ),
            );
        }
        parse_youtube_feed(body)
    }
    // UNIMPLEMENTED: function _fx_get_json: return type annotation has no Rust equivalent in v1 (core/support/sns.py:560:4)
    pub async fn x_fx_lookup_user(&self, username: String) -> (String, String) {
        let mut payload = (self._fx_get_json(format!("/2/profile/{}", quote(username)))).await;
        parse_fx_profile(payload, username)
    }
    pub async fn x_fx_posts(&self, username: String) -> Vec<SnsItem> {
        let mut payload =
            (self._fx_get_json(format!("/2/profile/{}/statuses", quote(username)))).await;
        parse_fx_statuses(payload, username)
    }
    // UNIMPLEMENTED: function _github_headers: return type annotation has no Rust equivalent in v1 (core/support/sns.py:586:4)
    // UNIMPLEMENTED: function `_github_json` has unannotated parameter(s): params (core/support/sns.py:593:4)
    pub async fn resolve_github(&self, raw: String) -> String {
        let mut full_name = parse_github_repo(raw);
        let mut data = (self._github_json(format!("/repos/{}", full_name), ())).await;
        let mut canonical = if (data.is_object()) {
            Some((__get(&data, "full_name")).clone())
        } else {
            {
                let _ = (());
                None
            }
        };
        if (canonical).as_ref().is_some_and(|__x| __truthy(__x)) {
            __str_of(&canonical.clone().unwrap())
        } else {
            full_name
        }
    }
    // UNIMPLEMENTED: function `github_items` has unannotated parameter(s): options (core/support/sns.py:614:4)
    pub async fn rss_items(&self, url: String) -> (String, Vec<SnsItem>) {
        let (mut status, mut body) = (self._get(url, (), ())).await;
        if status != 200 {
            __xlate_raise(
                "SnsError|Exception|Exception",
                format!(
                    "{}",
                    format!("フィードの取得に失敗しました（HTTP {}）。", status)
                ),
            );
        }
        parse_generic_feed(body)
    }
    // UNIMPLEMENTED: function lookup: return type annotation has no Rust equivalent in v1 (core/support/sns.py:645:4)
    pub async fn poll(&self, sub: &Value) -> (Vec<SnsItem>, Option<String>) {
        if (sub)
            .get("platform")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "platform")))
            .clone()
            .as_str()
            == Some("youtube")
        {
            let (_, mut items) = (self.youtube_feed(__str_of(
                &((sub)
                    .get("key")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "key")))
                    .clone()),
            )))
            .await;
            return (items, { None });
        }
        if (sub)
            .get("platform")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "platform")))
            .clone()
            .as_str()
            == Some("github")
        {
            return (
                (self.github_items(
                    __str_of(
                        &((sub)
                            .get("key")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "key")))
                            .clone()),
                    ),
                    __get(&sub, "options"),
                ))
                .await,
                { None },
            );
        }
        if (sub)
            .get("platform")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "platform")))
            .clone()
            .as_str()
            == Some("rss")
        {
            let (_, mut items) = (self.rss_items(__str_of(
                &((sub)
                    .get("key")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "key")))
                    .clone()),
            )))
            .await;
            return (items, { None });
        }
        let mut username = (sub)
            .get("key")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "key")))
            .clone();
        ((self.x_fx_posts(__str_of(&(username)))).await, { None })
    }
}

// UNIMPLEMENTED: function `get_sns_settings` has unannotated parameter(s): store (core/support/sns.py:686:0)

// UNIMPLEMENTED: class SnsNotifyMessage: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/sns.py:726:0)

// UNIMPLEMENTED: class SnsChannelSelect: inheritance from discord.ui.ChannelSelect is not supported in v1 (core/support/sns.py:776:0)

// UNIMPLEMENTED: class SnsRoleSelect: inheritance from discord.ui.RoleSelect is not supported in v1 (core/support/sns.py:796:0)

// UNIMPLEMENTED: class SnsLiveRoleSelect: inheritance from discord.ui.RoleSelect is not supported in v1 (core/support/sns.py:825:0)

// UNIMPLEMENTED: class SnsKindToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/support/sns.py:854:0)

// UNIMPLEMENTED: class SnsAddButton: inheritance from discord.ui.Button is not supported in v1 (core/support/sns.py:879:0)

// UNIMPLEMENTED: class SnsToggleButton: inheritance from discord.ui.Button is not supported in v1 (core/support/sns.py:894:0)

// UNIMPLEMENTED: class SnsRemoveSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/sns.py:918:0)

// UNIMPLEMENTED: class SnsGithubKindSelect: inheritance from discord.ui.Select is not supported in v1 (core/support/sns.py:944:0)

// UNIMPLEMENTED: class SnsAddModal: inheritance from discord.ui.Modal is not supported in v1 (core/support/sns.py:981:0)

// UNIMPLEMENTED: class SnsNotifyPanel: inheritance from discord.ui.LayoutView is not supported in v1 (core/support/sns.py:1027:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct SnsSupportMixin {}
impl SnsSupportMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub fn sns_lock(&self, guild_id: i64) -> Lock {
        self._sns_locks.setdefault(guild_id, todo!("UNIMPLEMENTED: `asyncio.Lock()` requires an async runtime (tokio/async-std) and is unsupported"))
    }
    // UNIMPLEMENTED: function `show_sns_notify_settings` has unannotated parameter(s): interaction (core/support/sns.py:1196:4)
    pub async fn sns_add_subscription(
        &self,
        guild_id: i64,
        platform: String,
        raw: String,
    ) -> String {
        if self._sns.is_none() {
            __xlate_raise(
                "SnsError|Exception|Exception",
                format!(
                    "{}",
                    "通知機能の準備ができていません。少し待ってからやり直してください。"
                ),
            );
        }
        // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/support/sns.py:1223:8)
        format!(
            "{}「{}」を追加しました。",
            SNS_PLATFORMS
                .iter()
                .find(|(__k, _)| *__k == platform)
                .map(|(_, __v)| *__v)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", platform)))
                .iter()
                .find(|(__k, _)| *__k == "label")
                .map(|(_, __v)| *__v)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "label"))),
            found["name"]
        )
    }
    pub async fn sns_remove_subscription(&self, guild_id: i64, value: String) -> String {
        // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/support/sns.py:1253:8)
        "登録を解除しました。".to_string()
    }
    pub async fn sns_toggle_github_option(
        &self,
        guild_id: i64,
        key: String,
        kind: String,
    ) -> String {
        if !SNS_GITHUB_KINDS
            .iter()
            .any(|(__k, _)| *__k == kind.as_str())
        {
            __xlate_raise(
                "SnsError|Exception|Exception",
                format!("{}", "通知の種類が正しくありません。"),
            );
        }
        // UNIMPLEMENTED: statement AsyncWith is not supported in v1 (core/support/sns.py:1267:8)
        let mut state = if options[kind] { "オン" } else { "オフ" };
        format!(
            "GitHub「{}」の{}通知を{}にしました。",
            key,
            SNS_GITHUB_KINDS
                .iter()
                .find(|(__k, _)| *__k == kind)
                .map(|(_, __v)| *__v)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", kind))),
            state
        )
    }
    // UNIMPLEMENTED: decorator `@tasks.loop(seconds=SNS_POLL_SECONDS)` is unsupported by default (core/support/sns.py:1286:4)
    pub async fn sns_poll(&self) {
        let mut store = crate::core::support::guild_settings::get_store();
        {
            __xlate_install_exc_hook();
            let mut __try_ret_5: Option<()> = None;
            let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_4 = __xlate_catch_future((async || -> Option<()> {
                (store.ensure_loaded()).await;
                None
            })())
            .await;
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
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    crate::core::support::common::__data_logger().exception(
                                        &format!(
                                            "{}",
                                            "SNS通知の巡回に失敗しました（設定の読み込み）"
                                        ),
                                    );
                                    return Some(());
                                    None
                                },
                            ));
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
                return;
            }
        }
        // UNIMPLEMENTED: annotated assignment `cache` has an unsupported type annotation (core/support/sns.py:1295:8)
        for guild in self.bot.guilds.into_iter().collect::<Vec<_>>() {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_9: Option<()> = None;
                let mut __try_pend_10: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_8 = __xlate_catch_future((async || -> Option<()> {
                    (self._sns_poll_guild(guild, store, cache)).await;
                    None
                })())
                .await;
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
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_11 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        crate::core::support::common::__data_logger().exception(
                                            &format!(
                                                "SNS通知の巡回に失敗しました (guild={})",
                                                guild.id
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
                    return;
                }
            }
        }
    }
    // UNIMPLEMENTED: decorator `@sns_poll.before_loop` is unsupported by default (core/support/sns.py:1305:4)
    pub async fn _sns_poll_before(&self) {
        (self.bot.wait_until_ready()).await;
    }
    // UNIMPLEMENTED: decorator `@sns_poll.error` is unsupported by default (core/support/sns.py:1310:4)
    pub async fn _sns_poll_error(&self, error: BaseException) {
        crate::core::support::common::__data_logger()
            .error("SNS通知の巡回ループが異常終了しました");
    }
    // UNIMPLEMENTED: function `_sns_poll_guild` has unannotated parameter(s): guild, store, cache (core/support/sns.py:1314:4)
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut SNS_POLL_SECONDS = _sns_env_int("SNS_POLL_SECONDS".to_string(), 300, 60);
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
