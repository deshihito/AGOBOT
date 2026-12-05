//! 数式 PNG レンダラ（matplotlib mathtext の代替実装）。
//! 元: core/general/ai/ai_latex.py の _render_png / _compose_sync と、
//! core/general/ai/cog.py の送信部。
//!
//! Python 版は matplotlib の mathtext で数式を PNG 化する。Rust には
//! mathtext 相当が無いため、ab_glyph でグリフを組み版する自前の
//! サブセットレンダラで置き換える。対応する記法は \frac / \sqrt /
//! 上付き・下付き / ギリシャ文字 / 主な記号コマンド / \text 系 /
//! \overline 等で、未対応コマンドやグリフの無い文字は描画失敗として
//! 呼び出し側のフォールバック（```latex ブロック等）へ倒す。これは
//! mathtext が未対応記法で例外を出す挙動と同じ倒れ方になる。
//!
//! フォントは matplotlib の cm（Computer Modern）フォントセットと
//! 同系統の LyX フォントを第一候補にし、無ければ Noto Sans Math /
//! DejaVu Sans へグリフ単位でフォールバックする。フォントが一切
//! 無い環境では描画不可（matplotlib 未導入時と同じくフォール
//! バックのみになる）。
//!
//! 既知の差分:
//! - 組版エンジンが自前サブセットのため、matplotlib とピクセル単位
//!   では一致しない（字間・分数の寸法などに近似を含む）。
//! - \hat / \vec 等のアクセントは落として本体だけを描く。
//! - \left / \right の括弧は通常サイズで描く（自動伸縮しない）。

use std::io::Cursor;
use std::sync::OnceLock;

use ab_glyph::{Font as _, FontArc, GlyphId, PxScale, ScaleFont as _};
use image::{ImageFormat, Rgba, RgbaImage};

use crate::logic::general::ai::latex::{self, Segment};
use crate::logic::general::ai::trunc_chars;

/// 基準フォントサイズ（Python 版: FONT_SIZE=12pt を DPI=150 で描画）。
const BASE_PX: f32 = 12.0 * 150.0 / 72.0;
/// 画像の余白（Python 版: PAD_PX=14）。
const PAD_PX: f32 = 14.0;
/// 複数行の行間（Python 版: FONT_SIZE * DPI/72 * ROW_GAP_RATIO=0.4）。
const ROW_GAP_PX: f32 = BASE_PX * 0.4;
/// 前景色（Python 版: FG_COLOR=#111111）。
const FG: [u8; 3] = [17, 17, 17];
/// 背景色（Python 版: BG_COLOR=#ffffff）。
const BG: (u8, u8, u8) = (255, 255, 255);
/// 結合画像のラベル色（Python 版: #888888）。
const LABEL_INK: (u8, u8, u8) = (136, 136, 136);
/// 結合画像の区切り線色（Python 版: #dddddd）。
const SEPARATOR_INK: (u8, u8, u8) = (221, 221, 221);

// ---------------------------------------------------------------------
// フォント
// ---------------------------------------------------------------------

#[derive(Default)]
struct MathFonts {
    italic: Option<FontArc>,
    roman: Option<FontArc>,
    symbol: Option<FontArc>,
    ext: Option<FontArc>,
    math: Option<FontArc>,
    sans: Option<FontArc>,
    sans_bold: Option<FontArc>,
}

fn load_font(candidates: &[String]) -> Option<FontArc> {
    for path in candidates {
        if let Ok(bytes) = std::fs::read(path) {
            if let Ok(font) = FontArc::try_from_vec(bytes) {
                return Some(font);
            }
        }
    }
    None
}

fn font_dirs() -> Vec<String> {
    let mut dirs = Vec::new();
    if let Ok(dir) = std::env::var("AGOBOT_MATH_FONT_DIR") {
        dirs.push(dir);
    }
    for base in [
        "/usr/share/fonts/truetype/lyx",
        "/usr/share/fonts/truetype/noto",
        "/usr/share/fonts/truetype/dejavu",
        "/usr/share/fonts/truetype/liberation",
        "/usr/share/fonts",
    ] {
        dirs.push(base.to_string());
    }
    dirs
}

fn candidates(file_names: &[&str]) -> Vec<String> {
    let mut out = Vec::new();
    for dir in font_dirs() {
        for name in file_names {
            out.push(format!("{dir}/{name}"));
        }
    }
    out
}

fn math_fonts() -> Option<&'static MathFonts> {
    static FONTS: OnceLock<Option<MathFonts>> = OnceLock::new();
    FONTS
        .get_or_init(|| {
            let fonts = MathFonts {
                italic: load_font(&candidates(&["cmmi10.ttf"])),
                roman: load_font(&candidates(&["cmr10.ttf"])),
                symbol: load_font(&candidates(&["cmsy10.ttf"])),
                ext: load_font(&candidates(&["cmex10.ttf"])),
                math: load_font(&candidates(&["NotoSansMath-Regular.ttf"])),
                sans: load_font(&candidates(&[
                    "DejaVuSans.ttf",
                    "LiberationSans-Regular.ttf",
                ])),
                sans_bold: load_font(&candidates(&[
                    "DejaVuSans-Bold.ttf",
                    "LiberationSans-Bold.ttf",
                ])),
            };
            let any = fonts.italic.is_some()
                || fonts.roman.is_some()
                || fonts.math.is_some()
                || fonts.sans.is_some();
            any.then_some(fonts)
        })
        .as_ref()
}

