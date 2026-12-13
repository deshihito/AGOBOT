//! /game のポーカー（5枚ドロー、チップ制テーブル）。
//!
//! 旧版は賭けなし・交換1回で終わる役比べだけだったため、チップ制の
//! テーブル形式に作り替えた（/game 提案 A3）。
//!
//! - バイイン: AGOコイン → チップ（等価、100 / 500 / 1000 の段階制）。
//!   wallet の CAS 更新（_change_balance）と transaction_history
//!   （reason: poker_buyin / poker_cashout）を必ず通す。チップの精算は
//!   ハンド単位で完結し、持ち越しはテーブル（セッション）内のみ。
//!   退出・テーブル終了時は残チップを必ずコインに戻す。
//! - 再起動対策: 対局そのものは復旧しない（core/game/hub/game_restore.py の対象外）が、
//!   預かっているチップは data/poker_chips.json の台帳に都度記録し、
//!   起動時に未精算分を全額返金する（cogs/gambling.py の未完了セッション
//!   返金と同じ考え方）。台帳の1人あたり金額は「スタック＋ハンド中の
//!   自分の拠出」で、ハンドの途中で再起動しても本人の拠出はそのまま戻る。
//! - ハンドの流れ: アンティ → 配札 → ベット1ラウンド（順番制、
//!   コール / レイズ / フォールド）→ 交換1回 → ショーダウン。
//!   ポットはサイドポット方式で分配し、レーキとして各勝者の受取から
//!   5%（切り捨て）を消却する（インフレ対策）。
//! - ハンドの勝者（ポットを獲得した全員）は core/game/hub/party_ranking.py に
//!   ハンド勝利数として記録する。
//! - AI tools からの起動（game:poker）: 起動自体はコインを動かさず、
//!   バイインは参加者本人のボタン操作でのみ行うため、数字当て・
//!   じゃんけん（賭け金は既定0）と同じく AI_BLOCKED には入れない。

use std::collections::HashMap;

use std::collections::HashSet;

use std::path::PathBuf;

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

