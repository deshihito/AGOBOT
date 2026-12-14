//!
//! Shogi Game Engine
//! Supports basic rules including drops, promotion, nifu (two pawns), and simple check detection.

use std::collections::HashMap;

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
        "Forbidden" | "NotFound" => Some("HTTPException"),
        "HTTPException" | "RateLimited" | "GatewayNotFound" => Some("DiscordException"),
        "ClientException" | "CommandError" | "ExtensionError" => Some("DiscordException"),
        "InteractionResponded"
        | "LoginFailure"
        | "ConnectionClosed"
        | "PrivilegedIntentsRequired"
        | "InvalidData" => Some("ClientException"),
        "ExtensionFailed"
        | "ExtensionNotFound"
        | "NoEntryPointError"
        | "ExtensionAlreadyLoaded"
        | "ExtensionNotLoaded" => Some("ExtensionError"),
        "DiscordException" => Some("Exception"),
        "ClientError" => Some("Exception"),
        "ClientResponseError" | "ClientConnectionError" | "ClientPayloadError" => {
            Some("ClientError")
        }
        "CancelledError" => Some("BaseException"),
        "ParseError" => Some("SyntaxError"),
        "gaierror" => Some("OSError"),
        "HTTPError" => Some("URLError"),
        "URLError" => Some("OSError"),
        "ZoneInfoNotFoundError" => Some("KeyError"),
        "PackageNotFoundError" => Some("ModuleNotFoundError"),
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
        let target = target.rsplit('.').next().unwrap_or(target);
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

// import dataclasses (mapped)

// typing import (List, Optional, Tuple, Dict) (erased)

// import copy (mapped)

// import enum (mapped)

#[derive(Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
pub enum Color {
    SENTE,
    GOTE,
}
impl Color {
    pub fn value(&self) -> i64 {
        match self {
            Self::SENTE => 1,
            Self::GOTE => -1,
        }
    }
    pub fn name(&self) -> String {
        match self {
            Self::SENTE => "SENTE".to_string(),
            Self::GOTE => "GOTE".to_string(),
        }
    }
    pub fn __xlate_from_value(__v: i64) -> Self {
        if __v == 1 {
            return Self::SENTE;
        }
        if __v == -1 {
            return Self::GOTE;
        }
        __xlate_raise("ValueError", format!("{:?} is not a valid Color", __v))
    }
    pub fn __xlate_members() -> Vec<Self> {
        vec![Self::SENTE, Self::GOTE]
    }
    pub fn __xlate_placeholder() -> Self {
        Self::SENTE
    }
}
impl std::fmt::Display for Color {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "Color.{}", self.name())
    }
}
impl std::fmt::Debug for Color {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<Color.{}: {}>", self.name(), self.value())
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Hash, serde::Serialize)]
pub enum PieceType {
    PAWN,
    LANCE,
    KNIGHT,
    SILVER,
    GOLD,
    BISHOP,
    ROOK,
    KING,
}
impl PieceType {
    pub fn value(&self) -> String {
        match self {
            Self::PAWN => "歩".to_string(),
            Self::LANCE => "香".to_string(),
            Self::KNIGHT => "桂".to_string(),
            Self::SILVER => "銀".to_string(),
            Self::GOLD => "金".to_string(),
            Self::BISHOP => "角".to_string(),
            Self::ROOK => "飛".to_string(),
            Self::KING => "王".to_string(),
        }
    }
    pub fn name(&self) -> String {
        match self {
            Self::PAWN => "PAWN".to_string(),
            Self::LANCE => "LANCE".to_string(),
            Self::KNIGHT => "KNIGHT".to_string(),
            Self::SILVER => "SILVER".to_string(),
            Self::GOLD => "GOLD".to_string(),
            Self::BISHOP => "BISHOP".to_string(),
            Self::ROOK => "ROOK".to_string(),
            Self::KING => "KING".to_string(),
        }
    }
    pub fn __xlate_from_value(__v: String) -> Self {
        if __v == "歩".to_string() {
            return Self::PAWN;
        }
        if __v == "香".to_string() {
            return Self::LANCE;
        }
        if __v == "桂".to_string() {
            return Self::KNIGHT;
        }
        if __v == "銀".to_string() {
            return Self::SILVER;
        }
        if __v == "金".to_string() {
            return Self::GOLD;
        }
        if __v == "角".to_string() {
            return Self::BISHOP;
        }
        if __v == "飛".to_string() {
            return Self::ROOK;
        }
        if __v == "王".to_string() {
            return Self::KING;
        }
        __xlate_raise("ValueError", format!("{:?} is not a valid PieceType", __v))
    }
    pub fn __xlate_members() -> Vec<Self> {
        vec![
            Self::PAWN,
            Self::LANCE,
            Self::KNIGHT,
            Self::SILVER,
            Self::GOLD,
            Self::BISHOP,
            Self::ROOK,
            Self::KING,
        ]
    }
    pub fn __xlate_placeholder() -> Self {
        Self::PAWN
    }
}
impl std::fmt::Display for PieceType {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "PieceType.{}", self.name())
    }
}
impl std::fmt::Debug for PieceType {
    fn fmt(&self, __f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(__f, "<PieceType.{}: '{}'>", self.name(), self.value())
    }
}

