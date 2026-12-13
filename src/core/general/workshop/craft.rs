//! 合成（クラフト）のレシピ定義と実行ロジックの単一の置き場。
//!
//! パンBot 資産移植 Phase 3。原典の「2アイテム合成＋確率テーブル＋
//! ハズレ素材に出口がある段階式チェーン」という構造を採る。チェーンの
//! 最終到達点は原典のロールではなく、レアアイテム「アゴコア」
//! （コレクション＋高額 buyback）に替えてある。
//!
//! 2026-11-06 の軸足合わせ（ユーザー指示）で、確率構造とチェーンの
//! 骨格を原典に寄せ直した:
//! - 同種ペアの段階登りは原典の文法（次段 65% / 飛び級 5% / ゴミ 30%）
//! - 最下位ペアは原典 ゴミ×ゴミ の配分（レア 15% / 基本素材 25% /
//!   ゴミ 60%）＝スクラップに出口と循環がある
//! - 終端ペアは「当たれば大きいが大抵は崩れる」原典の深い宝くじ型
//!   （成功 1〜10% 級＋残りは低位素材）も置く
//! - レシピはユーザーに見せない（発見が仕様）。公開/隠しの区別は
//!   内部実装だけの話で、パネルには一切出さない
//!
//! 設計の要点:
//! - レシピは宣言的定義（入力ペアは順序なし、結果は重み付きテーブル）。
//!   失敗時は主にスクラップ等の低位素材が返るので、素材が消えて
//!   終わりにならない（原典の「ゴミに出口がある」感触の再現）。
//! - 合成は ItemStore の remove → add で行い、保存則を保つ。素材不足は
//!   remove の前に所持数を数えて判定し、ItemError で何も変えない。
//! - コイン手数料は v1 では取らない。素材の消費自体がシンクになる。
//! - レシピはユーザーに一切見せない（原典も対応表を出さなかった。
//!   発見するのが仕様）。hidden=True は内部分類としてだけ残す。
//! - 委託加工（core/general/workshop/workshop.py）は同じテーブルを rare 重み倍率つきで
//!   引く。rare=True の結果行が「レア結果」で、倍率の対象になる。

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

// import datetime (mapped)

// typing import (Any) (erased)

pub use crate::core::general::items::items::ItemError;
// UNIMPLEMENTED: project import `core.general.items.items` has unresolved symbol(s): ITEM_DEFS, ItemStore (core/general/workshop/craft.py:37:0)

