//! 編成ガチャ＋キャラ収集の単一の置き場。
//!
//! 原典（パンBot）の編成ガチャは characters.json 前提で、そのファイルは
//! 未共有かつ中身は他社IPのため使えない。ユーザー指示（2026-11-06）に
//! より、キャストは AGO BOT の人狼（core/game/jinrou/common.py の HELP_ROLES）
//! に出てくるアゴキャラ／役職をそのまま使う。全30役職を収録し、
//! レアリティは役職の格・希少さに寄せて付けた（上位職・発展職・陣営の
//! 要は高レア）。名前・陣営・説明は HELP_ROLES と一致させる（テストで
//! 突き合わせる）。
//!
//! 仕組み（AGO 側の設計）:
//! - レアリティ4段階（N/R/SR/SSR）。抽選は段階の重み → 段階内一様
//! - 10連は R 以上が1体確定
//! - かぶりはレアリティ別のコインへ自動変換する
//! - 編成は所持キャラから最大3体（お気に入り表示用）
//!
//! 保存は data/gacha.json（環境変数 GACHA_DATA_PATH で変更可）に
//! メモリ主体＋バッチフラッシュ＋原子差し替え。コインの支払いと
//! 変換の付与は cogs/gacha.py が wallet の CAS 経路で行う。

use std::collections::HashMap;

use std::path::PathBuf;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
fn __get_str(v: &serde_json::Value, k: &str, default: &str) -> String {
    v.get(k)
        .and_then(|x| x.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| default.to_string())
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

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.gacha.gacha"))
}

pub const SINGLE_PRICE: i64 = 500;

pub const TEN_PRICE: i64 = 4500;

pub const TEN_COUNT: i64 = 10;

pub const PARTY_MAX: i64 = 3;

pub const DUPLICATE_COINS: &[(&str, i64)] = &[("N", 50), ("R", 150), ("SR", 500), ("SSR", 2000)];

pub const RARITY_WEIGHTS: &[(&str, i64)] = &[("N", 50), ("R", 35), ("SR", 12), ("SSR", 3)];

pub const RARITY_ORDER: (&str, &str, &str, &str) = ("N", "R", "SR", "SSR");

pub const RARITY_POINTS: &[(&str, i64)] = &[("N", 1), ("R", 2), ("SR", 3), ("SSR", 4)];

pub const PARTY_BONUS_RATE_PER_POINT: f64 = 0.02;

pub const PITY_LIMIT: i64 = 90;

pub const HISTORY_REASON: &str = "gacha";

