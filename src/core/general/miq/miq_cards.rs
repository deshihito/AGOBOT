//! MIQ のスタイル別レンダラ（トレカ・ネオン・ダーク・ポップ・パステル・チケット・ノート）。元 cogs/general.py から分割。

use serde_json::Value;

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
// UNIMPLEMENTED: project import `miq` has unresolved symbol(s): MIQ_NEW_H, MIQ_NEW_W, _miq_draw_name_units, _miq_draw_units_line, _miq_fit_units, _miq_load_font, _miq_mix, _miq_open_avatar, _miq_render_emoji_unit, _miq_save_png, _miq_truncate_units, _miq_unit_width, _miq_wrap_units (core/general/miq/miq_cards.py:6:0)

pub use crate::core::general::miq::miq_styles::_miq_circle_avatar;
pub use crate::core::general::miq::miq_styles::_miq_date_str;
pub use crate::core::general::miq::miq_styles::_miq_hash_int;
pub use crate::core::general::miq::miq_styles::_miq_heart;
pub use crate::core::general::miq::miq_styles::_miq_rng;
pub use crate::core::general::miq::miq_styles::_miq_rounded_avatar;
pub use crate::core::general::miq::miq_styles::_miq_special_font_path;
// UNIMPLEMENTED: project import `miq_styles` has unresolved symbol(s): _miq_glow_lines, _miq_glow_lines_units, _miq_star4, _miq_star5 (core/general/miq/miq_cards.py:14:0)

pub const _MIQ_CARD_RARITIES: (
    (i64, (i64, i64), f64, &str),
    (i64, (i64, i64), f64, &str),
    (i64, (i64, i64), f64, &str),
    (i64, (i64, i64), f64, &str),
) = (
    (70, (1, 3), 1.0, "normal"),
    (20, (3, 4), 1.6, "rare"),
    (7, (4, 5), 2.4, "super"),
    (3, (5, 5), 3.6, "ultra"),
);

pub const _MIQ_CARD_FRAME_STOPS: &[(&str, &[(i64, i64, i64)])] = &[
    (
        "normal",
        &[
            (255, 80, 120),
            (255, 170, 40),
            (250, 235, 90),
            (90, 220, 120),
            (70, 170, 255),
            (170, 100, 255),
        ],
    ),
    (
        "rare",
        &[
            (70, 140, 255),
            (60, 200, 255),
            (140, 240, 255),
            (80, 160, 255),
            (150, 120, 255),
            (50, 110, 240),
        ],
    ),
    (
        "super",
        &[
            (255, 216, 92),
            (255, 178, 40),
            (255, 242, 175),
            (232, 164, 32),
            (255, 205, 80),
            (214, 144, 24),
        ],
    ),
    (
        "ultra",
        &[
            (255, 40, 110),
            (255, 150, 0),
            (255, 255, 40),
            (40, 255, 110),
            (0, 190, 255),
            (190, 60, 255),
        ],
    ),
];

// UNIMPLEMENTED: return type of `_miq_pick_card_rarity` cannot be determined uniquely from its return statements (core/general/miq/miq_cards.py:39:0)