pub fn __data_RECIPES() -> &'static Vec<Value> {
    static DATA: std::sync::OnceLock<Vec<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("scrap").to_string()),
                                serde_json::Value::String(("scrap").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(60)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("scrap").to_string()),
                                serde_json::Value::String(("metal_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("scrap").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("scrap").to_string()),
                                serde_json::Value::String(("gold_scrap").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(60)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("metal_piece").to_string()),
                                serde_json::Value::String(("metal_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("alloy_plate").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("circuit_piece").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_board").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("alloy_plate").to_string()),
                                serde_json::Value::String(("alloy_plate").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("circuit_board").to_string()),
                                serde_json::Value::String(("circuit_board").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("precision_parts").to_string()),
                                serde_json::Value::String(("precision_parts").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(50)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_frame").to_string()),
                                serde_json::Value::String(("reinforced_frame").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("metal_piece").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_board").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("alloy_plate").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("metal_piece").to_string()),
                                serde_json::Value::String(("gold_scrap").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("metal_piece").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("alloy_plate").to_string()),
                                serde_json::Value::String(("metal_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("alloy_plate").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("alloy_plate").to_string()),
                                serde_json::Value::String(("circuit_board").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("circuit_board").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_board").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("precision_parts").to_string()),
                                serde_json::Value::String(("circuit_board").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("computing_unit").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("circuit_board").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                                serde_json::Value::String(("metal_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("alloy_plate").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                                serde_json::Value::String(("circuit_piece").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_frame").to_string()),
                                serde_json::Value::String(("precision_parts").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(45)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("reinforced_frame").to_string()),
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(false)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_frame").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(40)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(35)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("mystery_crystal").to_string()),
                                serde_json::Value::String(("reinforced_alloy").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("reinforced_alloy").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(50)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("mystery_crystal").to_string()),
                                serde_json::Value::String(("precision_parts").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("precision_parts").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(65)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(25)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("gold_scrap").to_string()),
                                serde_json::Value::String(("gold_scrap").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("platinum_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(3)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("gold_scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(17)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(10)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(50)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("mystery_crystal").to_string()),
                                serde_json::Value::String(("mystery_crystal").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(5)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("mystery_crystal").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(15)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("scrap").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(80)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
            serde_json::Value::Object(
                vec![
                    (
                        ("inputs").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::Value::String(("computing_unit").to_string()),
                                serde_json::Value::String(("ago_core").to_string()),
                            )),
                        )
                        .unwrap(),
                    ),
                    (
                        ("hidden").to_string(),
                        serde_json::to_value(&(true)).unwrap(),
                    ),
                    (
                        ("outcomes").to_string(),
                        serde_json::to_value(
                            &((
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(
                                            ("enhanced_ago_core").to_string(),
                                        ),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(20)).unwrap(),
                                        serde_json::to_value(&(true)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("ago_core").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(50)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                                serde_json::to_value(
                                    &((
                                        serde_json::Value::String(("computing_unit").to_string()),
                                        serde_json::to_value(&(1)).unwrap(),
                                        serde_json::to_value(&(30)).unwrap(),
                                        serde_json::to_value(&(false)).unwrap(),
                                    )),
                                )
                                .unwrap(),
                            )),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ),
        )
    })
}

pub fn recipe_key(item_a: String, item_b: String) -> (String, String) {
    if item_a <= item_b {
        (item_a, item_b)
    } else {
        (item_b, item_a)
    }
}

pub fn find_recipe(item_a: String, item_b: String) -> Option<Value> {
    _RECIPES_BY_KEY.get(&recipe_key(item_a, item_b)).cloned()
}

pub fn public_recipes() -> Vec<Value> {
    __data_RECIPES()
        .iter()
        .cloned()
        .filter(|recipe| {
            !(__truthy(
                &((recipe)
                    .get("hidden")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hidden")))
                    .clone()),
            ))
        })
        .map(|recipe| recipe)
        .iter()
        .cloned()
        .collect::<Vec<_>>()
}

pub fn hidden_recipes() -> Vec<Value> {
    __data_RECIPES()
        .iter()
        .cloned()
        .filter(|recipe| {
            __truthy(
                &((recipe)
                    .get("hidden")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "hidden")))
                    .clone()),
            )
        })
        .map(|recipe| recipe)
        .iter()
        .cloned()
        .collect::<Vec<_>>()
}

pub fn craftable_item_ids() -> HashSet<String> {
    let mut ids: HashSet<String> = {
        let __src: HashSet<Value> = (std::collections::HashSet::new());
        __src
            .into_iter()
            .map(|__x| __str_of(&(__x)))
            .collect::<HashSet<String>>()
    };
    for recipe in __data_RECIPES() {
        ids.extend(
            (recipe)
                .get("inputs")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "inputs")))
                .clone()
                .iter()
                .cloned(),
        );
    }
    ids.iter()
        .cloned()
        .collect::<std::collections::HashSet<_>>()
}

pub const RARE_BOOST_CAP: f64 = 3.0;

pub fn combine_rare_boost(factors: Vec<f64>) -> f64 {
    let mut boost = 1.0;
    for factor in factors {
        boost *= (factor as f64);
    }
    (boost).min(RARE_BOOST_CAP)
}