/// 結合画像のラベル用フォント（Python 版: DejaVuSans 18px）。
fn label_font() -> Option<crate::shared::image::TextFont> {
    static FONT: OnceLock<Option<crate::shared::image::TextFont>> = OnceLock::new();
    FONT.get_or_init(|| {
        let paths = candidates(&["DejaVuSans.ttf", "LiberationSans-Regular.ttf"]);
        crate::shared::image::TextFont::load_first(
            &paths
                .iter()
                .map(|path| std::path::Path::new(path.as_str()))
                .collect::<Vec<_>>(),
        )
    })
    .clone()
}

/// グリフの種類（フォント選択の優先順を決める）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum GlyphKind {
    /// ラテン文字（イタリック体が既定）。
    Letter,
    /// 数字・演算子などの本文グリフ。
    Roman,
    /// 太字（\mathbf）。
    Bold,
    /// 記号（\sum 等のコマンド由来）。
    Symbol,
    /// ギリシャ文字。
    Greek,
}

fn pick_glyph(fonts: &MathFonts, ch: char, kind: GlyphKind) -> Option<(GlyphId, &FontArc)> {
    let order: [&Option<FontArc>; 5] = match kind {
        GlyphKind::Letter => [
            &fonts.italic,
            &fonts.math,
            &fonts.sans,
            &fonts.roman,
            &fonts.sans_bold,
        ],
        GlyphKind::Roman => [
            &fonts.roman,
            &fonts.sans,
            &fonts.math,
            &fonts.italic,
            &fonts.sans_bold,
        ],
        GlyphKind::Bold => [
            &fonts.sans_bold,
            &fonts.sans,
            &fonts.roman,
            &fonts.math,
            &fonts.italic,
        ],
        GlyphKind::Symbol => [
            &fonts.symbol,
            &fonts.ext,
            &fonts.math,
            &fonts.sans,
            &fonts.roman,
        ],
        GlyphKind::Greek => [
            &fonts.italic,
            &fonts.math,
            &fonts.sans,
            &fonts.roman,
            &fonts.sans_bold,
        ],
    };
    for font in order.into_iter().flatten() {
        let id = font.glyph_id(ch);
        if id.0 != 0 {
            return Some((id, font));
        }
    }
    None
}

// ---------------------------------------------------------------------
// パーサ（mathtext サブセット）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Style {
    Italic,
    Roman,
    Bold,
}

#[derive(Debug, Clone, PartialEq)]
enum Node {
    Glyph(char, GlyphKind),
    Text(String, Style),
    Frac(Box<Node>, Box<Node>),
    Sqrt(Option<Box<Node>>, Box<Node>),
    Scripts {
        base: Box<Node>,
        sup: Option<Box<Node>>,
        sub: Option<Box<Node>>,
    },
    Overline(Box<Node>),
    Space(f32),
    Seq(Vec<Node>),
}

struct Parser {
    chars: Vec<char>,
    pos: usize,
}

const GREEK: &[(&str, char)] = &[
    ("alpha", 'α'),
    ("beta", 'β'),
    ("gamma", 'γ'),
    ("delta", 'δ'),
    ("epsilon", 'ε'),
    ("varepsilon", 'ε'),
    ("zeta", 'ζ'),
    ("eta", 'η'),
    ("theta", 'θ'),
    ("vartheta", 'ϑ'),
    ("iota", 'ι'),
    ("kappa", 'κ'),
    ("lambda", 'λ'),
    ("mu", 'μ'),
    ("nu", 'ν'),
    ("xi", 'ξ'),
    ("pi", 'π'),
    ("varpi", 'ϖ'),
    ("rho", 'ρ'),
    ("varrho", 'ρ'),
    ("sigma", 'σ'),
    ("varsigma", 'ς'),
    ("tau", 'τ'),
    ("upsilon", 'υ'),
    ("phi", 'φ'),
    ("varphi", 'φ'),
    ("chi", 'χ'),
    ("psi", 'ψ'),
    ("omega", 'ω'),
    ("Gamma", 'Γ'),
    ("Delta", 'Δ'),
    ("Theta", 'Θ'),
    ("Lambda", 'Λ'),
    ("Xi", 'Ξ'),
    ("Pi", 'Π'),
    ("Sigma", 'Σ'),
    ("Upsilon", 'Υ'),
    ("Phi", 'Φ'),
    ("Psi", 'Ψ'),
    ("Omega", 'Ω'),
];

