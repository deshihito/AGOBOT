//!
//! Shogi Game Engine
//! Supports basic rules including drops, promotion, nifu (two pawns), and simple check detection.

use std::collections::HashMap;

use serde_json::Value;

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
fn __xlate_index<T: Clone>(xs: &[T], idx: i64) -> T {
    let len = xs.len() as i64;
    let i = if idx < 0 { len + idx } else { idx };
    if i < 0 || i >= len {
        __xlate_raise("IndexError", "list index out of range".to_string());
    }
    xs[i as usize].clone()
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

// import dataclasses (mapped)

// typing import (List, Optional, Tuple, Dict) (erased)

// import copy (mapped)

// UNIMPLEMENTED: import `enum` has no Rust mapping (core/game/shogi/shogi_engine.py:8:0)

// UNIMPLEMENTED: class Color: inheritance from enum.Enum is not supported in v1 (core/game/shogi/shogi_engine.py:10:0)

// UNIMPLEMENTED: class PieceType: inheritance from enum.Enum is not supported in v1 (core/game/shogi/shogi_engine.py:14:0)

pub fn __data_PROMOTED() -> &'static Value {
    static DATA: std::sync::OnceLock<Value> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        serde_json::Value::Object(
            vec![
                (
                    (PieceType::PAWN).to_string(),
                    serde_json::to_value(&("と")).unwrap(),
                ),
                (
                    (PieceType::LANCE).to_string(),
                    serde_json::to_value(&("成香")).unwrap(),
                ),
                (
                    (PieceType::KNIGHT).to_string(),
                    serde_json::to_value(&("成桂")).unwrap(),
                ),
                (
                    (PieceType::SILVER).to_string(),
                    serde_json::to_value(&("成銀")).unwrap(),
                ),
                (
                    (PieceType::BISHOP).to_string(),
                    serde_json::to_value(&("馬")).unwrap(),
                ),
                (
                    (PieceType::ROOK).to_string(),
                    serde_json::to_value(&("龍")).unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        )
    })
}

