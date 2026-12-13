//! 「星か爆弾か」（Skull 系ブラフ＆競りゲーム）の純ロジック。
//!
//! - 各自ディスク4枚（星3・爆弾1）を持つ。ラウンドでは順番に自分の前に
//!   1枚ずつ伏せて置いていく。置く代わりに「挑戦」を宣言すると競りが始まる。
//! - 競り: 宣言数（場の全ディスクからめくれる枚数）を +1 で競り上げ、パスで脱落。
//!   最高宣言者はまず自分の山から、次に他人の山を選んで上からめくる。
//! - 爆弾をめくったら失敗: 自分のディスクをランダムに1枚失う（全て失うと脱落）。
//!   宣言数ぶん全て星なら成功: マットを1枚返し、2回成功で勝利。
//! - v1簡略化: 失敗時の喪失ディスクは「相手が選ぶ」ではなくランダム（原典準拠の
//!   選択式はUI往復が増えるため。判断は実装ログに明記）。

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
fn __xlate_slice_indices(
    __len: i64,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<usize> {
    let __step = __step.unwrap_or(1);
    if __step == 0 {
        __xlate_raise("ValueError", "slice step cannot be zero".to_string());
    }
    let (__lower, __upper) = if __step > 0 {
        (0i64, __len)
    } else {
        (-1i64, __len - 1)
    };
    let mut __start = match __lo {
        None => {
            if __step > 0 {
                __lower
            } else {
                __upper
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let __stop = match __hi {
        None => {
            if __step > 0 {
                __upper
            } else {
                __lower
            }
        }
        Some(mut __v) => {
            if __v < 0 {
                __v += __len;
                if __v < __lower {
                    __v = __lower;
                }
            } else if __v > __upper {
                __v = __upper;
            }
            __v
        }
    };
    let mut __out = Vec::new();
    if __step > 0 {
        while __start < __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    } else {
        while __start > __stop {
            __out.push(__start as usize);
            __start += __step;
        }
    }
    __out
}
fn __xlate_slice_vec<T: Clone>(
    __xs: &[T],
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> Vec<T> {
    __xlate_slice_indices(__xs.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __xs[__i].clone())
        .collect()
}
fn __xlate_slice_str(
    __s: impl AsRef<str>,
    __lo: Option<i64>,
    __hi: Option<i64>,
    __step: Option<i64>,
) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    __xlate_slice_indices(__chars.len() as i64, __lo, __hi, __step)
        .into_iter()
        .map(|__i| __chars[__i])
        .collect()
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

pub const FLOWER: &str = "star";

pub const BOMB: &str = "bomb";

pub const START_DISCS: i64 = 4;

#[derive(Clone, Debug)]
pub struct HoshiGame {
    pub players: Vec<i64>,
    pub rng: __XlateRandom,
    pub owned: HashMap<i64, HashMap<String, i64>>,
    pub wins: HashMap<i64, i64>,
    pub eliminated: HashSet<i64>,
    pub phase: String,
    pub stacks: HashMap<i64, Vec<String>>,
    pub turn_order: Vec<i64>,
    pub turn_pos: i64,
    pub bids: HashMap<i64, i64>,
    pub passed: HashSet<i64>,
    pub challenger: Option<i64>,
    pub bid_amount: i64,
    pub flipped: Vec<(i64, String)>,
    pub winner: Option<i64>,
    pub last_loser: Option<i64>,
    pub _bid_pos: i64,
}
impl HoshiGame {
    pub fn __xlate_placeholder() -> Self {
        Self {
            players: Vec::new(),
            rng: __XlateRandom::new_seeded(0),
            owned: std::collections::HashMap::new(),
            wins: std::collections::HashMap::new(),
            eliminated: std::collections::HashSet::new(),
            phase: String::new(),
            stacks: std::collections::HashMap::new(),
            turn_order: Vec::new(),
            turn_pos: 0i64,
            bids: std::collections::HashMap::new(),
            passed: std::collections::HashSet::new(),
            challenger: None,
            bid_amount: 0i64,
            flipped: Vec::new(),
            winner: None,
            last_loser: None,
            _bid_pos: 0i64,
        }
    }
    pub fn new(players: Vec<i64>, rng: Option<__XlateRandom>) -> Self {
        let mut __this = Self {
            players: Vec::new(),
            rng: __XlateRandom::new_seeded(0),
            owned: std::collections::HashMap::new(),
            wins: std::collections::HashMap::new(),
            eliminated: std::collections::HashSet::new(),
            phase: String::new(),
            stacks: std::collections::HashMap::new(),
            turn_order: Vec::new(),
            turn_pos: 0i64,
            bids: std::collections::HashMap::new(),
            passed: std::collections::HashSet::new(),
            challenger: None,
            bid_amount: 0i64,
            flipped: Vec::new(),
            winner: None,
            last_loser: None,
            _bid_pos: 0i64,
        };
        if !({
            let __cmp_0 = ((players).len() as i64);
            (3 <= __cmp_0) && (__cmp_0 <= 6)
        }) {
            __xlate_raise("ValueError", format!("{}", "3〜6人必要です"));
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
        __this.owned = players
            .iter()
            .map(|uid| {
                (
                    (*uid),
                    serde_json::Value::Object(
                        vec![
                            ((FLOWER).to_string(), serde_json::to_value(&(3)).unwrap()),
                            ((BOMB).to_string(), serde_json::to_value(&(1)).unwrap()),
                        ]
                        .into_iter()
                        .collect(),
                    ),
                )
            })
            .collect::<std::collections::HashMap<_, _>>();
        __this.wins = players
            .iter()
            .map(|uid| ((*uid), 0))
            .collect::<std::collections::HashMap<_, _>>();
        __this.eliminated = std::collections::HashSet::new();
        __this.phase = "place".to_string();
        __this.stacks = players
            .iter()
            .map(|uid| ((*uid), vec![]))
            .collect::<std::collections::HashMap<_, _>>();
        __this.turn_order = Vec::<i64>::new();
        __this.turn_pos = 0;
        __this.bids = HashMap::new();
        __this.passed = std::collections::HashSet::new();
        __this.challenger = None;
        __this.bid_amount = 0;
        __this.flipped = Vec::<(i64, String)>::new();
        __this.winner = None;
        __this.last_loser = None;
        __this._start_round(__xlate_index(&__this.players, 0 as i64));
        __this
    }
    pub fn _alive(&mut self) -> Vec<i64> {
        self.players
            .iter()
            .filter(|uid| !self.eliminated.contains(&(**uid)))
            .map(|uid| (*uid))
            .collect::<Vec<_>>()
    }
    pub fn _start_round(&mut self, mut starter: i64) {
        let mut alive = self._alive();
        if !alive.contains(&(starter)) {
            starter = __xlate_index(&alive, 0 as i64);
        }
        let mut idx = {
            let __v = starter;
            match alive.iter().position(|__x| __x == &__v) {
                Some(__p) => __p as i64,
                None => __xlate_raise("ValueError", "value is not in list".to_string()),
            }
        };
        self.turn_order = (__xlate_slice_vec(&alive, Some(idx as i64), None, None))
            .iter()
            .cloned()
            .chain(
                (__xlate_slice_vec(&alive, None, Some(idx as i64), None))
                    .iter()
                    .cloned(),
            )
            .collect::<Vec<_>>();
        self.turn_pos = 0;
        self.stacks = self
            .players
            .iter()
            .map(|uid| ((*uid), vec![]))
            .collect::<std::collections::HashMap<_, _>>();
        self.bids = HashMap::new();
        self.passed = std::collections::HashSet::new();
        self.challenger = None;
        self.bid_amount = 0;
        self.flipped = Vec::<(i64, String)>::new();
        self.phase = "place".to_string();
    }
    pub fn current(&mut self) -> i64 {
        if self.phase.as_str() == "place" {
            return __xlate_index(
                &self.turn_order,
                __pymod(self.turn_pos, ((self.turn_order).len() as i64)) as i64,
            );
        }
        if self.phase.as_str() == "bid" {
            return self._bid_turn();
        }
        (self.challenger).unwrap()
    }
    pub fn total_on_table(&mut self) -> i64 {
        self.stacks
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .map(|s| ((s).len() as i64))
            .sum::<i64>()
    }
    pub fn place(&mut self, user_id: i64, kind: String) -> bool {
        if self.phase.as_str() != "place" || user_id != self.current() {
            return false;
        }
        if !(FLOWER.to_string(), BOMB.to_string()).contains(&kind)
            || self
                .owned
                .get(&user_id)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                .clone()
                .get(&kind)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", kind)))
                .clone()
                <= 0
        {
            return false;
        }
        self.owned
            .get(&user_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
            .clone()
            .get(&kind)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", kind)))
            .clone() -= 1;
        self.stacks
            .get(&user_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
            .clone()
            .push(kind.clone());
        self.turn_pos += 1;
        true
    }
    pub fn challenge(&mut self, user_id: i64, amount: i64) -> bool {
        if self.phase.as_str() != "place" || user_id != self.current() {
            return false;
        }
        if !(!(self
            .stacks
            .get(&user_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
            .clone())
        .is_empty())
        {
            return false;
        }
        if !({
            let __cmp_1 = amount;
            (1 <= __cmp_1) && (__cmp_1 <= self.total_on_table())
        }) {
            return false;
        }
        self.phase = "bid".to_string();
        self.challenger = Some(user_id);
        self.bid_amount = amount;
        self.bids = HashMap::from([(user_id, amount)]);
        self.passed = std::collections::HashSet::new();
        self._bid_pos = {
            let __v = user_id;
            match self.turn_order.iter().position(|__x| __x == &__v) {
                Some(__p) => __p as i64,
                None => __xlate_raise("ValueError", "value is not in list".to_string()),
            }
        };
        true
    }
    pub fn _bid_turn(&mut self) -> i64 {
        let mut order = self
            .turn_order
            .iter()
            .filter(|uid| !self.passed.contains(&(**uid)) && (**uid) != self.challenger)
            .map(|uid| (*uid))
            .collect::<Vec<_>>();
        let mut alive_order = self.turn_order;
        let mut start = {
            let __v = (self.challenger).unwrap();
            match alive_order.iter().position(|__x| __x == &__v) {
                Some(__p) => __p as i64,
                None => __xlate_raise("ValueError", "value is not in list".to_string()),
            }
        };
        for step in 1..((alive_order).len() as i64) + 1 {
            let mut uid = __xlate_index(
                &alive_order,
                __pymod(start + step, ((alive_order).len() as i64)) as i64,
            );
            if !self.passed.contains(&uid) && uid != self.challenger {
                return uid;
            }
        }
        (self.challenger).unwrap()
    }
    pub fn raise_bid(&mut self, user_id: i64, amount: i64) -> bool {
        if self.phase.as_str() != "bid" || user_id != self._bid_turn() {
            return false;
        }
        if !({
            let __cmp_2 = amount;
            (self.bid_amount < __cmp_2) && (__cmp_2 <= self.total_on_table())
        }) {
            return false;
        }
        self.bid_amount = amount;
        self.bids.insert(user_id, amount);
        self.challenger = Some(user_id);
        if amount >= self.total_on_table() {
            self.phase = "reveal".to_string();
        }
        true
    }
    pub fn pass_bid(&mut self, user_id: i64) -> bool {
        if self.phase.as_str() != "bid" || user_id != self._bid_turn() {
            return false;
        }
        {
            self.passed.insert(user_id);
        };
        let mut remaining = self
            .turn_order
            .iter()
            .filter(|uid| !self.passed.contains(&(**uid)) && (**uid) != self.challenger)
            .map(|uid| (*uid))
            .collect::<Vec<_>>();
        if !(!(remaining).is_empty()) {
            self.phase = "reveal".to_string();
        }
        true
    }
    pub fn flip(&mut self, user_id: i64, target: i64) -> Value {
        if self.phase.as_str() != "reveal" || user_id != self.challenger {
            return serde_json::Value::Object(
                vec![(("ok").to_string(), serde_json::to_value(&(false)).unwrap())]
                    .into_iter()
                    .collect(),
            );
        }
        if __truthy(
            &({
                let __v = (self
                    .stacks
                    .get(&user_id)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                    .clone())
                .clone();
                if !(__v).is_empty() {
                    serde_json::to_value(&(target != user_id)).unwrap()
                } else {
                    serde_json::to_value(&(__v)).unwrap()
                }
            }),
        ) {
            return serde_json::Value::Object(
                vec![
                    (("ok").to_string(), serde_json::to_value(&(false)).unwrap()),
                    (
                        ("reason").to_string(),
                        serde_json::to_value(&("まず自分の山からめくってください")).unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            );
        }
        if !self.stacks.contains_key(&target)
            || !(!(self
                .stacks
                .get(&target)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", target)))
                .clone())
            .is_empty())
        {
            return serde_json::Value::Object(
                vec![(("ok").to_string(), serde_json::to_value(&(false)).unwrap())]
                    .into_iter()
                    .collect(),
            );
        }
        let mut kind = self
            .stacks
            .get(&target)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", target)))
            .clone()
            .pop()
            .unwrap();
        self.flipped.push((target, kind));
        if kind.as_str() == BOMB {
            return self._fail(user_id);
        }
        if ((self
            .flipped
            .iter()
            .filter_map(|__comp_item| {
                let (_, k) = __comp_item.clone();
                if k.as_str() == FLOWER {
                    Some(1)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>())
        .len() as i64)
            >= self.bid_amount
        {
            return self._succeed(user_id);
        }
        serde_json::Value::Object(
            vec![
                (("ok").to_string(), serde_json::to_value(&(true)).unwrap()),
                (("kind").to_string(), serde_json::to_value(&(kind)).unwrap()),
                (
                    ("done").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn _discard_random(&mut self, user_id: i64) -> Option<String> {
        let mut pool = vec![];
        for kind in {
            let __t = ((FLOWER.to_string(), BOMB.to_string()));
            vec![__t.0.clone(), __t.1.clone()].into_iter()
        } {
            pool.extend({
                let __seq = (vec![kind]);
                let __n = (self
                    .owned
                    .get(&user_id)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                    .clone()
                    .get(&kind)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", kind)))
                    .clone())
                .max(0) as usize;
                __seq
                    .iter()
                    .cloned()
                    .cycle()
                    .take(__seq.len() * __n)
                    .collect::<Vec<_>>()
            });
            pool.extend({
                let __seq = (vec![kind]);
                let __n = ({
                    let __v = kind;
                    self.stacks
                        .get(&user_id)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                        .clone()
                        .iter()
                        .filter(|__x| *__x == &__v)
                        .count() as i64
                })
                .max(0) as usize;
                __seq
                    .iter()
                    .cloned()
                    .cycle()
                    .take(__seq.len() * __n)
                    .collect::<Vec<_>>()
            });
            pool.extend({
                let __seq = (vec![kind]);
                let __n = (self
                    .flipped
                    .iter()
                    .filter(|(owner, k)| owner == user_id && k == kind)
                    .count() as i64)
                    .max(0) as usize;
                __seq
                    .iter()
                    .cloned()
                    .cycle()
                    .take(__seq.len() * __n)
                    .collect::<Vec<_>>()
            });
        }
        if !(!(pool).is_empty()) {
            return { None };
        }
        let mut lost = self.rng.choice(&pool);
        let mut flipped_idx = self
            .flipped
            .iter()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x.clone()))
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .filter_map(|__comp_item| {
                let (i, (owner, k)) = __comp_item.clone();
                if owner == user_id && k == lost {
                    Some(i)
                } else {
                    None
                }
            })
            .into_iter()
            .next()
            .unwrap_or(());
        if flipped_idx.is_some() {
            // UNIMPLEMENTED: statement Delete is not supported in v1 (core/game/hoshi/hoshi.py:168:12)
        } else if self
            .stacks
            .get(&user_id)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
            .clone()
            .contains(&(lost))
        {
            {
                let __v = lost;
                match self
                    .stacks
                    .get(&user_id)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                    .clone()
                    .iter()
                    .position(|__x| __x == &__v)
                {
                    Some(__p) => {
                        self.stacks
                            .get(&user_id)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                            .clone()
                            .remove(__p);
                    }
                    None => {
                        __xlate_raise("ValueError", "list.remove(x): x not in list".to_string())
                    }
                }
            };
        } else {
            self.owned
                .get(&user_id)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", user_id)))
                .clone()
                .get(&lost)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", lost)))
                .clone() -= 1;
        }
        lost
    }
    pub fn _return_stacks(&mut self) {
        for (uid, stack) in self.stacks.iter() {
            for kind in stack {
                self.owned
                    .get(&uid)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", uid)))
                    .clone()
                    .get(&kind)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", kind)))
                    .clone() += 1;
            }
            self.stacks.insert(uid, vec![]);
        }
        for (owner, kind) in self.flipped {
            self.owned
                .get(&owner)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", owner)))
                .clone()
                .get(&kind)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", kind)))
                .clone() += 1;
        }
        self.flipped = Vec::<(i64, String)>::new();
    }
    pub fn _fail(&mut self, challenger: i64) -> Value {
        let mut lost = self._discard_random(challenger);
        self._return_stacks();
        let mut total = self
            .owned
            .get(&challenger)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", challenger)))
            .clone()
            .values()
            .cloned()
            .collect::<Vec<_>>()
            .iter()
            .cloned()
            .sum::<i64>();
        self.last_loser = Some(challenger);
        if total <= 0 {
            {
                self.eliminated.insert(challenger);
            };
        }
        let mut alive = self._alive();
        if ((alive).len() as i64) == 1 {
            self.phase = "done".to_string();
            self.winner = Some(__xlate_index(&alive, 0 as i64));
        } else {
            let mut nxt = if !self.eliminated.contains(&challenger) {
                challenger
            } else {
                __xlate_index(&alive, 0 as i64)
            };
            self._start_round(nxt);
        }
        serde_json::Value::Object(
            vec![
                (("ok").to_string(), serde_json::to_value(&(true)).unwrap()),
                (("kind").to_string(), serde_json::to_value(&(BOMB)).unwrap()),
                (("done").to_string(), serde_json::to_value(&(true)).unwrap()),
                (
                    ("success").to_string(),
                    serde_json::to_value(&(false)).unwrap(),
                ),
                (("lost").to_string(), serde_json::to_value(&(lost)).unwrap()),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn _succeed(&mut self, challenger: i64) -> Value {
        self.wins
            .get(&challenger)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", challenger)))
            .clone() += 1;
        self._return_stacks();
        if self
            .wins
            .get(&challenger)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", challenger)))
            .clone()
            >= 2
        {
            self.phase = "done".to_string();
            self.winner = Some(challenger);
        } else {
            self._start_round(challenger);
        }
        serde_json::Value::Object(
            vec![
                (("ok").to_string(), serde_json::to_value(&(true)).unwrap()),
                (
                    ("kind").to_string(),
                    serde_json::to_value(&(FLOWER)).unwrap(),
                ),
                (("done").to_string(), serde_json::to_value(&(true)).unwrap()),
                (
                    ("success").to_string(),
                    serde_json::to_value(&(true)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
}

fn main() {}
