//! UNO の盤面と手札を PIL で描く純関数群。
//!
//! 方針は core/game/hub/board_image.py と同じ（テキスト再現だと安っぽく
//! なる盤面は画像化する）。Discord オブジェクトには触れず、カード文字列と
//! プレイヤー情報だけを受け取って PNG の bytes を返すので単体テストできる。
//!
//! カード文字列の形式は core/game/uno/cog.py の UnoGame と同じ:
//!     "赤の5" / "青のSkip" / "黄のReverse" / "緑の+2" / "Wild" / "Wild+4"

use std::collections::HashSet;

use std::path::PathBuf;

use serde_json::Value;

fn __str_of(v: &serde_json::Value) -> String {
    v.as_str()
        .map(|s| s.to_string())
        .unwrap_or_else(|| v.to_string())
}
fn __truediv(a: f64, b: f64) -> f64 {
    if b == 0.0 {
        __xlate_raise("ZeroDivisionError", "division by zero".to_string());
    }
    a / b
}
fn __floordiv(a: i64, b: i64) -> i64 {
    if b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let q = a / b;
    let r = a % b;
    if r != 0 && ((a < 0) != (b < 0)) {
        q - 1
    } else {
        q
    }
}
#[derive(Debug, Clone)]
struct __XlateExc {
    kind: String,
    msg: String,
}
impl std::fmt::Display for __XlateExc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.msg)
    }
}
fn __xlate_install_exc_hook() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let prev = std::panic::take_hook();
        std::panic::set_hook(std::boxed::Box::new(move |info| {
            if info.payload().is::<__XlateExc>() {
                return;
            }
            prev(info);
        }));
    });
}
fn __xlate_raise(kind: &str, msg: String) -> ! {
    __xlate_install_exc_hook();
    std::panic::panic_any(__XlateExc {
        kind: kind.to_string(),
        msg,
    })
}
fn __xlate_exc_parent(kind: &str) -> Option<&'static str> {
    match kind {
        "ZeroDivisionError" | "OverflowError" | "FloatingPointError" => Some("ArithmeticError"),
        "IndexError" | "KeyError" => Some("LookupError"),
        "ModuleNotFoundError" => Some("ImportError"),
        "UnboundLocalError" => Some("NameError"),
        "NotImplementedError" | "RecursionError" => Some("RuntimeError"),
        "UnicodeDecodeError" | "UnicodeEncodeError" | "UnicodeTranslateError" => {
            Some("UnicodeError")
        }
        "UnicodeError" | "JSONDecodeError" => Some("ValueError"),
        "ArgumentError" | "ArgumentTypeError" => Some("Exception"),
        "IndentationError" => Some("SyntaxError"),
        "TabError" => Some("IndentationError"),
        "BrokenPipeError"
        | "ConnectionAbortedError"
        | "ConnectionRefusedError"
        | "ConnectionResetError" => Some("ConnectionError"),
        "BlockingIOError" | "ChildProcessError" | "ConnectionError" | "FileExistsError"
        | "FileNotFoundError" | "InterruptedError" | "IsADirectoryError" | "NotADirectoryError"
        | "PermissionError" | "ProcessLookupError" | "TimeoutError" => Some("OSError"),
        "IOError" | "EnvironmentError" => Some("OSError"),
        "CalledProcessError" | "TimeoutExpired" => Some("SubprocessError"),
        "SubprocessError" => Some("Exception"),
        "ArithmeticError" | "AssertionError" | "AttributeError" | "BufferError" | "EOFError"
        | "ImportError" | "LookupError" | "MemoryError" | "NameError" | "OSError"
        | "ReferenceError" | "RuntimeError" | "StopIteration" | "StopAsyncIteration"
        | "SyntaxError" | "SystemError" | "TypeError" | "ValueError" | "Warning" | "Error" => {
            Some("Exception")
        }
        "EvalError" | "RangeError" | "URIError" => Some("Error"),
        "Exception" | "SystemExit" | "KeyboardInterrupt" | "GeneratorExit" => Some("BaseException"),
        _ => None,
    }
}
fn __xlate_exc_matches(exc: &__XlateExc, expected: &str) -> bool {
    if expected.is_empty() {
        return true;
    }
    expected.split('|').any(|target| {
        if target == "BaseException" || exc.kind.split('|').any(|k| k == target) {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.split('|').next().unwrap_or(&exc.kind);
        loop {
            let cur_norm = if cur == "IOError" || cur == "EnvironmentError" {
                "OSError"
            } else {
                cur
            };
            if cur_norm == target_norm {
                return true;
            }
            match __xlate_exc_parent(cur) {
                Some(parent) => cur = parent,
                None => return false,
            }
        }
    })
}
#[derive(Clone, Debug, Default)]
struct __XlateStringIO {
    buf: Vec<char>,
    pos: usize,
}
impl __XlateStringIO {
    fn new(init: impl AsRef<str>) -> Self {
        Self {
            buf: init.as_ref().chars().collect(),
            pos: 0,
        }
    }
    fn write(&mut self, s: impl AsRef<str>) -> i64 {
        let chars: Vec<char> = s.as_ref().chars().collect();
        if chars.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, '\0');
        }
        for ch in &chars {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = *ch;
            } else {
                self.buf.push(*ch);
            }
            self.pos += 1;
        }
        chars.len() as i64
    }
    fn getvalue(&self) -> String {
        self.buf.iter().collect()
    }
    fn read(&mut self) -> String {
        if self.pos >= self.buf.len() {
            return String::new();
        }
        let out: String = self.buf[self.pos..].iter().collect();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> String {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return String::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out: String = self.buf[self.pos..end].iter().collect();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}
#[derive(Clone, Debug, Default)]
struct __XlateBytesIO {
    buf: Vec<u8>,
    pos: usize,
}
impl __XlateBytesIO {
    fn new(init: Vec<u8>) -> Self {
        Self { buf: init, pos: 0 }
    }
    fn write(&mut self, b: &[u8]) -> i64 {
        if b.is_empty() {
            return 0;
        }
        if self.pos > self.buf.len() {
            self.buf.resize(self.pos, 0u8);
        }
        for &byte in b {
            if self.pos < self.buf.len() {
                self.buf[self.pos] = byte;
            } else {
                self.buf.push(byte);
            }
            self.pos += 1;
        }
        b.len() as i64
    }
    fn getvalue(&self) -> Vec<u8> {
        self.buf.clone()
    }
    fn read(&mut self) -> Vec<u8> {
        if self.pos >= self.buf.len() {
            return Vec::new();
        }
        let out = self.buf[self.pos..].to_vec();
        self.pos = self.buf.len();
        out
    }
    fn read_n(&mut self, n: i64) -> Vec<u8> {
        if n < 0 {
            return self.read();
        }
        if n == 0 || self.pos >= self.buf.len() {
            return Vec::new();
        }
        let end = self.pos.saturating_add(n as usize).min(self.buf.len());
        let out = self.buf[self.pos..end].to_vec();
        self.pos = end;
        out
    }
    fn seek(&mut self, pos: i64) -> i64 {
        if pos < 0 {
            __xlate_raise("ValueError", "negative seek position".to_string());
        }
        self.pos = pos as usize;
        self.pos as i64
    }
    fn tell(&self) -> i64 {
        self.pos as i64
    }
    fn truncate(&mut self, size: Option<i64>) -> i64 {
        let target = match size {
            Some(sz) => {
                if sz < 0 {
                    __xlate_raise("ValueError", "negative size value".to_string());
                }
                sz as usize
            }
            None => self.pos,
        };
        if target < self.buf.len() {
            self.buf.truncate(target);
        }
        target as i64
    }
}
fn __xlate_round_f64(__v: f64, __ndigits: Option<i64>) -> f64 {
    // Python round(): ties to even on the exact binary value.
    match __ndigits {
        None => {
            let __f = __v.floor();
            let __diff = __v - __f;
            if __diff < 0.5 {
                __f
            } else if __diff > 0.5 {
                __f + 1.0
            } else if (__f % 2.0).abs() == 0.0 {
                __f
            } else {
                __f + 1.0
            }
        }
        Some(__n) => {
            let __p = 10f64.powi(__n as i32);
            __xlate_round_f64(__v * __p, None) / __p
        }
    }
}
fn __xlate_divmod_i64(__a: i64, __b: i64) -> (i64, i64) {
    if __b == 0 {
        __xlate_raise(
            "ZeroDivisionError",
            "integer division or modulo by zero".to_string(),
        );
    }
    let __q = __floordiv(__a, __b);
    (__q, __a - __q * __b)
}
fn __xlate_ord(__s: &str) -> i64 {
    let mut __chars = __s.chars();
    match (__chars.next(), __chars.next()) {
        (Some(__c), None) => __c as i64,
        _ => __xlate_raise(
            "TypeError",
            format!(
                "ord() expected a character, but string of length {} found",
                __s.chars().count()
            ),
        ),
    }
}
fn __xlate_chr(__n: i64) -> String {
    match if (0..0x110000).contains(&__n) {
        char::from_u32(__n as u32)
    } else {
        None
    } {
        Some(__c) => __c.to_string(),
        None => __xlate_raise("ValueError", "chr() arg not in range(0x110000)".to_string()),
    }
}

// from __future__ import annotations (compile-time only)

// import io (mapped)

// UNIMPLEMENTED: import `functools` has no Rust mapping (core/game/uno/board.py:14:0)

// import pathlib (mapped)

pub use crate::core::paths::font_path;
// UNIMPLEMENTED: project import `core.paths` has unresolved symbol(s): DEFAULT_FONT_PATH, REPO_ROOT (core/game/uno/board.py:16:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/game/uno/board.py:18:0)

pub fn __data__FONT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| DEFAULT_FONT_PATH)
}

