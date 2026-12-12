//! ギャンブル系（core/game/gambling/gambling.py と GamblingCog）のテスト。
//!
//! 見るもの: 原典準拠の確率・配当の境界（シード／スクリプト固定）、slot7 の
//! 内部状態遷移（確変突入・倍率・延長・減少・終了、sixカウンタ、天井、
//! 66666 全額没収、6ペナルティ）、double の連鎖と確定・内部モード遷移、
//! blackjack の勝敗判定とセッション保存則（ベット→決済で残高が正しく
//! 増減し、再起動相当の再ロードで未完了セッションが返金対象になる）、
//! 残高不足で不変、レジストリ登録。

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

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
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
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
fn __xlate_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone(_: *const ()) -> RawWaker {
        raw()
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}
    fn raw() -> RawWaker {
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct __XlateColor {
    value: i64,
}
impl __XlateColor {
    fn new(value: i64) -> Self {
        Self { value }
    }
    fn from_rgb(r: i64, g: i64, b: i64) -> Self {
        Self {
            value: (r << 16) + (g << 8) + b,
        }
    }
    fn teal() -> Self {
        Self::new(0x1abc9c)
    }
    fn dark_teal() -> Self {
        Self::new(0x11806a)
    }
    fn green() -> Self {
        Self::new(0x2ecc71)
    }
    fn dark_green() -> Self {
        Self::new(0x1f8b4c)
    }
    fn blue() -> Self {
        Self::new(0x3498db)
    }
    fn dark_blue() -> Self {
        Self::new(0x206694)
    }
    fn purple() -> Self {
        Self::new(0x9b59b6)
    }
    fn dark_purple() -> Self {
        Self::new(0x71368a)
    }
    fn magenta() -> Self {
        Self::new(0xe91e63)
    }
    fn dark_magenta() -> Self {
        Self::new(0xad1457)
    }
    fn gold() -> Self {
        Self::new(0xf1c40f)
    }
    fn dark_gold() -> Self {
        Self::new(0xc27c0e)
    }
    fn orange() -> Self {
        Self::new(0xe67e22)
    }
    fn dark_orange() -> Self {
        Self::new(0xa84300)
    }
    fn red() -> Self {
        Self::new(0xe74c3c)
    }
    fn dark_red() -> Self {
        Self::new(0x992d22)
    }
    fn lighter_grey() -> Self {
        Self::new(0x95a5a6)
    }
    fn dark_grey() -> Self {
        Self::new(0x607d8b)
    }
    fn light_grey() -> Self {
        Self::new(0x979c9f)
    }
    fn darker_grey() -> Self {
        Self::new(0x546e7a)
    }
    fn og_blurple() -> Self {
        Self::new(0x7289da)
    }
    fn blurple() -> Self {
        Self::new(0x5865f2)
    }
    fn greyple() -> Self {
        Self::new(0x99aab5)
    }
    fn dark_theme() -> Self {
        Self::new(0x1a1a1e)
    }
    fn fuchsia() -> Self {
        Self::new(0xeb459e)
    }
    fn yellow() -> Self {
        Self::new(0xfee75c)
    }
    fn brand_green() -> Self {
        Self::new(0x57f287)
    }
    fn brand_red() -> Self {
        Self::new(0xed4245)
    }
    fn pink() -> Self {
        Self::new(0xeb459e)
    }
    fn default() -> Self {
        Self::new(0)
    }
    fn random() -> Self {
        Self::new(0)
    }
}
impl std::fmt::Display for __XlateColor {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "#{:06x}", self.value)
    }
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateEmbed {
    title: Option<String>,
    description: Option<String>,
    url: Option<String>,
    color: Option<i64>,
    timestamp: Option<String>,
    footer: Option<serde_json::Value>,
    image: Option<serde_json::Value>,
    thumbnail: Option<serde_json::Value>,
    author: Option<serde_json::Value>,
    fields: Vec<serde_json::Value>,
}
impl __XlateEmbed {
    fn new(
        title: Option<String>,
        description: Option<String>,
        url: Option<String>,
        color: Option<i64>,
        timestamp: Option<String>,
    ) -> Self {
        Self {
            title,
            description,
            url,
            color,
            timestamp,
            footer: None,
            image: None,
            thumbnail: None,
            author: None,
            fields: Vec::new(),
        }
    }
    fn add_field(&mut self, name: String, value: String, inline: bool) -> Self {
        self.fields
            .push(serde_json::json!({ "inline": inline, "name": name, "value": value }));
        self.clone()
    }
    fn insert_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index).max(0) as usize
        } else {
            (index as usize).min(self.fields.len())
        };
        self.fields.insert(
            i,
            serde_json::json!({ "inline": inline, "name": name, "value": value }),
        );
        self.clone()
    }
    fn set_field_at(&mut self, index: i64, name: String, value: String, inline: bool) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        self.fields[i] = serde_json::json!({ "inline": inline, "name": name, "value": value });
        self.clone()
    }
    fn remove_field(&mut self, index: i64) -> Self {
        let i = if index < 0 {
            (self.fields.len() as i64 + index) as usize
        } else {
            index as usize
        };
        if i < self.fields.len() {
            self.fields.remove(i);
        }
        self.clone()
    }
    fn clear_fields(&mut self) -> Self {
        self.fields.clear();
        self.clone()
    }
    fn set_footer(&mut self, text: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        if let Some(t) = text {
            m.insert("text".to_string(), serde_json::Value::String(t));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.footer = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn set_image(&mut self, url: String) -> Self {
        self.image = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_thumbnail(&mut self, url: String) -> Self {
        self.thumbnail = Some(serde_json::json!({ "url": url }));
        self.clone()
    }
    fn set_author(&mut self, name: String, url: Option<String>, icon_url: Option<String>) -> Self {
        let mut m = serde_json::Map::new();
        m.insert("name".to_string(), serde_json::Value::String(name));
        if let Some(u) = url {
            m.insert("url".to_string(), serde_json::Value::String(u));
        }
        if let Some(u) = icon_url {
            m.insert("icon_url".to_string(), serde_json::Value::String(u));
        }
        self.author = Some(serde_json::Value::Object(m));
        self.clone()
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        if let Some(v) = &self.footer {
            m.insert("footer".to_string(), v.clone());
        }
        if let Some(v) = &self.image {
            m.insert("image".to_string(), v.clone());
        }
        if let Some(v) = &self.thumbnail {
            m.insert("thumbnail".to_string(), v.clone());
        }
        if let Some(v) = &self.author {
            m.insert("author".to_string(), v.clone());
        }
        if !self.fields.is_empty() {
            m.insert(
                "fields".to_string(),
                serde_json::Value::Array(self.fields.clone()),
            );
        }
        m.insert("flags".to_string(), serde_json::json!(0));
        if let Some(c) = self.color {
            m.insert("color".to_string(), serde_json::json!(c));
        }
        if let Some(t) = &self.timestamp {
            m.insert(
                "timestamp".to_string(),
                serde_json::Value::String(t.clone()),
            );
        }
        m.insert(
            "type".to_string(),
            serde_json::Value::String("rich".to_string()),
        );
        if let Some(d) = &self.description {
            if !d.is_empty() {
                m.insert(
                    "description".to_string(),
                    serde_json::Value::String(d.clone()),
                );
            }
        }
        if let Some(u) = &self.url {
            if !u.is_empty() {
                m.insert("url".to_string(), serde_json::Value::String(u.clone()));
            }
        }
        if let Some(t) = &self.title {
            if !t.is_empty() {
                m.insert("title".to_string(), serde_json::Value::String(t.clone()));
            }
        }
        serde_json::Value::Object(m)
    }
}
#[derive(Clone, Debug, PartialEq)]
struct __XlateSelectOption {
    label: String,
    value: String,
    description: Option<String>,
    emoji: Option<serde_json::Value>,
    default: bool,
}
impl __XlateSelectOption {
    fn new(
        label: String,
        value: String,
        description: Option<String>,
        emoji: Option<serde_json::Value>,
        default: bool,
    ) -> Self {
        Self {
            label,
            value,
            description,
            emoji,
            default,
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut m = serde_json::Map::new();
        m.insert(
            "label".to_string(),
            serde_json::Value::String(self.label.clone()),
        );
        m.insert(
            "value".to_string(),
            serde_json::Value::String(self.value.clone()),
        );
        m.insert("default".to_string(), serde_json::json!(self.default));
        if let Some(d) = &self.description {
            m.insert(
                "description".to_string(),
                serde_json::Value::String(d.clone()),
            );
        }
        if let Some(e) = &self.emoji {
            m.insert("emoji".to_string(), e.clone());
        }
        serde_json::Value::Object(m)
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

#[allow(dead_code)]
type __XlateTempFileText = __XlateTempFile;
#[allow(dead_code)]
type __XlateTempFileBin = __XlateTempFile;
#[allow(dead_code)]
fn __xlate_temp_candidate(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
) -> std::path::PathBuf {
    static __SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let __base = match __dir {
        Some(__d) => std::path::PathBuf::from(__d),
        None => std::env::temp_dir(),
    };
    let __prefix = __prefix.unwrap_or("tmp");
    let __suffix = __suffix.unwrap_or("");
    // CPython draws 8 chars from "abcdefghijklmnopqrstuvwxyz0123456789_"
    // via Random; the exact sequence is not part of the contract.
    let __n = __SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let __ns = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|__d| __d.as_nanos())
        .unwrap_or(0);
    let mut __x =
        (__ns as u64) ^ ((std::process::id() as u64) << 32) ^ __n.wrapping_mul(0x9e3779b97f4a7c15);
    const __CHARS: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789_";
    let mut __rand = String::with_capacity(8);
    for _ in 0..8 {
        // xorshift64*
        __x ^= __x >> 12;
        __x ^= __x << 25;
        __x ^= __x >> 27;
        let __v = __x.wrapping_mul(0x2545f4914f6cdd1d);
        __rand.push(__CHARS[((__v >> 59) as usize) % __CHARS.len()] as char);
    }
    __base.join(format!("{}{}{}", __prefix, __rand, __suffix))
}
#[allow(dead_code)]
fn __xlate_os_error(__e: &std::io::Error, __path: &std::path::Path) -> ! {
    let __kind = match __e.kind() {
        std::io::ErrorKind::NotFound => "FileNotFoundError",
        std::io::ErrorKind::PermissionDenied => "PermissionError",
        std::io::ErrorKind::AlreadyExists => "FileExistsError",
        _ => "OSError",
    };
    let __errno = __e.raw_os_error().unwrap_or(0);
    __xlate_raise(
        __kind,
        format!(
            "[Errno {}] {}: '{}'",
            __errno,
            __e.to_string().split(" (os error").next().unwrap_or(""),
            __path.display()
        ),
    )
}
#[allow(dead_code)]
fn __xlate_mkdtemp_args(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
) -> String {
    for _ in 0..128 {
        let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
        match std::fs::create_dir(&__p) {
            Ok(()) => return __p.to_string_lossy().into_owned(),
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    __xlate_raise(
        "FileExistsError",
        "No usable temporary directory name found".to_string(),
    )
}
#[allow(dead_code)]
fn __xlate_mkdtemp() -> String {
    __xlate_mkdtemp_args(None, None, None)
}
#[allow(dead_code)]
fn __xlate_mkstemp(
    __suffix: Option<&str>,
    __prefix: Option<&str>,
    __dir: Option<&str>,
    __text: bool,
) -> (i64, String) {
    let _ = __text;
    for _ in 0..128 {
        let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
        let mut __opts = std::fs::OpenOptions::new();
        __opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            __opts.mode(0o600);
        }
        match __opts.open(&__p) {
            Ok(__f) => {
                #[cfg(unix)]
                {
                    use std::os::unix::io::IntoRawFd;
                    return (__f.into_raw_fd() as i64, __p.to_string_lossy().into_owned());
                }
                #[cfg(not(unix))]
                {
                    let _ = __f;
                    return (0, __p.to_string_lossy().into_owned());
                }
            }
            Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    __xlate_raise(
        "FileExistsError",
        "No usable temporary file name found".to_string(),
    )
}
#[allow(dead_code)]
struct __XlateTempDirInner {
    name: String,
    ignore_cleanup_errors: bool,
    delete: bool,
    cleaned: bool,
}
impl __XlateTempDirInner {
    fn cleanup(&mut self) {
        if self.cleaned {
            return;
        }
        self.cleaned = true;
        match std::fs::remove_dir_all(&self.name) {
            Ok(()) => {}
            Err(__e) if __e.kind() == std::io::ErrorKind::NotFound => {}
            Err(__e) => {
                if !self.ignore_cleanup_errors {
                    let __p = std::path::PathBuf::from(&self.name);
                    __xlate_os_error(&__e, &__p);
                }
            }
        }
    }
}
impl Drop for __XlateTempDirInner {
    fn drop(&mut self) {
        if self.delete {
            // Finalizer: CPython warns on failure; never raise here.
            let __ignore = self.ignore_cleanup_errors;
            self.ignore_cleanup_errors = true;
            let _ = __ignore;
            self.cleanup();
        }
    }
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateTempDir {
    inner: std::rc::Rc<std::cell::RefCell<__XlateTempDirInner>>,
}
impl std::fmt::Debug for __XlateTempDir {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<TemporaryDirectory '{}'>", self.inner.borrow().name)
    }
}
impl __XlateTempDir {
    fn new(
        __suffix: Option<&str>,
        __prefix: Option<&str>,
        __dir: Option<&str>,
        __ignore_cleanup_errors: bool,
        __delete: bool,
    ) -> Self {
        let __name = __xlate_mkdtemp_args(__suffix, __prefix, __dir);
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempDirInner {
                name: __name,
                ignore_cleanup_errors: __ignore_cleanup_errors,
                delete: __delete,
                cleaned: false,
            })),
        }
    }
    fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }
    fn cleanup(&self) {
        self.inner.borrow_mut().cleanup();
    }
    fn enter(&self) -> String {
        self.name()
    }
    fn exit(&self) {
        if self.inner.borrow().delete {
            self.cleanup();
        }
    }
}
#[allow(dead_code)]
struct __XlateTempFileInner {
    name: String,
    file: Option<std::fs::File>,
    delete: bool,
    delete_on_close: bool,
    closed: bool,
    text: bool,
}
impl __XlateTempFileInner {
    fn close(&mut self) {
        if self.closed {
            return;
        }
        self.closed = true;
        self.file = None;
        if self.delete && self.delete_on_close && !self.name.is_empty() {
            let _ = std::fs::remove_file(&self.name);
        }
    }
    fn check_open(&self) {
        if self.closed {
            __xlate_raise("ValueError", "I/O operation on closed file.".to_string());
        }
    }
}
impl Drop for __XlateTempFileInner {
    fn drop(&mut self) {
        let __was_closed = self.closed;
        self.file = None;
        if self.delete && !self.name.is_empty() {
            // delete=True unlinks at finalization even when
            // delete_on_close=False kept it past close().
            let _ = __was_closed;
            let _ = std::fs::remove_file(&self.name);
        }
    }
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateTempFile {
    inner: std::rc::Rc<std::cell::RefCell<__XlateTempFileInner>>,
}
impl std::fmt::Debug for __XlateTempFile {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __b = self.inner.borrow();
        if __b.name.is_empty() {
            write!(__f, "<_io.BufferedRandom>")
        } else {
            write!(__f, "<_io.TextIOWrapper name='{}'>", __b.name)
        }
    }
}
impl __XlateTempFile {
    fn named(
        __mode: &str,
        __suffix: Option<&str>,
        __prefix: Option<&str>,
        __dir: Option<&str>,
        __delete: bool,
        __delete_on_close: bool,
    ) -> Self {
        let __text = !__mode.contains('b');
        for _ in 0..128 {
            let __p = __xlate_temp_candidate(__suffix, __prefix, __dir);
            let mut __opts = std::fs::OpenOptions::new();
            __opts.read(true).write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                __opts.mode(0o600);
            }
            match __opts.open(&__p) {
                Ok(__f) => {
                    return Self {
                        inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempFileInner {
                            name: __p.to_string_lossy().into_owned(),
                            file: Some(__f),
                            delete: __delete,
                            delete_on_close: __delete_on_close,
                            closed: false,
                            text: __text,
                        })),
                    };
                }
                Err(__e) if __e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(__e) => __xlate_os_error(&__e, &__p),
            }
        }
        __xlate_raise(
            "FileExistsError",
            "No usable temporary file name found".to_string(),
        )
    }
    fn anonymous(__mode: &str) -> Self {
        // TemporaryFile: unlinked immediately on POSIX.
        let __text = !__mode.contains('b');
        let __p = __xlate_temp_candidate(None, None, None);
        let mut __opts = std::fs::OpenOptions::new();
        __opts.read(true).write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            __opts.mode(0o600);
        }
        match __opts.open(&__p) {
            Ok(__f) => {
                let _ = std::fs::remove_file(&__p);
                Self {
                    inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateTempFileInner {
                        name: String::new(),
                        file: Some(__f),
                        delete: false,
                        delete_on_close: true,
                        closed: false,
                        text: __text,
                    })),
                }
            }
            Err(__e) => __xlate_os_error(&__e, &__p),
        }
    }
    fn name(&self) -> String {
        self.inner.borrow().name.clone()
    }
    fn closed(&self) -> bool {
        self.inner.borrow().closed
    }
    fn close(&self) {
        self.inner.borrow_mut().close();
    }
    fn write_text(&self, __s: &str) -> i64 {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        match __f.write_all(__s.as_bytes()) {
            Ok(()) => __s.chars().count() as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn write_bytes(&self, __data: &[u8]) -> i64 {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        match __f.write_all(__data) {
            Ok(()) => __data.len() as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn read_bytes(&self, __n: i64) -> Vec<u8> {
        use std::io::Read;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        let mut __buf = Vec::new();
        let __res = if __n < 0 {
            __f.read_to_end(&mut __buf)
        } else {
            __f.take(__n as u64).read_to_end(&mut __buf)
        };
        match __res {
            Ok(_) => __buf,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn read_text(&self, __n: i64) -> String {
        // Character-count read for text mode; partial for
        // newline translation (universal newlines not modelled).
        let __bytes = if __n < 0 {
            self.read_bytes(-1)
        } else {
            let __pos = self.tell();
            let __all = self.read_bytes(-1);
            let __s = String::from_utf8_lossy(&__all).into_owned();
            let __taken: String = __s.chars().take(__n as usize).collect();
            let __adv = __taken.len() as i64;
            self.seek(__pos + __adv, 0);
            return __taken;
        };
        String::from_utf8_lossy(&__bytes).into_owned()
    }
    fn seek(&self, __pos: i64, __whence: i64) -> i64 {
        use std::io::{Seek, SeekFrom};
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let __f = __b.file.as_mut().unwrap();
        let __from = match __whence {
            0 => SeekFrom::Start(if __pos < 0 {
                __xlate_raise("ValueError", "negative seek position".to_string())
            } else {
                __pos as u64
            }),
            1 => SeekFrom::Current(__pos),
            2 => SeekFrom::End(__pos),
            _ => __xlate_raise("ValueError", "invalid whence".to_string()),
        };
        match __f.seek(__from) {
            Ok(__p) => __p as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn tell(&self) -> i64 {
        use std::io::{Seek, SeekFrom};
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        match __b.file.as_mut().unwrap().seek(SeekFrom::Current(0)) {
            Ok(__p) => __p as i64,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
        }
    }
    fn flush(&self) {
        use std::io::Write;
        let mut __b = self.inner.borrow_mut();
        __b.check_open();
        let _ = __b.file.as_mut().unwrap().flush();
    }
    fn fileno(&self) -> i64 {
        let __b = self.inner.borrow();
        __b.check_open();
        #[cfg(unix)]
        {
            use std::os::unix::io::AsRawFd;
            __b.file.as_ref().unwrap().as_raw_fd() as i64
        }
        #[cfg(not(unix))]
        {
            0
        }
    }
    fn truncate(&self, __size: Option<i64>) -> i64 {
        let __target = match __size {
            Some(__s) => {
                if __s < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                __s
            }
            None => self.tell(),
        };
        let __b = self.inner.borrow();
        __b.check_open();
        match __b.file.as_ref().unwrap().set_len(__target as u64) {
            Ok(()) => __target,
            Err(__e) => {
                let __p = std::path::PathBuf::from(__b.name.clone());
                __xlate_os_error(&__e, &__p)
            }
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
#[derive(Clone, Debug, PartialEq)]
struct __XlateNamespace {
    attrs: Vec<(String, serde_json::Value)>,
}
impl __XlateNamespace {
    fn new(attrs: Vec<(String, serde_json::Value)>) -> Self {
        Self { attrs }
    }
    fn get_attr(&self, name: &str) -> serde_json::Value {
        match self.attrs.iter().find(|(k, _)| k == name) {
            Some((_, v)) => v.clone(),
            None => __xlate_raise(
                "AttributeError",
                format!("'types.SimpleNamespace' object has no attribute '{}'", name),
            ),
        }
    }
    fn set_attr(&mut self, name: &str, value: serde_json::Value) {
        if let Some(e) = self.attrs.iter_mut().find(|(k, _)| k == name) {
            e.1 = value;
        } else {
            self.attrs.push((name.to_string(), value));
        }
    }
    fn py_repr(&self) -> String {
        fn val_repr(v: &serde_json::Value) -> String {
            match v {
                serde_json::Value::Null => "None".to_string(),
                serde_json::Value::Bool(b) => {
                    if *b {
                        "True".to_string()
                    } else {
                        "False".to_string()
                    }
                }
                serde_json::Value::String(s) => format!("'{}'", s),
                serde_json::Value::Array(a) => format!(
                    "[{}]",
                    a.iter().map(val_repr).collect::<Vec<_>>().join(", ")
                ),
                serde_json::Value::Object(o) => format!(
                    "{{{}}}",
                    o.iter()
                        .map(|(k, v)| format!("'{}': {}", k, val_repr(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                other => other.to_string(),
            }
        }
        let parts: Vec<String> = self
            .attrs
            .iter()
            .map(|(k, v)| format!("{}={}", k, val_repr(v)))
            .collect();
        format!("namespace({})", parts.join(", "))
    }
}
impl std::fmt::Display for __XlateNamespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.py_repr())
    }
}

// ===== discord.py UI runtime (2.7.1 payload semantics) =====
fn __xlate_discord_auto_id() -> String {
    use std::io::Read;
    let mut __b = [0u8; 16];
    let __ok = std::fs::File::open("/dev/urandom")
        .and_then(|mut __f| __f.read_exact(&mut __b))
        .is_ok();
    if !__ok {
        let __ns = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|__d| __d.as_nanos())
            .unwrap_or(0);
        __b[..16].copy_from_slice(&__ns.to_le_bytes());
    }
    __b.iter().map(|__x| format!("{:02x}", __x)).collect()
}
fn __xlate_discord_check_row(__row: Option<i64>) {
    if let Some(__r) = __row {
        if !(0..5).contains(&__r) {
            __xlate_raise(
                "ValueError",
                "row cannot be negative or greater than or equal to 5".to_string(),
            );
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlatePartialEmoji {
    name: String,
    id: Option<i64>,
    animated: bool,
}
#[allow(dead_code)]
impl __XlatePartialEmoji {
    fn new(name: String, animated: bool, id: Option<i64>) -> Self {
        Self { name, id, animated }
    }
    fn from_str(__s: String) -> Self {
        // PartialEmoji.from_str does not parse <:name:id> in 2.7.1;
        // the whole string becomes the name (oracle-measured).
        Self {
            name: __s,
            id: None,
            animated: false,
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert(
            "id".to_string(),
            match self.id {
                Some(__i) => serde_json::json!(__i),
                None => serde_json::Value::Null,
            },
        );
        __m.insert(
            "name".to_string(),
            serde_json::Value::String(self.name.clone()),
        );
        if self.animated {
            __m.insert("animated".to_string(), serde_json::json!(true));
        }
        serde_json::Value::Object(__m)
    }
    fn get_name(&self) -> String {
        self.name.clone()
    }
    fn set_name(&mut self, __v: String) {
        self.name = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.id
    }
    fn set_id(&mut self, __v: Option<i64>) {
        self.id = __v;
    }
    fn get_animated(&self) -> bool {
        self.animated
    }
    fn set_animated(&mut self, __v: bool) {
        self.animated = __v;
    }
}
impl std::fmt::Display for __XlatePartialEmoji {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.id {
            Some(__i) => {
                if self.animated {
                    write!(__f, "<a:{}:{}>", self.name, __i)
                } else {
                    write!(__f, "<:{}:{}>", self.name, __i)
                }
            }
            None => write!(__f, "{}", self.name),
        }
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateSelectDefaultValue {
    id: i64,
    kind: String,
}
#[allow(dead_code)]
impl __XlateSelectDefaultValue {
    fn new(id: i64, kind: String) -> Self {
        Self { id, kind }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __m = serde_json::Map::new();
        __m.insert("id".to_string(), serde_json::json!(self.id));
        __m.insert(
            "type".to_string(),
            serde_json::Value::String(self.kind.clone()),
        );
        serde_json::Value::Object(__m)
    }
    fn get_id(&self) -> i64 {
        self.id
    }
    fn set_id(&mut self, __v: i64) {
        self.id = __v;
    }
    fn get_type(&self) -> String {
        self.kind.clone()
    }
    fn set_type(&mut self, __v: String) {
        self.kind = __v;
    }
}

// ---- Button ----
#[allow(dead_code)]
struct __XlateButtonInner {
    style: i64,
    label: Option<String>,
    disabled: bool,
    custom_id: Option<String>,
    url: Option<String>,
    emoji: Option<__XlatePartialEmoji>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    sku_id: Option<i64>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateButton(std::rc::Rc<std::cell::RefCell<__XlateButtonInner>>);
#[allow(dead_code)]
impl __XlateButton {
    fn new(
        mut style: i64,
        label: Option<String>,
        disabled: bool,
        mut custom_id: Option<String>,
        url: Option<String>,
        emoji: Option<__XlatePartialEmoji>,
        row: Option<i64>,
        sku_id: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        if custom_id.is_some() && (url.is_some() || sku_id.is_some()) {
            __xlate_raise(
                "TypeError",
                "cannot mix both url or sku_id and custom_id with Button".to_string(),
            );
        }
        if url.is_some() && sku_id.is_some() {
            __xlate_raise("TypeError", "cannot mix both url and sku_id".to_string());
        }
        if url.is_none() && sku_id.is_none() && custom_id.is_none() {
            custom_id = Some(__xlate_discord_auto_id());
        }
        if url.is_some() {
            style = 5;
        }
        if sku_id.is_some() {
            style = 6;
        }
        __xlate_discord_check_row(row);
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateButtonInner {
                style,
                label,
                disabled,
                custom_id,
                url,
                emoji,
                row,
                rendered_row: None,
                sku_id,
                id,
            },
        )))
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(2));
        __m.insert("style".to_string(), serde_json::json!(__b.style));
        __m.insert("disabled".to_string(), serde_json::json!(__b.disabled));
        if let Some(__id) = __b.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__sku) = __b.sku_id {
            if __sku != 0 {
                __m.insert(
                    "sku_id".to_string(),
                    serde_json::Value::String(__sku.to_string()),
                );
            }
        }
        if let Some(__label) = &__b.label {
            if !__label.is_empty() {
                __m.insert(
                    "label".to_string(),
                    serde_json::Value::String(__label.clone()),
                );
            }
        }
        if let Some(__cid) = &__b.custom_id {
            if !__cid.is_empty() {
                __m.insert(
                    "custom_id".to_string(),
                    serde_json::Value::String(__cid.clone()),
                );
            }
        }
        if let Some(__url) = &__b.url {
            if !__url.is_empty() {
                __m.insert("url".to_string(), serde_json::Value::String(__url.clone()));
            }
        }
        if let Some(__emoji) = &__b.emoji {
            __m.insert("emoji".to_string(), __emoji.to_dict());
        }
        serde_json::Value::Object(__m)
    }
    fn get_style(&self) -> i64 {
        self.0.borrow().style
    }
    fn set_style(&self, __v: i64) {
        self.0.borrow_mut().style = __v;
    }
    fn get_label(&self) -> Option<String> {
        self.0.borrow().label.clone()
    }
    fn set_label(&self, __v: Option<String>) {
        self.0.borrow_mut().label = __v;
    }
    fn get_disabled(&self) -> bool {
        self.0.borrow().disabled
    }
    fn set_disabled(&self, __v: bool) {
        self.0.borrow_mut().disabled = __v;
    }
    fn get_custom_id(&self) -> Option<String> {
        self.0.borrow().custom_id.clone()
    }
    fn set_custom_id(&self, __v: Option<String>) {
        self.0.borrow_mut().custom_id = __v;
    }
    fn get_url(&self) -> Option<String> {
        self.0.borrow().url.clone()
    }
    fn set_url(&self, __v: Option<String>) {
        self.0.borrow_mut().url = __v;
    }
    fn get_emoji(&self) -> Option<__XlatePartialEmoji> {
        self.0.borrow().emoji.clone()
    }
    fn set_emoji(&self, __v: Option<__XlatePartialEmoji>) {
        self.0.borrow_mut().emoji = __v;
    }
    fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    fn get_sku_id(&self) -> Option<i64> {
        self.0.borrow().sku_id
    }
    fn set_sku_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().sku_id = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    fn width(&self) -> i64 {
        1
    }
    fn get_width(&self) -> i64 {
        1
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Button(self)
    }
}
impl PartialEq for __XlateButton {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateButton {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateButton {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __b = self.0.borrow();
        write!(
            __f,
            "<Button style={} url={:?} disabled={} label={:?} emoji={:?} row={:?} sku_id={:?} id={:?}>",
            __b.style,
            __b.url,
            if __b.disabled { "True" } else { "False" },
            __b.label,
            __b.emoji.as_ref().map(|__e| __e.to_string()),
            __b.row,
            __b.sku_id,
            __b.id
        )
    }
}

// ---- Select (string / user / role / mentionable / channel) ----
#[allow(dead_code)]
struct __XlateSelectInner {
    type_value: i64,
    custom_id: String,
    placeholder: Option<String>,
    min_values: i64,
    max_values: i64,
    disabled: bool,
    required: bool,
    options: Vec<__XlateSelectOption>,
    channel_types: Vec<i64>,
    default_values: Vec<__XlateSelectDefaultValue>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    values: Vec<String>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateSelect(std::rc::Rc<std::cell::RefCell<__XlateSelectInner>>);
#[allow(dead_code)]
impl __XlateSelect {
    fn new(
        type_value: i64,
        custom_id: Option<String>,
        placeholder: Option<String>,
        min_values: i64,
        max_values: i64,
        disabled: bool,
        required: bool,
        options: Vec<__XlateSelectOption>,
        channel_types: Vec<i64>,
        default_values: Vec<__XlateSelectDefaultValue>,
        row: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        // discord.py Select stores row in a __slots__ attribute,
        // bypassing the Item.row validation (oracle-measured:
        // row=5 / row=-1 construct fine, add_item then errors).
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateSelectInner {
                type_value,
                custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
                placeholder,
                min_values,
                max_values,
                disabled,
                required,
                options,
                channel_types,
                default_values,
                row,
                rendered_row: None,
                values: Vec::new(),
                id,
            },
        )))
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __s = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(__s.type_value));
        __m.insert(
            "custom_id".to_string(),
            serde_json::Value::String(__s.custom_id.clone()),
        );
        __m.insert("min_values".to_string(), serde_json::json!(__s.min_values));
        __m.insert("max_values".to_string(), serde_json::json!(__s.max_values));
        __m.insert("disabled".to_string(), serde_json::json!(__s.disabled));
        __m.insert("required".to_string(), serde_json::json!(__s.required));
        if let Some(__id) = __s.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__s.placeholder {
            if !__ph.is_empty() {
                __m.insert(
                    "placeholder".to_string(),
                    serde_json::Value::String(__ph.clone()),
                );
            }
        }
        if !__s.options.is_empty() {
            __m.insert(
                "options".to_string(),
                serde_json::Value::Array(__s.options.iter().map(|__o| __o.to_dict()).collect()),
            );
        }
        if !__s.channel_types.is_empty() {
            __m.insert(
                "channel_types".to_string(),
                serde_json::Value::Array(
                    __s.channel_types
                        .iter()
                        .map(|__t| serde_json::json!(__t))
                        .collect(),
                ),
            );
        }
        if !__s.default_values.is_empty() {
            __m.insert(
                "default_values".to_string(),
                serde_json::Value::Array(
                    __s.default_values.iter().map(|__v| __v.to_dict()).collect(),
                ),
            );
        }
        serde_json::Value::Object(__m)
    }
    fn append_option(&self, __option: __XlateSelectOption) {
        let mut __s = self.0.borrow_mut();
        if __s.options.len() >= 25 {
            __xlate_raise(
                "ValueError",
                "maximum number of options already provided (25)".to_string(),
            );
        }
        __s.options.push(__option);
    }
    fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    fn get_placeholder(&self) -> Option<String> {
        self.0.borrow().placeholder.clone()
    }
    fn set_placeholder(&self, __v: Option<String>) {
        self.0.borrow_mut().placeholder = __v;
    }
    fn get_min_values(&self) -> i64 {
        self.0.borrow().min_values
    }
    fn set_min_values(&self, __v: i64) {
        self.0.borrow_mut().min_values = __v;
    }
    fn get_max_values(&self) -> i64 {
        self.0.borrow().max_values
    }
    fn set_max_values(&self, __v: i64) {
        self.0.borrow_mut().max_values = __v;
    }
    fn get_disabled(&self) -> bool {
        self.0.borrow().disabled
    }
    fn set_disabled(&self, __v: bool) {
        self.0.borrow_mut().disabled = __v;
    }
    fn get_required(&self) -> bool {
        self.0.borrow().required
    }
    fn set_required(&self, __v: bool) {
        self.0.borrow_mut().required = __v;
    }
    fn get_options(&self) -> Vec<__XlateSelectOption> {
        self.0.borrow().options.clone()
    }
    fn set_options(&self, __v: Vec<__XlateSelectOption>) {
        self.0.borrow_mut().options = __v;
    }
    fn get_channel_types(&self) -> Vec<i64> {
        self.0.borrow().channel_types.clone()
    }
    fn set_channel_types(&self, __v: Vec<i64>) {
        self.0.borrow_mut().channel_types = __v;
    }
    fn get_default_values(&self) -> Vec<__XlateSelectDefaultValue> {
        self.0.borrow().default_values.clone()
    }
    fn set_default_values(&self, __v: Vec<__XlateSelectDefaultValue>) {
        self.0.borrow_mut().default_values = __v;
    }
    fn get_values(&self) -> Vec<String> {
        self.0.borrow().values.clone()
    }
    fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    fn set_row(&self, __v: Option<i64>) {
        self.0.borrow_mut().row = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    fn width(&self) -> i64 {
        5
    }
    fn get_width(&self) -> i64 {
        5
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Select(self)
    }
}
impl PartialEq for __XlateSelect {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateSelect {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateSelect {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __s = self.0.borrow();
        write!(
            __f,
            "<Select placeholder={:?} min_values={} max_values={} disabled={} id={:?}>",
            __s.placeholder,
            __s.min_values,
            __s.max_values,
            if __s.disabled { "True" } else { "False" },
            __s.id
        )
    }
}

// ---- TextInput ----
#[allow(dead_code)]
struct __XlateTextInputInner {
    style: i64,
    label: Option<String>,
    custom_id: String,
    placeholder: Option<String>,
    value: Option<String>,
    required: bool,
    min_length: Option<i64>,
    max_length: Option<i64>,
    row: Option<i64>,
    rendered_row: Option<i64>,
    id: Option<i64>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateTextInput(std::rc::Rc<std::cell::RefCell<__XlateTextInputInner>>);
#[allow(dead_code)]
impl __XlateTextInput {
    fn new(
        label: Option<String>,
        style: i64,
        custom_id: Option<String>,
        placeholder: Option<String>,
        default: Option<String>,
        required: bool,
        min_length: Option<i64>,
        max_length: Option<i64>,
        row: Option<i64>,
        id: Option<i64>,
    ) -> Self {
        __xlate_discord_check_row(row);
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateTextInputInner {
                style,
                label,
                custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
                placeholder,
                value: default,
                required,
                min_length,
                max_length,
                row,
                rendered_row: None,
                id,
            },
        )))
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(4));
        __m.insert("style".to_string(), serde_json::json!(__t.style));
        __m.insert(
            "label".to_string(),
            match &__t.label {
                Some(__l) => serde_json::Value::String(__l.clone()),
                None => serde_json::Value::Null,
            },
        );
        __m.insert(
            "custom_id".to_string(),
            serde_json::Value::String(__t.custom_id.clone()),
        );
        __m.insert("required".to_string(), serde_json::json!(__t.required));
        if let Some(__id) = __t.id {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        if let Some(__ph) = &__t.placeholder {
            if !__ph.is_empty() {
                __m.insert(
                    "placeholder".to_string(),
                    serde_json::Value::String(__ph.clone()),
                );
            }
        }
        if let Some(__v) = &__t.value {
            if !__v.is_empty() {
                __m.insert("value".to_string(), serde_json::Value::String(__v.clone()));
            }
        }
        if let Some(__min) = __t.min_length {
            if __min != 0 {
                __m.insert("min_length".to_string(), serde_json::json!(__min));
            }
        }
        if let Some(__max) = __t.max_length {
            if __max != 0 {
                __m.insert("max_length".to_string(), serde_json::json!(__max));
            }
        }
        serde_json::Value::Object(__m)
    }
    fn get_label(&self) -> Option<String> {
        self.0.borrow().label.clone()
    }
    fn set_label(&self, __v: Option<String>) {
        self.0.borrow_mut().label = __v;
    }
    fn get_style(&self) -> i64 {
        self.0.borrow().style
    }
    fn set_style(&self, __v: i64) {
        self.0.borrow_mut().style = __v;
    }
    fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    fn get_placeholder(&self) -> Option<String> {
        self.0.borrow().placeholder.clone()
    }
    fn set_placeholder(&self, __v: Option<String>) {
        self.0.borrow_mut().placeholder = __v;
    }
    fn get_default(&self) -> Option<String> {
        self.0.borrow().value.clone()
    }
    fn set_default(&self, __v: Option<String>) {
        self.0.borrow_mut().value = __v;
    }
    fn get_value(&self) -> Option<String> {
        self.0.borrow().value.clone()
    }
    fn get_required(&self) -> bool {
        self.0.borrow().required
    }
    fn set_required(&self, __v: bool) {
        self.0.borrow_mut().required = __v;
    }
    fn get_min_length(&self) -> Option<i64> {
        self.0.borrow().min_length
    }
    fn set_min_length(&self, __v: Option<i64>) {
        self.0.borrow_mut().min_length = __v;
    }
    fn get_max_length(&self) -> Option<i64> {
        self.0.borrow().max_length
    }
    fn set_max_length(&self, __v: Option<i64>) {
        self.0.borrow_mut().max_length = __v;
    }
    fn get_row(&self) -> Option<i64> {
        self.0.borrow().row
    }
    fn set_row(&self, __v: Option<i64>) {
        __xlate_discord_check_row(__v);
        self.0.borrow_mut().row = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().id
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().id = __v;
    }
    fn width(&self) -> i64 {
        5
    }
    fn get_width(&self) -> i64 {
        5
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::TextInput(self)
    }
}
impl PartialEq for __XlateTextInput {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateTextInput {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateTextInput {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __t = self.0.borrow();
        write!(
            __f,
            "<TextInput label={:?} placeholder={:?} required={} id={:?}>",
            __t.label,
            __t.placeholder,
            if __t.required { "True" } else { "False" },
            __t.id
        )
    }
}

// ---- Components V2 value objects (discord.py 2.7.1 payloads) ----
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateTextDisplay(std::rc::Rc<std::cell::RefCell<(String, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateTextDisplay {
    fn new(content: String, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((content, id))))
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(10));
        __m.insert(
            "content".to_string(),
            serde_json::Value::String(__t.0.clone()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    fn get_content(&self) -> String {
        self.0.borrow().0.clone()
    }
    fn set_content(&self, __v: String) {
        self.0.borrow_mut().0 = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().1
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    fn get_width(&self) -> i64 {
        5
    }
    fn width(&self) -> i64 {
        5
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::TextDisplay(self)
    }
}
impl PartialEq for __XlateTextDisplay {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateTextDisplay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateTextDisplay {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<TextDisplay content={:?}>", self.0.borrow().0)
    }
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateSeparator(std::rc::Rc<std::cell::RefCell<(bool, i64, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateSeparator {
    fn new(visible: bool, spacing: i64, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((
            visible, spacing, id,
        ))))
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(14));
        __m.insert("divider".to_string(), serde_json::json!(__t.0));
        __m.insert("spacing".to_string(), serde_json::json!(__t.1));
        if let Some(__id) = __t.2 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    fn get_visible(&self) -> bool {
        self.0.borrow().0
    }
    fn set_visible(&self, __v: bool) {
        self.0.borrow_mut().0 = __v;
    }
    fn get_spacing(&self) -> i64 {
        self.0.borrow().1
    }
    fn set_spacing(&self, __v: i64) {
        self.0.borrow_mut().1 = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().2
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().2 = __v;
    }
    fn get_width(&self) -> i64 {
        5
    }
    fn width(&self) -> i64 {
        5
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Separator(self)
    }
}
impl PartialEq for __XlateSeparator {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateSeparator {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateSeparator {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __t = self.0.borrow();
        write!(__f, "<Separator visible={} spacing={}>", __t.0, __t.1)
    }
}
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateMediaGalleryItem {
    media: String,
    description: Option<String>,
    spoiler: bool,
}
#[allow(dead_code)]
impl __XlateMediaGalleryItem {
    fn new(media: String, description: Option<String>, spoiler: bool) -> Self {
        Self {
            media,
            description,
            spoiler,
        }
    }
    fn to_dict(&self) -> serde_json::Value {
        let mut __media = serde_json::Map::new();
        __media.insert(
            "url".to_string(),
            serde_json::Value::String(self.media.clone()),
        );
        let mut __m = serde_json::Map::new();
        __m.insert("media".to_string(), serde_json::Value::Object(__media));
        __m.insert("spoiler".to_string(), serde_json::json!(self.spoiler));
        if let Some(__d) = &self.description {
            __m.insert(
                "description".to_string(),
                serde_json::Value::String(__d.clone()),
            );
        }
        serde_json::Value::Object(__m)
    }
    fn get_media(&self) -> String {
        self.media.clone()
    }
    fn set_media(&mut self, __v: String) {
        self.media = __v;
    }
    fn get_description(&self) -> Option<String> {
        self.description.clone()
    }
    fn set_description(&mut self, __v: Option<String>) {
        self.description = __v;
    }
    fn get_spoiler(&self) -> bool {
        self.spoiler
    }
    fn set_spoiler(&mut self, __v: bool) {
        self.spoiler = __v;
    }
}
impl std::fmt::Display for __XlateMediaGalleryItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<MediaGalleryItem media={:?}>", self.media)
    }
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateMediaGallery(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateMediaGalleryItem>, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateMediaGallery {
    fn new(items: Vec<__XlateMediaGalleryItem>, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((items, id))))
    }
    fn add_item(&self, media: String, description: Option<String>, spoiler: bool) -> Self {
        self.0
            .borrow_mut()
            .0
            .push(__XlateMediaGalleryItem::new(media, description, spoiler));
        self.clone()
    }
    fn append_item(&self, __item: __XlateMediaGalleryItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    fn get_items(&self) -> Vec<__XlateMediaGalleryItem> {
        self.0.borrow().0.clone()
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().1
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    fn get_width(&self) -> i64 {
        5
    }
    fn width(&self) -> i64 {
        5
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(12));
        __m.insert(
            "items".to_string(),
            serde_json::Value::Array(__t.0.iter().map(|__i| __i.to_dict()).collect()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::MediaGallery(self)
    }
}
impl PartialEq for __XlateMediaGallery {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateMediaGallery {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<MediaGallery items={}>", self.0.borrow().0.len())
    }
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateActionRow(std::rc::Rc<std::cell::RefCell<(Vec<__XlateUiItem>, Option<i64>)>>);
#[allow(dead_code)]
impl __XlateActionRow {
    fn new(children: Vec<__XlateUiItem>, id: Option<i64>) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((children, id))))
    }
    fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __t = self.0.borrow_mut();
        if let Some(__pos) = __t.0.iter().position(|__c| __c == __item) {
            __t.0.remove(__pos);
        }
        drop(__t);
        self.clone()
    }
    fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().0.clone()
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().1
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    fn get_width(&self) -> i64 {
        5
    }
    fn width(&self) -> i64 {
        5
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(1));
        __m.insert(
            "components".to_string(),
            serde_json::Value::Array(__t.0.iter().map(|__c| __c.to_component_dict()).collect()),
        );
        if let Some(__id) = __t.1 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::ActionRow(self)
    }
}
impl PartialEq for __XlateActionRow {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateActionRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateActionRow {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<ActionRow children={}>", self.0.borrow().0.len())
    }
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateContainer(
    std::rc::Rc<std::cell::RefCell<(Vec<__XlateUiItem>, Option<i64>, bool, Option<i64>)>>,
);
#[allow(dead_code)]
impl __XlateContainer {
    fn new(
        children: Vec<__XlateUiItem>,
        accent: Option<i64>,
        spoiler: bool,
        id: Option<i64>,
    ) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new((
            children, accent, spoiler, id,
        ))))
    }
    fn add_item(&self, __item: __XlateUiItem) -> Self {
        self.0.borrow_mut().0.push(__item);
        self.clone()
    }
    fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __t = self.0.borrow_mut();
        if let Some(__pos) = __t.0.iter().position(|__c| __c == __item) {
            __t.0.remove(__pos);
        }
        drop(__t);
        self.clone()
    }
    fn clear_items(&self) -> Self {
        self.0.borrow_mut().0.clear();
        self.clone()
    }
    fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().0.clone()
    }
    fn get_accent_colour(&self) -> Option<i64> {
        self.0.borrow().1
    }
    fn get_accent_color(&self) -> Option<i64> {
        self.0.borrow().1
    }
    fn set_accent_colour(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    fn set_accent_color(&self, __v: Option<i64>) {
        self.0.borrow_mut().1 = __v;
    }
    fn get_spoiler(&self) -> bool {
        self.0.borrow().2
    }
    fn set_spoiler(&self, __v: bool) {
        self.0.borrow_mut().2 = __v;
    }
    fn get_id(&self) -> Option<i64> {
        self.0.borrow().3
    }
    fn set_id(&self, __v: Option<i64>) {
        self.0.borrow_mut().3 = __v;
    }
    fn get_width(&self) -> i64 {
        5
    }
    fn width(&self) -> i64 {
        5
    }
    fn to_component_dict(&self) -> serde_json::Value {
        let __t = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("type".to_string(), serde_json::json!(17));
        __m.insert(
            "accent_color".to_string(),
            match __t.1 {
                Some(__c) => serde_json::json!(__c),
                None => serde_json::Value::Null,
            },
        );
        __m.insert("spoiler".to_string(), serde_json::json!(__t.2));
        __m.insert(
            "components".to_string(),
            serde_json::Value::Array(__t.0.iter().map(|__c| __c.to_component_dict()).collect()),
        );
        if let Some(__id) = __t.3 {
            __m.insert("id".to_string(), serde_json::json!(__id));
        }
        serde_json::Value::Object(__m)
    }
    fn into_item(self) -> __XlateUiItem {
        __XlateUiItem::Container(self)
    }
}
impl PartialEq for __XlateContainer {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateContainer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateContainer {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Container children={}>", self.0.borrow().0.len())
    }
}

// ---- Item union (View / Modal children) ----
#[derive(Clone)]
#[allow(dead_code)]
enum __XlateUiItem {
    Button(__XlateButton),
    Select(__XlateSelect),
    TextInput(__XlateTextInput),
    TextDisplay(__XlateTextDisplay),
    Separator(__XlateSeparator),
    MediaGallery(__XlateMediaGallery),
    ActionRow(__XlateActionRow),
    Container(__XlateContainer),
}
#[allow(dead_code)]
impl __XlateUiItem {
    fn width(&self) -> i64 {
        match self {
            __XlateUiItem::Button(__b) => __b.width(),
            __XlateUiItem::Select(__s) => __s.width(),
            __XlateUiItem::TextInput(__t) => __t.width(),
            __XlateUiItem::TextDisplay(__t) => __t.width(),
            __XlateUiItem::Separator(__t) => __t.width(),
            __XlateUiItem::MediaGallery(__t) => __t.width(),
            __XlateUiItem::ActionRow(__t) => __t.width(),
            __XlateUiItem::Container(__t) => __t.width(),
        }
    }
    fn row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_row(),
            __XlateUiItem::Select(__s) => __s.get_row(),
            __XlateUiItem::TextInput(__t) => __t.get_row(),
            _ => None,
        }
    }
    fn rendered_row(&self) -> Option<i64> {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow().rendered_row,
            __XlateUiItem::Select(__s) => __s.0.borrow().rendered_row,
            __XlateUiItem::TextInput(__t) => __t.0.borrow().rendered_row,
            _ => None,
        }
    }
    fn set_rendered_row(&self, __v: Option<i64>) {
        match self {
            __XlateUiItem::Button(__b) => __b.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::Select(__s) => __s.0.borrow_mut().rendered_row = __v,
            __XlateUiItem::TextInput(__t) => __t.0.borrow_mut().rendered_row = __v,
            _ => {}
        }
    }
    fn to_component_dict(&self) -> serde_json::Value {
        match self {
            __XlateUiItem::Button(__b) => __b.to_component_dict(),
            __XlateUiItem::Select(__s) => __s.to_component_dict(),
            __XlateUiItem::TextInput(__t) => __t.to_component_dict(),
            __XlateUiItem::TextDisplay(__t) => __t.to_component_dict(),
            __XlateUiItem::Separator(__t) => __t.to_component_dict(),
            __XlateUiItem::MediaGallery(__t) => __t.to_component_dict(),
            __XlateUiItem::ActionRow(__t) => __t.to_component_dict(),
            __XlateUiItem::Container(__t) => __t.to_component_dict(),
        }
    }
    fn get_custom_id(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_custom_id(),
            __XlateUiItem::Select(__s) => Some(__s.get_custom_id()),
            __XlateUiItem::TextInput(__t) => Some(__t.get_custom_id()),
            _ => None,
        }
    }
    fn get_label(&self) -> Option<String> {
        match self {
            __XlateUiItem::Button(__b) => __b.get_label(),
            __XlateUiItem::Select(_) => None,
            __XlateUiItem::TextInput(__t) => __t.get_label(),
            _ => None,
        }
    }
    fn get_disabled(&self) -> bool {
        match self {
            __XlateUiItem::Button(__b) => __b.get_disabled(),
            __XlateUiItem::Select(__s) => __s.get_disabled(),
            _ => false,
        }
    }
    fn set_disabled(&self, __v: bool) {
        match self {
            __XlateUiItem::Button(__b) => __b.set_disabled(__v),
            __XlateUiItem::Select(__s) => __s.set_disabled(__v),
            _ => {}
        }
    }
    fn get_row(&self) -> Option<i64> {
        self.row()
    }
    fn get_width(&self) -> i64 {
        self.width()
    }
    fn get_value(&self) -> Option<String> {
        match self {
            __XlateUiItem::TextInput(__t) => __t.get_value(),
            _ => None,
        }
    }
    fn get_default(&self) -> Option<String> {
        self.get_value()
    }
    fn get_placeholder(&self) -> Option<String> {
        match self {
            __XlateUiItem::Select(__s) => __s.get_placeholder(),
            __XlateUiItem::TextInput(__t) => __t.get_placeholder(),
            _ => None,
        }
    }
    fn into_item(self) -> __XlateUiItem {
        self
    }
}
impl PartialEq for __XlateUiItem {
    fn eq(&self, __other: &Self) -> bool {
        match (self, __other) {
            (__XlateUiItem::Button(__a), __XlateUiItem::Button(__b)) => __a == __b,
            (__XlateUiItem::Select(__a), __XlateUiItem::Select(__b)) => __a == __b,
            (__XlateUiItem::TextInput(__a), __XlateUiItem::TextInput(__b)) => __a == __b,
            (__XlateUiItem::TextDisplay(__a), __XlateUiItem::TextDisplay(__b)) => __a == __b,
            (__XlateUiItem::Separator(__a), __XlateUiItem::Separator(__b)) => __a == __b,
            (__XlateUiItem::MediaGallery(__a), __XlateUiItem::MediaGallery(__b)) => __a == __b,
            (__XlateUiItem::ActionRow(__a), __XlateUiItem::ActionRow(__b)) => __a == __b,
            (__XlateUiItem::Container(__a), __XlateUiItem::Container(__b)) => __a == __b,
            _ => false,
        }
    }
}
impl std::fmt::Debug for __XlateUiItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateUiItem {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            __XlateUiItem::Button(__b) => write!(__f, "{}", __b),
            __XlateUiItem::Select(__s) => write!(__f, "{}", __s),
            __XlateUiItem::TextInput(__t) => write!(__f, "{}", __t),
            __XlateUiItem::TextDisplay(__t) => write!(__f, "{}", __t),
            __XlateUiItem::Separator(__t) => write!(__f, "{}", __t),
            __XlateUiItem::MediaGallery(__t) => write!(__f, "{}", __t),
            __XlateUiItem::ActionRow(__t) => write!(__f, "{}", __t),
            __XlateUiItem::Container(__t) => write!(__f, "{}", __t),
        }
    }
}

// ---- View / LayoutView ----
#[allow(dead_code)]
struct __XlateViewInner {
    timeout: Option<f64>,
    children: Vec<__XlateUiItem>,
    weights: [i64; 5],
    layout: bool,
    stopped: Option<bool>,
    wait_started: bool,
    id: String,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateView(std::rc::Rc<std::cell::RefCell<__XlateViewInner>>);
#[allow(dead_code)]
impl __XlateView {
    fn new(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, false)
    }
    fn new_layout(timeout: Option<f64>) -> Self {
        Self::with_layout(timeout, true)
    }
    fn with_layout(timeout: Option<f64>, layout: bool) -> Self {
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateViewInner {
                timeout,
                children: Vec::new(),
                weights: [0; 5],
                layout,
                stopped: None,
                wait_started: false,
                id: __xlate_discord_auto_id(),
            },
        )))
    }
    // Initial (decorator / class-attribute) children: discord.py
    // computes row weights over children sorted by row (None last,
    // stable), while children order stays definition order.
    fn init_children(&self, __items: Vec<__XlateUiItem>) {
        {
            let mut __v = self.0.borrow_mut();
            if !__v.layout && __items.len() > 25 {
                __xlate_raise(
                    "TypeError",
                    "View cannot have more than 25 children".to_string(),
                );
            }
            if __v.layout && __items.len() > 40 {
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded (40)".to_string(),
                );
            }
            __v.children = __items;
        }
        if !self.0.borrow().layout {
            let mut __sorted: Vec<__XlateUiItem> = self.0.borrow().children.clone();
            __sorted.sort_by_key(|__i| __i.row().unwrap_or(i64::MAX));
            for __item in &__sorted {
                self.weights_add(__item);
            }
        }
    }
    fn weights_add(&self, __item: &__XlateUiItem) {
        let mut __v = self.0.borrow_mut();
        match __item.row() {
            Some(__r) => {
                // Python list indexing: negative wraps, >=5 IndexError
                // (reachable via Select row, which skips validation).
                let __idx = if __r < 0 { __r + 5 } else { __r };
                if !(0..5).contains(&__idx) {
                    drop(__v);
                    __xlate_raise("IndexError", "list index out of range".to_string());
                }
                let __total = __v.weights[__idx as usize] + __item.width();
                if __total > 5 {
                    drop(__v);
                    __xlate_raise(
                        "ValueError",
                        format!("item would not fit at row {} ({} > 5 width)", __r, __total),
                    );
                }
                __v.weights[__idx as usize] = __total;
                drop(__v);
                __item.set_rendered_row(Some(__r));
            }
            None => {
                let mut __found: Option<usize> = None;
                for (__i, __w) in __v.weights.iter().enumerate() {
                    if __w + __item.width() <= 5 {
                        __found = Some(__i);
                        break;
                    }
                }
                match __found {
                    Some(__i) => {
                        __v.weights[__i] += __item.width();
                        drop(__v);
                        __item.set_rendered_row(Some(__i as i64));
                    }
                    None => {
                        drop(__v);
                        __xlate_raise(
                            "ValueError",
                            "could not find open space for item".to_string(),
                        );
                    }
                }
            }
        }
    }
    fn add_item(&self, __item: __XlateUiItem) -> Self {
        {
            let __v = self.0.borrow();
            if __v.layout {
                if __v.children.len() >= 40 {
                    drop(__v);
                    __xlate_raise(
                        "ValueError",
                        "maximum number of children exceeded (40)".to_string(),
                    );
                }
            } else if __v.children.len() >= 25 {
                drop(__v);
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded".to_string(),
                );
            }
        }
        self.0.borrow_mut().children.push(__item.clone());
        if !self.0.borrow().layout {
            // On weights error discord.py removes the item again.
            let __result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                self.weights_add(&__item)
            }));
            if let Err(__e) = __result {
                let mut __v = self.0.borrow_mut();
                if let Some(__pos) = __v.children.iter().position(|__c| __c == &__item) {
                    __v.children.remove(__pos);
                }
                drop(__v);
                std::panic::resume_unwind(__e);
            }
        }
        self.clone()
    }
    fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let __removed = {
            let mut __v = self.0.borrow_mut();
            match __v.children.iter().position(|__c| __c == __item) {
                Some(__pos) => {
                    __v.children.remove(__pos);
                    true
                }
                None => false,
            }
        };
        if __removed && !self.0.borrow().layout {
            if let Some(__r) = __item.rendered_row() {
                let __idx = if __r < 0 { __r + 5 } else { __r };
                if (0..5).contains(&__idx) {
                    self.0.borrow_mut().weights[__idx as usize] -= __item.width();
                }
                __item.set_rendered_row(None);
            }
        }
        self.clone()
    }
    fn clear_items(&self) -> Self {
        let mut __v = self.0.borrow_mut();
        __v.children.clear();
        __v.weights = [0; 5];
        drop(__v);
        self.clone()
    }
    fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().children.clone()
    }
    fn get_timeout(&self) -> Option<f64> {
        self.0.borrow().timeout
    }
    fn set_timeout(&self, __v: Option<f64>) {
        self.0.borrow_mut().timeout = __v;
    }
    fn get_id(&self) -> String {
        self.0.borrow().id.clone()
    }
    fn to_components(&self) -> serde_json::Value {
        let __v = self.0.borrow();
        if __v.layout {
            return serde_json::Value::Array(
                __v.children
                    .iter()
                    .map(|__c| __c.to_component_dict())
                    .collect(),
            );
        }
        let mut __children: Vec<__XlateUiItem> = __v.children.clone();
        drop(__v);
        __children.sort_by_key(|__c| __c.rendered_row().filter(|__r| *__r != 0).unwrap_or(0));
        let mut __out: Vec<serde_json::Value> = Vec::new();
        let mut __cur_row: Option<i64> = None;
        let mut __cur: Vec<serde_json::Value> = Vec::new();
        for __child in &__children {
            let __row = __child.rendered_row().filter(|__r| *__r != 0).unwrap_or(0);
            if __cur_row != Some(__row) {
                if !__cur.is_empty() {
                    let mut __m = serde_json::Map::new();
                    __m.insert("type".to_string(), serde_json::json!(1));
                    __m.insert(
                        "components".to_string(),
                        serde_json::Value::Array(std::mem::take(&mut __cur)),
                    );
                    __out.push(serde_json::Value::Object(__m));
                }
                __cur_row = Some(__row);
            }
            __cur.push(__child.to_component_dict());
        }
        if !__cur.is_empty() {
            let mut __m = serde_json::Map::new();
            __m.insert("type".to_string(), serde_json::json!(1));
            __m.insert("components".to_string(), serde_json::Value::Array(__cur));
            __out.push(serde_json::Value::Object(__m));
        }
        serde_json::Value::Array(__out)
    }
    fn stop(&self) {
        let mut __v = self.0.borrow_mut();
        if __v.wait_started && __v.stopped.is_none() {
            __v.stopped = Some(false);
        }
    }
    fn is_finished(&self) -> bool {
        self.0.borrow().stopped.is_some()
    }
    fn wait(&self) -> bool {
        // Partial: no transport, so the timeout task discord.py
        // starts on send is modelled by sleeping here. stop() before
        // wait() has no effect, matching discord.py without a
        // running loop future (oracle-measured).
        {
            let mut __v = self.0.borrow_mut();
            if let Some(__done) = __v.stopped {
                return __done;
            }
            __v.wait_started = true;
        }
        match self.0.borrow().timeout {
            Some(__t) => {
                if __t > 0.0 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(__t));
                }
                let mut __v = self.0.borrow_mut();
                if __v.stopped.is_none() {
                    __v.stopped = Some(true);
                }
                __v.stopped.unwrap_or(true)
            }
            None => loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            },
        }
    }
}
impl PartialEq for __XlateView {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateView {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateView {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __v = self.0.borrow();
        write!(
            __f,
            "<{} timeout={} children={}>",
            if __v.layout { "LayoutView" } else { "View" },
            match __v.timeout {
                Some(__t) => format!("{}", __t),
                None => "None".to_string(),
            },
            __v.children.len()
        )
    }
}

// ---- Modal ----
#[allow(dead_code)]
struct __XlateModalInner {
    title: String,
    custom_id: String,
    timeout: Option<f64>,
    children: Vec<__XlateUiItem>,
    stopped: Option<bool>,
    wait_started: bool,
    id: String,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateModal(std::rc::Rc<std::cell::RefCell<__XlateModalInner>>);
#[allow(dead_code)]
impl __XlateModal {
    fn new(title: Option<String>, timeout: Option<f64>, custom_id: Option<String>) -> Self {
        let title = match title {
            Some(__t) => __t,
            None => __xlate_raise("ValueError", "Modal must have a title".to_string()),
        };
        Self(std::rc::Rc::new(std::cell::RefCell::new(
            __XlateModalInner {
                title,
                custom_id: custom_id.unwrap_or_else(__xlate_discord_auto_id),
                timeout,
                children: Vec::new(),
                stopped: None,
                wait_started: false,
                id: __xlate_discord_auto_id(),
            },
        )))
    }
    fn init_children(&self, __items: Vec<__XlateUiItem>) {
        self.0.borrow_mut().children = __items;
    }
    fn add_item(&self, __item: __XlateUiItem) -> Self {
        {
            let __m = self.0.borrow();
            if __m.children.len() >= 5 {
                drop(__m);
                __xlate_raise(
                    "ValueError",
                    "maximum number of children exceeded (5)".to_string(),
                );
            }
        }
        self.0.borrow_mut().children.push(__item);
        self.clone()
    }
    fn remove_item(&self, __item: &__XlateUiItem) -> Self {
        let mut __m = self.0.borrow_mut();
        if let Some(__pos) = __m.children.iter().position(|__c| __c == __item) {
            __m.children.remove(__pos);
        }
        drop(__m);
        self.clone()
    }
    fn clear_items(&self) -> Self {
        self.0.borrow_mut().children.clear();
        self.clone()
    }
    fn get_children(&self) -> Vec<__XlateUiItem> {
        self.0.borrow().children.clone()
    }
    fn get_title(&self) -> String {
        self.0.borrow().title.clone()
    }
    fn set_title(&self, __v: String) {
        self.0.borrow_mut().title = __v;
    }
    fn get_custom_id(&self) -> String {
        self.0.borrow().custom_id.clone()
    }
    fn set_custom_id(&self, __v: String) {
        self.0.borrow_mut().custom_id = __v;
    }
    fn get_timeout(&self) -> Option<f64> {
        self.0.borrow().timeout
    }
    fn set_timeout(&self, __v: Option<f64>) {
        self.0.borrow_mut().timeout = __v;
    }
    fn get_id(&self) -> String {
        self.0.borrow().id.clone()
    }
    fn to_components(&self) -> serde_json::Value {
        let mut __children: Vec<__XlateUiItem> = self.0.borrow().children.clone();
        // key: item._rendered_row or item.row or 0 (stable sort)
        __children.sort_by_key(|__c| {
            __c.rendered_row()
                .filter(|__r| *__r != 0)
                .or_else(|| __c.row())
                .unwrap_or(0)
        });
        let mut __out: Vec<serde_json::Value> = Vec::new();
        for __child in &__children {
            match __child {
                __XlateUiItem::Select(_) | __XlateUiItem::TextInput(_) => {
                    let mut __m = serde_json::Map::new();
                    __m.insert("type".to_string(), serde_json::json!(1));
                    __m.insert(
                        "components".to_string(),
                        serde_json::Value::Array(vec![__child.to_component_dict()]),
                    );
                    __out.push(serde_json::Value::Object(__m));
                }
                _ => {
                    __out.push(__child.to_component_dict());
                }
            }
        }
        serde_json::Value::Array(__out)
    }
    fn to_dict(&self) -> serde_json::Value {
        let (__cid, __title) = {
            let __m = self.0.borrow();
            (__m.custom_id.clone(), __m.title.clone())
        };
        let mut __out = serde_json::Map::new();
        __out.insert("custom_id".to_string(), serde_json::Value::String(__cid));
        __out.insert("title".to_string(), serde_json::Value::String(__title));
        __out.insert("components".to_string(), self.to_components());
        serde_json::Value::Object(__out)
    }
    fn stop(&self) {
        let mut __m = self.0.borrow_mut();
        if __m.wait_started && __m.stopped.is_none() {
            __m.stopped = Some(false);
        }
    }
    fn is_finished(&self) -> bool {
        self.0.borrow().stopped.is_some()
    }
    fn wait(&self) -> bool {
        {
            let mut __m = self.0.borrow_mut();
            if let Some(__done) = __m.stopped {
                return __done;
            }
            __m.wait_started = true;
        }
        match self.0.borrow().timeout {
            Some(__t) => {
                if __t > 0.0 {
                    std::thread::sleep(std::time::Duration::from_secs_f64(__t));
                }
                let mut __m = self.0.borrow_mut();
                if __m.stopped.is_none() {
                    __m.stopped = Some(true);
                }
                __m.stopped.unwrap_or(true)
            }
            None => loop {
                std::thread::sleep(std::time::Duration::from_secs(3600));
            },
        }
    }
}
impl PartialEq for __XlateModal {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateModal {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateModal {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __m = self.0.borrow();
        write!(
            __f,
            "<Modal timeout={} children={}>",
            match __m.timeout {
                Some(__t) => format!("{}", __t),
                None => "None".to_string(),
            },
            __m.children.len()
        )
    }
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlatePyVal {
    Null,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<__XlatePyVal>),
    Tuple(Vec<__XlatePyVal>),
    Set(Vec<__XlatePyVal>),
    Dict(Vec<(__XlatePyVal, __XlatePyVal)>),
    Path(String),
    Repr(String, String),
}
#[allow(dead_code)]
enum __XlateCleanup {
    Named(String),
    Closure(Box<dyn FnMut()>),
}
#[allow(dead_code)]
struct __XlateTestCase {
    cleanups: Vec<__XlateCleanup>,
    sub_failures: Vec<(String, String, String)>,
    long_message: bool,
    max_diff: Option<i64>,
    test_id: String,
}
impl __XlateTestCase {
    fn new() -> Self {
        Self {
            cleanups: Vec::new(),
            sub_failures: Vec::new(),
            long_message: true,
            max_diff: None,
            test_id: String::new(),
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateRaisedExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateRaisedExc {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.msg)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateExcContext {
    exception: __XlateRaisedExc,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogRecord {
    levelno: i64,
    levelname: String,
    name: String,
    msg: String,
}
impl __XlateLogRecord {
    fn get_message(&self) -> String {
        self.msg.clone()
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogsContext {
    output: Vec<String>,
    records: Vec<__XlateLogRecord>,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarning {
    message: String,
    category: String,
}
impl std::fmt::Display for __XlateWarning {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarnContext {
    warning: __XlateWarning,
    filename: String,
    lineno: i64,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestSummary {
    success: bool,
    tests_run: i64,
    failures: i64,
    errors: i64,
    skipped: i64,
}
impl __XlateTestSummary {
    fn was_successful(&self) -> bool {
        self.success
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestProgram {
    result: __XlateTestSummary,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestOpts {
    verbosity: i64,
    failfast: bool,
    buffer: bool,
    names: Vec<String>,
    patterns: Vec<String>,
}
fn __xlate_py_float_repr(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v < 0.0 {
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
    let __a = __v.abs();
    if __a >= 1e16 || __a < 1e-4 {
        let __s = format!("{:e}", __v);
        if let Some((__m, __e)) = __s.split_once('e') {
            let __exp: i64 = __e.parse().unwrap_or(0);
            let __mant = if __m.contains('.') {
                __m.to_string()
            } else {
                format!("{}.0", __m)
            };
            return format!(
                "{}e{}{:02}",
                __mant,
                if __exp < 0 { "-" } else { "+" },
                __exp.abs()
            );
        }
        return __s;
    }
    let __s = format!("{}", __v);
    if __s.contains('.') || __s.contains('e') {
        __s
    } else {
        format!("{}.0", __s)
    }
}
fn __xlate_py_str_repr(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_py_bytes_repr(__b: &[u8]) -> String {
    let mut __out = String::from("b'");
    for &__byte in __b {
        match __byte {
            b'\\' => __out.push_str("\\\\"),
            b'\'' => __out.push_str("\\'"),
            b'\n' => __out.push_str("\\n"),
            b'\r' => __out.push_str("\\r"),
            b'\t' => __out.push_str("\\t"),
            0x20..=0x7e => __out.push(__byte as char),
            _ => __out.push_str(&format!("\\x{:02x}", __byte)),
        }
    }
    __out.push('\'');
    __out
}
fn __xlate_py_repr(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "None".to_string(),
        __XlatePyVal::Bool(__b) => {
            if *__b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        __XlatePyVal::Int(__n) => format!("{}", __n),
        __XlatePyVal::Float(__f) => __xlate_py_float_repr(*__f),
        __XlatePyVal::Str(__s) => __xlate_py_str_repr(__s),
        __XlatePyVal::Bytes(__b) => __xlate_py_bytes_repr(__b),
        __XlatePyVal::List(__xs) => format!(
            "[{}]",
            __xs.iter()
                .map(__xlate_py_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Tuple(__xs) => {
            if __xs.len() == 1 {
                format!("({},)", __xlate_py_repr(&__xs[0]))
            } else {
                format!(
                    "({})",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Set(__xs) => {
            if __xs.is_empty() {
                "set()".to_string()
            } else {
                format!(
                    "{{{}}}",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Dict(__pairs) => format!(
            "{{{}}}",
            __pairs
                .iter()
                .map(|(__k, __val)| format!("{}: {}", __xlate_py_repr(__k), __xlate_py_repr(__val)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Path(__p) => format!("PosixPath({})", __xlate_py_str_repr(__p)),
        __XlatePyVal::Repr(__r, _) => __r.clone(),
    }
}
fn __xlate_py_str(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Str(__s) => __s.clone(),
        __XlatePyVal::Path(__p) => __p.clone(),
        _ => __xlate_py_repr(__v),
    }
}
fn __xlate_py_type_name(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "NoneType".to_string(),
        __XlatePyVal::Bool(_) => "bool".to_string(),
        __XlatePyVal::Int(_) => "int".to_string(),
        __XlatePyVal::Float(_) => "float".to_string(),
        __XlatePyVal::Str(_) => "str".to_string(),
        __XlatePyVal::Bytes(_) => "bytes".to_string(),
        __XlatePyVal::List(_) => "list".to_string(),
        __XlatePyVal::Tuple(_) => "tuple".to_string(),
        __XlatePyVal::Set(_) => "set".to_string(),
        __XlatePyVal::Dict(_) => "dict".to_string(),
        __XlatePyVal::Path(_) => "PosixPath".to_string(),
        __XlatePyVal::Repr(_, __t) => __t.clone(),
    }
}
fn __xlate_py_num(__v: &__XlatePyVal) -> Option<f64> {
    match __v {
        __XlatePyVal::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
        __XlatePyVal::Int(__n) => Some(*__n as f64),
        __XlatePyVal::Float(__f) => Some(*__f),
        _ => None,
    }
}
fn __xlate_py_path_norm(__p: &str) -> String {
    let __abs = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__l| *__l != "..") {
                    __parts.pop();
                } else if !__abs {
                    __parts.push("..");
                }
            }
            __part => __parts.push(__part),
        }
    }
    let __joined = __parts.join("/");
    if __abs {
        format!("/{}", __joined)
    } else if __joined.is_empty() {
        ".".to_string()
    } else {
        __joined
    }
}
fn __xlate_py_eq(__a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    match (__a, __b) {
        (Null, Null) => true,
        (Bool(__x), Bool(__y)) => __x == __y,
        (Int(__x), Int(__y)) => __x == __y,
        (Str(__x), Str(__y)) => __x == __y,
        (Bytes(__x), Bytes(__y)) => __x == __y,
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .zip(__y.iter())
                    .all(|(__u, __w)| __xlate_py_eq(__u, __w))
        }
        (Set(__x), Set(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .all(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)))
        }
        (Dict(__x), Dict(__y)) => {
            __x.len() == __y.len()
                && __x.iter().all(|(__k, __v)| {
                    __y.iter()
                        .any(|(__k2, __v2)| __xlate_py_eq(__k, __k2) && __xlate_py_eq(__v, __v2))
                })
        }
        (Path(__x), Path(__y)) => __xlate_py_path_norm(__x) == __xlate_py_path_norm(__y),
        (Repr(__x, _), Repr(__y, _)) => __x == __y,
        _ => match (__xlate_py_num(__a), __xlate_py_num(__b)) {
            (Some(__x), Some(__y)) => __x == __y,
            _ => false,
        },
    }
}
fn __xlate_py_truthy(__v: &__XlatePyVal) -> bool {
    match __v {
        __XlatePyVal::Null => false,
        __XlatePyVal::Bool(__b) => *__b,
        __XlatePyVal::Int(__n) => *__n != 0,
        __XlatePyVal::Float(__f) => *__f != 0.0,
        __XlatePyVal::Str(__s) => !__s.is_empty(),
        __XlatePyVal::Bytes(__b) => !__b.is_empty(),
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => {
            !__xs.is_empty()
        }
        __XlatePyVal::Dict(__pairs) => !__pairs.is_empty(),
        __XlatePyVal::Path(_) | __XlatePyVal::Repr(_, _) => true,
    }
}
fn __xlate_py_cmp(__a: &__XlatePyVal, __b: &__XlatePyVal) -> Option<std::cmp::Ordering> {
    use __XlatePyVal::*;
    match (__a, __b) {
        (Str(__x), Str(__y)) => Some(__x.cmp(__y)),
        (Bytes(__x), Bytes(__y)) => Some(__x.cmp(__y)),
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            for (__u, __w) in __x.iter().zip(__y.iter()) {
                if !__xlate_py_eq(__u, __w) {
                    return __xlate_py_cmp(__u, __w);
                }
            }
            Some(__x.len().cmp(&__y.len()))
        }
        _ => {
            let __x = __xlate_py_num(__a)?;
            let __y = __xlate_py_num(__b)?;
            __x.partial_cmp(&__y)
        }
    }
}
fn __xlate_py_from_json(__v: &serde_json::Value) -> __XlatePyVal {
    match __v {
        serde_json::Value::Null => __XlatePyVal::Null,
        serde_json::Value::Bool(__b) => __XlatePyVal::Bool(*__b),
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __XlatePyVal::Int(__i as i128)
            } else if let Some(__u) = __n.as_u64() {
                __XlatePyVal::Int(__u as i128)
            } else {
                __XlatePyVal::Float(__n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(__s) => __XlatePyVal::Str(__s.clone()),
        serde_json::Value::Array(__xs) => {
            __XlatePyVal::List(__xs.iter().map(__xlate_py_from_json).collect())
        }
        serde_json::Value::Object(__map) => __XlatePyVal::Dict(
            __map
                .iter()
                .map(|(__k, __val)| (__XlatePyVal::Str(__k.clone()), __xlate_py_from_json(__val)))
                .collect(),
        ),
    }
}
fn __xlate_py_items(__v: __XlatePyVal) -> Vec<__XlatePyVal> {
    // Python iteration items: dict yields keys, str yields
    // one-character strings, bytes yields ints.
    match __v {
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => __xs,
        __XlatePyVal::Dict(__pairs) => __pairs.into_iter().map(|(__k, _)| __k).collect(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        __XlatePyVal::Bytes(__b) => __b
            .into_iter()
            .map(|__x| __XlatePyVal::Int(__x as i128))
            .collect(),
        __other => vec![__other],
    }
}
fn __xlate_py_set_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __out: Vec<__XlatePyVal> = Vec::new();
    for __item in __xlate_py_items(__v) {
        if !__out.iter().any(|__u| __xlate_py_eq(__u, &__item)) {
            __out.push(__item);
        }
    }
    __XlatePyVal::Set(__out)
}
fn __xlate_py_list_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::List(__xlate_py_items(__v))
}
fn __xlate_py_tuple_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::Tuple(__xlate_py_items(__v))
}
fn __xlate_py_dict_of(__v: __XlatePyVal) -> __XlatePyVal {
    match __v {
        __XlatePyVal::Dict(__pairs) => __XlatePyVal::Dict(__pairs),
        __other => {
            let mut __pairs: Vec<(__XlatePyVal, __XlatePyVal)> = Vec::new();
            for __item in __xlate_py_items(__other) {
                let __kv = __xlate_py_items(__item);
                if __kv.len() == 2 {
                    if let Some(__slot) = __pairs
                        .iter_mut()
                        .find(|(__k, _)| __xlate_py_eq(__k, &__kv[0]))
                    {
                        __slot.1 = __kv[1].clone();
                    } else {
                        __pairs.push((__kv[0].clone(), __kv[1].clone()));
                    }
                }
            }
            __XlatePyVal::Dict(__pairs)
        }
    }
}
fn __xlate_py_sorted_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __items = __xlate_py_items(__v);
    __items.sort_by(|__a, __b| __xlate_py_cmp(__a, __b).unwrap_or(std::cmp::Ordering::Equal));
    __XlatePyVal::List(__items)
}
fn __xlate_assert_fail(__long: bool, __standard: String, __msg: Option<String>) -> ! {
    let __text = match __msg {
        Some(__m) => {
            if __long && !__standard.is_empty() {
                format!("{} : {}", __standard, __m)
            } else {
                __m
            }
        }
        None => __standard,
    };
    __xlate_raise("AssertionError", __text)
}
fn __xlate_diff_caret(__a: &str, __b: &str) -> String {
    // difflib-style caret line under the first differing position,
    // as CPython's assertSequenceEqual/assertDictEqual emit it.
    let __ac: Vec<char> = __a.chars().collect();
    let __bc: Vec<char> = __b.chars().collect();
    let mut __i = 0;
    while __i < __ac.len() && __i < __bc.len() && __ac[__i] == __bc[__i] {
        __i += 1;
    }
    format!("? {}^", " ".repeat(__i))
}
fn __xlate_eq_standard_msg(__a: &__XlatePyVal, __b: &__XlatePyVal) -> String {
    use __XlatePyVal::*;
    let __ra = __xlate_py_repr(__a);
    let __rb = __xlate_py_repr(__b);
    match (__a, __b) {
        (Str(__x), Str(__y)) => {
            if __x.contains('\n') || __y.contains('\n') {
                let __xl: Vec<&str> = __x.split('\n').collect();
                let __yl: Vec<&str> = __y.split('\n').collect();
                // LCS line diff in ndiff notation (partial: difflib
                // may choose a different alignment on repeats).
                let __n = __xl.len();
                let __m = __yl.len();
                let mut __dp = vec![vec![0usize; __m + 1]; __n + 1];
                for __i in (0..__n).rev() {
                    for __j in (0..__m).rev() {
                        __dp[__i][__j] = if __xl[__i] == __yl[__j] {
                            __dp[__i + 1][__j + 1] + 1
                        } else {
                            __dp[__i + 1][__j].max(__dp[__i][__j + 1])
                        };
                    }
                }
                let mut __out = format!("{} != {}\n", __ra, __rb);
                let (mut __i, mut __j) = (0, 0);
                while __i < __n && __j < __m {
                    if __xl[__i] == __yl[__j] {
                        __out.push_str(&format!("  {}\n", __xl[__i]));
                        __i += 1;
                        __j += 1;
                    } else if __dp[__i + 1][__j] >= __dp[__i][__j + 1] {
                        __out.push_str(&format!("- {}\n", __xl[__i]));
                        __i += 1;
                    } else {
                        __out.push_str(&format!("+ {}\n", __yl[__j]));
                        __j += 1;
                    }
                }
                while __i < __n {
                    __out.push_str(&format!("- {}\n", __xl[__i]));
                    __i += 1;
                }
                while __j < __m {
                    __out.push_str(&format!("+ {}\n", __yl[__j]));
                    __j += 1;
                }
                __out
            } else {
                format!("{} != {}\n- {}\n+ {}\n", __ra, __rb, __x, __y)
            }
        }
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            let __kind = if matches!(__a, List(_)) {
                "Lists"
            } else {
                "Tuples"
            };
            let __singular = if matches!(__a, List(_)) {
                "list"
            } else {
                "tuple"
            };
            let mut __out = format!("{} differ: {} != {}\n", __kind, __ra, __rb);
            let __min = __x.len().min(__y.len());
            let mut __first: Option<usize> = None;
            for __i in 0..__min {
                if !__xlate_py_eq(&__x[__i], &__y[__i]) {
                    __first = Some(__i);
                    break;
                }
            }
            if let Some(__i) = __first {
                __out.push_str(&format!(
                    "\nFirst differing element {}:\n{}\n{}\n",
                    __i,
                    __xlate_py_repr(&__x[__i]),
                    __xlate_py_repr(&__y[__i])
                ));
            }
            if __x.len() > __y.len() {
                __out.push_str(&format!(
                    "\nFirst {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __x.len() - __y.len(),
                    __y.len(),
                    __xlate_py_repr(&__x[__y.len()])
                ));
            } else if __y.len() > __x.len() {
                __out.push_str(&format!(
                    "\nSecond {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __y.len() - __x.len(),
                    __x.len(),
                    __xlate_py_repr(&__y[__x.len()])
                ));
            }
            __out.push_str(&format!("\n- {}\n", __ra));
            if __first.is_some() {
                __out.push_str(&format!("{}\n", __xlate_diff_caret(&__ra, &__rb)));
            }
            __out.push_str(&format!("\n+ {}", __rb));
            if __first.is_some() {
                __out.push_str(&format!("\n{}\n", __xlate_diff_caret(&__rb, &__ra)));
            }
            __out
        }
        (Dict(_), Dict(_)) => {
            let mut __out = format!("{} != {}\n- {}\n", __ra, __rb, __ra);
            // CPython adds caret lines only when the reprs share a
            // differing position inside both (same key sets roughly);
            // approximate by length equality of the shared prefix.
            let __caret = __ra.len() == __rb.len();
            if __caret {
                __out.push_str(&format!("{}\n", __xlate_diff_caret(&__ra, &__rb)));
            }
            __out.push_str(&format!("\n+ {}", __rb));
            if __caret {
                __out.push_str(&format!("\n{}\n", __xlate_diff_caret(&__rb, &__ra)));
            }
            __out
        }
        (Set(__x), Set(__y)) => {
            let __only_a: Vec<String> = __x
                .iter()
                .filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let __only_b: Vec<String> = __y
                .iter()
                .filter(|__u| !__x.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let mut __parts = Vec::new();
            if !__only_a.is_empty() {
                __parts.push(format!(
                    "Items in the first set but not the second:\n{}",
                    __only_a.join("\n")
                ));
            }
            if !__only_b.is_empty() {
                __parts.push(format!(
                    "Items in the second set but not the first:\n{}",
                    __only_b.join("\n")
                ));
            }
            __parts.join("\n")
        }
        _ => format!("{} != {}", __ra, __rb),
    }
}
fn __xlate_assert_eq(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_eq(&__a, &__b) {
        let __standard = __xlate_eq_standard_msg(&__a, &__b);
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_ne(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_eq(&__a, &__b) {
        __xlate_assert_fail(
            __long,
            format!("{} == {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)),
            __msg,
        );
    }
}
fn __xlate_assert_true(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not true", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_assert_false(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not false", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_py_contains(__container: &__XlatePyVal, __member: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    match __container {
        Str(__s) => match __member {
            Str(__m) => __s.contains(__m.as_str()),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "'in <string>' requires string as left operand, not {}",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        Bytes(__b) => match __member {
            Bytes(__m) => {
                if __m.is_empty() {
                    true
                } else {
                    __b.windows(__m.len()).any(|__w| __w == __m.as_slice())
                }
            }
            Int(__n) => __n >= &0 && __n <= &255 && __b.contains(&(*__n as u8)),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "a bytes-like object is required, not '{}'",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        List(__xs) | Tuple(__xs) | Set(__xs) => __xs.iter().any(|__x| __xlate_py_eq(__x, __member)),
        Dict(__pairs) => __pairs.iter().any(|(__k, _)| __xlate_py_eq(__k, __member)),
        _ => __xlate_raise(
            "TypeError",
            format!(
                "argument of type '{}' is not iterable",
                __xlate_py_type_name(__container)
            ),
        ),
    }
}
fn __xlate_assert_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if !__xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} not found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_not_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if __xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} unexpectedly found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_cmp(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __op: &str,
    __long: bool,
    __msg: Option<String>,
) {
    let __ord = match __xlate_py_cmp(&__a, &__b) {
        Some(__o) => __o,
        None => {
            let __sym = match __op {
                "greater" => ">",
                "greater_equal" => ">=",
                "less" => "<",
                _ => "<=",
            };
            __xlate_raise(
                "TypeError",
                format!(
                    "'{}' not supported between instances of '{}' and '{}'",
                    __sym,
                    __xlate_py_type_name(&__a),
                    __xlate_py_type_name(&__b)
                ),
            );
        }
    };
    use std::cmp::Ordering::*;
    let (__ok, __phrase) = match __op {
        "greater" => (__ord == Greater, "not greater than"),
        "greater_equal" => (__ord != Less, "not greater than or equal to"),
        "less" => (__ord == Less, "not less than"),
        _ => (__ord != Greater, "not less than or equal to"),
    };
    if !__ok {
        __xlate_assert_fail(
            __long,
            format!(
                "{} {} {}",
                __xlate_py_repr(&__a),
                __phrase,
                __xlate_py_repr(&__b)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_is_instance(
    __v: __XlatePyVal,
    __types: &[&str],
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __actual = __xlate_py_type_name(&__v);
    let __matches = |__expected: &str| -> bool {
        if __expected == "object" {
            return true;
        }
        if __expected == __actual {
            return true;
        }
        match (__actual.as_str(), __expected) {
            ("bool", "int") => true,
            ("PosixPath", "Path" | "PurePath" | "PurePosixPath") => true,
            _ => false,
        }
    };
    let __is = __types.iter().any(|__t| __matches(__t));
    let __class_repr = if __types.len() == 1 {
        format!("<class '{}'>", __types[0])
    } else {
        format!(
            "({})",
            __types
                .iter()
                .map(|__t| format!("<class '{}'>", __t))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    if __is == __negate {
        let __standard = if __negate {
            format!(
                "{} is an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        } else {
            format!(
                "{} is not an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_almost_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __places: Option<i64>,
    __delta: Option<f64>,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let (__x, __y) = match (__xlate_py_num(&__a), __xlate_py_num(&__b)) {
        (Some(__x), Some(__y)) => (__x, __y),
        _ => __xlate_raise(
            "TypeError",
            "assertAlmostEqual requires numeric arguments".to_string(),
        ),
    };
    let __diff = (__x - __y).abs();
    if let Some(__d) = __delta {
        let __ok = if __negate {
            __diff > __d
        } else {
            __diff <= __d
        };
        if !__ok {
            let __standard = if __negate {
                format!(
                    "{} == {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            } else {
                format!(
                    "{} != {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            };
            __xlate_assert_fail(__long, __standard, __msg);
        }
        return;
    }
    let __places = __places.unwrap_or(7);
    let __factor = 10f64.powi(__places as i32);
    let __rounded = (__diff * __factor).round() / __factor;
    let __ok = if __negate {
        __rounded != 0.0
    } else {
        __rounded == 0.0
    };
    if !__ok {
        let __standard = if __negate {
            format!(
                "{} == {} within {} places",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places
            )
        } else {
            format!(
                "{} != {} within {} places ({} difference)",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places,
                __xlate_py_float_repr(__diff)
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_regex(
    __text: String,
    __pattern: String,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __re = match regex::Regex::new(&__pattern) {
        Ok(__r) => __r,
        Err(__e) => __xlate_raise("error", format!("{}", __e)),
    };
    match __re.find(&__text) {
        Some(__m) => {
            if __negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex matched: {} matches {} in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(__m.as_str()),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
        None => {
            if !__negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex didn't match: {} not found in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
    }
}
fn __xlate_exc_payload(__payload: Box<dyn std::any::Any + Send>) -> (String, String) {
    if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
        let __kind = __e
            .kind
            .split('|')
            .next()
            .unwrap_or("Exception")
            .to_string();
        return (__kind, __e.msg.clone());
    }
    if let Some(__s) = __payload.downcast_ref::<&str>() {
        return ("RuntimeError".to_string(), __s.to_string());
    }
    if let Some(__s) = __payload.downcast_ref::<String>() {
        let __kind = if __s.starts_with("index out of bounds") {
            "IndexError"
        } else if __s.starts_with("attempt to divide by zero") {
            "ZeroDivisionError"
        } else {
            "RuntimeError"
        };
        return (__kind.to_string(), __s.clone());
    }
    ("RuntimeError".to_string(), "unknown panic".to_string())
}
fn __xlate_catch<F: FnOnce()>(__f: F) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(__f)) {
        Ok(()) => Ok(()),
        Err(__payload) => Err(__xlate_exc_payload(__payload)),
    }
}
async fn __xlate_catch_future<F: std::future::Future<Output = ()>>(
    __f: F,
) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(())) => std::task::Poll::Ready(Ok(())),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__xlate_exc_payload(__payload))),
        }
    })
    .await
}
fn __xlate_skip(__reason: String) -> ! {
    __xlate_raise("__XlateSkipTest", __reason)
}
fn __xlate_is_skip(__kind: &str) -> bool {
    __kind == "__XlateSkipTest" || __kind == "SkipTest"
}
fn __xlate_exc_body(__kind: &str, __msg: &str) -> String {
    // Partial traceback: header and final line match CPython, the
    // frame list is not reproduced.
    if __msg.is_empty() {
        format!("Traceback (most recent call last):\n{}: \n", __kind)
    } else {
        format!(
            "Traceback (most recent call last):\n{}: {}\n",
            __kind, __msg
        )
    }
}
#[allow(dead_code)]
struct __XlateTestResult {
    verbosity: i64,
    failfast: bool,
    tests_run: i64,
    failures: Vec<(String, String)>,
    errors: Vec<(String, String)>,
    skipped: i64,
    expected_failures: i64,
    unexpected: Vec<String>,
    start: std::time::Instant,
}
impl __XlateTestResult {
    fn new(__opts: &__XlateTestOpts) -> Self {
        Self {
            verbosity: __opts.verbosity,
            failfast: __opts.failfast,
            tests_run: 0,
            failures: Vec::new(),
            errors: Vec::new(),
            skipped: 0,
            expected_failures: 0,
            unexpected: Vec::new(),
            start: std::time::Instant::now(),
        }
    }
    fn should_stop(&self) -> bool {
        self.failfast
            && (!self.failures.is_empty() || !self.errors.is_empty() || !self.unexpected.is_empty())
    }
    fn start_test(&self, __display: &str) {
        use std::io::Write;
        if self.verbosity > 1 {
            eprint!("{} ... ", __display);
            let _ = std::io::stderr().flush();
        }
    }
    fn dot(&self, __ch: char) {
        use std::io::Write;
        if self.verbosity == 1 {
            eprint!("{}", __ch);
            let _ = std::io::stderr().flush();
        }
    }
    fn verbose_word(&self, __word: &str) {
        if self.verbosity > 1 {
            eprintln!("{}", __word);
        }
    }
    // outcome: ok | fail | error | skip | xfail | xpass
    fn finish_test(
        &mut self,
        __display: &str,
        __id: &str,
        __outcome: &str,
        __body: &str,
        __skip_reason: &str,
        __sub_failures: &[(String, String, String)],
        __extra: &[(String, String, String)],
    ) {
        self.tests_run += 1;
        let mut __sub_failed = false;
        for (__label, __kind, __msg) in __sub_failures {
            __sub_failed = true;
            let __header = if __label.is_empty() {
                __display.to_string()
            } else {
                format!("{} ({})", __display, __label)
            };
            self.failures
                .push((__header, __xlate_exc_body(__kind, __msg)));
        }
        // CPython: a passing / expected-failure / unexpected-success
        // outcome is suppressed when tearDown or cleanups error;
        // other outcomes are reported alongside the extra outcomes.
        let __suppress_main = (__outcome == "ok" && !__sub_failed && !__extra.is_empty())
            || ((__outcome == "xfail" || __outcome == "xpass")
                && __extra.iter().any(|(__k, _, _)| __k == "error"));
        if !__suppress_main {
            match __outcome {
                "ok" => {
                    if __sub_failed {
                        for _ in __sub_failures {
                            self.dot('F');
                        }
                        if self.verbosity > 1 {
                            eprintln!();
                            for (__label, _, _) in __sub_failures {
                                if __label.is_empty() {
                                    eprintln!("  {} ... FAIL", __display);
                                } else {
                                    eprintln!("  {} ({}) ... FAIL", __display, __label);
                                }
                            }
                        }
                    } else {
                        self.dot('.');
                        self.verbose_word("ok");
                    }
                }
                "fail" => {
                    self.dot('F');
                    self.verbose_word("FAIL");
                    self.failures
                        .push((__display.to_string(), __body.to_string()));
                }
                "error" => {
                    self.dot('E');
                    self.verbose_word("ERROR");
                    self.errors
                        .push((__display.to_string(), __body.to_string()));
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    if self.verbosity > 1 {
                        eprintln!("skipped {}", __xlate_py_str_repr(__skip_reason));
                    }
                }
                "xfail" => {
                    self.dot('x');
                    self.expected_failures += 1;
                    self.verbose_word("expected failure");
                }
                "xpass" => {
                    self.dot('u');
                    self.verbose_word("unexpected success");
                    self.unexpected.push(__display.to_string());
                }
                _ => {}
            }
        }
        for (__i, (__kind, __ebody, __ereason)) in __extra.iter().enumerate() {
            let __word = match __kind.as_str() {
                "error" => {
                    self.dot('E');
                    self.errors.push((__display.to_string(), __ebody.clone()));
                    "ERROR".to_string()
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    format!("skipped {}", __xlate_py_str_repr(__ereason))
                }
                _ => continue,
            };
            if self.verbosity > 1 {
                if __i == 0 && __suppress_main {
                    eprintln!("{}", __word);
                } else {
                    eprintln!("{} ... {}", __display, __word);
                }
            }
        }
        let _ = __id;
    }
    fn class_error(&mut self, __display: &str, __kind: &str, __msg: &str) {
        if __xlate_is_skip(__kind) {
            self.skipped += 1;
            if self.verbosity > 1 {
                eprintln!("{} ... skipped {}", __display, __xlate_py_str_repr(__msg));
            } else {
                self.dot('s');
            }
            return;
        }
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors
            .push((__display.to_string(), __xlate_exc_body(__kind, __msg)));
    }
    fn failed_test(&mut self, __name: &str, __module: &str) {
        self.tests_run += 1;
        let __display = format!("{} (unittest.loader._FailedTest.{})", __name, __name);
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors.push((
            __display,
            format!(
                "AttributeError: module '{}' has no attribute '{}'\n",
                __module, __name
            ),
        ));
    }
    fn summary(&mut self) -> bool {
        let __elapsed = self.start.elapsed().as_secs_f64();
        if self.verbosity >= 1 {
            eprintln!();
        }
        for (__title, __list) in [("ERROR", &self.errors), ("FAIL", &self.failures)] {
            for (__header, __body) in __list.iter() {
                eprintln!("{}", "=".repeat(70));
                eprintln!("{}: {}", __title, __header);
                eprintln!("{}", "-".repeat(70));
                eprint!("{}", __body);
                if !__body.ends_with('\n') {
                    eprintln!();
                }
                eprintln!();
            }
        }
        for __header in &self.unexpected {
            eprintln!("{}", "=".repeat(70));
            eprintln!("UNEXPECTED SUCCESS: {}", __header);
        }
        eprintln!("{}", "-".repeat(70));
        eprintln!(
            "Ran {} test{} in {:.3}s",
            self.tests_run,
            if self.tests_run == 1 { "" } else { "s" },
            __elapsed
        );
        eprintln!();
        let __no_tests = self.tests_run == 0
            && self.skipped == 0
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let __success = !__no_tests
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let mut __infos: Vec<String> = Vec::new();
        if !self.failures.is_empty() {
            __infos.push(format!("failures={}", self.failures.len()));
        }
        if !self.errors.is_empty() {
            __infos.push(format!("errors={}", self.errors.len()));
        }
        if self.skipped > 0 {
            __infos.push(format!("skipped={}", self.skipped));
        }
        if self.expected_failures > 0 {
            __infos.push(format!("expected failures={}", self.expected_failures));
        }
        if !self.unexpected.is_empty() {
            __infos.push(format!("unexpected successes={}", self.unexpected.len()));
        }
        if __no_tests {
            eprintln!("NO TESTS RAN");
        } else if __success {
            if __infos.is_empty() {
                eprintln!("OK");
            } else {
                eprintln!("OK ({})", __infos.join(", "));
            }
        } else {
            eprintln!("FAILED ({})", __infos.join(", "));
        }
        __success
    }
}
fn __xlate_test_usage(__prog: &str) -> String {
    format!(
        "usage: {0} [-h] [-v] [-q] [--locals] [--durations N] [-f] [-c] [-b]\n                 [-k TESTNAMEPATTERNS]\n                 [tests ...]\n",
        __prog
    )
}
fn __xlate_parse_test_argv(
    __argv: Option<Vec<String>>,
    __verbosity: Option<i64>,
    __failfast: Option<bool>,
    __buffer: Option<bool>,
) -> __XlateTestOpts {
    let __raw: Vec<String> = match __argv {
        Some(__a) => __a,
        None => std::env::args().collect(),
    };
    let __prog_full = __raw
        .first()
        .cloned()
        .unwrap_or_else(|| "unittest".to_string());
    let __prog = __prog_full
        .rsplit('/')
        .next()
        .unwrap_or(&__prog_full)
        .to_string();
    let mut __opts = __XlateTestOpts {
        verbosity: __verbosity.unwrap_or(1),
        failfast: __failfast.unwrap_or(false),
        buffer: __buffer.unwrap_or(false),
        names: Vec::new(),
        patterns: Vec::new(),
    };
    let mut __verbose = false;
    let mut __quiet = false;
    let mut __i = 1;
    let mut __positional_only = false;
    while __i < __raw.len() {
        let __arg = __raw[__i].clone();
        __i += 1;
        if __positional_only || !__arg.starts_with('-') || __arg == "-" {
            __opts.names.push(__arg);
            continue;
        }
        if __arg == "--" {
            __positional_only = true;
            continue;
        }
        if let Some(__long) = __arg.strip_prefix("--") {
            let (__name, __value) = match __long.split_once('=') {
                Some((__n, __v)) => (__n, Some(__v.to_string())),
                None => (__long, None),
            };
            match __name {
                "help" => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                "verbose" => __verbose = true,
                "quiet" => __quiet = true,
                "failfast" => __opts.failfast = true,
                "catch" => {}
                "buffer" => __opts.buffer = true,
                "locals" => {}
                "durations" => {
                    if __value.is_none() {
                        __i += 1;
                    }
                }
                _ => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: {}", __prog, __arg);
                    std::process::exit(2);
                }
            }
            continue;
        }
        // short options, possibly combined
        let __chars: Vec<char> = __arg[1..].chars().collect();
        let mut __j = 0;
        while __j < __chars.len() {
            match __chars[__j] {
                'h' => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                'v' => __verbose = true,
                'q' => __quiet = true,
                'f' => __opts.failfast = true,
                'c' => {}
                'b' => __opts.buffer = true,
                'k' => {
                    let __rest: String = __chars[__j + 1..].iter().collect();
                    if !__rest.is_empty() {
                        __opts.patterns.push(__rest);
                    } else if __i < __raw.len() {
                        __opts.patterns.push(__raw[__i].clone());
                        __i += 1;
                    } else {
                        eprint!("{}", __xlate_test_usage(&__prog));
                        eprintln!("{}: error: argument -k: expected one argument", __prog);
                        std::process::exit(2);
                    }
                    break;
                }
                __other => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: -{}", __prog, __other);
                    std::process::exit(2);
                }
            }
            __j += 1;
        }
    }
    if __verbose {
        __opts.verbosity = 2;
    }
    if __quiet {
        __opts.verbosity = 0;
    }
    __opts
}
fn __xlate_fnmatch(__pattern: &str, __text: &str) -> bool {
    // Minimal fnmatch: * and ? wildcards.
    let __p: Vec<char> = __pattern.chars().collect();
    let __t: Vec<char> = __text.chars().collect();
    fn __m(__p: &[char], __t: &[char]) -> bool {
        if __p.is_empty() {
            return __t.is_empty();
        }
        match __p[0] {
            '*' => {
                for __k in 0..=__t.len() {
                    if __m(&__p[1..], &__t[__k..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__t.is_empty() && __m(&__p[1..], &__t[1..]),
            __c => !__t.is_empty() && __t[0] == __c && __m(&__p[1..], &__t[1..]),
        }
    }
    __m(&__p, &__t)
}
fn __xlate_test_selected(
    __opts: &__XlateTestOpts,
    __module: &str,
    __class: &str,
    __method: &str,
) -> bool {
    let __id = format!("{}.{}.{}", __module, __class, __method);
    if !__opts.patterns.is_empty()
        && !__opts
            .patterns
            .iter()
            .any(|__p| __id.contains(__p.as_str()) || __xlate_fnmatch(__p, &__id))
    {
        return false;
    }
    if __opts.names.is_empty() {
        return true;
    }
    __opts.names.iter().any(|__name| {
        __name == __module
            || __name == __class
            || __name == &format!("{}.{}", __module, __class)
            || __name == &format!("{}.{}", __class, __method)
            || __name == &__id
    })
}
fn __xlate_test_name_known(
    __opts: &__XlateTestOpts,
    __name: &str,
    __module: &str,
    __classes: &[(&str, &[&str])],
) -> bool {
    if __name == __module {
        return true;
    }
    for (__class, __methods) in __classes {
        if __name == *__class || __name == format!("{}.{}", __module, __class) {
            return true;
        }
        for __method in __methods.iter() {
            if __name == format!("{}.{}", __class, __method)
                || __name == format!("{}.{}.{}", __module, __class, __method)
            {
                return true;
            }
        }
    }
    let _ = __opts;
    false
}
thread_local! {
    static __XLATE_WARN_CAPTURES: std::cell::RefCell<Vec<Vec<__XlateWarning>>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn __xlate_warn(__category: &str, __message: String) {
    let __warning = __XlateWarning {
        message: __message,
        category: __category.to_string(),
    };
    let __captured = __XLATE_WARN_CAPTURES.with(|__caps| {
        let mut __caps = __caps.borrow_mut();
        if let Some(__top) = __caps.last_mut() {
            __top.push(__warning.clone());
            true
        } else {
            false
        }
    });
    if !__captured {
        eprintln!("{}: {}", __warning.category, __warning.message);
    }
}
fn __xlate_warn_capture_begin() {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().push(Vec::new()));
}
fn __xlate_warn_capture_end() -> Vec<__XlateWarning> {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().pop().unwrap_or_default())
}
fn __xlate_warning_matches(__actual: &str, __expected: &str) -> bool {
    __actual == __expected || __expected == "Warning" || __expected == "Exception"
}
fn __xlate_check_raises(
    __res: Result<(), (String, String)>,
    __match: &str,
    __display: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateExcContext {
    match __res {
        Ok(()) => {
            __xlate_assert_fail(__long, format!("{} not raised", __display), __msg);
        }
        Err((__kind, __text)) => {
            let __exc = __XlateExc {
                kind: __kind.clone(),
                msg: __text.clone(),
            };
            if !__xlate_exc_matches(&__exc, __match) {
                __xlate_raise(&__kind, __text);
            }
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__text) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __text),
                        __msg,
                    );
                }
            }
            __XlateExcContext {
                exception: __XlateRaisedExc {
                    kind: __kind,
                    msg: __text,
                },
            }
        }
    }
}
fn __xlate_check_logs(
    __res: Result<(), (String, String)>,
    __records: Vec<(i64, String, String)>,
    __target_name: String,
    __level: i64,
    __no_logs: bool,
    __long: bool,
) -> __XlateLogsContext {
    if let Err((__kind, __msg)) = __res {
        __xlate_raise(&__kind, __msg);
    }
    let __output: Vec<String> = __records
        .iter()
        .map(|(__lvl, __name, __msg)| {
            format!("{}:{}:{}", __xlate_log_level_name(*__lvl), __name, __msg)
        })
        .collect();
    if __no_logs {
        if !__records.is_empty() {
            __xlate_assert_fail(
                __long,
                format!(
                    "Unexpected logs found: [{}]",
                    __output
                        .iter()
                        .map(|__s| __xlate_py_str_repr(__s))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None,
            );
        }
    } else if __records.is_empty() {
        __xlate_assert_fail(
            __long,
            format!(
                "no logs of level {} or higher triggered on {}",
                __xlate_log_level_name(__level),
                __target_name
            ),
            None,
        );
    }
    __XlateLogsContext {
        output: __output,
        records: __records
            .into_iter()
            .map(|(__lvl, __name, __msg)| __XlateLogRecord {
                levelno: __lvl,
                levelname: __xlate_log_level_name(__lvl),
                name: __name,
                msg: __msg,
            })
            .collect(),
    }
}
fn __xlate_check_warns(
    __res: Result<(), (String, String)>,
    __warnings: Vec<__XlateWarning>,
    __expected: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateWarnContext {
    if let Err((__kind, __text)) = __res {
        __xlate_raise(&__kind, __text);
    }
    let __found = __warnings
        .iter()
        .find(|__w| __xlate_warning_matches(&__w.category, __expected));
    match __found {
        None => {
            __xlate_assert_fail(__long, format!("{} not triggered", __expected), __msg);
        }
        Some(__w) => {
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__w.message) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __w.message),
                        __msg,
                    );
                }
            }
            __XlateWarnContext {
                warning: __w.clone(),
                filename: String::new(),
                lineno: 0,
            }
        }
    }
}

fn __xlate_assert_count_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    let __xs = match &__a {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__a.clone()],
    };
    let __ys = match &__b {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__b.clone()],
    };
    let mut __distinct: Vec<__XlatePyVal> = Vec::new();
    for __x in __xs.iter().chain(__ys.iter()) {
        if !__distinct.iter().any(|__d| __xlate_py_eq(__d, __x)) {
            __distinct.push(__x.clone());
        }
    }
    let mut __lines: Vec<String> = Vec::new();
    for __d in &__distinct {
        let __c1 = __xs.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        let __c2 = __ys.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        if __c1 != __c2 {
            __lines.push(format!(
                "First has {}, Second has {}:  {}",
                __c1,
                __c2,
                __xlate_py_repr(__d)
            ));
        }
    }
    if !__lines.is_empty() {
        __xlate_assert_fail(
            __long,
            format!("Element counts were not equal:\n{}", __lines.join("\n")),
            __msg,
        );
    }
}

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import json (mapped)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import unittest (mapped)

// import pathlib (mapped)

// import types (SimpleNamespace mapped)

// project import `core.general` resolved via crate::

// project import `core.game.gambling` resolved via crate::

// project import `core.general.circulation` resolved via crate::

pub use crate::core::general::items::items::ItemError;

// project import `cogs` resolved via crate::

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): BetModal, BlackjackView, DiceModal, DiceView, DoubleView, GamblingCog, SlotStartModal, SlotView, _slot_embed (tests/test_gambling.py:28:0)

pub use crate::core::game::gambling::cog::_double_status_text;
pub use crate::core::game::gambling::cog::_fmt_multiplier;

// UNIMPLEMENTED: class _ScriptedRandom: inheritance from random.Random is not supported in v1 (tests/test_gambling.py:32:0)

// UNIMPLEMENTED: function _store: return type annotation has no Rust equivalent in v1 (tests/test_gambling.py:63:0)

// UNIMPLEMENTED: function _user_state: return type annotation has no Rust equivalent in v1 (tests/test_gambling.py:70:0)

// UNIMPLEMENTED: function _funded_economy: return type annotation has no Rust equivalent in v1 (tests/test_gambling.py:77:0)

// UNIMPLEMENTED: function _slot_session: return type annotation has no Rust equivalent in v1 (tests/test_gambling.py:85:0)

pub struct DefinitionTest {
    pub __base: __XlateTestCase,
}
impl DefinitionTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_slot_tables_match_original" => __xlate_catch(|| {
                            self.test_slot_tables_match_original();
                        }),
                        "test_calc_total_matches_original" => __xlate_catch(|| {
                            self.test_calc_total_matches_original();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_slot_tables_match_original(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Int((crate::core::game::gambling::gambling::SLOT_BET) as i128),
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Tuple(vec![
                __XlatePyVal::Int((crate::core::game::gambling::gambling::SLOT_MIN_SPINS) as i128),
                __XlatePyVal::Int((crate::core::game::gambling::gambling::SLOT_MAX_SPINS) as i128),
            ]),
            __XlatePyVal::Tuple(vec![
                __XlatePyVal::Int((10) as i128),
                __XlatePyVal::Int((1000) as i128),
            ]),
            self.__base.long_message,
            None,
        );
        let mut weights = crate::core::game::gambling::gambling::_reel_weights(false, false, 0.5);
        __xlate_assert_eq(
            __XlatePyVal::Int(((weights).len() as i64) as i128),
            __XlatePyVal::Int((10) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((__xlate_index(&weights, 6 as i64)) as i128),
            __XlatePyVal::Int((16) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((__xlate_index(&weights, 7 as i64)) as i128),
            __XlatePyVal::Int((5) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((weights.iter().cloned().sum::<i64>()) as i128),
            __XlatePyVal::Int((85) as i128),
            self.__base.long_message,
            None,
        );
        let mut kakuhen_weights =
            crate::core::game::gambling::gambling::_reel_weights(true, false, 0.5);
        __xlate_assert_eq(
            __XlatePyVal::Int((__xlate_index(&kakuhen_weights, 6 as i64)) as i128),
            __XlatePyVal::Int((14) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((kakuhen_weights.iter().cloned().sum::<i64>()) as i128),
            __XlatePyVal::Int((83) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_calc_total_matches_original(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (crate::core::game::gambling::gambling::calc_total(vec![10, 9])) as i128,
            ),
            __XlatePyVal::Int((19) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (crate::core::game::gambling::gambling::calc_total(vec![11, 10])) as i128,
            ),
            __XlatePyVal::Int((21) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (crate::core::game::gambling::gambling::calc_total(vec![11, 9, 5])) as i128,
            ),
            __XlatePyVal::Int((15) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (crate::core::game::gambling::gambling::calc_total(vec![10, 10, 5])) as i128,
            ),
            __XlatePyVal::Int((25) as i128),
            self.__base.long_message,
            None,
        );
    }
}

pub struct SlotStoreTest {
    pub __base: __XlateTestCase,
}
impl SlotStoreTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_start_validation_and_conflict" => __xlate_catch(|| {
                            self.test_start_validation_and_conflict();
                        }),
                        "test_pair_pays_base_multiplier" => __xlate_catch(|| {
                            self.test_pair_pays_base_multiplier();
                        }),
                        "test_miss_increments_lose_streak" => __xlate_catch(|| {
                            self.test_miss_increments_lose_streak();
                        }),
                        "test_pity_after_three_loses" => __xlate_catch(|| {
                            self.test_pity_after_three_loses();
                        }),
                        "test_seven_bonus_enters_kakuhen" => __xlate_catch(|| {
                            self.test_seven_bonus_enters_kakuhen();
                        }),
                        "test_kakuhen_multiplier_and_end" => __xlate_catch(|| {
                            self.test_kakuhen_multiplier_and_end();
                        }),
                        "test_kakuhen_decrease_on_six_match" => __xlate_catch(|| {
                            self.test_kakuhen_decrease_on_six_match();
                        }),
                        "test_kakuhen_extend_on_two_sevens" => __xlate_catch(|| {
                            self.test_kakuhen_extend_on_two_sevens();
                        }),
                        "test_super_jackpot" => __xlate_catch(|| {
                            self.test_super_jackpot();
                        }),
                        "test_six_penalty" => __xlate_catch(|| {
                            self.test_six_penalty();
                        }),
                        "test_six_confiscate" => __xlate_catch(|| {
                            self.test_six_confiscate();
                        }),
                        "test_force_six_from_counter" => __xlate_catch(|| {
                            self.test_force_six_from_counter();
                        }),
                        "test_session_finishes_after_last_spin" => __xlate_catch(|| {
                            self.test_session_finishes_after_last_spin();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_start_validation_and_conflict(&mut self) {
        let __td_0 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_0.name();
        let mut store = _store(tmp, { None }, { None });
        let __ut_res_1 = __xlate_catch(|| {
            store.start_slot(
                "1".to_string(),
                crate::core::game::gambling::gambling::SLOT_MIN_SPINS - 1,
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_1,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_2 = __xlate_catch(|| {
            store.start_slot(
                "1".to_string(),
                crate::core::game::gambling::gambling::SLOT_MAX_SPINS + 1,
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_2,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        store.start_slot("1".to_string(), 10);
        let __ut_res_3 = __xlate_catch(|| {
            store.start_slot("1".to_string(), 10);
        });
        let _ = __xlate_check_raises(
            __ut_res_3,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_4 = __xlate_catch(|| {
            store.spin_slot("2".to_string(), false, 0.5);
        });
        let _ = __xlate_check_raises(
            __ut_res_4,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        __td_0.exit();
    }
    pub fn test_pair_pays_base_multiplier(&mut self) {
        let __td_5 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_5.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![1, 1, 2, 3, 4, 5, 9]], (), ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_slot("1".to_string(), 10);
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("max_match")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "max_match")))
                    .clone()),
            ),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int((1000.0 * 1.1 as i64) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("remaining")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "remaining")))
                    .clone()),
            ),
            __XlatePyVal::Int((9) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __xlate_py_from_json(
                &((result)
                    .get("finished")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "finished")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("lose_streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lose_streak")))
                    .clone()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __td_5.exit();
    }
    pub fn test_miss_increments_lose_streak(&mut self) {
        let __td_6 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_6.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![0, 1, 2, 3, 4, 5, 9]], (), ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_slot("1".to_string(), 10);
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("lose_streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lose_streak")))
                    .clone()),
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __td_6.exit();
    }
    pub fn test_pity_after_three_loses(&mut self) {
        let __td_7 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_7.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![0, 1, 2, 3, 4, 5, 9]], (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([(
                                "lose_streak".to_string(),
                                serde_json::to_value(&(3)).unwrap(),
                            )])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![(("1").to_string(), (_slot_session(10, 10)).clone())]
                            .into_iter()
                            .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("pity").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int((1000 * 50) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("lose_streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lose_streak")))
                    .clone()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __td_7.exit();
    }
    pub fn test_seven_bonus_enters_kakuhen(&mut self) {
        let __td_8 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_8.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![7, 7, 7, 1, 2, 3, 4]], (), ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_slot("1".to_string(), 10);
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("seven_bonus").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("kakuhen_start").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int(((1000 * 6 as i64) * 5) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("kakuhen")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kakuhen")))
                    .clone()),
            ),
            __XlatePyVal::Int((crate::core::game::gambling::gambling::SLOT_KAKUHEN_SPINS) as i128),
            self.__base.long_message,
            None,
        );
        __td_8.exit();
    }
    pub fn test_kakuhen_multiplier_and_end(&mut self) {
        let __td_9 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_9.name();
        let mut rng = _ScriptedRandom::new(
            (),
            vec![vec![3, 3, 1, 2, 4, 5, 9], vec![0, 1, 2, 3, 4, 5, 9]],
            (),
            (),
        );
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([(
                                "kakuhen".to_string(),
                                serde_json::to_value(&(2)).unwrap(),
                            )])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![(("1").to_string(), (_slot_session(10, 10)).clone())]
                            .into_iter()
                            .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        let mut first = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("kakuhen_multiplier").to_string()),
            __xlate_py_from_json(
                &((first)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((first)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int(((1000.0 * 1.1 as i64) * 3) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("kakuhen")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kakuhen")))
                    .clone()),
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut second = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("kakuhen_end").to_string()),
            __xlate_py_from_json(
                &((second)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("kakuhen")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kakuhen")))
                    .clone()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("six_counter")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "six_counter")))
                    .clone()),
            ),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        __td_9.exit();
    }
    pub fn test_kakuhen_decrease_on_six_match(&mut self) {
        let __td_10 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_10.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![6, 6, 6, 1, 2, 3, 4]], (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([(
                                "kakuhen".to_string(),
                                serde_json::to_value(&(5)).unwrap(),
                            )])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![(("1").to_string(), (_slot_session(10, 10)).clone())]
                            .into_iter()
                            .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("kakuhen_decrease").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("kakuhen_multiplier").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int((1000 * 6 as i64) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("kakuhen")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kakuhen")))
                    .clone()),
            ),
            __XlatePyVal::Int((3) as i128),
            self.__base.long_message,
            None,
        );
        __td_10.exit();
    }
    pub fn test_kakuhen_extend_on_two_sevens(&mut self) {
        let __td_11 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_11.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![7, 7, 1, 2, 3, 4, 5]], (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([(
                                "kakuhen".to_string(),
                                serde_json::to_value(&(3)).unwrap(),
                            )])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![(("1").to_string(), (_slot_session(10, 10)).clone())]
                            .into_iter()
                            .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("kakuhen_extend").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int(((1000.0 * 1.1 as i64) * 5 * 3) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("kakuhen")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "kakuhen")))
                    .clone()),
            ),
            __XlatePyVal::Int((3) as i128),
            self.__base.long_message,
            None,
        );
        __td_11.exit();
    }
    pub fn test_super_jackpot(&mut self) {
        let __td_12 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_12.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![7, 7, 7, 7, 7, 7, 7]], (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([(
                                "kakuhen".to_string(),
                                serde_json::to_value(&(2)).unwrap(),
                            )])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![(("1").to_string(), (_slot_session(10, 10)).clone())]
                            .into_iter()
                            .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("super_jackpot").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int(
                (1000 * crate::core::game::gambling::gambling::SLOT_SUPER_JACKPOT_MULTIPLIER)
                    as i128,
            ),
            self.__base.long_message,
            None,
        );
        __td_12.exit();
    }
    pub fn test_six_penalty(&mut self) {
        let __td_13 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_13.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![6, 6, 1, 2, 3, 4, 5]], (), ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_slot("1".to_string(), 10);
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("six_penalty").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int(
                (-1000 * crate::core::game::gambling::gambling::SLOT_SIX_PENALTY_MULTIPLIER)
                    as i128,
            ),
            self.__base.long_message,
            None,
        );
        __td_13.exit();
    }
    pub fn test_six_confiscate(&mut self) {
        let __td_14 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_14.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![6, 6, 6, 6, 6, 1, 2]], (), ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_slot("1".to_string(), 10);
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("six_confiscate").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __xlate_py_from_json(
                &((result)
                    .get("confiscate")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "confiscate")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reward")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reward")))
                    .clone()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __td_14.exit();
    }
    pub fn test_force_six_from_counter(&mut self) {
        let __td_15 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_15.name();
        let mut rng = _ScriptedRandom::new(vec![0.99, 0.4], vec![vec![1, 2]], (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([(
                                "six_counter".to_string(),
                                serde_json::to_value(&(100)).unwrap(),
                            )])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![(("1").to_string(), (_slot_session(10, 10)).clone())]
                            .into_iter()
                            .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("reels")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "reels")))
                    .clone()),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Int((6) as i128),
                __XlatePyVal::Int((6) as i128),
                __XlatePyVal::Int((6) as i128),
                __XlatePyVal::Int((6) as i128),
                __XlatePyVal::Int((6) as i128),
                __XlatePyVal::Int((1) as i128),
                __XlatePyVal::Int((2) as i128),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __xlate_py_from_json(
                &((result)
                    .get("confiscate")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "confiscate")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("six_counter")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "six_counter")))
                    .clone()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __td_15.exit();
    }
    pub fn test_session_finishes_after_last_spin(&mut self) {
        let __td_16 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_16.name();
        let mut rng = _ScriptedRandom::new((), vec![vec![0, 1, 2, 3, 4, 5, 9]], (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![(("1").to_string(), (_slot_session(1, 10)).clone())]
                            .into_iter()
                            .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_true(
            __xlate_py_from_json(
                &((result)
                    .get("finished")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "finished")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_18) => __xlate_py_from_json((__pyv_18)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __td_16.exit();
    }
}

pub struct DoubleStoreTest {
    pub __base: __XlateTestCase,
}
impl DoubleStoreTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_start_validation_and_conflict" => __xlate_catch(|| {
                            self.test_start_validation_and_conflict();
                        }),
                        "test_go_win_grows_multiplier" => __xlate_catch(|| {
                            self.test_go_win_grows_multiplier();
                        }),
                        "test_go_lose_ends_session_and_counts_streak" => __xlate_catch(|| {
                            self.test_go_lose_ends_session_and_counts_streak();
                        }),
                        "test_internal_rate_fever" => __xlate_catch(|| {
                            self.test_internal_rate_fever();
                        }),
                        "test_fever_win_rate_applies" => __xlate_catch(|| {
                            self.test_fever_win_rate_applies();
                        }),
                        "test_charge_turns_fever_on_win" => __xlate_catch(|| {
                            self.test_charge_turns_fever_on_win();
                        }),
                        "test_fever_exits_after_three_wins" => __xlate_catch(|| {
                            self.test_fever_exits_after_three_wins();
                        }),
                        "test_lose_streak_modes" => __xlate_catch(|| {
                            self.test_lose_streak_modes();
                        }),
                        "test_lose_streak_is_shared_with_slot" => __xlate_catch(|| {
                            self.test_lose_streak_is_shared_with_slot();
                        }),
                        "test_cashout_payout_and_hell_drop" => __xlate_catch(|| {
                            self.test_cashout_payout_and_hell_drop();
                        }),
                        "test_cashout_small_payout_keeps_mode" => __xlate_catch(|| {
                            self.test_cashout_small_payout_keeps_mode();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_start_validation_and_conflict(&mut self) {
        let __td_19 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_19.name();
        let mut store = _store(tmp, { None }, { None });
        let __ut_res_20 = __xlate_catch(|| {
            store.start_double("1".to_string(), 0);
        });
        let _ = __xlate_check_raises(
            __ut_res_20,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        store.start_double("1".to_string(), 100);
        let __ut_res_21 = __xlate_catch(|| {
            store.start_double("1".to_string(), 100);
        });
        let _ = __xlate_check_raises(
            __ut_res_21,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_22 = __xlate_catch(|| {
            store.double_go("2".to_string());
        });
        let _ = __xlate_check_raises(
            __ut_res_22,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        __td_19.exit();
    }
    pub fn test_go_win_grows_multiplier(&mut self) {
        let __td_23 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_23.name();
        let mut rng = _ScriptedRandom::new(vec![0.5], (), (), ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_double("1".to_string(), 1000);
        let mut result = store.double_go("1".to_string());
        __xlate_assert_true(
            __xlate_py_from_json(
                &((result)
                    .get("win")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "win")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_almost_eq(
            __xlate_py_from_json(
                &((result)
                    .get("multiplier")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "multiplier")))
                    .clone()),
            ),
            __XlatePyVal::Float((1.6)),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("current_value")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "current_value")))
                    .clone()),
            ),
            __XlatePyVal::Int((1600) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __xlate_py_from_json(
                &((result)
                    .get("finished")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "finished")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __td_23.exit();
    }
    pub fn test_go_lose_ends_session_and_counts_streak(&mut self) {
        let __td_24 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_24.name();
        let mut rng = _ScriptedRandom::new(vec![0.99], (), (), ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_double("1".to_string(), 1000);
        let mut result = store.double_go("1".to_string());
        __xlate_assert_false(
            __xlate_py_from_json(
                &((result)
                    .get("win")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "win")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __xlate_py_from_json(
                &((result)
                    .get("finished")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "finished")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_26) => __xlate_py_from_json((__pyv_26)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("lose_streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lose_streak")))
                    .clone()),
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __td_24.exit();
    }
    pub fn test_internal_rate_fever(&mut self) {
        let __td_27 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_27.name();
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("1").to_string(),
                                (_user_state(HashMap::from([(
                                    "internal_mode".to_string(),
                                    serde_json::Value::String(("FEVER").to_string()),
                                )])))
                                .clone(),
                            ),
                            (
                                ("2").to_string(),
                                (_user_state(HashMap::from([(
                                    "internal_mode".to_string(),
                                    serde_json::Value::String(("HELL").to_string()),
                                )])))
                                .clone(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, { None }, Some(state));
        __xlate_assert_eq(
            __XlatePyVal::Float((store.internal_rate("1".to_string()))),
            __XlatePyVal::Float((crate::core::game::gambling::gambling::DOUBLE_RATE_FEVER)),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Float((store.internal_rate("2".to_string()))),
            __XlatePyVal::Float((crate::core::game::gambling::gambling::DOUBLE_RATE_NORMAL)),
            self.__base.long_message,
            None,
        );
        __td_27.exit();
    }
    pub fn test_fever_win_rate_applies(&mut self) {
        let __td_28 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_28.name();
        let mut rng = _ScriptedRandom::new(vec![0.7], (), (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([(
                                "internal_mode".to_string(),
                                serde_json::Value::String(("FEVER").to_string()),
                            )])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        store.start_double("1".to_string(), 100);
        __xlate_assert_true(
            __xlate_py_from_json(
                &((store.double_go("1".to_string()))
                    .get("win")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "win")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __td_28.exit();
    }
    pub fn test_charge_turns_fever_on_win(&mut self) {
        let __td_29 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_29.name();
        let mut rng = _ScriptedRandom::new(vec![0.5], (), (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([(
                                "internal_mode".to_string(),
                                serde_json::Value::String(("CHARGE").to_string()),
                            )])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        store.start_double("1".to_string(), 100);
        store.double_go("1".to_string());
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("internal_mode")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "internal_mode")))
                    .clone()),
            ),
            __XlatePyVal::Str(("FEVER").to_string()),
            self.__base.long_message,
            None,
        );
        __td_29.exit();
    }
    pub fn test_fever_exits_after_three_wins(&mut self) {
        let __td_30 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_30.name();
        let mut rng = _ScriptedRandom::new(vec![0.5], (), (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([
                                (
                                    "internal_mode".to_string(),
                                    serde_json::Value::String(("FEVER").to_string()),
                                ),
                                (
                                    "win_streak".to_string(),
                                    serde_json::to_value(&(2)).unwrap(),
                                ),
                            ])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        store.start_double("1".to_string(), 100);
        store.double_go("1".to_string());
        let mut state_after = store.user_state("1".to_string());
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((state_after)
                    .get("internal_mode")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "internal_mode")))
                    .clone()),
            ),
            __XlatePyVal::Str(("NORMAL").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((state_after)
                    .get("win_streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "win_streak")))
                    .clone()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __td_30.exit();
    }
    pub fn test_lose_streak_modes(&mut self) {
        let __td_31 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_31.name();
        let mut rng = _ScriptedRandom::new(vec![0.99, 0.99], (), (), ());
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("1").to_string(),
                                (_user_state(HashMap::from([(
                                    "lose_streak".to_string(),
                                    serde_json::to_value(&(2)).unwrap(),
                                )])))
                                .clone(),
                            ),
                            (
                                ("2").to_string(),
                                (_user_state(HashMap::from([(
                                    "lose_streak".to_string(),
                                    serde_json::to_value(&(5)).unwrap(),
                                )])))
                                .clone(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, Some(rng), Some(state));
        store.start_double("1".to_string(), 100);
        store.double_go("1".to_string());
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("internal_mode")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "internal_mode")))
                    .clone()),
            ),
            __XlatePyVal::Str(("HELL").to_string()),
            self.__base.long_message,
            None,
        );
        store.start_double("2".to_string(), 100);
        store.double_go("2".to_string());
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("2".to_string()))
                    .get("internal_mode")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "internal_mode")))
                    .clone()),
            ),
            __XlatePyVal::Str(("CHARGE").to_string()),
            self.__base.long_message,
            None,
        );
        __td_31.exit();
    }
    pub fn test_lose_streak_is_shared_with_slot(&mut self) {
        let __td_32 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_32.name();
        let mut rng = _ScriptedRandom::new(
            vec![0.99, 0.99, 0.99],
            vec![vec![0, 1, 2, 3, 4, 5, 9]],
            (),
            (),
        );
        let mut store = _store(tmp, Some(rng), { None });
        for _ in 0..3 {
            store.start_double("1".to_string(), 100);
            store.double_go("1".to_string());
        }
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("lose_streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lose_streak")))
                    .clone()),
            ),
            __XlatePyVal::Int((3) as i128),
            self.__base.long_message,
            None,
        );
        store.start_slot("1".to_string(), 10);
        let mut result = store.spin_slot("1".to_string(), false, 0.5);
        __xlate_assert_in(
            __XlatePyVal::Str(("pity").to_string()),
            __xlate_py_from_json(
                &((result)
                    .get("events")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "events")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __td_32.exit();
    }
    pub fn test_cashout_payout_and_hell_drop(&mut self) {
        let __td_33 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_33.name();
        let mut rng = _ScriptedRandom::new(vec![0.5], (), (), ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_double("1".to_string(), 1000);
        store.double_go("1".to_string());
        let mut result = store.double_cashout("1".to_string());
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("payout")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "payout")))
                    .clone()),
            ),
            __XlatePyVal::Int((1600) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_35) => __xlate_py_from_json((__pyv_35)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("internal_mode")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "internal_mode")))
                    .clone()),
            ),
            __XlatePyVal::Str(("HELL").to_string()),
            self.__base.long_message,
            None,
        );
        __td_33.exit();
    }
    pub fn test_cashout_small_payout_keeps_mode(&mut self) {
        let __td_36 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_36.name();
        let mut store = _store(tmp, { None }, { None });
        store.start_double("1".to_string(), 100);
        let mut result = store.double_cashout("1".to_string());
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("payout")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "payout")))
                    .clone()),
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((store.user_state("1".to_string()))
                    .get("internal_mode")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "internal_mode")))
                    .clone()),
            ),
            __XlatePyVal::Str(("NORMAL").to_string()),
            self.__base.long_message,
            None,
        );
        __td_36.exit();
    }
}