pub fn render_miq_card_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
    date_str: Option<String>,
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
    // UNIMPLEMENTED: assignment target is unsupported (core/general/miq/miq_cards.py:53:4)
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut bd = __XlateImageDraw { img: (img).clone() };
    for yy in 0..H {
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (fill shape not proven)");
    }
    let mut sparkle_layer =
        todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut sd = __XlateImageDraw {
        img: (sparkle_layer).clone(),
    };
    let mut srng = _miq_rng(shown_text, "card-bg".to_string());
    for _ in 0..26 {
        let (mut sx, mut sy) = (srng.randrange(0, W, 1), srng.randrange(0, H, 1));
        _miq_star4(
            sd,
            sx,
            sy,
            srng.choice(&vec![4, 6, 8]),
            (255, 255, 255, srng.choice(&vec![90, 140, 190])),
            (),
            2,
        );
        todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    }
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
    let mut d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let (mut cx0, mut cy0, mut cw, mut ch) = (40, 30, 368, 615);
    let mut grad = __XlateImage::new("RGB", (cw), (ch), __XlatePilColor::Int(0));
    let mut gstops = _MIQ_CARD_FRAME_STOPS
        .iter()
        .find(|(__k, _)| *__k == frame_key)
        .map(|(_, __v)| *__v)
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", frame_key)));
    let mut gdraw = __XlateImageDraw {
        img: (grad).clone(),
    };
    for gx in 0..cw {
        let mut t = __truediv((gx as f64), (std::cmp::max(1, cw - 1) as f64));
        let mut pos = t * (((gstops).len() as i64) - 1 as f64);
        let mut i0 = std::cmp::min(((gstops).len() as i64) - 2, ((pos) as i64));
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (fill shape not proven)");
    }
    let mut cmask = __XlateImage::new("L", (cw), (ch), __XlatePilColor::Int(0));
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    img.paste(grad, (cx0, cy0), cmask);
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let (mut ix0, mut iy0, mut ix1, mut iy1) = (cx0 + 11, cy0 + 11, cx0 + cw - 11, cy0 + ch - 11);
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    let mut band = vec![ix0 + 12, iy0 + 12, ix1 - 12, iy0 + 64];
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    let mut name_font = _miq_load_font(font_path, 23);
    let mut band_name = _miq_truncate_units(d, shown_name, font_path, 23, 190, true);
    _miq_draw_name_units(
        img,
        d,
        __xlate_index(&(band), 0 as i64) + 14,
        __floordiv(
            __xlate_index(&(band), 1 as i64) + __xlate_index(&(band), 3 as i64),
            2,
        ),
        band_name,
        23,
        font_path,
        (255, 255, 255),
        "lm",
        1,
    );
    let mut star_n = star_lo
        + __pymod(
            _miq_hash_int(shown_text, "card-stars".to_string()),
            star_hi - star_lo + 1,
        );
    for i in 0..star_n {
        _miq_star5(
            d,
            __xlate_index(&(band), 2 as i64) - 18 - i * 27,
            __floordiv(
                __xlate_index(&(band), 1 as i64) + __xlate_index(&(band), 3 as i64),
                2,
            ),
            11,
            (245, 197, 66),
        );
    }
    let (mut ax0, mut ay0, mut ax1, mut ay1) = (
        ix0 + 12,
        __xlate_index(&(band), 3 as i64) + 12,
        ix1 - 12,
        __xlate_index(&(band), 3 as i64) + 334,
    );
    let mut av = todo!(
        "UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)"
    );
    img.paste(av, (ax0, ay0));
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    (d).rectangle(
        (ax0),
        (ay0),
        (ax1),
        (ay1),
        None,
        Some(__XlatePilColor::Tuple(vec![(40), (40), (52)])),
        (2),
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            ax0,
            ay1 + 14,
            format!("@{}", shown_user),
            20,
            font_path,
            (96, 96, 108),
            "la",
            0,
        );
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut atk = 100 + __pymod(_miq_hash_int(shown_text, "card-atk".to_string()), 9900);
    let mut dfn = 100 + __pymod(_miq_hash_int(shown_text, "card-def".to_string()), 9900);
    if stat_mult != 1.0 {
        atk = std::cmp::min(9999, ((100 + (atk - 100) * stat_mult) as i64));
        dfn = std::cmp::min(9999, ((100 + (dfn - 100) * stat_mult) as i64));
    }
    let mut stat_font = _miq_load_font(font_path, 24);
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    if {
        let __in_lhs = frame_key;
        let __in_t = ("super".to_string(), "ultra".to_string());
        __in_t.0 == __in_lhs || __in_t.1 == __in_lhs
    } {
        let mut fx = _miq_rng(shown_text, "card-rare-fx".to_string());
        let mut fx_layer =
            todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
        let mut fd = __XlateImageDraw {
            img: (fx_layer).clone(),
        };
        for _ in 0..10 {
            let mut fx_x = fx.randrange(cx0 + cw + 30, W - 20, 1);
            let mut fx_y = fx.randrange(30, H - 30, 1);
            _miq_star4(
                fd,
                fx_x,
                fx_y,
                fx.choice(&vec![6, 9, 12]),
                (245, 197, 66, 200),
                (),
                2,
            );
        }
        img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
        d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    }
    if frame_key == "ultra" {
        let mut sheen = __XlateImage::new(
            "RGBA",
            (cw),
            (ch),
            __XlatePilColor::Tuple(vec![(0), (0), (0), (0)]),
        );
        let mut shd = __XlateImageDraw {
            img: (sheen).clone(),
        };
        for sx in (-ch..cw + ch).step_by(54 as usize) {
            todo!("UNIMPLEMENTED: PIL ImageDraw.polygon is unsupported (rasterisation is not proven pixel-identical)");
        }
        img.paste(todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB"), (cx0, cy0), cmask);
        d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    }
    let mut serif = {
        let __v = (_miq_special_font_path(vec!["ZenOldMincho".to_string()])).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            Some(__v.unwrap())
        } else {
            font_path
        }
    };
    let mut tx = cx0 + cw + 46;
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, serif, W - tx - 50, 300, 56, 22, 1.34);
    let mut ty = 150;
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, tx, ty, line, _size, serif, (255, 255, 255), 0);
        }
        ty += lh;
    }
    let mut sig_font = _miq_load_font(serif, 27);
    _miq_draw_name_units(
        img,
        d,
        tx,
        528,
        _miq_truncate_units(d, format!("― {}", shown_name), serif, 27, W - tx - 50, true),
        27,
        serif,
        (235, 230, 250),
        "la",
        0,
    );
    _miq_star4(d, tx + 6, 586, 9, (255, 255, 255, 255), (), 2);
    _miq_save_png(img)
}