const SYMBOLS: &[(&str, char)] = &[
    ("infty", '∞'),
    ("partial", '∂'),
    ("nabla", '∇'),
    ("pm", '±'),
    ("mp", '∓'),
    ("times", '×'),
    ("div", '÷'),
    ("cdot", '·'),
    ("cdots", '⋯'),
    ("ldots", '…'),
    ("vdots", '⋮'),
    ("ddots", '⋱'),
    ("leq", '≤'),
    ("geq", '≥'),
    ("neq", '≠'),
    ("ne", '≠'),
    ("approx", '≈'),
    ("equiv", '≡'),
    ("propto", '∝'),
    ("in", '∈'),
    ("notin", '∉'),
    ("ni", '∋'),
    ("subset", '⊂'),
    ("supset", '⊃'),
    ("subseteq", '⊆'),
    ("supseteq", '⊇'),
    ("cup", '∪'),
    ("cap", '∩'),
    ("bigcup", '⋃'),
    ("bigcap", '⋂'),
    ("emptyset", '∅'),
    ("varnothing", '∅'),
    ("forall", '∀'),
    ("exists", '∃'),
    ("wedge", '∧'),
    ("vee", '∨'),
    ("neg", '¬'),
    ("lnot", '¬'),
    ("rightarrow", '→'),
    ("leftarrow", '←'),
    ("leftrightarrow", '↔'),
    ("Rightarrow", '⇒'),
    ("Leftarrow", '⇐'),
    ("Leftrightarrow", '⇔'),
    ("mapsto", '↦'),
    ("to", '→'),
    ("iff", '⇔'),
    ("uparrow", '↑'),
    ("downarrow", '↓'),
    ("sum", '∑'),
    ("prod", '∏'),
    ("int", '∫'),
    ("oint", '∮'),
    ("circ", '∘'),
    ("angle", '∠'),
    ("perp", '⊥'),
    ("parallel", '∥'),
    ("mid", '∣'),
    ("ell", 'ℓ'),
    ("prime", '′'),
    ("langle", '⟨'),
    ("rangle", '⟩'),
    ("lfloor", '⌊'),
    ("rfloor", '⌋'),
    ("lceil", '⌈'),
    ("rceil", '⌉'),
    ("oplus", '⊕'),
    ("otimes", '⊗'),
    ("odot", '⊙'),
    ("triangle", '△'),
    ("Box", '□'),
    ("square", '□'),
    ("hbar", 'ℏ'),
    ("aleph", 'ℵ'),
    ("therefore", '∴'),
    ("because", '∵'),
    ("ll", '≪'),
    ("gg", '≫'),
    ("sim", '∼'),
    ("simeq", '≃'),
    ("cong", '≅'),
    ("setminus", '∖'),
    ("Vert", '‖'),
    ("dagger", '†'),
    ("star", '⋆'),
    ("ast", '∗'),
    ("degree", '°'),
    ("Re", 'ℜ'),
    ("Im", 'ℑ'),
    ("wp", '℘'),
];

const FUNCTIONS: &[&str] = &[
    "sin", "cos", "tan", "log", "ln", "exp", "lim", "limsup", "liminf", "min", "max", "sup", "inf",
    "det", "gcd", "deg", "arg", "ker", "dim", "sinh", "cosh", "tanh", "coth", "sec", "csc",
    "arcsin", "arccos", "arctan", "cot", "lg",
];

fn blackboard(ch: char) -> char {
    match ch {
        'R' => 'ℝ',
        'N' => 'ℕ',
        'Z' => 'ℤ',
        'Q' => 'ℚ',
        'C' => 'ℂ',
        'P' => 'ℙ',
        'H' => 'ℍ',
        other => other,
    }
}

impl Parser {
    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<char> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn skip_spaces(&mut self) {
        while self.peek() == Some(' ') {
            self.pos += 1;
        }
    }

    /// 式全体をパースする。
    fn parse(&mut self) -> Result<Node, String> {
        let node = self.parse_seq(false)?;
        Ok(node)
    }

    /// `}` まで（in_group 時）または終端まで読む。
    fn parse_seq(&mut self, in_group: bool) -> Result<Node, String> {
        let mut nodes: Vec<Node> = Vec::new();
        loop {
            let Some(ch) = self.peek() else {
                if in_group {
                    return Err("} が閉じていない".to_string());
                }
                break;
            };
            match ch {
                '}' => {
                    if in_group {
                        break;
                    }
                    return Err("} が余分にある".to_string());
                }
                '{' => {
                    self.pos += 1;
                    let inner = self.parse_seq(true)?;
                    // parse_seq は '}' の手前で止まる。
                    if self.bump() != Some('}') {
                        return Err("} が閉じていない".to_string());
                    }
                    nodes.push(inner);
                }
                '^' | '_' => {
                    self.pos += 1;
                    let arg = self.parse_arg()?;
                    let base = nodes.pop().unwrap_or(Node::Seq(Vec::new()));
                    let merged = match base {
                        Node::Scripts { base, sup, sub } => {
                            let (sup, sub) = if ch == '^' {
                                (Some(Box::new(arg)), sub)
                            } else {
                                (sup, Some(Box::new(arg)))
                            };
                            Node::Scripts { base, sup, sub }
                        }
                        other => {
                            let (sup, sub) = if ch == '^' {
                                (Some(Box::new(arg)), None)
                            } else {
                                (None, Some(Box::new(arg)))
                            };
                            Node::Scripts {
                                base: Box::new(other),
                                sup,
                                sub,
                            }
                        }
                    };
                    nodes.push(merged);
                }
                '\\' => {
                    self.pos += 1;
                    let node = self.parse_command()?;
                    nodes.push(node);
                }
                ' ' => {
                    self.pos += 1;
                }
                '~' => {
                    self.pos += 1;
                    nodes.push(Node::Space(0.25));
                }
                _ => {
                    self.pos += 1;
                    nodes.push(char_node(ch));
                }
            }
        }
        Ok(Node::Seq(nodes))
    }

