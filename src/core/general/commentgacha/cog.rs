//! 「コメントガチャ」の投稿に反応して、そのチャンネルの過去の発言を1件再投稿する機能。
//!
//! イースターエッグ枠（今北産業と同じ置き方）で既定は常時オン。
//! サーバー管理者は /support「自動化」>「コメントガチャ」で制限できる
//! （core/general/commentgacha/settings.py: 有効/無効・クールダウン・
//! 掘り返し元ブラックリスト・発動チャンネルブラックリスト。未設定は
//! 従来どおり）。BOT fixer のコマンド制限の対象（アクションIDは
//! general:commentgacha）でもあり、制限されているサーバーでは無言で発動しない。
//! トリガー語を含む発言に反応し、そのチャンネルの過去の発言から1件を
//! 抜き出して、元の投稿者の名前とアバターを付けた webhook で再投稿する。
//!
//! 抜き出しは TakasumiBOT の /top と同じカーソル取得の応用: チャンネル
//! 作成（＝チャンネルID）から最新の発言IDの範囲でランダムなIDを引き、
//! after カーソルでその直後の発言をピンポイント取得する。全履歴の走査は
//! しない（通常は窓取得1回＋再投稿1回で完結）。最古発言の取得（after=0）は
//! 履歴が多いチャンネルほど重いため通常経路では使わない。
//! 代わりに均一性は「発言数」ではなく「時間」基準になる（発言が密集した
//! 時期の発言は当たりにくい）。
//!
//! 「コメントガチャ#チャンネル名」（末尾の #名前、またはチャンネル
//! メンション）で掘り返し先のチャンネルを指定できる。再投稿は発動した
//! チャンネルへ行う。再投稿の本文は、メンションが飛ばないよう
//! allowed_mentions=none に加えてトークン自体も無力化する。

