//! サーバー分析の PIL レンダラ（白基調）。
//!
//! テーマは core/leaderboard_image.py に統一（薄グレーの背景・白カード・
//! 単一アクセント）。レイアウトは自前構成:
//! - Overview: ヘッダー → 4指標の横帯 → 日次推移エリアチャート →
//!   ランキング2列×2段（発言／絵文字／リアクションを受けた／メンション）
//! - Heatmap: 曜日（月–日）× 0–23 時のグリッド＋濃淡凡例
//!
//! 氏名はメンションではなくプレーンテキスト（core/general/user_names.py
//! の方針）。描画は純関数で、render_cached の LRU で再描画を抑える。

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
        std::panic::set_hook(Box::new(move |info| {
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
        if target == "BaseException" {
            return true;
        }
        let target = target.strip_prefix("subprocess.").unwrap_or(target);
        let target_norm = if target == "IOError" || target == "EnvironmentError" {
            "OSError"
        } else {
            target
        };
        let mut cur: &str = exc.kind.as_str();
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
fn __xlate_str_index(__s: impl AsRef<str>, __idx: i64) -> String {
    let __chars: Vec<char> = __s.as_ref().chars().collect();
    let __len = __chars.len() as i64;
    let __i = if __idx < 0 { __len + __idx } else { __idx };
    if __i < 0 || __i >= __len {
        __xlate_raise("IndexError", "string index out of range".to_string());
    }
    __chars[__i as usize].to_string()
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

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: import `hashlib` has no Rust mapping (core/support/server_analytics/render.py:15:0)

// import io (mapped)

// import dataclasses (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/support/server_analytics/render.py:19:0)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/support/server_analytics/render.py:21:0)

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached (core/support/server_analytics/render.py:23:0)

pub use crate::core::leaderboard_image::BG;
pub use crate::core::leaderboard_image::BOARD_W;
pub use crate::core::leaderboard_image::CARD_BORDER;
pub use crate::core::leaderboard_image::DEFAULT_ACCENT;
pub use crate::core::leaderboard_image::INK;
pub use crate::core::leaderboard_image::MUTE;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): board_safe_name, fit_text, fmt_int (core/support/server_analytics/render.py:24:0)

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): _card_rect, _darken, _font, _text_w, _tint (core/support/server_analytics/render.py:35:0)

pub use crate::core::support::server_analytics::metrics::Overview;

pub const MARGIN: i64 = 28;

pub const WEEKDAY_LABELS: &[&str] = &["月", "火", "水", "木", "金", "土", "日"];

pub const _EMOJI_FONT_SIZE: i64 = 109;

pub fn _emoji_font() -> bool {
    // UNIMPLEMENTED: statement Global is not supported in v1 (core/support/server_analytics/render.py:48:4)
    if _emoji_font_cache.is_none() {
        let mut _emoji_font_cache = false;
        // project import `core.support` resolved via crate::
        let mut path = __truediv(
            (__truediv(
                (__truediv(
                    (crate::core::support::data_paths::repo_root() as f64),
                    ("assets" as f64),
                ) as f64),
                ("fonts" as f64),
            ) as f64),
            ("NotoColorEmoji.ttf" as f64),
        );
        if path.is_file() {
            {
                __xlate_install_exc_hook();
                let mut __try_ret_1: Option<bool> = None;
                let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
                let __try_res_0 =
                    std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                        _emoji_font_cache =
                            ImageFont.truetype(format!("{}", path), _EMOJI_FONT_SIZE);
                        None
                    }));
                match __try_res_0 {
                    Ok(__r) => {
                        if __r.is_some() {
                            __try_ret_1 = __r;
                        } else {
                        }
                    }
                    Err(__payload) => {
                        if let Some(__exc) = __payload.downcast_ref::<__XlateExc>() {
                            let __exc = __exc.clone();
                            if __xlate_exc_matches(&__exc, "Exception") {
                                let __h_res_3 = std::panic::catch_unwind(
                                    std::panic::AssertUnwindSafe(|| -> Option<bool> {
                                        _emoji_font_cache = false;
                                        None
                                    }),
                                );
                                match __h_res_3 {
                                    Ok(__hr) => {
                                        __try_ret_1 = __hr;
                                    }
                                    Err(__hp) => {
                                        __try_pend_2 = Some(__hp);
                                    }
                                }
                            } else {
                                __try_pend_2 = Some(__payload);
                            }
                        } else {
                            __try_pend_2 = Some(__payload);
                        }
                    }
                }
                if let Some(__p) = __try_pend_2 {
                    std::panic::resume_unwind(__p);
                }
                if let Some(__v) = __try_ret_1 {
                    return __v;
                }
            }
        }
    }
    _emoji_font_cache || ()
}

// UNIMPLEMENTED: function `_draw_emoji_key` has unannotated parameter(s): img, draw (core/support/server_analytics/render.py:63:0)

