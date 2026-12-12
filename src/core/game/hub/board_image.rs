//! タイル盤面の PIL 画像描画（ラウンド4の画像盤面経路）。
//!
//! 方針（ユーザー指示 2026-11-06）: 格子/タイル状の盤面をテキストで再現すると
//! 安っぽくなるため、bot 既存の PIL 描画（将棋/チェスと同じ font.ttf 基盤）で
//! 画像化し、Components V2 では ui.File + MediaGallery で送る。
//!
//! - ``render_tiles``: (ラベル, 背景色) のタイルを行列で描く汎用描画。
//! - ``render_gauge``: 価値観ゲージの目盛り帯（中心帯・予想マーカー付き）。
//! - ``render_card`` / ``render_card_hand`` / ``render_card_rows`` /
//!   ``render_card_pile``: 共通トランプ描画（標準52枚＋ジョーカー、裏面）。
//!   スートは同梱フォントに ♠♦♣ のグリフが無いためベクタ描画する。
//! - ``render_hanafuda`` / ``render_hanafuda_hand`` / ``render_hanafuda_rows``:
//!   花札描画（48枚＋裏面）。月モチーフを幾何図形で手続き描画する。
//! - ``render_codenames_board`` / ``render_bingo_board`` / ``render_bars`` /
//!   ``render_mendou_rows`` / ``render_loveletter_cards`` / ``render_hoshi_board``:
//!   残存ギャップ対応（2026-11-08）で追加した盤面・集計・専用カード描画。
//! どちらも PNG の bytes を返す純関数で、単体テストで検証できる。

use std::collections::HashMap;

use std::path::PathBuf;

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

// import io (mapped)

// import collections (mapped)

// import pathlib (mapped)

// UNIMPLEMENTED: project import `core.paths` has unresolved symbol(s): DEFAULT_FONT_PATH (core/game/hub/board_image.py:23:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/game/hub/board_image.py:25:0)

pub fn __data_FONT_PATH() -> &'static PathBuf {
    static DATA: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
    DATA.get_or_init(|| DEFAULT_FONT_PATH)
}

pub const TILE: i64 = 64;

pub const GAP: i64 = 6;

pub const PAD: i64 = 12;

pub const BG: (i64, i64, i64) = (24, 26, 32);

pub const FG: (i64, i64, i64) = (245, 245, 245);

// UNIMPLEMENTED: return type of `_font` cannot be determined uniquely from its return statements (core/game/hub/board_image.py:38:0)

pub const _CACHE_MAX: i64 = 32;

pub fn __data__render_cache() -> &'static OrderedDict {
    static DATA: std::sync::OnceLock<OrderedDict> = std::sync::OnceLock::new();
    DATA.get_or_init(|| Vec::new())
}

// UNIMPLEMENTED: function `render_cached` has unannotated parameter(s): key, producer (core/game/hub/board_image.py:55:0)

// UNIMPLEMENTED: function `_centered` has unannotated parameter(s): draw, cx, cy, text, font, fill (core/game/hub/board_image.py:67:0)

pub fn render_tiles(
    rows: Vec<Vec<(String, (i64, i64, i64))>>,
    tile: i64,
    title: Option<String>,
) -> Vec<u8> {
    let mut cols = rows
        .iter()
        .cloned()
        .map(|r| ((r).len() as i64))
        .iter()
        .cloned()
        .reduce(|__a: i64, __b: i64| {
            if __b.partial_cmp(&__a) == Some(std::cmp::Ordering::Greater) {
                __b
            } else {
                __a
            }
        })
        .unwrap_or_else(|| 0);
    let mut title_h = if (title).is_some() { 34 } else { 0 };
    let mut width = PAD * 2 + cols * tile + std::cmp::max(0, cols - 1) * GAP;
    let mut height = PAD * 2
        + title_h
        + ((rows).len() as i64) * tile
        + std::cmp::max(0, ((rows).len() as i64) - 1) * GAP;
    let mut img = Image.new(
        "RGB",
        (std::cmp::max(width, 120), std::cmp::max(height, 80)),
        BG,
    );
    let mut draw = ImageDraw.Draw(img);
    let mut y = PAD;
    if (title).is_some() {
        draw.text((PAD, y), title);
        y += title_h;
    }
    let mut font = _font(22);
    for row in rows {
        let mut x = PAD;
        for (label, color) in row {
            draw.rounded_rectangle(vec![x, y, x + tile, y + tile]);
            if !(label).is_empty() {
                let mut bbox = draw.textbbox((0, 0), label);
                let (mut tw, mut th) = (
                    bbox[2 as usize] - bbox[0 as usize],
                    bbox[3 as usize] - bbox[1 as usize],
                );
                draw.text(
                    (
                        x + __truediv((tile - tw as f64), 2.0) - bbox[0 as usize],
                        y + __truediv((tile - th as f64), 2.0) - bbox[1 as usize],
                    ),
                    label,
                );
            }
            x += tile + GAP;
        }
        y += tile + GAP;
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf);
    buf.getvalue()
}

