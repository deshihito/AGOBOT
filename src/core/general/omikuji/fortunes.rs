//! おみくじの運勢データと抽選ロジック（Discord 非依存の純粋部分）。
//!
//! 運勢は実物の定番12段階（浅草寺式の降順）:
//! 大吉・中吉・小吉・吉・半吉・末吉・末小吉・凶・小凶・半凶・末凶・大凶。
//! 重みは合計100に固定する（テストで固定）。
//!
//! 札には4種のフォーマット（通常/豪華/辛口/ゲーミング）があり、引く
//! たびにまずフォーマットを抽選し、そのフォーマット専用の重みで
//! 運勢を引く。ゲーミングは枠が虹色に遷移する GIF になる別レア枠。
//! フォーマットは完全に運で決まり、ユーザーが選んだり設定したりする
//! 表面は一切持たない。文面プールは全フォーマット共通で、フォーマット
//! 差は見た目（render 側のテーマ）と運勢の重みだけである。
//!
//! 各ランクに和歌（上の句/下の句）・総合の短文・項目別運勢（10項目）の
//! 文面プールを持ち、抽選はシード付き RNG で行うため、同じ
//! (ギルド, ユーザー, JST日付) では必ず同じ結果になる。
//! 文面はランクの吉凶と矛盾しないよう、吉系は前向き・凶系は慎みを
//! 促す内容で統一している。

use std::collections::HashMap;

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

// import dataclasses (mapped)

pub fn __data_RANKS() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            "大吉",
            "中吉",
            "小吉",
            "吉",
            "半吉",
            "末吉",
            "末小吉",
            "凶",
            "小凶",
            "半凶",
            "末凶",
            "大凶",
        )
    })
}

pub fn __data_RANK_WEIGHTS() -> &'static Vec<i64> {
    static DATA: std::sync::OnceLock<Vec<i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| (12, 18, 16, 20, 6, 9, 3, 8, 3, 2, 2, 1))
}

pub fn __data_FORMATS() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| ("normal", "luxury", "spicy", "gaming"))
}

pub fn __data_FORMAT_WEIGHTS() -> &'static Vec<i64> {
    static DATA: std::sync::OnceLock<Vec<i64>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| (55, 15, 25, 5))
}

pub fn __data_ITEMS() -> &'static Vec<String> {
    static DATA: std::sync::OnceLock<Vec<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            "願望", "待人", "失物", "旅行", "商売", "学問", "恋愛", "病気", "転居", "縁談",
        )
    })
}

