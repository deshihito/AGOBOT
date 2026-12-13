//! !ai 用の添付ファイル検査とOpenAI互換画像入力の生成。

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

// import base64 (mapped)

// import io (mapped)

// UNIMPLEMENTED: import `mimetypes` has no Rust mapping (core/general/ai/ai_input.py:6:0)

// import zipfile (mapped)

// UNIMPLEMENTED: import `xml.etree.ElementTree` has no Rust mapping (core/general/ai/ai_input.py:8:0)

// typing import (Any) (erased)

pub fn __data_MAX_ATTACHMENT_BYTES() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 8 * 1024 * 1024)
}

pub fn __data_MAX_TOTAL_BYTES() -> &'static i64 {
    static DATA: std::sync::OnceLock<i64> = std::sync::OnceLock::new();
    DATA.get_or_init(|| 12 * 1024 * 1024)
}

pub const MAX_TEXT_CHARS: i64 = 24000;

pub const MAX_ATTACHMENTS: i64 = 4;

pub fn __data_IMAGE_TYPES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "image/jpeg".to_string(),
            "image/png".to_string(),
            "image/webp".to_string(),
        ])
    })
}

pub fn __data_TEXT_EXTENSIONS() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            ".txt".to_string(),
            ".md".to_string(),
            ".csv".to_string(),
            ".tsv".to_string(),
            ".json".to_string(),
            ".jsonl".to_string(),
            ".xml".to_string(),
            ".yaml".to_string(),
            ".yml".to_string(),
            ".log".to_string(),
            ".py".to_string(),
            ".js".to_string(),
            ".ts".to_string(),
            ".tsx".to_string(),
            ".jsx".to_string(),
            ".html".to_string(),
            ".css".to_string(),
            ".sql".to_string(),
            ".toml".to_string(),
            ".ini".to_string(),
            ".sh".to_string(),
            ".java".to_string(),
            ".c".to_string(),
            ".h".to_string(),
            ".cpp".to_string(),
            ".rs".to_string(),
            ".go".to_string(),
        ])
    })
}

pub const DOCX_MIME: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document";

pub const IMAGE_UNSUPPORTED_MESSAGE: &str =
    "選択中のモデルは画像入力に対応していません。画像対応モデルを選んでください。";

#[derive(Clone, Debug, serde::Serialize)]
pub struct AttachmentInputError {
    pub message: String,
}
impl AttachmentInputError {
    pub fn new(message: String) -> Self {
        Self { message }
    }
    pub fn __xlate_placeholder() -> Self {
        Self {
            message: String::new(),
        }
    }
}
impl std::fmt::Display for AttachmentInputError {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "{}", self.message)
    }
}

pub fn attachment_mime(attachment: &Value) -> String {
    let mut content_type = __xlate_index(
        &{
            let __m = 1;
            if __m < 0 {
                {
                    let __v = (attachment
                        .get("content_type")
                        .cloned()
                        .unwrap_or(serde_json::to_value(&(())).unwrap()))
                    .clone();
                    if {
                        let _ = (__v);
                        false
                    } {
                        __v
                    } else {
                        ""
                    }
                }
                .split(&";")
                .map(|__s| __s.to_string())
                .collect::<Vec<String>>()
            } else {
                {
                    let __v = (attachment
                        .get("content_type")
                        .cloned()
                        .unwrap_or(serde_json::to_value(&(())).unwrap()))
                    .clone();
                    if {
                        let _ = (__v);
                        false
                    } {
                        __v
                    } else {
                        ""
                    }
                }
                .splitn((__m + 1) as usize, &";")
                .map(|__s| __s.to_string())
                .collect::<Vec<String>>()
            }
        },
        0 as i64,
    )
    .to_lowercase();
    if !(content_type).is_empty() {
        return content_type;
    }
    mimetypes.guess_type(
        attachment
            .get("filename")
            .cloned()
            .unwrap_or(serde_json::to_value(&("")).unwrap()),
    )[0 as usize]
        || !("application/octet-stream").is_empty()
}

pub fn has_image_attachment(attachments: Vec<Value>) -> bool {
    attachments
        .iter()
        .any(|item| attachment_mime(&(*item)).starts_with(&"image/"))
}