pub const HISTORY_REASON_DUP: &str = "gacha_dup";

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub fn __data__EMOJI_BY_ID() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    ("villager").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::AGOMUNI)).unwrap(),
                ),
                (
                    ("seer").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::URANAI)).unwrap(),
                ),
                (
                    ("medium").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::REIBAI)).unwrap(),
                ),
                (
                    ("great-medium").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::REIBAI)).unwrap(),
                ),
                (
                    ("knight").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::KISHI)).unwrap(),
                ),
                (
                    ("nyurou").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::NYUROU)).unwrap(),
                ),
                (
                    ("baker").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::PANYA)).unwrap(),
                ),
                (
                    ("maasai").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::MASAI)).unwrap(),
                ),
                (
                    ("werewolf").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::JINROU)).unwrap(),
                ),
                (
                    ("big-wolf").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::JINROU)).unwrap(),
                ),
                (
                    ("madman").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::KYOJIN)).unwrap(),
                ),
                (
                    ("fanatic").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::KYOJIN)).unwrap(),
                ),
                (
                    ("hage").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::HAGE)).unwrap(),
                ),
                (
                    ("menhera").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::MENHERA)).unwrap(),
                ),
                (
                    ("yandere").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::MENHERA)).unwrap(),
                ),
                (
                    ("agomuni-cannon").to_string(),
                    serde_json::to_value(&(crate::core::support::emojis::AGOMUNIMUNI)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

pub const _CAST: &[(&str, &str, &str, &str, &str)] = &[("villager", "一般通過あごむに", "村人陣営", "空気。", "N"), ("tough-muni", "タフむに", "村人陣営", "殺された時に最後の一撃で相手を道連れにする根性の一般通過。", "N"), ("nyurou", "入狼", "村人陣営", "人狼のような名前の村人。占われると黒判定が出る不幸なやつ。", "N"), ("baker", "パン屋", "村人陣営", "生きていれば朝にパンを配る。飯を食え。", "N"), ("marble-breaker", "ビー玉ブレイカー", "村人陣営", "占い師の判定が30%の確率でひっくり返る。", "N"), ("netizen", "ネット民", "村人陣営", "一般の役職と違い夜に発言でき昼に発言できない。", "N"), ("aho", "アホ", "村人陣営", "役職効果はなく村人陣営。占うと白判定となる。表示上はメンヘラ、ハゲ、狂人のいずれかに偽装されている。", "N"), ("slave", "奴隷", "村人陣営", "貴族とセットで発生。貴族が死ぬと代わりに死ぬ。貴族が誰か分かる。", "N"), ("seer", "占い師", "村人陣営", "毎晩1人を占える。安物のビー玉を使って白か黒かを見抜く。", "R"), ("medium", "霊媒師", "村人陣営", "昨日追放された者が白か黒か分かる。占い師とは商売敵なので中が悪い。", "R"), ("knight", "騎士", "村人陣営", "毎晩1人をつまようじで守る。自分は守れない不器用なやつ。", "R"), ("maasai", "マサイ族", "村人陣営", "夜に1人を観察する。もし対象が人狼なら襲撃を50%で回避する準備を整える。真偽は誰にもわからない。", "R"), ("madman", "狂人", "人狼陣営", "人狼の味方をする人間。人狼が誰かは知らないが、とにかく場を乱す。", "R"), ("hage", "ハゲ", "第三者陣営", "追放されたら勝利。髪の毛が観測できないバグのせいで目立ちすぎる。", "R"), ("noble", "貴族", "村人陣営", "奴隷とセットで発生。死亡判定を自動的に奴隷に肩代わりさせることができる（奴隷が存在する場合）。奴隷が誰か分かる。", "R"), ("lovers", "リア充", "村人陣営", "2人1組で存在し、お互いが誰かを知っている。片方が死ぬともう片方も道連れになる。実は片方が不倫しているが見た目が同じにしか見えないのでどちらかかは分からない", "R"), ("chairman", "議長", "村人陣営", "会議中に『スキップ』で議論を即終了→通常投票へ。ゲーム中一回だけ『強制投票』と発言すると議長専用の投票箱が設置され、議長が直接追放対象を選べる。", "R"), ("party-person", "陽キャ", "村人陣営", "毎晩1人をℳ𝓎𝒽ℴ𝓂ℯに連れ込む。相手が人狼/デカ狼なら陽キャが死ぬ。相手がメンヘラなら2人ともリア充に変化。それ以外は酔い潰してそのプレイヤーの夜のアクションをキャンセルする。", "R"), ("great-medium", "大霊媒師", "村人陣営", "霊媒師の上位職。追放者の白黒を自動通知に加え、夜に死者ならば誰でも調べられ役職まで判明する。", "SR"), ("trapper", "罠師", "村人陣営", "騎士の上位職。対象を守るだけでなく、狼が守った対象を襲撃した場合にその狼を返り討ちにする。", "SR"), ("big-wolf", "デカ狼", "人狼陣営", "占い師を賄賂で黙らせる人狼。占い師に白判定を出させる。霊媒師には黒と出る。", "SR"), ("fanatic", "狂信者", "人狼陣営", "人狼とデカ狼が誰かを知っている熱狂的なファン。人狼陣営の参謀。", "SR"), ("musician", "ミュージシャン", "村人陣営", "陽キャの発展職。ゲーム中1度だけ夜にパーティを開催してランダムに4人を招待できる。招待者は殺されなくなり夜のアクションもキャンセル。ただし人狼/デカ狼が混じっていた場合30%で招待者の中の非狼陣営が1人死亡。", "SR"), ("wankoro", "ワンころ", "第三者陣営", "最初に飼い主を決める。飼い主が死ぬかいない場合は野良化して人狼になる。占うと黒判定が出る。", "SR"), ("bat-muni", "コウモリむに", "第三者陣営", "ハゲの上位職。ただし最後まで生き残れば追加勝利できる。", "SR"), ("mokumoku", "もくもく", "第三者陣営", "ビー玉ブレイカーの発展職。3フェーズ全員の役職構成が非公開になる。死ぬと即時に役職構成が公開される。夜の行動ログももくもくになる", "SR"), ("werewolf", "人狼", "人狼陣営", "村人を食べる。仲間同士は誰が人狼か知っている。", "SSR"), ("menhera", "メンヘラ", "第三者陣営", "自分に関与した（占う、守る、食べる）者を物理的に消去する。占うと黒判定が出る。", "SSR"), ("yandere", "ヤンデレ", "人狼陣営", "メンヘラの発展職、人狼1人をランダムに選びその人狼に夜干渉した人間を殺す。", "SSR"), ("agomuni-cannon", "あごむに破道砲", "第三者陣営", "自爆して対象を道連れにする。さらにもう1人も誤発で巻き込む。（※3日目の夜以降に使用可能）", "SSR")];

pub fn __data_CHARACTER_BY_ID() -> &'static HashMap<Value, Value> {
    static DATA: std::sync::OnceLock<HashMap<Value, Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        CHARACTERS
            .iter()
            .map(|c| {
                (
                    (*c).get("id")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "id")))
                        .clone(),
                    (*c).clone(),
                )
            })
            .collect::<std::collections::HashMap<_, _>>()
    })
}