pub const _SS: i64 = 2;

pub const BG: (i64, i64, i64) = (24, 26, 32);

pub const FG: (i64, i64, i64) = (245, 245, 245);

pub const MUTE: (i64, i64, i64) = (168, 175, 188);

pub const TABLE: (i64, i64, i64) = (17, 84, 57);

pub const TABLE_EDGE: (i64, i64, i64) = (11, 58, 40);

pub const ACCENT: (i64, i64, i64) = (250, 204, 21);

pub const DANGER: (i64, i64, i64) = (220, 38, 38);

pub const CARD_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("赤", (214, 40, 49)),
    ("青", (30, 100, 200)),
    ("黄", (238, 178, 17)),
    ("緑", (24, 158, 76)),
];

pub const WILD_BASE: (i64, i64, i64) = (28, 28, 32);

pub const BOARD_FILENAME: &str = "uno_board.png";

pub const HAND_FILENAME: &str = "uno_hand.png";

// UNIMPLEMENTED: decorator `@lru_cache(maxsize=64)` is unsupported by default (core/game/uno/board.py:48:0)
// UNIMPLEMENTED: return type of `_font` cannot be determined uniquely from its return statements (core/game/uno/board.py:48:0)

pub fn _s(v: f64) -> i64 {
    (__xlate_round_f64(v * (_SS as f64), None) as i64 as i64)
}

