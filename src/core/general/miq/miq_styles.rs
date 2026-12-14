//! MIQ のスタイル別レンダラ（GIF・漫画・音楽・ニュース・X・RPG・設計図・ピクセル）。元 cogs/general.py から分割。

use std::collections::HashMap;

use std::path::PathBuf;

use serde_json::Value;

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
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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
fn __xlate_parse_int_base(s: &str, base: i64) -> i64 {
    let bad = || -> ! {
        __xlate_raise(
            "ValueError",
            format!("invalid literal for int() with base {}: '{}'", base, s),
        )
    };
    if base != 0 && !(2..=36).contains(&base) {
        __xlate_raise(
            "ValueError",
            "int() base must be >= 2 and <= 36, or 0".to_string(),
        );
    }
    let t = s.trim();
    let (neg, rest) = if let Some(r) = t.strip_prefix('-') {
        (true, r)
    } else if let Some(r) = t.strip_prefix('+') {
        (false, r)
    } else {
        (false, t)
    };
    let lower = rest.to_lowercase();
    let (mut radix, mut digits) = (base, rest);
    let mut had_prefix = false;
    for (prefix, r) in [("0x", 16i64), ("0o", 8), ("0b", 2)] {
        if lower.starts_with(prefix) {
            if base == 0 || base == r {
                radix = r;
                digits = &rest[2..];
                had_prefix = true;
            }
            break;
        }
    }
    if radix == 0 {
        radix = 10;
        // CPython: base 0 rejects leading-zero decimals.
        let d = digits.trim_start_matches('_');
        if d.len() > 1 && d.starts_with('0') && d.chars().all(|c| c.is_ascii_digit() || c == '_') {
            bad();
        }
    }
    if digits.is_empty() {
        bad();
    }
    // Underscores: single, between digits, or one directly
    // after a 0x/0o/0b prefix.
    let chars: Vec<char> = digits.chars().collect();
    for (i, c) in chars.iter().enumerate() {
        if *c == '_' {
            let prev_ok = i > 0 && chars[i - 1].is_ascii_alphanumeric();
            let next_ok = i + 1 < chars.len() && chars[i + 1].is_ascii_alphanumeric();
            if !next_ok || !(prev_ok || (had_prefix && i == 0)) {
                bad();
            }
        }
    }
    let mut value: i128 = 0;
    let mut any = false;
    for c in digits.chars() {
        if c == '_' {
            continue;
        }
        let d = match c.to_digit(radix as u32) {
            Some(d) => d as i128,
            None => bad(),
        };
        any = true;
        value = value * (radix as i128) + d;
        if value > (i64::MAX as i128) + 1 {
            __xlate_raise("OverflowError", "int value out of i64 range".to_string());
        }
    }
    if !any {
        bad();
    }
    let value = if neg { -value } else { value };
    if value < i64::MIN as i128 || value > i64::MAX as i128 {
        __xlate_raise("OverflowError", "int value out of i64 range".to_string());
    }
    value as i64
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
        write!(
            f,
            "<PIL.Image.Image mode={} size={}x{} px={:?}>",
            im.mode, im.w, im.h, im.px
        )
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
                return Some((
                    ((v >> 16) & 255) as u8,
                    ((v >> 8) & 255) as u8,
                    (v & 255) as u8,
                ));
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
                    None => {
                        __xlate_raise("ValueError", format!("unknown color specifier: {:?}", name))
                    }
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
                    "L" => vec![if *v > 255 {
                        255
                    } else if *v < 0 {
                        0
                    } else {
                        *v as u8
                    }],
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
                    __xlate_raise(
                        "TypeError",
                        "color must be int or tuple of matching length".to_string(),
                    );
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
        __XlateImage(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateImageInner {
                mode: mode.to_string(),
                w,
                h,
                px,
                format: None,
            },
        )))
    }
    fn from_inner(mode: &str, w: i64, h: i64, px: Vec<u8>) -> Self {
        __XlateImage(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateImageInner {
                mode: mode.to_string(),
                w,
                h,
                px,
                format: None,
            },
        )))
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
                _ => __xlate_raise(
                    "ValueError",
                    format!("conversion from {} to {} not supported", im.mode, mode),
                ),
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
        let src_c = if src.mode() == dst_mode {
            src.copy()
        } else {
            src.convert(&dst_mode)
        };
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
                        let mv = if *mch == 1 {
                            mpx[mi]
                        } else {
                            mpx[mi + mch - 1]
                        } as u32;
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
                    crc = if crc & 1 != 0 {
                        (crc >> 1) ^ 0xedb88320
                    } else {
                        crc >> 1
                    };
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
    let band_px: Vec<Vec<u8>> = bands
        .iter()
        .map(|b| b.convert("L").0.borrow().px.clone())
        .collect();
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
    let px: Vec<u8> = ai
        .px
        .iter()
        .zip(bi.px.iter())
        .map(|(&x, &y)| x.abs_diff(y))
        .collect();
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
    fn rectangle(
        &self,
        x0: i64,
        y0: i64,
        x1: i64,
        y1: i64,
        fill: Option<__XlatePilColor>,
        outline: Option<__XlatePilColor>,
        width: i64,
    ) {
        if x1 < x0 {
            __xlate_raise(
                "ValueError",
                "x1 must be greater than or equal to x0".to_string(),
            );
        }
        if y1 < y0 {
            __xlate_raise(
                "ValueError",
                "y1 must be greater than or equal to y0".to_string(),
            );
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
fn __xlate_round_f64(__v: f64, __ndigits: Option<i64>) -> f64 {
    // Python round(): ties to even on the exact binary value.
    match __ndigits {
        None => {
            let __f = __v.floor();
            let __diff = __v - __f;
            if __diff < 0.5 {
                __f
            } else if __diff > 0.5 {
                __f + 1.0
            } else if (__f % 2.0).abs() == 0.0 {
                __f
            } else {
                __f + 1.0
            }
        }
        Some(__n) => {
            let __p = 10f64.powi(__n as i32);
            __xlate_round_f64(__v * __p, None) / __p
        }
    }
}
fn __xlate_divmod_i64(__a: i64, __b: i64) -> (i64, i64) {
    if __b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let __q = __floordiv(__a, __b);
    (__q, __a - __q * __b)
}
fn __xlate_ord(__s: &str) -> i64 {
    let mut __chars = __s.chars();
    match (__chars.next(), __chars.next()) {
        (Some(__c), None) => __c as i64,
        _ => __xlate_raise(
            "TypeError",
            format!(
                "ord() expected a character, but string of length {} found",
                __s.chars().count()
            ),
        ),
    }
}
fn __xlate_chr(__n: i64) -> String {
    match if (0..0x110000).contains(&__n) {
        char::from_u32(__n as u32)
    } else {
        None
    } {
        Some(__c) => __c.to_string(),
        None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
    }
}
fn __xlate_sha256(__data: &[u8]) -> Vec<u8> {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha512(__data: &[u8]) -> Vec<u8> {
    const K: [u64; 80] = [
        0x428a2f98d728ae22,
        0x7137449123ef65cd,
        0xb5c0fbcfec4d3b2f,
        0xe9b5dba58189dbbc,
        0x3956c25bf348b538,
        0x59f111f1b605d019,
        0x923f82a4af194f9b,
        0xab1c5ed5da6d8118,
        0xd807aa98a3030242,
        0x12835b0145706fbe,
        0x243185be4ee4b28c,
        0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f,
        0x80deb1fe3b1696b1,
        0x9bdc06a725c71235,
        0xc19bf174cf692694,
        0xe49b69c19ef14ad2,
        0xefbe4786384f25e3,
        0x0fc19dc68b8cd5b5,
        0x240ca1cc77ac9c65,
        0x2de92c6f592b0275,
        0x4a7484aa6ea6e483,
        0x5cb0a9dcbd41fbd4,
        0x76f988da831153b5,
        0x983e5152ee66dfab,
        0xa831c66d2db43210,
        0xb00327c898fb213f,
        0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2,
        0xd5a79147930aa725,
        0x06ca6351e003826f,
        0x142929670a0e6e70,
        0x27b70a8546d22ffc,
        0x2e1b21385c26c926,
        0x4d2c6dfc5ac42aed,
        0x53380d139d95b3df,
        0x650a73548baf63de,
        0x766a0abb3c77b2a8,
        0x81c2c92e47edaee6,
        0x92722c851482353b,
        0xa2bfe8a14cf10364,
        0xa81a664bbc423001,
        0xc24b8b70d0f89791,
        0xc76c51a30654be30,
        0xd192e819d6ef5218,
        0xd69906245565a910,
        0xf40e35855771202a,
        0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8,
        0x1e376c085141ab53,
        0x2748774cdf8eeb99,
        0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63,
        0x4ed8aa4ae3418acb,
        0x5b9cca4f7763e373,
        0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc,
        0x78a5636f43172f60,
        0x84c87814a1f0ab72,
        0x8cc702081a6439ec,
        0x90befffa23631e28,
        0xa4506cebde82bde9,
        0xbef9a3f7b2c67915,
        0xc67178f2e372532b,
        0xca273eceea26619c,
        0xd186b8c721c0c207,
        0xeada7dd6cde0eb1e,
        0xf57d4f7fee6ed178,
        0x06f067aa72176fba,
        0x0a637dc5a2c898a6,
        0x113f9804bef90dae,
        0x1b710b35131c471b,
        0x28db77f523047d84,
        0x32caab7b40c72493,
        0x3c9ebe0a15c9bebc,
        0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6,
        0x597f299cfc657e2a,
        0x5fcb6fab3ad6faec,
        0x6c44198c4a475817,
    ];
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908,
        0xbb67ae8584caa73b,
        0x3c6ef372fe94f82b,
        0xa54ff53a5f1d36f1,
        0x510e527fade682d1,
        0x9b05688c2b3e6c1f,
        0x1f83d9abfb41bd6b,
        0x5be0cd19137e2179,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u128) * 8;
    msg.push(0x80);
    while msg.len() % 128 != 112 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(128) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            let mut b = [0u8; 8];
            b.copy_from_slice(&chunk[i * 8..i * 8 + 8]);
            w[i] = u64::from_be_bytes(b);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha1(__data: &[u8]) -> Vec<u8> {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_md5(__data: &[u8]) -> Vec<u8> {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let (mut a0, mut b0, mut c0, mut d0) =
        (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect()
}
fn __xlate_hash_digest(__algo: &str, __data: &[u8]) -> Vec<u8> {
    match __algo {
        "sha256" => __xlate_sha256(__data),
        "sha512" => __xlate_sha512(__data),
        "sha1" => __xlate_sha1(__data),
        "md5" => __xlate_md5(__data),
        _ => panic!("unsupported hash algorithm: {}", __algo),
    }
}
#[derive(Clone, Debug)]
struct __XlateHash {
    algo: String,
    data: Vec<u8>,
    precomputed: Option<Vec<u8>>,
}
impl __XlateHash {
    fn new(__algo: &str, __data: &[u8]) -> Self {
        Self {
            algo: __algo.to_string(),
            data: __data.to_vec(),
            precomputed: None,
        }
    }
    fn update(&mut self, __data: &[u8]) {
        self.data.extend_from_slice(__data);
    }
    fn digest(&self) -> Vec<u8> {
        if let Some(__d) = &self.precomputed {
            return __d.clone();
        }
        __xlate_hash_digest(&self.algo, &self.data)
    }
    fn hexdigest(&self) -> String {
        self.digest().iter().map(|b| format!("{:02x}", b)).collect()
    }
}
fn __xlate_hmac_digest(__algo: &str, __key: &[u8], __msg: &[u8]) -> Vec<u8> {
    let __block = if __algo == "sha512" { 128 } else { 64 };
    let mut __k = if __key.len() > __block {
        __xlate_hash_digest(__algo, __key)
    } else {
        __key.to_vec()
    };
    __k.resize(__block, 0);
    let __ipad: Vec<u8> = __k.iter().map(|b| b ^ 0x36).collect();
    let __opad: Vec<u8> = __k.iter().map(|b| b ^ 0x5c).collect();
    let mut __inner = __ipad;
    __inner.extend_from_slice(__msg);
    let __inner_hash = __xlate_hash_digest(__algo, &__inner);
    let mut __outer = __opad;
    __outer.extend_from_slice(&__inner_hash);
    __xlate_hash_digest(__algo, &__outer)
}
fn __xlate_b64encode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    const STD: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const URL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let __table = if __urlsafe { URL } else { STD };
    let mut __out = Vec::new();
    for __chunk in __data.chunks(3) {
        let __b = [
            __chunk[0] as u32,
            *__chunk.get(1).unwrap_or(&0) as u32,
            *__chunk.get(2).unwrap_or(&0) as u32,
        ];
        let __n = (__b[0] << 16) | (__b[1] << 8) | __b[2];
        __out.push(__table[(__n >> 18) as usize & 63]);
        __out.push(__table[(__n >> 12) as usize & 63]);
        __out.push(if __chunk.len() > 1 {
            __table[(__n >> 6) as usize & 63]
        } else {
            b'='
        });
        __out.push(if __chunk.len() > 2 {
            __table[__n as usize & 63]
        } else {
            b'='
        });
    }
    __out
}
fn __xlate_b64decode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    let __val = |__c: u8| -> Option<u32> {
        match __c {
            b'A'..=b'Z' => Some((__c - b'A') as u32),
            b'a'..=b'z' => Some((__c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((__c - b'0' + 52) as u32),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    };
    let _ = __urlsafe;
    let __clean: Vec<u8> = __data
        .iter()
        .copied()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    let mut __out = Vec::new();
    for __chunk in __clean.chunks(4) {
        let mut __vals = [0u32; 4];
        let mut __pad = 0usize;
        for (i, c) in __chunk.iter().enumerate() {
            if *c == b'=' {
                __pad += 1;
            } else {
                __vals[i] = __val(*c).unwrap_or(0);
            }
        }
        let __n = (__vals[0] << 18) | (__vals[1] << 12) | (__vals[2] << 6) | __vals[3];
        __out.push((__n >> 16) as u8);
        if __pad < 2 {
            __out.push((__n >> 8) as u8);
        }
        if __pad < 1 {
            __out.push(__n as u8);
        }
    }
    __out
}
fn __xlate_random_bytes(__n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut __buf = vec![0u8; __n];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut __buf))
        .expect("failed to read /dev/urandom");
    __buf
}
fn __xlate_uuid4() -> String {
    let mut __b = __xlate_random_bytes(16);
    __b[6] = (__b[6] & 0x0f) | 0x40;
    __b[8] = (__b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        __b[0], __b[1], __b[2], __b[3], __b[4], __b[5], __b[6], __b[7], __b[8], __b[9], __b[10],
        __b[11], __b[12], __b[13], __b[14], __b[15]
    )
}

// from __future__ import annotations (compile-time only)

pub use crate::core::general::common::*;

pub use crate::core::general::miq::miq::_miq_display_text;
pub use crate::core::general::miq::miq::_miq_emoji_font_path;
pub use crate::core::general::miq::miq::_miq_fallback_fonts;
pub use crate::core::general::miq::miq::_miq_fit;
pub use crate::core::general::miq::miq::_miq_split_units;
pub use crate::core::general::miq::miq::_miq_unit_bases;
pub use crate::core::general::miq::miq::_miq_unit_font;
pub use crate::core::general::miq::miq::_miq_units_width;
pub use crate::core::general::miq::miq::render_miq_frames;
pub use crate::core::general::miq::miq::MIQ_GIF_MAX_FRAMES;
// UNIMPLEMENTED: project import `miq` has unresolved symbol(s): MIQ_H, MIQ_NEW_H, MIQ_NEW_W, MIQ_W, _miq_draw_centered, _miq_draw_name_units, _miq_draw_units_line, _miq_fit_units, _miq_load_font, _miq_mix, _miq_open_avatar, _miq_render_emoji_unit, _miq_save_png, _miq_truncate_units, _miq_wrap (core/general/miq/miq_styles.py:6:0)

pub fn render_miq_gif(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    max_bytes: i64,
    opts: HashMap<String, Value>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut raw: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut durs: Vec<i64> = Vec::<i64>::new();
    for (i, fr) in
        todo!("UNIMPLEMENTED: PIL ImageSequence.Iterator is unsupported (no proven rule)")
            .into_iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        if i >= 120 {
            break;
        }
        raw.push(fr.convert("RGBA").copy());
        durs.push(((fr.info.get("duration", 80) || (80 != 0)) as i64));
    }
    if !(!(raw).is_empty()) {
        let (mut raw, mut durs) = (vec![src.convert("RGBA")], vec![100]);
    }
    let mut stride = std::cmp::max(
        1,
        ((__truediv((((raw).len() as i64) as f64), (MIQ_GIF_MAX_FRAMES as f64)) as f64).ceil()
            as i64),
    );
    let mut picked = __xlate_slice_vec(&raw, None, None, Some(stride as i64));
    let mut picked_durs = {
        let __start = 0;
        let __stop = ((raw).len() as i64);
        let __step = stride;
        if __step == 0 {
            __xlate_raise("ValueError", "range() arg 3 must not be zero".to_string());
        }
        let mut __v = Vec::new();
        let mut __i = __start;
        while (__step > 0 && __i < __stop) || (__step < 0 && __i > __stop) {
            __v.push(__i);
            __i += __step;
        }
        __v
    }
    .iter()
    .map(|i| {
        std::cmp::max(
            20,
            __xlate_slice_vec(&durs, Some((*i) as i64), Some((*i) + stride as i64), None)
                .iter()
                .cloned()
                .sum::<i64>(),
        )
    })
    .collect::<Vec<_>>();
    let mut frames = todo!("UNIMPLEMENTED: keyword arguments are not supported");
    let mut data = Vec::<u8>::new();
    for width in {
        let __t = ((800, 600, 420));
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
    } {
        let mut height =
            ((__xlate_round_f64(__truediv((width * MIQ_H as f64), (MIQ_W as f64)), None) as i64)
                as i64);
        let mut small = frames
            .iter()
            .map(|f| (*f).resize((width, height), Image.LANCZOS))
            .collect::<Vec<_>>();
        let mut buf = __XlateBytesIO::new(Vec::new());
        if ((small).len() as i64) == 1 {
            small[(0) as usize].save(buf, "GIF");
        } else {
            small[(0) as usize].save(buf, "GIF");
        }
        data = buf.getvalue();
        if ((data).len() as i64) <= max_bytes {
            break;
        }
    }
    data
}

pub fn render_miq_manga_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut left_w = ((W * 0.38) as i64);
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut av = todo!(
        "UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)"
    );
    av = todo!("UNIMPLEMENTED: PIL ImageOps.grayscale is unsupported (image type not proven)");
    av = todo!("UNIMPLEMENTED: PIL ImageOps.autocontrast is unsupported (operation is not proven pixel-identical)");
    av = todo!("UNIMPLEMENTED: PIL ImageEnhance.Contrast is unsupported (enhancement rounding is not proven pixel-identical)").enhance(1.55);
    av = todo!("UNIMPLEMENTED: PIL ImageOps.posterize is unsupported (operation is not proven pixel-identical)").convert("RGB");
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    let (mut cx, mut cy) = (__floordiv(left_w + W, 2), __floordiv(H, 2));
    let mut lines_layer =
        todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut ld = __XlateImageDraw {
        img: (lines_layer).clone(),
    };
    for deg in (0..360).step_by(3 as usize) {
        let mut rad = (deg + __pymod(deg, 7) as f64).to_radians();
        let mut x2 = cx + ((900.0 * (rad as f64).cos()) as i64);
        let mut y2 = cy + ((900.0 * (rad as f64).sin()) as i64);
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    }
    let mut clip = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    img = __pil_composite(&(lines_layer), &(img), &(clip));
    let mut d = __XlateImageDraw { img: (img).clone() };
    let mut bubble = vec![left_w + 72, 104, W - 56, H - 104];
    let mut tail = vec![
        (bubble[(0) as usize] + 26, 428),
        (bubble[(0) as usize] + 118, 486),
        (left_w + 18, 548),
    ];
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    let (mut lines, mut lh, mut _size) = _miq_fit_units(
        d,
        shown_text,
        font_path,
        bubble[(2) as usize] - bubble[(0) as usize] - 130,
        bubble[(3) as usize] - bubble[(1) as usize] - 120,
        64,
        20,
        1.34,
    );
    let mut ty = cy - __floordiv(((lines).len() as i64) * lh, 2);
    for line in lines {
        if !(line).is_empty() {
            _miq_draw_centered(
                img,
                d,
                cx,
                ty,
                (line
                    .chars()
                    .map(|__c| __c.to_string())
                    .filter_map(|__comp_item| {
                        let (u, _w) = __comp_item.clone();
                        Some(u)
                    }))
                .collect::<Vec<_>>()
                .join(""),
                _size,
                (0, 0, 0),
                0,
                font_path,
            );
        }
        ty += lh;
    }
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut name_font = _miq_load_font(font_path, 26);
    let mut name_w = _miq_units_width(d, shown_name, font_path, 26);
    let mut tag = vec![
        left_w + 26,
        24,
        left_w + 26 + ((name_w) as i64) + 24,
        24 + 44,
    ];
    (d).rectangle(
        {
            let __pilbox_0 = tag;
            __pilbox_0[0]
        },
        {
            let __pilbox_0 = tag;
            __pilbox_0[1]
        },
        {
            let __pilbox_0 = tag;
            __pilbox_0[2]
        },
        {
            let __pilbox_0 = tag;
            __pilbox_0[3]
        },
        Some(__XlatePilColor::Tuple(vec![(255), (255), (255)])),
        Some(__XlatePilColor::Tuple(vec![(0), (0), (0)])),
        (3),
    );
    _miq_draw_name_units(
        img,
        d,
        __xlate_index(&(tag), 0 as i64) + 12,
        __xlate_index(&(tag), 1 as i64) + 8,
        shown_name,
        26,
        font_path,
        (0, 0, 0),
        "la",
        0,
    );
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    _miq_save_png(img)
}

pub fn render_miq_music_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut art_src = src.convert("RGB");
    let mut avg = art_src.resize((1, 1), Image.BILINEAR).getpixel((0, 0));
    let mut bg = todo!(
        "UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)"
    );
    bg = bg.filter(todo!("UNIMPLEMENTED: PIL ImageFilter.GaussianBlur is unsupported (filter kernel is not proven pixel-identical)"));
    bg = todo!("UNIMPLEMENTED: PIL ImageEnhance.Brightness is unsupported (enhancement rounding is not proven pixel-identical)").enhance(0.55);
    bg = todo!("UNIMPLEMENTED: PIL Image.blend is unsupported (image type not proven)");
    let mut img = bg;
    let mut d = __XlateImageDraw { img: (img).clone() };
    let mut art_size = 360;
    let mut art = todo!(
        "UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)"
    );
    let mut mask = __XlateImage::new("L", (art_size), (art_size), __XlatePilColor::Int(0));
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    let (mut art_x, mut art_y) = (70, __floordiv(H - art_size, 2));
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    let mut rx = 500;
    let mut right_edge = W - 60;
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut name_size = 46;
    let mut name_font = _miq_load_font(font_path, name_size);
    while (name_size > 22
        && _miq_units_width(d, shown_name, font_path, name_size) > right_edge - rx)
    {
        name_size -= 2;
        name_font = _miq_load_font(font_path, name_size);
    }
    _miq_draw_name_units(
        img,
        d,
        rx,
        98,
        shown_name,
        name_size,
        font_path,
        (255, 255, 255, 255),
        "la",
        0,
    );
    let mut shown_user = _miq_display_text(Some(username));
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            rx,
            158,
            format!("@{}", shown_user),
            26,
            font_path,
            (235, 235, 235, 170),
            "la",
            0,
        );
    }
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, right_edge - rx, 210, 54, 20, 1.34);
    let mut ty = 248;
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(
                img,
                d,
                rx,
                ty,
                line,
                _size,
                font_path,
                (255, 255, 255, 255),
                0,
            );
        }
        ty += lh;
    }
    let mut digest = __XlateHash::new(
        "md5",
        &{
            let __v = (shown_text).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "".to_string()
            }
        }
        .as_bytes()
        .to_vec(),
    )
    .hexdigest();
    let mut total = 120
        + __pymod(
            {
                let __t = &__xlate_slice_str(&digest, None, Some(6 as i64), None);
                let __b = 16;
                __xlate_parse_int_base(__t, __b)
            },
            121,
        );
    let mut elapsed = (((total as f64) * 0.52) as i64);
    fn _fmt(sec: i64) -> String {
        format!(
            "{}:{}",
            __floordiv(sec, 60),
            __xlate_pyformat_i64(__pymod(sec, 60), "02d")
        )
    }
    let mut bar_y = 528;
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    let mut prog_x = if (total != 0) {
        rx + (((right_edge - rx) * __truediv((elapsed as f64), (total as f64))) as i64)
    } else {
        rx
    };
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    let mut time_font = _miq_load_font(font_path, 20);
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut ctrl_y = 624;
    let mut ccx = __floordiv(rx + right_edge, 2);
    let mut dark = _miq_mix(avg, (0, 0, 0), 0.55);
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    _miq_save_png(img)
}