    /// 引数1つ（{...} グループ / コマンド1つ / 1文字）。
    fn parse_arg(&mut self) -> Result<Node, String> {
        self.skip_spaces();
        match self.peek() {
            Some('{') => {
                self.pos += 1;
                let inner = self.parse_seq(true)?;
                if self.bump() != Some('}') {
                    return Err("} が閉じていない".to_string());
                }
                Ok(inner)
            }
            Some('\\') => {
                self.pos += 1;
                self.parse_command()
            }
            Some(ch) => {
                self.pos += 1;
                Ok(char_node(ch))
            }
            None => Err("引数が無い".to_string()),
        }
    }

    /// 引数を文字列として読む（\text 系・\mathbb 用）。
    fn parse_arg_string(&mut self) -> Result<String, String> {
        self.skip_spaces();
        if self.peek() != Some('{') {
            return Err("引数は {...} が必要".to_string());
        }
        self.pos += 1;
        let mut depth = 1usize;
        let mut out = String::new();
        while let Some(ch) = self.bump() {
            match ch {
                '{' => {
                    depth += 1;
                    out.push(ch);
                }
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(out);
                    }
                    out.push(ch);
                }
                _ => out.push(ch),
            }
        }
        Err("} が閉じていない".to_string())
    }

    fn parse_command(&mut self) -> Result<Node, String> {
        let first = self.peek().ok_or("コマンドが途中で終わった")?;
        if !first.is_ascii_alphabetic() {
            // 1文字コマンド（\, \; \{ 等）。
            self.pos += 1;
            return match first {
                ',' => Ok(Node::Space(0.1667)),
                ':' => Ok(Node::Space(0.2222)),
                ';' => Ok(Node::Space(0.2778)),
                '!' => Ok(Node::Space(-0.1667)),
                ' ' => Ok(Node::Space(0.3)),
                '{' => Ok(Node::Glyph('{', GlyphKind::Roman)),
                '}' => Ok(Node::Glyph('}', GlyphKind::Roman)),
                '%' => Ok(Node::Glyph('%', GlyphKind::Roman)),
                '#' => Ok(Node::Glyph('#', GlyphKind::Roman)),
                '&' => Ok(Node::Glyph('&', GlyphKind::Roman)),
                '|' => Ok(Node::Glyph('‖', GlyphKind::Symbol)),
                _ => Err(format!("未対応コマンド: \\{first}")),
            };
        }
        let start = self.pos;
        while matches!(self.peek(), Some(c) if c.is_ascii_alphabetic()) {
            self.pos += 1;
        }
        let name: String = self.chars[start..self.pos].iter().collect();
        if let Some((_, ch)) = GREEK.iter().find(|(n, _)| *n == name) {
            return Ok(Node::Glyph(*ch, GlyphKind::Greek));
        }
        if let Some((_, ch)) = SYMBOLS.iter().find(|(n, _)| *n == name) {
            return Ok(Node::Glyph(*ch, GlyphKind::Symbol));
        }
        match name.as_str() {
            "frac" => {
                let num = self.parse_arg()?;
                let den = self.parse_arg()?;
                Ok(Node::Frac(Box::new(num), Box::new(den)))
            }
            "sqrt" => {
                self.skip_spaces();
                let index = if self.peek() == Some('[') {
                    self.pos += 1;
                    let mut text = String::new();
                    while let Some(ch) = self.bump() {
                        if ch == ']' {
                            break;
                        }
                        text.push(ch);
                    }
                    let mut parser = Parser {
                        chars: text.chars().collect(),
                        pos: 0,
                    };
                    Some(Box::new(parser.parse()?))
                } else {
                    None
                };
                let body = self.parse_arg()?;
                Ok(Node::Sqrt(index, Box::new(body)))
            }
            "text" | "mathrm" | "textrm" | "mbox" | "operatorname" => {
                let text = self.parse_arg_string()?;
                Ok(Node::Text(text, Style::Roman))
            }
            "mathbf" | "boldsymbol" => {
                let arg = self.parse_arg_string()?;
                Ok(Node::Text(arg, Style::Bold))
            }
            "mathit" | "textit" => {
                let arg = self.parse_arg_string()?;
                Ok(Node::Text(arg, Style::Italic))
            }
            "mathbb" => {
                let arg = self.parse_arg_string()?;
                let mapped: String = arg.chars().map(blackboard).collect();
                Ok(Node::Text(mapped, Style::Roman))
            }
            "mathcal" | "mathscr" | "mathfrak" | "mathsf" | "mathtt" => {
                // 専用フォントが無いためイタリック体で近似する。
                let arg = self.parse_arg_string()?;
                Ok(Node::Text(arg, Style::Italic))
            }
            "overline" => {
                let arg = self.parse_arg()?;
                Ok(Node::Overline(Box::new(arg)))
            }
            "hat" | "tilde" | "bar" | "vec" | "dot" | "ddot" | "widehat" | "widetilde"
            | "check" | "breve" | "acute" | "grave" | "mathring" => {
                // アクセントは落として本体だけを描く。
                self.parse_arg()
            }
            "left" | "right" => {
                // 括弧は通常サイズで描く（次の1文字/コマンドが本体）。
                self.skip_spaces();
                match self.peek() {
                    Some('.') => {
                        self.pos += 1;
                        Ok(Node::Seq(Vec::new()))
                    }
                    Some('\\') => {
                        self.pos += 1;
                        self.parse_command()
                    }
                    Some(ch) => {
                        self.pos += 1;
                        Ok(char_node(ch))
                    }
                    None => Err("left/right の対象が無い".to_string()),
                }
            }
            "begin" | "end" => Err("環境（begin/end）は未対応".to_string()),
            _ if FUNCTIONS.contains(&name.as_str()) => Ok(Node::Text(name, Style::Roman)),
            _ => Err(format!("未対応コマンド: \\{name}")),
        }
    }
}

