//! 元: core/general/web_search.py
//!
//! 読み取り専用 Web 検索の純粋ロジック。HTTP 取得は対象外で、
//! URL の公開アドレス検査・検索結果 URL の巻き戻し・検索クエリの
//! 正規化・取得資料の整形だけを扱う。DNS 解決は関数で受ける。

use super::ai::{b64_urlsafe_decode, percent_decode, py_str_or_empty, quote_plus, Json};
use std::net::IpAddr;

/// 検索時の User-Agent。
pub const USER_AGENT: &str = "AGOBOT/1.0 (web-search)";
/// 検索クエリの文字数上限。
pub const MAX_QUERY_LENGTH: usize = 300;
/// 取得ページ本文の文字数上限。
pub const MAX_PAGE_CHARS: usize = 7000;
/// リダイレクト上限。
pub const MAX_REDIRECTS: usize = 5;
/// 取得ページのバイト上限。
pub const MAX_BODY_BYTES: usize = 2_000_000;

/// 公開 IP かどうか（非公開・ループバック・リンクローカル・予約済みを除く）。
pub fn is_public_ip(address: &str) -> bool {
    let host = address.split('%').next().unwrap_or("");
    let Ok(ip) = host.parse::<IpAddr>() else {
        return false;
    };
    match ip {
        IpAddr::V4(v4) => {
            // Python の is_reserved は 240.0.0.0/4（255.255.255.255 を除く）。
            // ブロードキャストは Python では is_private 側に含まれるため併せて除く。
            let [a, b, c, d] = v4.octets();
            let reserved = a >= 240 && !(a == 255 && b == 255 && c == 255 && d == 255);
            // Python の is_private は 0.0.0.0/8 も含む（Rust の is_private と差異）
            !(a == 0
                || v4.is_private()
                || v4.is_loopback()
                || v4.is_link_local()
                || v4.is_broadcast()
                || reserved)
        }
        IpAddr::V6(v6) => {
            let segments = v6.segments();
            let is_link_local = (segments[0] & 0xffc0) == 0xfe80;
            let is_unique_local = (segments[0] & 0xfe00) == 0xfc00;
            !(v6.is_loopback()
                || v6.is_unspecified()
                || v6.is_multicast()
                || is_link_local
                || is_unique_local)
        }
    }
}

/// URL を (scheme, authority, path, query) に分解する簡易パース。
struct UrlParts {
    scheme: String,
    authority: String,
    path: String,
    query: String,
    has_query: bool,
}

fn parse_url(url: &str) -> UrlParts {
    let (scheme, rest) = match url.split_once("://") {
        Some((scheme, rest)) => (scheme.to_lowercase(), rest.to_string()),
        None => (String::new(), url.to_string()),
    };
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = rest[..authority_end].to_string();
    let tail = &rest[authority_end..];
    let (path, query, has_query) = match tail.find('?') {
        Some(idx) => {
            let after = &tail[idx + 1..];
            let query = after.split('#').next().unwrap_or("").to_string();
            (tail[..idx].to_string(), query, true)
        }
        None => (
            tail.split('#').next().unwrap_or("").to_string(),
            String::new(),
            false,
        ),
    };
    UrlParts {
        scheme,
        authority,
        path,
        query,
        has_query,
    }
}

fn host_of(authority: &str) -> String {
    let hostport = match authority.rfind('@') {
        Some(at) => &authority[at + 1..],
        None => authority,
    };
    if let Some(rest) = hostport.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            return rest[..end].to_string();
        }
        return hostport.to_string();
    }
    match hostport.rfind(':') {
        Some(idx) => hostport[..idx].to_string(),
        None => hostport.to_string(),
    }
}

fn port_of(authority: &str) -> Result<Option<i64>, ()> {
    let hostport = match authority.rfind('@') {
        Some(at) => &authority[at + 1..],
        None => authority,
    };
    let port_text = (|| -> Result<Option<&str>, ()> {
        if let Some(rest) = hostport.strip_prefix('[') {
            let end = rest.find(']').ok_or(())?;
            Ok(rest[end + 1..].strip_prefix(':'))
        } else {
            Ok(hostport.rfind(':').map(|idx| &hostport[idx + 1..]))
        }
    })()?;
    match port_text {
        None | Some("") => Ok(None),
        Some(text) => match text.parse::<i64>() {
            Ok(value) if (0..=65535).contains(&value) => Ok(Some(value)),
            _ => Err(()),
        },
    }
}