pub struct BlackjackStoreTest {
    pub __base: __XlateTestCase,
}
impl BlackjackStoreTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_start_validation_and_deal" => __xlate_catch(|| {
                            self.test_start_validation_and_deal();
                        }),
                        "test_hit_without_bust" => __xlate_catch(|| {
                            self.test_hit_without_bust();
                        }),
                        "test_hit_bust_ends_session" => __xlate_catch(|| {
                            self.test_hit_bust_ends_session();
                        }),
                        "test_stand_dealer_draws_and_busts" => __xlate_catch(|| {
                            self.test_stand_dealer_draws_and_busts();
                        }),
                        "test_stand_lose_and_push" => __xlate_catch(|| {
                            self.test_stand_lose_and_push();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_start_validation_and_deal(&mut self) {
        let __td_37 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_37.name();
        let mut rng = _ScriptedRandom::new((), (), vec![5, 6, 10, 9], ());
        let mut store = _store(tmp, Some(rng), { None });
        let __ut_res_38 = __xlate_catch(|| {
            store.start_blackjack(
                "1".to_string(),
                crate::core::game::gambling::gambling::BLACKJACK_MIN_BET - 1,
            );
        });
        let _ = __xlate_check_raises(
            __ut_res_38,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        let mut session = store.start_blackjack("1".to_string(), 100);
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((session)
                    .get("player")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "player")))
                    .clone()),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Int((5) as i128),
                __XlatePyVal::Int((6) as i128),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((session)
                    .get("dealer")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dealer")))
                    .clone()),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Int((10) as i128),
                __XlatePyVal::Int((9) as i128),
            ]),
            self.__base.long_message,
            None,
        );
        let __ut_res_39 = __xlate_catch(|| {
            store.start_blackjack("1".to_string(), 100);
        });
        let _ = __xlate_check_raises(
            __ut_res_39,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        __td_37.exit();
    }
    pub fn test_hit_without_bust(&mut self) {
        let __td_40 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_40.name();
        let mut rng = _ScriptedRandom::new((), (), vec![5, 6, 10, 9, 3], ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_blackjack("1".to_string(), 100);
        let mut result = store.blackjack_hit("1".to_string());
        __xlate_assert_false(
            __xlate_py_from_json(
                &((result)
                    .get("bust")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "bust")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("total")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "total")))
                    .clone()),
            ),
            __XlatePyVal::Int((14) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_42) => __xlate_py_from_json((__pyv_42)),
                None => __XlatePyVal::Null,
            };
            if matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    "unexpectedly None".to_string(),
                    None,
                );
            }
        };
        __td_40.exit();
    }
    pub fn test_hit_bust_ends_session(&mut self) {
        let __td_43 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_43.name();
        let mut rng = _ScriptedRandom::new((), (), vec![10, 9, 10, 9, 5], ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_blackjack("1".to_string(), 100);
        let mut result = store.blackjack_hit("1".to_string());
        __xlate_assert_true(
            __xlate_py_from_json(
                &((result)
                    .get("bust")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "bust")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("payout")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "payout")))
                    .clone()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_45) => __xlate_py_from_json((__pyv_45)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __td_43.exit();
    }
    pub fn test_stand_dealer_draws_and_busts(&mut self) {
        let __td_46 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_46.name();
        let mut rng = _ScriptedRandom::new((), (), vec![10, 9, 10, 6, 10], ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_blackjack("1".to_string(), 100);
        let mut result = store.blackjack_stand("1".to_string());
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("dealer")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "dealer")))
                    .clone()),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Int((10) as i128),
                __XlatePyVal::Int((6) as i128),
                __XlatePyVal::Int((10) as i128),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("outcome")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcome")))
                    .clone()),
            ),
            __XlatePyVal::Str(("win").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("payout")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "payout")))
                    .clone()),
            ),
            __XlatePyVal::Int((200) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_48) => __xlate_py_from_json((__pyv_48)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __td_46.exit();
    }
    pub fn test_stand_lose_and_push(&mut self) {
        let __td_49 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_49.name();
        let mut rng = _ScriptedRandom::new((), (), vec![10, 8, 10, 9, 10, 9, 10, 9], ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_blackjack("1".to_string(), 100);
        let mut lose = store.blackjack_stand("1".to_string());
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((lose)
                    .get("outcome")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcome")))
                    .clone()),
            ),
            __XlatePyVal::Str(("lose").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((lose)
                    .get("payout")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "payout")))
                    .clone()),
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        store.start_blackjack("2".to_string(), 100);
        let mut push = store.blackjack_stand("2".to_string());
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((push)
                    .get("outcome")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcome")))
                    .clone()),
            ),
            __XlatePyVal::Str(("push").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((push)
                    .get("payout")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "payout")))
                    .clone()),
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
        __td_49.exit();
    }
}