use std::collections::HashMap;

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
fn __xlate_splitlines(__s: &str) -> Vec<String> {
    let mut __out: Vec<String> = Vec::new();
    let mut __cur = String::new();
    let mut __chars = __s.chars().peekable();
    while let Some(__c) = __chars.next() {
        match __c {
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => {
                __out.push(std::mem::take(&mut __cur));
            }
            '\r' => {
                if __chars.peek() == Some(&'\n') {
                    __chars.next();
                }
                __out.push(std::mem::take(&mut __cur));
            }
            _ => __cur.push(__c),
        }
    }
    if !__cur.is_empty() {
        __out.push(__cur);
    }
    __out
}
fn __xlate_str_find(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return 0;
    }
    match __s.find(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_rfind(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64;
    }
    match __s.rfind(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_count(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64 + 1;
    }
    __s.matches(__sub).count() as i64
}
fn __xlate_str_pad(__s: &str, __width: i64, __fill: &str, __mode: &str) -> String {
    let __fill_c = __fill.chars().next().unwrap_or(' ');
    let __len = __s.chars().count() as i64;
    if __width <= __len {
        return __s.to_string();
    }
    let __pad = (__width - __len) as usize;
    match __mode {
        "ljust" => format!("{}{}", __s, __fill_c.to_string().repeat(__pad)),
        "rjust" => format!("{}{}", __fill_c.to_string().repeat(__pad), __s),
        "zfill" => {
            let __sign_len = if __s.starts_with('+') || __s.starts_with('-') {
                1
            } else {
                0
            };
            format!(
                "{}{}{}",
                &__s[..__sign_len],
                "0".repeat(__pad),
                &__s[__sign_len..]
            )
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let __right = __pad - __left;
            format!(
                "{}{}{}",
                __fill_c.to_string().repeat(__left),
                __s,
                __fill_c.to_string().repeat(__right)
            )
        }
    }
}
fn __xlate_partition(__s: &str, __sep: &str, __right: bool) -> (String, String, String) {
    if __sep.is_empty() {
        __xlate_raise("ValueError", "empty separator".to_string());
    }
    let __pos = if __right {
        __s.rfind(__sep)
    } else {
        __s.find(__sep)
    };
    match __pos {
        Some(__b) => (
            __s[..__b].to_string(),
            __sep.to_string(),
            __s[__b + __sep.len()..].to_string(),
        ),
        None => {
            if __right {
                (String::new(), String::new(), __s.to_string())
            } else {
                (__s.to_string(), String::new(), String::new())
            }
        }
    }
}
fn __xlate_casefold(__s: &str) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '\u{df}' | '\u{1e9e}' => __out.push_str("ss"),
            '\u{fb00}' => __out.push_str("ff"),
            '\u{fb01}' => __out.push_str("fi"),
            '\u{fb02}' => __out.push_str("fl"),
            '\u{fb03}' => __out.push_str("ffi"),
            '\u{fb04}' => __out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => __out.push_str("st"),
            _ => __out.extend(__c.to_lowercase()),
        }
    }
    __out
}
#[derive(Clone, Debug)]
struct __XlateMatch {
    groups: Vec<Option<String>>,
    start: i64,
    end: i64,
}
impl __XlateMatch {
    fn group(&self, __i: i64) -> String {
        self.groups
            .get(__i as usize)
            .cloned()
            .flatten()
            .unwrap_or_default()
    }
    fn groups(&self) -> Vec<String> {
        self.groups
            .iter()
            .skip(1)
            .map(|__g| __g.clone().unwrap_or_default())
            .collect()
    }
    fn start(&self) -> i64 {
        self.start
    }
    fn end(&self) -> i64 {
        self.end
    }
    fn span(&self) -> (i64, i64) {
        (self.start, self.end)
    }
}
#[derive(Clone)]
struct __XlatePattern {
    re: regex::Regex,
}
impl __XlatePattern {
    fn new(__pat: &str) -> Self {
        let __translated = __pat.replace("(?P<", "(?<");
        Self {
            re: regex::Regex::new(&__translated).unwrap_or_else(|__e| panic!("re.error: {}", __e)),
        }
    }
    fn __captures(&self, __text: &str, __anchored: bool, __full: bool) -> Option<__XlateMatch> {
        let __caps = if __full {
            let __re = regex::Regex::new(&format!("^(?:{})$", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else if __anchored {
            let __re = regex::Regex::new(&format!("^(?:{})", self.re.as_str())).ok()?;
            __re.captures(__text)?
        } else {
            self.re.captures(__text)?
        };
        let __whole = __caps.get(0)?;
        let __groups: Vec<Option<String>> = (0..__caps.len())
            .map(|__i| __caps.get(__i).map(|__m| __m.as_str().to_string()))
            .collect();
        Some(__XlateMatch {
            groups: __groups,
            start: __text[..__whole.start()].chars().count() as i64,
            end: __text[..__whole.end()].chars().count() as i64,
        })
    }
    fn search(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, false)
    }
    fn match_(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, true, false)
    }
    fn fullmatch(&self, __text: &str) -> Option<__XlateMatch> {
        self.__captures(__text, false, true)
    }
    fn findall(&self, __text: &str) -> Vec<String> {
        if self.re.captures_len() > 1 {
            self.re
                .captures_iter(__text)
                .map(|__c| {
                    __c.get(1)
                        .map(|__m| __m.as_str().to_string())
                        .unwrap_or_default()
                })
                .collect()
        } else {
            self.re
                .find_iter(__text)
                .map(|__m| __m.as_str().to_string())
                .collect()
        }
    }
    fn findall_groups(&self, __text: &str) -> Vec<Vec<String>> {
        self.re
            .captures_iter(__text)
            .map(|__c| {
                (1..__c.len())
                    .map(|__i| {
                        __c.get(__i)
                            .map(|__m| __m.as_str().to_string())
                            .unwrap_or_default()
                    })
                    .collect()
            })
            .collect()
    }
    fn sub(&self, __repl: &str, __text: &str) -> String {
        let mut __translated = String::new();
        let mut __chars = __repl.chars().peekable();
        while let Some(__c) = __chars.next() {
            if __c == '\\' {
                match __chars.peek() {
                    Some(__d) if __d.is_ascii_digit() => {
                        __translated.push('$');
                        __translated.push(__chars.next().unwrap());
                    }
                    Some('g') => {
                        __chars.next();
                        if __chars.peek() == Some(&'<') {
                            __chars.next();
                            __translated.push('$');
                            while let Some(__n) = __chars.next() {
                                if __n == '>' {
                                    break;
                                }
                                __translated.push(__n);
                            }
                        } else {
                            __translated.push_str("$$g");
                        }
                    }
                    Some('\\') => {
                        __chars.next();
                        __translated.push_str("$$");
                    }
                    _ => __translated.push_str("$$"),
                }
            } else if __c == '$' {
                __translated.push_str("$$");
            } else {
                __translated.push(__c);
            }
        }
        self.re
            .replace_all(__text, __translated.as_str())
            .into_owned()
    }
    fn split(&self, __text: &str) -> Vec<String> {
        self.re.split(__text).map(|__s| __s.to_string()).collect()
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

// from __future__ import annotations (compile-time only)

// import asyncio (mapped)

// import logging (mapped)

// import random (mapped)

// import re (mapped)

// import time (mapped)

// typing import (Any) (erased)

// UNIMPLEMENTED: import `discord` has no Rust mapping (core/general/commentgacha/cog.py:34:0)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/general/commentgacha/cog.py:35:0)

// project import `core.general` resolved via crate::

// project import `core.general.commentgacha` resolved via crate::

// project import `core.support` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.commentgacha")))
}

pub const TRIGGER_PHRASE: &str = "コメントガチャ";

pub const WEBHOOK_NAME: &str = "AGOBOT-CommentGacha";

pub fn __data_COOLDOWN_SECONDS() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| crate::core::general::commentgacha::settings::DEFAULT_COOLDOWN_SECONDS)
}

