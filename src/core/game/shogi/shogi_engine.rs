//!
//! Shogi Game Engine
//! Supports basic rules including drops, promotion, nifu (two pawns), and simple check detection.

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
        !(PieceType::GOLD, PieceType::KING).contains(&self.r#type)
    }
}

pub struct ShogiGame {}
impl ShogiGame {
    pub fn new() -> Self {
        // UNIMPLEMENTED: annotated assignment target is unsupported (core/game/shogi/shogi_engine.py:54:8)
        // UNIMPLEMENTED: annotated assignment target is unsupported (core/game/shogi/shogi_engine.py:55:8)
        // UNIMPLEMENTED: annotated assignment target is unsupported (core/game/shogi/shogi_engine.py:59:8)
        // UNIMPLEMENTED: annotated assignment target is unsupported (core/game/shogi/shogi_engine.py:60:8)
        self._setup_initial();
        Self {}
    }
    pub fn _setup_initial(&self) {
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
            // UNIMPLEMENTED: assignment target is unsupported (core/game/shogi/shogi_engine.py:73:12)
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/game/shogi/shogi_engine.py:82:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/game/shogi/shogi_engine.py:83:8)
        for f in 0..9 {
            // UNIMPLEMENTED: assignment target is unsupported (core/game/shogi/shogi_engine.py:87:12)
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
            // UNIMPLEMENTED: assignment target is unsupported (core/game/shogi/shogi_engine.py:95:12)
        }
        // UNIMPLEMENTED: assignment target is unsupported (core/game/shogi/shogi_engine.py:98:8)
        // UNIMPLEMENTED: assignment target is unsupported (core/game/shogi/shogi_engine.py:99:8)
        for f in 0..9 {
            // UNIMPLEMENTED: assignment target is unsupported (core/game/shogi/shogi_engine.py:103:12)
        }
    }
    // UNIMPLEMENTED: function _generate_moves: return type annotation has no Rust equivalent in v1 (core/game/shogi/shogi_engine.py:105:4)
    pub fn can_promote(&self, piece: Piece, from_rank: i64, to_rank: i64) -> bool {
        if !(piece.is_promotable()) || piece.promoted {
            return false;
        }
        let mut zone = if piece.color == Color::SENTE {
            (0..3).collect::<Vec<i64>>()
        } else {
            (6..9).collect::<Vec<i64>>()
        };
        zone.contains(&from_rank) || zone.contains(&to_rank)
    }
    pub fn is_nifu(&self, color: Color, file: i64) -> bool {
        for r in 0..9 {
            let mut p = self.board[r as usize][file as usize];
            if p && p.color == color && p.r#type == PieceType::PAWN && !(p.promoted) {
                return true;
            }
        }
        false
    }
    // UNIMPLEMENTED: function get_drop_squares: return type annotation has no Rust equivalent in v1 (core/game/shogi/shogi_engine.py:184:4)
    // UNIMPLEMENTED: function `_apply_move_unchecked` has unannotated parameter(s): from_pos, to_pos, promote, drop_type (core/game/shogi/shogi_engine.py:209:4)
    // UNIMPLEMENTED: function `_move_is_legal` has unannotated parameter(s): from_pos, to_pos, promote, drop_type, validate_uchifuzume (core/game/shogi/shogi_engine.py:242:4)
    // UNIMPLEMENTED: function `make_move` has unannotated parameter(s): from_pos, to_pos (core/game/shogi/shogi_engine.py:279:4)
    // UNIMPLEMENTED: function `is_square_attacked` has unannotated parameter(s): position (core/game/shogi/shogi_engine.py:286:4)
    pub fn is_in_check(&self, color: Color) -> bool {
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
    // UNIMPLEMENTED: function `has_legal_move` has unannotated parameter(s): validate_uchifuzume (core/game/shogi/shogi_engine.py:304:4)
    // UNIMPLEMENTED: function `is_checkmate` has unannotated parameter(s): validate_uchifuzume (core/game/shogi/shogi_engine.py:329:4)
    // UNIMPLEMENTED: function legal_destinations: return type annotation has no Rust equivalent in v1 (core/game/shogi/shogi_engine.py:333:4)
    // UNIMPLEMENTED: function get_selectable_pieces: return type annotation has no Rust equivalent in v1 (core/game/shogi/shogi_engine.py:355:4)
    // UNIMPLEMENTED: function get_legal_selectable_pieces: return type annotation has no Rust equivalent in v1 (core/game/shogi/shogi_engine.py:365:4)
    // UNIMPLEMENTED: function get_hand_pieces: return type annotation has no Rust equivalent in v1 (core/game/shogi/shogi_engine.py:379:4)
}

fn main() {}