pub fn _safe_name(name: String) -> String {
    let mut out: Vec<String> = Vec::new();
    for ch in format!("{}", {
        let __v = (name).clone();
        if !__v.is_empty() {
            __v
        } else {
            "".to_string()
        }
    })
    .chars()
    .map(|__c| __c.to_string())
    {
        let mut o = __xlate_ord(&ch);
        if o >= 126976
            || {
                let __cmp_0 = o;
                (8592 <= __cmp_0) && (__cmp_0 <= 11263)
            }
            || (8205, 65039, 65038).contains(&o)
            || o < 32
        {
            continue;
        }
        out.push(ch.clone());
    }
    {
        let __v = (out.join("").trim().to_string()).clone();
        if !__v.is_empty() {
            __v
        } else {
            "プレイヤー".to_string()
        }
    }
}

// UNIMPLEMENTED: function `_fit_text` has unannotated parameter(s): draw, font (core/game/uno/board.py:77:0)

// UNIMPLEMENTED: function `_centered` has unannotated parameter(s): draw, font, fill (core/game/uno/board.py:85:0)

pub fn parse_card(card: String) -> (Option<String>, String) {
    if ("Wild".to_string(), "Wild+4".to_string()).contains(&card) {
        return ({ None }, card);
    }
    if format!("{}", card).contains("の") {
        let (mut color, mut value) = {
            let __m = 1;
            if __m < 0 {
                format!("{}", card)
                    .split(&"の")
                    .map(|__s| __s.to_string())
                    .collect::<Vec<String>>()
            } else {
                format!("{}", card)
                    .splitn((__m + 1) as usize, &"の")
                    .map(|__s| __s.to_string())
                    .collect::<Vec<String>>()
            }
        };
        return (Some(color), value);
    }
    ({ None }, format!("{}", card))
}