pub fn render_miq_neon_png(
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
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut bd = __XlateImageDraw { img: (img).clone() };
    for yy in 0..H {
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (fill shape not proven)");
    }
    let mut d = __XlateImageDraw { img: (img).clone() };
    let (mut ccx, mut ccy, mut r) = (884, 330, 186);
    let mut glow = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    glow = todo!(
        "UNIMPLEMENTED: PIL Image.filter is unsupported (operation is not proven pixel-identical)"
    );
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)");
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
    let mut av = _miq_circle_avatar(avatar_bytes, r * 2);
    img.paste(av, (ccx - r, ccy - r), av);
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, 540, 360, 58, 22, 1.34);
    let mut ty = std::cmp::max(90, __floordiv(470 - ((lines).len() as i64) * lh, 2) + 40);
    img = _miq_glow_lines_units(
        img,
        lines,
        64,
        ty,
        lh,
        _size,
        font_path,
        (196, 255, 255),
        (0, 224, 255),
        9,
    );
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let mut name_font = _miq_load_font(font_path, 30);
    shown_name = _miq_truncate_units(d, shown_name, font_path, 30, 540, true);
    let mut name_lines = _miq_wrap_units(d, shown_name, font_path, 30, 540);
    img = _miq_glow_lines_units(
        img,
        name_lines,
        64,
        548,
        40,
        30,
        font_path,
        (255, 190, 248),
        (255, 43, 214),
        7,
    );
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            64,
            596,
            format!("@{}", shown_user),
            22,
            font_path,
            (168, 168, 186),
            "la",
            0,
        );
    }
    _miq_save_png(img)
}