pub fn _roll_one(rng: __XlateRandom) -> Value {
    let mut rarities = (RARITY_WEIGHTS).iter().cloned().collect::<Vec<_>>();
    let mut weights = rarities
        .iter()
        .map(|r| {
            RARITY_WEIGHTS
                .iter()
                .find(|(__k, _)| *__k == (*r))
                .map(|(_, __v)| *__v)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", (*r))))
        })
        .collect::<Vec<_>>();
    let mut rarity = __xlate_index(&rng.choices(rarities), 0 as i64);
    rng.choice(
        &_BY_RARITY
            .get(&rarity)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rarity)))
            .clone(),
    )
}

pub fn roll_characters(rng: __XlateRandom, count: i64) -> Vec<Value> {
    let mut results = (0..std::cmp::max(0, (count as i64)))
        .collect::<Vec<i64>>()
        .iter()
        .map(|_| _roll_one(rng))
        .collect::<Vec<_>>();
    if __truthy(
        &({
            let __v = (count == TEN_COUNT).clone();
            if __v {
                {
                    let __v = (results).clone();
                    if !(__v).is_empty() {
                        serde_json::to_value(
                            &(results.iter().all(|c| {
                                (*c).get("rarity")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "rarity"))
                                    })
                                    .clone()
                                    .as_str()
                                    == Some("N")
                            })),
                        )
                        .unwrap()
                    } else {
                        serde_json::to_value(&(__v)).unwrap()
                    }
                }
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        let mut pool = ((_BY_RARITY
            .get("R")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "R")))
            .clone())
        .iter()
        .cloned()
        .chain(
            (_BY_RARITY
                .get("SR")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "SR")))
                .clone())
            .iter()
            .cloned(),
        )
        .collect::<Vec<_>>())
        .iter()
        .cloned()
        .chain(
            (_BY_RARITY
                .get("SSR")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "SSR")))
                .clone())
            .iter()
            .cloned(),
        )
        .collect::<Vec<_>>();
        results[-1 as usize] = rng.choice(&pool);
    }
    results
}