pub fn __data_WAKA() -> &'static HashMap<String, Vec<(String, String)>> {
    static DATA: std::sync::OnceLock<HashMap<String, Vec<(String, String)>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "大吉".to_string(),
                (
                    ("春の野に 若菜つむ袖 露ながら", "仰ぐ空には 日の出づる見ゆ"),
                    ("雲晴れて 峰に光の さしにけり", "行く手に花の 香ぞ匂ひける"),
                    ("舟出する 沖の白波 静かにて", "追ひ風受けて 港を離る"),
                ),
            ),
            (
                "中吉".to_string(),
                (
                    ("山深く 分け入る道の 細けれど", "越えれば里の 灯ぞ見えける"),
                    ("雨のちの 虹のかかれる 空見れば", "心も晴れて 歩み軽やか"),
                    (
                        "種まきし 田に雨降りて 実のる秋",
                        "待つ身に嬉し 豊作の知らせ",
                    ),
                ),
            ),
            (
                "小吉".to_string(),
                (
                    ("軒端なる 梅一輪の ほころびて", "小さき幸の 春を知らせる"),
                    (
                        "せせらぎに 魚の跳ねける 朝まだき",
                        "ささやかなれど 喜びぞある",
                    ),
                    (
                        "庭の隅 千草の花の 咲きそめて",
                        "踏まれずにいる 強さを持てり",
                    ),
                ),
            ),
            (
                "吉".to_string(),
                (
                    ("東風吹きて 柳の糸の なびくころ", "物事すべて 順に流れる"),
                    ("月澄みて 影も清らの 夜半かな", "迷ひなければ 道は開ける"),
                    ("耕せる 田畑に恵み 雨降りて", "実りの秋は 近づきにけり"),
                ),
            ),
            (
                "半吉".to_string(),
                (
                    ("半ば開く 蕾は色の 定まらず", "焦らず待てば やがては咲かむ"),
                    ("山路にて 霧の晴れ間の 見ゆる時", "足元照らす 日影ぞ嬉し"),
                    (
                        "川の瀬に 半ば渡りて 立ち止まる",
                        "流れ見極め 進めば良からむ",
                    ),
                ),
            ),
            (
                "末吉".to_string(),
                (
                    ("冬の間 雪の下なる 芽吹き草", "春の来るをば 黙して待てり"),
                    ("長き夜の 果てに東の 白む見ゆ", "苦労の末に 光ぞ差す"),
                    ("遅咲きの 桜は花の 盛りをば", "人の知らぬ間 静かに誇る"),
                ),
            ),
            (
                "末小吉".to_string(),
                (
                    ("野辺の隅 小さき花の ひっそりと", "咲くを見つけて 心安らぐ"),
                    ("暮れ方の 空に一番 星瞬く", "大きからねど 確かな光"),
                    (
                        "浅き瀬に 小魚群れて 遊ぶ見ゆ",
                        "ささやかな幸 日々にありけり",
                    ),
                ),
            ),
            (
                "凶".to_string(),
                (
                    ("夕立に 濡れる旅路の 険しくて", "宿を求めて 歩みを止める"),
                    (
                        "風強く 木の葉散りゆく 庭の隅",
                        "落ち着く先の また見え分かず",
                    ),
                    ("霧深く 行く先見えぬ 山路かな", "無理に進まず 足を止めよ"),
                ),
            ),
            (
                "小凶".to_string(),
                (
                    ("小雨降る 傘も無き身の 帰り道", "濡れつつも行く 家は近けれ"),
                    (
                        "石につまづき 転びかけてぞ 立ち直る",
                        "小さき難は 戒めと知れ",
                    ),
                    ("曇り空 鳥の声さへ 遠ざかり", "胸騒ぎする 日和なりけり"),
                ),
            ),
            (
                "半凶".to_string(),
                (
                    ("嵐吹く 海は荒れて 舟出せず", "港に留まり 時を待つべし"),
                    ("稲妻の 光に驚く 夜半かな", "半ば憂ひの 影ぞ差しける"),
                    (
                        "実らざる 木の枝折れて 落ちにけり",
                        "根は確かなれど 花は遠かり",
                    ),
                ),
            ),
            (
                "末凶".to_string(),
                (
                    ("日暮れて なお遠くある 宿の灯", "足は重くて 進みかねつつ"),
                    ("枯れ枝に 烏の鳴くは 夕間暮れ", "末の頼みも 薄くなりゆく"),
                    ("底冷えの 夜半に夢の 覚め果てて", "明けぬ夜長く 暁は遠し"),
                ),
            ),
            (
                "大凶".to_string(),
                (
                    ("闇深く 星の影さへ 見えぬ夜に", "ただ静まりて 時を待つべし"),
                    (
                        "吹雪く野に 道も絶え果て 立ち尽くす",
                        "春の便りの 来るを待つ身に",
                    ),
                    ("底なしの 淵を覗けば 身の震ふ", "退くも勇気 進むなかれ"),
                ),
            ),
        ])
    })
}

