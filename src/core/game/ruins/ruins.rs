//! 「アゴ遺跡の秘宝」（Incan Gold / Diamant 系チキンレース）の純ロジック。
//!
//! 構成は原典準拠を目安にした自作デッキ:
//! - 宝石カード15枚: 1,2,3,4,5,5,7,7,9,11,11,13,14,15,17（合計124）
//! - 危険カード5種×3枚=15枚: 落石/毒蛇/大蜘蛛/炎/ミイラ（テーマは汎用の遺跡表現）
//! - 秘宝（アーティファクト）: ラウンドごとに1枚だけデッキに入る（値 5,5,8,10,12）
//!
//! 進行:
//! - カードを1枚めくる。宝石なら中にいる全員で等分し、端数は道に残る。
//! - 危険は同種2枚目でバースト: 中にいる全員、そのラウンドの所持宝石を全て失い、
//!   その危険カードはゲームから除かれる。
//! - 秘宝は道に置かれる。各ステップの公開後に全員が「進む/帰る」を同時選択:
//!   帰る人は所持宝石を確定し、道の端数を帰る人で等分。1人だけ帰った場合は
//!   道の秘宝も全て獲得する。
//! - 5ラウンド行い、確定宝石の合計が多い人の勝ち。

use std::collections::HashMap;

use std::collections::HashSet;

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

// import random (mapped)

pub const TREASURES: &[i64] = &[1, 2, 3, 4, 5, 5, 7, 7, 9, 11, 11, 13, 14, 15, 17];

pub const HAZARDS: &[&str] = &["落石", "毒蛇", "大蜘蛛", "炎", "ミイラ"];

pub const HAZARD_COPIES: i64 = 3;

pub const ARTIFACT_VALUES: &[i64] = &[5, 5, 8, 10, 12];

pub const TOTAL_ROUNDS: i64 = 5;

// UNIMPLEMENTED: function build_deck: return type annotation has no Rust equivalent in v1 (core/game/ruins/ruins.py:27:0)

