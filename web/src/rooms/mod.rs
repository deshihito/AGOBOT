//! ルーム系 API（balku / online）のサーバー側ストア。
//!
//! 原本: deshihito/BOT web/lib/balku/balku-server.ts / web/lib/online/server.ts
//! 状態の正本は Bot API の bot_kv（namespace balku_rooms / online_rooms、
//! キーはルームコード）。初回アクセスで一括ロードし、以後はメモリ上で
//! 保持して変更のたびに kv へ書き戻す（原本と同じ方式）。
//! Bot API 未設定ならメモリのみで動作する。
//!
//! 直列化は原本の promise chain の代わりにストア単位の Mutex で行う
//! （操作はすべて Mutex の内側で完結させ、revision を単調増加させる）。

pub mod balku;
pub mod online;

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::db::bot_api::BotApiClient;

/// ルーム操作のエラー。Known は原本のステータス＋文言をそのまま返す用、
/// Internal はルート側のフォールバック文言（500）で包む用。
#[derive(Debug)]
pub enum RoomError {
    Known(u16, String),
    Internal(String),
}

impl RoomError {
    pub fn known(status: u16, message: impl Into<String>) -> RoomError {
        RoomError::Known(status, message.into())
    }
    pub fn not_found(message: impl Into<String>) -> RoomError {
        RoomError::Known(404, message.into())
    }
    pub fn bad_request(message: impl Into<String>) -> RoomError {
        RoomError::Known(400, message.into())
    }
    pub fn forbidden(message: impl Into<String>) -> RoomError {
        RoomError::Known(403, message.into())
    }
    pub fn conflict(message: impl Into<String>) -> RoomError {
        RoomError::Known(409, message.into())
    }
}

impl From<String> for RoomError {
    fn from(message: String) -> Self {
        RoomError::Internal(message)
    }
}

pub type RoomResult<T> = Result<T, RoomError>;

/// Date.now() 相当（Unix ミリ秒）。
pub fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

static RNG_COUNTER: AtomicU64 = AtomicU64::new(0);

fn rng_seed() -> u64 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0x9E37_79B9_7F4A_7C15);
    let counter = RNG_COUNTER.fetch_add(0x9E37_79B9_7F4A_7C15, Ordering::Relaxed);
    let mut seed =
        nanos ^ counter ^ (std::process::id() as u64).wrapping_mul(0x2545_F491_4F6C_DD1D);
    if seed == 0 {
        seed = 0x2545_F491_4F6C_DD1D;
    }
    seed
}

/// Math.random() 相当の一様乱数ジェネレータ（xorshift64*）。
pub fn new_rng() -> impl FnMut() -> f64 {
    let mut state = rng_seed();
    move || {
        state ^= state >> 12;
        state ^= state << 25;
        state ^= state >> 27;
        let value = state.wrapping_mul(0x2545_F491_4F6C_DD1D);
        (value >> 11) as f64 / (1u64 << 53) as f64
    }
}

/// crypto.randomBytes 相当のバイト列（/dev/urandom、失敗時は時刻シード）。
pub fn random_bytes(len: usize) -> Vec<u8> {
    let mut buf = vec![0u8; len];
    if let Ok(mut file) = std::fs::File::open("/dev/urandom") {
        use std::io::Read;
        if file.read_exact(&mut buf).is_ok() {
            return buf;
        }
    }
    let mut rng = new_rng();
    for byte in buf.iter_mut() {
        *byte = (rng() * 256.0).floor() as u8;
    }
    buf
}

/// 参加トークン: randomBytes(24) の base64url（パディングなし）。
pub fn new_player_token() -> String {
    base64_url_encode(&random_bytes(24))
}

fn base64_url_encode(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(ALPHABET[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(ALPHABET[(n >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            out.push(ALPHABET[n as usize & 63] as char);
        }
    }
    out
}

const ROOM_CODE_ALPHABET: &[u8; 31] = b"ABCDEFGHJKMNPQRSTUVWXYZ23456789";

/// ルームコード: 6 バイトを 31 文字アルファベットへ写像（原本と同じ）。
pub fn new_room_code() -> String {
    random_bytes(6)
        .iter()
        .map(|byte| ROOM_CODE_ALPHABET[(byte % 31) as usize] as char)
        .collect()
}

/// チャットメッセージ ID 用: バイト列の hex 表現（原本 randomBytes(6).toString("hex")）。
pub fn random_hex(len: usize) -> String {
    random_bytes(len)
        .iter()
        .map(|byte| format!("{:02x}", byte))
        .collect()
}

/// ルームストア一式（AppState に保持する）。
pub struct RoomStores {
    pub balku: balku::BalkuStore,
    pub online: online::OnlineStore,
}

impl RoomStores {
    pub fn new(bot_api: Option<BotApiClient>) -> RoomStores {
        RoomStores {
            balku: balku::BalkuStore::new(bot_api.clone()),
            online: online::OnlineStore::new(bot_api),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn token_and_code_formats() {
        let token = new_player_token();
        assert_eq!(token.len(), 32);
        assert!(token
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
        let code = new_room_code();
        assert_eq!(code.len(), 6);
        assert!(code
            .chars()
            .all(|c| ROOM_CODE_ALPHABET.contains(&(c as u8))));
        assert_eq!(random_hex(6).len(), 12);
    }
}