pub const DRAW_WINDOW: i64 = 50;

pub const DRAW_ATTEMPTS: i64 = 3;

pub fn _eligible(message: &Value, exclude_id: &Value) -> bool {
    if message
        .get("id")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap())
        == exclude_id
    {
        return false;
    }
    let mut author = message
        .get("author")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if author.is_none() || {
        let _ = &author;
        false
    } {
        return false;
    }
    if crate::core::general::optout::is_opted_out(
        {
            let _ = ({
                let _ = &author;
                ()
            });
            None
        },
        crate::core::general::optout::FEATURE_COMMENTGACHA,
        { None },
    ) {
        return false;
    }
    if message
        .get("webhook_id")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap())
        .is_some()
    {
        return false;
    }
    let mut message_type = message
        .get("type")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if message_type.is_some()
        && !(discord.MessageType.default, discord.MessageType.reply).contains(&message_type)
    {
        return false;
    }
    let mut content = {
        let __v = (message
            .get("content")
            .cloned()
            .unwrap_or(serde_json::to_value(&("")).unwrap()))
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            ""
        }
    };
    if content.contains(TRIGGER_PHRASE) {
        return false;
    }
    let mut attachments = {
        let __v = (message
            .get("attachments")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            vec![]
        }
    };
    __truthy(
        &({
            let __v = (format!("{}", content).trim().to_string()).clone();
            if !(__v).is_empty() {
                serde_json::to_value(&(__v)).unwrap()
            } else {
                serde_json::to_value(&(attachments)).unwrap()
            }
        }),
    )
}

pub async fn _edge_message(channel: &Value, oldest: bool) -> Option<Value> {
    let mut history = channel
        .get("history")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if !({
        let _ = &history;
        false
    }) {
        return { None };
    }
    let mut kwargs: Value = serde_json::Value::Object(
        vec![(("limit").to_string(), serde_json::to_value(&(1)).unwrap())]
            .into_iter()
            .collect(),
    );
    if oldest {
        kwargs["oldest_first"] = serde_json::to_value(&(true)).unwrap();
    }
    // UNIMPLEMENTED: statement AsyncFor is not supported in v1 (core/general/commentgacha/cog.py:88:4)
    {
        None
    }
}

pub async fn draw_random_message(channel: &Value, exclude_id: &Value) -> Option<Value> {
    let mut latest_id = channel
        .get("last_message_id")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if latest_id.is_none() {
        let mut latest = (_edge_message(channel, false)).await;
        if latest.is_none() {
            return { None };
        }
        latest_id = latest.clone().unwrap().id;
    }
    let mut history = channel
        .get("history")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    if !({
        let _ = &history;
        false
    }) {
        return { None };
    }
    let mut floor = {
        let __v = (channel
            .get("id")
            .cloned()
            .unwrap_or(serde_json::to_value(&(0)).unwrap()))
        .clone();
        if (__v != 0) {
            __v
        } else {
            0
        }
    };
    if floor > latest_id {
        floor = latest_id;
    }
    for _ in 0..DRAW_ATTEMPTS {
        let mut pivot = __xlate_rand_randint(floor, latest_id);
        let mut window = vec![];
        // UNIMPLEMENTED: statement AsyncFor is not supported in v1 (core/general/commentgacha/cog.py:124:8)
        if !(window).is_empty() {
            return __xlate_with_global_random(|__r| __r.choice(&window));
        }
    }
    let mut first = (_edge_message(channel, true)).await;
    if first.is_some() && _eligible(&(first.clone().unwrap()), exclude_id) {
        return Some(first.clone().unwrap());
    }
    {
        None
    }
}

pub fn __data__USER_MENTION_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<@!?(\\d+)>"))
}

