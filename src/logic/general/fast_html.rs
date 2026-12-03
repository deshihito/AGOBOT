//! fastHTML（一時 HTML 埋め込み）の検証と署名付きトークン。
//! 元: core/general/fast_html.py
//!
//! 対象外: ファイル待ちフロー（View・wait_for_attachment）と結果の
//! 送信。ここでは添付の選定・事前検証・表示名の整形・CDN URL の判定・
//! 署名付きトークンの発行（形式は Web 側の検証と対になる）を移植する。
//!
//! 署名は general/bg_cutout の自前実装（HMAC-SHA256 / base64url）を共用
//! する。署名キーは BOT_API_KEY を呼び出し側が渡す（未設定なら発行不可）。

use super::bg_cutout::{b64url_encode, hmac_sha256};

/// ファイル投稿を待つ秒数。
pub const FAST_HTML_WAIT_TIMEOUT: f64 = 120.0;
/// 一時 URL の有効期限（60分）。
pub const FAST_HTML_TTL_SECONDS: i64 = 60 * 60;
/// 添付のサイズ上限（Web の中継側でも強制）。
pub const FAST_HTML_MAX_BYTES: i64 = 5 * 1024 * 1024;
pub const FAST_HTML_EXTS: [&str; 2] = [".html", ".htm"];
/// 発行クールダウンの下限間隔（秒）。
pub const FAST_HTML_COOLDOWN_SECONDS: f64 = 10.0;
pub const FAST_HTML_TOKEN_VERSION: &str = "v1";

/// 添付実体が置かれる Discord CDN の URL 接頭辞。
pub const FAST_HTML_CDN_PREFIXES: [&str; 2] = [
    "https://cdn.discordapp.com/attachments/",
    "https://media.discordapp.net/attachments/",
];

/// 公開 URL（base は FASTHTML_PUBLIC_BASE_URL 環境変数、既定は
/// https://fast.agobot.app。末尾の "/" は原本で rstrip される）。
pub fn fast_html_public_url(public_base: &str, token: &str) -> String {
    format!("{}/fast/{}", public_base.trim_end_matches('/'), token)
}

/// 添付1件の入力（filename / size）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AttachmentInfo {
    pub filename: String,
    pub size: i64,
}

/// メッセージの添付から HTML らしいものを1つ返す（無ければ None）。
pub fn pick_html_attachment(attachments: &[AttachmentInfo]) -> Option<&AttachmentInfo> {
    attachments.iter().find(|att| {
        let filename = att.filename.to_lowercase();
        FAST_HTML_EXTS.iter().any(|ext| filename.ends_with(ext))
    })
}

/// fast_html_attachment_error: 添付の事前検証。
/// 問題があればユーザー向け文面、無ければ None。
pub fn fast_html_attachment_error(att: &AttachmentInfo) -> Option<String> {
    if !att.filename.to_lowercase().ends_with(FAST_HTML_EXTS[0])
        && !att.filename.to_lowercase().ends_with(FAST_HTML_EXTS[1])
    {
        return Some("HTMLファイル（.html / .htm）を送ってください。".to_string());
    }
    if att.size > FAST_HTML_MAX_BYTES {
        return Some(format!(
            "ファイルが大きすぎます（上限 {}MB）。",
            FAST_HTML_MAX_BYTES / (1024 * 1024)
        ));
    }
    None
}

/// _fast_html_display_name: embed 表示用にファイル名を整える
/// （改行・バッククォート除去、空なら "index.html"、100 文字まで）。
pub fn fast_html_display_name(filename: &str) -> String {
    let cleaned: String = filename
        .chars()
        .filter(|ch| !matches!(ch, '\r' | '\n' | '`'))
        .collect();
    let name = if cleaned.is_empty() {
        "index.html".to_string()
    } else {
        cleaned
    };
    name.chars().take(100).collect()
}

/// fast_html_cdn_url_ok: Discord CDN の添付 URL かどうか。
pub fn fast_html_cdn_url_ok(url: &str) -> bool {
    FAST_HTML_CDN_PREFIXES
        .iter()
        .any(|prefix| url.starts_with(prefix))
}

/// create_fast_html_token: CDN URL を署名付きトークンに包み
/// (token, expires_at) を返す。形式は
/// v1.<base64url(payload JSON)>.<base64url(HMAC-SHA256)> で、
/// 署名対象は "v1.<base64url(payload)>"。
/// signing_key が None（BOT_API_KEY 未設定）なら None。
pub fn create_fast_html_token(
    signing_key: Option<&[u8]>,
    cdn_url: &str,
    now: f64,
) -> Option<(String, i64)> {
    let key = signing_key?;
    let issued = now as i64;
    let expires_at = issued + FAST_HTML_TTL_SECONDS;
    let payload = format!("{{\"u\":{},\"exp\":{}}}", json_string(cdn_url), expires_at);
    let signing_input = format!(
        "{}.{}",
        FAST_HTML_TOKEN_VERSION,
        b64url_encode(payload.as_bytes())
    );
    let signature = hmac_sha256(key, signing_input.as_bytes());
    Some((
        format!("{}.{}", signing_input, b64url_encode(&signature)),
        expires_at,
    ))
}