pub fn render_gauge(
    center: Option<i64>,
    guess: Option<i64>,
    scale: i64,
    left: String,
    right: String,
) -> Vec<u8> {
    let mut cell = 52;
    let mut width = PAD * 2 + (scale + 1) * cell;
    let mut height = 150;
    let mut img = Image.new("RGB", (width, height), BG);
    let mut draw = ImageDraw.Draw(img);
    let mut font = _font(18);
    let (mut y0, mut y1) = (44, 96);
    for pos in 0..scale + 1 {
        let mut x = PAD + pos * cell;
        if center.is_none() {
            let mut color = (70, 76, 90);
        } else {
            let mut d = (pos - center).abs();
            let mut color =
                HashMap::from([(0, (255, 193, 7)), (1, (255, 152, 0)), (2, (255, 213, 79))])
                    .get(&d)
                    .cloned()
                    .unwrap_or((70, 76, 90));
        }
        draw.rounded_rectangle(vec![x + 2, y0, x + cell - 2, y1]);
        let mut label = format!("{}", pos);
        let mut bbox = draw.textbbox((0, 0), label);
        draw.text(
            (
                x + __truediv((cell - (bbox[2 as usize] - bbox[0 as usize]) as f64), 2.0)
                    - bbox[0 as usize],
                y0 + 16 - bbox[1 as usize],
            ),
            label,
        );
    }
    if guess.is_some() {
        let mut x = PAD + guess * cell + __floordiv(cell, 2);
        draw.polygon(vec![(x, y1 + 6), (x - 9, y1 + 24), (x + 9, y1 + 24)]);
        draw.text((x - 12, y1 + 26), "予想");
    }
    if center.is_some() {
        let mut x = PAD + center * cell + __floordiv(cell, 2);
        draw.polygon(vec![(x, y0 - 6), (x - 9, y0 - 24), (x + 9, y0 - 24)]);
    }
    if !(left).is_empty() {
        draw.text((PAD, 4), format!("◀ {}", left));
    }
    if !(right).is_empty() {
        let mut bbox = draw.textbbox((0, 0), format!("{} ▶", right));
        draw.text(
            (width - PAD - (bbox[2 as usize] - bbox[0 as usize]), 4),
            format!("{} ▶", right),
        );
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf);
    buf.getvalue()
}

pub const MS_NUMBER_COLORS: &[(i64, (i64, i64, i64))] = &[
    (1, (37, 99, 235)),
    (2, (22, 163, 74)),
    (3, (220, 38, 38)),
    (4, (30, 58, 138)),
    (5, (154, 52, 18)),
    (6, (13, 148, 136)),
    (7, (30, 30, 30)),
    (8, (107, 114, 128)),
];

pub const MS_HIDDEN: (i64, i64, i64) = (172, 182, 198);

pub const MS_HIDDEN_LIGHT: (i64, i64, i64) = (226, 232, 240);

pub const MS_HIDDEN_DARK: (i64, i64, i64) = (100, 110, 128);

pub const MS_OPEN_BG: (i64, i64, i64) = (224, 227, 232);

// UNIMPLEMENTED: function `_ms_flag` has unannotated parameter(s): draw, x, y, tile (core/game/hub/board_image.py:164:0)

// UNIMPLEMENTED: function `_ms_mine` has unannotated parameter(s): draw, x, y, tile (core/game/hub/board_image.py:176:0)

// UNIMPLEMENTED: function `render_minesweeper` has unannotated parameter(s): states, selected (core/game/hub/board_image.py:186:0)

pub const TILE2048_COLORS: &[(i64, (i64, i64, i64))] = &[
    (0, (205, 193, 180)),
    (2, (238, 228, 218)),
    (4, (237, 224, 200)),
    (8, (242, 177, 121)),
    (16, (245, 149, 99)),
    (32, (246, 124, 95)),
    (64, (246, 94, 59)),
    (128, (237, 207, 114)),
    (256, (237, 204, 97)),
    (512, (237, 200, 80)),
    (1024, (237, 197, 63)),
    (2048, (237, 194, 46)),
];

pub const TILE2048_SUPER: (i64, i64, i64) = (62, 58, 50);

