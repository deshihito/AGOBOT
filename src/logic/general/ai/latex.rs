//! 元: core/general/ai/ai_latex.py
//!
//! 回答テキスト中の数式の検出、文中数式の Unicode 変換、画像化前の
//! mathtext 向け前処理。PNG 描画（matplotlib）自体は対象外。

/// 1回答に添付する数式画像の上限。
pub const MAX_IMAGES: usize = 8;
/// これより長い式は画像化しない。
pub const MAX_FORMULA_CHARS: usize = 1500;
/// 複数行式の最大行数。
pub const MAX_FORMULA_ROWS: usize = 12;

// ---------------------------------------------------------------------
// 数式の検出
// ---------------------------------------------------------------------

/// テキストの断片。
#[derive(Debug, Clone, PartialEq)]
pub enum Segment {
    /// 通常テキスト。
    Text(String),
    /// コードスパン / コードブロック（数式変換の対象外）。
    Code(String),
    /// 検出された数式。
    Formula { body: String, display: bool },
}

fn find_sub(haystack: &str, needle: &str, from: usize) -> Option<usize> {
    haystack[from..].find(needle).map(|i| from + i)
}

/// コードスパンの一致を試す（```...``` または `...`）。一致したらバイト長。
fn code_match_at(text: &str, pos: usize) -> Option<usize> {
    let rest = &text[pos..];
    if rest.starts_with("```") {
        if let Some(found) = find_sub(rest, "```", 3) {
            return Some(found + 3);
        }
        return None;
    }
    if let Some(inner) = rest.strip_prefix('`') {
        let mut end = None;
        for (i, c) in inner.char_indices() {
            if c == '`' {
                end = Some(i);
                break;
            }
            if c == '\n' {
                break;
            }
        }
        if let Some(i) = end {
            if i > 0 {
                return Some(1 + i + 1);
            }
        }
    }
    None
}

const BEGIN_ENVS: [&str; 10] = [
    "align",
    "align*",
    "aligned",
    "aligned*",
    "equation",
    "equation*",
    "gather",
    "gather*",
    "eqnarray",
    "eqnarray*",
];

/// 数式の一致を試す。戻り値は (バイト長, 本文, display)。
fn math_match_at(text: &str, pos: usize) -> Option<(usize, String, bool)> {
    let rest = &text[pos..];
    // $$...$$
    if rest.starts_with("$$") {
        if let Some(found) = find_sub(rest, "$$", 3) {
            return Some((found + 2, rest[2..found].to_string(), true));
        }
        return None;
    }
    // \[...\]
    if rest.starts_with("\\[") {
        if let Some(found) = find_sub(rest, "\\]", 3) {
            return Some((found + 2, rest[2..found].to_string(), true));
        }
        return None;
    }
    // \begin{env}...\end{env}
    if let Some(after_begin) = rest.strip_prefix("\\begin{") {
        if let Some(close) = after_begin.find('}') {
            let env = &after_begin[..close];
            if BEGIN_ENVS.contains(&env) {
                let body_start = 7 + close + 1;
                let end_marker = format!("\\end{{{env}}}");
                if let Some(found) = find_sub(rest, &end_marker, body_start + 1) {
                    return Some((
                        found + end_marker.len(),
                        rest[body_start..found].to_string(),
                        true,
                    ));
                }
            }
        }
        return None;
    }
    // \(...\)
    if rest.starts_with("\\(") {
        if let Some(found) = find_sub(rest, "\\)", 3) {
            return Some((found + 2, rest[2..found].to_string(), false));
        }
        return None;
    }
    // $...$（インライン）
    if rest.starts_with('$') {
        let chars: Vec<(usize, char)> = text.char_indices().collect();
        let char_pos = chars.iter().position(|(b, _)| *b == pos)?;
        // (?<![\\$]): 直前が \ でも $ でもない
        if char_pos > 0 {
            let prev = chars[char_pos - 1].1;
            if prev == '\\' || prev == '$' {
                return None;
            }
        }
        // (?![\s$]): 直後が空白でも $ でもない
        let next = chars.get(char_pos + 1)?;
        if next.1 == '$' || next.1.is_whitespace() {
            return None;
        }
        // 本体 [^$\n]+? の後に (?<![\s\\])$ (?![\d$])
        let mut j = char_pos + 1;
        while j < chars.len() {
            let c = chars[j].1;
            if c == '\n' {
                return None;
            }
            if c == '$' {
                if j == char_pos + 1 {
                    return None;
                }
                let before = chars[j - 1].1;
                if before.is_whitespace() || before == '\\' {
                    return None;
                }
                if let Some(after) = chars.get(j + 1) {
                    if after.1 == '$' || after.1.is_ascii_digit() {
                        return None;
                    }
                }
                let body_start = chars[char_pos + 1].0;
                let body_end = chars[j].0;
                let total_end = body_end + 1;
                return Some((
                    total_end - pos,
                    text[body_start..body_end].to_string(),
                    false,
                ));
            }
            j += 1;
        }
        return None;
    }
    None
}