/// json.dumps の文字列リテラル（最小限のエスケープ）。
/// CDN URL は通常 ASCII のため、制御文字と " \ のみ処理する。
fn json_string(value: &str) -> String {
    let mut out = String::from("\"");
    for ch in value.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if (ch as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", ch as u32)),
            ch => out.push(ch),
        }
    }
    out.push('"');
    out
}

/// 発行クールダウンの残り表示秒数（原本の int(remain) + 1）。
/// last が 0（未発行）なら None（制限なし）。
pub fn cooldown_wait_seconds(last_monotonic: f64, now_monotonic: f64) -> Option<i64> {
    if last_monotonic == 0.0 {
        return None;
    }
    let remain = FAST_HTML_COOLDOWN_SECONDS - (now_monotonic - last_monotonic);
    if remain > 0.0 {
        Some(remain as i64 + 1)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn att(filename: &str, size: i64) -> AttachmentInfo {
        AttachmentInfo {
            filename: filename.to_string(),
            size,
        }
    }

    #[test]
    fn token_matches_python() {
        // オラクル fh_token: BOT_API_KEY="test-key-123"、now=1700000000.9
        // で Python 原本が発行した固定トークンと完全一致する
        let (token, expires_at) = create_fast_html_token(
            Some(b"test-key-123"),
            "https://cdn.discordapp.com/attachments/1/2/x.html?ex=aa",
            1700000000.9,
        )
        .unwrap();
        assert_eq!(expires_at, 1700003600);
        assert_eq!(
            token,
            "v1.eyJ1IjoiaHR0cHM6Ly9jZG4uZGlzY29yZGFwcC5jb20vYXR0YWNobWVudHMvMS8yL3guaHRtbD9leD1hYSIsImV4cCI6MTcwMDAwMzYwMH0.HyPMzZj_KTP2-YWqDQzWNyEcRAQUvTd3R89uHw0ZHLE"
        );
        assert_eq!(
            fast_html_public_url("https://fast.agobot.app", &token),
            format!("https://fast.agobot.app/fast/{token}")
        );
        assert_eq!(
            create_fast_html_token(None, "https://cdn.discordapp.com/attachments/1", 0.0),
            None
        );
    }

    #[test]
    fn attachment_checks() {
        // オラクル fh_cdn_ok / fh_err / fh_pick
        assert!(fast_html_cdn_url_ok(
            "https://cdn.discordapp.com/attachments/1/2"
        ));
        assert!(fast_html_cdn_url_ok(
            "https://media.discordapp.net/attachments/1"
        ));
        assert!(!fast_html_cdn_url_ok("https://example.com/attachments/"));
        assert_eq!(fast_html_attachment_error(&att("a.html", 100)), None);
        assert_eq!(fast_html_attachment_error(&att("a.HTML", 100)), None);
        assert_eq!(
            fast_html_attachment_error(&att("a.txt", 100)).as_deref(),
            Some("HTMLファイル（.html / .htm）を送ってください。")
        );
        assert_eq!(
            fast_html_attachment_error(&att("a.htm", 5 * 1024 * 1024)),
            None
        );
        assert_eq!(
            fast_html_attachment_error(&att("a.htm", 5 * 1024 * 1024 + 1)).as_deref(),
            Some("ファイルが大きすぎます（上限 5MB）。")
        );
        let attachments = vec![att("x.txt", 1), att("y.html", 2)];
        assert_eq!(
            pick_html_attachment(&attachments).map(|a| a.filename.as_str()),
            Some("y.html")
        );
        assert_eq!(pick_html_attachment(&[]), None);
    }

    #[test]
    fn display_name_and_cooldown() {
        // オラクル fh_name / fh_cooldown_remain
        assert_eq!(fast_html_display_name("a`b\nc.html"), "abc.html");
        assert_eq!(fast_html_display_name(""), "index.html");
        assert_eq!(
            fast_html_display_name(&"x".repeat(150)).chars().count(),
            100
        );
        assert_eq!(cooldown_wait_seconds(95.0, 100.0), Some(6));
        assert_eq!(cooldown_wait_seconds(0.0, 100.0), None);
        assert_eq!(cooldown_wait_seconds(80.0, 100.0), None);
    }
}