pub fn outcome_weights(recipe: &Value, rare_boost: f64) -> Vec<f64> {
    {
        let __v = ((recipe)
            .get("outcomes")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcomes")))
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
    .filter_map(|__comp_item| {
        let (_item_id, _count, weight, rare) = __comp_item.clone();
        Some((weight as f64) * (if rare { rare_boost } else { 1.0 }))
    })
    .collect::<Vec<_>>()
}

pub fn roll_outcome(recipe: &Value, rng: __XlateRandom, rare_boost: f64) -> (String, i64) {
    let mut weights = outcome_weights(recipe, rare_boost);
    let mut total = weights.iter().cloned().sum::<i64>();
    let mut pick = rng.random() * total;
    let mut cumulative = 0.0;
    for ((item_id, count, _weight, _rare), effective) in {
        let __v = ((recipe)
            .get("outcomes")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcomes")))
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
    .zip(weights.iter())
    .map(|(__a, __b)| (__a.clone(), __b.clone()))
    .collect::<Vec<_>>()
    {
        cumulative += effective;
        if pick < cumulative {
            return (item_id, count);
        }
    }
    let (mut item_id, mut count, mut _w, mut _r) = ((recipe)
        .get("outcomes")
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcomes")))
        .clone())
    .get((-1) as usize)
    .unwrap_or_else(|| __xlate_raise("IndexError", "list index out of range".to_string()))
    .clone();
    (__str_of(&(item_id)), (count).as_i64().unwrap())
}

pub fn consume_inputs(
    mut store: crate::core::general::items::items::ItemStore,
    user_id: String,
    item_a: String,
    item_b: String,
    now: Option<__XlateDatetime>,
) {
    if item_a == item_b {
        if store.count(user_id, item_a, now) < 2 {
            __xlate_raise(
                "ItemError",
                format!(
                    "{}",
                    format!(
                        "{}が2個必要です。",
                        __str_of(
                            &((ITEM_DEFS)
                                .get(item_a.as_str())
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", item_a.as_str())
                                ))
                                .clone())
                            .get("name")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                            .clone()
                        )
                    )
                ),
            );
        }
        store.remove(user_id, item_a, 2, now);
        return;
    }
    for item_id in {
        let __t = ((item_a, item_b));
        vec![__t.0.clone(), __t.1.clone()].into_iter()
    } {
        if store.count(user_id, item_id, now) < 1 {
            __xlate_raise(
                "ItemError",
                format!(
                    "{}",
                    format!(
                        "{}が不足しています。",
                        __str_of(
                            &((ITEM_DEFS)
                                .get(item_id.as_str())
                                .unwrap_or_else(|| __xlate_raise(
                                    "KeyError",
                                    format!("'{}'", item_id.as_str())
                                ))
                                .clone())
                            .get("name")
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "name")))
                            .clone()
                        )
                    )
                ),
            );
        }
    }
    let mut removed: Vec<String> = Vec::<String>::new();
    // UNIMPLEMENTED: except handler for unmodeled exception `ItemError` is unsupported (inheritance hierarchy cannot be verified statically) (core/general/workshop/craft.py:224:4)
}

pub fn execute_craft(
    mut store: crate::core::general::items::items::ItemStore,
    user_id: String,
    item_a: String,
    item_b: String,
    rng: Option<__XlateRandom>,
    now: Option<__XlateDatetime>,
    rare_boost: f64,
) -> Value {
    if !ITEM_DEFS.get(&item_a).is_some() || !ITEM_DEFS.get(&item_b).is_some() {
        __xlate_raise("ItemError", format!("{}", "そのアイテムは存在しません。"));
    }
    let mut recipe = find_recipe(item_a, item_b);
    if recipe.is_none() {
        __xlate_raise(
            "ItemError",
            format!("{}", "その組み合わせでは何も作れません。"),
        );
    }
    consume_inputs(store, user_id, item_a, item_b, now);
    let (mut item_id, mut count) = roll_outcome(
        &(recipe.clone().unwrap()),
        {
            let __v = (rng).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                __XlateRandom::new_unseeded()
            }
        },
        rare_boost,
    );
    store.add(user_id, item_id, count, (), now);
    let mut rare = {
        let __v = ((recipe.clone().unwrap())
            .get("outcomes")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "outcomes")))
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
    .any(|(row_item, _c, _w, row_rare)| row_item == item_id && row_rare);
    serde_json::Value::Object(
        vec![
            (
                ("inputs").to_string(),
                serde_json::to_value(&(recipe_key(item_a, item_b))).unwrap(),
            ),
            (
                ("item").to_string(),
                serde_json::to_value(&(item_id)).unwrap(),
            ),
            (
                ("count").to_string(),
                serde_json::to_value(&(count)).unwrap(),
            ),
            (("rare").to_string(), serde_json::to_value(&(rare)).unwrap()),
            (("recipe").to_string(), (recipe.clone().unwrap()).clone()),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _RECIPES_BY_KEY: HashMap<(String, String), Value> = __data_RECIPES().iter().map(|recipe| (todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature"), ((*recipe)).clone())).collect::<std::collections::HashMap<_, _>>();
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
