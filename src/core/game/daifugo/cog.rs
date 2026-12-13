//! 大富豪: 場のカードより強いカードを同じ枚数で出していき、早く手札をなくした人ほど上の身分になる。
//!
//! - スラッシュコマンドは増やさず、/game の「大富豪」から募集する（GameHub が start_recruit を呼ぶ）。
//! - 3〜6 人。足りないときは Bot が入る。絵文字は使わず、カードは "S5"・"HK"・"JOKER" のような文字で表す
//!   （S=スペード H=ハート D=ダイヤ C=クラブ）。場のカードと自分の手札は、共通基盤
//!   （core/game/hub/board_image.py）のカード画像でも表示する（テキスト表示は併記）。
//! - 基本ルールだけ: 1 枚・2 枚（ペア）・3 枚・4 枚を同じ数字でそろえて出す。場と同じ枚数で、より強い数字だけ出せる。
//!   強さは 3 が最弱、2 が最強、ジョーカーはさらに強い（ジョーカーは 1 枚出しだけ）。
//!   ほかの全員がパスしたら場を流し、最後に出した人から（上がっていれば次の人から）。
//! - 4 枚出しで革命（数字の強さが逆になる。ジョーカーはいつでも最強）。もう一度 4 枚出しで戻る。
//! - 出すカードは「手札から出す」で本人にだけ見えるメニューから選ぶ。
//! - 手番は 30 秒。時間切れはパス（場が空で自分が親のときは一番弱いカードを出す）。
//! - 結果は 大富豪・富豪・平民・貧民・大貧民。大富豪の勝利を core/game/hub/party_ranking.py に記録する（人間 2 人以上のときだけ）。

use std::collections::HashSet;

use serde_json::Value;

static __XLATE_NULL: serde_json::Value = serde_json::Value::Null;
fn __get<'a>(v: &'a serde_json::Value, k: &str) -> &'a serde_json::Value {
    v.get(k).unwrap_or(&__XLATE_NULL)
}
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
fn __len(v: &serde_json::Value) -> i64 {
    match v {
        serde_json::Value::Array(a) => a.len() as i64,
        serde_json::Value::Object(o) => o.len() as i64,
        serde_json::Value::String(s) => s.chars().count() as i64,
        _ => 0,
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
async fn __xlate_catch_future<T, F: std::future::Future<Output = T>>(
    __f: F,
) -> Result<T, Box<dyn std::any::Any + Send>> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(__v)) => std::task::Poll::Ready(Ok(__v)),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__payload)),
        }
    })
    .await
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

// import logging (mapped)

// import random (mapped)

// import discord (subset mapped)

// project import `core.game.hub` resolved via crate::

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached, render_card_hand (core/game/daifugo/cog.py:23:0)

pub use crate::core::game::hub::game_v2::text_panel;
pub use crate::core::game::hub::game_v2::GamePanelView;
// UNIMPLEMENTED: project import `core.game.hub.game_v2` has unresolved symbol(s): LobbyView, safe_delete (core/game/daifugo/cog.py:24:0)

// import discord.ext (subset mapped)

// project import `core.game.hub` resolved via crate::

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.daifugo.cog"))
}

pub const GAME_ID: &str = "daifugo";

pub const COLOR: i64 = 16777215;

pub const RECRUIT_SECONDS: i64 = 30;

pub const TURN_SECONDS: i64 = 30;

pub const BOT_SECONDS: i64 = 1;

pub const MIN_PLAYERS: i64 = 3;

pub const MAX_PLAYERS: i64 = 6;

pub fn __data_BOT_IDS() -> &'static (i64, i64) {
    static DATA: std::sync::OnceLock<(i64, i64)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| (-1, -2))
}

pub const JOKER: &str = "JOKER";

pub const PASS: &str = "パス";

pub const SUITS: &str = "SHDC";

pub const ORDER: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K", "A", "2",
);

pub fn make_deck() -> Vec<Value> {
    todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported")
        + vec![JOKER.to_string()]
}

pub fn rank(card: String) -> String {
    if card.as_str() == JOKER {
        JOKER.to_string()
    } else {
        __xlate_slice_str(&card, Some(1 as i64), None, None)
    }
}