/// 通常文字1つをノードにする（文字種でスタイルを決める）。
fn char_node(ch: char) -> Node {
    if ch.is_ascii_alphabetic() {
        Node::Glyph(ch, GlyphKind::Letter)
    } else if ch == '-' {
        Node::Glyph('−', GlyphKind::Roman)
    } else {
        Node::Glyph(ch, GlyphKind::Roman)
    }
}

// ---------------------------------------------------------------------
// レイアウト
// ---------------------------------------------------------------------

/// 描画コマンド（座標は式全体の左端・ベースライン基準、y は下向き正）。
#[derive(Debug, Clone, PartialEq)]
enum Draw {
    Glyph {
        ch: char,
        kind: GlyphKind,
        x: f32,
        baseline: f32,
        px: f32,
    },
    Rule {
        x: f32,
        top: f32,
        width: f32,
        height: f32,
    },
}

/// 組み版結果。width / ascent（ベースラインより上）/ descent（下）。
#[derive(Debug, Clone, Default)]
struct Layout {
    width: f32,
    ascent: f32,
    descent: f32,
    draws: Vec<Draw>,
}

impl Layout {
    /// (dx, dbaseline) だけずらして取り込む。
    fn absorb(&mut self, other: &Layout, dx: f32, dbaseline: f32) {
        for draw in &other.draws {
            self.draws.push(match *draw {
                Draw::Glyph {
                    ch,
                    kind,
                    x,
                    baseline,
                    px,
                } => Draw::Glyph {
                    ch,
                    kind,
                    x: x + dx,
                    baseline: baseline + dbaseline,
                    px,
                },
                Draw::Rule {
                    x,
                    top,
                    width,
                    height,
                } => Draw::Rule {
                    x: x + dx,
                    top: top + dbaseline,
                    width,
                    height,
                },
            });
        }
        self.ascent = self.ascent.max(other.ascent - dbaseline);
        self.descent = self.descent.max(other.descent + dbaseline);
    }
}

/// グリフ1つの寸法（幅・インクの上下）。
fn glyph_metrics(
    fonts: &MathFonts,
    ch: char,
    kind: GlyphKind,
    px: f32,
) -> Result<(f32, f32, f32), String> {
    let (id, font) =
        pick_glyph(fonts, ch, kind).ok_or_else(|| format!("グリフが無い文字: {ch}"))?;
    let scaled = font.as_scaled(PxScale::from(px));
    let advance = scaled.h_advance(id);
    // インクの広がりはアウトラインの境界で測る（ベースライン原点）。
    let glyph = id.with_scale(PxScale::from(px));
    match font.outline_glyph(glyph) {
        Some(outlined) => {
            let bounds = outlined.px_bounds();
            Ok((advance, (-bounds.min.y).max(0.0), bounds.max.y.max(0.0)))
        }
        None => Ok((advance, 0.0, 0.0)),
    }
}

fn text_run_layout(fonts: &MathFonts, text: &str, style: Style, px: f32) -> Result<Layout, String> {
    // \text 内の空白は prepare_rows で "\ " に化けているので戻す。
    let text = text
        .replace("\\ ", " ")
        .replace("\\{", "{")
        .replace("\\}", "}");
    let mut layout = Layout::default();
    let mut x = 0.0f32;
    for ch in text.chars() {
        if ch == ' ' {
            x += px * 0.3;
            continue;
        }
        let kind = match style {
            Style::Italic => GlyphKind::Letter,
            Style::Roman => GlyphKind::Roman,
            Style::Bold => GlyphKind::Bold,
        };
        let (advance, ascent, descent) = glyph_metrics(fonts, ch, kind, px)?;
        layout.draws.push(Draw::Glyph {
            ch,
            kind,
            x,
            baseline: 0.0,
            px,
        });
        x += advance;
        layout.ascent = layout.ascent.max(ascent);
        layout.descent = layout.descent.max(descent);
    }
    layout.width = x;
    Ok(layout)
}