pub fn render_miq_dark_png(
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
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut img = todo!(
        "UNIMPLEMENTED: PIL ImageOps.fit is unsupported (operation is not proven pixel-identical)"
    );
    img = (todo!("UNIMPLEMENTED: PIL ImageOps.grayscale is unsupported (image type not proven)"))
        .convert("RGB");
    img = todo!("UNIMPLEMENTED: PIL ImageEnhance.Brightness is unsupported (enhancement rounding is not proven pixel-identical)").enhance(0.85);
    img = todo!("UNIMPLEMENTED: PIL ImageEnhance.Contrast is unsupported (enhancement rounding is not proven pixel-identical)").enhance(1.06);
    let mut shade = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut shd = __XlateImageDraw {
        img: (shade).clone(),
    };
    for yy in 0..H {
        if yy < 260 {
            continue;
        }
        let mut alpha = ((__truediv(
            (238 * (yy - 260) as f64),
            (std::cmp::max(1, H - 260) as f64),
        )) as i64);
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
    }
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
    let mut d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, 830, 290, 64, 24, 1.34);
    let mut ty = 472 - ((lines).len() as i64) * lh;
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, 56, ty, line, _size, font_path, (255, 255, 255), 2);
        }
        ty += lh;
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    let mut name_font = _miq_load_font(font_path, 29);
    _miq_draw_name_units(
        img,
        d,
        56,
        512,
        _miq_truncate_units(d, shown_name, font_path, 29, 700, true),
        29,
        font_path,
        (255, 255, 255),
        "la",
        1,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            56,
            552,
            format!("@{}", shown_user),
            21,
            font_path,
            (203, 203, 203),
            "la",
            0,
        );
    }
    _miq_save_png(img)
}

pub fn render_miq_pop_png(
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
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut d = __XlateImageDraw { img: (img).clone() };
    for gx in (14..W).step_by(27 as usize) {
        for gy in (14..H).step_by(27 as usize) {
            todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
        }
    }
    let mut card = vec![36, 64, 800, 610];
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    _miq_star4(d, 798, 56, 30, (255, 255, 255), (0, 0, 0), 3);
    let mut dela = {
        let __v = (_miq_special_font_path(vec!["DelaGothicOne".to_string()])).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            Some(__v.unwrap())
        } else {
            font_path
        }
    };
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, dela, 684, 420, 54, 22, 1.34);
    let mut ty = __floordiv(
        __xlate_index(&(card), 1 as i64) + __xlate_index(&(card), 3 as i64),
        2,
    ) - __floordiv(((lines).len() as i64) * lh, 2);
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, 74, ty, line, _size, dela, (10, 10, 10), 0);
        }
        ty += lh;
    }
    let mut av_box = vec![848, 88, 1140, 380];
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    let mut av = _miq_rounded_avatar(
        avatar_bytes,
        __xlate_index(&(av_box), 2 as i64) - __xlate_index(&(av_box), 0 as i64),
        18,
    );
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    let mut pill = vec![848, 420, 1140, 484];
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    let mut name_font = _miq_load_font(font_path, 25);
    let mut pill_name = _miq_truncate_units(d, shown_name, font_path, 25, 252, true);
    _miq_draw_name_units(
        img,
        d,
        __floordiv(
            __xlate_index(&(pill), 0 as i64) + __xlate_index(&(pill), 2 as i64),
            2,
        ),
        __floordiv(
            __xlate_index(&(pill), 1 as i64) + __xlate_index(&(pill), 3 as i64),
            2,
        ),
        pill_name,
        25,
        font_path,
        (10, 10, 10),
        "mm",
        0,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            __floordiv(
                __xlate_index(&(pill), 0 as i64) + __xlate_index(&(pill), 2 as i64),
                2,
            ),
            522,
            _miq_truncate_units(d, format!("@{}", shown_user), font_path, 23, 280, true),
            23,
            font_path,
            (10, 10, 10),
            "ma",
            1,
        );
    }
    _miq_save_png(img)
}