pub fn strength(r: String, revolution: bool) -> i64 {
    if r.as_str() == JOKER {
        return 100;
    }
    let mut i = ORDER.index(r);
    if revolution {
        ((ORDER).len() as i64) - 1 - i
    } else {
        i
    }
}

pub fn sort_hand(hand: Vec<Value>) -> Vec<Value> {
    {
        let mut __v = hand.clone();
        let __kf = |c| (strength(rank(c), false), c);
        __v.sort_by(|__a, __b| {
            __kf(__a)
                .partial_cmp(&__kf(__b))
                .unwrap_or(std::cmp::Ordering::Equal)
        });
        if false {
            __v.reverse();
        }
        __v
    }
}

pub const SUIT_MARKS: &[(&str, &str)] = &[
    ("S", "スペード"),
    ("H", "ハート"),
    ("D", "ダイヤ"),
    ("C", "クラブ"),
];

pub fn card_label(card: String) -> String {
    if card.as_str() == JOKER {
        return "ジョーカー".to_string();
    }
    format!(
        "{}{}",
        SUIT_MARKS
            .iter()
            .find(|(__k, _)| *__k == __xlate_str_index(&card, 0 as i64).as_str())
            .map(|(_, __v)| *__v)
            .unwrap_or(__xlate_str_index(&card, 0 as i64)),
        __xlate_slice_str(&card, Some(1 as i64), None, None)
    )
}

// UNIMPLEMENTED: function `label` has unannotated parameter(s): play (core/game/daifugo/cog.py:80:0)

// UNIMPLEMENTED: function `legal_plays` has unannotated parameter(s): table (core/game/daifugo/cog.py:84:0)

