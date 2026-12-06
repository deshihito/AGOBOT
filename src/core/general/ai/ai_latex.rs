//! AI回答に含まれるLaTeX数式をDiscordで読める形に変換する。
//!
//! Discordは数式を描画できないため、次のように処理する。
//!
//! * ``$$...$$`` / ``\[...\]`` / ``\begin{align}...`` などの独立数式
//!     → matplotlib(mathtext)でPNG画像にし、本文には ``【数式 n】`` を置く。
//!       複数ある場合は ``compose()`` で縦に並べた1枚の画像にまとめ、embedの画像として使う
//! * ``$...$`` / ``\(...\)`` などの文中数式
//!     → Unicode文字（α, x², √2 など）に置き換える。変換できない場合は画像にする
//! * 描画できない式（行列・日本語入り・未対応コマンドなど）
//!     → ```latex コードブロックとして原文のまま表示する
//!
//! コードブロック・インラインコードの中身は一切変換しない。
//! 依存: matplotlib（無い場合は画像化せずコードブロック表示にフォールバック）。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:16:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:18:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:19:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:20:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:22:0)

// UNIMPLEMENTED: import dataclasses (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:23:0)

const MAX_IMAGES: i64 = 8;

const MAX_FORMULA_CHARS: i64 = 1500;

const MAX_FORMULA_ROWS: i64 = 12;

const FONT_SIZE: i64 = 12;

const DPI: i64 = 150;

const PAD_PX: i64 = 14;

const ROW_GAP_RATIO: f64 = 0.4;

const FG_COLOR: &str = "#111111";

const BG_COLOR: &str = "#ffffff";

const SYSTEM_HINT: &str = "数式はLaTeX記法で書いてください。独立した数式は $$...$$、文中の数式は $...$ を使います。数式の中に日本語は入れず、\\frac, \\sqrt, \\sum, \\int, 上付き・下付き、ギリシャ文字などの基本的なコマンドだけを使い、\\begin{pmatrix} や \\begin{cases} などの環境は避けてください。複数行になる式は行ごとに別々の $$...$$ に分けてください。ドル記号そのものは \\$ と書いてください。";

// UNIMPLEMENTED: class LatexRenderError: inheritance from Exception is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:46:0)

struct MathImage {
}

impl MathImage {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:52:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:53:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:54:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:55:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:56:4)
}

struct LatexResult {
}

impl LatexResult {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:61:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:62:4)
}

struct _Formula {
}

impl _Formula {
    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:80:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:81:4)

    // UNIMPLEMENTED: class-level statements other than methods are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:82:4)
}

fn _prepare_rows(src: String) -> Vec<String> {
    let mut s = src.trim().to_string();
    if _WIDE_CHAR_RE.search(s) {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:115:8)
        panic!("raise");
    }
    if (s.len() as i64) > MAX_FORMULA_CHARS {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:117:8)
        panic!("raise");
    }
    for (pattern, repl) in _PREPARE_SUBS {
        s = pattern.sub(repl, s);
    }
    s = _TEXT_RE.sub(|m| format!("{}{}", "\\text{", m.group(1).replace(" ", "\\ ")) + "}", s);
    s = re::sub("\\\\begin\\{(?:align|aligned|gather|equation|eqnarray)\\*?\\}|\\\\end\\{(?:align|aligned|gather|equation|eqnarray)\\*?\\}", "", s);
    s = s.replace("&", " ");
    let mut rows = _ROW_SPLIT_RE.split(s).iter().map(|r| *r.strip()).collect();
    rows = rows.iter().filter(|r| **r).map(|r| *r).collect();
    if !rows {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:127:8)
        panic!("raise");
    }
    if (rows.len() as i64) > MAX_FORMULA_ROWS {
        // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:129:8)
        panic!("raise");
    }
    rows
}

