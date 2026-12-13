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
fn __xlate_parse_int(s: &str) -> i64 {
    match s.trim().parse::<i64>() {
        Ok(v) => v,
        Err(_) => __xlate_raise("ValueError", format!("invalid literal for int(): '{}'", s)),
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

#[derive(Clone, Debug, PartialEq)]
struct __XlateNamespace {
    attrs: Vec<(String, serde_json::Value)>,
}
impl __XlateNamespace {
    fn new(attrs: Vec<(String, serde_json::Value)>) -> Self {
        Self { attrs }
    }
    fn get_attr(&self, name: &str) -> serde_json::Value {
        match self.attrs.iter().find(|(k, _)| k == name) {
            Some((_, v)) => v.clone(),
            None => __xlate_raise(
                "AttributeError",
                format!("'types.SimpleNamespace' object has no attribute '{}'", name),
            ),
        }
    }
    fn set_attr(&mut self, name: &str, value: serde_json::Value) {
        if let Some(e) = self.attrs.iter_mut().find(|(k, _)| k == name) {
            e.1 = value;
        } else {
            self.attrs.push((name.to_string(), value));
        }
    }
    fn py_repr(&self) -> String {
        fn val_repr(v: &serde_json::Value) -> String {
            match v {
                serde_json::Value::Null => "None".to_string(),
                serde_json::Value::Bool(b) => {
                    if *b {
                        "True".to_string()
                    } else {
                        "False".to_string()
                    }
                }
                serde_json::Value::String(s) => format!("'{}'", s),
                serde_json::Value::Array(a) => format!(
                    "[{}]",
                    a.iter().map(val_repr).collect::<Vec<_>>().join(", ")
                ),
                serde_json::Value::Object(o) => format!(
                    "{{{}}}",
                    o.iter()
                        .map(|(k, v)| format!("'{}': {}", k, val_repr(v)))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                other => other.to_string(),
            }
        }
        let parts: Vec<String> = self
            .attrs
            .iter()
            .map(|(k, v)| format!("{}={}", k, val_repr(v)))
            .collect();
        format!("namespace({})", parts.join(", "))
    }
}
impl std::fmt::Display for __XlateNamespace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.py_repr())
    }
}
impl serde::Serialize for __XlateNamespace {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        use serde::ser::SerializeMap;
        let mut map = serializer.serialize_map(Some(self.attrs.len()))?;
        for (k, v) in &self.attrs {
            map.serialize_entry(k, v)?;
        }
        map.end()
    }
}

// import discord (subset mapped)

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): edit_message_v2 (core/vc/music/restore.py:2:0)

// import discord (subset mapped)

// import discord.ext (subset mapped)

// import asyncio (mapped)

// import time (mapped)

// import types (SimpleNamespace mapped)

// import logging (mapped)

// UNIMPLEMENTED: import `string` has no Rust mapping (core/vc/music/restore.py:9:0)

// import subprocess (mapped)

// import json (mapped)

// import io (mapped)

// import os (mapped)

// UNIMPLEMENTED: import `shlex` has no Rust mapping (core/vc/music/restore.py:14:0)

// import tempfile (mapped)

// UNIMPLEMENTED: import `yt_dlp` has no Rust mapping (core/vc/music/restore.py:16:0)

// UNIMPLEMENTED: import `struct` has no Rust mapping (core/vc/music/restore.py:17:0)

// import math (mapped)

// UNIMPLEMENTED: import `discord.ext` has no Rust mapping (core/vc/music/restore.py:19:0)

// import threading (mapped)

// import random (mapped)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/restore.py:22:0)

// UNIMPLEMENTED: import `scipy` has no Rust mapping (core/vc/music/restore.py:23:0)

// UNIMPLEMENTED: import `numpy` has no Rust mapping (core/vc/music/restore.py:24:0)

// import re (mapped)

// UNIMPLEMENTED: import `wave` has no Rust mapping (core/vc/music/restore.py:26:0)

// UNIMPLEMENTED: import `discord.opus` has no Rust mapping (core/vc/music/restore.py:27:0)

// project import `core.vc` resolved via crate::

pub use crate::core::vc::voice_session::VoiceBusy;
// UNIMPLEMENTED: project import `core.vc.voice_session` has unresolved symbol(s): get_manager (core/vc/music/restore.py:29:0)

