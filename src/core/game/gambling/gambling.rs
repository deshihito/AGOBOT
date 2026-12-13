//! ギャンブル系（スロット／ダブルアップ／ブラックジャック／ダイス）の単一の置き場。
//!
//! パンBot 資産移植の追加フェーズ。原典（単一ファイル main.py）のギャンブルは
//! 「見えない内部状態で中毒性を作る」設計が核で、今回はユーザーの指示により
//! 内部状態ごと原典に近い仕様で移植する:
//!
//! - slot7: 7リール、1回 SLOT_BET 固定・回数分を先払い。内部状態として
//!   確変 ``kakuhen``（残り回数）、6の出現カウンタ ``six_counter``、
//!   連敗 ``lose_streak`` / 連勝 ``win_streak`` をユーザー単位で永続化する
//! - double: 原典 DoubleView の GO / CASHOUT。内部モード ``internal_mode``
//!   （NORMAL / HELL / CHARGE / FEVER）で勝率が変わる（FEVER 0.75、他 0.60）。
//!   internal_mode・連敗・連勝は slot7 と共有の内部状態
//! - blackjack: 原典 BlackjackView の対NPC戦（ヒット／スタンド）
//! - dice: 原典の数字当てベット（既存 cogs/dice.py の NdM 表記ローラーは
//!   賭けなしのユーティリティで、こちらとは別物）
//!
//! 原典との差分（AGO 側の都合で変えた点）:
//! - 通貨はチップではなく AGO コインに一本化（Phase 1 の決定で賭け専用
//!   チップは導入しない）。slot7 は原典がコイン建ての blackjack / double と
//!   同じくコインで回す
//! - 原典のアイテム連動（お祓い棒／悪魔的な報酬／神がかり／安牌なギャンブル／
//!   やっぱナシ）は、対応するアイテムが AGO 側に無いため持ち込まない
//! - 原典の global_pool / economy_coin への還流は AGO には無いため行わない
//!   （配当は wallet から直接出し入れする）
//! - セッション（先払い済みスロット、先行ベット済みの double / blackjack）は
//!   このストアに永続化し、Bot 再起動時は未完了セッションのベットを
//!   ``pop_orphaned_sessions`` で返金対象として取り出す（cogs/gambling.py が
//!   起動後に返金を実行する。core/game/hub/game_restore.py の「スナップショットが
//!   あれば常に reconcile する」流儀）
//!
//! このモジュールが持つのは定数・内部状態・セッション・抽選と判定まで。
//! コインの実移動は呼び出し側が wallet の安全な経路（_change_balance の
//! CAS）で行い、transaction_history に gamble_slot / gamble_double /
//! gamble_blackjack / gamble_dice の理由コードを残す。保存は
//! core/general/circulation/steal.py と同じ流儀: 専用 JSON（既定 data/gambling.json、
//! 環境変数 GAMBLING_DATA_PATH で変更可）にメモリ主体＋バッチフラッシュ
//! ＋原子差し替え。

use std::collections::HashMap;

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

// import pathlib (mapped)

// typing import (Any) (erased)

pub use crate::core::store_flush::DirtyFlushMixin;

// project import `core.support` resolved via crate::

pub use crate::core::general::items::items::ItemError;

pub fn __data_logger() -> &'static __XlateLogger {
    static DATA: std::sync::OnceLock<__XlateLogger> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLogger::new("core.game.gambling.gambling"))
}

pub const SLOT_BET: i64 = 1000;

pub const SLOT_MIN_SPINS: i64 = 10;

pub const SLOT_MAX_SPINS: i64 = 1000;

pub const SLOT_BASE_MULTIPLIERS: &[(i64, f64)] =
    &[(2, 1.1), (3, 6), (4, 25), (5, 120), (6, 500), (7, 2000)];

pub const SLOT_PITY_STREAK: i64 = 3;

pub const SLOT_PITY_MULTIPLIER: i64 = 50;

pub const SLOT_SEVEN_BONUS: i64 = 5;

pub const SLOT_KAKUHEN_SPINS: i64 = 7;

pub const SLOT_KAKUHEN_MULTIPLIER: i64 = 3;

pub const SLOT_SUPER_JACKPOT_MULTIPLIER: i64 = 100000;

pub const SLOT_SIX_PENALTY_MULTIPLIER: i64 = 9;

pub const SLOT_WEIGHT_SIX_NORMAL: i64 = 16;

pub const SLOT_WEIGHT_SIX_KAKUHEN: i64 = 14;

pub const SLOT_WEIGHT_SEVEN: i64 = 5;

pub const SLOT_WEIGHT_OTHER: i64 = 8;

pub const SIX_COUNTER_RATE: f64 = 0.01;

pub const FORCE_SIX_PROBABILITY: f64 = 0.5;