pub fn render_miq_news_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut art_src = src.convert("RGB");
    let mut bg = todo!(
        "UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)"
    );
    bg = bg.filter(todo!("UNIMPLEMENTED: PIL ImageFilter.GaussianBlur is unsupported (filter kernel is not proven pixel-identical)"));
    bg = todo!("UNIMPLEMENTED: PIL ImageEnhance.Brightness is unsupported (enhancement rounding is not proven pixel-identical)").enhance(0.62);
    bg = todo!("UNIMPLEMENTED: PIL Image.blend is unsupported (image type not proven)");
    let mut img = bg;
    let mut d = __XlateImageDraw { img: (img).clone() };
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    let mut badge_font = _miq_load_font(font_path, 36);
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut sub_font = _miq_load_font(font_path, 24);
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut ticker_h = 42;
    let (mut band_top, mut band_bottom) = (452, H - ticker_h);
    let mut blue_top = band_top - 44;
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    let mut who = format!(
        "{}{}",
        shown_name,
        if __truthy(
            &({
                let __v = (shown_user).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(shown_user != shown_name)).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            })
        ) {
            format!("  @{}", shown_user)
        } else {
            "".to_string()
        }
    );
    who = _miq_truncate_units(d, who, font_path, 25, W - 72, false);
    _miq_draw_name_units(
        img,
        d,
        36,
        blue_top + 22,
        who,
        25,
        font_path,
        (255, 255, 255, 255),
        "lm",
        0,
    );
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    let (mut lines, mut lh, mut _size) = _miq_fit_units(
        d,
        shown_text,
        font_path,
        W - 72,
        band_bottom - band_top - 28,
        58,
        20,
        1.34,
    );
    let mut ty = band_top + __floordiv(band_bottom - band_top - ((lines).len() as i64) * lh, 2);
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, 36, ty, line, _size, font_path, (16, 20, 28, 255), 0);
        }
        ty += lh;
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    let mut ticker = format!(
        "◆ {} さんの投稿を速報でお伝えしています ◆ MIQ NEWS",
        shown_name
    );
    ticker = _miq_truncate_units(d, ticker, font_path, 21, W - 72, false);
    _miq_draw_name_units(
        img,
        d,
        36,
        band_bottom + __floordiv(ticker_h, 2),
        ticker,
        21,
        font_path,
        (210, 222, 245, 255),
        "lm",
        0,
    );
    _miq_save_png(img)
}