// ===== discord.py Cog/Bot registration runtime (2.7.1 metadata) =====
#[derive(Clone, Debug)]
#[allow(dead_code)]
struct __XlateCog {
    meta: serde_json::Value,
}
#[allow(dead_code)]
impl __XlateCog {
    fn new(meta: serde_json::Value) -> Self {
        Self { meta }
    }
    fn placeholder() -> Self {
        Self {
            meta: serde_json::Value::Null,
        }
    }
    fn get_qualified_name(&self) -> String {
        self.meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
    fn get_description(&self) -> String {
        self.meta
            .get("description")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string()
    }
}
impl PartialEq for __XlateCog {
    fn eq(&self, __other: &Self) -> bool {
        self.meta == __other.meta
    }
}
impl std::fmt::Display for __XlateCog {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Cog {}>", self.get_qualified_name())
    }
}
// Merge a base Cog's registration metadata with a subclass's own:
// qualified_name/description come from the subclass; prefix and
// app commands are inherited and overridden by name (keeping the
// base position, as discord.py collects them through the MRO);
// listeners accumulate base-first.
#[allow(dead_code)]
fn __xlate_cog_meta_merge(
    __base: serde_json::Value,
    __own: serde_json::Value,
) -> serde_json::Value {
    if __base.is_null() {
        return __own;
    }
    let __merge_named = |__key: &str| -> serde_json::Value {
        let mut __out: Vec<serde_json::Value> = Vec::new();
        if let Some(__arr) = __base.get(__key).and_then(|__v| __v.as_array()) {
            __out.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __own.get(__key).and_then(|__v| __v.as_array()) {
            for __item in __arr {
                let __name = __item
                    .get("name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default();
                if let Some(__pos) = __out.iter().position(|__e| {
                    __e.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        == __name
                }) {
                    __out[__pos] = __item.clone();
                } else {
                    __out.push(__item.clone());
                }
            }
        }
        serde_json::Value::Array(__out)
    };
    let mut __listeners: Vec<serde_json::Value> = Vec::new();
    if let Some(__arr) = __base.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    if let Some(__arr) = __own.get("listeners").and_then(|__v| __v.as_array()) {
        __listeners.extend(__arr.iter().cloned());
    }
    let mut __m = serde_json::Map::new();
    __m.insert(
        "qualified_name".to_string(),
        __own
            .get("qualified_name")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert(
        "description".to_string(),
        __own
            .get("description")
            .cloned()
            .unwrap_or(serde_json::Value::Null),
    );
    __m.insert("commands".to_string(), __merge_named("commands"));
    __m.insert("app_commands".to_string(), __merge_named("app_commands"));
    __m.insert(
        "listeners".to_string(),
        serde_json::Value::Array(__listeners),
    );
    serde_json::Value::Object(__m)
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateCommandTree(std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>);
#[allow(dead_code)]
impl __XlateCommandTree {
    fn add_command(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __cmds = self.0.borrow_mut();
        if __cmds.iter().any(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__cmds);
            __xlate_raise(
                "CommandAlreadyRegistered",
                format!("Command '{}' already registered.", __name),
            );
        }
        __cmds.push(__meta);
    }
    fn remove_command(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __cmds = self.0.borrow_mut();
        if let Some(__pos) = __cmds.iter().position(|__c| {
            __c.get("name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            Some(__cmds.remove(__pos))
        } else {
            None
        }
    }
    fn get_commands(&self) -> Vec<serde_json::Value> {
        self.0.borrow().clone()
    }
}
impl PartialEq for __XlateCommandTree {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateCommandTree {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<CommandTree commands={}>", self.0.borrow().len())
    }
}
#[allow(dead_code)]
struct __XlateBotInner {
    command_prefix: serde_json::Value,
    cogs: Vec<serde_json::Value>,
    commands: Vec<serde_json::Value>,
    app_commands: std::rc::Rc<std::cell::RefCell<Vec<serde_json::Value>>>,
    listeners: Vec<serde_json::Value>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateBot(std::rc::Rc<std::cell::RefCell<__XlateBotInner>>);
#[allow(dead_code)]
impl __XlateBot {
    fn new(command_prefix: serde_json::Value, help_command: bool) -> Self {
        let mut __commands: Vec<serde_json::Value> = Vec::new();
        if help_command {
            // discord.py's default help command, registered before
            // any cog command (oracle-measured metadata).
            let mut __m = serde_json::Map::new();
            __m.insert("name".to_string(), serde_json::json!("help"));
            __m.insert("aliases".to_string(), serde_json::json!([]));
            __m.insert("help".to_string(), serde_json::json!("Shows this message"));
            __m.insert("brief".to_string(), serde_json::Value::Null);
            __m.insert("description".to_string(), serde_json::json!(""));
            __m.insert("usage".to_string(), serde_json::Value::Null);
            __m.insert("hidden".to_string(), serde_json::json!(false));
            __m.insert("enabled".to_string(), serde_json::json!(true));
            __m.insert(
                "params".to_string(),
                serde_json::json!([{
                    "name": "command",
                    "annotation": "Optional[str]",
                    "required": false,
                    "has_default": true,
                    "default": null,
                }]),
            );
            __commands.push(serde_json::Value::Object(__m));
        }
        Self(std::rc::Rc::new(std::cell::RefCell::new(__XlateBotInner {
            command_prefix,
            cogs: Vec::new(),
            commands: __commands,
            app_commands: std::rc::Rc::new(std::cell::RefCell::new(Vec::new())),
            listeners: Vec::new(),
        })))
    }
    fn placeholder() -> Self {
        Self::new(serde_json::Value::Null, false)
    }
    fn add_cog(&self, __meta: serde_json::Value) {
        let __name = __meta
            .get("qualified_name")
            .and_then(|__v| __v.as_str())
            .unwrap_or_default()
            .to_string();
        let mut __b = self.0.borrow_mut();
        if __b.cogs.iter().any(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        }) {
            drop(__b);
            __xlate_raise(
                "ClientException",
                format!("Cog named '{}' already loaded", __name),
            );
        }
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            __b.commands.extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            __b.app_commands.borrow_mut().extend(__arr.iter().cloned());
        }
        if let Some(__arr) = __meta.get("listeners").and_then(|__v| __v.as_array()) {
            for __l in __arr {
                let mut __m = serde_json::Map::new();
                __m.insert("cog".to_string(), serde_json::Value::String(__name.clone()));
                __m.insert("event".to_string(), __l.clone());
                __b.listeners.push(serde_json::Value::Object(__m));
            }
        }
        __b.cogs.push(__meta);
    }
    fn remove_cog(&self, __name: &str) -> Option<serde_json::Value> {
        let mut __b = self.0.borrow_mut();
        let __pos = __b.cogs.iter().position(|__c| {
            __c.get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                == __name
        })?;
        let __meta = __b.cogs.remove(__pos);
        if let Some(__arr) = __meta.get("commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.commands.retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        if let Some(__arr) = __meta.get("app_commands").and_then(|__v| __v.as_array()) {
            let __names: Vec<String> = __arr
                .iter()
                .filter_map(|__c| {
                    __c.get("name")
                        .and_then(|__v| __v.as_str())
                        .map(|__s| __s.to_string())
                })
                .collect();
            __b.app_commands.borrow_mut().retain(|__c| {
                !__names.contains(
                    &__c.get("name")
                        .and_then(|__v| __v.as_str())
                        .unwrap_or_default()
                        .to_string(),
                )
            });
        }
        __b.listeners.retain(|__l| {
            __l.get("cog")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                != __name
        });
        Some(__meta)
    }
    fn get_cog_meta(&self, __name: &str) -> Option<serde_json::Value> {
        self.0
            .borrow()
            .cogs
            .iter()
            .find(|__c| {
                __c.get("qualified_name")
                    .and_then(|__v| __v.as_str())
                    .unwrap_or_default()
                    == __name
            })
            .cloned()
    }
    fn get_cogs(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        for __c in &__b.cogs {
            let __name = __c
                .get("qualified_name")
                .and_then(|__v| __v.as_str())
                .unwrap_or_default()
                .to_string();
            __m.insert(__name, __c.clone());
        }
        serde_json::Value::Object(__m)
    }
    fn get_command_prefix(&self) -> serde_json::Value {
        self.0.borrow().command_prefix.clone()
    }
    fn get_tree(&self) -> __XlateCommandTree {
        __XlateCommandTree(self.0.borrow().app_commands.clone())
    }
    fn registration_snapshot(&self) -> serde_json::Value {
        let __b = self.0.borrow();
        let mut __m = serde_json::Map::new();
        __m.insert("command_prefix".to_string(), __b.command_prefix.clone());
        __m.insert(
            "cogs".to_string(),
            serde_json::Value::Array(
                __b.cogs
                    .iter()
                    .map(|__c| {
                        __c.get("qualified_name")
                            .cloned()
                            .unwrap_or(serde_json::Value::Null)
                    })
                    .collect(),
            ),
        );
        __m.insert(
            "commands".to_string(),
            serde_json::Value::Array(__b.commands.clone()),
        );
        __m.insert(
            "app_commands".to_string(),
            serde_json::Value::Array(__b.app_commands.borrow().clone()),
        );
        __m.insert(
            "listeners".to_string(),
            serde_json::Value::Array(__b.listeners.clone()),
        );
        serde_json::Value::Object(__m)
    }
}
impl PartialEq for __XlateBot {
    fn eq(&self, __other: &Self) -> bool {
        std::rc::Rc::ptr_eq(&self.0, &__other.0)
    }
}
impl std::fmt::Debug for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self)
    }
}
impl std::fmt::Display for __XlateBot {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Bot cogs={}>", self.0.borrow().cogs.len())
    }
}
// Opaque transport values: only their identity as command
// callback parameters is modelled.
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateContext;
#[derive(Clone, Debug, PartialEq)]
#[allow(dead_code)]
struct __XlateInteraction;
impl std::fmt::Display for __XlateContext {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Context>")
    }
}
impl std::fmt::Display for __XlateInteraction {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Interaction>")
    }
}

