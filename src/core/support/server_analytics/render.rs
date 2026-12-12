//! サーバー分析の PIL レンダラ（白基調）。
//!
//! テーマは core/leaderboard_image.py に統一（薄グレーの背景・白カード・
//! 単一アクセント）。レイアウトは自前構成:
//! - Overview: ヘッダー → 4指標の横帯 → 日次推移エリアチャート →
//!   ランキング2列×2段（発言／絵文字／リアクションを受けた／メンション）
//! - Heatmap: 曜日（月–日）× 0–23 時のグリッド＋濃淡凡例
//!
//! 氏名はメンションではなくプレーンテキスト（core/general/user_names.py
//! の方針）。描画は純関数で、render_cached の LRU で再描画を抑える。

use std::collections::HashMap;

fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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
#[derive(Clone, Debug, Default)]
struct __XlateStringIO {
    buf: Vec<char>,
    pos: usize,
}
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self {
        Self {
            buf: init.as_ref().chars().collect(),
            pos: 0,
        }
    }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let chars: Vec<char> = s.as_ref().chars().collect();
        if chars.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, '\0');
        }
        for ch in &chars {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = *ch;
            } else {
                self.buf.push(*ch);
            }
            self.pos += 1;
        }
        chars.len() as i64
    }
    fn getvalue(&self) -> String {
        self.buf.iter().collect()
    }
    fn read(&mut self) -> String {
        if self.pos >= self.buf.len() {
            return String::new();
        }
        let out: String = self.buf[self.pos..].iter().collect();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> String {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return String::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out: String = self.buf[self.pos..end].iter().collect();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}
#[derive(Clone, Debug, Default)]
struct __XlateBytesIO {
    buf: Vec<u8>,
    pos: usize,
}
impl __XlateBytesIO {
    fn new(init: Vec<u8>) -> Self {
        Self { buf: init, pos: 0 }
    }
    fn write(&mut self, b: &[u8]) -> i64 {
        if b.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, 0u8);
        }
        for &byte in b {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = byte;
            } else {
                self.buf.push(byte);
            }
            self.pos += 1;
        }
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> {
        self.buf.clone()
    }
    fn read(&mut self) -> Vec<u8> {
        if self.pos >= self.buf.len() {
            return Vec::new();
        }
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> Vec<u8> {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return Vec::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out = self.buf[self.pos..end].to_vec();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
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

// import hashlib (mapped)

// import io (mapped)

// import dataclasses (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/support/server_analytics/render.py:19:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/support/server_analytics/render.py:21:0)

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached (core/support/server_analytics/render.py:23:0)

pub use crate::core::leaderboard_image::BG;
pub use crate::core::leaderboard_image::BOARD_W;
pub use crate::core::leaderboard_image::CARD_BORDER;
pub use crate::core::leaderboard_image::DEFAULT_ACCENT;
pub use crate::core::leaderboard_image::INK;
pub use crate::core::leaderboard_image::MUTE;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): board_safe_name, fit_text, fmt_int (core/support/server_analytics/render.py:24:0)

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): _card_rect, _darken, _font, _text_w, _tint (core/support/server_analytics/render.py:35:0)

pub use crate::core::support::server_analytics::metrics::Overview;

pub fn __data_ACCENT() -> &'static (i64, i64, i64) {
    static DATA: std::sync::OnceLock<(i64, i64, i64)> = std::sync::OnceLock::new();
    DATA.get_or_init(|| DEFAULT_ACCENT)
}

pub const MARGIN: i64 = 28;

pub const WEEKDAY_LABELS: &[&str] = &["月", "火", "水", "木", "金", "土", "日"];

pub const _EMOJI_FONT_SIZE: i64 = 109;

pub fn __global__emoji_font_cache() -> &'static std::sync::Mutex<()> {
    static DATA: std::sync::OnceLock<std::sync::Mutex<()>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| std::sync::Mutex::new(None))
}

pub fn _emoji_font() -> Option<bool> {
    if __global__emoji_font_cache()
        .lock()
        .unwrap()
        .clone()
        .is_none()
    {
        *__global__emoji_font_cache().lock().unwrap() = false;
        // project import `core.support` resolved via crate::
        let mut path = crate::core::support::data_paths::repo_root()
            .join("assets")
            .join("fonts")
            .join("NotoColorEmoji.ttf");
        if path.is_file() {
            // UNIMPLEMENTED: variable(s) assigned inside `try`/`except` (_emoji_font_cache) escape into enclosing scope (core/support/server_analytics/render.py:55:12)
        }
    }
    {
        let _ = ({
            let __v = (__global__emoji_font_cache().lock().unwrap().clone()).clone();
            if false {
                __v
            } else {
                ()
            }
        });
        None
    }
}