pub fn render_miq_xpost_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut d = __XlateImageDraw { img: (img).clone() };
    let mut ink = (15, 20, 25);
    let mut sub = (83, 100, 113);
    let mut line_color = (207, 217, 222);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    let mut av_size = 96;
    let mut av = todo!(
        "UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)"
    );
    let mut circle = __XlateImage::new("L", (av_size), (av_size), __XlatePilColor::Int(0));
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    let mut name_font = _miq_load_font(font_path, 34);
    let mut nm = _miq_truncate_units(d, shown_name, font_path, 34, W - 200, false);
    _miq_draw_name_units(img, d, 168, 56, nm, 34, font_path, ink, "la", 1);
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            168,
            102,
            format!("@{}", shown_user),
            26,
            font_path,
            sub,
            "la",
            0,
        );
    }
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, W - 96, 268, 46, 20, 1.34);
    let mut ty = 178;
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, 48, ty, line, _size, font_path, ink, 0);
        }
        ty += lh;
    }
    let mut digest = __XlateHash::new(
        "md5",
        &{
            let __v = (shown_text).clone();
            if !(__v).is_empty() {
                __v
            } else {
                "".to_string()
            }
        }
        .as_bytes()
        .to_vec(),
    )
    .hexdigest();
    let mut nums = (0..4)
        .collect::<Vec<i64>>()
        .iter()
        .map(|i| {
            let __t = &__xlate_slice_str(
                &digest,
                Some((*i) * 4 as i64),
                Some(((*i) + 1) * 4 as i64),
                None,
            );
            let __b = 16;
            __xlate_parse_int_base(__t, __b)
        })
        .collect::<Vec<_>>();
    let mut counts = vec![
        format!(
            "{}",
            __xlate_pyformat_i64(__pymod(__xlate_index(&(nums), 0 as i64), 1000), ",")
        ),
        format!(
            "{}",
            __xlate_pyformat_i64(__pymod(__xlate_index(&(nums), 1 as i64), 5000), ",")
        ),
        format!(
            "{}",
            __xlate_pyformat_i64(__pymod(__xlate_index(&(nums), 2 as i64), 20000), ",")
        ),
        if (__pymod(__xlate_index(&(nums), 3 as i64), 3) != 0) {
            format!("{}万", __pymod(__xlate_index(&(nums), 3 as i64), 900) + 1)
        } else {
            format!(
                "{}",
                __xlate_pyformat_i64(__pymod(__xlate_index(&(nums), 3 as i64), 100000), ",")
            )
        },
    ];
    let mut row_y = 566;
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    let mut num_font = _miq_load_font(font_path, 25);
    let mut col_x = vec![70, 360, 650, 940];
    for (i, cx0) in col_x
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        let mut cy = row_y;
        if i == 0 {
            todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
            todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
            todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
        } else if i == 1 {
            todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
            todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
            todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
            todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
        } else if i == 2 {
            todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
            todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
            todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
        } else {
            for (j, bh) in {
                let __t = ((10, 17, 24));
                vec![__t.0.clone(), __t.1.clone(), __t.2.clone()].into_iter()
            }
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
            {
                (d).rectangle(
                    (cx0 + j * 10),
                    (cy + 12 - bh),
                    (cx0 + j * 10 + 6),
                    (cy + 12),
                    Some({
                        let __pilcol_1 = sub;
                        __XlatePilColor::Tuple(vec![__pilcol_1.0, __pilcol_1.1, __pilcol_1.2])
                    }),
                    None,
                    1,
                );
            }
        }
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    }
    _miq_save_png(img)
}

