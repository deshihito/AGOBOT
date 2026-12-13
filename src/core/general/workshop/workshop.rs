//! 工房（加工機・委託加工・連続稼働ストリーク）の単一の置き場。
//!
//! パンBot 資産移植 Phase 3（構成案 第3.5層）。原典の焼き釜が持っていた
//! 「時間で進む定期タスク」を、パンのテーマを外して AGO の合成素材の
//! 供給源として組み直したもの。
//!
//! 形: コインで加工機を買う → 時間経過で合成素材が生産される →
//! claim で受け取る（lazy 決済。ユーザー別常駐タスクも経過通知も無し）。
//! 生産物はコインではなく素材に限定する（コインを直接湧かせない）。
//! 加工機は原典の焼き釜と同じ使い捨てで、寿命（決済サイクル数）を
//! 使い切ると消える。価格は寿命までの総生産 EV のおよそ半分に置き、
//! 回し切れば元が取れて利益が残るようにしてある。
//!
//! 保存は core/general/items/items.py と同じ流儀: 専用 JSON（既定 data/workshop.json、
//! 環境変数 WORKSHOP_DATA_PATH で変更可）にメモリ主体＋バッチフラッシュ
//! ＋原子差し替え。アイテムの実増減は ItemStore 経由でのみ行う。
//! コインの実移動（加工機の購入）は呼び出し側（cogs/workshop.py）が
//! wallet の安全な経路で行う。

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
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
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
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

// from __future__ import annotations (compile-time only)

// import copy (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import threading (mapped)

// import time (mapped)

// import datetime (mapped)

// import pathlib (mapped)

// typing import (Any) (erased)

// project import `core.general.workshop` resolved via crate::

pub use crate::core::general::items::items::ItemError;
// UNIMPLEMENTED: project import `core.general.items.items` has unresolved symbol(s): ITEM_DEFS, ItemStore (core/general/workshop/workshop.py:35:0)

pub use crate::core::store_flush::DirtyFlushMixin;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.general.workshop.workshop"))
}

