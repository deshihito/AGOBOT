use std::collections::HashMap;

use serde_json::Value;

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
fn __xlate_block_on<F: std::future::Future>(f: F) -> F::Output {
    use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};
    unsafe fn clone(_: *const ()) -> RawWaker {
        raw()
    }
    unsafe fn wake(_: *const ()) {}
    unsafe fn wake_by_ref(_: *const ()) {}
    unsafe fn drop(_: *const ()) {}
    fn raw() -> RawWaker {
        static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    let waker = unsafe { Waker::from_raw(raw()) };
    let mut cx = Context::from_waker(&waker);
    let mut f = std::pin::pin!(f);
    loop {
        match f.as_mut().poll(&mut cx) {
            Poll::Ready(v) => return v,
            Poll::Pending => std::thread::yield_now(),
        }
    }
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
fn __xlate_sha256(__data: &[u8]) -> Vec<u8> {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha512(__data: &[u8]) -> Vec<u8> {
    const K: [u64; 80] = [
        0x428a2f98d728ae22,
        0x7137449123ef65cd,
        0xb5c0fbcfec4d3b2f,
        0xe9b5dba58189dbbc,
        0x3956c25bf348b538,
        0x59f111f1b605d019,
        0x923f82a4af194f9b,
        0xab1c5ed5da6d8118,
        0xd807aa98a3030242,
        0x12835b0145706fbe,
        0x243185be4ee4b28c,
        0x550c7dc3d5ffb4e2,
        0x72be5d74f27b896f,
        0x80deb1fe3b1696b1,
        0x9bdc06a725c71235,
        0xc19bf174cf692694,
        0xe49b69c19ef14ad2,
        0xefbe4786384f25e3,
        0x0fc19dc68b8cd5b5,
        0x240ca1cc77ac9c65,
        0x2de92c6f592b0275,
        0x4a7484aa6ea6e483,
        0x5cb0a9dcbd41fbd4,
        0x76f988da831153b5,
        0x983e5152ee66dfab,
        0xa831c66d2db43210,
        0xb00327c898fb213f,
        0xbf597fc7beef0ee4,
        0xc6e00bf33da88fc2,
        0xd5a79147930aa725,
        0x06ca6351e003826f,
        0x142929670a0e6e70,
        0x27b70a8546d22ffc,
        0x2e1b21385c26c926,
        0x4d2c6dfc5ac42aed,
        0x53380d139d95b3df,
        0x650a73548baf63de,
        0x766a0abb3c77b2a8,
        0x81c2c92e47edaee6,
        0x92722c851482353b,
        0xa2bfe8a14cf10364,
        0xa81a664bbc423001,
        0xc24b8b70d0f89791,
        0xc76c51a30654be30,
        0xd192e819d6ef5218,
        0xd69906245565a910,
        0xf40e35855771202a,
        0x106aa07032bbd1b8,
        0x19a4c116b8d2d0c8,
        0x1e376c085141ab53,
        0x2748774cdf8eeb99,
        0x34b0bcb5e19b48a8,
        0x391c0cb3c5c95a63,
        0x4ed8aa4ae3418acb,
        0x5b9cca4f7763e373,
        0x682e6ff3d6b2b8a3,
        0x748f82ee5defb2fc,
        0x78a5636f43172f60,
        0x84c87814a1f0ab72,
        0x8cc702081a6439ec,
        0x90befffa23631e28,
        0xa4506cebde82bde9,
        0xbef9a3f7b2c67915,
        0xc67178f2e372532b,
        0xca273eceea26619c,
        0xd186b8c721c0c207,
        0xeada7dd6cde0eb1e,
        0xf57d4f7fee6ed178,
        0x06f067aa72176fba,
        0x0a637dc5a2c898a6,
        0x113f9804bef90dae,
        0x1b710b35131c471b,
        0x28db77f523047d84,
        0x32caab7b40c72493,
        0x3c9ebe0a15c9bebc,
        0x431d67c49c100d4c,
        0x4cc5d4becb3e42b6,
        0x597f299cfc657e2a,
        0x5fcb6fab3ad6faec,
        0x6c44198c4a475817,
    ];
    let mut h: [u64; 8] = [
        0x6a09e667f3bcc908,
        0xbb67ae8584caa73b,
        0x3c6ef372fe94f82b,
        0xa54ff53a5f1d36f1,
        0x510e527fade682d1,
        0x9b05688c2b3e6c1f,
        0x1f83d9abfb41bd6b,
        0x5be0cd19137e2179,
    ];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u128) * 8;
    msg.push(0x80);
    while msg.len() % 128 != 112 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(128) {
        let mut w = [0u64; 80];
        for i in 0..16 {
            let mut b = [0u8; 8];
            b.copy_from_slice(&chunk[i * 8..i * 8 + 8]);
            w[i] = u64::from_be_bytes(b);
        }
        for i in 16..80 {
            let s0 = w[i - 15].rotate_right(1) ^ w[i - 15].rotate_right(8) ^ (w[i - 15] >> 7);
            let s1 = w[i - 2].rotate_right(19) ^ w[i - 2].rotate_right(61) ^ (w[i - 2] >> 6);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let (mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh) =
            (h[0], h[1], h[2], h[3], h[4], h[5], h[6], h[7]);
        for i in 0..80 {
            let s1 = e.rotate_right(14) ^ e.rotate_right(18) ^ e.rotate_right(41);
            let ch = (e & f) ^ (!e & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(28) ^ a.rotate_right(34) ^ a.rotate_right(39);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_sha1(__data: &[u8]) -> Vec<u8> {
    let mut h: [u32; 5] = [0x67452301, 0xefcdab89, 0x98badcfe, 0x10325476, 0xc3d2e1f0];
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_be_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut w = [0u32; 80];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        for i in 16..80 {
            w[i] = (w[i - 3] ^ w[i - 8] ^ w[i - 14] ^ w[i - 16]).rotate_left(1);
        }
        let (mut a, mut b, mut c, mut d, mut e) = (h[0], h[1], h[2], h[3], h[4]);
        for i in 0..80 {
            let (f, k) = match i {
                0..=19 => ((b & c) | (!b & d), 0x5a827999u32),
                20..=39 => (b ^ c ^ d, 0x6ed9eba1),
                40..=59 => ((b & c) | (b & d) | (c & d), 0x8f1bbcdc),
                _ => (b ^ c ^ d, 0xca62c1d6),
            };
            let tmp = a
                .rotate_left(5)
                .wrapping_add(f)
                .wrapping_add(e)
                .wrapping_add(k)
                .wrapping_add(w[i]);
            e = d;
            d = c;
            c = b.rotate_left(30);
            b = a;
            a = tmp;
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
    }
    h.iter().flat_map(|x| x.to_be_bytes()).collect()
}
fn __xlate_md5(__data: &[u8]) -> Vec<u8> {
    const S: [u32; 64] = [
        7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 7, 12, 17, 22, 5, 9, 14, 20, 5, 9, 14, 20, 5,
        9, 14, 20, 5, 9, 14, 20, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 4, 11, 16, 23, 6, 10,
        15, 21, 6, 10, 15, 21, 6, 10, 15, 21, 6, 10, 15, 21,
    ];
    const K: [u32; 64] = [
        0xd76aa478, 0xe8c7b756, 0x242070db, 0xc1bdceee, 0xf57c0faf, 0x4787c62a, 0xa8304613,
        0xfd469501, 0x698098d8, 0x8b44f7af, 0xffff5bb1, 0x895cd7be, 0x6b901122, 0xfd987193,
        0xa679438e, 0x49b40821, 0xf61e2562, 0xc040b340, 0x265e5a51, 0xe9b6c7aa, 0xd62f105d,
        0x02441453, 0xd8a1e681, 0xe7d3fbc8, 0x21e1cde6, 0xc33707d6, 0xf4d50d87, 0x455a14ed,
        0xa9e3e905, 0xfcefa3f8, 0x676f02d9, 0x8d2a4c8a, 0xfffa3942, 0x8771f681, 0x6d9d6122,
        0xfde5380c, 0xa4beea44, 0x4bdecfa9, 0xf6bb4b60, 0xbebfbc70, 0x289b7ec6, 0xeaa127fa,
        0xd4ef3085, 0x04881d05, 0xd9d4d039, 0xe6db99e5, 0x1fa27cf8, 0xc4ac5665, 0xf4292244,
        0x432aff97, 0xab9423a7, 0xfc93a039, 0x655b59c3, 0x8f0ccc92, 0xffeff47d, 0x85845dd1,
        0x6fa87e4f, 0xfe2ce6e0, 0xa3014314, 0x4e0811a1, 0xf7537e82, 0xbd3af235, 0x2ad7d2bb,
        0xeb86d391,
    ];
    let (mut a0, mut b0, mut c0, mut d0) =
        (0x67452301u32, 0xefcdab89u32, 0x98badcfeu32, 0x10325476u32);
    let mut msg = __data.to_vec();
    let bitlen = (__data.len() as u64) * 8;
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&bitlen.to_le_bytes());
    for chunk in msg.chunks_exact(64) {
        let mut m = [0u32; 16];
        for i in 0..16 {
            m[i] = u32::from_le_bytes([
                chunk[i * 4],
                chunk[i * 4 + 1],
                chunk[i * 4 + 2],
                chunk[i * 4 + 3],
            ]);
        }
        let (mut a, mut b, mut c, mut d) = (a0, b0, c0, d0);
        for i in 0..64 {
            let (f, g) = match i / 16 {
                0 => ((b & c) | (!b & d), i),
                1 => ((d & b) | (!d & c), (5 * i + 1) % 16),
                2 => (b ^ c ^ d, (3 * i + 5) % 16),
                _ => (c ^ (b | !d), (7 * i) % 16),
            };
            let tmp = d;
            d = c;
            c = b;
            b = b.wrapping_add(
                a.wrapping_add(f)
                    .wrapping_add(K[i])
                    .wrapping_add(m[g])
                    .rotate_left(S[i]),
            );
            a = tmp;
        }
        a0 = a0.wrapping_add(a);
        b0 = b0.wrapping_add(b);
        c0 = c0.wrapping_add(c);
        d0 = d0.wrapping_add(d);
    }
    [a0, b0, c0, d0]
        .iter()
        .flat_map(|x| x.to_le_bytes())
        .collect()
}
fn __xlate_hash_digest(__algo: &str, __data: &[u8]) -> Vec<u8> {
    match __algo {
        "sha256" => __xlate_sha256(__data),
        "sha512" => __xlate_sha512(__data),
        "sha1" => __xlate_sha1(__data),
        "md5" => __xlate_md5(__data),
        _ => panic!("unsupported hash algorithm: {}", __algo),
    }
}
#[derive(Clone, Debug)]
struct __XlateHash {
    algo: String,
    data: Vec<u8>,
    precomputed: Option<Vec<u8>>,
}
impl __XlateHash {
    fn new(__algo: &str, __data: &[u8]) -> Self {
        Self {
            algo: __algo.to_string(),
            data: __data.to_vec(),
            precomputed: None,
        }
    }
    fn update(&mut self, __data: &[u8]) {
        self.data.extend_from_slice(__data);
    }
    fn digest(&self) -> Vec<u8> {
        if let Some(__d) = &self.precomputed {
            return __d.clone();
        }
        __xlate_hash_digest(&self.algo, &self.data)
    }
    fn hexdigest(&self) -> String {
        self.digest().iter().map(|b| format!("{:02x}", b)).collect()
    }
}
fn __xlate_hmac_digest(__algo: &str, __key: &[u8], __msg: &[u8]) -> Vec<u8> {
    let __block = if __algo == "sha512" { 128 } else { 64 };
    let mut __k = if __key.len() > __block {
        __xlate_hash_digest(__algo, __key)
    } else {
        __key.to_vec()
    };
    __k.resize(__block, 0);
    let __ipad: Vec<u8> = __k.iter().map(|b| b ^ 0x36).collect();
    let __opad: Vec<u8> = __k.iter().map(|b| b ^ 0x5c).collect();
    let mut __inner = __ipad;
    __inner.extend_from_slice(__msg);
    let __inner_hash = __xlate_hash_digest(__algo, &__inner);
    let mut __outer = __opad;
    __outer.extend_from_slice(&__inner_hash);
    __xlate_hash_digest(__algo, &__outer)
}
fn __xlate_b64encode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    const STD: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    const URL: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let __table = if __urlsafe { URL } else { STD };
    let mut __out = Vec::new();
    for __chunk in __data.chunks(3) {
        let __b = [
            __chunk[0] as u32,
            *__chunk.get(1).unwrap_or(&0) as u32,
            *__chunk.get(2).unwrap_or(&0) as u32,
        ];
        let __n = (__b[0] << 16) | (__b[1] << 8) | __b[2];
        __out.push(__table[(__n >> 18) as usize & 63]);
        __out.push(__table[(__n >> 12) as usize & 63]);
        __out.push(if __chunk.len() > 1 {
            __table[(__n >> 6) as usize & 63]
        } else {
            b'='
        });
        __out.push(if __chunk.len() > 2 {
            __table[__n as usize & 63]
        } else {
            b'='
        });
    }
    __out
}
fn __xlate_b64decode(__data: &[u8], __urlsafe: bool) -> Vec<u8> {
    let __val = |__c: u8| -> Option<u32> {
        match __c {
            b'A'..=b'Z' => Some((__c - b'A') as u32),
            b'a'..=b'z' => Some((__c - b'a' + 26) as u32),
            b'0'..=b'9' => Some((__c - b'0' + 52) as u32),
            b'+' | b'-' => Some(62),
            b'/' | b'_' => Some(63),
            _ => None,
        }
    };
    let _ = __urlsafe;
    let __clean: Vec<u8> = __data
        .iter()
        .copied()
        .filter(|c| !c.is_ascii_whitespace())
        .collect();
    let mut __out = Vec::new();
    for __chunk in __clean.chunks(4) {
        let mut __vals = [0u32; 4];
        let mut __pad = 0usize;
        for (i, c) in __chunk.iter().enumerate() {
            if *c == b'=' {
                __pad += 1;
            } else {
                __vals[i] = __val(*c).unwrap_or(0);
            }
        }
        let __n = (__vals[0] << 18) | (__vals[1] << 12) | (__vals[2] << 6) | __vals[3];
        __out.push((__n >> 16) as u8);
        if __pad < 2 {
            __out.push((__n >> 8) as u8);
        }
        if __pad < 1 {
            __out.push(__n as u8);
        }
    }
    __out
}
fn __xlate_random_bytes(__n: usize) -> Vec<u8> {
    use std::io::Read;
    let mut __buf = vec![0u8; __n];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut __buf))
        .expect("failed to read /dev/urandom");
    __buf
}
fn __xlate_uuid4() -> String {
    let mut __b = __xlate_random_bytes(16);
    __b[6] = (__b[6] & 0x0f) | 0x40;
    __b[8] = (__b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        __b[0], __b[1], __b[2], __b[3], __b[4], __b[5], __b[6], __b[7], __b[8], __b[9], __b[10],
        __b[11], __b[12], __b[13], __b[14], __b[15]
    )
}

// ===== argparse runtime (CPython 3.12 semantics) =====
#[derive(Clone)]
#[allow(dead_code)]
enum __XlateArgValue {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    Path(String),
    List(Vec<__XlateArgValue>),
    Dict(Vec<(String, __XlateArgValue)>),
    Func(fn(__XlateArgs) -> i64),
    Suppress,
}
#[allow(dead_code)]
impl __XlateArgValue {
    fn from_string(__s: String) -> Self {
        __XlateArgValue::Str(__s)
    }
    fn from_str(__s: &str) -> Self {
        __XlateArgValue::Str(__s.to_string())
    }
    fn from_i64(__v: i64) -> Self {
        __XlateArgValue::Int(__v)
    }
    fn from_f64(__v: f64) -> Self {
        __XlateArgValue::Float(__v)
    }
    fn from_bool(__v: bool) -> Self {
        __XlateArgValue::Bool(__v)
    }
    fn from_path(__p: std::path::PathBuf) -> Self {
        __XlateArgValue::Path(__xlate_arg_normalize_path(&__p.to_string_lossy()))
    }
    fn from_opt_string(__v: Option<String>) -> Self {
        match __v {
            Some(__s) => __XlateArgValue::Str(__s),
            None => __XlateArgValue::Null,
        }
    }
    fn from_opt_i64(__v: Option<i64>) -> Self {
        match __v {
            Some(__n) => __XlateArgValue::Int(__n),
            None => __XlateArgValue::Null,
        }
    }
    fn from_opt_f64(__v: Option<f64>) -> Self {
        match __v {
            Some(__n) => __XlateArgValue::Float(__n),
            None => __XlateArgValue::Null,
        }
    }
    fn from_opt_bool(__v: Option<bool>) -> Self {
        match __v {
            Some(__b) => __XlateArgValue::Bool(__b),
            None => __XlateArgValue::Null,
        }
    }
    fn from_opt_path(__v: Option<std::path::PathBuf>) -> Self {
        match __v {
            Some(__p) => __XlateArgValue::from_path(__p),
            None => __XlateArgValue::Null,
        }
    }
    fn from_vec_string(__v: Vec<String>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::Str).collect())
    }
    fn from_vec_i64(__v: Vec<i64>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::Int).collect())
    }
    fn from_vec_f64(__v: Vec<f64>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::Float).collect())
    }
    fn from_vec_bool(__v: Vec<bool>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::Bool).collect())
    }
    fn from_vec_path(__v: Vec<std::path::PathBuf>) -> Self {
        __XlateArgValue::List(__v.into_iter().map(__XlateArgValue::from_path).collect())
    }
    fn truthy(&self) -> bool {
        match self {
            __XlateArgValue::Null | __XlateArgValue::Suppress => false,
            __XlateArgValue::Bool(__b) => *__b,
            __XlateArgValue::Int(__n) => *__n != 0,
            __XlateArgValue::Float(__f) => *__f != 0.0,
            __XlateArgValue::Str(__s) | __XlateArgValue::Path(__s) => !__s.is_empty(),
            __XlateArgValue::List(__xs) => !__xs.is_empty(),
            __XlateArgValue::Dict(__xs) => !__xs.is_empty(),
            __XlateArgValue::Func(_) => true,
        }
    }
    fn py_eq(&self, __other: &__XlateArgValue) -> bool {
        use __XlateArgValue as V;
        match (self, __other) {
            (V::Null, V::Null) => true,
            (V::Suppress, V::Suppress) => true,
            (V::Str(__a), V::Str(__b)) => __a == __b,
            (V::Path(__a), V::Path(__b)) => __a == __b,
            (V::List(__a), V::List(__b)) => {
                __a.len() == __b.len()
                    && __a.iter().zip(__b.iter()).all(|(__x, __y)| __x.py_eq(__y))
            }
            (V::Dict(__a), V::Dict(__b)) => {
                __a.len() == __b.len()
                    && __a.iter().all(|(__k, __v)| {
                        __b.iter()
                            .find(|(__k2, _)| __k2 == __k)
                            .is_some_and(|(_, __v2)| __v.py_eq(__v2))
                    })
            }
            (V::Func(__a), V::Func(__b)) => std::ptr::fn_addr_eq(*__a, *__b),
            _ => match (self.as_f64_lossy(), __other.as_f64_lossy()) {
                (Some(__a), Some(__b)) => __a == __b,
                _ => false,
            },
        }
    }
    fn as_f64_lossy(&self) -> Option<f64> {
        match self {
            __XlateArgValue::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
            __XlateArgValue::Int(__n) => Some(*__n as f64),
            __XlateArgValue::Float(__f) => Some(*__f),
            _ => None,
        }
    }
    fn type_name(&self) -> &'static str {
        match self {
            __XlateArgValue::Null => "NoneType",
            __XlateArgValue::Bool(_) => "bool",
            __XlateArgValue::Int(_) => "int",
            __XlateArgValue::Float(_) => "float",
            __XlateArgValue::Str(_) => "str",
            __XlateArgValue::Path(_) => "PosixPath",
            __XlateArgValue::List(_) => "list",
            __XlateArgValue::Dict(_) => "dict",
            __XlateArgValue::Func(_) => "function",
            __XlateArgValue::Suppress => "str",
        }
    }
    fn py_repr(&self) -> String {
        match self {
            __XlateArgValue::Null => "None".to_string(),
            __XlateArgValue::Bool(__b) => {
                if *__b {
                    "True".to_string()
                } else {
                    "False".to_string()
                }
            }
            __XlateArgValue::Int(__n) => __n.to_string(),
            __XlateArgValue::Float(__f) => __xlate_arg_fmt_f64(*__f),
            __XlateArgValue::Str(__s) => __xlate_arg_repr_str(__s),
            __XlateArgValue::Path(__s) => format!("PosixPath({})", __xlate_arg_repr_str(__s)),
            __XlateArgValue::List(__xs) => {
                let __parts: Vec<String> = __xs.iter().map(|__x| __x.py_repr()).collect();
                format!("[{}]", __parts.join(", "))
            }
            __XlateArgValue::Dict(__xs) => {
                let __parts: Vec<String> = __xs
                    .iter()
                    .map(|(__k, __v)| format!("{}: {}", __xlate_arg_repr_str(__k), __v.py_repr()))
                    .collect();
                format!("{{{}}}", __parts.join(", "))
            }
            __XlateArgValue::Func(__f) => format!("<function at {:p}>", *__f as *const ()),
            __XlateArgValue::Suppress => "'==SUPPRESS=='".to_string(),
        }
    }
    fn py_str(&self) -> String {
        match self {
            __XlateArgValue::Str(__s) | __XlateArgValue::Path(__s) => __s.clone(),
            __XlateArgValue::Suppress => "==SUPPRESS==".to_string(),
            _ => self.py_repr(),
        }
    }
}
#[allow(dead_code)]
impl std::fmt::Display for __XlateArgValue {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_str())
    }
}
#[allow(dead_code)]
impl std::fmt::Debug for __XlateArgValue {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_repr())
    }
}
#[allow(dead_code)]
impl PartialEq for __XlateArgValue {
    fn eq(&self, __other: &Self) -> bool {
        self.py_eq(__other)
    }
}
#[allow(dead_code)]
fn __xlate_arg_repr_str(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
#[allow(dead_code)]
fn __xlate_arg_fmt_f64(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v.is_sign_negative() {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __abs = __v.abs();
    if __abs >= 1e16 || __abs < 1e-4 {
        let __raw = format!("{:e}", __v);
        if let Some((__mant, __exp_str)) = __raw.split_once('e') {
            let __exp: i32 = __exp_str.parse().unwrap_or(0);
            let __sign = if __exp < 0 { '-' } else { '+' };
            let __exp_abs = __exp.abs();
            let __mant = if __mant.contains('.') {
                __mant.to_string()
            } else {
                format!("{}.0", __mant)
            };
            return if __exp_abs < 10 {
                format!("{}e{}0{}", __mant, __sign, __exp_abs)
            } else {
                format!("{}e{}{}", __mant, __sign, __exp_abs)
            };
        }
        return __raw;
    }
    let __s = format!("{}", __v);
    if !__s.contains('.') && !__s.contains('e') {
        format!("{}.0", __s)
    } else {
        __s
    }
}
#[allow(dead_code)]
fn __xlate_arg_normalize_path(__s: &str) -> String {
    // PurePosixPath normalization: collapse empty and '.' components,
    // keep '..', preserve a leading '//' (exactly two slashes).
    let __bytes = __s.as_bytes();
    let mut __prefix = "";
    let mut __rest = __s;
    if __s.starts_with("//") && !__s.starts_with("///") {
        __prefix = "//";
        __rest = &__s[2..];
    } else if __s.starts_with('/') {
        __prefix = "/";
        __rest = __s.trim_start_matches('/');
    }
    let _ = __bytes;
    let __parts: Vec<&str> = __rest
        .split('/')
        .filter(|__p| !__p.is_empty() && *__p != ".")
        .collect();
    if __parts.is_empty() {
        if __prefix.is_empty() {
            ".".to_string()
        } else {
            __prefix.to_string()
        }
    } else {
        format!("{}{}", __prefix, __parts.join("/"))
    }
}
#[allow(dead_code)]
fn __xlate_arg_parse_int(__s: &str) -> Option<i64> {
    let __t = __s.trim();
    if __t.is_empty() {
        return None;
    }
    let (__sign, __digits) = match __t.strip_prefix('+') {
        Some(__r) => (1i128, __r),
        None => match __t.strip_prefix('-') {
            Some(__r) => (-1i128, __r),
            None => (1i128, __t),
        },
    };
    if __digits.is_empty()
        || __digits.starts_with('_')
        || __digits.ends_with('_')
        || __digits.contains("__")
    {
        return None;
    }
    let mut __val: i128 = 0;
    for __c in __digits.chars() {
        if __c == '_' {
            continue;
        }
        let __d = __c.to_digit(10)? as i128;
        __val = __val.checked_mul(10)?.checked_add(__d)?;
        if __val > (i64::MAX as i128) + 1 {
            return None;
        }
    }
    let __val = __sign * __val;
    if __val < i64::MIN as i128 || __val > i64::MAX as i128 {
        return None;
    }
    Some(__val as i64)
}
#[allow(dead_code)]
fn __xlate_arg_parse_float(__s: &str) -> Option<f64> {
    let __t = __s.trim();
    if __t.is_empty() {
        return None;
    }
    let __lower = __t.to_ascii_lowercase();
    let __body = __lower
        .strip_prefix('+')
        .or_else(|| __lower.strip_prefix('-'))
        .unwrap_or(&__lower);
    let __neg = __lower.starts_with('-');
    match __body {
        "inf" | "infinity" => {
            return Some(if __neg {
                f64::NEG_INFINITY
            } else {
                f64::INFINITY
            })
        }
        "nan" => return Some(f64::NAN),
        _ => {}
    }
    // Validate Python float grammar (digits with single underscores
    // between digits, optional fraction and exponent).
    let __valid_digits = |__part: &str| -> bool {
        !__part.is_empty()
            && !__part.starts_with('_')
            && !__part.ends_with('_')
            && !__part.contains("__")
            && __part.chars().all(|__c| __c.is_ascii_digit() || __c == '_')
    };
    let (__mant, __exp) = match __body.split_once(['e', 'E']) {
        Some((__m, __e)) => (__m, Some(__e)),
        None => (__body, None),
    };
    if let Some(__e) = __exp {
        let __e = __e
            .strip_prefix('+')
            .or_else(|| __e.strip_prefix('-'))
            .unwrap_or(__e);
        if !__valid_digits(__e) {
            return None;
        }
    }
    let __mant_ok = match __mant.split_once('.') {
        Some((__a, __b)) => {
            (__a.is_empty() || __valid_digits(__a))
                && (__b.is_empty() || __valid_digits(__b))
                && (!__a.is_empty() || !__b.is_empty())
        }
        None => __valid_digits(__mant),
    };
    if !__mant_ok {
        return None;
    }
    let __clean: String = __t.chars().filter(|__c| *__c != '_').collect();
    __clean.parse::<f64>().ok()
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateArgs {
    attrs: std::rc::Rc<std::cell::RefCell<Vec<(String, __XlateArgValue)>>>,
}
#[allow(dead_code)]
impl __XlateArgs {
    fn new(__attrs: Vec<(String, __XlateArgValue)>) -> Self {
        __XlateArgs {
            attrs: std::rc::Rc::new(std::cell::RefCell::new(__attrs)),
        }
    }
    fn empty() -> Self {
        __XlateArgs::new(Vec::new())
    }
    fn has_attr(&self, __name: &str) -> bool {
        self.attrs.borrow().iter().any(|(__k, _)| __k == __name)
    }
    fn get_value(&self, __name: &str) -> __XlateArgValue {
        match self.attrs.borrow().iter().find(|(__k, _)| __k == __name) {
            Some((_, __v)) => __v.clone(),
            None => __xlate_raise(
                "AttributeError",
                format!("'Namespace' object has no attribute '{}'", __name),
            ),
        }
    }
    fn set_value(&self, __name: &str, __value: __XlateArgValue) {
        let mut __attrs = self.attrs.borrow_mut();
        if let Some(__e) = __attrs.iter_mut().find(|(__k, _)| __k == __name) {
            __e.1 = __value;
        } else {
            __attrs.push((__name.to_string(), __value));
        }
    }
    fn del_attr(&self, __name: &str) {
        let mut __attrs = self.attrs.borrow_mut();
        if let Some(__i) = __attrs.iter().position(|(__k, _)| __k == __name) {
            __attrs.remove(__i);
        } else {
            drop(__attrs);
            __xlate_raise(
                "AttributeError",
                format!("'Namespace' object has no attribute '{}'", __name),
            );
        }
    }
    fn snapshot(&self) -> Vec<(String, __XlateArgValue)> {
        self.attrs.borrow().clone()
    }
    fn py_repr(&self) -> String {
        let __parts: Vec<String> = self
            .attrs
            .borrow()
            .iter()
            .map(|(__k, __v)| format!("{}={}", __k, __v.py_repr()))
            .collect();
        format!("Namespace({})", __parts.join(", "))
    }
    fn get_string(&self, __name: &str) -> String {
        match self.get_value(__name) {
            __XlateArgValue::Str(__s) | __XlateArgValue::Path(__s) => __s,
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not str", __name, __v.type_name()),
            ),
        }
    }
    fn get_opt_string(&self, __name: &str) -> Option<String> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __XlateArgValue::Str(__s) | __XlateArgValue::Path(__s) => Some(__s),
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not str", __name, __v.type_name()),
            ),
        }
    }
    fn get_i64(&self, __name: &str) -> i64 {
        match self.get_value(__name) {
            __XlateArgValue::Int(__n) => __n,
            __XlateArgValue::Bool(__b) => {
                if __b {
                    1
                } else {
                    0
                }
            }
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not int", __name, __v.type_name()),
            ),
        }
    }
    fn get_opt_i64(&self, __name: &str) -> Option<i64> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __XlateArgValue::Int(__n) => Some(__n),
            __XlateArgValue::Bool(__b) => Some(if __b { 1 } else { 0 }),
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not int", __name, __v.type_name()),
            ),
        }
    }
    fn get_f64(&self, __name: &str) -> f64 {
        match self.get_value(__name) {
            __XlateArgValue::Float(__f) => __f,
            __XlateArgValue::Int(__n) => __n as f64,
            __XlateArgValue::Bool(__b) => {
                if __b {
                    1.0
                } else {
                    0.0
                }
            }
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not float", __name, __v.type_name()),
            ),
        }
    }
    fn get_opt_f64(&self, __name: &str) -> Option<f64> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __XlateArgValue::Float(__f) => Some(__f),
            __XlateArgValue::Int(__n) => Some(__n as f64),
            __XlateArgValue::Bool(__b) => Some(if __b { 1.0 } else { 0.0 }),
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not float", __name, __v.type_name()),
            ),
        }
    }
    fn get_bool(&self, __name: &str) -> bool {
        self.get_value(__name).truthy()
    }
    fn get_opt_bool(&self, __name: &str) -> Option<bool> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __v => Some(__v.truthy()),
        }
    }
    fn get_path(&self, __name: &str) -> std::path::PathBuf {
        match self.get_value(__name) {
            __XlateArgValue::Path(__s) | __XlateArgValue::Str(__s) => std::path::PathBuf::from(__s),
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not Path", __name, __v.type_name()),
            ),
        }
    }
    fn get_opt_path(&self, __name: &str) -> Option<std::path::PathBuf> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            __XlateArgValue::Path(__s) | __XlateArgValue::Str(__s) => {
                Some(std::path::PathBuf::from(__s))
            }
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not Path", __name, __v.type_name()),
            ),
        }
    }
    fn get_list(&self, __name: &str) -> Vec<__XlateArgValue> {
        match self.get_value(__name) {
            __XlateArgValue::List(__xs) => __xs,
            __v => __xlate_raise(
                "TypeError",
                format!("attribute '{}' is {}, not list", __name, __v.type_name()),
            ),
        }
    }
    fn get_vec_string(&self, __name: &str) -> Vec<String> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| __v.py_str())
            .collect()
    }
    fn get_opt_vec_string(&self, __name: &str) -> Option<Vec<String>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_string(__name)),
        }
    }
    fn get_vec_i64(&self, __name: &str) -> Vec<i64> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| match __v {
                __XlateArgValue::Int(__n) => __n,
                __XlateArgValue::Bool(__b) => {
                    if __b {
                        1
                    } else {
                        0
                    }
                }
                __v => __xlate_raise(
                    "TypeError",
                    format!("element is {}, not int", __v.type_name()),
                ),
            })
            .collect()
    }
    fn get_opt_vec_i64(&self, __name: &str) -> Option<Vec<i64>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_i64(__name)),
        }
    }
    fn get_vec_f64(&self, __name: &str) -> Vec<f64> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| match __v.as_f64_lossy() {
                Some(__f) => __f,
                None => __xlate_raise(
                    "TypeError",
                    format!("element is {}, not float", __v.type_name()),
                ),
            })
            .collect()
    }
    fn get_opt_vec_f64(&self, __name: &str) -> Option<Vec<f64>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_f64(__name)),
        }
    }
    fn get_vec_bool(&self, __name: &str) -> Vec<bool> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| __v.truthy())
            .collect()
    }
    fn get_opt_vec_bool(&self, __name: &str) -> Option<Vec<bool>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_bool(__name)),
        }
    }
    fn get_vec_path(&self, __name: &str) -> Vec<std::path::PathBuf> {
        self.get_list(__name)
            .into_iter()
            .map(|__v| match __v {
                __XlateArgValue::Path(__s) | __XlateArgValue::Str(__s) => {
                    std::path::PathBuf::from(__s)
                }
                __v => __xlate_raise(
                    "TypeError",
                    format!("element is {}, not Path", __v.type_name()),
                ),
            })
            .collect()
    }
    fn get_opt_vec_path(&self, __name: &str) -> Option<Vec<std::path::PathBuf>> {
        match self.get_value(__name) {
            __XlateArgValue::Null => None,
            _ => Some(self.get_vec_path(__name)),
        }
    }
    fn call_func(&self, __args: __XlateArgs) -> i64 {
        match self.get_value("func") {
            __XlateArgValue::Func(__f) => __f(__args),
            __v => __xlate_raise(
                "TypeError",
                format!("'{}' object is not callable", __v.type_name()),
            ),
        }
    }
    fn call_attr(&self, __name: &str, __args: __XlateArgs) -> i64 {
        match self.get_value(__name) {
            __XlateArgValue::Func(__f) => __f(__args),
            __v => __xlate_raise(
                "TypeError",
                format!("'{}' object is not callable", __v.type_name()),
            ),
        }
    }
    fn has_func(&self) -> bool {
        matches!(
            self.attrs.borrow().iter().find(|(__k, _)| __k == "func"),
            Some((_, __XlateArgValue::Func(_)))
        )
    }
}
#[allow(dead_code)]
impl std::fmt::Display for __XlateArgs {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_repr())
    }
}
#[allow(dead_code)]
impl std::fmt::Debug for __XlateArgs {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_repr())
    }
}
#[allow(dead_code)]
impl PartialEq for __XlateArgs {
    fn eq(&self, __other: &Self) -> bool {
        let __a = self.snapshot();
        let __b = __other.snapshot();
        __a.len() == __b.len()
            && __a.iter().all(|(__k, __v)| {
                __b.iter()
                    .find(|(__k2, _)| __k2 == __k)
                    .is_some_and(|(_, __v2)| __v.py_eq(__v2))
            })
    }
}
#[derive(Clone, PartialEq)]
#[allow(dead_code)]
enum __XlateNargs {
    One,
    Optional,
    ZeroOrMore,
    OneOrMore,
    Parser,
    Remainder,
    Suppress,
    Count(i64),
}
#[derive(Clone, PartialEq)]
#[allow(dead_code)]
enum __XlateActionKind {
    Store,
    StoreConst,
    StoreTrue,
    StoreFalse,
    Append,
    AppendConst,
    Count,
    Help,
    Version,
    SubParsers,
    Extend,
    BoolOptional,
}
#[derive(Clone)]
#[allow(dead_code)]
enum __XlateMetavar {
    Single(String),
    Tuple(Vec<String>),
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateParserConfig {
    prog: Option<String>,
    usage: Option<String>,
    usage_suppress: bool,
    description: Option<String>,
    description_suppress: bool,
    epilog: Option<String>,
    epilog_suppress: bool,
    prefix_chars: String,
    argument_default: Option<__XlateArgValue>,
    conflict_handler: String,
    add_help: bool,
    allow_abbrev: bool,
    exit_on_error: bool,
}
#[allow(dead_code)]
impl Default for __XlateParserConfig {
    fn default() -> Self {
        __XlateParserConfig {
            prog: None,
            usage: None,
            usage_suppress: false,
            description: None,
            description_suppress: false,
            epilog: None,
            epilog_suppress: false,
            prefix_chars: "-".to_string(),
            argument_default: None,
            conflict_handler: "error".to_string(),
            add_help: true,
            allow_abbrev: true,
            exit_on_error: true,
        }
    }
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateActionConfig {
    option_strings: Vec<String>,
    dest: Option<String>,
    dest_suppress: bool,
    dest_kwarg_given: bool,
    nargs: Option<__XlateNargs>,
    const_value: __XlateArgValue,
    default: Option<__XlateArgValue>,
    type_name: Option<String>,
    choices: Option<Vec<__XlateArgValue>>,
    required: Option<bool>,
    help: Option<String>,
    help_suppress: bool,
    metavar: Option<__XlateMetavar>,
    metavar_suppress: bool,
    kind: __XlateActionKind,
    version: Option<String>,
}
#[allow(dead_code)]
impl Default for __XlateActionConfig {
    fn default() -> Self {
        __XlateActionConfig {
            option_strings: Vec::new(),
            dest: None,
            dest_suppress: false,
            dest_kwarg_given: false,
            nargs: None,
            const_value: __XlateArgValue::Null,
            default: None,
            type_name: None,
            choices: None,
            required: None,
            help: None,
            help_suppress: false,
            metavar: None,
            metavar_suppress: false,
            kind: __XlateActionKind::Store,
            version: None,
        }
    }
}
#[derive(Clone, Default)]
#[allow(dead_code)]
struct __XlateSubParsersConfig {
    dest: Option<String>,
    dest_suppress: bool,
    required: bool,
    help: Option<String>,
    help_suppress: bool,
    metavar: Option<__XlateMetavar>,
    metavar_suppress: bool,
    title: Option<String>,
    description: Option<String>,
    prog: Option<String>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateChoiceAction {
    name: String,
    aliases: Vec<String>,
    help: Option<String>,
}
#[allow(dead_code)]
struct __XlateSubParsersInner {
    prog_prefix: String,
    action_name: Option<String>,
    name_map: Vec<(String, __XlateArgParser)>,
    choices_actions: Vec<__XlateChoiceAction>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateSubParsers {
    inner: std::rc::Rc<std::cell::RefCell<__XlateSubParsersInner>>,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateArgAction {
    option_strings: Vec<String>,
    dest: Option<String>,
    nargs: __XlateNargs,
    const_value: __XlateArgValue,
    default: __XlateArgValue,
    type_name: Option<String>,
    choices: Option<Vec<__XlateArgValue>>,
    required: bool,
    help: Option<String>,
    help_suppress: bool,
    metavar: Option<__XlateMetavar>,
    metavar_suppress: bool,
    kind: __XlateActionKind,
    version: Option<String>,
    sub: Option<std::rc::Rc<std::cell::RefCell<__XlateSubParsersInner>>>,
}
#[allow(dead_code)]
impl __XlateArgAction {
    fn action_name(&self) -> Option<String> {
        if !self.option_strings.is_empty() {
            return Some(self.option_strings.join("/"));
        }
        if !self.metavar_suppress {
            if let Some(__XlateMetavar::Single(__m)) = &self.metavar {
                return Some(__m.clone());
            }
        }
        if let Some(__d) = &self.dest {
            return Some(__d.clone());
        }
        let __choices = self.effective_choices();
        if let Some(__cs) = __choices {
            if !__cs.is_empty() {
                let __names: Vec<String> = __cs.iter().map(|__c| __c.py_str()).collect();
                return Some(format!("{{{}}}", __names.join(",")));
            }
        }
        None
    }
    fn effective_choices(&self) -> Option<Vec<__XlateArgValue>> {
        if self.kind == __XlateActionKind::SubParsers {
            if let Some(__sub) = &self.sub {
                return Some(
                    __sub
                        .borrow()
                        .name_map
                        .iter()
                        .map(|(__n, _)| __XlateArgValue::Str(__n.clone()))
                        .collect(),
                );
            }
        }
        self.choices.clone()
    }
    fn argument_error(&self, __msg: String) -> String {
        match self.action_name() {
            Some(__name) => format!("argument {}: {}", __name, __msg),
            None => __msg,
        }
    }
}
#[allow(dead_code)]
struct __XlateArgGroup {
    title: String,
    description: Option<String>,
    action_idx: Vec<usize>,
}
#[allow(dead_code)]
struct __XlateParserInner {
    prog: String,
    usage: Option<String>,
    usage_suppress: bool,
    description: Option<String>,
    description_suppress: bool,
    epilog: Option<String>,
    epilog_suppress: bool,
    prefix_chars: String,
    argument_default: Option<__XlateArgValue>,
    conflict_handler: String,
    add_help: bool,
    allow_abbrev: bool,
    exit_on_error: bool,
    actions: Vec<__XlateArgAction>,
    defaults: Vec<(String, __XlateArgValue)>,
    groups: Vec<__XlateArgGroup>,
    subparsers_created: bool,
}
#[derive(Clone)]
#[allow(dead_code)]
struct __XlateArgParser {
    inner: std::rc::Rc<std::cell::RefCell<__XlateParserInner>>,
}
#[allow(dead_code)]
fn __xlate_arg_default_prog() -> String {
    let __argv0 = std::env::args_os()
        .next()
        .map(|__a| __a.to_string_lossy().into_owned())
        .unwrap_or_default();
    match __argv0.rfind('/') {
        Some(__i) => __argv0[__i + 1..].to_string(),
        None => __argv0,
    }
}
#[allow(dead_code)]
impl __XlateArgParser {
    fn new(__cfg: __XlateParserConfig) -> Self {
        if __cfg.conflict_handler != "error" && __cfg.conflict_handler != "resolve" {
            __xlate_raise(
                "ValueError",
                format!(
                    "invalid conflict_resolution value: {}",
                    __xlate_arg_repr_str(&__cfg.conflict_handler)
                ),
            );
        }
        let __prog = __cfg.prog.clone().unwrap_or_else(__xlate_arg_default_prog);
        let __parser = __XlateArgParser {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateParserInner {
                prog: __prog,
                usage: __cfg.usage.clone(),
                usage_suppress: __cfg.usage_suppress,
                description: __cfg.description.clone(),
                description_suppress: __cfg.description_suppress,
                epilog: __cfg.epilog.clone(),
                epilog_suppress: __cfg.epilog_suppress,
                prefix_chars: __cfg.prefix_chars.clone(),
                argument_default: __cfg.argument_default.clone(),
                conflict_handler: __cfg.conflict_handler.clone(),
                add_help: __cfg.add_help,
                allow_abbrev: __cfg.allow_abbrev,
                exit_on_error: __cfg.exit_on_error,
                actions: Vec::new(),
                defaults: Vec::new(),
                groups: vec![
                    __XlateArgGroup {
                        title: "positional arguments".to_string(),
                        description: None,
                        action_idx: Vec::new(),
                    },
                    __XlateArgGroup {
                        title: "options".to_string(),
                        description: None,
                        action_idx: Vec::new(),
                    },
                ],
                subparsers_created: false,
            })),
        };
        if __cfg.add_help {
            let __default_prefix = if __cfg.prefix_chars.contains('-') {
                '-'
            } else {
                __cfg.prefix_chars.chars().next().unwrap_or('-')
            };
            __parser.add_argument(__XlateActionConfig {
                option_strings: vec![
                    format!("{}h", __default_prefix),
                    format!("{}{}help", __default_prefix, __default_prefix),
                ],
                dest_suppress: true,
                default: Some(__XlateArgValue::Suppress),
                help: Some("show this help message and exit".to_string()),
                kind: __XlateActionKind::Help,
                ..Default::default()
            });
        }
        __parser
    }
    fn prog(&self) -> String {
        self.inner.borrow().prog.clone()
    }
    fn usage(&self) -> Option<String> {
        self.inner.borrow().usage.clone()
    }
    fn description(&self) -> Option<String> {
        self.inner.borrow().description.clone()
    }
    fn epilog(&self) -> Option<String> {
        self.inner.borrow().epilog.clone()
    }
    fn set_defaults(&self, __pairs: Vec<(String, __XlateArgValue)>) {
        let mut __inner = self.inner.borrow_mut();
        for (__k, __v) in &__pairs {
            if let Some(__e) = __inner.defaults.iter_mut().find(|(__dk, _)| __dk == __k) {
                __e.1 = __v.clone();
            } else {
                __inner.defaults.push((__k.clone(), __v.clone()));
            }
        }
        for __action in __inner.actions.iter_mut() {
            if let Some(__dest) = &__action.dest {
                if let Some((_, __v)) = __pairs.iter().find(|(__k, _)| __k == __dest) {
                    __action.default = __v.clone();
                }
            }
        }
    }
    fn get_default(&self, __dest: &str) -> __XlateArgValue {
        let __inner = self.inner.borrow();
        for __action in &__inner.actions {
            if __action.dest.as_deref() == Some(__dest)
                && !matches!(__action.default, __XlateArgValue::Null)
            {
                return __action.default.clone();
            }
        }
        __inner
            .defaults
            .iter()
            .find(|(__k, _)| __k == __dest)
            .map(|(_, __v)| __v.clone())
            .unwrap_or(__XlateArgValue::Null)
    }
    fn add_argument(&self, __cfg: __XlateActionConfig) -> __XlateArgAction {
        let mut __inner = self.inner.borrow_mut();
        let __chars: Vec<char> = __inner.prefix_chars.chars().collect();
        let __is_positional = __cfg.option_strings.is_empty()
            || (__cfg.option_strings.len() == 1
                && !__cfg.option_strings[0]
                    .chars()
                    .next()
                    .is_some_and(|__c| __chars.contains(&__c)));
        let mut __dest: Option<String> = None;
        let mut __required: bool;
        let mut __option_strings: Vec<String> = Vec::new();
        if __is_positional {
            if __cfg.dest_kwarg_given {
                __xlate_raise(
                    "ValueError",
                    "dest supplied twice for positional argument".to_string(),
                );
            }
            if __cfg.required.is_some() {
                __xlate_raise(
                    "TypeError",
                    "'required' is an invalid argument for positionals".to_string(),
                );
            }
            __dest = if __cfg.dest_suppress {
                None
            } else if !__cfg.option_strings.is_empty() {
                Some(__cfg.option_strings[0].clone())
            } else {
                __cfg.dest.clone()
            };
            __required = !matches!(
                __cfg.nargs,
                Some(__XlateNargs::Optional) | Some(__XlateNargs::ZeroOrMore)
            );
            if matches!(__cfg.nargs, Some(__XlateNargs::ZeroOrMore)) && __cfg.default.is_none() {
                __required = true;
            }
        } else {
            let mut __long: Vec<String> = Vec::new();
            for __opt in &__cfg.option_strings {
                let __first = __opt.chars().next().unwrap_or('\0');
                if !__chars.contains(&__first) {
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "invalid option string {}: must start with a character {}",
                            __xlate_arg_repr_str(__opt),
                            __xlate_arg_repr_str(&__inner.prefix_chars)
                        ),
                    );
                }
                __option_strings.push(__opt.clone());
                let __second = __opt.chars().nth(1);
                if __opt.chars().count() > 1 && __second.is_some_and(|__c| __chars.contains(&__c)) {
                    __long.push(__opt.clone());
                }
            }
            if __cfg.dest_suppress {
                __dest = None;
            } else if let Some(__d) = &__cfg.dest {
                __dest = Some(__d.clone());
            } else {
                let __src = if !__long.is_empty() {
                    __long[0].clone()
                } else {
                    __option_strings[0].clone()
                };
                let __stripped: String = __src
                    .chars()
                    .skip_while(|__c| __chars.contains(__c))
                    .collect();
                if __stripped.is_empty() {
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "dest= is required for options like {}",
                            __xlate_arg_repr_str(&__src)
                        ),
                    );
                }
                __dest = Some(__stripped.replace('-', "_"));
            }
            __required = __cfg.required.unwrap_or(false);
        }
        // Default resolution order mirrors CPython: explicit default,
        // then parser set_defaults, then argument_default, then the
        // action class default.
        let mut __default: Option<__XlateArgValue> = __cfg.default.clone();
        if __default.is_none() {
            if let Some(__d) = &__dest {
                if let Some((_, __v)) = __inner.defaults.iter().find(|(__k, _)| __k == __d) {
                    __default = Some(__v.clone());
                }
            }
        }
        if __default.is_none() {
            if let Some(__ad) = &__inner.argument_default {
                __default = Some(__ad.clone());
            }
        }
        let __kind = __cfg.kind.clone();
        let mut __nargs = __cfg.nargs.clone();
        match __kind {
            __XlateActionKind::Store | __XlateActionKind::Append | __XlateActionKind::Extend => {
                if matches!(__nargs, Some(__XlateNargs::Count(0))) {
                    let __what = if __kind == __XlateActionKind::Store {
                        "store"
                    } else {
                        "append"
                    };
                    __xlate_raise(
                        "ValueError",
                        format!(
                            "nargs for {} actions must be != 0; if you have nothing to store, actions such as store true or store const may be more appropriate",
                            __what
                        ),
                    );
                }
                if !matches!(__cfg.const_value, __XlateArgValue::Null)
                    && !matches!(__nargs, Some(__XlateNargs::Optional))
                {
                    __xlate_raise(
                        "ValueError",
                        "nargs must be '?' to supply const".to_string(),
                    );
                }
            }
            __XlateActionKind::StoreConst
            | __XlateActionKind::StoreTrue
            | __XlateActionKind::StoreFalse
            | __XlateActionKind::AppendConst
            | __XlateActionKind::Count
            | __XlateActionKind::Help
            | __XlateActionKind::Version
            | __XlateActionKind::BoolOptional => {
                __nargs = Some(__XlateNargs::Count(0));
            }
            __XlateActionKind::SubParsers => {
                __nargs = Some(__XlateNargs::Parser);
            }
        }
        let __const_value = match __kind {
            __XlateActionKind::StoreTrue => __XlateArgValue::Bool(true),
            __XlateActionKind::StoreFalse => __XlateArgValue::Bool(false),
            _ => __cfg.const_value.clone(),
        };
        if __default.is_none() {
            __default = Some(match __kind {
                __XlateActionKind::StoreTrue => __XlateArgValue::Bool(false),
                __XlateActionKind::StoreFalse => __XlateArgValue::Bool(true),
                __XlateActionKind::Help | __XlateActionKind::Version => __XlateArgValue::Suppress,
                _ => __XlateArgValue::Null,
            });
        }
        if matches!(__kind, __XlateActionKind::Help | __XlateActionKind::Version)
            && __cfg.dest.is_none()
            && !__cfg.dest_kwarg_given
        {
            __dest = None;
        }
        if __kind == __XlateActionKind::BoolOptional {
            let mut __expanded: Vec<String> = Vec::new();
            for __opt in &__option_strings {
                __expanded.push(__opt.clone());
                if __opt.starts_with("--") {
                    __expanded.push(format!("--no-{}", &__opt[2..]));
                }
            }
            __option_strings = __expanded;
        }
        let __help =
            if __kind == __XlateActionKind::Version && __cfg.help.is_none() && !__cfg.help_suppress
            {
                Some("show program's version number and exit".to_string())
            } else {
                __cfg.help.clone()
            };
        let __action = __XlateArgAction {
            option_strings: __option_strings,
            dest: __dest,
            nargs: __nargs.unwrap_or(__XlateNargs::One),
            const_value: __const_value,
            default: __default.unwrap_or(__XlateArgValue::Null),
            type_name: __cfg.type_name.clone(),
            choices: __cfg.choices.clone(),
            required: __required,
            help: __help,
            help_suppress: __cfg.help_suppress,
            metavar: __cfg.metavar.clone(),
            metavar_suppress: __cfg.metavar_suppress,
            kind: __kind,
            version: __cfg.version.clone(),
            sub: None,
        };
        // Metavar tuple length validation (CPython _format_args probe).
        if let Some(__XlateMetavar::Tuple(__tuple)) = &__action.metavar {
            let __ok = match &__action.nargs {
                __XlateNargs::One => __tuple.len() == 1,
                __XlateNargs::Optional => __tuple.len() == 1,
                __XlateNargs::ZeroOrMore => __tuple.len() == 1 || __tuple.len() == 2,
                __XlateNargs::OneOrMore => __tuple.len() == 2,
                __XlateNargs::Count(__n) => __tuple.len() as i64 == *__n,
                __XlateNargs::Parser => __tuple.len() == 1,
                __XlateNargs::Remainder | __XlateNargs::Suppress => true,
            };
            if !__ok {
                __xlate_raise(
                    "ValueError",
                    "length of metavar tuple does not match nargs".to_string(),
                );
            }
        }
        // Conflict handling.
        let mut __conflicts: Vec<(String, usize)> = Vec::new();
        for __opt in &__action.option_strings {
            for (__i, __existing) in __inner.actions.iter().enumerate() {
                if __existing.option_strings.contains(__opt) {
                    __conflicts.push((__opt.clone(), __i));
                }
            }
        }
        if !__conflicts.is_empty() {
            if __inner.conflict_handler == "resolve" {
                let mut __remove_actions: Vec<usize> = Vec::new();
                for (__opt, __i) in &__conflicts {
                    __inner.actions[*__i]
                        .option_strings
                        .retain(|__o| __o != __opt);
                    if __inner.actions[*__i].option_strings.is_empty()
                        && !__remove_actions.contains(__i)
                    {
                        __remove_actions.push(*__i);
                    }
                }
                __remove_actions.sort_unstable_by(|__a, __b| __b.cmp(__a));
                for __i in __remove_actions {
                    __inner.actions.remove(__i);
                    for __group in __inner.groups.iter_mut() {
                        __group.action_idx.retain(|__x| *__x != __i);
                        for __x in __group.action_idx.iter_mut() {
                            if *__x > __i {
                                *__x -= 1;
                            }
                        }
                    }
                }
            } else {
                let __names: Vec<String> = __conflicts.iter().map(|(__o, _)| __o.clone()).collect();
                let __msg = if __names.len() == 1 {
                    format!("conflicting option string: {}", __names[0])
                } else {
                    format!("conflicting option strings: {}", __names.join(", "))
                };
                let __full = __action.argument_error(__msg);
                __xlate_raise("ArgumentError", __full);
            }
        }
        let __idx = __inner.actions.len();
        let __group_idx = if __action.option_strings.is_empty() {
            0
        } else {
            1
        };
        __inner.groups[__group_idx].action_idx.push(__idx);
        __inner.actions.push(__action.clone());
        __action
    }
    fn add_subparsers(&self, __cfg: __XlateSubParsersConfig) -> __XlateSubParsers {
        {
            let __inner = self.inner.borrow();
            if __inner.subparsers_created {
                drop(__inner);
                self.error("cannot have multiple subparser arguments".to_string());
            }
        }
        let __prog_prefix = match &__cfg.prog {
            Some(__p) => __p.clone(),
            None => {
                let __usage = self.format_usage_subset(true);
                __usage.trim().to_string()
            }
        };
        let __sub_inner = std::rc::Rc::new(std::cell::RefCell::new(__XlateSubParsersInner {
            prog_prefix: __prog_prefix,
            action_name: __cfg.dest.clone(),
            name_map: Vec::new(),
            choices_actions: Vec::new(),
        }));
        let __action = __XlateArgAction {
            option_strings: Vec::new(),
            dest: if __cfg.dest_suppress {
                None
            } else {
                __cfg.dest.clone()
            },
            nargs: __XlateNargs::Parser,
            const_value: __XlateArgValue::Null,
            default: __XlateArgValue::Null,
            type_name: None,
            choices: None,
            required: __cfg.required,
            help: __cfg.help.clone(),
            help_suppress: __cfg.help_suppress,
            metavar: __cfg.metavar.clone(),
            metavar_suppress: __cfg.metavar_suppress,
            kind: __XlateActionKind::SubParsers,
            version: None,
            sub: Some(__sub_inner.clone()),
        };
        let mut __inner = self.inner.borrow_mut();
        __inner.subparsers_created = true;
        // Parser-level defaults / argument_default apply to the
        // subparsers action default in CPython (dest lookup).
        let mut __action = __action;
        if let Some(__d) = &__action.dest {
            if let Some((_, __v)) = __inner.defaults.iter().find(|(__k, _)| __k == __d) {
                __action.default = __v.clone();
            } else if let Some(__ad) = &__inner.argument_default {
                __action.default = __ad.clone();
            }
        }
        let __idx = __inner.actions.len();
        if __cfg.title.is_some() || __cfg.description.is_some() {
            __inner.groups.push(__XlateArgGroup {
                title: __cfg
                    .title
                    .clone()
                    .unwrap_or_else(|| "subcommands".to_string()),
                description: __cfg.description.clone(),
                action_idx: vec![__idx],
            });
        } else {
            __inner.groups[0].action_idx.push(__idx);
        }
        __inner.actions.push(__action);
        __XlateSubParsers { inner: __sub_inner }
    }
    fn exit(&self, __status: i64, __message: Option<String>) -> ! {
        if let Some(__m) = __message {
            if !__m.is_empty() {
                eprint!("{}", __m);
            }
        }
        std::process::exit(__status as i32)
    }
    fn error(&self, __message: String) -> ! {
        eprint!("{}", self.format_usage());
        let __prog = self.prog();
        self.exit(2, Some(format!("{}: error: {}\n", __prog, __message)))
    }
    fn print_help(&self) {
        print!("{}", self.format_help());
    }
    fn print_usage(&self) {
        print!("{}", self.format_usage());
    }
}
#[allow(dead_code)]
impl __XlateSubParsers {
    fn add_parser(
        &self,
        __name: String,
        mut __cfg: __XlateParserConfig,
        __help: Option<String>,
        __help_given: bool,
        __aliases: Vec<String>,
    ) -> __XlateArgParser {
        let mut __inner = self.inner.borrow_mut();
        if __cfg.prog.is_none() {
            __cfg.prog = Some(format!("{} {}", __inner.prog_prefix, __name));
        }
        if __inner.name_map.iter().any(|(__n, _)| __n == &__name) {
            let __msg = format!("conflicting subparser: {}", __name);
            __xlate_raise(
                "ArgumentError",
                match &__inner.action_name {
                    Some(__n) => format!("argument {}: {}", __n, __msg),
                    None => __msg,
                },
            );
        }
        for __alias in &__aliases {
            if __inner.name_map.iter().any(|(__n, _)| __n == __alias) {
                let __msg = format!("conflicting subparser alias: {}", __alias);
                __xlate_raise(
                    "ArgumentError",
                    match &__inner.action_name {
                        Some(__n) => format!("argument {}: {}", __n, __msg),
                        None => __msg,
                    },
                );
            }
        }
        if __help_given {
            __inner.choices_actions.push(__XlateChoiceAction {
                name: __name.clone(),
                aliases: __aliases.clone(),
                help: __help,
            });
        }
        let __parser = __XlateArgParser::new(__cfg);
        __inner.name_map.push((__name, __parser.clone()));
        for __alias in __aliases {
            __inner.name_map.push((__alias, __parser.clone()));
        }
        __parser
    }
}
// ----- parsing -----
#[derive(Clone)]
#[allow(dead_code)]
enum __XlateTok {
    Star(Vec<char>),
    Opt(char),
    Char(char),
}
#[allow(dead_code)]
fn __xlate_arg_nargs_tokens(__action: &__XlateArgAction) -> Vec<__XlateTok> {
    use __XlateNargs as N;
    use __XlateTok as T;
    let __optional = !__action.option_strings.is_empty();
    if __optional {
        return match &__action.nargs {
            N::One => vec![T::Char('A')],
            N::Optional => vec![T::Opt('A')],
            N::ZeroOrMore => vec![T::Star(vec!['A'])],
            N::OneOrMore => vec![T::Char('A'), T::Star(vec!['A'])],
            N::Remainder => vec![T::Star(vec!['A', 'O'])],
            N::Parser => vec![T::Char('A'), T::Star(vec!['A', 'O'])],
            N::Suppress => vec![],
            N::Count(__n) => vec![T::Char('A'); (*__n).max(0) as usize],
        };
    }
    match &__action.nargs {
        N::One => vec![T::Star(vec!['-']), T::Char('A'), T::Star(vec!['-'])],
        N::Optional => vec![T::Star(vec!['-']), T::Opt('A'), T::Star(vec!['-'])],
        N::ZeroOrMore => vec![T::Star(vec!['-']), T::Star(vec!['A', '-'])],
        N::OneOrMore => vec![T::Star(vec!['-']), T::Char('A'), T::Star(vec!['A', '-'])],
        N::Remainder => vec![T::Star(vec!['A', '-', 'O'])],
        N::Parser => vec![
            T::Star(vec!['-']),
            T::Char('A'),
            T::Star(vec!['A', '-', 'O']),
        ],
        N::Suppress => vec![T::Star(vec!['-']), T::Star(vec!['-'])],
        N::Count(__n) => {
            let mut __toks = vec![T::Star(vec!['-'])];
            for _ in 0..(*__n).max(0) {
                __toks.push(T::Char('A'));
                __toks.push(T::Star(vec!['-']));
            }
            __toks
        }
    }
}
// Greedy backtracking matcher mirroring the regexes CPython builds in
// _get_nargs_pattern. Returns per-action consumed lengths.
#[allow(dead_code)]
fn __xlate_arg_match_actions(
    __actions: &[&__XlateArgAction],
    __pattern: &[char],
) -> Option<Vec<usize>> {
    let __token_lists: Vec<Vec<__XlateTok>> = __actions
        .iter()
        .map(|__a| __xlate_arg_nargs_tokens(__a))
        .collect();
    fn __rec(
        __lists: &[Vec<__XlateTok>],
        __ai: usize,
        __ti: usize,
        __pos: usize,
        __pattern: &[char],
        __starts: &mut Vec<usize>,
    ) -> Option<usize> {
        if __ai >= __lists.len() {
            return Some(__pos);
        }
        if __ti == 0 {
            __starts.push(__pos);
        }
        if __ti >= __lists[__ai].len() {
            if let Some(__end) = __rec(__lists, __ai + 1, 0, __pos, __pattern, __starts) {
                return Some(__end);
            }
            __starts.pop();
            return None;
        }
        let __result = match &__lists[__ai][__ti] {
            __XlateTok::Char(__c) => {
                if __pos < __pattern.len() && __pattern[__pos] == *__c {
                    __rec(__lists, __ai, __ti + 1, __pos + 1, __pattern, __starts)
                } else {
                    None
                }
            }
            __XlateTok::Opt(__c) => {
                let mut __r = None;
                if __pos < __pattern.len() && __pattern[__pos] == *__c {
                    __r = __rec(__lists, __ai, __ti + 1, __pos + 1, __pattern, __starts);
                }
                if __r.is_none() {
                    __r = __rec(__lists, __ai, __ti + 1, __pos, __pattern, __starts);
                }
                __r
            }
            __XlateTok::Star(__set) => {
                let mut __max = 0;
                while __pos + __max < __pattern.len() && __set.contains(&__pattern[__pos + __max]) {
                    __max += 1;
                }
                let mut __r = None;
                let mut __take = __max;
                loop {
                    __r = __rec(__lists, __ai, __ti + 1, __pos + __take, __pattern, __starts);
                    if __r.is_some() || __take == 0 {
                        break;
                    }
                    __take -= 1;
                }
                __r
            }
        };
        if __result.is_none() && __ti == 0 {
            __starts.pop();
        }
        __result
    }
    let mut __starts: Vec<usize> = Vec::new();
    let __end = __rec(&__token_lists, 0, 0, 0, __pattern, &mut __starts)?;
    let mut __lengths = Vec::new();
    for __i in 0..__starts.len() {
        let __next = if __i + 1 < __starts.len() {
            __starts[__i + 1]
        } else {
            __end
        };
        __lengths.push(__next - __starts[__i]);
    }
    Some(__lengths)
}
#[allow(dead_code)]
struct __XlateArgError {
    message: String,
}
#[allow(dead_code)]
impl __XlateArgParser {
    fn parse_args(&self, __args: Option<Vec<String>>) -> __XlateArgs {
        self.parse_args_ns(__args, None)
    }
    fn parse_args_ns(&self, __args: Option<Vec<String>>, __ns: Option<__XlateArgs>) -> __XlateArgs {
        let (__ns, __extras) = self.parse_known_args_ns(__args, __ns);
        if !__extras.is_empty() {
            self.error(format!("unrecognized arguments: {}", __extras.join(" ")));
        }
        __ns
    }
    fn parse_known_args(&self, __args: Option<Vec<String>>) -> (__XlateArgs, Vec<String>) {
        self.parse_known_args_ns(__args, None)
    }
    fn parse_known_args_ns(
        &self,
        __args: Option<Vec<String>>,
        __ns: Option<__XlateArgs>,
    ) -> (__XlateArgs, Vec<String>) {
        let __arg_strings: Vec<String> = match __args {
            Some(__a) => __a,
            None => std::env::args_os()
                .skip(1)
                .map(|__a| __a.to_string_lossy().into_owned())
                .collect(),
        };
        let __namespace = __ns.unwrap_or_else(__XlateArgs::empty);
        {
            let __inner = self.inner.borrow();
            for __action in &__inner.actions {
                if let Some(__dest) = &__action.dest {
                    if !__namespace.has_attr(__dest)
                        && !matches!(__action.default, __XlateArgValue::Suppress)
                    {
                        __namespace.set_value(__dest, __action.default.clone());
                    }
                }
            }
            for (__dest, __value) in &__inner.defaults {
                if !__namespace.has_attr(__dest) {
                    __namespace.set_value(__dest, __value.clone());
                }
            }
        }
        let __exit_on_error = self.inner.borrow().exit_on_error;
        let __result = self.parse_known_inner(__arg_strings, &__namespace);
        let (__namespace, mut __extras) = match __result {
            Ok(__r) => __r,
            Err(__err) => {
                if __exit_on_error {
                    self.error(__err.message);
                } else {
                    __xlate_raise("ArgumentError", __err.message);
                }
            }
        };
        if __namespace.has_attr("_unrecognized_args") {
            if let __XlateArgValue::List(__unrec) = __namespace.get_value("_unrecognized_args") {
                for __v in __unrec {
                    __extras.push(__v.py_str());
                }
            }
            __namespace.del_attr("_unrecognized_args");
        }
        (__namespace, __extras)
    }
    fn option_string_actions(&self) -> Vec<(String, usize)> {
        let __inner = self.inner.borrow();
        let mut __map: Vec<(String, usize)> = Vec::new();
        for (__i, __action) in __inner.actions.iter().enumerate() {
            for __opt in &__action.option_strings {
                if let Some(__e) = __map.iter_mut().find(|(__k, _)| __k == __opt) {
                    __e.1 = __i;
                } else {
                    __map.push((__opt.clone(), __i));
                }
            }
        }
        __map
    }
    fn get_option_tuples(
        &self,
        __option_string: &str,
    ) -> Vec<(usize, String, Option<String>, Option<String>)> {
        let (__prefix_chars, __allow_abbrev) = {
            let __inner = self.inner.borrow();
            (__inner.prefix_chars.clone(), __inner.allow_abbrev)
        };
        let __chars: Vec<char> = __prefix_chars.chars().collect();
        let __opt_chars: Vec<char> = __option_string.chars().collect();
        let __map = self.option_string_actions();
        let mut __result = Vec::new();
        if __opt_chars.len() >= 2
            && __chars.contains(&__opt_chars[0])
            && __chars.contains(&__opt_chars[1])
        {
            if __allow_abbrev {
                let (__prefix, __sep, __explicit) = match __option_string.split_once('=') {
                    Some((__p, __e)) => (
                        __p.to_string(),
                        Some("=".to_string()),
                        Some(__e.to_string()),
                    ),
                    None => (__option_string.to_string(), None, None),
                };
                for (__opt, __idx) in &__map {
                    if __opt.starts_with(&__prefix) {
                        __result.push((*__idx, __opt.clone(), __sep.clone(), __explicit.clone()));
                    }
                }
            }
        } else if !__opt_chars.is_empty()
            && __chars.contains(&__opt_chars[0])
            && (__opt_chars.len() == 1 || !__chars.contains(&__opt_chars[1]))
        {
            let __short_prefix: String = __opt_chars.iter().take(2).collect();
            let __short_explicit: String = __opt_chars.iter().skip(2).collect();
            for (__opt, __idx) in &__map {
                if *__opt == __short_prefix {
                    __result.push((
                        *__idx,
                        __opt.clone(),
                        Some(String::new()),
                        Some(__short_explicit.clone()),
                    ));
                } else if __opt.starts_with(__option_string) {
                    __result.push((*__idx, __opt.clone(), None, None));
                }
            }
        } else {
            self.error(format!("unexpected option string: {}", __option_string));
        }
        __result
    }
    // Returns None for positional, Some(tuple) for optional; the
    // tuple's action is None for an unrecognized optional.
    fn parse_optional(
        &self,
        __arg_string: &str,
    ) -> Option<(Option<usize>, String, Option<String>, Option<String>)> {
        if __arg_string.is_empty() {
            return None;
        }
        let __prefix_chars = self.inner.borrow().prefix_chars.clone();
        let __chars: Vec<char> = __prefix_chars.chars().collect();
        let __first = __arg_string.chars().next().unwrap_or('\0');
        if !__chars.contains(&__first) {
            return None;
        }
        let __map = self.option_string_actions();
        if let Some((_, __idx)) = __map.iter().find(|(__k, _)| __k == __arg_string) {
            return Some((Some(*__idx), __arg_string.to_string(), None, None));
        }
        if __arg_string.chars().count() == 1 {
            return None;
        }
        if let Some((__opt, __explicit)) = __arg_string.split_once('=') {
            if let Some((_, __idx)) = __map.iter().find(|(__k, _)| __k == __opt) {
                return Some((
                    Some(*__idx),
                    __opt.to_string(),
                    Some("=".to_string()),
                    Some(__explicit.to_string()),
                ));
            }
        }
        let __tuples = self.get_option_tuples(__arg_string);
        if __tuples.len() > 1 {
            let __options: Vec<String> =
                __tuples.iter().map(|(_, __o, _, _)| __o.clone()).collect();
            self.error(format!(
                "ambiguous option: {} could match {}",
                __arg_string,
                __options.join(", ")
            ));
        }
        if __tuples.len() == 1 {
            let (__idx, __opt, __sep, __explicit) = __tuples.into_iter().next().unwrap();
            return Some((Some(__idx), __opt, __sep, __explicit));
        }
        if __xlate_arg_is_negative_number(__arg_string) {
            let __has_neg = self.inner.borrow().actions.iter().any(|__a| {
                __a.option_strings
                    .iter()
                    .any(|__o| __xlate_arg_is_negative_number(__o))
            });
            if !__has_neg {
                return None;
            }
        }
        if __arg_string.contains(' ') {
            return None;
        }
        Some((None, __arg_string.to_string(), None, None))
    }
    fn match_argument(
        &self,
        __action: &__XlateArgAction,
        __pattern: &[char],
    ) -> Result<usize, __XlateArgError> {
        match __xlate_arg_match_actions(&[__action], __pattern) {
            Some(__lengths) => Ok(__lengths[0]),
            None => {
                let __msg = match &__action.nargs {
                    __XlateNargs::One => "expected one argument".to_string(),
                    __XlateNargs::Optional => "expected at most one argument".to_string(),
                    __XlateNargs::OneOrMore => "expected at least one argument".to_string(),
                    __XlateNargs::Count(1) => "expected 1 argument".to_string(),
                    __XlateNargs::Count(__n) => format!("expected {} arguments", __n),
                    _ => "expected one argument".to_string(),
                };
                Err(__XlateArgError {
                    message: __action.argument_error(__msg),
                })
            }
        }
    }
    fn convert_value(
        &self,
        __action: &__XlateArgAction,
        __arg_string: &str,
    ) -> Result<__XlateArgValue, __XlateArgError> {
        let __type_name = __action.type_name.as_deref();
        let __invalid = |__name: &str| __XlateArgError {
            message: __action.argument_error(format!(
                "invalid {} value: {}",
                __name,
                __xlate_arg_repr_str(__arg_string)
            )),
        };
        match __type_name {
            None | Some("str") => Ok(__XlateArgValue::Str(__arg_string.to_string())),
            Some("int") => match __xlate_arg_parse_int(__arg_string) {
                Some(__n) => Ok(__XlateArgValue::Int(__n)),
                None => Err(__invalid("int")),
            },
            Some("float") => match __xlate_arg_parse_float(__arg_string) {
                Some(__f) => Ok(__XlateArgValue::Float(__f)),
                None => Err(__invalid("float")),
            },
            Some("bool") => Ok(__XlateArgValue::Bool(!__arg_string.is_empty())),
            Some("Path") => Ok(__XlateArgValue::Path(__xlate_arg_normalize_path(
                __arg_string,
            ))),
            Some(__other) => Err(__invalid(__other)),
        }
    }
    fn check_value(
        &self,
        __action: &__XlateArgAction,
        __value: &__XlateArgValue,
    ) -> Result<(), __XlateArgError> {
        if let Some(__choices) = __action.effective_choices() {
            if !__choices.iter().any(|__c| __value.py_eq(__c)) {
                let __choice_strs: Vec<String> =
                    __choices.iter().map(|__c| __c.py_repr()).collect();
                return Err(__XlateArgError {
                    message: __action.argument_error(format!(
                        "invalid choice: {} (choose from {})",
                        __value.py_repr(),
                        __choice_strs.join(", ")
                    )),
                });
            }
        }
        Ok(())
    }
    fn get_values(
        &self,
        __action: &__XlateArgAction,
        __arg_strings: &[String],
    ) -> Result<__XlateArgValue, __XlateArgError> {
        let mut __arg_strings: Vec<String> = __arg_strings.to_vec();
        if __action.option_strings.is_empty()
            && !matches!(
                __action.nargs,
                __XlateNargs::Parser | __XlateNargs::Remainder
            )
        {
            if let Some(__i) = __arg_strings.iter().position(|__s| __s == "--") {
                __arg_strings.remove(__i);
            }
        }
        if __arg_strings.is_empty() && __action.nargs == __XlateNargs::Optional {
            let mut __value = if !__action.option_strings.is_empty() {
                __action.const_value.clone()
            } else {
                __action.default.clone()
            };
            if let __XlateArgValue::Str(__s) = &__value {
                __value = self.convert_value(__action, __s)?;
                self.check_value(__action, &__value)?;
            }
            return Ok(__value);
        }
        if __arg_strings.is_empty()
            && __action.nargs == __XlateNargs::ZeroOrMore
            && __action.option_strings.is_empty()
        {
            if !matches!(__action.default, __XlateArgValue::Null) {
                let __value = __action.default.clone();
                self.check_value(__action, &__value)?;
                return Ok(__value);
            }
            return Ok(__XlateArgValue::List(Vec::new()));
        }
        if __arg_strings.len() == 1
            && matches!(__action.nargs, __XlateNargs::One | __XlateNargs::Optional)
        {
            let __value = self.convert_value(__action, &__arg_strings[0])?;
            self.check_value(__action, &__value)?;
            return Ok(__value);
        }
        if __action.nargs == __XlateNargs::Remainder {
            let mut __values = Vec::new();
            for __s in &__arg_strings {
                __values.push(self.convert_value(__action, __s)?);
            }
            return Ok(__XlateArgValue::List(__values));
        }
        if __action.nargs == __XlateNargs::Parser {
            let mut __values = Vec::new();
            for __s in &__arg_strings {
                __values.push(self.convert_value(__action, __s)?);
            }
            if let Some(__first) = __values.first() {
                self.check_value(__action, __first)?;
            }
            return Ok(__XlateArgValue::List(__values));
        }
        if __action.nargs == __XlateNargs::Suppress {
            return Ok(__XlateArgValue::Suppress);
        }
        let mut __values = Vec::new();
        for __s in &__arg_strings {
            let __v = self.convert_value(__action, __s)?;
            self.check_value(__action, &__v)?;
            __values.push(__v);
        }
        Ok(__XlateArgValue::List(__values))
    }
    fn take_action(
        &self,
        __action_idx: usize,
        __namespace: &__XlateArgs,
        __arg_strings: &[String],
        __option_string: Option<&str>,
        __seen: &mut std::collections::HashSet<usize>,
    ) -> Result<(), __XlateArgError> {
        __seen.insert(__action_idx);
        let __action = self.inner.borrow().actions[__action_idx].clone();
        let __values = self.get_values(&__action, __arg_strings)?;
        if matches!(__values, __XlateArgValue::Suppress) {
            return Ok(());
        }
        let __dest = __action.dest.clone();
        let __set = |__v: __XlateArgValue| {
            if let Some(__d) = &__dest {
                __namespace.set_value(__d, __v);
            }
        };
        match __action.kind {
            __XlateActionKind::Store => __set(__values),
            __XlateActionKind::StoreConst
            | __XlateActionKind::StoreTrue
            | __XlateActionKind::StoreFalse => __set(__action.const_value.clone()),
            __XlateActionKind::BoolOptional => {
                if let Some(__opt) = __option_string {
                    if __action.option_strings.iter().any(|__o| __o == __opt) {
                        __set(__XlateArgValue::Bool(!__opt.starts_with("--no-")));
                    }
                }
            }
            __XlateActionKind::Append
            | __XlateActionKind::AppendConst
            | __XlateActionKind::Extend => {
                let __existing = match &__dest {
                    Some(__d) if __namespace.has_attr(__d) => __namespace.get_value(__d),
                    _ => __XlateArgValue::Null,
                };
                let mut __items = match __existing {
                    __XlateArgValue::Null => Vec::new(),
                    __XlateArgValue::List(__xs) => __xs,
                    __v => __xlate_raise(
                        "AttributeError",
                        format!("'{}' object has no attribute 'append'", __v.type_name()),
                    ),
                };
                match __action.kind {
                    __XlateActionKind::Append => __items.push(__values),
                    __XlateActionKind::AppendConst => __items.push(__action.const_value.clone()),
                    _ => {
                        if let __XlateArgValue::List(__xs) = __values {
                            __items.extend(__xs);
                        }
                    }
                }
                __set(__XlateArgValue::List(__items));
            }
            __XlateActionKind::Count => {
                let __existing = match &__dest {
                    Some(__d) if __namespace.has_attr(__d) => __namespace.get_value(__d),
                    _ => __XlateArgValue::Null,
                };
                let __count = match __existing {
                    __XlateArgValue::Null => 0,
                    __XlateArgValue::Int(__n) => __n,
                    __XlateArgValue::Bool(__b) => {
                        if __b {
                            1
                        } else {
                            0
                        }
                    }
                    __v => __xlate_raise(
                        "TypeError",
                        format!(
                            "unsupported operand type(s) for +: '{}' and 'int'",
                            __v.type_name()
                        ),
                    ),
                };
                __set(__XlateArgValue::Int(__count + 1));
            }
            __XlateActionKind::Help => {
                self.print_help();
                self.exit(0, None);
            }
            __XlateActionKind::Version => {
                if let Some(__version) = &__action.version {
                    let __text =
                        __xlate_arg_format_text(__version, &self.prog(), __xlate_arg_width(), 0);
                    print!("{}\n", __text.trim_end_matches('\n'));
                }
                self.exit(0, None);
            }
            __XlateActionKind::SubParsers => {
                let __values = match __values {
                    __XlateArgValue::List(__xs) => __xs,
                    _ => Vec::new(),
                };
                if __values.is_empty() {
                    return Ok(());
                }
                let __parser_name = __values[0].py_str();
                let __rest: Vec<String> = __values[1..].iter().map(|__v| __v.py_str()).collect();
                if let Some(__d) = &__dest {
                    __namespace.set_value(__d, __XlateArgValue::Str(__parser_name.clone()));
                }
                let __sub = __action.sub.clone().expect("subparsers action");
                let __parser = {
                    let __inner = __sub.borrow();
                    __inner
                        .name_map
                        .iter()
                        .find(|(__n, _)| __n == &__parser_name)
                        .map(|(_, __p)| __p.clone())
                };
                let __parser = match __parser {
                    Some(__p) => __p,
                    None => {
                        let __choices: Vec<String> = __sub
                            .borrow()
                            .name_map
                            .iter()
                            .map(|(__n, _)| __n.clone())
                            .collect();
                        return Err(__XlateArgError {
                            message: __action.argument_error(format!(
                                "unknown parser {} (choices: {})",
                                __xlate_arg_repr_str(&__parser_name),
                                __choices.join(", ")
                            )),
                        });
                    }
                };
                let (__sub_ns, __unrecognized) = __parser.parse_known_args(Some(__rest));
                for (__k, __v) in __sub_ns.snapshot() {
                    __namespace.set_value(&__k, __v);
                }
                if !__unrecognized.is_empty() {
                    let mut __existing = match __namespace
                        .attrs
                        .borrow()
                        .iter()
                        .find(|(__k, _)| __k == "_unrecognized_args")
                    {
                        Some((_, __XlateArgValue::List(__xs))) => __xs.clone(),
                        _ => Vec::new(),
                    };
                    for __u in __unrecognized {
                        __existing.push(__XlateArgValue::Str(__u));
                    }
                    __namespace.set_value("_unrecognized_args", __XlateArgValue::List(__existing));
                }
            }
        }
        Ok(())
    }
}
#[allow(dead_code)]
fn __xlate_arg_is_negative_number(__s: &str) -> bool {
    // ^-\d+$|^-\d*\.\d+$
    let __rest = match __s.strip_prefix('-') {
        Some(__r) => __r,
        None => return false,
    };
    if !__rest.is_empty() && __rest.chars().all(|__c| __c.is_ascii_digit()) {
        return true;
    }
    if let Some((__a, __b)) = __rest.split_once('.') {
        return __a.chars().all(|__c| __c.is_ascii_digit())
            && !__b.is_empty()
            && __b.chars().all(|__c| __c.is_ascii_digit());
    }
    false
}
#[allow(dead_code)]
impl __XlateArgParser {
    fn parse_known_inner(
        &self,
        __arg_strings: Vec<String>,
        __namespace: &__XlateArgs,
    ) -> Result<(__XlateArgs, Vec<String>), __XlateArgError> {
        let mut __option_indices: std::collections::HashMap<
            usize,
            (Option<usize>, String, Option<String>, Option<String>),
        > = std::collections::HashMap::new();
        let mut __pattern: Vec<char> = Vec::new();
        let mut __i = 0;
        while __i < __arg_strings.len() {
            let __arg = &__arg_strings[__i];
            if __arg == "--" {
                __pattern.push('-');
                for _ in __i + 1..__arg_strings.len() {
                    __pattern.push('A');
                }
                break;
            }
            match self.parse_optional(__arg) {
                None => __pattern.push('A'),
                Some(__tuple) => {
                    __option_indices.insert(__i, __tuple);
                    __pattern.push('O');
                }
            }
            __i += 1;
        }
        let mut __positionals: Vec<usize> = {
            let __inner = self.inner.borrow();
            __inner
                .actions
                .iter()
                .enumerate()
                .filter(|(_, __a)| __a.option_strings.is_empty())
                .map(|(__i, _)| __i)
                .collect()
        };
        let mut __seen: std::collections::HashSet<usize> = std::collections::HashSet::new();
        let mut __extras: Vec<String> = Vec::new();
        let __max_option_index: i64 = __option_indices
            .keys()
            .max()
            .map(|__i| *__i as i64)
            .unwrap_or(-1);
        let mut __start: usize = 0;
        while (__start as i64) <= __max_option_index {
            let __next_option = __option_indices
                .keys()
                .filter(|__i| **__i >= __start)
                .min()
                .copied()
                .expect("option index");
            if __start != __next_option {
                let __end = self.consume_positionals(
                    &mut __positionals,
                    __start,
                    &__arg_strings,
                    &__pattern,
                    __namespace,
                    &mut __seen,
                )?;
                if __end > __start {
                    __start = __end;
                    continue;
                } else {
                    __start = __end;
                }
            }
            if !__option_indices.contains_key(&__start) {
                for __s in &__arg_strings[__start..__next_option] {
                    __extras.push(__s.clone());
                }
                __start = __next_option;
            }
            __start = self.consume_optional(
                __start,
                &__arg_strings,
                &__pattern,
                &__option_indices,
                __namespace,
                &mut __seen,
                &mut __extras,
            )?;
        }
        let __stop = self.consume_positionals(
            &mut __positionals,
            __start,
            &__arg_strings,
            &__pattern,
            __namespace,
            &mut __seen,
        )?;
        for __s in &__arg_strings[__stop..] {
            __extras.push(__s.clone());
        }
        // Required check and string-default conversion, in action order.
        let __actions = self.inner.borrow().actions.clone();
        let mut __required: Vec<String> = Vec::new();
        for (__idx, __action) in __actions.iter().enumerate() {
            if !__seen.contains(&__idx) {
                if __action.required {
                    if let Some(__name) = __action.action_name() {
                        __required.push(__name);
                    }
                } else if let __XlateArgValue::Str(__default_str) = &__action.default {
                    if let Some(__dest) = &__action.dest {
                        if __namespace.has_attr(__dest)
                            && __namespace.get_value(__dest).py_eq(&__action.default)
                        {
                            let __converted = self.convert_value(__action, __default_str)?;
                            __namespace.set_value(__dest, __converted);
                        }
                    }
                }
            }
        }
        if !__required.is_empty() {
            self.error(format!(
                "the following arguments are required: {}",
                __required.join(", ")
            ));
        }
        Ok((__namespace.clone(), __extras))
    }
    fn consume_positionals(
        &self,
        __positionals: &mut Vec<usize>,
        __start: usize,
        __arg_strings: &[String],
        __pattern: &[char],
        __namespace: &__XlateArgs,
        __seen: &mut std::collections::HashSet<usize>,
    ) -> Result<usize, __XlateArgError> {
        let __selected = &__pattern[__start.min(__pattern.len())..];
        let mut __counts: Vec<usize> = Vec::new();
        for __i in (1..=__positionals.len()).rev() {
            let __actions: Vec<__XlateArgAction> = {
                let __inner = self.inner.borrow();
                __positionals[..__i]
                    .iter()
                    .map(|__idx| __inner.actions[*__idx].clone())
                    .collect()
            };
            let __refs: Vec<&__XlateArgAction> = __actions.iter().collect();
            if let Some(__lengths) = __xlate_arg_match_actions(&__refs, __selected) {
                __counts = __lengths;
                break;
            }
        }
        let mut __index = __start;
        let __taken: Vec<usize> = __positionals.iter().take(__counts.len()).copied().collect();
        for (__pos, __action_idx) in __taken.iter().enumerate() {
            let __count = __counts[__pos];
            let __args = &__arg_strings[__index..__index + __count];
            __index += __count;
            self.take_action(*__action_idx, __namespace, __args, None, __seen)?;
        }
        __positionals.drain(..__counts.len());
        Ok(__index)
    }
    fn consume_optional(
        &self,
        __start: usize,
        __arg_strings: &[String],
        __pattern: &[char],
        __option_indices: &std::collections::HashMap<
            usize,
            (Option<usize>, String, Option<String>, Option<String>),
        >,
        __namespace: &__XlateArgs,
        __seen: &mut std::collections::HashSet<usize>,
        __extras: &mut Vec<String>,
    ) -> Result<usize, __XlateArgError> {
        let (__action_idx, __option_string, __sep, __explicit) = __option_indices
            .get(&__start)
            .cloned()
            .expect("option tuple");
        let mut __action_idx = __action_idx;
        let mut __option_string = __option_string;
        let mut __sep = __sep;
        let mut __explicit = __explicit;
        let mut __tuples: Vec<(usize, Vec<String>, String)> = Vec::new();
        let __stop;
        loop {
            let __idx = match __action_idx {
                None => {
                    __extras.push(__arg_strings[__start].clone());
                    return Ok(__start + 1);
                }
                Some(__idx) => __idx,
            };
            let __action = self.inner.borrow().actions[__idx].clone();
            if let Some(__explicit_arg) = __explicit.clone() {
                let __arg_count = self.match_argument(&__action, &['A'])?;
                let __prefix_chars = self.inner.borrow().prefix_chars.clone();
                let __chars: Vec<char> = __prefix_chars.chars().collect();
                let __second = __option_string.chars().nth(1).unwrap_or('\0');
                if __arg_count == 0 && !__chars.contains(&__second) && !__explicit_arg.is_empty() {
                    let __first_explicit = __explicit_arg.chars().next().unwrap_or('\0');
                    if __sep.as_deref() == Some("=") || __chars.contains(&__first_explicit) {
                        return Err(__XlateArgError {
                            message: __action.argument_error(format!(
                                "ignored explicit argument {}",
                                __xlate_arg_repr_str(&__explicit_arg)
                            )),
                        });
                    }
                    __tuples.push((__idx, Vec::new(), __option_string.clone()));
                    let __char = __option_string.chars().next().unwrap_or('-');
                    let __new_option = format!("{}{}", __char, __first_explicit);
                    let __map = self.option_string_actions();
                    if let Some((_, __next_idx)) =
                        __map.iter().find(|(__k, _)| __k == &__new_option)
                    {
                        __action_idx = Some(*__next_idx);
                        let __rest: String = __explicit_arg.chars().skip(1).collect();
                        __option_string = __new_option;
                        if __rest.is_empty() {
                            __sep = None;
                            __explicit = None;
                        } else if __rest.starts_with('=') {
                            __sep = Some("=".to_string());
                            __explicit = Some(__rest[1..].to_string());
                        } else {
                            __sep = Some(String::new());
                            __explicit = Some(__rest);
                        }
                    } else {
                        __extras.push(format!("{}{}", __char, __explicit_arg));
                        __stop = __start + 1;
                        break;
                    }
                } else if __arg_count == 1 {
                    __stop = __start + 1;
                    __tuples.push((__idx, vec![__explicit_arg], __option_string.clone()));
                    break;
                } else {
                    return Err(__XlateArgError {
                        message: __action.argument_error(format!(
                            "ignored explicit argument {}",
                            __xlate_arg_repr_str(&__explicit_arg)
                        )),
                    });
                }
            } else {
                let __sel_start = __start + 1;
                let __selected = &__pattern[__sel_start.min(__pattern.len())..];
                let __arg_count = self.match_argument(&__action, __selected)?;
                __stop = __sel_start + __arg_count;
                let __args = __arg_strings[__sel_start..__stop].to_vec();
                __tuples.push((__idx, __args, __option_string.clone()));
                break;
            }
        }
        for (__idx, __args, __opt) in &__tuples {
            self.take_action(*__idx, __namespace, __args, Some(__opt), __seen)?;
        }
        Ok(__stop)
    }
}
// ----- help formatting (HelpFormatter) -----
#[allow(dead_code)]
fn __xlate_arg_width() -> usize {
    let __columns = match std::env::var("COLUMNS") {
        Ok(__v) => match __v.trim().parse::<i64>() {
            Ok(__n) if __n > 0 => __n as usize,
            _ => 80,
        },
        Err(_) => 80,
    };
    __columns.saturating_sub(2)
}
#[allow(dead_code)]
fn __xlate_arg_collapse_ws(__text: &str) -> String {
    let mut __out = String::new();
    let mut __in_ws = false;
    for __c in __text.chars() {
        if __c.is_whitespace() {
            if !__in_ws {
                __out.push(' ');
                __in_ws = true;
            }
        } else {
            __out.push(__c);
            __in_ws = false;
        }
    }
    __out.trim().to_string()
}
// textwrap.wrap equivalent for the whitespace-collapsed text argparse
// feeds it (break_long_words and break_on_hyphens enabled).
#[allow(dead_code)]
fn __xlate_arg_wrap(__text: &str, __width: usize) -> Vec<String> {
    let __width = __width.max(1);
    // Split into chunks: words, trailing spaces kept with the word,
    // and breaks after hyphens inside words (textwrap chunk regex).
    let mut __chunks: Vec<String> = Vec::new();
    for __word in __text.split(' ') {
        if __word.is_empty() {
            continue;
        }
        let mut __cur = String::new();
        let __chars: Vec<char> = __word.chars().collect();
        for (__i, __c) in __chars.iter().enumerate() {
            __cur.push(*__c);
            if *__c == '-' && __i + 1 < __chars.len() && __chars[__i + 1].is_alphanumeric() {
                __chunks.push(std::mem::take(&mut __cur));
            }
        }
        if !__cur.is_empty() {
            __chunks.push(__cur);
        }
        __chunks.push(" ".to_string());
    }
    if __chunks.last().is_some_and(|__c| __c == " ") {
        __chunks.pop();
    }
    let mut __lines: Vec<String> = Vec::new();
    let mut __cur_line: Vec<String> = Vec::new();
    let mut __cur_len = 0usize;
    let mut __idx = 0;
    while __idx < __chunks.len() {
        let __chunk = __chunks[__idx].clone();
        let __chunk_len = __chunk.chars().count();
        if __cur_len + __chunk_len <= __width {
            __cur_line.push(__chunk);
            __cur_len += __chunk_len;
            __idx += 1;
            continue;
        }
        // Chunk does not fit.
        if __chunk == " " {
            // Whitespace at a break is dropped (drop_whitespace).
            __idx += 1;
            if !__cur_line.is_empty() {
                __lines.push(__cur_line.concat().trim_end().to_string());
                __cur_line = Vec::new();
                __cur_len = 0;
            }
            continue;
        }
        if __cur_len >= __width {
            __lines.push(__cur_line.concat().trim_end().to_string());
            __cur_line = Vec::new();
            __cur_len = 0;
            continue;
        }
        // Break a long chunk to fill the line.
        let __space_left = __width - __cur_len;
        if __space_left > 0 && __chunk_len > __space_left {
            let __head: String = __chunk.chars().take(__space_left).collect();
            let __tail: String = __chunk.chars().skip(__space_left).collect();
            __cur_line.push(__head);
            __lines.push(__cur_line.concat().trim_end().to_string());
            __cur_line = Vec::new();
            __cur_len = 0;
            __chunks[__idx] = __tail;
            continue;
        }
        if !__cur_line.is_empty() {
            __lines.push(__cur_line.concat().trim_end().to_string());
            __cur_line = Vec::new();
            __cur_len = 0;
            continue;
        }
        __cur_line.push(__chunk);
        __cur_len += __chunk_len;
        __idx += 1;
    }
    if !__cur_line.is_empty() {
        let __line = __cur_line.concat().trim_end().to_string();
        if !__line.is_empty() {
            __lines.push(__line);
        }
    }
    __lines
}
#[allow(dead_code)]
fn __xlate_arg_fill_text(__text: &str, __width: usize, __indent: usize) -> String {
    let __collapsed = __xlate_arg_collapse_ws(__text);
    let __lines = __xlate_arg_wrap(&__collapsed, __width.saturating_sub(__indent).max(1));
    let __pad = " ".repeat(__indent);
    __lines
        .iter()
        .map(|__l| format!("{}{}", __pad, __l))
        .collect::<Vec<_>>()
        .join("\n")
}
#[allow(dead_code)]
fn __xlate_arg_format_text(__text: &str, __prog: &str, __width: usize, __indent: usize) -> String {
    let mut __text = __text.to_string();
    if __text.contains("%(prog)") {
        __text = __xlate_arg_percent_format(&__text, &[("prog", __prog.to_string())]);
    }
    let __text_width = (__width.saturating_sub(__indent)).max(11);
    format!(
        "{}\n\n",
        __xlate_arg_fill_text(&__text, __text_width, __indent)
    )
}
#[allow(dead_code)]
fn __xlate_arg_percent_format(__text: &str, __params: &[(&str, String)]) -> String {
    let mut __out = String::new();
    let __chars: Vec<char> = __text.chars().collect();
    let mut __i = 0;
    while __i < __chars.len() {
        if __chars[__i] == '%' && __i + 1 < __chars.len() {
            if __chars[__i + 1] == '%' {
                __out.push('%');
                __i += 2;
                continue;
            }
            if __chars[__i + 1] == '(' {
                if let Some(__close) = __chars[__i + 2..].iter().position(|__c| *__c == ')') {
                    let __key: String = __chars[__i + 2..__i + 2 + __close].iter().collect();
                    let __after = __i + 2 + __close + 1;
                    // Optional flags/width then conversion char.
                    let mut __j = __after;
                    while __j < __chars.len()
                        && (__chars[__j].is_ascii_digit() || "#0- +".contains(__chars[__j]))
                    {
                        __j += 1;
                    }
                    if __j < __chars.len() && "srdifgGeExXo".contains(__chars[__j]) {
                        let __conv = __chars[__j];
                        if let Some((_, __value)) = __params.iter().find(|(__k, _)| *__k == __key) {
                            if __conv == 'r' {
                                __out.push_str(&__xlate_arg_repr_str(__value));
                            } else {
                                __out.push_str(__value);
                            }
                            __i = __j + 1;
                            continue;
                        }
                    }
                }
            }
        }
        __out.push(__chars[__i]);
        __i += 1;
    }
    __out
}
#[allow(dead_code)]
fn __xlate_arg_metavar(__action: &__XlateArgAction, __default_metavar: &str) -> __XlateMetavar {
    if !__action.metavar_suppress {
        if let Some(__m) = &__action.metavar {
            return __m.clone();
        }
    } else {
        return __XlateMetavar::Single("==SUPPRESS==".to_string());
    }
    if let Some(__choices) = __action.effective_choices() {
        let __strs: Vec<String> = __choices.iter().map(|__c| __c.py_str()).collect();
        return __XlateMetavar::Single(format!("{{{}}}", __strs.join(",")));
    }
    __XlateMetavar::Single(__default_metavar.to_string())
}
#[allow(dead_code)]
fn __xlate_arg_format_args(__action: &__XlateArgAction, __default_metavar: &str) -> String {
    let __metavar = __xlate_arg_metavar(__action, __default_metavar);
    let __one = |__m: &__XlateMetavar| -> String {
        match __m {
            __XlateMetavar::Single(__s) => __s.clone(),
            __XlateMetavar::Tuple(__tuple) => {
                if __tuple.len() == 1 {
                    __tuple[0].clone()
                } else {
                    __tuple.join(" ")
                }
            }
        }
    };
    match &__action.nargs {
        __XlateNargs::One => __one(&__metavar),
        __XlateNargs::Optional => format!("[{}]", __one(&__metavar)),
        __XlateNargs::ZeroOrMore => match &__metavar {
            __XlateMetavar::Tuple(__tuple) if __tuple.len() == 2 => {
                format!("[{} [{} ...]]", __tuple[0], __tuple[1])
            }
            _ => format!("[{} ...]", __one(&__metavar)),
        },
        __XlateNargs::OneOrMore => match &__metavar {
            __XlateMetavar::Tuple(__tuple) if __tuple.len() == 2 => {
                format!("{} [{} ...]", __tuple[0], __tuple[1])
            }
            _ => {
                let __m = __one(&__metavar);
                format!("{} [{} ...]", __m, __m)
            }
        },
        __XlateNargs::Remainder => "...".to_string(),
        __XlateNargs::Parser => format!("{} ...", __one(&__metavar)),
        __XlateNargs::Suppress => String::new(),
        __XlateNargs::Count(__n) => {
            if *__n <= 0 {
                String::new()
            } else {
                match &__metavar {
                    __XlateMetavar::Tuple(__tuple) => __tuple.join(" "),
                    __XlateMetavar::Single(__s) => vec![__s.clone(); *__n as usize].join(" "),
                }
            }
        }
    }
}
#[allow(dead_code)]
fn __xlate_arg_default_metavar_optional(__action: &__XlateArgAction) -> String {
    __action.dest.clone().unwrap_or_default().to_uppercase()
}
#[allow(dead_code)]
fn __xlate_arg_default_metavar_positional(__action: &__XlateArgAction) -> String {
    __action.dest.clone().unwrap_or_default()
}
#[allow(dead_code)]
fn __xlate_arg_format_actions_usage(__actions: &[&__XlateArgAction]) -> String {
    let mut __parts: Vec<String> = Vec::new();
    for __action in __actions {
        if __action.help_suppress {
            continue;
        }
        if __action.option_strings.is_empty() {
            let __default = __xlate_arg_default_metavar_positional(__action);
            __parts.push(__xlate_arg_format_args(__action, &__default));
        } else {
            let __part = if __action.nargs == __XlateNargs::Count(0) {
                if __action.kind == __XlateActionKind::BoolOptional {
                    __action.option_strings.join(" | ")
                } else {
                    __action.option_strings[0].clone()
                }
            } else {
                let __default = __xlate_arg_default_metavar_optional(__action);
                let __args_string = __xlate_arg_format_args(__action, &__default);
                format!("{} {}", __action.option_strings[0], __args_string)
            };
            if __action.required {
                __parts.push(__part);
            } else {
                __parts.push(format!("[{}]", __part));
            }
        }
    }
    __parts.join(" ")
}
#[allow(dead_code)]
fn __xlate_arg_usage_parts(__usage: &str) -> Vec<String> {
    // re.findall(r'\(.*?\)+(?=\s|$)|$$.*?$$+(?=\s|$)|\S+', usage)
    let __chars: Vec<char> = __usage.chars().collect();
    let mut __parts = Vec::new();
    let mut __i = 0;
    while __i < __chars.len() {
        if __chars[__i].is_whitespace() {
            __i += 1;
            continue;
        }
        let __open = __chars[__i];
        if __open == '(' || __open == '[' {
            let __close = if __open == '(' { ')' } else { ']' };
            let mut __found: Option<usize> = None;
            let mut __j = __i + 1;
            while __j < __chars.len() {
                if __chars[__j] == __close {
                    let mut __k = __j;
                    while __k < __chars.len() && __chars[__k] == __close {
                        __k += 1;
                    }
                    if __k >= __chars.len() || __chars[__k].is_whitespace() {
                        __found = Some(__k);
                        break;
                    }
                    __j = __k;
                } else {
                    __j += 1;
                }
            }
            if let Some(__end) = __found {
                __parts.push(__chars[__i..__end].iter().collect());
                __i = __end;
                continue;
            }
        }
        let mut __j = __i;
        while __j < __chars.len() && !__chars[__j].is_whitespace() {
            __j += 1;
        }
        __parts.push(__chars[__i..__j].iter().collect());
        __i = __j;
    }
    __parts
}
#[allow(dead_code)]
impl __XlateArgParser {
    fn format_usage(&self) -> String {
        __xlate_arg_collapse_long_breaks(&self.format_usage_raw_inner(false))
    }
    fn format_usage_subset(&self, __positionals_only: bool) -> String {
        __xlate_arg_collapse_long_breaks(&self.format_usage_raw_inner(__positionals_only))
    }
    // Raw "usage: ...\n\n" item as the formatter builds it;
    // positionals_only mirrors add_subparsers' prog-prefix computation.
    fn format_usage_raw_inner(&self, __positionals_only: bool) -> String {
        let __width = __xlate_arg_width();
        let __inner = self.inner.borrow();
        if __inner.usage_suppress {
            return String::new();
        }
        let __prefix = if __positionals_only { "" } else { "usage: " };
        let __usage = if let Some(__custom) = &__inner.usage {
            __xlate_arg_percent_format(__custom, &[("prog", __inner.prog.clone())])
        } else {
            let __actions: Vec<&__XlateArgAction> = if __positionals_only {
                __inner
                    .actions
                    .iter()
                    .filter(|__a| __a.option_strings.is_empty())
                    .collect()
            } else {
                __inner.actions.iter().collect()
            };
            if __actions.is_empty() {
                __inner.prog.clone()
            } else {
                let __optionals: Vec<&__XlateArgAction> = __actions
                    .iter()
                    .filter(|__a| !__a.option_strings.is_empty())
                    .copied()
                    .collect();
                let __positionals: Vec<&__XlateArgAction> = __actions
                    .iter()
                    .filter(|__a| __a.option_strings.is_empty())
                    .copied()
                    .collect();
                let mut __all = __optionals.clone();
                __all.extend(__positionals.iter().copied());
                let __action_usage = __xlate_arg_format_actions_usage(&__all);
                let __prog = __inner.prog.clone();
                let mut __usage = if __action_usage.is_empty() {
                    __prog.clone()
                } else {
                    format!("{} {}", __prog, __action_usage)
                };
                let __text_width = __width;
                if __prefix.chars().count() + __usage.chars().count() > __text_width {
                    let __opt_usage = __xlate_arg_format_actions_usage(&__optionals);
                    let __pos_usage = __xlate_arg_format_actions_usage(&__positionals);
                    let __opt_parts = __xlate_arg_usage_parts(&__opt_usage);
                    let __pos_parts = __xlate_arg_usage_parts(&__pos_usage);
                    fn __get_lines(
                        __parts: &[String],
                        __indent: &str,
                        __prefix: Option<&str>,
                        __text_width: usize,
                    ) -> Vec<String> {
                        let mut __lines: Vec<String> = Vec::new();
                        let mut __line: Vec<String> = Vec::new();
                        let __indent_len = __indent.chars().count();
                        let mut __line_len: i64 = match __prefix {
                            Some(__p) => __p.chars().count() as i64 - 1,
                            None => __indent_len as i64 - 1,
                        };
                        for __part in __parts {
                            let __part_len = __part.chars().count() as i64;
                            if __line_len + 1 + __part_len > __text_width as i64
                                && !__line.is_empty()
                            {
                                __lines.push(format!("{}{}", __indent, __line.join(" ")));
                                __line = Vec::new();
                                __line_len = __indent_len as i64 - 1;
                            }
                            __line.push(__part.clone());
                            __line_len += __part_len + 1;
                        }
                        if !__line.is_empty() {
                            __lines.push(format!("{}{}", __indent, __line.join(" ")));
                        }
                        if __prefix.is_some() && !__lines.is_empty() {
                            __lines[0] = __lines[0].chars().skip(__indent_len).collect();
                        }
                        __lines
                    }
                    let __lines: Vec<String> =
                        if (__prefix.chars().count() + __prog.chars().count()) as f64
                            <= 0.75 * __text_width as f64
                        {
                            let __indent =
                                " ".repeat(__prefix.chars().count() + __prog.chars().count() + 1);
                            if !__opt_parts.is_empty() {
                                let mut __first = vec![__prog.clone()];
                                __first.extend(__opt_parts.iter().cloned());
                                let mut __lines =
                                    __get_lines(&__first, &__indent, Some(__prefix), __text_width);
                                __lines.extend(__get_lines(
                                    &__pos_parts,
                                    &__indent,
                                    None,
                                    __text_width,
                                ));
                                __lines
                            } else if !__pos_parts.is_empty() {
                                let mut __first = vec![__prog.clone()];
                                __first.extend(__pos_parts.iter().cloned());
                                __get_lines(&__first, &__indent, Some(__prefix), __text_width)
                            } else {
                                vec![__prog.clone()]
                            }
                        } else {
                            let __indent = " ".repeat(__prefix.chars().count());
                            let mut __parts = __opt_parts.clone();
                            __parts.extend(__pos_parts.iter().cloned());
                            let mut __lines = __get_lines(&__parts, &__indent, None, __text_width);
                            if __lines.len() > 1 {
                                __lines = __get_lines(&__opt_parts, &__indent, None, __text_width);
                                __lines.extend(__get_lines(
                                    &__pos_parts,
                                    &__indent,
                                    None,
                                    __text_width,
                                ));
                            }
                            let mut __all_lines = vec![__prog.clone()];
                            __all_lines.extend(__lines);
                            __all_lines
                        };
                    __usage = __lines.join("\n");
                }
                __usage
            }
        };
        format!("{}{}\n\n", __prefix, __usage)
    }
    fn format_help(&self) -> String {
        let __width = __xlate_arg_width();
        let mut __parts: Vec<String> = Vec::new();
        // usage (raw, before format_help post-processing)
        {
            let __inner = self.inner.borrow();
            if !__inner.usage_suppress {
                drop(__inner);
                __parts.push(self.format_usage_raw_inner(false));
            }
        }
        let (__description, __description_suppress, __epilog, __epilog_suppress, __prog) = {
            let __inner = self.inner.borrow();
            (
                __inner.description.clone(),
                __inner.description_suppress,
                __inner.epilog.clone(),
                __inner.epilog_suppress,
                __inner.prog.clone(),
            )
        };
        if !__description_suppress {
            if let Some(__desc) = &__description {
                __parts.push(__xlate_arg_format_text(__desc, &__prog, __width, 0));
            }
        }
        // Action max length across all groups (formatter state).
        let __action_max_length = {
            let __inner = self.inner.borrow();
            let mut __max = 0usize;
            for __group in &__inner.groups {
                for __idx in &__group.action_idx {
                    let __action = &__inner.actions[*__idx];
                    if __action.help_suppress {
                        continue;
                    }
                    let mut __invocations = vec![__xlate_arg_invocation(__action)];
                    for __sub in __xlate_arg_subactions(__action) {
                        __invocations.push(__sub.0);
                    }
                    let __inv_len = __invocations
                        .iter()
                        .map(|__s| __s.chars().count())
                        .max()
                        .unwrap_or(0);
                    __max = __max.max(__inv_len + 2);
                }
            }
            __max
        };
        let __groups_snapshot: Vec<(String, Option<String>, Vec<usize>)> = {
            let __inner = self.inner.borrow();
            __inner
                .groups
                .iter()
                .map(|__g| {
                    (
                        __g.title.clone(),
                        __g.description.clone(),
                        __g.action_idx.clone(),
                    )
                })
                .collect()
        };
        for (__title, __group_desc, __action_idx) in &__groups_snapshot {
            let mut __item_help = String::new();
            if let Some(__desc) = __group_desc {
                __item_help.push_str(&__xlate_arg_format_text(__desc, &__prog, __width, 2));
            }
            for __idx in __action_idx {
                let __action = self.inner.borrow().actions[*__idx].clone();
                if __action.help_suppress {
                    continue;
                }
                __item_help.push_str(&__xlate_arg_format_action(
                    &__action,
                    2,
                    __action_max_length,
                    __width,
                    &__prog,
                ));
            }
            if __item_help.is_empty() {
                continue;
            }
            __parts.push(format!("\n{}:\n{}\n", __title, __item_help));
        }
        if !__epilog_suppress {
            if let Some(__epi) = &__epilog {
                __parts.push(__xlate_arg_format_text(__epi, &__prog, __width, 0));
            }
        }
        let __help = __parts.concat();
        __xlate_arg_collapse_long_breaks(&__help)
    }
}
#[allow(dead_code)]
fn __xlate_arg_collapse_long_breaks(__help: &str) -> String {
    if __help.is_empty() {
        return String::new();
    }
    let mut __out = String::new();
    let mut __run = 0;
    for __c in __help.chars() {
        if __c == '\n' {
            __run += 1;
            if __run <= 2 {
                __out.push(__c);
            }
        } else {
            __run = 0;
            __out.push(__c);
        }
    }
    let __trimmed = __out.trim_matches('\n');
    if __trimmed.is_empty() {
        String::new()
    } else {
        format!("{}\n", __trimmed)
    }
}
#[allow(dead_code)]
fn __xlate_arg_subactions(__action: &__XlateArgAction) -> Vec<(String, Option<String>)> {
    // (invocation, help) for subparser choices pseudo-actions.
    if __action.kind != __XlateActionKind::SubParsers {
        return Vec::new();
    }
    match &__action.sub {
        Some(__sub) => __sub
            .borrow()
            .choices_actions
            .iter()
            .map(|__ca| {
                let __metavar = if __ca.aliases.is_empty() {
                    __ca.name.clone()
                } else {
                    format!("{} ({})", __ca.name, __ca.aliases.join(", "))
                };
                (__metavar, __ca.help.clone())
            })
            .collect(),
        None => Vec::new(),
    }
}
#[allow(dead_code)]
fn __xlate_arg_invocation(__action: &__XlateArgAction) -> String {
    if __action.option_strings.is_empty() {
        let __default = __xlate_arg_default_metavar_positional(__action);
        let __metavar = __xlate_arg_metavar(__action, &__default);
        return match __metavar {
            __XlateMetavar::Single(__s) => __s,
            __XlateMetavar::Tuple(__tuple) => {
                if __tuple.len() == 1 {
                    __tuple[0].clone()
                } else {
                    __xlate_raise(
                        "ValueError",
                        "too many values to unpack (expected 1)".to_string(),
                    )
                }
            }
        };
    }
    if __action.nargs == __XlateNargs::Count(0) {
        return __action.option_strings.join(", ");
    }
    let __default = __xlate_arg_default_metavar_optional(__action);
    let __args_string = __xlate_arg_format_args(__action, &__default);
    __action
        .option_strings
        .iter()
        .map(|__opt| format!("{} {}", __opt, __args_string))
        .collect::<Vec<_>>()
        .join(", ")
}
#[allow(dead_code)]
fn __xlate_arg_expand_help(__action: &__XlateArgAction, __prog: &str) -> String {
    let __help = __action.help.clone().unwrap_or_default();
    if !__help.contains('%') {
        return __help;
    }
    let __choices = match __action.effective_choices() {
        Some(__cs) => __cs
            .iter()
            .map(|__c| __c.py_str())
            .collect::<Vec<_>>()
            .join(", "),
        None => "None".to_string(),
    };
    let __metavar = match &__action.metavar {
        Some(__XlateMetavar::Single(__s)) => __s.clone(),
        Some(__XlateMetavar::Tuple(__t)) => format!(
            "({})",
            __t.iter()
                .map(|__s| __xlate_arg_repr_str(__s))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        None => "None".to_string(),
    };
    let __params: Vec<(&str, String)> = vec![
        ("prog", __prog.to_string()),
        (
            "dest",
            __action
                .dest
                .clone()
                .unwrap_or_else(|| "==SUPPRESS==".to_string()),
        ),
        ("default", __action.default.py_str()),
        ("choices", __choices),
        ("metavar", __metavar),
        (
            "required",
            if __action.required {
                "True".to_string()
            } else {
                "False".to_string()
            },
        ),
        (
            "type",
            __action
                .type_name
                .clone()
                .unwrap_or_else(|| "None".to_string()),
        ),
        (
            "nargs",
            match &__action.nargs {
                __XlateNargs::One => "None".to_string(),
                __XlateNargs::Optional => "?".to_string(),
                __XlateNargs::ZeroOrMore => "*".to_string(),
                __XlateNargs::OneOrMore => "+".to_string(),
                __XlateNargs::Parser => "A...".to_string(),
                __XlateNargs::Remainder => "...".to_string(),
                __XlateNargs::Suppress => "==SUPPRESS==".to_string(),
                __XlateNargs::Count(__n) => __n.to_string(),
            },
        ),
        ("const", __action.const_value.py_str()),
        ("help", __help.clone()),
    ];
    __xlate_arg_percent_format(&__help, &__params)
}
#[allow(dead_code)]
fn __xlate_arg_format_action(
    __action: &__XlateArgAction,
    __indent: usize,
    __action_max_length: usize,
    __width: usize,
    __prog: &str,
) -> String {
    let __max_help_position = 24usize.min((__width.saturating_sub(20)).max(4));
    let __help_position = (__action_max_length + 2).min(__max_help_position);
    let __help_width = (__width.saturating_sub(__help_position)).max(11);
    let __action_width = __help_position.saturating_sub(__indent + 2);
    let __header = __xlate_arg_invocation(__action);
    let mut __parts: Vec<String> = Vec::new();
    let mut __indent_first = 0usize;
    if __action.help.is_none() || __action.help.as_deref() == Some("") {
        // `if not action.help` in CPython (None or empty string).
        if __action.help.as_deref().is_none_or(|__h| __h.is_empty()) {
            __parts.push(format!("{}{}\n", " ".repeat(__indent), __header));
        }
    } else if __header.chars().count() <= __action_width {
        __parts.push(format!(
            "{}{:<width$}  ",
            " ".repeat(__indent),
            __header,
            width = __action_width
        ));
        __indent_first = 0;
    } else {
        __parts.push(format!("{}{}\n", " ".repeat(__indent), __header));
        __indent_first = __help_position;
    }
    if let Some(__help) = &__action.help {
        if !__help.trim().is_empty() {
            let __help_text = __xlate_arg_expand_help(__action, __prog);
            if !__help_text.is_empty() {
                let __collapsed = __xlate_arg_collapse_ws(&__help_text);
                let __lines = __xlate_arg_wrap(&__collapsed, __help_width);
                if let Some(__first) = __lines.first() {
                    __parts.push(format!("{}{}\n", " ".repeat(__indent_first), __first));
                    for __line in &__lines[1..] {
                        __parts.push(format!("{}{}\n", " ".repeat(__help_position), __line));
                    }
                }
            }
        } else if !__parts.last().is_some_and(|__p| __p.ends_with('\n')) {
            __parts.push("\n".to_string());
        }
    }
    for (__sub_invocation, __sub_help) in __xlate_arg_subactions(__action) {
        let __sub_action = __XlateArgAction {
            option_strings: Vec::new(),
            dest: Some(__sub_invocation.clone()),
            nargs: __XlateNargs::One,
            const_value: __XlateArgValue::Null,
            default: __XlateArgValue::Null,
            type_name: None,
            choices: None,
            required: false,
            help: __sub_help,
            help_suppress: false,
            metavar: Some(__XlateMetavar::Single(__sub_invocation)),
            metavar_suppress: false,
            kind: __XlateActionKind::Store,
            version: None,
            sub: None,
        };
        __parts.push(__xlate_arg_format_action(
            &__sub_action,
            __indent + 2,
            __action_max_length,
            __width,
            __prog,
        ));
    }
    __parts.concat()
}

#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlatePyVal {
    Null,
    Bool(bool),
    Int(i128),
    Float(f64),
    Str(String),
    Bytes(Vec<u8>),
    List(Vec<__XlatePyVal>),
    Tuple(Vec<__XlatePyVal>),
    Set(Vec<__XlatePyVal>),
    Dict(Vec<(__XlatePyVal, __XlatePyVal)>),
    Path(String),
    Repr(String, String),
    // Modelled object value (batch27): repr, Python type name,
    // attribute fields, and base type names for isinstance.
    // Attribute reads on a value recovered from a mock call
    // (kwargs["embed"].description) resolve against the fields
    // captured when the argument was recorded.
    Object(String, String, Vec<(String, __XlatePyVal)>, Vec<String>),
}
#[allow(dead_code)]
enum __XlateCleanup {
    Named(String),
    Closure(Box<dyn FnOnce()>),
}
#[allow(dead_code)]
struct __XlateTestCase {
    cleanups: Vec<__XlateCleanup>,
    sub_failures: Vec<(String, String, String)>,
    long_message: bool,
    max_diff: Option<i64>,
    test_id: String,
}
impl __XlateTestCase {
    fn new() -> Self {
        Self {
            cleanups: Vec::new(),
            sub_failures: Vec::new(),
            long_message: true,
            max_diff: None,
            test_id: String::new(),
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateRaisedExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateRaisedExc {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.msg)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateExcContext {
    exception: __XlateRaisedExc,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogRecord {
    levelno: i64,
    levelname: String,
    name: String,
    msg: String,
}
impl __XlateLogRecord {
    fn get_message(&self) -> String {
        self.msg.clone()
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateLogsContext {
    output: Vec<String>,
    records: Vec<__XlateLogRecord>,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarning {
    message: String,
    category: String,
}
impl std::fmt::Display for __XlateWarning {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateWarnContext {
    warning: __XlateWarning,
    filename: String,
    lineno: i64,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestSummary {
    success: bool,
    tests_run: i64,
    failures: i64,
    errors: i64,
    skipped: i64,
}
impl __XlateTestSummary {
    fn was_successful(&self) -> bool {
        self.success
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestProgram {
    result: __XlateTestSummary,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateTestOpts {
    verbosity: i64,
    failfast: bool,
    buffer: bool,
    names: Vec<String>,
    patterns: Vec<String>,
}
fn __xlate_py_float_repr(__v: f64) -> String {
    if __v.is_nan() {
        return "nan".to_string();
    }
    if __v.is_infinite() {
        return if __v < 0.0 {
            "-inf".to_string()
        } else {
            "inf".to_string()
        };
    }
    if __v == 0.0 {
        return if __v.is_sign_negative() {
            "-0.0".to_string()
        } else {
            "0.0".to_string()
        };
    }
    let __a = __v.abs();
    if __a >= 1e16 || __a < 1e-4 {
        let __s = format!("{:e}", __v);
        if let Some((__m, __e)) = __s.split_once('e') {
            let __exp: i64 = __e.parse().unwrap_or(0);
            let __mant = if __m.contains('.') {
                __m.to_string()
            } else {
                format!("{}.0", __m)
            };
            return format!(
                "{}e{}{:02}",
                __mant,
                if __exp < 0 { "-" } else { "+" },
                __exp.abs()
            );
        }
        return __s;
    }
    let __s = format!("{}", __v);
    if __s.contains('.') || __s.contains('e') {
        __s
    } else {
        format!("{}.0", __s)
    }
}
fn __xlate_py_str_repr(__s: &str) -> String {
    let __quote = if __s.contains('\'') && !__s.contains('"') {
        '"'
    } else {
        '\''
    };
    let mut __out = String::new();
    __out.push(__quote);
    for __c in __s.chars() {
        match __c {
            '\\' => __out.push_str("\\\\"),
            '\n' => __out.push_str("\\n"),
            '\r' => __out.push_str("\\r"),
            '\t' => __out.push_str("\\t"),
            __c if __c == __quote => {
                __out.push('\\');
                __out.push(__c);
            }
            __c if (__c as u32) < 0x20 || (__c as u32) == 0x7f => {
                __out.push_str(&format!("\\x{:02x}", __c as u32));
            }
            __c => __out.push(__c),
        }
    }
    __out.push(__quote);
    __out
}
fn __xlate_py_bytes_repr(__b: &[u8]) -> String {
    let mut __out = String::from("b'");
    for &__byte in __b {
        match __byte {
            b'\\' => __out.push_str("\\\\"),
            b'\'' => __out.push_str("\\'"),
            b'\n' => __out.push_str("\\n"),
            b'\r' => __out.push_str("\\r"),
            b'\t' => __out.push_str("\\t"),
            0x20..=0x7e => __out.push(__byte as char),
            _ => __out.push_str(&format!("\\x{:02x}", __byte)),
        }
    }
    __out.push('\'');
    __out
}
fn __xlate_py_repr(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "None".to_string(),
        __XlatePyVal::Bool(__b) => {
            if *__b {
                "True".to_string()
            } else {
                "False".to_string()
            }
        }
        __XlatePyVal::Int(__n) => format!("{}", __n),
        __XlatePyVal::Float(__f) => __xlate_py_float_repr(*__f),
        __XlatePyVal::Str(__s) => __xlate_py_str_repr(__s),
        __XlatePyVal::Bytes(__b) => __xlate_py_bytes_repr(__b),
        __XlatePyVal::List(__xs) => format!(
            "[{}]",
            __xs.iter()
                .map(__xlate_py_repr)
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Tuple(__xs) => {
            if __xs.len() == 1 {
                format!("({},)", __xlate_py_repr(&__xs[0]))
            } else {
                format!(
                    "({})",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Set(__xs) => {
            if __xs.is_empty() {
                "set()".to_string()
            } else {
                format!(
                    "{{{}}}",
                    __xs.iter()
                        .map(__xlate_py_repr)
                        .collect::<Vec<_>>()
                        .join(", ")
                )
            }
        }
        __XlatePyVal::Dict(__pairs) => format!(
            "{{{}}}",
            __pairs
                .iter()
                .map(|(__k, __val)| format!("{}: {}", __xlate_py_repr(__k), __xlate_py_repr(__val)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        __XlatePyVal::Path(__p) => format!("PosixPath({})", __xlate_py_str_repr(__p)),
        __XlatePyVal::Repr(__r, _) => __r.clone(),
        __XlatePyVal::Object(__r, _, _, _) => __r.clone(),
    }
}
fn __xlate_py_str(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Str(__s) => __s.clone(),
        __XlatePyVal::Path(__p) => __p.clone(),
        _ => __xlate_py_repr(__v),
    }
}
fn __xlate_py_type_name(__v: &__XlatePyVal) -> String {
    match __v {
        __XlatePyVal::Null => "NoneType".to_string(),
        __XlatePyVal::Bool(_) => "bool".to_string(),
        __XlatePyVal::Int(_) => "int".to_string(),
        __XlatePyVal::Float(_) => "float".to_string(),
        __XlatePyVal::Str(_) => "str".to_string(),
        __XlatePyVal::Bytes(_) => "bytes".to_string(),
        __XlatePyVal::List(_) => "list".to_string(),
        __XlatePyVal::Tuple(_) => "tuple".to_string(),
        __XlatePyVal::Set(_) => "set".to_string(),
        __XlatePyVal::Dict(_) => "dict".to_string(),
        __XlatePyVal::Path(_) => "PosixPath".to_string(),
        __XlatePyVal::Repr(_, __t) => __t.clone(),
        __XlatePyVal::Object(_, __t, _, _) => __t.clone(),
    }
}
fn __xlate_py_num(__v: &__XlatePyVal) -> Option<f64> {
    match __v {
        __XlatePyVal::Bool(__b) => Some(if *__b { 1.0 } else { 0.0 }),
        __XlatePyVal::Int(__n) => Some(*__n as f64),
        __XlatePyVal::Float(__f) => Some(*__f),
        _ => None,
    }
}
fn __xlate_py_path_norm(__p: &str) -> String {
    let __abs = __p.starts_with('/');
    let mut __parts: Vec<&str> = Vec::new();
    for __part in __p.split('/') {
        match __part {
            "" | "." => {}
            ".." => {
                if __parts.last().is_some_and(|__l| *__l != "..") {
                    __parts.pop();
                } else if !__abs {
                    __parts.push("..");
                }
            }
            __part => __parts.push(__part),
        }
    }
    let __joined = __parts.join("/");
    if __abs {
        format!("/{}", __joined)
    } else if __joined.is_empty() {
        ".".to_string()
    } else {
        __joined
    }
}
fn __xlate_py_eq(__a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    // unittest.mock.ANY compares equal to everything.
    if matches!(__a, Repr(__r, _) if __r == "<ANY>")
        || matches!(__b, Repr(__r, _) if __r == "<ANY>")
    {
        return true;
    }
    match (__a, __b) {
        (Null, Null) => true,
        (Bool(__x), Bool(__y)) => __x == __y,
        (Int(__x), Int(__y)) => __x == __y,
        (Str(__x), Str(__y)) => __x == __y,
        (Bytes(__x), Bytes(__y)) => __x == __y,
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .zip(__y.iter())
                    .all(|(__u, __w)| __xlate_py_eq(__u, __w))
        }
        (Set(__x), Set(__y)) => {
            __x.len() == __y.len()
                && __x
                    .iter()
                    .all(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)))
        }
        (Dict(__x), Dict(__y)) => {
            __x.len() == __y.len()
                && __x.iter().all(|(__k, __v)| {
                    __y.iter()
                        .any(|(__k2, __v2)| __xlate_py_eq(__k, __k2) && __xlate_py_eq(__v, __v2))
                })
        }
        (Path(__x), Path(__y)) => __xlate_py_path_norm(__x) == __xlate_py_path_norm(__y),
        (Repr(__x, _), Repr(__y, _)) => __x == __y,
        (Object(__x, _, _, _), Object(__y, _, _, _)) => __x == __y,
        (Object(__x, _, _, _), Repr(__y, _)) => __x == __y,
        (Repr(__x, _), Object(__y, _, _, _)) => __x == __y,
        _ => __xlate_py_num_cmp(__a, __b) == Some(std::cmp::Ordering::Equal),
    }
}
fn __xlate_py_truthy(__v: &__XlatePyVal) -> bool {
    match __v {
        __XlatePyVal::Null => false,
        __XlatePyVal::Bool(__b) => *__b,
        __XlatePyVal::Int(__n) => *__n != 0,
        __XlatePyVal::Float(__f) => *__f != 0.0,
        __XlatePyVal::Str(__s) => !__s.is_empty(),
        __XlatePyVal::Bytes(__b) => !__b.is_empty(),
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => {
            !__xs.is_empty()
        }
        __XlatePyVal::Dict(__pairs) => !__pairs.is_empty(),
        __XlatePyVal::Path(_) | __XlatePyVal::Repr(_, _) => true,
        __XlatePyVal::Object(_, __t, __fields, _) => {
            // discord.py flag objects are bool(value); an Embed
            // is truthy exactly when it carries any content
            // (oracle-measured, discord.py 2.7.1).
            let __field = |__n: &str| {
                __fields
                    .iter()
                    .find(|(__k, _)| __k == __n)
                    .map(|(_, __v)| __v)
            };
            match __t.as_str() {
                "Permissions" | "Intents" | "MessageFlags" => {
                    matches!(__field("value"), Some(__XlatePyVal::Int(__n)) if *__n != 0)
                }
                "Embed" => {
                    let __set = |__n: &str| matches!(__field(__n), Some(__v) if !matches!(__v, __XlatePyVal::Null));
                    let __proxy_set = |__n: &str| match __field(__n) {
                        Some(__XlatePyVal::Object(_, _, __pf, _)) => __pf
                            .iter()
                            .any(|(_, __v)| !matches!(__v, __XlatePyVal::Null)),
                        _ => false,
                    };
                    __set("title")
                        || __set("description")
                        || __set("url")
                        || __set("color")
                        || __set("timestamp")
                        || __proxy_set("footer")
                        || __proxy_set("image")
                        || __proxy_set("thumbnail")
                        || __proxy_set("author")
                        || matches!(__field("fields"), Some(__XlatePyVal::List(__xs)) if !__xs.is_empty())
                }
                _ => true,
            }
        }
    }
}
fn __xlate_py_cmp(__a: &__XlatePyVal, __b: &__XlatePyVal) -> Option<std::cmp::Ordering> {
    use __XlatePyVal::*;
    match (__a, __b) {
        (Str(__x), Str(__y)) => Some(__x.cmp(__y)),
        (Bytes(__x), Bytes(__y)) => Some(__x.cmp(__y)),
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            for (__u, __w) in __x.iter().zip(__y.iter()) {
                if !__xlate_py_eq(__u, __w) {
                    return __xlate_py_cmp(__u, __w);
                }
            }
            Some(__x.len().cmp(&__y.len()))
        }
        _ => __xlate_py_num_cmp(__a, __b),
    }
}
fn __xlate_py_from_json(__v: &serde_json::Value) -> __XlatePyVal {
    match __v {
        serde_json::Value::Null => __XlatePyVal::Null,
        serde_json::Value::Bool(__b) => __XlatePyVal::Bool(*__b),
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __XlatePyVal::Int(__i as i128)
            } else if let Some(__u) = __n.as_u64() {
                __XlatePyVal::Int(__u as i128)
            } else {
                __XlatePyVal::Float(__n.as_f64().unwrap_or(0.0))
            }
        }
        serde_json::Value::String(__s) => __XlatePyVal::Str(__s.clone()),
        serde_json::Value::Array(__xs) => {
            __XlatePyVal::List(__xs.iter().map(__xlate_py_from_json).collect())
        }
        serde_json::Value::Object(__map) => __XlatePyVal::Dict(
            __map
                .iter()
                .map(|(__k, __val)| (__XlatePyVal::Str(__k.clone()), __xlate_py_from_json(__val)))
                .collect(),
        ),
    }
}
fn __xlate_py_items(__v: __XlatePyVal) -> Vec<__XlatePyVal> {
    // Python iteration items: dict yields keys, str yields
    // one-character strings, bytes yields ints.
    match __v {
        __XlatePyVal::List(__xs) | __XlatePyVal::Tuple(__xs) | __XlatePyVal::Set(__xs) => __xs,
        __XlatePyVal::Dict(__pairs) => __pairs.into_iter().map(|(__k, _)| __k).collect(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        __XlatePyVal::Bytes(__b) => __b
            .into_iter()
            .map(|__x| __XlatePyVal::Int(__x as i128))
            .collect(),
        __other => vec![__other],
    }
}
fn __xlate_py_set_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __out: Vec<__XlatePyVal> = Vec::new();
    for __item in __xlate_py_items(__v) {
        if !__out.iter().any(|__u| __xlate_py_eq(__u, &__item)) {
            __out.push(__item);
        }
    }
    __XlatePyVal::Set(__out)
}
fn __xlate_py_list_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::List(__xlate_py_items(__v))
}
fn __xlate_py_tuple_of(__v: __XlatePyVal) -> __XlatePyVal {
    __XlatePyVal::Tuple(__xlate_py_items(__v))
}
fn __xlate_py_dict_of(__v: __XlatePyVal) -> __XlatePyVal {
    match __v {
        __XlatePyVal::Dict(__pairs) => __XlatePyVal::Dict(__pairs),
        __other => {
            let mut __pairs: Vec<(__XlatePyVal, __XlatePyVal)> = Vec::new();
            for __item in __xlate_py_items(__other) {
                let __kv = __xlate_py_items(__item);
                if __kv.len() == 2 {
                    if let Some(__slot) = __pairs
                        .iter_mut()
                        .find(|(__k, _)| __xlate_py_eq(__k, &__kv[0]))
                    {
                        __slot.1 = __kv[1].clone();
                    } else {
                        __pairs.push((__kv[0].clone(), __kv[1].clone()));
                    }
                }
            }
            __XlatePyVal::Dict(__pairs)
        }
    }
}
fn __xlate_py_sorted_of(__v: __XlatePyVal) -> __XlatePyVal {
    let mut __items = __xlate_py_items(__v);
    __items.sort_by(|__a, __b| __xlate_py_cmp(__a, __b).unwrap_or(std::cmp::Ordering::Equal));
    __XlatePyVal::List(__items)
}
fn __xlate_py_int_val(__v: &__XlatePyVal) -> Option<i128> {
    match __v {
        __XlatePyVal::Bool(__b) => Some(if *__b { 1 } else { 0 }),
        __XlatePyVal::Int(__n) => Some(*__n),
        _ => None,
    }
}
fn __xlate_py_is_num(__v: &__XlatePyVal) -> bool {
    matches!(
        __v,
        __XlatePyVal::Bool(_) | __XlatePyVal::Int(_) | __XlatePyVal::Float(_)
    )
}
fn __xlate_py_num_cmp(__a: &__XlatePyVal, __b: &__XlatePyVal) -> Option<std::cmp::Ordering> {
    // Exact int/float comparison (CPython semantics): no f64
    // rounding of large ints.  None for NaN or non-numeric.
    use std::cmp::Ordering::*;
    let __ai = __xlate_py_int_val(__a);
    let __bi = __xlate_py_int_val(__b);
    match (__ai, __bi) {
        (Some(__x), Some(__y)) => return Some(__x.cmp(&__y)),
        _ => {}
    }
    let __int_float = |__i: i128, __f: f64| -> Option<std::cmp::Ordering> {
        if __f.is_nan() {
            return None;
        }
        if __f == f64::INFINITY {
            return Some(Less);
        }
        if __f == f64::NEG_INFINITY {
            return Some(Greater);
        }
        // 2^127: first f64 above every i128.
        if __f >= 170141183460469231731687303715884105728.0 {
            return Some(Less);
        }
        if __f < -170141183460469231731687303715884105728.0 {
            return Some(Greater);
        }
        let __fi = __f as i128;
        match __i.cmp(&__fi) {
            Equal => {
                if __f == __fi as f64 {
                    Some(Equal)
                } else if __f > 0.0 {
                    Some(Less)
                } else {
                    Some(Greater)
                }
            }
            __o => Some(__o),
        }
    };
    match (__a, __b) {
        (_, __XlatePyVal::Float(__f)) if __ai.is_some() => __int_float(__ai.unwrap(), *__f),
        (__XlatePyVal::Float(__f), _) if __bi.is_some() => {
            __int_float(__bi.unwrap(), *__f).map(|__o| __o.reverse())
        }
        (__XlatePyVal::Float(__x), __XlatePyVal::Float(__y)) => __x.partial_cmp(__y),
        _ => None,
    }
}
fn __xlate_py_compare(__op: &str, __a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    use std::cmp::Ordering::*;
    match __op {
        "==" => __xlate_py_eq(__a, __b),
        "!=" => !__xlate_py_eq(__a, __b),
        "in" => __xlate_py_contains(__b, __a),
        "not in" => !__xlate_py_contains(__b, __a),
        "is" => __xlate_py_is(__a, __b),
        "is not" => !__xlate_py_is(__a, __b),
        "<" | "<=" | ">" | ">=" => match __xlate_py_cmp(__a, __b) {
            Some(__o) => match __op {
                "<" => __o == Less,
                "<=" => __o != Greater,
                ">" => __o == Greater,
                _ => __o != Less,
            },
            None => {
                if __xlate_py_is_num(__a) && __xlate_py_is_num(__b) {
                    // NaN comparison is False, not an error.
                    false
                } else if matches!((__a, __b), (__XlatePyVal::Set(_), __XlatePyVal::Set(_))) {
                    // Set ordering is subset comparison.
                    let (__x, __y) = match (__a, __b) {
                        (__XlatePyVal::Set(__x), __XlatePyVal::Set(__y)) => (__x, __y),
                        _ => unreachable!(),
                    };
                    let __subset = __x
                        .iter()
                        .all(|__u| __y.iter().any(|__w| __xlate_py_eq(__u, __w)));
                    let __superset = __y
                        .iter()
                        .all(|__u| __x.iter().any(|__w| __xlate_py_eq(__u, __w)));
                    match __op {
                        "<=" => __subset,
                        "<" => __subset && !__superset,
                        ">=" => __superset,
                        _ => __superset && !__subset,
                    }
                } else {
                    __xlate_raise(
                        "TypeError",
                        format!(
                            "'{}' not supported between instances of '{}' and '{}'",
                            __op,
                            __xlate_py_type_name(__a),
                            __xlate_py_type_name(__b)
                        ),
                    )
                }
            }
        },
        _ => false,
    }
}
fn __xlate_py_is(__a: &__XlatePyVal, __b: &__XlatePyVal) -> bool {
    // Identity is only modelled for the singletons; the
    // converter emits this only when one side is a singleton
    // literal, where identity and the checks below coincide.
    use __XlatePyVal::*;
    match (__a, __b) {
        (Null, Null) => true,
        (Bool(__x), Bool(__y)) => __x == __y,
        _ => false,
    }
}
fn __xlate_assert_fail(__long: bool, __standard: String, __msg: Option<String>) -> ! {
    let __text = match __msg {
        Some(__m) => {
            if __long && !__standard.is_empty() {
                format!("{} : {}", __standard, __m)
            } else {
                __m
            }
        }
        None => __standard,
    };
    __xlate_raise("AssertionError", __text)
}
fn __xlate_matching_blocks(__a: &[char], __b: &[char]) -> Vec<(usize, usize, usize)> {
    // difflib.SequenceMatcher matching blocks (gestalt), with
    // the autojunk heuristic for long sequences.
    use std::collections::{HashMap, HashSet};
    let mut __b2j: HashMap<char, Vec<usize>> = HashMap::new();
    for (__j, __c) in __b.iter().enumerate() {
        __b2j.entry(*__c).or_default().push(__j);
    }
    if __b.len() >= 200 {
        let __test = __b.len() / 100 + 1;
        __b2j.retain(|_, __idx| __idx.len() <= __test);
    }
    fn longest(
        __a: &[char],
        __b: &[char],
        __b2j: &std::collections::HashMap<char, Vec<usize>>,
        __alo: usize,
        __ahi: usize,
        __blo: usize,
        __bhi: usize,
    ) -> (usize, usize, usize) {
        let (mut __besti, mut __bestj, mut __bestsize) = (__alo, __blo, 0usize);
        let mut __j2len: std::collections::HashMap<usize, usize> = std::collections::HashMap::new();
        for __i in __alo..__ahi {
            let mut __newj2len: std::collections::HashMap<usize, usize> =
                std::collections::HashMap::new();
            if let Some(__js) = __b2j.get(&__a[__i]) {
                for &__j in __js {
                    if __j < __blo {
                        continue;
                    }
                    if __j >= __bhi {
                        break;
                    }
                    let __k = __j2len.get(&__j.wrapping_sub(1)).copied().unwrap_or(0) + 1;
                    __newj2len.insert(__j, __k);
                    if __k > __bestsize {
                        __besti = __i + 1 - __k;
                        __bestj = __j + 1 - __k;
                        __bestsize = __k;
                    }
                }
            }
            __j2len = __newj2len;
        }
        // Extend over junk-free equal elements (no junk set:
        // autojunk only removes popular elements from b2j, and
        // difflib still extends matches over them).
        while __besti > __alo && __bestj > __blo && __a[__besti - 1] == __b[__bestj - 1] {
            __besti -= 1;
            __bestj -= 1;
            __bestsize += 1;
        }
        while __besti + __bestsize < __ahi
            && __bestj + __bestsize < __bhi
            && __a[__besti + __bestsize] == __b[__bestj + __bestsize]
        {
            __bestsize += 1;
        }
        let _ = __b;
        (__besti, __bestj, __bestsize)
    }
    fn collect(
        __a: &[char],
        __b: &[char],
        __b2j: &std::collections::HashMap<char, Vec<usize>>,
        __alo: usize,
        __ahi: usize,
        __blo: usize,
        __bhi: usize,
        __out: &mut Vec<(usize, usize, usize)>,
    ) {
        let (__i, __j, __k) = longest(__a, __b, __b2j, __alo, __ahi, __blo, __bhi);
        if __k == 0 {
            return;
        }
        if __alo < __i && __blo < __j {
            collect(__a, __b, __b2j, __alo, __i, __blo, __j, __out);
        }
        __out.push((__i, __j, __k));
        if __i + __k < __ahi && __j + __k < __bhi {
            collect(__a, __b, __b2j, __i + __k, __ahi, __j + __k, __bhi, __out);
        }
    }
    let mut __blocks = Vec::new();
    collect(__a, __b, &__b2j, 0, __a.len(), 0, __b.len(), &mut __blocks);
    // Merge adjacent blocks.
    let mut __merged: Vec<(usize, usize, usize)> = Vec::new();
    for __blk in __blocks {
        if let Some(__last) = __merged.last_mut() {
            if __last.0 + __last.2 == __blk.0 && __last.1 + __last.2 == __blk.1 {
                __last.2 += __blk.2;
                continue;
            }
        }
        __merged.push(__blk);
    }
    let _: HashSet<char> = HashSet::new();
    __merged
}
fn __xlate_ndiff_pair(__a: &str, __b: &str) -> String {
    // difflib.ndiff([a], [b]) joined: caret marker lines only
    // when the SequenceMatcher ratio reaches 0.75 (batch23:
    // [1, True, 2.0] vs [1, 2] has no caret lines in CPython).
    let __ac: Vec<char> = __a.chars().collect();
    let __bc: Vec<char> = __b.chars().collect();
    let __blocks = __xlate_matching_blocks(&__ac, &__bc);
    let __matches: usize = __blocks.iter().map(|__blk| __blk.2).sum();
    let __ratio = if __ac.len() + __bc.len() == 0 {
        1.0
    } else {
        2.0 * __matches as f64 / (__ac.len() + __bc.len()) as f64
    };
    if __ratio < 0.75 {
        return format!("- {}\n+ {}", __a, __b);
    }
    let mut __ma = vec![' '; __ac.len()];
    let mut __mb = vec![' '; __bc.len()];
    let (mut __ai, mut __bi) = (0usize, 0usize);
    let mut __mark = |__ai: usize,
                      __aj: usize,
                      __bi: usize,
                      __bj: usize,
                      __ma: &mut Vec<char>,
                      __mb: &mut Vec<char>| {
        if __ai < __aj && __bi < __bj {
            for __x in __ma.iter_mut().take(__aj).skip(__ai) {
                *__x = '^';
            }
            for __x in __mb.iter_mut().take(__bj).skip(__bi) {
                *__x = '^';
            }
        } else if __ai < __aj {
            for __x in __ma.iter_mut().take(__aj).skip(__ai) {
                *__x = '-';
            }
        } else if __bi < __bj {
            for __x in __mb.iter_mut().take(__bj).skip(__bi) {
                *__x = '+';
            }
        }
    };
    for &(__i, __j, __k) in &__blocks {
        __mark(__ai, __i, __bi, __j, &mut __ma, &mut __mb);
        __ai = __i + __k;
        __bi = __j + __k;
    }
    __mark(__ai, __ac.len(), __bi, __bc.len(), &mut __ma, &mut __mb);
    let __trim = |__m: &[char]| -> String {
        let __s: String = __m.iter().collect();
        __s.trim_end().to_string()
    };
    let __sa = __trim(&__ma);
    let __sb = __trim(&__mb);
    let mut __out = format!("- {}", __a);
    if !__sa.trim().is_empty() {
        __out.push_str(&format!("\n? {}\n", __sa));
    }
    __out.push_str(&format!("\n+ {}", __b));
    if !__sb.trim().is_empty() {
        __out.push_str(&format!("\n? {}\n", __sb));
    }
    __out
}
fn __xlate_eq_standard_msg(__a: &__XlatePyVal, __b: &__XlatePyVal) -> String {
    use __XlatePyVal::*;
    let __ra = __xlate_py_repr(__a);
    let __rb = __xlate_py_repr(__b);
    match (__a, __b) {
        (Str(__x), Str(__y)) => {
            if __x.contains('\n') || __y.contains('\n') {
                let __xl: Vec<&str> = __x.split('\n').collect();
                let __yl: Vec<&str> = __y.split('\n').collect();
                // LCS line diff in ndiff notation (partial: difflib
                // may choose a different alignment on repeats).
                let __n = __xl.len();
                let __m = __yl.len();
                let mut __dp = vec![vec![0usize; __m + 1]; __n + 1];
                for __i in (0..__n).rev() {
                    for __j in (0..__m).rev() {
                        __dp[__i][__j] = if __xl[__i] == __yl[__j] {
                            __dp[__i + 1][__j + 1] + 1
                        } else {
                            __dp[__i + 1][__j].max(__dp[__i][__j + 1])
                        };
                    }
                }
                let mut __out = format!("{} != {}\n", __ra, __rb);
                let (mut __i, mut __j) = (0, 0);
                while __i < __n && __j < __m {
                    if __xl[__i] == __yl[__j] {
                        __out.push_str(&format!("  {}\n", __xl[__i]));
                        __i += 1;
                        __j += 1;
                    } else if __dp[__i + 1][__j] >= __dp[__i][__j + 1] {
                        __out.push_str(&format!("- {}\n", __xl[__i]));
                        __i += 1;
                    } else {
                        __out.push_str(&format!("+ {}\n", __yl[__j]));
                        __j += 1;
                    }
                }
                while __i < __n {
                    __out.push_str(&format!("- {}\n", __xl[__i]));
                    __i += 1;
                }
                while __j < __m {
                    __out.push_str(&format!("+ {}\n", __yl[__j]));
                    __j += 1;
                }
                __out
            } else {
                format!("{} != {}\n- {}\n+ {}\n", __ra, __rb, __x, __y)
            }
        }
        (List(__x), List(__y)) | (Tuple(__x), Tuple(__y)) => {
            let __kind = if matches!(__a, List(_)) {
                "Lists"
            } else {
                "Tuples"
            };
            let __singular = if matches!(__a, List(_)) {
                "list"
            } else {
                "tuple"
            };
            let mut __out = format!("{} differ: {} != {}\n", __kind, __ra, __rb);
            let __min = __x.len().min(__y.len());
            let mut __first: Option<usize> = None;
            for __i in 0..__min {
                if !__xlate_py_eq(&__x[__i], &__y[__i]) {
                    __first = Some(__i);
                    break;
                }
            }
            if let Some(__i) = __first {
                __out.push_str(&format!(
                    "\nFirst differing element {}:\n{}\n{}\n",
                    __i,
                    __xlate_py_repr(&__x[__i]),
                    __xlate_py_repr(&__y[__i])
                ));
            }
            if __x.len() > __y.len() {
                __out.push_str(&format!(
                    "\nFirst {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __x.len() - __y.len(),
                    __y.len(),
                    __xlate_py_repr(&__x[__y.len()])
                ));
            } else if __y.len() > __x.len() {
                __out.push_str(&format!(
                    "\nSecond {} contains {} additional elements.\nFirst extra element {}:\n{}\n",
                    __singular,
                    __y.len() - __x.len(),
                    __x.len(),
                    __xlate_py_repr(&__y[__x.len()])
                ));
            }
            __out.push_str(&format!("\n{}", __xlate_ndiff_pair(&__ra, &__rb)));
            __out
        }
        (Dict(_), Dict(_)) => {
            format!("{} != {}\n{}", __ra, __rb, __xlate_ndiff_pair(&__ra, &__rb))
        }
        (Set(__x), Set(__y)) => {
            let __only_a: Vec<String> = __x
                .iter()
                .filter(|__u| !__y.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let __only_b: Vec<String> = __y
                .iter()
                .filter(|__u| !__x.iter().any(|__w| __xlate_py_eq(__u, __w)))
                .map(__xlate_py_repr)
                .collect();
            let mut __parts = Vec::new();
            if !__only_a.is_empty() {
                __parts.push(format!(
                    "Items in the first set but not the second:\n{}",
                    __only_a.join("\n")
                ));
            }
            if !__only_b.is_empty() {
                __parts.push(format!(
                    "Items in the second set but not the first:\n{}",
                    __only_b.join("\n")
                ));
            }
            __parts.join("\n")
        }
        _ => format!("{} != {}", __ra, __rb),
    }
}
fn __xlate_assert_eq(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_eq(&__a, &__b) {
        let __standard = __xlate_eq_standard_msg(&__a, &__b);
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_ne(__a: __XlatePyVal, __b: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_eq(&__a, &__b) {
        __xlate_assert_fail(
            __long,
            format!("{} == {}", __xlate_py_repr(&__a), __xlate_py_repr(&__b)),
            __msg,
        );
    }
}
fn __xlate_assert_true(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if !__xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not true", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_assert_false(__v: __XlatePyVal, __long: bool, __msg: Option<String>) {
    if __xlate_py_truthy(&__v) {
        __xlate_assert_fail(
            __long,
            format!("{} is not false", __xlate_py_repr(&__v)),
            __msg,
        );
    }
}
fn __xlate_py_contains(__container: &__XlatePyVal, __member: &__XlatePyVal) -> bool {
    use __XlatePyVal::*;
    match __container {
        Str(__s) => match __member {
            Str(__m) => __s.contains(__m.as_str()),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "'in <string>' requires string as left operand, not {}",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        Bytes(__b) => match __member {
            Bytes(__m) => {
                if __m.is_empty() {
                    true
                } else {
                    __b.windows(__m.len()).any(|__w| __w == __m.as_slice())
                }
            }
            Int(__n) => __n >= &0 && __n <= &255 && __b.contains(&(*__n as u8)),
            _ => __xlate_raise(
                "TypeError",
                format!(
                    "a bytes-like object is required, not '{}'",
                    __xlate_py_type_name(__member)
                ),
            ),
        },
        List(__xs) | Tuple(__xs) | Set(__xs) => __xs.iter().any(|__x| __xlate_py_eq(__x, __member)),
        Dict(__pairs) => __pairs.iter().any(|(__k, _)| __xlate_py_eq(__k, __member)),
        _ => __xlate_raise(
            "TypeError",
            format!(
                "argument of type '{}' is not iterable",
                __xlate_py_type_name(__container)
            ),
        ),
    }
}
fn __xlate_assert_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if !__xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} not found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_not_in(
    __member: __XlatePyVal,
    __container: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    if __xlate_py_contains(&__container, &__member) {
        __xlate_assert_fail(
            __long,
            format!(
                "{} unexpectedly found in {}",
                __xlate_py_repr(&__member),
                __xlate_py_repr(&__container)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_cmp(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __op: &str,
    __long: bool,
    __msg: Option<String>,
) {
    let __ord = match __xlate_py_cmp(&__a, &__b) {
        Some(__o) => __o,
        None => {
            if __xlate_py_is_num(&__a) && __xlate_py_is_num(&__b) {
                // NaN: every ordering comparison is False, so
                // the assertion fails (CPython unittest checks
                // `if not first > second`).
                let __phrase = match __op {
                    "greater" => "not greater than",
                    "greater_equal" => "not greater than or equal to",
                    "less" => "not less than",
                    _ => "not less than or equal to",
                };
                __xlate_assert_fail(
                    __long,
                    format!(
                        "{} {} {}",
                        __xlate_py_repr(&__a),
                        __phrase,
                        __xlate_py_repr(&__b)
                    ),
                    __msg,
                );
            }
            if matches!((&__a, &__b), (__XlatePyVal::Set(_), __XlatePyVal::Set(_))) {
                // Set ordering is subset comparison; neither
                // subset nor superset may hold.
                let __ok = __xlate_py_compare(
                    match __op {
                        "greater" => ">",
                        "greater_equal" => ">=",
                        "less" => "<",
                        _ => "<=",
                    },
                    &__a,
                    &__b,
                );
                if !__ok {
                    let __phrase = match __op {
                        "greater" => "not greater than",
                        "greater_equal" => "not greater than or equal to",
                        "less" => "not less than",
                        _ => "not less than or equal to",
                    };
                    __xlate_assert_fail(
                        __long,
                        format!(
                            "{} {} {}",
                            __xlate_py_repr(&__a),
                            __phrase,
                            __xlate_py_repr(&__b)
                        ),
                        __msg,
                    );
                }
                return;
            }
            let __sym = match __op {
                "greater" => ">",
                "greater_equal" => ">=",
                "less" => "<",
                _ => "<=",
            };
            __xlate_raise(
                "TypeError",
                format!(
                    "'{}' not supported between instances of '{}' and '{}'",
                    __sym,
                    __xlate_py_type_name(&__a),
                    __xlate_py_type_name(&__b)
                ),
            );
        }
    };
    use std::cmp::Ordering::*;
    let (__ok, __phrase) = match __op {
        "greater" => (__ord == Greater, "not greater than"),
        "greater_equal" => (__ord != Less, "not greater than or equal to"),
        "less" => (__ord == Less, "not less than"),
        _ => (__ord != Greater, "not less than or equal to"),
    };
    if !__ok {
        __xlate_assert_fail(
            __long,
            format!(
                "{} {} {}",
                __xlate_py_repr(&__a),
                __phrase,
                __xlate_py_repr(&__b)
            ),
            __msg,
        );
    }
}
fn __xlate_assert_is_instance(
    __v: __XlatePyVal,
    __types: &[&str],
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __actual = __xlate_py_type_name(&__v);
    let __bases: Vec<String> = match &__v {
        __XlatePyVal::Object(_, _, _, __b) => __b.clone(),
        _ => Vec::new(),
    };
    let __matches = |__expected: &str| -> bool {
        if __expected == "object" {
            return true;
        }
        if __expected == __actual {
            return true;
        }
        if __bases.iter().any(|__b| __b == __expected) {
            return true;
        }
        match (__actual.as_str(), __expected) {
            ("bool", "int") => true,
            ("PosixPath", "Path" | "PurePath" | "PurePosixPath") => true,
            _ => false,
        }
    };
    let __is = __types.iter().any(|__t| __matches(__t));
    let __class_repr = if __types.len() == 1 {
        format!("<class '{}'>", __types[0])
    } else {
        format!(
            "({})",
            __types
                .iter()
                .map(|__t| format!("<class '{}'>", __t))
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    if __is == __negate {
        let __standard = if __negate {
            format!(
                "{} is an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        } else {
            format!(
                "{} is not an instance of {}",
                __xlate_py_repr(&__v),
                __class_repr
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_almost_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __places: Option<i64>,
    __delta: Option<f64>,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let (__x, __y) = match (__xlate_py_num(&__a), __xlate_py_num(&__b)) {
        (Some(__x), Some(__y)) => (__x, __y),
        _ => __xlate_raise(
            "TypeError",
            "assertAlmostEqual requires numeric arguments".to_string(),
        ),
    };
    let __diff = (__x - __y).abs();
    if let Some(__d) = __delta {
        let __ok = if __negate {
            __diff > __d
        } else {
            __diff <= __d
        };
        if !__ok {
            let __standard = if __negate {
                format!(
                    "{} == {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            } else {
                format!(
                    "{} != {} within {} delta ({} difference)",
                    __xlate_py_repr(&__a),
                    __xlate_py_repr(&__b),
                    __xlate_py_float_repr(__d),
                    __xlate_py_float_repr(__diff)
                )
            };
            __xlate_assert_fail(__long, __standard, __msg);
        }
        return;
    }
    let __places = __places.unwrap_or(7);
    let __factor = 10f64.powi(__places as i32);
    let __rounded = (__diff * __factor).round() / __factor;
    let __ok = if __negate {
        __rounded != 0.0
    } else {
        __rounded == 0.0
    };
    if !__ok {
        let __standard = if __negate {
            format!(
                "{} == {} within {} places",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places
            )
        } else {
            format!(
                "{} != {} within {} places ({} difference)",
                __xlate_py_repr(&__a),
                __xlate_py_repr(&__b),
                __places,
                __xlate_py_float_repr(__diff)
            )
        };
        __xlate_assert_fail(__long, __standard, __msg);
    }
}
fn __xlate_assert_regex(
    __text: String,
    __pattern: String,
    __negate: bool,
    __long: bool,
    __msg: Option<String>,
) {
    let __re = match regex::Regex::new(&__pattern) {
        Ok(__r) => __r,
        Err(__e) => __xlate_raise("error", format!("{}", __e)),
    };
    match __re.find(&__text) {
        Some(__m) => {
            if __negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex matched: {} matches {} in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(__m.as_str()),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
        None => {
            if !__negate {
                __xlate_assert_fail(
                    __long,
                    format!(
                        "Regex didn't match: {} not found in {}",
                        __xlate_py_str_repr(&__pattern),
                        __xlate_py_str_repr(&__text)
                    ),
                    __msg,
                );
            }
        }
    }
}
fn __xlate_exc_payload(__payload: Box<dyn std::any::Any + Send>) -> (String, String) {
    if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
        let __kind = __e
            .kind
            .split('|')
            .next()
            .unwrap_or("Exception")
            .to_string();
        return (__kind, __e.msg.clone());
    }
    if let Some(__s) = __payload.downcast_ref::<&str>() {
        return ("RuntimeError".to_string(), __s.to_string());
    }
    if let Some(__s) = __payload.downcast_ref::<String>() {
        let __kind = if __s.starts_with("index out of bounds") {
            "IndexError"
        } else if __s.starts_with("attempt to divide by zero") {
            "ZeroDivisionError"
        } else {
            "RuntimeError"
        };
        return (__kind.to_string(), __s.clone());
    }
    ("RuntimeError".to_string(), "unknown panic".to_string())
}
fn __xlate_catch<F: FnOnce()>(__f: F) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(__f)) {
        Ok(()) => Ok(()),
        Err(__payload) => Err(__xlate_exc_payload(__payload)),
    }
}
async fn __xlate_catch_future<F: std::future::Future<Output = ()>>(
    __f: F,
) -> Result<(), (String, String)> {
    __xlate_install_exc_hook();
    let mut __f = std::pin::pin!(__f);
    std::future::poll_fn(|__cx| {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| __f.as_mut().poll(__cx))) {
            Ok(std::task::Poll::Ready(())) => std::task::Poll::Ready(Ok(())),
            Ok(std::task::Poll::Pending) => std::task::Poll::Pending,
            Err(__payload) => std::task::Poll::Ready(Err(__xlate_exc_payload(__payload))),
        }
    })
    .await
}
fn __xlate_skip(__reason: String) -> ! {
    __xlate_raise("__XlateSkipTest", __reason)
}
fn __xlate_is_skip(__kind: &str) -> bool {
    __kind == "__XlateSkipTest" || __kind == "SkipTest"
}
fn __xlate_exc_body(__kind: &str, __msg: &str) -> String {
    // Partial traceback: header and final line match CPython, the
    // frame list is not reproduced.
    if __msg.is_empty() {
        format!("Traceback (most recent call last):\n{}: \n", __kind)
    } else {
        format!(
            "Traceback (most recent call last):\n{}: {}\n",
            __kind, __msg
        )
    }
}
#[allow(dead_code)]
struct __XlateTestResult {
    verbosity: i64,
    failfast: bool,
    tests_run: i64,
    failures: Vec<(String, String)>,
    errors: Vec<(String, String)>,
    skipped: i64,
    expected_failures: i64,
    unexpected: Vec<String>,
    start: std::time::Instant,
}
impl __XlateTestResult {
    fn new(__opts: &__XlateTestOpts) -> Self {
        Self {
            verbosity: __opts.verbosity,
            failfast: __opts.failfast,
            tests_run: 0,
            failures: Vec::new(),
            errors: Vec::new(),
            skipped: 0,
            expected_failures: 0,
            unexpected: Vec::new(),
            start: std::time::Instant::now(),
        }
    }
    fn should_stop(&self) -> bool {
        self.failfast
            && (!self.failures.is_empty() || !self.errors.is_empty() || !self.unexpected.is_empty())
    }
    fn start_test(&self, __display: &str) {
        use std::io::Write;
        if self.verbosity > 1 {
            eprint!("{} ... ", __display);
            let _ = std::io::stderr().flush();
        }
    }
    fn dot(&self, __ch: char) {
        use std::io::Write;
        if self.verbosity == 1 {
            eprint!("{}", __ch);
            let _ = std::io::stderr().flush();
        }
    }
    fn verbose_word(&self, __word: &str) {
        if self.verbosity > 1 {
            eprintln!("{}", __word);
        }
    }
    // outcome: ok | fail | error | skip | xfail | xpass
    fn finish_test(
        &mut self,
        __display: &str,
        __id: &str,
        __outcome: &str,
        __body: &str,
        __skip_reason: &str,
        __sub_failures: &[(String, String, String)],
        __extra: &[(String, String, String)],
    ) {
        self.tests_run += 1;
        let mut __sub_failed = false;
        for (__label, __kind, __msg) in __sub_failures {
            __sub_failed = true;
            let __header = if __label.is_empty() {
                __display.to_string()
            } else {
                format!("{} ({})", __display, __label)
            };
            self.failures
                .push((__header, __xlate_exc_body(__kind, __msg)));
        }
        // CPython: a passing / expected-failure / unexpected-success
        // outcome is suppressed when tearDown or cleanups error;
        // other outcomes are reported alongside the extra outcomes.
        let __suppress_main = (__outcome == "ok" && !__sub_failed && !__extra.is_empty())
            || ((__outcome == "xfail" || __outcome == "xpass")
                && __extra.iter().any(|(__k, _, _)| __k == "error"));
        if !__suppress_main {
            match __outcome {
                "ok" => {
                    if __sub_failed {
                        for _ in __sub_failures {
                            self.dot('F');
                        }
                        if self.verbosity > 1 {
                            eprintln!();
                            for (__label, _, _) in __sub_failures {
                                if __label.is_empty() {
                                    eprintln!("  {} ... FAIL", __display);
                                } else {
                                    eprintln!("  {} ({}) ... FAIL", __display, __label);
                                }
                            }
                        }
                    } else {
                        self.dot('.');
                        self.verbose_word("ok");
                    }
                }
                "fail" => {
                    self.dot('F');
                    self.verbose_word("FAIL");
                    self.failures
                        .push((__display.to_string(), __body.to_string()));
                }
                "error" => {
                    self.dot('E');
                    self.verbose_word("ERROR");
                    self.errors
                        .push((__display.to_string(), __body.to_string()));
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    if self.verbosity > 1 {
                        eprintln!("skipped {}", __xlate_py_str_repr(__skip_reason));
                    }
                }
                "xfail" => {
                    self.dot('x');
                    self.expected_failures += 1;
                    self.verbose_word("expected failure");
                }
                "xpass" => {
                    self.dot('u');
                    self.verbose_word("unexpected success");
                    self.unexpected.push(__display.to_string());
                }
                _ => {}
            }
        }
        for (__i, (__kind, __ebody, __ereason)) in __extra.iter().enumerate() {
            let __word = match __kind.as_str() {
                "error" => {
                    self.dot('E');
                    self.errors.push((__display.to_string(), __ebody.clone()));
                    "ERROR".to_string()
                }
                "skip" => {
                    self.dot('s');
                    self.skipped += 1;
                    format!("skipped {}", __xlate_py_str_repr(__ereason))
                }
                _ => continue,
            };
            if self.verbosity > 1 {
                if __i == 0 && __suppress_main {
                    eprintln!("{}", __word);
                } else {
                    eprintln!("{} ... {}", __display, __word);
                }
            }
        }
        let _ = __id;
    }
    fn class_error(&mut self, __display: &str, __kind: &str, __msg: &str) {
        if __xlate_is_skip(__kind) {
            self.skipped += 1;
            if self.verbosity > 1 {
                eprintln!("{} ... skipped {}", __display, __xlate_py_str_repr(__msg));
            } else {
                self.dot('s');
            }
            return;
        }
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors
            .push((__display.to_string(), __xlate_exc_body(__kind, __msg)));
    }
    fn failed_test(&mut self, __name: &str, __module: &str) {
        self.tests_run += 1;
        let __display = format!("{} (unittest.loader._FailedTest.{})", __name, __name);
        if self.verbosity > 1 {
            eprintln!("{} ... ERROR", __display);
        } else {
            self.dot('E');
        }
        self.errors.push((
            __display,
            format!(
                "AttributeError: module '{}' has no attribute '{}'\n",
                __module, __name
            ),
        ));
    }
    fn summary(&mut self) -> bool {
        let __elapsed = self.start.elapsed().as_secs_f64();
        if self.verbosity >= 1 {
            eprintln!();
        }
        for (__title, __list) in [("ERROR", &self.errors), ("FAIL", &self.failures)] {
            for (__header, __body) in __list.iter() {
                eprintln!("{}", "=".repeat(70));
                eprintln!("{}: {}", __title, __header);
                eprintln!("{}", "-".repeat(70));
                eprint!("{}", __body);
                if !__body.ends_with('\n') {
                    eprintln!();
                }
                eprintln!();
            }
        }
        for __header in &self.unexpected {
            eprintln!("{}", "=".repeat(70));
            eprintln!("UNEXPECTED SUCCESS: {}", __header);
        }
        eprintln!("{}", "-".repeat(70));
        eprintln!(
            "Ran {} test{} in {:.3}s",
            self.tests_run,
            if self.tests_run == 1 { "" } else { "s" },
            __elapsed
        );
        eprintln!();
        let __no_tests = self.tests_run == 0
            && self.skipped == 0
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let __success = !__no_tests
            && self.failures.is_empty()
            && self.errors.is_empty()
            && self.unexpected.is_empty();
        let mut __infos: Vec<String> = Vec::new();
        if !self.failures.is_empty() {
            __infos.push(format!("failures={}", self.failures.len()));
        }
        if !self.errors.is_empty() {
            __infos.push(format!("errors={}", self.errors.len()));
        }
        if self.skipped > 0 {
            __infos.push(format!("skipped={}", self.skipped));
        }
        if self.expected_failures > 0 {
            __infos.push(format!("expected failures={}", self.expected_failures));
        }
        if !self.unexpected.is_empty() {
            __infos.push(format!("unexpected successes={}", self.unexpected.len()));
        }
        if __no_tests {
            eprintln!("NO TESTS RAN");
        } else if __success {
            if __infos.is_empty() {
                eprintln!("OK");
            } else {
                eprintln!("OK ({})", __infos.join(", "));
            }
        } else {
            eprintln!("FAILED ({})", __infos.join(", "));
        }
        __success
    }
}
fn __xlate_test_usage(__prog: &str) -> String {
    format!(
        "usage: {0} [-h] [-v] [-q] [--locals] [--durations N] [-f] [-c] [-b]\n                 [-k TESTNAMEPATTERNS]\n                 [tests ...]\n",
        __prog
    )
}
fn __xlate_parse_test_argv(
    __argv: Option<Vec<String>>,
    __verbosity: Option<i64>,
    __failfast: Option<bool>,
    __buffer: Option<bool>,
) -> __XlateTestOpts {
    let __raw: Vec<String> = match __argv {
        Some(__a) => __a,
        None => std::env::args().collect(),
    };
    let __prog_full = __raw
        .first()
        .cloned()
        .unwrap_or_else(|| "unittest".to_string());
    let __prog = __prog_full
        .rsplit('/')
        .next()
        .unwrap_or(&__prog_full)
        .to_string();
    let mut __opts = __XlateTestOpts {
        verbosity: __verbosity.unwrap_or(1),
        failfast: __failfast.unwrap_or(false),
        buffer: __buffer.unwrap_or(false),
        names: Vec::new(),
        patterns: Vec::new(),
    };
    let mut __verbose = false;
    let mut __quiet = false;
    let mut __i = 1;
    let mut __positional_only = false;
    while __i < __raw.len() {
        let __arg = __raw[__i].clone();
        __i += 1;
        if __positional_only || !__arg.starts_with('-') || __arg == "-" {
            __opts.names.push(__arg);
            continue;
        }
        if __arg == "--" {
            __positional_only = true;
            continue;
        }
        if let Some(__long) = __arg.strip_prefix("--") {
            let (__name, __value) = match __long.split_once('=') {
                Some((__n, __v)) => (__n, Some(__v.to_string())),
                None => (__long, None),
            };
            match __name {
                "help" => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                "verbose" => __verbose = true,
                "quiet" => __quiet = true,
                "failfast" => __opts.failfast = true,
                "catch" => {}
                "buffer" => __opts.buffer = true,
                "locals" => {}
                "durations" => {
                    if __value.is_none() {
                        __i += 1;
                    }
                }
                _ => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: {}", __prog, __arg);
                    std::process::exit(2);
                }
            }
            continue;
        }
        // short options, possibly combined
        let __chars: Vec<char> = __arg[1..].chars().collect();
        let mut __j = 0;
        while __j < __chars.len() {
            match __chars[__j] {
                'h' => {
                    print!("{}\npositional arguments:\n  tests                a list of any number of test modules, classes and test\n                       methods.\n\noptions:\n  -h, --help           show this help message and exit\n  -v, --verbose        Verbose output\n  -q, --quiet          Quiet output\n  --locals             Show local variables in tracebacks\n  --durations N        Show the N slowest test cases (N=0 for all)\n  -f, --failfast       Stop on first fail or error\n  -c, --catch          Catch Ctrl-C and display results so far\n  -b, --buffer         Buffer stdout and stderr during tests\n  -k TESTNAMEPATTERNS  Only run tests which match the given substring\n\nExamples:\n  {1}                           - run default set of tests\n  {1} MyTestSuite               - run suite 'MyTestSuite'\n  {1} MyTestCase.testSomething  - run MyTestCase.testSomething\n  {1} MyTestCase                - run all 'test*' test methods\n                                       in MyTestCase\n\n", __xlate_test_usage(&__prog), __prog);
                    std::process::exit(0);
                }
                'v' => __verbose = true,
                'q' => __quiet = true,
                'f' => __opts.failfast = true,
                'c' => {}
                'b' => __opts.buffer = true,
                'k' => {
                    let __rest: String = __chars[__j + 1..].iter().collect();
                    if !__rest.is_empty() {
                        __opts.patterns.push(__rest);
                    } else if __i < __raw.len() {
                        __opts.patterns.push(__raw[__i].clone());
                        __i += 1;
                    } else {
                        eprint!("{}", __xlate_test_usage(&__prog));
                        eprintln!("{}: error: argument -k: expected one argument", __prog);
                        std::process::exit(2);
                    }
                    break;
                }
                __other => {
                    eprint!("{}", __xlate_test_usage(&__prog));
                    eprintln!("{}: error: unrecognized arguments: -{}", __prog, __other);
                    std::process::exit(2);
                }
            }
            __j += 1;
        }
    }
    if __verbose {
        __opts.verbosity = 2;
    }
    if __quiet {
        __opts.verbosity = 0;
    }
    __opts
}
fn __xlate_fnmatch(__pattern: &str, __text: &str) -> bool {
    // Minimal fnmatch: * and ? wildcards.
    let __p: Vec<char> = __pattern.chars().collect();
    let __t: Vec<char> = __text.chars().collect();
    fn __m(__p: &[char], __t: &[char]) -> bool {
        if __p.is_empty() {
            return __t.is_empty();
        }
        match __p[0] {
            '*' => {
                for __k in 0..=__t.len() {
                    if __m(&__p[1..], &__t[__k..]) {
                        return true;
                    }
                }
                false
            }
            '?' => !__t.is_empty() && __m(&__p[1..], &__t[1..]),
            __c => !__t.is_empty() && __t[0] == __c && __m(&__p[1..], &__t[1..]),
        }
    }
    __m(&__p, &__t)
}
fn __xlate_test_selected(
    __opts: &__XlateTestOpts,
    __module: &str,
    __class: &str,
    __method: &str,
) -> bool {
    let __id = format!("{}.{}.{}", __module, __class, __method);
    if !__opts.patterns.is_empty()
        && !__opts
            .patterns
            .iter()
            .any(|__p| __id.contains(__p.as_str()) || __xlate_fnmatch(__p, &__id))
    {
        return false;
    }
    if __opts.names.is_empty() {
        return true;
    }
    __opts.names.iter().any(|__name| {
        __name == __module
            || __name == __class
            || __name == &format!("{}.{}", __module, __class)
            || __name == &format!("{}.{}", __class, __method)
            || __name == &__id
    })
}
fn __xlate_test_name_known(
    __opts: &__XlateTestOpts,
    __name: &str,
    __module: &str,
    __classes: &[(&str, &[&str])],
) -> bool {
    if __name == __module {
        return true;
    }
    for (__class, __methods) in __classes {
        if __name == *__class || __name == format!("{}.{}", __module, __class) {
            return true;
        }
        for __method in __methods.iter() {
            if __name == format!("{}.{}", __class, __method)
                || __name == format!("{}.{}.{}", __module, __class, __method)
            {
                return true;
            }
        }
    }
    let _ = __opts;
    false
}
thread_local! {
    static __XLATE_WARN_CAPTURES: std::cell::RefCell<Vec<Vec<__XlateWarning>>> = const { std::cell::RefCell::new(Vec::new()) };
}
fn __xlate_warn(__category: &str, __message: String) {
    let __warning = __XlateWarning {
        message: __message,
        category: __category.to_string(),
    };
    let __captured = __XLATE_WARN_CAPTURES.with(|__caps| {
        let mut __caps = __caps.borrow_mut();
        if let Some(__top) = __caps.last_mut() {
            __top.push(__warning.clone());
            true
        } else {
            false
        }
    });
    if !__captured {
        eprintln!("{}: {}", __warning.category, __warning.message);
    }
}
fn __xlate_warn_capture_begin() {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().push(Vec::new()));
}
fn __xlate_warn_capture_end() -> Vec<__XlateWarning> {
    __XLATE_WARN_CAPTURES.with(|__caps| __caps.borrow_mut().pop().unwrap_or_default())
}
fn __xlate_warning_matches(__actual: &str, __expected: &str) -> bool {
    __actual == __expected || __expected == "Warning" || __expected == "Exception"
}
fn __xlate_check_raises(
    __res: Result<(), (String, String)>,
    __match: &str,
    __display: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateExcContext {
    match __res {
        Ok(()) => {
            __xlate_assert_fail(__long, format!("{} not raised", __display), __msg);
        }
        Err((__kind, __text)) => {
            let __exc = __XlateExc {
                kind: __kind.clone(),
                msg: __text.clone(),
            };
            if !__xlate_exc_matches(&__exc, __match) {
                __xlate_raise(&__kind, __text);
            }
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__text) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __text),
                        __msg,
                    );
                }
            }
            __XlateExcContext {
                exception: __XlateRaisedExc {
                    kind: __kind,
                    msg: __text,
                },
            }
        }
    }
}
fn __xlate_check_logs(
    __res: Result<(), (String, String)>,
    __records: Vec<(i64, String, String)>,
    __target_name: String,
    __level: i64,
    __no_logs: bool,
    __long: bool,
) -> __XlateLogsContext {
    if let Err((__kind, __msg)) = __res {
        __xlate_raise(&__kind, __msg);
    }
    let __output: Vec<String> = __records
        .iter()
        .map(|(__lvl, __name, __msg)| {
            format!("{}:{}:{}", __xlate_log_level_name(*__lvl), __name, __msg)
        })
        .collect();
    if __no_logs {
        if !__records.is_empty() {
            __xlate_assert_fail(
                __long,
                format!(
                    "Unexpected logs found: [{}]",
                    __output
                        .iter()
                        .map(|__s| __xlate_py_str_repr(__s))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                None,
            );
        }
    } else if __records.is_empty() {
        __xlate_assert_fail(
            __long,
            format!(
                "no logs of level {} or higher triggered on {}",
                __xlate_log_level_name(__level),
                __target_name
            ),
            None,
        );
    }
    __XlateLogsContext {
        output: __output,
        records: __records
            .into_iter()
            .map(|(__lvl, __name, __msg)| __XlateLogRecord {
                levelno: __lvl,
                levelname: __xlate_log_level_name(__lvl),
                name: __name,
                msg: __msg,
            })
            .collect(),
    }
}
fn __xlate_check_warns(
    __res: Result<(), (String, String)>,
    __warnings: Vec<__XlateWarning>,
    __expected: &str,
    __regex: Option<String>,
    __long: bool,
    __msg: Option<String>,
) -> __XlateWarnContext {
    if let Err((__kind, __text)) = __res {
        __xlate_raise(&__kind, __text);
    }
    let __found = __warnings
        .iter()
        .find(|__w| __xlate_warning_matches(&__w.category, __expected));
    match __found {
        None => {
            __xlate_assert_fail(__long, format!("{} not triggered", __expected), __msg);
        }
        Some(__w) => {
            if let Some(__pattern) = __regex {
                let __re = match regex::Regex::new(&__pattern) {
                    Ok(__r) => __r,
                    Err(__e) => __xlate_raise("error", format!("{}", __e)),
                };
                if !__re.is_match(&__w.message) {
                    __xlate_assert_fail(
                        __long,
                        format!("{:?} does not match {:?}", __pattern, __w.message),
                        __msg,
                    );
                }
            }
            __XlateWarnContext {
                warning: __w.clone(),
                filename: String::new(),
                lineno: 0,
            }
        }
    }
}

fn __xlate_assert_count_eq(
    __a: __XlatePyVal,
    __b: __XlatePyVal,
    __long: bool,
    __msg: Option<String>,
) {
    let __xs = match &__a {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__a.clone()],
    };
    let __ys = match &__b {
        __XlatePyVal::List(__v) | __XlatePyVal::Tuple(__v) | __XlatePyVal::Set(__v) => __v.clone(),
        __XlatePyVal::Str(__s) => __s
            .chars()
            .map(|__c| __XlatePyVal::Str(__c.to_string()))
            .collect(),
        _ => vec![__b.clone()],
    };
    let mut __distinct: Vec<__XlatePyVal> = Vec::new();
    for __x in __xs.iter().chain(__ys.iter()) {
        if !__distinct.iter().any(|__d| __xlate_py_eq(__d, __x)) {
            __distinct.push(__x.clone());
        }
    }
    let mut __lines: Vec<String> = Vec::new();
    for __d in &__distinct {
        let __c1 = __xs.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        let __c2 = __ys.iter().filter(|__x| __xlate_py_eq(__x, __d)).count();
        if __c1 != __c2 {
            __lines.push(format!(
                "First has {}, Second has {}:  {}",
                __c1,
                __c2,
                __xlate_py_repr(__d)
            ));
        }
    }
    if !__lines.is_empty() {
        __xlate_assert_fail(
            __long,
            format!("Element counts were not equal:\n{}", __lines.join("\n")),
            __msg,
        );
    }
}
// ---- unittest.mock runtime (batch25) ----
// A mock is a shared handle (Rc<RefCell<..>>): clones alias the
// same object, as Python references do.  Child attributes are
// created once and cached (mock.foo is mock.foo), calls and
// awaits are recorded separately (AsyncMock records the call at
// call time and the await when the returned coroutine is
// awaited), and assertion messages mirror CPython 3.12
// unittest.mock wording.
#[allow(dead_code)]
#[derive(Clone, Debug)]
struct __XlateCall {
    args: Vec<__XlatePyVal>,
    kwargs: Vec<(String, __XlatePyVal)>,
    is_none: bool,
}
impl __XlateCall {
    fn new(args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) -> Self {
        Self {
            args,
            kwargs,
            is_none: false,
        }
    }
    fn none() -> Self {
        Self {
            args: Vec::new(),
            kwargs: Vec::new(),
            is_none: true,
        }
    }
    fn repr_named(&self, __name: &str) -> String {
        let mut __parts: Vec<String> = self.args.iter().map(__xlate_py_repr).collect();
        for (__k, __v) in &self.kwargs {
            __parts.push(format!("{}={}", __k, __xlate_py_repr(__v)));
        }
        format!("{}({})", __name, __parts.join(", "))
    }
    fn repr(&self) -> String {
        self.repr_named("call")
    }
    fn matches(&self, __other: &__XlateCall) -> bool {
        !self.is_none
            && !__other.is_none
            && self.args.len() == __other.args.len()
            && self
                .args
                .iter()
                .zip(__other.args.iter())
                .all(|(__a, __b)| __xlate_py_eq(__a, __b))
            && self.kwargs.len() == __other.kwargs.len()
            && self.kwargs.iter().all(|(__k, __v)| {
                __other
                    .kwargs
                    .iter()
                    .any(|(__k2, __v2)| __k == __k2 && __xlate_py_eq(__v, __v2))
            })
    }
    fn args_pyval(&self) -> __XlatePyVal {
        if self.is_none {
            __xlate_raise(
                "AttributeError",
                "'NoneType' object has no attribute 'args'".to_string(),
            );
        }
        __XlatePyVal::Tuple(self.args.clone())
    }
    fn kwargs_pyval(&self) -> __XlatePyVal {
        if self.is_none {
            __xlate_raise(
                "AttributeError",
                "'NoneType' object has no attribute 'kwargs'".to_string(),
            );
        }
        __XlatePyVal::Dict(
            self.kwargs
                .iter()
                .map(|(__k, __v)| (__XlatePyVal::Str(__k.clone()), __v.clone()))
                .collect(),
        )
    }
    fn pyval(&self) -> __XlatePyVal {
        if self.is_none {
            __XlatePyVal::Null
        } else {
            __XlatePyVal::Repr(self.repr(), "_Call".to_string())
        }
    }
}
impl std::fmt::Display for __XlateCall {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_none {
            write!(__f, "None")
        } else {
            write!(__f, "{}", self.repr())
        }
    }
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlateMockRet {
    Py(__XlatePyVal),
    Mock(__XlateMock),
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlateMockSideItem {
    Py(__XlatePyVal),
    Mock(__XlateMock),
    Exc(String, String),
    Default,
}
#[allow(dead_code)]
#[derive(Clone, Debug)]
enum __XlateMockSide {
    Exc(String, String),
    List(Vec<__XlateMockSideItem>),
}
#[allow(dead_code)]
struct __XlateMockInner {
    kind: String,
    name: String,
    mock_name: String,
    parent: Option<__XlateMock>,
    attrs: std::collections::HashMap<String, __XlateMock>,
    values: std::collections::HashMap<String, __XlatePyVal>,
    return_val: Option<__XlateMockRet>,
    side: Option<__XlateMockSide>,
    calls: Vec<__XlateCall>,
    awaits: Vec<__XlateCall>,
    mock_calls: Vec<String>,
    payload: Option<__XlatePyVal>,
    pending: Option<(__XlateMock, __XlateCall)>,
    awaited_done: bool,
}
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateMock {
    inner: std::rc::Rc<std::cell::RefCell<__XlateMockInner>>,
}
impl std::fmt::Debug for __XlateMock {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.py_repr())
    }
}
impl std::fmt::Display for __XlateMock {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let __payload = self.inner.borrow().payload.clone();
        match __payload {
            Some(__v) => write!(__f, "{}", __xlate_py_str(&__v)),
            None => write!(__f, "{}", self.py_repr()),
        }
    }
}
impl serde::Serialize for __XlateMock {
    fn serialize<S: serde::Serializer>(&self, __s: S) -> Result<S::Ok, S::Error> {
        let __payload = self.inner.borrow().payload.clone();
        match __payload {
            Some(__XlatePyVal::Null) => __s.serialize_none(),
            Some(__XlatePyVal::Bool(__b)) => __s.serialize_bool(__b),
            Some(__XlatePyVal::Int(__i)) => __s.serialize_i64(__i as i64),
            Some(__XlatePyVal::Float(__f)) => __s.serialize_f64(__f),
            Some(__XlatePyVal::Str(__st)) => __s.serialize_str(&__st),
            _ => __s.serialize_str(&self.py_repr()),
        }
    }
}
impl __XlateMock {
    fn new_named(kind: &str, name: &str) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockInner {
                kind: kind.to_string(),
                name: name.to_string(),
                mock_name: name.rsplit('.').next().unwrap_or(name).to_string(),
                parent: None,
                attrs: std::collections::HashMap::new(),
                values: std::collections::HashMap::new(),
                return_val: None,
                side: None,
                calls: Vec::new(),
                awaits: Vec::new(),
                mock_calls: Vec::new(),
                payload: None,
                pending: None,
                awaited_done: false,
            })),
        }
    }
    fn new(kind: &str) -> Self {
        Self::new_named(kind, "mock")
    }
    fn from_pyval(__v: __XlatePyVal) -> Self {
        let __m = Self::new_named("MagicMock", "mock");
        __m.inner.borrow_mut().payload = Some(__v);
        __m
    }
    fn pyval(&self) -> __XlatePyVal {
        let __inner = self.inner.borrow();
        match &__inner.payload {
            Some(__v) => __v.clone(),
            None => __XlatePyVal::Repr(self.py_repr_inner(&__inner), __inner.kind.clone()),
        }
    }
    fn py_repr_inner(&self, __inner: &__XlateMockInner) -> String {
        if let Some(__v) = &__inner.payload {
            return __xlate_py_repr(__v);
        }
        let __id = std::rc::Rc::as_ptr(&self.inner) as usize;
        if __inner.name == "mock" {
            format!("<{} id='{}'>", __inner.kind, __id)
        } else {
            format!("<{} name='{}' id='{}'>", __inner.kind, __inner.name, __id)
        }
    }
    fn py_repr(&self) -> String {
        let __inner = self.inner.borrow();
        self.py_repr_inner(&__inner)
    }
    fn truthy(&self) -> bool {
        let __inner = self.inner.borrow();
        match &__inner.payload {
            Some(__v) => __xlate_py_truthy(__v),
            None => true,
        }
    }
    fn is_payload_null(&self) -> bool {
        matches!(self.inner.borrow().payload, Some(__XlatePyVal::Null))
    }
    fn child_kind(kind: &str) -> &str {
        match kind {
            "AsyncMock" => "AsyncMock",
            "MagicMock" => "MagicMock",
            _ => "Mock",
        }
    }
    fn attr(&self, __attr: &str) -> __XlateMock {
        {
            let __inner = self.inner.borrow();
            if let Some(__v) = __inner.values.get(__attr) {
                return Self::from_pyval(__v.clone());
            }
            if let Some(__m) = __inner.attrs.get(__attr) {
                return __m.clone();
            }
        }
        let (kind, name) = {
            let __inner = self.inner.borrow();
            (
                Self::child_kind(&__inner.kind).to_string(),
                format!("{}.{}", __inner.name, __attr),
            )
        };
        let __child = Self::new_named(&kind, &name);
        __child.inner.borrow_mut().mock_name = __attr.to_string();
        __child.inner.borrow_mut().parent = Some(self.clone());
        self.inner
            .borrow_mut()
            .attrs
            .insert(__attr.to_string(), __child.clone());
        __child
    }
    fn set_attr_mock(&self, __attr: &str, __v: __XlateMock) {
        let mut __inner = self.inner.borrow_mut();
        __inner.values.remove(__attr);
        __inner.attrs.insert(__attr.to_string(), __v);
    }
    fn set_attr_py(&self, __attr: &str, __v: __XlatePyVal) {
        let mut __inner = self.inner.borrow_mut();
        __inner.attrs.remove(__attr);
        __inner.values.insert(__attr.to_string(), __v);
    }
    fn return_value(&self) -> __XlateMock {
        let __ret = self.inner.borrow().return_val.clone();
        match __ret {
            Some(__XlateMockRet::Py(__v)) => Self::from_pyval(__v),
            Some(__XlateMockRet::Mock(__m)) => __m,
            None => {
                if let Some(__m) = self.inner.borrow().attrs.get("return_value") {
                    return __m.clone();
                }
                let (kind, name) = {
                    let __inner = self.inner.borrow();
                    (
                        Self::child_kind(&__inner.kind).to_string(),
                        format!("{}()", __inner.name),
                    )
                };
                let __child = Self::new_named(&kind, &name);
                __child.inner.borrow_mut().parent = Some(self.clone());
                self.inner
                    .borrow_mut()
                    .attrs
                    .insert("return_value".to_string(), __child.clone());
                __child
            }
        }
    }
    fn set_return_py(&self, __v: __XlatePyVal) {
        self.inner.borrow_mut().return_val = Some(__XlateMockRet::Py(__v));
    }
    fn set_return_mock(&self, __m: __XlateMock) {
        self.inner.borrow_mut().return_val = Some(__XlateMockRet::Mock(__m));
    }
    fn set_side_exc(&self, kind: &str, msg: String) {
        self.inner.borrow_mut().side = Some(__XlateMockSide::Exc(kind.to_string(), msg));
    }
    fn set_side_list(&self, items: Vec<__XlateMockSideItem>) {
        self.inner.borrow_mut().side = Some(__XlateMockSide::List(items));
    }
    fn clear_side(&self) {
        self.inner.borrow_mut().side = None;
    }
    fn side_is_none(&self) -> bool {
        self.inner.borrow().side.is_none()
    }
    fn record_mock_call(&self, __call: &__XlateCall) {
        // Ancestors see this call in mock_calls as call.<path>(...)
        let mut __cur = self.clone();
        loop {
            let __parent = __cur.inner.borrow().parent.clone();
            match __parent {
                Some(__p) => {
                    let __path = {
                        let __self_name = self.inner.borrow().name.clone();
                        let __parent_name = __p.inner.borrow().name.clone();
                        __self_name
                            .strip_prefix(&__parent_name)
                            .map(|__s| __s.trim_start_matches('.').to_string())
                            .unwrap_or_default()
                    };
                    let __entry = if __path.is_empty() {
                        __call.repr()
                    } else {
                        __call.repr_named(&format!("call.{}", __path))
                    };
                    __p.inner.borrow_mut().mock_calls.push(__entry);
                    __cur = __p;
                }
                None => break,
            }
        }
    }
    fn apply(&self) -> __XlateMock {
        let __side = self.inner.borrow().side.clone();
        match __side {
            Some(__XlateMockSide::Exc(kind, msg)) => __xlate_raise(&kind, msg),
            Some(__XlateMockSide::List(items)) => {
                if items.is_empty() {
                    let kind = self.inner.borrow().kind.clone();
                    if kind == "AsyncMock" {
                        __xlate_raise("StopAsyncIteration", String::new());
                    } else {
                        __xlate_raise("StopIteration", String::new());
                    }
                }
                let mut __items = items;
                let __first = __items.remove(0);
                self.inner.borrow_mut().side = Some(__XlateMockSide::List(__items));
                match __first {
                    __XlateMockSideItem::Py(__v) => Self::from_pyval(__v),
                    __XlateMockSideItem::Mock(__m) => __m,
                    __XlateMockSideItem::Exc(kind, msg) => __xlate_raise(&kind, msg),
                    __XlateMockSideItem::Default => self.return_value(),
                }
            }
            None => self.return_value(),
        }
    }
    fn call(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) -> __XlateMock {
        let __call = __XlateCall::new(args, kwargs);
        self.inner.borrow_mut().calls.push(__call.clone());
        self.record_mock_call(&__call);
        let kind = self.inner.borrow().kind.clone();
        if kind == "AsyncMock" {
            let __pending =
                Self::new_named("AsyncMock", &format!("{}()", self.inner.borrow().name));
            __pending.inner.borrow_mut().pending = Some((self.clone(), __call));
            __pending
        } else {
            self.apply()
        }
    }
    fn call_count(&self) -> i64 {
        self.inner.borrow().calls.len() as i64
    }
    fn await_count(&self) -> i64 {
        self.inner.borrow().awaits.len() as i64
    }
    fn called(&self) -> bool {
        !self.inner.borrow().calls.is_empty()
    }
    fn call_args(&self) -> __XlateCall {
        self.inner
            .borrow()
            .calls
            .last()
            .cloned()
            .unwrap_or_else(__XlateCall::none)
    }
    fn await_args(&self) -> __XlateCall {
        self.inner
            .borrow()
            .awaits
            .last()
            .cloned()
            .unwrap_or_else(__XlateCall::none)
    }
    fn call_args_list(&self) -> Vec<__XlateCall> {
        self.inner.borrow().calls.clone()
    }
    fn await_args_list(&self) -> Vec<__XlateCall> {
        self.inner.borrow().awaits.clone()
    }
    fn reset_mock(&self) {
        {
            let mut __inner = self.inner.borrow_mut();
            __inner.calls.clear();
            __inner.awaits.clear();
            __inner.mock_calls.clear();
        }
        let __children: Vec<__XlateMock> = self.inner.borrow().attrs.values().cloned().collect();
        for __c in __children {
            __c.reset_mock();
        }
    }
    fn mock_name(&self) -> String {
        self.inner.borrow().mock_name.clone()
    }
    fn fail(&self, msg: String) -> ! {
        __xlate_raise("AssertionError", msg)
    }
    fn assert_called(&self) {
        if self.inner.borrow().calls.is_empty() {
            self.fail(format!(
                "Expected '{}' to have been called.",
                self.mock_name()
            ));
        }
    }
    fn assert_called_once(&self) {
        let __n = self.call_count();
        if __n != 1 {
            let mut __msg = format!(
                "Expected '{}' to have been called once. Called {} times.",
                self.mock_name(),
                __n
            );
            let __mc = self.inner.borrow().mock_calls.clone();
            if !__mc.is_empty() {
                __msg.push_str(&format!("\nCalls: [{}].", __mc.join(", ")));
            }
            self.fail(__msg);
        }
    }
    fn assert_not_called(&self) {
        let __calls = self.inner.borrow().calls.clone();
        if !__calls.is_empty() {
            self.fail(format!(
                "Expected '{}' to not have been called. Called {} times.\nCalls: [{}].",
                self.mock_name(),
                __calls.len(),
                __calls
                    .iter()
                    .map(|__c| __c.repr())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    fn assert_called_with(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        let __actual = self.call_args();
        if __actual.is_none || !__expected.matches(&__actual) {
            self.fail(format!(
                "expected call not found.\nExpected: {}\n  Actual: {}",
                __expected.repr_named(&self.mock_name()),
                if __actual.is_none {
                    "not called.".to_string()
                } else {
                    __actual.repr_named(&self.mock_name())
                }
            ));
        }
    }
    fn assert_called_once_with(
        &self,
        args: Vec<__XlatePyVal>,
        kwargs: Vec<(String, __XlatePyVal)>,
    ) {
        let __n = self.call_count();
        if __n != 1 {
            self.fail(format!(
                "Expected '{}' to be called once. Called {} times.",
                self.mock_name(),
                __n
            ));
        }
        self.assert_called_with(args, kwargs);
    }
    fn assert_any_call(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        if !self
            .inner
            .borrow()
            .calls
            .iter()
            .any(|__c| __expected.matches(__c))
        {
            self.fail(format!(
                "{} call not found",
                __expected.repr_named(&self.mock_name())
            ));
        }
    }
    fn assert_awaited(&self) {
        if self.inner.borrow().awaits.is_empty() {
            self.fail(format!(
                "Expected {} to have been awaited.",
                self.mock_name()
            ));
        }
    }
    fn assert_awaited_once(&self) {
        let __n = self.await_count();
        if __n != 1 {
            self.fail(format!(
                "Expected {} to have been awaited once. Awaited {} times.",
                self.mock_name(),
                __n
            ));
        }
    }
    fn assert_not_awaited(&self) {
        let __n = self.await_count();
        if __n != 0 {
            self.fail(format!(
                "Expected {} to not have been awaited. Awaited {} times.",
                self.mock_name(),
                __n
            ));
        }
    }
    fn assert_awaited_with(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        let __actual = self.await_args();
        if __actual.is_none {
            self.fail(format!(
                "Expected await: {}\nNot awaited",
                __expected.repr_named(&self.mock_name())
            ));
        }
        if !__expected.matches(&__actual) {
            self.fail(format!(
                "expected await not found.\nExpected: {}\n  Actual: {}",
                __expected.repr_named(&self.mock_name()),
                __actual.repr_named(&self.mock_name())
            ));
        }
    }
    fn assert_awaited_once_with(
        &self,
        args: Vec<__XlatePyVal>,
        kwargs: Vec<(String, __XlatePyVal)>,
    ) {
        self.assert_awaited_once();
        self.assert_awaited_with(args, kwargs);
    }
    fn assert_any_await(&self, args: Vec<__XlatePyVal>, kwargs: Vec<(String, __XlatePyVal)>) {
        let __expected = __XlateCall::new(args, kwargs);
        if !self
            .inner
            .borrow()
            .awaits
            .iter()
            .any(|__c| __expected.matches(__c))
        {
            self.fail(format!(
                "{} await not found",
                __expected.repr_named(&self.mock_name())
            ));
        }
    }
    fn assert_has_calls(&self, __expected: Vec<__XlateCall>, __any_order: bool) {
        let __actual = self.inner.borrow().calls.clone();
        let __ok = if __any_order {
            __expected.len() == __actual.len()
                && __expected
                    .iter()
                    .all(|__e| __actual.iter().any(|__a| __e.matches(__a)))
        } else {
            __expected.len() <= __actual.len()
                && __actual.windows(__expected.len().max(1)).any(|__w| {
                    __expected
                        .iter()
                        .zip(__w.iter())
                        .all(|(__e, __a)| __e.matches(__a))
                })
                && (__expected.is_empty() || __actual.len() >= __expected.len())
        };
        if !__ok {
            self.fail(format!(
                "Calls not found.\nExpected: [{}]",
                __expected
                    .iter()
                    .map(|__c| __c.repr())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
    fn assert_has_awaits(&self, __expected: Vec<__XlateCall>, __any_order: bool) {
        let __actual = self.inner.borrow().awaits.clone();
        let __ok = if __any_order {
            __expected.len() == __actual.len()
                && __expected
                    .iter()
                    .all(|__e| __actual.iter().any(|__a| __e.matches(__a)))
        } else {
            !__expected.is_empty()
                && __actual.windows(__expected.len()).any(|__w| {
                    __expected
                        .iter()
                        .zip(__w.iter())
                        .all(|(__e, __a)| __e.matches(__a))
                })
        };
        if !__ok {
            self.fail(format!(
                "Awaits not found.\nExpected: [{}]",
                __expected
                    .iter()
                    .map(|__c| __c.repr())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
    }
}
impl std::future::Future for __XlateMock {
    type Output = __XlateMock;
    fn poll(
        self: std::pin::Pin<&mut Self>,
        __cx: &mut std::task::Context<'_>,
    ) -> std::task::Poll<Self::Output> {
        let _ = __cx;
        let __pending = self.inner.borrow_mut().pending.take();
        match __pending {
            Some((__source, __call)) => {
                self.inner.borrow_mut().awaited_done = true;
                __source.inner.borrow_mut().awaits.push(__call);
                std::task::Poll::Ready(__source.apply())
            }
            None => {
                if self.inner.borrow().awaited_done {
                    __xlate_raise(
                        "RuntimeError",
                        "cannot reuse already awaited coroutine".to_string(),
                    );
                }
                let kind = self.inner.borrow().kind.clone();
                __xlate_raise(
                    "TypeError",
                    format!("object {} can't be used in 'await' expression", kind),
                );
            }
        }
    }
}
// patch.object / patch.dict patchers over modelled targets: a
// mock attribute, or os.environ.  start() installs and returns
// the replacement (the environ mapping for patch.dict is
// represented by its snapshot value), stop() restores exactly
// what was there before, in LIFO order via addCleanup.
#[allow(dead_code)]
#[derive(Clone)]
struct __XlateMockPatcher {
    inner: std::rc::Rc<std::cell::RefCell<__XlateMockPatcherInner>>,
}
#[allow(dead_code)]
struct __XlateMockPatcherInner {
    target: Option<__XlateMock>,
    attr: String,
    replacement: Option<__XlateMock>,
    replacement_py: Option<__XlatePyVal>,
    env_values: Option<Vec<(String, String)>>,
    env_clear: bool,
    saved_env: Option<Vec<(String, String)>>,
    saved_mock: Option<Option<__XlateMock>>,
    saved_py: Option<Option<__XlatePyVal>>,
    active: bool,
}
impl std::fmt::Debug for __XlateMockPatcher {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<unittest.mock._patch object>")
    }
}
impl __XlateMockPatcher {
    fn for_mock_attr(target: __XlateMock, attr: &str, replacement: __XlateMock) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockPatcherInner {
                target: Some(target),
                attr: attr.to_string(),
                replacement: Some(replacement),
                replacement_py: None,
                env_values: None,
                env_clear: false,
                saved_env: None,
                saved_mock: None,
                saved_py: None,
                active: false,
            })),
        }
    }
    fn for_mock_attr_py(target: __XlateMock, attr: &str, replacement: __XlatePyVal) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockPatcherInner {
                target: Some(target),
                attr: attr.to_string(),
                replacement: None,
                replacement_py: Some(replacement),
                env_values: None,
                env_clear: false,
                saved_env: None,
                saved_mock: None,
                saved_py: None,
                active: false,
            })),
        }
    }
    fn for_env(values: Vec<(String, String)>, clear: bool) -> Self {
        Self {
            inner: std::rc::Rc::new(std::cell::RefCell::new(__XlateMockPatcherInner {
                target: None,
                attr: String::new(),
                replacement: None,
                replacement_py: None,
                env_values: Some(values),
                env_clear: clear,
                saved_env: None,
                saved_mock: None,
                saved_py: None,
                active: false,
            })),
        }
    }
    fn start(&self) -> __XlateMock {
        let mut __inner = self.inner.borrow_mut();
        if __inner.active {
            __xlate_raise("RuntimeError", "Patch is already started".to_string());
        }
        __inner.active = true;
        if let Some(__values) = __inner.env_values.clone() {
            let __saved: Vec<(String, String)> = std::env::vars().collect();
            if __inner.env_clear {
                for (__k, _) in &__saved {
                    std::env::remove_var(__k);
                }
            }
            for (__k, __v) in &__values {
                std::env::set_var(__k, __v);
            }
            __inner.saved_env = Some(__saved);
            let __now: Vec<(String, String)> = std::env::vars().collect();
            return __XlateMock::from_pyval(__XlatePyVal::Dict(
                __now
                    .into_iter()
                    .map(|(__k, __v)| (__XlatePyVal::Str(__k), __XlatePyVal::Str(__v)))
                    .collect(),
            ));
        }
        let __target = __inner.target.clone().unwrap();
        {
            let __t = __target.inner.borrow();
            __inner.saved_mock = Some(__t.attrs.get(&__inner.attr).cloned());
            __inner.saved_py = Some(__t.values.get(&__inner.attr).cloned());
        }
        let __attr = __inner.attr.clone();
        if let Some(__repl) = __inner.replacement.clone() {
            drop(__inner);
            __target.set_attr_mock(&__attr, __repl.clone());
            return __repl;
        }
        let __repl_py = __inner.replacement_py.clone().unwrap_or(__XlatePyVal::Null);
        drop(__inner);
        __target.set_attr_py(&__attr, __repl_py.clone());
        __XlateMock::from_pyval(__repl_py)
    }
    fn stop(&self) {
        let mut __inner = self.inner.borrow_mut();
        if !__inner.active {
            return;
        }
        __inner.active = false;
        if __inner.env_values.is_some() {
            if let Some(__saved) = __inner.saved_env.take() {
                let __current: Vec<String> = std::env::vars().map(|(__k, _)| __k).collect();
                for __k in &__current {
                    std::env::remove_var(__k);
                }
                for (__k, __v) in &__saved {
                    std::env::set_var(__k, __v);
                }
            }
            return;
        }
        let __target = __inner.target.clone().unwrap();
        let __attr = __inner.attr.clone();
        let __saved_mock = __inner.saved_mock.take().unwrap_or(None);
        let __saved_py = __inner.saved_py.take().unwrap_or(None);
        drop(__inner);
        {
            let mut __t = __target.inner.borrow_mut();
            match __saved_mock {
                Some(__m) => {
                    __t.attrs.insert(__attr.clone(), __m);
                }
                None => {
                    __t.attrs.remove(&__attr);
                }
            }
            match __saved_py {
                Some(__v) => {
                    __t.values.insert(__attr.clone(), __v);
                }
                None => {
                    __t.values.remove(&__attr);
                }
            }
        }
    }
}
#[allow(dead_code)]
struct __XlatePatchGuard {
    patcher: __XlateMockPatcher,
}
impl Drop for __XlatePatchGuard {
    fn drop(&mut self) {
        self.patcher.stop();
    }
}

#[allow(dead_code)]
fn __xlate_arg_to_json(__v: &__XlateArgValue) -> serde_json::Value {
    match __v {
        __XlateArgValue::Null => serde_json::Value::Null,
        __XlateArgValue::Suppress => serde_json::Value::String("==SUPPRESS==".to_string()),
        __XlateArgValue::Bool(__b) => serde_json::Value::Bool(*__b),
        __XlateArgValue::Int(__n) => serde_json::json!(*__n),
        __XlateArgValue::Float(__f) => serde_json::json!(*__f),
        __XlateArgValue::Str(__s) | __XlateArgValue::Path(__s) => {
            serde_json::Value::String(__s.clone())
        }
        __XlateArgValue::List(__xs) => {
            serde_json::Value::Array(__xs.iter().map(__xlate_arg_to_json).collect())
        }
        __XlateArgValue::Dict(__xs) => {
            let mut __map = serde_json::Map::new();
            for (__k, __val) in __xs {
                __map.insert(__k.clone(), __xlate_arg_to_json(__val));
            }
            serde_json::Value::Object(__map)
        }
        __XlateArgValue::Func(_) => serde_json::Value::String(__v.py_repr()),
    }
}
#[allow(dead_code)]
fn __xlate_arg_from_json(__v: &serde_json::Value) -> __XlateArgValue {
    match __v {
        serde_json::Value::Null => __XlateArgValue::Null,
        serde_json::Value::Bool(__b) => __XlateArgValue::Bool(*__b),
        serde_json::Value::Number(__n) => {
            if let Some(__i) = __n.as_i64() {
                __XlateArgValue::Int(__i)
            } else if let Some(__f) = __n.as_f64() {
                __XlateArgValue::Float(__f)
            } else {
                __XlateArgValue::Null
            }
        }
        serde_json::Value::String(__s) => __XlateArgValue::Str(__s.clone()),
        serde_json::Value::Array(__xs) => {
            __XlateArgValue::List(__xs.iter().map(__xlate_arg_from_json).collect())
        }
        serde_json::Value::Object(__map) => __XlateArgValue::Dict(
            __map
                .iter()
                .map(|(__k, __val)| (__k.clone(), __xlate_arg_from_json(__val)))
                .collect(),
        ),
    }
}
#[allow(dead_code)]
fn __xlate_args_to_json(__args: &__XlateArgs) -> serde_json::Value {
    let mut __map = serde_json::Map::new();
    for (__k, __v) in __args.snapshot() {
        __map.insert(__k, __xlate_arg_to_json(&__v));
    }
    serde_json::Value::Object(__map)
}
#[allow(dead_code)]
impl __XlateArgs {
    fn get_json(&self, __name: &str) -> serde_json::Value {
        __xlate_arg_to_json(&self.get_value(__name))
    }
    fn get_json_or(&self, __name: &str, __default: serde_json::Value) -> serde_json::Value {
        if self.has_attr(__name) {
            self.get_json(__name)
        } else {
            __default
        }
    }
}

// import asyncio (mapped)

// import hashlib (mapped)

// import hmac (mapped)

// UNIMPLEMENTED: import `importlib` has no Rust mapping (tests/test_music_activity_api.py:4:0)

// import json (mapped)

// import os (mapped)

// import secrets (mapped)

// import sys (mapped)

// import threading (mapped)

// import time (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_music_activity_api.py:11:0)

// import unittest (mapped)

// import types (SimpleNamespace mapped)

// from unittest.mock import patch (mapped)

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeCog {}
impl FakeCog {
    pub fn __xlate_placeholder() -> Self {
        Self {}
    }
    // UNIMPLEMENTED: function `activity_snapshot` has unannotated parameter(s): guild_id, is_playing, now (tests/test_music_activity_api.py:35:4)
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct FakeBot {
    pub guild: Option<Value>,
    pub coder_loop: Option<Value>,
}
impl FakeBot {
    pub fn __xlate_placeholder() -> Self {
        Self {
            guild: None,
            coder_loop: None,
        }
    }
    pub fn new(guild: Value) -> Self {
        let mut __this = Self {
            guild: None,
            coder_loop: None,
        };
        __this.guild = Some(guild);
        __this.coder_loop = None;
        __this
    }
    pub fn is_ready(&mut self) -> bool {
        true
    }
    pub fn get_guild<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `get_guild` has unannotated parameter `guild_id`")
    }
    pub fn get_cog<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `get_cog` has unannotated parameter `name`")
    }
}

pub struct MusicActivityApiTest {
    pub __base: __XlateTestCase,
    pub bot: FakeBot,
    pub client: Option<Value>,
    pub environment: __XlateMockPatcher,
}
impl MusicActivityApiTest {
    pub fn __xlate_placeholder() -> Self {
        Self {
            __base: __XlateTestCase::new(),
            bot: FakeBot::__xlate_placeholder(),
            client: None,
            environment: __XlateMockPatcher::for_env(Vec::new(), false),
        }
    }
    pub fn new() -> Self {
        let mut __this = Self {
            __base: __XlateTestCase::new(),
            bot: FakeBot::__xlate_placeholder(),
            client: None,
            environment: __XlateMockPatcher::for_env(Vec::new(), false),
        };
        __this
    }
    pub fn __xlate_run_cleanups(&mut self) -> Vec<(String, String)> {
        let mut __errs: Vec<(String, String)> = Vec::new();
        while let Some(__cleanup) = self.__base.cleanups.pop() {
            match __cleanup {
                __XlateCleanup::Named(__name) => {
                    let __res: Result<(), (String, String)> = match __name.as_str() {
                        "setUp" => __xlate_catch(|| {
                            self.setUp();
                        }),
                        "tearDown" => __xlate_catch(|| {
                            self.tearDown();
                        }),
                        "post_signed" => __xlate_catch(|| {
                            self.post_signed(
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                                todo!("UNIMPLEMENTED: cleanup method argument"),
                            );
                        }),
                        "valid_payload" => __xlate_catch(|| {
                            self.valid_payload();
                        }),
                        "test_hmac_authorized_state_contains_only_video_metadata" => {
                            __xlate_catch(|| {
                                self.test_hmac_authorized_state_contains_only_video_metadata();
                            })
                        }
                        "test_unsigned_or_wrong_path_requests_are_rejected" => {
                            __xlate_catch(|| {
                                self.test_unsigned_or_wrong_path_requests_are_rejected();
                            })
                        }
                        "test_nonce_replay_is_rejected" => __xlate_catch(|| {
                            self.test_nonce_replay_is_rejected();
                        }),
                        "test_only_members_in_the_same_voice_channel_can_read" => {
                            __xlate_catch(|| {
                                self.test_only_members_in_the_same_voice_channel_can_read();
                            })
                        }
                        "test_invalid_identifiers_are_rejected" => __xlate_catch(|| {
                            self.test_invalid_identifiers_are_rejected();
                        }),
                        _ => Ok(()),
                    };
                    if let Err(__e) = __res {
                        __errs.push(__e);
                    }
                }
                __XlateCleanup::Closure(__f) => {
                    if let Err(__e) = __xlate_catch(move || __f()) {
                        __errs.push(__e);
                    }
                }
            }
        }
        __errs
    }
    pub fn __classvar_loop() -> &'static std::sync::Mutex<Option<Value>> {
        static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Value>>> =
            std::sync::OnceLock::new();
        DATA.get_or_init(|| std::sync::Mutex::new(None))
    }
    pub fn __classvar_loop_thread() -> &'static std::sync::Mutex<Option<Value>> {
        static DATA: std::sync::OnceLock<std::sync::Mutex<Option<Value>>> =
            std::sync::OnceLock::new();
        DATA.get_or_init(|| std::sync::Mutex::new(None))
    }
    pub fn setUpClass() {
        *MusicActivityApiTest::__classvar_loop().lock().unwrap() = Some({
            let _ = (todo!("UNIMPLEMENTED: `asyncio.new_event_loop()` requires an async runtime (tokio/async-std) and is unsupported"));
            serde_json::Value::Null
        });
        *MusicActivityApiTest::__classvar_loop_thread()
            .lock()
            .unwrap() = Some(serde_json::to_value(&(threading.Thread())).unwrap());
        MusicActivityApiTest::__classvar_loop_thread()
            .lock()
            .unwrap()
            .clone()
            .start();
    }
    pub fn tearDownClass() {
        MusicActivityApiTest::__classvar_loop()
            .lock()
            .unwrap()
            .clone()
            .call_soon_threadsafe(
                (MusicActivityApiTest::__classvar_loop()
                    .lock()
                    .unwrap()
                    .clone())
                .as_ref()
                .and_then(|__v| __v.get("stop"))
                .cloned()
                .unwrap_or(serde_json::Value::Null),
            );
        MusicActivityApiTest::__classvar_loop_thread()
            .lock()
            .unwrap()
            .clone()
            .join();
        MusicActivityApiTest::__classvar_loop()
            .lock()
            .unwrap()
            .clone()
            .close();
    }
    pub fn setUp(&mut self) {
        let mut channel = __XlateNamespace::new(vec![(
            "id".to_string(),
            serde_json::to_value(&(MusicActivityApiTest::channel_id)).unwrap(),
        )]);
        let mut member = __XlateNamespace::new(vec![
            (
                "id".to_string(),
                serde_json::to_value(&(MusicActivityApiTest::user_id)).unwrap(),
            ),
            (
                "voice".to_string(),
                serde_json::to_value(
                    &(__XlateNamespace::new(vec![(
                        "channel".to_string(),
                        serde_json::to_value(&(channel)).unwrap(),
                    )])),
                )
                .unwrap(),
            ),
        ]);
        let mut voice_client = __XlateNamespace::new(vec![
            (
                "channel".to_string(),
                serde_json::to_value(&(channel)).unwrap(),
            ),
            ("is_connected".to_string(), serde_json::Value::Null),
            ("is_playing".to_string(), serde_json::Value::Null),
        ]);
        let mut guild = __XlateNamespace::new(vec![
            (
                "id".to_string(),
                serde_json::to_value(&(MusicActivityApiTest::guild_id)).unwrap(),
            ),
            ("get_member".to_string(), serde_json::Value::Null),
            (
                "voice_client".to_string(),
                serde_json::to_value(&(voice_client)).unwrap(),
            ),
        ]);
        self.bot = FakeBot::new(serde_json::to_value(&(guild)).unwrap());
        self.bot.coder_loop = MusicActivityApiTest::__classvar_loop()
            .lock()
            .unwrap()
            .clone();
        keep_alive._bot = self.bot;
        keep_alive._used_nonces.clear();
        keep_alive._activity_requests.clear();
        self.client = Some(serde_json::to_value(&(keep_alive.app.test_client())).unwrap());
        self.environment = __XlateMockPatcher::for_env(
            vec![(
                "CODER_SERVICE_SHARED_SECRET".to_string(),
                MusicActivityApiTest::secret.to_string(),
            )],
            false,
        );
        (self.environment).start();
        {
            let __cleanup_recv = (self.environment).clone();
            self.__base
                .cleanups
                .push(__XlateCleanup::Closure(Box::new(move || {
                    __cleanup_recv.stop();
                })));
        };
    }
    pub fn tearDown(&mut self) {
        keep_alive._bot = ();
    }
    // UNIMPLEMENTED: return type of `post_signed` cannot be determined uniquely from its return statements (tests/test_music_activity_api.py:103:4)
    pub fn valid_payload(&mut self) -> Value {
        serde_json::Value::Object(
            vec![
                (
                    ("guild_id").to_string(),
                    serde_json::to_value(&(format!("{}", MusicActivityApiTest::guild_id))).unwrap(),
                ),
                (
                    ("channel_id").to_string(),
                    serde_json::to_value(&(format!("{}", MusicActivityApiTest::channel_id)))
                        .unwrap(),
                ),
                (
                    ("user_id").to_string(),
                    serde_json::to_value(&(format!("{}", MusicActivityApiTest::user_id))).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    }
    pub fn test_hmac_authorized_state_contains_only_video_metadata(&mut self) {
        let mut response = self.post_signed(
            &(self.valid_payload()),
            (),
            Some("/internal/activity/music-state".to_string()),
            (),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        let mut data = response.get_json();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertNotIn: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_unsigned_or_wrong_path_requests_are_rejected(&mut self) {
        let mut response = self.client.post("/internal/activity/music-state");
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        response = self.post_signed(
            &(self.valid_payload()),
            (),
            Some("/internal/coder/run".to_string()),
            "/internal/activity/music-state".to_string(),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_nonce_replay_is_rejected(&mut self) {
        let mut nonce = __xlate_random_bytes(24 as usize)
            .iter()
            .map(|__b| format!("{:02x}", __b))
            .collect::<String>();
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_only_members_in_the_same_voice_channel_can_read(&mut self) {
        self.bot.guild.get_member = |_user_id| ();
        let mut response = self.post_signed(
            &(self.valid_payload()),
            (),
            Some("/internal/activity/music-state".to_string()),
            (),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub fn test_invalid_identifiers_are_rejected(&mut self) {
        let mut payload = self.valid_payload();
        payload["channel_id"] = serde_json::to_value(&("not-a-snowflake")).unwrap();
        let mut response = self.post_signed(
            &(payload),
            (),
            Some("/internal/activity/music-state".to_string()),
            (),
        );
        todo!(
            "UNIMPLEMENTED: assertEqual: argument type cannot be proven for assertion comparison"
        );
    }
    pub const guild_id: i64 = 100000000000000001;
    pub const channel_id: i64 = 100000000000000002;
    pub const user_id: i64 = 100000000000000003;
    pub const secret: &'static str = "activity-test-secret";
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _previous_coder_service = sys.modules.get("core.general.ai.coder_service");
        if _previous_coder_service.is_none() {
            let mut coder_service_stub =
                todo!("UNIMPLEMENTED: `types.ModuleType()` has no Rust equivalent");
            async fn _unused_reply(_args: Vec<Value>, _kwargs: HashMap<String, Value>) {
                __xlate_raise(
                    "AssertionError",
                    format!(
                        "{}",
                        "Activity state requests must never call the AI service"
                    ),
                );
            }
            coder_service_stub.reply = _unused_reply;
            // UNIMPLEMENTED: assignment target is unsupported (tests/test_music_activity_api.py:25:4)
        }
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<()> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    let mut keep_alive = importlib.import_module("keep_alive");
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
                    __try_pend_2 = Some(__payload);
                }
            }
            if _previous_coder_service.is_none() {
                sys.modules.pop("core.general.ai.coder_service", ());
            }
            if let Some(__p) = __try_pend_2 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_1 {
                return;
            }
        }
        {
            let __ut_opts = __xlate_parse_test_argv(None, None, None, None);
            let mut __ut_result = __XlateTestResult::new(&__ut_opts);
            for __ut_name in __ut_opts.names.clone() {
                if !__xlate_test_name_known(
                    &__ut_opts,
                    &__ut_name,
                    "tests.test_music_activity_api",
                    &[(
                        "MusicActivityApiTest",
                        &[
                            "test_hmac_authorized_state_contains_only_video_metadata",
                            "test_invalid_identifiers_are_rejected",
                            "test_nonce_replay_is_rejected",
                            "test_only_members_in_the_same_voice_channel_can_read",
                            "test_unsigned_or_wrong_path_requests_are_rejected",
                        ],
                    )],
                ) {
                    __ut_result.failed_test(&__ut_name, "tests.test_music_activity_api");
                }
            }
            if (__xlate_test_selected(
                &__ut_opts,
                "tests.test_music_activity_api",
                "MusicActivityApiTest",
                "test_hmac_authorized_state_contains_only_video_metadata",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_music_activity_api",
                "MusicActivityApiTest",
                "test_invalid_identifiers_are_rejected",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_music_activity_api",
                "MusicActivityApiTest",
                "test_nonce_replay_is_rejected",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_music_activity_api",
                "MusicActivityApiTest",
                "test_only_members_in_the_same_voice_channel_can_read",
            ) || __xlate_test_selected(
                &__ut_opts,
                "tests.test_music_activity_api",
                "MusicActivityApiTest",
                "test_unsigned_or_wrong_path_requests_are_rejected",
            )) && !__ut_result.should_stop()
            {
                let __ut_class_skip: Option<String> = None;
                let mut __ut_class_ok = true;
                if __ut_class_skip.is_none() {
                    let __ut_res = __xlate_catch(|| {
                        MusicActivityApiTest::setUpClass();
                    });
                    if let Err((__kind, __msg)) = __ut_res {
                        __ut_result.class_error(
                            "setUpClass (tests.test_music_activity_api.MusicActivityApiTest)",
                            &__kind,
                            &__msg,
                        );
                        __ut_class_ok = false;
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_music_activity_api",
                        "MusicActivityApiTest",
                        "test_hmac_authorized_state_contains_only_video_metadata",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_hmac_authorized_state_contains_only_video_metadata (tests.test_music_activity_api.MusicActivityApiTest.test_hmac_authorized_state_contains_only_video_metadata)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_hmac_authorized_state_contains_only_video_metadata (tests.test_music_activity_api.MusicActivityApiTest.test_hmac_authorized_state_contains_only_video_metadata)", "tests.test_music_activity_api.MusicActivityApiTest.test_hmac_authorized_state_contains_only_video_metadata", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MusicActivityApiTest::new();
                        __ut_case.__base.test_id = "tests.test_music_activity_api.MusicActivityApiTest.test_hmac_authorized_state_contains_only_video_metadata".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_hmac_authorized_state_contains_only_video_metadata();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_hmac_authorized_state_contains_only_video_metadata (tests.test_music_activity_api.MusicActivityApiTest.test_hmac_authorized_state_contains_only_video_metadata)", "tests.test_music_activity_api.MusicActivityApiTest.test_hmac_authorized_state_contains_only_video_metadata", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_music_activity_api",
                        "MusicActivityApiTest",
                        "test_invalid_identifiers_are_rejected",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_invalid_identifiers_are_rejected (tests.test_music_activity_api.MusicActivityApiTest.test_invalid_identifiers_are_rejected)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_invalid_identifiers_are_rejected (tests.test_music_activity_api.MusicActivityApiTest.test_invalid_identifiers_are_rejected)", "tests.test_music_activity_api.MusicActivityApiTest.test_invalid_identifiers_are_rejected", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MusicActivityApiTest::new();
                        __ut_case.__base.test_id = "tests.test_music_activity_api.MusicActivityApiTest.test_invalid_identifiers_are_rejected".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_invalid_identifiers_are_rejected();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_invalid_identifiers_are_rejected (tests.test_music_activity_api.MusicActivityApiTest.test_invalid_identifiers_are_rejected)", "tests.test_music_activity_api.MusicActivityApiTest.test_invalid_identifiers_are_rejected", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_music_activity_api",
                        "MusicActivityApiTest",
                        "test_nonce_replay_is_rejected",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_nonce_replay_is_rejected (tests.test_music_activity_api.MusicActivityApiTest.test_nonce_replay_is_rejected)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_nonce_replay_is_rejected (tests.test_music_activity_api.MusicActivityApiTest.test_nonce_replay_is_rejected)", "tests.test_music_activity_api.MusicActivityApiTest.test_nonce_replay_is_rejected", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MusicActivityApiTest::new();
                        __ut_case.__base.test_id = "tests.test_music_activity_api.MusicActivityApiTest.test_nonce_replay_is_rejected".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_nonce_replay_is_rejected();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_nonce_replay_is_rejected (tests.test_music_activity_api.MusicActivityApiTest.test_nonce_replay_is_rejected)", "tests.test_music_activity_api.MusicActivityApiTest.test_nonce_replay_is_rejected", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_music_activity_api",
                        "MusicActivityApiTest",
                        "test_only_members_in_the_same_voice_channel_can_read",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_only_members_in_the_same_voice_channel_can_read (tests.test_music_activity_api.MusicActivityApiTest.test_only_members_in_the_same_voice_channel_can_read)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_only_members_in_the_same_voice_channel_can_read (tests.test_music_activity_api.MusicActivityApiTest.test_only_members_in_the_same_voice_channel_can_read)", "tests.test_music_activity_api.MusicActivityApiTest.test_only_members_in_the_same_voice_channel_can_read", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MusicActivityApiTest::new();
                        __ut_case.__base.test_id = "tests.test_music_activity_api.MusicActivityApiTest.test_only_members_in_the_same_voice_channel_can_read".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_only_members_in_the_same_voice_channel_can_read();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_only_members_in_the_same_voice_channel_can_read (tests.test_music_activity_api.MusicActivityApiTest.test_only_members_in_the_same_voice_channel_can_read)", "tests.test_music_activity_api.MusicActivityApiTest.test_only_members_in_the_same_voice_channel_can_read", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_ok
                    && !__ut_result.should_stop()
                    && __xlate_test_selected(
                        &__ut_opts,
                        "tests.test_music_activity_api",
                        "MusicActivityApiTest",
                        "test_unsigned_or_wrong_path_requests_are_rejected",
                    )
                {
                    let __ut_skip: Option<String> = __ut_class_skip.clone();
                    __ut_result.start_test("test_unsigned_or_wrong_path_requests_are_rejected (tests.test_music_activity_api.MusicActivityApiTest.test_unsigned_or_wrong_path_requests_are_rejected)");
                    if let Some(__ut_reason) = __ut_skip {
                        __ut_result.finish_test("test_unsigned_or_wrong_path_requests_are_rejected (tests.test_music_activity_api.MusicActivityApiTest.test_unsigned_or_wrong_path_requests_are_rejected)", "tests.test_music_activity_api.MusicActivityApiTest.test_unsigned_or_wrong_path_requests_are_rejected", "skip", "", &__ut_reason, &[], &[]);
                    } else {
                        let mut __ut_case = MusicActivityApiTest::new();
                        __ut_case.__base.test_id = "tests.test_music_activity_api.MusicActivityApiTest.test_unsigned_or_wrong_path_requests_are_rejected".to_string();
                        let mut __ut_outcome: &str = "ok";
                        let mut __ut_body = String::new();
                        let mut __ut_skip_reason = String::new();
                        let mut __ut_setup_ok = true;
                        let mut __ut_extra: Vec<(String, String, String)> = Vec::new();
                        let __ut_res = __xlate_catch(|| {
                            __ut_case.setUp();
                        });
                        if let Err((__kind, __msg)) = __ut_res {
                            if __xlate_is_skip(&__kind) {
                                __ut_outcome = "skip";
                                __ut_skip_reason = __msg;
                            } else {
                                __ut_outcome = "error";
                                __ut_body = __xlate_exc_body(&__kind, &__msg);
                            }
                        }
                        if __ut_outcome != "ok" {
                            __ut_setup_ok = false;
                        }
                        if __ut_setup_ok {
                            if __ut_outcome != "ok" {
                                __ut_setup_ok = false;
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.test_unsigned_or_wrong_path_requests_are_rejected();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else if __kind == "AssertionError" {
                                    __ut_outcome = "fail";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                        }
                        if __ut_setup_ok {
                            let __ut_saved_outcome = __ut_outcome;
                            let __ut_saved_body = __ut_body.clone();
                            let __ut_saved_skip = __ut_skip_reason.clone();
                            __ut_outcome = "ok";
                            __ut_body = String::new();
                            let __ut_res = __xlate_catch(|| {
                                __ut_case.tearDown();
                            });
                            if let Err((__kind, __msg)) = __ut_res {
                                if __xlate_is_skip(&__kind) {
                                    __ut_outcome = "skip";
                                    __ut_skip_reason = __msg;
                                } else {
                                    __ut_outcome = "error";
                                    __ut_body = __xlate_exc_body(&__kind, &__msg);
                                }
                            }
                            if __ut_outcome == "ok" {}
                            if __ut_outcome == "error" {
                                __ut_extra.push((
                                    "error".to_string(),
                                    __ut_body.clone(),
                                    String::new(),
                                ));
                            } else if __ut_outcome == "skip" {
                                __ut_extra.push((
                                    "skip".to_string(),
                                    String::new(),
                                    __ut_skip_reason.clone(),
                                ));
                            }
                            __ut_outcome = __ut_saved_outcome;
                            __ut_body = __ut_saved_body;
                            __ut_skip_reason = __ut_saved_skip;
                        }
                        let __ut_cleanup_errs = __ut_case.__xlate_run_cleanups();
                        for (__kind, __msg) in __ut_cleanup_errs {
                            __ut_extra.push((
                                "error".to_string(),
                                __xlate_exc_body(&__kind, &__msg),
                                String::new(),
                            ));
                        }
                        let __ut_sub = std::mem::take(&mut __ut_case.__base.sub_failures);
                        __ut_result.finish_test("test_unsigned_or_wrong_path_requests_are_rejected (tests.test_music_activity_api.MusicActivityApiTest.test_unsigned_or_wrong_path_requests_are_rejected)", "tests.test_music_activity_api.MusicActivityApiTest.test_unsigned_or_wrong_path_requests_are_rejected", __ut_outcome, &__ut_body, &__ut_skip_reason, &__ut_sub, &__ut_extra);
                    }
                }
                if __ut_class_skip.is_none() && __ut_class_ok {
                    let __ut_res = __xlate_catch(|| {
                        MusicActivityApiTest::tearDownClass();
                    });
                    if let Err((__kind, __msg)) = __ut_res {
                        __ut_result.class_error(
                            "tearDownClass (tests.test_music_activity_api.MusicActivityApiTest)",
                            &__kind,
                            &__msg,
                        );
                    }
                }
            }
            let __ut_success = __ut_result.summary();
            if true {
                std::process::exit(
                    if __ut_result.tests_run == 0
                        && __ut_result.skipped == 0
                        && __ut_result.failures.is_empty()
                        && __ut_result.errors.is_empty()
                    {
                        5
                    } else if __ut_success {
                        0
                    } else {
                        1
                    },
                );
            }
            __XlateTestProgram {
                result: __XlateTestSummary {
                    success: __ut_success,
                    tests_run: __ut_result.tests_run,
                    failures: __ut_result.failures.len() as i64,
                    errors: __ut_result.errors.len() as i64,
                    skipped: __ut_result.skipped,
                },
            }
        };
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