pub fn render_miq_rpg_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut bg = todo!(
        "UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)"
    );
    bg = todo!("UNIMPLEMENTED: PIL ImageEnhance.Brightness is unsupported (enhancement rounding is not proven pixel-identical)").enhance(0.5);
    bg = todo!("UNIMPLEMENTED: PIL Image.blend is unsupported (image type not proven)");
    let mut img = bg;
    let mut d = __XlateImageDraw { img: (img).clone() };
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    let (mut wx0, mut wy0, mut wx1, mut wy1) = (28, 392, W - 28, H - 28);
    let mut win = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut wd = __XlateImageDraw { img: (win).clone() };
    let (mut top_c, mut bot_c) = ((24, 36, 84), (8, 12, 36));
    for yy in 0..wy1 - wy0 {
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (fill shape not proven)");
    }
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (box shape not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    let mut name_font = _miq_load_font(font_path, 28);
    let mut nm = _miq_truncate_units(d, shown_name, font_path, 28, 380, false);
    let mut plate_w = ((_miq_units_width(d, nm, font_path, 28)) as i64) + 40;
    let (mut px0, mut py0) = (wx0 + 24, wy0 - 24);
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    _miq_draw_name_units(
        img,
        d,
        px0 + __floordiv(plate_w, 2),
        py0 + 24,
        nm,
        28,
        font_path,
        (255, 255, 255, 255),
        "mm",
        0,
    );
    let (mut lines, mut lh, mut _size) = _miq_fit_units(
        d,
        shown_text,
        font_path,
        wx1 - wx0 - 72,
        wy1 - wy0 - 84,
        42,
        20,
        1.34,
    );
    let mut ty = wy0 + 40;
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(
                img,
                d,
                wx0 + 36,
                ty,
                line,
                _size,
                font_path,
                (255, 255, 255, 255),
                0,
            );
        }
        ty += lh;
    }
    let (mut tx, mut ty2) = (wx1 - 58, wy1 - 44);
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    _miq_save_png(img)
}