pub fn __data_MACHINE_TIERS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("small").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("name").to_string(),
                                serde_json::to_value(&("小型加工機")).unwrap(),
                            ),
                            (
                                ("price").to_string(),
                                serde_json::to_value(&(1400)).unwrap(),
                            ),
                            (
                                ("cycle_hours").to_string(),
                                serde_json::to_value(&(4)).unwrap(),
                            ),
                            (
                                ("storage_hours").to_string(),
                                serde_json::to_value(&(8)).unwrap(),
                            ),
                            (
                                ("lifespan_cycles").to_string(),
                                serde_json::to_value(&(36)).unwrap(),
                            ),
                            (
                                ("production").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(
                                            &((
                                                serde_json::Value::String(("scrap").to_string()),
                                                serde_json::to_value(&(70)).unwrap(),
                                            )),
                                        )
                                        .unwrap(),
                                        serde_json::to_value(
                                            &((
                                                serde_json::Value::String(
                                                    ("metal_piece").to_string(),
                                                ),
                                                serde_json::to_value(&(30)).unwrap(),
                                            )),
                                        )
                                        .unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("rare_item").to_string(),
                                serde_json::to_value(&("reinforced_alloy")).unwrap(),
                            ),
                            (
                                ("rare_rate").to_string(),
                                serde_json::to_value(&(0.0)).unwrap(),
                            ),
                            (
                                ("commission_slots").to_string(),
                                serde_json::to_value(&(1)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("auto").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("name").to_string(),
                                serde_json::to_value(&("自動加工機")).unwrap(),
                            ),
                            (
                                ("price").to_string(),
                                serde_json::to_value(&(5200)).unwrap(),
                            ),
                            (
                                ("cycle_hours").to_string(),
                                serde_json::to_value(&(6)).unwrap(),
                            ),
                            (
                                ("storage_hours").to_string(),
                                serde_json::to_value(&(12)).unwrap(),
                            ),
                            (
                                ("lifespan_cycles").to_string(),
                                serde_json::to_value(&(40)).unwrap(),
                            ),
                            (
                                ("production").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(
                                            &((
                                                serde_json::Value::String(("scrap").to_string()),
                                                serde_json::to_value(&(55)).unwrap(),
                                            )),
                                        )
                                        .unwrap(),
                                        serde_json::to_value(
                                            &((
                                                serde_json::Value::String(
                                                    ("metal_piece").to_string(),
                                                ),
                                                serde_json::to_value(&(30)).unwrap(),
                                            )),
                                        )
                                        .unwrap(),
                                        serde_json::to_value(
                                            &((
                                                serde_json::Value::String(
                                                    ("circuit_piece").to_string(),
                                                ),
                                                serde_json::to_value(&(10)).unwrap(),
                                            )),
                                        )
                                        .unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("rare_item").to_string(),
                                serde_json::to_value(&("reinforced_alloy")).unwrap(),
                            ),
                            (
                                ("rare_rate").to_string(),
                                serde_json::to_value(&(0.05)).unwrap(),
                            ),
                            (
                                ("commission_slots").to_string(),
                                serde_json::to_value(&(1)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ))
                    .clone(),
                ),
                (
                    ("large").to_string(),
                    (serde_json::Value::Object(
                        vec![
                            (
                                ("name").to_string(),
                                serde_json::to_value(&("大型加工機")).unwrap(),
                            ),
                            (
                                ("price").to_string(),
                                serde_json::to_value(&(9400)).unwrap(),
                            ),
                            (
                                ("cycle_hours").to_string(),
                                serde_json::to_value(&(8)).unwrap(),
                            ),
                            (
                                ("storage_hours").to_string(),
                                serde_json::to_value(&(24)).unwrap(),
                            ),
                            (
                                ("lifespan_cycles").to_string(),
                                serde_json::to_value(&(42)).unwrap(),
                            ),
                            (
                                ("production").to_string(),
                                serde_json::to_value(
                                    &((
                                        serde_json::to_value(
                                            &((
                                                serde_json::Value::String(("scrap").to_string()),
                                                serde_json::to_value(&(45)).unwrap(),
                                            )),
                                        )
                                        .unwrap(),
                                        serde_json::to_value(
                                            &((
                                                serde_json::Value::String(
                                                    ("metal_piece").to_string(),
                                                ),
                                                serde_json::to_value(&(30)).unwrap(),
                                            )),
                                        )
                                        .unwrap(),
                                        serde_json::to_value(
                                            &((
                                                serde_json::Value::String(
                                                    ("circuit_piece").to_string(),
                                                ),
                                                serde_json::to_value(&(13)).unwrap(),
                                            )),
                                        )
                                        .unwrap(),
                                    )),
                                )
                                .unwrap(),
                            ),
                            (
                                ("rare_item").to_string(),
                                serde_json::to_value(&("reinforced_alloy")).unwrap(),
                            ),
                            (
                                ("rare_rate").to_string(),
                                serde_json::to_value(&(0.12)).unwrap(),
                            ),
                            (
                                ("commission_slots").to_string(),
                                serde_json::to_value(&(2)).unwrap(),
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
        )
    })
}

pub const COMMISSION_HOURS: f64 = 2.0;

pub const COMMISSION_RARE_BOOST: f64 = 2.0;

pub const STREAK_BONUS_PER_DAY: f64 = 0.05;

pub const STREAK_BONUS_CAP: f64 = 0.25;

pub const STREAK_GRACE_DAYS: i64 = 1;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub fn _material_value(item_id: String) -> f64 {
    let mut definition = (ITEM_DEFS)
        .get(item_id.as_str())
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", item_id.as_str())))
        .clone();
    ((definition)
        .get("sell_price")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "sell_price")))
        .clone() as f64)
}