#[derive(Clone, Debug)]
pub struct RuinsGame {
    pub players: Vec<i64>,
    pub rng: __XlateRandom,
    pub banked: HashMap<i64, i64>,
    pub removed_hazards: HashSet<String>,
    pub round_index: i64,
    pub deck: Option<Value>,
    pub in_ruin: HashSet<i64>,
    pub carrying: HashMap<i64, i64>,
    pub path_gems: Option<Value>,
    pub path_artifacts: Vec<i64>,
    pub seen_hazards: HashMap<String, i64>,
    pub path: Vec<Value>,
    pub decisions: HashMap<i64, bool>,
    pub phase: String,
    pub last_event: Option<Value>,
}
impl RuinsGame {
    pub fn __xlate_placeholder() -> Self {
        Self {
            players: Vec::new(),
            rng: __XlateRandom::new_seeded(0),
            banked: std::collections::HashMap::new(),
            removed_hazards: std::collections::HashSet::new(),
            round_index: 0i64,
            deck: None,
            in_ruin: std::collections::HashSet::new(),
            carrying: std::collections::HashMap::new(),
            path_gems: None,
            path_artifacts: Vec::new(),
            seen_hazards: std::collections::HashMap::new(),
            path: Vec::new(),
            decisions: std::collections::HashMap::new(),
            phase: String::new(),
            last_event: None,
        }
    }
    pub fn new(players: Vec<i64>, rng: Option<__XlateRandom>) -> Self {
        let mut __this = Self {
            players: Vec::new(),
            rng: __XlateRandom::new_seeded(0),
            banked: std::collections::HashMap::new(),
            removed_hazards: std::collections::HashSet::new(),
            round_index: 0i64,
            deck: None,
            in_ruin: std::collections::HashSet::new(),
            carrying: std::collections::HashMap::new(),
            path_gems: None,
            path_artifacts: Vec::new(),
            seen_hazards: std::collections::HashMap::new(),
            path: Vec::new(),
            decisions: std::collections::HashMap::new(),
            phase: String::new(),
            last_event: None,
        };
        if ((players).len() as i64) < 3 {
            __xlate_raise("ValueError", format!("{}", "3人以上必要です"));
        }
        __this.players = players.iter().cloned().collect::<Vec<_>>();
        __this.rng = {
            let __v = (rng).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                __XlateRandom::new_unseeded()
            }
        };
        __this.banked = players
            .iter()
            .map(|uid| ((*uid), 0))
            .collect::<std::collections::HashMap<_, _>>();
        __this.removed_hazards = std::collections::HashSet::new();
        __this.round_index = -1;
        __this.deck = Some(serde_json::Value::Array(vec![]));
        __this.in_ruin = std::collections::HashSet::new();
        __this.carrying = HashMap::new();
        __this.path_gems = Some(serde_json::to_value(&(0)).unwrap());
        __this.path_artifacts = Vec::<i64>::new();
        __this.seen_hazards = HashMap::new();
        __this.path = Vec::<serde_json::Value>::new();
        __this.decisions = HashMap::new();
        __this.phase = "done".to_string();
        __this.last_event = None;
        __this
    }
    pub fn game_finished(&mut self) -> bool {
        self.round_index >= TOTAL_ROUNDS
    }
    pub fn start_round(&mut self) {
        self.round_index += 1;
        if self.game_finished() {
            self.phase = "done".to_string();
            return;
        }
        self.deck = Some(serde_json::to_value(&(build_deck(self.round_index, self.rng))).unwrap());
        for hazard in self.removed_hazards.iter().cloned() {
            for (i, card) in self
                .deck
                .into_iter()
                .enumerate()
                .map(|(__i, __x)| (__i as i64 + 0, __x))
            {
                if card == ("hazard".to_string(), hazard) {
                    // UNIMPLEMENTED: deletion from a value whose type is not statically known is unsupported (core/game/ruins/ruins.py:70:20)
                    break;
                }
            }
        }
        self.in_ruin = self
            .players
            .iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        self.carrying = self
            .players
            .iter()
            .map(|uid| ((*uid), 0))
            .collect::<std::collections::HashMap<_, _>>();
        self.path_gems = Some(serde_json::to_value(&(0)).unwrap());
        self.path_artifacts = Vec::<i64>::new();
        self.seen_hazards = HashMap::new();
        self.path = Vec::<serde_json::Value>::new();
        self.phase = "decide".to_string();
    }
    pub fn reveal(&mut self) -> Value {
        if !((self.deck).as_ref().is_some_and(|__x| __truthy(__x))) {
            return self._end_round("山札が尽きました".to_string());
        }
        let mut card = self.deck.pop();
        self.path.push(card);
        let (mut kind, mut value) = card;
        if kind == "treasure" {
            let (mut share, mut rest) = __xlate_divmod_i64(value, ((self.in_ruin).len() as i64));
            for uid in self.in_ruin.iter().cloned() {
                {
                    let __v = share;
                    let __slot = self
                        .carrying
                        .get_mut(&uid)
                        .unwrap_or_else(|| __xlate_raise("KeyError", "key not found".to_string()));
                    *__slot += __v;
                }
            }
            // UNIMPLEMENTED: augmented assignment to dynamically typed field `path_gems` is unsupported (core/game/ruins/ruins.py:91:12)
            self.last_event = Some(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("treasure")).unwrap(),
                    ),
                    (
                        ("value").to_string(),
                        serde_json::to_value(&(value)).unwrap(),
                    ),
                    (
                        ("share").to_string(),
                        serde_json::to_value(&(share)).unwrap(),
                    ),
                    (
                        ("path_gems").to_string(),
                        serde_json::to_value(&(self.path_gems)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        } else if kind == "artifact" {
            self.path_artifacts.push(value);
            self.last_event = Some(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("artifact")).unwrap(),
                    ),
                    (
                        ("value").to_string(),
                        serde_json::to_value(&(value)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        } else {
            self.seen_hazards.insert(
                value,
                self.seen_hazards.get(&value).cloned().unwrap_or(0) + 1,
            );
            if self
                .seen_hazards
                .get(&value)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", value)))
                .clone()
                >= 2
            {
                let mut lost = self
                    .in_ruin
                    .iter()
                    .map(|uid| {
                        (
                            (*uid),
                            self.carrying
                                .get(&(*uid))
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("{:?}", (*uid)))
                                })
                                .clone(),
                        )
                    })
                    .collect::<std::collections::HashMap<_, _>>();
                for uid in self.in_ruin.iter().cloned() {
                    self.carrying.insert(uid, 0);
                }
                {
                    self.removed_hazards.insert(value);
                };
                let mut event =
                    self._end_round(format!("危険「{}」が2枚目！ バーストしました", value));
                event["lost"] = serde_json::to_value(&(lost)).unwrap();
                event["hazard"] = serde_json::to_value(&(value)).unwrap();
                self.last_event = Some(event);
                return event;
            }
            self.last_event = Some(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("hazard")).unwrap(),
                    ),
                    (
                        ("value").to_string(),
                        serde_json::to_value(&(value)).unwrap(),
                    ),
                    (("count").to_string(), serde_json::to_value(&(1)).unwrap()),
                ]
                .into_iter()
                .collect(),
            ));
        }
        self.decisions = HashMap::new();
        self.phase = "decide".to_string();
        (self.last_event).unwrap()
    }
    pub fn decide(&mut self, user_id: i64, go_further: bool) -> bool {
        if self.phase.as_str() != "decide" || !self.in_ruin.contains(&user_id) {
            return false;
        }
        self.decisions.insert(user_id, go_further);
        true
    }
    pub fn all_decided(&mut self) -> bool {
        self.in_ruin
            .iter()
            .all(|uid| self.decisions.contains_key(&(*uid)))
    }
    pub fn resolve_decisions(&mut self, default_go: bool) -> Value {
        let mut leavers = vec![];
        for uid in {
            let mut __v = self.in_ruin.iter().cloned().collect::<Vec<_>>();
            let __rev = false;
            __v.sort_by(|__a, __b| {
                let __o = __a.cmp(__b);
                if __rev {
                    __o.reverse()
                } else {
                    __o
                }
            });
            __v
        } {
            if !(self.decisions.get(&uid).cloned().unwrap_or(default_go)) {
                leavers.push(uid);
            }
        }
        let mut gained: HashMap<i64, i64> = HashMap::new();
        if !(leavers).is_empty() {
            let (mut share, mut rest) =
                __xlate_divmod_i64(self.path_gems, ((leavers).len() as i64));
            for uid in leavers {
                let mut total = self
                    .carrying
                    .get(&uid)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                    .clone()
                    + share;
                let mut gained_artifacts: Vec<Value> = Vec::new();
                if __truthy(
                    &({
                        let __v = (((leavers).len() as i64) == 1).clone();
                        if __v {
                            serde_json::to_value(&(self.path_artifacts)).unwrap()
                        } else {
                            serde_json::to_value(&(__v)).unwrap()
                        }
                    }),
                ) {
                    total += self.path_artifacts.iter().cloned().sum::<i64>();
                    gained_artifacts = {
                        let __src: Vec<i64> =
                            (self.path_artifacts.iter().cloned().collect::<Vec<_>>());
                        __src
                            .into_iter()
                            .map(|__x| serde_json::to_value(&(__x)).unwrap())
                            .collect::<Vec<Value>>()
                    };
                    self.path_artifacts = Vec::<i64>::new();
                } else {
                    gained_artifacts = vec![];
                }
                {
                    let __v = total;
                    let __slot = self
                        .banked
                        .get_mut(&uid)
                        .unwrap_or_else(|| __xlate_raise("KeyError", "key not found".to_string()));
                    *__slot += __v;
                }
                gained.insert(uid, total);
                if !(gained_artifacts).is_empty() {
                    gained.insert(format!("artifact:{}", uid), gained_artifacts);
                }
                self.carrying.insert(uid, 0);
                {
                    self.in_ruin.remove(&uid);
                };
            }
            self.path_gems = Some(serde_json::to_value(&(rest)).unwrap());
        }
        self.decisions = HashMap::new();
        if !(!(self.in_ruin).is_empty()) {
            return self._end_round("全員が帰還しました".to_string());
        }
        self.phase = "decide".to_string();
        serde_json::Value::Object(
            vec![
                (
                    ("type").to_string(),
                    serde_json::to_value(&("continue")).unwrap(),
                ),
                (
                    ("leavers").to_string(),
                    serde_json::to_value(&(leavers)).unwrap(),
                ),
                (
                    ("gained").to_string(),
                    serde_json::to_value(&(gained)).unwrap(),
                ),
                (
                    ("path_gems").to_string(),
                    serde_json::to_value(&(self.path_gems)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn _end_round(&mut self, reason: String) -> Value {
        for uid in self.in_ruin.iter().cloned() {
            self.carrying.insert(uid, 0);
        }
        self.in_ruin = std::collections::HashSet::new();
        self.phase = "round_end".to_string();
        serde_json::Value::Object(
            vec![
                (
                    ("type").to_string(),
                    serde_json::to_value(&("round_end")).unwrap(),
                ),
                (
                    ("reason").to_string(),
                    serde_json::to_value(&(reason)).unwrap(),
                ),
                (
                    ("round").to_string(),
                    serde_json::to_value(&(self.round_index + 1)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn winners(&mut self) -> Vec<i64> {
        let mut best = self
            .banked
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .reduce(|__a: i64, __b: i64| {
                if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) {
                    __b
                } else {
                    __a
                }
            })
            .unwrap_or_else(|| {
                __xlate_raise("ValueError", "max() iterable argument is empty".to_string())
            });
        self.banked
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .iter()
            .filter_map(|__comp_item| {
                let (uid, v) = __comp_item.clone();
                if v == best {
                    Some(uid)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    }
}

fn main() {}
