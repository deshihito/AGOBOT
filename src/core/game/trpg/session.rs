//! AI TRPG のセッション状態（コードが正を持つ、Discord 非依存）。
//!
//! 状態は全て素の dict で JSON 化でき、game_restore にそのまま載る。
//! LLM はここにある事実（HP・判定結果・開示済み情報）を覆せない。

use std::collections::HashMap;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
}
fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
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

// import copy (mapped)

// import random (mapped)

// project import `core.game.trpg` resolved via crate::

pub const MAX_PLAYERS: i64 = 4;

#[derive(Clone, Debug, serde::Serialize)]
pub struct TrpgSession {
    pub channel_id: i64,
    pub thread_id: Option<i64>,
    pub host_id: i64,
    pub pack_id: Value,
    pub pack: Value,
    pub scenario: Value,
    pub characters: Value,
    pub phase: String,
    pub scene: Value,
    pub round: i64,
    pub declarations: Vec<Value>,
    pub pending_checks: Vec<Value>,
    pub check_results: Vec<Value>,
    pub revealed: Vec<String>,
    pub flags: HashMap<String, bool>,
    pub log: Vec<String>,
    pub resolving: bool,
}
impl TrpgSession {
    pub fn __xlate_placeholder() -> Self {
        Self {
            channel_id: 0i64,
            thread_id: None,
            host_id: 0i64,
            pack_id: serde_json::Value::Null,
            pack: serde_json::Value::Null,
            scenario: serde_json::Value::Null,
            characters: serde_json::Value::Null,
            phase: String::new(),
            scene: serde_json::Value::Null,
            round: 0i64,
            declarations: Vec::new(),
            pending_checks: Vec::new(),
            check_results: Vec::new(),
            revealed: Vec::new(),
            flags: std::collections::HashMap::new(),
            log: Vec::new(),
            resolving: false,
        }
    }
    pub fn new(
        channel_id: i64,
        thread_id: Option<i64>,
        host_id: i64,
        pack: &Value,
        scenario: &Value,
        characters: HashMap<i64, Value>,
    ) -> Self {
        Self {
            channel_id: (channel_id as i64),
            thread_id: if (thread_id).as_ref().is_some_and(|__x| (*__x != 0)) {
                Some((thread_id.unwrap() as i64))
            } else {
                {
                    let _ = (());
                    None
                }
            },
            host_id: (host_id as i64),
            pack_id: (pack)
                .get("id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                .clone(),
            pack,
            scenario,
            characters: serde_json::Value::Object(
                characters
                    .iter()
                    .map(|(__k, __v)| (__k.clone(), __v.clone()))
                    .collect::<Vec<_>>()
                    .iter()
                    .filter_map(|__comp_item| {
                        let (uid, c) = __comp_item.clone();
                        Some((format!("{}", uid), (c.clone()).clone()))
                    })
                    .collect::<serde_json::Map<_, _>>(),
            ),
            phase: "playing".to_string(),
            scene: (__get_or(
                &scenario,
                "locations",
                serde_json::to_value(&(vec!["導入".to_string()])).unwrap(),
            ))
            .get((0) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone(),
            round: 0,
            declarations: Vec::<serde_json::Value>::new(),
            pending_checks: Vec::<serde_json::Value>::new(),
            check_results: Vec::<serde_json::Value>::new(),
            revealed: Vec::<String>::new(),
            flags: HashMap::new(),
            log: Vec::<String>::new(),
            resolving: false,
        }
    }
    pub fn player_ids(&self) -> Vec<i64> {
        {
            let __v = (self.characters);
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
        .map(|uid| (uid as i64))
        .collect::<Vec<_>>()
    }
    pub fn character_of(&self, user_id: i64) -> Option<Value> {
        Some((__get(&self.characters, &format!("{}", user_id))).clone())
    }
    pub fn add_declaration(&self, user_id: i64, mut text: String) -> bool {
        if self.phase.as_str() != "playing"
            || !self.characters.get(&format!("{}", user_id)).is_some()
        {
            return false;
        }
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
        if !(!(text).is_empty()) || text.starts_with(&"//") {
            return false;
        }
        self.declarations.push(serde_json::Value::Object(
            vec![
                (
                    ("user_id").to_string(),
                    serde_json::to_value(&(user_id as i64)).unwrap(),
                ),
                (
                    ("name").to_string(),
                    (((self.characters)
                        .get(format!("{}", user_id).as_str())
                        .unwrap_or_else(|| {
                            __xlate_raise(
                                "KeyError",
                                format!("'{}'", format!("{}", user_id).as_str()),
                            )
                        })
                        .clone())
                    .get("name")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                    .clone())
                    .clone(),
                ),
                (
                    ("text").to_string(),
                    serde_json::to_value(
                        &(__xlate_slice_str(&text, None, Some(1000 as i64), None)),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
        true
    }
    pub fn set_pending_checks(&self, requests: Vec<Value>) -> Vec<Value> {
        let mut accepted: Vec<Value> = Vec::new();
        for req in {
            let __v = (requests).clone();
            if !(__v).is_empty() {
                __v
            } else {
                {
                    let __src: Vec<String> = (vec![]);
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<Vec<Value>>()
                }
            }
        } {
            if !(req.is_object()) {
                continue;
            }
            let mut user_id: i64 = 0i64;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_2: Option<Vec<Value>> = None;
                let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
                let mut __try_jump_0: u8 = 0;
                let __try_res_1 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                    || -> Option<Vec<Value>> {
                        user_id = (__get(&req, "user_id") as i64);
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
                            if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                let __h_res_4 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Vec<Value>> {
                                        {
                                            __try_jump_0 = 2;
                                            return None;
                                        }
                                        None
                                    }),
                                );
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
                if __try_jump_0 == 1 {
                    break;
                } else if __try_jump_0 == 2 {
                    continue;
                }
            }
            let mut character = self.character_of(user_id);
            if character.is_none() {
                continue;
            }
            let mut skill = __str_of(&{
                let __v = (__get(&req, "skill")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::String(("").to_string())
                }
            });
            if !(character.clone().unwrap())
                .get("skills")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "skills")))
                .clone()
                .get(&skill)
                .is_some()
                && !(character.clone().unwrap())
                    .get("abilities")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "abilities")))
                    .clone()
                    .get(&skill)
                    .is_some()
            {
                continue;
            }
            accepted.push(serde_json::Value::Object(
                vec![
                    (
                        ("user_id").to_string(),
                        serde_json::to_value(&(user_id)).unwrap(),
                    ),
                    (
                        ("skill").to_string(),
                        serde_json::to_value(&(skill)).unwrap(),
                    ),
                    (
                        ("modifier").to_string(),
                        serde_json::to_value(
                            &(std::cmp::max(
                                -50,
                                std::cmp::min(
                                    50,
                                    ({
                                        let __v = (__get(&req, "modifier")).clone();
                                        if __truthy(&(__v)) {
                                            (__v).clone()
                                        } else {
                                            serde_json::to_value(&(0)).unwrap()
                                        }
                                    } as i64),
                                ),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("require_hard").to_string(),
                        serde_json::to_value(&(__truthy(&(__get(&req, "require_hard"))))).unwrap(),
                    ),
                    (
                        ("reason").to_string(),
                        serde_json::to_value(
                            &(__xlate_slice_str(
                                &__str_of(&{
                                    let __v = (__get(&req, "reason")).clone();
                                    if __truthy(&(__v)) {
                                        (__v).clone()
                                    } else {
                                        serde_json::Value::String(("").to_string())
                                    }
                                }),
                                None,
                                Some(100 as i64),
                                None,
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        self.pending_checks = accepted.clone();
        accepted
    }
    pub fn roll_pending_check(&self, user_id: i64, rng: Option<__XlateRandom>) -> Option<Value> {
        for (index, check) in self
            .pending_checks
            .iter()
            .cloned()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            if (check)
                .get("user_id")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "user_id")))
                .clone()
                != (user_id as i64)
            {
                continue;
            }
            let mut character = self.character_of(user_id);
            let mut base = __get_or(
                &character["skills"],
                (check)
                    .get("skill")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "skill")))
                    .clone(),
                __get_or(
                    &character["abilities"],
                    (check)
                        .get("skill")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "skill")))
                        .clone(),
                    serde_json::to_value(&(0)).unwrap(),
                ),
            );
            let mut effective = std::cmp::max(
                1,
                std::cmp::min(
                    99,
                    base + (check)
                        .get("modifier")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "modifier")))
                        .clone(),
                ),
            );
            let mut roll = crate::core::game::trpg::system::roll_d100(rng);
            let mut level = crate::core::game::trpg::system::success_level(
                roll,
                effective,
                ((check)
                    .get("require_hard")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "require_hard")))
                    .clone())
                .as_bool()
                .unwrap(),
            );
            let mut result = {
                let mut __dict_5 = serde_json::Map::new();
                match &(check) {
                    serde_json::Value::Object(__dm) => {
                        for (__dk, __dv) in __dm {
                            __dict_5.insert(__dk.clone(), __dv.clone());
                        }
                    }
                    __other => {
                        __xlate_raise(
                            "TypeError",
                            format!(
                                "'{}' object is not a mapping",
                                match __other {
                                    serde_json::Value::Null => "NoneType",
                                    serde_json::Value::Bool(_) => "bool",
                                    serde_json::Value::Number(__n) =>
                                        if __n.is_i64() || __n.is_u64() {
                                            "int"
                                        } else {
                                            "float"
                                        },
                                    serde_json::Value::String(_) => "str",
                                    serde_json::Value::Array(_) => "list",
                                    serde_json::Value::Object(_) => "dict",
                                }
                            ),
                        );
                    }
                }
                __dict_5.insert(("name").to_string(), (character["name"]).clone());
                __dict_5.insert(("base").to_string(), (base).clone());
                __dict_5.insert(
                    ("effective").to_string(),
                    serde_json::to_value(&(effective)).unwrap(),
                );
                __dict_5.insert(("roll").to_string(), serde_json::to_value(&(roll)).unwrap());
                __dict_5.insert(
                    ("level").to_string(),
                    serde_json::to_value(&(level)).unwrap(),
                );
                __dict_5.insert(
                    ("level_label").to_string(),
                    serde_json::to_value(
                        &(crate::core::game::trpg::system::LEVEL_LABELS
                            .iter()
                            .find(|(__k, _)| *__k == level)
                            .map(|(_, __v)| *__v)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", level)))),
                    )
                    .unwrap(),
                );
                __dict_5.insert(
                    ("success").to_string(),
                    serde_json::to_value(&(crate::core::game::trpg::system::is_success(level)))
                        .unwrap(),
                );
                serde_json::Value::Object(__dict_5)
            };
            // UNIMPLEMENTED: statement Delete is not supported in v1 (core/game/trpg/session.py:108:12)
            self.check_results.push(result.clone());
            self.log.push(format!(
                "判定: {} の{} {}→{}",
                __str_of(&character["name"]),
                __str_of(
                    &(check)
                        .get("skill")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "skill")))
                        .clone()
                ),
                roll,
                __str_of(
                    &(result)
                        .get("level_label")
                        .unwrap_or_else(|| __xlate_raise(
                            "KeyError",
                            format!("'{}'", "level_label")
                        ))
                        .clone()
                )
            ));
            return Some(result);
        }
        {
            None
        }
    }
    pub fn apply_deltas(&self, deltas: Vec<Value>) -> Vec<String> {
        let mut applied: Vec<String> = Vec::new();
        for delta in {
            let __v = (deltas).clone();
            if !(__v).is_empty() {
                __v
            } else {
                {
                    let __src: Vec<String> = (vec![]);
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<Vec<Value>>()
                }
            }
        } {
            if !(delta.is_object()) {
                continue;
            }
            let mut kind = __get(&delta, "type");
            if kind.as_str() == Some("hp") || kind.as_str() == Some("mental") {
                let mut amount: i64 = 0i64;
                let mut user_id: i64 = 0i64;
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_8: Option<Vec<String>> = None;
                    let mut __try_pend_9: Option<Box<dyn std::any::Any + Send>> = None;
                    let mut __try_jump_6: u8 = 0;
                    let __try_res_7 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                        || -> Option<Vec<String>> {
                            user_id = (__get(&delta, "user_id") as i64);
                            amount = (__get(&delta, "amount") as i64);
                            None
                        },
                    ));
                    match __try_res_7 {
                        Ok(__r) => {
                            if __r.is_some() {
                                __try_ret_8 = __r;
                            } else {
                            }
                        }
                        Err(__payload) => {
                            if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                let __exc = __exc.clone();
                                if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                    let __h_res_10 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<Vec<String>> {
                                            {
                                                __try_jump_6 = 2;
                                                return None;
                                            }
                                            None
                                        }),
                                    );
                                    match __h_res_10 {
                                        Ok(__hr) => {
                                            __try_ret_8 = __hr;
                                        }
                                        Err(__hp) => {
                                            __try_pend_9 = Some(__hp);
                                        }
                                    }
                                } else {
                                    __try_pend_9 = Some(__payload);
                                }
                            } else {
                                __try_pend_9 = Some(__payload);
                            }
                        }
                    }
                    if let Some(__p) = __try_pend_9 {
                        std::panic::resume_unwind(__p);
                    }
                    if let Some(__v) = __try_ret_8 {
                        return __v;
                    }
                    if __try_jump_6 == 1 {
                        break;
                    } else if __try_jump_6 == 2 {
                        continue;
                    }
                }
                let mut character = self.character_of(user_id);
                if character.is_none() {
                    continue;
                }
                amount = std::cmp::max(-20, std::cmp::min(20, amount));
                if kind.as_str() == Some("hp") {
                    character.as_mut().unwrap()["hp"] = serde_json::to_value(
                        &(std::cmp::max(
                            0,
                            std::cmp::min(
                                (character.clone().unwrap())
                                    .get("max_hp")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "max_hp"))
                                    })
                                    .clone(),
                                (character.clone().unwrap())
                                    .get("hp")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "hp"))
                                    })
                                    .clone()
                                    + amount,
                            ),
                        )),
                    )
                    .unwrap();
                    applied.push(format!(
                        "{} の HP {}（{}/{}）",
                        __str_of(
                            &(character.clone().unwrap())
                                .get("name")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "name")
                                ))
                                .clone()
                        ),
                        __xlate_pyformat_i64(amount, "+d"),
                        __str_of(
                            &(character.clone().unwrap())
                                .get("hp")
                                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hp")))
                                .clone()
                        ),
                        __str_of(
                            &(character.clone().unwrap())
                                .get("max_hp")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "max_hp")
                                ))
                                .clone()
                        )
                    ));
                } else if character.clone().unwrap().get("mental").is_some() {
                    character.as_mut().unwrap()["mental"] = serde_json::to_value(
                        &(std::cmp::max(
                            0,
                            std::cmp::min(
                                (character.clone().unwrap())
                                    .get("max_mental")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "max_mental"))
                                    })
                                    .clone(),
                                (character.clone().unwrap())
                                    .get("mental")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "mental"))
                                    })
                                    .clone()
                                    + amount,
                            ),
                        )),
                    )
                    .unwrap();
                    applied.push(format!(
                        "{} の精神 {}（{}/{}）",
                        __str_of(
                            &(character.clone().unwrap())
                                .get("name")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "name")
                                ))
                                .clone()
                        ),
                        __xlate_pyformat_i64(amount, "+d"),
                        __str_of(
                            &(character.clone().unwrap())
                                .get("mental")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "mental")
                                ))
                                .clone()
                        ),
                        __str_of(
                            &(character.clone().unwrap())
                                .get("max_mental")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "max_mental")
                                ))
                                .clone()
                        )
                    ));
                }
            } else if kind.as_str() == Some("item") {
                let mut user_id: i64 = 0i64;
                {
                    __xlate_install_exc_hook();
                    let mut __try_ret_13: Option<Vec<String>> = None;
                    let mut __try_pend_14: Option<Box<dyn std::any::Any + Send>> = None;
                    let mut __try_jump_11: u8 = 0;
                    let __try_res_12 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                        || -> Option<Vec<String>> {
                            user_id = (__get(&delta, "user_id") as i64);
                            None
                        },
                    ));
                    match __try_res_12 {
                        Ok(__r) => {
                            if __r.is_some() {
                                __try_ret_13 = __r;
                            } else {
                            }
                        }
                        Err(__payload) => {
                            if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                                let __exc = __exc.clone();
                                if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                    let __h_res_15 = std::panic::catch_unwind(
                                        std::panic::AssertUnwindSafe(|| -> Option<Vec<String>> {
                                            {
                                                __try_jump_11 = 2;
                                                return None;
                                            }
                                            None
                                        }),
                                    );
                                    match __h_res_15 {
                                        Ok(__hr) => {
                                            __try_ret_13 = __hr;
                                        }
                                        Err(__hp) => {
                                            __try_pend_14 = Some(__hp);
                                        }
                                    }
                                } else {
                                    __try_pend_14 = Some(__payload);
                                }
                            } else {
                                __try_pend_14 = Some(__payload);
                            }
                        }
                    }
                    if let Some(__p) = __try_pend_14 {
                        std::panic::resume_unwind(__p);
                    }
                    if let Some(__v) = __try_ret_13 {
                        return __v;
                    }
                    if __try_jump_11 == 1 {
                        break;
                    } else if __try_jump_11 == 2 {
                        continue;
                    }
                }
                let mut character = self.character_of(user_id);
                let mut item = __xlate_slice_str(
                    &__str_of(&{
                        let __v = (__get(&delta, "item")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::Value::String(("").to_string())
                        }
                    }),
                    None,
                    Some(50 as i64),
                    None,
                );
                if character.is_none() || !(!(item).is_empty()) {
                    continue;
                }
                if __truthy(&(__get(&delta, "remove"))) {
                    if (character.clone().unwrap())
                        .get("items")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "items")))
                        .clone()
                        .get(&item)
                        .is_some()
                    {
                        (character.clone().unwrap())
                            .get("items")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "items")))
                            .clone()
                            .remove(item);
                        applied.push(format!(
                            "{} は {} を失った",
                            __str_of(
                                &(character.clone().unwrap())
                                    .get("name")
                                    .unwrap_or_else(|| __xlate_raise(
                                        "KeyError",
                                        format!("'{}'", "name")
                                    ))
                                    .clone()
                            ),
                            item
                        ));
                    }
                } else if !(character.clone().unwrap())
                    .get("items")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "items")))
                    .clone()
                    .get(&item)
                    .is_some()
                {
                    (character.clone().unwrap())
                        .get("items")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "items")))
                        .clone()
                        .push(item.clone());
                    applied.push(format!(
                        "{} は {} を手に入れた",
                        __str_of(
                            &(character.clone().unwrap())
                                .get("name")
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", "name")
                                ))
                                .clone()
                        ),
                        item
                    ));
                }
            } else if kind.as_str() == Some("flag") {
                let mut name = __xlate_slice_str(
                    &__str_of(&{
                        let __v = (__get(&delta, "name")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::Value::String(("").to_string())
                        }
                    }),
                    None,
                    Some(50 as i64),
                    None,
                );
                if !(name).is_empty() {
                    self.flags.insert(
                        name,
                        __truthy(
                            &(__get_or(&delta, "value", serde_json::to_value(&(true)).unwrap())),
                        ),
                    );
                }
            } else if kind.as_str() == Some("scene") {
                let mut name = __xlate_slice_str(
                    &__str_of(&{
                        let __v = (__get(&delta, "name")).clone();
                        if __truthy(&(__v)) {
                            (__v).clone()
                        } else {
                            serde_json::Value::String(("").to_string())
                        }
                    }),
                    None,
                    Some(50 as i64),
                    None,
                );
                if !(name).is_empty() {
                    self.scene = serde_json::to_value(&(name.clone())).unwrap();
                    applied.push(format!("場面は「{}」へ移った", name));
                }
            }
        }
        applied
    }
    pub fn reveal(&self, clue_ids: Vec<String>) -> Vec<String> {
        let mut texts = vec![];
        for clue in {
            let __v = (__get_or(&self.scenario, "clues", serde_json::Value::Array(vec![])));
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
            if {
                let __v = (clue_ids).clone();
                if !(__v).is_empty() {
                    __v
                } else {
                    vec![]
                }
            }
            .contains(&(__get(&clue, "id")))
                && !self.revealed.contains(
                    &(__str_of(
                        &((clue)
                            .get("id")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                            .clone()),
                    )),
                )
            {
                self.revealed.push(__str_of(
                    &((clue)
                        .get("id")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                        .clone()),
                ));
                texts.push(
                    (clue)
                        .get("text")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "text")))
                        .clone(),
                );
            }
        }
        texts
    }
    pub fn party_status_text(&self) -> String {
        let mut lines = vec![format!(
            "場面: {}（{}ラウンド目）",
            __str_of(&self.scene),
            self.round
        )];
        for character in self.characters.as_object().unwrap().values() {
            let mut line = format!(
                "{}（{}）HP {}/{}",
                __str_of(
                    &(character)
                        .get("name")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                        .clone()
                ),
                __str_of(
                    &(character)
                        .get("occupation")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "occupation")))
                        .clone()
                ),
                __str_of(
                    &(character)
                        .get("hp")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hp")))
                        .clone()
                ),
                __str_of(
                    &(character)
                        .get("max_hp")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "max_hp")))
                        .clone()
                )
            );
            if character.get("mental").is_some() {
                line.push_str(&format!(
                    " 精神 {}/{}",
                    __str_of(
                        &(character)
                            .get("mental")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "mental")))
                            .clone()
                    ),
                    __str_of(
                        &(character)
                            .get("max_mental")
                            .unwrap_or_else(|| __xlate_raise(
                                "KeyError",
                                format!("'{}'", "max_mental")
                            ))
                            .clone()
                    )
                ));
            }
            if __truthy(
                &((character)
                    .get("items")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "items")))
                    .clone()),
            ) {
                line.push_str(&format!(
                    "{}{}",
                    " 所持: ",
                    (character)
                        .get("items")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "items")))
                        .clone()
                        .join("、")
                ));
            }
            lines.push(line.clone());
        }
        lines.join("\n")
    }
    pub fn to_dict(&self) -> Value {
        serde_json::Value::Object(
            vec![
                (
                    ("channel_id").to_string(),
                    serde_json::to_value(&(self.channel_id)).unwrap(),
                ),
                (
                    ("thread_id").to_string(),
                    serde_json::to_value(&(self.thread_id)).unwrap(),
                ),
                (
                    ("host_id").to_string(),
                    serde_json::to_value(&(self.host_id)).unwrap(),
                ),
                (("pack_id").to_string(), (self.pack_id).clone()),
                (("scenario").to_string(), (self.scenario).clone()),
                (("characters").to_string(), (self.characters).clone()),
                (
                    ("phase").to_string(),
                    serde_json::to_value(&(self.phase)).unwrap(),
                ),
                (("scene").to_string(), (self.scene).clone()),
                (
                    ("round").to_string(),
                    serde_json::to_value(&(self.round)).unwrap(),
                ),
                (
                    ("pending_checks").to_string(),
                    serde_json::to_value(&(self.pending_checks)).unwrap(),
                ),
                (
                    ("check_results").to_string(),
                    serde_json::to_value(&(self.check_results)).unwrap(),
                ),
                (
                    ("revealed").to_string(),
                    serde_json::to_value(&(self.revealed)).unwrap(),
                ),
                (
                    ("flags").to_string(),
                    serde_json::to_value(&(self.flags)).unwrap(),
                ),
                (
                    ("log").to_string(),
                    serde_json::to_value(
                        &(__xlate_slice_vec(&self.log, Some(-20 as i64), None, None)),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn from_dict(data: &Value, pack: &Value) -> TrpgSession {
        let mut session = cls();
        session.phase = __get_str(&data, "phase", "playing");
        session.scene = __get_or(
            &data,
            "scene",
            serde_json::to_value(&(session.scene)).unwrap(),
        );
        session.round = __get_or(&data, "round", serde_json::to_value(&(0)).unwrap());
        session.pending_checks =
            __get_or(&data, "pending_checks", serde_json::Value::Array(vec![]));
        session.check_results = __get_or(&data, "check_results", serde_json::Value::Array(vec![]));
        session.revealed = __get_or(&data, "revealed", serde_json::Value::Array(vec![]));
        session.flags = __get_or(
            &data,
            "flags",
            serde_json::Value::Object(vec![].into_iter().collect()),
        );
        session.log = __get_or(&data, "log", serde_json::Value::Array(vec![]));
        session
    }
}

fn main() {}