// import asyncio (mapped)

// import io (mapped)

// import json (mapped)

// import logging (mapped)

// import os (mapped)

// import random (mapped)

// import collections (mapped)

// import pathlib (mapped)

// import discord (subset mapped)

// import discord.ext (subset mapped)

// project import `config` resolved via crate::

pub use crate::core::general::wallet::cog::NEW_USER_BALANCE;

// project import `core.game.hub` resolved via crate::

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_card_hand, render_card_rows (core/game/poker/cog.py:41:0)

// project import `core.game.hub` resolved via crate::

pub use crate::core::game::hub::game_v2::text_panel;
pub use crate::core::game::hub::game_v2::GamePanelView;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): LobbyView (core/game/poker/cog.py:43:0)

// project import `core.game.hub` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.poker.cog"))
}

pub fn __data__SHUFFLE_RNG() -> &'static __XlateSystemRandom {
    static DATA: std::sync::OnceLock<__XlateSystemRandom> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateSystemRandom::new())
}

pub const COLOR: i64 = 16777215;

pub const GAME_ID: &str = "poker";

pub const POKER_HOUSE_ID: &str = "POKER";

pub const RECRUIT_SECONDS: i64 = 30;

pub const BUYIN_SECONDS: i64 = 90;

pub const BET_SECONDS: i64 = 60;