// UNIMPLEMENTED: function `render_2048` has unannotated parameter(s): board (core/game/hub/board_image.py:247:0)

// UNIMPLEMENTED: function `render_sudoku` has unannotated parameter(s): board, givens, selected (core/game/hub/board_image.py:271:0)

// UNIMPLEMENTED: function `render_nonogram` has unannotated parameter(s): row_clues, col_clues, grid, selected (core/game/hub/board_image.py:319:0)

pub const WIRE_HIDDEN: (i64, i64, i64) = (96, 110, 130);

pub const WIRE_CUT: (i64, i64, i64) = (129, 199, 132);

pub const WIRE_RED: (i64, i64, i64) = (183, 28, 28);

// UNIMPLEMENTED: function `render_wirecut_board` has unannotated parameter(s): players (core/game/hub/board_image.py:386:0)

pub const BINGO_LETTERS: &str = "BINGO";

pub const BINGO_MARKED: (i64, i64, i64) = (255, 152, 0);

pub const BINGO_FREE: (i64, i64, i64) = (255, 193, 7);

pub const BINGO_UNMARKED: (i64, i64, i64) = (236, 239, 241);

// UNIMPLEMENTED: function `render_bingo_card` has unannotated parameter(s): grid, marked (core/game/hub/board_image.py:446:0)

pub const CARD_RANKS: (
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
    &str,
) = (
    "A", "2", "3", "4", "5", "6", "7", "8", "9", "10", "J", "Q", "K",
);

pub const CARD_SUITS: (&str, &str, &str, &str) = ("S", "H", "D", "C");

pub const CARD_JOKER: (&str, &str) = ("JOKER", "");

pub const CARD_RED: (i64, i64, i64) = (198, 34, 44);

pub const CARD_BLACK: (i64, i64, i64) = (28, 30, 38);

pub const CARD_FACE_BG: (i64, i64, i64) = (250, 249, 245);

pub const CARD_FACE_EDGE: (i64, i64, i64) = (110, 114, 128);

pub const CARD_BACK_BG: (i64, i64, i64) = (33, 47, 112);

pub const CARD_BACK_INNER: (i64, i64, i64) = (55, 75, 148);

pub const CARD_BACK_LINE: (i64, i64, i64) = (205, 216, 245);

pub const CARD_W: i64 = 104;

pub const CARD_H: i64 = 146;

// UNIMPLEMENTED: return type of `suited_card_spec` cannot be determined uniquely from its return statements (core/game/hub/board_image.py:501:0)

// UNIMPLEMENTED: function `card_hand_file` has unannotated parameter(s): specs (core/game/hub/board_image.py:508:0)

// UNIMPLEMENTED: function `card_spec` has unannotated parameter(s): rank, suit (core/game/hub/board_image.py:519:0)

// UNIMPLEMENTED: function `_draw_suit` has unannotated parameter(s): draw, suit, cx, cy, size, color (core/game/hub/board_image.py:528:0)

// UNIMPLEMENTED: function `_card_stem` has unannotated parameter(s): draw, cx, cy, size, color (core/game/hub/board_image.py:560:0)

// UNIMPLEMENTED: function `_draw_star` has unannotated parameter(s): draw, cx, cy, r, color (core/game/hub/board_image.py:570:0)

// UNIMPLEMENTED: function `_card_corner` has unannotated parameter(s): spec, w, h (core/game/hub/board_image.py:581:0)

// UNIMPLEMENTED: function `_paint_card` has unannotated parameter(s): canvas, x, y, w, h, spec (core/game/hub/board_image.py:600:0)

// UNIMPLEMENTED: function `render_card` has unannotated parameter(s): spec (core/game/hub/board_image.py:652:0)

// UNIMPLEMENTED: function `render_card_hand` has unannotated parameter(s): cards (core/game/hub/board_image.py:663:0)

// UNIMPLEMENTED: function `render_card_rows` has unannotated parameter(s): rows (core/game/hub/board_image.py:703:0)

