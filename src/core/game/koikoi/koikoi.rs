//! 花札こいこい（2人・3局戦）の純粋ロジック。
//!
//! 札は月（1〜12）×4枚の48枚。種別は 光／種／短冊／カス で、役判定に使う
//! 固有タグ（鶴・幕・月・雨・鳳凰・猪・蝶・鹿・盃など）を持つ。
//!
//! 役（主要役のみ）:
//! - 五光10 / 四光8（雨入りは7）/ 三光5（雨は含まない3枚）
//! - 猪鹿蝶5（種が1枚増えるごとに+1）
//! - 赤短5・青短5（短冊が1枚増えるごとに+1）
//! - 短冊5枚5（+1/枚）/ 種5枚5（+1/枚）/ カス10枚5（+1/枚）
//! - 月見5（月＋盃）/ 花見5（幕＋盃）
//! 複数の役は合算する。
//!
//! 進行: 手札から1枚出す（同じ月の札が場にあれば取り、2枚あれば選ぶ、
//! 3枚あれば全部取る）→ 山から1枚めくって同じ処理 → 役が増えていたら
//! 「こいこい（続行）」か「勝負（確定）」を選ぶ。勝負で局終了。
//! 得点の倍加: 相手がこいこいしていたら×2、勝者の役点が7点以上でも×2
//! （両方なら×4）。手札が尽きたら、役のある側（両方あれば高得点側）が
//! その点数で局を取り、両方なければ流局。3局の合計点で勝敗を決める。
//! 場に同じ月が3枚配られた場合は配り直す。

use std::collections::HashMap;

use serde_json::Value;