pub async fn build_user_content(
    prompt: String,
    attachments: Vec<Value>,
    images_supported: bool,
) -> Value {
    if ((attachments).len() as i64) > MAX_ATTACHMENTS {
        __xlate_raise(
            "AttachmentInputError|ValueError|Exception",
            format!("{}", format!("添付は一度に{}個までです。", MAX_ATTACHMENTS)),
        );
    }
    let mut image_attachments = attachments
        .iter()
        .filter(|item| attachment_mime(&(**item)).starts_with(&"image/"))
        .map(|item| (*item).clone())
        .collect::<Vec<_>>();
    if __truthy(
        &({
            let __v = (image_attachments).clone();
            if !(__v).is_empty() {
                serde_json::to_value(&(!(images_supported))).unwrap()
            } else {
                serde_json::to_value(&(__v)).unwrap()
            }
        }),
    ) {
        __xlate_raise(
            "AttachmentInputError|ValueError|Exception",
            format!("{}", IMAGE_UNSUPPORTED_MESSAGE),
        );
    }
    let mut sections = if !(prompt.trim().to_string()).is_empty() {
        vec![prompt.trim().to_string()]
    } else {
        vec![]
    };
    let mut image_parts: Vec<Value> = Vec::<serde_json::Value>::new();
    let mut text_size = 0;
    let mut total_bytes = 0;
    for item in attachments {
        let mut filename = item
            .get("filename")
            .cloned()
            .unwrap_or(serde_json::to_value(&("添付ファイル")).unwrap());
        let mut mime = attachment_mime(&(item));
        let mut declared_size = ({
            let __v = (item
                .get("size")
                .cloned()
                .unwrap_or(serde_json::to_value(&(0)).unwrap()))
            .clone();
            if (__v != 0) {
                __v
            } else {
                0
            }
        } as i64);
        if declared_size > __data_MAX_ATTACHMENT_BYTES() {
            __xlate_raise(
                "AttachmentInputError|ValueError|Exception",
                format!("{}", format!("{}: 添付サイズは8MBまでです。", filename)),
            );
        }
        if __data_IMAGE_TYPES().contains(&mime) {
            let mut data = (item.read()).await;
            if ((data).len() as i64) > __data_MAX_ATTACHMENT_BYTES() {
                __xlate_raise(
                    "AttachmentInputError|ValueError|Exception",
                    format!("{}", format!("{}: 添付サイズは8MBまでです。", filename)),
                );
            }
            total_bytes += ((data).len() as i64);
            if total_bytes > __data_MAX_TOTAL_BYTES() {
                __xlate_raise(
                    "AttachmentInputError|ValueError|Exception",
                    format!("{}", "添付ファイルの合計サイズは12MBまでです。"),
                );
            }
            let mut encoded = {
                let __b = &__xlate_b64encode(&data, false);
                if !__b.is_ascii() {
                    __xlate_raise(
                        "UnicodeDecodeError",
                        "'ascii' codec can't decode byte".to_string(),
                    );
                }
                String::from_utf8(__b.to_vec()).unwrap()
            };
            image_parts.push(serde_json::Value::Object(
                vec![
                    (
                        ("type").to_string(),
                        serde_json::to_value(&("image_url")).unwrap(),
                    ),
                    (
                        ("image_url").to_string(),
                        (serde_json::Value::Object(
                            vec![(
                                ("url").to_string(),
                                serde_json::to_value(
                                    &(format!("data:{};base64,{}", mime, encoded)),
                                )
                                .unwrap(),
                            )]
                            .into_iter()
                            .collect(),
                        ))
                        .clone(),
                    ),
                ]
                .into_iter()
                .collect(),
            ));
            continue;
        }
        let mut suffix = if filename.contains(".") {
            format!(
                "{}{}",
                ".",
                __xlate_index(
                    &{
                        let __m = 1;
                        if __m < 0 {
                            filename
                                .rsplit(&".")
                                .map(|__s| __s.to_string())
                                .collect::<Vec<String>>()
                                .into_iter()
                                .rev()
                                .collect::<Vec<String>>()
                        } else {
                            let mut __v: Vec<String> = filename
                                .rsplitn((__m + 1) as usize, &".")
                                .map(|__s| __s.to_string())
                                .collect();
                            __v.reverse();
                            __v
                        }
                    },
                    -1 as i64
                )
                .to_lowercase()
            )
        } else {
            "".to_string()
        };
        let mut is_pdf = suffix.as_str() == ".pdf" || mime.as_str() == "application/pdf";
        let mut is_docx = suffix.as_str() == ".docx" || mime.as_str() == DOCX_MIME;
        if !__data_TEXT_EXTENSIONS().contains(&suffix)
            && !(mime.starts_with(&"text/"))
            && !(is_pdf)
            && !(is_docx)
        {
            __xlate_raise(
                "AttachmentInputError|ValueError|Exception",
                format!(
                    "{}",
                    format!(
                        "{}: 対応形式はJPG/PNG/WEBP画像、PDF、DOCX、テキスト系ファイルです。",
                        filename
                    )
                ),
            );
        }
        let mut data = (item.read()).await;
        if ((data).len() as i64) > __data_MAX_ATTACHMENT_BYTES() {
            __xlate_raise(
                "AttachmentInputError|ValueError|Exception",
                format!("{}", format!("{}: 添付サイズは8MBまでです。", filename)),
            );
        }
        total_bytes += ((data).len() as i64);
        if total_bytes > __data_MAX_TOTAL_BYTES() {
            __xlate_raise(
                "AttachmentInputError|ValueError|Exception",
                format!("{}", "添付ファイルの合計サイズは12MBまでです。"),
            );
        }
        if is_pdf {
            let mut text: String = String::new();
            {
                __xlate_install_exc_hook();
                let mut __try_ret_1: Option<Value> = None;
                let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_0 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                        // UNIMPLEMENTED: import `pypdf` has no Rust mapping (core/general/ai/ai_input.py:90:16)
                        text = (PdfReader(BytesIO(data))
                            .pages
                            .into_iter()
                            .map(|page| page.extract_text() || !("").is_empty()))
                        .collect::<Vec<_>>()
                        .join("\n");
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
                                let __h_res_3 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                        let exc: String = __exc.msg.clone();
                                        __xlate_raise(
                                            "AttachmentInputError|ValueError|Exception",
                                            format!(
                                                "{}",
                                                format!(
                                                    "{}: PDFからテキストを読み取れませんでした。",
                                                    filename
                                                )
                                            ),
                                        );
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
                    return __v;
                }
            }
            if !(!(text.trim().to_string()).is_empty()) {
                __xlate_raise(
                    "AttachmentInputError|ValueError|Exception",
                    format!(
                        "{}",
                        format!(
                            "{}: テキストを抽出できません。画像PDFは未対応です。",
                            filename
                        )
                    ),
                );
            }
        } else if is_docx {
            let mut text: String = String::new();
            {
                __xlate_install_exc_hook();
                let mut __try_ret_5: Option<Value> = None;
                let mut __try_pend_6: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_4 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<Value> {
                        let mut archive =
                            zip::ZipArchive::new(std::fs::File::open(BytesIO(data)).unwrap())
                                .unwrap();
                        if archive.getinfo("word/document.xml").file_size > MAX_TEXT_CHARS * 4 {
                            __xlate_raise(
                                "AttachmentInputError|ValueError|Exception",
                                format!(
                                    "{}",
                                    format!("{}: DOCX本文のサイズが大きすぎます。", filename)
                                ),
                            );
                        }
                        let mut xml_data = {
                            let mut __zf = archive.by_name("word/document.xml").unwrap();
                            let mut __zs = String::new();
                            std::io::Read::read_to_string(&mut __zf, &mut __zs).unwrap();
                            __zs
                        };
                        let mut root = ET.fromstring(xml_data);
                        text = (root
                            .iter("{http://schemas.openxmlformats.org/wordprocessingml/2006/main}p")
                            .into_iter()
                            .map(|node| node.itertext().join("")))
                        .collect::<Vec<_>>()
                        .join("\n");
                        None
                    }));
                match __try_res_4 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_5 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_7 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<Value> {
                                        let exc: String = __exc.msg.clone();
                                        __xlate_raise(
                                            "AttachmentInputError|ValueError|Exception",
                                            format!(
                                                "{}",
                                                format!(
                                                    "{}: DOCXからテキストを読み取れませんでした。",
                                                    filename
                                                )
                                            ),
                                        );
                                        None
                                    }),
                                );
                                match __h_res_7 {
                                    Ok(__hr) => {
                                        __try_ret_5 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_6 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_6 = Some(__payload);
                            }
                        } else {
                            __try_pend_6 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_6 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_5 {
                    return __v;
                }
            }
        } else {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (text) escape into enclosing scope (core/general/ai/ai_input.py:110:12)
        }
        if text_size + ((text).len() as i64) > MAX_TEXT_CHARS {
            __xlate_raise(
                "AttachmentInputError|ValueError|Exception",
                format!("{}", "テキスト添付の合計は24,000文字までです。"),
            );
        }
        text_size += ((text).len() as i64);
        sections.push(format!("【添付ファイル: {}】\n{}", filename, text));
    }
    sections.push(
        (if !(!(sections).is_empty()) {
            "添付内容を確認して回答してください。"
        } else {
            ""
        })
        .to_string(),
    );
    let mut text_content = (sections
        .iter()
        .cloned()
        .filter(|section| !(section).is_empty())
        .map(|section| section))
    .collect::<Vec<_>>()
    .join("\n\n");
    if !(!(image_parts).is_empty()) {
        return serde_json::to_value(&(text_content)).unwrap();
    }
    {
        let mut __star_8: Vec<serde_json::Value> = Vec::new();
        __star_8.push(serde_json::Value::Object(
            vec![
                (
                    ("type").to_string(),
                    serde_json::to_value(&("text")).unwrap(),
                ),
                (
                    ("text").to_string(),
                    serde_json::to_value(&(text_content)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        ));
        __star_8.extend(image_parts.iter().cloned());
        __star_8
    }
}

fn main() {}