pub fn render_card_pile(count: i64, label: Option<String>, card_w: i64) -> Vec<u8> {
    let mut w = card_w;
    let mut h = (__truediv((w * CARD_H as f64), (CARD_W as f64)) as i64);
    let mut fan = 14;
    let mut width = w + fan * 2 + 190 + PAD * 2;
    let mut height = h + fan + PAD * 2;
    let mut img = Image.new("RGB", (width, std::cmp::max(height, 120)), BG);
    for i in 0..3 {
        _paint_card(
            img,
            PAD + i * fan,
            PAD + (2 - i) * __floordiv(fan, 2),
            w,
            h,
            (),
        );
    }
    let mut draw = ImageDraw.Draw(img);
    let mut tx = PAD + w + fan * 2 + 22;
    _centered(
        draw,
        tx + 80,
        PAD + __floordiv(h, 2) - 18,
        format!("{}枚", count),
        _font(40),
        FG,
    );
    if (label).is_some() {
        _centered(
            draw,
            tx + 80,
            PAD + __floordiv(h, 2) + 26,
            label,
            _font(19),
            (170, 178, 195),
        );
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf);
    buf.getvalue()
}

// UNIMPLEMENTED: function `render_yotsuba` has unannotated parameter(s): words, hints (core/game/hub/board_image.py:766:0)

// import math (mapped)

// UNIMPLEMENTED: project import `core.game.koikoi.koikoi` has unresolved symbol(s): CARDS (core/game/hub/board_image.py:819:0)

pub const HANA_W: i64 = 88;

pub const HANA_H: i64 = 140;

pub const HANA_FACE: (i64, i64, i64) = (248, 244, 231);

pub const HANA_EDGE: (i64, i64, i64) = (96, 74, 52);

pub const HANA_GOLD: (i64, i64, i64) = (206, 156, 44);

pub const HANA_BAND: (i64, i64, i64) = (197, 48, 49);

pub const HANA_BACK_BG: (i64, i64, i64) = (146, 38, 34);

pub const HANA_BACK_EDGE: (i64, i64, i64) = (70, 22, 20);

pub const HANA_BACK_INNER: (i64, i64, i64) = (110, 26, 24);

pub const HANA_TAN_COLORS: &[(&str, (i64, i64, i64))] =
    &[("redtan", (203, 44, 44)), ("bluetan", (72, 82, 178))];

pub const HANA_TAN_PLAIN: (i64, i64, i64) = (238, 228, 196);

// UNIMPLEMENTED: function `_hana_fade` has unannotated parameter(s): color, f (core/game/hub/board_image.py:834:0)

// UNIMPLEMENTED: function `_hana_lens` has unannotated parameter(s): draw, cx, cy, length, width, ang_deg, fill (core/game/hub/board_image.py:839:0)

// UNIMPLEMENTED: function `_hana_blossom` has unannotated parameter(s): draw, cx, cy, r, petal, center (core/game/hub/board_image.py:858:0)

// UNIMPLEMENTED: function `_hana_bird` has unannotated parameter(s): draw, cx, cy, s, body (core/game/hub/board_image.py:869:0)

// UNIMPLEMENTED: function `_motif_pine` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:892:0)

// UNIMPLEMENTED: function `_motif_plum` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:935:0)

// UNIMPLEMENTED: function `_motif_cherry` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:952:0)

// UNIMPLEMENTED: function `_motif_wisteria` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:979:0)

// UNIMPLEMENTED: function `_motif_iris` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:999:0)

// UNIMPLEMENTED: function `_motif_peony` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1029:0)

// UNIMPLEMENTED: function `_motif_hagi` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1060:0)

// UNIMPLEMENTED: function `_motif_susuki` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1098:0)

// UNIMPLEMENTED: function `_motif_chrysanth` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1135:0)

// UNIMPLEMENTED: function `_motif_maple` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1168:0)

// UNIMPLEMENTED: function `_motif_rain` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1208:0)

// UNIMPLEMENTED: function `_motif_paulownia` has unannotated parameter(s): d, c, x, y, w, h, f (core/game/hub/board_image.py:1249:0)