pub const DOUBLE_MIN_BET: i64 = 1;

pub const DOUBLE_MULTIPLIER_STEP: f64 = 1.6;

pub const DOUBLE_RATE_NORMAL: f64 = 0.6;

pub const DOUBLE_RATE_FEVER: f64 = 0.75;

pub const DOUBLE_HELL_LOSE_STREAK: i64 = 3;

pub const DOUBLE_CHARGE_LOSE_STREAK: i64 = 6;

pub const DOUBLE_FEVER_EXIT_WIN_STREAK: i64 = 3;

pub const DOUBLE_HELL_PAYOUT_THRESHOLD: i64 = 500;

pub const BLACKJACK_MIN_BET: i64 = 10;

pub const CARD_VALUES: (
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
    i64,
) = (1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 10, 10, 10);

pub const DEALER_STAND_TOTAL: i64 = 17;

pub const DUEL_MIN_BET: i64 = 500;

pub const DUEL_HISTORY_REASON: &str = "gamble_bj_duel";

pub const DICE_MIN_BET: i64 = 10;

pub const DICE_MIN_MAX: i64 = 5;

pub const DICE_MAX_MAX: i64 = 10000;

pub const FLUSH_EVERY_EVENTS: i64 = 20;

pub const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

pub const INTERNAL_MODES: (&str, &str, &str, &str) = ("NORMAL", "HELL", "CHARGE", "FEVER");

pub const SESSION_KINDS: (&str, &str, &str) = ("slot", "double", "blackjack");

pub fn calc_total(hand: Vec<i64>) -> i64 {
    let mut cards = hand.iter().cloned().collect::<Vec<_>>();
    let mut total = cards.iter().cloned().sum::<i64>();
    while total > 21 && cards.contains(&(11)) {
        cards[{
            let __v = 11;
            match cards.iter().position(|__x| __x == &__v) {
                Some(__p) => __p as i64,
                None => __xlate_raise("ValueError", "value is not in list".to_string()),
            }
        } as usize] = 1;
        total = cards.iter().cloned().sum::<i64>();
    }
    total
}

