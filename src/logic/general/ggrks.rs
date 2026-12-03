//! ggrks（Google検索リンクを返すジョークコマンド）の純ロジック。
//! 元: core/general/ggrks/cog.py
//!
//! URL エンコードは Python `urllib.parse.quote(keyword)` の既定挙動
//! （safe='/'、UTF-8、16進大文字、空白は %20）を再現する。

/// Embed の色（白色、Python 版 `0xFFFFFF`）。
pub const EMBED_COLOR: u32 = 0xFF_FF_FF;

/// Python `urllib.parse.quote` がエンコードしない文字か。
/// 常時安全な文字（英数字と `_.-~`）に加え、既定の safe='/' を含む。
fn is_unreserved(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'.' | b'-' | b'~' | b'/')
}

/// キーワードを `urllib.parse.quote` 互換でパーセントエンコードする。
pub fn url_quote(keyword: &str) -> String {
    let mut out = String::with_capacity(keyword.len());
    for &b in keyword.as_bytes() {
        if is_unreserved(b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// Google 検索 URL を組み立てる。
pub fn google_search_url(keyword: &str) -> String {
    format!("https://www.google.com/search?q={}", url_quote(keyword))
}

/// Embed の description 本文（Python 版と同一文面）。
pub fn embed_description(keyword: &str) -> String {
    format!(
        "**ggrksを使用しました**\n[次からは自分でggrks]({})",
        google_search_url(keyword)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_ascii_passthrough() {
        assert_eq!(url_quote("rust"), "rust");
        assert_eq!(url_quote("a_b-c.d~e"), "a_b-c.d~e");
    }

    #[test]
    fn slash_is_safe_by_default() {
        // urllib.parse.quote の既定 safe='/'（Python 実物で確認した挙動）
        assert_eq!(url_quote("a/b"), "a/b");
    }

    #[test]
    fn space_and_symbols_are_encoded() {
        assert_eq!(url_quote("a b"), "a%20b");
        assert_eq!(url_quote("a+b"), "a%2Bb");
        assert_eq!(url_quote("a&b=c"), "a%26b%3Dc");
        assert_eq!(url_quote("100%"), "100%25");
        assert_eq!(url_quote("?"), "%3F");
    }

    #[test]
    fn japanese_is_utf8_percent_encoded() {
        assert_eq!(url_quote("天気"), "%E5%A4%A9%E6%B0%97");
        assert_eq!(
            google_search_url("今日の天気"),
            "https://www.google.com/search?q=%E4%BB%8A%E6%97%A5%E3%81%AE%E5%A4%A9%E6%B0%97"
        );
    }

    #[test]
    fn description_text() {
        assert_eq!(
            embed_description("test"),
            "**ggrksを使用しました**\n[次からは自分でggrks](https://www.google.com/search?q=test)"
        );
        assert_eq!(EMBED_COLOR, 0xFFFFFF);
    }
}