pub fn __data__HANA_MOTIFS() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    (1).to_string(),
                    serde_json::to_value(&(_motif_pine)).unwrap(),
                ),
                (
                    (2).to_string(),
                    serde_json::to_value(&(_motif_plum)).unwrap(),
                ),
                (
                    (3).to_string(),
                    serde_json::to_value(&(_motif_cherry)).unwrap(),
                ),
                (
                    (4).to_string(),
                    serde_json::to_value(&(_motif_wisteria)).unwrap(),
                ),
                (
                    (5).to_string(),
                    serde_json::to_value(&(_motif_iris)).unwrap(),
                ),
                (
                    (6).to_string(),
                    serde_json::to_value(&(_motif_peony)).unwrap(),
                ),
                (
                    (7).to_string(),
                    serde_json::to_value(&(_motif_hagi)).unwrap(),
                ),
                (
                    (8).to_string(),
                    serde_json::to_value(&(_motif_susuki)).unwrap(),
                ),
                (
                    (9).to_string(),
                    serde_json::to_value(&(_motif_chrysanth)).unwrap(),
                ),
                (
                    (10).to_string(),
                    serde_json::to_value(&(_motif_maple)).unwrap(),
                ),
                (
                    (11).to_string(),
                    serde_json::to_value(&(_motif_rain)).unwrap(),
                ),
                (
                    (12).to_string(),
                    serde_json::to_value(&(_motif_paulownia)).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

// UNIMPLEMENTED: function `_paint_hanafuda` has unannotated parameter(s): canvas, x, y, w, h, card_id (core/game/hub/board_image.py:1302:0)

pub fn hanafuda_size(card_w: i64) -> (i64, i64) {
    (
        card_w,
        (__truediv((card_w * HANA_H as f64), (HANA_W as f64)) as i64),
    )
}

// UNIMPLEMENTED: function `render_hanafuda` has unannotated parameter(s): card_id (core/game/hub/board_image.py:1362:0)

// UNIMPLEMENTED: function `render_hanafuda_hand` has unannotated parameter(s): cards, highlight (core/game/hub/board_image.py:1374:0)

// UNIMPLEMENTED: function `render_hanafuda_rows` has unannotated parameter(s): rows (core/game/hub/board_image.py:1420:0)

// UNIMPLEMENTED: function `_fit_font` has unannotated parameter(s): draw, text, max_w, start_size, min_size (core/game/hub/board_image.py:1468:0)

pub const CODENAMES_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("red", (198, 52, 60)),
    ("blue", (44, 96, 196)),
    ("neutral", (196, 178, 138)),
    ("assassin", (38, 38, 46)),
];

pub const CODENAMES_FACE: (i64, i64, i64) = (238, 233, 218);

// UNIMPLEMENTED: function `render_codenames_board` has unannotated parameter(s): words, cells (core/game/hub/board_image.py:1488:0)

// UNIMPLEMENTED: function `codenames_public_cells` has unannotated parameter(s): key, revealed (core/game/hub/board_image.py:1528:0)

// UNIMPLEMENTED: function `codenames_key_cells` has unannotated parameter(s): key, revealed (core/game/hub/board_image.py:1533:0)

pub const BINGO_DRAWN: (i64, i64, i64) = (232, 126, 32);

pub const BINGO_UNDRAWN: (i64, i64, i64) = (52, 56, 68);

// UNIMPLEMENTED: function `render_bingo_board` has unannotated parameter(s): drawn (core/game/hub/board_image.py:1546:0)

pub const BAR_BG: (i64, i64, i64) = (246, 247, 250);

pub const BAR_INK: (i64, i64, i64) = (27, 31, 42);

pub const BAR_TRACK: (i64, i64, i64) = (231, 234, 241);

pub const BAR_DEFAULT: (i64, i64, i64) = (66, 110, 210);

// UNIMPLEMENTED: function `render_bars` has unannotated parameter(s): rows, bar_color (core/game/hub/board_image.py:1587:0)

pub const MENDOU_COLORS: &[(&str, (i64, i64, i64))] = &[
    ("宿題", (64, 110, 190)),
    ("残業", (96, 84, 170)),
    ("掃除当番", (38, 148, 120)),
    ("ゴミ出し", (110, 140, 60)),
    ("買い出し", (200, 130, 40)),
    ("プレゼン", (178, 74, 92)),
    ("修理", (90, 100, 116)),
    ("洗濯", (52, 140, 178)),
];

// UNIMPLEMENTED: function `_mendou_tiles_height` has unannotated parameter(s): rows, per_row (core/game/hub/board_image.py:1641:0)

// UNIMPLEMENTED: function `render_mendou_rows` has unannotated parameter(s): rows (core/game/hub/board_image.py:1651:0)

pub const LOVELETTER_COLORS: &[(i64, (i64, i64, i64))] = &[
    (1, (96, 104, 118)),
    (2, (64, 110, 190)),
    (3, (178, 74, 92)),
    (4, (64, 158, 120)),
    (5, (150, 96, 190)),
    (6, (200, 140, 40)),
    (7, (190, 84, 150)),
    (8, (210, 170, 60)),
];

// UNIMPLEMENTED: function `render_loveletter_cards` has unannotated parameter(s): cards (core/game/hub/board_image.py:1706:0)

// UNIMPLEMENTED: function `render_hoshi_board` has unannotated parameter(s): rows (core/game/hub/board_image.py:1742:0)

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let (mut MENDOU_TILE_W, mut MENDOU_TILE_H) = (104, 64);
        let (mut LOVELETTER_W, mut LOVELETTER_H) = (132, 184);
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
