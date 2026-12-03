//! 背景透過・絵文字/スタンプ化のロジック部。
//! 元: core/general/bg_cutout.py
//!
//! 処理自体はユーザーのブラウザ側で実行される。このモジュールが担う
//! 純粋ロジックを移植する:
//! - 署名付き一時リンクのトークン（HMAC-SHA256、fastHTML と同形式）
//! - 結果表示の文面（_fmt_bytes / bgcut_result_text）
//! - 結果レコードの投稿計画（bgcut_result_post_plan）
//! - 発行クールダウンの残り時間計算
//!
//! 画像処理本体・KV 読み書き・ポーリング・Discord 配線は対象外。
//!
//! Python 版との差分:
//! - 署名鍵は環境変数からではなく引数で受ける（bgcut_signing_key が
//!   環境値の解釈だけを担う）。
//! - job_id の乱数生成は RngCore を注入する形にした
//!   （secrets.token_urlsafe(12) と同じ12バイト→16文字）。
//! - SHA-256 / HMAC / base64url は依存追加を避けて自前実装した
//!   （テストベクタと Python 原本のトークンで照合済み）。

use std::collections::BTreeMap;

pub const BG_CUTOUT_TTL_SECONDS: i64 = 60 * 60; // 一時リンクの有効期限（60分）
pub const BG_CUTOUT_COOLDOWN_SECONDS: f64 = 10.0; // 発行クールダウン
pub const BG_CUTOUT_POLL_SECONDS: f64 = 30.0; // 結果ポーリング間隔
/// 結果レコードの保持上限。トークン TTL（60分）＋投稿までの余裕。
pub const BG_CUTOUT_RESULT_TTL_SECONDS: f64 = BG_CUTOUT_TTL_SECONDS as f64 + 300.0;
pub const BG_CUTOUT_RESULTS_NAMESPACE: &str = "bgcut_results";
pub const BG_CUTOUT_TOKEN_VERSION: &str = "v1";
pub const BG_CUTOUT_DEFAULT_PUBLIC_BASE: &str = "https://agobot.app";

/// 用途の定義（キー -> 説明）。
pub const BG_CUTOUT_PURPOSES: &[(&str, &str)] = &[
    ("emoji", "絵文字用（256KB以下・最大128×128）"),
    ("sticker", "スタンプ用（512KB以下・320×320）"),
];

/// 用途キーかどうか。
pub fn is_bgcut_purpose(purpose: &str) -> bool {
    BG_CUTOUT_PURPOSES.iter().any(|(key, _)| *key == purpose)
}

// ============================================================
// SHA-256 / HMAC（依存追加を避けた自前実装）
// ============================================================

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