/// 公開 URL かどうか。DNS 解決結果は `resolve` が返す（解決できない場合は空）。
pub fn is_public_url(url: &str, resolve: &dyn Fn(&str) -> Vec<String>) -> bool {
    let parts = parse_url(url);
    if parts.scheme != "http" && parts.scheme != "https" {
        return false;
    }
    let host = host_of(&parts.authority);
    if host.is_empty() {
        return false;
    }
    if parts.authority.contains('@') {
        return false;
    }
    let Ok(port) = port_of(&parts.authority) else {
        return false;
    };
    if !matches!(port, None | Some(80) | Some(443)) {
        return false;
    }
    let hostname = host.to_lowercase();
    let hostname = hostname.trim_end_matches('.');
    if hostname == "localhost"
        || hostname == "localhost.localdomain"
        || hostname.ends_with(".local")
    {
        return false;
    }
    let addresses = resolve(hostname);
    !addresses.is_empty() && addresses.iter().all(|a| is_public_ip(a))
}

/// 相対 URL を基準 URL へ解決する（`urllib.parse.urljoin` の主要ケース）。
pub fn url_join(base: &str, href: &str) -> String {
    if href.is_empty() {
        return base.to_string();
    }
    // スキーム付きはそのまま
    if let Some(colon) = href.find(':') {
        let candidate = &href[..colon];
        if !candidate.is_empty()
            && candidate
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
            && candidate
                .chars()
                .next()
                .map(|c| c.is_ascii_alphabetic())
                .unwrap_or(false)
        {
            return href.to_string();
        }
    }
    let base_parts = parse_url(base);
    if let Some(rest) = href.strip_prefix("//") {
        return format!("{}://{}", base_parts.scheme, rest);
    }
    if href.starts_with('/') {
        return format!("{}://{}{}", base_parts.scheme, base_parts.authority, href);
    }
    if let Some(query) = href.strip_prefix('?') {
        return format!(
            "{}://{}{}?{}",
            base_parts.scheme, base_parts.authority, base_parts.path, query
        );
    }
    if href.starts_with('#') {
        let without_fragment = base.split('#').next().unwrap_or(base);
        return format!("{without_fragment}{href}");
    }
    // 相対パス: 基準パスのディレクトリへ連結
    let dir = match base_parts.path.rfind('/') {
        Some(idx) => &base_parts.path[..idx + 1],
        None => "/",
    };
    format!(
        "{}://{}{}{}",
        base_parts.scheme, base_parts.authority, dir, href
    )
}

fn query_params(query: &str) -> Vec<(String, String)> {
    // urllib.parse.parse_qs（値の無いキーは捨てる、既定の挙動）
    let mut params = Vec::new();
    for pair in query.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (key, value) = match pair.split_once('=') {
            Some((k, v)) => (k, v),
            None => continue,
        };
        if value.is_empty() {
            continue;
        }
        params.push((percent_decode(key, true), percent_decode(value, true)));
    }
    params
}

fn first_param<'a>(params: &'a [(String, String)], key: &str) -> Option<&'a str> {
    params
        .iter()
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.as_str())
}

/// 検索結果リンクのトラッキング URL を実際の遷移先へ戻す。
pub fn unwrap_result_url(href: &str, base_url: &str) -> String {
    let absolute = url_join(base_url, href);
    let parts = parse_url(&absolute);
    if !parts.has_query {
        return absolute;
    }
    let params = query_params(&parts.query);
    if let Some(uddg) = first_param(&params, "uddg") {
        return percent_decode(uddg, false);
    }
    // Bing のトラッキング URL は u=a1<base64> に遷移先が入る
    let encoded = first_param(&params, "u").unwrap_or("");
    if let Some(body) = encoded.strip_prefix("a1") {
        let padded_len = body.len() + (4 - body.len() % 4) % 4;
        let mut padded = body.to_string();
        while padded.len() < padded_len {
            padded.push('=');
        }
        if let Some(decoded) = b64_urlsafe_decode(&padded) {
            if let Ok(text) = String::from_utf8(decoded) {
                if text.starts_with("http://") || text.starts_with("https://") {
                    return text;
                }
            }
        }
    }
    absolute
}

/// 検索クエリの正規化（空白の畳み込み・切り捨て）。
pub fn normalize_query(query: &str) -> String {
    let mut out = String::new();
    let mut in_run = false;
    for c in query.chars() {
        if c.is_whitespace() {
            if !in_run {
                out.push(' ');
                in_run = true;
            }
        } else {
            out.push(c);
            in_run = false;
        }
    }
    let trimmed = out.trim();
    super::ai::trunc_chars(trimmed, MAX_QUERY_LENGTH)
}

