//! クイズ大会の問題バンクと問題供給インターフェース。
//!
//! v1 は同梱バンクのみ（一般常識レベル、自作問題）。将来 AI 生成などに
//! 差し替える場合は QuizSource を実装したクラスを用意し、
//! ``default_source()`` の戻り値を差し替えるだけでよい。

use std::collections::HashSet;

use serde_json::Value;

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
struct __XlateMt19937 { mt: [u32; 624], index: usize }
impl __XlateMt19937 {
    fn from_seed_words(key: &[u32]) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = 19650218u32;
        for i in 1..624 {
            mt[i] = 1812433253u32.wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_add(i as u32);
        }
        let mut i: usize = 1;
        let mut j: usize = 0;
        let k = if 624 > key.len() { 624 } else { key.len() };
        for _ in 0..k {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1664525u32)))
                .wrapping_add(key[j]).wrapping_add(j as u32);
            i += 1; j += 1;
            if i >= 624 { mt[0] = mt[623]; i = 1; }
            if j >= key.len() { j = 0; }
        }
        for _ in 0..623 {
            mt[i] = (mt[i] ^ ((mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_mul(1566083941u32)))
                .wrapping_sub(i as u32);
            i += 1;
            if i >= 624 { mt[0] = mt[623]; i = 1; }
        }
        mt[0] = 0x80000000u32;
        Self { mt, index: 624 }
    }
    fn from_u128(mut v: u128) -> Self {
        let mut key = Vec::new();
        while v > 0 { key.push((v & 0xffffffff) as u32); v >>= 32; }
        if key.is_empty() { key.push(0); }
        Self::from_seed_words(&key)
    }
    fn from_i64(seed: i64) -> Self { Self::from_u128(seed.unsigned_abs() as u128) }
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
        if k == 0 { return 0; }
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
        if n <= 1 { return 0; }
        let k = 128 - n.leading_zeros();
        loop {
            let r = self.getrandbits_u128(k);
            if r < n { return r; }
        }
    }
    fn randbelow(&mut self, n: u64) -> u64 { self.randbelow_u128(n as u128) as u64 }
}
fn __xlate_rng() -> &'static std::sync::Mutex<__XlateMt19937> {
    static RNG: std::sync::OnceLock<std::sync::Mutex<__XlateMt19937>> = std::sync::OnceLock::new();
    RNG.get_or_init(|| {
        let ns = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos() as i64).unwrap_or(0);
        std::sync::Mutex::new(__XlateMt19937::from_i64(ns))
    })
}
fn __xlate_rand_seed(seed: i64) { *__xlate_rng().lock().unwrap() = __XlateMt19937::from_i64(seed); }
fn __xlate_rand_seed_u128(seed: u128) { *__xlate_rng().lock().unwrap() = __XlateMt19937::from_u128(seed); }
fn __xlate_rand_random() -> f64 { __xlate_rng().lock().unwrap().genrand_res53() }
fn __xlate_rand_uniform(a: f64, b: f64) -> f64 { a + (b - a) * __xlate_rand_random() }
fn __xlate_rand_randint(a: i64, b: i64) -> i64 {
    if a > b { __xlate_raise("ValueError", "empty range for randrange()".to_string()); }
    let span: u128 = (b as i128 - a as i128 + 1) as u128;
    let r = __xlate_rng().lock().unwrap().randbelow_u128(span);
    (a as i128 + r as i128) as i64
}
fn __xlate_rand_randrange(start: i64, stop: i64, step: i64) -> i64 {
    if step == 0 { __xlate_raise("ValueError", "zero step for randrange()".to_string()); }
    let width = stop as i128 - start as i128;
    let n = if step > 0 && width > 0 { (width + step as i128 - 1) / step as i128 }
            else if step < 0 && width < 0 { (width + step as i128 + 1) / step as i128 }
            else { __xlate_raise("ValueError", "empty range for randrange()".to_string()); };
    let r = __xlate_rng().lock().unwrap().randbelow_u128(n as u128);
    (start as i128 + (step as i128) * (r as i128)) as i64
}
fn __xlate_rand_choice<T: Clone>(xs: &[T]) -> T {
    if xs.is_empty() { __xlate_raise("IndexError", "Cannot choose from an empty sequence".to_string()); }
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
            mt: std::rc::Rc::new(std::cell::RefCell::new(
                __XlateMt19937::from_i64(__seed),
            )),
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
        *self.mt.borrow_mut() = std::mem::replace(
            &mut *__fresh.mt.borrow_mut(),
            __XlateMt19937::from_i64(0),
        );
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
            __xlate_raise(
                "ValueError",
                "empty range for randrange()".to_string(),
            );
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
            __xlate_raise(
                "ValueError",
                "empty range for randrange()".to_string(),
            )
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
    fn sample_counts<T: Clone>(
        &self,
        __pop: &[T],
        __k: i64,
        __counts: &[i64],
    ) -> Vec<T> {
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
            __xlate_raise(
                "ValueError",
                "Total of weights must be finite".to_string(),
            );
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
            __xlate_raise(
                "ValueError",
                "empty range for randrange()".to_string(),
            );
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
            __xlate_raise(
                "ValueError",
                "empty range for randrange()".to_string(),
            )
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
fn __xlate_rand_sample_counts<T: Clone>(
    __pop: &[T],
    __k: i64,
    __counts: &[i64],
) -> Vec<T> {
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



// import random (mapped)

pub fn __data_QUESTIONS() -> &'static Vec<Value> {
    static DATA: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| vec![serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("一般常識")).unwrap()), (("q").to_string(), serde_json::to_value(&("日本の首都はどこでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("大阪").to_string()), serde_json::Value::String(("東京").to_string()), serde_json::Value::String(("京都").to_string()), serde_json::Value::String(("名古屋").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("一般常識")).unwrap()), (("q").to_string(), serde_json::to_value(&("1年は何日あるでしょう（うるう年でない年）？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("360日").to_string()), serde_json::Value::String(("365日").to_string()), serde_json::Value::String(("366日").to_string()), serde_json::Value::String(("364日").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("一般常識")).unwrap()), (("q").to_string(), serde_json::to_value(&("日本の紙幣で、千円札の肖像は誰でしょう（2024年からの新紙幣）？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("北里柴三郎").to_string()), serde_json::Value::String(("津田梅子").to_string()), serde_json::Value::String(("渋沢栄一").to_string()), serde_json::Value::String(("夏目漱石").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(0)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("一般常識")).unwrap()), (("q").to_string(), serde_json::to_value(&("水の化学式はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("CO2").to_string()), serde_json::Value::String(("O2").to_string()), serde_json::Value::String(("H2O").to_string()), serde_json::Value::String(("NaCl").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("一般常識")).unwrap()), (("q").to_string(), serde_json::to_value(&("電話の緊急通報（警察）は何番でしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("110番").to_string()), serde_json::Value::String(("119番").to_string()), serde_json::Value::String(("104番").to_string()), serde_json::Value::String(("117番").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(0)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("一般常識")).unwrap()), (("q").to_string(), serde_json::to_value(&("1ダースは何個でしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("10個").to_string()), serde_json::Value::String(("12個").to_string()), serde_json::Value::String(("20個").to_string()), serde_json::Value::String(("24個").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("一般常識")).unwrap()), (("q").to_string(), serde_json::to_value(&("将棋の駒で、最初から2枚あるのはどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("飛車").to_string()), serde_json::Value::String(("角行").to_string()), serde_json::Value::String(("金将").to_string()), serde_json::Value::String(("王将").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("一般常識")).unwrap()), (("q").to_string(), serde_json::to_value(&("日本の国鳥はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("ツル").to_string()), serde_json::Value::String(("キジ").to_string()), serde_json::Value::String(("トキ").to_string()), serde_json::Value::String(("ハト").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("科学")).unwrap()), (("q").to_string(), serde_json::to_value(&("地球から一番近い恒星はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("シリウス").to_string()), serde_json::Value::String(("太陽").to_string()), serde_json::Value::String(("北極星").to_string()), serde_json::Value::String(("ベガ").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("科学")).unwrap()), (("q").to_string(), serde_json::to_value(&("光の速さはおよそ秒速何kmでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("約300km").to_string()), serde_json::Value::String(("約3,000km").to_string()), serde_json::Value::String(("約30,000km").to_string()), serde_json::Value::String(("約300,000km").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(3)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("科学")).unwrap()), (("q").to_string(), serde_json::to_value(&("人間の体で、骨の数は成人でおよそいくつでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("約100個").to_string()), serde_json::Value::String(("約200個").to_string()), serde_json::Value::String(("約400個").to_string()), serde_json::Value::String(("約600個").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("科学")).unwrap()), (("q").to_string(), serde_json::to_value(&("元素記号「Fe」は何の元素でしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("金").to_string()), serde_json::Value::String(("銀").to_string()), serde_json::Value::String(("鉄").to_string()), serde_json::Value::String(("銅").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("科学")).unwrap()), (("q").to_string(), serde_json::to_value(&("絶対零度は摂氏でおよそ何度でしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("-100度").to_string()), serde_json::Value::String(("-173度").to_string()), serde_json::Value::String(("-273度").to_string()), serde_json::Value::String(("-373度").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("科学")).unwrap()), (("q").to_string(), serde_json::to_value(&("植物が光合成で吸収する気体はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("酸素").to_string()), serde_json::Value::String(("窒素").to_string()), serde_json::Value::String(("二酸化炭素").to_string()), serde_json::Value::String(("水素").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("科学")).unwrap()), (("q").to_string(), serde_json::to_value(&("月が地球を1周する周期はおよそ何日でしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("約7日").to_string()), serde_json::Value::String(("約14日").to_string()), serde_json::Value::String(("約27日").to_string()), serde_json::Value::String(("約60日").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("科学")).unwrap()), (("q").to_string(), serde_json::to_value(&("音が伝わらないのはどんな場所でしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("水中").to_string()), serde_json::Value::String(("真空中").to_string()), serde_json::Value::String(("鉄の中").to_string()), serde_json::Value::String(("空気中").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("歴史・地理")).unwrap()), (("q").to_string(), serde_json::to_value(&("日本で一番高い山はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("北岳").to_string()), serde_json::Value::String(("富士山").to_string()), serde_json::Value::String(("槍ヶ岳").to_string()), serde_json::Value::String(("白馬岳").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("歴史・地理")).unwrap()), (("q").to_string(), serde_json::to_value(&("江戸幕府を開いたのは誰でしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("織田信長").to_string()), serde_json::Value::String(("豊臣秀吉").to_string()), serde_json::Value::String(("徳川家康").to_string()), serde_json::Value::String(("源頼朝").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("歴史・地理")).unwrap()), (("q").to_string(), serde_json::to_value(&("世界で一番大きい大陸はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("アフリカ大陸").to_string()), serde_json::Value::String(("ユーラシア大陸").to_string()), serde_json::Value::String(("北アメリカ大陸").to_string()), serde_json::Value::String(("南アメリカ大陸").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("歴史・地理")).unwrap()), (("q").to_string(), serde_json::to_value(&("鎌倉幕府が成立したのは何年とされるでしょう（現在の通説）？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("1192年").to_string()), serde_json::Value::String(("1185年").to_string()), serde_json::Value::String(("1333年").to_string()), serde_json::Value::String(("1603年").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("歴史・地理")).unwrap()), (("q").to_string(), serde_json::to_value(&("エジプトのピラミッドで有名な川はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("ナイル川").to_string()), serde_json::Value::String(("アマゾン川").to_string()), serde_json::Value::String(("ドナウ川").to_string()), serde_json::Value::String(("黄河").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(0)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("歴史・地理")).unwrap()), (("q").to_string(), serde_json::to_value(&("日本の都道府県で一番面積が大きいのはどこでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("岩手県").to_string()), serde_json::Value::String(("北海道").to_string()), serde_json::Value::String(("長野県").to_string()), serde_json::Value::String(("福島県").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("歴史・地理")).unwrap()), (("q").to_string(), serde_json::to_value(&("第二次世界大戦が終わった年はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("1943年").to_string()), serde_json::Value::String(("1944年").to_string()), serde_json::Value::String(("1945年").to_string()), serde_json::Value::String(("1946年").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("歴史・地理")).unwrap()), (("q").to_string(), serde_json::to_value(&("オーストラリアの首都はどこでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("シドニー").to_string()), serde_json::Value::String(("メルボルン").to_string()), serde_json::Value::String(("キャンベラ").to_string()), serde_json::Value::String(("パース").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("言葉・文化")).unwrap()), (("q").to_string(), serde_json::to_value(&("「犬も歩けば棒に当たる」の意味として近いのはどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("何かすれば災いや幸運に遭う").to_string()), serde_json::Value::String(("散歩は危険である").to_string()), serde_json::Value::String(("犬は棒が好きである").to_string()), serde_json::Value::String(("歩くと疲れる").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(0)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("言葉・文化")).unwrap()), (("q").to_string(), serde_json::to_value(&("英語で「ありがとう」を意味するのはどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("Hello").to_string()), serde_json::Value::String(("Thank you").to_string()), serde_json::Value::String(("Sorry").to_string()), serde_json::Value::String(("Please").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("言葉・文化")).unwrap()), (("q").to_string(), serde_json::to_value(&("『源氏物語』の作者は誰でしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("清少納言").to_string()), serde_json::Value::String(("紫式部").to_string()), serde_json::Value::String(("小野小町").to_string()), serde_json::Value::String(("和泉式部").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("言葉・文化")).unwrap()), (("q").to_string(), serde_json::to_value(&("俳句の基本の音数はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("5・7・5").to_string()), serde_json::Value::String(("7・7・5").to_string()), serde_json::Value::String(("5・5・7").to_string()), serde_json::Value::String(("7・5・7").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(0)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("言葉・文化")).unwrap()), (("q").to_string(), serde_json::to_value(&("「蛙の子は蛙」は何のたとえでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("努力は実る").to_string()), serde_json::Value::String(("子は親に似る").to_string()), serde_json::Value::String(("自然は美しい").to_string()), serde_json::Value::String(("成長は早い").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("言葉・文化")).unwrap()), (("q").to_string(), serde_json::to_value(&("フランス語で「こんにちは」はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("Gracias").to_string()), serde_json::Value::String(("Bonjour").to_string()), serde_json::Value::String(("Ciao").to_string()), serde_json::Value::String(("Danke").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("言葉・文化")).unwrap()), (("q").to_string(), serde_json::to_value(&("日本の国歌の題名はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("君が代").to_string()), serde_json::Value::String(("ふるさと").to_string()), serde_json::Value::String(("さくら").to_string()), serde_json::Value::String(("荒城の月").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(0)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("言葉・文化")).unwrap()), (("q").to_string(), serde_json::to_value(&("竹取物語で、竹の中から生まれた姫の名前はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("かぐや姫").to_string()), serde_json::Value::String(("乙姫").to_string()), serde_json::Value::String(("織姫").to_string()), serde_json::Value::String(("雪女").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(0)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("スポーツ・芸能")).unwrap()), (("q").to_string(), serde_json::to_value(&("サッカーの試合で、1チームがフィールドに出す選手は何人でしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("9人").to_string()), serde_json::Value::String(("10人").to_string()), serde_json::Value::String(("11人").to_string()), serde_json::Value::String(("12人").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("スポーツ・芸能")).unwrap()), (("q").to_string(), serde_json::to_value(&("オリンピックの五輪マークの輪は何色あるでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("4色").to_string()), serde_json::Value::String(("5色").to_string()), serde_json::Value::String(("6色").to_string()), serde_json::Value::String(("7色").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("スポーツ・芸能")).unwrap()), (("q").to_string(), serde_json::to_value(&("野球で満塁ホームランを打つと何点入るでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("2点").to_string()), serde_json::Value::String(("3点").to_string()), serde_json::Value::String(("4点").to_string()), serde_json::Value::String(("5点").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("スポーツ・芸能")).unwrap()), (("q").to_string(), serde_json::to_value(&("マラソンの距離はおよそ何kmでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("約32km").to_string()), serde_json::Value::String(("約37km").to_string()), serde_json::Value::String(("約42km").to_string()), serde_json::Value::String(("約47km").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("スポーツ・芸能")).unwrap()), (("q").to_string(), serde_json::to_value(&("将棋と並ぶ代表的なボードゲームで、白と黒の石を使うのはどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("囲碁").to_string()), serde_json::Value::String(("チェス").to_string()), serde_json::Value::String(("オセロ").to_string()), serde_json::Value::String(("麻雀").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(0)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("スポーツ・芸能")).unwrap()), (("q").to_string(), serde_json::to_value(&("テニスの試合で、ゲームを取るのに必要なポイントの最小数はどれでしょう（デュースなし）？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("2ポイント").to_string()), serde_json::Value::String(("3ポイント").to_string()), serde_json::Value::String(("4ポイント").to_string()), serde_json::Value::String(("5ポイント").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("スポーツ・芸能")).unwrap()), (("q").to_string(), serde_json::to_value(&("相撲の最高位はどれでしょう？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("大関").to_string()), serde_json::Value::String(("横綱").to_string()), serde_json::Value::String(("関脇").to_string()), serde_json::Value::String(("小結").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(1)).unwrap())].into_iter().collect()), serde_json::Value::Object(vec![(("category").to_string(), serde_json::to_value(&("スポーツ・芸能")).unwrap()), (("q").to_string(), serde_json::to_value(&("バレーボールで、1セット取るのに必要な点数は通常何点でしょう（最終セット除く）？")).unwrap()), (("choices").to_string(), serde_json::to_value(&(serde_json::Value::Array(vec![serde_json::Value::String(("15点").to_string()), serde_json::Value::String(("21点").to_string()), serde_json::Value::String(("25点").to_string()), serde_json::Value::String(("30点").to_string())]))).unwrap()), (("answer").to_string(), serde_json::to_value(&(2)).unwrap())].into_iter().collect())])
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct QuizSource {
}
impl QuizSource {
    pub fn __xlate_placeholder() -> Self { Self {  } }
    pub fn get_questions(&self, count: i64, rng: __XlateRandom) -> Vec<Value> {
        __xlate_raise("NotImplementedError", String::new());
    }
}

// UNIMPLEMENTED: class BankQuizSource: inheritance from QuizSource is not supported in v1 (core/game/quiz/quiz_bank.py:69:0)

pub fn default_source() -> QuizSource {
    BankQuizSource::new(())
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut CATEGORIES = { let mut __v = __data_QUESTIONS().iter().map(|q| ((*q)).get("category").unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "category"))).clone()).collect::<std::collections::HashSet<_>>().iter().cloned().collect::<Vec<_>>(); let __rev = false; __v.sort_by(|__a, __b| { let __o = __a.cmp(__b); if __rev { __o.reverse() } else { __o } }); __v };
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