pub fn render_miq_pastel_png(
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
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut bd = __XlateImageDraw { img: (img).clone() };
    let mut stops = vec![(253, 216, 233), (216, 206, 245), (188, 226, 250)];
    for gx in 0..W {
        let mut t = __truediv((gx as f64), (std::cmp::max(1, W - 1) as f64));
        if t < 0.5 {
            let mut c = _miq_mix(
                __xlate_index(&(stops), 0 as i64),
                __xlate_index(&(stops), 1 as i64),
                t * 2,
            );
        } else {
            let mut c = _miq_mix(
                __xlate_index(&(stops), 1 as i64),
                __xlate_index(&(stops), 2 as i64),
                (t - 0.5) * 2,
            );
        }
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (fill shape not proven)");
    }
    let mut dots = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut dd = __XlateImageDraw {
        img: (dots).clone(),
    };
    for gx in (15..W).step_by(30 as usize) {
        for gy in (15..H).step_by(30 as usize) {
            todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
        }
    }
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
    let mut d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    _miq_heart(
        d,
        serde_json::to_value(&(676)).unwrap(),
        108,
        46,
        (248, 130, 175),
    );
    _miq_heart(
        d,
        serde_json::to_value(&(796)).unwrap(),
        74,
        26,
        (250, 205, 80),
    );
    _miq_star4(d, 876, 156, 17, (255, 255, 255), (), 2);
    _miq_star4(d, 1078, 108, 21, (250, 205, 80), (), 2);
    _miq_star4(d, 726, 470, 19, (110, 220, 190), (), 2);
    _miq_star4(d, 1128, 500, 25, (248, 130, 175), (), 2);
    let (mut ccx, mut ccy) = (922, 302);
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    let mut av = _miq_circle_avatar(avatar_bytes, 318);
    img.paste(av, (ccx - 159, ccy - 159), av);
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let mut name_font = _miq_load_font(font_path, 24);
    let mut pill_name = _miq_truncate_units(d, shown_name, font_path, 24, 300, true);
    let mut tw = _miq_units_width(d, pill_name, font_path, 24);
    let mut pill = vec![
        (ccx as f64) - __truediv(tw, 2.0) - 26.0,
        506.0,
        (ccx as f64) + __truediv(tw, 2.0) + 26.0,
        552.0,
    ];
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    _miq_draw_name_units(
        img,
        d,
        ccx,
        529,
        pill_name,
        24,
        font_path,
        (238, 108, 160),
        "mm",
        0,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            ccx,
            574,
            format!("@{}", shown_user),
            20,
            font_path,
            (122, 126, 152),
            "ma",
            0,
        );
    }
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, 576, 380, 47, 20, 1.34);
    let mut ty = __floordiv(H - ((lines).len() as i64) * lh, 2);
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, 60, ty, line, _size, font_path, (76, 74, 98), 0);
        }
        ty += lh;
    }
    _miq_save_png(img)
}

pub const _MIQ_TICKET_PALETTES: (
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
    (
        i64,
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
        (i64, i64, i64),
    ),
) = (
    (
        52,
        (37, 41, 17),
        (96, 104, 44),
        (246, 242, 230),
        (84, 90, 38),
    ),
    (
        12,
        (46, 22, 22),
        (150, 44, 44),
        (248, 238, 232),
        (150, 44, 44),
    ),
    (
        12,
        (16, 28, 48),
        (44, 84, 150),
        (236, 242, 250),
        (44, 84, 150),
    ),
    (
        12,
        (34, 20, 52),
        (106, 62, 160),
        (242, 238, 250),
        (106, 62, 160),
    ),
    (
        7,
        (16, 16, 16),
        (24, 24, 24),
        (240, 234, 214),
        (148, 114, 40),
    ),
    (
        5,
        (66, 30, 48),
        (214, 96, 140),
        (252, 240, 246),
        (196, 70, 118),
    ),
);

// UNIMPLEMENTED: return type of `_miq_pick_ticket_palette` cannot be determined uniquely from its return statements (core/general/miq/miq_cards.py:366:0)