// UNIMPLEMENTED: function `_draw_glyph` has unannotated parameter(s): draw (core/game/uno/board.py:107:0)

// UNIMPLEMENTED: function _oval_layer: return type annotation has no Rust equivalent in v1 (core/game/uno/board.py:135:0)

// UNIMPLEMENTED: function `draw_card` has unannotated parameter(s): img (core/game/uno/board.py:162:0)

pub fn board_height(player_count: i64) -> i64 {
    let mut rows = std::cmp::max(1, __floordiv(std::cmp::max(1, player_count) + 5, 6));
    484 + rows * 100 + (rows - 1) * 10 + 16
}

pub fn render_board(
    top_card: String,
    active_color: Option<String>,
    players: Vec<Value>,
    current_idx: i64,
    direction: i64,
    deck_count: i64,
    pending_draw: i64,
) -> Vec<u8> {
    let mut img = Image.new(
        "RGBA",
        (
            _s(BOARD_W),
            _s(((board_height(((players).len() as i64))) as f64)),
        ),
        (
            todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
            255,
        ),
    );
    let mut d = ImageDraw.Draw(img);
    d.rounded_rectangle(vec![_s(20.0), _s(64.0), _s(BOARD_W - 20), _s(468.0)]);
    d.text((_s(36.0), _s(14.0)), "UNO");
    _draw_direction(d, _s(196.0), _s(33.0), _s(19.0), direction);
    let (mut top_color, _) = parse_card(top_card);
    let mut shown_color = {
        let __v = (active_color).clone();
        if __v.is_some() {
            Some(__v.unwrap())
        } else {
            top_color
        }
    };
    if CARD_COLORS.iter().any(|(__k, _)| *__k == shown_color) {
        let mut chip_w = _s(196.0);
        d.rounded_rectangle(vec![
            _s(BOARD_W - 36) - chip_w,
            _s(12.0),
            _s(BOARD_W - 36),
            _s(52.0),
        ]);
        _centered(
            d,
            (_s(BOARD_W - 36) as f64) - __truediv((chip_w as f64), 2.0),
            ((_s(32.0)) as f64),
            format!("現在の色: {}", shown_color),
            _font(_s(21.0), false),
            (255, 255, 255),
        );
    }
    if pending_draw > 0 {
        let mut label = format!("ドロー累積 +{}", pending_draw);
        let mut font = _font(_s(22.0), false);
        let mut tw = d.textlength(label);
        let mut bx = __truediv((_s(BOARD_W) - tw as f64), 2.0) - _s(16.0);
        d.rounded_rectangle(vec![bx, _s(76.0), bx + tw + _s(32.0), _s(116.0)]);
        _centered(
            d,
            __truediv((_s(BOARD_W) as f64), 2.0),
            ((_s(96.0)) as f64),
            label,
            font,
            (255, 255, 255),
        );
    }
    let (mut card_w, mut card_h) = (168, 235);
    let (mut deck_x, mut pile_x) = (316, 516);
    let mut card_y = if pending_draw <= 0 { 130 } else { 150 };
    draw_card(
        img,
        deck_x,
        card_y,
        card_w,
        card_h,
        "Wild".to_string(),
        true,
        false,
    );
    d = ImageDraw.Draw(img);
    _centered(
        d,
        ((_s((deck_x as f64) + __truediv((card_w as f64), 2.0))) as f64),
        ((_s(((card_y + card_h + 24) as f64))) as f64),
        format!("山札 残り{}枚", deck_count),
        _font(_s(20.0), false),
        FG,
    );
    if CARD_COLORS.iter().any(|(__k, _)| *__k == shown_color) {
        let mut ring = Image.new("RGBA", img.size, (0, 0, 0, 0));
        ImageDraw.Draw(ring).rounded_rectangle(vec![
            _s(((pile_x - 9) as f64)),
            _s(((card_y - 9) as f64)),
            _s(((pile_x + card_w + 9) as f64)),
            _s(((card_y + card_h + 9) as f64)),
        ]);
        img.alpha_composite(ring);
    }
    draw_card(img, pile_x, card_y, card_w, card_h, top_card, false, false);
    d = ImageDraw.Draw(img);
    _centered(
        d,
        ((_s((pile_x as f64) + __truediv((card_w as f64), 2.0))) as f64),
        ((_s(((card_y + card_h + 24) as f64))) as f64),
        "場のカード".to_string(),
        _font(_s(20.0), false),
        FG,
    );
    _draw_players(d, img, players, current_idx);
    let mut out = img
        .resize(
            (BOARD_W, board_height(((players).len() as i64))),
            Image.LANCZOS,
        )
        .convert("RGB");
    let mut buf = __XlateBytesIO::new(Vec::new());
    out.save(buf);
    buf.getvalue()
}