pub fn _miq_date_str(created_at: Option<__XlateDatetime>) -> String {
    // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (jst) escape into enclosing scope (core/general/miq/miq_styles.py:399:4)
    if (created_at).is_some() {
        let mut dt = if created_at.clone().unwrap().tzinfo.is_some() {
            created_at.clone().unwrap().astimezone(jst)
        } else {
            created_at.clone().unwrap().replace()
        };
    } else {
        let mut dt = __XlateDatetime::now(Some(jst));
    }
    dt.strftime("%Y.%m.%d")
}

pub fn _miq_rng(text: String, salt: String) -> __XlateRandom {
    let mut seed = int.from_bytes(
        __xlate_slice_vec(
            &__XlateHash::new(
                "md5",
                &format!("{}:{}", salt, {
                    let __v = (text).clone();
                    if !(__v).is_empty() {
                        __v
                    } else {
                        "".to_string()
                    }
                })
                .as_bytes()
                .to_vec(),
            )
            .digest(),
            None,
            Some(8 as i64),
            None,
        ),
        "big",
    );
    random.Random(seed)
}

pub fn _miq_hash_int(text: String, salt: String) -> i64 {
    {
        let __t = &__xlate_slice_str(
            &__XlateHash::new(
                "md5",
                &format!("{}:{}", salt, {
                    let __v = (text).clone();
                    if !(__v).is_empty() {
                        __v
                    } else {
                        "".to_string()
                    }
                })
                .as_bytes()
                .to_vec(),
            )
            .hexdigest(),
            None,
            Some(8 as i64),
            None,
        );
        let __b = 16;
        __xlate_parse_int_base(__t, __b)
    }
}