fn layout_node(fonts: &MathFonts, node: &Node, px: f32, _depth: usize) -> Result<Layout, String> {
    match node {
        Node::Glyph(ch, kind) => {
            let (advance, ascent, descent) = glyph_metrics(fonts, *ch, *kind, px)?;
            Ok(Layout {
                width: advance,
                ascent,
                descent,
                draws: vec![Draw::Glyph {
                    ch: *ch,
                    kind: *kind,
                    x: 0.0,
                    baseline: 0.0,
                    px,
                }],
            })
        }
        Node::Text(text, style) => text_run_layout(fonts, text, *style, px),
        Node::Space(em) => Ok(Layout {
            width: em * px,
            ..Default::default()
        }),
        Node::Seq(nodes) => {
            let mut out = Layout::default();
            for node in nodes {
                let part = layout_node(fonts, node, px, _depth)?;
                let dx = out.width;
                out.absorb(&part, dx, 0.0);
                out.width = dx + part.width;
            }
            Ok(out)
        }
        Node::Frac(num, den) => {
            let child_px = (px * 0.7).max(6.0);
            let num_box = layout_node(fonts, num, child_px, _depth + 1)?;
            let den_box = layout_node(fonts, den, child_px, _depth + 1)?;
            let rule_t = (px * 0.045).max(1.0);
            let vpad = px * 0.14;
            let axis = -px * 0.22; // 分数線の中心（ベースライン基準）
            let width = num_box.width.max(den_box.width) + px * 0.24;
            let mut out = Layout {
                width,
                ..Default::default()
            };
            let num_base = axis - rule_t / 2.0 - vpad - num_box.descent;
            let den_base = axis + rule_t / 2.0 + vpad + den_box.ascent;
            out.absorb(&num_box, (width - num_box.width) / 2.0, num_base);
            out.absorb(&den_box, (width - den_box.width) / 2.0, den_base);
            out.draws.push(Draw::Rule {
                x: 0.0,
                top: axis - rule_t / 2.0,
                width,
                height: rule_t,
            });
            Ok(out)
        }
        Node::Sqrt(index, body) => {
            let body_box = layout_node(fonts, body, px, _depth)?;
            let rule_t = (px * 0.045).max(1.0);
            let sqrt_px = px * 1.25;
            let (sqrt_advance, sqrt_ascent, sqrt_descent) =
                glyph_metrics(fonts, '√', GlyphKind::Symbol, sqrt_px)?;
            let top_line = -(body_box.ascent + px * 0.12);
            let mut out = Layout::default();
            // 根号: 下端が本文の下端付近に来るようベースラインを下げる。
            let sqrt_base = (body_box.descent + px * 0.04) - sqrt_descent;
            out.draws.push(Draw::Glyph {
                ch: '√',
                kind: GlyphKind::Symbol,
                x: 0.0,
                baseline: sqrt_base,
                px: sqrt_px,
            });
            out.ascent = (sqrt_ascent - sqrt_base).max(-top_line + rule_t);
            out.descent = (sqrt_descent + sqrt_base).max(body_box.descent);
            out.absorb(&body_box, sqrt_advance + px * 0.04, 0.0);
            // 上線は根号の右肩から本文の右端まで。
            out.draws.push(Draw::Rule {
                x: sqrt_advance * 0.72,
                top: top_line - rule_t / 2.0,
                width: sqrt_advance + px * 0.04 + body_box.width - sqrt_advance * 0.72,
                height: rule_t,
            });
            if let Some(index) = index {
                let index_box = layout_node(fonts, index, (px * 0.6).max(6.0), _depth + 1)?;
                let index_base = top_line + index_box.ascent * 0.6;
                out.absorb(&index_box, px * 0.02, index_base);
            }
            out.width = sqrt_advance + px * 0.04 + body_box.width;
            Ok(out)
        }
        Node::Scripts { base, sup, sub } => {
            let base_box = layout_node(fonts, base, px, _depth)?;
            let script_px = (px * 0.7).max(6.0);
            let mut out = Layout::default();
            out.absorb(&base_box, 0.0, 0.0);
            let mut script_width = 0.0f32;
            if let Some(sup) = sup {
                let sup_box = layout_node(fonts, sup, script_px, _depth + 1)?;
                let shift_up = (base_box.ascent * 0.55 + sup_box.descent * 0.6).max(px * 0.30);
                out.absorb(&sup_box, base_box.width + px * 0.03, -shift_up);
                script_width = script_width.max(sup_box.width);
            }
            if let Some(sub) = sub {
                let sub_box = layout_node(fonts, sub, script_px, _depth + 1)?;
                let shift_down = (base_box.descent * 0.5 + sub_box.ascent * 0.5).max(px * 0.16);
                out.absorb(&sub_box, base_box.width + px * 0.03, shift_down);
                script_width = script_width.max(sub_box.width);
            }
            out.width = base_box.width + px * 0.03 + script_width;
            Ok(out)
        }
        Node::Overline(body) => {
            let body_box = layout_node(fonts, body, px, _depth)?;
            let rule_t = (px * 0.045).max(1.0);
            let gap = px * 0.10;
            let mut out = Layout::default();
            out.absorb(&body_box, 0.0, 0.0);
            out.draws.push(Draw::Rule {
                x: 0.0,
                top: -(body_box.ascent + gap) - rule_t,
                width: body_box.width,
                height: rule_t,
            });
            out.ascent = body_box.ascent + gap + rule_t;
            out.width = body_box.width;
            Ok(out)
        }
    }
}

// ---------------------------------------------------------------------
// ラスタライズ
// ---------------------------------------------------------------------

fn blend_pixel(img: &mut RgbaImage, x: i32, y: i32, coverage: f32) {
    if x < 0 || y < 0 || x >= img.width() as i32 || y >= img.height() as i32 {
        return;
    }
    let c = coverage.clamp(0.0, 1.0);
    if c <= 0.0 {
        return;
    }
    let pixel = img.get_pixel_mut(x as u32, y as u32);
    for (channel, fg) in FG.iter().enumerate() {
        let bg = pixel.0[channel] as f32;
        pixel.0[channel] = (bg * (1.0 - c) + *fg as f32 * c).round() as u8;
    }
}

