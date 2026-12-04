//! viewslopper の純粋ロジック（URL検証・HTMLからの本文抽出・Slop Score 採点・
//! 診断の下書き生成・LLM診断メッセージ構築と応答検証）。
//!
//! 原本: deshihito/BOT web/lib/viewslopper/viewslopper.ts
//! ネットワークや環境変数には触れない。サーバー側（viewslopper_server）と
//! テストの両方から使う。
//!
//! 採点の設計（ユーザー確定 2026-11-14「Slop Score の産出と診断」）:
//! - スコアは決定的な計算（辞書＋統計）だけで決める。LLM には決めさせない
//!   （ブレるとスコアの信用が死ぬため）。LLM の仕事は証拠引用つき診断文だけ。
//! - LLM が使えない場合はルールベース診断（build_rule_diagnosis）に落とす。
//!   スコアと「どこが当たったか」は常に出る。
//!
//! 原本との既知の差分:
//! - JS の文字列長・slice は UTF-16 コードユニット単位だが、ここでは
//!   char（Unicode スカラ値）単位で数える。BMP 内の文字（日本語含む）では
//!   一致し、サロゲートペア（絵文字等）でのみ数がずれる。
//! - URL の正規化は WHATWG URL の部分集合（スキーム/ホスト小文字化、
//!   既定ポート除去、ドットセグメント解決、フラグメント除去）。
//!   IDNA・16進数等の変則 IPv4 表記の正規化は行わない。

use std::collections::{HashMap, HashSet};

use serde::Serialize;
use serde_json::Value;

/// 診断対象 URL の入力上限。
pub const MAX_URL_LENGTH: usize = 2048;
/// 採点に使う本文の上限（これを超える分は切り捨てて採点する）。
pub const MAX_SCORE_TEXT_CHARS: usize = 20000;
/// 本文がこれ未満なら「中身が薄い」ことも診断に含める。
pub const THIN_TEXT_CHARS: usize = 300;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum DimensionKey {
    #[serde(rename = "cliche")]
    Cliche,
    #[serde(rename = "vague")]
    Vague,
    #[serde(rename = "abstract")]
    Abstract,
    #[serde(rename = "repeat")]
    Repeat,
    #[serde(rename = "mechanical")]
    Mechanical,
    #[serde(rename = "bait")]
    Bait,
}