pub fn _miq_special_font_path(needles: Vec<String>) -> Option<String> {
    let mut entries: Vec<PathBuf> = Vec::new();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_3: Option<Option<String>> = None;
        let mut __try_pend_4: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_2 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
            || -> Option<Option<String>> {
                entries = {
                    let __v = std::fs::read_dir(
                        &crate::core::general::miq::miq::__data__MIQ_ASSET_FONTS(),
                    )
                    .unwrap_or_else(|__e| __xlate_raise("OSError", __e.to_string()))
                    .filter_map(|__e| __e.ok().map(|__e| __e.path()))
                    .collect::<Vec<std::path::PathBuf>>()
                    .clone();
                    let __rev = false;
                    let __kf = |__xlate_elem: PathBuf| {
                        let p = __xlate_elem;
                        p.file_name()
                            .map(|__s| __s.to_string_lossy().into_owned())
                            .unwrap_or_default()
                            .to_lowercase()
                    };
                    let mut __d: Vec<_> = __v
                        .into_iter()
                        .map(|__x| (__kf(__x.clone()), __x))
                        .collect();
                    __d.sort_by(|__a, __b| {
                        let __o = __a
                            .0
                            .partial_cmp(&__b.0)
                            .unwrap_or(std::cmp::Ordering::Equal);
                        if __rev {
                            __o.reverse()
                        } else {
                            __o
                        }
                    });
                    __d.into_iter().map(|__p| __p.1).collect::<Vec<_>>()
                };
                None
            },
        ));
        match __try_res_2 {
            Ok(__r) => {
                if __r.is_some() {
                    __try_ret_3 = __r;
                } else {
                }
            }
            Err(__payload) => {
                if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                    let __exc = __exc.clone();
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_5 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Option<String>> {
                                crate::core::general::common::__data_logger()
                                    .debug(&format!("{}", "MIQ: フォント探索に失敗しました"));
                                return Some({ None });
                                None
                            },
                        ));
                        match __h_res_5 {
                            Ok(__hr) => {
                                __try_ret_3 = __hr;
                            }
                            Err(__hp) => {
                                __try_pend_4 = Some(__hp);
                            }
                        }
                    } else {
                        __try_pend_4 = Some(__payload);
                    }
                } else {
                    __try_pend_4 = Some(__payload);
                }
            }
        }
        if let Some(__p) = __try_pend_4 {
            std::panic::resume_unwind(__p);
        }
        if let Some(__v) = __try_ret_3 {
            return __v;
        }
    }
    for entry in entries {
        if (entry.is_file() && {
            let __in_lhs = entry
                .extension()
                .map(|__s| format!(".{}", __s.to_string_lossy()))
                .unwrap_or_default()
                .to_lowercase();
            let __in_t = (".ttf".to_string(), ".otf".to_string(), ".ttc".to_string());
            __in_t.0 == __in_lhs || __in_t.1 == __in_lhs || __in_t.2 == __in_lhs
        }) {
            let mut lname = entry
                .file_name()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default()
                .to_lowercase();
            if needles.iter().any(|n| lname.contains(&(*n).to_lowercase())) {
                return Some(entry.to_string_lossy().into_owned());
            }
        }
    }
    {
        None
    }
}

// UNIMPLEMENTED: return type of `_miq_circle_avatar` cannot be determined uniquely from its return statements (core/general/miq/miq_styles.py:444:0)

// UNIMPLEMENTED: return type of `_miq_rounded_avatar` cannot be determined uniquely from its return statements (core/general/miq/miq_styles.py:455:0)

// UNIMPLEMENTED: function `_miq_star4` has unannotated parameter(s): draw, cx, cy (core/general/miq/miq_styles.py:466:0)

// UNIMPLEMENTED: function `_miq_star5` has unannotated parameter(s): draw, cx, cy (core/general/miq/miq_styles.py:478:0)

// UNIMPLEMENTED: function `_miq_heart` has unannotated parameter(s): draw, cx, cy (core/general/miq/miq_styles.py:488:0)

// UNIMPLEMENTED: function `_miq_glow_lines` has unannotated parameter(s): img, lines, x, y, lh, font, core, glow (core/general/miq/miq_styles.py:498:0)

// UNIMPLEMENTED: function `_miq_glow_lines_units` has unannotated parameter(s): img, lines, y, lh, size (core/general/miq/miq_styles.py:522:0)

// UNIMPLEMENTED: function `_miq_truncate` has unannotated parameter(s): draw, font (core/general/miq/miq_styles.py:553:0)