fn scan_math(segment: &str, out: &mut Vec<Segment>) {
    let mut pos = 0;
    let mut text_start = 0;
    while pos < segment.len() {
        // 数式の開始候補は $ か \ の位置だけ
        let byte = segment.as_bytes()[pos];
        if byte == b'$' || byte == b'\\' {
            if let Some((len, body, display)) = math_match_at(segment, pos) {
                if pos > text_start {
                    out.push(Segment::Text(segment[text_start..pos].to_string()));
                }
                out.push(Segment::Formula {
                    body: body.trim().to_string(),
                    display,
                });
                pos += len;
                text_start = pos;
                continue;
            }
        }
        // UTF-8 の文字境界まで進める
        pos += segment[pos..]
            .chars()
            .next()
            .map(|c| c.len_utf8())
            .unwrap_or(1);
    }
    if segment.len() > text_start {
        out.push(Segment::Text(segment[text_start..].to_string()));
    }
}

/// 回答テキストをコード / 数式 / 通常テキストに分解する
/// （原本 `_process` の分解部。画像化と Unicode 変換の適用は呼び出し側）。
pub fn extract_formulas(answer: &str) -> Vec<Segment> {
    let mut out = Vec::new();
    let mut pos = 0;
    let mut text_start = 0;
    while pos < answer.len() {
        if answer.as_bytes()[pos] == b'`' {
            if let Some(len) = code_match_at(answer, pos) {
                if pos > text_start {
                    scan_math(&answer[text_start..pos], &mut out);
                }
                out.push(Segment::Code(answer[pos..pos + len].to_string()));
                pos += len;
                text_start = pos;
                continue;
            }
        }
        pos += answer[pos..]
            .chars()
            .next()
            .map(|c| c.len_utf8())
            .unwrap_or(1);
    }
    if answer.len() > text_start {
        scan_math(&answer[text_start..], &mut out);
    }
    out
}

// ---------------------------------------------------------------------
// mathtext 向け前処理（_prepare_rows）
// ---------------------------------------------------------------------

fn is_wide_char(c: char) -> bool {
    matches!(c, '\u{3000}'..='\u{9FFF}' | '\u{FF00}'..='\u{FFEF}' | '\u{AC00}'..='\u{D7AF}')
}

/// `\\name` の後に英字が続かない箇所を置換する（名前は英字の最大読み）。
fn sub_plain_commands(text: &str, names: &[&str], replacement: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 1..];
        let name_len = after
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .count();
        let name: String = after.chars().take(name_len).collect();
        if names.contains(&name.as_str()) {
            out.push_str(replacement);
            rest = &after[name.len()..];
        } else {
            out.push('\\');
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// `\\name{arg}`（入れ子なし）の一致箇所を順に処理する。
/// handler は arg を受けて置換文字列を返す。
fn sub_arg_commands(text: &str, names: &[&str], handler: &dyn Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        let after = &rest[idx + 1..];
        let name_len = after
            .chars()
            .take_while(|c| c.is_ascii_alphabetic())
            .count();
        let name: String = after.chars().take(name_len).collect();
        let tail = &after[name.len()..];
        if names.contains(&name.as_str()) && tail.starts_with('{') {
            if let Some(close) = tail[1..].find(['{', '}']) {
                if tail.as_bytes()[1 + close] == b'}' {
                    let arg = &tail[1..1 + close];
                    out.push_str(&rest[..idx]);
                    out.push_str(&handler(arg));
                    rest = &tail[1 + close + 1..];
                    continue;
                }
            }
        }
        out.push_str(&rest[..idx + 1]);
        rest = after;
    }
    out.push_str(rest);
    out
}

