//! MIQ のテキスト整形とレイアウト計算 (フォント実測に依存しない部分)。
//!
//! 元: core/general/miq/miq.py の
//!     _miq_display_text / _miq_clean_text (discord.utils.remove_markdown を含む) /
//!     _miq_split_units / _miq_unit_bases / _miq_wrap / _miq_fit /
//!     _miq_wrap_units / _miq_fit_units / _miq_truncate_units / _miq_units_width /
//!     _miq_mix / _miq_lum / _miq_contrast、
//!     core/general/miq/miq_cards.py の _miq_glass_wrap、
//!     core/general/miq/miq_styles.py の _miq_vertical_columns / _miq_fit_vertical。
//!
//! 文字幅の実測はフォント (Pillow) 依存のため、呼び出し側が
//! UnitMetrics / 計測クロージャで注入する。アルゴリズム (折り返し・
//! 行頭禁則・サイズ縮小・切り捨て) は Python 版のまま再現する。

use super::json::{py_is_space, py_round, py_rstrip, py_strip};

/// RGB 色 (Python の (r, g, b) タプル)。
pub type Rgb = (i64, i64, i64);

// ------------------------------------------------------------
// 表示テキスト整形 (miq.py)
// ------------------------------------------------------------

/// 名前・ユーザー名用: 制御文字と改行だけ落とし、絵文字・記号は残す
/// (_miq_display_text)。
pub fn display_text(text: Option<&str>) -> String {
    let text = match text {
        Some(t) if !t.is_empty() => t,
        _ => return String::new(),
    };
    let mapped: String = text
        .chars()
        .map(|c| {
            let o = c as u32;
            if o < 0x20 || o == 0x7F {
                ' '
            } else {
                c
            }
        })
        .collect();
    py_strip(&mapped).to_string()
}

/// Python 正規表現の \w 相当 (英数字 + '_')。
fn is_py_word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Python 正規表現の \d 相当として扱う文字 (Unicode の数値文字)。
/// 厳密には Python の \d は Nd カテゴリのみで、こちらは Nl/No も含む。
fn is_py_digit(c: char) -> bool {
    c.is_numeric()
}

/// カスタム絵文字トークン `<a?:\w+:\d+>` にマッチしたらその文字数を返す。
fn custom_emoji_token_len(chars: &[char], start: usize) -> Option<usize> {
    let n = chars.len();
    let mut i = start;
    if chars.get(i) != Some(&'<') {
        return None;
    }
    i += 1;
    if chars.get(i) == Some(&'a') {
        i += 1;
    }
    if chars.get(i) != Some(&':') {
        return None;
    }
    i += 1;
    let word_start = i;
    while i < n && is_py_word_char(chars[i]) {
        i += 1;
    }
    if i == word_start || chars.get(i) != Some(&':') {
        return None;
    }
    i += 1;
    let digit_start = i;
    while i < n && is_py_digit(chars[i]) {
        i += 1;
    }
    if i == digit_start || chars.get(i) != Some(&'>') {
        return None;
    }
    Some(i + 1 - start)
}