#[derive(Clone, Debug, PartialEq)]
pub struct OverviewImage {
    pub server_name: String,
    pub member_count: Option<i64>,
    pub started_at: String,
    pub overview: Overview,
}
impl std::fmt::Display for OverviewImage {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "OverviewImage(")?;
        write!(
            __f,
            "server_name='{}'",
            self.server_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "member_count={:?}", self.member_count)?;
        write!(__f, ", ")?;
        write!(
            __f,
            "started_at='{}'",
            self.started_at.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(__f, "overview={:?}", self.overview)?;
        write!(__f, ")")
    }
}
impl OverviewImage {
    pub fn new(
        server_name: String,
        member_count: Option<i64>,
        started_at: String,
        overview: Overview,
    ) -> Self {
        Self {
            server_name,
            member_count,
            started_at,
            overview,
        }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/render.py:97:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/render.py:98:4)
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/render.py:99:4)
}

#[derive(Clone, Debug, PartialEq)]
pub struct HeatmapImage {
    pub server_name: String,
    pub started_at: String,
    pub period_start: String,
    pub period_end: String,
}
impl std::fmt::Display for HeatmapImage {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "HeatmapImage(")?;
        write!(
            __f,
            "server_name='{}'",
            self.server_name.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "started_at='{}'",
            self.started_at.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "period_start='{}'",
            self.period_start.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ", ")?;
        write!(
            __f,
            "period_end='{}'",
            self.period_end.replace('\\', "\\\\").replace('\'', "\\'")
        )?;
        write!(__f, ")")
    }
}
impl HeatmapImage {
    pub fn new(
        server_name: String,
        started_at: String,
        period_start: String,
        period_end: String,
    ) -> Self {
        Self {
            server_name,
            started_at,
            period_start,
            period_end,
        }
    }
    // UNIMPLEMENTED: dataclass field with non-literal default or unsupported annotation (core/support/server_analytics/render.py:108:4)
}

// UNIMPLEMENTED: function `_period_text` has unannotated parameter(s): start, end (core/support/server_analytics/render.py:111:0)

pub fn _started_text(started_at: String) -> String {
    if !(!started_at.is_empty()) {
        return "".to_string();
    }
    format!(
        "収集開始 {}",
        __xlate_str_index(
            &started_at,
            todo!("UNIMPLEMENTED: expression Slice is not supported in v1") as i64
        )
    )
}

// UNIMPLEMENTED: function `_draw_header` has unannotated parameter(s): draw (core/support/server_analytics/render.py:121:0)

pub fn render_overview_png(data: OverviewImage) -> Vec<u8> {
    let mut key = ("server_analytics_overview", _overview_version(data));
    render_cached(key, || _draw_overview(data))
}

pub fn _overview_version(data: OverviewImage) -> String {
    let mut ov = data.overview;
    let mut h = hashlib.sha1();
    h.update(
        repr((
            data.server_name,
            data.member_count,
            data.started_at,
            ov.total_messages,
            ov.active_users,
            ov.voice_seconds,
            ov.new_members,
            ov.recorded_days,
            tuple(ov.daily),
            tuple(ov.top_users),
            tuple(ov.top_emojis),
            tuple(ov.top_reacted),
            tuple(ov.top_mentioned),
            tuple({
                let mut __v = data.top_user_names.items().clone();
                __v.sort();
                __v
            }),
            tuple({
                let mut __v = data.top_reacted_names.items().clone();
                __v.sort();
                __v
            }),
            tuple({
                let mut __v = data.top_mentioned_names.items().clone();
                __v.sort();
                __v
            }),
        ))
        .encode("utf-8", "ignore"),
    );
    h.hexdigest()[todo!("UNIMPLEMENTED: expression Slice is not supported in v1")]
}

pub fn _draw_overview(data: OverviewImage) -> Vec<u8> {
    let mut ov = data.overview;
    let mut height = 162 + 108 + 24 + 46 + 190 + 24 + 600 + 46 + 30;
    let mut img = Image.new("RGB", (BOARD_W, height), BG);
    let mut draw = ImageDraw.Draw(img);
    let mut subtexts = vec![_period_text(ov.start, ov.end)];
    if data.member_count.is_some() {
        subtexts.push(format!("メンバー {}人", fmt_int(data.member_count)));
    }
    subtexts.push(_started_text(data.started_at));
    let mut y = _draw_header(draw, "サーバー分析".to_string(), data.server_name, subtexts);
    if ov.recorded_days == 0 {
        draw.text(
            (MARGIN, y + 30),
            "まだデータがありません。収集 ON 以降の活動から記録されます。",
        );
        let mut buf = __XlateBytesIO::new(Vec::new());
        img.save(buf, "PNG");
        return buf.getvalue();
    }
    y = _draw_snapshot(draw, ov, y);
    y = _draw_trend(draw, ov, y + 24);
    y = _draw_lists(draw, img, data, y + 24);
    if ov.recorded_days < 14 {
        draw.text(
            (MARGIN, y + 6),
            format!("収集開始からの {} 日分を表示しています。", ov.recorded_days),
        );
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf, "PNG");
    buf.getvalue()
}