fn paint_layout(img: &mut RgbaImage, fonts: &MathFonts, layout: &Layout, ox: f32, oy: f32) {
    for draw in &layout.draws {
        match *draw {
            Draw::Glyph {
                ch,
                kind,
                x,
                baseline,
                px,
            } => {
                let Some((id, font)) = pick_glyph(fonts, ch, kind) else {
                    continue;
                };
                let glyph = id.with_scale_and_position(
                    PxScale::from(px),
                    ab_glyph::point(ox + x, oy + baseline),
                );
                if let Some(outlined) = font.outline_glyph(glyph) {
                    let bounds = outlined.px_bounds();
                    let min_x = bounds.min.x as i32;
                    let min_y = bounds.min.y as i32;
                    outlined.draw(|dx, dy, coverage| {
                        blend_pixel(img, min_x + dx as i32, min_y + dy as i32, coverage);
                    });
                }
            }
            Draw::Rule {
                x,
                top,
                width,
                height,
            } => {
                let x0 = (ox + x).round() as i32;
                let y0 = (oy + top).round() as i32;
                let x1 = (ox + x + width).round() as i32;
                let y1 = (oy + top + height).round() as i32;
                for py in y0..y1.max(y0 + 1) {
                    for px in x0..x1.max(x0 + 1) {
                        blend_pixel(img, px, py, 1.0);
                    }
                }
            }
        }
    }
}

fn png_bytes(img: &RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    img.write_to(&mut Cursor::new(&mut out), ImageFormat::Png)
        .map_err(|error| error.to_string())?;
    Ok(out)
}

/// 数式1件を PNG にする（元: _render_png）。行は中央揃えで縦に積む。
pub fn render_formula(src: &str) -> Result<Vec<u8>, String> {
    let fonts = math_fonts().ok_or("数式フォントが無い")?;
    let rows_src = latex::prepare_rows(src)?;
    let mut rows = Vec::new();
    for row in &rows_src {
        let mut parser = Parser {
            chars: row.chars().collect(),
            pos: 0,
        };
        let node = parser.parse()?;
        rows.push(layout_node(fonts, &node, BASE_PX, 0)?);
    }
    if rows.is_empty() {
        return Err("空の式".to_string());
    }
    let max_width = rows.iter().map(|row| row.width).fold(0.0f32, f32::max);
    let total_height: f32 = rows.iter().map(|row| row.ascent + row.descent).sum::<f32>()
        + ROW_GAP_PX * (rows.len() - 1) as f32;
    let width = (max_width + PAD_PX * 2.0).ceil() as u32;
    let height = (total_height + PAD_PX * 2.0).ceil() as u32;
    let mut img = RgbaImage::from_pixel(width, height, Rgba([BG.0, BG.1, BG.2, 255]));
    let mut y = PAD_PX;
    for row in &rows {
        let x = PAD_PX + (max_width - row.width) / 2.0;
        paint_layout(&mut img, fonts, row, x, y + row.ascent);
        y += row.ascent + row.descent + ROW_GAP_PX;
    }
    png_bytes(&img)
}

// ---------------------------------------------------------------------
// process / compose（元: ai_latex.process / _compose_sync）
// ---------------------------------------------------------------------

/// 画像化された数式1件。
#[derive(Debug, Clone)]
pub struct MathImage {
    /// 通し番号（1始まり）。
    pub number: usize,
    /// 本文中マーカー（）。
    pub marker: String,
    /// PNG バイト列。
    pub data: Vec<u8>,
    /// 代替テキスト（式の原文、最大1000字）。
    pub alt: String,
}

/// process の結果（変換後テキストと数式画像）。
#[derive(Debug, Default)]
pub struct LatexOutcome {
    pub text: String,
    pub images: Vec<MathImage>,
}

fn collapse_blank_lines(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut blank_run = 0usize;
    for ch in text.chars() {
        if ch == '\n' {
            blank_run += 1;
            if blank_run <= 2 {
                out.push(ch);
            }
        } else {
            blank_run = 0;
            out.push(ch);
        }
    }
    out
}

fn process_impl(answer: &str, render_enabled: bool) -> LatexOutcome {
    let mut out = String::new();
    let mut images: Vec<MathImage> = Vec::new();
    for segment in latex::extract_formulas(answer) {
        match segment {
            Segment::Text(text) | Segment::Code(text) => out.push_str(&text),
            Segment::Formula { body, display } => {
                let src = body.trim();
                if src.is_empty() {
                    continue;
                }
                if !display {
                    if let Some(converted) = latex::to_unicode(src) {
                        out.push_str(&converted);
                        continue;
                    }
                }
                let mut rendered = false;
                if render_enabled && images.len() < latex::MAX_IMAGES {
                    if let Ok(data) = render_formula(src) {
                        let number = images.len() + 1;
                        let marker = format!("【数式 {number}】");
                        images.push(MathImage {
                            number,
                            marker: marker.clone(),
                            data,
                            alt: trunc_chars(src, 1000),
                        });
                        if display {
                            out.push_str(&format!("\n**{marker}**\n"));
                        } else {
                            out.push_str(&format!("**{marker}**"));
                        }
                        rendered = true;
                    }
                }
                if !rendered {
                    if display {
                        out.push_str(&format!("\n```latex\n{src}\n```\n"));
                    } else {
                        out.push_str(&format!("`{src}`"));
                    }
                }
            }
        }
    }
    LatexOutcome {
        text: collapse_blank_lines(&out),
        images,
    }
}

/// 回答テキスト中の数式を処理する（元: ai_latex.process）。
/// 描画に失敗した数式はフォールバック表現になる。
pub fn process_latex(answer: &str) -> LatexOutcome {
    process_impl(answer, true)
}