pub const DRAW_SECONDS: i64 = 60;

pub const CONTINUE_SECONDS: i64 = 45;

pub const MAX_PLAYERS: i64 = 6;

pub const ANTE: i64 = 10;

pub const BUYIN_OPTIONS: (i64, i64, i64) = (100, 500, 1000);

pub const REBUY_MAX_STACK: i64 = 100;

pub const RAISE_UNIT: i64 = 20;

pub const MAX_RAISES: i64 = 3;

pub const RAKE_PERCENT: i64 = 5;

pub const RANKS: &str = "23456789TJQKA";

pub const SUITS: &str = "♠♥♦♣";

// UNIMPLEMENTED: return type of `deck` cannot be determined uniquely from its return statements (core/game/poker/cog.py:72:0)

// UNIMPLEMENTED: function `card_value` has unannotated parameter(s): card (core/game/poker/cog.py:76:0)

// UNIMPLEMENTED: function `evaluate` has unannotated parameter(s): hand (core/game/poker/cog.py:80:0)

// UNIMPLEMENTED: function `label_card` has unannotated parameter(s): card (core/game/poker/cog.py:110:0)

pub const _SUIT_TO_LETTER: &[(&str, &str)] = &[("♠", "S"), ("♥", "H"), ("♦", "D"), ("♣", "C")];

// UNIMPLEMENTED: function `card_spec_of` has unannotated parameter(s): card (core/game/poker/cog.py:118:0)

// UNIMPLEMENTED: function `hand_specs` has unannotated parameter(s): hand (core/game/poker/cog.py:124:0)

// UNIMPLEMENTED: function `hand_image` has unannotated parameter(s): hand (core/game/poker/cog.py:128:0)

// UNIMPLEMENTED: function `hand_file` has unannotated parameter(s): hand, filename (core/game/poker/cog.py:135:0)

// UNIMPLEMENTED: function `showdown_png` has unannotated parameter(s): rows (core/game/poker/cog.py:139:0)