pub fn __data_SUMMARIES() -> &'static HashMap<String, Vec<String>> {
    static DATA: std::sync::OnceLock<HashMap<String, Vec<String>>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| HashMap::from([("大吉".to_string(), ("何事も心のままに運ぶ時運の盛り。ただし驕れば運は逃げるゆえ、謙虚さを忘れるな。", "長年の願いも叶う絶好の運気。人への感謝を忘れず、思い切って進むが良い。", "運気は頂点にある。新しい事に挑む好機なれど、足元を固める慎重さも持て。")), ("中吉".to_string(), ("物事は順調に整いゆく運気。あと一押しの努力が実を結ぶであろう。", "望みは高く持って良い時運。ただし油断すれば小吉にも劣る、気を引き締めよ。", "周囲の助けも得られる良い運気。焦らず着実に進めば望み叶う。")), ("小吉".to_string(), ("大きな実りではないが、確かな幸が積み重なる運気。日々の小さな喜びを大切に。", "運気は上向き。欲張らず、今あるものを守り育てれば次第に開ける。", "ささやかな願いが叶う時運。感謝の心が更なる幸を呼ぶであろう。")), ("吉".to_string(), ("運気は平穏にして良好。普段通りの努力が実を結ぶ穏やかな時運である。", "物事は滞りなく運ぶであろう。新しい事も試みて良い時期。", "心安らかに過ごせる運気。周囲との和を大切にすれば更に良くなる。")), ("半吉".to_string(), ("運気は半ば開きつつある。焦って動けば損をし、落ち着いて進めば実る。", "良い芽はあるが、まだ形にならぬ時運。準備を怠らなければ吉に転じる。", "望みの半ばは叶う運気。残りは自らの努力と忍耐次第である。")), ("末吉".to_string(), ("初めは思い通りに運ばないが、終わりには良い結果が待つ運気。諦めるな。", "苦労は多いが、末に報われる時運。辛抱強く進めば道は開ける。", "今は実らなくとも、やがて実る兆しあり。種を蒔き続けることが大切。")), ("末小吉".to_string(), ("末に小さな幸が訪れる運気。大きな期待はせず、身近な喜びを見つけよ。", "運気は控えめながら上向き。無理をしなければ小さな望みは叶うであろう。", "目立つ幸ではないが、穏やかな日々が待つ時運。足るを知るが吉。")), ("凶".to_string(), ("運気は低く、物事は滞りがち。無理に動かず、静かに時を待つが賢明。", "思わぬ障りが出やすい時運。大事な決断は先に延ばし、身の回りを整えよ。", "今は忍耐の時期。焦れば傷は深くなる。慎重に日々を過ごすべし。")), ("小凶".to_string(), ("小さな災いが降りかかりやすい運気。油断をしなければ大事には至らない。", "運気はやや下り坂。確認を怠ると小さな綻びが広がるゆえ注意せよ。", "些細な行き違いに気を付けよ。冷静に対処すれば難は小さく済む。")), ("半凶".to_string(), ("運気は半ば塞がり、思うように進まぬ時運。計画の見直しが必要である。", "良い兆しと悪い兆しが交錯する。欲を出せば凶に傾くゆえ控えめに。", "障りが多く、心労の絶えぬ時期。助けを求める勇気も必要である。")), ("末凶".to_string(), ("運気は低く、好転の兆しは遠い。末に至るまで用心を怠るな。", "初め良く見えても油断は禁物。終わりに難が待ち受けやすい時運。", "今は雌伏の時。無理な挑戦は避け、来るべき時に備えて力を蓄えよ。")), ("大凶".to_string(), ("運気は最も低く、何事も思うに任せぬ時運。動かず、静かに嵐の過ぎるを待て。", "災いが重なりやすい時期。大事な事は全て先延ばしにし、身を守るを第一とせよ。", "今は耐えるほか無い運気。しかしいつまでも続く冬は無い。希望を捨てるな。"))]))
}

