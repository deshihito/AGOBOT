//! 細かい修正一式（2026-11-06）のテスト。
//!
//! 対象:
//! - パネル部品が __init__ の到達不能コードで欠落していたバグの再発防止
//!   （StealView / BuyLotteryView / BuyMachineView / CraftView）
//! - steal アイテム5種（泥帽・大泥帽・警棒・大警棒・大怪盗）の判定接続
//! - prison（逮捕）: ストアの永続化・lazy 解除、発生経路、マネー系の
//!   実行ブロック（dispatch 集合と各 cog の execute_* の二層）
//! - 全アイテム売却の統一（売却額 = 購入価格の半分）と保存則
//! - 市場チャート（価格のみ・日本語フォント・embed 内デフォルト表示）と
//!   市場パネルのプール額非表示
//! - 経済系パネルのコンポーネントV2 化（PanelLayoutView で包めること）

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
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

#[allow(dead_code)]
#[derive(Clone)]
struct __XlateObject(std::rc::Rc<()>);
impl __XlateObject {
    fn new() -> Self {
        Self(std::rc::Rc::new(()))
    }
}
impl PartialEq for __XlateObject {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl Eq for __XlateObject {}
impl std::hash::Hash for __XlateObject {
    fn hash<H: std::hash::Hasher>(&self, __state: &mut H) {
        (std::rc::Rc::as_ptr(&self.0) as usize).hash(__state);
    }
}
impl std::fmt::Debug for __XlateObject {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            __f,
            "<object object at {:#x}>",
            std::rc::Rc::as_ptr(&self.0) as usize
        )
    }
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

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateTimedelta {
    total_us: i128,
}
impl __XlateTimedelta {
    fn new(days: i64, seconds: i64, microseconds: i64) -> Self {
        Self {
            total_us: (days as i128) * 86_400_000_000
                + (seconds as i128) * 1_000_000
                + (microseconds as i128),
        }
    }
    fn from_parts(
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
    fn from_parts_f64(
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
    fn total_seconds(&self) -> f64 {
        (self.total_us as f64) / 1_000_000.0
    }
    fn days(&self) -> i64 {
        self.total_us.div_euclid(86_400_000_000) as i64
    }
    fn seconds(&self) -> i64 {
        (self.total_us.rem_euclid(86_400_000_000) / 1_000_000) as i64
    }
    fn microseconds(&self) -> i64 {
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
struct __XlateDate {
    year: i64,
    month: i64,
    day: i64,
}
impl __XlateDate {
    fn new(year: i64, month: i64, day: i64) -> Self {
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
    fn isoformat(&self) -> String {
        format!("{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
    fn to_ordinal(&self) -> i64 {
        let y = self.year - if self.month <= 2 { 1 } else { 0 };
        let era = y.div_euclid(400);
        let yoe = y - era * 400;
        let doy = (153 * (self.month + if self.month > 2 { -3 } else { 9 }) + 2) / 5 + self.day - 1;
        let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
        era * 146097 + doe - 305
    }
    fn from_ordinal(ord: i64) -> Self {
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
struct __XlateTimezone {
    offset_min: i64,
}
impl __XlateTimezone {
    fn utc() -> Self {
        Self { offset_min: 0 }
    }
    fn from_timedelta(td: __XlateTimedelta) -> Self {
        let mins = (td.total_us / 60_000_000) as i64;
        if mins <= -1440 || mins >= 1440 {
            __xlate_raise("ValueError", "offset must be a timedelta strictly between -timedelta(hours=24) and timedelta(hours=24)".to_string());
        }
        Self { offset_min: mins }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
struct __XlateDatetime {
    date: __XlateDate,
    hour: i64,
    minute: i64,
    second: i64,
    microsecond: i64,
    offset_min: Option<i64>,
}
impl __XlateDatetime {
    fn new(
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
    fn isoformat(&self) -> String {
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
    fn date(&self) -> __XlateDate {
        self.date
    }
    fn timestamp(&self) -> f64 {
        let days = self.date.to_ordinal() - 719163;
        let secs = days * 86400 + self.hour * 3600 + self.minute * 60 + self.second;
        let off = self.offset_min.unwrap_or(0) * 60;
        (secs - off) as f64 + (self.microsecond as f64) / 1_000_000.0
    }
    fn from_timestamp(ts: f64, tz: Option<__XlateTimezone>) -> Self {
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
    fn now(tz: Option<__XlateTimezone>) -> Self {
        let ts = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_secs_f64())
            .unwrap_or(0.0);
        Self::from_timestamp(ts, tz.or(Some(__XlateTimezone::utc())))
    }
    fn fromisoformat(s: &str) -> Self {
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
    fn replace_tzinfo(&self, tz: Option<__XlateTimezone>) -> Self {
        let mut out = *self;
        out.offset_min = tz.map(|t| t.offset_min);
        out
    }
    fn astimezone(&self, tz: __XlateTimezone) -> Self {
        let ts = self.timestamp();
        Self::from_timestamp(ts, Some(tz))
    }
    fn strftime(&self, fmt: &str) -> String {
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
impl std::fmt::Display for __XlateDatetime {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.isoformat().replace('T', " "))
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

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import unittest (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_fine_fixes.py:24:0)

// project import `core.game.gambling` resolved via crate::

// project import `core.general.circulation` resolved via crate::

// project import `core.game.hub` resolved via crate::

// project import `core.general.items` resolved via crate::

// project import `core.general.market` resolved via crate::

pub use crate::core::general::common::GENERAL_ACTIONS;

pub use crate::core::support::panel_v2::as_panel_v2;
pub use crate::core::support::panel_v2::PanelLayoutView;

// project import `cogs` resolved via crate::

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): BuyLotteryView, CirculationCog, MiningView, StealView (tests/test_fine_fixes.py:36:0)

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): GamblingCog, SlotView (tests/test_fine_fixes.py:38:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): ItemsCog (tests/test_fine_fixes.py:39:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): MarketCog, MarketView, _market_embed, _render_chart (tests/test_fine_fixes.py:40:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): status_embed (tests/test_fine_fixes.py:41:0)

// UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): BuyMachineView, CraftView, WorkshopCog (tests/test_fine_fixes.py:42:0)

// project import `core.game` resolved via crate::

// project import `core.general.circulation` resolved via crate::

// project import `core.general.workshop` resolved via crate::

pub fn __data_T0() -> &'static __XlateDatetime {
    static DATA: std::sync::OnceLock<__XlateDatetime> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        __XlateDatetime::new(
            2026,
            1,
            1,
            9,
            0,
            0,
            0,
            Some(crate::core::general::items::items::__data_JST()),
        )
    })
}

// UNIMPLEMENTED: class _ScriptedRandom: inheritance from random.Random is not supported in v1 (tests/test_fine_fixes.py:49:0)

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

pub fn _circulation(
    tmp: String,
    wallet: _FakeWallet,
    steal_rng: Option<_ScriptedRandom>,
) -> (CirculationCog, ItemStore) {
    let mut item_store = crate::core::general::items::items::ItemStore::new(
        std::path::PathBuf::from(tmp).join("items.json"),
        Some(__XlateRandom::new_seeded(42)),
        20,
        60.0,
    );
    let mut cog = CirculationCog::new(
        _FakeBot::new(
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
        ),
        crate::core::game::mining::MiningStore::new(
            std::path::PathBuf::from(tmp).join("mining.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        ),
        crate::core::game::lottery::LotteryStore::new(
            std::path::PathBuf::from(tmp).join("lottery.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        ),
        crate::core::general::circulation::steal::StealStore::new(
            std::path::PathBuf::from(tmp).join("steal.json"),
            {
                let __v = (steal_rng).clone();
                if (__v).as_ref().is_some_and(|__x| true) {
                    __v.unwrap()
                } else {
                    __XlateRandom::new_seeded(42)
                }
            },
            20,
            60.0,
        ),
        item_store,
        |uid| wallet.balances.get(&uid).cloned().unwrap_or(0),
        crate::core::general::circulation::economy_pool::EconomyPoolStore::new(
            std::path::PathBuf::from(tmp).join("economy_pool.json"),
            20,
            60.0,
            { None },
        ),
        crate::core::game::hub::prison::PrisonStore::new(
            std::path::PathBuf::from(tmp).join("prison.json"),
            { None },
            20,
            60.0,
        ),
        (),
    );
    (cog, item_store)
}

pub struct PanelComponentsTest {
    pub __base: __XlateTestCase,
}
impl PanelComponentsTest {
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
                        "test_steal_view_has_target_select" => __xlate_catch(|| {
                            self.test_steal_view_has_target_select();
                        }),
                        "test_buy_lottery_view_has_count_select" => __xlate_catch(|| {
                            self.test_buy_lottery_view_has_count_select();
                        }),
                        "test_buy_machine_view_has_tier_buttons" => __xlate_catch(|| {
                            self.test_buy_machine_view_has_tier_buttons();
                        }),
                        "test_craft_view_has_two_selects" => __xlate_catch(|| {
                            self.test_craft_view_has_two_selects();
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
    pub fn test_steal_view_has_target_select(&mut self) {
        let __td_0 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_0.name();
        let (mut cog, mut _store) = _circulation(tmp, _FakeWallet::new(HashMap::new()), { None });
        let mut view = StealView(cog, 1);
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (view.clone().get_children().iter().any(|c| {
                    todo!("UNIMPLEMENTED: isinstance target/class is not statically known")
                })),
            ),
            self.__base.long_message,
            Some(format!(
                "{}",
                "StealView に対象選択 UserSelect が無い（steal ができない）"
            )),
        );
        __td_0.exit();
    }
    pub fn test_buy_lottery_view_has_count_select(&mut self) {
        let __td_1 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_1.name();
        let (mut cog, mut _store) = _circulation(tmp, _FakeWallet::new(HashMap::new()), { None });
        let mut view = BuyLotteryView(cog, 1);
        let mut selects = view
            .clone()
            .get_children()
            .iter()
            .filter(|c| todo!("UNIMPLEMENTED: isinstance target/class is not statically known"))
            .map(|c| *c)
            .collect::<Vec<_>>();
        __xlate_assert_eq(
            __XlatePyVal::Int(((selects).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        __td_1.exit();
    }
    pub fn test_buy_machine_view_has_tier_buttons(&mut self) {
        let mut view = BuyMachineView(__XlateObject::new(), 1);
        let mut buttons = view
            .clone()
            .get_children()
            .iter()
            .filter(|c| todo!("UNIMPLEMENTED: isinstance target/class is not statically known"))
            .map(|c| *c)
            .collect::<Vec<_>>();
        __xlate_assert_eq(
            __XlatePyVal::Int(((buttons).len() as i64) as i128),
            __XlatePyVal::Int(
                (__len(&crate::core::general::workshop::workshop::__data_MACHINE_TIERS())) as i128,
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_craft_view_has_two_selects(&mut self) {
        let __td_2 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_2.name();
        let mut store = crate::core::general::items::items::ItemStore::new(
            std::path::PathBuf::from(tmp).join("items.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        store.add("1".to_string(), "scrap".to_string(), 3, (), { None });
        let mut cog = WorkshopCog::new(
            _FakeBot::new(serde_json::Value::Object(vec![].into_iter().collect())),
            (),
            store,
        );
        let mut view = CraftView::new(cog, 1, false);
        let mut selects = view
            .clone()
            .get_children()
            .iter()
            .filter(|c| todo!("UNIMPLEMENTED: isinstance target/class is not statically known"))
            .map(|c| *c)
            .collect::<Vec<_>>();
        __xlate_assert_eq(
            __XlatePyVal::Int(((selects).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            self.__base.long_message,
            None,
        );
        {
            let __v = match &(view.first) {
                Some(__pyv_4) => __XlatePyVal::Str((__pyv_4).to_string()),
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
        {
            let __v = match &(view.second) {
                Some(__pyv_6) => __XlatePyVal::Str((__pyv_6).to_string()),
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
        __td_2.exit();
    }
}

pub struct PrisonStoreTest {
    pub __base: __XlateTestCase,
}
impl PrisonStoreTest {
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
                        "test_imprison_and_lazy_expiry" => __xlate_catch(|| {
                            self.test_imprison_and_lazy_expiry();
                        }),
                        "test_persistence_round_trip" => __xlate_catch(|| {
                            self.test_persistence_round_trip();
                        }),
                        "test_imprison_never_shortens" => __xlate_catch(|| {
                            self.test_imprison_never_shortens();
                        }),
                        "test_block_message" => __xlate_catch(|| {
                            self.test_block_message();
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
    pub fn test_imprison_and_lazy_expiry(&mut self) {
        let __td_7 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_7.name();
        let mut store = crate::core::game::hub::prison::PrisonStore::new(
            std::path::PathBuf::from(tmp).join("prison.json"),
            { None },
            20,
            60.0,
        );
        store.imprison("1".to_string(), 5, 0.0, "baton_counter", __data_T0());
        __xlate_assert_true(
            __XlatePyVal::Bool((store.is_imprisoned("1".to_string(), Some(__data_T0())))),
            self.__base.long_message,
            None,
        );
        __xlate_assert_almost_eq(
            __XlatePyVal::Float((store.remaining_seconds("1".to_string(), Some(__data_T0())))),
            __XlatePyVal::Int((300) as i128),
            None,
            Some((1) as f64),
            false,
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool(
                (store.is_imprisoned(
                    "1".to_string(),
                    Some(((__data_T0()) + (__XlateTimedelta::from_parts(0, 0, 0, 0, 6, 0, 0)))),
                )),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Float(
                (store.remaining_seconds(
                    "1".to_string(),
                    Some(((__data_T0()) + (__XlateTimedelta::from_parts(0, 0, 0, 0, 6, 0, 0)))),
                )),
            ),
            __XlatePyVal::Float((0.0)),
            self.__base.long_message,
            None,
        );
        __td_7.exit();
    }
    pub fn test_persistence_round_trip(&mut self) {
        let __td_8 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_8.name();
        let mut path = std::path::PathBuf::from(tmp).join("prison.json");
        let mut store = crate::core::game::hub::prison::PrisonStore::new(path, { None }, 20, 60.0);
        store.imprison("1".to_string(), 0.0, 6.0, "mud_hat_failure", __data_T0());
        store.flush();
        let mut reloaded =
            crate::core::game::hub::prison::PrisonStore::new(path, { None }, 20, 60.0);
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (reloaded.is_imprisoned(
                    "1".to_string(),
                    Some(((__data_T0()) + (__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 1, 0)))),
                )),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool(
                (reloaded.is_imprisoned(
                    "1".to_string(),
                    Some(((__data_T0()) + (__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 7, 0)))),
                )),
            ),
            self.__base.long_message,
            None,
        );
        __td_8.exit();
    }
    pub fn test_imprison_never_shortens(&mut self) {
        let __td_9 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_9.name();
        let mut store = crate::core::game::hub::prison::PrisonStore::new(
            std::path::PathBuf::from(tmp).join("prison.json"),
            { None },
            20,
            60.0,
        );
        store.imprison("1".to_string(), 0.0, 6.0, "", __data_T0());
        store.imprison("1".to_string(), 5, 0.0, "", __data_T0());
        __xlate_assert_almost_eq(
            __XlatePyVal::Float((store.remaining_seconds("1".to_string(), Some(__data_T0())))),
            __XlatePyVal::Int((6 * 3600) as i128),
            None,
            Some((1) as f64),
            false,
            self.__base.long_message,
            None,
        );
        __td_9.exit();
    }
    pub fn test_block_message(&mut self) {
        let __td_10 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_10.name();
        let mut store = crate::core::game::hub::prison::PrisonStore::new(
            std::path::PathBuf::from(tmp).join("prison.json"),
            { None },
            20,
            60.0,
        );
        {
            let __v = match &(crate::core::game::hub::prison::block_message(
                "1".to_string(),
                Some(__data_T0()),
                Some(store),
            )) {
                Some(__pyv_12) => __XlatePyVal::Str((__pyv_12).to_string()),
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
        store.imprison("1".to_string(), 5, 0.0, "", __data_T0());
        let mut message = crate::core::game::hub::prison::block_message(
            "1".to_string(),
            Some(__data_T0()),
            Some(store),
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            match &(message) {
                Some(__pyv_14) => __XlatePyVal::Str((__pyv_14).to_string()),
                None => __XlatePyVal::Null,
            },
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("あと約5分").to_string()),
            match &(message) {
                Some(__pyv_16) => __XlatePyVal::Str((__pyv_16).to_string()),
                None => __XlatePyVal::Null,
            },
            self.__base.long_message,
            None,
        );
        __td_10.exit();
    }
}

pub struct StealItemsTest {
    pub __base: __XlateTestCase,
}
impl StealItemsTest {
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
                        "test_dai_baton_repels_and_imprisons" => __xlate_catch(|| {
                            self.test_dai_baton_repels_and_imprisons();
                        }),
                        "test_baton_repels_at_scripted_roll" => __xlate_catch(|| {
                            self.test_baton_repels_at_scripted_roll();
                        }),
                        "test_baton_not_consumed_when_repel_roll_misses" => __xlate_catch(|| {
                            self.test_baton_not_consumed_when_repel_roll_misses();
                        }),
                        "test_charm_takes_precedence_over_baton" => __xlate_catch(|| {
                            self.test_charm_takes_precedence_over_baton();
                        }),
                        "test_mud_hat_bonus_on_success_and_consumed" => __xlate_catch(|| {
                            self.test_mud_hat_bonus_on_success_and_consumed();
                        }),
                        "test_mud_hat_failure_imprisons_thirty_minutes" => __xlate_catch(|| {
                            self.test_mud_hat_failure_imprisons_thirty_minutes();
                        }),
                        "test_dai_mud_hat_failure_imprisons_sixty_minutes" => __xlate_catch(|| {
                            self.test_dai_mud_hat_failure_imprisons_sixty_minutes();
                        }),
                        "test_master_thief_effect_boosts_rate_and_amount" => __xlate_catch(|| {
                            self.test_master_thief_effect_boosts_rate_and_amount();
                        }),
                        "test_imprisoned_actor_cannot_steal" => __xlate_catch(|| {
                            self.test_imprisoned_actor_cannot_steal();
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
    pub fn test_dai_baton_repels_and_imprisons(&mut self) {
        let __td_17 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_17.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 1000),
            ("2".to_string(), 10000),
        ]));
        let (mut cog, mut store) = _circulation(tmp, wallet, Some(_ScriptedRandom::new(vec![0.0])));
        store.add(
            "2".to_string(),
            crate::core::general::items::items::DAI_BATON_ITEM,
            1,
            (),
            { None },
        );
        let mut message = __xlate_block_on(cog.execute_steal(1, 2, true, false, __data_T0()));
        __xlate_assert_in(
            __XlatePyVal::Str(("大警棒で撃退").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕されました").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (store.count(
                    "2".to_string(),
                    crate::core::general::items::items::DAI_BATON_ITEM,
                    { None },
                )) as i128,
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Dict(
                (wallet.balances)
                    .iter()
                    .map(|(__pyk_20, __pyv_21)| {
                        (
                            __XlatePyVal::Str((__pyk_20).to_string()),
                            __XlatePyVal::Int((*(__pyv_21)) as i128),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::Dict(vec![
                (
                    __XlatePyVal::Str(("1").to_string()),
                    __XlatePyVal::Int(
                        (1000 - crate::core::general::circulation::steal::FINE_AMOUNT) as i128,
                    ),
                ),
                (
                    __XlatePyVal::Str(("2").to_string()),
                    __XlatePyVal::Int(
                        (10000 + crate::core::general::circulation::steal::FINE_AMOUNT) as i128,
                    ),
                ),
            ]),
            self.__base.long_message,
            None,
        );
        let mut remaining = cog.prison_store.remaining_seconds("1", __data_T0());
        todo!("UNIMPLEMENTED: assertAlmostEqual: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __td_17.exit();
    }
    pub fn test_baton_repels_at_scripted_roll(&mut self) {
        let __td_22 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_22.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 1000),
            ("2".to_string(), 10000),
        ]));
        let (mut cog, mut store) = _circulation(tmp, wallet, Some(_ScriptedRandom::new(vec![0.0])));
        cog._rng = _ScriptedRandom::new(vec![0.0]);
        store.add(
            "2".to_string(),
            crate::core::general::items::items::BATON_ITEM,
            1,
            (),
            { None },
        );
        let mut message = __xlate_block_on(cog.execute_steal(1, 2, true, false, __data_T0()));
        __xlate_assert_in(
            __XlatePyVal::Str(("警棒で撃退").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (store.count(
                    "2".to_string(),
                    crate::core::general::items::items::BATON_ITEM,
                    { None },
                )) as i128,
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertAlmostEqual: argument type cannot be proven for assertion comparison");
        __td_22.exit();
    }
    pub fn test_baton_not_consumed_when_repel_roll_misses(&mut self) {
        let __td_23 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_23.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 1000),
            ("2".to_string(), 10000),
        ]));
        let (mut cog, mut store) = _circulation(tmp, wallet, Some(_ScriptedRandom::new(vec![0.0])));
        cog._rng = _ScriptedRandom::new(vec![0.99]);
        store.add(
            "2".to_string(),
            crate::core::general::items::items::BATON_ITEM,
            1,
            (),
            { None },
        );
        let mut message = __xlate_block_on(cog.execute_steal(1, 2, true, false, __data_T0()));
        __xlate_assert_in(
            __XlatePyVal::Str(("成功").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (store.count(
                    "2".to_string(),
                    crate::core::general::items::items::BATON_ITEM,
                    { None },
                )) as i128,
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        __td_23.exit();
    }
    pub fn test_charm_takes_precedence_over_baton(&mut self) {
        let __td_24 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_24.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 1000),
            ("2".to_string(), 10000),
        ]));
        let (mut cog, mut store) = _circulation(tmp, wallet, Some(_ScriptedRandom::new(vec![0.0])));
        store.add("2".to_string(), "steal_charm".to_string(), 1, (), { None });
        store.use_item("2".to_string(), "steal_charm".to_string(), { None });
        store.add(
            "2".to_string(),
            crate::core::general::items::items::DAI_BATON_ITEM,
            1,
            (),
            { None },
        );
        let mut message = __xlate_block_on(cog.execute_steal(1, 2, true, false, __data_T0()));
        __xlate_assert_in(
            __XlatePyVal::Str(("防犯チャーム").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (store.count(
                    "2".to_string(),
                    crate::core::general::items::items::DAI_BATON_ITEM,
                    { None },
                )) as i128,
            ),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        __td_24.exit();
    }
    pub fn test_mud_hat_bonus_on_success_and_consumed(&mut self) {
        let __td_25 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_25.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 1000),
            ("2".to_string(), 10000),
        ]));
        let (mut cog, mut store) = _circulation(tmp, wallet, Some(_ScriptedRandom::new(vec![0.0])));
        cog._rng = _ScriptedRandom::new(vec![0.5]);
        store.add(
            "1".to_string(),
            crate::core::general::items::items::MUD_HAT_ITEM,
            1,
            (),
            { None },
        );
        let mut message = __xlate_block_on(cog.execute_steal(1, 2, true, false, __data_T0()));
        __xlate_assert_in(
            __XlatePyVal::Str(("上乗せ").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Dict(
                (wallet.balances)
                    .iter()
                    .map(|(__pyk_28, __pyv_29)| {
                        (
                            __XlatePyVal::Str((__pyk_28).to_string()),
                            __XlatePyVal::Int((*(__pyv_29)) as i128),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::Dict(vec![
                (
                    __XlatePyVal::Str(("1").to_string()),
                    __XlatePyVal::Int((7000) as i128),
                ),
                (
                    __XlatePyVal::Str(("2").to_string()),
                    __XlatePyVal::Int((4000) as i128),
                ),
            ]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (store.count(
                    "1".to_string(),
                    crate::core::general::items::items::MUD_HAT_ITEM,
                    { None },
                )) as i128,
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        __td_25.exit();
    }
    pub fn test_mud_hat_failure_imprisons_thirty_minutes(&mut self) {
        let __td_30 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_30.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 1000),
            ("2".to_string(), 10000),
        ]));
        let (mut cog, mut store) =
            _circulation(tmp, wallet, Some(_ScriptedRandom::new(vec![0.99])));
        store.add(
            "1".to_string(),
            crate::core::general::items::items::MUD_HAT_ITEM,
            1,
            (),
            { None },
        );
        let mut message = __xlate_block_on(cog.execute_steal(1, 2, true, false, __data_T0()));
        __xlate_assert_in(
            __XlatePyVal::Str(("失敗").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕されました").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (store.count(
                    "1".to_string(),
                    crate::core::general::items::items::MUD_HAT_ITEM,
                    { None },
                )) as i128,
            ),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertAlmostEqual: argument type cannot be proven for assertion comparison");
        __td_30.exit();
    }
    pub fn test_dai_mud_hat_failure_imprisons_sixty_minutes(&mut self) {
        let __td_31 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_31.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 1000),
            ("2".to_string(), 10000),
        ]));
        let (mut cog, mut store) =
            _circulation(tmp, wallet, Some(_ScriptedRandom::new(vec![0.99])));
        store.add(
            "1".to_string(),
            crate::core::general::items::items::DAI_MUD_HAT_ITEM,
            1,
            (),
            { None },
        );
        __xlate_block_on(cog.execute_steal(1, 2, true, false, __data_T0()));
        todo!("UNIMPLEMENTED: assertAlmostEqual: argument type cannot be proven for assertion comparison");
        __td_31.exit();
    }
    pub fn test_master_thief_effect_boosts_rate_and_amount(&mut self) {
        let __td_32 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_32.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 1000),
            ("2".to_string(), 10000),
        ]));
        let (mut cog, mut store) = _circulation(tmp, wallet, Some(_ScriptedRandom::new(vec![0.5])));
        store.add(
            "1".to_string(),
            crate::core::general::items::items::MASTER_THIEF_ITEM,
            1,
            (),
            { None },
        );
        store.use_item(
            "1".to_string(),
            crate::core::general::items::items::MASTER_THIEF_ITEM,
            { None },
        );
        let mut message = __xlate_block_on(cog.execute_steal(1, 2, true, false, __data_T0()));
        __xlate_assert_in(
            __XlatePyVal::Str(("成功").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Dict(
                (wallet.balances)
                    .iter()
                    .map(|(__pyk_35, __pyv_36)| {
                        (
                            __XlatePyVal::Str((__pyk_35).to_string()),
                            __XlatePyVal::Int((*(__pyv_36)) as i128),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::Dict(vec![
                (
                    __XlatePyVal::Str(("1").to_string()),
                    __XlatePyVal::Int((2000) as i128),
                ),
                (
                    __XlatePyVal::Str(("2").to_string()),
                    __XlatePyVal::Int((9000) as i128),
                ),
            ]),
            self.__base.long_message,
            None,
        );
        __td_32.exit();
    }
    pub fn test_imprisoned_actor_cannot_steal(&mut self) {
        let __td_37 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_37.name();
        let mut wallet = _FakeWallet::new(HashMap::from([
            ("1".to_string(), 1000),
            ("2".to_string(), 10000),
        ]));
        let (mut cog, mut _store) =
            _circulation(tmp, wallet, Some(_ScriptedRandom::new(vec![0.0])));
        cog.prison_store.imprison("1");
        let mut message = __xlate_block_on(cog.execute_steal(1, 2, true, false, __data_T0()));
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Dict(
                (wallet.balances)
                    .iter()
                    .map(|(__pyk_40, __pyv_41)| {
                        (
                            __XlatePyVal::Str((__pyk_40).to_string()),
                            __XlatePyVal::Int((*(__pyv_41)) as i128),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::Dict(vec![
                (
                    __XlatePyVal::Str(("1").to_string()),
                    __XlatePyVal::Int((1000) as i128),
                ),
                (
                    __XlatePyVal::Str(("2").to_string()),
                    __XlatePyVal::Int((10000) as i128),
                ),
            ]),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __td_37.exit();
    }
}

pub struct PrisonBlockTest {
    pub __base: __XlateTestCase,
    pub _tmp: __XlateTempDir,
    pub _old_shared: Option<PrisonStore>,
}
impl PrisonBlockTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            _old_shared: None,
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "test_dispatch_block_set_matches_money_genre" => __xlate_catch(|| {
                            self.test_dispatch_block_set_matches_money_genre();
                        }),
                        "test_market_trade_blocked" => __xlate_catch(|| {
                            self.test_market_trade_blocked();
                        }),
                        "test_items_blocked" => __xlate_catch(|| {
                            self.test_items_blocked();
                        }),
                        "test_gambling_blocked" => __xlate_catch(|| {
                            self.test_gambling_blocked();
                        }),
                        "test_workshop_blocked" => __xlate_catch(|| {
                            self.test_workshop_blocked();
                        }),
                        "test_mining_and_lottery_blocked" => __xlate_catch(|| {
                            self.test_mining_and_lottery_blocked();
                        }),
                        "test_money_panel_status_shows_prison" => __xlate_catch(|| {
                            self.test_money_panel_status_shows_prison();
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
    pub fn setUp(&mut self) {
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        self._old_shared = crate::core::game::hub::prison::__global__shared_store()
            .lock()
            .unwrap()
            .clone();
        {
            let __v = crate::core::game::hub::prison::PrisonStore::new(
                std::path::PathBuf::from(self._tmp.name()).join("prison.json"),
                { None },
                20,
                60.0,
            );
            *crate::core::game::hub::prison::__global__shared_store()
                .lock()
                .unwrap() = __v;
        }
        crate::core::game::hub::prison::shared_store().imprison("1".to_string(), 0.0, 1.0, "", ());
    }
    pub fn tearDown(&mut self) {
        {
            let __v = self._old_shared;
            *crate::core::game::hub::prison::__global__shared_store()
                .lock()
                .unwrap() = __v;
        }
        self._tmp.cleanup();
    }
    pub fn test_dispatch_block_set_matches_money_genre(&mut self) {
        let mut money_values =
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported");
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (crate::core::general::common::__data_MONEY_PRISON_BLOCKED_VALUES()
                    <= money_values),
            ),
            self.__base.long_message,
            None,
        );
        let mut display_values = std::collections::HashSet::from([
            "money_panel".to_string(),
            "status".to_string(),
            "coin_leaderboard".to_string(),
            "market".to_string(),
            "items".to_string(),
            "workshop".to_string(),
            "lottery".to_string(),
        ]);
        __xlate_assert_false(
            __XlatePyVal::Set(
                ((crate::core::general::common::__data_MONEY_PRISON_BLOCKED_VALUES())
                    .intersection(&(display_values))
                    .cloned()
                    .collect::<std::collections::HashSet<_>>())
                .iter()
                .map(|__pyv_43| __XlatePyVal::Str((__pyv_43).to_string()))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
        for value in {
            let __t = ((
                "pay".to_string(),
                "token_buy".to_string(),
                "token_sell".to_string(),
                "item_buy".to_string(),
                "item_use".to_string(),
                "box_open".to_string(),
                "machine_buy".to_string(),
                "workshop_claim".to_string(),
                "craft".to_string(),
                "mining".to_string(),
                "lottery_buy".to_string(),
                "steal".to_string(),
                "slot".to_string(),
                "double".to_string(),
                "blackjack".to_string(),
                "dice".to_string(),
            ));
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
                __t.5.clone(),
                __t.6.clone(),
                __t.7.clone(),
                __t.8.clone(),
                __t.9.clone(),
                __t.10.clone(),
                __t.11.clone(),
                __t.12.clone(),
                __t.13.clone(),
                __t.14.clone(),
                __t.15.clone(),
            ]
            .into_iter()
        } {
            __xlate_assert_in(
                __XlatePyVal::Str((value).to_string()),
                __XlatePyVal::Set(
                    (crate::core::general::common::__data_MONEY_PRISON_BLOCKED_VALUES())
                        .iter()
                        .map(|__pyv_45| __XlatePyVal::Str((__pyv_45).to_string()))
                        .collect(),
                ),
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_market_trade_blocked(&mut self) {
        let __td_46 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_46.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100000)]));
        let mut store = crate::core::general::market::market::MarketStore::new(
            std::path::PathBuf::from(tmp).join("market.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        let mut cog = MarketCog::new(
            _FakeBot::new(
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
            ),
            store,
            (),
        );
        let mut message = __xlate_block_on(cog.execute_buy(1, 1000));
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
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
            __XlatePyVal::Int((100000) as i128),
            self.__base.long_message,
            None,
        );
        message = __xlate_block_on(cog.execute_sell(1, 1.0));
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __td_46.exit();
    }
    pub fn test_items_blocked(&mut self) {
        let __td_47 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_47.name();
        let mut store = crate::core::general::items::items::ItemStore::new(
            std::path::PathBuf::from(tmp).join("items.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        store.add("1".to_string(), "scrap".to_string(), 2, (), { None });
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 1000)]));
        let mut cog = ItemsCog::new(
            _FakeBot::new(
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
            ),
            store,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str(
                (__xlate_block_on(cog.execute_sell(1, "scrap".to_string(), 1))).to_string(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str(
                (__xlate_block_on(cog.execute_buy(1, "scrap".to_string(), 1))).to_string(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((cog.execute_use(1, "scrap".to_string())).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((__xlate_block_on(cog.execute_open_boxes(1))).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (store.count("1".to_string(), "scrap".to_string(), { None })) as i128,
            ),
            __XlatePyVal::Int((2) as i128),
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
            __XlatePyVal::Int((1000) as i128),
            self.__base.long_message,
            None,
        );
        __td_47.exit();
    }
    pub fn test_gambling_blocked(&mut self) {
        let __td_48 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_48.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 100000)]));
        let mut cog = GamblingCog::new(
            _FakeBot::new(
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
            ),
            crate::core::game::gambling::gambling::GamblingStore::new(
                std::path::PathBuf::from(tmp).join("gambling.json"),
                { None },
                20,
                60.0,
            ),
            |uid| wallet.balances.get(&uid).cloned().unwrap_or(0),
            (),
            (),
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((__xlate_block_on(cog.execute_slot_start(1, 10))).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((__xlate_block_on(cog.execute_double_start(1, 100))).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((__xlate_block_on(cog.execute_blackjack_start(1, 100))).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((__xlate_block_on(cog.execute_dice(1, 100, 7, 100))).to_string()),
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
            __XlatePyVal::Int((100000) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        __td_48.exit();
    }
    pub fn test_workshop_blocked(&mut self) {
        let __td_49 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_49.name();
        let mut store = crate::core::general::items::items::ItemStore::new(
            std::path::PathBuf::from(tmp).join("items.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        let mut cog = WorkshopCog::new(
            _FakeBot::new(serde_json::Value::Object(vec![].into_iter().collect())),
            (),
            store,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str(
                (__xlate_block_on(cog.execute_buy_machine(1, "small".to_string()))).to_string(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((cog.execute_claim(1)).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str(
                (cog.execute_craft(1, "scrap".to_string(), "scrap".to_string())).to_string(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str(
                (cog.execute_commission(1, "scrap".to_string(), "scrap".to_string())).to_string(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str((cog.execute_claim_commissions(1)).to_string()),
            self.__base.long_message,
            None,
        );
        __td_49.exit();
    }
    pub fn test_mining_and_lottery_blocked(&mut self) {
        let __td_50 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_50.name();
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 10000)]));
        let (mut cog, mut _store) = _circulation(tmp, wallet, { None });
        cog.prison_store.imprison("1");
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str(
                (__xlate_block_on(cog.execute_mining(1, Some(__data_T0())))).to_string(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str(
                (__xlate_block_on(cog.execute_lottery_buy(1, 1, Some(__data_T0())))).to_string(),
            ),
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
        __td_50.exit();
    }
    pub fn test_money_panel_status_shows_prison(&mut self) {
        let mut embed = status_embed(
            serde_json::Value::Object(
                vec![
                    (
                        ("balance").to_string(),
                        serde_json::to_value(&(100)).unwrap(),
                    ),
                    (
                        ("prison_remaining").to_string(),
                        serde_json::to_value(&(30.0 * 60.0)).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            false,
        );
        let mut fields = embed
            .fields
            .iter()
            .map(|field| ((*field).name, (*field).value))
            .collect::<std::collections::HashMap<_, _>>();
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        for value in fields.values() {
            todo!("UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison");
        }
        __xlate_assert_not_in(
            __XlatePyVal::Str(("逮捕中").to_string()),
            __XlatePyVal::Str(
                ({
                    let __v = (embed.description).clone();
                    if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
                        __v.unwrap()
                    } else {
                        "".to_string()
                    }
                })
                .to_string(),
            ),
            self.__base.long_message,
            None,
        );
    }
}

pub struct SellUnificationTest {
    pub __base: __XlateTestCase,
}
impl SellUnificationTest {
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
                        "test_every_item_sells_at_half_price" => __xlate_catch(|| {
                            self.test_every_item_sells_at_half_price();
                        }),
                        "test_new_steal_items_are_defined" => __xlate_catch(|| {
                            self.test_new_steal_items_are_defined();
                        }),
                        "test_sell_material_conservation" => __xlate_catch(|| {
                            self.test_sell_material_conservation();
                        }),
                        "test_sell_more_than_held_changes_nothing" => __xlate_catch(|| {
                            self.test_sell_more_than_held_changes_nothing();
                        }),
                        "test_box_value_stays_below_price" => __xlate_catch(|| {
                            self.test_box_value_stays_below_price();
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
    pub fn test_every_item_sells_at_half_price(&mut self) {
        for (item_id, definition) in items.ITEM_DEFS.as_object().unwrap().iter() {
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_new_steal_items_are_defined(&mut self) {
        for (item_id, name) in {
            let __t = ((
                ("mud_hat".to_string(), "泥帽".to_string()),
                ("dai_mud_hat".to_string(), "大泥帽".to_string()),
                ("baton".to_string(), "警棒".to_string()),
                ("dai_baton".to_string(), "大警棒".to_string()),
                ("master_thief".to_string(), "大怪盗".to_string()),
            ));
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
            ]
            .into_iter()
        } {
            __xlate_assert_in(
                __XlatePyVal::Str((item_id).to_string()),
                __xlate_py_from_json(&(items.ITEM_DEFS)),
                self.__base.long_message,
                None,
            );
            __xlate_assert_eq(
                __xlate_py_from_json(
                    &(((items.ITEM_DEFS)
                        .get(item_id.as_str())
                        .unwrap_or_else(|| {
                            __xlate_raise("KeyError", format!("'{}'", item_id.as_str()))
                        })
                        .clone())
                    .get("name")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                    .clone()),
                ),
                __XlatePyVal::Str((name).to_string()),
                self.__base.long_message,
                None,
            );
            __xlate_assert_true(
                __xlate_py_from_json(
                    &(((items.ITEM_DEFS)
                        .get(item_id.as_str())
                        .unwrap_or_else(|| {
                            __xlate_raise("KeyError", format!("'{}'", item_id.as_str()))
                        })
                        .clone())
                    .get("purchasable")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "purchasable")))
                    .clone()),
                ),
                self.__base.long_message,
                Some(format!("{}", item_id)),
            );
        }
    }
    pub fn test_sell_material_conservation(&mut self) {
        let __td_51 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_51.name();
        let mut store = crate::core::general::items::items::ItemStore::new(
            std::path::PathBuf::from(tmp).join("items.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        store.add("1".to_string(), "circuit_piece".to_string(), 3, (), {
            None
        });
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 0)]));
        let mut cog = ItemsCog::new(
            _FakeBot::new(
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
            ),
            store,
        );
        let mut message = __xlate_block_on(cog.execute_sell(1, "circuit_piece".to_string(), 2));
        __xlate_assert_in(
            __XlatePyVal::Str(("売りました").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (store.count("1".to_string(), "circuit_piece".to_string(), { None })) as i128,
            ),
            __XlatePyVal::Int((1) as i128),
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
            __XlatePyVal::Int((2 * __floordiv(1200, 2)) as i128),
            self.__base.long_message,
            None,
        );
        __td_51.exit();
    }
    pub fn test_sell_more_than_held_changes_nothing(&mut self) {
        let __td_52 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_52.name();
        let mut store = crate::core::general::items::items::ItemStore::new(
            std::path::PathBuf::from(tmp).join("items.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        store.add("1".to_string(), "scrap".to_string(), 1, (), { None });
        let mut wallet = _FakeWallet::new(HashMap::from([("1".to_string(), 500)]));
        let mut cog = ItemsCog::new(
            _FakeBot::new(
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
            ),
            store,
        );
        let mut message = __xlate_block_on(cog.execute_sell(1, "scrap".to_string(), 5));
        __xlate_assert_not_in(
            __XlatePyVal::Str(("売りました").to_string()),
            __XlatePyVal::Str((message).to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (store.count("1".to_string(), "scrap".to_string(), { None })) as i128,
            ),
            __XlatePyVal::Int((1) as i128),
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
            __XlatePyVal::Int((500) as i128),
            self.__base.long_message,
            None,
        );
        __td_52.exit();
    }
    pub fn test_box_value_stays_below_price(&mut self) {
        __xlate_assert_cmp(
            __XlatePyVal::Float((crate::core::general::items::items::box_expected_value())),
            __XlatePyVal::Int((crate::core::general::items::items::BOX_PRICE) as i128),
            "less",
            self.__base.long_message,
            None,
        );
    }
}

pub struct MarketChartTest {
    pub __base: __XlateTestCase,
}
impl MarketChartTest {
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
                        "_history" => __xlate_catch(|| {
                            self._history();
                        }),
                        "test_chart_renders_png" => __xlate_catch(|| {
                            self.test_chart_renders_png();
                        }),
                        "test_chart_uses_bundled_japanese_font" => __xlate_catch(|| {
                            self.test_chart_uses_bundled_japanese_font();
                        }),
                        "test_market_embed_hides_pool_and_embeds_chart" => __xlate_catch(|| {
                            self.test_market_embed_hides_pool_and_embeds_chart();
                        }),
                        "test_market_view_has_no_chart_button" => __xlate_catch(|| {
                            self.test_market_view_has_no_chart_button();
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
    pub fn _history(&mut self) -> Vec<Value> {
        let mut base =
            ((__XlateDatetime::now(Some(crate::core::general::items::items::__data_JST())))
                - (__XlateTimedelta::from_parts(0, 0, 0, 0, 0, 2, 0)));
        (0..24)
            .collect::<Vec<i64>>()
            .iter()
            .map(|i| {
                serde_json::Value::Object(
                    vec![
                        (
                            ("t").to_string(),
                            serde_json::to_value(
                                &(((base)
                                    + (__XlateTimedelta::from_parts(0, 0, 0, 0, 5 * *i, 0, 0)))
                                .isoformat()),
                            )
                            .unwrap(),
                        ),
                        (
                            ("rate").to_string(),
                            serde_json::to_value(&(100.0 + (*i as f64))).unwrap(),
                        ),
                        (
                            ("volume").to_string(),
                            serde_json::to_value(&(10.0)).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                )
            })
            .collect::<Vec<_>>()
    }
    pub fn test_chart_renders_png(&mut self) {
        let mut data = _render_chart(self._history(), ());
        {
            let __v = match &(data) {
                Some(__pyv_54) => __XlatePyVal::Bytes((__pyv_54).clone()),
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
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub fn test_chart_uses_bundled_japanese_font(&mut self) {
        let mut data = _render_chart(self._history(), ());
        {
            let __v = match &(data) {
                Some(__pyv_56) => __XlatePyVal::Bytes((__pyv_56).clone()),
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
        // UNIMPLEMENTED: project import `cogs.general` has unresolved symbol(s): CHART_FONT_PATH (tests/test_fine_fixes.py:474:8)
        // project import `core` resolved via crate::
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_market_embed_hides_pool_and_embeds_chart(&mut self) {
        let __td_57 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_57.name();
        let mut store = crate::core::general::market::market::MarketStore::new(
            std::path::PathBuf::from(tmp).join("market.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        let mut plain = _market_embed(store, 1, false);
        let mut names = plain
            .fields
            .iter()
            .map(|field| (*field).name)
            .collect::<Vec<_>>();
        __xlate_assert_false(
            __XlatePyVal::Bool((names.into_iter().any(|name| *name.contains(&"プール")))),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        let mut with_chart = _market_embed(store, 1, true);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __td_57.exit();
    }
    pub fn test_market_view_has_no_chart_button(&mut self) {
        let __td_58 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_58.name();
        let mut store = crate::core::general::market::market::MarketStore::new(
            std::path::PathBuf::from(tmp).join("market.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        let mut cog = MarketCog::new(
            _FakeBot::new(serde_json::Value::Object(vec![].into_iter().collect())),
            store,
            (),
        );
        let mut view = MarketView(cog, 1);
        let mut labels = view
            .clone()
            .get_children()
            .iter()
            .filter(|c| todo!("UNIMPLEMENTED: isinstance target/class is not statically known"))
            .map(|c| *c.clone().get_label())
            .collect::<Vec<_>>();
        __xlate_assert_not_in(
            __XlatePyVal::Str(("チャート").to_string()),
            __XlatePyVal::List(
                (labels)
                    .iter()
                    .map(|__pyv_61| match (__pyv_61) {
                        Some(__pyv_62) => __XlatePyVal::Str((__pyv_62).to_string()),
                        None => __XlatePyVal::Null,
                    })
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_in(
            __XlatePyVal::Str(("更新").to_string()),
            __XlatePyVal::List(
                (labels)
                    .iter()
                    .map(|__pyv_65| match (__pyv_65) {
                        Some(__pyv_66) => __XlatePyVal::Str((__pyv_66).to_string()),
                        None => __XlatePyVal::Null,
                    })
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __td_58.exit();
    }
}

pub struct PanelV2Test {
    pub __base: __XlateTestCase,
}
impl PanelV2Test {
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
                        "_assert_wrappable" => __xlate_catch(|| {
                            self._assert_wrappable(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_circulation_views_wrap" => __xlate_catch(|| {
                            self.test_circulation_views_wrap();
                        }),
                        "test_workshop_views_wrap" => __xlate_catch(|| {
                            self.test_workshop_views_wrap();
                        }),
                        "test_market_view_wraps" => __xlate_catch(|| {
                            self.test_market_view_wraps();
                        }),
                        "test_gambling_view_wraps" => __xlate_catch(|| {
                            self.test_gambling_view_wraps();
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
    pub fn _assert_wrappable<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_assert_wrappable` has unannotated parameter `view`")
    }
    pub fn test_circulation_views_wrap(&mut self) {
        let __td_67 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_67.name();
        let (mut cog, mut _store) = _circulation(tmp, _FakeWallet::new(HashMap::new()), { None });
        self._assert_wrappable(StealView(cog, 1));
        self._assert_wrappable(BuyLotteryView(cog, 1));
        self._assert_wrappable(MiningView(cog, 1));
        __td_67.exit();
    }
    pub fn test_workshop_views_wrap(&mut self) {
        let __td_68 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_68.name();
        let mut store = crate::core::general::items::items::ItemStore::new(
            std::path::PathBuf::from(tmp).join("items.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        store.add("1".to_string(), "scrap".to_string(), 2, (), { None });
        let mut cog = WorkshopCog::new(
            _FakeBot::new(serde_json::Value::Object(vec![].into_iter().collect())),
            (),
            store,
        );
        self._assert_wrappable(BuyMachineView(cog, 1));
        self._assert_wrappable(CraftView::new(cog, 1, false));
        __td_68.exit();
    }
    pub fn test_market_view_wraps(&mut self) {
        let __td_69 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_69.name();
        let mut store = crate::core::general::market::market::MarketStore::new(
            std::path::PathBuf::from(tmp).join("market.json"),
            Some(__XlateRandom::new_seeded(42)),
            20,
            60.0,
        );
        let mut cog = MarketCog::new(
            _FakeBot::new(serde_json::Value::Object(vec![].into_iter().collect())),
            store,
            (),
        );
        self._assert_wrappable(MarketView(cog, 1));
        __td_69.exit();
    }
    pub fn test_gambling_view_wraps(&mut self) {
        let __td_70 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_70.name();
        let mut cog = GamblingCog::new(
            _FakeBot::new(serde_json::Value::Object(vec![].into_iter().collect())),
            crate::core::game::gambling::gambling::GamblingStore::new(
                std::path::PathBuf::from(tmp).join("gambling.json"),
                { None },
                20,
                60.0,
            ),
            |uid| 0,
            (),
            (),
        );
        let mut view = SlotView(cog, 1);
        view._last_balance = 0;
        self._assert_wrappable(view);
        __td_70.exit();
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
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_fine_fixes",
                    &[
                        (
                            "PanelComponentsTest",
                            &[
                                "test_buy_lottery_view_has_count_select",
                                "test_buy_machine_view_has_tier_buttons",
                                "test_craft_view_has_two_selects",
                                "test_steal_view_has_target_select",
                            ],
                        ),
                        (
                            "PrisonStoreTest",
                            &[
                                "test_block_message",
                                "test_imprison_and_lazy_expiry",
                                "test_imprison_never_shortens",
                                "test_persistence_round_trip",
                            ],
                        ),
                        (
                            "StealItemsTest",
                            &[
                                "test_baton_not_consumed_when_repel_roll_misses",
                                "test_baton_repels_at_scripted_roll",
                                "test_charm_takes_precedence_over_baton",
                                "test_dai_baton_repels_and_imprisons",
                                "test_dai_mud_hat_failure_imprisons_sixty_minutes",
                                "test_imprisoned_actor_cannot_steal",
                                "test_master_thief_effect_boosts_rate_and_amount",
                                "test_mud_hat_bonus_on_success_and_consumed",
                                "test_mud_hat_failure_imprisons_thirty_minutes",
                            ],
                        ),
                        (
                            "PrisonBlockTest",
                            &[
                                "test_dispatch_block_set_matches_money_genre",
                                "test_gambling_blocked",
                                "test_items_blocked",
                                "test_market_trade_blocked",
                                "test_mining_and_lottery_blocked",
                                "test_money_panel_status_shows_prison",
                                "test_workshop_blocked",
                            ],
                        ),
                        (
                            "SellUnificationTest",
                            &[
                                "test_box_value_stays_below_price",
                                "test_every_item_sells_at_half_price",
                                "test_new_steal_items_are_defined",
                                "test_sell_material_conservation",
                                "test_sell_more_than_held_changes_nothing",
                            ],
                        ),
                        (
                            "MarketChartTest",
                            &[
                                "test_chart_renders_png",
                                "test_chart_uses_bundled_japanese_font",
                                "test_market_embed_hides_pool_and_embeds_chart",
                                "test_market_view_has_no_chart_button",
                            ],
                        ),
                        (
                            "PanelV2Test",
                            &[
                                "test_circulation_views_wrap",
                                "test_gambling_view_wraps",
                                "test_market_view_wraps",
                                "test_workshop_views_wrap",
                            ],
                        ),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_fine_fixes");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "MarketChartTest",
                "test_chart_renders_png",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "MarketChartTest",
                "test_chart_uses_bundled_japanese_font",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "MarketChartTest",
                "test_market_embed_hides_pool_and_embeds_chart",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "MarketChartTest",
                "test_market_view_has_no_chart_button",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "MarketChartTest",
                        "test_chart_renders_png",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chart_renders_png (tests.test_fine_fixes.MarketChartTest.test_chart_renders_png)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chart_renders_png (tests.test_fine_fixes.MarketChartTest.test_chart_renders_png)", "tests.test_fine_fixes.MarketChartTest.test_chart_renders_png", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MarketChartTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.MarketChartTest.test_chart_renders_png"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_chart_renders_png();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_chart_renders_png (tests.test_fine_fixes.MarketChartTest.test_chart_renders_png)", "tests.test_fine_fixes.MarketChartTest.test_chart_renders_png", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "MarketChartTest",
                        "test_chart_uses_bundled_japanese_font",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chart_uses_bundled_japanese_font (tests.test_fine_fixes.MarketChartTest.test_chart_uses_bundled_japanese_font)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chart_uses_bundled_japanese_font (tests.test_fine_fixes.MarketChartTest.test_chart_uses_bundled_japanese_font)", "tests.test_fine_fixes.MarketChartTest.test_chart_uses_bundled_japanese_font", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MarketChartTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.MarketChartTest.test_chart_uses_bundled_japanese_font".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_chart_uses_bundled_japanese_font();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_chart_uses_bundled_japanese_font (tests.test_fine_fixes.MarketChartTest.test_chart_uses_bundled_japanese_font)", "tests.test_fine_fixes.MarketChartTest.test_chart_uses_bundled_japanese_font", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "MarketChartTest",
                        "test_market_embed_hides_pool_and_embeds_chart",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_market_embed_hides_pool_and_embeds_chart (tests.test_fine_fixes.MarketChartTest.test_market_embed_hides_pool_and_embeds_chart)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_market_embed_hides_pool_and_embeds_chart (tests.test_fine_fixes.MarketChartTest.test_market_embed_hides_pool_and_embeds_chart)", "tests.test_fine_fixes.MarketChartTest.test_market_embed_hides_pool_and_embeds_chart", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MarketChartTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.MarketChartTest.test_market_embed_hides_pool_and_embeds_chart".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_market_embed_hides_pool_and_embeds_chart();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_market_embed_hides_pool_and_embeds_chart (tests.test_fine_fixes.MarketChartTest.test_market_embed_hides_pool_and_embeds_chart)", "tests.test_fine_fixes.MarketChartTest.test_market_embed_hides_pool_and_embeds_chart", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "MarketChartTest",
                        "test_market_view_has_no_chart_button",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_market_view_has_no_chart_button (tests.test_fine_fixes.MarketChartTest.test_market_view_has_no_chart_button)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_market_view_has_no_chart_button (tests.test_fine_fixes.MarketChartTest.test_market_view_has_no_chart_button)", "tests.test_fine_fixes.MarketChartTest.test_market_view_has_no_chart_button", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MarketChartTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.MarketChartTest.test_market_view_has_no_chart_button".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_market_view_has_no_chart_button();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_market_view_has_no_chart_button (tests.test_fine_fixes.MarketChartTest.test_market_view_has_no_chart_button)", "tests.test_fine_fixes.MarketChartTest.test_market_view_has_no_chart_button", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PanelComponentsTest",
                "test_buy_lottery_view_has_count_select",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PanelComponentsTest",
                "test_buy_machine_view_has_tier_buttons",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PanelComponentsTest",
                "test_craft_view_has_two_selects",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PanelComponentsTest",
                "test_steal_view_has_target_select",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PanelComponentsTest",
                        "test_buy_lottery_view_has_count_select",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_buy_lottery_view_has_count_select (tests.test_fine_fixes.PanelComponentsTest.test_buy_lottery_view_has_count_select)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_buy_lottery_view_has_count_select (tests.test_fine_fixes.PanelComponentsTest.test_buy_lottery_view_has_count_select)", "tests.test_fine_fixes.PanelComponentsTest.test_buy_lottery_view_has_count_select", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelComponentsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.PanelComponentsTest.test_buy_lottery_view_has_count_select".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_buy_lottery_view_has_count_select();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_buy_lottery_view_has_count_select (tests.test_fine_fixes.PanelComponentsTest.test_buy_lottery_view_has_count_select)", "tests.test_fine_fixes.PanelComponentsTest.test_buy_lottery_view_has_count_select", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PanelComponentsTest",
                        "test_buy_machine_view_has_tier_buttons",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_buy_machine_view_has_tier_buttons (tests.test_fine_fixes.PanelComponentsTest.test_buy_machine_view_has_tier_buttons)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_buy_machine_view_has_tier_buttons (tests.test_fine_fixes.PanelComponentsTest.test_buy_machine_view_has_tier_buttons)", "tests.test_fine_fixes.PanelComponentsTest.test_buy_machine_view_has_tier_buttons", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelComponentsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.PanelComponentsTest.test_buy_machine_view_has_tier_buttons".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_buy_machine_view_has_tier_buttons();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_buy_machine_view_has_tier_buttons (tests.test_fine_fixes.PanelComponentsTest.test_buy_machine_view_has_tier_buttons)", "tests.test_fine_fixes.PanelComponentsTest.test_buy_machine_view_has_tier_buttons", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PanelComponentsTest",
                        "test_craft_view_has_two_selects",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_craft_view_has_two_selects (tests.test_fine_fixes.PanelComponentsTest.test_craft_view_has_two_selects)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_craft_view_has_two_selects (tests.test_fine_fixes.PanelComponentsTest.test_craft_view_has_two_selects)", "tests.test_fine_fixes.PanelComponentsTest.test_craft_view_has_two_selects", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelComponentsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.PanelComponentsTest.test_craft_view_has_two_selects".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_craft_view_has_two_selects();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_craft_view_has_two_selects (tests.test_fine_fixes.PanelComponentsTest.test_craft_view_has_two_selects)", "tests.test_fine_fixes.PanelComponentsTest.test_craft_view_has_two_selects", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PanelComponentsTest",
                        "test_steal_view_has_target_select",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_steal_view_has_target_select (tests.test_fine_fixes.PanelComponentsTest.test_steal_view_has_target_select)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_steal_view_has_target_select (tests.test_fine_fixes.PanelComponentsTest.test_steal_view_has_target_select)", "tests.test_fine_fixes.PanelComponentsTest.test_steal_view_has_target_select", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelComponentsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.PanelComponentsTest.test_steal_view_has_target_select".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_steal_view_has_target_select();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_steal_view_has_target_select (tests.test_fine_fixes.PanelComponentsTest.test_steal_view_has_target_select)", "tests.test_fine_fixes.PanelComponentsTest.test_steal_view_has_target_select", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PanelV2Test",
                "test_circulation_views_wrap",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PanelV2Test",
                "test_gambling_view_wraps",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PanelV2Test",
                "test_market_view_wraps",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PanelV2Test",
                "test_workshop_views_wrap",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PanelV2Test",
                        "test_circulation_views_wrap",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_circulation_views_wrap (tests.test_fine_fixes.PanelV2Test.test_circulation_views_wrap)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_circulation_views_wrap (tests.test_fine_fixes.PanelV2Test.test_circulation_views_wrap)", "tests.test_fine_fixes.PanelV2Test.test_circulation_views_wrap", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelV2Test::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PanelV2Test.test_circulation_views_wrap"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_circulation_views_wrap();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_circulation_views_wrap (tests.test_fine_fixes.PanelV2Test.test_circulation_views_wrap)", "tests.test_fine_fixes.PanelV2Test.test_circulation_views_wrap", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PanelV2Test",
                        "test_gambling_view_wraps",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gambling_view_wraps (tests.test_fine_fixes.PanelV2Test.test_gambling_view_wraps)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gambling_view_wraps (tests.test_fine_fixes.PanelV2Test.test_gambling_view_wraps)", "tests.test_fine_fixes.PanelV2Test.test_gambling_view_wraps", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelV2Test::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PanelV2Test.test_gambling_view_wraps"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_gambling_view_wraps();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_gambling_view_wraps (tests.test_fine_fixes.PanelV2Test.test_gambling_view_wraps)", "tests.test_fine_fixes.PanelV2Test.test_gambling_view_wraps", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PanelV2Test",
                        "test_market_view_wraps",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_market_view_wraps (tests.test_fine_fixes.PanelV2Test.test_market_view_wraps)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_market_view_wraps (tests.test_fine_fixes.PanelV2Test.test_market_view_wraps)", "tests.test_fine_fixes.PanelV2Test.test_market_view_wraps", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelV2Test::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PanelV2Test.test_market_view_wraps".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_market_view_wraps();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_market_view_wraps (tests.test_fine_fixes.PanelV2Test.test_market_view_wraps)", "tests.test_fine_fixes.PanelV2Test.test_market_view_wraps", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PanelV2Test",
                        "test_workshop_views_wrap",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_workshop_views_wrap (tests.test_fine_fixes.PanelV2Test.test_workshop_views_wrap)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_workshop_views_wrap (tests.test_fine_fixes.PanelV2Test.test_workshop_views_wrap)", "tests.test_fine_fixes.PanelV2Test.test_workshop_views_wrap", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PanelV2Test::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PanelV2Test.test_workshop_views_wrap"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_workshop_views_wrap();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_workshop_views_wrap (tests.test_fine_fixes.PanelV2Test.test_workshop_views_wrap)", "tests.test_fine_fixes.PanelV2Test.test_workshop_views_wrap", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonBlockTest",
                "test_dispatch_block_set_matches_money_genre",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonBlockTest",
                "test_gambling_blocked",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonBlockTest",
                "test_items_blocked",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonBlockTest",
                "test_market_trade_blocked",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonBlockTest",
                "test_mining_and_lottery_blocked",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonBlockTest",
                "test_money_panel_status_shows_prison",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonBlockTest",
                "test_workshop_blocked",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonBlockTest",
                        "test_dispatch_block_set_matches_money_genre",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_dispatch_block_set_matches_money_genre (tests.test_fine_fixes.PrisonBlockTest.test_dispatch_block_set_matches_money_genre)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_dispatch_block_set_matches_money_genre (tests.test_fine_fixes.PrisonBlockTest.test_dispatch_block_set_matches_money_genre)", "tests.test_fine_fixes.PrisonBlockTest.test_dispatch_block_set_matches_money_genre", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonBlockTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.PrisonBlockTest.test_dispatch_block_set_matches_money_genre".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_dispatch_block_set_matches_money_genre();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_dispatch_block_set_matches_money_genre (tests.test_fine_fixes.PrisonBlockTest.test_dispatch_block_set_matches_money_genre)", "tests.test_fine_fixes.PrisonBlockTest.test_dispatch_block_set_matches_money_genre", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonBlockTest",
                        "test_gambling_blocked",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_gambling_blocked (tests.test_fine_fixes.PrisonBlockTest.test_gambling_blocked)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_gambling_blocked (tests.test_fine_fixes.PrisonBlockTest.test_gambling_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_gambling_blocked", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonBlockTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PrisonBlockTest.test_gambling_blocked"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_gambling_blocked();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_gambling_blocked (tests.test_fine_fixes.PrisonBlockTest.test_gambling_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_gambling_blocked", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonBlockTest",
                        "test_items_blocked",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_items_blocked (tests.test_fine_fixes.PrisonBlockTest.test_items_blocked)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_items_blocked (tests.test_fine_fixes.PrisonBlockTest.test_items_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_items_blocked", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonBlockTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PrisonBlockTest.test_items_blocked".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_items_blocked();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_items_blocked (tests.test_fine_fixes.PrisonBlockTest.test_items_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_items_blocked", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonBlockTest",
                        "test_market_trade_blocked",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_market_trade_blocked (tests.test_fine_fixes.PrisonBlockTest.test_market_trade_blocked)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_market_trade_blocked (tests.test_fine_fixes.PrisonBlockTest.test_market_trade_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_market_trade_blocked", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonBlockTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PrisonBlockTest.test_market_trade_blocked"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_market_trade_blocked();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_market_trade_blocked (tests.test_fine_fixes.PrisonBlockTest.test_market_trade_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_market_trade_blocked", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonBlockTest",
                        "test_mining_and_lottery_blocked",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_mining_and_lottery_blocked (tests.test_fine_fixes.PrisonBlockTest.test_mining_and_lottery_blocked)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_mining_and_lottery_blocked (tests.test_fine_fixes.PrisonBlockTest.test_mining_and_lottery_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_mining_and_lottery_blocked", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonBlockTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PrisonBlockTest.test_mining_and_lottery_blocked"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_mining_and_lottery_blocked();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_mining_and_lottery_blocked (tests.test_fine_fixes.PrisonBlockTest.test_mining_and_lottery_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_mining_and_lottery_blocked", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonBlockTest",
                        "test_money_panel_status_shows_prison",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_money_panel_status_shows_prison (tests.test_fine_fixes.PrisonBlockTest.test_money_panel_status_shows_prison)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_money_panel_status_shows_prison (tests.test_fine_fixes.PrisonBlockTest.test_money_panel_status_shows_prison)", "tests.test_fine_fixes.PrisonBlockTest.test_money_panel_status_shows_prison", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonBlockTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.PrisonBlockTest.test_money_panel_status_shows_prison".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_money_panel_status_shows_prison();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_money_panel_status_shows_prison (tests.test_fine_fixes.PrisonBlockTest.test_money_panel_status_shows_prison)", "tests.test_fine_fixes.PrisonBlockTest.test_money_panel_status_shows_prison", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonBlockTest",
                        "test_workshop_blocked",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_workshop_blocked (tests.test_fine_fixes.PrisonBlockTest.test_workshop_blocked)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_workshop_blocked (tests.test_fine_fixes.PrisonBlockTest.test_workshop_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_workshop_blocked", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonBlockTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PrisonBlockTest.test_workshop_blocked"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_workshop_blocked();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_workshop_blocked (tests.test_fine_fixes.PrisonBlockTest.test_workshop_blocked)", "tests.test_fine_fixes.PrisonBlockTest.test_workshop_blocked", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonStoreTest",
                "test_block_message",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonStoreTest",
                "test_imprison_and_lazy_expiry",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonStoreTest",
                "test_imprison_never_shortens",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "PrisonStoreTest",
                "test_persistence_round_trip",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonStoreTest",
                        "test_block_message",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_block_message (tests.test_fine_fixes.PrisonStoreTest.test_block_message)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_block_message (tests.test_fine_fixes.PrisonStoreTest.test_block_message)", "tests.test_fine_fixes.PrisonStoreTest.test_block_message", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonStoreTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PrisonStoreTest.test_block_message".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_block_message();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_block_message (tests.test_fine_fixes.PrisonStoreTest.test_block_message)", "tests.test_fine_fixes.PrisonStoreTest.test_block_message", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonStoreTest",
                        "test_imprison_and_lazy_expiry",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_imprison_and_lazy_expiry (tests.test_fine_fixes.PrisonStoreTest.test_imprison_and_lazy_expiry)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_imprison_and_lazy_expiry (tests.test_fine_fixes.PrisonStoreTest.test_imprison_and_lazy_expiry)", "tests.test_fine_fixes.PrisonStoreTest.test_imprison_and_lazy_expiry", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonStoreTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PrisonStoreTest.test_imprison_and_lazy_expiry"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_imprison_and_lazy_expiry();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_imprison_and_lazy_expiry (tests.test_fine_fixes.PrisonStoreTest.test_imprison_and_lazy_expiry)", "tests.test_fine_fixes.PrisonStoreTest.test_imprison_and_lazy_expiry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonStoreTest",
                        "test_imprison_never_shortens",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_imprison_never_shortens (tests.test_fine_fixes.PrisonStoreTest.test_imprison_never_shortens)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_imprison_never_shortens (tests.test_fine_fixes.PrisonStoreTest.test_imprison_never_shortens)", "tests.test_fine_fixes.PrisonStoreTest.test_imprison_never_shortens", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonStoreTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PrisonStoreTest.test_imprison_never_shortens"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_imprison_never_shortens();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_imprison_never_shortens (tests.test_fine_fixes.PrisonStoreTest.test_imprison_never_shortens)", "tests.test_fine_fixes.PrisonStoreTest.test_imprison_never_shortens", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "PrisonStoreTest",
                        "test_persistence_round_trip",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_persistence_round_trip (tests.test_fine_fixes.PrisonStoreTest.test_persistence_round_trip)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_persistence_round_trip (tests.test_fine_fixes.PrisonStoreTest.test_persistence_round_trip)", "tests.test_fine_fixes.PrisonStoreTest.test_persistence_round_trip", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = PrisonStoreTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_fine_fixes.PrisonStoreTest.test_persistence_round_trip"
                                .to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_persistence_round_trip();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_persistence_round_trip (tests.test_fine_fixes.PrisonStoreTest.test_persistence_round_trip)", "tests.test_fine_fixes.PrisonStoreTest.test_persistence_round_trip", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "SellUnificationTest",
                "test_box_value_stays_below_price",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "SellUnificationTest",
                "test_every_item_sells_at_half_price",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "SellUnificationTest",
                "test_new_steal_items_are_defined",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "SellUnificationTest",
                "test_sell_material_conservation",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "SellUnificationTest",
                "test_sell_more_than_held_changes_nothing",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "SellUnificationTest",
                        "test_box_value_stays_below_price",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_box_value_stays_below_price (tests.test_fine_fixes.SellUnificationTest.test_box_value_stays_below_price)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_box_value_stays_below_price (tests.test_fine_fixes.SellUnificationTest.test_box_value_stays_below_price)", "tests.test_fine_fixes.SellUnificationTest.test_box_value_stays_below_price", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SellUnificationTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.SellUnificationTest.test_box_value_stays_below_price".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_box_value_stays_below_price();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_box_value_stays_below_price (tests.test_fine_fixes.SellUnificationTest.test_box_value_stays_below_price)", "tests.test_fine_fixes.SellUnificationTest.test_box_value_stays_below_price", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "SellUnificationTest",
                        "test_every_item_sells_at_half_price",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_every_item_sells_at_half_price (tests.test_fine_fixes.SellUnificationTest.test_every_item_sells_at_half_price)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_every_item_sells_at_half_price (tests.test_fine_fixes.SellUnificationTest.test_every_item_sells_at_half_price)", "tests.test_fine_fixes.SellUnificationTest.test_every_item_sells_at_half_price", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SellUnificationTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.SellUnificationTest.test_every_item_sells_at_half_price".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_every_item_sells_at_half_price();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_every_item_sells_at_half_price (tests.test_fine_fixes.SellUnificationTest.test_every_item_sells_at_half_price)", "tests.test_fine_fixes.SellUnificationTest.test_every_item_sells_at_half_price", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "SellUnificationTest",
                        "test_new_steal_items_are_defined",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_new_steal_items_are_defined (tests.test_fine_fixes.SellUnificationTest.test_new_steal_items_are_defined)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_new_steal_items_are_defined (tests.test_fine_fixes.SellUnificationTest.test_new_steal_items_are_defined)", "tests.test_fine_fixes.SellUnificationTest.test_new_steal_items_are_defined", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SellUnificationTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.SellUnificationTest.test_new_steal_items_are_defined".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_new_steal_items_are_defined();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_new_steal_items_are_defined (tests.test_fine_fixes.SellUnificationTest.test_new_steal_items_are_defined)", "tests.test_fine_fixes.SellUnificationTest.test_new_steal_items_are_defined", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "SellUnificationTest",
                        "test_sell_material_conservation",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_sell_material_conservation (tests.test_fine_fixes.SellUnificationTest.test_sell_material_conservation)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_sell_material_conservation (tests.test_fine_fixes.SellUnificationTest.test_sell_material_conservation)", "tests.test_fine_fixes.SellUnificationTest.test_sell_material_conservation", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SellUnificationTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.SellUnificationTest.test_sell_material_conservation".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_sell_material_conservation();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_sell_material_conservation (tests.test_fine_fixes.SellUnificationTest.test_sell_material_conservation)", "tests.test_fine_fixes.SellUnificationTest.test_sell_material_conservation", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "SellUnificationTest",
                        "test_sell_more_than_held_changes_nothing",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_sell_more_than_held_changes_nothing (tests.test_fine_fixes.SellUnificationTest.test_sell_more_than_held_changes_nothing)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_sell_more_than_held_changes_nothing (tests.test_fine_fixes.SellUnificationTest.test_sell_more_than_held_changes_nothing)", "tests.test_fine_fixes.SellUnificationTest.test_sell_more_than_held_changes_nothing", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = SellUnificationTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.SellUnificationTest.test_sell_more_than_held_changes_nothing".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_sell_more_than_held_changes_nothing();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_sell_more_than_held_changes_nothing (tests.test_fine_fixes.SellUnificationTest.test_sell_more_than_held_changes_nothing)", "tests.test_fine_fixes.SellUnificationTest.test_sell_more_than_held_changes_nothing", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "StealItemsTest",
                "test_baton_not_consumed_when_repel_roll_misses",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "StealItemsTest",
                "test_baton_repels_at_scripted_roll",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "StealItemsTest",
                "test_charm_takes_precedence_over_baton",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "StealItemsTest",
                "test_dai_baton_repels_and_imprisons",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "StealItemsTest",
                "test_dai_mud_hat_failure_imprisons_sixty_minutes",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "StealItemsTest",
                "test_imprisoned_actor_cannot_steal",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "StealItemsTest",
                "test_master_thief_effect_boosts_rate_and_amount",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "StealItemsTest",
                "test_mud_hat_bonus_on_success_and_consumed",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_fine_fixes",
                "StealItemsTest",
                "test_mud_hat_failure_imprisons_thirty_minutes",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "StealItemsTest",
                        "test_baton_not_consumed_when_repel_roll_misses",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_baton_not_consumed_when_repel_roll_misses (tests.test_fine_fixes.StealItemsTest.test_baton_not_consumed_when_repel_roll_misses)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_baton_not_consumed_when_repel_roll_misses (tests.test_fine_fixes.StealItemsTest.test_baton_not_consumed_when_repel_roll_misses)", "tests.test_fine_fixes.StealItemsTest.test_baton_not_consumed_when_repel_roll_misses", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StealItemsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.StealItemsTest.test_baton_not_consumed_when_repel_roll_misses".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_baton_not_consumed_when_repel_roll_misses();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_baton_not_consumed_when_repel_roll_misses (tests.test_fine_fixes.StealItemsTest.test_baton_not_consumed_when_repel_roll_misses)", "tests.test_fine_fixes.StealItemsTest.test_baton_not_consumed_when_repel_roll_misses", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "StealItemsTest",
                        "test_baton_repels_at_scripted_roll",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_baton_repels_at_scripted_roll (tests.test_fine_fixes.StealItemsTest.test_baton_repels_at_scripted_roll)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_baton_repels_at_scripted_roll (tests.test_fine_fixes.StealItemsTest.test_baton_repels_at_scripted_roll)", "tests.test_fine_fixes.StealItemsTest.test_baton_repels_at_scripted_roll", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StealItemsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.StealItemsTest.test_baton_repels_at_scripted_roll".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_baton_repels_at_scripted_roll();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_baton_repels_at_scripted_roll (tests.test_fine_fixes.StealItemsTest.test_baton_repels_at_scripted_roll)", "tests.test_fine_fixes.StealItemsTest.test_baton_repels_at_scripted_roll", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "StealItemsTest",
                        "test_charm_takes_precedence_over_baton",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_charm_takes_precedence_over_baton (tests.test_fine_fixes.StealItemsTest.test_charm_takes_precedence_over_baton)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_charm_takes_precedence_over_baton (tests.test_fine_fixes.StealItemsTest.test_charm_takes_precedence_over_baton)", "tests.test_fine_fixes.StealItemsTest.test_charm_takes_precedence_over_baton", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StealItemsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.StealItemsTest.test_charm_takes_precedence_over_baton".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_charm_takes_precedence_over_baton();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_charm_takes_precedence_over_baton (tests.test_fine_fixes.StealItemsTest.test_charm_takes_precedence_over_baton)", "tests.test_fine_fixes.StealItemsTest.test_charm_takes_precedence_over_baton", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "StealItemsTest",
                        "test_dai_baton_repels_and_imprisons",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_dai_baton_repels_and_imprisons (tests.test_fine_fixes.StealItemsTest.test_dai_baton_repels_and_imprisons)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_dai_baton_repels_and_imprisons (tests.test_fine_fixes.StealItemsTest.test_dai_baton_repels_and_imprisons)", "tests.test_fine_fixes.StealItemsTest.test_dai_baton_repels_and_imprisons", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StealItemsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.StealItemsTest.test_dai_baton_repels_and_imprisons".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_dai_baton_repels_and_imprisons();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_dai_baton_repels_and_imprisons (tests.test_fine_fixes.StealItemsTest.test_dai_baton_repels_and_imprisons)", "tests.test_fine_fixes.StealItemsTest.test_dai_baton_repels_and_imprisons", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "StealItemsTest",
                        "test_dai_mud_hat_failure_imprisons_sixty_minutes",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_dai_mud_hat_failure_imprisons_sixty_minutes (tests.test_fine_fixes.StealItemsTest.test_dai_mud_hat_failure_imprisons_sixty_minutes)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_dai_mud_hat_failure_imprisons_sixty_minutes (tests.test_fine_fixes.StealItemsTest.test_dai_mud_hat_failure_imprisons_sixty_minutes)", "tests.test_fine_fixes.StealItemsTest.test_dai_mud_hat_failure_imprisons_sixty_minutes", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StealItemsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.StealItemsTest.test_dai_mud_hat_failure_imprisons_sixty_minutes".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_dai_mud_hat_failure_imprisons_sixty_minutes();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_dai_mud_hat_failure_imprisons_sixty_minutes (tests.test_fine_fixes.StealItemsTest.test_dai_mud_hat_failure_imprisons_sixty_minutes)", "tests.test_fine_fixes.StealItemsTest.test_dai_mud_hat_failure_imprisons_sixty_minutes", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "StealItemsTest",
                        "test_imprisoned_actor_cannot_steal",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_imprisoned_actor_cannot_steal (tests.test_fine_fixes.StealItemsTest.test_imprisoned_actor_cannot_steal)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_imprisoned_actor_cannot_steal (tests.test_fine_fixes.StealItemsTest.test_imprisoned_actor_cannot_steal)", "tests.test_fine_fixes.StealItemsTest.test_imprisoned_actor_cannot_steal", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StealItemsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.StealItemsTest.test_imprisoned_actor_cannot_steal".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_imprisoned_actor_cannot_steal();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_imprisoned_actor_cannot_steal (tests.test_fine_fixes.StealItemsTest.test_imprisoned_actor_cannot_steal)", "tests.test_fine_fixes.StealItemsTest.test_imprisoned_actor_cannot_steal", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "StealItemsTest",
                        "test_master_thief_effect_boosts_rate_and_amount",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_master_thief_effect_boosts_rate_and_amount (tests.test_fine_fixes.StealItemsTest.test_master_thief_effect_boosts_rate_and_amount)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_master_thief_effect_boosts_rate_and_amount (tests.test_fine_fixes.StealItemsTest.test_master_thief_effect_boosts_rate_and_amount)", "tests.test_fine_fixes.StealItemsTest.test_master_thief_effect_boosts_rate_and_amount", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StealItemsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.StealItemsTest.test_master_thief_effect_boosts_rate_and_amount".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_master_thief_effect_boosts_rate_and_amount();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_master_thief_effect_boosts_rate_and_amount (tests.test_fine_fixes.StealItemsTest.test_master_thief_effect_boosts_rate_and_amount)", "tests.test_fine_fixes.StealItemsTest.test_master_thief_effect_boosts_rate_and_amount", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "StealItemsTest",
                        "test_mud_hat_bonus_on_success_and_consumed",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_mud_hat_bonus_on_success_and_consumed (tests.test_fine_fixes.StealItemsTest.test_mud_hat_bonus_on_success_and_consumed)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_mud_hat_bonus_on_success_and_consumed (tests.test_fine_fixes.StealItemsTest.test_mud_hat_bonus_on_success_and_consumed)", "tests.test_fine_fixes.StealItemsTest.test_mud_hat_bonus_on_success_and_consumed", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StealItemsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.StealItemsTest.test_mud_hat_bonus_on_success_and_consumed".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_mud_hat_bonus_on_success_and_consumed();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_mud_hat_bonus_on_success_and_consumed (tests.test_fine_fixes.StealItemsTest.test_mud_hat_bonus_on_success_and_consumed)", "tests.test_fine_fixes.StealItemsTest.test_mud_hat_bonus_on_success_and_consumed", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_fine_fixes",
                        "StealItemsTest",
                        "test_mud_hat_failure_imprisons_thirty_minutes",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_mud_hat_failure_imprisons_thirty_minutes (tests.test_fine_fixes.StealItemsTest.test_mud_hat_failure_imprisons_thirty_minutes)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_mud_hat_failure_imprisons_thirty_minutes (tests.test_fine_fixes.StealItemsTest.test_mud_hat_failure_imprisons_thirty_minutes)", "tests.test_fine_fixes.StealItemsTest.test_mud_hat_failure_imprisons_thirty_minutes", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = StealItemsTest::new();
                        __ut_case.__base.test_id = "tests.test_fine_fixes.StealItemsTest.test_mud_hat_failure_imprisons_thirty_minutes".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_mud_hat_failure_imprisons_thirty_minutes();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_mud_hat_failure_imprisons_thirty_minutes (tests.test_fine_fixes.StealItemsTest.test_mud_hat_failure_imprisons_thirty_minutes)", "tests.test_fine_fixes.StealItemsTest.test_mud_hat_failure_imprisons_thirty_minutes", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            let __ut_success = __ut_result.summary();
            if true {
                std::process::exit(
                    if __ut_result.tests_run == 0
                        && __ut_result.skipped == 0
                        && __ut_result.failures.is_empty()
                        && __ut_result.errors.is_empty()
                    {
                        5
                    } else if __ut_success {
                        0
                    } else {
                        1
                    },
                );
            }
            __XlateTestProgram {
                result: __XlateTestSummary {
                    success: __ut_success,
                    tests_run: __ut_result.tests_run,
                    failures: __ut_result.failures.len() as i64,
                    errors: __ut_result.errors.len() as i64,
                    skipped: __ut_result.skipped,
                },
            }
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