pub fn render_miq_blueprint_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
    date_str: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut grid = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut gd = __XlateImageDraw {
        img: (grid).clone(),
    };
    for gx in (0..W + 1).step_by(24 as usize) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
    }
    for gy in (0..H + 1).step_by(24 as usize) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
    }
    for gx in (0..W + 1).step_by(120 as usize) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
    }
    for gy in (0..H + 1).step_by(120 as usize) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
    }
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
    let mut d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    let mut src = _miq_open_avatar(avatar_bytes);
    let (mut native_w, mut native_h) = src.size;
    let mut r#box = 330;
    let (mut bx, mut by) = (W - 70 - r#box, 52);
    let mut gray =
        todo!("UNIMPLEMENTED: PIL ImageOps.grayscale is unsupported (image type not proven)");
    let mut faint_mask = __XlateImage::new("L", (r#box), (r#box), __XlatePilColor::Int(44));
    img.paste((__pil_invert(&(gray))).convert("RGB"), (bx, by), faint_mask);
    let mut edges = todo!("UNIMPLEMENTED: PIL ImageOps.autocontrast is unsupported (operation is not proven pixel-identical)");
    let mut edge_mask = edges.point(|v| std::cmp::min(255, ((v * 1.9) as i64)));
    img.paste(
        __XlateImage::new(
            "RGB",
            (r#box),
            (r#box),
            __XlatePilColor::Tuple(vec![(255), (255), (255)]),
        ),
        (bx, by),
        edge_mask,
    );
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    let mut dim_y = by + r#box + 24;
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let (mut tx0, mut tx1) = (bx, bx + r#box);
    let mut ty0 = dim_y + 48;
    let mut row_h = 46;
    let mut rows = vec![
        ("NAME".to_string(), shown_name),
        (
            "ID".to_string(),
            if !(shown_user).is_empty() {
                format!("@{}", shown_user)
            } else {
                "-".to_string()
            },
        ),
        ("DATE".to_string(), {
            let __v = (date_str).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                _miq_date_str({ None })
            }
        }),
    ];
    let mut label_font = _miq_load_font(font_path, 15);
    let mut value_font = _miq_load_font(font_path, 21);
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    for (i, (label, value)) in rows
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        let mut ry = ty0 + i * row_h;
        if (i != 0) {
            todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
        }
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        let mut value = _miq_truncate_units(d, value, font_path, 21, tx1 - tx0 - 84, true);
        _miq_draw_name_units(
            img,
            d,
            tx0 + 72,
            ry + __floordiv(row_h, 2),
            value,
            21,
            font_path,
            (255, 255, 255),
            "lm",
            0,
        );
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, 620, 440, 58, 22, 1.34);
    let mut ty = __floordiv(H - ((lines).len() as i64) * lh, 2);
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, 56, ty, line, _size, font_path, (255, 255, 255), 1);
        }
        ty += lh;
    }
    _miq_save_png(img)
}

pub fn render_miq_pixel_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut d = __XlateImageDraw { img: (img).clone() };
    let mut rng = _miq_rng(shown_text, "pixel-stars".to_string());
    for _ in 0..110 {
        let (mut sx, mut sy) = (rng.randrange(0, W, 1), rng.randrange(0, 430, 1));
        let mut s = rng.choice(&vec![2, 2, 3]);
        let mut shade = rng.choice(&vec![
            (255, 255, 255, 235),
            (205, 208, 230, 200),
            (150, 155, 190, 170),
        ]);
        (d).rectangle(
            (sx),
            (sy),
            (sx + s),
            (sy + s),
            Some({
                let __pilcol_6 = shade;
                __XlatePilColor::Tuple(vec![__pilcol_6.0, __pilcol_6.1, __pilcol_6.2, __pilcol_6.3])
            }),
            None,
            1,
        );
    }
    for (salt, base_y, span, color) in {
        let __t = ((
            ("pixel-mtn-far".to_string(), 320, 110, (21, 21, 50, 255)),
            ("pixel-mtn-near".to_string(), 396, 84, (15, 15, 40, 255)),
        ));
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    } {
        let mut mrng = _miq_rng(shown_text, salt);
        let mut pts = vec![(0, H)];
        let mut x = 0;
        while x < W {
            pts.push((x, base_y + mrng.randrange(0, span, 1)));
            x += 48;
        }
        pts.push((W, base_y + mrng.randrange(0, span, 1)));
        pts.push((W, H));
        todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    }
    img = (img).convert("RGB");
    d = __XlateImageDraw { img: (img).clone() };
    let (mut wx0, mut wy0, mut wx1, mut wy1) = (24, 436, W - 24, H - 24);
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    let mut name_font = _miq_load_font(font_path, 22);
    let mut tab_name = _miq_truncate_units(d, shown_name, font_path, 22, 320, true);
    let mut tab_w = ((_miq_units_width(d, tab_name, font_path, 22)) as i64) + 28;
    let mut tab = vec![wx0 + 14, wy0 - 38, wx0 + 14 + tab_w, wy0 + 4];
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    _miq_draw_name_units(
        img,
        d,
        __floordiv(tab[(0) as usize] + tab[(2) as usize], 2),
        __floordiv(tab[(1) as usize] + tab[(3) as usize], 2),
        tab_name,
        22,
        font_path,
        (255, 255, 255),
        "mm",
        0,
    );
    let mut p_size = 148;
    let (mut px, mut py) = (wx0 + 26, wy0 + 24);
    let mut av = todo!(
        "UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)"
    );
    av = av
        .resize((30, 30), Image.BILINEAR)
        .resize((p_size, p_size), Image.NEAREST);
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    let mut tx = px + p_size + 28;
    let (mut lines, mut lh, mut _size) = _miq_fit_units(
        d,
        shown_text,
        font_path,
        wx1 - tx - 30,
        wy1 - wy0 - 56,
        38,
        16,
        1.34,
    );
    let mut ty = wy0 + 30;
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, tx, ty, line, _size, font_path, (255, 255, 255), 0);
        }
        ty += lh;
    }
    let (mut vx, mut vy) = (wx1 - 52, wy1 - 42);
    todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    _miq_save_png(img)
}

// UNIMPLEMENTED: function `_miq_vertical_columns` has unannotated parameter(s): font (core/general/miq/miq_styles.py:713:0)

// UNIMPLEMENTED: return type of `_miq_fit_vertical` cannot be determined uniquely from its return statements (core/general/miq/miq_styles.py:739:0)

// UNIMPLEMENTED: function `_miq_draw_vertical` has unannotated parameter(s): columns (core/general/miq/miq_styles.py:764:0)