/// カスタム絵文字トークンを除去する (_MIQ_CUSTOM_EMOJI.sub("", ...))。
fn remove_custom_emoji(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '<' {
            if let Some(len) = custom_emoji_token_len(&chars, i) {
                i += len;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// URL マッチ (discord.py の _URL_REGEX)。マッチしたら文字数を返す。
/// マッチした URL は remove_markdown でそのまま保持される。
fn match_url(chars: &[char], start: usize) -> Option<usize> {
    let n = chars.len();
    // 角括弧形: <scheme:/...>
    if chars[start] == '<' {
        let mut j = start + 1;
        let scheme_start = j;
        while j < n && !matches!(chars[j], ':' | ' ' | '>') {
            j += 1;
        }
        if j > scheme_start && chars.get(j) == Some(&':') && chars.get(j + 1) == Some(&'/') {
            let body_start = j + 2;
            let mut k = body_start;
            while k < n && chars[k] != ' ' && chars[k] != '>' {
                k += 1;
            }
            if k > body_start && chars.get(k) == Some(&'>') {
                return Some(k + 1 - start);
            }
        }
        return None;
    }
    // 素の URL: (https?|steam)://...
    let rest: String = chars[start..].iter().take(9).collect();
    let prefix_len = if rest.starts_with("https://") || rest.starts_with("steam://") {
        8
    } else if rest.starts_with("http://") {
        7
    } else {
        return None;
    };
    let run_start = start + prefix_len;
    let mut k = run_start;
    while k < n && !py_is_space(chars[k]) && chars[k] != '<' {
        k += 1;
    }
    // [^\s<]+ の後に終端文字 [^<.,:;"'\]\s] が1文字必要。
    // 貪欲に取るため、終端文字になれる最後の位置を探す。
    let mut t = k;
    while t > run_start + 1 {
        t -= 1;
        let c = chars[t];
        if !matches!(c, '<' | '.' | ',' | ':' | ';' | '"' | '\'' | ']') {
            return Some(t + 1 - start);
        }
    }
    None
}

/// マークダウンリンク `\[.+\]\(.+\)` のマッチ (行内のみ、貪欲)。
fn match_md_link(chars: &[char], start: usize) -> Option<usize> {
    let n = chars.len();
    let mut e = start;
    while e < n && chars[e] != '\n' {
        e += 1;
    }
    // "](" の候補を後ろから探す
    let mut j = e;
    while j > start + 2 {
        j -= 1;
        if chars[j] == ']' && chars.get(j + 1) == Some(&'(') {
            // "(" の後に1文字以上あって ')' で終わる。最後の ')' を取る
            let mut k = e;
            while k > j + 3 {
                k -= 1;
                if chars[k] == ')' {
                    return Some(k + 1 - start);
                }
            }
        }
    }
    None
}

/// discord.utils.remove_markdown (discord.py 2.7.1) の再現。
/// URL は保持し、マークダウン記号・引用・見出し・箇条書き記号と
/// リンク記法を取り除く。
pub fn remove_markdown(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut out = String::new();
    let mut i = 0;
    while i < n {
        if let Some(len) = match_url(&chars, i) {
            out.extend(&chars[i..i + len]);
            i += len;
            continue;
        }
        let c = chars[i];
        // 単一文字のマークダウン記号
        if matches!(c, '_' | '\\' | '~' | '|' | '*' | '`') {
            i += 1;
            continue;
        }
        let line_start = i == 0 || chars[i - 1] == '\n';
        if line_start && c == '>' {
            // ^>(?:>>)?\s
            let mut j = i + 1;
            if chars.get(j) == Some(&'>') && chars.get(j + 1) == Some(&'>') {
                j += 2;
            }
            if j < n && py_is_space(chars[j]) {
                i = j + 1;
                continue;
            }
        }
        if c == '[' {
            if let Some(len) = match_md_link(&chars, i) {
                i += len;
                continue;
            }
        }
        if line_start && c == '#' {
            // ^#{1,3}
            let mut j = i;
            while j < n && j - i < 3 && chars[j] == '#' {
                j += 1;
            }
            i = j;
            continue;
        }
        if line_start {
            // ^\s*- (\s は改行も含むため行をまたぐことがある)
            let mut j = i;
            while j < n && py_is_space(chars[j]) {
                j += 1;
            }
            if j < n && chars[j] == '-' {
                i = j + 1;
                continue;
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// 引用テキストを整形する (_miq_clean_text)。
/// カスタム絵文字とマークダウンを取り除き、制御文字を空白化し、
/// 3つ以上の改行を2つに潰し、MIQ_MAX_CHARS を超えたら … で切る。
pub fn clean_text(text: Option<&str>) -> String {
    let text = remove_custom_emoji(text.unwrap_or(""));
    let text = remove_markdown(&text);
    let mut out = String::new();
    for c in text.chars() {
        let o = c as u32;
        if c == '\n' {
            out.push(c);
        } else if c == '\t' || o < 0x20 {
            out.push(' ');
        } else if o == 0x200B || o == 0xFEFF {
            // ゼロ幅文字は落とす
        } else {
            out.push(c);
        }
    }
    // \n{3,} → \n\n
    let mut collapsed = String::new();
    let mut run = 0usize;
    for c in out.chars() {
        if c == '\n' {
            run += 1;
            if run <= 2 {
                collapsed.push(c);
            }
        } else {
            run = 0;
            collapsed.push(c);
        }
    }
    let cleaned = py_strip(&collapsed).to_string();
    let count = cleaned.chars().count();
    if count > super::formats::MIQ_MAX_CHARS {
        let head: String = cleaned
            .chars()
            .take(super::formats::MIQ_MAX_CHARS - 1)
            .collect();
        format!("{}…", py_rstrip(&head))
    } else {
        cleaned
    }
}

// ------------------------------------------------------------
// 絵文字単位 (miq.py _miq_split_units / _miq_unit_bases)
// ------------------------------------------------------------

/// 絵文字シーケンス (VS16・肌色・ZWJ・キーキャップ) を1単位にまとめる。
pub fn split_units(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let n = chars.len();
    let mut units = Vec::new();
    let mut i = 0;
    while i < n {
        let mut unit = String::new();
        unit.push(chars[i]);
        i += 1;
        while i < n {
            let o = chars[i] as u32;
            if o == 0xFE0F || o == 0xFE0E || (0x1F3FB..=0x1F3FF).contains(&o) {
                unit.push(chars[i]);
                i += 1;
                continue;
            }
            if o == 0x200D && i + 1 < n {
                unit.push(chars[i]);
                unit.push(chars[i + 1]);
                i += 2;
                continue;
            }
            if o == 0x20E3 {
                unit.push(chars[i]);
                i += 1;
                break;
            }
            break;
        }
        units.push(unit);
    }
    units
}

/// 単位から修飾子 (VS・ZWJ・肌色・キーキャップ) を除いた実体文字だけ返す。
pub fn unit_bases(unit: &str) -> String {
    unit.chars()
        .filter(|&c| {
            let o = c as u32;
            !matches!(o, 0xFE0F | 0xFE0E | 0x200D | 0x20E3) && !(0x1F3FB..=0x1F3FF).contains(&o)
        })
        .collect()
}

// ------------------------------------------------------------
// 文字単位の折り返し (miq.py _miq_wrap / _miq_fit)
// ------------------------------------------------------------

/// 行頭禁則文字 (_MIQ_NO_LINE_START)。
const NO_LINE_START: &[char] = &[
    '。', '、', '，', '．', ',', '.', '!', '?', '！', '？', '」', '』', '）', ')', '］', ']', '｝',
    '}', 'ー', '々', 'ゝ', 'ゞ', 'ぁ', 'ぃ', 'ぅ', 'ぇ', 'ぉ', 'っ', 'ゃ', 'ゅ', 'ょ', 'ァ', 'ィ',
    'ゥ', 'ェ', 'ォ', 'ッ', 'ャ', 'ュ', 'ョ', '…', '・', ':', ';', '：', '；',
];

/// 文字幅ベースの折り返し (日本語は文字単位、英数字は単語単位を優先、
/// 行頭禁則つき)。measure は文字列の描画幅を返す計測関数。
pub fn wrap(text: &str, max_w: f64, measure: &dyn Fn(&str) -> f64) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for ch in para.chars() {
            let test: String = line.chars().chain(std::iter::once(ch)).collect();
            if line.is_empty() || measure(&test) <= max_w {
                line = test;
                continue;
            }
            if NO_LINE_START.contains(&ch) && line.chars().count() > 1 {
                // 行頭禁則: 直前の1文字ごと次の行へ送る
                let mut cs: Vec<char> = line.chars().collect();
                let last = cs.pop().unwrap();
                let head: String = cs.into_iter().collect();
                lines.push(py_rstrip(&head).to_string());
                line = [last, ch].into_iter().collect();
                continue;
            }
            let prev = line.chars().last().unwrap();
            if ch.is_ascii_alphanumeric() && prev.is_ascii_alphanumeric() && line.contains(' ') {
                let idx = line.rfind(' ').unwrap();
                lines.push(py_rstrip(&line[..idx]).to_string());
                line = format!("{}{}", &line[idx + 1..], ch);
            } else {
                lines.push(py_rstrip(&line).to_string());
                line = if py_is_space(ch) {
                    String::new()
                } else {
                    ch.to_string()
                };
            }
        }
        lines.push(py_rstrip(&line).to_string());
    }
    lines
}

/// _miq_fit: 収まるまでフォントサイズを下げ、はみ出す行は … で切る。
/// measure は (サイズ, 文字列) から描画幅を返す計測関数。
/// 戻り値は (行列, 行高, サイズ)。
pub fn fit(
    text: &str,
    max_w: i64,
    max_h: i64,
    max_size: i64,
    min_size: i64,
    measure: &dyn Fn(i64, &str) -> f64,
) -> (Vec<String>, i64, i64) {
    let mut size = max_size;
    let mut lines;
    let mut lh;
    loop {
        lines = wrap(text, max_w as f64, &|t| measure(size, t));
        lh = (size as f64 * 1.34) as i64;
        if lines.len() as i64 * lh <= max_h || size <= min_size {
            break;
        }
        size -= 2;
    }
    let max_lines = (max_h / lh).max(1);
    if lines.len() as i64 > max_lines {
        lines.truncate(max_lines as usize);
        let last = lines.last_mut().unwrap();
        while !last.is_empty() && measure(size, &format!("{last}…")) > max_w as f64 {
            last.pop();
        }
        last.push('…');
    }
    (lines, lh, size)
}

// ------------------------------------------------------------
// 単位ベースの折り返し (miq.py の単位機構)
// ------------------------------------------------------------

/// 単位の計測インターフェース。フォント実測は配線側が実装する。
/// Python 版の _miq_unit_width / 単一フォント textlength /
/// _miq_is_emoji_unit に対応する。
pub trait UnitMetrics {
    /// 単位の描画幅。描けない単位は 0.0。
    fn unit_width(&self, unit: &str) -> f64;
    /// 単一フォントで文字列全体を測った幅 (絵文字が無い場合の経路)。
    fn text_width(&self, text: &str) -> f64;
    /// 単位がカラー絵文字として描かれるか。
    fn is_emoji(&self, unit: &str) -> bool;
}

/// 本文を単位ごとに測って max_w で折り返す (_miq_wrap_units)。
/// 戻り値は [[(単位, 幅), ...], ...]。描けない単位 (幅0) は落とし、
/// 行頭の空白単位も落とす。空行は結果から除かれる。
pub fn wrap_units(text: &str, max_w: f64, metrics: &dyn UnitMetrics) -> Vec<Vec<(String, f64)>> {
    let mut lines: Vec<Vec<(String, f64)>> = Vec::new();
    for para in text.split('\n') {
        let mut line: Vec<(String, f64)> = Vec::new();
        let mut line_w = 0.0f64;
        for unit in split_units(para) {
            let w = metrics.unit_width(&unit);
            if w <= 0.0 {
                continue;
            }
            if !line.is_empty() && line_w + w > max_w {
                lines.push(std::mem::take(&mut line));
                line_w = 0.0;
            }
            if line.is_empty() && unit == " " {
                continue;
            }
            line.push((unit, w));
            line_w += w;
        }
        lines.push(line);
    }
    lines.retain(|ln| !ln.is_empty());
    lines
}

/// _miq_fit の単位版。戻り値は (行列, 行高, サイズ)。
#[allow(clippy::too_many_arguments)]
pub fn fit_units(
    text: &str,
    max_w: f64,
    max_h: f64,
    max_size: i64,
    min_size: i64,
    lh_factor: f64,
    metrics_for_size: &dyn Fn(i64) -> Box<dyn UnitMetrics>,
) -> (Vec<Vec<(String, f64)>>, i64, i64) {
    let mut size = max_size;
    let mut lines;
    let mut lh;
    loop {
        let metrics = metrics_for_size(size);
        lines = wrap_units(text, max_w, metrics.as_ref());
        lh = (size as f64 * lh_factor) as i64;
        if (lines.len() as i64 * lh) as f64 <= max_h || size <= min_size {
            break;
        }
        size -= 2;
    }
    let max_lines = ((max_h / lh as f64).floor() as i64).max(1);
    if lines.len() as i64 > max_lines {
        lines.truncate(max_lines as usize);
        let metrics = metrics_for_size(size);
        let ew = metrics.unit_width("…");
        let last = lines.last_mut().unwrap();
        while !last.is_empty() && last.iter().map(|(_, w)| w).sum::<f64>() + ew > max_w {
            last.pop();
        }
        if ew > 0.0 {
            last.push(("…".to_string(), ew));
        }
    }
    (lines, lh, size)
}

/// 単位幅の合計 (_miq_units_width)。絵文字が無ければ単一フォントの
/// textlength と同一になるようそのまま測る。
pub fn units_width(text: &str, metrics: &dyn UnitMetrics) -> f64 {
    if text.is_empty() {
        return 0.0;
    }
    let units = split_units(text);
    if !units.iter().any(|u| metrics.is_emoji(u)) {
        return metrics.text_width(text);
    }
    units.iter().map(|u| metrics.unit_width(u)).sum()
}

/// _miq_truncate の単位版。単位単位で切り、必要なら … を付ける。
pub fn truncate_units(text: &str, max_w: f64, ellipsis: bool, metrics: &dyn UnitMetrics) -> String {
    if text.is_empty() {
        return text.to_string();
    }
    let units = split_units(text);
    if !units.iter().any(|u| metrics.is_emoji(u)) {
        // 単一フォント経路
        if metrics.text_width(text) <= max_w {
            return text.to_string();
        }
        let suffix = if ellipsis { "…" } else { "" };
        let mut t = text.to_string();
        while !t.is_empty() && metrics.text_width(&format!("{t}{suffix}")) > max_w {
            t.pop();
        }
        return format!("{t}{suffix}");
    }
    let ew = if ellipsis {
        metrics.unit_width("…")
    } else {
        0.0
    };
    let total: f64 = units.iter().map(|u| metrics.unit_width(u)).sum();
    if total <= max_w {
        return text.to_string();
    }
    let mut out = String::new();
    let mut w = 0.0f64;
    for unit in &units {
        let uw = metrics.unit_width(unit);
        if w + uw + ew > max_w {
            break;
        }
        out.push_str(unit);
        w += uw;
    }
    if ellipsis {
        out.push('…');
    }
    out
}

/// グラスカード風の折り返し (miq_cards.py _miq_glass_wrap)。
/// wrap_units と違い、行頭の空白単位を落とさない。
pub fn glass_wrap(text: &str, max_w: f64, metrics: &dyn UnitMetrics) -> Vec<Vec<(String, f64)>> {
    let mut lines: Vec<Vec<(String, f64)>> = Vec::new();
    for para in text.split('\n') {
        let mut line: Vec<(String, f64)> = Vec::new();
        let mut line_w = 0.0f64;
        for unit in split_units(para) {
            let w = metrics.unit_width(&unit);
            if w <= 0.0 {
                continue;
            }
            if !line.is_empty() && line_w + w > max_w {
                lines.push(std::mem::take(&mut line));
                line_w = 0.0;
            }
            line.push((unit, w));
            line_w += w;
        }
        lines.push(line);
    }
    lines.retain(|ln| !ln.is_empty());
    lines
}

// ------------------------------------------------------------
// 色計算 (miq.py _miq_mix / _miq_lum / _miq_contrast)
// ------------------------------------------------------------

/// a に b を t の割合で混ぜる。Python の round (銀行丸め) で整数化する。
pub fn mix(a: Rgb, b: Rgb, t: f64) -> Rgb {
    (
        py_round(a.0 as f64 * (1.0 - t) + b.0 as f64 * t),
        py_round(a.1 as f64 * (1.0 - t) + b.1 as f64 * t),
        py_round(a.2 as f64 * (1.0 - t) + b.2 as f64 * t),
    )
}

/// 輝度 (0.299r + 0.587g + 0.114b)。
pub fn lum(c: Rgb) -> f64 {
    0.299 * c.0 as f64 + 0.587 * c.1 as f64 + 0.114 * c.2 as f64
}

/// アバター平均色から作った文字色が背景に埋もれないよう明暗を寄せる。
pub fn contrast(color: Rgb, dark_bg: bool) -> Rgb {
    let target: Rgb = if dark_bg { (255, 255, 255) } else { (0, 0, 0) };
    let mut c = mix(color, target, 0.35);
    for _ in 0..20 {
        let l = lum(c);
        if (dark_bg && l >= 170.0) || (!dark_bg && l <= 85.0) {
            break;
        }
        c = mix(c, target, 0.12);
    }
    c
}

// ------------------------------------------------------------
// 縦書きレイアウト (miq_styles.py)
// ------------------------------------------------------------

/// 縦書き用に text を列へ割る (_miq_vertical_columns)。
/// columns[0] が最右列で、各列は上から下へ文字を積む。1列の高さが
/// col_h を超えないよう文字数で割り、改行は列を改める。
/// 戻り値は (列列, 1文字の送り量)。
pub fn vertical_columns(text: &str, size: i64, col_h: i64) -> (Vec<Vec<String>>, i64) {
    let adv = ((size as f64 * 1.16) as i64).max(8);
    let max_chars = (col_h / adv).max(1);
    let mut columns: Vec<Vec<String>> = Vec::new();
    let mut cur: Vec<String> = Vec::new();
    for unit in split_units(text) {
        if unit == "\n" {
            columns.push(std::mem::take(&mut cur));
            continue;
        }
        if cur.len() as i64 >= max_chars {
            columns.push(std::mem::take(&mut cur));
        }
        cur.push(unit);
    }
    if !cur.is_empty() || columns.is_empty() {
        columns.push(cur);
    }
    (columns, adv)
}

/// 縦書き本文を整える (_miq_fit_vertical)。
/// 戻り値は (列列, adv_y, adv_x, サイズ)。列全体の幅が max_w に収まるまで
/// サイズを縮小し、最小サイズでも収まらない場合は列数を制限して
/// 最終列の末尾に … を付ける。
pub fn fit_vertical(
    text: &str,
    col_h: i64,
    max_w: i64,
    max_size: i64,
    min_size: i64,
) -> (Vec<Vec<String>>, i64, i64, i64) {
    let mut size = max_size;
    let (mut columns, mut adv_y, mut adv_x);
    loop {
        let (cols, adv) = vertical_columns(text, size, col_h);
        columns = cols;
        adv_y = adv;
        adv_x = adv_y.max((size as f64 * 1.55) as i64);
        if columns.len() as i64 * adv_x <= max_w || size <= min_size {
            break;
        }
        size -= 2;
    }
    let max_cols = (max_w / adv_x).max(1);
    if columns.len() as i64 > max_cols {
        columns.truncate(max_cols as usize);
        let max_chars = (col_h / adv_y).max(1);
        let last = columns.last_mut().unwrap();
        if last.len() as i64 >= max_chars {
            last.truncate((max_chars - 1) as usize);
        }
        last.push("…".to_string());
    }
    (columns, adv_y, adv_x, size)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// オラクルの FakeDraw と同じ計測: 半角=サイズ*0.5, 全角=サイズ*1.0。
    fn fake_measure(size: i64, text: &str) -> f64 {
        text.chars()
            .map(|c| size as f64 * if (c as u32) < 0x100 { 0.5 } else { 1.0 })
            .sum()
    }

    struct FakeMetrics;
    impl UnitMetrics for FakeMetrics {
        fn unit_width(&self, unit: &str) -> f64 {
            unit_bases(unit)
                .chars()
                .map(|c| if (c as u32) < 0x100 { 10.0 } else { 20.0 })
                .sum()
        }
        fn text_width(&self, text: &str) -> f64 {
            fake_measure(20, text)
        }
        fn is_emoji(&self, _unit: &str) -> bool {
            false
        }
    }

    #[test]
    fn display_text_matches_python() {
        // オラクル: _miq_display_text の実測
        let cases: Vec<(Option<&str>, &str)> = vec![
            (None, ""),
            (Some(""), ""),
            (Some("  普通の名前  "), "普通の名前"),
            (Some("改\n行\t混じり"), "改 行 混じり"),
            (Some("制御\u{0}\u{1f}文字\u{7f}"), "制御  文字"),
            (Some("絵文字😀と記号★"), "絵文字😀と記号★"),
            (Some("\u{3000}全角スペース\u{3000}"), "全角スペース"),
            (Some("a\u{200b}b"), "a\u{200b}b"),
        ];
        for (input, want) in cases {
            assert_eq!(display_text(input), want, "input={input:?}");
        }
    }

    #[test]
    fn clean_text_matches_python() {
        // オラクル: _miq_clean_text の実測 (discord.py 2.7.1 の remove_markdown)
        let cases: Vec<(Option<&str>, &str)> = vec![
            (None, ""),
            (Some(""), ""),
            (Some("普通のテキスト"), "普通のテキスト"),
            (
                Some("**太字** と *斜体* と ~~取消~~"),
                "太字 と 斜体 と 取消",
            ),
            (
                Some("`コード` と ```\nコードブロック\n```"),
                "コード と \nコードブロック",
            ),
            (Some("> 引用\n> 2行目"), "引用\n2行目"),
            (Some("||スポイラー||"), "スポイラー"),
            (Some("# 見出し\n## 小見出し"), "見出し\n 小見出し"),
            (Some("[リンク](https://example.com)"), ""),
            (
                Some("https://example.com そのまま"),
                "https://example.com そのまま",
            ),
            (
                Some("<:custom:123456> カスタム絵文字 <a:anim:789> 後"),
                "カスタム絵文字  後",
            ),
            (Some("ゼロ幅\u{200b}文字\u{feff}"), "ゼロ幅文字"),
            (Some("改行\n\n\n\n多すぎ"), "改行\n\n多すぎ"),
            (Some("タブ\tと制御\u{1}文字"), "タブ と制御 文字"),
            (Some("末尾スペース   \n\n"), "末尾スペース"),
            (
                Some("__下線__ と _斜体_ と ***両方***"),
                "下線 と 斜体 と 両方",
            ),
            (Some("-# 小さい見出し"), "# 小さい見出し"),
            (Some("1. リスト\n- 項目"), "1. リスト\n 項目"),
        ];
        for (input, want) in cases {
            assert_eq!(clean_text(input), want, "input={input:?}");
        }
        // 400 文字超は 399 文字 + … (末尾は rstrip される)
        let long = "a".repeat(450);
        let got = clean_text(Some(&long));
        assert_eq!(got.chars().count(), 400);
        assert!(got.ends_with('…'));
        assert_eq!(got.matches('a').count(), 399);
    }

    #[test]
    fn split_units_and_bases_match_python() {
        // オラクル: _miq_split_units / _miq_unit_bases の実測
        assert_eq!(split_units(""), Vec::<String>::new());
        assert_eq!(split_units("abc"), vec!["a", "b", "c"]);
        assert_eq!(split_units("👍🏽"), vec!["👍🏽"]);
        assert_eq!(split_units("❤️"), vec!["❤️"]);
        assert_eq!(split_units("1️⃣"), vec!["1️⃣"]);
        assert_eq!(split_units("👨\u{200d}👩\u{200d}👧\u{200d}👦").len(), 1);
        assert_eq!(split_units("a😀b"), vec!["a", "😀", "b"]);
        // 国旗 (地域指示子) はこの実装ではまとめられない (Python 版どおり)
        assert_eq!(split_units("🇯🇵").len(), 2);
        assert_eq!(unit_bases("👍🏽"), "👍");
        assert_eq!(unit_bases("❤️"), "❤");
        assert_eq!(unit_bases("1️⃣"), "1");
        assert_eq!(unit_bases("👨\u{200d}👩"), "👨👩");
        assert_eq!(unit_bases("©"), "©");
    }

    #[test]
    fn wrap_matches_python() {
        // オラクル: _miq_wrap (FakeDraw, サイズ20) の実測
        let m = |t: &str| fake_measure(20, t);
        let cases: Vec<(&str, f64, Vec<&str>)> = vec![
            (
                "あいうえおかきくけこさしすせそ",
                100.0,
                vec!["あいうえお", "かきくけこ", "さしすせそ"],
            ),
            (
                "あいうえお、かきくけこ。さしすせそ",
                90.0,
                vec!["あいうえ", "お、かき", "くけこ。", "さしすせ", "そ"],
            ),
            (
                "hello world this is a test",
                60.0,
                vec!["hello", "world", "this", "is a", "test"],
            ),
            (
                "hello world\nsecond line here",
                55.0,
                vec!["hello", "world", "secon", "d", "line", "here"],
            ),
            ("短い", 100.0, vec!["短い"]),
            ("あいうえお。次", 50.0, vec!["あい", "うえ", "お。", "次"]),
            ("word", 10.0, vec!["w", "o", "r", "d"]),
            ("あ い う え お", 40.0, vec!["あ", "い", "う", "え", "お"]),
            ("", 100.0, vec![""]),
            (
                "末尾の句読点はここです、はい。",
                80.0,
                vec!["末尾の句", "読点はこ", "こです、", "はい。"],
            ),
        ];
        for (text, mw, want) in cases {
            assert_eq!(wrap(text, mw, &m), want, "text={text}");
        }
    }

    #[test]
    fn fit_matches_python() {
        // オラクル: _miq_fit (FakeDraw) の実測
        let (lines, lh, size) = fit(
            "あいうえおかきくけこさしすせそたちつてと",
            200,
            100,
            72,
            22,
            &fake_measure,
        );
        assert_eq!(
            lines,
            vec!["あいうえおかきく", "けこさしすせそた", "ちつてと"]
        );
        assert_eq!((lh, size), (32, 24));

        let (lines, lh, size) = fit("短い文", 200, 100, 72, 22, &fake_measure);
        assert_eq!(lines, vec!["短い文"]);
        assert_eq!((lh, size), (88, 66));

        let (lines, lh, size) = fit(
            "hello world this is a long english sentence for fitting",
            150,
            80,
            72,
            22,
            &fake_measure,
        );
        assert_eq!(lines, vec!["hello world", "this is a…"]);
        assert_eq!((lh, size), (29, 22));

        let (lines, lh, size) = fit(&"あ".repeat(100), 120, 90, 72, 22, &fake_measure);
        assert_eq!(lines, vec!["あああああ", "あああああ", "ああああ…"]);
        assert_eq!((lh, size), (29, 22));
    }

    #[test]
    fn wrap_units_matches_python() {
        // オラクル: _miq_wrap_units (FakeDraw, サイズ20, 絵文字なし) の実測
        let fm = FakeMetrics;
        let got = wrap_units("あいうえおかきくけこ", 100.0, &fm);
        assert_eq!(got.len(), 2);
        assert!(got.iter().all(|ln| ln.len() == 5));

        let got = wrap_units("hello world test", 60.0, &fm);
        let texts: Vec<String> = got
            .iter()
            .map(|ln| ln.iter().map(|(u, _)| u.as_str()).collect())
            .collect();
        assert_eq!(texts, vec!["hello ", "world ", "test"]);

        // 行頭の空白は落ちる (段落頭と折り返し直後)
        let got = wrap_units("先頭 スペース", 100.0, &fm);
        let texts: Vec<String> = got
            .iter()
            .map(|ln| ln.iter().map(|(u, _)| u.as_str()).collect())
            .collect();
        assert_eq!(texts, vec!["先頭 スペ", "ース"]);

        let got = wrap_units("あ い う", 35.0, &fm);
        let texts: Vec<String> = got
            .iter()
            .map(|ln| ln.iter().map(|(u, _)| u.as_str()).collect())
            .collect();
        assert_eq!(texts, vec!["あ ", "い ", "う"]);

        // 空文字列は空行フィルタで消える
        assert!(wrap_units("", 100.0, &fm).is_empty());
    }

    /// サイズ連動メトリクス (オラクルの FakeDraw は font.size で幅が変わる)。
    struct ScaledMetrics(i64);
    impl UnitMetrics for ScaledMetrics {
        fn unit_width(&self, unit: &str) -> f64 {
            unit_bases(unit)
                .chars()
                .map(|c| fake_measure(self.0, &c.to_string()))
                .sum()
        }
        fn text_width(&self, text: &str) -> f64 {
            fake_measure(self.0, text)
        }
        fn is_emoji(&self, _unit: &str) -> bool {
            false
        }
    }

    #[test]
    fn fit_units_and_truncate_match_python() {
        // オラクル: _miq_fit_units / _miq_truncate_units / _miq_units_width の実測
        let mk = |size: i64| -> Box<dyn UnitMetrics> { Box::new(ScaledMetrics(size)) };
        let (lines, lh, size) = fit_units(
            "あいうえおかきくけこさしすせそ",
            100.0,
            100.0,
            40,
            20,
            1.34,
            &mk,
        );
        assert_eq!((lh, size), (26, 20));
        assert_eq!(lines.len(), 3);
        // 短文は最大サイズのまま 1 行
        let (lines, lh, size) = fit_units("短い", 200.0, 100.0, 40, 20, 1.34, &mk);
        assert_eq!((lines.len(), lh, size), (1, 53, 40));
        // 長文は最小サイズで打ち切り + …
        let (lines, lh, size) = fit_units(&"あ".repeat(60), 90.0, 80.0, 40, 20, 1.34, &mk);
        assert_eq!((lines.len(), lh, size), (3, 26, 20));
        assert_eq!(lines[2].last().map(|(u, _)| u.as_str()), Some("…"));

        let fm = FakeMetrics;
        assert_eq!(truncate_units("あいうえおかきく", 55.0, true, &fm), "あ…");
        assert_eq!(truncate_units("あいう", 100.0, true, &fm), "あいう");
        assert_eq!(truncate_units("あいうえお", 40.0, false, &fm), "あい");
        assert_eq!(truncate_units("", 10.0, true, &fm), "");
        assert_eq!(truncate_units("hello world", 35.0, true, &fm), "h…");
        assert_eq!(units_width("あいう", &fm), 60.0);
        assert_eq!(units_width("hello", &fm), 50.0);
        assert_eq!(units_width("", &fm), 0.0);
        assert_eq!(units_width("aあb", &fm), 40.0);
    }

    #[test]
    fn glass_wrap_keeps_leading_space() {
        // _miq_glass_wrap は行頭スペースを落とさない (wrap_units との差)
        let fm = FakeMetrics;
        let got = glass_wrap(" あ", 100.0, &fm);
        let texts: Vec<String> = got
            .iter()
            .map(|ln| ln.iter().map(|(u, _)| u.as_str()).collect())
            .collect();
        assert_eq!(texts, vec![" あ"]);
    }

    #[test]
    fn color_math_matches_python() {
        // オラクル: _miq_mix / _miq_lum / _miq_contrast の実測
        assert_eq!(mix((30, 12, 54), (16, 6, 30), 0.5), (23, 9, 42));
        assert_eq!(mix((0, 0, 0), (255, 255, 255), 0.0), (0, 0, 0));
        assert_eq!(mix((0, 0, 0), (255, 255, 255), 1.0), (255, 255, 255));
        assert_eq!(mix((100, 200, 50), (20, 40, 250), 0.33), (74, 147, 116));
        assert!((lum((255, 255, 255)) - 255.0).abs() < 1e-9);
        assert!((lum((100, 150, 200)) - 140.75).abs() < 1e-9);
        assert_eq!(contrast((200, 200, 200), true), (219, 219, 219));
        assert_eq!(contrast((30, 30, 30), true), (178, 178, 178));
        assert_eq!(contrast((200, 200, 200), false), (77, 77, 77));
        assert_eq!(contrast((30, 30, 30), false), (20, 20, 20));
        assert_eq!(contrast((120, 40, 200), true), (195, 160, 230));
    }

    #[test]
    fn vertical_matches_python() {
        // オラクル: _miq_vertical_columns (サイズ32 → adv 37) の実測
        let (cols, adv) = vertical_columns("あいうえおかきくけこ", 32, 200);
        assert_eq!(adv, 37);
        assert_eq!(
            cols,
            vec![
                vec!["あ", "い", "う", "え", "お"],
                vec!["か", "き", "く", "け", "こ"]
            ]
        );
        let (cols, _) = vertical_columns("1行目\n2行目", 32, 200);
        assert_eq!(cols, vec![vec!["1", "行", "目"], vec!["2", "行", "目"]]);
        let (cols, _) = vertical_columns("", 32, 200);
        assert_eq!(cols, vec![Vec::<String>::new()]);
        let (cols, _) = vertical_columns(&"あ".repeat(25), 32, 116);
        assert_eq!(cols.len(), 9);
        assert_eq!(cols[8], vec!["あ"]);

        // _miq_fit_vertical: 列数制限と … 付与
        let (cols, adv_y, adv_x, size) = fit_vertical(&"あ".repeat(100), 200, 200, 54, 20);
        assert_eq!((adv_y, adv_x, size), (23, 31, 20));
        assert_eq!(cols.len(), 6);
        assert_eq!(cols[5].last().map(|s| s.as_str()), Some("…"));
        let (cols, _, _, _) = fit_vertical("短い", 300, 400, 54, 20);
        assert_eq!(cols, vec![vec!["短", "い"]]);
    }
}
