//! 「めんどうパス」（Cockroach Poker 系の押し付け合いブラフゲーム）の純ロジック。
//!
//! ルール（AGO版）: 害虫カードを「めんどうな用事」カードに読み替えた。
//! - 用事カード8種×各4枚の山から、1人5枚ずつだけ配る（残りは使わない）。
//!   配り切る旧仕様だと1ゲームが長くなりすぎたための短縮（レビュー対応
//!   2026-11-06）。負け条件（同じ用事4枚）・種×4枚の構造は維持する。
//! - 手番の人は手札1枚を裏向きで相手に渡し、「これは『○○』だ」と宣言する
//!   （宣言は嘘でもよい）。
//! - 渡された人は次のどれかを選ぶ:
//!   (a)「本当だと思う」: 宣言が本当なら渡した人が、外れていれば自分が引き取る。
//!   (b)「嘘だと思う」: 宣言が嘘なら渡した人が、本当なら自分が引き取る。
//!   (c)「回す」: 中身を自分だけ見て、まだこのカードを持っていない別の人に
//!       宣言し直して渡す。全員が一度持ったカードは最後の人が引き取るしかない。
//! - 引き取ったカードは表向きで自分の前に置く。同じ用事が4枚溜まった人の負け。
//!   チェーン開始時に手札が無い人も負け。敗者以外は全員勝ち。

use std::collections::HashMap;

use std::collections::HashSet;

type Counter = Vec<(String, i64)>;

use serde_json::Value;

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

// import random (mapped)

// import collections (mapped)

pub const KINDS: &[&str] = &[
    "宿題",
    "残業",
    "掃除当番",
    "ゴミ出し",
    "買い出し",
    "プレゼン",
    "修理",
    "洗濯",
];

pub const COPIES: i64 = 4;

pub const LOSE_COUNT: i64 = 4;

pub const DEAL_PER_PLAYER: i64 = 5;