pub fn roll_pulls(rng: __XlateRandom, count: i64, mut pity: i64) -> (Vec<Value>, i64) {
    pity = std::cmp::max(0, (pity as i64));
    let mut results: Vec<Value> = Vec::<serde_json::Value>::new();
    for _ in 0..std::cmp::max(0, (count as i64)) {
        if pity + 1 >= PITY_LIMIT {
            results.push(
                rng.choice(
                    &_BY_RARITY
                        .get("SSR")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "SSR")))
                        .clone(),
                ),
            );
            pity = 0;
            continue;
        }
        let mut character = _roll_one(rng);
        results.push(character.clone());
        pity = if (character)
            .get("rarity")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "rarity")))
            .clone()
            .as_str()
            == Some("SSR")
        {
            0
        } else {
            pity + 1
        };
    }
    if __truthy(
        &({
            let __v = (count == TEN_COUNT).clone();
            if __v {
                {
                    let __v = (results).clone();
                    if !(__v).is_empty() {
                        serde_json::to_value(
                            &(results.iter().all(|c| {
                                (*c).get("rarity")
                                    .unwrap_or_else(|| {
                                        __xlate_raise("KeyError", format!("'{}'", "rarity"))
                                    })
                                    .clone()
                                    .as_str()
                                    == Some("N")
                            })),
                        )
                        .unwrap()
                    } else {
                        serde_json::to_value(&(__v)).unwrap()
                    }
                }
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        let mut pool = ((_BY_RARITY
            .get("R")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "R")))
            .clone())
        .iter()
        .cloned()
        .chain(
            (_BY_RARITY
                .get("SR")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "SR")))
                .clone())
            .iter()
            .cloned(),
        )
        .collect::<Vec<_>>())
        .iter()
        .cloned()
        .chain(
            (_BY_RARITY
                .get("SSR")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", "SSR")))
                .clone())
            .iter()
            .cloned(),
        )
        .collect::<Vec<_>>();
        results[-1 as usize] = rng.choice(&pool);
        if (__xlate_index(&results, -1 as i64))
            .get("rarity")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "rarity")))
            .clone()
            .as_str()
            == Some("SSR")
        {
            pity = 0;
        }
    }
    (results, pity)
}

pub fn party_power_of(party_ids: Vec<String>) -> i64 {
    let mut total = 0;
    for char_id in party_ids {
        let mut character = __data_CHARACTER_BY_ID()
            .get(&format!("{}", char_id))
            .cloned();
        if character.is_some() {
            total += RARITY_POINTS
                .iter()
                .find(|(__k, _)| {
                    *__k == (character.clone().unwrap())
                        .get("rarity")
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "rarity")))
                        .clone()
                })
                .map(|(_, __v)| *__v)
                .unwrap_or(0);
        }
    }
    total
}