pub fn titles(n: i64) -> Vec<Value> {
    if n <= 1 {
        return {
            let __src: Vec<String> =
                (__xlate_slice_vec(&vec!["大富豪".to_string()], None, Some(n as i64), None));
            __src
                .into_iter()
                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                .collect::<Vec<Value>>()
        };
    }
    if n == 2 {
        return vec![
            serde_json::Value::String(("大富豪").to_string()),
            serde_json::Value::String(("大貧民").to_string()),
        ];
    }
    if n == 3 {
        return vec![
            serde_json::Value::String(("大富豪").to_string()),
            serde_json::Value::String(("平民").to_string()),
            serde_json::Value::String(("大貧民").to_string()),
        ];
    }
    {
        let __src: Vec<String> = (((vec!["大富豪".to_string(), "富豪".to_string()])
            .iter()
            .cloned()
            .chain(
                ({
                    let __seq = (vec!["平民".to_string()]);
                    let __n = (n - 4).max(0) as usize;
                    __seq
                        .iter()
                        .cloned()
                        .cycle()
                        .take(__seq.len() * __n)
                        .collect::<Vec<_>>()
                })
                .iter()
                .cloned(),
            )
            .collect::<Vec<_>>())
        .iter()
        .cloned()
        .chain(
            (vec!["貧民".to_string(), "大貧民".to_string()])
                .iter()
                .cloned(),
        )
        .collect::<Vec<_>>());
        __src
            .into_iter()
            .map(|__x| serde_json::to_value(&(__x)).unwrap())
            .collect::<Vec<Value>>()
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct DaifugoGame {
    pub players: Value,
    pub hands: Value,
    pub finished: Vec<Value>,
    pub phase: String,
    pub turn: Option<Value>,
    pub table: Option<Value>,
    pub last_player: Option<Value>,
    pub passed: HashSet<Value>,
    pub revolution: bool,
    pub acted: bool,
    pub cleared: bool,
    pub eight_cut: bool,
    pub rule_eight_cut: bool,
    pub rule_spade3: bool,
    pub human_pass_streak: Value,
    pub auto_ended: bool,
}
impl DaifugoGame {
    pub fn __xlate_placeholder() -> Self {
        Self {
            players: serde_json::Value::Null,
            hands: serde_json::Value::Null,
            finished: Vec::new(),
            phase: String::new(),
            turn: None,
            table: None,
            last_player: None,
            passed: std::collections::HashSet::new(),
            revolution: false,
            acted: false,
            cleared: false,
            eight_cut: false,
            rule_eight_cut: false,
            rule_spade3: false,
            human_pass_streak: serde_json::Value::Null,
            auto_ended: false,
        }
    }
    pub fn new(channel_id: Value, guild_id: Value, host_id: Value) -> Self {
        let mut __this = Self {
            players: serde_json::Value::Null,
            hands: serde_json::Value::Null,
            finished: Vec::new(),
            phase: String::new(),
            turn: None,
            table: None,
            last_player: None,
            passed: std::collections::HashSet::new(),
            revolution: false,
            acted: false,
            cleared: false,
            eight_cut: false,
            rule_eight_cut: false,
            rule_spade3: false,
            human_pass_streak: serde_json::Value::Null,
            auto_ended: false,
        };
        __this.channel_id = channel_id.clone();
        __this.guild_id = guild_id.clone();
        __this.host_id = host_id.clone();
        __this.players = serde_json::Value::Object(vec![].into_iter().collect());
        __this.hands = serde_json::Value::Object(vec![].into_iter().collect());
        __this.finished = Vec::<serde_json::Value>::new();
        __this.phase = "recruit".to_string();
        __this.turn = None;
        __this.table = None;
        __this.last_player = None;
        __this.passed = std::collections::HashSet::new();
        __this.revolution = false;
        __this.acted = false;
        __this.cleared = false;
        __this.eight_cut = false;
        __this.rule_eight_cut = true;
        __this.rule_spade3 = false;
        __this.human_pass_streak = serde_json::Value::Object(vec![].into_iter().collect());
        __this.auto_ended = false;
        __this
    }
    pub fn is_bot(&mut self, uid: Option<Value>) -> bool {
        __data_BOT_IDS().contains(&uid)
    }
    pub fn name<__T0>(&mut self, __arg0: __T0) -> String {
        todo!("UNIMPLEMENTED: method `name` has unannotated parameter `uid`")
    }
    pub fn active(&mut self) -> Vec<Value> {
        {
            let __v = (self.players);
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
        .filter(|u| __truthy(&(__get(&self.hands, u))))
        .map(|u| u)
        .collect::<Vec<_>>()
    }
    pub fn next_active<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `next_active` has unannotated parameter `uid`")
    }
    pub fn start<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `start` has unannotated parameter `rng`")
    }
    pub fn legal<__T0>(&mut self, __arg0: __T0) -> Vec<Value> {
        todo!("UNIMPLEMENTED: method `legal` has unannotated parameter `uid`")
    }
    pub fn can_play<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> bool {
        todo!("UNIMPLEMENTED: method `can_play` has unannotated parameter `uid`")
    }
    pub fn play<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> String {
        todo!("UNIMPLEMENTED: method `play` has unannotated parameter `uid`")
    }
    pub fn pass_turn<__T0>(&mut self, __arg0: __T0) -> bool {
        todo!("UNIMPLEMENTED: method `pass_turn` has unannotated parameter `uid`")
    }
    pub const AUTO_END_HUMAN_PASSES: i64 = 2;
    pub fn _maybe_auto_end(&mut self) {
        if self.phase.as_str() != "playing" || self.auto_ended {
            return;
        }
        let mut active = self.active();
        let mut humans = active
            .iter()
            .filter(|u| !(self.is_bot(Some((**u)))))
            .map(|u| (*u).clone())
            .collect::<Vec<_>>();
        if !(!(humans).is_empty()) {
            return;
        }
        if !(humans.iter().all(|u| {
            __get_or(
                &self.human_pass_streak,
                (*u),
                serde_json::to_value(&(0)).unwrap(),
            ) >= DaifugoGame::AUTO_END_HUMAN_PASSES
        })) {
            return;
        }
        let mut order = {
            let __v = (self.players);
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
        let mut rest = {
            let mut __v = active.clone();
            let __kf = |u| {
                (
                    __len(&__get_or(&self.hands, u, serde_json::Value::Array(vec![]))),
                    {
                        let __v = u;
                        match order.iter().position(|__x| __x == &__v) {
                            Some(__p) => __p as i64,
                            None => __xlate_raise("ValueError", "value is not in list".to_string()),
                        }
                    },
                )
            };
            __v.sort_by(|__a, __b| {
                __kf(__a)
                    .partial_cmp(&__kf(__b))
                    .unwrap_or(std::cmp::Ordering::Equal)
            });
            if false {
                __v.reverse();
            }
            __v
        };
        self.finished.extend(rest);
        self.auto_ended = true;
        self.phase = "done".to_string();
        self.turn = None;
    }
    pub fn _advance<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `_advance` has unannotated parameter `uid`")
    }
    pub fn results(&mut self) -> Vec<Value> {
        {
            let __src: Vec<(Value, Value)> = (self
                .finished
                .iter()
                .zip(titles(((self.finished).len() as i64)).iter())
                .map(|(__a, __b)| (__a.clone(), __b.clone()))
                .collect::<Vec<_>>()
                .iter()
                .cloned()
                .collect::<Vec<_>>());
            __src
                .into_iter()
                .map(|__x| serde_json::to_value(&(__x)).unwrap())
                .collect::<Vec<Value>>()
        }
    }
}

pub fn table_text(g: DaifugoGame) -> String {
    let mut table = if (g.table).as_ref().is_some_and(|__x| __truthy(__x)) {
        label(g.table)
    } else {
        "（なし）".to_string()
    };
    format!(
        "{}{}",
        format!("場: {}", table),
        if g.revolution {
            "　【革命中】"
        } else {
            ""
        }
    )
}

pub fn card_spec_of(card: String) -> (String, String) {
    crate::core::game::hub::board_image::suited_card_spec(card, JOKER.to_string())
}

// UNIMPLEMENTED: function `cards_specs` has unannotated parameter(s): cards (core/game/daifugo/cog.py:285:0)

pub fn table_image(g: DaifugoGame) -> Option<Vec<u8>> {
    if !((g.table).as_ref().is_some_and(|__x| __truthy(__x))) {
        return { None };
    }
    let mut specs = cards_specs(g.table);
    Some(render_cached(("daifugo-table".to_string(), specs), || {
        render_card_hand(
            specs.into_iter().collect::<Vec<_>>(),
            "場のカード",
            104,
            1024,
        )
    }))
}

// UNIMPLEMENTED: function `hand_file` has unannotated parameter(s): cards, filename (core/game/daifugo/cog.py:298:0)

// UNIMPLEMENTED: class PlaySelect: inheritance from discord.ui.Select is not supported in v1 (core/game/daifugo/cog.py:306:0)

// UNIMPLEMENTED: class PlayView: inheritance from discord.ui.View is not supported in v1 (core/game/daifugo/cog.py:316:0)

// UNIMPLEMENTED: class TurnPanel: inheritance from GamePanelView is not supported in v1 (core/game/daifugo/cog.py:323:0)

#[derive(Clone)]
pub struct Daifugo {
    pub __base: __XlateCog,
    pub bot: __XlateBot,
    pub games: Value,
    pub _logs: Value,
}
impl Daifugo {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateCog::new({
                let mut __m = serde_json::Map::new();
                __m.insert(
                    "qualified_name".to_string(),
                    serde_json::Value::String("Daifugo".to_string()),
                );
                __m.insert(
                    "description".to_string(),
                    serde_json::Value::String("".to_string()),
                );
                __m.insert("commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("app_commands".to_string(), serde_json::Value::Array(vec![]));
                __m.insert("listeners".to_string(), serde_json::Value::Array(vec![]));
                serde_json::Value::Object(__m)
            }),
            bot: __XlateBot::placeholder(),
            games: serde_json::Value::Null,
            _logs: serde_json::Value::Null,
        }
    }
    pub fn new(bot: __XlateBot) -> Self {
        let mut __this = Self::__xlate_placeholder();
        __this.bot = bot.clone();
        __this.games = serde_json::Value::Object(vec![].into_iter().collect());
        __this._logs = serde_json::Value::Object(vec![].into_iter().collect());
        __this
    }
    pub fn __xlate_cog_meta(&self) -> serde_json::Value {
        self.__base.meta.clone()
    }
    pub fn get_qualified_name(&self) -> String {
        "Daifugo".to_string()
    }
    pub fn get_description(&self) -> String {
        "".to_string()
    }
    // UNIMPLEMENTED: function `start_recruit` has unannotated parameter(s): interaction (core/game/daifugo/cog.py:360:4)
    pub fn counts_text(&self, g: DaifugoGame) -> String {
        ({
            let __v = (g.players);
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
        .map(|u| {
            format!(
                "{}{}",
                format!(
                    "{}: {}枚",
                    g.name(u),
                    __len(&__get_or(&g.hands, u, serde_json::Value::Array(vec![])))
                ),
                if g.finished.contains(&(u)) {
                    "（上がり）"
                } else {
                    ""
                }
            )
        }))
        .collect::<Vec<_>>()
        .join("\n")
    }
    // UNIMPLEMENTED: function `run_game` has unannotated parameter(s): channel, rng (core/game/daifugo/cog.py:400:4)
    // UNIMPLEMENTED: function `_play_loop` has unannotated parameter(s): channel, rng (core/game/daifugo/cog.py:414:4)
    // UNIMPLEMENTED: function `play_turn` has unannotated parameter(s): channel, rng (core/game/daifugo/cog.py:418:4)
    // UNIMPLEMENTED: function `_send_log` has unannotated parameter(s): channel (core/game/daifugo/cog.py:443:4)
    // UNIMPLEMENTED: function `apply` has unannotated parameter(s): channel, uid, play (core/game/daifugo/cog.py:449:4)
    // UNIMPLEMENTED: function `_check_turn` has unannotated parameter(s): interaction (core/game/daifugo/cog.py:472:4)
    // UNIMPLEMENTED: function `open_hand` has unannotated parameter(s): interaction (core/game/daifugo/cog.py:479:4)
    // UNIMPLEMENTED: function `on_play` has unannotated parameter(s): interaction, play (core/game/daifugo/cog.py:495:4)
    // UNIMPLEMENTED: function `on_pass` has unannotated parameter(s): interaction (core/game/daifugo/cog.py:504:4)
    // UNIMPLEMENTED: function `show_hand` has unannotated parameter(s): interaction (core/game/daifugo/cog.py:513:4)
    // UNIMPLEMENTED: function `finish` has unannotated parameter(s): channel (core/game/daifugo/cog.py:525:4)
    pub fn _save_snapshot(&self, g: DaifugoGame) {
        if g.phase.as_str() != "playing" {
            return;
        }
        let mut state = serde_json::Value::Object(
            vec![
                (
                    ("host_id").to_string(),
                    serde_json::to_value(&(g.host_id)).unwrap(),
                ),
                (
                    ("players").to_string(),
                    serde_json::to_value(
                        &(g.players
                            .as_object()
                            .unwrap()
                            .iter()
                            .map(|(__k, __v)| (__k.clone(), __v.clone()))
                            .collect::<Vec<(String, serde_json::Value)>>()
                            .iter()
                            .filter_map(|__comp_item| {
                                let (uid, m) = __comp_item.clone();
                                Some(vec![
                                    serde_json::to_value(&(uid)).unwrap(),
                                    (if m.is_some() {
                                        crate::core::game::hub::game_restore::member_ref(m)
                                    } else {
                                        {
                                            let _ = (());
                                            serde_json::Value::Null
                                        }
                                    })
                                    .unwrap(),
                                ])
                            })
                            .collect::<Vec<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("hands").to_string(),
                    serde_json::to_value(
                        &(g.hands
                            .as_object()
                            .unwrap()
                            .iter()
                            .map(|(__k, __v)| (__k.clone(), __v.clone()))
                            .collect::<Vec<(String, serde_json::Value)>>()
                            .iter()
                            .filter_map(|__comp_item| {
                                let (uid, cards) = __comp_item.clone();
                                Some(vec![
                                    serde_json::to_value(&(uid)).unwrap(),
                                    serde_json::to_value(
                                        &({
                                            let __v = (cards);
                                            let mut __items: Vec<Value> = Vec::new();
                                            if let Some(__o) = __v.as_object() {
                                                __items = __o
                                                    .keys()
                                                    .map(|__k| Value::String(__k.clone()))
                                                    .collect();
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
                                ])
                            })
                            .collect::<Vec<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("finished").to_string(),
                    serde_json::to_value(&(g.finished.iter().cloned().collect::<Vec<_>>()))
                        .unwrap(),
                ),
                (
                    ("turn").to_string(),
                    serde_json::to_value(&(g.turn)).unwrap(),
                ),
                (
                    ("table").to_string(),
                    serde_json::to_value(
                        &(if g.table.is_some() {
                            g.table.into_iter().collect::<Vec<_>>()
                        } else {
                            ()
                        }),
                    )
                    .unwrap(),
                ),
                (
                    ("last_player").to_string(),
                    serde_json::to_value(&(g.last_player)).unwrap(),
                ),
                (
                    ("passed").to_string(),
                    serde_json::to_value(
                        &({
                            let mut __v = g.passed.iter().cloned().collect::<Vec<_>>();
                            __v.sort();
                            if false {
                                __v.reverse();
                            }
                            __v
                        }),
                    )
                    .unwrap(),
                ),
                (
                    ("revolution").to_string(),
                    serde_json::to_value(&(g.revolution)).unwrap(),
                ),
                (
                    ("cleared").to_string(),
                    serde_json::to_value(&(g.cleared)).unwrap(),
                ),
                (
                    ("eight_cut").to_string(),
                    serde_json::to_value(&(g.eight_cut)).unwrap(),
                ),
                (
                    ("rule_eight_cut").to_string(),
                    serde_json::to_value(&(g.rule_eight_cut)).unwrap(),
                ),
                (
                    ("rule_spade3").to_string(),
                    serde_json::to_value(&(g.rule_spade3)).unwrap(),
                ),
                (
                    ("human_pass_streak").to_string(),
                    serde_json::to_value(
                        &(g.human_pass_streak
                            .as_object()
                            .unwrap()
                            .iter()
                            .map(|(__k, __v)| (__k.clone(), __v.clone()))
                            .collect::<Vec<(String, serde_json::Value)>>()
                            .iter()
                            .filter_map(|__comp_item| {
                                let (uid, n) = __comp_item.clone();
                                Some(vec![serde_json::to_value(&(uid)).unwrap(), n])
                            })
                            .collect::<Vec<_>>()),
                    )
                    .unwrap(),
                ),
                (
                    ("auto_ended").to_string(),
                    serde_json::to_value(&(g.auto_ended)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        crate::core::game::hub::game_restore::save_session(
            "daifugo".to_string(),
            g.channel_id,
            g.guild_id,
            &(state),
        );
    }
    // UNIMPLEMENTED: function `_clear_snapshot` has unannotated parameter(s): channel_id (core/game/daifugo/cog.py:570:4)
    pub async fn restore_after_restart(&self) {
        let mut entries =
            crate::core::game::hub::game_restore::session_entries("daifugo".to_string());
        for (channel_id, entry) in entries.iter() {
            let mut restored: bool = false;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_1: Option<()> = None;
                let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_0 = __xlate_catch_future((async || -> Option<()> {
                    restored = (self._restore_session(channel_id, entry)).await;
                    None
                })())
                .await;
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
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_3 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "channel {}: 大富豪の復旧に失敗しました",
                                            channel_id
                                        ));
                                        restored = false;
                                        None
                                    }),
                                );
                                match __h_res_3 {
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
            if !(restored) {
                crate::core::game::hub::game_restore::clear_session(
                    "daifugo".to_string(),
                    channel_id,
                );
            }
        }
        crate::core::game::hub::game_restore::flush_store();
    }
    // UNIMPLEMENTED: function `_restore_session` has unannotated parameter(s): channel_id, entry (core/game/daifugo/cog.py:586:4)
    // UNIMPLEMENTED: function `_run_restored_session` has unannotated parameter(s): channel (core/game/daifugo/cog.py:623:4)
}

pub async fn setup(bot: __XlateBot) {
    {
        let __bot = bot.clone();
        __bot.add_cog(Daifugo::new(bot).__xlate_cog_meta())
    };
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        crate::core::game::hub::party_ranking::register(GAME_ID.to_string());
        let mut TurnView = TurnPanel;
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