pub fn __data__ROLE_MENTION_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"<@&(\\d+)>"))
}

pub fn __data__TRAILING_CHANNEL_RE() -> &'static __XlatePattern {
    static DATA: std::sync::OnceLock<__XlatePattern> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlatePattern::new(&"#([^\\s#]+)\\s*$"))
}

pub const _ZERO_WIDTH: &str = "​";

pub fn _neutralize_mentions(mut content: String, source: &Value) -> String {
    if !(!(content).is_empty()) {
        return content;
    }
    let mut users = {
        let __v = (source
            .get("mentions")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            vec![]
        }
    }
    .iter()
    .map(|m| ((*m).id, (*m).clone()))
    .collect::<std::collections::HashMap<_, _>>();
    let mut roles = {
        let __v = (source
            .get("role_mentions")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            vec![]
        }
    }
    .iter()
    .map(|r| ((*r).id, (*r).clone()))
    .collect::<std::collections::HashMap<_, _>>();
    fn user_sub(r#match: Match) -> String {
        let mut member = users.get((r#match.group(1) as i64));
        if member.is_some() {
            return format!("@{}", member.display_name);
        }
        format!("<@{}{}>", _ZERO_WIDTH, r#match.group(1))
    }
    fn role_sub(r#match: Match) -> String {
        let mut role = roles.get((r#match.group(1) as i64));
        if role.is_some() {
            return format!("@{}", role.name);
        }
        format!("<@&{}{}>", _ZERO_WIDTH, r#match.group(1))
    }
    content = __data__USER_MENTION_RE().sub(&user_sub, &content);
    content = __data__ROLE_MENTION_RE().sub(&role_sub, &content);
    content
        .replace(&"@everyone", &format!("@{}everyone", _ZERO_WIDTH))
        .replace(&"@here", &format!("@{}here", _ZERO_WIDTH))
}

pub fn _resolve_source_channel(message: &Value) -> Option<Value> {
    let mut content = {
        let __v = (message
            .get("content")
            .cloned()
            .unwrap_or(serde_json::to_value(&("")).unwrap()))
        .clone();
        if !(__v).is_empty() {
            __v
        } else {
            ""
        }
    };
    let mut trigger_at = __xlate_str_find(&content, &TRIGGER_PHRASE);
    let mut tail = if trigger_at >= 0 {
        __xlate_slice_str(
            &content,
            Some(trigger_at + ((TRIGGER_PHRASE).chars().count() as i64) as i64),
            None,
            None,
        )
    } else {
        "".to_string()
    };
    for mentioned in {
        let __v = (message
            .get("channel_mentions")
            .cloned()
            .unwrap_or(serde_json::to_value(&(())).unwrap()))
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            vec![]
        }
    } {
        if tail.contains(&format!("<#{}>", mentioned.id)) {
            return Some(serde_json::to_value(&(mentioned)).unwrap());
        }
    }
    let mut r#match = __data__TRAILING_CHANNEL_RE().search(&tail);
    if r#match.is_none() {
        return message.channel;
    }
    let mut guild = message
        .get("guild")
        .cloned()
        .unwrap_or(serde_json::to_value(&(())).unwrap());
    let mut name = r#match.as_ref().unwrap().group(1);
    let mut candidates = ({
        let __v = ({
            let _ = &guild;
            ()
        })
        .clone();
        if {
            let _ = (__v);
            false
        } {
            __v
        } else {
            vec![]
        }
    }
    .iter()
    .cloned()
    .collect::<Vec<_>>())
    .iter()
    .cloned()
    .chain(
        ({
            let __v = ({
                let _ = &guild;
                ()
            })
            .clone();
            if {
                let _ = (__v);
                false
            } {
                __v
            } else {
                vec![]
            }
        }
        .iter()
        .cloned()
        .collect::<Vec<_>>())
        .iter()
        .cloned(),
    )
    .collect::<Vec<_>>();
    for candidate in candidates {
        if {
            let _ = &candidate;
            ()
        } == name
        {
            return Some(serde_json::to_value(&(candidate)).unwrap());
        }
    }
    {
        None
    }
}

// UNIMPLEMENTED: class CommentGachaCog: inheritance from commands.Cog is not supported in v1 (core/general/commentgacha/cog.py:206:0)

pub async fn setup(bot: __XlateBot) {
    {
        let __bot = bot.clone();
        __bot.add_cog(todo!("UNIMPLEMENTED: default argument requires non-literal expression or unsupported parameter signature").__xlate_cog_meta())
    };
}

fn main() {}