/// SHA-256 ダイジェスト。
pub fn sha256(data: &[u8]) -> [u8; 32] {
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = data.to_vec();
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    for block in padded.as_chunks::<64>().0 {
        let mut w = [0u32; 64];
        for i in 0..16 {
            w[i] = u32::from_be_bytes([
                block[i * 4],
                block[i * 4 + 1],
                block[i * 4 + 2],
                block[i * 4 + 3],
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
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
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
    let mut out = [0u8; 32];
    for (i, value) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&value.to_be_bytes());
    }
    out
}

/// HMAC-SHA256。
pub fn hmac_sha256(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block_key = [0u8; 64];
    if key.len() > 64 {
        let hashed = sha256(key);
        block_key[..32].copy_from_slice(&hashed);
    } else {
        block_key[..key.len()].copy_from_slice(key);
    }
    let mut inner = Vec::with_capacity(64 + message.len());
    inner.extend(block_key.iter().map(|b| b ^ 0x36));
    inner.extend_from_slice(message);
    let inner_hash = sha256(&inner);
    let mut outer = Vec::with_capacity(64 + 32);
    outer.extend(block_key.iter().map(|b| b ^ 0x5c));
    outer.extend_from_slice(&inner_hash);
    sha256(&outer)
}

/// 定数時間のバイト列比較（hmac.compare_digest 相当）。
fn compare_digest(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (x, y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

// ============================================================
// base64url（パディングなし）
// ============================================================

const B64URL_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// base64.urlsafe_b64encode から "=" を除いた形式。
pub fn b64url_encode(raw: &[u8]) -> String {
    let mut out = String::new();
    for chunk in raw.chunks(3) {
        let b0 = chunk[0] as u32;
        let b1 = *chunk.get(1).unwrap_or(&0) as u32;
        let b2 = *chunk.get(2).unwrap_or(&0) as u32;
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(B64URL_ALPHABET[(n >> 18) as usize & 63] as char);
        out.push(B64URL_ALPHABET[(n >> 12) as usize & 63] as char);
        if chunk.len() > 1 {
            out.push(B64URL_ALPHABET[(n >> 6) as usize & 63] as char);
        }
        if chunk.len() > 2 {
            out.push(B64URL_ALPHABET[n as usize & 63] as char);
        }
    }
    out
}

/// base64.urlsafe_b64decode（不足パディングを補う）。不正な入力は None。
pub fn b64url_decode(text: &str) -> Option<Vec<u8>> {
    let mut values = Vec::with_capacity(text.len());
    for ch in text.chars() {
        let value = match ch {
            'A'..='Z' => ch as u32 - 'A' as u32,
            'a'..='z' => ch as u32 - 'a' as u32 + 26,
            '0'..='9' => ch as u32 - '0' as u32 + 52,
            '-' => 62,
            '_' => 63,
            '=' => break,
            _ => return None,
        };
        values.push(value);
    }
    // Python 版は "=" * (-len % 4) を補ってからデコードする。
    if values.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(values.len() * 3 / 4);
    for chunk in values.chunks(4) {
        let mut n = 0u32;
        for (i, value) in chunk.iter().enumerate() {
            n |= value << (18 - 6 * i);
        }
        out.push((n >> 16) as u8);
        if chunk.len() > 2 {
            out.push((n >> 8) as u8);
        }
        if chunk.len() > 3 {
            out.push(n as u8);
        }
    }
    Some(out)
}

// ============================================================
// 署名付きトークン（v1.<payload>.<HMAC-SHA256>）
// ============================================================

/// 環境値から署名鍵を解釈する（未設定・空なら None）。
pub fn bgcut_signing_key(env_value: Option<&str>) -> Option<Vec<u8>> {
    let key = env_value.unwrap_or("").trim();
    if key.is_empty() {
        None
    } else {
        Some(key.as_bytes().to_vec())
    }
}

/// json.dumps(ensure_ascii=True) の文字列エスケープ。
fn json_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 || (c as u32) >= 0x7f => {
                // ensure_ascii: 非 ASCII は \uXXXX（サロゲートペア含む）。
                let mut buf = [0u16; 2];
                for unit in c.encode_utf16(&mut buf) {
                    out.push_str(&format!("\\u{unit:04x}"));
                }
            }
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// 発行情報を署名付きトークンに包み (token, expires_at) を返す。
/// job_id が None のときは12バイトの乱数から生成する。
#[allow(clippy::too_many_arguments)]
pub fn create_bgcut_token(
    key: &[u8],
    user_id: i64,
    purpose: &str,
    guild_id: i64,
    channel_id: i64,
    now: f64,
    job_id: Option<&str>,
    rng: &mut dyn rand::RngCore,
) -> (String, i64) {
    let issued = now as i64; // Python の int(now)（0方向への切り捨て）
    let expires_at = issued + BG_CUTOUT_TTL_SECONDS;
    let job = match job_id {
        Some(job) => job.to_string(),
        None => {
            let mut buf = [0u8; 12];
            rng.fill_bytes(&mut buf);
            b64url_encode(&buf)
        }
    };
    // json.dumps(payload, separators=(",", ":")) と同じ並び・形式。
    let payload = format!(
        "{{\"u\":{},\"p\":{},\"g\":{},\"c\":{},\"j\":{},\"exp\":{}}}",
        user_id,
        json_escape(purpose),
        guild_id,
        channel_id,
        json_escape(&job),
        expires_at
    );
    let signing_input = format!(
        "{}.{}",
        BG_CUTOUT_TOKEN_VERSION,
        b64url_encode(payload.as_bytes())
    );
    let signature = hmac_sha256(key, signing_input.as_bytes());
    (
        format!("{}.{}", signing_input, b64url_encode(&signature)),
        expires_at,
    )
}

/// 検証済みトークンのペイロード。
#[derive(Debug, Clone, PartialEq)]
pub struct BgcutPayload {
    pub user_id: Option<i64>,
    pub purpose: Option<String>,
    pub guild_id: Option<i64>,
    pub channel_id: Option<i64>,
    pub job_id: Option<String>,
    pub exp: f64,
}

/// トークンを検証し、ペイロードを返す。不正・期限切れは None。
/// 署名は定数時間比較、exp は unix 秒（exp <= now で失効）。
pub fn verify_bgcut_token(key: Option<&[u8]>, token: &str, now: f64) -> Option<BgcutPayload> {
    let key = key?;
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 || parts[0] != BG_CUTOUT_TOKEN_VERSION {
        return None;
    }
    let expected = hmac_sha256(key, format!("{}.{}", parts[0], parts[1]).as_bytes());
    let given = b64url_decode(parts[2])?;
    let payload_bytes = b64url_decode(parts[1])?;
    if given.len() != expected.len() || !compare_digest(&given, &expected) {
        return None;
    }
    let payload = parse_json(&String::from_utf8_lossy(&payload_bytes))?;
    let Json::Object(fields) = payload else {
        return None;
    };
    let get = |name: &str| {
        fields
            .iter()
            .find(|(key, _)| key == name)
            .map(|(_, value)| value)
    };
    let exp = match get("exp") {
        Some(Json::Int(value)) => *value as f64,
        Some(Json::Float(value)) => *value,
        _ => return None,
    };
    if exp <= now {
        return None;
    }
    let as_id = |value: Option<&Json>| match value {
        Some(Json::Int(v)) => Some(*v),
        Some(Json::Float(v)) => Some(*v as i64),
        _ => None,
    };
    let as_text = |value: Option<&Json>| match value {
        Some(Json::Str(s)) => Some(s.clone()),
        _ => None,
    };
    Some(BgcutPayload {
        user_id: as_id(get("u")),
        purpose: as_text(get("p")),
        guild_id: as_id(get("g")),
        channel_id: as_id(get("c")),
        job_id: as_text(get("j")),
        exp,
    })
}

/// 公開 URL（ベースは BG_CUTOUT_PUBLIC_BASE の解釈済みの値）。
pub fn bgcut_public_url_with(base: &str, token: &str) -> String {
    format!("{}/bgcut/{}", base.trim_end_matches('/'), token)
}

/// 既定ベースでの公開 URL。
pub fn bgcut_public_url(token: &str) -> String {
    bgcut_public_url_with(BG_CUTOUT_DEFAULT_PUBLIC_BASE, token)
}

// ============================================================
// 最小 JSON パーサ（ペイロード検証用）
// ============================================================

#[derive(Debug, Clone, PartialEq)]
enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Float(f64),
    Str(String),
    List(Vec<Json>),
    Object(Vec<(String, Json)>),
}

fn parse_json(text: &str) -> Option<Json> {
    let chars: Vec<char> = text.chars().collect();
    let mut pos = 0usize;
    let value = parse_json_value(&chars, &mut pos)?;
    skip_ws(&chars, &mut pos);
    if pos != chars.len() {
        return None;
    }
    Some(value)
}

fn skip_ws(chars: &[char], pos: &mut usize) {
    while *pos < chars.len() && matches!(chars[*pos], ' ' | '\t' | '\n' | '\r') {
        *pos += 1;
    }
}

fn parse_json_value(chars: &[char], pos: &mut usize) -> Option<Json> {
    skip_ws(chars, pos);
    match *chars.get(*pos)? {
        '{' => {
            *pos += 1;
            let mut fields = Vec::new();
            skip_ws(chars, pos);
            if chars.get(*pos) == Some(&'}') {
                *pos += 1;
                return Some(Json::Object(fields));
            }
            loop {
                let key = match parse_json_value(chars, pos)? {
                    Json::Str(s) => s,
                    _ => return None,
                };
                skip_ws(chars, pos);
                if chars.get(*pos) != Some(&':') {
                    return None;
                }
                *pos += 1;
                let value = parse_json_value(chars, pos)?;
                fields.push((key, value));
                skip_ws(chars, pos);
                match chars.get(*pos) {
                    Some(',') => *pos += 1,
                    Some('}') => {
                        *pos += 1;
                        return Some(Json::Object(fields));
                    }
                    _ => return None,
                }
            }
        }
        '[' => {
            *pos += 1;
            let mut items = Vec::new();
            skip_ws(chars, pos);
            if chars.get(*pos) == Some(&']') {
                *pos += 1;
                return Some(Json::List(items));
            }
            loop {
                items.push(parse_json_value(chars, pos)?);
                skip_ws(chars, pos);
                match chars.get(*pos) {
                    Some(',') => *pos += 1,
                    Some(']') => {
                        *pos += 1;
                        return Some(Json::List(items));
                    }
                    _ => return None,
                }
            }
        }
        '"' => {
            let mut out = String::new();
            *pos += 1;
            loop {
                let ch = *chars.get(*pos)?;
                *pos += 1;
                match ch {
                    '"' => return Some(Json::Str(out)),
                    '\\' => {
                        let esc = *chars.get(*pos)?;
                        *pos += 1;
                        match esc {
                            '"' => out.push('"'),
                            '\\' => out.push('\\'),
                            '/' => out.push('/'),
                            'b' => out.push('\u{08}'),
                            'f' => out.push('\u{0c}'),
                            'n' => out.push('\n'),
                            'r' => out.push('\r'),
                            't' => out.push('\t'),
                            'u' => {
                                let hex: String = chars.iter().skip(*pos).take(4).collect();
                                let code = u32::from_str_radix(&hex, 16).ok()?;
                                *pos += 4;
                                if (0xD800..0xDC00).contains(&code) {
                                    // サロゲートペア。
                                    if chars.get(*pos) == Some(&'\\')
                                        && chars.get(*pos + 1) == Some(&'u')
                                    {
                                        let hex2: String =
                                            chars.iter().skip(*pos + 2).take(4).collect();
                                        let low = u32::from_str_radix(&hex2, 16).ok()?;
                                        if (0xDC00..0xE000).contains(&low) {
                                            *pos += 6;
                                            let combined =
                                                0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                            out.push(char::from_u32(combined)?);
                                            continue;
                                        }
                                    }
                                    return None;
                                }
                                out.push(char::from_u32(code)?);
                            }
                            _ => return None,
                        }
                    }
                    _ => out.push(ch),
                }
            }
        }
        't' => {
            if chars.iter().skip(*pos).take(4).collect::<String>() == "true" {
                *pos += 4;
                Some(Json::Bool(true))
            } else {
                None
            }
        }
        'f' => {
            if chars.iter().skip(*pos).take(5).collect::<String>() == "false" {
                *pos += 5;
                Some(Json::Bool(false))
            } else {
                None
            }
        }
        'n' => {
            if chars.iter().skip(*pos).take(4).collect::<String>() == "null" {
                *pos += 4;
                Some(Json::Null)
            } else {
                None
            }
        }
        _ => {
            let start = *pos;
            while *pos < chars.len()
                && matches!(chars[*pos], '0'..='9' | '-' | '+' | '.' | 'e' | 'E')
            {
                *pos += 1;
            }
            if start == *pos {
                return None;
            }
            let text: String = chars[start..*pos].iter().collect();
            if text.contains(['.', 'e', 'E']) {
                text.parse::<f64>().ok().map(Json::Float)
            } else if let Ok(value) = text.parse::<i64>() {
                Some(Json::Int(value))
            } else {
                text.parse::<f64>().ok().map(Json::Float)
            }
        }
    }
}

// ============================================================
// 結果表示の文面
// ============================================================

/// バイト数の表示（_fmt_bytes）。
pub fn fmt_bytes(n: i64) -> String {
    let n = n as f64;
    if n >= 1024.0 * 1024.0 {
        format!("{:.1} MB", n / (1024.0 * 1024.0))
    } else if n >= 10.0 * 1024.0 {
        format!("{:.0} KB", n / 1024.0)
    } else {
        format!("{:.1} KB", n / 1024.0)
    }
}

/// 結果表示に使うメタ情報（検証済みレコードの表示用フィールド）。
#[derive(Debug, Clone, PartialEq)]
pub struct BgcutResultMeta {
    pub purpose: String,
    pub format: String,
    pub in_bytes: i64,
    pub in_width: i64,
    pub in_height: i64,
    pub out_bytes: i64,
    pub width: i64,
    pub height: i64,
    pub notes: Vec<String>,
}

/// 結果表示の文面（用途・変換前後のサイズと寸法）。
pub fn bgcut_result_text(meta: &BgcutResultMeta) -> String {
    let purpose_label = if meta.purpose == "emoji" {
        "絵文字用"
    } else {
        "スタンプ用"
    };
    let mut lines = vec![
        format!(
            "背景透過が完了しました（{}・{}）",
            purpose_label, meta.format
        ),
        format!(
            "変換前：{}（{}×{}） → 変換後：{}（{}×{}）",
            fmt_bytes(meta.in_bytes),
            meta.in_width,
            meta.in_height,
            fmt_bytes(meta.out_bytes),
            meta.width,
            meta.height
        ),
    ];
    for note in &meta.notes {
        lines.push(format!("※ {note}"));
    }
    lines
        .push("このままダウンロードして、絵文字／スタンプとしてアップロードできます。".to_string());
    lines.join("\n")
}

// ============================================================
// 結果レコードの投稿計画
// ============================================================

/// 結果レコード（Web → bot_kv の1件）。型が合わない値は None で表す
/// （Python 版の isinstance 検証に対応）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct BgcutResultRecord {
    pub status: Option<String>,
    pub purpose: Option<String>,
    pub format: Option<String>,
    pub filename: Option<String>,
    pub data_b64: Option<String>,
    pub created_at: Option<f64>,
    pub user_id: Option<f64>,
    pub channel_id: Option<f64>,
    pub width: Option<f64>,
    pub height: Option<f64>,
    pub out_bytes: Option<f64>,
    pub in_bytes: Option<f64>,
    pub in_width: Option<f64>,
    pub in_height: Option<f64>,
}

/// レコードの形式検証（_result_record_ok）。
pub fn result_record_ok(record: &BgcutResultRecord) -> bool {
    if record.status.as_deref() != Some("pending") {
        return false;
    }
    if !record
        .purpose
        .as_deref()
        .map(is_bgcut_purpose)
        .unwrap_or(false)
    {
        return false;
    }
    for text in [&record.format, &record.filename, &record.data_b64] {
        match text {
            Some(value) if !value.is_empty() => {}
            _ => return false,
        }
    }
    if record.created_at.is_none() {
        return false;
    }
    for value in [
        record.user_id,
        record.channel_id,
        record.width,
        record.height,
        record.out_bytes,
        record.in_bytes,
        record.in_width,
        record.in_height,
    ] {
        if value.is_none() {
            return false;
        }
    }
    true
}

/// 結果レコード群から (投稿すべき (key, record) の列, 破棄すべき key の
/// 列) を返す。投稿対象は status=pending で形式が正しいもの
/// （created_at 昇順）。期限切れ・形式不正・pending でないものは
/// 破棄する（再投稿防止も兼ねる）。
pub fn bgcut_result_post_plan(
    records: &BTreeMap<String, BgcutResultRecord>,
    now: f64,
) -> (Vec<(String, BgcutResultRecord)>, Vec<String>) {
    let mut posts: Vec<(String, BgcutResultRecord)> = Vec::new();
    let mut discards: Vec<String> = Vec::new();
    // BTreeMap の反復は Python の sorted(records) と同じキー昇順。
    for (key, record) in records {
        if !result_record_ok(record) {
            discards.push(key.clone());
            continue;
        }
        let created = record.created_at.unwrap_or(0.0);
        if now - created > BG_CUTOUT_RESULT_TTL_SECONDS {
            discards.push(key.clone());
            continue;
        }
        posts.push((key.clone(), record.clone()));
    }
    posts.sort_by(|a, b| {
        a.1.created_at
            .unwrap_or(0.0)
            .partial_cmp(&b.1.created_at.unwrap_or(0.0))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    (posts, discards)
}

/// 発行クールダウンの表示秒数。クールダウン中でなければ None。
/// Python 版は `int(remain) + 1` を表示する。
pub fn bgcut_cooldown_notice(last_issue_monotonic: f64, monotonic_now: f64) -> Option<i64> {
    if last_issue_monotonic == 0.0 {
        return None;
    }
    let remain = BG_CUTOUT_COOLDOWN_SECONDS - (monotonic_now - last_issue_monotonic);
    if remain > 0.0 {
        Some(remain as i64 + 1)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(bytes: &[u8]) -> String {
        bytes.iter().map(|b| format!("{b:02x}")).collect()
    }

    #[test]
    fn sha256_and_hmac_vectors() {
        assert_eq!(
            hex(&sha256(b"")),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
        );
        assert_eq!(
            hex(&sha256(b"abc")),
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        // RFC 4231 テストケース1・2。
        assert_eq!(
            hex(&hmac_sha256(&[0x0b; 20], b"Hi There")),
            "b0344c61d8db38535ca8afceaf0bf12b881dc200c9833da726e9376c2e32cff7"
        );
        assert_eq!(
            hex(&hmac_sha256(b"Jefe", b"what do ya want for nothing?")),
            "5bdcc146bf60754e6a042426089575c75a003f089d2739839dec58b964ec3843"
        );
    }

    #[test]
    fn b64url_roundtrip() {
        assert_eq!(b64url_encode(b""), "");
        assert_eq!(b64url_encode(b"hello?"), "aGVsbG8_");
        assert_eq!(b64url_decode("aGVsbG8_").unwrap(), b"hello?");
        assert_eq!(b64url_decode("YWI").unwrap(), b"ab");
        assert_eq!(b64url_decode("YQ").unwrap(), b"a");
        assert!(b64url_decode("a!b").is_none());
        assert!(b64url_decode("a").is_none());
    }

    #[test]
    fn token_matches_python_oracle() {
        // Python 原本（BOT_API_KEY=test-key-123）で発行した固定トークン。
        use rand::SeedableRng;
        let key = bgcut_signing_key(Some("test-key-123")).unwrap();
        let mut rng = rand::rngs::StdRng::seed_from_u64(0);
        let (token, expires) = create_bgcut_token(
            &key,
            42,
            "emoji",
            100,
            200,
            1_700_000_000.0,
            Some("jobfixed123"),
            &mut rng,
        );
        assert_eq!(expires, 1_700_003_600);
        assert_eq!(
            token,
            "v1.eyJ1Ijo0MiwicCI6ImVtb2ppIiwiZyI6MTAwLCJjIjoyMDAsImoiOiJqb2JmaXhlZDEyMyIsImV4cCI6MTcwMDAwMzYwMH0.rfoQG38S4fc_e_J-qTxoBptWmnQVYpE6f2E2rSalwaE"
        );
        assert_eq!(
            bgcut_public_url(&token),
            format!("https://agobot.app/bgcut/{token}")
        );
        // 検証: 正常 / 期限切れ / 改ざん / 鍵なし。
        let payload = verify_bgcut_token(Some(&key), &token, 1_700_000_000.0).unwrap();
        assert_eq!(payload.user_id, Some(42));
        assert_eq!(payload.purpose.as_deref(), Some("emoji"));
        assert_eq!(payload.guild_id, Some(100));
        assert_eq!(payload.channel_id, Some(200));
        assert_eq!(payload.job_id.as_deref(), Some("jobfixed123"));
        assert_eq!(payload.exp, 1_700_003_600.0);
        assert!(verify_bgcut_token(Some(&key), &token, 1_700_000_000.0 + 3601.0).is_none());
        let tampered = format!("{}AA", &token[..token.len() - 2]);
        assert!(verify_bgcut_token(Some(&key), &tampered, 1_700_000_000.0).is_none());
        assert!(verify_bgcut_token(None, &token, 1_700_000_000.0).is_none());
        assert!(verify_bgcut_token(Some(&key), "v2.x.y", 1_700_000_000.0).is_none());
        assert!(bgcut_signing_key(None).is_none());
        assert!(bgcut_signing_key(Some("  ")).is_none());
        assert_eq!(bgcut_signing_key(Some(" k ")).unwrap(), b"k");
    }

    #[test]
    fn token_random_job_id_shape() {
        use rand::SeedableRng;
        let key = b"another-key";
        let mut rng = rand::rngs::StdRng::seed_from_u64(42);
        let (token, _) =
            create_bgcut_token(key, 1, "sticker", 2, 3, 1_700_000_000.0, None, &mut rng);
        let payload = verify_bgcut_token(Some(key), &token, 1_700_000_000.0).unwrap();
        // token_urlsafe(12) は16文字。
        assert_eq!(payload.job_id.unwrap().len(), 16);
    }

    #[test]
    fn fmt_bytes_matches_python() {
        // Python 原本の実測。
        let cases: [(i64, &str); 8] = [
            (0, "0.0 KB"),
            (512, "0.5 KB"),
            (1023, "1.0 KB"),
            (1024, "1.0 KB"),
            (1536, "1.5 KB"),
            (10240, "10 KB"),
            (1048576, "1.0 MB"),
            (5242880, "5.0 MB"),
        ];
        for (input, expected) in cases {
            assert_eq!(fmt_bytes(input), expected, "input={input}");
        }
    }

    #[test]
    fn result_text_matches_python() {
        let meta = BgcutResultMeta {
            purpose: "emoji".to_string(),
            format: "PNG".to_string(),
            in_bytes: 2048,
            in_width: 800,
            in_height: 600,
            out_bytes: 512,
            width: 128,
            height: 96,
            notes: vec!["背景が単色でした".to_string()],
        };
        assert_eq!(
            bgcut_result_text(&meta),
            "背景透過が完了しました（絵文字用・PNG）\n変換前：2.0 KB（800×600） → 変換後：0.5 KB（128×96）\n※ 背景が単色でした\nこのままダウンロードして、絵文字／スタンプとしてアップロードできます。"
        );
        let mut meta2 = meta.clone();
        meta2.purpose = "sticker".to_string();
        meta2.notes = Vec::new();
        assert_eq!(
            bgcut_result_text(&meta2),
            "背景透過が完了しました（スタンプ用・PNG）\n変換前：2.0 KB（800×600） → 変換後：0.5 KB（128×96）\nこのままダウンロードして、絵文字／スタンプとしてアップロードできます。"
        );
    }

    fn ok_record(created_at: f64) -> BgcutResultRecord {
        BgcutResultRecord {
            status: Some("pending".to_string()),
            purpose: Some("emoji".to_string()),
            format: Some("PNG".to_string()),
            filename: Some("a.png".to_string()),
            data_b64: Some("AAAA".to_string()),
            created_at: Some(created_at),
            user_id: Some(1.0),
            channel_id: Some(2.0),
            width: Some(128.0),
            height: Some(128.0),
            out_bytes: Some(100.0),
            in_bytes: Some(200.0),
            in_width: Some(10.0),
            in_height: Some(10.0),
        }
    }

    #[test]
    fn post_plan_matches_python() {
        // Python 原本の実測: 投稿は created_at 昇順、他は破棄。
        let mut records = BTreeMap::new();
        records.insert("k2".to_string(), ok_record(2000.0));
        records.insert("k1".to_string(), ok_record(1000.0));
        let mut done = ok_record(1000.0);
        done.status = Some("done".to_string());
        records.insert("k3".to_string(), done);
        records.insert("k4".to_string(), ok_record(1000.0 - 4000.0));
        let mut bad_format = ok_record(1000.0);
        bad_format.format = Some(String::new());
        records.insert("k5".to_string(), bad_format);
        let (posts, discards) = bgcut_result_post_plan(&records, 1000.0);
        let post_keys: Vec<&str> = posts.iter().map(|(k, _)| k.as_str()).collect();
        assert_eq!(post_keys, ["k1", "k2"]);
        assert_eq!(discards, ["k3", "k4", "k5"]);
    }

    #[test]
    fn cooldown_notice() {
        assert_eq!(bgcut_cooldown_notice(0.0, 100.0), None);
        // 残り 3.2 秒 -> int(3.2) + 1 = 4。
        assert_eq!(bgcut_cooldown_notice(100.0, 106.8), Some(4));
        assert_eq!(bgcut_cooldown_notice(100.0, 111.0), None);
        assert_eq!(BG_CUTOUT_RESULT_TTL_SECONDS, 3900.0);
        assert_eq!(BG_CUTOUT_TTL_SECONDS, 3600);
    }
}