pub struct DiceStoreTest {
    pub __base: __XlateTestCase,
}
impl DiceStoreTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_hit_and_miss" => __xlate_catch(|| {
                            self.test_hit_and_miss();
                        }),
                        "test_validation" => __xlate_catch(|| {
                            self.test_validation();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_hit_and_miss(&mut self) {
        let __td_50 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_50.name();
        let mut rng = _ScriptedRandom::new((), (), (), vec![7, 3]);
        let mut store = _store(tmp, Some(rng), { None });
        __xlate_assert_true(
            __xlate_py_from_json(
                &((store.play_dice(100, 7))
                    .get("hit")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hit")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        let mut result = store.play_dice(100, 7);
        __xlate_assert_false(
            __xlate_py_from_json(
                &((result)
                    .get("hit")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hit")))
                    .clone()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((result)
                    .get("rolled")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "rolled")))
                    .clone()),
            ),
            __XlatePyVal::Int((3) as i128),
            self.__base.long_message,
            None,
        );
        __td_50.exit();
    }
    pub fn test_validation(&mut self) {
        let __td_51 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_51.name();
        let mut store = _store(tmp, { None }, { None });
        let __ut_res_52 = __xlate_catch(|| {
            store.play_dice(crate::core::game::gambling::gambling::DICE_MIN_MAX - 1, 1);
        });
        let _ = __xlate_check_raises(
            __ut_res_52,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_53 = __xlate_catch(|| {
            store.play_dice(crate::core::game::gambling::gambling::DICE_MAX_MAX + 1, 1);
        });
        let _ = __xlate_check_raises(
            __ut_res_53,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_54 = __xlate_catch(|| {
            store.play_dice(100, 0);
        });
        let _ = __xlate_check_raises(
            __ut_res_54,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        let __ut_res_55 = __xlate_catch(|| {
            store.play_dice(100, 101);
        });
        let _ = __xlate_check_raises(
            __ut_res_55,
            "ItemError",
            "ItemError",
            None,
            self.__base.long_message,
            None,
        );
        __td_51.exit();
    }
}

pub struct PersistenceTest {
    pub __base: __XlateTestCase,
}
impl PersistenceTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_roundtrip_keeps_state_and_session" => __xlate_catch(|| {
                            self.test_roundtrip_keeps_state_and_session();
                        }),
                        "test_orphaned_refunds_cover_all_kinds" => __xlate_catch(|| {
                            self.test_orphaned_refunds_cover_all_kinds();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_roundtrip_keeps_state_and_session(&mut self) {
        let __td_56 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_56.name();
        let mut rng = _ScriptedRandom::new(vec![0.5], (), (), ());
        let mut store = _store(tmp, Some(rng), { None });
        store.start_double("1".to_string(), 1000);
        store.double_go("1".to_string());
        store.flush();
        let mut reloaded = crate::core::game::gambling::gambling::GamblingStore::new(
            std::path::PathBuf::from(tmp).join("gambling.json"),
            { None },
            20,
            60.0,
        );
        let mut session = reloaded.session("1".to_string());
        {
            let __v = match &(session) {
                Some(__pyv_58) => __xlate_py_from_json((__pyv_58)),
                None => __XlatePyVal::Null,
            };
            if matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    "unexpectedly None".to_string(),
                    None,
                );
            }
        };
        __xlate_assert_almost_eq(
            __xlate_py_from_json(&(session["multiplier"])),
            __XlatePyVal::Float((1.6)),
            None,
            None,
            false,
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((reloaded.user_state("1".to_string()))
                    .get("win_streak")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "win_streak")))
                    .clone()),
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __td_56.exit();
    }
    pub fn test_orphaned_refunds_cover_all_kinds(&mut self) {
        let __td_59 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_59.name();
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (("1").to_string(), (_slot_session(3, 10)).clone()),
                            (
                                ("2").to_string(),
                                (serde_json::Value::Object(
                                    vec![
                                        (
                                            ("kind").to_string(),
                                            serde_json::to_value(&("double")).unwrap(),
                                        ),
                                        (
                                            ("bet").to_string(),
                                            serde_json::to_value(&(500)).unwrap(),
                                        ),
                                        (
                                            ("multiplier").to_string(),
                                            serde_json::to_value(&(1.9)).unwrap(),
                                        ),
                                        (
                                            ("streak").to_string(),
                                            serde_json::to_value(&(1)).unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                ))
                                .clone(),
                            ),
                            (
                                ("3").to_string(),
                                (serde_json::Value::Object(
                                    vec![
                                        (
                                            ("kind").to_string(),
                                            serde_json::to_value(&("blackjack")).unwrap(),
                                        ),
                                        (
                                            ("bet").to_string(),
                                            serde_json::to_value(&(200)).unwrap(),
                                        ),
                                        (
                                            ("player").to_string(),
                                            serde_json::to_value(
                                                &(vec![
                                                    serde_json::to_value(&(10)).unwrap(),
                                                    serde_json::to_value(&(9)).unwrap(),
                                                ]),
                                            )
                                            .unwrap(),
                                        ),
                                        (
                                            ("dealer").to_string(),
                                            serde_json::to_value(
                                                &(vec![
                                                    serde_json::to_value(&(10)).unwrap(),
                                                    serde_json::to_value(&(9)).unwrap(),
                                                ]),
                                            )
                                            .unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                ))
                                .clone(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, { None }, Some(state));
        let mut refunds = store.orphaned_refunds();
        let mut by_user = refunds
            .iter()
            .map(|r| {
                (
                    (*r).get("user_id")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "user_id")))
                        .clone(),
                    (*r).clone(),
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((by_user
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone())
                .get("amount")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "amount")))
                .clone()),
            ),
            __XlatePyVal::Int((3 * crate::core::game::gambling::gambling::SLOT_BET) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((by_user
                    .get("2")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "2")))
                    .clone())
                .get("amount")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "amount")))
                .clone()),
            ),
            __XlatePyVal::Int((500) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((by_user
                    .get("3")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "3")))
                    .clone())
                .get("amount")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "amount")))
                .clone()),
            ),
            __XlatePyVal::Int((200) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_61) => __xlate_py_from_json((__pyv_61)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __XlatePyVal::List(
                (store.orphaned_refunds())
                    .iter()
                    .map(|__pyv_63| __xlate_py_from_json((__pyv_63)))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __td_59.exit();
    }
}