pub fn __data_ITEM_FORTUNES() -> &'static HashMap<String, HashMap<String, Vec<String>>> {
    static DATA: std::sync::OnceLock<HashMap<String, HashMap<String, Vec<String>>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "大吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "思いのままに叶う",
                            "長年の望みも叶う時",
                            "願えば叶う絶好の運気",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る。嬉しい知らせを携えて",
                            "来る。遅れることなし",
                            "来る。思いがけぬ再会あり",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出る。手近な所にあり",
                            "出る。探すまでもなく見つかる",
                            "出る。人の手を借りて戻る",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "大いに良し。何処へでも",
                            "良し。思わぬ幸に恵まれる",
                            "良し。連れとの旅が吉",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "大いに利あり。攻めるべし",
                            "利益大。信用が実を結ぶ",
                            "繁盛する。新しい取引も吉",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "努力は必ず実る。安心して励め",
                            "大いに進む。目標を高く持て",
                            "実力以上が出せる運気",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "思いは実る。勇気を出せ",
                            "良縁あり。進展は早い",
                            "心は通じ合う。迷うな",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "速やかに治る。心配なし",
                            "回復に向かう。養生が効く",
                            "軽く済む。安心して良い",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "大いに良し。急いでも良い",
                            "良し。良い住まいが見つかる",
                            "良し。新生活は順調",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "整う。良縁に恵まれる",
                            "まとまる。周囲も喜ぶ縁",
                            "進めて良し。吉日を選べ",
                        ),
                    ),
                ]),
            ),
            (
                "中吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶う。焦らなければ確実",
                            "叶う兆し十分にあり",
                            "努力次第で大きく叶う",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る。少し遅れるであろう",
                            "来る。音信が先に届く",
                            "来る。夕方以降が濃厚",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出る。探し方を変えれば見つかる",
                            "出る。身近な人の近くにあり",
                            "出る。諦めかけた頃に",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "良し。計画通りに進め",
                            "良し。道中の小難はあれど無事",
                            "良し。西の方角が特に吉",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "利あり。着実に伸びる",
                            "利益は確実。焦るな",
                            "良い取引に恵まれる",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "励めば実る。手を抜くな",
                            "進歩あり。復習が実を結ぶ",
                            "集中すれば成果は大きい",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "進展あり。一歩踏み出せ",
                            "良い兆し。素直になれば実る",
                            "縁は深まる。焦らずに",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "治る。少し時を要する",
                            "回復は順調。無理はするな",
                            "養生すれば確実に良くなる",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "良し。じっくり選べば吉",
                            "良し。急がなければ良い物件あり",
                            "進めて良い。東が吉",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "まとまる方向。話を進めよ",
                            "良縁。周囲の後押しあり",
                            "整いゆく。焦らずとも良い",
                        ),
                    ),
                ]),
            ),
            (
                "小吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "小さな望みから叶い始める",
                            "叶うが欲張れば逃げる",
                            "時を待てば少しずつ叶う",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る。気長に待てば来る",
                            "来る。予定より遅れるであろう",
                            "音信あり。来訪はその後",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出る。意外な場所から",
                            "出る。家族に尋ねてみよ",
                            "出る。高い所を探せ",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "良し。近場が特に吉",
                            "小旅行が吉。大事には至らず",
                            "良し。土産運あり",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "小さい利が積み重なる",
                            "利は薄いが確実にある",
                            "焦らなければ損はなし",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "少しずつ進む。継続が力",
                            "小さな成果が積み上がる",
                            "基礎を固めれば伸びる",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "小さな進展あり。焦るな",
                            "縁は細くとも繋がっている",
                            "優しさが実を結ぶ兆し",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "治る。長引かぬよう養生せよ",
                            "回復に向かう。小さな不調のみ",
                            "心配は少ない。休息が薬",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "良し。ただし急ぐな",
                            "小規模な移転が吉",
                            "良し。身近な場所に良縁",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "少しずつ整う。急ぐな",
                            "まとまる兆しあり。待て",
                            "良縁は近い。見逃すな",
                        ),
                    ),
                ]),
            ),
            (
                "吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶う。普段の行いが実る",
                            "叶う方向。誠実に進め",
                            "望みは届く。焦らずに",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る。約束通りに",
                            "来る。昼頃が目安",
                            "来る。手土産を持って",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出る。置いた場所を思い出せ",
                            "出る。引き出しの中を探せ",
                            "出る。諦めず探せば見つかる",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "良し。無事に往き帰る",
                            "良し。同行者と和せよ",
                            "良し。北の方角が吉",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "利あり。誠実な商いが実る",
                            "順調。いつも通りに進め",
                            "利益は標準。安定する",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "励めば伸びる。油断するな",
                            "成果は出る。復習を怠るな",
                            "着実に進む。焦る必要なし",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "穏やかに進展する",
                            "縁は続く。誠実さが鍵",
                            "良い関係が築ける時期",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "治る。医師の言う通りに",
                            "回復する。焦らず養生せよ",
                            "軽快に向かう。心配するな",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "良し。時期を選べば吉",
                            "進めて良い。南が吉",
                            "良し。家族の同意が鍵",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "整う。順調に進むであろう",
                            "まとまる。良い縁である",
                            "話は進む。誠意を見せよ",
                        ),
                    ),
                ]),
            ),
            (
                "半吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "半ば叶う。残りは努力次第",
                            "叶いかけるが油断すれば逸れる",
                            "焦れば遠のく。落ち着けば叶う",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来るか来ないか半々。音信はある",
                            "来るが大いに遅れる",
                            "半ば諦めかけた頃に来る",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出るか出ないか際どい所",
                            "出る可能性は半ば。人に聞け",
                            "手間はかかるが出る兆しあり",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "行くなら慎重に。計画を練れ",
                            "近場なら良し。遠方は控えめに",
                            "連れ次第。準備が運を分ける",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "利は半ば。欲を出せば損する",
                            "持ち直す兆し。焦るな",
                            "良い話と悪い話が半々に見極めよ",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "怠れば落ち、励めば伸びる境目",
                            "半分は届いている。詰めが甘い",
                            "努力の方向を正せば実る",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "気持ちは半ば通じている",
                            "進むも退くも自分次第",
                            "縁はあるが育てる努力が要る",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "治るが長引く恐れ。養生せよ",
                            "良くなりかけて油断すると戻る",
                            "半ば回復。無理は禁物",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "急ぐな。半ば整ってから動け",
                            "良い話は半々。条件を確かめよ",
                            "時期尚早。下調べを重ねよ",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "半ば整う。あと一押しが要る",
                            "話は出るが決め手に欠ける",
                            "相手の気持ちを確かめてから",
                        ),
                    ),
                ]),
            ),
            (
                "末吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "今は叶わずとも末に叶う",
                            "遅れて叶う。諦めるな",
                            "初めは難しく末に望みあり",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "遅れて来る。気長に待て",
                            "来るが季節が変わる頃",
                            "音信が遅いが来訪はある",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "すぐには出ないが末に見つかる",
                            "出る。忘れた頃にひょっこりと",
                            "出る。人の手に渡って戻る",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "初めの障りはあれど末は順調",
                            "出発を遅らせれば吉",
                            "帰り道に幸あり。計画は慎重に",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "初めは苦しく末に利が出る",
                            "今は種まき。収穫は後になる",
                            "焦れば損。末に持ち直す",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "今は伸び悩むが末に開ける",
                            "苦労の末に理解が深まる",
                            "諦めず続ければ末に実る",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "今は実らずとも末に縁が結ばれる",
                            "遅れて進展する。焦るな",
                            "すれ違いの末に心が通じる",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "長引くが末には回復する",
                            "今は辛いが次第に軽くなる",
                            "完治は先だが希望はある",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "急げば損。末の時期が吉",
                            "今は動くな。機を待てば好機あり",
                            "遅らせるほど良い物件に当たる",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "今は整わずとも末にまとまる",
                            "遅れて良縁が訪れる",
                            "焦れば壊れる。時を待てば整う",
                        ),
                    ),
                ]),
            ),
            (
                "末小吉".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "末に小さく叶う。多くは望むな",
                            "大きな望みは遠いが小望みは叶う",
                            "今は叶わず。末に兆しあり",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来るが大いに遅れるであろう",
                            "音信のみ先に。来訪は末になる",
                            "来る可能性は薄いが零ではない",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出にくい。出れば僥倖と思え",
                            "末に見つかるかも知れない",
                            "探す手間ほどの価値は薄い",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "末に小さな楽しみ。無理は避けよ",
                            "近場で十分。遠出は控えめに",
                            "帰路に小さな幸あり",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "利は薄い。末に少し戻る",
                            "大きな取引は避け小さく守れ",
                            "損はせぬが儲けも少ない",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "末に少し伸びる。今は基礎を守れ",
                            "成果は望めずとも前進はする",
                            "怠れば落ちる。現状維持が目標",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "末に小さな進展があるやも知れぬ",
                            "縁は細い。今は育てる時期",
                            "期待し過ぎるな。自然に任せよ",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "回復は遅いが末に軽くなる",
                            "長引く。焦らず養生に徹せよ",
                            "大事には至らずとも油断するな",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "急ぐな。末の方が条件は良い",
                            "今の場所でもう少し様子を見よ",
                            "動くなら小規模に留めよ",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "末に話が出るかも知れない",
                            "今は整わない。時を待て",
                            "小さな縁から始まる兆し",
                        ),
                    ),
                ]),
            ),
            (
                "凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶い難い。今は望みを変えよ",
                            "叶わない。時を改めよ",
                            "障害が多く望みは遠い",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来ない。音信も途絶えがち",
                            "来ない。他を当たれ",
                            "待てど来ず。諦めが肝心",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出ない。人の手に渡ったか",
                            "出にくい。探すだけ無駄足",
                            "出ない。新しく買い直せ",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "控えよ。道中に障りあり",
                            "今は旅立つ時期ではない",
                            "行けば災いが寄る。延期せよ",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "損が出る。手を広げるな",
                            "利なし。新しい話には乗るな",
                            "焦れば大損。守りに徹せよ",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "実らない。やり方を変えよ",
                            "怠りが祟る。立て直しが必要",
                            "集中できず落ちる。環境を整えよ",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "実らない。すれ違いが続く",
                            "縁は薄い。今は引くが吉",
                            "思いは届かない。時を改めよ",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "長引く。養生に専念せよ",
                            "重くなる恐れ。早めに医師へ",
                            "油断すれば悪化する。用心せよ",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "控えよ。今の場所に留まれ",
                            "動けば損。時期を改めよ",
                            "悪い話に乗りやすい。断れ",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "まとまらない。無理に進めるな",
                            "破談の恐れ。今は話を出すな",
                            "縁が遠い。時を待て",
                        ),
                    ),
                ]),
            ),
            (
                "小凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶いにくい。小さな望みに絞れ",
                            "今は届かない。準備に徹せよ",
                            "邪魔が入る。一旦引け",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来る気配は薄い。音信を待て",
                            "来ないか大いに遅れる",
                            "期待外れに終わる恐れ",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出にくい。隅々まで探し直せ",
                            "出る可能性は低い",
                            "出ても傷んでいるかも知れぬ",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "小さな障りあり。用心して行け",
                            "予定の変更を覚悟せよ",
                            "無理な日程は災いの元",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "小さい損が出る。見極めよ",
                            "利は薄く障りあり。慎重に",
                            "良い話ほど疑ってかかれ",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "伸び悩む。油断すると落ちる",
                            "小さな躓きが響く。復習せよ",
                            "集中が続かない。工夫が必要",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "小さな行き違いが起きやすい",
                            "縁はあるが今は曇りがち",
                            "言葉足らずが誤解を招く",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "長引き気味。無理をすれば悪化",
                            "小さな不調が続く。休め",
                            "回復は遅い。焦るな",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "小さい障りあり。急ぐな",
                            "条件をよく確かめないと損する",
                            "時期を少し遅らせよ",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "小さな障りで止まりやすい",
                            "話は出ても進みにくい",
                            "焦れば壊れる。様子を見よ",
                        ),
                    ),
                ]),
            ),
            (
                "半凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "半ば障りに遮られる。望みは遠い",
                            "叶う見込み薄し。引き際を考えよ",
                            "邪魔が多く今は進むな",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来ない可能性が高い",
                            "音信はあるが来訪は遠い",
                            "半ば諦めるが賢明",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出ない可能性が高い。諦めも必要",
                            "人の手に渡り戻り難い",
                            "出ても半ば傷んでいるであろう",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "障りが多い。延期が無難",
                            "行くなら覚悟が要る。無理するな",
                            "道中の難を覚悟せよ",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "損の方が多い。手を出すな",
                            "半ば騙されやすい。契約は見直せ",
                            "利は遠い。守りを固めよ",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "落ちる恐れが強い。猛省せよ",
                            "努力が空回りする。助言を求めよ",
                            "このままでは実らない",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "すれ違いが深まる。距離を置け",
                            "縁は曇り切っている。今は退け",
                            "思いが空回りする時期",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "悪化の恐れ。医師を変えるも手",
                            "半ば重い。用心に用心を重ねよ",
                            "回復は遠い。養生に専念せよ",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "動けば障りが多い。今は留まれ",
                            "悪い条件に当たりやすい。断れ",
                            "時期が悪い。先延ばしにせよ",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "半ば壊れかけている。無理は禁物",
                            "まとまる見込みは薄い",
                            "話が進んでも障りが出る",
                        ),
                    ),
                ]),
            ),
            (
                "末凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "初め良く見えても末に叶わない",
                            "望みは末に遠のく。今は進むな",
                            "叶う兆しは末に消える。用心せよ",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "末まで待てど来ない恐れ",
                            "音信はあれど来訪は末に絶える",
                            "来る話が流れる恐れあり",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "末まで出ない可能性が高い",
                            "出る話が途中で消える。諦めよ",
                            "見つかる見込みは末に絶たれる",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "帰路に障りあり。計画は見送れ",
                            "末に難が待つ旅。今は行くな",
                            "初め順調でも末に崩れる",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "初めの儲け話は末に損へ転ぶ",
                            "末に資金が詰まる。用心せよ",
                            "利は末に消える。契約を急ぐな",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "末に落ちる恐れ。気を抜くな",
                            "詰めの甘さが末に祟る",
                            "今のやり方では末に実らない",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "末にすれ違う。深追いはするな",
                            "初めの熱は末に冷める恐れ",
                            "縁は末に途切れやすい",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "末に重くなる恐れ。早めの対処を",
                            "長引き末に悪化する兆し",
                            "油断が末に祟る。養生せよ",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "末に障りが出る。今は動くな",
                            "良い話が末に流れる恐れ",
                            "移った先で難が出やすい",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "末に破談の恐れ。慎重に進めよ",
                            "まとまりかけても末に崩れる",
                            "話は末に流れる。時を改めよ",
                        ),
                    ),
                ]),
            ),
            (
                "大凶".to_string(),
                HashMap::from([
                    (
                        "願望".to_string(),
                        (
                            "叶わない。今は全てを止めよ",
                            "望むだけ傷が深くなる。諦めよ",
                            "望んでも障りばかり。時を待て",
                        ),
                    ),
                    (
                        "待人".to_string(),
                        (
                            "来ない。待ち続けるな",
                            "音信絶え来訪なし",
                            "来ない。期待を持つな",
                        ),
                    ),
                    (
                        "失物".to_string(),
                        (
                            "出ない。二度と戻らないと思え",
                            "出ない。諦めて次へ進め",
                            "人の手に渡り既に遠くにある",
                        ),
                    ),
                    (
                        "旅行".to_string(),
                        (
                            "絶対に控えよ。災いが待つ",
                            "行けば難に遭う。今は旅立つな",
                            "全ての旅は見送るが身のため",
                        ),
                    ),
                    (
                        "商売".to_string(),
                        (
                            "大損の恐れ。一切の取引を止めよ",
                            "手を出せば破綻しかねない",
                            "誘いは全て罠と思え。断れ",
                        ),
                    ),
                    (
                        "学問".to_string(),
                        (
                            "全く実らない。休んで立て直せ",
                            "落ちる。無理をすれば心身を壊す",
                            "勉強どころではない。休息が先",
                        ),
                    ),
                    (
                        "恋愛".to_string(),
                        (
                            "縁は無い。一人で静かに過ごせ",
                            "近づけば傷つく。離れるが良い",
                            "思いは災いを呼ぶ。忘れる努力を",
                        ),
                    ),
                    (
                        "病気".to_string(),
                        (
                            "重くなる恐れ。直ちに医師の元へ",
                            "命に関わる恐れ。用心せよ",
                            "長く重い。周囲の助けを借りよ",
                        ),
                    ),
                    (
                        "転居".to_string(),
                        (
                            "絶対に動くな。今の場所が安全",
                            "移れば災いが付いて来る",
                            "話は全て断れ。時期が最悪",
                        ),
                    ),
                    (
                        "縁談".to_string(),
                        (
                            "破談が身のため。今は話を出すな",
                            "結べば不幸を招く縁。避けよ",
                            "まとまる見込みなし。時を待て",
                        ),
                    ),
                ]),
            ),
        ])
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Fortune {
    pub number: i64,
    pub rank: String,
    pub waka: (String, String),
    pub summary: String,
    pub items: Vec<(String, String)>,
    pub format: String,
}
impl std::fmt::Display for Fortune {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Fortune(")?;
        write!(__f, "number={}", self.number)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "rank='{}'",
            self.rank.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "waka={:?}", self.waka)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "summary='{}'",
            self.summary.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "items={:?}", self.items)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "format='{}'",
            self.format.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl Fortune {
    pub fn __xlate_placeholder() -> Self {
        Self {
            number: 0i64,
            rank: String::new(),
            waka: (String::new(), String::new()),
            summary: String::new(),
            items: Vec::new(),
            format: String::new(),
        }
    }
    pub fn new(
        number: i64,
        rank: String,
        waka: (String, String),
        summary: String,
        items: Vec<(String, String)>,
        format: String,
    ) -> Self {
        Self {
            number,
            rank,
            waka,
            summary,
            items,
            format,
        }
    }
    // UNIMPLEMENTED: function to_dict: return type annotation has no Rust equivalent in v1 (core/general/omikuji/fortunes.py:347:4)
    // UNIMPLEMENTED: function `from_dict` has unannotated parameter(s): raw (core/general/omikuji/fortunes.py:358:4)
}