pub fn character_line(character: &Value) -> String {
    let mut emoji = if __truthy(&(__get(&character, "emoji"))) {
        format!(
            "{} ",
            __str_of(
                &(character)
                    .get("emoji")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "emoji")))
                    .clone()
            )
        )
    } else {
        "".to_string()
    };
    format!(
        "{}**{}**（{}／{}）",
        emoji,
        __str_of(
            &(character)
                .get("name")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                .clone()
        ),
        __str_of(
            &(character)
                .get("rarity")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "rarity")))
                .clone()
        ),
        __str_of(
            &(character)
                .get("faction")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "faction")))
                .clone()
        )
    )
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
    if (users.is_object()) {
        for (uid, entry) in users.as_object().unwrap().iter() {
            if !(entry.is_object()) {
                continue;
            }
            let mut owned_raw = __get(&entry, "owned");
            let mut owned = serde_json::Value::Object(vec![].into_iter().collect());
            if (owned_raw.is_object()) {
                for (char_id, count) in owned_raw.as_object().unwrap().iter() {
                    if __data_CHARACTER_BY_ID().contains_key(char_id)
                        && (count.is_boolean() || count.is_i64() || count.is_u64())
                        && {
                            let __v = &(count);
                            if let Some(__b) = __v.as_bool() {
                                __b as i64
                            } else {
                                __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                            }
                        } > 0
                    {
                        owned[format!("{}", char_id)] = serde_json::to_value(
                            &({
                                let __v = &(count);
                                if let Some(__b) = __v.as_bool() {
                                    __b as i64
                                } else {
                                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                }
                            }),
                        )
                        .unwrap();
                    }
                }
            }
            let mut party_raw = __get(&entry, "party");
            let mut party = if (party_raw.is_array()) {
                __xlate_slice_vec(
                    &party_raw
                        .as_array()
                        .unwrap()
                        .clone()
                        .iter()
                        .filter(|char_id| {
                            ({
                                let _ = &party_raw.as_array().unwrap().clone();
                                true
                            }) && owned.get(&__str_of(&(**char_id))).is_some()
                        })
                        .map(|char_id| __str_of(&(*char_id)))
                        .collect::<Vec<_>>(),
                    None,
                    Some(PARTY_MAX as i64),
                    None,
                )
            } else {
                vec![]
            };
            let mut pulls = __get(&entry, "total_pulls");
            let mut pity = __get(&entry, "pity");
            (state)
                .get("users")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "users")))
                .clone()[format!("{}", uid)] = serde_json::to_value(
                &(serde_json::Value::Object(
                    vec![
                        (("owned").to_string(), (owned).clone()),
                        (
                            ("party").to_string(),
                            serde_json::to_value(&(party)).unwrap(),
                        ),
                        (
                            ("total_pulls").to_string(),
                            serde_json::to_value(
                                &(if (pulls.is_boolean() || pulls.is_i64() || pulls.is_u64()) && {
                                    let __v = &(pulls);
                                    if let Some(__b) = __v.as_bool() {
                                        __b as i64
                                    } else {
                                        __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                    }
                                }
                                    > 0
                                {
                                    serde_json::to_value(
                                        &({
                                            let __v = &(pulls);
                                            if let Some(__b) = __v.as_bool() {
                                                __b as i64
                                            } else {
                                                __v.as_i64()
                                                    .unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                            }
                                        } as i64),
                                    )
                                    .unwrap()
                                } else {
                                    serde_json::to_value(&(0)).unwrap()
                                }),
                            )
                            .unwrap(),
                        ),
                        (
                            ("pity").to_string(),
                            serde_json::to_value(
                                &(if (pity.is_boolean() || pity.is_i64() || pity.is_u64()) && {
                                    let __v = &(pity);
                                    if let Some(__b) = __v.as_bool() {
                                        __b as i64
                                    } else {
                                        __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                    }
                                } > 0
                                {
                                    serde_json::to_value(
                                        &({
                                            let __v = &(pity);
                                            if let Some(__b) = __v.as_bool() {
                                                __b as i64
                                            } else {
                                                __v.as_i64()
                                                    .unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                            }
                                        } as i64),
                                    )
                                    .unwrap()
                                } else {
                                    serde_json::to_value(&(0)).unwrap()
                                }),
                            )
                            .unwrap(),
                        ),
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
            .join("gacha.json")
    })
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"GACHA_DATA_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            __data__DEFAULT_PATH()
        }
    })
}

// UNIMPLEMENTED: class GachaStore: inheritance from DirtyFlushMixin is not supported in v1 (core/game/gacha/gacha.py:260:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut CHARACTERS: Vec<Value> = (_CAST)
            .iter()
            .cloned()
            .filter_map(|__comp_item| {
                let (char_id, name, faction, desc, rarity) = __comp_item.clone();
                Some(serde_json::Value::Object(
                    vec![
                        (
                            ("id").to_string(),
                            serde_json::to_value(&(char_id)).unwrap(),
                        ),
                        (("name").to_string(), serde_json::to_value(&(name)).unwrap()),
                        (
                            ("faction").to_string(),
                            serde_json::to_value(&(faction)).unwrap(),
                        ),
                        (("desc").to_string(), serde_json::to_value(&(desc)).unwrap()),
                        (
                            ("rarity").to_string(),
                            serde_json::to_value(&(rarity)).unwrap(),
                        ),
                        (
                            ("emoji").to_string(),
                            serde_json::to_value(&(__get_str(&__data__EMOJI_BY_ID(), char_id, "")))
                                .unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                ))
            })
            .iter()
            .cloned()
            .collect::<Vec<_>>();
        let mut _BY_RARITY: HashMap<String, Vec<Value>> = {
            let __t = (RARITY_ORDER);
            vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
        }
        .map(|rarity| {
            (
                rarity.to_string(),
                CHARACTERS
                    .iter()
                    .filter(|c| {
                        (**c)
                            .get("rarity")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "rarity")))
                            .clone()
                            .as_str()
                            == Some(rarity)
                    })
                    .map(|c| (*c).clone())
                    .collect::<Vec<_>>(),
            )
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