pub fn _reel_weights(kakuhen: bool, six_suppressed: bool, six_multiplier: f64) -> Vec<i64> {
    let mut six = if kakuhen {
        SLOT_WEIGHT_SIX_KAKUHEN
    } else {
        SLOT_WEIGHT_SIX_NORMAL
    };
    if six_suppressed {
        six = std::cmp::max(1, ((six as f64) * six_multiplier as i64));
    }
    (({
        let __seq = (vec![SLOT_WEIGHT_OTHER]);
        let __n = (6).max(0) as usize;
        __seq
            .iter()
            .cloned()
            .cycle()
            .take(__seq.len() * __n)
            .collect::<Vec<_>>()
    })
    .iter()
    .cloned()
    .chain((vec![six, SLOT_WEIGHT_SEVEN]).iter().cloned())
    .collect::<Vec<_>>())
    .iter()
    .cloned()
    .chain(
        ({
            let __seq = (vec![SLOT_WEIGHT_OTHER]);
            let __n = (2).max(0) as usize;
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
    .collect::<Vec<_>>()
}

pub fn _empty_user() -> Value {
    serde_json::Value::Object(
        vec![
            (("kakuhen").to_string(), serde_json::to_value(&(0)).unwrap()),
            (
                ("six_counter").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("lose_streak").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("win_streak").to_string(),
                serde_json::to_value(&(0)).unwrap(),
            ),
            (
                ("internal_mode").to_string(),
                serde_json::to_value(&("NORMAL")).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    )
}

pub fn _clean_user(raw: &Value) -> Value {
    let mut user = _empty_user();
    if !(raw.is_object()) {
        return user;
    }
    for key in {
        let __t = ((
            "kakuhen".to_string(),
            "six_counter".to_string(),
            "lose_streak".to_string(),
            "win_streak".to_string(),
        ));
        vec![__t.0.clone(), __t.1.clone(), __t.2.clone(), __t.3.clone()].into_iter()
    } {
        let mut value = __get(&raw, &key);
        if (value.is_boolean() || value.is_i64() || value.is_u64()) && {
            let __v = &(value);
            if let Some(__b) = __v.as_bool() {
                __b as i64
            } else {
                __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
            }
        } > 0
        {
            user[key] = serde_json::to_value(
                &({
                    let __v = &(value);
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
    let mut mode = __get(&raw, "internal_mode");
    if INTERNAL_MODES.contains(&mode) {
        user["internal_mode"] = serde_json::to_value(&(mode)).unwrap();
    }
    user
}

pub fn _clean_session(raw: &Value) -> Option<Value> {
    if !(raw.is_object()) {
        return { None };
    }
    let mut kind = __get(&raw, "kind");
    if kind.as_str() == Some("slot") {
        let mut remaining = __get(&raw, "remaining");
        let mut total = __get(&raw, "total");
        if (remaining.is_boolean() || remaining.is_i64() || remaining.is_u64())
            && {
                let __v = &(remaining);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            } > 0
            && (total.is_boolean() || total.is_i64() || total.is_u64())
        {
            return Some(serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("slot")).unwrap(),
                    ),
                    (
                        ("remaining").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = &(remaining);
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
                        ("total").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = &(total);
                                if let Some(__b) = __v.as_bool() {
                                    __b as i64
                                } else {
                                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                }
                            }),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        return { None };
    }
    if kind.as_str() == Some("double") {
        let mut bet = __get(&raw, "bet");
        let mut multiplier = __get(&raw, "multiplier");
        let mut streak = __get(&raw, "streak");
        if (bet.is_boolean() || bet.is_i64() || bet.is_u64())
            && {
                let __v = &(bet);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            } > 0
            && ((multiplier.is_boolean() || multiplier.is_i64() || multiplier.is_u64())
                || multiplier.is_f64())
            && multiplier >= 1.0
            && (streak.is_boolean() || streak.is_i64() || streak.is_u64())
            && {
                let __v = &(streak);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            } >= 0
        {
            return Some(serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("double")).unwrap(),
                    ),
                    (
                        ("bet").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = &(bet);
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
                        ("multiplier").to_string(),
                        serde_json::to_value(&(multiplier as f64)).unwrap(),
                    ),
                    (
                        ("streak").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = &(streak);
                                if let Some(__b) = __v.as_bool() {
                                    __b as i64
                                } else {
                                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                                }
                            }),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        return { None };
    }
    if kind.as_str() == Some("blackjack") {
        let mut bet = __get(&raw, "bet");
        let mut player = __get(&raw, "player");
        let mut dealer = __get(&raw, "dealer");
        if (bet.is_boolean() || bet.is_i64() || bet.is_u64())
            && {
                let __v = &(bet);
                if let Some(__b) = __v.as_bool() {
                    __b as i64
                } else {
                    __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                }
            } > 0
            && (player.is_array())
            && ((player.as_array().unwrap().clone()).len() as i64) >= 2
            && player.as_array().unwrap().clone().iter().all(|c| {
                ({
                    let __v = &(*c);
                    (__v.is_boolean() || __v.is_i64() || __v.is_u64())
                })
            })
            && (dealer.is_array())
            && ((dealer.as_array().unwrap().clone()).len() as i64) >= 2
            && dealer.as_array().unwrap().clone().iter().all(|c| {
                ({
                    let __v = &(*c);
                    (__v.is_boolean() || __v.is_i64() || __v.is_u64())
                })
            })
        {
            return Some(serde_json::Value::Object(
                vec![
                    (
                        ("kind").to_string(),
                        serde_json::to_value(&("blackjack")).unwrap(),
                    ),
                    (
                        ("bet").to_string(),
                        serde_json::to_value(
                            &({
                                let __v = &(bet);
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
                        ("player").to_string(),
                        serde_json::to_value(
                            &(player
                                .as_array()
                                .unwrap()
                                .clone()
                                .iter()
                                .cloned()
                                .collect::<Vec<_>>()),
                        )
                        .unwrap(),
                    ),
                    (
                        ("dealer").to_string(),
                        serde_json::to_value(
                            &(dealer
                                .as_array()
                                .unwrap()
                                .clone()
                                .iter()
                                .cloned()
                                .collect::<Vec<_>>()),
                        )
                        .unwrap(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
        }
        return { None };
    }
    {
        None
    }
}

pub fn _clean_duel(raw: &Value) -> Option<Value> {
    if !(raw.is_object()) {
        return { None };
    }
    let mut bet = __get(&raw, "bet");
    let mut creator = __get(&raw, "creator");
    if !(__truthy(
        &({
            let __v = (bet.is_boolean() || bet.is_i64() || bet.is_u64()).clone();
            if __v {
                {
                    let __v = ({
                        let __v = &(bet);
                        if let Some(__b) = __v.as_bool() {
                            __b as i64
                        } else {
                            __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                        }
                    } > 0)
                        .clone();
                    if __v {
                        (creator).clone()
                    } else {
                        serde_json::to_value(&(__v)).unwrap()
                    }
                }
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    )) {
        return { None };
    }
    let mut challenger = __get(&raw, "challenger");
    let mut hands_raw = __get(&raw, "hands");
    let mut hands: HashMap<String, Vec<i64>> = HashMap::new();
    if (hands_raw.is_object()) {
        for (uid, cards) in hands_raw.as_object().unwrap().iter() {
            if (cards.is_array())
                && cards.as_array().unwrap().clone().iter().all(|c| {
                    ({
                        let __v = &(*c);
                        (__v.is_boolean() || __v.is_i64() || __v.is_u64())
                    })
                })
            {
                hands.insert(format!("{}", uid), {
                    let __src: Vec<Value> = (cards
                        .as_array()
                        .unwrap()
                        .clone()
                        .iter()
                        .cloned()
                        .collect::<Vec<_>>());
                    __src
                        .into_iter()
                        .map(|__x| (__x).as_i64().unwrap())
                        .collect::<Vec<i64>>()
                });
            }
        }
    }
    let mut stood_raw = __get(&raw, "stood");
    let mut stood = if (stood_raw.is_array()) {
        stood_raw
            .as_array()
            .unwrap()
            .clone()
            .iter()
            .map(|u| __str_of(&(*u)))
            .collect::<Vec<_>>()
    } else {
        vec![]
    };
    let mut created = __get(&raw, "created_at");
    Some(serde_json::Value::Object(
        vec![
            (
                ("bet").to_string(),
                serde_json::to_value(
                    &({
                        let __v = &(bet);
                        if let Some(__b) = __v.as_bool() {
                            __b as i64
                        } else {
                            __v.as_i64().unwrap_or_else(|| __v.as_u64().unwrap() as i64)
                        }
                    } as i64),
                )
                .unwrap(),
            ),
            (
                ("creator").to_string(),
                serde_json::to_value(&(__str_of(&creator))).unwrap(),
            ),
            (
                ("challenger").to_string(),
                serde_json::to_value(
                    &(if __truthy(&(challenger)) {
                        serde_json::to_value(&(__str_of(&challenger))).unwrap()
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
                ("hands").to_string(),
                serde_json::to_value(&(hands)).unwrap(),
            ),
            (
                ("stood").to_string(),
                serde_json::to_value(&(stood)).unwrap(),
            ),
            (
                ("state").to_string(),
                serde_json::to_value(
                    &(if __truthy(&(challenger)) {
                        serde_json::Value::String(("playing").to_string())
                    } else {
                        serde_json::Value::String(("waiting").to_string())
                    }),
                )
                .unwrap(),
            ),
            (
                ("created_at").to_string(),
                serde_json::to_value(
                    &(if ((created.is_boolean() || created.is_i64() || created.is_u64())
                        || created.is_f64())
                    {
                        serde_json::to_value(&(created as f64)).unwrap()
                    } else {
                        serde_json::to_value(&(0.0)).unwrap()
                    }),
                )
                .unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    ))
}

pub fn _empty_state() -> Value {
    serde_json::Value::Object(
        vec![
            (
                ("users").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (
                ("sessions").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
            (
                ("duels").to_string(),
                (serde_json::Value::Object(vec![].into_iter().collect())).clone(),
            ),
        ]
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
            (state)
                .get("users")
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "users")))
                .clone()[format!("{}", uid)] = serde_json::to_value(&(_clean_user(entry))).unwrap();
        }
    }
    let mut sessions = __get(&raw, "sessions");
    if (sessions.is_object()) {
        for (uid, entry) in sessions.as_object().unwrap().iter() {
            let mut cleaned = _clean_session(entry);
            if cleaned.is_some() {
                (state)
                    .get("sessions")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "sessions")))
                    .clone()[format!("{}", uid)] =
                    serde_json::to_value(&(cleaned.clone().unwrap())).unwrap();
            }
        }
    }
    let mut duels = __get(&raw, "duels");
    if (duels.is_object()) {
        for (key, entry) in duels.as_object().unwrap().iter() {
            let mut cleaned = _clean_duel(entry);
            if cleaned.is_some() {
                (state)
                    .get("duels")
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "duels")))
                    .clone()[format!("{}", key)] =
                    serde_json::to_value(&(cleaned.clone().unwrap())).unwrap();
            }
        }
    }
    state
}

pub fn default_path() -> PathBuf {
    std::path::PathBuf::from({
        let __v = (std::env::var(&"GAMBLING_DATA_PATH").ok()).clone();
        if (__v).as_ref().is_some_and(|__x| !__x.is_empty()) {
            __v.unwrap()
        } else {
            _DEFAULT_PATH
        }
    })
}

// UNIMPLEMENTED: class GamblingStore: inheritance from DirtyFlushMixin is not supported in v1 (core/game/gambling/gambling.py:294:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _DEFAULT_PATH =
            crate::core::support::data_paths::data_path("gambling.json".to_string());
        let mut _STRAY_PATH = crate::core::support::data_paths::stray_path(
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .parent()
                .unwrap_or(std::path::Path::new(""))
                .to_path_buf()
                .join("gambling.py"),
            "gambling.json".to_string(),
        );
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
