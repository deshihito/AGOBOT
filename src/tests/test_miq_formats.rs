//! MIQ の新フォーマット (漫画風/音楽再生風/LINE風/ニュース速報風/X投稿風/RPG風/
//! 設計図風/レトロゲーム風/トレカ風/ネオン風/ダーク風/ポップ風/パステル風/
//! チケット風/ノート風/ペアハート風/ゴールド縦書き風/和風縦書き風/小説風/
//! グラスカード風) のテスト。
//!
//! Discord に接続せず、生成したテスト用アバターで各レンダラが 1200x675 の
//! PNG を返すこと、prefs の format の扱い (既定はランダム)、ランダム解決で
//! LINE/ペアが選ばれないこと、LINE の返信チェーン収集 (最大4件・時系列順・循環防止)、
//! LINE のメディア合成 (写真/スタンプ/カスタム絵文字) を確認する。

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
    }
}
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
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
fn __xlate_normpath(__p: &str) -> String {
    if __p.is_empty() {
        return ".".to_string();
    }
    let __absolute = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__x| *__x != "..") {
                    __parts.pop();
                } else if !__absolute {
                    __parts.push("..");
                }
            }
            _ => __parts.push(__part),
        }
    }
    let mut __out = if __absolute {
        format!("/{}", __parts.join("/"))
    } else if __parts.is_empty() {
        ".".to_string()
    } else {
        __parts.join("/")
    };
    if __out.is_empty() {
        __out = "/".to_string();
    }
    __out
}
fn __xlate_abspath(__p: &str) -> String {
    if __p.starts_with('/') {
        return __xlate_normpath(__p);
    }
    let __cwd = std::env::current_dir()
        .map(|__d| __d.to_string_lossy().into_owned())
        .unwrap_or_default();
    __xlate_normpath(&format!("{}/{}", __cwd.trim_end_matches('/'), __p))
}
fn __xlate_expanduser(__p: &str) -> String {
    if __p == "~" || __p.starts_with("~/") {
        if let Ok(__home) = std::env::var("HOME") {
            if !__home.is_empty() {
                return format!("{}{}", __home.trim_end_matches('/'), &__p[1..]);
            }
        }
    }
    __p.to_string()
}
fn __xlate_expandvars(__p: &str) -> String {
    let mut __out = String::new();
    let __bytes: Vec<char> = __p.chars().collect();
    let mut __i = 0usize;
    while __i < __bytes.len() {
        if __bytes[__i] == '$' && __i + 1 < __bytes.len() {
            if __bytes[__i + 1] == '{' {
                if let Some(__end) = __bytes[__i + 2..].iter().position(|__c| *__c == '}') {
                    let __name: String = __bytes[__i + 2..__i + 2 + __end].iter().collect();
                    match std::env::var(&__name) {
                        Ok(__v) => __out.push_str(&__v),
                        Err(_) => {
                            __out.push_str("${");
                            __out.push_str(&__name);
                            __out.push('}');
                        }
                    }
                    __i += 2 + __end + 1;
                    continue;
                }
            } else if __bytes[__i + 1].is_ascii_alphabetic() || __bytes[__i + 1] == '_' {
                let mut __j = __i + 1;
                while __j < __bytes.len()
                    && (__bytes[__j].is_ascii_alphanumeric() || __bytes[__j] == '_')
                {
                    __j += 1;
                }
                let __name: String = __bytes[__i + 1..__j].iter().collect();
                match std::env::var(&__name) {
                    Ok(__v) => __out.push_str(&__v),
                    Err(_) => {
                        __out.push('$');
                        __out.push_str(&__name);
                    }
                }
                __i = __j;
                continue;
            }
        }
        __out.push(__bytes[__i]);
        __i += 1;
    }
    __out
}
fn __xlate_glob_match(__pat: &str, __name: &str) -> bool {
    let __p: Vec<char> = __pat.chars().collect();
    let __n: Vec<char> = __name.chars().collect();
    fn __m(__p: &[char], __n: &[char]) -> bool {
        if __p.is_empty() {
            return __n.is_empty();
        }
        match __p[0] {
            '*' => {
                for __i in 0..=__n.len() {
                    if __m(&__p[1..], &__n[__i..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__n.is_empty() && __m(&__p[1..], &__n[1..]),
            '[' => {
                if __n.is_empty() {
                    return false;
                }
                let mut __i = 1usize;
                let __neg = __i < __p.len() && (__p[__i] == '!' || __p[__i] == '^');
                if __neg {
                    __i += 1;
                }
                let mut __matched = false;
                let mut __first = true;
                while __i < __p.len() && (__p[__i] != ']' || __first) {
                    __first = false;
                    if __i + 2 < __p.len() && __p[__i + 1] == '-' && __p[__i + 2] != ']' {
                        if __p[__i] <= __n[0] && __n[0] <= __p[__i + 2] {
                            __matched = true;
                        }
                        __i += 3;
                    } else {
                        if __p[__i] == __n[0] {
                            __matched = true;
                        }
                        __i += 1;
                    }
                }
                if __i >= __p.len() {
                    return __n[0] == '[' && __m(&__p[1..], &__n[1..]);
                }
                (__matched != __neg) && __m(&__p[__i + 1..], &__n[1..])
            }
            __c => !__n.is_empty() && __n[0] == __c && __m(&__p[1..], &__n[1..]),
        }
    }
    __m(&__p, &__n)
}
fn __xlate_glob(
    __base: &std::path::Path,
    __pat: &str,
    __recursive: bool,
) -> Vec<std::path::PathBuf> {
    fn __walk(__dir: &std::path::Path, __parts: &[&str], __out: &mut Vec<std::path::PathBuf>) {
        if __parts.is_empty() {
            return;
        }
        let __head = __parts[0];
        if __head == "**" {
            __walk(__dir, &__parts[1..], __out);
            if let Ok(__rd) = std::fs::read_dir(__dir) {
                for __e in __rd.flatten() {
                    if __e.path().is_dir() {
                        __walk(&__e.path(), __parts, __out);
                    }
                }
            }
            return;
        }
        if let Ok(__rd) = std::fs::read_dir(__dir) {
            for __e in __rd.flatten() {
                let __name = __e.file_name().to_string_lossy().into_owned();
                if __xlate_glob_match(__head, &__name) {
                    if __parts.len() == 1 {
                        __out.push(__e.path());
                    } else if __e.path().is_dir() {
                        __walk(&__e.path(), &__parts[1..], __out);
                    }
                }
            }
        }
    }
    let mut __out = Vec::new();
    if __recursive {
        let mut __parts: Vec<&str> = vec!["**"];
        __parts.extend(__pat.split('/'));
        __walk(__base, &__parts, &mut __out);
    } else {
        let __parts: Vec<&str> = __pat.split('/').collect();
        __walk(__base, &__parts, &mut __out);
    }
    __out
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

// import asyncio (mapped)

// import io (mapped)

// import json (mapped)

// import os (mapped)

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import unittest (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// PIL import (subset mapped)

// project import `core.general.entry` resolved via crate::

// UNIMPLEMENTED: function `_avatar_bytes` has unannotated parameter(s): color (tests/test_miq_formats.py:31:0)

pub fn _font_path() -> Option<String> {
    let mut fonts = crate::core::general::miq::miq::_miq_available_fonts();
    if !(fonts).is_empty() {
        (__xlate_index(&fonts, 0 as i64)).2
    } else {
        {
            let _ = (());
            None
        }
    }
}

// UNIMPLEMENTED: function `_entry` has unannotated parameter(s): name, text, author_key, avatar (tests/test_miq_formats.py:46:0)

pub struct MiqRendererTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqRendererTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            avatar: Vec::new(),
            font_path: None,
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
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_manga_renderer" => __xlate_catch(|| {
                            self.test_manga_renderer();
                        }),
                        "test_manga_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_manga_renderer_without_avatar();
                        }),
                        "test_music_renderer" => __xlate_catch(|| {
                            self.test_music_renderer();
                        }),
                        "test_music_renderer_is_deterministic" => __xlate_catch(|| {
                            self.test_music_renderer_is_deterministic();
                        }),
                        "test_line_renderer_single" => __xlate_catch(|| {
                            self.test_line_renderer_single();
                        }),
                        "test_line_renderer_two_authors_has_green_bubble" => __xlate_catch(|| {
                            self.test_line_renderer_two_authors_has_green_bubble();
                        }),
                        "test_line_renderer_four_entries" => __xlate_catch(|| {
                            self.test_line_renderer_four_entries();
                        }),
                        "test_line_renderer_dataclass_entry" => __xlate_catch(|| {
                            self.test_line_renderer_dataclass_entry();
                        }),
                        "test_line_renderer_long_conversation_fits" => __xlate_catch(|| {
                            self.test_line_renderer_long_conversation_fits();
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
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn test_manga_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_manga_png(
            Some(self.avatar),
            "これはテストのセリフです".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        self._check_png(data);
    }
    pub fn test_manga_renderer_without_avatar(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_manga_png(
            { None },
            "アバターなし".to_string(),
            "名無し".to_string(),
            "noname".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        self._check_png(data);
    }
    pub fn test_music_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_music_png(
            Some(self.avatar),
            "再生中の曲みたいな本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        self._check_png(data);
    }
    pub fn test_music_renderer_is_deterministic(&mut self) {
        let mut a = crate::core::general::miq::miq_styles::render_miq_music_png(
            Some(self.avatar),
            "同じ本文".to_string(),
            "名前".to_string(),
            "user".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        let mut b = crate::core::general::miq::miq_styles::render_miq_music_png(
            Some(self.avatar),
            "同じ本文".to_string(),
            "名前".to_string(),
            "user".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        __xlate_assert_eq(
            __XlatePyVal::Bytes((a).clone()),
            __XlatePyVal::Bytes((b).clone()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_line_renderer_single(&mut self) {
        let mut data = crate::core::general::miq::miq_line::render_miq_line_png(
            vec![_entry("一人", "ひとりだけのメッセージ", 1, 39, ())],
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        self._check_png(data);
    }
    pub fn test_line_renderer_two_authors_has_green_bubble(&mut self) {
        let mut entries = vec![
            _entry("相手", "質問のメッセージです", 1, 39, ()),
            _entry("対象", "返事のメッセージです", 2, 40, ()),
        ];
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
        let mut raw = img.convert("RGB").tobytes();
        let mut green = bytes((131, 226, 79));
        __xlate_assert_true(__XlatePyVal::Bool(({ let __start = 0; let __stop = ((raw).len() as i64); let __step = 3; if __step == 0 { __xlate_raise("ValueError", "range() arg 3 must not be zero".to_string()); } let mut __v = Vec::new(); let mut __i = __start; while (__step > 0 && __i < __stop) || (__step < 0 && __i > __stop) { __v.push(__i); __i += __step; } __v }.iter().any(|i| todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported") == green))), self.__base.long_message, None);
    }
    pub fn test_line_renderer_four_entries(&mut self) {
        let mut entries = vec![
            _entry("A", "1件目", 1, 36, ()),
            _entry("B", "2件目", 2, 37, ()),
            _entry("A", "3件目", 1, 38, ()),
            _entry("B", "4件目 (対象)", 2, 39, ()),
        ];
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_line_renderer_dataclass_entry(&mut self) {
        let mut entry = crate::core::general::miq::miq_line::MiqLineEntry::new(
            "データクラス".to_string(),
            ("dataclass でも描ける").to_string(),
            __XlateDatetime::new(2026, 11, 5, 3, 39, 0, 0, Some(__XlateTimezone::utc())),
            Some(self.avatar),
            (),
            9,
            (),
            (),
            (),
        );
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(
            vec![entry],
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_line_renderer_long_conversation_fits(&mut self) {
        let mut entries = (0..4)
            .collect::<Vec<i64>>()
            .iter()
            .map(|i| {
                _entry(
                    format!("作者{}", *i),
                    ("長い会話のテストです。").repeat((4).max(0) as usize),
                    __pymod(*i, 2),
                    30 + *i,
                    (),
                )
            })
            .collect::<Vec<_>>();
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
}

pub struct MiqFormatPrefsTest {
    pub __base: __XlateTestCase,
    pub _orig_file: Option<Value>,
    pub _orig_data: Option<Value>,
    pub _tmp: __XlateTempDir,
}
impl MiqFormatPrefsTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _orig_file: None,
            _orig_data: None,
            _tmp: __XlateTempDir::new(None, None, None, true, true),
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
                        "test_default_format_is_random" => __xlate_catch(|| {
                            self.test_default_format_is_random();
                        }),
                        "test_invalid_format_falls_back_to_default" => __xlate_catch(|| {
                            self.test_invalid_format_falls_back_to_default();
                        }),
                        "test_format_roundtrip" => __xlate_catch(|| {
                            self.test_format_roundtrip();
                        }),
                        "test_each_format_roundtrips" => __xlate_catch(|| {
                            self.test_each_format_roundtrips();
                        }),
                        "test_render_options_include_format" => __xlate_catch(|| {
                            self.test_render_options_include_format();
                        }),
                        "test_formats_constant" => __xlate_catch(|| {
                            self.test_formats_constant();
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
        self._orig_file = Some(serde_json::to_value(&(g.MIQ_FILE)).unwrap());
        self._orig_data = crate::core::general::miq::miq::__global__MIQ_DATA()
            .lock()
            .unwrap()
            .clone();
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        g.MIQ_FILE = std::path::PathBuf::from(self._tmp.name()).join("miq.json");
        {
            let __v = ();
            *crate::core::general::miq::miq::__global__MIQ_DATA()
                .lock()
                .unwrap() = __v;
        }
    }
    pub fn tearDown(&mut self) {
        g.MIQ_FILE = self._orig_file;
        {
            let __v = self._orig_data;
            *crate::core::general::miq::miq::__global__MIQ_DATA()
                .lock()
                .unwrap() = __v;
        }
        self._tmp.cleanup();
    }
    pub fn test_default_format_is_random(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(111);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_invalid_format_falls_back_to_default(&mut self) {
        g.MIQ_FILE.write_text(
            serde_json::to_string(&serde_json::Value::Object(
                vec![(
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("222").to_string(),
                            (serde_json::Value::Object(
                                vec![(
                                    ("format").to_string(),
                                    serde_json::to_value(&("bogus-format")).unwrap(),
                                )]
                                .into_iter()
                                .collect(),
                            ))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                )]
                .into_iter()
                .collect(),
            ))
            .unwrap(),
        );
        {
            let __v = ();
            *crate::core::general::miq::miq::__global__MIQ_DATA()
                .lock()
                .unwrap() = __v;
        }
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_format_roundtrip(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(333);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:156:8)
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        {
            let __v = ();
            *crate::core::general::miq::miq::__global__MIQ_DATA()
                .lock()
                .unwrap() = __v;
        }
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_each_format_roundtrips(&mut self) {
        for (i, fmt) in {
            let __t = ((
                "quote".to_string(),
                "manga".to_string(),
                "music".to_string(),
                "line".to_string(),
                "news".to_string(),
                "xpost".to_string(),
                "rpg".to_string(),
                "random".to_string(),
                "blueprint".to_string(),
                "pixel".to_string(),
                "card".to_string(),
                "neon".to_string(),
                "dark".to_string(),
                "pop".to_string(),
                "pastel".to_string(),
                "ticket".to_string(),
                "note".to_string(),
                "pair".to_string(),
                "luxury".to_string(),
                "tate".to_string(),
                "novel".to_string(),
                "glass".to_string(),
                "versus".to_string(),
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
                __t.16.clone(),
                __t.17.clone(),
                __t.18.clone(),
                __t.19.clone(),
                __t.20.clone(),
                __t.21.clone(),
                __t.22.clone(),
            ]
            .into_iter()
        }
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            let mut prefs = crate::core::general::miq::miq::miq_get_prefs(400 + i);
            // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:168:12)
            todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
            {
                let __v = ();
                *crate::core::general::miq::miq::__global__MIQ_DATA()
                    .lock()
                    .unwrap() = __v;
            }
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_render_options_include_format(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(555);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:175:8)
        let mut opts = crate::core::general::miq::miq::miq_render_options(prefs, ());
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:178:8)
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_formats_constant(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Int(
                (__len(&crate::core::general::miq::miq::__data_MIQ_FORMATS())) as i128,
            ),
            __XlatePyVal::Int((23) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_set_of(__xlate_py_from_json(
                &(crate::core::general::miq::miq::__data_MIQ_FORMATS()),
            )),
            __XlatePyVal::Set(vec![
                __XlatePyVal::Str(("random").to_string()),
                __XlatePyVal::Str(("quote").to_string()),
                __XlatePyVal::Str(("manga").to_string()),
                __XlatePyVal::Str(("music").to_string()),
                __XlatePyVal::Str(("line").to_string()),
                __XlatePyVal::Str(("news").to_string()),
                __XlatePyVal::Str(("xpost").to_string()),
                __XlatePyVal::Str(("rpg").to_string()),
                __XlatePyVal::Str(("blueprint").to_string()),
                __XlatePyVal::Str(("pixel").to_string()),
                __XlatePyVal::Str(("card").to_string()),
                __XlatePyVal::Str(("neon").to_string()),
                __XlatePyVal::Str(("dark").to_string()),
                __XlatePyVal::Str(("pop").to_string()),
                __XlatePyVal::Str(("pastel").to_string()),
                __XlatePyVal::Str(("ticket").to_string()),
                __XlatePyVal::Str(("note").to_string()),
                __XlatePyVal::Str(("pair").to_string()),
                __XlatePyVal::Str(("luxury").to_string()),
                __XlatePyVal::Str(("tate").to_string()),
                __XlatePyVal::Str(("novel").to_string()),
                __XlatePyVal::Str(("glass").to_string()),
                __XlatePyVal::Str(("versus").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
        for (label, emoji) in crate::core::general::miq::miq::__data_MIQ_FORMATS()
            .as_object()
            .unwrap()
            .values()
            .cloned()
            .collect::<Vec<serde_json::Value>>()
        {
            todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
            todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        }
    }
}

pub struct MiqResolveFormatTest {
    pub __base: __XlateTestCase,
}
impl MiqResolveFormatTest {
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
                        "test_random_never_picks_line_or_random" => __xlate_catch(|| {
                            self.test_random_never_picks_line_or_random();
                        }),
                        "test_random_pool_composition" => __xlate_catch(|| {
                            self.test_random_pool_composition();
                        }),
                        "test_concrete_formats_pass_through" => __xlate_catch(|| {
                            self.test_concrete_formats_pass_through();
                        }),
                        "test_invalid_falls_back_to_quote" => __xlate_catch(|| {
                            self.test_invalid_falls_back_to_quote();
                        }),
                        "test_random_from_prefs_dict" => __xlate_catch(|| {
                            self.test_random_from_prefs_dict();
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
    pub fn test_random_never_picks_line_or_random(&mut self) {
        let mut seen = (0..300)
            .collect::<Vec<i64>>()
            .iter()
            .map(|_| crate::core::general::miq::miq::miq_resolve_format("random"))
            .collect::<std::collections::HashSet<_>>();
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (seen <= {
                    let __t = (crate::core::general::miq::miq::MIQ_RANDOM_POOL);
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
                        __t.16.clone(),
                        __t.17.clone(),
                        __t.18.clone(),
                    ]
                    .into_iter()
                }
                .copied()
                .collect::<std::collections::HashSet<_>>()),
            ),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
    }
    pub fn test_random_pool_composition(&mut self) {
        __xlate_assert_not_in(
            __XlatePyVal::Str(("line").to_string()),
            {
                let __pyt_1 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL);
                __XlatePyVal::Tuple(vec![
                    __XlatePyVal::Str((&__pyt_1.0).to_string()),
                    __XlatePyVal::Str((&__pyt_1.1).to_string()),
                    __XlatePyVal::Str((&__pyt_1.2).to_string()),
                    __XlatePyVal::Str((&__pyt_1.3).to_string()),
                    __XlatePyVal::Str((&__pyt_1.4).to_string()),
                    __XlatePyVal::Str((&__pyt_1.5).to_string()),
                    __XlatePyVal::Str((&__pyt_1.6).to_string()),
                    __XlatePyVal::Str((&__pyt_1.7).to_string()),
                    __XlatePyVal::Str((&__pyt_1.8).to_string()),
                    __XlatePyVal::Str((&__pyt_1.9).to_string()),
                    __XlatePyVal::Str((&__pyt_1.10).to_string()),
                    __XlatePyVal::Str((&__pyt_1.11).to_string()),
                    __XlatePyVal::Str((&__pyt_1.12).to_string()),
                    __XlatePyVal::Str((&__pyt_1.13).to_string()),
                    __XlatePyVal::Str((&__pyt_1.14).to_string()),
                    __XlatePyVal::Str((&__pyt_1.15).to_string()),
                    __XlatePyVal::Str((&__pyt_1.16).to_string()),
                    __XlatePyVal::Str((&__pyt_1.17).to_string()),
                    __XlatePyVal::Str((&__pyt_1.18).to_string()),
                ])
            },
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("pair").to_string()),
            {
                let __pyt_3 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL);
                __XlatePyVal::Tuple(vec![
                    __XlatePyVal::Str((&__pyt_3.0).to_string()),
                    __XlatePyVal::Str((&__pyt_3.1).to_string()),
                    __XlatePyVal::Str((&__pyt_3.2).to_string()),
                    __XlatePyVal::Str((&__pyt_3.3).to_string()),
                    __XlatePyVal::Str((&__pyt_3.4).to_string()),
                    __XlatePyVal::Str((&__pyt_3.5).to_string()),
                    __XlatePyVal::Str((&__pyt_3.6).to_string()),
                    __XlatePyVal::Str((&__pyt_3.7).to_string()),
                    __XlatePyVal::Str((&__pyt_3.8).to_string()),
                    __XlatePyVal::Str((&__pyt_3.9).to_string()),
                    __XlatePyVal::Str((&__pyt_3.10).to_string()),
                    __XlatePyVal::Str((&__pyt_3.11).to_string()),
                    __XlatePyVal::Str((&__pyt_3.12).to_string()),
                    __XlatePyVal::Str((&__pyt_3.13).to_string()),
                    __XlatePyVal::Str((&__pyt_3.14).to_string()),
                    __XlatePyVal::Str((&__pyt_3.15).to_string()),
                    __XlatePyVal::Str((&__pyt_3.16).to_string()),
                    __XlatePyVal::Str((&__pyt_3.17).to_string()),
                    __XlatePyVal::Str((&__pyt_3.18).to_string()),
                ])
            },
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("versus").to_string()),
            {
                let __pyt_5 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL);
                __XlatePyVal::Tuple(vec![
                    __XlatePyVal::Str((&__pyt_5.0).to_string()),
                    __XlatePyVal::Str((&__pyt_5.1).to_string()),
                    __XlatePyVal::Str((&__pyt_5.2).to_string()),
                    __XlatePyVal::Str((&__pyt_5.3).to_string()),
                    __XlatePyVal::Str((&__pyt_5.4).to_string()),
                    __XlatePyVal::Str((&__pyt_5.5).to_string()),
                    __XlatePyVal::Str((&__pyt_5.6).to_string()),
                    __XlatePyVal::Str((&__pyt_5.7).to_string()),
                    __XlatePyVal::Str((&__pyt_5.8).to_string()),
                    __XlatePyVal::Str((&__pyt_5.9).to_string()),
                    __XlatePyVal::Str((&__pyt_5.10).to_string()),
                    __XlatePyVal::Str((&__pyt_5.11).to_string()),
                    __XlatePyVal::Str((&__pyt_5.12).to_string()),
                    __XlatePyVal::Str((&__pyt_5.13).to_string()),
                    __XlatePyVal::Str((&__pyt_5.14).to_string()),
                    __XlatePyVal::Str((&__pyt_5.15).to_string()),
                    __XlatePyVal::Str((&__pyt_5.16).to_string()),
                    __XlatePyVal::Str((&__pyt_5.17).to_string()),
                    __XlatePyVal::Str((&__pyt_5.18).to_string()),
                ])
            },
            self.__base.long_message,
            None,
        );
        __xlate_assert_not_in(
            __XlatePyVal::Str(("random").to_string()),
            {
                let __pyt_7 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL);
                __XlatePyVal::Tuple(vec![
                    __XlatePyVal::Str((&__pyt_7.0).to_string()),
                    __XlatePyVal::Str((&__pyt_7.1).to_string()),
                    __XlatePyVal::Str((&__pyt_7.2).to_string()),
                    __XlatePyVal::Str((&__pyt_7.3).to_string()),
                    __XlatePyVal::Str((&__pyt_7.4).to_string()),
                    __XlatePyVal::Str((&__pyt_7.5).to_string()),
                    __XlatePyVal::Str((&__pyt_7.6).to_string()),
                    __XlatePyVal::Str((&__pyt_7.7).to_string()),
                    __XlatePyVal::Str((&__pyt_7.8).to_string()),
                    __XlatePyVal::Str((&__pyt_7.9).to_string()),
                    __XlatePyVal::Str((&__pyt_7.10).to_string()),
                    __XlatePyVal::Str((&__pyt_7.11).to_string()),
                    __XlatePyVal::Str((&__pyt_7.12).to_string()),
                    __XlatePyVal::Str((&__pyt_7.13).to_string()),
                    __XlatePyVal::Str((&__pyt_7.14).to_string()),
                    __XlatePyVal::Str((&__pyt_7.15).to_string()),
                    __XlatePyVal::Str((&__pyt_7.16).to_string()),
                    __XlatePyVal::Str((&__pyt_7.17).to_string()),
                    __XlatePyVal::Str((&__pyt_7.18).to_string()),
                ])
            },
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(
                ((crate::core::general::miq::miq::MIQ_RANDOM_POOL).len() as i64) as i128,
            ),
            __XlatePyVal::Int((19) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_set_of({
                let __pyt_9 = (crate::core::general::miq::miq::MIQ_RANDOM_POOL);
                __XlatePyVal::Tuple(vec![
                    __XlatePyVal::Str((&__pyt_9.0).to_string()),
                    __XlatePyVal::Str((&__pyt_9.1).to_string()),
                    __XlatePyVal::Str((&__pyt_9.2).to_string()),
                    __XlatePyVal::Str((&__pyt_9.3).to_string()),
                    __XlatePyVal::Str((&__pyt_9.4).to_string()),
                    __XlatePyVal::Str((&__pyt_9.5).to_string()),
                    __XlatePyVal::Str((&__pyt_9.6).to_string()),
                    __XlatePyVal::Str((&__pyt_9.7).to_string()),
                    __XlatePyVal::Str((&__pyt_9.8).to_string()),
                    __XlatePyVal::Str((&__pyt_9.9).to_string()),
                    __XlatePyVal::Str((&__pyt_9.10).to_string()),
                    __XlatePyVal::Str((&__pyt_9.11).to_string()),
                    __XlatePyVal::Str((&__pyt_9.12).to_string()),
                    __XlatePyVal::Str((&__pyt_9.13).to_string()),
                    __XlatePyVal::Str((&__pyt_9.14).to_string()),
                    __XlatePyVal::Str((&__pyt_9.15).to_string()),
                    __XlatePyVal::Str((&__pyt_9.16).to_string()),
                    __XlatePyVal::Str((&__pyt_9.17).to_string()),
                    __XlatePyVal::Str((&__pyt_9.18).to_string()),
                ])
            }),
            __XlatePyVal::Set(vec![
                __XlatePyVal::Str(("quote").to_string()),
                __XlatePyVal::Str(("manga").to_string()),
                __XlatePyVal::Str(("music").to_string()),
                __XlatePyVal::Str(("news").to_string()),
                __XlatePyVal::Str(("xpost").to_string()),
                __XlatePyVal::Str(("rpg").to_string()),
                __XlatePyVal::Str(("blueprint").to_string()),
                __XlatePyVal::Str(("pixel").to_string()),
                __XlatePyVal::Str(("card").to_string()),
                __XlatePyVal::Str(("neon").to_string()),
                __XlatePyVal::Str(("dark").to_string()),
                __XlatePyVal::Str(("pop").to_string()),
                __XlatePyVal::Str(("pastel").to_string()),
                __XlatePyVal::Str(("ticket").to_string()),
                __XlatePyVal::Str(("note").to_string()),
                __XlatePyVal::Str(("luxury").to_string()),
                __XlatePyVal::Str(("tate").to_string()),
                __XlatePyVal::Str(("novel").to_string()),
                __XlatePyVal::Str(("glass").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_concrete_formats_pass_through(&mut self) {
        for fmt in {
            let __t = ((
                "quote".to_string(),
                "manga".to_string(),
                "music".to_string(),
                "line".to_string(),
                "news".to_string(),
                "xpost".to_string(),
                "rpg".to_string(),
                "blueprint".to_string(),
                "pixel".to_string(),
                "card".to_string(),
                "neon".to_string(),
                "dark".to_string(),
                "pop".to_string(),
                "pastel".to_string(),
                "ticket".to_string(),
                "note".to_string(),
                "pair".to_string(),
                "luxury".to_string(),
                "tate".to_string(),
                "novel".to_string(),
                "glass".to_string(),
                "versus".to_string(),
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
                __t.16.clone(),
                __t.17.clone(),
                __t.18.clone(),
                __t.19.clone(),
                __t.20.clone(),
                __t.21.clone(),
            ]
            .into_iter()
        } {
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_invalid_falls_back_to_quote(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_random_from_prefs_dict(&mut self) {
        for _ in 0..50 {
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
        }
    }
}

pub struct MiqNewRendererTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqNewRendererTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            avatar: Vec::new(),
            font_path: None,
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
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_news_renderer" => __xlate_catch(|| {
                            self.test_news_renderer();
                        }),
                        "test_news_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_news_renderer_without_avatar();
                        }),
                        "test_xpost_renderer" => __xlate_catch(|| {
                            self.test_xpost_renderer();
                        }),
                        "test_xpost_renderer_is_deterministic" => __xlate_catch(|| {
                            self.test_xpost_renderer_is_deterministic();
                        }),
                        "test_rpg_renderer" => __xlate_catch(|| {
                            self.test_rpg_renderer();
                        }),
                        "test_rpg_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_rpg_renderer_without_avatar();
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
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn test_news_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_news_png(
            Some(self.avatar),
            "大きなニュースが入りました".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        let mut img = self._check_png(data);
        let mut raw = img.convert("RGB").tobytes();
        let mut red = bytes((208, 28, 38));
        __xlate_assert_true(__XlatePyVal::Bool(({ let __start = 0; let __stop = ((raw).len() as i64); let __step = 3; if __step == 0 { __xlate_raise("ValueError", "range() arg 3 must not be zero".to_string()); } let mut __v = Vec::new(); let mut __i = __start; while (__step > 0 && __i < __stop) || (__step < 0 && __i > __stop) { __v.push(__i); __i += __step; } __v }.iter().any(|i| todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported") == red))), self.__base.long_message, None);
    }
    pub fn test_news_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_news_png(
            { None },
            "アバターなし速報".to_string(),
            "名無し".to_string(),
            "noname".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_xpost_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_xpost_png(
            Some(self.avatar),
            "これはX投稿風の本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        self._check_png(data);
    }
    pub fn test_xpost_renderer_is_deterministic(&mut self) {
        let mut a = crate::core::general::miq::miq_styles::render_miq_xpost_png(
            Some(self.avatar),
            "同じ本文".to_string(),
            "名前".to_string(),
            "user".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        let mut b = crate::core::general::miq::miq_styles::render_miq_xpost_png(
            Some(self.avatar),
            "同じ本文".to_string(),
            "名前".to_string(),
            "user".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        __xlate_assert_eq(
            __XlatePyVal::Bytes((a).clone()),
            __XlatePyVal::Bytes((b).clone()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_rpg_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_rpg_png(
            Some(self.avatar),
            ("ぼうけんの しょを開いた").to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        self._check_png(data);
    }
    pub fn test_rpg_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_rpg_png(
            { None },
            "アバターなし".to_string(),
            "名無し".to_string(),
            "noname".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
}

pub struct MiqExtraRendererTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqExtraRendererTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            avatar: Vec::new(),
            font_path: None,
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
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_blueprint_renderer" => __xlate_catch(|| {
                            self.test_blueprint_renderer();
                        }),
                        "test_blueprint_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_blueprint_renderer_without_avatar();
                        }),
                        "test_pixel_renderer" => __xlate_catch(|| {
                            self.test_pixel_renderer();
                        }),
                        "test_pixel_renderer_is_deterministic" => __xlate_catch(|| {
                            self.test_pixel_renderer_is_deterministic();
                        }),
                        "test_card_renderer" => __xlate_catch(|| {
                            self.test_card_renderer();
                        }),
                        "test_card_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_card_renderer_without_avatar();
                        }),
                        "test_neon_renderer" => __xlate_catch(|| {
                            self.test_neon_renderer();
                        }),
                        "test_dark_renderer" => __xlate_catch(|| {
                            self.test_dark_renderer();
                        }),
                        "test_dark_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_dark_renderer_without_avatar();
                        }),
                        "test_pop_renderer" => __xlate_catch(|| {
                            self.test_pop_renderer();
                        }),
                        "test_pastel_renderer" => __xlate_catch(|| {
                            self.test_pastel_renderer();
                        }),
                        "test_ticket_renderer" => __xlate_catch(|| {
                            self.test_ticket_renderer();
                        }),
                        "test_ticket_renderer_is_deterministic" => __xlate_catch(|| {
                            self.test_ticket_renderer_is_deterministic();
                        }),
                        "test_note_renderer" => __xlate_catch(|| {
                            self.test_note_renderer();
                        }),
                        "test_note_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_note_renderer_without_avatar();
                        }),
                        "test_renderer_table_covers_all_single_formats" => __xlate_catch(|| {
                            self.test_renderer_table_covers_all_single_formats();
                        }),
                        "test_date_str_converts_to_jst" => __xlate_catch(|| {
                            self.test_date_str_converts_to_jst();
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
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn test_blueprint_renderer(&mut self) {
        let mut data = crate::core::general::miq::miq_styles::render_miq_blueprint_png(
            Some(self.avatar),
            "設計図風の本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
            Some("2026.11.05".to_string()),
        );
        let mut img = self._check_png(data);
        __xlate_assert_true(
            __XlatePyVal::Bool((_has_color(img, (27, 90, 190)))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_blueprint_renderer_without_avatar(&mut self) {
        self._check_png(
            crate::core::general::miq::miq_styles::render_miq_blueprint_png(
                { None },
                "アバターなし".to_string(),
                "名無し".to_string(),
                "noname".to_string(),
                (self.font_path).map(|__x| __str_of(&(__x))),
                { None },
            ),
        );
    }
    pub fn test_pixel_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_pixel_png(
            Some(self.avatar),
            "レトロな本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_pixel_renderer_is_deterministic(&mut self) {
        let mut a = crate::core::general::miq::miq_styles::render_miq_pixel_png(
            Some(self.avatar),
            "同じ本文".to_string(),
            "名前".to_string(),
            "user".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        let mut b = crate::core::general::miq::miq_styles::render_miq_pixel_png(
            Some(self.avatar),
            "同じ本文".to_string(),
            "名前".to_string(),
            "user".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
        __xlate_assert_eq(
            __XlatePyVal::Bytes((a).clone()),
            __XlatePyVal::Bytes((b).clone()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_card_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_card_png(
            Some(self.avatar),
            "トレカ風の本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
            Some("2026.11.05".to_string()),
        ));
    }
    pub fn test_card_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_card_png(
            { None },
            "アバターなし".to_string(),
            "名無し".to_string(),
            "noname".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
            { None },
        ));
    }
    pub fn test_neon_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_neon_png(
            Some(self.avatar),
            "ネオンな本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_dark_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_dark_png(
            Some(self.avatar),
            "ダークな本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_dark_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_dark_png(
            { None },
            "アバターなし".to_string(),
            "名無し".to_string(),
            "noname".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_pop_renderer(&mut self) {
        let mut img = self._check_png(crate::core::general::miq::miq_cards::render_miq_pop_png(
            Some(self.avatar),
            "ポップな本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
        __xlate_assert_true(
            __XlatePyVal::Bool((_has_color(img, (255, 208, 40)))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_pastel_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_pastel_png(
            Some(self.avatar),
            "パステルな本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_ticket_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_ticket_png(
            Some(self.avatar),
            "チケット風の本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
            Some("2026.11.05".to_string()),
        ));
    }
    pub fn test_ticket_renderer_is_deterministic(&mut self) {
        let mut a = crate::core::general::miq::miq_cards::render_miq_ticket_png(
            Some(self.avatar),
            "同じ本文".to_string(),
            "名前".to_string(),
            "user".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
            { None },
        );
        let mut b = crate::core::general::miq::miq_cards::render_miq_ticket_png(
            Some(self.avatar),
            "同じ本文".to_string(),
            "名前".to_string(),
            "user".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
            { None },
        );
        self._check_png(a);
        self._check_png(b);
    }
    pub fn test_note_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_note_png(
            Some(self.avatar),
            "ノート風の本文です".to_string(),
            "サンプル".to_string(),
            "sample".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_note_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_note_png(
            { None },
            "アバターなし".to_string(),
            "名無し".to_string(),
            "noname".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_renderer_table_covers_all_single_formats(&mut self) {
        __xlate_assert_eq(
            __xlate_py_set_of(__xlate_py_from_json(
                &(crate::core::general::miq::miq_line::__data__MIQ_FORMAT_RENDERERS()),
            )),
            __XlatePyVal::Set(
                (({
                    let __v = (crate::core::general::miq::miq::__data_MIQ_FORMATS());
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
                .cloned()
                .collect::<std::collections::HashSet<_>>())
                .difference(
                    &(std::collections::HashSet::from([
                        "random".to_string(),
                        "quote".to_string(),
                        "line".to_string(),
                        "pair".to_string(),
                        "versus".to_string(),
                    ])),
                )
                .cloned()
                .collect::<std::collections::HashSet<_>>())
                .iter()
                .map(|__pyv_11| __xlate_py_from_json((__pyv_11)))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_date_str_converts_to_jst(&mut self) {
        let mut dt = __XlateDatetime::new(2026, 11, 4, 15, 30, 0, 0, Some(__XlateTimezone::utc()));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

pub struct MiqMoreFormatsTest {
    pub __base: __XlateTestCase,
    pub avatar: Vec<u8>,
    pub font_path: Option<Value>,
}
impl MiqMoreFormatsTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            avatar: Vec::new(),
            font_path: None,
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
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "_pair_entry" => __xlate_catch(|| {
                            self._pair_entry(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_pair_renderer_two_entries" => __xlate_catch(|| {
                            self.test_pair_renderer_two_entries();
                        }),
                        "test_pair_renderer_single_entry" => __xlate_catch(|| {
                            self.test_pair_renderer_single_entry();
                        }),
                        "test_pair_renderer_uses_latest_two_of_chain" => __xlate_catch(|| {
                            self.test_pair_renderer_uses_latest_two_of_chain();
                        }),
                        "test_pair_renderer_empty_text_omits_bubble" => __xlate_catch(|| {
                            self.test_pair_renderer_empty_text_omits_bubble();
                        }),
                        "test_pair_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_pair_renderer_without_avatar();
                        }),
                        "test_versus_renderer_two_entries" => __xlate_catch(|| {
                            self.test_versus_renderer_two_entries();
                        }),
                        "test_versus_renderer_single_entry" => __xlate_catch(|| {
                            self.test_versus_renderer_single_entry();
                        }),
                        "test_versus_renderer_uses_latest_two_of_chain" => __xlate_catch(|| {
                            self.test_versus_renderer_uses_latest_two_of_chain();
                        }),
                        "test_versus_renderer_empty_text_omits_bubble" => __xlate_catch(|| {
                            self.test_versus_renderer_empty_text_omits_bubble();
                        }),
                        "test_versus_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_versus_renderer_without_avatar();
                        }),
                        "test_luxury_renderer" => __xlate_catch(|| {
                            self.test_luxury_renderer();
                        }),
                        "test_luxury_renderer_long_text" => __xlate_catch(|| {
                            self.test_luxury_renderer_long_text();
                        }),
                        "test_luxury_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_luxury_renderer_without_avatar();
                        }),
                        "test_tate_renderer" => __xlate_catch(|| {
                            self.test_tate_renderer();
                        }),
                        "test_tate_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_tate_renderer_without_avatar();
                        }),
                        "test_novel_renderer" => __xlate_catch(|| {
                            self.test_novel_renderer();
                        }),
                        "test_novel_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_novel_renderer_without_avatar();
                        }),
                        "test_glass_renderer" => __xlate_catch(|| {
                            self.test_glass_renderer();
                        }),
                        "test_glass_renderer_without_avatar" => __xlate_catch(|| {
                            self.test_glass_renderer_without_avatar();
                        }),
                        "test_glass_renderer_long_text" => __xlate_catch(|| {
                            self.test_glass_renderer_long_text();
                        }),
                        "test_vertical_columns_split_into_columns" => __xlate_catch(|| {
                            self.test_vertical_columns_split_into_columns();
                        }),
                        "test_vertical_columns_newline_breaks_column" => __xlate_catch(|| {
                            self.test_vertical_columns_newline_breaks_column();
                        }),
                        "test_fit_vertical_fits_width" => __xlate_catch(|| {
                            self.test_fit_vertical_fits_width();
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
        self.avatar = _avatar_bytes((200, 80, 120));
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn _pair_entry<__T0, __T1, __T2, __T3, __T4>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
        __arg4: __T4,
    ) {
        todo!("UNIMPLEMENTED: method `_pair_entry` has unannotated parameter `name`")
    }
    pub fn test_pair_renderer_two_entries(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "人間の作り方を教えて", 1, 39),
            self._pair_entry("いる科のCちゃん", "ciajo08", "おしえてあげよっか", 2, 40),
        ];
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_pair_renderer_single_entry(&mut self) {
        let mut entries = vec![self._pair_entry("ひとり", "solo", "単独モードの発言です", 1, 39)];
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_pair_renderer_uses_latest_two_of_chain(&mut self) {
        let mut entries = vec![
            self._pair_entry("A", "a", "古い発言", 1, 36),
            self._pair_entry("B", "b", "前の発言", 2, 37),
            self._pair_entry("A", "a", "対象の発言", 1, 38),
        ];
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_pair_renderer_empty_text_omits_bubble(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "", 1, 39),
            self._pair_entry("いる科のCちゃん", "ciajo08", "テキストあり", 2, 40),
        ];
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_pair_renderer_without_avatar(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "アバターなし", 1, 39),
            self._pair_entry("Cちゃん", "ciajo08", "こちらもなし", 2, 40),
        ];
        for entry in entries {
            entry["avatar_bytes"] = serde_json::to_value(&(())).unwrap();
        }
        self._check_png(crate::core::general::miq::miq_line::render_miq_pair_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_versus_renderer_two_entries(&mut self) {
        let mut entries = vec![
            self._pair_entry(
                "StudioYebisu",
                "studioyebisu_71733",
                "モテる漢は辛いンゴねぇ…",
                1,
                39,
            ),
            self._pair_entry("きのこの山", "fafrotski_es", "しっし どっかいけ", 2, 40),
        ];
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
        let mut px = img.convert("RGB");
        let (mut lr, mut _lg, mut lb) = px.getpixel((10, 660));
        todo!(
            "UNIMPLEMENTED: assertGreater: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertLess: argument type cannot be proven for assertion comparison");
        let (mut rr, mut _rg, mut rb) = px.getpixel((1190, 660));
        todo!(
            "UNIMPLEMENTED: assertGreater: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertLess: argument type cannot be proven for assertion comparison");
    }
    pub fn test_versus_renderer_single_entry(&mut self) {
        let mut entries = vec![self._pair_entry("ひとり", "solo", "単独モードの発言です", 1, 39)];
        self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_versus_renderer_uses_latest_two_of_chain(&mut self) {
        let mut entries = vec![
            self._pair_entry("A", "a", "古い発言", 1, 36),
            self._pair_entry("B", "b", "前の発言", 2, 37),
            self._pair_entry("A", "a", "対象の発言", 1, 38),
        ];
        self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_versus_renderer_empty_text_omits_bubble(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "", 1, 39),
            self._pair_entry("いる科のCちゃん", "ciajo08", "テキストあり", 2, 40),
        ];
        self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_versus_renderer_without_avatar(&mut self) {
        let mut entries = vec![
            self._pair_entry("あな", "anag2bgod", "アバターなし", 1, 39),
            self._pair_entry("Cちゃん", "ciajo08", "こちらもなし", 2, 40),
        ];
        for entry in entries {
            entry["avatar_bytes"] = serde_json::to_value(&(())).unwrap();
        }
        self._check_png(crate::core::general::miq::miq_line::render_miq_versus_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_luxury_renderer(&mut self) {
        let mut img = self._check_png(
            crate::core::general::miq::miq_styles::render_miq_luxury_png(
                Some(self.avatar),
                ("あっ イク あう").to_string(),
                "sahen".to_string(),
                "lln_hen".to_string(),
                (self.font_path).map(|__x| __str_of(&(__x))),
            ),
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((_has_color(img, (232, 201, 128)))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_luxury_renderer_long_text(&mut self) {
        self._check_png(
            crate::core::general::miq::miq_styles::render_miq_luxury_png(
                Some(self.avatar),
                ("長い文章も縦書きで収まるはずです。").repeat((6).max(0) as usize),
                "sahen".to_string(),
                "lln_hen".to_string(),
                (self.font_path).map(|__x| __str_of(&(__x))),
            ),
        );
    }
    pub fn test_luxury_renderer_without_avatar(&mut self) {
        self._check_png(
            crate::core::general::miq::miq_styles::render_miq_luxury_png(
                { None },
                "アバターなし".to_string(),
                "名無し".to_string(),
                "noname".to_string(),
                (self.font_path).map(|__x| __str_of(&(__x))),
            ),
        );
    }
    pub fn test_tate_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_tate_png(
            Some(self.avatar),
            "オイシマサヨシにもたまねこさんにも負けた".to_string(),
            "いる科のCちゃん".to_string(),
            "ciajo08".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_tate_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_tate_png(
            { None },
            "アバターなし".to_string(),
            "名無し".to_string(),
            "noname".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_novel_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_novel_png(Some(self.avatar), "ちいかわの世界で草むしり検定に落ち続けて、滑るのが得意、ということからフィギュアスケーターを志すも、オリンピック出場のかかった選手権でオイシマサヨシがトリプルアクセルを成功させてスタンディングオベーションが起きるって夢を見ました".to_string(), "いる科のCちゃん".to_string(), "ciajo08".to_string(), (self.font_path).map(|__x| __str_of(&(__x)))));
    }
    pub fn test_novel_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_styles::render_miq_novel_png(
            { None },
            "アバターなし".to_string(),
            "名無し".to_string(),
            "noname".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_glass_renderer(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_glass_png(
            Some(self.avatar),
            "イクぅぅぅ❤️❤️❤️❤️".to_string(),
            "sahen".to_string(),
            "karld114514".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_glass_renderer_without_avatar(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_glass_png(
            { None },
            "アバターなし".to_string(),
            "名無し".to_string(),
            "noname".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_glass_renderer_long_text(&mut self) {
        self._check_png(crate::core::general::miq::miq_cards::render_miq_glass_png(
            Some(self.avatar),
            ("長い本文でもカードの中に収まります。").repeat((8).max(0) as usize),
            "sahen".to_string(),
            "karld114514".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_vertical_columns_split_into_columns(&mut self) {
        let mut font = crate::core::general::miq::miq::_miq_load_font(
            (self.font_path).map(|__x| __str_of(&(__x))),
            40,
        );
        let mut text = "あいうえおかきくけこさしすせそたちつてと";
        let (mut columns, mut adv) = crate::core::general::miq::miq_styles::_miq_vertical_columns(
            text.to_string(),
            font,
            200,
        );
        __xlate_assert_cmp(
            __XlatePyVal::Int(((columns).len() as i64) as i128),
            __XlatePyVal::Int((2) as i128),
            "greater_equal",
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str(
                ((columns.into_iter().map(|col| col.join("")))
                    .collect::<Vec<_>>()
                    .join(""))
                .to_string(),
            ),
            __XlatePyVal::Str((text).to_string()),
            self.__base.long_message,
            None,
        );
        for col in columns {
            todo!("UNIMPLEMENTED: assertLessEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_vertical_columns_newline_breaks_column(&mut self) {
        let mut font = crate::core::general::miq::miq::_miq_load_font(
            (self.font_path).map(|__x| __str_of(&(__x))),
            40,
        );
        let (mut columns, mut _adv) = crate::core::general::miq::miq_styles::_miq_vertical_columns(
            "あっ\nイク\nあう".to_string(),
            font,
            1000,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (columns
                    .into_iter()
                    .map(|col| col.join(""))
                    .collect::<Vec<_>>())
                .iter()
                .map(|__pyv_13| __XlatePyVal::Str((__pyv_13).to_string()))
                .collect(),
            ),
            __XlatePyVal::List(vec![
                __XlatePyVal::Str(("あっ").to_string()),
                __XlatePyVal::Str(("イク").to_string()),
                __XlatePyVal::Str(("あう").to_string()),
            ]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_fit_vertical_fits_width(&mut self) {
        let (mut font, mut columns, mut adv_y, mut adv_x, mut _size) =
            crate::core::general::miq::miq_styles::_miq_fit_vertical(
                ("長い文章を縦書きにすると列が増えていきます").repeat((4).max(0) as usize),
                (self.font_path).map(|__x| __str_of(&(__x))),
                300,
                400,
                50,
                20,
            );
        todo!("UNIMPLEMENTED: assertLessEqual: argument type cannot be proven for assertion comparison");
    }
}

pub struct MiqHiddenVariationTest {
    pub __base: __XlateTestCase,
}
impl MiqHiddenVariationTest {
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
                        "test_ticket_palettes_are_weighted_with_standard_first" => {
                            __xlate_catch(|| {
                                self.test_ticket_palettes_are_weighted_with_standard_first();
                            })
                        }
                        "test_card_rarities_are_weighted_descending" => __xlate_catch(|| {
                            self.test_card_rarities_are_weighted_descending();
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
    pub fn test_ticket_palettes_are_weighted_with_standard_first(&mut self) {
        let mut weights = {
            let __t = (crate::core::general::miq::miq_cards::_MIQ_TICKET_PALETTES);
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
                __t.5.clone(),
            ]
            .into_iter()
        }
        .map(|p| (p).0)
        .collect::<Vec<_>>();
        __xlate_assert_cmp(
            __XlatePyVal::Int(
                ((crate::core::general::miq::miq_cards::_MIQ_TICKET_PALETTES).len() as i64) as i128,
            ),
            __XlatePyVal::Int((5) as i128),
            "greater_equal",
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((__xlate_index(&weights, 0 as i64)) as i128),
            __XlatePyVal::Int(
                (weights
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
                        __xlate_raise("ValueError", "max() arg is an empty sequence".to_string())
                    })) as i128,
            ),
            self.__base.long_message,
            None,
        );
        let mut rng = __XlateRandom::new_seeded(42);
        for _ in 0..50 {
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
        }
    }
    pub fn test_card_rarities_are_weighted_descending(&mut self) {
        let mut weights = {
            let __t = (crate::core::general::miq::miq_cards::_MIQ_CARD_RARITIES);
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
        }
        .map(|p| (p).0)
        .collect::<Vec<_>>();
        __xlate_assert_eq(
            __XlatePyVal::List(
                (weights)
                    .iter()
                    .map(|__pyv_15| __XlatePyVal::Int((*(__pyv_15)) as i128))
                    .collect(),
            ),
            __XlatePyVal::List(
                ({
                    let mut __v = weights.clone();
                    __v.sort();
                    if true {
                        __v.reverse();
                    }
                    __v
                })
                .iter()
                .map(|__pyv_17| __XlatePyVal::Int((*(__pyv_17)) as i128))
                .collect(),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_cmp(
            __XlatePyVal::Float(
                (__truediv(
                    (weights
                        .iter()
                        .cloned()
                        .reduce(|__a: i64, __b: i64| {
                            if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Less) {
                                __b
                            } else {
                                __a
                            }
                        })
                        .unwrap_or_else(|| {
                            __xlate_raise(
                                "ValueError",
                                "min() arg is an empty sequence".to_string(),
                            )
                        }) as f64),
                    (weights.iter().cloned().sum::<i64>() as f64),
                )),
            ),
            __XlatePyVal::Float((0.05)),
            "less_equal",
            self.__base.long_message,
            None,
        );
        for (_w, (lo, hi), mult, key) in {
            let __t = (crate::core::general::miq::miq_cards::_MIQ_CARD_RARITIES);
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
        } {
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
            todo!("UNIMPLEMENTED: assertLessEqual: argument type cannot be proven for assertion comparison");
            __xlate_assert_cmp(
                __XlatePyVal::Float((mult)),
                __XlatePyVal::Float((1.0)),
                "greater_equal",
                self.__base.long_message,
                None,
            );
        }
        let mut rng = __XlateRandom::new_seeded(1);
        for _ in 0..50 {
            todo!(
                "UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison"
            );
        }
    }
}

pub fn __data__AGO_DIR() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::path::PathBuf::from(g.__file__)
            .canonicalize()
            .unwrap_or_else(|_| std::path::PathBuf::from(g.__file__).to_path_buf())
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("assets")
            .join("miq_ago")
    })
}

pub struct MiqAgoOverlayTest {
    pub __base: __XlateTestCase,
    pub font_path: Option<Value>,
    pub base: Vec<u8>,
}
impl MiqAgoOverlayTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            font_path: None,
            base: Vec::new(),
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
                        "test_assets_are_five_transparent_pngs" => __xlate_catch(|| {
                            self.test_assets_are_five_transparent_pngs();
                        }),
                        "test_force_overlay_changes_image" => __xlate_catch(|| {
                            self.test_force_overlay_changes_image();
                        }),
                        "test_no_hit_returns_input_unchanged" => __xlate_catch(|| {
                            self.test_no_hit_returns_input_unchanged();
                        }),
                        "test_rare_rate_is_two_percent" => __xlate_catch(|| {
                            self.test_rare_rate_is_two_percent();
                        }),
                        "test_hit_ratio_roughly_matches_rate" => __xlate_catch(|| {
                            self.test_hit_ratio_roughly_matches_rate();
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
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
        {
            let __v = ();
            *crate::core::general::miq::miq_line::__global__MIQ_AGO_CACHE()
                .lock()
                .unwrap() = __v;
        }
        self.base = crate::core::general::miq::miq_cards::render_miq_dark_png(
            Some(_avatar_bytes((200, 80, 120))),
            "テスト本文".to_string(),
            "名前".to_string(),
            "user".to_string(),
            (self.font_path).map(|__x| __str_of(&(__x))),
        );
    }
    pub fn test_assets_are_five_transparent_pngs(&mut self) {
        todo!("UNIMPLEMENTED: decorator `@_needs_ago_assets` on method `test_assets_are_five_transparent_pngs` is unsupported (mock patching is not modelled)")
    }
    pub fn test_force_overlay_changes_image(&mut self) {
        todo!("UNIMPLEMENTED: decorator `@_needs_ago_assets` on method `test_force_overlay_changes_image` is unsupported (mock patching is not modelled)")
    }
    pub fn test_no_hit_returns_input_unchanged(&mut self) {
        #[derive(Clone, Debug)]
        pub struct _MissRng {}
        impl _MissRng {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub fn random(&self) -> f64 {
                0.99
            }
            // UNIMPLEMENTED: function `choice` has unannotated parameter(s): seq (tests/test_miq_formats.py:625:12)
            // UNIMPLEMENTED: function `uniform` has unannotated parameter(s): a, b (tests/test_miq_formats.py:628:12)
        }
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_rare_rate_is_two_percent(&mut self) {
        __xlate_assert_eq(
            __XlatePyVal::Float((crate::core::general::miq::miq_line::MIQ_AGO_RARE_RATE)),
            __XlatePyVal::Float((0.02)),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_hit_ratio_roughly_matches_rate(&mut self) {
        todo!("UNIMPLEMENTED: decorator `@_needs_ago_assets` on method `test_hit_ratio_roughly_matches_rate` is unsupported (mock patching is not modelled)")
    }
}

pub fn _solid_bytes(color: (i64, i64, i64), size: (i64, i64)) -> Vec<u8> {
    let mut img = todo!("UNIMPLEMENTED: PIL Image.new is unsupported (color shape not proven)");
    let mut buf = __XlateBytesIO::new(Vec::new());
    {
        let __pil_png = (img).png_bytes();
        (buf).write(&__pil_png);
    };
    buf.getvalue()
}

// UNIMPLEMENTED: function `_has_color` has unannotated parameter(s): img (tests/test_miq_formats.py:671:0)

pub struct MiqLineMediaTest {
    pub __base: __XlateTestCase,
    pub font_path: Option<Value>,
}
impl MiqLineMediaTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            font_path: None,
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
                        "_check_png" => __xlate_catch(|| {
                            self._check_png(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_image_only_entry_renders" => __xlate_catch(|| {
                            self.test_image_only_entry_renders();
                        }),
                        "test_custom_emoji_segment_renders_inline" => __xlate_catch(|| {
                            self.test_custom_emoji_segment_renders_inline();
                        }),
                        "test_sticker_entry_renders_without_bubble" => __xlate_catch(|| {
                            self.test_sticker_entry_renders_without_bubble();
                        }),
                        "test_mixed_conversation_with_media" => __xlate_catch(|| {
                            self.test_mixed_conversation_with_media();
                        }),
                        "test_unicode_emoji_text_renders" => __xlate_catch(|| {
                            self.test_unicode_emoji_text_renders();
                        }),
                        "test_split_segments_with_and_without_image" => __xlate_catch(|| {
                            self.test_split_segments_with_and_without_image();
                        }),
                        "test_sticker_renderable" => __xlate_catch(|| {
                            self.test_sticker_renderable();
                        }),
                        "test_has_media_detection" => __xlate_catch(|| {
                            self.test_has_media_detection();
                        }),
                        "test_unicode_emoji_probe" => __xlate_catch(|| {
                            self.test_unicode_emoji_probe();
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
        self.font_path = (_font_path()).map(|__v| serde_json::to_value(&(__v)).unwrap());
    }
    pub fn _check_png<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_check_png` has unannotated parameter `data`")
    }
    pub fn test_image_only_entry_renders(&mut self) {
        let mut color = (255, 0, 128);
        let mut entry = _entry("写真家", "", 1, 39, ());
        entry["images"] = serde_json::to_value(&(vec![_solid_bytes(color, (120, 90))])).unwrap();
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(
            vec![entry],
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
        __xlate_assert_true(
            __XlatePyVal::Bool((_has_color(img, color))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_custom_emoji_segment_renders_inline(&mut self) {
        let mut color = (10, 200, 90);
        let mut entry = _entry("絵文字", "", 1, 39, ());
        entry["segments"] = serde_json::to_value(
            &(vec![
                serde_json::Value::Object(
                    vec![
                        (
                            ("type").to_string(),
                            serde_json::to_value(&("text")).unwrap(),
                        ),
                        (
                            ("text").to_string(),
                            serde_json::to_value(&("すごい")).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
                serde_json::Value::Object(
                    vec![
                        (
                            ("type").to_string(),
                            serde_json::to_value(&("emoji")).unwrap(),
                        ),
                        (
                            ("name").to_string(),
                            serde_json::to_value(&("party")).unwrap(),
                        ),
                        (
                            ("image").to_string(),
                            serde_json::to_value(&(_solid_bytes(color, (64, 64)))).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ),
                serde_json::Value::Object(
                    vec![
                        (
                            ("type").to_string(),
                            serde_json::to_value(&("text")).unwrap(),
                        ),
                        (("text").to_string(), serde_json::to_value(&("！")).unwrap()),
                    ]
                    .into_iter()
                    .collect(),
                ),
            ]),
        )
        .unwrap();
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(
            vec![entry],
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
        __xlate_assert_true(
            __XlatePyVal::Bool((_has_color(img, color))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_sticker_entry_renders_without_bubble(&mut self) {
        let mut color = (255, 140, 0);
        let mut entry = _entry("スタンプ", "", 1, 39, ());
        entry["stickers"] = serde_json::to_value(&(vec![_solid_bytes(color, (160, 160))])).unwrap();
        let mut img = self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(
            vec![entry],
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
        __xlate_assert_true(
            __XlatePyVal::Bool((_has_color(img, color))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_mixed_conversation_with_media(&mut self) {
        let mut entries = vec![
            _entry("相手", "写真送るね", 1, 36, ()),
            todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust"),
            todo!("UNIMPLEMENTED: dict unpacking (`{{**d}}`) is unsupported in Rust"),
            _entry("自分", "ありがとう！", 2, 39, ()),
        ];
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(
            entries,
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_unicode_emoji_text_renders(&mut self) {
        let mut entry = _entry("絵文字", "テスト😀です🎉", 1, 39, ());
        self._check_png(crate::core::general::miq::miq_line::render_miq_line_png(
            vec![entry],
            (self.font_path).map(|__x| __str_of(&(__x))),
        ));
    }
    pub fn test_split_segments_with_and_without_image(&mut self) {
        let mut raw = "前<:party:123>後<a:live:456>";
        let mut segs = crate::core::general::miq::miq_line::_miq_line_split_segments(
            raw.to_string(),
            HashMap::from([(
                123,
                vec![105u8, 109u8, 103u8, 98u8, 121u8, 116u8, 101u8, 115u8],
            )]),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_sticker_renderable(&mut self) {
        // UNIMPLEMENTED: class _S: field `format_type` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:737:8)
        __xlate_assert_true(
            __XlatePyVal::Bool((crate::core::general::miq::miq::_miq_sticker_renderable(_S(1)))),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((crate::core::general::miq::miq::_miq_sticker_renderable(_S(2)))),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool((crate::core::general::miq::miq::_miq_sticker_renderable(_S(4)))),
            self.__base.long_message,
            None,
        );
        __xlate_assert_false(
            __XlatePyVal::Bool((crate::core::general::miq::miq::_miq_sticker_renderable(_S(3)))),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_has_media_detection(&mut self) {
        // UNIMPLEMENTED: class _Att: field `content_type` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:747:8)
        // UNIMPLEMENTED: class _Msg: field `attachments` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:752:8)
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_unicode_emoji_probe(&mut self) {
        __xlate_assert_in(
            __XlatePyVal::Bool(
                (crate::core::general::miq::miq_line::_miq_unicode_emoji_supported()),
            ),
            __XlatePyVal::Tuple(vec![
                __XlatePyVal::Bool((true)),
                __XlatePyVal::Bool((false)),
            ]),
            self.__base.long_message,
            None,
        );
    }
}

#[derive(Debug)]
pub struct _FakeAuthor {
    pub id: Option<Value>,
    pub display_name: String,
    pub name: String,
}
impl _FakeAuthor {
    pub fn new(user_id: Value) -> Self {
        let mut __this = Self {
            id: None,
            display_name: String::new(),
            name: String::new(),
        };
        __this.id = Some(user_id);
        __this.display_name = format!("user{}", __str_of(&user_id));
        __this.name = format!("user{}", __str_of(&user_id));
        __this
    }
}

#[derive(Debug)]
pub struct _FakeReference {
    pub message_id: Option<Value>,
    pub resolved: Option<Value>,
    pub channel_id: Option<Value>,
}
impl _FakeReference {
    pub fn new(message_id: Value, resolved: Value, channel_id: Value) -> Self {
        let mut __this = Self {
            message_id: None,
            resolved: None,
            channel_id: None,
        };
        __this.message_id = Some(message_id);
        __this.resolved = Some(resolved);
        __this.channel_id = Some(channel_id);
        __this
    }
}

#[derive(Debug)]
pub struct _FakeMessage {
    pub id: Option<Value>,
    pub content: String,
    pub clean_content: String,
    pub author: _FakeAuthor,
    pub reference: Option<Value>,
    pub channel: Option<Value>,
    pub created_at: __XlateDatetime,
}
impl _FakeMessage {
    pub fn new(message_id: Value, text: String, reference: Value) -> Self {
        let mut __this = Self {
            id: None,
            content: String::new(),
            clean_content: String::new(),
            author: _FakeAuthor::new(serde_json::Value::Null),
            reference: None,
            channel: None,
            created_at: __XlateDatetime::from_timestamp(0.0, None),
        };
        __this.id = Some(message_id);
        __this.content = text;
        __this.clean_content = text;
        __this.author = _FakeAuthor::new(message_id);
        __this.reference = Some(reference);
        __this.channel = None;
        __this.created_at =
            __XlateDatetime::new(2026, 11, 5, 3, 39, 0, 0, Some(__XlateTimezone::utc()));
        __this
    }
}

pub struct MiqLineChainTest {
    pub __base: __XlateTestCase,
}
impl MiqLineChainTest {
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
                        "_build_chain" => __xlate_catch(|| {
                            self._build_chain(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_chain_is_capped_at_four_and_chronological" => __xlate_catch(|| {
                            self.test_chain_is_capped_at_four_and_chronological();
                        }),
                        "test_chain_single_message_without_reference" => __xlate_catch(|| {
                            self.test_chain_single_message_without_reference();
                        }),
                        "test_chain_full_when_short" => __xlate_catch(|| {
                            self.test_chain_full_when_short();
                        }),
                        "test_chain_cycle_does_not_loop" => __xlate_catch(|| {
                            self.test_chain_cycle_does_not_loop();
                        }),
                        "test_chain_unresolved_reference_stops_quietly" => __xlate_catch(|| {
                            self.test_chain_unresolved_reference_stops_quietly();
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
    pub fn _build_chain<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_build_chain` has unannotated parameter `count`")
    }
    pub fn test_chain_is_capped_at_four_and_chronological(&mut self) {
        let mut msgs = self._build_chain(6);
        let mut chain =
            __xlate_block_on(crate::core::general::miq::miq_line::miq_collect_line_chain(
                __xlate_index(&msgs, -1 as i64),
                4,
                (),
            ));
        __xlate_assert_eq(
            __XlatePyVal::Int(((chain).len() as i64) as i128),
            __XlatePyVal::Int((crate::core::general::miq::miq::MIQ_LINE_MAX_MESSAGES) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int((crate::core::general::miq::miq::MIQ_LINE_MAX_MESSAGES) as i128),
            __XlatePyVal::Int((4) as i128),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_single_message_without_reference(&mut self) {
        let mut msg = _FakeMessage::new(
            serde_json::to_value(&(1)).unwrap(),
            "msg".to_string(),
            serde_json::Value::Null,
        );
        let mut chain = __xlate_block_on(
            crate::core::general::miq::miq_line::miq_collect_line_chain(msg, 4, ()),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_full_when_short(&mut self) {
        let mut msgs = self._build_chain(3);
        let mut chain =
            __xlate_block_on(crate::core::general::miq::miq_line::miq_collect_line_chain(
                __xlate_index(&msgs, -1 as i64),
                4,
                (),
            ));
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_cycle_does_not_loop(&mut self) {
        let mut a = _FakeMessage::new(
            serde_json::to_value(&(1)).unwrap(),
            "a".to_string(),
            serde_json::Value::Null,
        );
        let mut b = _FakeMessage::new(
            serde_json::to_value(&(2)).unwrap(),
            "b".to_string(),
            serde_json::Value::Null,
        );
        a.reference = Some(
            serde_json::to_value(
                &(_FakeReference::new(
                    serde_json::to_value(&(2)).unwrap(),
                    serde_json::to_value(&(b)).unwrap(),
                    serde_json::Value::Null,
                )),
            )
            .unwrap(),
        );
        b.reference = Some(
            serde_json::to_value(
                &(_FakeReference::new(
                    serde_json::to_value(&(1)).unwrap(),
                    serde_json::to_value(&(a)).unwrap(),
                    serde_json::Value::Null,
                )),
            )
            .unwrap(),
        );
        let mut chain = __xlate_block_on(
            crate::core::general::miq::miq_line::miq_collect_line_chain(a, 4, ()),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_unresolved_reference_stops_quietly(&mut self) {
        #[derive(Clone, Debug)]
        pub struct _Channel {}
        impl _Channel {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            // UNIMPLEMENTED: function `fetch_message` has unannotated parameter(s): message_id (tests/test_miq_formats.py:829:12)
        }
        #[derive(Clone, Debug)]
        pub struct _Resp {}
        impl _Resp {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub const status: i64 = 404;
            pub const reason: &'static str = "Not Found";
        }
        let mut msg = _FakeMessage::new(
            serde_json::to_value(&(5)).unwrap(),
            "top".to_string(),
            serde_json::Value::Null,
        );
        msg.reference = Some(
            serde_json::to_value(
                &(_FakeReference::new(
                    serde_json::to_value(&(4)).unwrap(),
                    serde_json::Value::Null,
                    serde_json::Value::Null,
                )),
            )
            .unwrap(),
        );
        msg.channel = Some(serde_json::to_value(&(_Channel())).unwrap());
        let mut chain = __xlate_block_on(
            crate::core::general::miq::miq_line::miq_collect_line_chain(msg, 4, ()),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

// UNIMPLEMENTED: from unittest import mock is unsupported (tests/test_miq_formats.py:845:0)

// project import `core.general.miq.miq` resolved via crate::

// project import `core.general.miq.miq_line` resolved via crate::

// project import `core.general.miq.miq_styles` resolved via crate::

pub struct MiqFontPathRegressionTest {
    pub __base: __XlateTestCase,
}
impl MiqFontPathRegressionTest {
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
                        "test_asset_fonts_dir_is_bundled_dir" => __xlate_catch(|| {
                            self.test_asset_fonts_dir_is_bundled_dir();
                        }),
                        "test_repo_font_points_at_existing_file" => __xlate_catch(|| {
                            self.test_repo_font_points_at_existing_file();
                        }),
                        "test_special_font_path_finds_bundled_dela" => __xlate_catch(|| {
                            self.test_special_font_path_finds_bundled_dela();
                        }),
                        "test_emoji_font_path_prefers_bundled" => __xlate_catch(|| {
                            self.test_emoji_font_path_prefers_bundled();
                        }),
                        "test_ago_dir_resolves_under_repo_assets" => __xlate_catch(|| {
                            self.test_ago_dir_resolves_under_repo_assets();
                        }),
                        "test_miq_file_default_is_repo_data_dir" => __xlate_catch(|| {
                            self.test_miq_file_default_is_repo_data_dir();
                        }),
                        "test_read_file_falls_back_to_stray" => __xlate_catch(|| {
                            self.test_read_file_falls_back_to_stray();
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
    pub fn test_asset_fonts_dir_is_bundled_dir(&mut self) {
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (crate::core::general::miq::miq::__data__MIQ_ASSET_FONTS().is_dir()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (crate::core::general::miq::miq::__data__MIQ_ASSET_FONTS()
                    .join("DelaGothicOne-Regular.ttf")
                    .is_file()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Path(
                (crate::core::general::miq::miq::__data__MIQ_ASSET_FONTS())
                    .display()
                    .to_string(),
            ),
            __XlatePyVal::Path(
                (std::path::PathBuf::from(ROOT).join("assets").join("fonts"))
                    .display()
                    .to_string(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_repo_font_points_at_existing_file(&mut self) {
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (std::path::PathBuf::from(crate::core::general::miq::miq::__data__MIQ_REPO_FONT())
                    .is_file()),
            ),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Path(
                (std::path::PathBuf::from(crate::core::general::miq::miq::__data__MIQ_REPO_FONT()))
                    .display()
                    .to_string(),
            ),
            __XlatePyVal::Path(
                (std::path::PathBuf::from(ROOT).join("font.ttf"))
                    .display()
                    .to_string(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_special_font_path_finds_bundled_dela(&mut self) {
        let mut found = crate::core::general::miq::miq_styles::_miq_special_font_path(vec![
            "DelaGothicOne".to_string(),
        ]);
        {
            let __v = match &(found) {
                Some(__pyv_20) => __XlatePyVal::Str((__pyv_20).to_string()),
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
        __xlate_assert_true(
            __XlatePyVal::Bool((std::path::PathBuf::from(found).is_file())),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (crate::core::general::miq::miq::_font_covers_japanese((found).unwrap())),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_emoji_font_path_prefers_bundled(&mut self) {
        let mut orig = crate::core::general::miq::miq::__global__MIQ_EMOJI_PATH_CACHE()
            .lock()
            .unwrap()
            .clone();
        {
            let __v = ();
            *crate::core::general::miq::miq::__global__MIQ_EMOJI_PATH_CACHE()
                .lock()
                .unwrap() = __v;
        }
        let mut found: Option<String> = None;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_22: Option<()> = None;
            let mut __try_pend_23: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_21 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    found = crate::core::general::miq::miq::_miq_emoji_font_path();
                    None
                }));
            match __try_res_21 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_22 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    __try_pend_23 = Some(__payload);
                }
            }
            {
                let __v = orig;
                *crate::core::general::miq::miq::__global__MIQ_EMOJI_PATH_CACHE()
                    .lock()
                    .unwrap() = __v;
            }
            if let Some(__p) = __try_pend_23 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_22 {
                return;
            }
        }
        __xlate_assert_eq(
            match &(found) {
                Some(__pyv_25) => __XlatePyVal::Str((__pyv_25).to_string()),
                None => __XlatePyVal::Null,
            },
            __XlatePyVal::Str(
                (std::path::PathBuf::from(ROOT)
                    .join("assets")
                    .join("fonts")
                    .join("NotoColorEmoji.ttf")
                    .to_string_lossy()
                    .into_owned())
                .to_string(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_ago_dir_resolves_under_repo_assets(&mut self) {
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        if _miq_line_mod._MIQ_AGO_DIR.is_dir() {
            __xlate_assert_eq(
                __XlatePyVal::Int(
                    ((_miq_line_mod
                        ._MIQ_AGO_DIR
                        .glob("ago_*.png")
                        .into_iter()
                        .collect::<Vec<_>>())
                    .len() as i64) as i128,
                ),
                __XlatePyVal::Int((5) as i128),
                self.__base.long_message,
                None,
            );
        }
    }
    pub fn test_miq_file_default_is_repo_data_dir(&mut self) {
        if (std::env::var(&"MIQ_DATA_PATH").ok())
            .as_ref()
            .is_some_and(|__x| !__x.is_empty())
        {
            __xlate_skip(format!("{}", "MIQ_DATA_PATH 指定時は既定パスの対象外"));
        }
        __xlate_assert_eq(
            __XlatePyVal::Path((_miq_mod.MIQ_FILE).display().to_string()),
            __XlatePyVal::Path(
                (std::path::PathBuf::from(ROOT).join("data").join("miq.json"))
                    .display()
                    .to_string(),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_read_file_falls_back_to_stray(&mut self) {
        let __td_26 = __XlateTempDir::new(None, None, None, false, true);
        let tmp = __td_26.name();
        let mut main = std::path::PathBuf::from(tmp).join("miq.json");
        let mut stray = std::path::PathBuf::from(tmp).join("stray.json");
        {
            let __s = &serde_json::to_string(&serde_json::Value::Object(
                vec![(
                    ("users").to_string(),
                    (serde_json::Value::Object(
                        vec![(
                            ("42").to_string(),
                            (serde_json::Value::Object(
                                vec![(
                                    ("format").to_string(),
                                    serde_json::to_value(&("pop")).unwrap(),
                                )]
                                .into_iter()
                                .collect(),
                            ))
                            .clone(),
                        )]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                )]
                .into_iter()
                .collect(),
            ))
            .unwrap();
            std::fs::write(&stray, __s).unwrap();
            __s.chars().count() as i64
        };
        // UNIMPLEMENTED: `with` context manager is unsupported (tests/test_miq_formats.py:901:12)
        __td_26.exit();
    }
}

pub struct MiqBundledOnlyRenderTest {
    pub __base: __XlateTestCase,
    pub _orig_defs: Option<Value>,
    pub _orig_symbols: Option<Value>,
}
impl MiqBundledOnlyRenderTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _orig_defs: None,
            _orig_symbols: None,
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
                        "_restore" => __xlate_catch(|| {
                            self._restore();
                        }),
                        "_dark_pixels" => __xlate_catch(|| {
                            self._dark_pixels(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_available_fonts_are_bundled_and_cover_japanese" => {
                            __xlate_catch(|| {
                                self.test_available_fonts_are_bundled_and_cover_japanese();
                            })
                        }
                        "test_unit_chain_covers_japanese_text" => __xlate_catch(|| {
                            self.test_unit_chain_covers_japanese_text();
                        }),
                        "test_pop_renders_body_and_name" => __xlate_catch(|| {
                            self.test_pop_renders_body_and_name();
                        }),
                        "test_quote_renders_japanese" => __xlate_catch(|| {
                            self.test_quote_renders_japanese();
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
        self._orig_defs = Some(serde_json::to_value(&(_miq_mod._MIQ_FONT_DEFS)).unwrap());
        self._orig_symbols = Some(
            serde_json::to_value(&(crate::core::general::miq::miq::_MIQ_SYMBOL_PATHS)).unwrap(),
        );
        let mut root = std::path::PathBuf::from(ROOT);
        // UNIMPLEMENTED: function `_bundled` has unannotated parameter(s): paths (tests/test_miq_formats.py:924:8)
        _miq_mod._MIQ_FONT_DEFS = self
            ._orig_defs
            .into_iter()
            .filter_map(|__comp_item| {
                let (key, label, paths) = __comp_item.clone();
                Some((key, label, _bundled(paths)))
            })
            .into_iter()
            .collect::<Vec<_>>();
        _miq_mod._MIQ_SYMBOL_PATHS = ();
        {
            let __v = ();
            *crate::core::general::miq::miq::__global__MIQ_FONTS_CACHE()
                .lock()
                .unwrap() = __v;
        }
        self.__base
            .cleanups
            .push(__XlateCleanup::Named("_restore".to_string()));
    }
    pub fn _restore(&mut self) {
        _miq_mod._MIQ_FONT_DEFS = self._orig_defs;
        _miq_mod._MIQ_SYMBOL_PATHS = self._orig_symbols;
        {
            let __v = ();
            *crate::core::general::miq::miq::__global__MIQ_FONTS_CACHE()
                .lock()
                .unwrap() = __v;
        }
    }
    pub fn _dark_pixels<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_dark_pixels` has unannotated parameter `img`")
    }
    pub fn test_available_fonts_are_bundled_and_cover_japanese(&mut self) {
        let mut fonts = crate::core::general::miq::miq::_miq_available_fonts();
        __xlate_assert_true(
            __XlatePyVal::List(
                (fonts)
                    .iter()
                    .map(|__pyv_30| {
                        let __pyt_31 = (__pyv_30);
                        __XlatePyVal::Tuple(vec![
                            __XlatePyVal::Str((&__pyt_31.0).to_string()),
                            __XlatePyVal::Str((&__pyt_31.1).to_string()),
                            match (&__pyt_31.2) {
                                Some(__pyv_32) => __XlatePyVal::Str((__pyv_32).to_string()),
                                None => __XlatePyVal::Null,
                            },
                        ])
                    })
                    .collect(),
            ),
            self.__base.long_message,
            None,
        );
        for (_key, _label, path) in fonts {
            if (path).as_ref().is_some_and(|__x| !__x.is_empty()) {
                todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
            }
        }
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (crate::core::general::miq::miq::_font_covers_japanese(
                    ((__xlate_index(&fonts, 0 as i64)).2).unwrap(),
                )),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_unit_chain_covers_japanese_text(&mut self) {
        let mut font_path = (__xlate_index(
            &crate::core::general::miq::miq::_miq_available_fonts(),
            0 as i64,
        ))
        .2;
        let mut chain = crate::core::general::miq::miq::_miq_fallback_fonts(font_path, 40);
        let mut emoji_path = crate::core::general::miq::miq::_miq_emoji_font_path();
        for unit in
            crate::core::general::miq::miq::_miq_split_units("アミノともうします".to_string())
        {
            let (mut kind, mut _font) =
                crate::core::general::miq::miq::_miq_unit_font(unit, chain, emoji_path);
            todo!("UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison");
        }
    }
    pub fn test_pop_renders_body_and_name(&mut self) {
        let mut font_path = (__xlate_index(
            &crate::core::general::miq::miq::_miq_available_fonts(),
            0 as i64,
        ))
        .2;
        let mut data = crate::core::general::miq::miq_cards::render_miq_pop_png(
            Some(_avatar_bytes((200, 80, 120))),
            "アミノともうします".to_string(),
            "アミノ".to_string(),
            "amino".to_string(),
            font_path,
        );
        let mut img = todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)").convert("RGB");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_cmp(
            __XlatePyVal::Int((self._dark_pixels(img, (60, 110, 760, 590))) as i128),
            __XlatePyVal::Int((300) as i128),
            "greater",
            self.__base.long_message,
            None,
        );
        __xlate_assert_cmp(
            __XlatePyVal::Int((self._dark_pixels(img, (860, 428, 1128, 476))) as i128),
            __XlatePyVal::Int((50) as i128),
            "greater",
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __XlatePyVal::Bool(
                (crate::core::general::miq::miq::_font_covers_japanese((font_path).unwrap())),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_quote_renders_japanese(&mut self) {
        let mut font_path = (__xlate_index(
            &crate::core::general::miq::miq::_miq_available_fonts(),
            0 as i64,
        ))
        .2;
        let mut data = crate::core::general::miq::miq::render_miq_png(
            Some(_avatar_bytes((200, 80, 120))),
            "アミノともうします".to_string(),
            "アミノ".to_string(),
            "amino".to_string(),
            HashMap::from([(
                "font_path".to_string(),
                serde_json::to_value(&((font_path).unwrap())).unwrap(),
            )]),
        );
        let mut img = todo!("UNIMPLEMENTED: PIL Image.open is unsupported (image decoding (PNG/JPEG/GIF) is not proven pixel-identical)");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
}

// import types (SimpleNamespace mapped)

// UNIMPLEMENTED: class _FakeCogForRegen: inheritance from g.MiqMixin is not supported in v1 (tests/test_miq_formats.py:986:0)

pub struct MiqRegenerateDispatchTest {
    pub __base: __XlateTestCase,
    pub _orig_file: PathBuf,
    pub _orig_data: Option<Value>,
    pub _tmp: __XlateTempDir,
    pub cog: _FakeCogForRegen,
}
impl MiqRegenerateDispatchTest {
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            _orig_file: std::path::PathBuf::new(),
            _orig_data: None,
            _tmp: __XlateTempDir::new(None, None, None, true, true),
            cog: _FakeCogForRegen::new(),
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
                        "_target" => __xlate_catch(|| {
                            self._target(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "_regen" => __xlate_catch(|| {
                            self._regen(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "test_single_format_dispatches_to_build_file" => __xlate_catch(|| {
                            self.test_single_format_dispatches_to_build_file();
                        }),
                        "test_line_dispatches_to_chain_builder" => __xlate_catch(|| {
                            self.test_line_dispatches_to_chain_builder();
                        }),
                        "test_pair_dispatches_to_chain_builder" => __xlate_catch(|| {
                            self.test_pair_dispatches_to_chain_builder();
                        }),
                        "test_versus_dispatches_to_chain_builder" => __xlate_catch(|| {
                            self.test_versus_dispatches_to_chain_builder();
                        }),
                        "test_random_resolves_into_pool_each_time" => __xlate_catch(|| {
                            self.test_random_resolves_into_pool_each_time();
                        }),
                        "test_regenerate_rereads_requester_prefs" => __xlate_catch(|| {
                            self.test_regenerate_rereads_requester_prefs();
                        }),
                        "test_refusing_author_blocks_regeneration" => __xlate_catch(|| {
                            self.test_refusing_author_blocks_regeneration();
                        }),
                        "test_own_message_allowed_even_when_refusing" => __xlate_catch(|| {
                            self.test_own_message_allowed_even_when_refusing();
                        }),
                        "test_chain_refusal_blocks_regeneration" => __xlate_catch(|| {
                            self.test_chain_refusal_blocks_regeneration();
                        }),
                        "test_textless_target_rejected_for_single_format" => __xlate_catch(|| {
                            self.test_textless_target_rejected_for_single_format();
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
        self._orig_file = _miq_mod.MIQ_FILE;
        self._orig_data = crate::core::general::miq::miq::__global__MIQ_DATA()
            .lock()
            .unwrap()
            .clone();
        self._tmp = __XlateTempDir::new(None, None, None, false, true);
        _miq_mod.MIQ_FILE = std::path::PathBuf::from(self._tmp.name()).join("miq.json");
        {
            let __v = ();
            *crate::core::general::miq::miq::__global__MIQ_DATA()
                .lock()
                .unwrap() = __v;
        }
        self.cog = _FakeCogForRegen::new();
    }
    pub fn tearDown(&mut self) {
        _miq_mod.MIQ_FILE = self._orig_file;
        {
            let __v = self._orig_data;
            *crate::core::general::miq::miq::__global__MIQ_DATA()
                .lock()
                .unwrap() = __v;
        }
        self._tmp.cleanup();
    }
    pub fn _target(&mut self, author_id: i64, text: String) -> _FakeMessage {
        _FakeMessage::new(
            serde_json::to_value(&(author_id)).unwrap(),
            text,
            serde_json::Value::Null,
        )
    }
    pub fn _regen<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_regen` has unannotated parameter `target`")
    }
    pub fn test_single_format_dispatches_to_build_file(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(
            self._target(42, "引用したい本文です".to_string()),
            999,
            "manga",
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_line_dispatches_to_chain_builder(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(
            self._target(42, "引用したい本文です".to_string()),
            999,
            "line",
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_pair_dispatches_to_chain_builder(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(
            self._target(42, "引用したい本文です".to_string()),
            999,
            "pair",
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_versus_dispatches_to_chain_builder(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(
            self._target(42, "引用したい本文です".to_string()),
            999,
            "versus",
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_random_resolves_into_pool_each_time(&mut self) {
        let (mut file, mut resolved, mut error) = self._regen(
            self._target(42, "引用したい本文です".to_string()),
            999,
            "random",
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIn: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_regenerate_rereads_requester_prefs(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(999);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:1072:8)
        __xlate_block_on(crate::core::general::miq::miq::miq_save_prefs(999, prefs));
        let (mut file, mut resolved, mut error) = self._regen(
            self._target(42, "引用したい本文です".to_string()),
            999,
            "manga",
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Str(
                (__xlate_str_index(
                    &__xlate_str_index(&__xlate_index(&self.cog.calls, 0 as i64), 1 as i64),
                    "font" as i64,
                ))
                .to_string(),
            ),
            __XlatePyVal::Str(("gothic").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str(
                (__xlate_str_index(
                    &__xlate_str_index(&__xlate_index(&self.cog.calls, 0 as i64), 1 as i64),
                    "format" as i64,
                ))
                .to_string(),
            ),
            __XlatePyVal::Str(("manga").to_string()),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_refusing_author_blocks_regeneration(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(42);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:1081:8)
        __xlate_block_on(crate::core::general::miq::miq::miq_save_prefs(42, prefs));
        let (mut file, mut resolved, mut error) = self._regen(
            self._target(42, "引用したい本文です".to_string()),
            999,
            "manga",
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.cog.calls)
                    .iter()
                    .map(|__pyv_34| __XlatePyVal::Str((__pyv_34).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_own_message_allowed_even_when_refusing(&mut self) {
        let mut prefs = crate::core::general::miq::miq::miq_get_prefs(42);
        // UNIMPLEMENTED: assignment target is unsupported (tests/test_miq_formats.py:1090:8)
        __xlate_block_on(crate::core::general::miq::miq::miq_save_prefs(42, prefs));
        let (mut file, mut resolved, mut error) = self._regen(
            self._target(42, "引用したい本文です".to_string()),
            42,
            "manga",
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_chain_refusal_blocks_regeneration(&mut self) {
        self.cog.line_refused = true;
        let (mut file, mut resolved, mut error) = self._regen(
            self._target(42, "引用したい本文です".to_string()),
            999,
            "line",
        );
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_textless_target_rejected_for_single_format(&mut self) {
        let (mut file, mut resolved, mut error) =
            self._regen(self._target(42, "".to_string()), 999, "manga");
        todo!(
            "UNIMPLEMENTED: assertIsNone: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertIsNotNone: argument type cannot be proven for assertion comparison");
        __xlate_assert_eq(
            __XlatePyVal::List(
                (self.cog.calls)
                    .iter()
                    .map(|__pyv_36| __XlatePyVal::Str((__pyv_36).to_string()))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
    }
}

#[derive(Debug)]
pub struct _FakeViewMessage {
    pub edits: Vec<HashMap<String, Value>>,
    pub delete_calls: i64,
}
impl _FakeViewMessage {
    pub fn new() -> Self {
        let mut __this = Self {
            edits: Vec::new(),
            delete_calls: 0i64,
        };
        __this.edits = vec![];
        __this.delete_calls = 0;
        __this
    }
    pub async fn edit(&mut self, kwargs: HashMap<String, Value>) {
        self.edits.push(kwargs.clone());
    }
    pub async fn delete(&mut self) {
        self.delete_calls += 1;
    }
}

#[derive(Debug)]
pub struct _FakeInteractionResponse {
    pub messages: Vec<Value>,
    pub deferred: bool,
}
impl _FakeInteractionResponse {
    pub fn new() -> Self {
        let mut __this = Self {
            messages: Vec::new(),
            deferred: false,
        };
        __this.messages = vec![];
        __this.deferred = false;
        __this
    }
    pub async fn send_message<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `send_message` has unannotated parameter `content`")
    }
    pub async fn defer(&mut self, kwargs: HashMap<String, Value>) {
        self.deferred = true;
    }
}

#[derive(Debug)]
pub struct _FakeInteractionFollowup {
    pub messages: Vec<Value>,
}
impl _FakeInteractionFollowup {
    pub fn new() -> Self {
        let mut __this = Self {
            messages: Vec::new(),
        };
        __this.messages = vec![];
        __this
    }
    pub async fn send<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `send` has unannotated parameter `content`")
    }
}

// UNIMPLEMENTED: class _FakeInteraction: field `message` has no usable type annotation (from the __init__ parameter) (tests/test_miq_formats.py:1142:0)

#[derive(Debug)]
pub struct _FakeChannel {
    pub _target: Option<Value>,
    pub _error: Option<Value>,
}
impl _FakeChannel {
    pub fn new(target: Value, error: Value) -> Self {
        let mut __this = Self {
            _target: None,
            _error: None,
        };
        __this._target = Some(target);
        __this._error = Some(error);
        __this
    }
    pub async fn fetch_message<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `fetch_message` has unannotated parameter `message_id`")
    }
}

#[derive(Debug)]
pub struct _FakeBotForOutput {
    pub _channel: Option<Value>,
}
impl _FakeBotForOutput {
    pub fn new(channel: Value) -> Self {
        let mut __this = Self { _channel: None };
        __this._channel = Some(channel);
        __this
    }
    pub fn get_channel<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `get_channel` has unannotated parameter `channel_id`")
    }
}

#[derive(Debug)]
pub struct _FakeCogForOutputView {
    pub bot: _FakeBotForOutput,
    pub regen_result: Option<Value>,
    pub regen_calls: Vec<Value>,
}
impl _FakeCogForOutputView {
    pub fn new(channel: Value, regen_result: Value) -> Self {
        let mut __this = Self {
            bot: _FakeBotForOutput::new(serde_json::Value::Null),
            regen_result: None,
            regen_calls: Vec::new(),
        };
        __this.bot = _FakeBotForOutput::new(channel);
        __this.regen_result = Some(
            serde_json::to_value(
                &(if regen_result.is_some() {
                    regen_result
                } else {
                    (__XlateObject::new(), "neon".to_string(), ())
                }),
            )
            .unwrap(),
        );
        __this.regen_calls = vec![];
        __this
    }
    pub async fn _miq_regenerate_file<__T0, __T1, __T2, __T3>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
    ) {
        todo!("UNIMPLEMENTED: method `_miq_regenerate_file` has unannotated parameter `target`")
    }
}

pub struct MiqOutputViewTest {
    pub __base: __XlateTestCase,
}
impl MiqOutputViewTest {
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
                        "_view" => __xlate_catch(|| {
                            self._view(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "_select_of" => __xlate_catch(|| {
                            self._select_of(todo!("UNIMPLEMENTED: cleanup method argument"));
                        }),
                        "test_can_manage_helper" => __xlate_catch(|| {
                            self.test_can_manage_helper();
                        }),
                        "test_select_options_cover_all_formats_within_limit" => {
                            __xlate_catch(|| {
                                self.test_select_options_cover_all_formats_within_limit();
                            })
                        }
                        "test_delete_by_requester" => __xlate_catch(|| {
                            self.test_delete_by_requester();
                        }),
                        "test_delete_by_target_author" => __xlate_catch(|| {
                            self.test_delete_by_target_author();
                        }),
                        "test_delete_denied_for_third_party" => __xlate_catch(|| {
                            self.test_delete_denied_for_third_party();
                        }),
                        "test_format_change_edits_message_with_new_file" => __xlate_catch(|| {
                            self.test_format_change_edits_message_with_new_file();
                        }),
                        "test_format_change_failure_keeps_message" => __xlate_catch(|| {
                            self.test_format_change_failure_keeps_message();
                        }),
                        "test_format_change_missing_target_keeps_message" => __xlate_catch(|| {
                            self.test_format_change_missing_target_keeps_message();
                        }),
                        "test_format_change_denied_for_third_party" => __xlate_catch(|| {
                            self.test_format_change_denied_for_third_party();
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
    pub fn _view<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `_view` has unannotated parameter `cog`")
    }
    pub fn _select_of<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_select_of` has unannotated parameter `view`")
    }
    pub fn test_can_manage_helper(&mut self) {
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
        todo!("UNIMPLEMENTED: assertTrue: argument type cannot be proven for assertion comparison");
        todo!(
            "UNIMPLEMENTED: assertFalse: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_select_options_cover_all_formats_within_limit(&mut self) {
        let mut view = self._view((), serde_json::Value::Object(vec![].into_iter().collect()));
        let mut select = self._select_of(view);
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((select.options).len() as i64) as i128),
            __XlatePyVal::Int((23) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_cmp(
            __XlatePyVal::Int(((select.options).len() as i64) as i128),
            __XlatePyVal::Int((25) as i128),
            "less_equal",
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_delete_by_requester(&mut self) {
        let mut view = self._view((), serde_json::Value::Object(vec![].into_iter().collect()));
        let mut msg = _FakeViewMessage::new();
        __xlate_block_on(view.handle_delete(_FakeInteraction::new(100, msg)));
        __xlate_assert_eq(
            __XlatePyVal::Int((msg.delete_calls) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_delete_by_target_author(&mut self) {
        let mut view = self._view((), serde_json::Value::Object(vec![].into_iter().collect()));
        let mut msg = _FakeViewMessage::new();
        __xlate_block_on(view.handle_delete(_FakeInteraction::new(200, msg)));
        __xlate_assert_eq(
            __XlatePyVal::Int((msg.delete_calls) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_delete_denied_for_third_party(&mut self) {
        let mut view = self._view((), serde_json::Value::Object(vec![].into_iter().collect()));
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(300, msg);
        __xlate_block_on(view.handle_delete(inter));
        __xlate_assert_eq(
            __XlatePyVal::Int((msg.delete_calls) as i128),
            __XlatePyVal::Int((0) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((inter.response.messages).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __xlate_py_from_json(
                (__get(
                    &(__xlate_index(&inter.response.messages, 0 as i64))
                        .get((1) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                    "ephemeral",
                )),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_format_change_edits_message_with_new_file(&mut self) {
        let mut sentinel = __XlateObject::new();
        let mut cog = _FakeCogForOutputView::new(
            serde_json::to_value(
                &(_FakeChannel::new(
                    serde_json::to_value(
                        &(_FakeMessage::new(
                            serde_json::to_value(&(200)).unwrap(),
                            "本文です".to_string(),
                            serde_json::Value::Null,
                        )),
                    )
                    .unwrap(),
                    serde_json::Value::Null,
                )),
            )
            .unwrap(),
            serde_json::to_value(
                &((sentinel, serde_json::Value::String(("neon").to_string()), {
                    let _ = (());
                    serde_json::Value::Null
                })),
            )
            .unwrap(),
        );
        let mut view = self._view(cog, serde_json::Value::Object(vec![].into_iter().collect()));
        let mut msg = _FakeViewMessage::new();
        __xlate_block_on(view.handle_format(_FakeInteraction::new(200, msg), "neon".to_string()));
        __xlate_assert_eq(
            __XlatePyVal::Int(((cog.regen_calls).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((__xlate_index(&cog.regen_calls, 0 as i64))
                    .get((1) as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone()),
            ),
            __XlatePyVal::Int((100) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &((__xlate_index(&cog.regen_calls, 0 as i64))
                    .get((2) as usize)
                    .unwrap_or_else(|| {
                        __xlate_raise("IndexError", "list index out of range".to_string())
                    })
                    .clone()),
            ),
            __XlatePyVal::Str(("neon").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((msg.edits).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __xlate_py_from_json(
                &(__xlate_index(&msg.edits, 0 as i64)
                    .get("attachments")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "attachments")))
                    .clone()),
            ),
            __XlatePyVal::List(vec![__XlatePyVal::Repr(
                format!("{:?}", (sentinel)),
                "object".to_string(),
            )]),
            self.__base.long_message,
            None,
        );
        todo!("UNIMPLEMENTED: assertIs: argument type cannot be proven for assertion comparison");
        __xlate_assert_eq(
            __XlatePyVal::Str((view.current_format).to_string()),
            __XlatePyVal::Str(("neon").to_string()),
            self.__base.long_message,
            None,
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_format_change_failure_keeps_message(&mut self) {
        let mut cog = _FakeCogForOutputView::new(
            serde_json::to_value(
                &(_FakeChannel::new(
                    serde_json::to_value(
                        &(_FakeMessage::new(
                            serde_json::to_value(&(200)).unwrap(),
                            "本文です".to_string(),
                            serde_json::Value::Null,
                        )),
                    )
                    .unwrap(),
                    serde_json::Value::Null,
                )),
            )
            .unwrap(),
            serde_json::to_value(
                &((
                    {
                        let _ = (());
                        serde_json::Value::Null
                    },
                    {
                        let _ = (());
                        serde_json::Value::Null
                    },
                    serde_json::Value::String(("作れませんでした理由").to_string()),
                )),
            )
            .unwrap(),
        );
        let mut view = self._view(cog, serde_json::Value::Object(vec![].into_iter().collect()));
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(100, msg);
        __xlate_block_on(view.handle_format(inter, "neon".to_string()));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (msg.edits)
                    .iter()
                    .map(|__pyv_40| {
                        __XlatePyVal::Dict(
                            (__pyv_40)
                                .iter()
                                .map(|(__pyk_41, __pyv_42)| {
                                    (
                                        __XlatePyVal::Str((__pyk_41).to_string()),
                                        __xlate_py_from_json((__pyv_42)),
                                    )
                                })
                                .collect(),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Str((view.current_format).to_string()),
            __XlatePyVal::Str(("quote").to_string()),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((inter.followup.messages).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __xlate_py_from_json(
                (__get(
                    &(__xlate_index(&inter.followup.messages, 0 as i64))
                        .get((1) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                    "ephemeral",
                )),
            ),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_format_change_missing_target_keeps_message(&mut self) {
        #[derive(Clone, Debug)]
        pub struct _Resp {}
        impl _Resp {
            pub fn __xlate_placeholder() -> Self {
                Self {}
            }
            pub const status: i64 = 404;
            pub const reason: &'static str = "Not Found";
        }
        let mut error = g.discord.NotFound();
        let mut cog = _FakeCogForOutputView::new(
            serde_json::to_value(
                &(_FakeChannel::new(
                    serde_json::Value::Null,
                    serde_json::to_value(&(error)).unwrap(),
                )),
            )
            .unwrap(),
            serde_json::Value::Null,
        );
        let mut view = self._view(cog, serde_json::Value::Object(vec![].into_iter().collect()));
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(100, msg);
        __xlate_block_on(view.handle_format(inter, "neon".to_string()));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (cog.regen_calls)
                    .iter()
                    .map(|__pyv_44| __xlate_py_from_json((__pyv_44)))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (msg.edits)
                    .iter()
                    .map(|__pyv_48| {
                        __XlatePyVal::Dict(
                            (__pyv_48)
                                .iter()
                                .map(|(__pyk_49, __pyv_50)| {
                                    (
                                        __XlatePyVal::Str((__pyk_49).to_string()),
                                        __xlate_py_from_json((__pyv_50)),
                                    )
                                })
                                .collect(),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::Int(((inter.followup.messages).len() as i64) as i128),
            __XlatePyVal::Int((1) as i128),
            self.__base.long_message,
            None,
        );
    }
    pub fn test_format_change_denied_for_third_party(&mut self) {
        let mut cog = _FakeCogForOutputView::new(
            serde_json::to_value(
                &(_FakeChannel::new(
                    serde_json::to_value(
                        &(_FakeMessage::new(
                            serde_json::to_value(&(200)).unwrap(),
                            "本文です".to_string(),
                            serde_json::Value::Null,
                        )),
                    )
                    .unwrap(),
                    serde_json::Value::Null,
                )),
            )
            .unwrap(),
            serde_json::Value::Null,
        );
        let mut view = self._view(cog, serde_json::Value::Object(vec![].into_iter().collect()));
        let mut msg = _FakeViewMessage::new();
        let mut inter = _FakeInteraction::new(300, msg);
        __xlate_block_on(view.handle_format(inter, "neon".to_string()));
        __xlate_assert_eq(
            __XlatePyVal::List(
                (cog.regen_calls)
                    .iter()
                    .map(|__pyv_52| __xlate_py_from_json((__pyv_52)))
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_eq(
            __XlatePyVal::List(
                (msg.edits)
                    .iter()
                    .map(|__pyv_56| {
                        __XlatePyVal::Dict(
                            (__pyv_56)
                                .iter()
                                .map(|(__pyk_57, __pyv_58)| {
                                    (
                                        __XlatePyVal::Str((__pyk_57).to_string()),
                                        __xlate_py_from_json((__pyv_58)),
                                    )
                                })
                                .collect(),
                        )
                    })
                    .collect(),
            ),
            __XlatePyVal::List(vec![]),
            self.__base.long_message,
            None,
        );
        __xlate_assert_true(
            __xlate_py_from_json(
                (__get(
                    &(__xlate_index(&inter.response.messages, 0 as i64))
                        .get((1) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone(),
                    "ephemeral",
                )),
            ),
            self.__base.long_message,
            None,
        );
    }
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ROOT = std::path::Path::new(
            &std::path::Path::new(&__xlate_abspath(&std::path::PathBuf::from(file!())))
                .parent()
                .map(|__s| __s.to_string_lossy().into_owned())
                .unwrap_or_default(),
        )
        .parent()
        .map(|__s| __s.to_string_lossy().into_owned())
        .unwrap_or_default();
        if !Vec::<String>::new().contains(&(ROOT)) {
            {
                let _ = 0;
                let _ = ROOT;
            };
        }
        let mut _AGO_PRESENT = __data__AGO_DIR().is_dir()
            && ((__xlate_glob(&__data__AGO_DIR(), &"ago_*.png", false)
                .iter()
                .cloned()
                .collect::<Vec<_>>())
            .len() as i64)
                == 5;
        let mut _needs_ago_assets = todo!("UNIMPLEMENTED: unittest.skipUnless() is unsupported");
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_miq_formats",
                    &[
                        (
                            "MiqRendererTest",
                            &[
                                "test_line_renderer_dataclass_entry",
                                "test_line_renderer_four_entries",
                                "test_line_renderer_long_conversation_fits",
                                "test_line_renderer_single",
                                "test_line_renderer_two_authors_has_green_bubble",
                                "test_manga_renderer",
                                "test_manga_renderer_without_avatar",
                                "test_music_renderer",
                                "test_music_renderer_is_deterministic",
                            ],
                        ),
                        (
                            "MiqFormatPrefsTest",
                            &[
                                "test_default_format_is_random",
                                "test_each_format_roundtrips",
                                "test_format_roundtrip",
                                "test_formats_constant",
                                "test_invalid_format_falls_back_to_default",
                                "test_render_options_include_format",
                            ],
                        ),
                        (
                            "MiqResolveFormatTest",
                            &[
                                "test_concrete_formats_pass_through",
                                "test_invalid_falls_back_to_quote",
                                "test_random_from_prefs_dict",
                                "test_random_never_picks_line_or_random",
                                "test_random_pool_composition",
                            ],
                        ),
                        (
                            "MiqNewRendererTest",
                            &[
                                "test_news_renderer",
                                "test_news_renderer_without_avatar",
                                "test_rpg_renderer",
                                "test_rpg_renderer_without_avatar",
                                "test_xpost_renderer",
                                "test_xpost_renderer_is_deterministic",
                            ],
                        ),
                        (
                            "MiqExtraRendererTest",
                            &[
                                "test_blueprint_renderer",
                                "test_blueprint_renderer_without_avatar",
                                "test_card_renderer",
                                "test_card_renderer_without_avatar",
                                "test_dark_renderer",
                                "test_dark_renderer_without_avatar",
                                "test_date_str_converts_to_jst",
                                "test_neon_renderer",
                                "test_note_renderer",
                                "test_note_renderer_without_avatar",
                                "test_pastel_renderer",
                                "test_pixel_renderer",
                                "test_pixel_renderer_is_deterministic",
                                "test_pop_renderer",
                                "test_renderer_table_covers_all_single_formats",
                                "test_ticket_renderer",
                                "test_ticket_renderer_is_deterministic",
                            ],
                        ),
                        (
                            "MiqMoreFormatsTest",
                            &[
                                "test_fit_vertical_fits_width",
                                "test_glass_renderer",
                                "test_glass_renderer_long_text",
                                "test_glass_renderer_without_avatar",
                                "test_luxury_renderer",
                                "test_luxury_renderer_long_text",
                                "test_luxury_renderer_without_avatar",
                                "test_novel_renderer",
                                "test_novel_renderer_without_avatar",
                                "test_pair_renderer_empty_text_omits_bubble",
                                "test_pair_renderer_single_entry",
                                "test_pair_renderer_two_entries",
                                "test_pair_renderer_uses_latest_two_of_chain",
                                "test_pair_renderer_without_avatar",
                                "test_tate_renderer",
                                "test_tate_renderer_without_avatar",
                                "test_versus_renderer_empty_text_omits_bubble",
                                "test_versus_renderer_single_entry",
                                "test_versus_renderer_two_entries",
                                "test_versus_renderer_uses_latest_two_of_chain",
                                "test_versus_renderer_without_avatar",
                                "test_vertical_columns_newline_breaks_column",
                                "test_vertical_columns_split_into_columns",
                            ],
                        ),
                        (
                            "MiqHiddenVariationTest",
                            &[
                                "test_card_rarities_are_weighted_descending",
                                "test_ticket_palettes_are_weighted_with_standard_first",
                            ],
                        ),
                        (
                            "MiqAgoOverlayTest",
                            &[
                                "test_assets_are_five_transparent_pngs",
                                "test_force_overlay_changes_image",
                                "test_hit_ratio_roughly_matches_rate",
                                "test_no_hit_returns_input_unchanged",
                                "test_rare_rate_is_two_percent",
                            ],
                        ),
                        (
                            "MiqLineMediaTest",
                            &[
                                "test_custom_emoji_segment_renders_inline",
                                "test_has_media_detection",
                                "test_image_only_entry_renders",
                                "test_mixed_conversation_with_media",
                                "test_split_segments_with_and_without_image",
                                "test_sticker_entry_renders_without_bubble",
                                "test_sticker_renderable",
                                "test_unicode_emoji_probe",
                                "test_unicode_emoji_text_renders",
                            ],
                        ),
                        (
                            "MiqLineChainTest",
                            &[
                                "test_chain_cycle_does_not_loop",
                                "test_chain_full_when_short",
                                "test_chain_is_capped_at_four_and_chronological",
                                "test_chain_single_message_without_reference",
                                "test_chain_unresolved_reference_stops_quietly",
                            ],
                        ),
                        (
                            "MiqFontPathRegressionTest",
                            &[
                                "test_ago_dir_resolves_under_repo_assets",
                                "test_asset_fonts_dir_is_bundled_dir",
                                "test_emoji_font_path_prefers_bundled",
                                "test_miq_file_default_is_repo_data_dir",
                                "test_read_file_falls_back_to_stray",
                                "test_repo_font_points_at_existing_file",
                                "test_special_font_path_finds_bundled_dela",
                            ],
                        ),
                        (
                            "MiqBundledOnlyRenderTest",
                            &[
                                "test_available_fonts_are_bundled_and_cover_japanese",
                                "test_pop_renders_body_and_name",
                                "test_quote_renders_japanese",
                                "test_unit_chain_covers_japanese_text",
                            ],
                        ),
                        (
                            "MiqRegenerateDispatchTest",
                            &[
                                "test_chain_refusal_blocks_regeneration",
                                "test_line_dispatches_to_chain_builder",
                                "test_own_message_allowed_even_when_refusing",
                                "test_pair_dispatches_to_chain_builder",
                                "test_random_resolves_into_pool_each_time",
                                "test_refusing_author_blocks_regeneration",
                                "test_regenerate_rereads_requester_prefs",
                                "test_single_format_dispatches_to_build_file",
                                "test_textless_target_rejected_for_single_format",
                                "test_versus_dispatches_to_chain_builder",
                            ],
                        ),
                        (
                            "MiqOutputViewTest",
                            &[
                                "test_can_manage_helper",
                                "test_delete_by_requester",
                                "test_delete_by_target_author",
                                "test_delete_denied_for_third_party",
                                "test_format_change_denied_for_third_party",
                                "test_format_change_edits_message_with_new_file",
                                "test_format_change_failure_keeps_message",
                                "test_format_change_missing_target_keeps_message",
                                "test_select_options_cover_all_formats_within_limit",
                            ],
                        ),
                    ],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_miq_formats");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_assets_are_five_transparent_pngs",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_force_overlay_changes_image",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_hit_ratio_roughly_matches_rate",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_no_hit_returns_input_unchanged",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqAgoOverlayTest",
                "test_rare_rate_is_two_percent",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_assets_are_five_transparent_pngs",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_assets_are_five_transparent_pngs (tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_assets_are_five_transparent_pngs (tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs)", "tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs".to_string();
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
                                __ut_case.test_assets_are_five_transparent_pngs();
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
                        __ut_result.finish_test("test_assets_are_five_transparent_pngs (tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs)", "tests.test_miq_formats.MiqAgoOverlayTest.test_assets_are_five_transparent_pngs", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_force_overlay_changes_image",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_force_overlay_changes_image (tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_force_overlay_changes_image (tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image)", "tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image".to_string();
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
                                __ut_case.test_force_overlay_changes_image();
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
                        __ut_result.finish_test("test_force_overlay_changes_image (tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image)", "tests.test_miq_formats.MiqAgoOverlayTest.test_force_overlay_changes_image", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_hit_ratio_roughly_matches_rate",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_hit_ratio_roughly_matches_rate (tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_hit_ratio_roughly_matches_rate (tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate)", "tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate".to_string();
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
                                __ut_case.test_hit_ratio_roughly_matches_rate();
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
                        __ut_result.finish_test("test_hit_ratio_roughly_matches_rate (tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate)", "tests.test_miq_formats.MiqAgoOverlayTest.test_hit_ratio_roughly_matches_rate", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_no_hit_returns_input_unchanged",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_no_hit_returns_input_unchanged (tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_no_hit_returns_input_unchanged (tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged)", "tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged".to_string();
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
                                __ut_case.test_no_hit_returns_input_unchanged();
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
                        __ut_result.finish_test("test_no_hit_returns_input_unchanged (tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged)", "tests.test_miq_formats.MiqAgoOverlayTest.test_no_hit_returns_input_unchanged", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqAgoOverlayTest",
                        "test_rare_rate_is_two_percent",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rare_rate_is_two_percent (tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rare_rate_is_two_percent (tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent)", "tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqAgoOverlayTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent".to_string();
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
                                __ut_case.test_rare_rate_is_two_percent();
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
                        __ut_result.finish_test("test_rare_rate_is_two_percent (tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent)", "tests.test_miq_formats.MiqAgoOverlayTest.test_rare_rate_is_two_percent", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqBundledOnlyRenderTest",
                "test_available_fonts_are_bundled_and_cover_japanese",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqBundledOnlyRenderTest",
                "test_pop_renders_body_and_name",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqBundledOnlyRenderTest",
                "test_quote_renders_japanese",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqBundledOnlyRenderTest",
                "test_unit_chain_covers_japanese_text",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqBundledOnlyRenderTest",
                        "test_available_fonts_are_bundled_and_cover_japanese",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_available_fonts_are_bundled_and_cover_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_available_fonts_are_bundled_and_cover_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqBundledOnlyRenderTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese".to_string();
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
                                __ut_case.test_available_fonts_are_bundled_and_cover_japanese();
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
                        __ut_result.finish_test("test_available_fonts_are_bundled_and_cover_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_available_fonts_are_bundled_and_cover_japanese", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqBundledOnlyRenderTest",
                        "test_pop_renders_body_and_name",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pop_renders_body_and_name (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pop_renders_body_and_name (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqBundledOnlyRenderTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name".to_string();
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
                                __ut_case.test_pop_renders_body_and_name();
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
                        __ut_result.finish_test("test_pop_renders_body_and_name (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_pop_renders_body_and_name", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqBundledOnlyRenderTest",
                        "test_quote_renders_japanese",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_quote_renders_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_quote_renders_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqBundledOnlyRenderTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese".to_string();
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
                                __ut_case.test_quote_renders_japanese();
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
                        __ut_result.finish_test("test_quote_renders_japanese (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_quote_renders_japanese", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqBundledOnlyRenderTest",
                        "test_unit_chain_covers_japanese_text",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unit_chain_covers_japanese_text (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unit_chain_covers_japanese_text (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqBundledOnlyRenderTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text".to_string();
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
                                __ut_case.test_unit_chain_covers_japanese_text();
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
                        __ut_result.finish_test("test_unit_chain_covers_japanese_text (tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text)", "tests.test_miq_formats.MiqBundledOnlyRenderTest.test_unit_chain_covers_japanese_text", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_blueprint_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_blueprint_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_card_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_card_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_dark_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_dark_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_date_str_converts_to_jst",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_neon_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_note_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_note_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_pastel_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_pixel_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_pixel_renderer_is_deterministic",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_pop_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_renderer_table_covers_all_single_formats",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_ticket_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqExtraRendererTest",
                "test_ticket_renderer_is_deterministic",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_blueprint_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_blueprint_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_blueprint_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer"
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
                                __ut_case.test_blueprint_renderer();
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
                        __ut_result.finish_test("test_blueprint_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_blueprint_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_blueprint_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_blueprint_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar".to_string();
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
                                __ut_case.test_blueprint_renderer_without_avatar();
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
                        __ut_result.finish_test("test_blueprint_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_blueprint_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_card_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_card_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_card_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer"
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
                                __ut_case.test_card_renderer();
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
                        __ut_result.finish_test("test_card_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_card_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_card_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_card_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar".to_string();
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
                                __ut_case.test_card_renderer_without_avatar();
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
                        __ut_result.finish_test("test_card_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_card_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_dark_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_dark_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_dark_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer"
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
                                __ut_case.test_dark_renderer();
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
                        __ut_result.finish_test("test_dark_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_dark_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_dark_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_dark_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar".to_string();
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
                                __ut_case.test_dark_renderer_without_avatar();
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
                        __ut_result.finish_test("test_dark_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_dark_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_date_str_converts_to_jst",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_date_str_converts_to_jst (tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_date_str_converts_to_jst (tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst)", "tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst".to_string();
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
                                __ut_case.test_date_str_converts_to_jst();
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
                        __ut_result.finish_test("test_date_str_converts_to_jst (tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst)", "tests.test_miq_formats.MiqExtraRendererTest.test_date_str_converts_to_jst", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_neon_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_neon_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_neon_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer"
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
                                __ut_case.test_neon_renderer();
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
                        __ut_result.finish_test("test_neon_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_neon_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_note_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_note_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_note_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer"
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
                                __ut_case.test_note_renderer();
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
                        __ut_result.finish_test("test_note_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_note_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_note_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_note_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar".to_string();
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
                                __ut_case.test_note_renderer_without_avatar();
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
                        __ut_result.finish_test("test_note_renderer_without_avatar (tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar)", "tests.test_miq_formats.MiqExtraRendererTest.test_note_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_pastel_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pastel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pastel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer"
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
                                __ut_case.test_pastel_renderer();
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
                        __ut_result.finish_test("test_pastel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pastel_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_pixel_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pixel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pixel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer"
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
                                __ut_case.test_pixel_renderer();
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
                        __ut_result.finish_test("test_pixel_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_pixel_renderer_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pixel_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pixel_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic".to_string();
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
                                __ut_case.test_pixel_renderer_is_deterministic();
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
                        __ut_result.finish_test("test_pixel_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_pixel_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_pop_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pop_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pop_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer"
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
                                __ut_case.test_pop_renderer();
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
                        __ut_result.finish_test("test_pop_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_pop_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_renderer_table_covers_all_single_formats",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_renderer_table_covers_all_single_formats (tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_renderer_table_covers_all_single_formats (tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats)", "tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats".to_string();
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
                                __ut_case.test_renderer_table_covers_all_single_formats();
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
                        __ut_result.finish_test("test_renderer_table_covers_all_single_formats (tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats)", "tests.test_miq_formats.MiqExtraRendererTest.test_renderer_table_covers_all_single_formats", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_ticket_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ticket_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ticket_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer"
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
                                __ut_case.test_ticket_renderer();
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
                        __ut_result.finish_test("test_ticket_renderer (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqExtraRendererTest",
                        "test_ticket_renderer_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ticket_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ticket_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqExtraRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic".to_string();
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
                                __ut_case.test_ticket_renderer_is_deterministic();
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
                        __ut_result.finish_test("test_ticket_renderer_is_deterministic (tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic)", "tests.test_miq_formats.MiqExtraRendererTest.test_ticket_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_ago_dir_resolves_under_repo_assets",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_asset_fonts_dir_is_bundled_dir",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_emoji_font_path_prefers_bundled",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_miq_file_default_is_repo_data_dir",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_read_file_falls_back_to_stray",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_repo_font_points_at_existing_file",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFontPathRegressionTest",
                "test_special_font_path_finds_bundled_dela",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_ago_dir_resolves_under_repo_assets",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ago_dir_resolves_under_repo_assets (tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ago_dir_resolves_under_repo_assets (tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets".to_string();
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
                                __ut_case.test_ago_dir_resolves_under_repo_assets();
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
                        __ut_result.finish_test("test_ago_dir_resolves_under_repo_assets (tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_ago_dir_resolves_under_repo_assets", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_asset_fonts_dir_is_bundled_dir",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_asset_fonts_dir_is_bundled_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_asset_fonts_dir_is_bundled_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir".to_string();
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
                                __ut_case.test_asset_fonts_dir_is_bundled_dir();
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
                        __ut_result.finish_test("test_asset_fonts_dir_is_bundled_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_asset_fonts_dir_is_bundled_dir", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_emoji_font_path_prefers_bundled",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_emoji_font_path_prefers_bundled (tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_emoji_font_path_prefers_bundled (tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled".to_string();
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
                                __ut_case.test_emoji_font_path_prefers_bundled();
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
                        __ut_result.finish_test("test_emoji_font_path_prefers_bundled (tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_emoji_font_path_prefers_bundled", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_miq_file_default_is_repo_data_dir",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_miq_file_default_is_repo_data_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_miq_file_default_is_repo_data_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir".to_string();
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
                                __ut_case.test_miq_file_default_is_repo_data_dir();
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
                        __ut_result.finish_test("test_miq_file_default_is_repo_data_dir (tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_miq_file_default_is_repo_data_dir", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_read_file_falls_back_to_stray",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_read_file_falls_back_to_stray (tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_read_file_falls_back_to_stray (tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray".to_string();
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
                                __ut_case.test_read_file_falls_back_to_stray();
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
                        __ut_result.finish_test("test_read_file_falls_back_to_stray (tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_read_file_falls_back_to_stray", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_repo_font_points_at_existing_file",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_repo_font_points_at_existing_file (tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_repo_font_points_at_existing_file (tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file".to_string();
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
                                __ut_case.test_repo_font_points_at_existing_file();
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
                        __ut_result.finish_test("test_repo_font_points_at_existing_file (tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_repo_font_points_at_existing_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFontPathRegressionTest",
                        "test_special_font_path_finds_bundled_dela",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_special_font_path_finds_bundled_dela (tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_special_font_path_finds_bundled_dela (tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFontPathRegressionTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela".to_string();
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
                                __ut_case.test_special_font_path_finds_bundled_dela();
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
                        __ut_result.finish_test("test_special_font_path_finds_bundled_dela (tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela)", "tests.test_miq_formats.MiqFontPathRegressionTest.test_special_font_path_finds_bundled_dela", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_default_format_is_random",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_each_format_roundtrips",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_format_roundtrip",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_formats_constant",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_invalid_format_falls_back_to_default",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqFormatPrefsTest",
                "test_render_options_include_format",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_default_format_is_random",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_default_format_is_random (tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_default_format_is_random (tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random)", "tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random".to_string();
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
                                __ut_case.test_default_format_is_random();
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
                        __ut_result.finish_test("test_default_format_is_random (tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random)", "tests.test_miq_formats.MiqFormatPrefsTest.test_default_format_is_random", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_each_format_roundtrips",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_each_format_roundtrips (tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_each_format_roundtrips (tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips)", "tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips"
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
                                __ut_case.test_each_format_roundtrips();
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
                        __ut_result.finish_test("test_each_format_roundtrips (tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips)", "tests.test_miq_formats.MiqFormatPrefsTest.test_each_format_roundtrips", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_format_roundtrip",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_roundtrip (tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_roundtrip (tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip)", "tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip"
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
                                __ut_case.test_format_roundtrip();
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
                        __ut_result.finish_test("test_format_roundtrip (tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip)", "tests.test_miq_formats.MiqFormatPrefsTest.test_format_roundtrip", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_formats_constant",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_formats_constant (tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_formats_constant (tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant)", "tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant"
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
                                __ut_case.test_formats_constant();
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
                        __ut_result.finish_test("test_formats_constant (tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant)", "tests.test_miq_formats.MiqFormatPrefsTest.test_formats_constant", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_invalid_format_falls_back_to_default",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_invalid_format_falls_back_to_default (tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_invalid_format_falls_back_to_default (tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default)", "tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default".to_string();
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
                                __ut_case.test_invalid_format_falls_back_to_default();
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
                        __ut_result.finish_test("test_invalid_format_falls_back_to_default (tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default)", "tests.test_miq_formats.MiqFormatPrefsTest.test_invalid_format_falls_back_to_default", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqFormatPrefsTest",
                        "test_render_options_include_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_render_options_include_format (tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_render_options_include_format (tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format)", "tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqFormatPrefsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format".to_string();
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
                                __ut_case.test_render_options_include_format();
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
                        __ut_result.finish_test("test_render_options_include_format (tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format)", "tests.test_miq_formats.MiqFormatPrefsTest.test_render_options_include_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqHiddenVariationTest",
                "test_card_rarities_are_weighted_descending",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqHiddenVariationTest",
                "test_ticket_palettes_are_weighted_with_standard_first",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqHiddenVariationTest",
                        "test_card_rarities_are_weighted_descending",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_card_rarities_are_weighted_descending (tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_card_rarities_are_weighted_descending (tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending)", "tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqHiddenVariationTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending".to_string();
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
                                __ut_case.test_card_rarities_are_weighted_descending();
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
                        __ut_result.finish_test("test_card_rarities_are_weighted_descending (tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending)", "tests.test_miq_formats.MiqHiddenVariationTest.test_card_rarities_are_weighted_descending", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqHiddenVariationTest",
                        "test_ticket_palettes_are_weighted_with_standard_first",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_ticket_palettes_are_weighted_with_standard_first (tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_ticket_palettes_are_weighted_with_standard_first (tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first)", "tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqHiddenVariationTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first".to_string();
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
                                __ut_case.test_ticket_palettes_are_weighted_with_standard_first();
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
                        __ut_result.finish_test("test_ticket_palettes_are_weighted_with_standard_first (tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first)", "tests.test_miq_formats.MiqHiddenVariationTest.test_ticket_palettes_are_weighted_with_standard_first", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_cycle_does_not_loop",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_full_when_short",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_is_capped_at_four_and_chronological",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_single_message_without_reference",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineChainTest",
                "test_chain_unresolved_reference_stops_quietly",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_cycle_does_not_loop",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_cycle_does_not_loop (tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_cycle_does_not_loop (tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop)", "tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop".to_string();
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
                                __ut_case.test_chain_cycle_does_not_loop();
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
                        __ut_result.finish_test("test_chain_cycle_does_not_loop (tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop)", "tests.test_miq_formats.MiqLineChainTest.test_chain_cycle_does_not_loop", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_full_when_short",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_full_when_short (tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_full_when_short (tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short)", "tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short"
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
                                __ut_case.test_chain_full_when_short();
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
                        __ut_result.finish_test("test_chain_full_when_short (tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short)", "tests.test_miq_formats.MiqLineChainTest.test_chain_full_when_short", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_is_capped_at_four_and_chronological",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_is_capped_at_four_and_chronological (tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_is_capped_at_four_and_chronological (tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological)", "tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological".to_string();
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
                                __ut_case.test_chain_is_capped_at_four_and_chronological();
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
                        __ut_result.finish_test("test_chain_is_capped_at_four_and_chronological (tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological)", "tests.test_miq_formats.MiqLineChainTest.test_chain_is_capped_at_four_and_chronological", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_single_message_without_reference",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_single_message_without_reference (tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_single_message_without_reference (tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference)", "tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference".to_string();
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
                                __ut_case.test_chain_single_message_without_reference();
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
                        __ut_result.finish_test("test_chain_single_message_without_reference (tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference)", "tests.test_miq_formats.MiqLineChainTest.test_chain_single_message_without_reference", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineChainTest",
                        "test_chain_unresolved_reference_stops_quietly",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_unresolved_reference_stops_quietly (tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_unresolved_reference_stops_quietly (tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly)", "tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineChainTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly".to_string();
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
                                __ut_case.test_chain_unresolved_reference_stops_quietly();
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
                        __ut_result.finish_test("test_chain_unresolved_reference_stops_quietly (tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly)", "tests.test_miq_formats.MiqLineChainTest.test_chain_unresolved_reference_stops_quietly", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_custom_emoji_segment_renders_inline",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_has_media_detection",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_image_only_entry_renders",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_mixed_conversation_with_media",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_split_segments_with_and_without_image",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_sticker_entry_renders_without_bubble",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_sticker_renderable",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_unicode_emoji_probe",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqLineMediaTest",
                "test_unicode_emoji_text_renders",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_custom_emoji_segment_renders_inline",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_custom_emoji_segment_renders_inline (tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_custom_emoji_segment_renders_inline (tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline)", "tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline".to_string();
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
                                __ut_case.test_custom_emoji_segment_renders_inline();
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
                        __ut_result.finish_test("test_custom_emoji_segment_renders_inline (tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline)", "tests.test_miq_formats.MiqLineMediaTest.test_custom_emoji_segment_renders_inline", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_has_media_detection",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_has_media_detection (tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_has_media_detection (tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection)", "tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection"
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
                                __ut_case.test_has_media_detection();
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
                        __ut_result.finish_test("test_has_media_detection (tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection)", "tests.test_miq_formats.MiqLineMediaTest.test_has_media_detection", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_image_only_entry_renders",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_image_only_entry_renders (tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_image_only_entry_renders (tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders"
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
                                __ut_case.test_image_only_entry_renders();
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
                        __ut_result.finish_test("test_image_only_entry_renders (tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_image_only_entry_renders", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_mixed_conversation_with_media",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_mixed_conversation_with_media (tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_mixed_conversation_with_media (tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media)", "tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media".to_string();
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
                                __ut_case.test_mixed_conversation_with_media();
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
                        __ut_result.finish_test("test_mixed_conversation_with_media (tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media)", "tests.test_miq_formats.MiqLineMediaTest.test_mixed_conversation_with_media", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_split_segments_with_and_without_image",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_split_segments_with_and_without_image (tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_split_segments_with_and_without_image (tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image)", "tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image".to_string();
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
                                __ut_case.test_split_segments_with_and_without_image();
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
                        __ut_result.finish_test("test_split_segments_with_and_without_image (tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image)", "tests.test_miq_formats.MiqLineMediaTest.test_split_segments_with_and_without_image", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_sticker_entry_renders_without_bubble",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_sticker_entry_renders_without_bubble (tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_sticker_entry_renders_without_bubble (tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble".to_string();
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
                                __ut_case.test_sticker_entry_renders_without_bubble();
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
                        __ut_result.finish_test("test_sticker_entry_renders_without_bubble (tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_entry_renders_without_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_sticker_renderable",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_sticker_renderable (tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_sticker_renderable (tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable"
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
                                __ut_case.test_sticker_renderable();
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
                        __ut_result.finish_test("test_sticker_renderable (tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable)", "tests.test_miq_formats.MiqLineMediaTest.test_sticker_renderable", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_unicode_emoji_probe",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unicode_emoji_probe (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unicode_emoji_probe (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe"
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
                                __ut_case.test_unicode_emoji_probe();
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
                        __ut_result.finish_test("test_unicode_emoji_probe (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_probe", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqLineMediaTest",
                        "test_unicode_emoji_text_renders",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unicode_emoji_text_renders (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unicode_emoji_text_renders (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqLineMediaTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders".to_string();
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
                                __ut_case.test_unicode_emoji_text_renders();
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
                        __ut_result.finish_test("test_unicode_emoji_text_renders (tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders)", "tests.test_miq_formats.MiqLineMediaTest.test_unicode_emoji_text_renders", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_fit_vertical_fits_width",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_glass_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_glass_renderer_long_text",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_glass_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_luxury_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_luxury_renderer_long_text",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_luxury_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_novel_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_novel_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_empty_text_omits_bubble",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_single_entry",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_two_entries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_uses_latest_two_of_chain",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_pair_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_tate_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_tate_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_empty_text_omits_bubble",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_single_entry",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_two_entries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_uses_latest_two_of_chain",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_versus_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_vertical_columns_newline_breaks_column",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqMoreFormatsTest",
                "test_vertical_columns_split_into_columns",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_fit_vertical_fits_width",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_fit_vertical_fits_width (tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_fit_vertical_fits_width (tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width)", "tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width".to_string();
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
                                __ut_case.test_fit_vertical_fits_width();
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
                        __ut_result.finish_test("test_fit_vertical_fits_width (tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width)", "tests.test_miq_formats.MiqMoreFormatsTest.test_fit_vertical_fits_width", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_glass_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_glass_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_glass_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer"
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
                                __ut_case.test_glass_renderer();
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
                        __ut_result.finish_test("test_glass_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_glass_renderer_long_text",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_glass_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_glass_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text".to_string();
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
                                __ut_case.test_glass_renderer_long_text();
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
                        __ut_result.finish_test("test_glass_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_long_text", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_glass_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_glass_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_glass_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar".to_string();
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
                                __ut_case.test_glass_renderer_without_avatar();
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
                        __ut_result.finish_test("test_glass_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_glass_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_luxury_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer"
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
                                __ut_case.test_luxury_renderer();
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
                        __ut_result.finish_test("test_luxury_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_luxury_renderer_long_text",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text".to_string();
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
                                __ut_case.test_luxury_renderer_long_text();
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
                        __ut_result.finish_test("test_luxury_renderer_long_text (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_long_text", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_luxury_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_luxury_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_luxury_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar".to_string();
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
                                __ut_case.test_luxury_renderer_without_avatar();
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
                        __ut_result.finish_test("test_luxury_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_luxury_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_novel_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_novel_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_novel_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer"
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
                                __ut_case.test_novel_renderer();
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
                        __ut_result.finish_test("test_novel_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_novel_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_novel_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_novel_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar".to_string();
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
                                __ut_case.test_novel_renderer_without_avatar();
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
                        __ut_result.finish_test("test_novel_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_novel_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_empty_text_omits_bubble",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble".to_string();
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
                                __ut_case.test_pair_renderer_empty_text_omits_bubble();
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
                        __ut_result.finish_test("test_pair_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_empty_text_omits_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_single_entry",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry".to_string();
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
                                __ut_case.test_pair_renderer_single_entry();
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
                        __ut_result.finish_test("test_pair_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_single_entry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_two_entries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries".to_string();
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
                                __ut_case.test_pair_renderer_two_entries();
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
                        __ut_result.finish_test("test_pair_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_two_entries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_uses_latest_two_of_chain",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain".to_string();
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
                                __ut_case.test_pair_renderer_uses_latest_two_of_chain();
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
                        __ut_result.finish_test("test_pair_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_uses_latest_two_of_chain", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_pair_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar".to_string();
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
                                __ut_case.test_pair_renderer_without_avatar();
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
                        __ut_result.finish_test("test_pair_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_pair_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_tate_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_tate_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_tate_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer"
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
                                __ut_case.test_tate_renderer();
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
                        __ut_result.finish_test("test_tate_renderer (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_tate_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_tate_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_tate_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar".to_string();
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
                                __ut_case.test_tate_renderer_without_avatar();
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
                        __ut_result.finish_test("test_tate_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_tate_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_empty_text_omits_bubble",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble".to_string();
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
                                __ut_case.test_versus_renderer_empty_text_omits_bubble();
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
                        __ut_result.finish_test("test_versus_renderer_empty_text_omits_bubble (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_empty_text_omits_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_single_entry",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry".to_string();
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
                                __ut_case.test_versus_renderer_single_entry();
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
                        __ut_result.finish_test("test_versus_renderer_single_entry (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_single_entry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_two_entries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries".to_string();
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
                                __ut_case.test_versus_renderer_two_entries();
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
                        __ut_result.finish_test("test_versus_renderer_two_entries (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_two_entries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_uses_latest_two_of_chain",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain".to_string();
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
                                __ut_case.test_versus_renderer_uses_latest_two_of_chain();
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
                        __ut_result.finish_test("test_versus_renderer_uses_latest_two_of_chain (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_uses_latest_two_of_chain", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_versus_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar".to_string();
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
                                __ut_case.test_versus_renderer_without_avatar();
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
                        __ut_result.finish_test("test_versus_renderer_without_avatar (tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar)", "tests.test_miq_formats.MiqMoreFormatsTest.test_versus_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_vertical_columns_newline_breaks_column",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_vertical_columns_newline_breaks_column (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_vertical_columns_newline_breaks_column (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column".to_string();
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
                                __ut_case.test_vertical_columns_newline_breaks_column();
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
                        __ut_result.finish_test("test_vertical_columns_newline_breaks_column (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_newline_breaks_column", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqMoreFormatsTest",
                        "test_vertical_columns_split_into_columns",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_vertical_columns_split_into_columns (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_vertical_columns_split_into_columns (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqMoreFormatsTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns".to_string();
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
                                __ut_case.test_vertical_columns_split_into_columns();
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
                        __ut_result.finish_test("test_vertical_columns_split_into_columns (tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns)", "tests.test_miq_formats.MiqMoreFormatsTest.test_vertical_columns_split_into_columns", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_news_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_news_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_rpg_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_rpg_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_xpost_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqNewRendererTest",
                "test_xpost_renderer_is_deterministic",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_news_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_news_renderer (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_news_renderer (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer"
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
                                __ut_case.test_news_renderer();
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
                        __ut_result.finish_test("test_news_renderer (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_news_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_news_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_news_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar".to_string();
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
                                __ut_case.test_news_renderer_without_avatar();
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
                        __ut_result.finish_test("test_news_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_news_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_rpg_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rpg_renderer (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rpg_renderer (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer"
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
                                __ut_case.test_rpg_renderer();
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
                        __ut_result.finish_test("test_rpg_renderer (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_rpg_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_rpg_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_rpg_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar".to_string();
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
                                __ut_case.test_rpg_renderer_without_avatar();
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
                        __ut_result.finish_test("test_rpg_renderer_without_avatar (tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar)", "tests.test_miq_formats.MiqNewRendererTest.test_rpg_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_xpost_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_xpost_renderer (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_xpost_renderer (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer"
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
                                __ut_case.test_xpost_renderer();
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
                        __ut_result.finish_test("test_xpost_renderer (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqNewRendererTest",
                        "test_xpost_renderer_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_xpost_renderer_is_deterministic (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_xpost_renderer_is_deterministic (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqNewRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic".to_string();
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
                                __ut_case.test_xpost_renderer_is_deterministic();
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
                        __ut_result.finish_test("test_xpost_renderer_is_deterministic (tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic)", "tests.test_miq_formats.MiqNewRendererTest.test_xpost_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_can_manage_helper",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_delete_by_requester",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_delete_by_target_author",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_delete_denied_for_third_party",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_format_change_denied_for_third_party",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_format_change_edits_message_with_new_file",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_format_change_failure_keeps_message",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_format_change_missing_target_keeps_message",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqOutputViewTest",
                "test_select_options_cover_all_formats_within_limit",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_can_manage_helper",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_can_manage_helper (tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_can_manage_helper (tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper)", "tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper"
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
                                __ut_case.test_can_manage_helper();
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
                        __ut_result.finish_test("test_can_manage_helper (tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper)", "tests.test_miq_formats.MiqOutputViewTest.test_can_manage_helper", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_delete_by_requester",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_delete_by_requester (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_delete_by_requester (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester"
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
                                __ut_case.test_delete_by_requester();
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
                        __ut_result.finish_test("test_delete_by_requester (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_requester", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_delete_by_target_author",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_delete_by_target_author (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_delete_by_target_author (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author"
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
                                __ut_case.test_delete_by_target_author();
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
                        __ut_result.finish_test("test_delete_by_target_author (tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_by_target_author", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_delete_denied_for_third_party",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_delete_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_delete_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party".to_string();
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
                                __ut_case.test_delete_denied_for_third_party();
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
                        __ut_result.finish_test("test_delete_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_delete_denied_for_third_party", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_format_change_denied_for_third_party",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_change_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_change_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party".to_string();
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
                                __ut_case.test_format_change_denied_for_third_party();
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
                        __ut_result.finish_test("test_format_change_denied_for_third_party (tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_denied_for_third_party", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_format_change_edits_message_with_new_file",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_change_edits_message_with_new_file (tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_change_edits_message_with_new_file (tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file".to_string();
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
                                __ut_case.test_format_change_edits_message_with_new_file();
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
                        __ut_result.finish_test("test_format_change_edits_message_with_new_file (tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_edits_message_with_new_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_format_change_failure_keeps_message",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_change_failure_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_change_failure_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message".to_string();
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
                                __ut_case.test_format_change_failure_keeps_message();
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
                        __ut_result.finish_test("test_format_change_failure_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_failure_keeps_message", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_format_change_missing_target_keeps_message",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_format_change_missing_target_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_format_change_missing_target_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message".to_string();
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
                                __ut_case.test_format_change_missing_target_keeps_message();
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
                        __ut_result.finish_test("test_format_change_missing_target_keeps_message (tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message)", "tests.test_miq_formats.MiqOutputViewTest.test_format_change_missing_target_keeps_message", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqOutputViewTest",
                        "test_select_options_cover_all_formats_within_limit",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_select_options_cover_all_formats_within_limit (tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_select_options_cover_all_formats_within_limit (tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit)", "tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqOutputViewTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit".to_string();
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
                                __ut_case.test_select_options_cover_all_formats_within_limit();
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
                        __ut_result.finish_test("test_select_options_cover_all_formats_within_limit (tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit)", "tests.test_miq_formats.MiqOutputViewTest.test_select_options_cover_all_formats_within_limit", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_chain_refusal_blocks_regeneration",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_line_dispatches_to_chain_builder",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_own_message_allowed_even_when_refusing",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_pair_dispatches_to_chain_builder",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_random_resolves_into_pool_each_time",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_refusing_author_blocks_regeneration",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_regenerate_rereads_requester_prefs",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_single_format_dispatches_to_build_file",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_textless_target_rejected_for_single_format",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRegenerateDispatchTest",
                "test_versus_dispatches_to_chain_builder",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_chain_refusal_blocks_regeneration",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_chain_refusal_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_chain_refusal_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration".to_string();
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
                                __ut_case.test_chain_refusal_blocks_regeneration();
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
                        __ut_result.finish_test("test_chain_refusal_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_chain_refusal_blocks_regeneration", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_line_dispatches_to_chain_builder",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder".to_string();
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
                                __ut_case.test_line_dispatches_to_chain_builder();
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
                        __ut_result.finish_test("test_line_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_line_dispatches_to_chain_builder", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_own_message_allowed_even_when_refusing",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_own_message_allowed_even_when_refusing (tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_own_message_allowed_even_when_refusing (tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing".to_string();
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
                                __ut_case.test_own_message_allowed_even_when_refusing();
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
                        __ut_result.finish_test("test_own_message_allowed_even_when_refusing (tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_own_message_allowed_even_when_refusing", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_pair_dispatches_to_chain_builder",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_pair_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_pair_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder".to_string();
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
                                __ut_case.test_pair_dispatches_to_chain_builder();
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
                        __ut_result.finish_test("test_pair_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_pair_dispatches_to_chain_builder", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_random_resolves_into_pool_each_time",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_random_resolves_into_pool_each_time (tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_random_resolves_into_pool_each_time (tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time".to_string();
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
                                __ut_case.test_random_resolves_into_pool_each_time();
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
                        __ut_result.finish_test("test_random_resolves_into_pool_each_time (tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_random_resolves_into_pool_each_time", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_refusing_author_blocks_regeneration",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_refusing_author_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_refusing_author_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration".to_string();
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
                                __ut_case.test_refusing_author_blocks_regeneration();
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
                        __ut_result.finish_test("test_refusing_author_blocks_regeneration (tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_refusing_author_blocks_regeneration", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_regenerate_rereads_requester_prefs",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_regenerate_rereads_requester_prefs (tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_regenerate_rereads_requester_prefs (tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs".to_string();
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
                                __ut_case.test_regenerate_rereads_requester_prefs();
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
                        __ut_result.finish_test("test_regenerate_rereads_requester_prefs (tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_regenerate_rereads_requester_prefs", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_single_format_dispatches_to_build_file",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_single_format_dispatches_to_build_file (tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_single_format_dispatches_to_build_file (tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file".to_string();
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
                                __ut_case.test_single_format_dispatches_to_build_file();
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
                        __ut_result.finish_test("test_single_format_dispatches_to_build_file (tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_single_format_dispatches_to_build_file", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_textless_target_rejected_for_single_format",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_textless_target_rejected_for_single_format (tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_textless_target_rejected_for_single_format (tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format".to_string();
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
                                __ut_case.test_textless_target_rejected_for_single_format();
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
                        __ut_result.finish_test("test_textless_target_rejected_for_single_format (tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_textless_target_rejected_for_single_format", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRegenerateDispatchTest",
                        "test_versus_dispatches_to_chain_builder",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_versus_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_versus_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRegenerateDispatchTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder".to_string();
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
                                __ut_case.test_versus_dispatches_to_chain_builder();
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
                        __ut_result.finish_test("test_versus_dispatches_to_chain_builder (tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder)", "tests.test_miq_formats.MiqRegenerateDispatchTest.test_versus_dispatches_to_chain_builder", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_dataclass_entry",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_four_entries",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_long_conversation_fits",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_single",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_line_renderer_two_authors_has_green_bubble",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_manga_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_manga_renderer_without_avatar",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_music_renderer",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqRendererTest",
                "test_music_renderer_is_deterministic",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_dataclass_entry",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_dataclass_entry (tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_dataclass_entry (tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry".to_string();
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
                                __ut_case.test_line_renderer_dataclass_entry();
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
                        __ut_result.finish_test("test_line_renderer_dataclass_entry (tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_dataclass_entry", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_four_entries",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_four_entries (tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_four_entries (tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries".to_string();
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
                                __ut_case.test_line_renderer_four_entries();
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
                        __ut_result.finish_test("test_line_renderer_four_entries (tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_four_entries", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_long_conversation_fits",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_long_conversation_fits (tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_long_conversation_fits (tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits".to_string();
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
                                __ut_case.test_line_renderer_long_conversation_fits();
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
                        __ut_result.finish_test("test_line_renderer_long_conversation_fits (tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_long_conversation_fits", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_single",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_single (tests.test_miq_formats.MiqRendererTest.test_line_renderer_single)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_single (tests.test_miq_formats.MiqRendererTest.test_line_renderer_single)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_single", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqRendererTest.test_line_renderer_single"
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
                                __ut_case.test_line_renderer_single();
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
                        __ut_result.finish_test("test_line_renderer_single (tests.test_miq_formats.MiqRendererTest.test_line_renderer_single)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_single", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_line_renderer_two_authors_has_green_bubble",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_line_renderer_two_authors_has_green_bubble (tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_line_renderer_two_authors_has_green_bubble (tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble".to_string();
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
                                __ut_case.test_line_renderer_two_authors_has_green_bubble();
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
                        __ut_result.finish_test("test_line_renderer_two_authors_has_green_bubble (tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble)", "tests.test_miq_formats.MiqRendererTest.test_line_renderer_two_authors_has_green_bubble", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_manga_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_manga_renderer (tests.test_miq_formats.MiqRendererTest.test_manga_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_manga_renderer (tests.test_miq_formats.MiqRendererTest.test_manga_renderer)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqRendererTest.test_manga_renderer"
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
                                __ut_case.test_manga_renderer();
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
                        __ut_result.finish_test("test_manga_renderer (tests.test_miq_formats.MiqRendererTest.test_manga_renderer)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_manga_renderer_without_avatar",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_manga_renderer_without_avatar (tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_manga_renderer_without_avatar (tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar".to_string();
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
                                __ut_case.test_manga_renderer_without_avatar();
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
                        __ut_result.finish_test("test_manga_renderer_without_avatar (tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar)", "tests.test_miq_formats.MiqRendererTest.test_manga_renderer_without_avatar", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_music_renderer",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_music_renderer (tests.test_miq_formats.MiqRendererTest.test_music_renderer)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_music_renderer (tests.test_miq_formats.MiqRendererTest.test_music_renderer)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id =
                            "tests.test_miq_formats.MiqRendererTest.test_music_renderer"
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
                                __ut_case.test_music_renderer();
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
                        __ut_result.finish_test("test_music_renderer (tests.test_miq_formats.MiqRendererTest.test_music_renderer)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqRendererTest",
                        "test_music_renderer_is_deterministic",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_music_renderer_is_deterministic (tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_music_renderer_is_deterministic (tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqRendererTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic".to_string();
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
                                __ut_case.test_music_renderer_is_deterministic();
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
                        __ut_result.finish_test("test_music_renderer_is_deterministic (tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic)", "tests.test_miq_formats.MiqRendererTest.test_music_renderer_is_deterministic", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_concrete_formats_pass_through",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_invalid_falls_back_to_quote",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_random_from_prefs_dict",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_random_never_picks_line_or_random",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_miq_formats",
                "MiqResolveFormatTest",
                "test_random_pool_composition",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_concrete_formats_pass_through",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_concrete_formats_pass_through (tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_concrete_formats_pass_through (tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through)", "tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through".to_string();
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
                                __ut_case.test_concrete_formats_pass_through();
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
                        __ut_result.finish_test("test_concrete_formats_pass_through (tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through)", "tests.test_miq_formats.MiqResolveFormatTest.test_concrete_formats_pass_through", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_invalid_falls_back_to_quote",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_invalid_falls_back_to_quote (tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_invalid_falls_back_to_quote (tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote)", "tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote".to_string();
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
                                __ut_case.test_invalid_falls_back_to_quote();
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
                        __ut_result.finish_test("test_invalid_falls_back_to_quote (tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote)", "tests.test_miq_formats.MiqResolveFormatTest.test_invalid_falls_back_to_quote", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_random_from_prefs_dict",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_random_from_prefs_dict (tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_random_from_prefs_dict (tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict".to_string();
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
                                __ut_case.test_random_from_prefs_dict();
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
                        __ut_result.finish_test("test_random_from_prefs_dict (tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_from_prefs_dict", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_random_never_picks_line_or_random",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_random_never_picks_line_or_random (tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_random_never_picks_line_or_random (tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random".to_string();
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
                                __ut_case.test_random_never_picks_line_or_random();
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
                        __ut_result.finish_test("test_random_never_picks_line_or_random (tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_never_picks_line_or_random", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_miq_formats",
                        "MiqResolveFormatTest",
                        "test_random_pool_composition",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_random_pool_composition (tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_random_pool_composition (tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MiqResolveFormatTest::new();
                        __ut_case.__base.test_id = "tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition".to_string();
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
                                __ut_case.test_random_pool_composition();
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
                        __ut_result.finish_test("test_random_pool_composition (tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition)", "tests.test_miq_formats.MiqResolveFormatTest.test_random_pool_composition", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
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
