//! コードネーム型チーム連想ゲームの純粋ロジックと単語バンク。
//!
//! 25 単語の盤面に、赤9・青8（先手チームが1枚多い）・中立7・暗殺者1 を割り付ける。
//! リーダーは「ヒント単語＋個数」を出し、味方はその数＋1 回まで単語を選べる。
//! 自チームの単語を全部当てるか、相手チームが当て切ると勝利。暗殺者を選んだ
//! チームは即負け。単語バンクは一般名詞のみの自作リスト。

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

// from __future__ import annotations (compile-time only)

// import random (mapped)

pub const WORD_BANK: &[&str] = &[
    "りんご",
    "みかん",
    "バナナ",
    "ぶどう",
    "もも",
    "すいか",
    "メロン",
    "レモン",
    "いちご",
    "さくらんぼ",
    "犬",
    "猫",
    "うさぎ",
    "馬",
    "牛",
    "豚",
    "鳥",
    "魚",
    "亀",
    "蛇",
    "象",
    "ライオン",
    "熊",
    "狐",
    "狸",
    "猿",
    "鹿",
    "狼",
    "蝶",
    "蜂",
    "海",
    "山",
    "川",
    "森",
    "島",
    "湖",
    "砂漠",
    "谷",
    "滝",
    "洞窟",
    "太陽",
    "月",
    "星",
    "雲",
    "雨",
    "雪",
    "雷",
    "虹",
    "風",
    "霧",
    "桜",
    "梅",
    "松",
    "竹",
    "菊",
    "紅葉",
    "薔薇",
    "向日葵",
    "朝顔",
    "たんぽぽ",
    "学校",
    "病院",
    "駅",
    "空港",
    "港",
    "城",
    "寺",
    "神社",
    "図書館",
    "美術館",
    "橋",
    "塔",
    "公園",
    "市場",
    "劇場",
    "ホテル",
    "レストラン",
    "パン屋",
    "温泉",
    "牧場",
    "電車",
    "バス",
    "飛行機",
    "船",
    "自転車",
    "バイク",
    "トラック",
    "タクシー",
    "ロケット",
    "気球",
    "傘",
    "眼鏡",
    "時計",
    "鍵",
    "椅子",
    "机",
    "ベッド",
    "鏡",
    "はさみ",
    "包丁",
    "本",
    "新聞",
    "手紙",
    "写真",
    "地図",
    "辞書",
    "ノート",
    "鉛筆",
    "消しゴム",
    "定規",
    "ギター",
    "ピアノ",
    "太鼓",
    "笛",
    "バイオリン",
    "トランペット",
    "鈴",
    "ハープ",
    "三味線",
    "琴",
    "剣",
    "盾",
    "槍",
    "弓",
    "冠",
    "指輪",
    "宝石",
    "金貨",
    "宝箱",
    "鍵穴",
    "王様",
    "女王",
    "騎士",
    "魔法使い",
    "勇者",
    "海賊",
    "忍者",
    "侍",
    "農民",
    "商人",
    "医師",
    "看護師",
    "先生",
    "警察官",
    "消防士",
    "大工",
    "漁師",
    "画家",
    "歌手",
    "選手",
    "春",
    "夏",
    "秋",
    "冬",
    "朝",
    "昼",
    "夜",
    "昨日",
    "今日",
    "明日",
    "水",
    "火",
    "土",
    "金",
    "木",
    "石",
    "鉄",
    "ガラス",
    "氷",
    "炎",
    "赤",
    "青",
    "黄",
    "緑",
    "紫",
    "黒",
    "白",
    "金色",
    "銀色",
    "桃色",
    "頭",
    "目",
    "耳",
    "鼻",
    "口",
    "手",
    "足",
    "心臓",
    "翼",
    "尻尾",
    "卵",
    "牛乳",
    "チーズ",
    "バター",
    "塩",
    "砂糖",
    "醤油",
    "味噌",
    "米",
    "麦",
    "寿司",
    "ラーメン",
    "カレー",
    "パン",
    "ケーキ",
    "クッキー",
    "飴",
    "餅",
    "蕎麦",
    "うどん",
    "東京",
    "大阪",
    "京都",
    "北海道",
    "沖縄",
    "富士山",
    "日本",
    "地球",
    "宇宙",
    "月面",
    "夢",
    "愛",
    "力",
    "光",
    "影",
    "声",
    "歌",
    "踊り",
    "涙",
    "笑顔",
    "時",
    "運命",
    "秘密",
    "約束",
    "希望",
    "勇気",
    "知恵",
    "真実",
    "嘘",
    "奇跡",
    "鐘",
    "太鼓橋",
    "旗",
    "船出",
    "収穫",
    "祭り",
    "花火",
    "雪だるま",
    "凧",
    "独楽",
];

