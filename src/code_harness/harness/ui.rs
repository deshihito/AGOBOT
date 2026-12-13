//! Configuration Web UI for AGO CODE HARNESS.
//!
//! Local-only (127.0.0.1) stdlib HTTP server. Edits the same JSON config the
//! CLI uses, lists free models and sessions, and can start runs in the
//! background with a live log.

use std::path::PathBuf;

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
struct __XlateLock {
    state: std::sync::Mutex<bool>,
    cv: std::sync::Condvar,
}
impl __XlateLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new(false),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let mut g = self.state.lock().unwrap();
        while *g {
            g = self.cv.wait(g).unwrap();
        }
        *g = true;
        true
    }
    fn release(&self) {
        let mut g = self.state.lock().unwrap();
        if !*g {
            __xlate_raise("RuntimeError", "release unlocked lock".to_string());
        }
        *g = false;
        self.cv.notify_one();
    }
    fn locked(&self) -> bool {
        *self.state.lock().unwrap()
    }
}
struct __XlateRLock {
    state: std::sync::Mutex<(Option<std::thread::ThreadId>, usize)>,
    cv: std::sync::Condvar,
}
impl __XlateRLock {
    fn new() -> std::sync::Arc<Self> {
        std::sync::Arc::new(Self {
            state: std::sync::Mutex::new((None, 0)),
            cv: std::sync::Condvar::new(),
        })
    }
    fn acquire(&self) -> bool {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        loop {
            match g.0 {
                None => {
                    *g = (Some(me), 1);
                    return true;
                }
                Some(owner) if owner == me => {
                    g.1 += 1;
                    return true;
                }
                _ => {
                    g = self.cv.wait(g).unwrap();
                }
            }
        }
    }
    fn release(&self) {
        let me = std::thread::current().id();
        let mut g = self.state.lock().unwrap();
        if g.0 != Some(me) {
            __xlate_raise(
                "RuntimeError",
                "cannot release un-acquired lock".to_string(),
            );
        }
        g.1 -= 1;
        if g.1 == 0 {
            g.0 = None;
            self.cv.notify_one();
        }
    }
    fn locked(&self) -> bool {
        self.state.lock().unwrap().0.is_some()
    }
    fn _is_owned(&self) -> bool {
        self.state.lock().unwrap().0 == Some(std::thread::current().id())
    }
}
struct __XlateLockGuard {
    lock: std::sync::Arc<__XlateLock>,
}
impl Drop for __XlateLockGuard {
    fn drop(&mut self) {
        self.lock.release();
    }
}
struct __XlateRLockGuard {
    lock: std::sync::Arc<__XlateRLock>,
}
impl Drop for __XlateRLockGuard {
    fn drop(&mut self) {
        self.lock.release();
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

// from __future__ import annotations (compile-time only)

// import json (mapped)

// import threading (mapped)

// import uuid (mapped)

// UNIMPLEMENTED: import `http.server` has no Rust mapping (code-harness/harness/ui.py:12:0)

// import pathlib (mapped)

// UNIMPLEMENTED: project import `agent` has unresolved symbol(s): AgentRunner (code-harness/harness/ui.py:15:0)

pub use crate::code_harness::harness::config::save_config;
pub use crate::code_harness::harness::config::HarnessConfig;

pub use crate::code_harness::harness::deepai::DeepAIClient;
pub use crate::code_harness::harness::deepai::DeepAIError;

pub fn __global__RUNS() -> &'static std::sync::Mutex<Value> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<Value>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::sync::Mutex::new(serde_json::Value::Object(vec![].into_iter().collect()))
    })
}

pub fn __data__RUNS_LOCK() -> &'static std::sync::Arc<__XlateLock> {
    static DATA: std::sync::OnceLock<std::sync::Arc<__XlateLock>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| __XlateLock::new())
}