fn _render_png(src: String) -> Vec<u8> {
    let mut rows = _prepare_rows(src);
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:139:4)
    // UNIMPLEMENTED: import matplotlib (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:140:8)
    // UNIMPLEMENTED: import matplotlib.backends.backend_agg (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:141:8)
    // UNIMPLEMENTED: import matplotlib.figure (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:142:8)
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:146:4)
    _RENDER_LOCK;
    mpl.rc_context(HashMap::from([("mathtext.fontset", "cm")]));
    let mut fig = Figure();
    let mut canvas = FigureCanvasAgg(fig);
    let mut renderer = canvas.get_renderer();
    let mut texts = vec![];
    let mut sizes = vec![];
    for row in rows {
        let mut t = fig.text(0, 0, format!("${}$", row));
        let mut bb = t.get_window_extent(renderer);
        texts.push(t);
        sizes.push((bb.width, bb.height));
    }
    let mut gap = (FONT_SIZE * DPI / 72 as f64) * ROW_GAP_RATIO;
    let mut width = max(sizes.iter().map(|(w, _)| w).collect()) + PAD_PX * 2;
    let mut height = sizes.iter().map(|(_, h)| h).sum::<i64>() + gap * (sizes.len() as i64) - 1 + PAD_PX * 2;
    fig.set_size_inches(width / DPI, height / DPI);
    let mut y = height - PAD_PX;
    for (t, (w, h)) in zip(texts, sizes) {
        y -= h;
        t.set_position((width - w / 2 / width, y / height));
        y -= gap;
    }
    let mut buf = io::BytesIO();
    fig.savefig(buf);
    return buf.getvalue();
}

const _GREEK: &[(&str, &str)] = &[("alpha", "α"), ("beta", "β"), ("gamma", "γ"), ("delta", "δ"), ("epsilon", "ϵ"), ("varepsilon", "ε"), ("zeta", "ζ"), ("eta", "η"), ("theta", "θ"), ("vartheta", "ϑ"), ("iota", "ι"), ("kappa", "κ"), ("lambda", "λ"), ("mu", "μ"), ("nu", "ν"), ("xi", "ξ"), ("pi", "π"), ("varpi", "ϖ"), ("rho", "ρ"), ("varrho", "ϱ"), ("sigma", "σ"), ("varsigma", "ς"), ("tau", "τ"), ("upsilon", "υ"), ("phi", "ϕ"), ("varphi", "φ"), ("chi", "χ"), ("psi", "ψ"), ("omega", "ω"), ("Gamma", "Γ"), ("Delta", "Δ"), ("Theta", "Θ"), ("Lambda", "Λ"), ("Xi", "Ξ"), ("Pi", "Π"), ("Sigma", "Σ"), ("Upsilon", "Υ"), ("Phi", "Φ"), ("Psi", "Ψ"), ("Omega", "Ω")];

const _SYMBOLS: &[(&str, &str)] = &[("times", "×"), ("cdot", "·"), ("div", "÷"), ("pm", "±"), ("mp", "∓"), ("leq", "≤"), ("le", "≤"), ("leqslant", "≤"), ("geq", "≥"), ("ge", "≥"), ("geqslant", "≥"), ("neq", "≠"), ("ne", "≠"), ("approx", "≈"), ("equiv", "≡"), ("sim", "∼"), ("simeq", "≃"), ("propto", "∝"), ("infty", "∞"), ("partial", "∂"), ("nabla", "∇"), ("in", "∈"), ("notin", "∉"), ("ni", "∋"), ("subset", "⊂"), ("subseteq", "⊆"), ("supset", "⊃"), ("supseteq", "⊇"), ("cup", "∪"), ("cap", "∩"), ("emptyset", "∅"), ("varnothing", "∅"), ("setminus", "∖"), ("forall", "∀"), ("exists", "∃"), ("neg", "¬"), ("lnot", "¬"), ("wedge", "∧"), ("land", "∧"), ("vee", "∨"), ("lor", "∨"), ("to", "→"), ("rightarrow", "→"), ("leftarrow", "←"), ("leftrightarrow", "↔"), ("Rightarrow", "⇒"), ("Leftarrow", "⇐"), ("Leftrightarrow", "⇔"), ("implies", "⇒"), ("iff", "⇔"), ("mapsto", "↦"), ("uparrow", "↑"), ("downarrow", "↓"), ("sum", "∑"), ("prod", "∏"), ("int", "∫"), ("oint", "∮"), ("ldots", "…"), ("dots", "…"), ("cdots", "⋯"), ("circ", "∘"), ("degree", "°"), ("angle", "∠"), ("perp", "⊥"), ("parallel", "∥"), ("hbar", "ℏ"), ("ell", "ℓ"), ("Re", "ℜ"), ("Im", "ℑ"), ("aleph", "ℵ"), ("therefore", "∴"), ("because", "∵"), ("ll", "≪"), ("gg", "≫"), ("star", "⋆"), ("ast", "∗"), ("dagger", "†"), ("prime", "′"), ("langle", "⟨"), ("rangle", "⟩"), ("lfloor", "⌊"), ("rfloor", "⌋"), ("lceil", "⌈"), ("rceil", "⌉"), ("mid", "∣"), ("oplus", "⊕"), ("otimes", "⊗"), ("triangle", "△"), ("square", "□"), ("quad", " "), ("qquad", "  "), ("lbrace", "{"), ("rbrace", "}"), ("vert", "|"), ("lvert", "|"), ("rvert", "|"), ("Vert", "‖")];