pub fn render_miq_ticket_png(
    avatar_bytes: Option<Vec<u8>>,
    text: String,
    name: String,
    username: String,
    font_path: Option<String>,
    date_str: Option<String>,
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
    let (mut _weight, mut bg_color, mut band_color, mut paper_color, mut accent_color) =
        _miq_pick_ticket_palette({ None });
    let mut ink = (22, 22, 20);
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let (mut tx0, mut ty0, mut tx1, mut ty1) = (52, 150, 1148, 525);
    let mut ticket = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut td = __XlateImageDraw {
        img: (ticket).clone(),
    };
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (fill shape not proven)");
    let mut tmask = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    (ticket).putalpha_img(&(tmask));
    (img).paste(&(ticket), (0), (0), Some(&(ticket)));
    let mut d = __XlateImageDraw { img: (img).clone() };
    let mut perf_x = 928;
    for yy in (ty0 + 18..ty1 - 16).step_by(18 as usize) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    let mut head_font = _miq_load_font(font_path, 20);
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let mut no_str = format!(
        "No.{}",
        100000 + __pymod(_miq_hash_int(shown_text, "ticket-no".to_string()), 900000)
    );
    todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, font_path, 786, 176, 50, 21, 1.34);
    let mut ty = 226;
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, 94, ty, line, _size, font_path, ink, 1);
        }
        ty += lh;
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    let mut label_font = _miq_load_font(font_path, 15);
    let mut value_font = _miq_load_font(font_path, 22);
    let mut seat = format!(
        "{}-{}",
        __xlate_chr(
            __xlate_ord(&"A") + __pymod(_miq_hash_int(shown_text, "ticket-seat".to_string()), 26)
        ),
        1 + __pymod(_miq_hash_int(shown_text, "ticket-seat2".to_string()), 20)
    );
    let mut cols = vec![
        (
            94,
            "GUEST".to_string(),
            _miq_truncate_units(d, shown_name, font_path, 22, 240, true),
        ),
        (380, "DATE".to_string(), {
            let __v = (date_str).clone();
            if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                __v.unwrap()
            } else {
                _miq_date_str({ None })
            }
        }),
        (640, "SEAT".to_string(), seat),
    ];
    for (col_x, label, value) in cols {
        todo!("UNIMPLEMENTED: PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical)");
        _miq_draw_name_units(img, d, col_x, 482, value, 22, font_path, ink, "la", 0);
    }
    let (mut scx, mut scy) = (1038, 250);
    todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    let mut av = _miq_circle_avatar(avatar_bytes, 124);
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    if !(shown_user).is_empty() {
        let mut user_font = _miq_load_font(font_path, 20);
        _miq_draw_name_units(
            img,
            d,
            scx,
            338,
            _miq_truncate_units(d, format!("@{}", shown_user), font_path, 20, 190, true),
            20,
            font_path,
            ink,
            "ma",
            0,
        );
    }
    let mut brng = _miq_rng(shown_text, "ticket-barcode".to_string());
    let mut bx = 964;
    while bx < 1106 {
        let mut bw = brng.choice(&vec![2, 3, 4, 6]);
        if brng.random() < 0.78 {
            (d).rectangle(
                (bx),
                (418),
                (bx + bw),
                (496),
                Some(__XlatePilColor::Tuple(vec![(15), (15), (15)])),
                None,
                1,
            );
        }
        bx += bw + brng.choice(&vec![2, 3, 4]);
    }
    _miq_save_png(img)
}