#[derive(Clone, Debug, serde::Serialize)]
pub struct BettingRound {
    pub order: Option<Value>,
    pub stacks: Option<Value>,
    pub contributions: Option<Value>,
    pub folded: HashSet<Value>,
    pub current_bet: Option<Value>,
    pub raises: i64,
    pub _acted: Option<Value>,
    pub _next: Option<Value>,
}
impl BettingRound {
    pub fn __xlate_placeholder() -> Self {
        Self {
            order: None,
            stacks: None,
            contributions: None,
            folded: std::collections::HashSet::new(),
            current_bet: None,
            raises: 0i64,
            _acted: None,
            _next: None,
        }
    }
    pub fn new(order: Value, stacks: Value) -> Self {
        let mut __this = Self {
            order: None,
            stacks: None,
            contributions: None,
            folded: std::collections::HashSet::new(),
            current_bet: None,
            raises: 0i64,
            _acted: None,
            _next: None,
        };
        __this.order = Some(
            serde_json::to_value(
                &({
                    let __v = (order);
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
                .collect::<Vec<_>>()),
            )
            .unwrap(),
        );
        __this.stacks = Some(stacks);
        __this.contributions = Some(
            serde_json::to_value(
                &(__this
                    .order
                    .into_iter()
                    .map(|uid| (uid, 0))
                    .collect::<std::collections::HashMap<_, _>>()),
            )
            .unwrap(),
        );
        __this.folded = std::collections::HashSet::new();
        __this.current_bet = Some(serde_json::to_value(&(0)).unwrap());
        __this.raises = 0;
        __this._acted = Some(serde_json::to_value(&(std::collections::HashSet::new())).unwrap());
        __this._next = Some(serde_json::to_value(&(0)).unwrap());
        __this
    }
    // UNIMPLEMENTED: return type of `live` cannot be determined uniquely from its return statements (core/game/poker/cog.py:169:4)
    pub fn to_call<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `to_call` has unannotated parameter `uid`")
    }
    pub fn _needs_action<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_needs_action` has unannotated parameter `uid`")
    }
    pub fn is_complete(&mut self) -> bool {
        let mut live = self.live();
        if ((live).len() as i64) <= 1 {
            return true;
        }
        live.into_iter().all(|uid| !(self._needs_action((*uid))))
    }
    pub fn current_player(&mut self) -> Option<Value> {
        if ((self.live()).len() as i64) <= 1 {
            return { None };
        }
        for n in 0..((self.order).len() as i64) {
            let mut uid = self.order[__pymod(self._next + n, ((self.order).len() as i64))];
            if self._needs_action(uid) {
                return Some(uid);
            }
        }
        {
            None
        }
    }
    pub fn can_raise<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `can_raise` has unannotated parameter `uid`")
    }
    pub fn act<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `act` has unannotated parameter `uid`")
    }
}

// UNIMPLEMENTED: function `distribute_pot` has unannotated parameter(s): contributions, folded, scores (core/game/poker/cog.py:226:0)

// UNIMPLEMENTED: function `settle_hand` has unannotated parameter(s): stacks, contributions, folded, scores (core/game/poker/cog.py:265:0)

pub fn __data__DEFAULT_CHIPS_PATH() -> &'static PathBuf {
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
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_path_buf()
            .join("data")
            .join("poker_chips.json")
    })
}

pub fn chips_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"POKER_CHIPS_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            __data__DEFAULT_CHIPS_PATH()
        }
    })
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ChipCustodyStore {
    pub path: PathBuf,
    pub data: Value,
}
impl ChipCustodyStore {
    pub fn __xlate_placeholder() -> Self {
        Self {
            path: std::path::PathBuf::new(),
            data: serde_json::Value::Null,
        }
    }
    pub fn new(path: Value) -> Self {
        let mut __this = Self {
            path: std::path::PathBuf::new(),
            data: serde_json::Value::Null,
        };
        __this.path = if __truthy(&(path)) {
            std::path::PathBuf::from(path)
        } else {
            chips_path()
        };
        __this.data = serde_json::Value::Object(vec![].into_iter().collect());
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    let mut raw = serde_json::from_str::<serde_json::Value>(
                        &std::fs::read_to_string(&__this.path).unwrap(),
                    )
                    .unwrap();
                    if (raw.is_object()) {
                        __this.data = serde_json::to_value(
                            &(raw
                                .as_object()
                                .unwrap()
                                .iter()
                                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                                .collect::<Vec<(String, serde_json::Value)>>()
                                .iter()
                                .filter_map(|__comp_item| {
                                    let (ch, users) = __comp_item.clone();
                                    if (users.is_object()) {
                                        Some((
                                            format!("{}", ch),
                                            users
                                                .as_object()
                                                .unwrap()
                                                .iter()
                                                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                                                .collect::<Vec<(String, serde_json::Value)>>()
                                                .iter()
                                                .filter_map(|__comp_item| {
                                                    let (uid, amount) = __comp_item.clone();
                                                    if (amount as i64) > 0 {
                                                        Some((format!("{}", uid), (amount as i64)))
                                                    } else {
                                                        None
                                                    }
                                                })
                                                .collect::<std::collections::HashMap<_, _>>(),
                                        ))
                                    } else {
                                        None
                                    }
                                })
                                .collect::<std::collections::HashMap<_, _>>()),
                        )
                        .unwrap();
                    }
                    None
                }));
            match __try_res_0 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_1 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "FileNotFoundError") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> { None },
                            ));
                            match __h_res_3 {
                                Ok(__hr) => {
                                    __try_ret_1 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_2 = Some(__hp);
                                }
                            }
                        } else if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "poker: チップ台帳の読み込みに失敗しました（空として開始）"
                                    ));
                                    None
                                },
                            ));
                            match __h_res_4 {
                                Ok(__hr) => {
                                    __try_ret_1 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_2 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_2 = Some(__payload);
                        }
                    } else {
                        __try_pend_2 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_2 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_1 {
                return;
            }
        }
        __this
    }
    pub fn _save(&mut self) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_6: Option<()> = None;
            let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_5 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    {
                        let __r = if true {
                            std::fs::create_dir_all(
                                &self
                                    .path
                                    .parent()
                                    .unwrap_or(std::path::Path::new(""))
                                    .to_path_buf(),
                            )
                        } else {
                            std::fs::create_dir(
                                &self
                                    .path
                                    .parent()
                                    .unwrap_or(std::path::Path::new(""))
                                    .to_path_buf(),
                            )
                        };
                        match __r {
                            Ok(()) => (),
                            Err(__e) if true && __e.kind() == std::io::ErrorKind::AlreadyExists => {
                                ()
                            }
                            Err(__e) => __xlate_raise("OSError", __e.to_string()),
                        }
                    };
                    let mut tmp = self.path.with_extension(".tmp".trim_start_matches('.'));
                    {
                        let __s = &serde_json::to_string(&self.data).unwrap();
                        std::fs::write(&tmp, __s).unwrap();
                        __s.chars().count() as i64
                    };
                    {
                        std::fs::rename(&tmp, &self.path).unwrap();
                        std::path::PathBuf::from(&self.path)
                    };
                    None
                }));
            match __try_res_5 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_6 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "poker: チップ台帳の保存に失敗しました"
                                    ));
                                    None
                                },
                            ));
                            match __h_res_8 {
                                Ok(__hr) => {
                                    __try_ret_6 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_7 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_7 = Some(__payload);
                        }
                    } else {
                        __try_pend_7 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_7 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_6 {
                return;
            }
        }
    }
    pub fn set(&mut self, channel_id: i64, user_id: i64, amount: i64) {
        let mut channel = (self.data)
            .as_object_mut()
            .unwrap()
            .entry(format!("{}", channel_id))
            .or_insert(serde_json::Value::Object(vec![].into_iter().collect()))
            .clone();
        if amount > 0 {
            channel[format!("{}", user_id)] = serde_json::to_value(&(amount as i64)).unwrap();
        } else {
            (channel)
                .as_object_mut()
                .unwrap()
                .shift_remove(&format!("{}", user_id))
                .unwrap_or(serde_json::to_value(&(())).unwrap());
        }
        if !(__truthy(&(channel))) {
            (self.data)
                .as_object_mut()
                .unwrap()
                .shift_remove(&format!("{}", channel_id))
                .unwrap_or(serde_json::to_value(&(())).unwrap());
        }
        self._save();
    }
    // UNIMPLEMENTED: return type of `entries` cannot be determined uniquely from its return statements (core/game/poker/cog.py:330:4)
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct PokerTable {
    pub players: Value,
    pub stacks: Value,
    pub hands: Value,
    pub deck: Vec<Value>,
    pub submitted: HashSet<Value>,
    pub leaving: HashSet<Value>,
    pub ready: HashSet<Value>,
    pub start_requested: bool,
    pub close_requested: bool,
    pub pending_action: Option<Value>,
    pub hands_played: i64,
    pub phase: String,
}
impl PokerTable {
    pub fn __xlate_placeholder() -> Self {
        Self {
            players: serde_json::Value::Null,
            stacks: serde_json::Value::Null,
            hands: serde_json::Value::Null,
            deck: Vec::new(),
            submitted: std::collections::HashSet::new(),
            leaving: std::collections::HashSet::new(),
            ready: std::collections::HashSet::new(),
            start_requested: false,
            close_requested: false,
            pending_action: None,
            hands_played: 0i64,
            phase: String::new(),
        }
    }
    pub fn new(channel_id: Value, guild_id: Value, host_id: Value) -> Self {
        let mut __this = Self {
            players: serde_json::Value::Null,
            stacks: serde_json::Value::Null,
            hands: serde_json::Value::Null,
            deck: Vec::new(),
            submitted: std::collections::HashSet::new(),
            leaving: std::collections::HashSet::new(),
            ready: std::collections::HashSet::new(),
            start_requested: false,
            close_requested: false,
            pending_action: None,
            hands_played: 0i64,
            phase: String::new(),
        };
        __this.channel_id = channel_id.clone();
        __this.guild_id = guild_id.clone();
        __this.host_id = host_id.clone();
        __this.players = serde_json::Value::Object(vec![].into_iter().collect());
        __this.stacks = serde_json::Value::Object(vec![].into_iter().collect());
        __this.hands = serde_json::Value::Object(vec![].into_iter().collect());
        __this.deck = Vec::<serde_json::Value>::new();
        __this.submitted = std::collections::HashSet::new();
        __this.leaving = std::collections::HashSet::new();
        __this.ready = std::collections::HashSet::new();
        __this.start_requested = false;
        __this.close_requested = false;
        __this.pending_action = None;
        __this.hands_played = 0;
        __this.phase = "recruit".to_string();
        __this
    }
}

// UNIMPLEMENTED: function `_panel_button` has unannotated parameter(s): style, callback (core/game/poker/cog.py:356:0)

// UNIMPLEMENTED: class BuyInSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/poker/cog.py:362:0)

// UNIMPLEMENTED: class BuyInPanel: inheritance from GamePanelView is not supported in v1 (core/game/poker/cog.py:377:0)

// UNIMPLEMENTED: class BettingPanel: inheritance from GamePanelView is not supported in v1 (core/game/poker/cog.py:401:0)

// UNIMPLEMENTED: function `action_label` has unannotated parameter(s): action, round_ (core/game/poker/cog.py:452:0)

// UNIMPLEMENTED: class DiscardSelect: inheritance from discord.ui.Select is not supported in v1 (core/game/poker/cog.py:456:0)

// UNIMPLEMENTED: class DrawPanel: inheritance from GamePanelView is not supported in v1 (core/game/poker/cog.py:480:0)

// UNIMPLEMENTED: class ContinuePanel: inheritance from GamePanelView is not supported in v1 (core/game/poker/cog.py:514:0)

// UNIMPLEMENTED: return type of `_round_signature` cannot be determined uniquely from its return statements (core/game/poker/cog.py:558:0)

#[derive(Clone)]
pub struct Poker {
    pub __base: __XlateCog,
    pub custody: ChipCustodyStore,
    pub _refunded: bool,
}
impl Poker {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateCog::new({
                let mut __m = serde_json::Map::new();
                __m.insert(
                    "qualified_name".to_string(),
                    serde_json::Value::String("Poker".to_string()),
                );
                __m.insert(
                    "description".to_string(),
                    serde_json::Value::String("".to_string()),
                );
                __m.insert("commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("app_commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert(
                    "listeners".to_string(),
                    serde_json::Value::Array(vec![serde_json::Value::String(
                        "on_ready".to_string(),
                    )]),
                );
                serde_json::Value::Object(__m)
            }),
            custody: ChipCustodyStore::__xlate_placeholder(),
            _refunded: false,
        }
    }
    pub fn new(bot: __XlateBot) -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.bot = bot.clone();
        __this.games = serde_json::Value::Object(vec![].into_iter().collect());
        __this.custody = ChipCustodyStore::new(serde_json::Value::Null);
        __this._refunded = false;
        __this
    }
    pub fn __xlate_cog_meta(&self) -> serde_json::Value {
        self.__base.meta.clone()
    }
    pub fn get_qualified_name(&self) -> String {
        "Poker".to_string()
    }
    pub fn get_description(&self) -> String {
        "".to_string()
    }
    // UNIMPLEMENTED: return type of `_wallet` cannot be determined uniquely from its return statements (core/game/poker/cog.py:572:4)
    // UNIMPLEMENTED: function `_record_history` has unannotated parameter(s): sender_id, receiver_id, amount, reason (core/game/poker/cog.py:575:4)
    // UNIMPLEMENTED: function `buy_in` has unannotated parameter(s): t, user, amount (core/game/poker/cog.py:585:4)
    // UNIMPLEMENTED: function `cash_out` has unannotated parameter(s): t, uid (core/game/poker/cog.py:615:4)
    pub async fn _refund_orphaned(&self) {
        if self._refunded {
            return;
        }
        let mut wallet = self._wallet();
        if wallet.is_none() {
            return;
        }
        let mut entries = self.custody.entries();
        let mut live = self
            .games
            .into_iter()
            .copied()
            .collect::<std::collections::HashSet<_>>();
        self._refunded = true;
        for (channel_id, users) in entries.iter() {
            if live.contains(&channel_id) {
                continue;
            }
            for (uid, amount) in users.iter() {
                // UNIMPLEMENTED: `break`/`continue` inside `try`/`except` targeting an enclosing loop is unsupported (core/game/poker/cog.py:654:16)
            }
        }
    }
    pub async fn on_ready(&self) {
        (self._refund_orphaned()).await;
    }
    // UNIMPLEMENTED: function `start_recruit` has unannotated parameter(s): interaction (core/game/poker/cog.py:672:4)
    // UNIMPLEMENTED: function `run_table` has unannotated parameter(s): channel, t (core/game/poker/cog.py:702:4)
    // UNIMPLEMENTED: function `_continue_phase` has unannotated parameter(s): channel, t (core/game/poker/cog.py:749:4)
    // UNIMPLEMENTED: function `_close_table` has unannotated parameter(s): channel, t (core/game/poker/cog.py:771:4)
    // UNIMPLEMENTED: function `run_hand` has unannotated parameter(s): channel, t, seated (core/game/poker/cog.py:791:4)
    // UNIMPLEMENTED: function `_showdown` has unannotated parameter(s): channel, t, contributions, folded (core/game/poker/cog.py:848:4)
}

pub async fn setup(bot: __XlateBot) {
    {
        let __bot = bot.clone();
        __bot.add_cog(Poker::new(bot).__xlate_cog_meta())
    };
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
        let mut BuyInView = BuyInPanel;
        let mut BettingView = BettingPanel;
        let mut DrawView = DrawPanel;
        let mut ContinueView = ContinuePanel;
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