#[derive(Clone, Debug, PartialEq)]
pub struct Piece {
    pub r#type: PieceType,
    pub color: Color,
    pub promoted: bool,
}
impl Piece {
    pub fn new(r#type: PieceType, color: Color, promoted: bool) -> Self {
        Self {
            r#type,
            color,
            promoted,
        }
    }
    // UNIMPLEMENTED: return type of `__str__` cannot be determined uniquely from its return statements (core/game/shogi/shogi_engine.py:44:4)
    pub fn is_promotable(&self) -> bool {
        !(PieceType::GOLD.to_string(), PieceType::KING.to_string()).contains(&self.r#type)
    }
}

#[derive(Debug)]
pub struct ShogiGame {
    pub board: Vec<Vec<()>>,
    pub hands: Value,
    pub turn: Color,
    pub move_history: Vec<Value>,
}
impl ShogiGame {
    pub fn new() -> Self {
        let mut __this = Self {
            board: Vec::new(),
            hands: serde_json::Value::Null,
            turn: Color::new(),
            move_history: Vec::new(),
        };
        __this.board = (0..9)
            .collect::<Vec<i64>>()
            .iter()
            .map(|_| {
                (0..9)
                    .collect::<Vec<i64>>()
                    .iter()
                    .map(|_| ())
                    .collect::<Vec<_>>()
            })
            .collect::<Vec<_>>();
        __this.hands = serde_json::Value::Object(
            vec![
                (
                    (Color::SENTE).to_string(),
                    serde_json::to_value(
                        &(PieceType
                            .into_iter()
                            .map(|pt| (pt, 0))
                            .collect::<std::collections::HashMap<_, _>>()),
                    )
                    .unwrap(),
                ),
                (
                    (Color::GOTE).to_string(),
                    serde_json::to_value(
                        &(PieceType
                            .into_iter()
                            .map(|pt| (pt, 0))
                            .collect::<std::collections::HashMap<_, _>>()),
                    )
                    .unwrap(),
                ),
            ]
            .into_iter()
            .collect(),
        );
        __this.turn = Color::SENTE;
        __this.move_history = vec![];
        __this._setup_initial();
        __this
    }
    pub fn _setup_initial(&mut self) {
        let mut sente_back = vec![
            PieceType::LANCE.to_string(),
            PieceType::KNIGHT.to_string(),
            PieceType::SILVER.to_string(),
            PieceType::GOLD.to_string(),
            PieceType::KING.to_string(),
            PieceType::GOLD.to_string(),
            PieceType::SILVER.to_string(),
            PieceType::KNIGHT.to_string(),
            PieceType::LANCE.to_string(),
        ];
        for (f, pt) in sente_back
            .iter()
            .cloned()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            self.board[8 as usize][f as usize] = Piece::new(pt, Color::SENTE, false);
        }
        self.board[7 as usize][1 as usize] = Piece::new(PieceType::BISHOP, Color::SENTE, false);
        self.board[7 as usize][7 as usize] = Piece::new(PieceType::ROOK, Color::SENTE, false);
        for f in 0..9 {
            self.board[6 as usize][f as usize] = Piece::new(PieceType::PAWN, Color::SENTE, false);
        }
        let mut gote_back = vec![
            PieceType::LANCE.to_string(),
            PieceType::KNIGHT.to_string(),
            PieceType::SILVER.to_string(),
            PieceType::GOLD.to_string(),
            PieceType::KING.to_string(),
            PieceType::GOLD.to_string(),
            PieceType::SILVER.to_string(),
            PieceType::KNIGHT.to_string(),
            PieceType::LANCE.to_string(),
        ];
        for (f, pt) in gote_back
            .iter()
            .cloned()
            .enumerate()
            .map(|(__i, __x)| (__i as i64 + 0, __x))
        {
            self.board[0 as usize][f as usize] = Piece::new(pt, Color::GOTE, false);
        }
        self.board[1 as usize][1 as usize] = Piece::new(PieceType::ROOK, Color::GOTE, false);
        self.board[1 as usize][7 as usize] = Piece::new(PieceType::BISHOP, Color::GOTE, false);
        for f in 0..9 {
            self.board[2 as usize][f as usize] = Piece::new(PieceType::PAWN, Color::GOTE, false);
        }
    }
    pub fn _generate_moves<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!(
            "UNIMPLEMENTED: method `_generate_moves` return type annotation has no Rust equivalent"
        )
    }
    pub fn can_promote(&mut self, piece: Piece, from_rank: i64, to_rank: i64) -> bool {
        if !(piece.is_promotable()) || piece.promoted {
            return false;
        }
        let mut zone = if piece.color == Color::SENTE {
            (0..3).collect::<Vec<i64>>()
        } else {
            (6..9).collect::<Vec<i64>>()
        };
        zone.contains(&(from_rank)) || zone.contains(&(to_rank))
    }
    pub fn is_nifu(&mut self, color: Color, file: i64) -> bool {
        for r in 0..9 {
            let mut p = __xlate_index(&__xlate_index(&self.board, r as i64), file as i64);
            if ({
                let __v = (p).clone();
                if false {
                    {
                        let __v = (p.color == color).clone();
                        if __v {
                            {
                                let __v = (p.r#type == PieceType::PAWN).clone();
                                if __v {
                                    Some(!(p.promoted))
                                } else {
                                    Some(__v)
                                }
                            }
                        } else {
                            Some(__v)
                        }
                    }
                } else {
                    {
                        let _ = (__v);
                        None
                    }
                }
            })
            .is_some()
            {
                return true;
            }
        }
        false
    }
    pub fn get_drop_squares<__T0>(&mut self, __arg0: __T0) {
        todo!("UNIMPLEMENTED: method `get_drop_squares` return type annotation has no Rust equivalent")
    }
    pub fn _apply_move_unchecked<__T0, __T1, __T2, __T3>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
    ) {
        todo!("UNIMPLEMENTED: method `_apply_move_unchecked` has unannotated parameter `from_pos`")
    }
    pub fn _move_is_legal<__T0, __T1, __T2, __T3, __T4>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
        __arg4: __T4,
    ) -> bool {
        todo!("UNIMPLEMENTED: method `_move_is_legal` has unannotated parameter `from_pos`")
    }
    pub fn make_move<__T0, __T1, __T2, __T3>(
        &mut self,
        __arg0: __T0,
        __arg1: __T1,
        __arg2: __T2,
        __arg3: __T3,
    ) -> bool {
        todo!("UNIMPLEMENTED: method `make_move` has unannotated parameter `from_pos`")
    }
    pub fn is_square_attacked<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) -> bool {
        todo!("UNIMPLEMENTED: method `is_square_attacked` has unannotated parameter `position`")
    }
    pub fn is_in_check(&mut self, color: Color) -> bool {
        let mut king =
            todo!("UNIMPLEMENTED: comprehensions with multiple generators are not supported")
                .into_iter()
                .next()
                .unwrap_or(());
        king.is_some()
            && self.is_square_attacked(
                king,
                if color == Color::SENTE {
                    Color::GOTE
                } else {
                    Color::SENTE
                },
            )
    }
    pub fn has_legal_move(&mut self, color: Option<Color>, validate_uchifuzume: bool) -> bool {
        color = Some({
            let __v = (color).clone();
            if __v.is_some() {
                __v.unwrap()
            } else {
                self.turn
            }
        });
        let mut original_turn = self.turn;
        self.turn = color;
        {
            __xlate_install_exc_hook();
            let mut __try_ret_1: Option<bool> = None;
            let mut __try_pend_2: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_0 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                    for r in 0..9 {
                        for f in 0..9 {
                            let mut piece =
                                __xlate_index(&__xlate_index(&self.board, r as i64), f as i64);
                            if !({
                                let _ = (piece);
                                false
                            }) || piece.color != color
                            {
                                continue;
                            }
                            for dest in self._generate_moves(r, f) {
                                if self._move_is_legal((r, f), dest, false, (), validate_uchifuzume)
                                {
                                    return Some(true);
                                }
                                if self.can_promote(piece, r, __xlate_str_index(&dest, 0 as i64))
                                    && self._move_is_legal(
                                        (r, f),
                                        dest,
                                        true,
                                        (),
                                        validate_uchifuzume,
                                    )
                                {
                                    return Some(true);
                                }
                            }
                        }
                    }
                    for piece_type in self.get_hand_pieces() {
                        for dest in self.get_drop_squares(piece_type) {
                            if self._move_is_legal((), dest, false, piece_type, validate_uchifuzume)
                            {
                                return Some(true);
                            }
                        }
                    }
                    return Some(false);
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
                    __try_pend_2 = Some(__payload);
                }
            }
            self.turn = original_turn;
            if let Some(__p) = __try_pend_2 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_1 {
                return __v;
            }
        }
        unreachable!();
    }
    pub fn is_checkmate(&mut self, color: Option<Color>, validate_uchifuzume: bool) -> bool {
        color = Some({
            let __v = (color).clone();
            if __v.is_some() {
                __v.unwrap()
            } else {
                self.turn
            }
        });
        self.is_in_check((color).unwrap()) && !(self.has_legal_move(color, validate_uchifuzume))
    }
    pub fn legal_destinations<__T0, __T1>(&mut self, __arg0: __T0, __arg1: __T1) {
        todo!("UNIMPLEMENTED: method `legal_destinations` return type annotation has no Rust equivalent")
    }
    pub fn get_selectable_pieces(&mut self) {
        todo!("UNIMPLEMENTED: method `get_selectable_pieces` return type annotation has no Rust equivalent")
    }
    pub fn get_legal_selectable_pieces(&mut self) {
        todo!("UNIMPLEMENTED: method `get_legal_selectable_pieces` return type annotation has no Rust equivalent")
    }
    pub fn get_hand_pieces(&mut self) {
        todo!(
            "UNIMPLEMENTED: method `get_hand_pieces` return type annotation has no Rust equivalent"
        )
    }
}

fn main() {}