pub fn render_miq_note_png(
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
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    let mut d = __XlateImageDraw { img: (img).clone() };
    for yy in (64..H).step_by(44 as usize) {
        todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (points shape not proven)");
    }
    todo!("UNIMPLEMENTED: PIL ImageDraw.line is unsupported (only width=1 Bresenham rasterisation is proven pixel-identical)");
    for hy in {
        let __t = ((180, 480));
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    } {
        todo!("UNIMPLEMENTED: PIL ImageDraw.ellipse is unsupported (rasterisation is not proven pixel-identical)");
    }
    let mut hand = {
        let __v = (_miq_special_font_path(vec!["YuseiMagic".to_string()])).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            Some(__v.unwrap())
        } else {
            font_path
        }
    };
    let (mut lines, mut lh, mut _size) =
        _miq_fit_units(d, shown_text, hand, 586, 340, 46, 20, 1.34);
    let mut ty = __floordiv(H - ((lines).len() as i64) * lh, 2);
    for line in lines {
        if !(line).is_empty() {
            d = _miq_draw_units_line(img, d, 150, ty, line, _size, hand, (40, 54, 112), 0);
        }
        ty += lh;
    }
    let mut src = _miq_open_avatar(avatar_bytes);
    let mut photo = __XlateImage::new(
        "RGBA",
        (332),
        (366),
        __XlatePilColor::Tuple(vec![(0), (0), (0), (0)]),
    );
    (__XlateImageDraw {
        img: (photo).clone(),
    })
    .rectangle(
        (0),
        (0),
        (332),
        (366),
        Some(__XlatePilColor::Tuple(vec![(255), (255), (255), (255)])),
        None,
        1,
    );
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    let mut rot = todo!(
        "UNIMPLEMENTED: PIL Image.rotate is unsupported (operation is not proven pixel-identical)"
    );
    let mut shadow = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rectangle is unsupported (box shape not proven)");
    todo!("UNIMPLEMENTED: PIL Image.putalpha is unsupported (alpha shape not proven)");
    let mut shadow_rgb =
        todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    (shadow_rgb).putalpha_img(&(__xlate_index(&((shadow).split()), -1 as i64)));
    (img).paste(&(shadow_rgb), (796), (76), Some(&(shadow_rgb)));
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    let mut tape = __XlateImage::new(
        "RGBA",
        (150),
        (40),
        __XlatePilColor::Tuple(vec![(250), (231), (150), (190)]),
    );
    tape = todo!(
        "UNIMPLEMENTED: PIL Image.rotate is unsupported (operation is not proven pixel-identical)"
    );
    todo!("UNIMPLEMENTED: PIL Image.paste is unsupported (source type not proven)");
    d = __XlateImageDraw { img: (img).clone() };
    _miq_star4(d, 758, 452, 14, (40, 54, 112), (), 2);
    let mut name_font = _miq_load_font(hand, 26);
    let mut disp_name = _miq_truncate_units(d, shown_name, hand, 26, 330, true);
    let mut tw = _miq_units_width(d, disp_name, hand, 26);
    (d).rectangle(
        (800),
        (470),
        ((800.0 + tw + 16.0) as i64),
        (506),
        Some(__XlatePilColor::Tuple(vec![(255), (236), (130), (150)])),
        None,
        1,
    );
    _miq_draw_name_units(img, d, 808, 474, disp_name, 26, hand, (32, 36, 60), "la", 0);
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            808,
            516,
            format!("@{}", shown_user),
            19,
            font_path,
            (115, 115, 125),
            "la",
            0,
        );
    }
    _miq_save_png(if (img).mode().as_str() == "RGBA" {
        (img).convert("RGB")
    } else {
        img
    })
}

// UNIMPLEMENTED: function `_miq_glass_wrap` has unannotated parameter(s): emoji_path (core/general/miq/miq_cards.py:515:0)

// UNIMPLEMENTED: function `_miq_glass_draw_line` has unannotated parameter(s): img, emoji_path (core/general/miq/miq_cards.py:537:0)