// UNIMPLEMENTED: function `_weighted_pick` has unannotated parameter(s): options, weights (core/general/omikuji/fortunes.py:374:0)

pub fn pick_format(rng: __XlateRandom) -> String {
    _weighted_pick(rng, __data_FORMATS(), __data_FORMAT_WEIGHTS())
}

pub fn pick_rank(rng: __XlateRandom, fmt: String) -> String {
    let mut weights = FORMAT_RANK_WEIGHTS
        .get(&fmt)
        .cloned()
        .unwrap_or(__data_RANK_WEIGHTS());
    _weighted_pick(rng, __data_RANKS(), weights)
}

pub fn draw_fortune(rng: __XlateRandom) -> Fortune {
    let mut fmt = pick_format(rng);
    let mut rank = pick_rank(rng, fmt);
    let mut number = rng.randint(1, 100);
    let mut waka = __xlate_index(
        &__data_WAKA()
            .get(&rank)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
            .clone(),
        rng.randrange(
            0,
            ((__data_WAKA()
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone())
            .len() as i64),
            1,
        ) as i64,
    );
    let mut summary = __xlate_index(
        &__data_SUMMARIES()
            .get(&rank)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
            .clone(),
        rng.randrange(
            0,
            ((__data_SUMMARIES()
                .get(&rank)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
                .clone())
            .len() as i64),
            1,
        ) as i64,
    );
    let mut pools = __data_ITEM_FORTUNES()
        .get(&rank)
        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", rank)))
        .clone();
    let mut items = __data_ITEMS()
        .iter()
        .cloned()
        .map(|name| {
            (
                name.clone(),
                __xlate_index(
                    &pools
                        .get(&name)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name)))
                        .clone(),
                    rng.randrange(
                        0,
                        ((pools
                            .get(&name)
                            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", name)))
                            .clone())
                        .len() as i64),
                        1,
                    ) as i64,
                ),
            )
        })
        .iter()
        .cloned()
        .collect::<Vec<_>>();
    Fortune::new(number, rank, waka, summary, items, fmt)
}

pub fn seeded_rng(guild_id: i64, user_id: i64, day: String) -> __XlateRandom {
    random.Random(format!("omikuji-v1:{}:{}:{}", guild_id, user_id, day))
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut FORMAT_RANK_WEIGHTS: HashMap<String, Vec<i64>> = HashMap::from([
            ("normal".to_string(), __data_RANK_WEIGHTS()),
            (
                "luxury".to_string(),
                (22, 22, 18, 22, 5, 6, 2, 2, 1, 0, 0, 0),
            ),
            (
                "spicy".to_string(),
                (4, 8, 10, 16, 8, 12, 6, 16, 7, 5, 4, 4),
            ),
            (
                "gaming".to_string(),
                (18, 20, 16, 22, 6, 8, 3, 4, 1, 1, 0, 1),
            ),
        ]);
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