/// `\\(?:big|Big|bigg|Bigg)[lrm]?` 系（末尾の英字が続く場合は一致しない）。
fn sub_sized_commands(text: &str, names: &[&str], replacement: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        let after = &rest[idx + 1..];
        let mut consumed: Option<usize> = None;
        for name in names {
            if let Some(tail) = after.strip_prefix(name) {
                let mut tail = tail;
                if tail.starts_with(['l', 'r', 'm']) {
                    tail = &tail[1..];
                }
                let next_ok = tail
                    .chars()
                    .next()
                    .map(|c| !c.is_ascii_alphabetic())
                    .unwrap_or(true);
                if next_ok {
                    consumed = Some(after.len() - tail.len());
                    break;
                }
            }
        }
        if let Some(len) = consumed {
            out.push_str(&rest[..idx]);
            out.push_str(replacement);
            rest = &after[len..];
        } else {
            out.push_str(&rest[..idx + 1]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// 数式を mathtext で描ける形に整え、行に分割する。
pub fn prepare_rows(src: &str) -> Result<Vec<String>, String> {
    let mut s = src.trim().to_string();
    if s.chars().any(is_wide_char) {
        return Err("日本語など描画できない文字を含む".to_string());
    }
    if super::char_len(&s) > MAX_FORMULA_CHARS {
        return Err("式が長すぎる".to_string());
    }
    // _PREPARE_SUBS（原本の順序どおり）
    s = sub_plain_commands(
        &s,
        &[
            "displaystyle",
            "textstyle",
            "scriptstyle",
            "scriptscriptstyle",
            "limits",
            "nolimits",
            "nonumber",
            "notag",
        ],
        "",
    );
    s = sub_arg_commands(&s, &["label", "tag"], &|_| String::new());
    s = sub_sized_commands(&s, &["big", "Big", "bigg", "Bigg"], "");
    s = sub_plain_commands(&s, &["dfrac", "tfrac"], "\\frac");
    s = sub_plain_commands(&s, &["implies"], "\\Rightarrow");
    s = sub_plain_commands(&s, &["impliedby"], "\\Leftarrow");
    s = sub_plain_commands(&s, &["land"], "\\wedge");
    s = sub_plain_commands(&s, &["lor"], "\\vee");
    s = sub_plain_commands(&s, &["lvert", "rvert"], "|");
    s = sub_plain_commands(&s, &["coloneqq"], ":=");
    s = sub_plain_commands(&s, &["bm", "boldsymbol", "textbf"], "\\mathbf");
    s = sub_plain_commands(&s, &["textit"], "\\mathit");
    s = sub_operatorname(&s);
    s = sub_arg_commands(&s, &["pmod"], &|arg| {
        format!("\\ (\\mathrm{{mod}}\\ {arg})")
    });
    s = sub_plain_commands(&s, &["bmod"], "\\ \\mathrm{mod}\\ ");
    s = sub_arg_commands(&s, &["underline", "boxed", "cancel"], &|arg| {
        arg.to_string()
    });
    s = sub_under_over(&s);
    s = sub_arg_commands(&s, &["xrightarrow"], &|_| "\\rightarrow".to_string());
    s = sub_stackrel(&s);
    s = sub_plain_commands(&s, &["square"], "\\Box");
    // \text{...} の空白が mathtext で潰れないよう \  にする
    s = sub_arg_commands(&s, &["text"], &|arg| {
        format!("\\text{{{}}}", arg.replace(' ', "\\ "))
    });
    s = remove_begin_end(&s);
    s = s.replace('&', " ");
    // 行分割: \\\\ （+ 任意の [..]）
    let mut rows = Vec::new();
    let mut current = String::new();
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'\\' && i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
            rows.push(current.trim().to_string());
            current = String::new();
            i += 2;
            if i < bytes.len() && bytes[i] == b'[' {
                if let Some(close) = s[i..].find(']') {
                    i += close + 1;
                }
            }
            continue;
        }
        let c = s[i..].chars().next().unwrap();
        current.push(c);
        i += c.len_utf8();
    }
    rows.push(current.trim().to_string());
    let rows: Vec<String> = rows.into_iter().filter(|r| !r.is_empty()).collect();
    if rows.is_empty() {
        return Err("空の式".to_string());
    }
    if rows.len() > MAX_FORMULA_ROWS {
        return Err("行数が多すぎる".to_string());
    }
    Ok(rows)
}

/// `\\(?:operatorname\*?|textrm|mbox)(?![a-zA-Z])` → \mathrm
fn sub_operatorname(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        let after = &rest[idx + 1..];
        let mut consumed: Option<usize> = None;
        for name in ["operatorname", "textrm", "mbox"] {
            if let Some(tail) = after.strip_prefix(name) {
                let tail = tail.strip_prefix('*').unwrap_or(tail);
                let next_ok = tail
                    .chars()
                    .next()
                    .map(|c| !c.is_ascii_alphabetic())
                    .unwrap_or(true);
                if next_ok {
                    consumed = Some(after.len() - tail.len());
                    break;
                }
            }
        }
        if let Some(len) = consumed {
            out.push_str(&rest[..idx]);
            out.push_str("\\mathrm");
            rest = &after[len..];
        } else {
            out.push_str(&rest[..idx + 1]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// `\\(?:underbrace|overbrace)\{arg\}(?:[_^]\{arg2\})?` → arg
fn sub_under_over(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        let after = &rest[idx + 1..];
        let mut done = false;
        for name in ["underbrace", "overbrace"] {
            if let Some(tail) = after.strip_prefix(name) {
                if let Some(arg_end) = brace_arg_end(tail) {
                    let arg = &tail[1..arg_end];
                    let mut tail2 = &tail[arg_end + 1..];
                    // 任意の [_^]{...}
                    if tail2.starts_with(['_', '^']) && tail2[1..].starts_with('{') {
                        if let Some(end2) = brace_arg_end(&tail2[1..]) {
                            tail2 = &tail2[1 + end2 + 1..];
                        }
                    }
                    out.push_str(&rest[..idx]);
                    out.push_str(arg);
                    rest = tail2;
                    done = true;
                    break;
                }
            }
        }
        if !done {
            out.push_str(&rest[..idx + 1]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// `\\stackrel{a}{b}` → b
fn sub_stackrel(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        let after = &rest[idx + 1..];
        let mut done = false;
        if let Some(tail) = after.strip_prefix("stackrel") {
            if let Some(end1) = brace_arg_end(tail) {
                let tail2 = &tail[end1 + 1..];
                if let Some(end2) = brace_arg_end(tail2) {
                    out.push_str(&rest[..idx]);
                    out.push_str(&tail2[1..end2]);
                    rest = &tail2[end2 + 1..];
                    done = true;
                }
            }
        }
        if !done {
            out.push_str(&rest[..idx + 1]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

/// `{...}`（入れ子なし）の終端位置を返す。先頭が `{` でなければ None。
fn brace_arg_end(text: &str) -> Option<usize> {
    if !text.starts_with('{') {
        return None;
    }
    for (i, c) in text.char_indices().skip(1) {
        match c {
            '{' => return None,
            '}' => return Some(i),
            _ => {}
        }
    }
    None
}

/// \begin{env} / \end{env}（対象環境のみ）を取り除く。
fn remove_begin_end(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        let after = &rest[idx + 1..];
        let mut consumed: Option<usize> = None;
        for kind in ["begin", "end"] {
            if let Some(tail) = after.strip_prefix(kind) {
                if tail.starts_with('{') {
                    if let Some(end) = brace_arg_end(tail) {
                        let env = &tail[1..end];
                        if BEGIN_ENVS.contains(&env) {
                            consumed = Some(kind.len() + end + 1);
                            break;
                        }
                    }
                }
            }
        }
        if let Some(len) = consumed {
            out.push_str(&rest[..idx]);
            rest = &after[len..];
        } else {
            out.push_str(&rest[..idx + 1]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

// ---------------------------------------------------------------------
// 文中数式 → Unicode（to_unicode）
// ---------------------------------------------------------------------

const GREEK: &[(&str, &str)] = &[
    ("alpha", "α"),
    ("beta", "β"),
    ("gamma", "γ"),
    ("delta", "δ"),
    ("epsilon", "ϵ"),
    ("varepsilon", "ε"),
    ("zeta", "ζ"),
    ("eta", "η"),
    ("theta", "θ"),
    ("vartheta", "ϑ"),
    ("iota", "ι"),
    ("kappa", "κ"),
    ("lambda", "λ"),
    ("mu", "μ"),
    ("nu", "ν"),
    ("xi", "ξ"),
    ("pi", "π"),
    ("varpi", "ϖ"),
    ("rho", "ρ"),
    ("varrho", "ϱ"),
    ("sigma", "σ"),
    ("varsigma", "ς"),
    ("tau", "τ"),
    ("upsilon", "υ"),
    ("phi", "ϕ"),
    ("varphi", "φ"),
    ("chi", "χ"),
    ("psi", "ψ"),
    ("omega", "ω"),
    ("Gamma", "Γ"),
    ("Delta", "Δ"),
    ("Theta", "Θ"),
    ("Lambda", "Λ"),
    ("Xi", "Ξ"),
    ("Pi", "Π"),
    ("Sigma", "Σ"),
    ("Upsilon", "Υ"),
    ("Phi", "Φ"),
    ("Psi", "Ψ"),
    ("Omega", "Ω"),
];

const SYMBOLS: &[(&str, &str)] = &[
    ("times", "×"),
    ("cdot", "·"),
    ("div", "÷"),
    ("pm", "±"),
    ("mp", "∓"),
    ("leq", "≤"),
    ("le", "≤"),
    ("leqslant", "≤"),
    ("geq", "≥"),
    ("ge", "≥"),
    ("geqslant", "≥"),
    ("neq", "≠"),
    ("ne", "≠"),
    ("approx", "≈"),
    ("equiv", "≡"),
    ("sim", "∼"),
    ("simeq", "≃"),
    ("propto", "∝"),
    ("infty", "∞"),
    ("partial", "∂"),
    ("nabla", "∇"),
    ("in", "∈"),
    ("notin", "∉"),
    ("ni", "∋"),
    ("subset", "⊂"),
    ("subseteq", "⊆"),
    ("supset", "⊃"),
    ("supseteq", "⊇"),
    ("cup", "∪"),
    ("cap", "∩"),
    ("emptyset", "∅"),
    ("varnothing", "∅"),
    ("setminus", "∖"),
    ("forall", "∀"),
    ("exists", "∃"),
    ("neg", "¬"),
    ("lnot", "¬"),
    ("wedge", "∧"),
    ("land", "∧"),
    ("vee", "∨"),
    ("lor", "∨"),
    ("to", "→"),
    ("rightarrow", "→"),
    ("leftarrow", "←"),
    ("leftrightarrow", "↔"),
    ("Rightarrow", "⇒"),
    ("Leftarrow", "⇐"),
    ("Leftrightarrow", "⇔"),
    ("implies", "⇒"),
    ("iff", "⇔"),
    ("mapsto", "↦"),
    ("uparrow", "↑"),
    ("downarrow", "↓"),
    ("sum", "∑"),
    ("prod", "∏"),
    ("int", "∫"),
    ("oint", "∮"),
    ("ldots", "…"),
    ("dots", "…"),
    ("cdots", "⋯"),
    ("circ", "∘"),
    ("degree", "°"),
    ("angle", "∠"),
    ("perp", "⊥"),
    ("parallel", "∥"),
    ("hbar", "ℏ"),
    ("ell", "ℓ"),
    ("Re", "ℜ"),
    ("Im", "ℑ"),
    ("aleph", "ℵ"),
    ("therefore", "∴"),
    ("because", "∵"),
    ("ll", "≪"),
    ("gg", "≫"),
    ("star", "⋆"),
    ("ast", "∗"),
    ("dagger", "†"),
    ("prime", "′"),
    ("langle", "⟨"),
    ("rangle", "⟩"),
    ("lfloor", "⌊"),
    ("rfloor", "⌋"),
    ("lceil", "⌈"),
    ("rceil", "⌉"),
    ("mid", "∣"),
    ("oplus", "⊕"),
    ("otimes", "⊗"),
    ("triangle", "△"),
    ("square", "□"),
    ("quad", " "),
    ("qquad", "  "),
    ("lbrace", "{"),
    ("rbrace", "}"),
    ("vert", "|"),
    ("lvert", "|"),
    ("rvert", "|"),
    ("Vert", "‖"),
];

const FUNCS: &[&str] = &[
    "sin", "cos", "tan", "cot", "sec", "csc", "arcsin", "arccos", "arctan", "sinh", "cosh", "tanh",
    "log", "ln", "lg", "exp", "lim", "limsup", "liminf", "max", "min", "sup", "inf", "det", "gcd",
    "arg", "deg", "dim", "ker", "Pr", "mod",
];

const BLACKBOARD: [(char, &str); 7] = [
    ('R', "ℝ"),
    ('N', "ℕ"),
    ('Z', "ℤ"),
    ('Q', "ℚ"),
    ('C', "ℂ"),
    ('P', "ℙ"),
    ('H', "ℍ"),
];

const SUP_TABLE: &[(char, char)] = &[
    ('0', '⁰'),
    ('1', '¹'),
    ('2', '²'),
    ('3', '³'),
    ('4', '⁴'),
    ('5', '⁵'),
    ('6', '⁶'),
    ('7', '⁷'),
    ('8', '⁸'),
    ('9', '⁹'),
    ('+', '⁺'),
    ('-', '⁻'),
    ('=', '⁼'),
    ('(', '⁽'),
    (')', '⁾'),
    ('n', 'ⁿ'),
    ('i', 'ⁱ'),
];

const SUB_TABLE: &[(char, char)] = &[
    ('0', '₀'),
    ('1', '₁'),
    ('2', '₂'),
    ('3', '₃'),
    ('4', '₄'),
    ('5', '₅'),
    ('6', '₆'),
    ('7', '₇'),
    ('8', '₈'),
    ('9', '₉'),
    ('+', '₊'),
    ('-', '₋'),
    ('=', '₌'),
    ('(', '₍'),
    (')', '₎'),
    ('a', 'ₐ'),
    ('e', 'ₑ'),
    ('h', 'ₕ'),
    ('i', 'ᵢ'),
    ('j', 'ⱼ'),
    ('k', 'ₖ'),
    ('l', 'ₗ'),
    ('m', 'ₘ'),
    ('n', 'ₙ'),
    ('o', 'ₒ'),
    ('p', 'ₚ'),
    ('r', 'ᵣ'),
    ('s', 'ₛ'),
    ('t', 'ₜ'),
    ('u', 'ᵤ'),
    ('v', 'ᵥ'),
    ('x', 'ₓ'),
];

fn lookup(table: &'static [(&str, &str)], name: &str) -> Option<&'static str> {
    table.iter().find(|(k, _)| *k == name).map(|(_, v)| *v)
}

fn paren(text: &str) -> String {
    let text = text.trim();
    let simple = !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_alphanumeric() || c == '_' || c == '.' || c == '·');
    if simple {
        text.to_string()
    } else {
        format!("({text})")
    }
}

fn remove_left_right_dot(text: &str) -> String {
    // \\(?:left|right)\s*\. → ""
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        let after = &rest[idx + 1..];
        let mut consumed: Option<usize> = None;
        for name in ["left", "right"] {
            if let Some(tail) = after.strip_prefix(name) {
                let skipped: usize = tail
                    .chars()
                    .take_while(|c| c.is_whitespace())
                    .map(|c| c.len_utf8())
                    .sum();
                if tail[skipped..].starts_with('.') {
                    consumed = Some(name.len() + skipped + 1);
                    break;
                }
            }
        }
        if let Some(len) = consumed {
            out.push_str(&rest[..idx]);
            rest = &after[len..];
        } else {
            out.push_str(&rest[..idx + 1]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

fn command_replacement(name: &str) -> Option<String> {
    if let Some(v) = lookup(GREEK, name) {
        return Some(v.to_string());
    }
    if let Some(v) = lookup(SYMBOLS, name) {
        return Some(v.to_string());
    }
    if FUNCS.contains(&name) {
        return Some(name.to_string());
    }
    None
}

fn sub_commands_unicode(text: &str) -> String {
    // _CMD_RE: \\([a-zA-Z]+|[,;:! |])
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + 1..];
        let mut chars = after.chars();
        match chars.next() {
            Some(c) if c.is_ascii_alphabetic() => {
                let name_len = after
                    .chars()
                    .take_while(|c| c.is_ascii_alphabetic())
                    .map(|c| c.len_utf8())
                    .sum::<usize>();
                let name = &after[..name_len];
                match command_replacement(name) {
                    Some(replacement) => out.push_str(&replacement),
                    None => {
                        out.push('\\');
                        out.push_str(name);
                    }
                }
                rest = &after[name_len..];
            }
            Some(c) if matches!(c, ',' | ';' | ':' | '!' | ' ' | '|') => {
                match c {
                    '!' => {}
                    '|' => out.push('‖'),
                    _ => out.push(' '),
                }
                rest = &after[c.len_utf8()..];
            }
            _ => {
                out.push('\\');
                rest = after;
            }
        }
    }
    out.push_str(rest);
    out
}

fn script_convert(kind: char, body: &str) -> String {
    let mut body = body.trim();
    if body.starts_with('{') && body.ends_with('}') && body.len() >= 2 {
        body = &body[1..body.len() - 1];
    }
    let table: &[(char, char)] = if kind == '^' { SUP_TABLE } else { SUB_TABLE };
    if !body.is_empty() && body.chars().all(|c| table.iter().any(|(k, _)| *k == c)) {
        return body
            .chars()
            .map(|c| table.iter().find(|(k, _)| *k == c).unwrap().1)
            .collect();
    }
    if body.chars().count() == 1 {
        format!("{kind}{body}")
    } else {
        format!("{kind}({body})")
    }
}

fn sub_scripts(text: &str) -> String {
    // _SCRIPT_RE: ([\^_])(\{[^{}]*\}|[^\s{}])
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::new();
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        if c == '^' || c == '_' {
            if i + 1 < chars.len() && chars[i + 1] == '{' {
                // \{[^{}]*\} を探す
                let mut j = i + 2;
                let mut closed = None;
                while j < chars.len() {
                    if chars[j] == '}' {
                        closed = Some(j);
                        break;
                    }
                    if chars[j] == '{' {
                        break;
                    }
                    j += 1;
                }
                if let Some(j) = closed {
                    let body: String = chars[i + 1..=j].iter().collect();
                    out.push_str(&script_convert(c, &body));
                    i = j + 1;
                    continue;
                }
            } else if i + 1 < chars.len() {
                let next = chars[i + 1];
                if !next.is_whitespace() && next != '{' && next != '}' {
                    out.push_str(&script_convert(c, &next.to_string()));
                    i += 2;
                    continue;
                }
            }
        }
        out.push(c);
        i += 1;
    }
    out
}

/// 文中数式をUnicode文字列にする。変換しきれない場合は None。
pub fn to_unicode(src: &str) -> Option<String> {
    let mut s = src.trim().to_string();
    s = s
        .replace("\\{", "\u{0}L")
        .replace("\\}", "\u{0}R")
        .replace("\\$", "$")
        .replace("\\%", "%")
        .replace("\\&", "&");
    s = remove_left_right_dot(&s);
    s = sub_sized_commands(
        &s,
        &[
            "left",
            "right",
            "big",
            "Big",
            "bigg",
            "Bigg",
            "displaystyle",
            "textstyle",
        ],
        "",
    );
    s = sub_arg_commands(&s, &["mathbb"], &|arg| {
        arg.chars()
            .map(|c| {
                BLACKBOARD
                    .iter()
                    .find(|(k, _)| *k == c)
                    .map(|(_, v)| v.to_string())
                    .unwrap_or_else(|| c.to_string())
            })
            .collect()
    });
    for _ in 0..6 {
        let before = s.clone();
        s = sub_arg_commands(
            &s,
            &[
                "text",
                "mathrm",
                "mathbf",
                "mathit",
                "mathsf",
                "mathtt",
                "mathcal",
                "mathscr",
                "mathfrak",
                "operatorname",
                "boldsymbol",
                "bm",
            ],
            &|arg| arg.to_string(),
        );
        s = sub_arg_commands(&s, &["sqrt"], &|arg| format!("√{}", paren(arg)));
        s = sub_frac(&s);
        if s == before {
            break;
        }
    }
    s = sub_commands_unicode(&s);
    s = sub_scripts(&s);
    s = s.chars().filter(|c| *c != '{' && *c != '}').collect();
    s = s.replace("\u{0}L", "{").replace("\u{0}R", "}");
    if s.contains('\\') {
        return None;
    }
    // [ \t]{2,} → " "
    let mut collapsed = String::new();
    let mut run = 0;
    for c in s.chars() {
        if c == ' ' || c == '\t' {
            run += 1;
            if run == 1 {
                collapsed.push(' ');
            }
        } else {
            run = 0;
            collapsed.push(c);
        }
    }
    let trimmed = collapsed.trim();
    if trimmed.is_empty() {
        return None;
    }
    let mut escaped = String::new();
    for c in trimmed.chars() {
        if matches!(c, '*' | '_' | '~' | '|' | '`') {
            escaped.push('\\');
        }
        escaped.push(c);
    }
    Some(escaped)
}

/// `\\[dt]?frac{a}{b}` → paren(a)/paren(b)
fn sub_frac(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(idx) = rest.find('\\') {
        let after = &rest[idx + 1..];
        let mut done = false;
        for name in ["dfrac", "tfrac", "frac"] {
            if let Some(tail) = after.strip_prefix(name) {
                if let Some(end1) = brace_arg_end(tail) {
                    let tail2 = &tail[end1 + 1..];
                    if let Some(end2) = brace_arg_end(tail2) {
                        out.push_str(&rest[..idx]);
                        out.push_str(&format!(
                            "{}/{}",
                            paren(&tail[1..end1]),
                            paren(&tail2[1..end2])
                        ));
                        rest = &tail2[end2 + 1..];
                        done = true;
                        break;
                    }
                }
            }
        }
        if !done {
            out.push_str(&rest[..idx + 1]);
            rest = after;
        }
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extract_sample_matches_python() {
        // オラクル: latex_extract_sample
        let sample = "答えは $x^2$ です。\n$$\\int_0^1 x dx$$\n`$not_math$` と \\(y+1\\)";
        let segments = extract_formulas(sample);
        let formulas: Vec<(&str, bool)> = segments
            .iter()
            .filter_map(|s| match s {
                Segment::Formula { body, display } => Some((body.as_str(), *display)),
                _ => None,
            })
            .collect();
        assert_eq!(
            formulas,
            [("x^2", false), ("\\int_0^1 x dx", true), ("y+1", false)]
        );
        assert!(segments
            .iter()
            .any(|s| matches!(s, Segment::Code(c) if c == "`$not_math$`")));
    }

    #[test]
    fn extract_inline_dollar_conditions() {
        // 末尾が数字の $ は閉じない / 空白前は閉じない（原本の正規表現条件）
        assert!(extract_formulas("価格は $5 です")
            .iter()
            .all(|s| !matches!(s, Segment::Formula { .. })));
        let segments = extract_formulas("$a$ と $b$");
        let count = segments
            .iter()
            .filter(|s| matches!(s, Segment::Formula { .. }))
            .count();
        assert_eq!(count, 2);
        // コードブロック内は対象外
        let segments = extract_formulas("```\n$x$\n```");
        assert!(segments
            .iter()
            .all(|s| !matches!(s, Segment::Formula { .. })));
    }

    #[test]
    fn to_unicode_matches_python() {
        // オラクル: latex_to_unicode
        assert_eq!(to_unicode(r"\frac{1}{2}").as_deref(), Some("1/2"));
        assert_eq!(to_unicode(r"\sqrt{x}").as_deref(), Some("√x"));
        assert_eq!(to_unicode(r"\alpha + \beta").as_deref(), Some("α + β"));
        assert_eq!(to_unicode(r"x^2").as_deref(), Some("x²"));
        assert_eq!(to_unicode(r"x^{10}").as_deref(), Some("x¹⁰"));
        assert_eq!(to_unicode(r"\unknowncmd{1}"), None);
        assert_eq!(to_unicode(r"\mathbb{R}").as_deref(), Some("ℝ"));
        assert_eq!(to_unicode(r"\text{abc} + 1").as_deref(), Some("abc + 1"));
        assert_eq!(to_unicode("   "), None);
        assert_eq!(to_unicode(r"a*b").as_deref(), Some("a\\*b"));
        assert_eq!(to_unicode(r"x_1").as_deref(), Some("x₁"));
        assert_eq!(to_unicode(r"\frac{a+b}{2}").as_deref(), Some("(a+b)/2"));
    }

    #[test]
    fn prepare_rows_matches_python() {
        // オラクル: latex_prepare_rows
        assert_eq!(prepare_rows(r"\dfrac{1}{2}").unwrap(), [r"\frac{1}{2}"]);
        assert_eq!(prepare_rows("a \\\\ b").unwrap(), ["a", "b"]);
        assert_eq!(
            prepare_rows(r"\text{if x} > 0").unwrap(),
            [r"\text{if\ x} > 0"]
        );
        assert_eq!(
            prepare_rows(r"\begin{align} x &= 1 \\ y &= 2 \end{align}").unwrap(),
            ["x  = 1", "y  = 2"]
        );
        assert_eq!(prepare_rows(r"\boxed{42}").unwrap(), ["42"]);
        assert_eq!(prepare_rows(&"x".repeat(1501)).unwrap_err(), "式が長すぎる");
        assert_eq!(
            prepare_rows("日本語の式").unwrap_err(),
            "日本語など描画できない文字を含む"
        );
        assert_eq!(MAX_IMAGES, 8);
        assert_eq!(MAX_FORMULA_CHARS, 1500);
        assert_eq!(MAX_FORMULA_ROWS, 12);
    }
}