pub struct MendouGame {
    pub players: Vec<i64>,
    pub rng: Option<Value>,
    pub dealt_total: i64,
    pub excluded_total: Option<Value>,
    pub hands: HashMap<i64, Counter>,
    pub fronts: HashMap<i64, Counter>,
    pub card: Option<String>,
    pub passer: Option<i64>,
    pub holder: Option<i64>,
    pub declaration: Option<String>,
    pub visited: HashSet<i64>,
    pub starter: i64,
    pub loser: Option<i64>,
    pub last_result: Option<Value>,
}
impl MendouGame {
    pub fn __xlate_placeholder() -> Self {
        Self {
            players: Vec::new(),
            rng: None,
            dealt_total: 0i64,
            excluded_total: None,
            hands: std::collections::HashMap::new(),
            fronts: std::collections::HashMap::new(),
            card: None,
            passer: None,
            holder: None,
            declaration: None,
            visited: std::collections::HashSet::new(),
            starter: 0i64,
            loser: None,
            last_result: None,
        }
    }
    pub fn new(players: Vec<i64>, rng: Value) -> Self {
        let mut __this = Self {
            players: Vec::new(),
            rng: None,
            dealt_total: 0i64,
            excluded_total: None,
            hands: std::collections::HashMap::new(),
            fronts: std::collections::HashMap::new(),
            card: None,
            passer: None,
            holder: None,
            declaration: None,
            visited: std::collections::HashSet::new(),
            starter: 0i64,
            loser: None,
            last_result: None,
        };
        if ((players).len() as i64) < 2 {
            __xlate_raise("ValueError", format!("{}", "2人以上必要です"));
        }
        __this.players = players.iter().cloned().collect::<Vec<_>>();
        __this.rng = Some(serde_json::to_value(&(if rng.is_some() { rng } else { todo!("UNIMPLEMENTED: stdlib module used as a value is unsupported outside method dispatch") })).unwrap());
        let mut deck =
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
        __this.rng.shuffle(deck);
        __this.dealt_total = std::cmp::min(
            ((deck).len() as i64),
            DEAL_PER_PLAYER * ((__this.players).len() as i64),
        );
        __this.excluded_total =
            Some(serde_json::to_value(&(((deck).len() as i64) - __this.dealt_total)).unwrap());
        __this.hands = __this
            .players
            .iter()
            .map(|uid| ((*uid), Vec::<(String, i64)>::new()))
            .collect::<std::collections::HashMap<_, _>>();
        for (i, kind) in todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported").into_iter().enumerate().map(|(__i, __x)| (__i as i64 + 0, __x)) {
            { let __k = kind; if let Some(__e) = __this.hands.get(&__xlate_index(&__this.players, __pymod(i, ((__this.players).len() as i64)) as i64)).unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", __xlate_index(&__this.players, __pymod(i, ((__this.players).len() as i64)) as i64)))).clone().iter_mut().find(|(__ck, _)| *__ck == __k) { __e.1 += 1; } else { __this.hands.get(&__xlate_index(&__this.players, __pymod(i, ((__this.players).len() as i64)) as i64)).unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", __xlate_index(&__this.players, __pymod(i, ((__this.players).len() as i64)) as i64)))).clone().push((__k, 1)); } }
        }
        __this.fronts = __this
            .players
            .iter()
            .map(|uid| ((*uid), Vec::<(String, i64)>::new()))
            .collect::<std::collections::HashMap<_, _>>();
        __this.card = None;
        __this.passer = None;
        __this.holder = None;
        __this.declaration = None;
        __this.visited = std::collections::HashSet::new();
        __this.starter = __xlate_index(&__this.players, 0 as i64);
        __this.loser = None;
        __this.last_result = None;
        __this
    }
    pub fn finished(&mut self) -> bool {
        self.loser.is_some()
    }
    pub fn chain_active(&mut self) -> bool {
        self.card.is_some()
    }
    pub fn winners(&mut self) -> Vec<i64> {
        if self.loser.is_none() {
            return Vec::<i64>::new();
        }
        self.players
            .iter()
            .filter(|uid| (**uid) != self.loser)
            .map(|uid| (*uid))
            .collect::<Vec<_>>()
    }
    pub fn hand_size(&mut self, user_id: i64) -> i64 {
        self.hands
            .get(&user_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
            .clone()
            .iter()
            .map(|(_, __n)| *__n)
            .sum::<i64>()
    }
    pub fn must_accept(&mut self) -> bool {
        if !(self.chain_active()) {
            return false;
        }
        !(!(self.pass_targets((self.holder).unwrap())).is_empty())
    }
    pub fn pass_targets(&mut self, user_id: i64) -> Vec<i64> {
        self.players
            .iter()
            .filter(|uid| {
                (**uid) != user_id && !self.visited.contains(&(**uid)) && (**uid) != self.holder
            })
            .map(|uid| (*uid))
            .collect::<Vec<_>>()
    }
    pub fn check_starter_can_play(&mut self) -> bool {
        if !(self.chain_active()) && self.loser.is_none() && self.hand_size(self.starter) == 0 {
            self.loser = Some(self.starter);
            return false;
        }
        true
    }
    pub fn start_chain(
        &mut self,
        user_id: i64,
        kind: String,
        target_id: i64,
        declaration: String,
    ) -> bool {
        if self.finished() || self.chain_active() || user_id != self.starter {
            return false;
        }
        if (self
            .hands
            .get(&user_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
            .clone())
        .iter()
        .find(|(__k, _)| __k == &kind)
        .map(|(_, __v)| __v.clone())
        .unwrap_or(0)
            <= 0
        {
            return false;
        }
        if target_id == user_id || !self.players.contains(&(target_id)) {
            return false;
        }
        if !KINDS.contains(&declaration) {
            return false;
        }
        (self
            .hands
            .get(&user_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
            .clone())
        .iter()
        .find(|(__ck, _)| __ck.as_str() == (kind).as_str())
        .map(|(_, __cv)| *__cv)
        .unwrap_or(0) -= 1;
        if (self
            .hands
            .get(&user_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
            .clone())
        .iter()
        .find(|(__ck, _)| __ck.as_str() == (kind).as_str())
        .map(|(_, __cv)| *__cv)
        .unwrap_or(0)
            <= 0
        {
            // UNIMPLEMENTED: statement Delete is not supported in v1 (core/game/mendou/mendou.py:100:12)
        }
        self.card = Some(kind);
        self.passer = Some(user_id);
        self.holder = Some(target_id);
        self.declaration = Some(declaration);
        self.visited = std::collections::HashSet::from([user_id]);
        true
    }
    pub fn peek(&mut self, user_id: i64) -> Option<String> {
        if self.chain_active() && user_id == self.holder {
            return self.card.clone();
        }
        {
            None
        }
    }
    pub fn pass_on(&mut self, user_id: i64, target_id: i64, declaration: String) -> bool {
        if !(self.chain_active()) || user_id != self.holder {
            return false;
        }
        if !KINDS.contains(&declaration) {
            return false;
        }
        if !self.pass_targets(user_id).contains(&(target_id)) {
            return false;
        }
        {
            self.visited.insert(user_id);
        };
        self.passer = Some(user_id);
        self.holder = Some(target_id);
        self.declaration = Some(declaration);
        true
    }
    pub fn accept(&mut self, user_id: i64, guess_true: bool) -> Option<Value> {
        if !(self.chain_active()) || user_id != self.holder {
            return { None };
        }
        let mut truth = self.declaration == self.card;
        let mut guessed_right = guess_true == truth;
        let mut taker = if guessed_right {
            self.passer
        } else {
            self.holder
        };
        let mut card = self.card;
        {
            let __k = card;
            if let Some(__e) = self
                .fronts
                .get(&taker)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", taker)))
                .clone()
                .iter_mut()
                .find(|(__ck, _)| *__ck == __k)
            {
                __e.1 += 1;
            } else {
                self.fronts
                    .get(&taker)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", taker)))
                    .clone()
                    .push((__k, 1));
            }
        }
        let mut result = serde_json::Value::Object(
            vec![
                (("card").to_string(), serde_json::to_value(&(card)).unwrap()),
                (
                    ("declaration").to_string(),
                    serde_json::to_value(&(self.declaration)).unwrap(),
                ),
                (
                    ("truth").to_string(),
                    serde_json::to_value(&(truth)).unwrap(),
                ),
                (
                    ("guessed_right").to_string(),
                    serde_json::to_value(&(guessed_right)).unwrap(),
                ),
                (
                    ("taker").to_string(),
                    serde_json::to_value(&(taker)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        self.last_result = Some(result);
        self.card = None;
        self.passer = None;
        self.holder = None;
        self.declaration = None;
        self.visited = std::collections::HashSet::new();
        self.starter = taker;
        if (self
            .fronts
            .get(&taker)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", taker)))
            .clone())
        .iter()
        .find(|(__ck, _)| __ck.as_str() == (card).as_str())
        .map(|(_, __cv)| *__cv)
        .unwrap_or(0)
            >= LOSE_COUNT
        {
            self.loser = taker;
        }
        Some(result)
    }
}

fn main() {}