/// DuckDuckGo HTML 検索の URL を組み立てる。
pub fn search_url(query: &str) -> String {
    format!(
        "https://html.duckduckgo.com/html/?q={}",
        quote_plus(&normalize_query(query))
    )
}

/// Bing フォールバック検索の URL を組み立てる。
pub fn bing_search_url(query: &str) -> String {
    format!(
        "https://www.bing.com/search?q={}",
        quote_plus(&normalize_query(query))
    )
}

/// 結果件数の丸め（1〜5）。
pub fn clamp_max_results(max_results: i64) -> i64 {
    max_results.clamp(1, 5)
}

/// 検索資料をモデルへ渡すためのサイズ制限付きコンテキストにする。
pub fn compact_documents(documents: &[Json]) -> String {
    let mut blocks = Vec::new();
    for (index, document) in documents.iter().enumerate() {
        let title = py_str_or_empty(document.get("title"));
        let url = py_str_or_empty(document.get("url"));
        let content = document.get("content");
        let body = if super::ai::py_truthy(content) {
            py_str_or_empty(content)
        } else {
            py_str_or_empty(document.get("snippet"))
        };
        blocks.push(format!(
            "[Source {}] {}\nURL: {}\n本文: {}",
            index + 1,
            title,
            url,
            body
        ));
    }
    super::ai::trunc_chars(&blocks.join("\n\n"), 18_000)
}

/// HTML から (title, text) を取り出す簡易抽出。
/// 原本は BeautifulSoup で DOM を辿るため、タグ境界の空白の入り方が
/// 細部で異なる場合がある（除去タグ・main/article 優先の方針は同一）。
pub fn extract_text(html: &str) -> (String, String) {
    let title = find_tag_content(html, "title")
        .map(|raw| collapse_ws(&strip_tags(&raw)))
        .unwrap_or_default();
    let mut cleaned = html.to_string();
    for tag in [
        "script", "style", "noscript", "nav", "footer", "header", "aside", "form",
    ] {
        cleaned = remove_tag_blocks(&cleaned, tag);
    }
    let root = find_tag_content(&cleaned, "main")
        .or_else(|| find_tag_content(&cleaned, "article"))
        .or_else(|| find_tag_content(&cleaned, "body"))
        .unwrap_or(cleaned);
    let text = collapse_ws(&strip_tags(&root));
    (
        super::ai::trunc_chars(&title, 300),
        super::ai::trunc_chars(&text, MAX_PAGE_CHARS),
    )
}

fn find_tag_content(html: &str, tag: &str) -> Option<String> {
    let lowered = html.to_lowercase();
    let open = format!("<{tag}");
    let start = lowered.find(&open)?;
    let open_end = lowered[start..].find('>')? + start + 1;
    let close = format!("</{tag}>");
    let end = lowered[open_end..].find(&close)? + open_end;
    Some(html[open_end..end].to_string())
}

fn remove_tag_blocks(html: &str, tag: &str) -> String {
    let mut out = html.to_string();
    loop {
        let lowered = out.to_lowercase();
        let open = format!("<{tag}");
        let Some(start) = lowered.find(&open) else {
            return out;
        };
        let close = format!("</{tag}>");
        let Some(close_start) = lowered[start..].find(&close) else {
            return out;
        };
        let end = start + close_start + close.len();
        out = format!("{}{}", &out[..start], &out[end..]);
    }
}

fn strip_tags(html: &str) -> String {
    let mut out = String::new();
    let mut in_tag = false;
    for c in html.chars() {
        match c {
            '<' => {
                in_tag = true;
                out.push(' ');
            }
            '>' => in_tag = false,
            _ => {
                if !in_tag {
                    out.push(c);
                }
            }
        }
    }
    decode_entities(&out)
}