#[derive(Debug)]
pub struct _FakeWallet {
    pub balances: HashMap<String, i64>,
}
impl _FakeWallet {
    pub fn new(balances: HashMap<String, i64>) -> Self {
        let mut __this = Self {
            balances: std::collections::HashMap::new(),
        };
        __this.balances = balances.clone();
        __this
    }
    pub async fn _change_balance<__T0, __T1, __T2, __T3>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
    ) {
        todo!("UNIMPLEMENTED: method `_change_balance` has unannotated parameter `user_id`")
    }
}

#[derive(Debug)]
pub struct _FakeBot {
    pub _cogs: Option<Value>,
}
impl _FakeBot {
    pub fn new(cogs: Value) -> Self {
        let mut __this = Self { _cogs: None };
        __this._cogs = Some(cogs);
        __this
    }
    pub fn get_cog<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `get_cog` has unannotated parameter `name`")
    }
}

pub struct CogFlowTest {
    pub __base: __XlateTestCase,
}
impl CogFlowTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_cog" => __xlate_catch(|| {
                            self._cog(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_slot_start_insufficient_keeps_balance" => __xlate_catch(|| {
                            self.test_slot_start_insufficient_keeps_balance();
                        }),
                        "test_slot_start_and_spin_payout" => __xlate_catch(|| {
                            self.test_slot_start_and_spin_payout();
                        }),
                        "test_slot_spin_confiscates_all" => __xlate_catch(|| {
                            self.test_slot_spin_confiscates_all();
                        }),
                        "test_slot_spin_penalty_never_takes_balance_negative" => {
                            __xlate_catch(|| {
                                self.test_slot_spin_penalty_never_takes_balance_negative();
                            })
                        }
                        "test_double_flow_win_and_cashout" => __xlate_catch(|| {
                            self.test_double_flow_win_and_cashout();
                        }),
                        "test_double_multiplier_display_matches_cashout" => __xlate_catch(|| {
                            self.test_double_multiplier_display_matches_cashout();
                        }),
                        "test_double_flow_lose_loses_bet" => __xlate_catch(|| {
                            self.test_double_flow_lose_loses_bet();
                        }),
                        "test_blackjack_flow_stand_win" => __xlate_catch(|| {
                            self.test_blackjack_flow_stand_win();
                        }),
                        "test_blackjack_start_insufficient_keeps_balance" => __xlate_catch(|| {
                            self.test_blackjack_start_insufficient_keeps_balance();
                        }),
                        "test_dice_flow_hit_and_miss" => __xlate_catch(|| {
                            self.test_dice_flow_hit_and_miss();
                        }),
                        "test_dice_below_min_keeps_balance" => __xlate_catch(|| {
                            self.test_dice_below_min_keeps_balance();
                        }),
                        "test_refund_orphaned_sessions" => __xlate_catch(|| {
                            self.test_refund_orphaned_sessions();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _cog<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_cog` has unannotated parameter `wallet`")
    }
    pub fn test_slot_start_insufficient_keeps_balance(&mut self) {
        let __td_64 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_64.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 5000)]));
        let (mut cog, mut store) = self._cog(tmp, wallet, ());
        let mut message = __xlate_block_on(cog.execute_slot_start(1, 10));
        __xlate_assert_in(
            __XlatePyVal::Str(("不足").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((5000) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_66) => __xlate_py_from_json((__pyv_66)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __td_64.exit();
    }
    pub fn test_slot_start_and_spin_payout(&mut self) {
        let __td_67 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_67.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100000)]));
        let mut rng = _ScriptedRandom::new((), vec![vec![1, 1, 2, 3, 4, 5, 9]], (), ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        let mut message = __xlate_block_on(cog.execute_slot_start(1, 10));
        __xlate_assert_in(
            __XlatePyVal::Str(("スロット開始").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int(
                (100000 - 10 * crate::core::game::gambling::gambling::SLOT_BET) as i128,
            ),
            self.__base.long_message,
            None,
        );
        message = __xlate_block_on(cog.execute_slot_spin(1));
        __xlate_assert_in(
            __XlatePyVal::Str(("2揃い").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int(
                (100000 - 10 * crate::core::game::gambling::gambling::SLOT_BET + 1100) as i128,
            ),
            self.__base.long_message,
            None,
        );
        __td_67.exit();
    }
    pub fn test_slot_spin_confiscates_all(&mut self) {
        let __td_68 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_68.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100000)]));
        let mut rng = _ScriptedRandom::new((), vec![vec![6, 6, 6, 6, 6, 1, 2]], (), ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_slot_start(1, 10));
        let mut message = __xlate_block_on(cog.execute_slot_spin(1));
        __xlate_assert_in(
            __XlatePyVal::Str(("全額没収").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __td_68.exit();
    }
    pub fn test_slot_spin_penalty_never_takes_balance_negative(&mut self) {
        let __td_69 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_69.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let mut rng = _ScriptedRandom::new((), vec![vec![6, 6, 1, 2, 3, 4, 5]], (), ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_slot_start(1, 10));
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_block_on(cog.execute_slot_spin(1));
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __td_69.exit();
    }
    pub fn test_double_flow_win_and_cashout(&mut self) {
        let __td_70 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_70.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let mut rng = _ScriptedRandom::new(vec![0.5], (), (), ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_double_start(1, 1000));
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((9000) as i128),
            self.__base.long_message,
            None,
        );
        let mut message = __xlate_block_on(cog.execute_double_go(1));
        __xlate_assert_in(
            __XlatePyVal::Str(("成功").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        message = __xlate_block_on(cog.execute_double_cashout(1));
        __xlate_assert_in(
            __XlatePyVal::Str(("確定").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((9000 + 1600) as i128),
            self.__base.long_message,
            None,
        );
        __td_70.exit();
    }
    pub fn test_double_multiplier_display_matches_cashout(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Str((_fmt_multiplier(1.6)).to_string()),
            __XlatePyVal::Str(("1.60").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((_fmt_multiplier(4.096)).to_string()),
            __XlatePyVal::Str(("4.096").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((_fmt_multiplier(10.48576)).to_string()),
            __XlatePyVal::Str(("10.48576").to_string()),
            self.__base.long_message,
            None,
        );
        let __td_71 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_71.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100000)]));
        let mut rng = _ScriptedRandom::new(vec![0.5, 0.5, 0.5], (), (), ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_double_start(1, 10000));
        let mut message = "";
        for _ in 0..3 {
            message = __xlate_block_on(cog.execute_double_go(1));
        }
        __xlate_assert_in(
            __XlatePyVal::Str(("4.096").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("40,960").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        let mut status = _double_status_text(cog, 1);
        __xlate_assert_in(
            __XlatePyVal::Str(("4.096").to_string()),
            __XlatePyVal::Str((status).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("40,960").to_string()),
            __XlatePyVal::Str((status).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("減額").to_string()),
            __XlatePyVal::Str((status).to_string()),
            self.__base.long_message,
            None,
        );
        message = __xlate_block_on(cog.execute_double_cashout(1));
        __xlate_assert_in(
            __XlatePyVal::Str(("40,960 AGO 獲得").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("4.096").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((100000 - 10000 + 40960) as i128),
            self.__base.long_message,
            None,
        );
        __td_71.exit();
    }
    pub fn test_double_flow_lose_loses_bet(&mut self) {
        let __td_72 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_72.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let mut rng = _ScriptedRandom::new(vec![0.99], (), (), ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_double_start(1, 1000));
        let mut message = __xlate_block_on(cog.execute_double_go(1));
        __xlate_assert_in(
            __XlatePyVal::Str(("失敗").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((9000) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_74) => __xlate_py_from_json((__pyv_74)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __td_72.exit();
    }
    pub fn test_blackjack_flow_stand_win(&mut self) {
        let __td_75 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_75.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let mut rng = _ScriptedRandom::new((), (), vec![10, 9, 10, 6, 10], ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_blackjack_start(1, 1000));
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((9000) as i128),
            self.__base.long_message,
            None,
        );
        let mut message = __xlate_block_on(cog.execute_blackjack_stand(1));
        __xlate_assert_in(
            __XlatePyVal::Str(("勝ち").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((9000 + 2000) as i128),
            self.__base.long_message,
            None,
        );
        __td_75.exit();
    }
    pub fn test_blackjack_start_insufficient_keeps_balance(&mut self) {
        let __td_76 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_76.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100)]));
        let (mut cog, mut store) = self._cog(tmp, wallet, ());
        let mut message = __xlate_block_on(cog.execute_blackjack_start(1, 1000));
        __xlate_assert_in(
            __XlatePyVal::Str(("不足").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_78) => __xlate_py_from_json((__pyv_78)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __td_76.exit();
    }
    pub fn test_dice_flow_hit_and_miss(&mut self) {
        let __td_79 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_79.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let mut rng = _ScriptedRandom::new((), (), (), vec![7, 3]);
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        let mut message = __xlate_block_on(cog.execute_dice(1, 100, 7, 100));
        __xlate_assert_in(
            __XlatePyVal::Str(("当たり").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((10000 - 100 + 100 * 100) as i128),
            self.__base.long_message,
            None,
        );
        message = __xlate_block_on(cog.execute_dice(1, 100, 7, 100));
        __xlate_assert_in(
            __XlatePyVal::Str(("はずれ").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((10000 - 100 + 100 * 100 - 100) as i128),
            self.__base.long_message,
            None,
        );
        __td_79.exit();
    }
    pub fn test_dice_below_min_keeps_balance(&mut self) {
        let __td_80 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_80.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let (mut cog, mut store) = self._cog(tmp, wallet, ());
        let mut message = __xlate_block_on(cog.execute_dice(1, 100, 7, 5));
        __xlate_assert_in(
            __XlatePyVal::Str(("以上").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((10000) as i128),
            self.__base.long_message,
            None,
        );
        __td_80.exit();
    }
    pub fn test_refund_orphaned_sessions(&mut self) {
        let __td_81 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_81.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 0),
            ("2".to_string(), 100),
        ]));
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (("1").to_string(), (_slot_session(3, 10)).clone()),
                            (
                                ("2").to_string(),
                                (serde_json::Value::Object(
                                    vec![
                                        (
                                            ("kind").to_string(),
                                            serde_json::to_value(&("blackjack")).unwrap(),
                                        ),
                                        (
                                            ("bet").to_string(),
                                            serde_json::to_value(&(200)).unwrap(),
                                        ),
                                        (
                                            ("player").to_string(),
                                            serde_json::to_value(
                                                &(vec![
                                                    serde_json::to_value(&(10)).unwrap(),
                                                    serde_json::to_value(&(9)).unwrap(),
                                                ]),
                                            )
                                            .unwrap(),
                                        ),
                                        (
                                            ("dealer").to_string(),
                                            serde_json::to_value(
                                                &(vec![
                                                    serde_json::to_value(&(10)).unwrap(),
                                                    serde_json::to_value(&(9)).unwrap(),
                                                ]),
                                            )
                                            .unwrap(),
                                        ),
                                    ]
                                    .into_iter()
                                    .collect(),
                                ))
                                .clone(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, { None }, Some(state));
        let mut bot = _FakeBot::new(
            serde_json::to_value(
                &(serde_json::Value::Object(
                    vec![(
                        ("WalletCog").to_string(),
                        serde_json::to_value(&(wallet)).unwrap(),
                    )]
                    .into_iter()
                    .collect(),
                )),
            )
            .unwrap(),
        );
        let mut cog = GamblingCog::new(
            bot,
            store,
            |uid| wallet.balances.get(&uid).cloned().unwrap_or(0),
            (),
            (),
        );
        __xlate_block_on(cog._refund_orphaned());
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((3 * crate::core::game::gambling::gambling::SLOT_BET) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("2")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "2")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((300) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_83) => __xlate_py_from_json((__pyv_83)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __xlate_block_on(cog._refund_orphaned());
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((3 * crate::core::game::gambling::gambling::SLOT_BET) as i128),
            self.__base.long_message,
            None,
        );
        __td_81.exit();
    }
}

#[derive(Debug)]
pub struct _FakeResponse {
    pub deferred: bool,
    pub modal: Option<Value>,
    pub sent: Vec<(Vec<Value>, HashMap<String, Value>)>,
    pub edited: Option<HashMap<String, Value>>,
}
impl _FakeResponse {
    pub fn new() -> Self {
        let mut __this = Self {
            deferred: false,
            modal: None,
            sent: Vec::new(),
            edited: None,
        };
        __this.deferred = false;
        __this.modal = None;
        __this.sent = vec![];
        __this.edited = None;
        __this
    }
    pub async fn defer(&mut self, kwargs: HashMap<String, Value>) {
        self.deferred = true;
    }
    pub async fn send_modal<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `send_modal` has unannotated parameter `modal`")
    }
    pub async fn send_message(&mut self, args: Vec<Value>, kwargs: HashMap<String, Value>) {
        self.sent.push((args, kwargs));
    }
    pub async fn edit_message(&mut self, kwargs: HashMap<String, Value>) {
        self.edited = Some(kwargs);
    }
}

#[derive(Debug)]
pub struct _FakeFollowup {
    pub sent: Vec<(Vec<Value>, HashMap<String, Value>)>,
}
impl _FakeFollowup {
    pub fn new() -> Self {
        let mut __this = Self { sent: Vec::new() };
        __this.sent = vec![];
        __this
    }
    pub async fn send(&mut self, args: Vec<Value>, kwargs: HashMap<String, Value>) {
        self.sent.push((args, kwargs));
    }
}

#[derive(Debug)]
pub struct _FakePanelMessage {
    pub edits: Vec<HashMap<String, Value>>,
}
impl _FakePanelMessage {
    pub fn new() -> Self {
        let mut __this = Self { edits: Vec::new() };
        __this.edits = vec![];
        __this
    }
    pub async fn edit(&mut self, kwargs: HashMap<String, Value>) {
        self.edits.push(kwargs.clone());
    }
}

#[derive(Debug)]
pub struct _FakeInteraction {
    pub user: __XlateNamespace,
    pub response: _FakeResponse,
    pub followup: _FakeFollowup,
    pub edited_original: Vec<HashMap<String, Value>>,
}
impl _FakeInteraction {
    pub fn new(user_id: i64) -> Self {
        let mut __this = Self {
            user: __XlateNamespace::new(),
            response: _FakeResponse::new(),
            followup: _FakeFollowup::new(),
            edited_original: Vec::new(),
        };
        __this.user = __XlateNamespace::new(vec![(
            "id".to_string(),
            serde_json::to_value(&(user_id)).unwrap(),
        )]);
        __this.response = _FakeResponse::new();
        __this.followup = _FakeFollowup::new();
        __this.edited_original = vec![];
        __this
    }
    pub async fn edit_original_response(&mut self, kwargs: HashMap<String, Value>) {
        self.edited_original.push(kwargs.clone());
    }
}

// UNIMPLEMENTED: function `_button` has unannotated parameter(s): view (tests/test_gambling.py:779:0)

// UNIMPLEMENTED: function `_field` has unannotated parameter(s): embed (tests/test_gambling.py:786:0)

pub struct ViewEditTest {
    pub __base: __XlateTestCase,
}
impl ViewEditTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "_cog" => __xlate_catch(|| {
                            self._cog(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_slot_spin_edits_panel_instead_of_new_message" => {
                            __xlate_catch(|| {
                                self.test_slot_spin_edits_panel_instead_of_new_message();
                            })
                        }
                        "test_slot_bulk_spins_edit_once" => __xlate_catch(|| {
                            self.test_slot_bulk_spins_edit_once();
                        }),
                        "test_slot_confiscate_is_highlighted_in_same_embed" => {
                            __xlate_catch(|| {
                                self.test_slot_confiscate_is_highlighted_in_same_embed();
                            })
                        }
                        "test_slot_embed_shows_internal_state" => __xlate_catch(|| {
                            self.test_slot_embed_shows_internal_state();
                        }),
                        "test_double_go_and_cashout_edit_in_place" => __xlate_catch(|| {
                            self.test_double_go_and_cashout_edit_in_place();
                        }),
                        "test_double_modal_start_refreshes_panel_message" => __xlate_catch(|| {
                            self.test_double_modal_start_refreshes_panel_message();
                        }),
                        "test_blackjack_hit_edits_and_bust_disables_buttons" => {
                            __xlate_catch(|| {
                                self.test_blackjack_hit_edits_and_bust_disables_buttons();
                            })
                        }
                        "test_dice_modal_result_goes_to_panel" => __xlate_catch(|| {
                            self.test_dice_modal_result_goes_to_panel();
                        }),
                        "test_slot_modal_start_refreshes_panel_and_seeds_pnl" => {
                            __xlate_catch(|| {
                                self.test_slot_modal_start_refreshes_panel_and_seeds_pnl();
                            })
                        }
                        "test_timeout_disables_all_buttons" => __xlate_catch(|| {
                            self.test_timeout_disables_all_buttons();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn _cog<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_cog` has unannotated parameter `wallet`")
    }
    pub fn test_slot_spin_edits_panel_instead_of_new_message(&mut self) {
        let __td_84 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_84.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100000)]));
        let mut rng = _ScriptedRandom::new((), vec![vec![1, 1, 2, 3, 4, 5, 9]], (), ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_slot_start(1, 10));
        let mut view = SlotView(cog, 1);
        view.message = _FakePanelMessage::new();
        let mut interaction = _FakeInteraction::new(1);
        __xlate_block_on(_button(view, ("🎰 回す").to_string()).callback(interaction));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (interaction.followup.sent)
                    .iter()
                    .map(|__pyv_90| {
                        let __pyt_91 = (__pyv_90);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::List(
                                (&__pyt_91.0)
                                    .iter()
                                    .map(|__pyv_92| __xlate_py_from_json((__pyv_92)))
                                    .collect(),
                            ),
                            __XlatePyVal::Dict(
                                (&__pyt_91.1)
                                    .iter()
                                    .map(|(__pyk_93, __pyv_94)| {
                                        (
                                            __XlatePyVal::Str((__pyk_93).to_string()),
                                            __xlate_py_from_json((__pyv_94)),
                                        )
                                    })
                                    .collect(),
                            ),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((interaction.edited_original).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut embed = __xlate_index(&interaction.edited_original, 0 as i64)
            .get("embed")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "embed")))
            .clone();
        __xlate_assert_in(
            __XlatePyVal::Str(("2揃い").to_string()),
            __XlatePyVal::Str((_field(embed, "結果".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("9 / 10").to_string()),
            __XlatePyVal::Str((_field(embed, "セッション".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            match &(view.session_pnl) {
                Some(__pyv_96) => __XlatePyVal::Int((*(__pyv_96)) as i128),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Int((1100) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(__XlatePyVal::Str((format!("{}", todo!("UNIMPLEMENTED: f-string format spec `+,` on a value whose type is not statically known is unsupported"))).to_string()), __XlatePyVal::Str((_field(embed, "セッション収支".to_string())).to_string()), self.__base.long_message, None);
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        __td_84.exit();
    }
    pub fn test_slot_bulk_spins_edit_once(&mut self) {
        let __td_97 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_97.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100000)]));
        let mut rng = _ScriptedRandom::new(
            (),
            {
                let __seq = (vec![vec![1, 1, 2, 3, 4, 5, 9]]);
                let __n = (10).max(0) as usize;
                __seq
                    .iter()
                    .cloned()
                    .cycle()
                    .take(__seq.len() * __n)
                    .collect::<Vec<_>>()
            },
            (),
            (),
        );
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_slot_start(1, 10));
        let mut view = SlotView(cog, 1);
        view.message = _FakePanelMessage::new();
        let mut interaction = _FakeInteraction::new(1);
        __xlate_block_on(_button(view, ("🎰 まとめて10回").to_string()).callback(interaction));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (interaction.followup.sent)
                    .iter()
                    .map(|__pyv_103| {
                        let __pyt_104 = (__pyv_103);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::List(
                                (&__pyt_104.0)
                                    .iter()
                                    .map(|__pyv_105| __xlate_py_from_json((__pyv_105)))
                                    .collect(),
                            ),
                            __XlatePyVal::Dict(
                                (&__pyt_104.1)
                                    .iter()
                                    .map(|(__pyk_106, __pyv_107)| {
                                        (
                                            __XlatePyVal::Str((__pyk_106).to_string()),
                                            __xlate_py_from_json((__pyv_107)),
                                        )
                                    })
                                    .collect(),
                            ),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((interaction.edited_original).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut embed = __xlate_index(&interaction.edited_original, 0 as i64)
            .get("embed")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "embed")))
            .clone();
        let mut result = _field(embed, "結果".to_string());
        __xlate_assert_in(
            __XlatePyVal::Str(("10 回まとめて").to_string()),
            __XlatePyVal::Str((result).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("セッション終了").to_string()),
            __XlatePyVal::Str((result).to_string()),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_109) => __xlate_py_from_json((__pyv_109)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int(
                (100000 - 10 * crate::core::game::gambling::gambling::SLOT_BET + 10 * 1100) as i128,
            ),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        __td_97.exit();
    }
    pub fn test_slot_confiscate_is_highlighted_in_same_embed(&mut self) {
        let __td_110 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_110.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100000)]));
        let mut rng = _ScriptedRandom::new((), vec![vec![6, 6, 6, 6, 6, 1, 2]], (), ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_slot_start(1, 10));
        let mut view = SlotView(cog, 1);
        view.message = _FakePanelMessage::new();
        let mut interaction = _FakeInteraction::new(1);
        __xlate_block_on(_button(view, ("🎰 回す").to_string()).callback(interaction));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (interaction.followup.sent)
                    .iter()
                    .map(|__pyv_116| {
                        let __pyt_117 = (__pyv_116);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::List(
                                (&__pyt_117.0)
                                    .iter()
                                    .map(|__pyv_118| __xlate_py_from_json((__pyv_118)))
                                    .collect(),
                            ),
                            __XlatePyVal::Dict(
                                (&__pyt_117.1)
                                    .iter()
                                    .map(|(__pyk_119, __pyv_120)| {
                                        (
                                            __XlatePyVal::Str((__pyk_119).to_string()),
                                            __xlate_py_from_json((__pyv_120)),
                                        )
                                    })
                                    .collect(),
                            ),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        let mut embed = __xlate_index(&interaction.edited_original, 0 as i64)
            .get("embed")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "embed")))
            .clone();
        __xlate_assert_in(
            __XlatePyVal::Str(("全額没収").to_string()),
            __XlatePyVal::Str((_field(embed, "結果".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __td_110.exit();
    }
    pub fn test_slot_embed_shows_internal_state(&mut self) {
        let __td_121 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_121.name();
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("1").to_string(),
                            (_user_state(HashMap::from([
                                ("kakuhen".to_string(), serde_json::to_value(&(3)).unwrap()),
                                (
                                    "six_counter".to_string(),
                                    serde_json::to_value(&(5)).unwrap(),
                                ),
                                (
                                    "lose_streak".to_string(),
                                    serde_json::to_value(&(2)).unwrap(),
                                ),
                            ])))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("sessions").to_string(),
                    (serde_json::Value::Object(
                        vec![(("1").to_string(), (_slot_session(7, 10)).clone())]
                            .into_iter()
                            .collect(),
                    ))
                    .clone(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        let mut store = _store(tmp, { None }, Some(state));
        let mut bot = _FakeBot::new(
            serde_json::to_value(
                &(serde_json::Value::Object(
                    vec![(
                        ("WalletCog").to_string(),
                        serde_json::to_value(
                            &(_FakeWallet::new(HashMap::from([("1".to_string(), 0)]))),
                        )
                        .unwrap(),
                    )]
                    .into_iter()
                    .collect(),
                )),
            )
            .unwrap(),
        );
        let mut cog = GamblingCog::new(bot, store, |uid| 0, (), ());
        let mut embed = _slot_embed(cog, 1, (), 12345, ());
        let mut internal = _field(embed, "内部状態".to_string());
        __xlate_assert_in(
            __XlatePyVal::Str(("確変残り **3** 回").to_string()),
            __XlatePyVal::Str((internal).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("6カウンタ: 5").to_string()),
            __XlatePyVal::Str((internal).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("連敗 2").to_string()),
            __XlatePyVal::Str((internal).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("12,345").to_string()),
            __XlatePyVal::Str((_field(embed, "残高".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        __td_121.exit();
    }
    pub fn test_double_go_and_cashout_edit_in_place(&mut self) {
        let __td_122 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_122.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let mut rng = _ScriptedRandom::new(vec![0.5], (), (), ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_double_start(1, 1000));
        let mut view = DoubleView(cog, 1);
        view.message = _FakePanelMessage::new();
        let mut interaction = _FakeInteraction::new(1);
        __xlate_block_on(_button(view, "GO".to_string()).callback(interaction));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (interaction.followup.sent)
                    .iter()
                    .map(|__pyv_128| {
                        let __pyt_129 = (__pyv_128);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::List(
                                (&__pyt_129.0)
                                    .iter()
                                    .map(|__pyv_130| __xlate_py_from_json((__pyv_130)))
                                    .collect(),
                            ),
                            __XlatePyVal::Dict(
                                (&__pyt_129.1)
                                    .iter()
                                    .map(|(__pyk_131, __pyv_132)| {
                                        (
                                            __XlatePyVal::Str((__pyk_131).to_string()),
                                            __xlate_py_from_json((__pyv_132)),
                                        )
                                    })
                                    .collect(),
                            ),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((interaction.edited_original).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut embed = __xlate_index(&interaction.edited_original, 0 as i64)
            .get("embed")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "embed")))
            .clone();
        __xlate_assert_in(
            __XlatePyVal::Str(("成功").to_string()),
            __XlatePyVal::Str((_field(embed, "結果".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("1.60").to_string()),
            __XlatePyVal::Str((_field(embed, "状態".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        let mut internal = _field(embed, "内部状態".to_string());
        __xlate_assert_in(
            __XlatePyVal::Str(("NORMAL").to_string()),
            __XlatePyVal::Str((internal).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("%").to_string()),
            __XlatePyVal::Str((internal).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("連勝 1").to_string()),
            __XlatePyVal::Str((internal).to_string()),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        __xlate_block_on(_button(view, "CASHOUT".to_string()).callback(interaction));
        __xlate_assert_eq(
            __XlatePyVal::Int(((interaction.edited_original).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (interaction.followup.sent)
                    .iter()
                    .map(|__pyv_138| {
                        let __pyt_139 = (__pyv_138);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::List(
                                (&__pyt_139.0)
                                    .iter()
                                    .map(|__pyv_140| __xlate_py_from_json((__pyv_140)))
                                    .collect(),
                            ),
                            __XlatePyVal::Dict(
                                (&__pyt_139.1)
                                    .iter()
                                    .map(|(__pyk_141, __pyv_142)| {
                                        (
                                            __XlatePyVal::Str((__pyk_141).to_string()),
                                            __xlate_py_from_json((__pyv_142)),
                                        )
                                    })
                                    .collect(),
                            ),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_144) => __xlate_py_from_json((__pyv_144)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((10000 - 1000 + 1600) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        __td_122.exit();
    }
    pub fn test_double_modal_start_refreshes_panel_message(&mut self) {
        let __td_145 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_145.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let (mut cog, mut store) = self._cog(tmp, wallet, ());
        let mut view = DoubleView(cog, 1);
        let mut panel_message = _FakePanelMessage::new();
        view.message = panel_message.clone();
        let mut modal = BetModal::new(cog, "double", view);
        // UNIMPLEMENTED: assignment to discord UI ._value attribute is unsupported (tests/test_gambling.py:922:12)
        let mut interaction = _FakeInteraction::new(1);
        __xlate_block_on(modal.on_submit(interaction));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (interaction.followup.sent)
                    .iter()
                    .map(|__pyv_151| {
                        let __pyt_152 = (__pyv_151);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::List(
                                (&__pyt_152.0)
                                    .iter()
                                    .map(|__pyv_153| __xlate_py_from_json((__pyv_153)))
                                    .collect(),
                            ),
                            __XlatePyVal::Dict(
                                (&__pyt_152.1)
                                    .iter()
                                    .map(|(__pyk_154, __pyv_155)| {
                                        (
                                            __XlatePyVal::Str((__pyk_154).to_string()),
                                            __xlate_py_from_json((__pyv_155)),
                                        )
                                    })
                                    .collect(),
                            ),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((panel_message.edits).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut embed = __xlate_index(&panel_message.edits, 0 as i64)
            .get("embed")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "embed")))
            .clone();
        __xlate_assert_in(
            __XlatePyVal::Str(("ダブルアップ開始").to_string()),
            __XlatePyVal::Str((_field(embed, "結果".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_157) => __xlate_py_from_json((__pyv_157)),
                None => __XlatePyVal::Null,
            };
            if matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    "unexpectedly None".to_string(),
                    None,
                );
            }
        };
        __td_145.exit();
    }
    pub fn test_blackjack_hit_edits_and_bust_disables_buttons(&mut self) {
        let __td_158 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_158.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let mut rng = _ScriptedRandom::new((), (), vec![10, 9, 10, 6, 5], ());
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        __xlate_block_on(cog.execute_blackjack_start(1, 1000));
        let mut view = BlackjackView(cog, 1);
        view.message = _FakePanelMessage::new();
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        let mut interaction = _FakeInteraction::new(1);
        __xlate_block_on(_button(view, "ヒット".to_string()).callback(interaction));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (interaction.followup.sent)
                    .iter()
                    .map(|__pyv_164| {
                        let __pyt_165 = (__pyv_164);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::List(
                                (&__pyt_165.0)
                                    .iter()
                                    .map(|__pyv_166| __xlate_py_from_json((__pyv_166)))
                                    .collect(),
                            ),
                            __XlatePyVal::Dict(
                                (&__pyt_165.1)
                                    .iter()
                                    .map(|(__pyk_167, __pyv_168)| {
                                        (
                                            __XlatePyVal::Str((__pyk_167).to_string()),
                                            __xlate_py_from_json((__pyv_168)),
                                        )
                                    })
                                    .collect(),
                            ),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((interaction.edited_original).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut embed = __xlate_index(&interaction.edited_original, 0 as i64)
            .get("embed")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "embed")))
            .clone();
        __xlate_assert_in(
            __XlatePyVal::Str(("バースト").to_string()),
            __XlatePyVal::Str((_field(embed, "結果".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(store.session("1".to_string())) {
                Some(__pyv_170) => __xlate_py_from_json((__pyv_170)),
                None => __XlatePyVal::Null,
            };
            if !matches!(__v, __XlatePyVal::Null) {
                __xlate_assert_fail(
                    self.__base.long_message,
                    format!("{} is not None", __xlate_py_repr(&__v)),
                    None,
                );
            }
        };
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        __td_158.exit();
    }
    pub fn test_dice_modal_result_goes_to_panel(&mut self) {
        let __td_171 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_171.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let mut rng = _ScriptedRandom::new((), (), (), vec![7]);
        let (mut cog, mut store) = self._cog(tmp, wallet, rng);
        let mut view = DiceView(cog, 1);
        let mut panel_message = _FakePanelMessage::new();
        view.message = panel_message.clone();
        let mut modal = DiceModal::new(cog, view);
        // UNIMPLEMENTED: assignment to discord UI ._value attribute is unsupported (tests/test_gambling.py:960:12)
        // UNIMPLEMENTED: assignment to discord UI ._value attribute is unsupported (tests/test_gambling.py:961:12)
        // UNIMPLEMENTED: assignment to discord UI ._value attribute is unsupported (tests/test_gambling.py:962:12)
        let mut interaction = _FakeInteraction::new(1);
        __xlate_block_on(modal.on_submit(interaction));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (interaction.followup.sent)
                    .iter()
                    .map(|__pyv_177| {
                        let __pyt_178 = (__pyv_177);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::List(
                                (&__pyt_178.0)
                                    .iter()
                                    .map(|__pyv_179| __xlate_py_from_json((__pyv_179)))
                                    .collect(),
                            ),
                            __XlatePyVal::Dict(
                                (&__pyt_178.1)
                                    .iter()
                                    .map(|(__pyk_180, __pyv_181)| {
                                        (
                                            __XlatePyVal::Str((__pyk_180).to_string()),
                                            __xlate_py_from_json((__pyv_181)),
                                        )
                                    })
                                    .collect(),
                            ),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((panel_message.edits).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut embed = __xlate_index(&panel_message.edits, 0 as i64)
            .get("embed")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "embed")))
            .clone();
        __xlate_assert_in(
            __XlatePyVal::Str(("当たり").to_string()),
            __XlatePyVal::Str((_field(embed, "結果".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (wallet
                    .balances
                    .get("1")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "1")))
                    .clone()) as i128,
            ),
            __XlatePyVal::Int((10000 - 100 + 100 * 100) as i128),
            self.__base.long_message,
            None,
        );
        __td_171.exit();
    }
    pub fn test_slot_modal_start_refreshes_panel_and_seeds_pnl(&mut self) {
        let __td_182 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_182.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100000)]));
        let (mut cog, mut store) = self._cog(tmp, wallet, ());
        let mut view = SlotView(cog, 1);
        let mut panel_message = _FakePanelMessage::new();
        view.message = panel_message.clone();
        let mut modal = SlotStartModal::new(cog, view);
        // UNIMPLEMENTED: assignment to discord UI ._value attribute is unsupported (tests/test_gambling.py:979:12)
        let mut interaction = _FakeInteraction::new(1);
        __xlate_block_on(modal.on_submit(interaction));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (interaction.followup.sent)
                    .iter()
                    .map(|__pyv_188| {
                        let __pyt_189 = (__pyv_188);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::List(
                                (&__pyt_189.0)
                                    .iter()
                                    .map(|__pyv_190| __xlate_py_from_json((__pyv_190)))
                                    .collect(),
                            ),
                            __XlatePyVal::Dict(
                                (&__pyt_189.1)
                                    .iter()
                                    .map(|(__pyk_191, __pyv_192)| {
                                        (
                                            __XlatePyVal::Str((__pyk_191).to_string()),
                                            __xlate_py_from_json((__pyv_192)),
                                        )
                                    })
                                    .collect(),
                            ),
                        ])
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((panel_message.edits).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        let mut embed = __xlate_index(&panel_message.edits, 0 as i64)
            .get("embed")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "embed")))
            .clone();
        __xlate_assert_in(
            __XlatePyVal::Str(("スロット開始").to_string()),
            __XlatePyVal::Str((_field(embed, "結果".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            match &(view.session_pnl) {
                Some(__pyv_194) => __XlatePyVal::Int((*(__pyv_194)) as i128),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Int((-10 * crate::core::game::gambling::gambling::SLOT_BET) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        __td_182.exit();
    }
    pub fn test_timeout_disables_all_buttons(&mut self) {
        let __td_195 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_195.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let (mut cog, mut store) = self._cog(tmp, wallet, ());
        let mut view = SlotView(cog, 1);
        let mut panel_message = _FakePanelMessage::new();
        view.message = panel_message.clone();
        __xlate_block_on(view.on_timeout());
        for child in view.children {
            todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        }
        __xlate_assert_eq(
            __XlatePyVal::Int(((panel_message.edits).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __td_195.exit();
    }
}

pub struct RegistryTest {
    pub __base: __XlateTestCase,
}
impl RegistryTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "test_gambling_actions_are_registered_and_blocked" => __xlate_catch(|| {
                            self.test_gambling_actions_are_registered_and_blocked();
                        }),
                        "test_gambling_specs_are_blocked_risk" => __xlate_catch(|| {
                            self.test_gambling_specs_are_blocked_risk();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(mut __f) => {
                    if let Err(__e) = __xlate_catch(|| __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn test_gambling_actions_are_registered_and_blocked(&mut self) {
        use crate::core::general::common::GENERAL_ACTIONS;
        let mut values = (GENERAL_ACTIONS
            .iter()
            .find(|(__k, _)| *__k == "play")
            .map(|(_, __v)| *__v)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "play"))))
        .iter()
        .cloned()
        .filter_map(|__comp_item| {
            let (_label, value) = __comp_item.clone();
            Some(value.to_string())
        })
        .collect::<std::collections::HashSet<_>>();
        for value in {
            let __t = ((
                "slot".to_string(),
                "double".to_string(),
                "blackjack".to_string(),
                "dice".to_string(),
            ));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
        } {
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
            __xlate_assert_in(
                __XlatePyVal::Str((format!("general:{}", value)).to_string()),
                __XlatePyVal::Set(
                    (crate::core::general::action_registry::__data_AI_BLOCKED_IDS())
                        .iter()
                        .map(|__pyv_197| __XlatePyVal::Str((__pyv_197).to_string()))
                        .collect(),
                ),
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_gambling_specs_are_blocked_risk(&mut self) {
        let mut registry = crate::core::general::action_registry::default_registry();
        for value in {
            let __t = ((
                "slot".to_string(),
                "double".to_string(),
                "blackjack".to_string(),
                "dice".to_string(),
            ));
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
        } {
            let mut spec = registry.by_id(format!("general:{}", value));
            __xlate_assert_eq(
                __XlatePyVal::Str((spec.risk).to_string()),
                __XlatePyVal::Str(("blocked").to_string()),
                self.__base.long_message,
                None,
            );
            todo!("UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison");
        }
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        {
            let _ = 0;
            let _ = std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .to_string_lossy()
                .into_owned();
        };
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