// UNIMPLEMENTED: function `_draw_emoji_key` has unannotated parameter(s): img, draw (core/support/server_analytics/render.py:63:0)

#[derive(Clone, Debug, PartialEq)]
pub struct OverviewImage {
    pub server_name: String,
    pub member_count: Option<i64>,
    pub started_at: String,
    pub overview: Overview,
    pub top_user_names: HashMap<i64, String>,
    pub top_reacted_names: HashMap<i64, String>,
    pub top_mentioned_names: HashMap<i64, String>,
}
impl std::fmt::Display for OverviewImage {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "OverviewImage(")?;
        write!(
            __f,
            "server_name='{}'",
            self.server_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "member_count={:?}", self.member_count)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "started_at='{}'",
            self.started_at.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "overview={:?}", self.overview)?;
        write!(__f, ", ")?;
        write!(__f, "top_user_names={:?}", self.top_user_names)?;
        write!(__f, ", ")?;
        write!(__f, "top_reacted_names={:?}", self.top_reacted_names)?;
        write!(__f, ", ")?;
        write!(__f, "top_mentioned_names={:?}", self.top_mentioned_names)?;
        write!(__f, ")")
    }
}
impl OverviewImage {
    pub fn new(
        server_name: String,
        member_count: Option<i64>,
        started_at: String,
        overview: Overview,
        top_user_names: HashMap<i64, String>,
        top_reacted_names: HashMap<i64, String>,
        top_mentioned_names: HashMap<i64, String>,
    ) -> Self {
        Self {
            server_name,
            member_count,
            started_at,
            overview,
            top_user_names,
            top_reacted_names,
            top_mentioned_names,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeatmapImage {
    pub server_name: String,
    pub started_at: String,
    pub period_start: String,
    pub period_end: String,
    pub matrix: Vec<Vec<i64>>,
}
impl std::fmt::Display for HeatmapImage {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "HeatmapImage(")?;
        write!(
            __f,
            "server_name='{}'",
            self.server_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "started_at='{}'",
            self.started_at.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "period_start='{}'",
            self.period_start.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "period_end='{}'",
            self.period_end.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "matrix={:?}", self.matrix)?;
        write!(__f, ")")
    }
}
impl HeatmapImage {
    pub fn __xlate_placeholder() -> Self {
        Self {
            server_name: String::new(),
            started_at: String::new(),
            period_start: String::new(),
            period_end: String::new(),
            matrix: Vec::new(),
        }
    }
    pub fn new(
        server_name: String,
        started_at: String,
        period_start: String,
        period_end: String,
        matrix: Vec<Vec<i64>>,
    ) -> Self {
        Self {
            server_name,
            started_at,
            period_start,
            period_end,
            matrix,
        }
    }
}

// UNIMPLEMENTED: function `_period_text` has unannotated parameter(s): start, end (core/support/server_analytics/render.py:111:0)

pub fn _started_text(started_at: String) -> String {
    if !(!(started_at).is_empty()) {
        return "".to_string();
    }
    format!(
        "収集開始 {}",
        __xlate_slice_str(&started_at, None, Some(10 as i64), None)
    )
}

// UNIMPLEMENTED: function `_draw_header` has unannotated parameter(s): draw (core/support/server_analytics/render.py:121:0)

pub fn render_overview_png(data: OverviewImage) -> Vec<u8> {
    let mut key = (
        "server_analytics_overview".to_string(),
        _overview_version(data),
    );
    render_cached(key, || _draw_overview(data))
}

pub fn _overview_version(data: OverviewImage) -> String {
    let mut ov = data.overview;
    let mut h = __XlateHash::new("sha1", b"");
    h.update(
        &format!(
            "{:?}",
            (
                data.server_name,
                data.member_count,
                data.started_at,
                ov.total_messages,
                ov.active_users,
                ov.voice_seconds,
                ov.new_members,
                ov.recorded_days,
                ov.daily.iter().cloned().collect::<Vec<_>>(),
                ov.top_users.iter().cloned().collect::<Vec<_>>(),
                ov.top_emojis.iter().cloned().collect::<Vec<_>>(),
                ov.top_reacted.iter().cloned().collect::<Vec<_>>(),
                ov.top_mentioned.iter().cloned().collect::<Vec<_>>(),
                {
                    let mut __v = data
                        .top_user_names
                        .iter()
                        .map(|(__k, __v)| (__k.clone(), __v.clone()))
                        .collect::<Vec<_>>()
                        .clone();
                    __v.sort();
                    if false {
                        __v.reverse();
                    }
                    __v
                }
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
                {
                    let mut __v = data
                        .top_reacted_names
                        .iter()
                        .map(|(__k, __v)| (__k.clone(), __v.clone()))
                        .collect::<Vec<_>>()
                        .clone();
                    __v.sort();
                    if false {
                        __v.reverse();
                    }
                    __v
                }
                .iter()
                .cloned()
                .collect::<Vec<_>>(),
                {
                    let mut __v = data
                        .top_mentioned_names
                        .iter()
                        .map(|(__k, __v)| (__k.clone(), __v.clone()))
                        .collect::<Vec<_>>()
                        .clone();
                    __v.sort();
                    if false {
                        __v.reverse();
                    }
                    __v
                }
                .iter()
                .cloned()
                .collect::<Vec<_>>()
            )
        )
        .encode("utf-8", "ignore"),
    );
    __xlate_slice_str(&h.hexdigest(), None, Some(16 as i64), None)
}

pub fn _draw_overview(data: OverviewImage) -> Vec<u8> {
    let mut ov = data.overview;
    let mut height = 162 + 108 + 24 + 46 + 190 + 24 + 600 + 46 + 30;
    let mut img = Image.new("RGB", (BOARD_W, height), BG);
    let mut draw = ImageDraw.Draw(img);
    let mut subtexts = vec![_period_text(ov.start, ov.end)];
    if data.member_count.is_some() {
        subtexts.push(format!("メンバー {}人", fmt_int(data.member_count)));
    }
    subtexts.push(_started_text(data.started_at));
    let mut y = _draw_header(draw, "サーバー分析".to_string(), data.server_name, subtexts);
    if ov.recorded_days == 0 {
        draw.text(
            (MARGIN, y + 30),
            "まだデータがありません。収集 ON 以降の活動から記録されます。",
        );
        let mut buf = __XlateBytesIO::new(Vec::new());
        img.save(buf, "PNG");
        return buf.getvalue();
    }
    y = _draw_snapshot(draw, ov, y);
    y = _draw_trend(draw, ov, y + 24);
    y = _draw_lists(draw, img, data, y + 24);
    if ov.recorded_days < 14 {
        draw.text(
            (MARGIN, y + 6),
            format!("収集開始からの {} 日分を表示しています。", ov.recorded_days),
        );
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf, "PNG");
    buf.getvalue()
}

// UNIMPLEMENTED: function `_draw_snapshot` has unannotated parameter(s): draw (core/support/server_analytics/render.py:189:0)

// UNIMPLEMENTED: function `_draw_trend` has unannotated parameter(s): draw (core/support/server_analytics/render.py:211:0)

// UNIMPLEMENTED: function `_draw_rank_list` has unannotated parameter(s): draw, img (core/support/server_analytics/render.py:252:0)

// UNIMPLEMENTED: function `_named_rows` has unannotated parameter(s): pairs (core/support/server_analytics/render.py:286:0)

// UNIMPLEMENTED: function `_draw_lists` has unannotated parameter(s): draw, img (core/support/server_analytics/render.py:296:0)

pub fn render_heatmap_png(data: HeatmapImage) -> Vec<u8> {
    let mut key = (
        "server_analytics_heatmap".to_string(),
        _heatmap_version(data),
    );
    render_cached(key, || _draw_heatmap(data))
}

pub fn _heatmap_version(data: HeatmapImage) -> String {
    let mut h = __XlateHash::new("sha1", b"");
    h.update(
        &format!(
            "{:?}",
            (
                data.server_name,
                data.started_at,
                data.period_start,
                data.period_end,
                data.matrix
                    .iter()
                    .cloned()
                    .map(|row| row.iter().cloned().collect::<Vec<_>>())
                    .into_iter()
                    .collect::<Vec<_>>()
            )
        )
        .encode("utf-8", "ignore"),
    );
    __xlate_slice_str(&h.hexdigest(), None, Some(16 as i64), None)
}

// UNIMPLEMENTED: return type of `_heat_color` cannot be determined uniquely from its return statements (core/support/server_analytics/render.py:333:0)

pub fn _draw_heatmap(data: HeatmapImage) -> Vec<u8> {
    let mut grid_top = 196;
    let mut label_w = 44;
    let mut cell_w = __floordiv(BOARD_W - MARGIN * 2 - label_w, 24);
    let mut cell_h = 40;
    let mut grid_h = cell_h * 7;
    let mut height = grid_top + grid_h + 84 + MARGIN;
    let mut img = Image.new("RGB", (BOARD_W, height), BG);
    let mut draw = ImageDraw.Draw(img);
    let mut subtexts = vec![
        format!(
            "{} – {}（直近14日・JST）",
            data.period_start, data.period_end
        ),
        _started_text(data.started_at),
    ];
    let mut y = _draw_header(
        draw,
        ("サーバー分析 ヒートマップ").to_string(),
        data.server_name,
        subtexts,
    );
    let mut matrix = {
        let __v = (data.matrix).clone();
        if !__v.is_empty() {
            __v
        } else {
            (0..7)
                .collect::<Vec<i64>>()
                .iter()
                .map(|_| {
                    let __seq = (vec![0]);
                    let __n = (24).max(0) as usize;
                    __seq
                        .iter()
                        .cloned()
                        .cycle()
                        .take(__seq.len() * __n)
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>()
        }
    };
    let mut peak = max(matrix.iter().cloned().map(|row| {
        if !(row).is_empty() {
            row.iter()
                .cloned()
                .reduce(|__a: i64, __b: i64| {
                    if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) {
                        __b
                    } else {
                        __a
                    }
                })
                .unwrap_or_else(|| {
                    __xlate_raise("ValueError", "max() arg is an empty sequence".to_string())
                })
        } else {
            0
        }
    })) || (0 != 0);
    let mut grid_x0 = MARGIN + label_w;
    let mut axis_font = _font(20);
    for hour in (0..24).step_by(3 as usize) {
        let mut label = format!("{}", hour);
        let mut x = grid_x0 + hour * cell_w + __floordiv(cell_w, 2);
        draw.text(
            (
                x - __truediv((_text_w(draw, label, axis_font) as f64), 2.0),
                grid_top - 28,
            ),
            label,
        );
    }
    let mut weekday_font = _font(24);
    for weekday in 0..7 {
        let mut cy = grid_top + weekday * cell_h;
        let mut label = WEEKDAY_LABELS[weekday as usize];
        draw.text((MARGIN + 6, cy + __floordiv(cell_h, 2) - 13), label);
        let mut row = if weekday < ((matrix).len() as i64) {
            __xlate_index(&matrix, weekday as i64)
        } else {
            {
                let __seq = (vec![0]);
                let __n = (24).max(0) as usize;
                __seq
                    .iter()
                    .cloned()
                    .cycle()
                    .take(__seq.len() * __n)
                    .collect::<Vec<_>>()
            }
        };
        for hour in 0..24 {
            let mut value = if hour < ((row).len() as i64) {
                __xlate_index(&row, hour as i64)
            } else {
                0
            };
            let mut ratio = if peak {
                __truediv((value as f64), (peak as f64))
            } else {
                0.0
            };
            let mut x0 = grid_x0 + hour * cell_w;
            draw.rounded_rectangle((x0 + 2, cy + 3, x0 + cell_w - 2, cy + cell_h - 3));
        }
    }
    let mut legend_y = grid_top + grid_h + 30;
    let mut legend_font = _font(22);
    draw.text((grid_x0, legend_y), "Less");
    let mut x = grid_x0 + _text_w(draw, "Less", legend_font) + 12;
    for ratio in {
        let __t = ((0.0, 0.2, 0.45, 0.7, 1.0));
        vec![
            __t.0.clone(),
            __t.1.clone(),
            __t.2.clone(),
            __t.3.clone(),
            __t.4.clone(),
        ]
        .into_iter()
    } {
        draw.rounded_rectangle((x, legend_y + 1, x + 26, legend_y + 23));
        x += 32;
    }
    draw.text((x + 4, legend_y), "More");
    if peak == 0 {
        draw.text(
            (grid_x0, legend_y + 40),
            "まだデータがありません。収集 ON 以降の活動から記録されます。",
        );
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf, "PNG");
    buf.getvalue()
}

fn main() {}
