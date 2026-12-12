//! 四目並べ（7列×6行）の純粋ロジックと簡易 CPU。
//!
//! CPU は脅威検出（勝ち手 > 相手の勝ち手阻止）を先に行い、残りは深さ4の
//! ミニマックス（中央重視の評価）で選ぶ。決定的（同点は列番号の小さい順）。

fn __xlate_splitlines(__s: &str) -> Vec<String> {
    let mut __out: Vec<String> = Vec::new();
    let mut __cur = String::new();
    let mut __chars = __s.chars().peekable();
    while let Some(__c) = __chars.next() {
        match __c {
            '\n' | '\u{b}' | '\u{c}' | '\u{1c}' | '\u{1d}' | '\u{1e}' | '\u{85}' | '\u{2028}'
            | '\u{2029}' => {
                __out.push(std::mem::take(&mut __cur));
            }
            '\r' => {
                if __chars.peek() == Some(&'\n') {
                    __chars.next();
                }
                __out.push(std::mem::take(&mut __cur));
            }
            _ => __cur.push(__c),
        }
    }
    if !__cur.is_empty() {
        __out.push(__cur);
    }
    __out
}
fn __xlate_str_find(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return 0;
    }
    match __s.find(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_rfind(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64;
    }
    match __s.rfind(__sub) {
        Some(__b) => __s[..__b].chars().count() as i64,
        None => -1,
    }
}
fn __xlate_str_count(__s: &str, __sub: &str) -> i64 {
    if __sub.is_empty() {
        return __s.chars().count() as i64 + 1;
    }
    __s.matches(__sub).count() as i64
}
fn __xlate_str_pad(__s: &str, __width: i64, __fill: &str, __mode: &str) -> String {
    let __fill_c = __fill.chars().next().unwrap_or(' ');
    let __len = __s.chars().count() as i64;
    if __width <= __len {
        return __s.to_string();
    }
    let __pad = (__width - __len) as usize;
    match __mode {
        "ljust" => format!("{}{}", __s, __fill_c.to_string().repeat(__pad)),
        "rjust" => format!("{}{}", __fill_c.to_string().repeat(__pad), __s),
        "zfill" => {
            let __sign_len = if __s.starts_with('+') || __s.starts_with('-') {
                1
            } else {
                0
            };
            format!(
                "{}{}{}",
                &__s[..__sign_len],
                "0".repeat(__pad),
                &__s[__sign_len..]
            )
        }
        _ => {
            let __left = __pad / 2 + (__pad & __width as usize & 1);
            let __right = __pad - __left;
            format!(
                "{}{}{}",
                __fill_c.to_string().repeat(__left),
                __s,
                __fill_c.to_string().repeat(__right)
            )
        }
    }
}
fn __xlate_partition(__s: &str, __sep: &str, __right: bool) -> (String, String, String) {
    if __sep.is_empty() {
        __xlate_raise("ValueError", "empty separator".to_string());
    }
    let __pos = if __right {
        __s.rfind(__sep)
    } else {
        __s.find(__sep)
    };
    match __pos {
        Some(__b) => (
            __s[..__b].to_string(),
            __sep.to_string(),
            __s[__b + __sep.len()..].to_string(),
        ),
        None => {
            if __right {
                (String::new(), String::new(), __s.to_string())
            } else {
                (__s.to_string(), String::new(), String::new())
            }
        }
    }
}
fn __xlate_casefold(__s: &str) -> String {
    let mut __out = String::new();
    for __c in __s.chars() {
        match __c {
            '\u{df}' | '\u{1e9e}' => __out.push_str("ss"),
            '\u{fb00}' => __out.push_str("ff"),
            '\u{fb01}' => __out.push_str("fi"),
            '\u{fb02}' => __out.push_str("fl"),
            '\u{fb03}' => __out.push_str("ffi"),
            '\u{fb04}' => __out.push_str("ffl"),
            '\u{fb05}' | '\u{fb06}' => __out.push_str("st"),
            _ => __out.extend(__c.to_lowercase()),
        }
    }
    __out
}

// from __future__ import annotations (compile-time only)

pub const CENTER_ORDER: (i64, i64, i64, i64, i64, i64, i64) = (3, 2, 4, 1, 5, 0, 6);

// UNIMPLEMENTED: return type of `new_board` cannot be determined uniquely from its return statements (core/game/connect4/connect4.py:14:0)

pub fn opponent(player: String) -> String {
    if player == RED {
        YELLOW
    } else {
        RED
    }
}

// UNIMPLEMENTED: function `drop_row` has unannotated parameter(s): board (core/game/connect4/connect4.py:22:0)

// UNIMPLEMENTED: function `legal_moves` has unannotated parameter(s): board (core/game/connect4/connect4.py:30:0)

// UNIMPLEMENTED: function `drop` has unannotated parameter(s): board (core/game/connect4/connect4.py:34:0)

// UNIMPLEMENTED: function `is_win_at` has unannotated parameter(s): board, player (core/game/connect4/connect4.py:42:0)

// UNIMPLEMENTED: function `winner` has unannotated parameter(s): board (core/game/connect4/connect4.py:56:0)

// UNIMPLEMENTED: function `is_full` has unannotated parameter(s): board (core/game/connect4/connect4.py:65:0)

pub fn _window_score(window: String, player: String, foe: String) -> f64 {
    let mut mine = __xlate_str_count(&window, &player);
    let mut theirs = __xlate_str_count(&window, &foe);
    let mut empty = __xlate_str_count(&window, &EMPTY);
    if mine == 4 {
        return 100000.0;
    }
    if mine == 3 && empty == 1 {
        return 100.0;
    }
    if mine == 2 && empty == 2 {
        return 10.0;
    }
    if theirs == 3 && empty == 1 {
        return -80.0;
    }
    if theirs == 2 && empty == 2 {
        return -8.0;
    }
    0.0
}

// UNIMPLEMENTED: function `_evaluate` has unannotated parameter(s): board (core/game/connect4/connect4.py:86:0)

// UNIMPLEMENTED: function `_minimax` has unannotated parameter(s): board, depth (core/game/connect4/connect4.py:108:0)

// UNIMPLEMENTED: function `choose_ai_move` has unannotated parameter(s): board (core/game/connect4/connect4.py:140:0)

pub fn main() {
    let (mut COLS, mut ROWS) = (7, 6);
    let (mut EMPTY, mut RED, mut YELLOW) = (".".to_string(), "🔴".to_string(), "🟡".to_string());
}