pub const TEAMS: (&str, &str) = ("red", "blue");

pub const TEAM_LABEL: &[(&str, &str)] = &[("red", "🔴 赤チーム"), ("blue", "🔵 青チーム")];

pub const BOARD_SIZE: i64 = 25;

pub fn other_team(team: String) -> String {
    (if team.as_str() == "red" {
        "blue".to_string()
    } else {
        "red".to_string()
    })
    .to_string()
}

#[derive(Clone, Debug)]
pub struct CodenamesGame {
    pub rng: __XlateRandom,
    pub words: Option<Value>,
    pub key: Option<Value>,
    pub revealed: Vec<bool>,
    pub turn: String,
    pub phase: String,
    pub guesses_left: i64,
    pub winner: Option<Value>,
    pub loser_reason: String,
    pub last_hint: (String, i64),
}
impl CodenamesGame {
    pub fn __xlate_placeholder() -> Self {
        Self {
            rng: __XlateRandom::new_seeded(0),
            words: None,
            key: None,
            revealed: Vec::new(),
            turn: String::new(),
            phase: String::new(),
            guesses_left: 0i64,
            winner: None,
            loser_reason: String::new(),
            last_hint: (String::new(), 0i64),
        }
    }
    pub fn new(first_team: String, rng: __XlateRandom) -> Self {
        let mut __this = Self {
            rng: __XlateRandom::new_seeded(0),
            words: None,
            key: None,
            revealed: Vec::new(),
            turn: String::new(),
            phase: String::new(),
            guesses_left: 0i64,
            winner: None,
            loser_reason: String::new(),
            last_hint: (String::new(), 0i64),
        };
        __this.rng = {
            let __v = (rng).clone();
            if {
                let _ = &(__v);
                true
            } {
                __v
            } else {
                __XlateRandom::new_unseeded()
            }
        };
        __this.words =
            Some(serde_json::to_value(&(__this.rng.sample(WORD_BANK, BOARD_SIZE))).unwrap());
        let mut second = other_team(first_team);
        let mut key = ((({
            let __seq = (vec![first_team]);
            let __n = (9).max(0) as usize;
            __seq
                .iter()
                .cloned()
                .cycle()
                .take(__seq.len() * __n)
                .collect::<Vec<_>>()
        })
        .iter()
        .cloned()
        .chain(
            ({
                let __seq = (vec![second]);
                let __n = (8).max(0) as usize;
                __seq
                    .iter()
                    .cloned()
                    .cycle()
                    .take(__seq.len() * __n)
                    .collect::<Vec<_>>()
            })
            .iter()
            .cloned(),
        )
        .collect::<Vec<_>>())
        .iter()
        .cloned()
        .chain(
            ({
                let __seq = (vec!["neutral".to_string()]);
                let __n = (7).max(0) as usize;
                __seq
                    .iter()
                    .cloned()
                    .cycle()
                    .take(__seq.len() * __n)
                    .collect::<Vec<_>>()
            })
            .iter()
            .cloned(),
        )
        .collect::<Vec<_>>())
        .iter()
        .cloned()
        .chain((vec!["assassin".to_string()]).iter().cloned())
        .collect::<Vec<_>>();
        __this.rng.shuffle(&mut key);
        __this.key = Some(serde_json::to_value(&(key)).unwrap());
        __this.revealed = {
            let __seq = (vec![false]);
            let __n = (BOARD_SIZE).max(0) as usize;
            __seq
                .iter()
                .cloned()
                .cycle()
                .take(__seq.len() * __n)
                .collect::<Vec<_>>()
        };
        __this.turn = first_team;
        __this.phase = "hint".to_string();
        __this.guesses_left = 0;
        __this.winner = None;
        __this.loser_reason = "".to_string();
        __this
    }
    pub fn remaining(&mut self, team: String) -> i64 {
        self.key
            .into_iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
            .collect::<Vec<_>>()
            .into_iter()
            .filter(|(i, k)| k == team && !(__xlate_index(&self.revealed, i as i64)))
            .count() as i64
    }
    pub fn give_hint(&mut self, team: String, word: String, count: i64) {
        if self.phase.as_str() != "hint" || team != self.turn {
            __xlate_raise(
                "ValueError",
                format!("{}", "今はヒントを出せる状態ではありません"),
            );
        }
        if !(!(word).is_empty()) || !(!(word.trim().to_string()).is_empty()) {
            __xlate_raise(
                "ValueError",
                format!("{}", "ヒントの単語を入力してください"),
            );
        }
        if self
            .words
            .into_iter()
            .any(|w| word.trim().to_string() == (*w))
        {
            __xlate_raise(
                "ValueError",
                format!("{}", "盤面にある単語そのものはヒントにできません"),
            );
        }
        if count < 0 || count > 9 {
            __xlate_raise("ValueError", format!("{}", "個数は0〜9です"));
        }
        self.phase = "guess".to_string();
        self.guesses_left = count + 1;
        self.last_hint = (word.trim().to_string(), count);
    }
    pub fn guess(&mut self, team: String, index: i64) -> Value {
        if self.phase.as_str() != "guess" || team != self.turn {
            __xlate_raise("ValueError", format!("{}", "今は選べる状態ではありません"));
        }
        if !({
            let __cmp_0 = index;
            (0 <= __cmp_0) && (__cmp_0 < BOARD_SIZE)
        }) || __xlate_index(&self.revealed, index as i64)
        {
            __xlate_raise("ValueError", format!("{}", "その単語は選べません"));
        }
        self.revealed[index as usize] = true;
        let mut kind = self.key[index as usize];
        let mut event = serde_json::Value::Object(
            vec![
                (
                    ("index").to_string(),
                    serde_json::to_value(&(index)).unwrap(),
                ),
                (("word").to_string(), (self.words[index as usize]).clone()),
                (("kind").to_string(), (kind).clone()),
                (
                    ("turn_end").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (("winner").to_string(), serde_json::to_value(&(())).unwrap()),
            ]
            .into_iter()
            .collect(),
        );
        if kind.as_str() == Some("assassin") {
            self.winner = Some(serde_json::to_value(&(other_team(team))).unwrap());
            self.loser_reason = "assassin".to_string();
            self.phase = "done".to_string();
            event["winner"] = serde_json::to_value(&(self.winner)).unwrap();
            return event;
        }
        for t in {
            let __t = (TEAMS);
            vec![__t.0.clone(), __t.1.clone()].into_iter()
        } {
            if self.remaining(t.to_string()) == 0 {
                self.winner = Some(serde_json::to_value(&(t)).unwrap());
                self.phase = "done".to_string();
                event["winner"] = serde_json::to_value(&(t)).unwrap();
                return event;
            }
        }
        if kind.as_str() == Some(team.as_str()) {
            self.guesses_left -= 1;
            if self.guesses_left <= 0 {
                self._end_turn(&(event));
            }
        } else {
            self._end_turn(&(event));
        }
        event
    }
    pub fn pass_turn(&mut self, team: String) {
        if self.phase.as_str() != "guess" || team != self.turn {
            __xlate_raise("ValueError", format!("{}", "今はパスできません"));
        }
        self._end_turn(&(serde_json::Value::Object(vec![].into_iter().collect())));
    }
    pub fn _end_turn(&mut self, mut event: &Value) {
        self.turn = other_team(self.turn);
        self.phase = "hint".to_string();
        self.guesses_left = 0;
        event["turn_end"] = serde_json::to_value(&(true)).unwrap();
    }
}

fn main() {}