pub fn production_expected_value(tier_id: String) -> f64 {
    let mut tier = (__data_MACHINE_TIERS())
        .get(tier_id.as_str())
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", tier_id.as_str())))
        .clone();
    let mut total_weight = {
        let __v = ((tier)
            .get("production")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "production")))
            .clone());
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
    .map(|(_item, weight)| weight)
    .sum::<i64>();
    let mut normal_ev = {
        let __v = ((tier)
            .get("production")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "production")))
            .clone());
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
    .map(|(item_id, weight)| {
        __truediv((weight as f64), (total_weight as f64)) * _material_value(item_id)
    })
    .sum::<i64>();
    let mut rare_rate = ((tier)
        .get("rare_rate")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "rare_rate")))
        .clone() as f64);
    (1.0 - rare_rate) * normal_ev
        + rare_rate
            * _material_value(__str_of(
                &((tier)
                    .get("rare_item")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "rare_item")))
                    .clone()),
            ))
}

pub fn lifetime_expected_value(tier_id: String) -> f64 {
    let mut tier = (__data_MACHINE_TIERS())
        .get(tier_id.as_str())
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", tier_id.as_str())))
        .clone();
    production_expected_value(tier_id)
        * (((tier)
            .get("lifespan_cycles")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lifespan_cycles")))
            .clone() as i64) as f64)
}

pub fn lifetime_days(tier_id: String) -> f64 {
    let mut tier = (__data_MACHINE_TIERS())
        .get(tier_id.as_str())
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", tier_id.as_str())))
        .clone();
    __truediv(
        (((tier)
            .get("lifespan_cycles")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lifespan_cycles")))
            .clone() as i64) as f64)
            * ((tier)
                .get("cycle_hours")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "cycle_hours")))
                .clone() as f64),
        24.0,
    )
}

pub fn streak_bonus_rate(streak_days: i64) -> f64 {
    if streak_days <= 1 {
        return 0.0;
    }
    ((streak_days - 1 as f64) * STREAK_BONUS_PER_DAY).min(STREAK_BONUS_CAP)
}