pub fn render_miq_luxury_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    let mut gold = (206, 172, 102);
    let mut gold_bright = (232, 201, 128);
    let mut serif = {
        let __v = (_miq_special_font_path(vec!["ZenOldMincho".to_string()])).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            Some(__v.unwrap())
        } else {
            font_path
        }
    };
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut glow = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    img = todo!("UNIMPLEMENTED: PIL Image.blend is unsupported (image type not proven)");
    let mut d = __XlateImageDraw { img: (img).clone() };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    for (cx, cy) in ((26, 26), (W - 26, 26), (26, H - 26), (W - 26, H - 26)) {
        let mut r = 9;
        todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
    }
    let mut av_size = 148;
    let (mut ccx, mut top) = (__floordiv(W, 2), 64);
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    let mut av = _miq_circle_avatar(avatar_bytes, av_size);
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    let (mut body_top, mut body_h) = (252, 236);
    let (mut font, mut columns, mut adv_y, mut adv_x, mut _size) =
        _miq_fit_vertical(shown_text, serif, body_h, 880, 56, 22);
    let mut block_w = ((columns).len() as i64) * adv_x;
    let mut right_cx = __floordiv(W + block_w, 2) - __floordiv(adv_x, 2);
    _miq_draw_vertical(
        img,
        d,
        columns,
        right_cx,
        body_top,
        adv_y,
        adv_x,
        _size,
        serif,
        gold_bright,
        HashMap::new(),
    );
    let mut name_font = _miq_load_font(serif, 29);
    let mut disp_name = _miq_truncate_units(d, shown_name, serif, 29, 560, true);
    let mut nw = _miq_units_width(d, disp_name, serif, 29);
    let mut name_y = 540;
    let mut line_len = 64;
    let mut gap = 26;
    let mut total_w = (line_len * 2 + gap * 2 as f64) + nw;
    let mut lx = __truediv((W - total_w as f64), 2.0);
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    _miq_draw_name_units(
        img,
        d,
        lx + line_len + gap,
        name_y,
        disp_name,
        29,
        serif,
        gold_bright,
        "la",
        0,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            __floordiv(W, 2),
            name_y + 52,
            format!("@{}", shown_user),
            21,
            font_path,
            gold,
            "ma",
            0,
        );
    }
    _miq_save_png(img)
}

pub fn render_miq_tate_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    let mut ink = (34, 32, 30);
    let mut sub = (110, 104, 96);
    let mut serif = {
        let __v = (_miq_special_font_path(vec!["ZenOldMincho".to_string()])).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            Some(__v.unwrap())
        } else {
            font_path
        }
    };
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut d = __XlateImageDraw { img: (img).clone() };
    let mut av_size = 300;
    let mut av = _miq_rounded_avatar(avatar_bytes, av_size, 4);
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    (d).rectangle(
        (56),
        (56),
        (56 + av_size),
        (56 + av_size),
        None,
        Some(__XlatePilColor::Tuple(vec![(198), (190), (174)])),
        (2),
    );
    let mut name_font = _miq_load_font(font_path, 27);
    let mut disp_name = _miq_truncate_units(d, shown_name, font_path, 27, 300, true);
    let mut nw = _miq_units_width(d, disp_name, font_path, 27);
    _miq_draw_name_units(img, d, 62, 408, disp_name, 27, font_path, ink, "la", 0);
    _miq_heart(
        d,
        62.0 + nw + 22.0,
        424,
        serde_json::to_value(&(16)).unwrap(),
        (
            serde_json::to_value(&(196)).unwrap(),
            serde_json::to_value(&(80)).unwrap(),
            serde_json::to_value(&(90)).unwrap(),
        ),
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            62,
            448,
            format!("@{}", shown_user),
            21,
            font_path,
            sub,
            "la",
            0,
        );
    }
    let mut stamp = vec![56, 512, 128, 584];
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    _miq_heart(
        d,
        __floordiv(
            __xlate_index(&(stamp), 0 as i64) + __xlate_index(&(stamp), 2 as i64),
            2,
        ),
        __floordiv(
            __xlate_index(&(stamp), 1 as i64) + __xlate_index(&(stamp), 3 as i64),
            2,
        ) + 2,
        serde_json::to_value(&(40)).unwrap(),
        (
            serde_json::to_value(&(255)).unwrap(),
            serde_json::to_value(&(255)).unwrap(),
            serde_json::to_value(&(255)).unwrap(),
        ),
    );
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    let (mut body_top, mut body_h) = (84, 500);
    let (mut font, mut columns, mut adv_y, mut adv_x, mut _size) =
        _miq_fit_vertical(shown_text, serif, body_h, 620, 50, 20);
    let mut block_w = ((columns).len() as i64) * adv_x;
    let mut right_cx = 470 + __floordiv(680 - block_w, 2) + block_w - __floordiv(adv_x, 2);
    _miq_draw_vertical(
        img,
        d,
        columns,
        right_cx,
        body_top,
        adv_y,
        adv_x,
        _size,
        serif,
        ink,
        HashMap::new(),
    );
    _miq_save_png(img)
}

pub fn render_miq_novel_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
) -> Vec<u8> {
    // PIL import (subset mapped)
    let (mut W, mut H) = (MIQ_NEW_W, MIQ_NEW_H);
    let mut shown_name = {
        let __v = (_miq_display_text(Some(name))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            {
                let __v = (_miq_display_text(Some(username))).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    "unknown".to_string()
                }
            }
        }
    };
    let mut shown_user = _miq_display_text(Some(username));
    let mut shown_text = {
        let __v = (_miq_display_text(Some(text))).clone();
        if !(__v).is_empty() {
            __v
        } else {
            text
        }
    };
    let mut ink = (28, 28, 28);
    let mut sub = (120, 118, 112);
    let mut serif = {
        let __v = (_miq_special_font_path(vec!["ZenOldMincho".to_string()])).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            Some(__v.unwrap())
        } else {
            font_path
        }
    };
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut d = __XlateImageDraw { img: (img).clone() };
    let (mut body_x, mut body_w, mut body_top, mut body_h) = (64, 668, 76, 520);
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, serif, body_w, body_h, 40, 20, 1.85);
    let mut ty = body_top;
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, body_x, ty, line, _size, serif, ink, 0);
        }
        ty += lh;
    }
    let mut av_size = 300;
    let (mut ax, mut ay) = (816, 84);
    let mut shadow = __XlateImage::new(
        "RGBA",
        (av_size + 40),
        (av_size + 40),
        __XlatePilColor::Tuple(vec![(0), (0), (0), (0)]),
    );
    (__XlateImageDraw {
        img: (shadow).clone(),
    })
    .rectangle(
        (20),
        (20),
        (av_size + 20),
        (av_size + 20),
        Some(__XlatePilColor::Tuple(vec![(0), (0), (0), (90)])),
        None,
        1,
    );
    shadow = todo!(
        "UNIMPLEMENTED: PIL Image.filter is unsupported (operation is not proven pixel-identical)"
    );
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    let mut av = _miq_rounded_avatar(avatar_bytes, av_size, 6);
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    let mut name_font = _miq_load_font(font_path, 28);
    _miq_draw_name_units(
        img,
        d,
        ax,
        ay + av_size + 26,
        _miq_truncate_units(d, shown_name, font_path, 28, 320, true),
        28,
        font_path,
        ink,
        "la",
        0,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            ax,
            ay + av_size + 68,
            format!("@{}", shown_user),
            22,
            font_path,
            sub,
            "la",
            0,
        );
    }
    _miq_save_png(img)
}

fn main() {}