fn decode_entities(text: &str) -> String {
    text.replace("&nbsp;", " ")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

fn collapse_ws(text: &str) -> String {
    let mut out = String::new();
    let mut in_run = false;
    for c in text.chars() {
        if c.is_whitespace() {
            if !in_run {
                out.push(' ');
                in_run = true;
            }
        } else {
            out.push(c);
            in_run = false;
        }
    }
    out.trim().to_string()
}

#[cfg(test)]
mod tests {
    use super::super::ai::obj;
    use super::*;

    #[test]
    fn is_public_ip_matches_python() {
        // オラクル: ws_is_public_ip
        let cases: Vec<(&str, bool)> = vec![
            ("8.8.8.8", true),
            ("192.168.0.1", false),
            ("127.0.0.1", false),
            ("169.254.1.1", false),
            ("240.0.0.1", false),
            ("::1", false),
            ("2606:4700:4700::1111", true),
            ("bad", false),
            ("10.0.0.1%lo", false),
            ("0.0.0.0", false),
            ("172.16.0.1", false),
        ];
        for (value, expected) in cases {
            assert_eq!(is_public_ip(value), expected, "value: {value}");
        }
    }

    #[test]
    fn unwrap_matches_python() {
        // オラクル: ws_unwrap
        let base = "https://html.duckduckgo.com/html/?q=test";
        assert_eq!(
            unwrap_result_url(
                "//duckduckgo.com/l/?uddg=https%3A%2F%2Fexample.com%2Fa%3Fx%3D1&rut=abc",
                base
            ),
            "https://example.com/a?x=1"
        );
        assert_eq!(
            unwrap_result_url("/foo/bar", base),
            "https://html.duckduckgo.com/foo/bar"
        );
        assert_eq!(
            unwrap_result_url("https://example.org/direct", base),
            "https://example.org/direct"
        );
        assert_eq!(
            unwrap_result_url("https://duckduckgo.com/l/?rut=x", base),
            "https://duckduckgo.com/l/?rut=x"
        );
        // Bing: u=a1<base64url> を復号する
        let bing = "https://www.bing.com/ck/a?!&&p=xyz&u=a1aHR0cHM6Ly9leGFtcGxlLm5ldC9wYWdl&ntb=1";
        assert_eq!(
            unwrap_result_url(bing, "https://www.bing.com/search?q=x"),
            "https://example.net/page"
        );
    }

    #[test]
    fn compact_documents_matches_python() {
        // オラクル: ws_compact
        let docs = vec![
            obj(vec![
                ("title", Json::Str("T1".into())),
                ("url", Json::Str("https://a".into())),
                ("content", Json::Str("本文1".into())),
                ("snippet", Json::Str("s1".into())),
            ]),
            obj(vec![
                ("title", Json::Str("T2".into())),
                ("url", Json::Str("https://b".into())),
                ("content", Json::Str("".into())),
                ("snippet", Json::Str("s2".into())),
            ]),
            obj(vec![
                ("title", Json::Str("T3".into())),
                ("url", Json::Str("https://c".into())),
            ]),
        ];
        assert_eq!(
            compact_documents(&docs),
            "[Source 1] T1\nURL: https://a\n本文: 本文1\n\n[Source 2] T2\nURL: https://b\n本文: s2\n\n[Source 3] T3\nURL: https://c\n本文: "
        );
    }

    #[test]
    fn query_normalization_matches_python() {
        // オラクル: ws_query_norm
        assert_eq!(normalize_query("  複数   空白  "), "複数 空白");
        assert_eq!(normalize_query("a\tb\nc"), "a b c");
        assert_eq!(normalize_query(&"x".repeat(350)).chars().count(), 300);
        assert_eq!(
            search_url("  複数   空白  "),
            "https://html.duckduckgo.com/html/?q=%E8%A4%87%E6%95%B0+%E7%A9%BA%E7%99%BD"
        );
        assert_eq!(clamp_max_results(0), 1);
        assert_eq!(clamp_max_results(3), 3);
        assert_eq!(clamp_max_results(99), 5);
        assert_eq!(MAX_QUERY_LENGTH, 300);
        assert_eq!(MAX_PAGE_CHARS, 7000);
        assert_eq!(MAX_REDIRECTS, 5);
        assert_eq!(USER_AGENT, "AGOBOT/1.0 (web-search)");
    }

    #[test]
    fn is_public_url_with_injected_dns() {
        let public = |_: &str| vec!["93.184.216.34".to_string()];
        let private = |_: &str| vec!["192.168.1.1".to_string()];
        let empty = |_: &str| Vec::new();
        assert!(is_public_url("https://example.com/x", &public));
        assert!(!is_public_url("https://example.com/x", &private));
        assert!(!is_public_url("https://example.com/x", &empty));
        assert!(!is_public_url("ftp://example.com/x", &public));
        assert!(!is_public_url("https://user:pw@example.com/", &public));
        assert!(!is_public_url("https://example.com:8080/", &public));
        assert!(!is_public_url("https://localhost/x", &public));
        assert!(!is_public_url("https://foo.local/x", &public));
    }

    #[test]
    fn extract_text_basic() {
        let html = "<html><head><title>題名</title><style>.a{}</style></head>\
                    <body><script>var x = 1;</script><main><p>本文 です</p></main></body></html>";
        let (title, text) = extract_text(html);
        assert_eq!(title, "題名");
        assert_eq!(text, "本文 です");
    }
}