const _BLACKBOARD: &[(&str, &str)] = &[("R", "ℝ"), ("N", "ℕ"), ("Z", "ℤ"), ("Q", "ℚ"), ("C", "ℂ"), ("P", "ℙ"), ("H", "ℍ")];

fn _paren(text: String) -> String {
    text = text.trim().to_string();
    if re::fullmatch("[\\w.·]+", text) { text } else { format!("({})", text) }
}

fn _script(kind: String, body: String) -> String {
    body = body.trim().to_string();
    if body.starts_with("{") && body.ends_with("}") {
        body = body[unimplemented!()];
    }
    let mut table = if kind == "^" { _SUP } else { _SUB };
    if body && body.iter().all(|ch| table.contains(&*ch)) {
        return body.iter().map(|ch| table[(*ch) as usize]).collect().join("");
    }
    if (body.len() as i64) == 1 { format!("{}{}", kind, body) } else { format!("{}({})", kind, body) }
}

// UNIMPLEMENTED: function _command: parameter `match` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:237:0)

fn to_unicode(src: String) -> Option<String> {
    "文中数式をUnicode文字列にする。変換しきれない場合は None。";
    let mut s = src.trim().to_string();
    s = s.replace("\\{", "\u0000L").replace("\\}", "\u0000R").replace("\\$", "$").replace("\\%", "%").replace("\\&", "&");
    s = re::sub("\\\\(?:left|right)\\s*\\.", "", s);
    s = re::sub("\\\\(?:left|right|big|Big|bigg|Bigg|displaystyle|textstyle)[lrm]?(?![a-zA-Z])", "", s);
    s = _BB_RE.sub(|m| m.group(1).iter().map(|c| _BLACKBOARD.iter().find(|(k, _)| *k == *c).map(|(_, v)| *v).unwrap_or(*c)).collect().join(""), s);
    for _ in 0..6 {
        let mut before = s;
        s = _WRAP_RE.sub("\\1", s);
        s = _SQRT_RE.sub(|m| format!("{}{}", "√", _paren(m.group(1))), s);
        s = _FRAC_RE.sub(|m| format!("{}/{}", _paren(m.group(1)), _paren(m.group(2))), s);
        if s == before {
            break;
        }
    }
    s = _CMD_RE.sub(_command, s);
    s = _SCRIPT_RE.sub(|m| _script(m.group(1), m.group(2)), s);
    s = s.replace("{", "").replace("}", "");
    s = s.replace("\u0000L", "{").replace("\u0000R", "}");
    if s.contains("\\") {
        return None;
    }
    s = re::sub("[ \\t]{2,}", " ", s).strip();
    Some(if s { re::sub("([*_~|`])", "\\\\\\1", s) } else { () })
}