// UNIMPLEMENTED: function `_draw_snapshot` has unannotated parameter(s): draw (core/support/server_analytics/render.py:189:0)

// UNIMPLEMENTED: function `_draw_trend` has unannotated parameter(s): draw (core/support/server_analytics/render.py:211:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (core/support/server_analytics/render.py:252:0)

// UNIMPLEMENTED: function `_named_rows` has unannotated parameter(s): pairs (core/support/server_analytics/render.py:286:0)

// UNIMPLEMENTED: function `_draw_lists` has unannotated parameter(s): draw, img (core/support/server_analytics/render.py:296:0)

pub fn render_heatmap_png(data: HeatmapImage) -> Vec<u8> {
    let mut key = ("server_analytics_heatmap", _heatmap_version(data));
    render_cached(key, || _draw_heatmap(data))
}

pub fn _heatmap_version(data: HeatmapImage) -> String {
    let mut h = hashlib.sha1();
    h.update(
        repr((
            data.server_name,
            data.started_at,
            data.period_start,
            data.period_end,
            tuple(data.matrix.into_iter().map(|row| tuple(row))),
        ))
        .encode("utf-8", "ignore"),
    );
    h.hexdigest()[todo!("UNIMPLEMENTED: expression Slice is not supported in v1")]
}

// UNIMPLEMENTED: return type of `_heat_color` cannot be determined uniquely from its return statements (core/support/server_analytics/render.py:333:0)

pub fn _draw_heatmap(data: HeatmapImage) -> Vec<u8> {
    let mut grid_top = 196;
    let mut label_w = 44;
    let mut cell_w = __floordiv(BOARD_W - MARGIN * 2 - label_w, 24);
    let mut cell_h = 40;
    let mut grid_h = cell_h * 7;
    let mut height = grid_top + grid_h + 84 + MARGIN;
    let mut img = Image.new("RGB", (BOARD_W, height), BG);
    let mut draw = ImageDraw.Draw(img);
    let mut subtexts = vec![
        format!(
            "{} – {}（直近14日・JST）",
            data.period_start, data.period_end
        ),
        _started_text(data.started_at),
    ];
    let mut y = _draw_header(
        draw,
        "サーバー分析 ヒートマップ".to_string(),
        data.server_name,
        subtexts,
    );
    let mut matrix = data.matrix
        || !(0..7)
            .collect::<Vec<i64>>()
            .into_iter()
            .map(|_| vec![0] * 24)
            .collect()
            .is_empty();
    let mut peak = max(matrix.into_iter().map(|row| if row { max(row) } else { 0 })) || (0 != 0);
    let mut grid_x0 = MARGIN + label_w;
    let mut axis_font = _font(20);
    for hour in (0..24).step_by(3 as usize) {
        let mut label = format!("{}", hour);
        let mut x = grid_x0 + hour * cell_w + __floordiv(cell_w, 2);
        draw.text(
            (
                x - __truediv((_text_w(draw, label, axis_font) as f64), 2.0),
                grid_top - 28,
            ),
            label,
        );
    }
    let mut weekday_font = _font(24);
    for weekday in 0..7 {
        let mut cy = grid_top + weekday * cell_h;
        let mut label = WEEKDAY_LABELS[weekday as usize];
        draw.text((MARGIN + 6, cy + __floordiv(cell_h, 2) - 13), label);
        let mut row = if weekday < (matrix.len() as i64) {
            matrix[weekday as usize]
        } else {
            vec![0] * 24
        };
        for hour in 0..24 {
            let mut value = if hour < (row.len() as i64) {
                row[hour as usize]
            } else {
                0
            };
            let mut ratio = if peak {
                __truediv((value as f64), (peak as f64))
            } else {
                0.0
            };
            let mut x0 = grid_x0 + hour * cell_w;
            draw.rounded_rectangle((x0 + 2, cy + 3, x0 + cell_w - 2, cy + cell_h - 3));
        }
    }
    let mut legend_y = grid_top + grid_h + 30;
    let mut legend_font = _font(22);
    draw.text((grid_x0, legend_y), "Less");
    let mut x = grid_x0 + _text_w(draw, "Less", legend_font) + 12;
    for ratio in (0.0, 0.2, 0.45, 0.7, 1.0).into_iter() {
        draw.rounded_rectangle((x, legend_y + 1, x + 26, legend_y + 23));
        x += 32;
    }
    draw.text((x + 4, legend_y), "More");
    if peak == 0 {
        draw.text(
            (grid_x0, legend_y + 40),
            "まだデータがありません。収集 ON 以降の活動から記録されます。",
        );
    }
    let mut buf = __XlateBytesIO::new(Vec::new());
    img.save(buf, "PNG");
    buf.getvalue()
}

pub fn main() {
    __xlate_install_exc_hook();
    if let Err(__payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        let mut ACCENT = DEFAULT_ACCENT;
        let mut _emoji_font_cache = ();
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