pub fn render_miq_glass_png(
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
    let mut mesh = __XlateImage::new("RGB", (2), (2), __XlatePilColor::Int(0));
    (mesh).putpixel((0), (0), __XlatePilColor::Tuple(vec![(18), (186), (168)]));
    (mesh).putpixel((1), (0), __XlatePilColor::Tuple(vec![(96), (58), (208)]));
    (mesh).putpixel((0), (1), __XlatePilColor::Tuple(vec![(219), (66), (138)]));
    (mesh).putpixel((1), (1), __XlatePilColor::Tuple(vec![(52), (84), (196)]));
    let mut img = todo!("UNIMPLEMENTED: PIL Image.resize is unsupported (resampling filter is not proven pixel-identical)");
    let mut card = vec![64, 104, W - 64, H - 104];
    let mut region = img.crop(card.into_iter().collect::<Vec<_>>()).filter(todo!("UNIMPLEMENTED: PIL ImageFilter.GaussianBlur is unsupported (filter kernel is not proven pixel-identical)")).convert("RGBA");
    region = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)");
    let mut mask = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    img.paste(
        region.convert("RGB"),
        (card[(0) as usize], card[(1) as usize]),
        mask,
    );
    let mut frame = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (size shape not proven)");
    todo!("UNIMPLEMENTED: PIL ImageDraw.rounded_rectangle is unsupported (rasterisation is not proven pixel-identical)");
    img = todo!("UNIMPLEMENTED: PIL Image.alpha_composite is unsupported (rounding is not proven pixel-identical)").convert("RGB");
    let mut d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let mut av_size = 92;
    let (mut ax, mut ay) = (card[(0) as usize] + 52, card[(1) as usize] + 46);
    let mut av = _miq_circle_avatar(avatar_bytes, av_size);
    img.paste(av, (ax, ay), av);
    d = todo!("UNIMPLEMENTED: PIL ImageDraw.Draw is unsupported (image type not proven)");
    let mut name_font = _miq_load_font(font_path, 34);
    let mut disp_name = _miq_truncate_units(d, shown_name, font_path, 34, 760, true);
    _miq_draw_name_units(
        img,
        d,
        ax + av_size + 26,
        ay + 4,
        disp_name,
        34,
        font_path,
        (255, 255, 255),
        "la",
        1,
    );
    if !(shown_user).is_empty() {
        _miq_draw_name_units(
            img,
            d,
            ax + av_size + 26,
            ay + 52,
            format!("@{}", shown_user),
            23,
            font_path,
            (235, 238, 250),
            "la",
            0,
        );
    }
    let mut emoji_path = ();
    {
        __xlate_install_exc_hook();
        let mut __try_ret_1: Option<Vec<u8>> = None;
        let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_0 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Vec<u8>> {
                use crate::core::general::miq::miq_line::_miq_unicode_emoji_supported;
                if _miq_unicode_emoji_supported() {
                    emoji_path = _miq_emoji_font_path();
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
                    if __xlate_exc_matches(&__exc, "Exception") {
                        let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<Vec<u8>> {
                                crate::core::general::common::__data_logger().debug(&format!(
                                    "{}",
                                    "MIQ: Unicode絵文字対応の判定に失敗しました"
                                ));
                                emoji_path = ();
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
    let (mut body_x, mut body_w) = (
        card[(0) as usize] + 52,
        card[(2) as usize] - card[(0) as usize] - 104,
    );
    let (mut body_top, mut body_h) = (
        card[(1) as usize] + 196,
        card[(3) as usize] - card[(1) as usize] - 196 - 44,
    );
    let mut size = 54;
    while true {
        let mut chain = _miq_fallback_fonts(font_path, size);
        let mut lines = _miq_glass_wrap(d, shown_text, chain, size, emoji_path, body_w);
        let mut lh = (((size as f64) * 1.42) as i64);
        if (((lines).len() as i64) * lh <= body_h || size <= 24) {
            break;
        }
        size -= 2;
    }
    let mut max_lines = std::cmp::max(1, __floordiv(body_h, lh));
    if ((lines).len() as i64) > max_lines {
        let mut lines = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
    }
    let mut ty = body_top;
    for line in lines {
        d = _miq_glass_draw_line(
            img,
            d,
            body_x,
            ty,
            line,
            size,
            chain,
            emoji_path,
            (255, 255, 255),
        );
        ty += lh;
    }
    _miq_save_png(img)
}

fn main() {}