/// 描画しない版（matplotlib 未導入環境の Python 版相当）。
pub fn process_latex_no_render(answer: &str) -> LatexOutcome {
    process_impl(answer, false)
}

/// 数式画像を1枚に結合する（元: _compose_sync）。失敗時は None
/// （Python 版は例外時に None を返し、添付なしで送信される）。
pub fn compose(images: &[MathImage]) -> Option<(Vec<u8>, String)> {
    if images.is_empty() {
        return None;
    }
    if images.len() == 1 {
        return Some((images[0].data.clone(), images[0].alt.clone()));
    }
    let font = label_font()?;
    let mut rows = Vec::new();
    for image in images {
        let decoded = image::load_from_memory(&image.data).ok()?.to_rgba8();
        rows.push(decoded);
    }
    let labels: Vec<String> = images
        .iter()
        .map(|image| format!("({})", image.number))
        .collect();
    let label_w = labels
        .iter()
        .map(|label| font.text_width(label, 18.0))
        .fold(0.0f32, f32::max) as u32
        + 16;
    let width = label_w + rows.iter().map(|row| row.width()).max().unwrap_or(0);
    let height = rows.iter().map(|row| row.height()).sum::<u32>() + (rows.len() as u32 - 1);
    let mut canvas = RgbaImage::from_pixel(width, height, Rgba([BG.0, BG.1, BG.2, 255]));
    let mut y = 0u32;
    for (index, (row, label)) in rows.iter().zip(labels.iter()).enumerate() {
        let x = label_w + (width - label_w - row.width()) / 2;
        image::imageops::overlay(&mut canvas, row, x as i64, y as i64);
        let label_height = font.line_height(18.0);
        let label_y = (y as f32 + row.height() as f32 / 2.0 - label_height / 2.0).round() as i32;
        crate::shared::image::draw_text(
            &mut canvas,
            8,
            label_y,
            label,
            &font,
            18.0,
            Rgba([LABEL_INK.0, LABEL_INK.1, LABEL_INK.2, 255]),
        );
        y += row.height();
        if index < rows.len() - 1 {
            for px in 0..width {
                canvas.put_pixel(
                    px,
                    y,
                    Rgba([SEPARATOR_INK.0, SEPARATOR_INK.1, SEPARATOR_INK.2, 255]),
                );
            }
            y += 1;
        }
    }
    let alt = images
        .iter()
        .map(|image| format!("({}) {}", image.number, image.alt))
        .collect::<Vec<_>>()
        .join("\n");
    let alt = trunc_chars(&alt, 1000);
    png_bytes(&canvas).ok().map(|data| (data, alt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parser_builds_frac_and_scripts() {
        let mut parser = Parser {
            chars: "\\frac{1}{2}+x^2".chars().collect(),
            pos: 0,
        };
        let node = parser.parse().expect("parse should succeed");
        let Node::Seq(nodes) = node else {
            panic!("expected seq");
        };
        assert!(matches!(nodes[0], Node::Frac(..)));
        assert!(matches!(nodes[2], Node::Scripts { .. }));
    }

    #[test]
    fn parser_rejects_unknown_command() {
        let mut parser = Parser {
            chars: "\\pmatrix{a}".chars().collect(),
            pos: 0,
        };
        assert!(parser.parse().is_err());
    }

    #[test]
    fn render_formula_produces_png_when_fonts_exist() {
        if math_fonts().is_none() {
            return; // フォントの無い環境ではフォールバックが正。
        }
        let data = render_formula("\\frac{1}{2} + \\sqrt{x^2 + 1}").expect("render");
        assert_eq!(&data[..8], b"\x89PNG\r\n\x1a\n");
        let img = image::load_from_memory(&data).expect("decode");
        assert!(img.width() > 30 && img.height() > 20);
        // 白背景にインクがあること。
        let rgba = img.to_rgba8();
        let dark = rgba.pixels().filter(|p| p.0[0] < 100).count();
        assert!(dark > 50, "dark pixels: {dark}");
    }

    #[test]
    fn process_with_render_marks_images() {
        if math_fonts().is_none() {
            return;
        }
        let outcome = process_latex("答えは $$x = \\frac{-b}{2a}$$ です");
        assert_eq!(outcome.images.len(), 1);
        assert!(outcome.text.contains("**【数式 1】**"), "{}", outcome.text);
        let composed = compose(&outcome.images).expect("compose");
        assert_eq!(&composed.0[..8], b"\x89PNG\r\n\x1a\n");
    }

    #[test]
    fn process_no_render_matches_fallback() {
        let outcome = process_latex_no_render("$$\\frac{1}{2}$$");
        assert!(outcome.images.is_empty());
        assert!(outcome.text.contains("```latex"), "{}", outcome.text);
        assert!(!outcome.text.is_empty());
    }

    #[test]
    fn glyph_metrics_are_sane() {
        let Some(fonts) = math_fonts() else {
            return;
        };
        let (advance, ascent, descent) =
            glyph_metrics(fonts, 'A', GlyphKind::Roman, 100.0).expect("metrics");
        assert!(advance > 40.0 && advance < 90.0, "advance={advance}");
        assert!(ascent > 50.0, "ascent={ascent}");
        assert!(descent < 10.0, "descent={descent}");
    }
}