fn __get_or(v: &serde_json::Value, k: &str, default: serde_json::Value) -> serde_json::Value {
    v.get(k).cloned().unwrap_or(default)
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
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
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

pub fn __data__CARD_TABLE() -> &'static Vec<(i64, String, String, Option<String>)> {
    static DATA: std::sync::OnceLock<Vec<(i64, String, String, Option<String>)>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        vec![
            {
                let __t = ((
                    1,
                    "hikari".to_string(),
                    "松に鶴".to_string(),
                    Some("crane".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((
                    1,
                    "tanzaku".to_string(),
                    "松の赤短".to_string(),
                    Some("redtan".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((1, "kasu".to_string(), "松のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((1, "kasu".to_string(), "松のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((
                    2,
                    "tane".to_string(),
                    "梅に鶯".to_string(),
                    Some("bird".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((
                    2,
                    "tanzaku".to_string(),
                    "梅の赤短".to_string(),
                    Some("redtan".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((2, "kasu".to_string(), "梅のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((2, "kasu".to_string(), "梅のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((
                    3,
                    "hikari".to_string(),
                    "桜に幕".to_string(),
                    Some("curtain".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((
                    3,
                    "tanzaku".to_string(),
                    "桜の赤短".to_string(),
                    Some("redtan".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((3, "kasu".to_string(), "桜のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((3, "kasu".to_string(), "桜のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((4, "tane".to_string(), "藤に郭公".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((4, "tanzaku".to_string(), "藤の短冊".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((4, "kasu".to_string(), "藤のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((4, "kasu".to_string(), "藤のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((5, "tane".to_string(), "菖蒲に八橋".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((5, "tanzaku".to_string(), "菖蒲の短冊".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((5, "kasu".to_string(), "菖蒲のカス".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((5, "kasu".to_string(), "菖蒲のカス".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((
                    6,
                    "tane".to_string(),
                    "牡丹に蝶".to_string(),
                    Some("butterfly".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((
                    6,
                    "tanzaku".to_string(),
                    "牡丹の青短".to_string(),
                    Some("bluetan".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((6, "kasu".to_string(), "牡丹のカス".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((6, "kasu".to_string(), "牡丹のカス".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((
                    7,
                    "tane".to_string(),
                    "萩に猪".to_string(),
                    Some("boar".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((7, "tanzaku".to_string(), "萩の短冊".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((7, "kasu".to_string(), "萩のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((7, "kasu".to_string(), "萩のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((
                    8,
                    "hikari".to_string(),
                    "芒に月".to_string(),
                    Some("moon".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((8, "tane".to_string(), "芒に雁".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((8, "kasu".to_string(), "芒のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((8, "kasu".to_string(), "芒のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((
                    9,
                    "tane".to_string(),
                    "菊に盃".to_string(),
                    Some("sake".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((
                    9,
                    "tanzaku".to_string(),
                    "菊の青短".to_string(),
                    Some("bluetan".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((9, "kasu".to_string(), "菊のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((9, "kasu".to_string(), "菊のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((
                    10,
                    "tane".to_string(),
                    "紅葉に鹿".to_string(),
                    Some("deer".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((
                    10,
                    "tanzaku".to_string(),
                    "紅葉の青短".to_string(),
                    Some("bluetan".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((10, "kasu".to_string(), "紅葉のカス".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((10, "kasu".to_string(), "紅葉のカス".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((
                    11,
                    "hikari".to_string(),
                    "雨（小野道風）".to_string(),
                    Some("rain".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((11, "tane".to_string(), "柳に燕".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((11, "tanzaku".to_string(), "柳の短冊".to_string(), {
                    None
                }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((11, "kasu".to_string(), "柳のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((
                    12,
                    "hikari".to_string(),
                    "桐に鳳凰".to_string(),
                    Some("phoenix".to_string()),
                ));
                (__t.0, __t.1, __t.2, Some(__t.3))
            },
            {
                let __t = ((12, "kasu".to_string(), "桐のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((12, "kasu".to_string(), "桐のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
            {
                let __t = ((12, "kasu".to_string(), "桐のカス".to_string(), { None }));
                (__t.0, __t.1, __t.2, {
                    let _ = (__t.3);
                    None
                })
            },
        ]
    })
}

pub const MONTH_NAMES: &[(i64, &str)] = &[
    (1, "松"),
    (2, "梅"),
    (3, "桜"),
    (4, "藤"),
    (5, "菖蒲"),
    (6, "牡丹"),
    (7, "萩"),
    (8, "芒"),
    (9, "菊"),
    (10, "紅葉"),
    (11, "雨"),
    (12, "桐"),
];

pub const KIND_VALUES: &[(&str, i64)] =
    &[("hikari", 20), ("tane", 10), ("tanzaku", 5), ("kasu", 1)];

pub const TOTAL_ROUNDS: i64 = 3;

pub fn card_label(card_id: i64) -> String {
    let mut c = CARDS[card_id as usize];
    format!("{}月・{}", c["month"], c["name"])
}

// UNIMPLEMENTED: function `evaluate` has unannotated parameter(s): cards (core/game/koikoi/koikoi.py:55:0)

#[derive(Clone, Debug)]
pub struct KoikoiMatch {
    pub players: Option<Value>,
    pub rng: __XlateRandom,
    pub scores: Option<Value>,
    pub round_no: i64,
    pub match_winner: Option<Value>,
    pub dealer: Option<Value>,
    pub hands: Value,
    pub field: Option<Value>,
    pub deck: Option<Value>,
    pub captured: Option<Value>,
    pub koikoi_counts: Option<Value>,
    pub checked_points: Option<Value>,
    pub current: Option<Value>,
    pub phase: String,
    pub pending: Value,
    pub round_over: bool,
    pub round_result: Value,
}
impl KoikoiMatch {
    pub fn __xlate_placeholder() -> Self {
        Self {
            players: None,
            rng: __XlateRandom::new_seeded(0),
            scores: None,
            round_no: 0i64,
            match_winner: None,
            dealer: None,
            hands: serde_json::Value::Null,
            field: None,
            deck: None,
            captured: None,
            koikoi_counts: None,
            checked_points: None,
            current: None,
            phase: String::new(),
            pending: serde_json::Value::Null,
            round_over: false,
            round_result: serde_json::Value::Null,
        }
    }
    pub fn new(player_ids: Value, rng: __XlateRandom) -> Self {
        let mut __this = Self {
            players: None,
            rng: __XlateRandom::new_seeded(0),
            scores: None,
            round_no: 0i64,
            match_winner: None,
            dealer: None,
            hands: serde_json::Value::Null,
            field: None,
            deck: None,
            captured: None,
            koikoi_counts: None,
            checked_points: None,
            current: None,
            phase: String::new(),
            pending: serde_json::Value::Null,
            round_over: false,
            round_result: serde_json::Value::Null,
        };
        let mut ids = {
            let __v = (player_ids);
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
        .collect::<Vec<_>>();
        if ((ids).len() as i64) != 2 {
            __xlate_raise("ValueError", format!("{}", "こいこいは2人です"));
        }
        __this.players = Some(serde_json::to_value(&(ids)).unwrap());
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
        __this.scores = Some(
            serde_json::to_value(
                &(ids
                    .iter()
                    .map(|pid| ((*pid).clone(), 0))
                    .collect::<std::collections::HashMap<_, _>>()),
            )
            .unwrap(),
        );
        __this.round_no = 0;
        __this.match_winner = None;
        __this.start_round();
        __this
    }
    pub fn start_round(&mut self) {
        self.round_no += 1;
        let mut dealer = self.players[__pymod(self.round_no - 1, 2) as usize];
        self.dealer = Some(dealer);
        while true {
            let mut deck = (0..48)
                .collect::<Vec<i64>>()
                .iter()
                .cloned()
                .collect::<Vec<_>>();
            self.rng.shuffle(&mut deck);
            self.hands = serde_json::to_value(
                &(serde_json::Value::Object(
                    vec![
                        (
                            __str_of(&(self.players[0 as usize])),
                            serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                        ),
                        (
                            __str_of(&(self.players[1 as usize])),
                            serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                )),
            )
            .unwrap();
            for _ in 0..8 {
                for pid in self.players.into_iter() {
                    (self.hands)
                        .get((pid) as usize)
                        .unwrap_or_else(|| {
                            __xlate_raise("IndexError", "list index out of range".to_string())
                        })
                        .clone()
                        .push(deck.pop().unwrap());
                }
            }
            self.field = Some(
                serde_json::to_value(
                    &((0..8)
                        .collect::<Vec<i64>>()
                        .iter()
                        .map(|_| deck.pop().unwrap())
                        .collect::<Vec<_>>()),
                )
                .unwrap(),
            );
            let mut counts = serde_json::Value::Object(vec![].into_iter().collect());
            for c in self.field.into_iter() {
                counts[CARDS[c]["month"]] = serde_json::to_value(
                    &(__get_or(
                        &counts,
                        CARDS[c]["month"],
                        serde_json::to_value(&(0)).unwrap(),
                    ) + 1),
                )
                .unwrap();
            }
            if counts
                .as_object()
                .unwrap()
                .values()
                .cloned()
                .collect::<Vec<serde_json::Value>>()
                .iter()
                .cloned()
                .reduce(|__a: Value, __b: Value| {
                    if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) {
                        __b
                    } else {
                        __a
                    }
                })
                .unwrap_or_else(|| {
                    __xlate_raise("ValueError", "max() arg is an empty sequence".to_string())
                })
                < 3
            {
                self.deck = Some(serde_json::to_value(&(deck)).unwrap());
                break;
            }
        }
        self.captured = Some(
            serde_json::to_value(
                &(self
                    .players
                    .into_iter()
                    .map(|pid| (pid, vec![]))
                    .collect::<std::collections::HashMap<_, _>>()),
            )
            .unwrap(),
        );
        self.koikoi_counts = Some(
            serde_json::to_value(
                &(self
                    .players
                    .into_iter()
                    .map(|pid| (pid, 0))
                    .collect::<std::collections::HashMap<_, _>>()),
            )
            .unwrap(),
        );
        self.checked_points = Some(
            serde_json::to_value(
                &(self
                    .players
                    .into_iter()
                    .map(|pid| (pid, 0))
                    .collect::<std::collections::HashMap<_, _>>()),
            )
            .unwrap(),
        );
        self.current = Some(dealer);
        self.phase = "play".to_string();
        self.pending = serde_json::Value::Null;
        self.round_over = false;
        self.round_result = serde_json::Value::Null;
    }
    pub fn opponent<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `opponent` has unannotated parameter `player`")
    }
    pub fn _field_matches(&mut self, card_id: i64) -> Vec<Value> {
        let mut month = CARDS[card_id as usize]["month"];
        self.field
            .into_iter()
            .filter(|c| CARDS[c]["month"] == month)
            .map(|c| c)
            .collect::<Vec<_>>()
    }
    pub fn play_hand<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> Value {
        todo!("UNIMPLEMENTED: method `play_hand` has unannotated parameter `player`")
    }
    pub fn choose_capture<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> Value {
        todo!("UNIMPLEMENTED: method `choose_capture` has unannotated parameter `player`")
    }
    pub fn _resolve_placement<__T0, __T1, __T2>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
    ) {
        todo!("UNIMPLEMENTED: method `_resolve_placement` has unannotated parameter `player`")
    }
    pub fn _take<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_take` has unannotated parameter `player`")
    }
    pub fn _draw_step<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> Value {
        todo!("UNIMPLEMENTED: method `_draw_step` has unannotated parameter `player`")
    }
    pub fn _after_draw<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> Value {
        todo!("UNIMPLEMENTED: method `_after_draw` has unannotated parameter `player`")
    }
    pub fn decide<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> Value {
        todo!("UNIMPLEMENTED: method `decide` has unannotated parameter `player`")
    }
    pub fn _next_turn_or_finish(&mut self, event: &Value) {
        if !(__truthy(
            &((self.hands)
                .get((self.players[0 as usize]).as_str().unwrap_or(""))
                .unwrap_or_else(|| {
                    __xlate_raise("KeyError", format!("'{}'", self.players[0 as usize]))
                })
                .clone()),
        )) && !(__truthy(
            &((self.hands)
                .get((self.players[1 as usize]).as_str().unwrap_or(""))
                .unwrap_or_else(|| {
                    __xlate_raise("KeyError", format!("'{}'", self.players[1 as usize]))
                })
                .clone()),
        )) {
            let (mut p0, _) = evaluate(self.captured[self.players[0 as usize]]);
            let (mut p1, _) = evaluate(self.captured[self.players[1 as usize]]);
            if p0 == 0 && p1 == 0 {
                self._finish_round((), 0, event);
            } else if p0 == p1 {
                self._finish_round((), 0, event);
            } else {
                let mut winner = if p0 > p1 {
                    self.players[0 as usize]
                } else {
                    self.players[1 as usize]
                };
                self._finish_round(winner, std::cmp::max(p0, p1), event);
            }
            return;
        }
        self._advance(event);
    }
    pub fn _advance(&mut self, mut event: &Value) {
        self.current = Some(self.opponent(self.current));
        self.phase = "play".to_string();
        event["next"] = serde_json::to_value(&(self.current)).unwrap();
    }
    pub fn _finish_round<__T0, __T1, __T2>(&mut self, __arg0: __T0, __arg1: __T1, __arg2: __T2) {
        todo!("UNIMPLEMENTED: method `_finish_round` has unannotated parameter `winner`")
    }
}

pub fn _capture_gain(
    state: KoikoiMatch,
    player: Option<Value>,
    hand_card: i64,
    take_id: &Value,
) -> f64 {
    let mut gained = (vec![hand_card])
        .iter()
        .cloned()
        .chain(
            (if take_id.is_some() {
                {
                    let __src: Vec<&Value> = (vec![take_id]);
                    __src
                        .into_iter()
                        .map(|__x| (__x).clone())
                        .collect::<Vec<Value>>()
                }
            } else {
                {
                    let __src: Vec<String> = (vec![]);
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<Vec<Value>>()
                }
            })
            .iter()
            .cloned(),
        )
        .collect::<Vec<_>>();
    let (mut before, _) = evaluate(state.captured[player]);
    let (mut after, _) = evaluate(state.captured[player] + gained);
    gained
        .into_iter()
        .map(|c| {
            KIND_VALUES
                .iter()
                .find(|(__k, _)| *__k == CARDS[c]["kind"])
                .map(|(_, __v)| *__v)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", CARDS[c]["kind"])))
        })
        .sum::<i64>()
        + (after - before) * 8
}

pub fn cpu_choose_play(state: KoikoiMatch, player: Option<Value>) -> i64 {
    let mut hand = (state.hands)
        .get((player) as usize)
        .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
        .clone();
    let (mut best_card, mut best_gain) = ((), -1.0);
    for card in {
        let __v = (hand);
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
        let mut matches = state._field_matches((card).as_i64().unwrap());
        if !(matches).is_empty() {
            let mut gain = matches
                .iter()
                .cloned()
                .map(|m| _capture_gain(state, player, (card).as_i64().unwrap(), &(m)))
                .iter()
                .cloned()
                .reduce(|__a: f64, __b: f64| {
                    if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) {
                        __b
                    } else {
                        __a
                    }
                })
                .unwrap_or_else(|| {
                    __xlate_raise("ValueError", "max() arg is an empty sequence".to_string())
                });
            if gain > best_gain {
                let (mut best_card, mut best_gain) = (card, gain);
            }
        }
    }
    if best_card.is_some() {
        return best_card;
    }
    // UNIMPLEMENTED: function `discard_key` has unannotated parameter(s): card (core/game/koikoi/koikoi.py:328:4)
    (min(hand)).as_i64().unwrap()
}

pub fn cpu_choose_capture(state: KoikoiMatch, player: Option<Value>, candidates: &Value) -> i64 {
    (max(candidates)).as_i64().unwrap()
}

pub fn cpu_decide(state: KoikoiMatch, player: Option<Value>, points: i64) -> bool {
    if points >= 6 {
        return false;
    }
    let mut remaining_turns = __len(
        &(state.hands)
            .get((player) as usize)
            .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
            .clone(),
    );
    if remaining_turns <= 1 {
        return false;
    }
    points <= 4
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut CARDS = __data__CARD_TABLE()
            .iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
            .collect::<Vec<_>>()
            .iter()
            .filter_map(|__comp_item| {
                let (i, (m, k, n, t)) = __comp_item.clone();
                Some((
                    i,
                    serde_json::Value::Object(
                        vec![
                            (("month").to_string(), serde_json::to_value(&(m)).unwrap()),
                            (("kind").to_string(), serde_json::to_value(&(k)).unwrap()),
                            (("name").to_string(), serde_json::to_value(&(n)).unwrap()),
                            (("tag").to_string(), serde_json::to_value(&(t)).unwrap()),
                        ]
                        .into_iter()
                        .collect(),
                    ),
                ))
            })
            .collect::<std::collections::HashMap<_, _>>();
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