pub fn __data_PROMOTED() -> &'static HashMap<PieceType, String> {
    static DATA: std::sync::OnceLock<HashMap<PieceType, String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (PieceType::PAWN, "と".to_string()),
            (PieceType::LANCE, "成香".to_string()),
            (PieceType::KNIGHT, "成桂".to_string()),
            (PieceType::SILVER, "成銀".to_string()),
            (PieceType::BISHOP, "馬".to_string()),
            (PieceType::ROOK, "龍".to_string()),
        ])
    })
}

#[derive(Clone, Debug, PartialEq, serde::Serialize)]
pub struct Piece {
    pub r#type: PieceType,
    pub color: Color,
    pub promoted: bool,
}
impl Piece {
    pub fn __xlate_placeholder() -> Self {
        Self {
            r#type: PieceType::__xlate_placeholder(),
            color: Color::__xlate_placeholder(),
            promoted: false,
        }
    }
    pub fn new(r#type: PieceType, color: Color, promoted: bool) -> Self {
        Self {
            r#type,
            color,
            promoted,
        }
    }
    pub fn __str__(&self) -> String {
        if (self.promoted && __data_PROMOTED().contains_key(&self.r#type)) {
            return (__data_PROMOTED())
                .get(&self.r#type)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", self.r#type)))
                .clone();
        }
        self.r#type.value().clone()
    }
    pub fn is_promotable(&self) -> bool {
        !{
            let __in_lhs = self.r#type;
            let __in_t = (PieceType::GOLD, PieceType::KING);
            __in_t.0 == __in_lhs || __in_t.1 == __in_lhs
        }
    }
}

#[derive(Clone, Debug, serde::Serialize)]
pub struct ShogiGame {
    pub board: Vec<Vec<Option<Piece>>>,
    pub hands: HashMap<Color, HashMap<PieceType, i64>>,
    pub turn: Color,
    pub move_history: Vec<String>,
}
impl ShogiGame {
    pub fn __xlate_placeholder() -> Self {
        Self {
            board: Vec::new(),
            hands: std::collections::HashMap::new(),
            turn: Color::__xlate_placeholder(),
            move_history: Vec::new(),
        }
    }
    pub fn new() -> Self {
        self._setup_initial();
        Self {
            board: (0..9)
                .collect::<Vec<i64>>()
                .iter()
                .map(|_| {
                    (0..9)
                        .collect::<Vec<i64>>()
                        .iter()
                        .map(|_| ())
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>(),
            hands: HashMap::from([
                (
                    Color::SENTE,
                    PieceType::__xlate_members()
                        .into_iter()
                        .map(|pt| (pt, 0))
                        .collect::<std::collections::HashMap<_, _>>(),
                ),
                (
                    Color::GOTE,
                    PieceType::__xlate_members()
                        .into_iter()
                        .map(|pt| (pt, 0))
                        .collect::<std::collections::HashMap<_, _>>(),
                ),
            ]),
            turn: Color::SENTE,
            move_history: Vec::<String>::new(),
        }
    }
    pub fn _setup_initial(&self) {
        let mut sente_back = vec![
            PieceType::LANCE,
            PieceType::KNIGHT,
            PieceType::SILVER,
            PieceType::GOLD,
            PieceType::KING,
            PieceType::GOLD,
            PieceType::SILVER,
            PieceType::KNIGHT,
            PieceType::LANCE,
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
            PieceType::LANCE,
            PieceType::KNIGHT,
            PieceType::SILVER,
            PieceType::GOLD,
            PieceType::KING,
            PieceType::GOLD,
            PieceType::SILVER,
            PieceType::KNIGHT,
            PieceType::LANCE,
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
    pub fn _generate_moves(&self, rank: i64, file: i64) -> Vec<(i64, i64)> {
        let mut piece = __xlate_index(&(__xlate_index(&(self.board), rank as i64)), file as i64);
        if !((piece).as_ref().is_some_and(|__x| true)) {
            return Vec::<(i64, i64)>::new();
        }
        let mut moves = vec![];
        let mut color = piece.clone().unwrap().color;
        let mut fwd = if color == Color::SENTE { -1 } else { 1 };
        let mut add_if_valid = |nr: i64, nf: i64| -> bool {
            if !({
                let __cmp_0 = nr;
                (0 <= __cmp_0) && (__cmp_0 < 9)
            } && {
                let __cmp_1 = nf;
                (0 <= __cmp_1) && (__cmp_1 < 9)
            }) {
                return false;
            }
            let mut target = __xlate_index(&(__xlate_index(&(self.board), nr as i64)), nf as i64);
            if (target.is_none() || target.clone().unwrap().color != color) {
                moves.push((nr, nf));
                return target.is_none();
            }
            false
        };
        let mut pt = piece.clone().unwrap().r#type;
        let mut prom = piece.clone().unwrap().promoted;
        if (pt == PieceType::PAWN && !(prom)) {
            add_if_valid(rank + fwd, file);
        } else if (pt == PieceType::LANCE && !(prom)) {
            let mut r = rank + fwd;
            while {
                let __cmp_2 = r;
                (0 <= __cmp_2) && (__cmp_2 < 9)
            } {
                if !(add_if_valid(r, file)) {
                    break;
                }
                r += fwd;
            }
        } else if (pt == PieceType::KNIGHT && !(prom)) {
            for df in vec![-1, 1] {
                add_if_valid(rank + 2 * fwd, file + df);
            }
        } else if (pt == PieceType::SILVER && !(prom)) {
            for (dr, df) in vec![(fwd, 0), (fwd, -1), (fwd, 1), (-fwd, -1), (-fwd, 1)] {
                add_if_valid(rank + dr, file + df);
            }
        } else if (pt == PieceType::GOLD
            || (prom && {
                let __in_lhs = pt;
                let __in_t = (
                    PieceType::PAWN,
                    PieceType::LANCE,
                    PieceType::KNIGHT,
                    PieceType::SILVER,
                );
                __in_t.0 == __in_lhs
                    || __in_t.1 == __in_lhs
                    || __in_t.2 == __in_lhs
                    || __in_t.3 == __in_lhs
            }))
        {
            for (dr, df) in vec![(fwd, 0), (fwd, -1), (fwd, 1), (0, -1), (0, 1), (-fwd, 0)] {
                add_if_valid(rank + dr, file + df);
            }
        } else if pt == PieceType::KING {
            for dr in vec![-1, 0, 1] {
                for df in vec![-1, 0, 1] {
                    if (dr != 0 || df != 0) {
                        add_if_valid(rank + dr, file + df);
                    }
                }
            }
        } else if pt == PieceType::BISHOP {
            for (dr, df) in vec![(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (mut r, mut f) = (rank + dr, file + df);
                while add_if_valid(r, f) {
                    r += dr;
                    f += df;
                }
            }
            if prom {
                for (dr, df) in vec![(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    add_if_valid(rank + dr, file + df);
                }
            }
        } else if pt == PieceType::ROOK {
            for (dr, df) in vec![(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (mut r, mut f) = (rank + dr, file + df);
                while add_if_valid(r, f) {
                    r += dr;
                    f += df;
                }
            }
            if prom {
                for (dr, df) in vec![(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    add_if_valid(rank + dr, file + df);
                }
            }
        }
        moves
    }
    pub fn can_promote(&self, piece: Piece, from_rank: i64, to_rank: i64) -> bool {
        if (!(piece.clone().unwrap().is_promotable()) || piece.clone().unwrap().promoted) {
            return false;
        }
        let mut zone = if piece.clone().unwrap().color == Color::SENTE {
            (0..3).collect::<Vec<i64>>()
        } else {
            (6..9).collect::<Vec<i64>>()
        };
        (zone.contains(&(from_rank)) || zone.contains(&(to_rank)))
    }
    pub fn is_nifu(&self, color: Color, file: i64) -> bool {
        for r in 0..9 {
            let mut p = __xlate_index(&(__xlate_index(&(self.board), r as i64)), file as i64);
            if {
                let __v = (p).clone();
                if (__v).as_ref().is_some_and(|__x| true) {
                    {
                        let __v = (p.clone().unwrap().color == color).clone();
                        if __v {
                            {
                                let __v = (p.clone().unwrap().r#type == PieceType::PAWN).clone();
                                if __v {
                                    !(p.clone().unwrap().promoted)
                                } else {
                                    __v
                                }
                            }
                        } else {
                            __v
                        }
                    }
                } else {
                    __v
                }
            } {
                return true;
            }
        }
        false
    }
    pub fn get_drop_squares(&self, piece_type: PieceType) -> Vec<(i64, i64)> {
        let mut squares = vec![];
        for r in 0..9 {
            for f in 0..9 {
                if __xlate_index(&(__xlate_index(&(self.board), r as i64)), f as i64).is_some() {
                    continue;
                }
                if piece_type == PieceType::PAWN {
                    if self.is_nifu(self.turn, f) {
                        continue;
                    }
                    if ((self.turn == Color::SENTE && r == 0)
                        || (self.turn == Color::GOTE && r == 8))
                    {
                        continue;
                    }
                } else if piece_type == PieceType::LANCE {
                    if ((self.turn == Color::SENTE && r == 0)
                        || (self.turn == Color::GOTE && r == 8))
                    {
                        continue;
                    }
                } else if piece_type == PieceType::KNIGHT {
                    if (self.turn == Color::SENTE && r <= 1) {
                        continue;
                    }
                    if (self.turn == Color::GOTE && r >= 7) {
                        continue;
                    }
                }
                squares.push((r, f));
            }
        }
        squares
    }
    pub fn _apply_move_unchecked(
        &self,
        from_pos: Option<(i64, i64)>,
        to_pos: (i64, i64),
        promote: bool,
        drop_type: Option<PieceType>,
    ) {
        let (mut tr, mut tf) = to_pos;
        if (drop_type).as_ref().is_some_and(|__x| true) {
            self.board[tr as usize][tf as usize] =
                Piece::new(drop_type.clone().unwrap(), self.turn, false);
            {
                let __v = 1;
                let __slot = (self.hands)
                    .get(&self.turn)
                    .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", self.turn)))
                    .clone()
                    .get_mut(&drop_type.clone().unwrap())
                    .unwrap_or_else(|| __xlate_raise("KeyError", "key not found".to_string()));
                *__slot -= __v;
            }
        } else {
            let (mut fr, mut ff) = (from_pos).expect("cannot unpack NoneType");
            let mut piece = __xlate_index(&(__xlate_index(&(self.board), fr as i64)), ff as i64);
            let mut captured = __xlate_index(&(__xlate_index(&(self.board), tr as i64)), tf as i64);
            if (captured).as_ref().is_some_and(|__x| true) {
                let mut cap_type = captured.clone().unwrap().r#type;
                {
                    let __v = 1;
                    let __slot = (self.hands)
                        .get(&self.turn)
                        .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", self.turn)))
                        .clone()
                        .get_mut(&cap_type)
                        .unwrap_or_else(|| __xlate_raise("KeyError", "key not found".to_string()));
                    *__slot += __v;
                }
            }
            self.board[tr as usize][tf as usize] = piece;
            self.board[fr as usize][ff as usize] = ();
            let mut force = false;
            if ((piece)
                .as_ref()
                .expect("NoneType has no attribute")
                .r#type
                .clone()
                == PieceType::PAWN
                && !((piece)
                    .as_ref()
                    .expect("NoneType has no attribute")
                    .promoted))
            {
                if (((piece)
                    .as_ref()
                    .expect("NoneType has no attribute")
                    .color
                    .clone()
                    == Color::SENTE
                    && tr == 0)
                    || ((piece)
                        .as_ref()
                        .expect("NoneType has no attribute")
                        .color
                        .clone()
                        == Color::GOTE
                        && tr == 8))
                {
                    force = true;
                }
            } else if ((piece)
                .as_ref()
                .expect("NoneType has no attribute")
                .r#type
                .clone()
                == PieceType::LANCE
                && !((piece)
                    .as_ref()
                    .expect("NoneType has no attribute")
                    .promoted))
            {
                if (((piece)
                    .as_ref()
                    .expect("NoneType has no attribute")
                    .color
                    .clone()
                    == Color::SENTE
                    && tr == 0)
                    || ((piece)
                        .as_ref()
                        .expect("NoneType has no attribute")
                        .color
                        .clone()
                        == Color::GOTE
                        && tr == 8))
                {
                    force = true;
                }
            } else if ((piece)
                .as_ref()
                .expect("NoneType has no attribute")
                .r#type
                .clone()
                == PieceType::KNIGHT
                && !((piece)
                    .as_ref()
                    .expect("NoneType has no attribute")
                    .promoted))
            {
                if ((piece)
                    .as_ref()
                    .expect("NoneType has no attribute")
                    .color
                    .clone()
                    == Color::SENTE
                    && tr <= 1)
                {
                    force = true;
                }
                if ((piece)
                    .as_ref()
                    .expect("NoneType has no attribute")
                    .color
                    .clone()
                    == Color::GOTE
                    && tr >= 7)
                {
                    force = true;
                }
            }
            if (force || (promote && self.can_promote((piece).unwrap(), fr, tr))) {
                piece.promoted = true;
            }
        }
        self.turn = if self.turn == Color::SENTE {
            Color::GOTE
        } else {
            Color::SENTE
        };
    }
    pub fn _move_is_legal(
        &self,
        from_pos: Option<(i64, i64)>,
        to_pos: (i64, i64),
        promote: bool,
        drop_type: Option<PieceType>,
        validate_uchifuzume: bool,
    ) -> bool {
        let (mut tr, mut tf) = to_pos;
        if !({
            let __cmp_3 = tr;
            (0 <= __cmp_3) && (__cmp_3 < 9)
        } && {
            let __cmp_4 = tf;
            (0 <= __cmp_4) && (__cmp_4 < 9)
        }) {
            return false;
        }
        if (drop_type).as_ref().is_some_and(|__x| true) {
            if (!({
                let _ = &drop_type.clone().unwrap();
                true
            }) || ((self.hands)
                .get(&self.turn)
                .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", self.turn)))
                .clone())
            .get(&drop_type.clone().unwrap())
            .unwrap_or_else(|| {
                __xlate_raise("KeyError", format!("{:?}", drop_type.clone().unwrap()))
            })
            .clone()
                <= 0)
            {
                return false;
            }
            if (__xlate_index(&(__xlate_index(&(self.board), tr as i64)), tf as i64).is_some()
                || !self
                    .get_drop_squares(drop_type.clone().unwrap())
                    .contains(&((tr, tf))))
            {
                return false;
            }
        } else {
            if from_pos.is_none() {
                return false;
            }
            let (mut fr, mut ff) = from_pos.clone().unwrap();
            if !({
                let __cmp_5 = fr;
                (0 <= __cmp_5) && (__cmp_5 < 9)
            } && {
                let __cmp_6 = ff;
                (0 <= __cmp_6) && (__cmp_6 < 9)
            }) {
                return false;
            }
            let mut piece = __xlate_index(&(__xlate_index(&(self.board), fr as i64)), ff as i64);
            let mut target = __xlate_index(&(__xlate_index(&(self.board), tr as i64)), tf as i64);
            if (!((piece).as_ref().is_some_and(|__x| true))
                || piece.clone().unwrap().color != self.turn
                || ({
                    let __v = (target).clone();
                    if (__v).as_ref().is_some_and(|__x| true) {
                        target.clone().unwrap().r#type == PieceType::KING
                    } else {
                        __v
                    }
                }))
            {
                return false;
            }
            if !self._generate_moves(fr, ff).contains(&((tr, tf))) {
                return false;
            }
            if (promote && !(self.can_promote(piece.clone().unwrap(), fr, tr))) {
                return false;
            }
        }
        let mut mover = self.turn;
        let mut trial = self.clone();
        trial._apply_move_unchecked(from_pos, to_pos, promote, drop_type);
        if trial.is_in_check(mover) {
            return false;
        }
        if (drop_type == PieceType::PAWN
            && validate_uchifuzume
            && trial.is_in_check(trial.turn)
            && trial.is_checkmate(Some(trial.turn), false))
        {
            return false;
        }
        true
    }
    pub fn make_move(
        &self,
        from_pos: Option<(i64, i64)>,
        to_pos: (i64, i64),
        promote: bool,
        drop_type: Option<PieceType>,
    ) -> bool {
        if !(self._move_is_legal(from_pos, to_pos, promote, drop_type, true)) {
            return false;
        }
        self._apply_move_unchecked(from_pos, to_pos, promote, drop_type);
        true
    }
    pub fn is_square_attacked(&self, position: (i64, i64), by_color: Color) -> bool {
        for r in 0..9 {
            for f in 0..9 {
                let mut piece = __xlate_index(&(__xlate_index(&(self.board), r as i64)), f as i64);
                if {
                    let __v = (piece).clone();
                    if (__v).as_ref().is_some_and(|__x| true) {
                        {
                            let __v = (piece.clone().unwrap().color == by_color).clone();
                            if __v {
                                self._generate_moves(r, f).contains(&(position))
                            } else {
                                __v
                            }
                        }
                    } else {
                        __v
                    }
                } {
                    return true;
                }
            }
        }
        false
    }
    pub fn is_in_check(&self, color: Color) -> bool {
        let mut king = todo!("UNIMPLEMENTED: generator expressions with multiple generators are not supported (laziness/short-circuit semantics are not modelled)").into_iter().next();
        (king.is_some()
            && self.is_square_attacked(
                king,
                if color == Color::SENTE {
                    Color::GOTE
                } else {
                    Color::SENTE
                },
            ))
    }
    pub fn has_legal_move(&self, mut color: Option<Color>, validate_uchifuzume: bool) -> bool {
        color = Some({
            let __v = (color).clone();
            if (__v).as_ref().is_some_and(|__x| true) {
                __v.unwrap()
            } else {
                self.turn
            }
        });
        let mut original_turn = self.turn;
        self.turn = color.clone().unwrap().clone();
        {
            __xlate_install_exc_hook();
            let mut __try_ret_8: Option<bool> = None;
            let mut __try_pend_9: Option<Box<dyn std::any::Any + Send>> = None;
            let __try_res_7 =
                std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| -> Option<bool> {
                    for r in 0..9 {
                        for f in 0..9 {
                            let mut piece =
                                __xlate_index(&(__xlate_index(&(self.board), r as i64)), f as i64);
                            if (!((piece).as_ref().is_some_and(|__x| true))
                                || piece.clone().unwrap().color != color.clone().unwrap())
                            {
                                continue;
                            }
                            for dest in self._generate_moves(r, f) {
                                if self._move_is_legal(
                                    Some((r, f)),
                                    dest,
                                    false,
                                    { None },
                                    validate_uchifuzume,
                                ) {
                                    return Some(true);
                                }
                                if (self.can_promote(piece.clone().unwrap(), r, (dest).0)
                                    && self._move_is_legal(
                                        Some((r, f)),
                                        dest,
                                        true,
                                        { None },
                                        validate_uchifuzume,
                                    ))
                                {
                                    return Some(true);
                                }
                            }
                        }
                    }
                    for piece_type in self.get_hand_pieces() {
                        for dest in self.get_drop_squares(piece_type) {
                            if self._move_is_legal(
                                { None },
                                dest,
                                false,
                                Some(piece_type),
                                validate_uchifuzume,
                            ) {
                                return Some(true);
                            }
                        }
                    }
                    return Some(false);
                    None
                }));
            match __try_res_7 {
                Ok(__r) => {
                    if __r.is_some() {
                        __try_ret_8 = __r;
                    } else {
                    }
                }
                Err(__payload) => {
                    __try_pend_9 = Some(__payload);
                }
            }
            self.turn = original_turn.clone();
            if let Some(__p) = __try_pend_9 {
                std::panic::resume_unwind(__p);
            }
            if let Some(__v) = __try_ret_8 {
                return __v;
            }
        }
        unreachable!();
    }
    pub fn is_checkmate(&self, mut color: Option<Color>, validate_uchifuzume: bool) -> bool {
        color = Some({
            let __v = (color.clone().unwrap()).clone();
            if {
                let _ = &(__v);
                true
            } {
                __v
            } else {
                self.turn
            }
        });
        (self.is_in_check(color.clone().unwrap())
            && !(self.has_legal_move(Some(color.clone().unwrap()), validate_uchifuzume)))
    }
    pub fn legal_destinations(&self, rank: i64, file: i64) -> Vec<(i64, i64)> {
        if !({
            let __cmp_10 = rank;
            (0 <= __cmp_10) && (__cmp_10 < 9)
        } && {
            let __cmp_11 = file;
            (0 <= __cmp_11) && (__cmp_11 < 9)
        }) {
            return Vec::<(i64, i64)>::new();
        }
        let mut piece = __xlate_index(&(__xlate_index(&(self.board), rank as i64)), file as i64);
        if (!((piece).as_ref().is_some_and(|__x| true))
            || piece.clone().unwrap().color != self.turn)
        {
            return Vec::<(i64, i64)>::new();
        }
        let mut destinations: Vec<(i64, i64)> = Vec::new();
        for dest in self._generate_moves(rank, file) {
            if self._move_is_legal(Some((rank, file)), dest, false, { None }, true) {
                destinations.push(dest.clone());
            } else if (self.can_promote(piece.clone().unwrap(), rank, (dest).0)
                && self._move_is_legal(Some((rank, file)), dest, true, { None }, true))
            {
                destinations.push(dest.clone());
            }
        }
        destinations
    }
    pub fn get_selectable_pieces(&self) -> Vec<(i64, i64)> {
        let mut positions = vec![];
        for r in 0..9 {
            for f in 0..9 {
                let mut p = __xlate_index(&(__xlate_index(&(self.board), r as i64)), f as i64);
                if {
                    let __v = (p).clone();
                    if (__v).as_ref().is_some_and(|__x| true) {
                        {
                            let __v = (p.clone().unwrap().color == self.turn).clone();
                            if __v {
                                self._generate_moves(r, f)
                            } else {
                                __v
                            }
                        }
                    } else {
                        __v
                    }
                } {
                    positions.push((r, f));
                }
            }
        }
        positions
    }
    pub fn get_legal_selectable_pieces(&self) -> Vec<(i64, i64)> {
        let mut positions = vec![];
        for r in 0..9 {
            for f in 0..9 {
                let mut p = __xlate_index(&(__xlate_index(&(self.board), r as i64)), f as i64);
                if {
                    let __v = (p).clone();
                    if (__v).as_ref().is_some_and(|__x| true) {
                        {
                            let __v = (p.clone().unwrap().color == self.turn).clone();
                            if __v {
                                self.legal_destinations(r, f)
                            } else {
                                __v
                            }
                        }
                    } else {
                        __v
                    }
                } {
                    positions.push((r, f));
                }
            }
        }
        positions
    }
    pub fn get_hand_pieces(&self) -> Vec<PieceType> {
        (self.hands)
            .get(&self.turn)
            .unwrap_or_else(|| __xlate_raise("KeyError", format!("{:?}", self.turn)))
            .clone()
            .iter()
            .map(|(__k, __v)| (__k.clone(), __v.clone()))
            .collect::<Vec<_>>()
            .iter()
            .filter_map(|__comp_item| {
                let (pt, cnt) = __comp_item.clone();
                if cnt > 0 {
                    Some(pt)
                } else {
                    None
                }
            })
            .collect::<Vec<_>>()
    }
}

fn main() {}