pub fn _start_run(
    cfg: crate::code_harness::harness::config::HarnessConfig,
    project: &PathBuf,
    task: String,
    profile_name: String,
    mode: String,
) -> String {
    let mut run_id = todo!("UNIMPLEMENTED: slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported");
    let mut state = serde_json::Value::Object(
        vec![
            (("id").to_string(), serde_json::to_value(&(run_id)).unwrap()),
            (
                ("status").to_string(),
                serde_json::to_value(&("running")).unwrap(),
            ),
            (
                ("log").to_string(),
                serde_json::to_value(&(Vec::<serde_json::Value>::new())).unwrap(),
            ),
            (("result").to_string(), serde_json::to_value(&(())).unwrap()),
        ]
        .into_iter()
        .collect(),
    );
    let __lock_0 = {
        let __l = (__data__RUNS_LOCK()).clone();
        __l.acquire();
        __XlateLockGuard { lock: __l }
    };
    {
        let __k = run_id;
        let __v = state;
        if let Some(__m) = __global__RUNS().lock().unwrap().as_object_mut() {
            __m.insert(__k.to_string(), __v);
        } else {
            __xlate_raise(
                "TypeError",
                "object does not support item assignment".to_string(),
            );
        }
    }
    drop(__lock_0);
    fn _log(line: String) {
        (state)
            .get("log")
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("'{}'", "log")))
            .clone()
            .push(format!("{}", line));
    }
    fn _work() {
        {
            __xlate_install_exc_hook();
            let mut __try_ret_2: Option<()> = None;
            let mut __try_pend_3: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_1 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                    let mut profile = {
                        let __v = (cfg.profile(profile_name)).clone();
                        if (__v).as_ref().is_some_and(|__x| true) {
                            __v.unwrap()
                        } else {
                            cfg.main
                        }
                    };
                    let mut runner = AgentRunner::new(cfg, project, (), _log, (), (), ());
                    let mut result =
                        runner.run(task, profile, mode, { None }, false, true, true, 0);
                    state["result"] = serde_json::to_value(
                        &(serde_json::Value::Object(
                            result
                                .as_object()
                                .unwrap()
                                .iter()
                                .map(|(__k, __v)| (__k.clone(), __v.clone()))
                                .collect::<Vec<(String, serde_json::Value)>>()
                                .iter()
                                .filter_map(|__comp_item| {
                                    let (k, v) = __comp_item.clone();
                                    Some((k, (v).clone()))
                                })
                                .collect::<serde_json::Map<_, _>>(),
                        )),
                    )
                    .unwrap();
                    state["status"] = serde_json::to_value(&("done")).unwrap();
                    None
                }));
            match __try_res_1 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_2 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                        let __exc = __exc.clone();
                        if __xlate_exc_matches(&__exc, "Exception") {
                            let __h_res_4 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                                || -> Option<()> {
                                    let exc: String = __exc.msg.clone();
                                    state["status"] = serde_json::to_value(&("failed")).unwrap();
                                    state["result"] = serde_json::to_value(
                                        &(serde_json::Value::Object(
                                            vec![(
                                                ("error").to_string(),
                                                serde_json::to_value(
                                                    &(format!("{}: {}", "str".to_string(), exc)),
                                                )
                                                .unwrap(),
                                            )]
                                            .into_iter()
                                            .collect(),
                                        )),
                                    )
                                    .unwrap();
                                    None
                                },
                            ));
                            match __h_res_4 {
                                Ok(__hr) => {
                                    __try_ret_2 = __hr;
                                }
                                Err(__hp) => {
                                    __try_pend_3 = Some(__hp);
                                }
                            }
                        } else {
                            __try_pend_3 = Some(__payload);
                        }
                    } else {
                        __try_pend_3 = Some(__payload);
                    }
                }
            }
            if let Some(__p) = __try_pend_3 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_2 {
                return;
            }
        }
    }
    threading.Thread().start();
    run_id
}