fn _compose_sync(images: Vec<MathImage>) -> (Vec<u8>, String) {
    if (images.len() as i64) == 1 {
        return (images[0].data, images[0].alt);
    }
    // UNIMPLEMENTED: import matplotlib (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:345:4)
    // UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:346:4)
    let mut font_path = format!("{}{}", mpl.get_data_path(), "/fonts/ttf/DejaVuSans.ttf");
    let mut font = ImageFont.truetype(font_path, 18);
    let mut rows = images.iter().map(|img| Image.open(io::BytesIO((*img).data)).convert("RGB")).collect();
    let mut labels = images.iter().map(|img| format!("({})", (*img).number)).collect();
    let mut label_w = (max(labels.iter().map(|t| font.getlength(*t)).collect()) as i64) + 16;
    let mut width = label_w + max(rows.iter().map(|r| (*r).width).collect());
    let mut height = rows.iter().map(|r| (*r).height).sum::<i64>() + (rows.len() as i64) - 1;
    let mut canvas = Image.new("RGB", (width, height), BG_COLOR);
    let mut draw = ImageDraw.Draw(canvas);
    let mut y = 0;
    for (i, (row, label)) in enumerate(zip(rows, labels)) {
        canvas.paste(row, (label_w + width - label_w - row.width / 2, y));
        draw.text((8, y + row.height / 2), label);
        y += row.height;
        if i < (rows.len() as i64) - 1 {
            draw.line(vec![(0, y), (width, y)]);
            y += 1;
        }
    }
    let mut buf = io::BytesIO();
    canvas.save(buf);
    let mut alt = images.iter().map(|img| format!("({}) {}", (*img).number, (*img).alt)).collect().join("\n");
    (buf.getvalue(), alt[unimplemented!()])
}

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut _CODE_RE = re::compile("(```.*?```|`[^`\\n]+`)", re.DOTALL);
    let mut _MATH_RE = re::compile("\\$\\$(?P<d1>.+?)\\$\\$|\\\\\\[(?P<d2>.+?)\\\\\\]|\\\\begin\\{(?P<env>align\\*?|aligned\\*?|equation\\*?|gather\\*?|eqnarray\\*?)\\}(?P<d3>.+?)\\\\end\\{(?P=env)\\}|\\\\\\((?P<i1>.+?)\\\\\\)|(?<![\\\\$])\\$(?![\\s$])(?P<i2>[^$\\n]+?)(?<![\\s\\\\])\\$(?![\\d$])", re.DOTALL);
    let mut _WIDE_CHAR_RE = re::compile("[\\u3000-\\u9fff\\uff00-\\uffef\\uac00-\\ud7af]");
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:86:0)
    let mut _TEXT_RE = re::compile("\\\\text\\{([^{}]*)\\}");
    let mut _ROW_SPLIT_RE = re::compile("\\\\\\\\(?:\\[[^\\]]*\\])?");
    let mut _RENDER_LOCK = threading::Lock();
    let mut _FUNCS = unimplemented!();
    let mut _SUP = dict(zip("0123456789+-=()ni", "⁰¹²³⁴⁵⁶⁷⁸⁹⁺⁻⁼⁽⁾ⁿⁱ"));
    let mut _SUB = dict(zip("0123456789+-=()aehijklmnoprstuvx", "₀₁₂₃₄₅₆₇₈₉₊₋₌₍₎ₐₑₕᵢⱼₖₗₘₙₒₚᵣₛₜᵤᵥₓ"));
    let mut _WRAP_RE = re::compile("\\\\(?:text|mathrm|mathbf|mathit|mathsf|mathtt|mathcal|mathscr|mathfrak|operatorname|boldsymbol|bm)\\{([^{}]*)\\}");
    let mut _BB_RE = re::compile("\\\\mathbb\\{([^{}]*)\\}");
    let mut _FRAC_RE = re::compile("\\\\[dt]?frac\\{([^{}]*)\\}\\{([^{}]*)\\}");
    let mut _SQRT_RE = re::compile("\\\\sqrt\\{([^{}]*)\\}");
    let mut _CMD_RE = re::compile("\\\\([a-zA-Z]+|[,;:! |])");
    let mut _SCRIPT_RE = re::compile("([\\^_])(\\{[^{}]*\\}|[^\\s{}])");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:277:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:286:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:319:0)
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/ai/ai_latex.py:371:0)
}