// UNIMPLEMENTED: function `_draw_direction` has unannotated parameter(s): d (core/game/uno/board.py:311:0)

// UNIMPLEMENTED: function `_draw_players` has unannotated parameter(s): d, img (core/game/uno/board.py:327:0)

pub fn render_hand(cards: Vec<String>, playable: Option<HashSet<String>>) -> Vec<u8> {
    playable = Some({
        let __src: HashSet<Value> = ({
            let __v = (playable).clone();
            if __v.is_some() {
                {
                    let __src: HashSet<String> = (__v.unwrap());
                    __src
                        .into_iter()
                        .map(|__x| serde_json::to_value(&(__x)).unwrap())
                        .collect::<HashSet<Value>>()
                }
            } else {
                std::collections::HashSet::new()
            }
        });
        __src
            .into_iter()
            .map(|__x| __str_of(&(__x)))
            .collect::<HashSet<String>>()
    });
    let mut per_row = 8;
    let (mut card_w, mut card_h, mut gap) = (118, 165, 10);
    let mut pad = 20;
    let mut title_h = 46;
    let mut rows = std::cmp::max(1, __floordiv(((cards).len() as i64) + per_row - 1, per_row));
    let mut width = pad * 2 + per_row * card_w + (per_row - 1) * gap;
    let mut height = pad * 2 + title_h + rows * card_h + (rows - 1) * gap;
    let mut img = Image.new(
        "RGBA",
        (_s(((width) as f64)), _s(((height) as f64))),
        (
            todo!("UNIMPLEMENTED: starred unpacking expression is unsupported"),
            255,
        ),
    );
    let mut d = ImageDraw.Draw(img);
    d.text(
        (_s(((pad) as f64)), _s(((pad) as f64))),
        format!(
            "あなたの手札 ({}枚) — 明るいカードが出せます",
            ((cards).len() as i64)
        ),
    );
    for (i, card) in cards
        .iter()
        .cloned()
        .enumerate()
        .map(|(__i, __x)| (__i as i64 + 0, __x))
    {
        let (mut row, mut col) = __xlate_divmod_i64(i, per_row);
        let mut x = pad + col * (card_w + gap);
        let mut y = pad + title_h + row * (card_h + gap);
        draw_card(
            img,
            x,
            y,
            card_w,
            card_h,
            card,
            false,
            !playable.contains(&card),
        );
    }
    let mut out = img.resize((width, height), Image.LANCZOS).convert("RGB");
    let mut buf = __XlateBytesIO::new(Vec::new());
    out.save(buf);
    buf.getvalue()
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut _ROOT = REPO_ROOT;
        let mut _DISPLAY_FONT_PATH = font_path("DelaGothicOne-Regular.ttf".to_string());
        let (mut BOARD_W, mut BOARD_H) = (1000, 600);
    })) {
        if let Some(__e) = __payload.downcast_ref::<__XlateExc>() {
            if __e.msg.is_empty() {
                eprintln!("{}", __e.kind);
            } else {
                eprintln!("{}: {}", __e.kind, __e.msg);
            }
            std::process::exit(1);
        }
        std::panic::resume_unwind(__payload);
    }
}