// UNIMPLEMENTED: project import `core.vc.voice_media` has unresolved symbol(s): add_audio_source, has_audio_source, remove_audio_source (core/vc/music/restore.py:30:0)

pub use crate::core::support::legacy::Responder;

pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;

pub use crate::core::vc::music::music_activity::build_music_activity_snapshot;

pub use crate::core::vc::music::common::*;

pub use crate::core::vc::music::common::SNAPSHOT_INTERVAL_SECONDS;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new(&format!("{}", "cogs.sio_music")))
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct RestoreMixin {}
impl RestoreMixin {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    pub async fn cog_load(&self) {
        if !(self._snapshot_loop.is_running()) {
            self._snapshot_loop.start();
        }
    }
    // UNIMPLEMENTED: decorator `@tasks.loop(seconds=SNAPSHOT_INTERVAL_SECONDS)` is unsupported by default (core/vc/music/restore.py:48:4)
    pub async fn _snapshot_loop(&self) {
        for guild_id in self.states.into_iter().collect::<Vec<_>>() {
            self._save_music_snapshot(guild_id);
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    crate::core::vc::voice_restore::get_store()
                        .__base
                        .maybe_flush();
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
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_3 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    __data_logger().debug(&format!(
                                        "{}",
                                        "音楽スナップショットの定期保存に失敗しました"
                                    ));
                                    None
                                },
                            ));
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
    }
    pub fn _serialize_music_state(&self, guild_id: i64) -> Option<Value> {
        let mut state = self.states.get(guild_id);
        if state.is_none() {
            return { None };
        }
        let mut queue_items = vec![];
        for item in state["queue"]._queue.into_iter().collect::<Vec<_>>() {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (b62_id, filename, is_yt, target_input) escape into enclosing scope (core/vc/music/restore.py:78:12)
            queue_items.push(vec![target_input, filename, b62_id, is_yt]);
        }
        let mut current = ();
        let mut track = state.get("current_track");
        if track {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (b62_id, duration, filename, is_yt, stream_url) escape into enclosing scope (core/vc/music/restore.py:86:12)
            if stream_url.is_some() {
                let mut elapsed = (state.get("elapsed_offset", 0) || (0 != 0) as f64);
                if !(state.get("is_paused")) && state.get("start_time") {
                    elapsed += (0.0).max(
                        std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs_f64()
                            - (state["start_time"] as f64),
                    ) * (state.get("speed", 1.0) || (1.0 != 0.0) as f64);
                }
                if duration {
                    elapsed = (elapsed).min((duration as f64));
                }
                current = serde_json::Value::Object(
                    vec![
                        (
                            ("filename").to_string(),
                            serde_json::to_value(&(filename)).unwrap(),
                        ),
                        (
                            ("duration").to_string(),
                            serde_json::to_value(&(duration)).unwrap(),
                        ),
                        (
                            ("b62_id").to_string(),
                            serde_json::to_value(&(b62_id)).unwrap(),
                        ),
                        (
                            ("is_yt").to_string(),
                            serde_json::to_value(&(is_yt)).unwrap(),
                        ),
                        (
                            ("page_url").to_string(),
                            serde_json::to_value(&(state.get("current_yt_page_url"))).unwrap(),
                        ),
                        (
                            ("stream_url").to_string(),
                            serde_json::to_value(&(if is_yt { () } else { stream_url })).unwrap(),
                        ),
                        (
                            ("elapsed").to_string(),
                            serde_json::to_value(&((0.0).max(elapsed))).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                );
            }
        }
        if current.is_none() && !(!(queue_items).is_empty()) && !(state.get("autoplay_enabled")) {
            return { None };
        }
        let mut session = self.voice_sessions.get(guild_id);
        let mut panel = state.get("panel_message");
        let mut panel_ref = ();
        if panel.is_some() && getattr(panel, "id", ()).is_some() {
            let mut panel_channel = getattr(panel, "channel", ());
            if panel_channel.is_some() {
                panel_ref = serde_json::Value::Object(
                    vec![
                        (
                            ("channel_id").to_string(),
                            serde_json::to_value(
                                &({
                                    let _ = &panel_channel;
                                    ()
                                }),
                            )
                            .unwrap(),
                        ),
                        (
                            ("message_id").to_string(),
                            serde_json::to_value(&(panel.id)).unwrap(),
                        ),
                    ]
                    .into_iter()
                    .collect(),
                );
            }
        }
        Some(serde_json::Value::Object(
            vec![
                (
                    ("voice_channel_id").to_string(),
                    serde_json::to_value(&(if session { session.channel_id } else { () })).unwrap(),
                ),
                (
                    ("text_channel_id").to_string(),
                    serde_json::to_value(
                        &(if session {
                            {
                                let _ = (getattr(session.text_channel, "id", ()));
                                serde_json::Value::Null
                            }
                        } else {
                            {
                                let _ = (());
                                serde_json::Value::Null
                            }
                        }),
                    )
                    .unwrap(),
                ),
                (
                    ("user_id").to_string(),
                    serde_json::to_value(&(if session { session.user_id } else { () })).unwrap(),
                ),
                (
                    ("user_name").to_string(),
                    serde_json::to_value(&(if session { session.user_name } else { () })).unwrap(),
                ),
                (
                    ("queue").to_string(),
                    serde_json::to_value(&(queue_items)).unwrap(),
                ),
                (
                    ("current").to_string(),
                    serde_json::to_value(&(current)).unwrap(),
                ),
                (
                    ("is_paused").to_string(),
                    serde_json::to_value(&(state.get("is_paused"))).unwrap(),
                ),
                (
                    ("volume").to_string(),
                    serde_json::to_value(&(state.get("volume", self.default_volume))).unwrap(),
                ),
                (
                    ("speed").to_string(),
                    serde_json::to_value(&(state.get("speed", self.default_speed))).unwrap(),
                ),
                (
                    ("eq").to_string(),
                    serde_json::to_value(&(state.get("eq", self.default_eq))).unwrap(),
                ),
                (
                    ("custom_eq_filter").to_string(),
                    serde_json::to_value(&(state.get("custom_eq_filter"))).unwrap(),
                ),
                (
                    ("loop_mode").to_string(),
                    serde_json::to_value(&(state.get("loop_mode", "off"))).unwrap(),
                ),
                (
                    ("shuffle_enabled").to_string(),
                    serde_json::to_value(&(state.get("shuffle_enabled"))).unwrap(),
                ),
                (
                    ("autoplay_enabled").to_string(),
                    serde_json::to_value(&(state.get("autoplay_enabled"))).unwrap(),
                ),
                (
                    ("panel").to_string(),
                    serde_json::to_value(&(panel_ref)).unwrap(),
                ),
                (
                    ("saved_at").to_string(),
                    serde_json::to_value(
                        &(std::time::SystemTime::now()
                            .duration_since(std::time::UNIX_EPOCH)
                            .unwrap()
                            .as_secs_f64()),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ))
    }
    pub fn _save_music_snapshot(&self, guild_id: i64) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_6: Option<()> = None;
            let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_5 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    let mut store = crate::core::vc::voice_restore::get_store();
                    store.set_entry(
                        "music".to_string(),
                        format!("{}", guild_id),
                        self._serialize_music_state(guild_id),
                    );
                    store.__base.maybe_flush();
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
                                    __data_logger().debug(&format!(
                                        "guild {}: 音楽スナップショットの保存に失敗しました",
                                        guild_id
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
    pub fn _clear_music_snapshot(&self, guild_id: i64) {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_10: Option<()> = None;
            let mut __try_pend_11: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_9 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    let mut store = crate::core::vc::voice_restore::get_store();
                    store.set_entry("music".to_string(), format!("{}", guild_id), { None });
                    store.__base.maybe_flush();
                    None
                }));
            match __try_res_9 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_10 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_12 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().debug(&format!(
                                        "guild {}: 音楽スナップショットの削除に失敗しました",
                                        guild_id
                                    ));
                                    None
                                }),
                            );
                            match __h_res_12 {
                                Ok(__hr) => {
                                    __try_ret_10 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_11 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_11 = Some(__payload);
                        }
                    } else {
                        __try_pend_11 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_11 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_10 {
                return;
            }
        }
    }
    pub async fn restore_after_restart(&self) {
        let mut snapshots: Value = serde_json::Value::Null;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_14: Option<()> = None;
            let mut __try_pend_15: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_13 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    snapshots =
                        crate::core::vc::voice_restore::get_store().section("music".to_string());
                    None
                }));
            match __try_res_13 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_14 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_16 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger().exception(&format!(
                                        "{}",
                                        "音楽スナップショットの読み込みに失敗しました"
                                    ));
                                    return Some(());
                                    None
                                }),
                            );
                            match __h_res_16 {
                                Ok(__hr) => {
                                    __try_ret_14 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_15 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_15 = Some(__payload);
                        }
                    } else {
                        __try_pend_15 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_15 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_14 {
                return;
            }
        }
        for (guild_key, snapshot) in snapshots.as_object().unwrap().iter() {
            let mut guild_id: i64 = 0i64;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_19: Option<()> = None;
                let mut __try_pend_20: Option<Box<dyn std::any::Any + Send>> = None;
                let mut __try_jump_17: u8 = 0;
                let __try_res_18 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                        guild_id = __xlate_parse_int(guild_key);
                        None
                    }));
                match __try_res_18 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_19 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "TypeError|ValueError") {
                                let __h_res_21 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        {
                                            __try_jump_17 = 2;
                                            return None;
                                        }
                                        None
                                    }),
                                );
                                match __h_res_21 {
                                    Ok(__hr) => {
                                        __try_ret_19 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_20 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_20 = Some(__payload);
                            }
                        } else {
                            __try_pend_20 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_20 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_19 {
                    return;
                }
                if __try_jump_17 == 1 {
                    break;
                } else if __try_jump_17 == 2 {
                    continue;
                }
            }
            let mut restored: bool = false;
            {
                __xlate_install_exc_hook();
                let mut __try_ret_23: Option<()> = None;
                let mut __try_pend_24: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_22 = __xlate_catch_future((async || -> Option<()> {
                    restored = (self._restore_guild_music(guild_id, snapshot)).await;
                    None
                })())
                .await;
                match __try_res_22 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_23 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_25 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<()> {
                                        __data_logger().exception(&format!(
                                            "guild {}: 音楽の復旧に失敗しました",
                                            guild_key
                                        ));
                                        restored = false;
                                        None
                                    }),
                                );
                                match __h_res_25 {
                                    Ok(__hr) => {
                                        __try_ret_23 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_24 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_24 = Some(__payload);
                            }
                        } else {
                            __try_pend_24 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_24 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_23 {
                    return;
                }
            }
            if !(restored) {
                self._clear_music_snapshot(guild_id);
            }
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_27: Option<()> = None;
            let mut __try_pend_28: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_26 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    crate::core::vc::voice_restore::get_store().flush();
                    None
                }));
            match __try_res_26 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_27 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_29 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<()> {
                                    __data_logger()
                                        .debug(&format!("{}", "音楽復旧後の保存に失敗しました"));
                                    None
                                }),
                            );
                            match __h_res_29 {
                                Ok(__hr) => {
                                    __try_ret_27 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_28 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_28 = Some(__payload);
                        }
                    } else {
                        __try_pend_28 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_28 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_27 {
                return;
            }
        }
    }
    pub async fn _restore_guild_music(&self, guild_id: i64, snapshot: &Value) -> bool {
        let mut guild = self.bot.get_guild(guild_id);
        if guild.is_none() {
            return false;
        }
        let mut channel_id = __get(&snapshot, "voice_channel_id");
        let mut channel = if __truthy(&(channel_id)) {
            guild.get_channel(channel_id)
        } else {
            ()
        };
        if channel.is_none() {
            __data_logger().info(&format!(
                "guild {}: 復旧先の VC が見つからないため音楽を復旧しません",
                guild_id
            ));
            return false;
        }
        let mut members = {
            let __v = (getattr(channel, "members", ())).clone();
            if {
                let _ = (__v);
                false
            } {
                __v
            } else {
                vec![]
            }
        };
        if !(members.iter().any(|m| {
            !({
                let _ = &(*m);
                false
            })
        })) {
            __data_logger().info(&format!(
                "guild {}: VC に人がいないため音楽を復旧しません",
                guild_id
            ));
            return false;
        }
        let mut text_channel = ();
        if __truthy(&(__get(&snapshot, "text_channel_id"))) {
            text_channel = self.bot.get_channel(
                (snapshot)
                    .get("text_channel_id")
                    .unwrap_or_else(|| {
                        __xlate_raise("KeyError", format!("'{}'", "text_channel_id"))
                    })
                    .clone(),
            );
        }
        let mut user = ();
        let mut user_id = __get(&snapshot, "user_id");
        if __truthy(&(user_id)) {
            let mut get_member = getattr(guild, "get_member", ());
            user = if {
                let _ = &get_member;
                false
            } {
                get_member(user_id)
            } else {
                ()
            };
        }
        if user.is_none() {
            user = __XlateNamespace::new(vec![
                ("id".to_string(), {
                    let __v = (user_id).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::to_value(&(0)).unwrap()
                    }
                }),
                ("name".to_string(), {
                    let __v = (__get(&snapshot, "user_name")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::String(("だれか").to_string())
                    }
                }),
                ("display_name".to_string(), {
                    let __v = (__get(&snapshot, "user_name")).clone();
                    if __truthy(&(__v)) {
                        (__v).clone()
                    } else {
                        serde_json::Value::String(("だれか").to_string())
                    }
                }),
            ]);
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_31: Option<bool> = None;
            let mut __try_pend_32: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_30 = __xlate_catch_future((async || -> Option<bool> {
                (self._acquire_music(
                    guild,
                    channel,
                    user,
                    {
                        let _ = (text_channel);
                        false
                    } || channel,
                ))
                .await;
                None
            })())
            .await;
            match __try_res_30 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_31 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_33 = std::panic::catch_unwind(
                                std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                    __data_logger().warning(&format!(
                                        "guild {}: VC へ再接続できないため音楽を復旧しません",
                                        guild_id
                                    ));
                                    return Some(false);
                                    None
                                }),
                            );
                            match __h_res_33 {
                                Ok(__hr) => {
                                    __try_ret_31 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_32 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_32 = Some(__payload);
                        }
                    } else {
                        __try_pend_32 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_32 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_31 {
                return __v;
            }
        }
        let mut state = self.get_state(guild_id);
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/restore.py:216:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/restore.py:218:8)
        for key in {
            let __t = ((
                "volume".to_string(),
                "speed".to_string(),
                "eq".to_string(),
                "custom_eq_filter".to_string(),
                "loop_mode".to_string(),
            ));
            vec![
                __t.0.clone(),
                __t.1.clone(),
                __t.2.clone(),
                __t.3.clone(),
                __t.4.clone(),
            ]
            .into_iter()
        } {
            if __get(&snapshot, &key).is_some() {
                // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/restore.py:221:16)
            }
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/restore.py:222:8)
        for item in {
            let __v = ({
                let __v = (__get(&snapshot, "queue")).clone();
                if __truthy(&(__v)) {
                    (__v).clone()
                } else {
                    serde_json::Value::Array(vec![])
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
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (b62_id, filename, is_yt, target_input) escape into enclosing scope (core/vc/music/restore.py:224:12)
            if state["queue"].full() {
                break;
            }
            state["queue"].put_nowait((target_input, filename, b62_id, is_yt));
        }
        let mut panel_ref = __get(&snapshot, "panel");
        if __truthy(&(panel_ref)) {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_36: Option<bool> = None;
                let mut __try_pend_37: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_35 = __xlate_catch_future((async || -> Option<bool> {
                    let mut panel_channel = self.bot.get_channel(__get(&panel_ref, "channel_id"));
                    if panel_channel.is_some() {
                        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/restore.py:239:20)
                    }
                    None
                })())
                .await;
                match __try_res_35 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_36 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_38 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                        __data_logger().debug(&format!(
                                            "guild {}: 音楽パネルの再取得に失敗しました",
                                            guild_id
                                        ));
                                        // UNIMPLEMENTED: assignment target is unsupported (core/vc/music/restore.py:242:16)
                                        None
                                    }),
                                );
                                match __h_res_38 {
                                    Ok(__hr) => {
                                        __try_ret_36 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_37 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_37 = Some(__payload);
                            }
                        } else {
                            __try_pend_37 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_37 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_36 {
                    return __v;
                }
            }
        }
        let mut current = __get(&snapshot, "current");
        if __truthy(&(current)) {
            if !((self._restore_current_track(
                guild_id,
                state,
                current,
                __truthy(&(__get(&snapshot, "is_paused"))),
            ))
            .await)
            {
                return false;
            }
        } else if !(state["queue"].empty()) {
            (self.check_queue(guild_id)).await;
        } else if state.get("autoplay_enabled") {
            (self.check_queue(guild_id)).await;
        } else {
            (self.update_panel(guild_id)).await;
        }
        self._save_music_snapshot(guild_id);
        __data_logger().info(&format!("guild {}: 音楽の再生状態を復旧しました", guild_id));
        true
    }
    pub async fn _restore_current_track(
        &self,
        guild_id: i64,
        mut state: &Value,
        current: &Value,
        paused: bool,
    ) -> bool {
        let mut is_yt = __truthy(&(__get(&current, "is_yt")));
        let mut filename = __get(&current, "filename");
        let mut b62_id = __get(&current, "b62_id");
        let mut elapsed = ({
            let __v = (__get(&current, "elapsed")).clone();
            if __truthy(&(__v)) {
                (__v).clone()
            } else {
                serde_json::to_value(&(0)).unwrap()
            }
        } as f64);
        if is_yt {
            let mut page_url = __get(&current, "page_url");
            if !(__truthy(&(page_url))) {
                return false;
            }
            if paused {
                let mut info = (self.get_yt_info(page_url)).await;
                state["current_yt_page_url"] =
                    serde_json::to_value(&(info["webpage_url"])).unwrap();
                state["current_thumbnail_url"] = serde_json::to_value(
                    &(info.get("thumbnail") || {
                        let _ = (());
                        false
                    }),
                )
                .unwrap();
                state["current_yt_headers"] =
                    serde_json::to_value(&(info["http_headers"])).unwrap();
                state["current_track"] = serde_json::to_value(
                    &((
                        info["stream_url"],
                        __truthy(&(filename)) || info["title"],
                        info["duration"],
                        b62_id,
                        true,
                    )),
                )
                .unwrap();
            } else {
                (state)
                    .get("queue")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "queue")))
                    .clone()
                    ._queue
                    .appendleft((page_url, filename, b62_id, true));
            }
        } else {
            let mut url = __get(&current, "stream_url");
            if __truthy(
                &({
                    let __v = (b62_id).clone();
                    if __truthy(&(__v)) {
                        {
                            let __v = (b62_id.is_string()).clone();
                            if __v {
                                serde_json::to_value(
                                    &(!(b62_id
                                        .as_str()
                                        .unwrap()
                                        .to_string()
                                        .starts_with(&"http://")
                                        || b62_id
                                            .as_str()
                                            .unwrap()
                                            .to_string()
                                            .starts_with(&"https://"))),
                                )
                                .unwrap()
                            } else {
                                serde_json::to_value(&(__v)).unwrap()
                            }
                        }
                    } else {
                        (__v).clone()
                    }
                }),
            ) {
                let (mut fresh_url, _) = (self
                    .get_attachment_info(b62_id.as_str().unwrap().to_string(), guild_id))
                .await;
                if fresh_url {
                    url = fresh_url;
                }
            }
            if !(__truthy(&(url))) {
                return false;
            }
            if paused {
                state["current_yt_page_url"] = serde_json::to_value(&(())).unwrap();
                state["current_thumbnail_url"] = serde_json::to_value(&(())).unwrap();
                state["current_yt_headers"] = serde_json::to_value(
                    &(serde_json::Value::Object(vec![].into_iter().collect())),
                )
                .unwrap();
                state["current_track"] = serde_json::to_value(
                    &((url, filename, __get(&current, "duration"), b62_id, false)),
                )
                .unwrap();
            } else {
                (state)
                    .get("queue")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "queue")))
                    .clone()
                    ._queue
                    .appendleft((url, filename, b62_id, false));
            }
        }
        state["elapsed_offset"] = serde_json::to_value(&(elapsed)).unwrap();
        if paused {
            state["is_paused"] = serde_json::to_value(&(true)).unwrap();
            (self.update_panel(guild_id)).await;
        } else {
            state["is_paused"] = serde_json::to_value(&(false)).unwrap();
            (self.check_queue(guild_id)).await;
        }
        true
    }
}

fn main() {}
