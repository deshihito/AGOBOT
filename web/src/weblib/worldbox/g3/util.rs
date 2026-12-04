//! JS 数値セマンティクスの小物（Math.floor / Number.isInteger 等）と
//! 乱数・UUID（原本の Math.random / crypto.randomUUID 相当）。

use std::sync::atomic::{AtomicU64, Ordering};

use serde_json::Value;

/// JS の `typeof v === "number" && Number.isFinite(v)`。
pub fn is_num(v: &Value) -> bool {
    v.as_f64().is_some_and(|n| n.is_finite())
}

/// 数値を f64 で取る（数値でなければ None）。
pub fn num(v: &Value) -> Option<f64> {
    v.as_f64().filter(|n| n.is_finite())
}

/// JS の Math.floor（数値でなければ None）。
pub fn floor(v: &Value) -> Option<f64> {
    num(v).map(|n| n.floor())
}

/// JS の Number.isInteger 相当（有限で小数部なし）。
pub fn is_integer(v: &Value) -> bool {
    num(v).is_some_and(|n| n.fract() == 0.0)
}

/// profile.ts の clampInt 相当。
pub fn clamp_int(v: &Value, min: i64, max: i64, fallback: i64) -> i64 {
    match num(v) {
        Some(n) => (n.floor() as i64).clamp(min, max),
        None => fallback,
    }
}

/// JS の文字列切り詰め（UTF-16 コードユニット数での slice）。
/// サロゲートペアの途中では切らない（JS は切りうるが実害のない範囲で近似）。
pub fn js_slice(s: &str, max_units: usize) -> String {
    let mut units = 0usize;
    let mut out = String::new();
    for ch in s.chars() {
        let w = ch.len_utf16();
        if units + w > max_units {
            break;
        }
        units += w;
        out.push(ch);
    }
    out
}

/// JS の制御文字除去（/[\\u0000-\\u001f\\u007f]/g → " "）。
pub fn strip_controls(s: &str) -> String {
    s.chars()
        .map(|c| {
            if (c as u32) < 0x20 || (c as u32) == 0x7f {
                ' '
            } else {
                c
            }
        })
        .collect()
}

static RAND_COUNTER: AtomicU64 = AtomicU64::new(0);

fn rand_bytes(buf: &mut [u8]) {
    // /dev/urandom を正とし、読めない環境では時刻+カウンタのハッシュで代替。
    if let Ok(mut f) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        if f.read_exact(buf).is_ok() {
            return;
        }
    }
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
        ^ RAND_COUNTER.fetch_add(0x9e3779b97f4a7c15, Ordering::Relaxed);
    let mut s = seed;
    for b in buf.iter_mut() {
        s ^= s << 13;
        s ^= s >> 7;
        s ^= s << 17;
        *b = (s >> 32) as u8;
    }
}

/// Math.random() 相当: [0, 1) の f64。
pub fn rand_f64() -> f64 {
    let mut b = [0u8; 8];
    rand_bytes(&mut b);
    let v = u64::from_le_bytes(b) >> 11;
    v as f64 / (1u64 << 53) as f64
}

/// crypto.randomUUID() 相当（v4 形式）。
pub fn random_uuid() -> String {
    let mut b = [0u8; 16];
    rand_bytes(&mut b);
    b[6] = (b[6] & 0x0f) | 0x40;
    b[8] = (b[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        b[0], b[1], b[2], b[3], b[4], b[5], b[6], b[7], b[8], b[9], b[10], b[11], b[12], b[13],
        b[14], b[15]
    )
}

/// 現在時刻（epoch ms）。原本 Date.now()。
pub fn now_ms() -> i64 {
    crate::db::bot_api::unix_ms_now()
}