pub fn _empty_state() -> Value {
    serde_json::Value::Object(
        vec![(
            ("users").to_string(),
            (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
        )]
        .into_iter()
        .collect(),
    )
}

pub fn _clean_state(raw: &Value) -> Value {
    let mut state = _empty_state();
    if !(raw.is_object()) {
        return state;
    }
    let mut users = __get(&raw, "users");
    if !(users.is_object()) {
        return state;
    }
    for (uid, entry) in users.as_object().unwrap().iter() {
        if !(entry.is_object()) {
            continue;
        }
        let mut machines: Vec<Value> = Vec::new();
        for machine in {
            let __v = ({
                let __v = (__get(&entry, "machines")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::to_value(&(vec![])).unwrap()
                }
            });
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
            if !(machine.is_object()) {
                continue;
            }
            let mut tier = __get(&machine, "tier");
            let mut anchor = __get(&machine, "anchor");
            if __data_MACHINE_TIERS().get(&tier).is_some() && (anchor.is_string()) {
                let mut lifespan = (((__data_MACHINE_TIERS())
                    .get((tier).as_str().unwrap_or(""))
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", tier)))
                    .clone())
                .get("lifespan_cycles")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "lifespan_cycles")))
                .clone() as i64);
                let mut raw_left = __get(&machine, "cycles_left");
                if (raw_left.is_boolean() || raw_left.is_i64() || raw_left.is_u64())
                    && !({
                        let _ = &{
                            let __v = &(raw_left);
                            if let Some(__b) = __v.as_bool() {
                                __b as i64
                            } else {
                                __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                            }
                        };
                        false
                    })
                {
                    let mut cycles_left = std::cmp::min(
                        std::cmp::max(
                            {
                                let __v = &(raw_left);
                                if let Some(__b) = __v.as_bool() {
                                    __b as i64
                                } else {
                                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                }
                            },
                            0,
                        ),
                        lifespan,
                    );
                } else {
                    let mut cycles_left = lifespan;
                }
                if cycles_left > 0 {
                    machines.push(serde_json::Value::Object(
                        vec![
                            (("tier").to_string(), (tier).clone()),
                            (
                                ("anchor").to_string(),
                                serde_json::to_value(&(anchor.as_str().unwrap().to_string()))
                                    .unwrap(),
                            ),
                            (
                                ("cycles_left").to_string(),
                                serde_json::to_value(&(cycles_left)).unwrap(),
                            ),
                        ]
                        .into_iter()
                        .collect(),
                    ));
                }
            }
        }
        let mut commissions: Vec<Value> = Vec::new();
        for job in {
            let __v = ({
                let __v = (__get(&entry, "commissions")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::to_value(&(vec![])).unwrap()
                }
            });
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
            if !(job.is_object()) {
                continue;
            }
            let (mut a, mut b, mut ready_at) =
                (__get(&job, "a"), __get(&job, "b"), __get(&job, "ready_at"));
            if (a.is_string())
                && (b.is_string())
                && ITEM_DEFS.get(&a.as_str().unwrap().to_string()).is_some()
                && ITEM_DEFS.get(&b.as_str().unwrap().to_string()).is_some()
                && (ready_at.is_string())
                && crate::core::general::workshop::craft::find_recipe(
                    a.as_str().unwrap().to_string(),
                    b.as_str().unwrap().to_string(),
                )
                .is_some()
            {
                commissions.push(serde_json::Value::Object(
                    vec![
                        (
                            ("a").to_string(),
                            serde_json::to_value(&(a.as_str().unwrap().to_string())).unwrap(),
                        ),
                        (
                            ("b").to_string(),
                            serde_json::to_value(&(b.as_str().unwrap().to_string())).unwrap(),
                        ),
                        (
                            ("ready_at").to_string(),
                            serde_json::to_value(&(ready_at.as_str().unwrap().to_string()))
                                .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ));
            }
        }
        let mut streak_raw = {
            let __v = (__get(&entry, "streak")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::Value::Object(vec![].into_iter().collect())
            }
        };
        let mut streak = serde_json::Value::Object(
            vec![
                (("days").to_string(), serde_json::to_value(&(0)).unwrap()),
                (("last").to_string(), serde_json::to_value(&(())).unwrap()),
            ]
            .into_iter()
            .collect(),
        );
        if (streak_raw.is_object()) {
            let mut days = __get(&streak_raw, "days");
            let mut last = __get(&streak_raw, "last");
            if (days.is_boolean() || days.is_i64() || days.is_u64())
                && {
                    let __v = &(days);
                    if let Some(__b) = __v.as_bool() {
                        __b as i64
                    } else {
                        __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                    }
                } > 0
                && (last.is_string())
            {
                streak = serde_json::Value::Object(
                    vec![
                        (
                            ("days").to_string(),
                            serde_json::to_value(
                                &({
                                    let __v = &(days);
                                    if let Some(__b) = __v.as_bool() {
                                        __b as i64
                                    } else {
                                        __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                    }
                                }),
                            )
                            .unwrap(),
                        ),
                        (
                            ("last").to_string(),
                            serde_json::to_value(&(last.as_str().unwrap().to_string())).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                );
            }
        }
        if __truthy(
            &({
                let __v = (machines).clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(__v)).unwrap()
                } else {
                    {
                        let __v = (commissions).clone();
                        if !(__v).is_empty() {
                            serde_json::to_value(&(__v)).unwrap()
                        } else {
                            (streak)
                                .get("days")
                                .unwrap_or_else(|| {
                                    __xlate_raise("KeyError", format!("'{}'", "days"))
                                })
                                .clone()
                        }
                    }
                }
            }),
        ) {
            (state)
                .get("users")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "users")))
                .clone()[format!("{}", uid)] = serde_json::to_value(
                &(serde_json::Value::Object(
                    vec![
                        (
                            ("machines").to_string(),
                            serde_json::to_value(&(machines)).unwrap(),
                        ),
                        (
                            ("commissions").to_string(),
                            serde_json::to_value(&(commissions)).unwrap(),
                        ),
                        (("streak").to_string(), (streak).clone()),
                    ]
                    .into_iter()
                    .collect(),
                )),
            )
            .unwrap();
        }
    }
    state
}

pub fn __data__DEFAULT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("data")
            .join("workshop.json")
    })
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"WORKSHOP_DATA_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            __data__DEFAULT_PATH()
        }
    })
}

// UNIMPLEMENTED: class WorkshopStore: inheritance from DirtyFlushMixin is not supported in v1 (core/general/workshop/workshop.py:209:0)

fn main() {}