pub fn serve(
    cfg: crate::code_harness::harness::config::HarnessConfig,
    cfg_path: &PathBuf,
    project: &PathBuf,
    port: i64,
) {
    let mut state = serde_json::Value::Object(
        vec![
            (("cfg").to_string(), serde_json::to_value(&(cfg)).unwrap()),
            (
                ("models_cache").to_string(),
                serde_json::to_value(&(())).unwrap(),
            ),
        ]
        .into_iter()
        .collect(),
    );
    // UNIMPLEMENTED: class Handler: inheritance from BaseHTTPRequestHandler is not supported in v1 (code-harness/harness/ui.py:51:4)
    let mut server = ThreadingHTTPServer(("127.0.0.1".to_string(), port), Handler);
    println!(
        "AGO CODE HARNESS UI: http://127.0.0.1:{}/  (project: {}, config: {})",
        port,
        project.display(),
        cfg_path.display()
    );
    println!("{}", "Ctrl+C to stop.");
    {
        __xlate_install_exc_hook();
        let mut __try_ret_6: Option<()> = None;
        let mut __try_pend_7: Option<Box<dyn std::any::Any + Send>> = None;
        let __try_res_5 =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<()> {
                server.serve_forever();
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
                    if __xlate_exc_matches(&__exc, "KeyboardInterrupt") {
                        let __h_res_8 = std::panic::catch_unwind(std::panic::AssertUnwindSafe(
                            || -> Option<()> { None },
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

pub const HTML: &str = "<!DOCTYPE html>\n<html lang=\"ja\"><head><meta charset=\"utf-8\">\n<meta name=\"viewport\" content=\"width=device-width, initial-scale=1\">\n<title>AGO CODE HARNESS — 設定</title>\n<style>\n:root{--bg:#0f1115;--card:#171a21;--line:#2a2f3a;--tx:#e8eaf0;--mut:#9aa3b2;--acc:#5ea8ff}\n*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--tx);\nfont-family:system-ui,-apple-system,\"Hiragino Sans\",sans-serif}\nheader{padding:16px 20px;border-bottom:1px solid var(--line);display:flex;gap:12px;align-items:baseline}\nheader h1{font-size:18px;margin:0}header span{color:var(--mut);font-size:12px}\nmain{max-width:980px;margin:0 auto;padding:16px;display:grid;gap:16px}\n.card{background:var(--card);border:1px solid var(--line);border-radius:10px;padding:16px}\n.card h2{margin:0 0 12px;font-size:15px}\n.grid{display:grid;grid-template-columns:repeat(auto-fit,minmax(210px,1fr));gap:10px}\nlabel{display:block;font-size:12px;color:var(--mut);margin-bottom:4px}\ninput,select,textarea{width:100%;background:#0c0e12;color:var(--tx);border:1px solid var(--line);\nborder-radius:6px;padding:8px;font-size:13px}\ntextarea{min-height:64px;resize:vertical}\n.tools{display:flex;flex-wrap:wrap;gap:6px 12px;font-size:12px;color:var(--tx)}\n.tools label{display:flex;gap:4px;align-items:center;color:var(--tx);margin:0}\n.tools input{width:auto}\nbutton{background:var(--acc);color:#06121f;border:0;border-radius:6px;padding:9px 16px;\nfont-weight:600;cursor:pointer;font-size:13px}\nbutton.sub{background:#242a36;color:var(--tx)}\nbutton.danger{background:#3a2430;color:#ff9db0}\n.row{display:flex;gap:8px;align-items:center;flex-wrap:wrap}\n.mut{color:var(--mut);font-size:12px}\npre{background:#0c0e12;border:1px solid var(--line);border-radius:6px;padding:10px;\nmax-height:300px;overflow:auto;font-size:12px;white-space:pre-wrap}\n.subhead{display:flex;justify-content:space-between;align-items:center}\n.chk{display:flex;gap:6px;align-items:center;font-size:13px;color:var(--tx)}\n.chk input{width:auto}\n</style></head><body>\n<header><h1>AGO CODE HARNESS</h1><span id=\"cfgpath\"></span><span>free モデルのみ</span></header>\n<main>\n<section class=\"card\"><h2>タスク実行</h2>\n<div class=\"grid\">\n<div style=\"grid-column:1/-1\"><label>タスク</label><textarea id=\"run-task\" placeholder=\"例: utils.py の add 関数のバグを直してテストを通して\"></textarea></div>\n<div><label>プロファイル</label><select id=\"run-profile\"></select></div>\n<div><label>モード</label><select id=\"run-mode\">\n<option value=\"plan\">plan（計画のみ）</option>\n<option value=\"accept-edits\" selected>accept-edits</option>\n<option value=\"auto\">auto</option></select></div>\n</div>\n<div class=\"row\" style=\"margin-top:10px\"><button id=\"run-btn\">実行する</button>\n<span class=\"mut\" id=\"run-status\"></span></div>\n<pre id=\"run-log\" style=\"display:none\"></pre>\n</section>\n\n<section class=\"card\"><h2>メインエージェント</h2><div id=\"main-form\"></div></section>\n\n<section class=\"card\"><div class=\"subhead\"><h2>サブエージェント</h2>\n<button class=\"sub\" id=\"add-sub\">＋ 追加</button></div><div id=\"subs\"></div></section>\n\n<section class=\"card\"><h2>全体設定</h2><div class=\"grid\">\n<div><label>サブエージェント並行数</label><input type=\"number\" id=\"set-parallelism\" min=\"1\" max=\"8\"></div>\n<div><label>同一エラー打ち切り回数</label><input type=\"number\" id=\"set-sameerr\" min=\"1\" max=\"10\"></div>\n<div><label>コマンドタイムアウト（秒）</label><input type=\"number\" id=\"set-timeout\" min=\"10\" max=\"600\"></div>\n<div><label class=\"chk\"><input type=\"checkbox\" id=\"set-web\"> Web検索を有効にする</label></div>\n</div></section>\n\n<div class=\"row\"><button id=\"save\">設定を保存</button><span class=\"mut\" id=\"save-msg\"></span></div>\n\n<section class=\"card\"><h2>最近のセッション</h2><div id=\"sessions\" class=\"mut\">読み込み中…</div></section>\n</main>\n<datalist id=\"models\"></datalist>\n<script>\nconst ALL_TOOLS=[\"list_files\",\"read_file\",\"write_file\",\"edit_file\",\"search_code\",\"run_command\",\"web_search\",\"web_fetch\"];\nlet CFG=null, MODELS=[];\nconst $=id=>document.getElementById(id);\nfunction modelOptions(cur){\n  const ids=[...MODELS]; if(cur&&!ids.includes(cur)) ids.unshift(cur);\n  return ids.map(id=>`<option value=\"${id}\" ${id===cur?\"selected\":\"\"}>${id}</option>`).join(\"\");\n}\nfunction fillModelSelects(){\n  document.querySelectorAll('select[data-k=\"model\"]').forEach(sel=>{sel.innerHTML=modelOptions(sel.value)});\n}\nfunction profileForm(p, prefix){\n  const tools=ALL_TOOLS.map(t=>`<label><input type=\"checkbox\" data-p=\"${prefix}\" data-k=\"tool:${t}\" ${p.tools.includes(t)?\"checked\":\"\"}>${t}</label>`).join(\"\");\n  return `<div class=\"grid\">\n  <div><label>名前</label><input data-p=\"${prefix}\" data-k=\"name\" value=\"${p.name||\"\"}\"></div>\n  <div><label>役割</label><input data-p=\"${prefix}\" data-k=\"role\" value=\"${p.role||\"\"}\"></div>\n  <div><label>モデル（free から自動取得）</label><select data-p=\"${prefix}\" data-k=\"model\">${modelOptions(p.model||\"\")}</select></div>\n  <div><label>最大ステップ</label><input type=\"number\" data-p=\"${prefix}\" data-k=\"max_steps\" value=\"${p.max_steps||40}\"></div>\n  <div><label class=\"chk\"><input type=\"checkbox\" data-p=\"${prefix}\" data-k=\"enabled\" ${p.enabled?\"checked\":\"\"}> 有効</label></div>\n  <div style=\"grid-column:1/-1\"><label>使用ツール</label><div class=\"tools\">${tools}</div></div>\n  <div style=\"grid-column:1/-1\"><label>追加 system prompt</label><textarea data-p=\"${prefix}\" data-k=\"system_prompt_extra\">${p.system_prompt_extra||\"\"}</textarea></div>\n  </div>`;\n}\nfunction readProfile(prefix, base){\n  const q=s=>document.querySelector(`[data-p=\"${prefix}\"]${s}`);\n  const get=k=>document.querySelector(`[data-p=\"${prefix}\"][data-k=\"${k}\"]`);\n  const tools=ALL_TOOLS.filter(t=>{const el=document.querySelector(`[data-p=\"${prefix}\"][data-k=\"tool:${t}\"]`);return el&&el.checked});\n  return {name:get(\"name\").value, role:get(\"role\").value, model:get(\"model\").value,\n    enabled:get(\"enabled\").checked, max_steps:+get(\"max_steps\").value||40,\n    tools,\n    system_prompt_extra:get(\"system_prompt_extra\").value};\n}\nfunction render(){\n  $(\"main-form\").innerHTML=profileForm(CFG.main,\"main\");\n  $(\"subs\").innerHTML=CFG.subagents.map((s,i)=>`<div class=\"card\" style=\"margin-bottom:10px\">\n    <div class=\"subhead\"><strong>${s.name||(\"sub\"+i)}</strong>\n    <button class=\"danger\" onclick=\"delSub(${i})\">削除</button></div>${profileForm(s,\"sub\"+i)}</div>`).join(\"\");\n  $(\"set-parallelism\").value=CFG.settings.parallelism;\n  $(\"set-sameerr\").value=CFG.settings.same_error_limit;\n  $(\"set-timeout\").value=CFG.settings.command_timeout;\n  $(\"set-web\").checked=CFG.settings.web_search_enabled;\n  const names=[\"main\",...CFG.subagents.map(s=>s.name)];\n  $(\"run-profile\").innerHTML=names.map(n=>`<option>${n}</option>`).join(\"\");\n}\nfunction delSub(i){collect();CFG.subagents.splice(i,1);render()}\nfunction collect(){\n  CFG.main=readProfile(\"main\",CFG.main);\n  CFG.subagents=CFG.subagents.map((s,i)=>readProfile(\"sub\"+i,s));\n  CFG.settings.parallelism=+$(\"set-parallelism\").value||3;\n  CFG.settings.same_error_limit=+$(\"set-sameerr\").value||3;\n  CFG.settings.command_timeout=+$(\"set-timeout\").value||120;\n  CFG.settings.web_search_enabled=$(\"set-web\").checked;\n}\n$(\"add-sub\").onclick=()=>{collect();CFG.subagents.push({name:\"sub\"+(CFG.subagents.length+1),role:\"\",model:MODELS[0]||\"glm-5.3-flash\",enabled:true,max_steps:20,tools:[...ALL_TOOLS],system_prompt_extra:\"\"});render()};\n$(\"save\").onclick=async()=>{collect();\n  const r=await fetch(\"/api/config\",{method:\"POST\",headers:{\"Content-Type\":\"application/json\"},body:JSON.stringify({config:CFG})});\n  const j=await r.json();$(\"save-msg\").textContent=r.ok?(\"保存しました: \"+j.path):(\"エラー: \"+j.error)};\nlet pollTimer=null;\n$(\"run-btn\").onclick=async()=>{\n  const task=$(\"run-task\").value.trim();if(!task)return;\n  const r=await fetch(\"/api/run\",{method:\"POST\",headers:{\"Content-Type\":\"application/json\"},\n    body:JSON.stringify({task,profile:$(\"run-profile\").value,mode:$(\"run-mode\").value})});\n  const j=await r.json();if(!r.ok){$(\"run-status\").textContent=\"エラー: \"+j.error;return}\n  $(\"run-log\").style.display=\"block\";$(\"run-status\").textContent=\"実行中…\";\n  clearInterval(pollTimer);\n  pollTimer=setInterval(async()=>{\n    const rr=await fetch(\"/api/run/\"+j.run_id);const s=await rr.json();\n    $(\"run-log\").textContent=(s.log||[]).join(\"\\n\")+(s.result?(\"\\n\\n\"+JSON.stringify(s.result,null,1)):\"\");\n    if(s.status!==\"running\"){$(\"run-status\").textContent=\"状態: \"+s.status;clearInterval(pollTimer);loadSessions()}\n  },1500);\n};\nasync function loadSessions(){\n  const r=await fetch(\"/api/sessions\");const j=await r.json();\n  $(\"sessions\").innerHTML=j.sessions.length?j.sessions.map(s=>\n    `<div>${s.updated||\"\"} [${s.status||\"\"}] ${s.profile||\"\"}/${s.model||\"\"} — ${String(s.task||\"\").slice(0,80)}</div>`).join(\"\"):\"まだありません\";\n}\n(async()=>{\n  const r=await fetch(\"/api/config\");const j=await r.json();\n  CFG=j.config;$(\"cfgpath\").textContent=j.path;render();loadSessions();\n  try{const mr=await fetch(\"/api/models\");const mj=await mr.json();\n    MODELS=(mj.models||[]).map(m=>m.id);\n    fillModelSelects();\n  }catch(e){}\n})();\n</script></body></html>\n";

fn main() {}