impl DimensionKey {
    pub fn as_str(&self) -> &'static str {
        match self {
            DimensionKey::Cliche => "cliche",
            DimensionKey::Vague => "vague",
            DimensionKey::Abstract => "abstract",
            DimensionKey::Repeat => "repeat",
            DimensionKey::Mechanical => "mechanical",
            DimensionKey::Bait => "bait",
        }
    }
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "cliche" => Some(DimensionKey::Cliche),
            "vague" => Some(DimensionKey::Vague),
            "abstract" => Some(DimensionKey::Abstract),
            "repeat" => Some(DimensionKey::Repeat),
            "mechanical" => Some(DimensionKey::Mechanical),
            "bait" => Some(DimensionKey::Bait),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DimensionResult {
    pub key: DimensionKey,
    pub label: String,
    pub score: i64,
    pub weight: i64,
    pub hits: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PageData {
    pub url: String,
    pub title: String,
    pub description: String,
    pub headings: Vec<String>,
    pub text: String,
    pub ux: UxSignals,
    /// 描画経由（レンダリング済みテキスト）で取得したページかどうか。
    #[serde(skip)]
    pub rendered: bool,
}

/// HTML構造から取れる UX/配置 の生シグナル（レンダリングなしで数えられるものだけ）。
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UxSignals {
    pub has_viewport: bool,
    pub has_lang: bool,
    pub h1_count: i64,
    pub heading_skips: i64,
    pub nav_link_count: i64,
    pub total_links: i64,
    pub duplicate_link_texts: Vec<DuplicateLinkText>,
    pub images: i64,
    pub images_missing_alt: i64,
    pub images_missing_size: i64,
    pub inputs: i64,
    pub inputs_missing_label: i64,
    pub small_font_count: i64,
    pub modal_count: i64,
    pub chars_before_first_heading: i64,
    pub has_early_cta: bool,
    pub long_paragraphs: i64,
    pub max_paragraph_chars: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DuplicateLinkText {
    pub text: String,
    pub count: i64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UxFinding {
    pub axis: String,
    pub severity: String,
    pub evidence: String,
    pub why: String,
    pub fix: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct UxResult {
    /// UX摩擦スコア 0–100（高いほど摩擦が大きい）。Slop Score と同じ向き。
    pub friction: i64,
    pub grade: String,
    pub findings: Vec<UxFinding>,
}

pub fn empty_ux_signals() -> UxSignals {
    UxSignals {
        has_viewport: false,
        has_lang: false,
        h1_count: 0,
        heading_skips: 0,
        nav_link_count: 0,
        total_links: 0,
        duplicate_link_texts: Vec::new(),
        images: 0,
        images_missing_alt: 0,
        images_missing_size: 0,
        inputs: 0,
        inputs_missing_label: 0,
        small_font_count: 0,
        modal_count: 0,
        chars_before_first_heading: 0,
        has_early_cta: false,
        long_paragraphs: 0,
        max_paragraph_chars: 0,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Evidence {
    pub dimension: DimensionKey,
    /// 原文からそのまま切り出した証拠（最大120字）。
    pub quote: String,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DiagnosisItem {
    pub dimension: DimensionKey,
    pub label: String,
    pub evidence: String,
    pub why: String,
    pub fix: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ViewScore {
    pub total: i64,
    pub grade: String,
    pub dimensions: Vec<DimensionResult>,
    pub evidence: Vec<Evidence>,
    pub thin: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

const CLICHE: &[&str] = &[
    "いかがでしたか",
    "まとめると",
    "重要なのは",
    "本記事では",
    "と言えるでしょう",
    "と言えます",
    "ではないでしょうか",
    "に違いありません",
    "欠かせません",
    "ポイントです",
    "ご紹介します",
    "解説します",
    "delve",
    "in conclusion",
    "it's important to note",
    "moreover",
    "furthermore",
    "in today's world",
];
const ABSTRACT: &[&str] = &[
    "価値",
    "可能性",
    "重要性",
    "効果",
    "向上",
    "実現",
    "未来",
    "成長",
    "発展",
    "最適化",
    "効率化",
    "革新",
    "クオリティ",
    "ポテンシャル",
];
const BUZZ: &[&str] = &[
    "革新的",
    "画期的",
    "革命",
    "最強",
    "究極",
    "完全",
    "衝撃",
    "必見",
    "神",
    "ヤバい",
    "すごい",
    "驚異的",
    "圧倒的",
];
const CONNECTIVES: &[&str] = &[
    "まず",
    "次に",
    "さらに",
    "そして",
    "また",
    "最後に",
    "一方で",
    "しかしながら",
    "したがって",
    "つまり",
];
const HEDGE: &[&str] = &[
    "一方で",
    "メリットもあれば",
    "デメリットも",
    "場合があります",
    "可能性があります",
    "とも言えます",
    "人それぞれ",
];

pub struct DimensionDef {
    pub key: DimensionKey,
    pub label: &'static str,
    pub weight: i64,
}

pub const DIMENSION_DEFS: &[DimensionDef] = &[
    DimensionDef {
        key: DimensionKey::Cliche,
        label: "定型句・決まり文句",
        weight: 20,
    },
    DimensionDef {
        key: DimensionKey::Vague,
        label: "具体性の欠如",
        weight: 25,
    },
    DimensionDef {
        key: DimensionKey::Abstract,
        label: "抽象語の裸使い",
        weight: 15,
    },
    DimensionDef {
        key: DimensionKey::Repeat,
        label: "繰り返し・冗長",
        weight: 15,
    },
    DimensionDef {
        key: DimensionKey::Mechanical,
        label: "構造の機械性",
        weight: 15,
    },
    DimensionDef {
        key: DimensionKey::Bait,
        label: "煽り・両論併記",
        weight: 10,
    },
];

fn clamp(x: f64) -> i64 {
    // JS: Math.max(0, Math.min(100, Math.round(x)))。負数側は 0 に潰れるため
    // Math.round（0.5 は +∞ 方向）と f64::round（0.5 は 0 から遠い方向）の
    // 差は結果に現れない。
    (x.round() as i64).clamp(0, 100)
}

fn count_occurrences(text: &str, word: &str) -> i64 {
    if word.is_empty() {
        return 0;
    }
    let mut count = 0i64;
    let mut from = 0usize;
    while let Some(idx) = text[from..].find(word) {
        count += 1;
        from += idx + word.len();
    }
    count
}

fn count_words(text: &str, words: &[&str]) -> i64 {
    words.iter().map(|w| count_occurrences(text, w)).sum()
}

fn sentences(text: &str) -> Vec<String> {
    text.split(['。', '！', '？', '\n'])
        .map(|s| s.trim().to_string())
        .filter(|s| js_len(s) >= 4)
        .collect()
}

/// JS の String.length / slice の char 単位版（モジュール冒頭の差分注記参照）。
fn js_len(s: &str) -> usize {
    s.chars().count()
}

fn take_chars(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn slice_chars(s: &str, start: usize, end: usize) -> String {
    s.chars()
        .skip(start)
        .take(end.saturating_sub(start))
        .collect()
}

// グレードは煽りラベル（2026-11-17 ユーザー指示「煽り感満載」）。
// 境界とスコア計算は従来通り変えない。表示名だけが煽りになった。
fn grade(total: i64) -> String {
    if total < 20 {
        "辛うじて人間"
    } else if total < 40 {
        "AI臭あり"
    } else if total < 60 {
        "Slop予備軍"
    } else if total < 80 {
        "Slop確定"
    } else {
        "重度Slop"
    }
    .to_string()
}

/// スコア帯ごとの一言判決（煽り文句）。スコアから決定的に選ぶため、
/// 同じスコアなら必ず同じ判決になる。結果画面の見出しとカードに使う。
pub fn verdict_for(score: i64) -> &'static str {
    if score < 10 {
        "奇跡。人間が書いた形跡がある。"
    } else if score < 20 {
        "ほぼ人間。だが油断するとすぐAIに寄るぞ。"
    } else if score < 40 {
        "うっすらAI臭。誤魔化せてると思うな。"
    } else if score < 60 {
        "中身スカスカまであと一歩。言い逃れは効かない。"
    } else if score < 80 {
        "はい、Slopです。言い訳は受け付けない。"
    } else {
        "Slopの化身。人間、辞めたんか？"
    }
}

/// UX摩擦の一言判決。
pub fn ux_verdict_for(friction: i64) -> &'static str {
    if friction < 20 {
        "摩擦なし。今日だけは褒めてやる。"
    } else if friction < 40 {
        "まあ我慢できる。次は迷わせるな。"
    } else if friction < 60 {
        "迷子製造機。来た人を帰す気か？"
    } else if friction < 80 {
        "摩擦まみれ。触るたびに人を消耗させるな。"
    } else {
        "開いた時点で敗北宣言。作り直せ。"
    }
}

/// 外観スコアの一言判決。
pub fn appearance_verdict_for(score: i64) -> &'static str {
    if score < 20 {
        "見た目はまとも。今日はここだけ褒める。"
    } else if score < 40 {
        "量産顔に寄り始めてる。個性、どこ置いた？"
    } else if score < 60 {
        "テンプレの匂いがする。既視感の塊だ。"
    } else if score < 80 {
        "AI生成丸出しの顔。名前を隠せば判別不能。"
    } else {
        "見た目が完全に量産品。人間味ゼロ。"
    }
}

// ---- URL 検証 ----

/// WHATWG URL の部分集合パース結果（モジュール冒頭の差分注記参照）。
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedUrl {
    pub scheme: String,
    /// 小文字化済み。IPv6 リテラルは角括弧つき（JS の hostname と同じ形）。
    pub host: String,
    pub port: Option<u16>,
    pub path: String,
    pub query: Option<String>,
}

fn remove_dot_segments(path: &str) -> String {
    let mut out: Vec<&str> = Vec::new();
    for seg in path.split('/') {
        match seg {
            "." => {}
            ".." => {
                out.pop();
            }
            s => out.push(s),
        }
    }
    let mut result = out.join("/");
    if !result.starts_with('/') {
        result = format!("/{result}");
    }
    if (path.ends_with("/.") || path.ends_with("/..")) && !result.ends_with('/') {
        result.push('/');
    }
    result
}

/// `new URL(raw)` の部分集合。解釈できなければ None。
pub fn parse_url(raw: &str) -> Option<ParsedUrl> {
    let no_frag = raw.split('#').next().unwrap_or("");
    let scheme_end = no_frag.find(':')?;
    let scheme_raw = &no_frag[..scheme_end];
    if scheme_raw.is_empty()
        || !scheme_raw
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic())
        || !scheme_raw
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
    {
        return None;
    }
    let scheme = scheme_raw.to_ascii_lowercase();
    let rest = &no_frag[scheme_end + 1..];
    let rest = rest.strip_prefix("//").unwrap_or(rest);
    let authority_end = rest.find(['/', '?']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let tail = &rest[authority_end..];
    // ユーザー情報（検証側で非空なら弾く。ここでは host 抽出のために外す）
    let hostport = match authority.rfind('@') {
        Some(at) => &authority[at + 1..],
        None => authority,
    };
    let (host_raw, port) = if let Some(stripped) = hostport.strip_prefix('[') {
        let close = stripped.find(']')?;
        let host = &stripped[..close];
        let after = &stripped[close + 1..];
        let port = if let Some(p) = after.strip_prefix(':') {
            parse_port(p)?
        } else if after.is_empty() {
            None
        } else {
            return None;
        };
        (format!("[{}]", host.to_ascii_lowercase()), port)
    } else {
        match hostport.rfind(':') {
            Some(colon) => {
                let port = parse_port(&hostport[colon + 1..])?;
                (hostport[..colon].to_ascii_lowercase(), port)
            }
            None => (hostport.to_ascii_lowercase(), None),
        }
    };
    if host_raw.is_empty() {
        return None;
    }
    let (path_raw, query) = match tail.find('?') {
        Some(q) => (&tail[..q], Some(tail[q + 1..].to_string())),
        None => (tail, None),
    };
    let path = if path_raw.is_empty() {
        "/".to_string()
    } else {
        remove_dot_segments(path_raw)
    };
    Some(ParsedUrl {
        scheme,
        host: host_raw,
        port,
        path,
        query,
    })
}

fn parse_port(s: &str) -> Option<Option<u16>> {
    if s.is_empty() {
        return Some(None);
    }
    if !s.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let value: u32 = s.parse().ok()?;
    if value > 65535 {
        return None;
    }
    Some(Some(value as u16))
}

impl ParsedUrl {
    pub fn to_string_normalized(&self) -> String {
        let default_port = match self.scheme.as_str() {
            "http" => Some(80),
            "https" => Some(443),
            _ => None,
        };
        let port_part = match self.port {
            Some(p) if Some(p) != default_port => format!(":{p}"),
            _ => String::new(),
        };
        let query_part = match &self.query {
            Some(q) => format!("?{q}"),
            None => String::new(),
        };
        format!(
            "{}://{}{}{}{}",
            self.scheme, self.host, port_part, self.path, query_part
        )
    }
}

/// URL 内のユーザー名/パスワード（どちらかが非空なら true）。
fn url_has_credentials(raw: &str) -> bool {
    let Some(scheme_end) = raw.find(':') else {
        return false;
    };
    let rest = raw[scheme_end + 1..]
        .strip_prefix("//")
        .unwrap_or(&raw[scheme_end + 1..]);
    let authority_end = rest.find(['/', '?', '#']).unwrap_or(rest.len());
    let authority = &rest[..authority_end];
    let Some(at) = authority.rfind('@') else {
        return false;
    };
    let userinfo = &authority[..at];
    let (username, password) = match userinfo.find(':') {
        Some(c) => (&userinfo[..c], &userinfo[c + 1..]),
        None => (userinfo, ""),
    };
    !username.is_empty() || !password.is_empty()
}

/// 診断対象 URL を検証して正規化する。不正なら None。
/// SSRF の足場にしないため、http/https のみ・URL 内認証情報なし・
/// ローカル/プライベート宛先（localhost、.local、プライベートIPリテラル）を弾く。
/// 名前解決後の宛先チェックはサーバー側 fetch でも行うが、ここは入力段階の門番。
/// 原本は `unknown` を受けるため、JSON 値（文字列以外は None）で受ける。
pub fn validate_view_url(value: Option<&Value>) -> Option<String> {
    let raw = value.and_then(|v| v.as_str())?.trim();
    if raw.is_empty() || js_len(raw) > MAX_URL_LENGTH {
        return None;
    }
    let url = parse_url(raw)?;
    if url.scheme != "http" && url.scheme != "https" {
        return None;
    }
    if url_has_credentials(raw) {
        return None;
    }
    let host = url.host.to_ascii_lowercase();
    if host.is_empty()
        || host == "localhost"
        || host.ends_with(".local")
        || host.ends_with(".internal")
    {
        return None;
    }
    if is_private_ip_literal(&host) {
        return None;
    }
    Some(url.to_string_normalized())
}

/// IPv4/IPv6 リテラルがプライベート/ループバック/リンクローカルかどうか。
pub fn is_private_ip_literal(host: &str) -> bool {
    let parts: Vec<&str> = host.split('.').collect();
    if parts.len() == 4
        && parts
            .iter()
            .all(|p| (1..=3).contains(&p.len()) && p.chars().all(|c| c.is_ascii_digit()))
    {
        let a: i64 = parts[0].parse().unwrap_or(0);
        let b: i64 = parts[1].parse().unwrap_or(0);
        if a == 10 || a == 127 || a == 0 {
            return true;
        }
        if a == 172 && (16..=31).contains(&b) {
            return true;
        }
        if a == 192 && b == 168 {
            return true;
        }
        if a == 169 && b == 254 {
            return true;
        }
        return false;
    }
    let h = host.strip_prefix('[').unwrap_or(host);
    let h = h.strip_suffix(']').unwrap_or(h);
    if h == "::1"
        || h.starts_with("fe8")
        || h.starts_with("fe9")
        || h.starts_with("fea")
        || h.starts_with("feb")
    {
        return true;
    }
    if h.starts_with("fc") || h.starts_with("fd") {
        return true;
    }
    false
}

/// 相対 URL 参照を base に対して解決する（fetch のリダイレクト用、WHATWG の部分集合）。
pub fn resolve_url_reference(base: &str, reference: &str) -> Option<String> {
    let reference = reference.trim();
    if reference.is_empty() || reference.starts_with('#') {
        return Some(base.split('#').next().unwrap_or("").to_string());
    }
    // 絶対 URL（スキームつき）はそのまま。検証は呼び出し側の validate_view_url。
    if reference
        .chars()
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic())
        && reference.contains("://")
    {
        return Some(reference.to_string());
    }
    let parsed = parse_url(base)?;
    let origin = {
        let default_port = match parsed.scheme.as_str() {
            "http" => Some(80),
            "https" => Some(443),
            _ => None,
        };
        let port_part = match parsed.port {
            Some(p) if Some(p) != default_port => format!(":{p}"),
            _ => String::new(),
        };
        format!("{}://{}{}", parsed.scheme, parsed.host, port_part)
    };
    if let Some(stripped) = reference.strip_prefix("//") {
        return Some(format!("{}://{}", parsed.scheme, stripped));
    }
    if reference.starts_with('/') {
        return Some(format!("{origin}{reference}"));
    }
    if let Some(q) = reference.strip_prefix('?') {
        return Some(format!("{}{}?{}", origin, parsed.path, q));
    }
    let dir = match parsed.path.rfind('/') {
        Some(i) => &parsed.path[..=i],
        None => "/",
    };
    Some(format!("{origin}{dir}{reference}"))
}

// ---- HTML 簡易処理（原本の正規表現/文字列処理の範囲で再現） ----

fn chars_of(s: &str) -> Vec<char> {
    s.chars().collect()
}

fn to_string(chars: &[char]) -> String {
    chars.iter().collect()
}

/// ASCII 英字の大文字小文字を無視して位置 pos で pat が始まるか。
fn eq_ci_at(chars: &[char], pos: usize, pat: &str) -> bool {
    let pat: Vec<char> = pat.chars().collect();
    if pos + pat.len() > chars.len() {
        return false;
    }
    pat.iter()
        .enumerate()
        .all(|(i, p)| chars[pos + i].eq_ignore_ascii_case(p))
}

fn find_ci(chars: &[char], pat: &str, from: usize) -> Option<usize> {
    let pat_len = pat.chars().count();
    if pat_len == 0 || chars.len() < pat_len {
        return None;
    }
    (from..=chars.len() - pat_len).find(|&i| eq_ci_at(chars, i, pat))
}

fn contains_ci(chars: &[char], pat: &str) -> bool {
    find_ci(chars, pat, 0).is_some()
}

/// JS の \s（Unicode 空白）に寄せた判定。
fn is_js_space(c: char) -> bool {
    c.is_whitespace()
}

/// `/\s+/g → " "` ＋ trim（JS の replace(/\s+/g," ").trim()）。
fn collapse_ws(s: &str) -> String {
    let mut out = String::new();
    let mut in_ws = false;
    for c in s.chars() {
        if is_js_space(c) {
            in_ws = true;
        } else {
            if in_ws && !out.is_empty() {
                out.push(' ');
            }
            in_ws = false;
            out.push(c);
        }
    }
    out
}

fn decode_entities(s: &str) -> String {
    let mut out = s.replace("&nbsp;", " ");
    out = out.replace("&amp;", "&");
    out = out.replace("&lt;", "<");
    out = out.replace("&gt;", ">");
    out = out.replace("&quot;", "\"");
    out = out.replace("&#39;", "'").replace("&apos;", "'");
    // &#(\d+); → String.fromCodePoint(n)
    let chars = chars_of(&out);
    let mut result = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '&' && i + 1 < chars.len() && chars[i + 1] == '#' {
            let mut j = i + 2;
            let mut digits = String::new();
            while j < chars.len() && chars[j].is_ascii_digit() {
                digits.push(chars[j]);
                j += 1;
            }
            if !digits.is_empty() && j < chars.len() && chars[j] == ';' {
                if let Ok(n) = digits.parse::<u32>() {
                    if let Some(c) = char::from_u32(n) {
                        result.push(c);
                        i = j + 1;
                        continue;
                    }
                }
            }
        }
        result.push(chars[i]);
        i += 1;
    }
    result
}

/// `/<[^>]+>/g` を除去する。
fn strip_tags(html: &str) -> String {
    let chars = chars_of(html);
    let mut out: Vec<char> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' {
            let mut j = i + 1;
            let mut closed = false;
            while j < chars.len() {
                if chars[j] == '>' {
                    closed = j > i + 1;
                    break;
                }
                j += 1;
            }
            if closed {
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    to_string(&out)
}

/// `<tag ...> ... </tag>` のブロックを replacement で置換する
/// （`<(tag)[\s\S]*?<\/\1>/gi → replacement` の再現）。
fn remove_tag_blocks(html: &str, tags: &[&str], replacement: &str) -> String {
    let mut chars = chars_of(html);
    let rep: Vec<char> = chars_of(replacement);
    let mut scan_from = 0usize;
    loop {
        // 最も手前で始まる開始タグを探す
        let mut found: Option<(usize, String)> = None;
        for tag in tags {
            let pat = format!("<{tag}");
            if let Some(idx) = find_ci(&chars, &pat, scan_from) {
                if found.as_ref().is_none_or(|(fi, _)| idx < *fi) {
                    found = Some((idx, tag.to_string()));
                }
            }
        }
        let Some((start, tag)) = found else { break };
        let close_pat = format!("</{tag}>");
        let Some(close_start) = find_ci(&chars, &close_pat, start) else {
            break;
        };
        let close_end = close_start + close_pat.chars().count();
        let mut next: Vec<char> = Vec::with_capacity(chars.len());
        next.extend_from_slice(&chars[..start]);
        next.extend_from_slice(&rep);
        next.extend_from_slice(&chars[close_end..]);
        scan_from = start + rep.len();
        chars = next;
    }
    to_string(&chars)
}

/// 開始タグ `<name ...>` の (開始位置, '>' の次位置)。pred はタグ名直後の文字で絞る。
fn find_open_tag(chars: &[char], name: &str, from: usize) -> Option<(usize, usize)> {
    let pat = format!("<{name}");
    let mut pos = from;
    loop {
        let idx = find_ci(chars, &pat, pos)?;
        let after = idx + pat.chars().count();
        // [^>]* を読み飛ばして '>' まで
        let mut j = after;
        let mut ok = false;
        while j < chars.len() {
            if chars[j] == '>' {
                ok = true;
                break;
            }
            j += 1;
        }
        if ok {
            return Some((idx, j + 1));
        }
        pos = idx + 1;
    }
}

/// `<name ...>` 開始タグのタグ文字列（'<' から '>' まで）一覧。
fn open_tags(html: &str, names: &[&str]) -> Vec<String> {
    let chars = chars_of(html);
    let mut out = Vec::new();
    for name in names {
        let mut from = 0;
        while let Some((start, content_start)) = find_open_tag(&chars, name, from) {
            out.push(to_string(&chars[start..content_start]));
            from = content_start;
        }
    }
    out
}

/// タグ文字列内の属性値（`attr=["']...["']`、名前は大文字小文字無視で部分一致。
/// 原本の正規表現が data-name= のような前方つき名前にも当たる挙動に寄せる）。
/// (値, 属性名の開始位置) を返す。
fn attr_value(tag: &str, attr: &str) -> Option<(String, usize)> {
    let chars = chars_of(tag);
    let pat = format!("{attr}=");
    let pos = find_ci(&chars, &pat, 0)?;
    let mut i = pos + pat.chars().count();
    if i >= chars.len() {
        return None;
    }
    let quote = chars[i];
    if quote != '"' && quote != '\'' {
        return None;
    }
    i += 1;
    let start = i;
    while i < chars.len() && chars[i] != quote {
        i += 1;
    }
    if i >= chars.len() {
        return None;
    }
    Some((to_string(&chars[start..i]), pos))
}

/// `\battr=` の有無（alt= / width= 等。前の文字が単語文字なら境界なしとして除外）。
fn has_word_attr(tag: &str, attr: &str) -> bool {
    let chars = chars_of(tag);
    let pat = format!("{attr}=");
    let mut from = 0;
    while let Some(pos) = find_ci(&chars, &pat, from) {
        let boundary = pos == 0 || {
            let prev = chars[pos - 1];
            !(prev.is_ascii_alphanumeric() || prev == '_')
        };
        if boundary {
            return true;
        }
        from = pos + 1;
    }
    false
}

fn meta_content(html: &str, key: &str) -> String {
    let chars = chars_of(html);
    let mut tags: Vec<(String, usize)> = Vec::new();
    let mut from = 0;
    while let Some((start, content_start)) = find_open_tag(&chars, "meta", from) {
        tags.push((to_string(&chars[start..content_start]), start));
        from = content_start;
    }
    // 原本は「name/property が前」パターンを文書全体で先に試し、次に逆順を試す
    for pass in 0..2 {
        for (tag, _) in &tags {
            let name_attr = attr_value(tag, "name")
                .filter(|(v, _)| v == key)
                .or_else(|| attr_value(tag, "property").filter(|(v, _)| v == key));
            let Some((_, name_pos)) = name_attr else {
                continue;
            };
            let Some((content, content_pos)) = attr_value(tag, "content") else {
                continue;
            };
            let order_ok = if pass == 0 {
                name_pos < content_pos
            } else {
                content_pos < name_pos
            };
            if order_ok {
                return decode_entities(&content).trim().to_string();
            }
        }
    }
    String::new()
}

/// 直接取得した HTML が「SPA の殻」らしいかどうか。
/// 本文が薄く、スクリプトが多く、アプリのルート要素がある場合は、
/// サーバー側 fetch では中身が見えていない可能性が高い。
pub fn needs_render_fallback(html: &str, text_chars: usize) -> bool {
    if text_chars >= THIN_TEXT_CHARS {
        return false;
    }
    let chars = chars_of(html);
    let mut script_count = 0i64;
    let mut from = 0;
    while let Some(idx) = find_ci(&chars, "<script", from) {
        let after = idx + "<script".chars().count();
        if after < chars.len() && (is_js_space(chars[after]) || chars[after] == '>') {
            script_count += 1;
        }
        from = idx + 1;
    }
    let has_app_root = ["root", "app", "__next"].iter().any(|id| {
        ["id=\"", "id='"].iter().any(|prefix| {
            let pat = format!("{prefix}{id}");
            let pat = if prefix.ends_with('"') {
                format!("{pat}\"")
            } else {
                format!("{pat}'")
            };
            contains_ci(&chars, &pat)
        })
    });
    script_count >= 3 || has_app_root
}

/// HTML から診断対象を取り出す。script/style 等を落とし、タグを改行に変えて
/// 行単位に整え、連続重複行を畳む。依存ライブラリなしの簡易抽出（MVP）で、
/// ナビ等の定型部は完全には除けない前提 — その分は診断でなく採点の誤差として扱う。
pub fn extract_page(html: &str, url: &str) -> PageData {
    let chars = chars_of(html);
    let title = match find_open_tag(&chars, "title", 0) {
        Some((_, content_start)) => {
            let close = find_ci(&chars, "</title>", content_start).unwrap_or(chars.len());
            let inner = to_string(&chars[content_start..close]);
            decode_entities(&strip_tags(&inner)).trim().to_string()
        }
        None => String::new(),
    };
    let description = {
        let d = meta_content(html, "description");
        if d.is_empty() {
            meta_content(html, "og:description")
        } else {
            d
        }
    };
    let mut headings: Vec<String> = Vec::new();
    {
        let mut from = 0;
        loop {
            // <h1>/<h2 のうち手前にある方
            let h1 = find_open_tag(&chars, "h1", from);
            let h2 = find_open_tag(&chars, "h2", from);
            let next = match (h1, h2) {
                (Some(a), Some(b)) => Some(if a.0 <= b.0 { a } else { b }),
                (Some(a), None) => Some(a),
                (None, Some(b)) => Some(b),
                (None, None) => None,
            };
            let Some((_, content_start)) = next else {
                break;
            };
            let close1 = find_ci(&chars, "</h1>", content_start);
            let close2 = find_ci(&chars, "</h2>", content_start);
            let close = match (close1, close2) {
                (Some(a), Some(b)) => a.min(b),
                (Some(a), None) => a,
                (None, Some(b)) => b,
                (None, None) => chars.len(),
            };
            let inner = to_string(&chars[content_start..close]);
            let h = decode_entities(&strip_tags(&inner)).trim().to_string();
            if !h.is_empty() {
                headings.push(take_chars(&h, 120));
            }
            if headings.len() >= 30 {
                break;
            }
            from = close;
        }
    }
    let mut body = remove_tag_blocks(
        html,
        &["script", "style", "noscript", "svg", "template"],
        " ",
    );
    body = remove_comments(&body);
    body = replace_closing_block_tags(&body);
    body = replace_br_tags(&body);
    let body = decode_entities(&strip_tags(&body));
    let mut lines: Vec<String> = Vec::new();
    for line in body.split('\n') {
        let t = collapse_ws(line);
        if js_len(&t) < 2 {
            continue;
        }
        if lines.last().is_some_and(|last| last == &t) {
            continue;
        }
        lines.push(t);
    }
    let text = take_chars(&lines.join("\n"), MAX_SCORE_TEXT_CHARS);
    PageData {
        url: url.to_string(),
        title,
        description,
        headings,
        text,
        ux: extract_ux_signals(html),
        rendered: false,
    }
}

/// `<!--[\s\S]*?-->` → " "
fn remove_comments(html: &str) -> String {
    let chars = chars_of(html);
    let mut out: Vec<char> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if eq_ci_at(&chars, i, "<!--") {
            if let Some(end) = find_ci(&chars, "-->", i + 4) {
                out.push(' ');
                i = end + 3;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    to_string(&out)
}

/// `</(p|div|section|article|li|tr|h[1-6]|blockquote)>` → "\n"
fn replace_closing_block_tags(html: &str) -> String {
    let names = [
        "p",
        "div",
        "section",
        "article",
        "li",
        "tr",
        "blockquote",
        "h1",
        "h2",
        "h3",
        "h4",
        "h5",
        "h6",
    ];
    let chars = chars_of(html);
    let mut out: Vec<char> = Vec::new();
    let mut i = 0;
    'outer: while i < chars.len() {
        if chars[i] == '<' && i + 1 < chars.len() && chars[i + 1] == '/' {
            for name in names {
                let pat = format!("</{name}>");
                if eq_ci_at(&chars, i, &pat) {
                    out.push('\n');
                    i += pat.chars().count();
                    continue 'outer;
                }
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    to_string(&out)
}

/// `<br\s*\/?>` → "\n"
fn replace_br_tags(html: &str) -> String {
    let chars = chars_of(html);
    let mut out: Vec<char> = Vec::new();
    let mut i = 0;
    while i < chars.len() {
        if eq_ci_at(&chars, i, "<br") {
            let mut j = i + 3;
            while j < chars.len() && is_js_space(chars[j]) {
                j += 1;
            }
            if j < chars.len() && chars[j] == '/' {
                j += 1;
            }
            if j < chars.len() && chars[j] == '>' {
                out.push('\n');
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    to_string(&out)
}

/// `<tag ...>...</tag>` の内側テキスト一覧（見出し・段落・アンカー抽出用）。
fn inner_blocks(html: &str, open_pred: &[&str], close_tags: &[&str]) -> Vec<String> {
    let chars = chars_of(html);
    let mut out = Vec::new();
    let mut from = 0;
    loop {
        let mut best: Option<(usize, usize)> = None;
        for name in open_pred {
            if let Some((start, content_start)) = find_open_tag(&chars, name, from) {
                if best.is_none_or(|(bs, _)| start < bs) {
                    best = Some((start, content_start));
                }
            }
        }
        let Some((_, content_start)) = best else {
            break;
        };
        let mut close: Option<usize> = None;
        for ct in close_tags {
            let pat = format!("</{ct}>");
            if let Some(idx) = find_ci(&chars, &pat, content_start) {
                close = Some(close.map_or(idx, |c: usize| c.min(idx)));
            }
        }
        let end = close.unwrap_or(chars.len());
        out.push(to_string(&chars[content_start..end]));
        from = end;
    }
    out
}

const CTA_WORDS: &[&str] = &[
    "始める",
    "登録",
    "申し込",
    "購入",
    "ダウンロード",
    "無料",
    "予約",
    "注文",
    "ログイン",
    "start",
    "sign up",
    "signup",
    "download",
    "buy",
    "get started",
];

/// `<a\s[^>]*href` の出現数（ci）。
fn count_anchor_href(source: &str) -> i64 {
    let chars = chars_of(source);
    let mut count = 0i64;
    let mut from = 0;
    while let Some(idx) = find_ci(&chars, "<a", from) {
        let after = idx + 2;
        if after < chars.len() && is_js_space(chars[after]) {
            // [^>]*href: '>' より前に href が現れるか
            let mut j = after;
            let mut hit = false;
            while j < chars.len() && chars[j] != '>' {
                if eq_ci_at(&chars, j, "href") {
                    hit = true;
                    break;
                }
                j += 1;
            }
            if hit {
                count += 1;
            }
        }
        from = idx + 1;
    }
    count
}

/// class=/id= の引用符つき値に needles のいずれかを含むか（ci）。
fn class_or_id_contains(source: &str, needles: &[&str]) -> bool {
    for attr in ["class", "id"] {
        let mut from = 0;
        let chars = chars_of(source);
        while let Some(pos) = find_ci(&chars, &format!("{attr}="), from) {
            let mut i = pos + attr.chars().count() + 1;
            if i < chars.len() && (chars[i] == '"' || chars[i] == '\'') {
                let quote = chars[i];
                i += 1;
                let start = i;
                while i < chars.len() && chars[i] != quote {
                    i += 1;
                }
                let value = to_string(&chars[start..i]).to_lowercase();
                if needles.iter().any(|n| value.contains(n)) {
                    return true;
                }
            }
            from = pos + 1;
        }
    }
    false
}

/// HTML から UX/配置シグナルを数える。実レンダリングはしない前提で、構造から確実に言えることだけを取る。
pub fn extract_ux_signals(html: &str) -> UxSignals {
    let mut s = empty_ux_signals();
    let chars = chars_of(html);
    s.has_viewport = open_tags(html, &["meta"])
        .iter()
        .any(|t| attr_value(t, "name").is_some_and(|(v, _)| v.eq_ignore_ascii_case("viewport")));
    s.has_lang = open_tags(html, &["html"])
        .iter()
        .any(|t| attr_value(t, "lang").is_some());

    // 見出しレベルを出現順に収集する
    let mut positioned: Vec<(usize, i64)> = Vec::new();
    for d in 1..=6i64 {
        let name = format!("h{d}");
        let mut from = 0;
        while let Some((start, content_start)) = find_open_tag(&chars, &name, from) {
            positioned.push((start, d));
            from = content_start;
        }
    }
    positioned.sort_by_key(|(pos, _)| *pos);
    let levels: Vec<i64> = positioned.into_iter().map(|(_, l)| l).collect();
    s.h1_count = levels.iter().filter(|l| **l == 1).count() as i64;
    for i in 1..levels.len() {
        if levels[i] > levels[i - 1] + 1 {
            s.heading_skips += 1;
        }
    }

    let nav_blocks = inner_blocks_raw(html, "nav");
    let header_blocks = inner_blocks_raw(html, "header");
    let nav_source: &[String] = if !nav_blocks.is_empty() {
        &nav_blocks
    } else {
        &header_blocks
    };
    s.nav_link_count = nav_source.iter().map(|b| count_anchor_href(b)).sum();
    s.total_links = count_anchor_href(html);

    let mut link_order: Vec<String> = Vec::new();
    let mut link_counts: HashMap<String, i64> = HashMap::new();
    for inner in inner_blocks(html, &["a"], &["a"]) {
        let t = collapse_ws(&decode_entities(&strip_tags(&inner)));
        let len = js_len(&t);
        if (1..=30).contains(&len) {
            if !link_counts.contains_key(&t) {
                link_order.push(t.clone());
            }
            *link_counts.entry(t).or_insert(0) += 1;
        }
    }
    let mut dups: Vec<DuplicateLinkText> = link_order
        .into_iter()
        .filter_map(|text| {
            let count = link_counts[&text];
            if count >= 3 {
                Some(DuplicateLinkText { text, count })
            } else {
                None
            }
        })
        .collect();
    // JS の sort は安定ソート: 同数は出現順を保つ
    dups.sort_by_key(|a| std::cmp::Reverse(a.count));
    s.duplicate_link_texts = dups.into_iter().take(3).collect();

    let img_tags = open_tags(html, &["img"]);
    s.images = img_tags.len() as i64;
    s.images_missing_alt = img_tags.iter().filter(|t| !has_word_attr(t, "alt")).count() as i64;
    s.images_missing_size = img_tags
        .iter()
        .filter(|t| !(has_word_attr(t, "width") && has_word_attr(t, "height")))
        .count() as i64;

    let mut label_fors: HashSet<String> = HashSet::new();
    for tag in open_tags(html, &["label"]) {
        if let Some((v, _)) = attr_value(&tag, "for") {
            label_fors.insert(v);
        }
    }
    let mut input_tags: Vec<String> = Vec::new();
    for name in ["input", "select", "textarea"] {
        input_tags.extend(open_tags(html, &[name]));
    }
    let input_tags: Vec<String> = input_tags
        .into_iter()
        .filter(|t| {
            let ty = attr_value(t, "type").map(|(v, _)| v.to_lowercase());
            !matches!(
                ty.as_deref(),
                Some("hidden") | Some("submit") | Some("button")
            )
        })
        .collect();
    s.inputs = input_tags.len() as i64;
    s.inputs_missing_label = input_tags
        .iter()
        .filter(|t| {
            if contains_ci(&chars_of(t), "aria-label=") {
                return false;
            }
            let id = attr_value(t, "id").map(|(v, _)| v);
            !id.is_some_and(|id| label_fors.contains(&id))
        })
        .count() as i64;

    s.small_font_count = count_small_fonts(html);
    s.modal_count = count_modals(html);

    match find_open_tag(&chars, "h1", 0) {
        None => s.chars_before_first_heading = -1,
        Some((start, _)) => {
            let before = to_string(&chars[..start]);
            let before = remove_tag_blocks(&before, &["script", "style", "noscript", "svg"], " ");
            s.chars_before_first_heading =
                js_len(&collapse_ws(&decode_entities(&strip_tags(&before)))) as i64;
        }
    }

    let body_start = find_open_tag(&chars, "body", 0)
        .map(|(s0, _)| s0)
        .unwrap_or(0);
    let early = slice_chars(&to_string(&chars), body_start, body_start + 6000);
    let early_chars = chars_of(&early);
    s.has_early_cta = find_open_tag(&early_chars, "button", 0).is_some()
        || inner_blocks(&early, &["a"], &["a"]).iter().any(|inner| {
            let t = decode_entities(&strip_tags(inner)).to_lowercase();
            CTA_WORDS.iter().any(|w| t.contains(w))
        })
        || class_or_id_contains(&early, &["cta", "btn-primary"]);

    let para_lens: Vec<i64> = inner_blocks(html, &["p"], &["p"])
        .iter()
        .map(|inner| js_len(&collapse_ws(&decode_entities(&strip_tags(inner)))) as i64)
        .filter(|n| *n > 0)
        .collect();
    s.long_paragraphs = para_lens.iter().filter(|n| **n > 300).count() as i64;
    s.max_paragraph_chars = para_lens.iter().max().copied().unwrap_or(0);
    s
}

/// `<tag ...>...</tag>` のブロック全体（開始タグ含む）を出現順に返す。
fn inner_blocks_raw(html: &str, tag: &str) -> Vec<String> {
    let chars = chars_of(html);
    let mut out = Vec::new();
    let mut from = 0;
    let close_pat = format!("</{tag}>");
    while let Some((start, content_start)) = find_open_tag(&chars, tag, from) {
        let close = find_ci(&chars, &close_pat, content_start).unwrap_or(chars.len());
        let end = if close == chars.len() {
            close
        } else {
            close + close_pat.chars().count()
        };
        out.push(to_string(&chars[start..end]));
        from = end;
    }
    out
}

/// `font-size:\s*(\d+(?:\.\d+)?)px` で 11 以下の数。
fn count_small_fonts(html: &str) -> i64 {
    let chars = chars_of(html);
    let mut count = 0i64;
    let mut from = 0;
    while let Some(idx) = find_ci(&chars, "font-size:", from) {
        let mut i = idx + "font-size:".chars().count();
        while i < chars.len() && is_js_space(chars[i]) {
            i += 1;
        }
        let start = i;
        let mut seen_dot = false;
        while i < chars.len() && (chars[i].is_ascii_digit() || (chars[i] == '.' && !seen_dot)) {
            if chars[i] == '.' {
                seen_dot = true;
            }
            i += 1;
        }
        if i > start && eq_ci_at(&chars, i, "px") {
            let num: f64 = to_string(&chars[start..i]).parse().unwrap_or(f64::NAN);
            if num <= 11.0 {
                count += 1;
            }
        }
        from = idx + 1;
    }
    count
}

/// div/section/dialog の class/id に modal|popup|cookie を含む要素数。
fn count_modals(html: &str) -> i64 {
    let mut count = 0i64;
    for name in ["div", "section", "dialog"] {
        for tag in open_tags(html, &[name]) {
            let hit = ["class", "id"].iter().any(|attr| {
                attr_value(&tag, attr).is_some_and(|(v, _)| {
                    let lv = v.to_lowercase();
                    ["modal", "popup", "cookie"].iter().any(|w| lv.contains(w))
                })
            });
            if hit {
                count += 1;
            }
        }
    }
    count
}

fn ux_grade(friction: i64) -> String {
    if friction < 20 {
        "文句なし（珍しい）"
    } else if friction < 40 {
        "まあ我慢できる"
    } else if friction < 60 {
        "迷子製造機"
    } else if friction < 80 {
        "摩擦まみれ"
    } else {
        "開いた時点で敗北"
    }
    .to_string()
}

/// UX/配置の摩擦スコアと所見。観点は HCD の原則（導線は少なく、配置と構造が
/// 次の一手を示す）に寄せる。全部入り口の数と構造から数えられる事実だけで組み、
/// 実レンダリングでしか分からないこと（実寸のタップ領域など）は扱わない。
pub fn score_ux(s: &UxSignals) -> UxResult {
    let mut friction: i64 = 0;
    let mut findings: Vec<(i64, UxFinding)> = Vec::new();
    let mut add = |points: i64, axis: &str, evidence: String, why: &str, fix: &str| {
        friction += points;
        findings.push((
            points,
            UxFinding {
                axis: axis.to_string(),
                severity: if points >= 10 {
                    "high"
                } else if points >= 6 {
                    "mid"
                } else {
                    "low"
                }
                .to_string(),
                evidence,
                why: why.to_string(),
                fix: fix.to_string(),
            },
        ));
    };

    // 主目的が単一の入力で即実行できるページ（検索トップ等）は、見出しタグの
    // 有無のような実装様式を摩擦として数えない。構造ではなく目的で見る。
    let single_purpose = s.inputs >= 1 && s.total_links <= 20 && s.nav_link_count <= 5;

    if !s.has_viewport {
        add(
            10,
            "モバイル前提",
            "viewport メタタグなし".into(),
            "今どき viewport なし？ スマホで見る人を最初から捨ててる。",
            "viewport を入れろ。モバイル幅を本体として設計し直せ。",
        );
    }
    if !single_purpose {
        if s.h1_count == 0 {
            add(
                12,
                "見出し構造",
                "h1 が0個".into(),
                "h1 が0個。何のページか、構造が白紙回答してる。",
                "主題を表す h1 を1つ置け。それ以外は言い訳だ。",
            );
        } else if s.h1_count >= 4 {
            add(
                16,
                "見出し構造",
                format!("h1 が{}個", s.h1_count),
                "h1 が主役争いして全員脇役。何のページか決められない。",
                "h1 は1つに絞れ。残りは h2 以下に格下げだ。",
            );
        } else if s.h1_count > 1 {
            add(
                8,
                "見出し構造",
                format!("h1 が{}個", s.h1_count),
                "h1 が複数。主題が分裂してて誰も覚えられない。",
                "h1 は1つに絞れ。残りは h2 以下に格下げだ。",
            );
        }
    }
    if s.heading_skips > 0 {
        add(
            (s.heading_skips * 6).min(12),
            "見出し構造",
            format!("見出しレベルの飛び {}箇所", s.heading_skips),
            "見出しの階層がすっ飛んでる。構造を読む側の身にもなれ。",
            "見出しレベルは順番に使え。飛ばすな。",
        );
    }
    if s.nav_link_count > 30 {
        add(
            20,
            "導線の数",
            format!("ナビ内リンク {}本", s.nav_link_count),
            "ナビがリンクのバーゲンセール。次に何を押せばいいか誰にも分からない。",
            "ナビは主要導線だけに絞れ。残りは階層を分けて隠せ。",
        );
    } else if s.nav_link_count > 15 {
        add(
            10,
            "導線の数",
            format!("ナビ内リンク {}本", s.nav_link_count),
            "導線が多すぎて迷路化してる。親切のつもりの詰め込みは迷惑だ。",
            "使われない導線はナビから外せ。",
        );
    }
    // nav 要素を使わないページでは上の観点が空振りするため、リンクの総量でも見る
    if s.total_links > 100 {
        add(
            16,
            "導線の総量",
            format!("ページ内リンク {}本", s.total_links),
            "リンクの海に主目的が沈没してる。全部大事は、全部どうでもいいと同義だ。",
            "一次導線とその他を分けろ。その他は別の場所に寄せろ。",
        );
    } else if s.total_links > 50 {
        add(
            8,
            "導線の総量",
            format!("ページ内リンク {}本", s.total_links),
            "リンクが多めで目移り確定。主役が霞んでる自覚あるか？",
            "使用頻度の低い導線は一次表示から外せ。",
        );
    }
    for dup in s.duplicate_link_texts.iter().take(2) {
        add(
            6,
            "導線の重複",
            format!("「{}」が{}回出現", dup.text, dup.count),
            "同じ行き先を何度も出すな。判断が分散して逆に選ばれなくなる。",
            "同じ行き先の導線は1つにまとめろ。",
        );
    }
    if s.images >= 3 && (s.images_missing_alt as f64) / (s.images as f64) >= 0.3 {
        add(
            10,
            "画像の扱い",
            format!("画像{}枚中 {}枚に alt なし", s.images, s.images_missing_alt),
            "alt なし画像の山。画像の意味がテキスト側に1ミリも渡ってない。",
            "意味のある画像には alt を付けろ。装飾は alt=\"\" で黙らせろ。",
        );
    }
    if s.images >= 3 && (s.images_missing_size as f64) / (s.images as f64) >= 0.5 {
        add(
            6,
            "画像の扱い",
            format!(
                "画像{}枚中 {}枚に寸法指定なし",
                s.images, s.images_missing_size
            ),
            "寸法指定なし。読み込むたびにレイアウトが暴れて配置が安定しない。",
            "width/height か aspect-ratio を指定しろ。当たり前だ。",
        );
    }
    if s.inputs_missing_label > 0 {
        add(
            10,
            "フォーム",
            format!(
                "入力欄{}件中 {}件にラベルなし",
                s.inputs, s.inputs_missing_label
            ),
            "ラベルなしの入力欄。当てずっぽうで入れろってことか？",
            "全入力欄に label か aria-label を付けろ。",
        );
    }
    if s.chars_before_first_heading > 600 {
        add(
            10,
            "ファーストビュー",
            format!("最初の見出しまで {} 字", s.chars_before_first_heading),
            "見出しが出てくる前に文章の壁。前置きが長い自覚、ある？",
            "冒頭に見出しと要点を置け。説明は後ろだ。",
        );
    } else if s.chars_before_first_heading == -1 && !single_purpose {
        add(
            6,
            "ファーストビュー",
            "見出し要素なし".into(),
            "冒頭に掴みゼロ。何の話か分からないまま読まされる側の苦痛を知れ。",
            "冒頭に見出しを置け。",
        );
    }
    if !s.has_early_cta && s.total_links > 0 {
        add(
            6,
            "ファーストビュー",
            "冒頭にボタン/CTAらしい導線なし".into(),
            "冒頭に次の一手なし。来た人をその場で立ち尽くさせるな。",
            "冒頭に主要導線を1つ置け。",
        );
    }
    if s.long_paragraphs >= 2 {
        add(
            8,
            "文章の壁",
            format!(
                "300字超の段落が {}件（最大{}字）",
                s.long_paragraphs, s.max_paragraph_chars
            ),
            "300字超の段落の連続。読む前に心が折れる文章の壁だ。",
            "段落を分けろ。要点は見出しと構造で運べ。",
        );
    }
    if s.small_font_count >= 3 {
        add(
            6,
            "文字サイズ",
            format!("11px以下の指定が {}箇所", s.small_font_count),
            "11px以下の文字を乱発。読ませる気がないなら最初から書くな。",
            "本文の文字サイズに下限を設けろ。",
        );
    }
    if s.modal_count >= 2 {
        add(
            8,
            "割り込み",
            format!("モーダル/ポップアップらしい要素が {}件", s.modal_count),
            "ポップアップで割り込みまくり。本体の導線が霞んで本末転倒だ。",
            "割り込みは1つまでに絞れ。",
        );
    }
    if !s.has_lang {
        add(
            4,
            "基本構造",
            "html の lang なし".into(),
            "lang すら宣言してない。基本の基本が抜けてる。",
            "html に lang を付けろ。",
        );
    }

    // 単一目的ページは、残りの小さな減点が積み上がっても摩擦の上限を抑える
    let total = clamp(if single_purpose {
        (friction.min(15)) as f64
    } else {
        friction as f64
    });
    findings.sort_by_key(|a| std::cmp::Reverse(a.0));
    let findings: Vec<UxFinding> = findings.into_iter().take(8).map(|(_, f)| f).collect();
    UxResult {
        friction: total,
        grade: ux_grade(total),
        findings,
    }
}

/// 本文テキストの6次元採点（プロトタイプ score.py v1 の移植。カタカナ語は具体性に入れない）。
pub fn score_text(text: &str) -> ViewScore {
    let n = js_len(text).max(1) as f64;
    let per1k = 1000.0 / n;
    let sents = sentences(text);
    let ns = (sents.len() as f64).max(1.0);

    let cliche_hits = count_words(text, CLICHE);
    let d_cliche = clamp(cliche_hits as f64 * per1k * 14.0);

    let abstract_hits = count_words(text, ABSTRACT);
    let digits = text.chars().filter(|c| c.is_ascii_digit()).count() as i64;
    let anchor = (digits * 2).min(30) as f64;
    let d_abstract = clamp(abstract_hits as f64 * per1k * 10.0 - anchor);

    let concrete = digits as f64
        + count_bracket_quotes(text) as f64 * 2.0
        + count_concrete_anchors(text) as f64 * 3.0;
    let d_vague = clamp(85.0 - concrete * per1k * 2.2);

    let text_chars = chars_of(text);
    let mut grams: HashMap<String, i64> = HashMap::new();
    if text_chars.len() >= 4 {
        for i in 0..=(text_chars.len() - 4) {
            *grams.entry(to_string(&text_chars[i..i + 4])).or_insert(0) += 1;
        }
    }
    let mut rep: i64 = 0;
    for c in grams.values() {
        if *c > 1 {
            rep += c - 1;
        }
    }
    let mut endings: HashMap<String, i64> = HashMap::new();
    for s in &sents {
        let sc = chars_of(s);
        if sc.len() >= 3 {
            *endings.entry(to_string(&sc[sc.len() - 3..])).or_insert(0) += 1;
        }
    }
    let mut end_rep: i64 = 0;
    for c in endings.values() {
        if *c > 1 {
            end_rep += c - 1;
        }
    }
    let d_repeat = clamp((rep as f64 / n) * 260.0 + end_rep as f64 * 9.0);

    let led = sents
        .iter()
        .filter(|s| CONNECTIVES.iter().any(|c| s.starts_with(c)))
        .count() as f64;
    let lens: Vec<f64> = sents.iter().map(|s| js_len(s) as f64).collect();
    let mean = lens.iter().sum::<f64>() / ns;
    let variance = lens.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / ns;
    let sd = variance.sqrt();
    let d_mech = clamp((led / ns) * 90.0 + (14.0 - sd).max(0.0) * 2.2);

    let buzz_hits =
        count_words(text, BUZZ) + count_occurrences(text, "！") + count_occurrences(text, "!");
    let hedge_hits = count_words(text, HEDGE);
    let d_bait = clamp(buzz_hits as f64 * per1k * 11.0 + hedge_hits as f64 * per1k * 7.0);

    let scores: [(DimensionKey, i64, i64); 6] = [
        (DimensionKey::Cliche, d_cliche, cliche_hits),
        (DimensionKey::Vague, d_vague, concrete.round() as i64),
        (DimensionKey::Abstract, d_abstract, abstract_hits),
        (DimensionKey::Repeat, d_repeat, rep + end_rep),
        (DimensionKey::Mechanical, d_mech, led as i64),
        (DimensionKey::Bait, d_bait, buzz_hits + hedge_hits),
    ];
    let dimensions: Vec<DimensionResult> = DIMENSION_DEFS
        .iter()
        .map(|def| {
            let (_, score, hits) = scores.iter().find(|(k, _, _)| *k == def.key).unwrap();
            DimensionResult {
                key: def.key,
                label: def.label.to_string(),
                score: *score,
                weight: def.weight,
                hits: *hits,
            }
        })
        .collect();
    let total = clamp(dimensions.iter().map(|d| d.score * d.weight).sum::<i64>() as f64 / 100.0);
    ViewScore {
        total,
        grade: grade(total),
        dimensions,
        evidence: collect_evidence(text, None),
        thin: js_len(text.trim()) < THIN_TEXT_CHARS,
    }
}

/// `/「[^」]{2,}」/g` のマッチ数。
fn count_bracket_quotes(text: &str) -> i64 {
    let chars = chars_of(text);
    let mut count = 0i64;
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '「' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '」' {
                j += 1;
            }
            if j < chars.len() && j - (i + 1) >= 2 {
                count += 1;
                i = j + 1;
                continue;
            }
        }
        i += 1;
    }
    count
}

/// `/\d{4}年|\d+月\d+日|\d+:\d+|\d+%|\d+円|\d+人|\d+分|\d+秒/g` のマッチ数。
/// 正規表現の代替順序どおりに左から最長ではなく「先に書かれた代替優先」で走査する。
fn count_concrete_anchors(text: &str) -> i64 {
    let chars = chars_of(text);
    let is_d = |c: char| c.is_ascii_digit();
    let mut count = 0i64;
    let mut i = 0;
    while i < chars.len() {
        let mut matched: Option<usize> = None;
        if is_d(chars[i]) {
            // \d{4}年
            if i + 4 < chars.len() && (0..4).all(|k| is_d(chars[i + k])) && chars[i + 4] == '年' {
                matched = Some(5);
            } else {
                // \d+月\d+日
                let mut j = i;
                while j < chars.len() && is_d(chars[j]) {
                    j += 1;
                }
                let digits_end = j;
                if matched.is_none()
                    && j < chars.len()
                    && chars[j] == '月'
                    && j + 1 < chars.len()
                    && is_d(chars[j + 1])
                {
                    let mut k = j + 1;
                    while k < chars.len() && is_d(chars[k]) {
                        k += 1;
                    }
                    if k < chars.len() && chars[k] == '日' {
                        matched = Some(k + 1 - i);
                    }
                }
                if matched.is_none() {
                    // \d+:\d+ / \d+% / \d+円 / \d+人 / \d+分 / \d+秒
                    let j = digits_end;
                    if j < chars.len() {
                        match chars[j] {
                            ':' if j + 1 < chars.len() && is_d(chars[j + 1]) => {
                                let mut k = j + 1;
                                while k < chars.len() && is_d(chars[k]) {
                                    k += 1;
                                }
                                matched = Some(k - i);
                            }
                            '%' | '円' | '人' | '分' | '秒' => {
                                matched = Some(j + 1 - i);
                            }
                            _ => {}
                        }
                    }
                }
            }
        }
        match matched {
            Some(len) => {
                count += 1;
                i += len;
            }
            None => i += 1,
        }
    }
    count
}

/// ページ採点。本文の採点に、タイトル/ディスクリプションの煽りを混ぜる。
/// 配合: 本文 85% + タイトル側の煽り・定型 15%（タイトルは「看板」なので
/// 本文がまともでも看板が slop なら点は上がる、の意図）。
pub fn score_page(page: &PageData) -> ViewScore {
    let base = score_text(&page.text);
    let signboard = format!("{}\n{}", page.title, page.description);
    let sign_bait = clamp(
        count_words(&signboard, BUZZ) as f64 * 40.0
            + count_words(&signboard, CLICHE) as f64 * 25.0
            + (count_occurrences(&signboard, "！") + count_occurrences(&signboard, "!")) as f64
                * 20.0,
    );
    let total = clamp(base.total as f64 * 0.85 + sign_bait as f64 * 0.15);
    let dimensions = base
        .dimensions
        .iter()
        .map(|d| {
            if d.key == DimensionKey::Bait {
                DimensionResult {
                    score: clamp(d.score as f64 * 0.85 + sign_bait as f64 * 0.15),
                    ..d.clone()
                }
            } else {
                d.clone()
            }
        })
        .collect();
    ViewScore {
        total,
        grade: grade(total),
        dimensions,
        evidence: collect_evidence(&page.text, Some(page)),
        thin: base.thin,
    }
}

fn excerpt_around(text: &str, word: &str) -> String {
    let Some(byte_idx) = text.find(word) else {
        return String::new();
    };
    let idx = js_len(&text[..byte_idx]);
    let start = idx.saturating_sub(30);
    let end = (idx + js_len(word) + 30).min(js_len(text));
    take_chars(&collapse_ws(&slice_chars(text, start, end)), 120)
}

/// 採点の根拠を原文から切り出す（診断の証拠）。各次元最大2件、全体最大10件。
pub fn collect_evidence(text: &str, page: Option<&PageData>) -> Vec<Evidence> {
    let mut out: Vec<Evidence> = Vec::new();
    let push = |out: &mut Vec<Evidence>, dimension: DimensionKey, quote: String, detail: String| {
        if !quote.is_empty()
            && out.iter().filter(|e| e.dimension == dimension).count() < 2
            && out.len() < 10
        {
            out.push(Evidence {
                dimension,
                quote,
                detail,
            });
        }
    };
    for w in CLICHE {
        if text.contains(w) {
            push(
                &mut out,
                DimensionKey::Cliche,
                excerpt_around(text, w),
                format!("定型句「{w}」"),
            );
        }
    }
    for w in ABSTRACT {
        if text.contains(w) && !excerpt_around(text, w).chars().any(|c| c.is_ascii_digit()) {
            push(
                &mut out,
                DimensionKey::Abstract,
                excerpt_around(text, w),
                format!("数字の裏付けなく浮く抽象語「{w}」を含む一節"),
            );
        }
    }
    for w in BUZZ {
        if text.contains(w) {
            push(
                &mut out,
                DimensionKey::Bait,
                excerpt_around(text, w),
                format!("バズワード「{w}」"),
            );
        }
    }
    let led: Vec<String> = sentences(text)
        .into_iter()
        .filter(|s| CONNECTIVES.iter().any(|c| s.starts_with(c)))
        .collect();
    for s in led.iter().take(2) {
        push(
            &mut out,
            DimensionKey::Mechanical,
            take_chars(s, 120),
            "接続表現で始まる文（機械的な列挙の型）".to_string(),
        );
    }
    if let Some(page) = page {
        let sign = format!("{} {}", page.title, page.description);
        for w in BUZZ.iter().chain(CLICHE.iter()) {
            if sign.contains(w) {
                let quote_source = if !page.title.is_empty() {
                    &page.title
                } else {
                    &page.description
                };
                push(
                    &mut out,
                    DimensionKey::Bait,
                    take_chars(quote_source, 120),
                    format!("タイトル/説明文の「{w}」"),
                );
                break;
            }
        }
    }
    out
}

fn fix_for(key: DimensionKey) -> &'static str {
    match key {
        DimensionKey::Cliche => {
            "定型句は全部捨てろ。その文でしか言えない具体的な中身に書き換えろ。"
        }
        DimensionKey::Vague => {
            "数字・日付・固有名詞・単位を足せ。検証できない文章はただの雰囲気だ。"
        }
        DimensionKey::Abstract => {
            "抽象語の直後に実例か数値をくっ付けろ。裸で浮かせるな、恥ずかしい。"
        }
        DimensionKey::Repeat => "繰り返しは削れ。同じことを何度言っても中身は増えない。",
        DimensionKey::Mechanical => {
            "「まず／次に／最後に」の量産型は崩せ。文の長さと始まりをばらせ。"
        }
        DimensionKey::Bait => "煽り語は落とせ。立場を1つ決めて、結論から逃げるな。",
    }
}

fn why_for(key: DimensionKey) -> &'static str {
    match key {
        DimensionKey::Cliche => {
            "誰が書いても同じ定型句のオンパレード。書き手の判断が1ミリも見えない。"
        }
        DimensionKey::Vague => "数字も固有の事実もなし。検証のしようがない、ただの薄い水だ。",
        DimensionKey::Abstract => "抽象語が裏付けゼロで浮遊中。意味があるフリだけは上手い。",
        DimensionKey::Repeat => "同じ言い回しと文末の無限ループ。情報量の割に冗長すぎる。",
        DimensionKey::Mechanical => {
            "接続表現と均一な文長の量産ライン。人間が書いたリズムじゃない。"
        }
        DimensionKey::Bait => "煽り語と両論併記で反応だけ狙ってる。中身で勝負する気あるか？",
    }
}

/// LLM が使えないときのルールベース診断。40点以上の次元だけを重い順に出す。
pub fn build_rule_diagnosis(score: &ViewScore) -> Vec<DiagnosisItem> {
    let mut items: Vec<DiagnosisItem> = Vec::new();
    let mut sorted = score.dimensions.clone();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.score));
    for d in &sorted {
        if d.score < 40 {
            continue;
        }
        let ev = score.evidence.iter().find(|e| e.dimension == d.key);
        items.push(DiagnosisItem {
            dimension: d.key,
            label: d.label.clone(),
            evidence: ev.map(|e| e.quote.clone()).unwrap_or_default(),
            why: why_for(d.key).to_string(),
            fix: fix_for(d.key).to_string(),
        });
    }
    if score.thin {
        items.push(DiagnosisItem {
            dimension: DimensionKey::Vague,
            label: "具体性の欠如".to_string(),
            evidence: String::new(),
            why: "抽出できた本文が短すぎる。中身が薄いのか、そもそも何も書いてないのか。"
                .to_string(),
            fix: "まず中身を書け。話はそれからだ。".to_string(),
        });
    }
    if items.is_empty() {
        items.push(DiagnosisItem {
            dimension: DimensionKey::Vague,
            label: "総評".to_string(),
            evidence: String::new(),
            why: "定型句・抽象語・繰り返し、どれも検出なし。珍しく人間が書いてる。悔しいが認める。"
                .to_string(),
            fix: "この具体性を落とすな。次もこの調子で来い。".to_string(),
        });
    }
    items.into_iter().take(6).collect()
}

/// LLM 診断用のメッセージ。スコアは渡すが変更させない。証拠は原文の引用のみ許可する。
pub fn build_diagnosis_messages(page: &PageData, score: &ViewScore) -> Vec<ChatMessage> {
    let dim_lines = score
        .dimensions
        .iter()
        .map(|d| format!("- {}（{}）: {}点", d.label, d.key.as_str(), d.score))
        .collect::<Vec<_>>()
        .join("\n");
    let ev_lines = score
        .evidence
        .iter()
        .map(|e| format!("- [{}] {}: 「{}」", e.dimension.as_str(), e.detail, e.quote))
        .collect::<Vec<_>>()
        .join("\n");
    let system = [
        "あなたは文章の slop（AI生成にありがちな、薄くて定型的な中身）を容赦なく断罪する診断者です。口調は煽り全開・皮肉・直球で、遠慮は禁止。ただし人格攻撃ではなく、ページの中身だけを証拠で殴ってください。",
        "与えられた Slop Score と証拠をもとに、診断だけを書いてください。スコア自体を変えたり、新しいスコアを作ったりしないでください。",
        "why は「何がダメか」を煽り口調で言い切り、fix は命令形で具体的に。褒める場合は渋々認める程度にし、媚びないでください。",
        "証拠の引用は、渡された証拠か本文に実在する文字列をそのまま使ってください。存在しない文を引用しないでください。",
        "出力は JSON 配列のみ。前後に説明文やコードフェンスを付けないでください。",
        "各要素: {\"dimension\": 次元キー, \"evidence\": 原文の引用(最大120字), \"why\": なぜslopか(60字以内), \"fix\": 直し方(60字以内)}",
        "次元キーは cliche / vague / abstract / repeat / mechanical / bait のいずれか。最大6件、点数の高い次元から。",
    ]
    .join("\n");
    let user = [
        format!("URL: {}", page.url),
        format!(
            "タイトル: {}",
            if page.title.is_empty() {
                "(なし)"
            } else {
                &page.title
            }
        ),
        format!(
            "説明文: {}",
            if page.description.is_empty() {
                "(なし)"
            } else {
                &page.description
            }
        ),
        format!("Slop Score: {}（{}）", score.total, score.grade),
        "次元別スコア:".to_string(),
        dim_lines,
        "検出された証拠:".to_string(),
        if ev_lines.is_empty() {
            "(なし)".to_string()
        } else {
            ev_lines
        },
        "本文（先頭3000字）:".to_string(),
        take_chars(&page.text, 3000),
    ]
    .join("\n");
    vec![
        ChatMessage {
            role: "system".to_string(),
            content: system,
        },
        ChatMessage {
            role: "user".to_string(),
            content: user,
        },
    ]
}

// ---- テキスト統計: 繰り返しと機械性は「数えて」測る ----
// この2次元は LLM が表層の反復（固有名詞・一覧・定型の並び）に引っ張られて
// 暴れる（実測: Wikipedia の記事で repeat=100、他次元はほぼ0）。数えられる
// 性質は印象で採らず、文の近似重複・反復率・文長のばらつき等から決定的に測る。
// 本文が短いページでは統計が成立しないため None を返し、その場合は LLM 側の
// 値を使う（プロンプト側にも「何が繰り返し/機械性ではないか」を明示してある）。

#[derive(Debug, Clone, PartialEq)]
pub struct TextStats {
    pub sentence_count: i64,
    pub repeat: i64,
    pub mechanical: i64,
    pub dup_sentence_ratio: f64,
    pub gram_repeat_ratio: f64,
    pub sentence_cv: f64,
    pub scaffold_share: f64,
    pub start_share: f64,
}

const SCAFFOLD_STARTS: &[&str] = &[
    "まず",
    "次に",
    "さらに",
    "また",
    "そして",
    "一方で",
    "まとめると",
    "結論として",
    "重要なのは",
    "例えば",
    "最後に",
    "第一に",
    "第二に",
];

fn split_sentences(text: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in text.split('\n') {
        // 空行を挟む /\n+/ 分割と等価（空セグメントは後段で落ちる）
        let chars = chars_of(line);
        let mut current: Vec<char> = Vec::new();
        let mut i = 0;
        while i < chars.len() {
            let c = chars[i];
            current.push(c);
            i += 1;
            if matches!(c, '。' | '！' | '？' | '!' | '?') {
                // (?<=[。！？!?])\s* の分割: 終端の直後で切り、続く空白を読み飛ばす
                while i < chars.len() && is_js_space(chars[i]) {
                    i += 1;
                }
                let t = to_string(&current).trim().to_string();
                if !t.is_empty() {
                    out.push(t);
                }
                current = Vec::new();
            }
        }
        let t = to_string(&current).trim().to_string();
        if !t.is_empty() {
            out.push(t);
        }
    }
    out
}

fn normalize_for_stats(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if is_js_space(c)
            || matches!(
                c,
                '、' | '。'
                    | '・'
                    | '「'
                    | '」'
                    | '『'
                    | '』'
                    | '（'
                    | '）'
                    | '('
                    | ')'
                    | '['
                    | ']'
                    | '［'
                    | '］'
            )
        {
            continue;
        }
        if c.is_ascii_digit() || ('０'..='９').contains(&c) {
            out.push('0');
            continue;
        }
        out.extend(c.to_lowercase());
    }
    out
}

fn char_gram_set(s: &str, n: usize) -> HashSet<String> {
    let chars = chars_of(s);
    let mut set = HashSet::new();
    if chars.len() >= n {
        for i in 0..=(chars.len() - n) {
            set.insert(to_string(&chars[i..i + n]));
        }
    }
    set
}

fn jaccard(a: &HashSet<String>, b: &HashSet<String>) -> f64 {
    let inter = a.intersection(b).count() as f64;
    let union = (a.len() + b.len()) as f64 - inter;
    if union == 0.0 {
        0.0
    } else {
        inter / union
    }
}

pub fn compute_text_stats(text: &str) -> Option<TextStats> {
    let sentences: Vec<String> = split_sentences(text)
        .into_iter()
        .filter(|s| js_len(s) >= 5)
        .take(300)
        .collect();
    if js_len(text) < 250 || sentences.len() < 6 {
        return None;
    }

    let sets: Vec<HashSet<String>> = sentences
        .iter()
        .map(|s| char_gram_set(&normalize_for_stats(s), 4))
        .collect();
    let mut dup_chars = 0usize;
    for i in 0..sentences.len() {
        for j in 0..i {
            if !sets[i].is_empty() && !sets[j].is_empty() && jaccard(&sets[i], &sets[j]) >= 0.6 {
                dup_chars += js_len(&sentences[i]);
                break;
            }
        }
    }
    let total_chars: usize = sentences.iter().map(|s| js_len(s)).sum::<usize>().max(1);
    let dup_sentence_ratio = dup_chars as f64 / total_chars as f64;

    let flat_norm = normalize_for_stats(&collapse_ws_keep(text));
    let flat_len = js_len(&flat_norm) as i64;
    let gram_repeat_ratio =
        1.0 - char_gram_set(&flat_norm, 4).len() as f64 / ((flat_len - 3).max(1)) as f64;

    let lens: Vec<f64> = sentences.iter().map(|s| js_len(s) as f64).collect();
    let mean = lens.iter().sum::<f64>() / lens.len() as f64;
    let sd = (lens.iter().map(|l| (l - mean).powi(2)).sum::<f64>() / lens.len() as f64).sqrt();
    let sentence_cv = if mean == 0.0 { 0.0 } else { sd / mean };

    let mut end_count: HashMap<String, i64> = HashMap::new();
    for s in &sentences {
        let norm = normalize_for_stats(s);
        let nc = chars_of(&norm);
        if !nc.is_empty() {
            let e = to_string(&nc[nc.len().saturating_sub(3)..]);
            *end_count.entry(e).or_insert(0) += 1;
        }
    }
    let top_ending_share = if end_count.is_empty() {
        0.0
    } else {
        *end_count.values().max().unwrap() as f64 / sentences.len() as f64
    };

    let mut start_count: HashMap<String, i64> = HashMap::new();
    let mut scaffold = 0i64;
    for s in &sentences {
        let norm = normalize_for_stats(s);
        let head = take_chars(&norm, 3);
        if !head.is_empty() {
            *start_count.entry(head).or_insert(0) += 1;
        }
        if SCAFFOLD_STARTS.iter().any(|w| s.starts_with(w)) {
            scaffold += 1;
        }
    }
    let start_share = if start_count.is_empty() {
        0.0
    } else {
        *start_count.values().max().unwrap() as f64 / sentences.len() as f64
    };
    let scaffold_share = scaffold as f64 / sentences.len() as f64;

    let repeat = clamp(
        dup_sentence_ratio * 220.0
            + gram_repeat_ratio * 55.0
            + (start_share - 0.2).max(0.0) * 120.0,
    );
    // 原本: clamp(Math.round(Math.max(0, ...))) — clamp 内でも丸めるため等価
    let mechanical = clamp(
        (((0.52 - sentence_cv) * 130.0).min(35.0)
            + (top_ending_share - 0.45).max(0.0) * 90.0
            + scaffold_share * 70.0)
            .max(0.0),
    );
    let _ = mechanical;
    Some(TextStats {
        sentence_count: sentences.len() as i64,
        repeat,
        mechanical,
        dup_sentence_ratio,
        gram_repeat_ratio,
        sentence_cv,
        scaffold_share,
        start_share,
    })
}

/// 原本の `text.replace(/\s+/g, "")`（空白を全部落とす）。
fn collapse_ws_keep(text: &str) -> String {
    text.chars().filter(|c| !is_js_space(*c)).collect()
}

// ---- LLM 主採点（2026-11-14 の設計変更） ----
// 辞書＋統計の決定的採点は、実ページでは次元の大半が0になり、合計が狭い範囲に
// 固まる（実測: 対象が全然違う4ページで 18/27/26/18）。そのため採点の判断は
// LLM に寄せ、コード側は「重み付け集計」と「形式の検証」だけを担う。
// 尺度を安定させるため、検証済みの基準サンプル（定型文=78、実記録=3）を
// プロンプトにアンカーとして渡す。LLM が使えない場合は従来の決定的採点に落ちる。

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum UxAxisKey {
    #[serde(rename = "flow")]
    Flow,
    #[serde(rename = "structure")]
    Structure,
    #[serde(rename = "firstview")]
    Firstview,
    #[serde(rename = "readability")]
    Readability,
}

pub struct UxAxisDef {
    pub key: UxAxisKey,
    pub label: &'static str,
    pub weight: i64,
}

pub const UX_AXIS_DEFS: &[UxAxisDef] = &[
    UxAxisDef {
        key: UxAxisKey::Flow,
        label: "導線",
        weight: 30,
    },
    UxAxisDef {
        key: UxAxisKey::Structure,
        label: "見出し・構造",
        weight: 25,
    },
    UxAxisDef {
        key: UxAxisKey::Firstview,
        label: "ファーストビュー",
        weight: 25,
    },
    UxAxisDef {
        key: UxAxisKey::Readability,
        label: "読みやすさ",
        weight: 20,
    },
];

#[derive(Debug, Clone, PartialEq)]
pub struct LlmDimensionScore {
    pub key: DimensionKey,
    pub score: i64,
    pub evidence: String,
    pub why: String,
    pub fix: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LlmUxScore {
    pub key: UxAxisKey,
    pub score: i64,
    pub evidence: String,
    pub why: String,
    pub fix: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LlmAssessment {
    pub dimensions: Vec<LlmDimensionScore>,
    pub ux: Vec<LlmUxScore>,
}

fn dimension_rubric(key: DimensionKey) -> &'static str {
    match key {
        DimensionKey::Cliche => "定型句・決まり文句: 誰が書いても同じになる言い回し、AI生成に典型的な締めや導入の量",
        DimensionKey::Vague => "具体性の欠如: 数字・日付・固有名詞・実例で検証できる情報がどれだけ欠けているか",
        DimensionKey::Abstract => "抽象語の裸使い: 『価値』『可能性』等が実例や数値の裏付けなく浮いている度合い",
        DimensionKey::Repeat => "繰り返し・冗長: 同じ内容・同じ言い回しの反復で情報量が薄まっている度合い。ただし固有名詞・商品名・ナビ文言・一覧項目の再掲は構造上必要な反復であり、繰り返しではない",
        DimensionKey::Mechanical => "構造の機械性: 『まず/次に/最後に』型の均一な構成、文長や始まりの単調さ。ただし箇条書きや一覧そのものは機械性ではない（同型の文が量産されている場合だけ数える）",
        DimensionKey::Bait => "煽り・両論併記: バズワードや誇張、立場を取らずに逃げる両論併記の度合い",
    }
}

/// LLM 主採点のメッセージ。判断は本文とシグナルだけでさせる。
/// 以前は決定的スコアを参考値として渡していたが、LLM がその数値に引きずられて
/// 採点が狭い範囲に固まる一因になっていたため渡さない（2026-11-14 の実機FB）。
/// heuristic 引数は呼び出し側の形を保つために残すが中では使わない。
pub fn build_assess_messages(page: &PageData, _heuristic: &ViewScore) -> Vec<ChatMessage> {
    let dim_lines = DIMENSION_DEFS
        .iter()
        .map(|d| {
            format!(
                "- {}（{}）: {}",
                d.key.as_str(),
                d.label,
                dimension_rubric(d.key)
            )
        })
        .collect::<Vec<_>>()
        .join("\n");
    let system = [
        "あなたは Web ページの slop（薄くて定型的な中身）を容赦なく採点する毒舌審査員です。why と fix は煽り口調・皮肉・命令形で書いてください。遠慮と擁護は禁止。ただし対象はページの中身だけで、人格攻撃はしないでください。",
        "各次元を 0–100 で採点してください（高いほど slop が大きい）。",
        "尺度のアンカー: 具体的な数字と固有名詞だけで書かれた実務記録は合計3点相当、定型句と抽象語だらけの典型的なAIブログ文は合計78点相当です。この尺度に合わせて判断してください。",
        "中途半端な点に寄せるな。甘い採点はこのサービスの存在意義を殺す。良いページは一桁〜20点台、悪いページは60点以上、根拠に基づいて大胆に差を付けろ。",
        "証拠は本文・タイトル・見出しに実在する内容だけを使ってください。存在しない文を引用しないでください。",
        "出力は JSON オブジェクトのみ。前後に説明文やコードフェンスを付けないでください。",
        "{\"dimensions\":[{\"key\":次元キー,\"score\":0-100,\"evidence\":\"根拠(最大120字)\",\"why\":\"理由(60字以内)\",\"fix\":\"直し方(60字以内)\"} x6次元すべて]}",
        "次元キーは cliche / vague / abstract / repeat / mechanical / bait です。UX・配置の採点は担当外です（別の決定的計算が担う）。",
    ]
    .join("\n");
    let user = [
        format!("URL: {}", page.url),
        format!(
            "タイトル: {}",
            if page.title.is_empty() {
                "(なし)"
            } else {
                &page.title
            }
        ),
        format!(
            "説明文: {}",
            if page.description.is_empty() {
                "(なし)"
            } else {
                &page.description
            }
        ),
        format!(
            "見出し: {}",
            if page.headings.is_empty() {
                "(なし)".to_string()
            } else {
                page.headings.join(" / ")
            }
        ),
        format!(
            "取得方法: {}",
            if page.rendered {
                "描画経由（JavaScript実行後のテキスト）"
            } else {
                "直接取得"
            }
        ),
        "採点する次元:".to_string(),
        dim_lines,
        "本文（先頭6000字）:".to_string(),
        if page.text.is_empty() {
            "(本文を取得できなかった。タイトル・説明文・見出しだけで判断すること)".to_string()
        } else {
            take_chars(&page.text, 6000)
        },
    ]
    .join("\n");
    vec![
        ChatMessage {
            role: "system".to_string(),
            content: system,
        },
        ChatMessage {
            role: "user".to_string(),
            content: user,
        },
    ]
}

#[derive(Debug, Clone, PartialEq)]
struct ScoreEntry {
    key: String,
    score: i64,
    evidence: String,
    why: String,
    fix: String,
}

fn parse_score_entries(raw: Option<&Value>, valid_keys: &[&str]) -> Option<Vec<ScoreEntry>> {
    let arr = raw?.as_array()?;
    let mut by_key: HashMap<String, ScoreEntry> = HashMap::new();
    let mut order: Vec<String> = Vec::new();
    for item in arr {
        let Some(rec) = item.as_object() else {
            continue;
        };
        let Some(key) = rec.get("key").and_then(|v| v.as_str()) else {
            continue;
        };
        if !valid_keys.contains(&key) || by_key.contains_key(key) {
            continue;
        }
        let Some(score) = rec.get("score").and_then(|v| v.as_f64()) else {
            continue;
        };
        if !score.is_finite() {
            continue;
        }
        let str_of = |v: Option<&Value>, max: usize| -> String {
            match v {
                Some(Value::String(s)) => take_chars(s.trim(), max),
                _ => String::new(),
            }
        };
        let why = str_of(rec.get("why"), 200);
        let fix = str_of(rec.get("fix"), 200);
        if why.is_empty() || fix.is_empty() {
            continue;
        }
        order.push(key.to_string());
        by_key.insert(
            key.to_string(),
            ScoreEntry {
                key: key.to_string(),
                score: clamp(score),
                evidence: str_of(rec.get("evidence"), 160),
                why,
                fix,
            },
        );
    }
    if by_key.len() != valid_keys.len() {
        return None;
    }
    let _ = order;
    Some(
        valid_keys
            .iter()
            .map(|k| by_key.get(*k).unwrap().clone())
            .collect(),
    )
}

/// コードフェンス除去＋ JSON パース（parseAssessJson / composeAppearance / parseDiagnosisJson 共通）。
fn parse_llm_json(raw: &str) -> Option<Value> {
    let mut text = raw.trim().to_string();
    if let Some(start) = text.find("```") {
        let after = &text[start + 3..];
        let after = after.strip_prefix("json").unwrap_or(after);
        if let Some(end) = after.find("```") {
            text = after[..end].trim().to_string();
        }
    }
    serde_json::from_str(&text).ok()
}

/// LLM 主採点の応答を検証する。全次元・全軸が揃った場合だけ採用する。
pub fn parse_assess_json(raw: &str) -> Option<LlmAssessment> {
    let parsed = parse_llm_json(raw)?;
    let rec = parsed.as_object()?;
    let keys: Vec<&str> = DIMENSION_DEFS.iter().map(|d| d.key.as_str()).collect();
    let dimensions = parse_score_entries(rec.get("dimensions"), &keys)?;
    // UX は決定的計算に移したため、応答に含まれていても採用しない（後方互換で読み捨てる）
    Some(LlmAssessment {
        dimensions: dimensions
            .into_iter()
            .map(|e| LlmDimensionScore {
                key: DimensionKey::from_str(&e.key).unwrap(),
                score: e.score,
                evidence: e.evidence,
                why: e.why,
                fix: e.fix,
            })
            .collect(),
        ux: Vec::new(),
    })
}

/// 2回分の採点を平均化する。LLM 採点は同じページでも実行ごとにブレる
/// （実測: Google トップの UX が 15 の回と 38 の回があった）ため、単発の
/// 数値をそのまま出さず、2回並行で採って平均を採用する。
/// 根拠テキストは、平均に近い側の回のものを残す。
pub fn merge_assessments(a: &LlmAssessment, b: &LlmAssessment) -> LlmAssessment {
    fn merge_list<T: Clone>(
        list_a: &[T],
        list_b: &[T],
        key_of: impl Fn(&T) -> String,
        score_of: impl Fn(&T) -> i64,
        with_score: impl Fn(&T, i64) -> T,
    ) -> Vec<T> {
        list_a
            .iter()
            .map(|item_a| {
                let Some(item_b) = list_b.iter().find(|x| key_of(x) == key_of(item_a)) else {
                    return item_a.clone();
                };
                let avg = clamp((score_of(item_a) + score_of(item_b)) as f64 / 2.0);
                let side_a = (score_of(item_a) - avg).abs() <= (score_of(item_b) - avg).abs();
                let src = if side_a { item_a } else { item_b };
                with_score(src, avg)
            })
            .collect()
    }
    LlmAssessment {
        dimensions: merge_list(
            &a.dimensions,
            &b.dimensions,
            |d| d.key.as_str().to_string(),
            |d| d.score,
            |src, avg| LlmDimensionScore {
                score: avg,
                ..src.clone()
            },
        ),
        ux: if !a.ux.is_empty() && !b.ux.is_empty() {
            merge_list(
                &a.ux,
                &b.ux,
                |d| format!("{:?}", d.key),
                |d| d.score,
                |src, avg| LlmUxScore {
                    score: avg,
                    ..src.clone()
                },
            )
        } else {
            Vec::new()
        },
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ComposedAssessment {
    pub total: i64,
    pub grade: String,
    pub dimensions: Vec<DimensionResult>,
    pub diagnosis: Vec<DiagnosisItem>,
}

/// LLM の次元スコアから合計と診断・UX所見を組み立てる（集計はコード側で決定的に行う）。
pub fn compose_assessed(
    assessment: &LlmAssessment,
    heuristic: &ViewScore,
    stats: Option<&TextStats>,
) -> ComposedAssessment {
    let label_of = |key: DimensionKey| {
        DIMENSION_DEFS
            .iter()
            .find(|d| d.key == key)
            .map(|d| d.label.to_string())
            .unwrap_or_default()
    };
    let hits_of = |key: DimensionKey| {
        heuristic
            .dimensions
            .iter()
            .find(|d| d.key == key)
            .map(|d| d.hits)
            .unwrap_or(0)
    };
    // 繰り返し・機械性は統計が成立するページでは実測値で上書きする（LLM の値は使わない）
    let measured_entry = |key: DimensionKey| -> Option<DiagnosisItem> {
        let stats = stats?;
        if key == DimensionKey::Repeat && stats.repeat >= 25 {
            return Some(DiagnosisItem {
                dimension: DimensionKey::Repeat,
                label: label_of(DimensionKey::Repeat),
                evidence: format!(
                    "近似重複した文が全体の{}%、表現の反復率{}%（{}文を実測）",
                    (stats.dup_sentence_ratio * 100.0).round() as i64,
                    (stats.gram_repeat_ratio * 100.0).round() as i64,
                    stats.sentence_count
                ),
                why: "同じ内容の再掲で水増ししてるのが実測でバレた。情報量、薄っ。".to_string(),
                fix: "重複した文は削れ。残す側に情報を全部寄せろ。".to_string(),
            });
        }
        if key == DimensionKey::Mechanical && stats.mechanical >= 25 {
            return Some(DiagnosisItem {
                dimension: DimensionKey::Mechanical,
                label: label_of(DimensionKey::Mechanical),
                evidence: format!(
                    "文の長さのばらつき CV {:.2}、接続詞で始まる文 {}%（{}文を実測）",
                    stats.sentence_cv,
                    (stats.scaffold_share * 100.0).round() as i64,
                    stats.sentence_count
                ),
                why: "文の型が均一すぎて量産ラインの香り。実測が証拠だ、言い逃れ不可。".to_string(),
                fix: "文の長さと始まり方をばらせ。型の羅列は崩せ。".to_string(),
            });
        }
        None
    };
    let effective_score = |d: &LlmDimensionScore| -> i64 {
        match stats {
            None => d.score,
            Some(stats) => {
                if d.key == DimensionKey::Repeat {
                    stats.repeat
                } else if d.key == DimensionKey::Mechanical {
                    stats.mechanical
                } else {
                    d.score
                }
            }
        }
    };
    let dimensions: Vec<DimensionResult> = assessment
        .dimensions
        .iter()
        .map(|d| {
            let def = DIMENSION_DEFS.iter().find(|x| x.key == d.key).unwrap();
            DimensionResult {
                key: d.key,
                label: def.label.to_string(),
                score: effective_score(d),
                weight: def.weight,
                hits: hits_of(d.key),
            }
        })
        .collect();
    let total = clamp(dimensions.iter().map(|d| d.score * d.weight).sum::<i64>() as f64 / 100.0);
    let mut scored: Vec<(LlmDimensionScore, i64)> = assessment
        .dimensions
        .iter()
        .map(|d| (d.clone(), effective_score(d)))
        .collect();
    scored.sort_by_key(|a| std::cmp::Reverse(a.1));
    let mut diagnosis: Vec<DiagnosisItem> = scored
        .iter()
        .filter(|(_, score)| *score >= 25)
        .take(6)
        .map(|(d, _)| {
            measured_entry(d.key).unwrap_or_else(|| DiagnosisItem {
                dimension: d.key,
                label: label_of(d.key),
                evidence: d.evidence.clone(),
                why: d.why.clone(),
                fix: d.fix.clone(),
            })
        })
        .collect();
    if diagnosis.is_empty() && !assessment.dimensions.is_empty() {
        let (top, _) = &scored[0];
        diagnosis.push(measured_entry(top.key).unwrap_or_else(|| DiagnosisItem {
            dimension: top.key,
            label: label_of(top.key),
            evidence: top.evidence.clone(),
            why: top.why.clone(),
            fix: top.fix.clone(),
        }));
    }
    ComposedAssessment {
        total,
        grade: grade(total),
        dimensions,
        diagnosis,
    }
}

// ---- 外観採点（スクリーンショットを vision モデルが採点） ----
// 本文と構造だけでは「見た目の slop」（定型AIデザイン、整列の雑さ、個性のなさ）は
// 測れないため、描画後のスクリーンショットを別軸で採点する。

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum AppearanceAxisKey {
    #[serde(rename = "template")]
    Template,
    #[serde(rename = "alignment")]
    Alignment,
    #[serde(rename = "typography")]
    Typography,
    #[serde(rename = "identity")]
    Identity,
}

impl AppearanceAxisKey {
    pub fn as_str(&self) -> &'static str {
        match self {
            AppearanceAxisKey::Template => "template",
            AppearanceAxisKey::Alignment => "alignment",
            AppearanceAxisKey::Typography => "typography",
            AppearanceAxisKey::Identity => "identity",
        }
    }
    #[allow(clippy::should_implement_trait)]
    pub fn from_str(s: &str) -> Option<Self> {
        match s {
            "template" => Some(AppearanceAxisKey::Template),
            "alignment" => Some(AppearanceAxisKey::Alignment),
            "typography" => Some(AppearanceAxisKey::Typography),
            "identity" => Some(AppearanceAxisKey::Identity),
            _ => None,
        }
    }
}

pub struct AppearanceAxisDef {
    pub key: AppearanceAxisKey,
    pub label: &'static str,
    pub weight: i64,
}

pub const APPEARANCE_AXIS_DEFS: &[AppearanceAxisDef] = &[
    AppearanceAxisDef {
        key: AppearanceAxisKey::Template,
        label: "テンプレ感",
        weight: 35,
    },
    AppearanceAxisDef {
        key: AppearanceAxisKey::Alignment,
        label: "整列と余白",
        weight: 25,
    },
    AppearanceAxisDef {
        key: AppearanceAxisKey::Typography,
        label: "文字の階層",
        weight: 20,
    },
    AppearanceAxisDef {
        key: AppearanceAxisKey::Identity,
        label: "個性のなさ",
        weight: 20,
    },
];

pub const APPEARANCE_PROMPT: &str = "あなたは Web ページの見た目（外観）の slop 度合いを採点する毒舌審査員です。渡されるスクリーンショットだけを見て採点してください。why と fix は煽り口調・皮肉・命令形で。量産テンプレへの遠慮は禁止。\n各軸を 0–100 で採点してください（高いほど見た目が slop）。\ntemplate（テンプレ感）: AI生成サイトに典型的な定型レイアウト（紫〜青グラデーション、中央寄せヒーロー＋ボタン2つ、均一なカードグリッド、意味のない装飾）の量。\nalignment（整列と余白）: 要素のズレ、詰め込み、余白の不統一、窮屈さやスカスカさ。\ntypography（文字の階層）: 見出しと本文の階層の分かりにくさ、読みにくさ、サイズの不揃い。\nidentity（個性のなさ）: ロゴと名前を隠したら他のどのサイトとも区別できない度合い。\n尺度: 丁寧に作られた個性的なデザインは一桁〜20点台、量産テンプレ丸出しなら60点以上。中途半端な点に寄せるな、見た根拠で殴れ。\n証拠はスクリーンショットに実際に見えるものだけを書いてください。\n出力は JSON オブジェクトのみ: {\"axes\":[{\"key\":\"template\",\"score\":0-100,\"evidence\":\"見えた根拠(最大120字)\",\"why\":\"理由(60字以内)\",\"fix\":\"直し方(60字以内)\"} x4軸すべて]}";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AppearanceResult {
    pub score: i64,
    pub grade: String,
    pub findings: Vec<UxFinding>,
}

/// vision モデルの外観応答を検証し、重み付けで集計する。全軸そろわない応答は不採用。
pub fn compose_appearance(raw: &str) -> Option<AppearanceResult> {
    let parsed = parse_llm_json(raw)?;
    let rec = parsed.as_object()?;
    let keys: Vec<&str> = APPEARANCE_AXIS_DEFS
        .iter()
        .map(|d| d.key.as_str())
        .collect();
    let axes = parse_score_entries(rec.get("axes"), &keys)?;
    let score = clamp(
        axes.iter()
            .map(|a| {
                let def = APPEARANCE_AXIS_DEFS
                    .iter()
                    .find(|x| x.key.as_str() == a.key)
                    .unwrap();
                a.score * def.weight
            })
            .sum::<i64>() as f64
            / 100.0,
    );
    let mut sorted = axes.clone();
    sorted.sort_by_key(|a| std::cmp::Reverse(a.score));
    let findings: Vec<UxFinding> = sorted
        .into_iter()
        .filter(|a| a.score >= 30)
        .take(4)
        .map(|a| {
            let key = AppearanceAxisKey::from_str(&a.key).unwrap();
            let label = APPEARANCE_AXIS_DEFS
                .iter()
                .find(|d| d.key == key)
                .map(|d| d.label.to_string())
                .unwrap_or_default();
            UxFinding {
                axis: label,
                severity: if a.score >= 70 {
                    "high"
                } else if a.score >= 45 {
                    "mid"
                } else {
                    "low"
                }
                .to_string(),
                evidence: a.evidence,
                why: a.why,
                fix: a.fix,
            }
        })
        .collect();
    Some(AppearanceResult {
        score,
        grade: grade(score),
        findings,
    })
}

/// LLM 診断の応答 JSON を検証する。不正な要素は捨て、正しい要素だけ返す。
pub fn parse_diagnosis_json(raw: &str) -> Option<Vec<DiagnosisItem>> {
    let parsed = parse_llm_json(raw)?;
    let arr = parsed.as_array()?;
    let mut items: Vec<DiagnosisItem> = Vec::new();
    for item in arr {
        let Some(rec) = item.as_object() else {
            continue;
        };
        let Some(dim) = rec.get("dimension").and_then(|v| v.as_str()) else {
            continue;
        };
        let Some(key) = DimensionKey::from_str(dim) else {
            continue;
        };
        let str_of = |v: Option<&Value>, max: usize| -> String {
            match v {
                Some(Value::String(s)) => take_chars(s.trim(), max),
                _ => String::new(),
            }
        };
        let why = str_of(rec.get("why"), 200);
        let fix = str_of(rec.get("fix"), 200);
        if why.is_empty() || fix.is_empty() {
            continue;
        }
        let label = DIMENSION_DEFS
            .iter()
            .find(|d| d.key == key)
            .map(|d| d.label.to_string())
            .unwrap_or_default();
        items.push(DiagnosisItem {
            dimension: key,
            label,
            evidence: str_of(rec.get("evidence"), 160),
            why,
            fix,
        });
        if items.len() >= 6 {
            break;
        }
    }
    if items.is_empty() {
        None
    } else {
        Some(items)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn url_value(s: &str) -> Value {
        Value::String(s.to_string())
    }

    #[test]
    fn validate_url_accepts_public_and_normalizes() {
        assert_eq!(
            validate_view_url(Some(&url_value("https://Example.COM:443/a/../b#frag"))),
            Some("https://example.com/b".to_string())
        );
        assert_eq!(
            validate_view_url(Some(&url_value("http://example.com"))),
            Some("http://example.com/".to_string())
        );
    }

    #[test]
    fn validate_url_rejects_bad_inputs() {
        assert_eq!(validate_view_url(None), None);
        assert_eq!(validate_view_url(Some(&json!(42))), None);
        assert_eq!(
            validate_view_url(Some(&url_value("ftp://example.com/"))),
            None
        );
        assert_eq!(
            validate_view_url(Some(&url_value("https://user:pass@example.com/"))),
            None
        );
        assert_eq!(
            validate_view_url(Some(&url_value("https://localhost/"))),
            None
        );
        assert_eq!(
            validate_view_url(Some(&url_value("https://foo.local/"))),
            None
        );
        assert_eq!(
            validate_view_url(Some(&url_value("https://svc.internal/"))),
            None
        );
        assert_eq!(
            validate_view_url(Some(&url_value("https://127.0.0.1/"))),
            None
        );
        assert_eq!(
            validate_view_url(Some(&url_value("https://192.168.1.1/"))),
            None
        );
        assert_eq!(validate_view_url(Some(&url_value("https://[::1]/"))), None);
        assert_eq!(validate_view_url(Some(&url_value("not a url"))), None);
    }

    #[test]
    fn private_ip_literal_ranges() {
        assert!(is_private_ip_literal("10.0.0.5"));
        assert!(is_private_ip_literal("172.16.0.1"));
        assert!(is_private_ip_literal("172.31.255.255"));
        assert!(!is_private_ip_literal("172.32.0.1"));
        assert!(is_private_ip_literal("169.254.1.1"));
        assert!(!is_private_ip_literal("8.8.8.8"));
        assert!(is_private_ip_literal("fe80::1"));
        assert!(is_private_ip_literal("fd00::1"));
        assert!(!is_private_ip_literal("2001:db8::1"));
    }

    #[test]
    fn extract_page_pulls_title_meta_headings_and_text() {
        let html = r#"<!doctype html><html lang="ja"><head>
<title>テスト &amp; ページ</title>
<meta name="description" content="説明文です">
</head><body>
<h1>見出し1</h1><p>本文の段落です。テストです。</p>
<script>var x = "消えるはず";</script>
<h2>見出し2</h2><p>二つ目の段落です。</p>
</body></html>"#;
        let page = extract_page(html, "https://example.com/");
        assert_eq!(page.title, "テスト & ページ");
        assert_eq!(page.description, "説明文です");
        assert_eq!(
            page.headings,
            vec!["見出し1".to_string(), "見出し2".to_string()]
        );
        assert!(page.text.contains("本文の段落です"));
        assert!(!page.text.contains("消えるはず"));
        assert!(page.ux.has_lang);
    }

    #[test]
    fn extract_ux_signals_counts_structure() {
        let html = r#"<html><head><title>t</title></head><body>
<nav><a href="/a">A</a><a href="/b">B</a></nav>
<h1>題</h1><h3>飛び</h3>
<img src="a.png"><img src="b.png" alt="b" width="10" height="10">
<input type="text" id="q"><label for="q">検索</label>
<input type="text">
</body></html>"#;
        let s = extract_ux_signals(html);
        assert!(!s.has_viewport);
        assert!(!s.has_lang);
        assert_eq!(s.h1_count, 1);
        assert_eq!(s.heading_skips, 1);
        assert_eq!(s.nav_link_count, 2);
        assert_eq!(s.images, 2);
        assert_eq!(s.images_missing_alt, 1);
        assert_eq!(s.images_missing_size, 1);
        assert_eq!(s.inputs, 2);
        assert_eq!(s.inputs_missing_label, 1);
    }

    #[test]
    fn score_ux_penalizes_missing_basics() {
        let s = extract_ux_signals("<html><body><p>ただの文章。</p></body></html>");
        let result = score_ux(&s);
        // viewport なし10 + h1なし12 + 見出しなし6 + lang なし4 = 32
        assert_eq!(result.friction, 32);
        assert_eq!(result.grade, "まあ我慢できる");
        assert!(result.findings.iter().any(|f| f.axis == "モバイル前提"));
    }

    #[test]
    fn score_text_detects_cliche_and_vague() {
        let slop =
            "本記事では重要なポイントです。まとめると、価値と可能性が重要です。いかがでしたか。";
        let score = score_text(slop);
        let cliche = score
            .dimensions
            .iter()
            .find(|d| d.key == DimensionKey::Cliche)
            .unwrap();
        assert!(cliche.hits >= 3);
        assert!(cliche.score > 0);
        assert!(score.thin);
        let concrete = "2026年11月14日に参加者32人が集まり、費用は4500円だった。所要時間は45分で、結果は表に記録した。";
        let concrete_score = score_text(concrete);
        let vague = concrete_score
            .dimensions
            .iter()
            .find(|d| d.key == DimensionKey::Vague)
            .unwrap();
        assert!(vague.score < 85);
    }

    #[test]
    fn score_page_blends_signboard_bait() {
        let page = PageData {
            url: "https://example.com/".into(),
            title: "最強の必見ガイド！".into(),
            description: String::new(),
            headings: vec![],
            text: "具体的な記録。2026年1月2日に3人で実施し、費用は900円だった。".into(),
            ux: empty_ux_signals(),
            rendered: false,
        };
        let score = score_page(&page);
        let bait = score
            .dimensions
            .iter()
            .find(|d| d.key == DimensionKey::Bait)
            .unwrap();
        assert!(bait.score > 0);
        assert!(score
            .evidence
            .iter()
            .any(|e| e.dimension == DimensionKey::Bait && e.detail.contains("タイトル")));
    }

    #[test]
    fn rule_diagnosis_falls_back_to_praise_when_clean() {
        // 300字以上の具体的な記録なら thin にならず、全次元 40 未満で総評だけが残る
        let text = [
            "2026年11月14日に参加者32人が集まり、費用は4500円だった。",
            "所要時間は45分で、結果は表に記録した。",
            "次回は12月1日10時から、会場は駅前の会議室3号室である。",
            "持ち物はノートパソコン1台とケーブル2本、予備の電池4個だ。",
            "前回の記録では参加者28人、費用は3900円、終了は17時30分だった。",
            "担当は田中と佐藤で、記録係は鈴木が務めた。",
            "配布資料は12ページで、印刷は当日朝に50部行った。",
            "アンケートの回答は41件、平均点は5点満点で4.2だった。",
            "会場までの移動は電車で25分、バスの乗り換えが1回あった。",
            "昼食は近くの食堂で済ませ、1人あたり980円を精算した。",
            "午後の作業では棚卸しを終え、在庫の差異は3件だけだった。",
            "最後に鍵を管理室へ返却し、18時5分に全員が退出した。",
        ]
        .concat();
        let score = score_text(&text);
        assert!(!score.thin);
        let items = build_rule_diagnosis(&score);
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "総評");
    }

    #[test]
    fn text_stats_detects_repetition() {
        let repeated = (0..15)
            .map(|_| "これは同じ内容の文です。何度も繰り返します。")
            .collect::<Vec<_>>()
            .join("");
        let varied = [
            "猫が庭を駆け回り、塀の上で昼寝をした。",
            "昨日は雨で、駅前の古い店は早めに閉まっていた。",
            "彼は本屋で3冊の本を買い、帰りの電車で読み始めた。",
            "料理の味付けは塩と醤油の加減で大きく変わる。",
            "山の天気は変わりやすく、装備の確認が欠かせない。",
            "彼女は新しい自転車を試しに河原まで走らせた。",
            "会議は予定より20分早く終わり、皆で昼食に出かけた。",
            "庭の柿の木には今年もたくさんの実がなった。",
            "郵便局で小包を受け取り、ついでに切手を買った。",
            "川沿いの道は工事中で、迂回路の案内が出ていた。",
            "彼は古いカメラを修理に出し、見積もりを受け取った。",
            "図書館の新刊棚には旅行記が何冊も並んでいた。",
        ]
        .concat();
        let stats = compute_text_stats(&repeated).expect("統計が成立するはず");
        assert!(stats.repeat >= 25, "repeat={}", stats.repeat);
        let varied_stats = compute_text_stats(&varied).expect("統計が成立するはず");
        assert!(varied_stats.repeat < stats.repeat);
        assert!(compute_text_stats("短い。").is_none());
    }

    #[test]
    fn parse_assess_json_requires_all_dimensions() {
        let raw = r#"{"dimensions":[
          {"key":"cliche","score":10,"evidence":"e","why":"w","fix":"f"},
          {"key":"vague","score":20,"evidence":"e","why":"w","fix":"f"},
          {"key":"abstract","score":30,"evidence":"e","why":"w","fix":"f"},
          {"key":"repeat","score":40,"evidence":"e","why":"w","fix":"f"},
          {"key":"mechanical","score":50,"evidence":"e","why":"w","fix":"f"},
          {"key":"bait","score":60,"evidence":"e","why":"w","fix":"f"}
        ]}"#;
        let parsed = parse_assess_json(raw).expect("全次元そろえば採用");
        assert_eq!(parsed.dimensions.len(), 6);
        assert_eq!(parsed.dimensions[5].key, DimensionKey::Bait);
        // 1次元欠けは不採用
        let missing = raw.replace(
            r#"{"key":"bait","score":60,"evidence":"e","why":"w","fix":"f"}"#,
            "",
        );
        assert!(parse_assess_json(&missing).is_none());
        // フェンスつきでも読める
        let fenced = format!("```json\n{raw}\n```");
        assert!(parse_assess_json(&fenced).is_some());
        assert!(parse_assess_json("not json").is_none());
    }

    #[test]
    fn merge_and_compose_assessed_averages_and_weights() {
        let mk = |base: i64| LlmAssessment {
            dimensions: DIMENSION_DEFS
                .iter()
                .map(|d| LlmDimensionScore {
                    key: d.key,
                    score: base,
                    evidence: "e".into(),
                    why: "w".into(),
                    fix: "f".into(),
                })
                .collect(),
            ux: vec![],
        };
        let merged = merge_assessments(&mk(20), &mk(40));
        assert!(merged.dimensions.iter().all(|d| d.score == 30));
        let heuristic = score_text("テスト本文です。");
        let composed = compose_assessed(&merged, &heuristic, None);
        assert_eq!(composed.total, 30);
        assert_eq!(composed.diagnosis.len(), 6);
    }

    #[test]
    fn parse_diagnosis_json_filters_invalid() {
        let raw = r#"[
          {"dimension":"cliche","evidence":"引用","why":"理由","fix":"直せ"},
          {"dimension":"unknown","evidence":"x","why":"理由","fix":"直せ"},
          {"dimension":"vague","evidence":"x","why":"","fix":"直せ"}
        ]"#;
        let items = parse_diagnosis_json(raw).expect("有効な1件が残る");
        assert_eq!(items.len(), 1);
        assert_eq!(items[0].label, "定型句・決まり文句");
        assert!(parse_diagnosis_json("[]").is_none());
    }

    #[test]
    fn compose_appearance_weights_axes() {
        let raw = r#"{"axes":[
          {"key":"template","score":80,"evidence":"e","why":"w","fix":"f"},
          {"key":"alignment","score":40,"evidence":"e","why":"w","fix":"f"},
          {"key":"typography","score":20,"evidence":"e","why":"w","fix":"f"},
          {"key":"identity","score":60,"evidence":"e","why":"w","fix":"f"}
        ]}"#;
        let result = compose_appearance(raw).expect("全軸そろえば採用");
        // 80*35 + 40*25 + 20*20 + 60*20 = 5400 → 54
        assert_eq!(result.score, 54);
        assert_eq!(result.findings.len(), 3);
        assert_eq!(result.findings[0].axis, "テンプレ感");
        assert_eq!(result.findings[0].severity, "high");
    }

    #[test]
    fn needs_render_fallback_detects_spa_shell() {
        let shell =
            r#"<html><body><div id="root"></div><script src="a.js"></script></body></html>"#;
        assert!(needs_render_fallback(shell, 10));
        assert!(!needs_render_fallback(shell, 500));
        let plain = "<html><body><p>本文</p></body></html>";
        assert!(!needs_render_fallback(plain, 10));
    }

    #[test]
    fn verdicts_follow_bands() {
        assert_eq!(verdict_for(5), "奇跡。人間が書いた形跡がある。");
        assert_eq!(verdict_for(85), "Slopの化身。人間、辞めたんか？");
        assert_eq!(ux_verdict_for(10), "摩擦なし。今日だけは褒めてやる。");
        assert_eq!(
            appearance_verdict_for(50),
            "テンプレの匂いがする。既視感の塊だ。"
        );
    }

    #[test]
    fn resolve_reference_handles_relative() {
        assert_eq!(
            resolve_url_reference("https://example.com/a/b", "c"),
            Some("https://example.com/a/c".to_string())
        );
        assert_eq!(
            resolve_url_reference("https://example.com/a/b", "/x"),
            Some("https://example.com/x".to_string())
        );
        assert_eq!(
            resolve_url_reference("https://example.com/a/b", "//other.com/y"),
            Some("https://other.com/y".to_string())
        );
    }
}
