//! 将棋エンジン（打ち込み・成り・二歩・王手/詰み判定・打ち歩詰め）と簡易CPU。
//! 元: core/game/shogi/shogi_engine.py ＋ core/game/shogi/cog.py の AI 部
//! （SHOGI_VALUES / _shogi_candidates / _shogi_eval / choose_ai_move）
//!
//! Discord 配線・盤面画像・セッション復旧は対象外。
//! 盤面は原本どおり board[rank][file]（rank 0 = 後手の陣地側、先手は rank 8 側）。
//! 座標は (rank, file) のタプルで表す。

use rand::Rng;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Color {
    Sente,
    Gote,
}

impl Color {
    pub fn opponent(self) -> Color {
        match self {
            Color::Sente => Color::Gote,
            Color::Gote => Color::Sente,
        }
    }
    fn index(self) -> usize {
        match self {
            Color::Sente => 0,
            Color::Gote => 1,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PieceType {
    Pawn,
    Lance,
    Knight,
    Silver,
    Gold,
    Bishop,
    Rook,
    King,
}

impl PieceType {
    /// 原本の enum 定義順（持ち駒の列挙順に使う）
    pub const ALL: [PieceType; 8] = [
        PieceType::Pawn,
        PieceType::Lance,
        PieceType::Knight,
        PieceType::Silver,
        PieceType::Gold,
        PieceType::Bishop,
        PieceType::Rook,
        PieceType::King,
    ];

    fn index(self) -> usize {
        PieceType::ALL.iter().position(|&p| p == self).unwrap()
    }

    /// 駒の表示文字（未成り）。原本 PieceType の値。
    pub fn kanji(self) -> &'static str {
        match self {
            PieceType::Pawn => "歩",
            PieceType::Lance => "香",
            PieceType::Knight => "桂",
            PieceType::Silver => "銀",
            PieceType::Gold => "金",
            PieceType::Bishop => "角",
            PieceType::Rook => "飛",
            PieceType::King => "王",
        }
    }

    /// 成り駒の表示文字。原本 PROMOTED（金・王は無し）。
    pub fn promoted_kanji(self) -> Option<&'static str> {
        match self {
            PieceType::Pawn => Some("と"),
            PieceType::Lance => Some("成香"),
            PieceType::Knight => Some("成桂"),
            PieceType::Silver => Some("成銀"),
            PieceType::Bishop => Some("馬"),
            PieceType::Rook => Some("龍"),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Piece {
    pub piece_type: PieceType,
    pub color: Color,
    pub promoted: bool,
}

impl Piece {
    pub fn new(piece_type: PieceType, color: Color) -> Self {
        Self {
            piece_type,
            color,
            promoted: false,
        }
    }

    /// 表示文字。成っていて成り表示がある駒はそちら。原本 `Piece.__str__`。
    pub fn display(&self) -> &'static str {
        if self.promoted {
            if let Some(s) = self.piece_type.promoted_kanji() {
                return s;
            }
        }
        self.piece_type.kanji()
    }

    pub fn is_promotable(&self) -> bool {
        !matches!(self.piece_type, PieceType::Gold | PieceType::King)
    }
}

pub type Pos = (usize, usize);

#[derive(Debug, Clone)]
pub struct ShogiGame {
    pub board: [[Option<Piece>; 9]; 9],
    /// 持ち駒 [color.index()][piece_type.index()]
    hands: [[u32; 8]; 2],
    pub turn: Color,
    pub move_history: Vec<String>,
}

impl Default for ShogiGame {
    fn default() -> Self {
        Self::new()
    }
}

impl ShogiGame {
    pub fn new() -> Self {
        let mut game = Self {
            board: [[None; 9]; 9],
            hands: [[0; 8]; 2],
            turn: Color::Sente,
            move_history: Vec::new(),
        };
        game.setup_initial();
        game
    }

    /// 空盤面（テスト・局面組み立て用）。原本には無いが、盤面を直接組む
    /// Python 側の利用（board への代入）に対応する。
    pub fn empty() -> Self {
        Self {
            board: [[None; 9]; 9],
            hands: [[0; 8]; 2],
            turn: Color::Sente,
            move_history: Vec::new(),
        }
    }

    fn setup_initial(&mut self) {
        let back = [
            PieceType::Lance,
            PieceType::Knight,
            PieceType::Silver,
            PieceType::Gold,
            PieceType::King,
            PieceType::Gold,
            PieceType::Silver,
            PieceType::Knight,
            PieceType::Lance,
        ];
        for (f, &pt) in back.iter().enumerate() {
            self.board[8][f] = Some(Piece::new(pt, Color::Sente));
            self.board[0][f] = Some(Piece::new(pt, Color::Gote));
        }
        self.board[7][1] = Some(Piece::new(PieceType::Bishop, Color::Sente));
        self.board[7][7] = Some(Piece::new(PieceType::Rook, Color::Sente));
        self.board[1][1] = Some(Piece::new(PieceType::Rook, Color::Gote));
        self.board[1][7] = Some(Piece::new(PieceType::Bishop, Color::Gote));
        for f in 0..9 {
            self.board[6][f] = Some(Piece::new(PieceType::Pawn, Color::Sente));
            self.board[2][f] = Some(Piece::new(PieceType::Pawn, Color::Gote));
        }
    }

    pub fn hand_count(&self, color: Color, pt: PieceType) -> u32 {
        self.hands[color.index()][pt.index()]
    }

    /// 疑似合法手（自玉の王手は考慮しない）。原本 `_generate_moves()`。
    pub fn generate_moves(&self, rank: usize, file: usize) -> Vec<Pos> {
        let piece = match self.board[rank][file] {
            Some(p) => p,
            None => return Vec::new(),
        };
        let mut moves = Vec::new();
        let color = piece.color;
        let fwd: i64 = if color == Color::Sente { -1 } else { 1 };
        let (rank, file) = (rank as i64, file as i64);

        fn add_if_valid(
            board: &[[Option<Piece>; 9]; 9],
            color: Color,
            moves: &mut Vec<Pos>,
            nr: i64,
            nf: i64,
        ) -> bool {
            if !(0..9).contains(&nr) || !(0..9).contains(&nf) {
                return false;
            }
            let target = board[nr as usize][nf as usize];
            match target {
                None => {
                    moves.push((nr as usize, nf as usize));
                    true
                }
                Some(t) if t.color != color => {
                    moves.push((nr as usize, nf as usize));
                    false
                }
                _ => false,
            }
        }

        let pt = piece.piece_type;
        let prom = piece.promoted;
        let gold_like = pt == PieceType::Gold
            || (prom
                && matches!(
                    pt,
                    PieceType::Pawn | PieceType::Lance | PieceType::Knight | PieceType::Silver
                ));
        if pt == PieceType::Pawn && !prom {
            add_if_valid(&self.board, color, &mut moves, rank + fwd, file);
        } else if pt == PieceType::Lance && !prom {
            let mut r = rank + fwd;
            while (0..9).contains(&r) {
                if !add_if_valid(&self.board, color, &mut moves, r, file) {
                    break;
                }
                r += fwd;
            }
        } else if pt == PieceType::Knight && !prom {
            for df in [-1i64, 1] {
                add_if_valid(&self.board, color, &mut moves, rank + 2 * fwd, file + df);
            }
        } else if pt == PieceType::Silver && !prom {
            for (dr, df) in [(fwd, 0), (fwd, -1), (fwd, 1), (-fwd, -1), (-fwd, 1)] {
                add_if_valid(&self.board, color, &mut moves, rank + dr, file + df);
            }
        } else if gold_like {
            for (dr, df) in [(fwd, 0), (fwd, -1), (fwd, 1), (0, -1), (0, 1), (-fwd, 0)] {
                add_if_valid(&self.board, color, &mut moves, rank + dr, file + df);
            }
        } else if pt == PieceType::King {
            for dr in -1i64..=1 {
                for df in -1i64..=1 {
                    if dr != 0 || df != 0 {
                        add_if_valid(&self.board, color, &mut moves, rank + dr, file + df);
                    }
                }
            }
        } else if pt == PieceType::Bishop {
            for (dr, df) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                let (mut r, mut f) = (rank + dr, file + df);
                while add_if_valid(&self.board, color, &mut moves, r, f) {
                    r += dr;
                    f += df;
                }
            }
            if prom {
                for (dr, df) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                    add_if_valid(&self.board, color, &mut moves, rank + dr, file + df);
                }
            }
        } else if pt == PieceType::Rook {
            for (dr, df) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
                let (mut r, mut f) = (rank + dr, file + df);
                while add_if_valid(&self.board, color, &mut moves, r, f) {
                    r += dr;
                    f += df;
                }
            }
            if prom {
                for (dr, df) in [(1, 1), (1, -1), (-1, 1), (-1, -1)] {
                    add_if_valid(&self.board, color, &mut moves, rank + dr, file + df);
                }
            }
        }
        moves
    }

    /// 成れる手かどうか。原本 `can_promote()`。
    pub fn can_promote(&self, piece: Piece, from_rank: usize, to_rank: usize) -> bool {
        if !piece.is_promotable() || piece.promoted {
            return false;
        }
        let in_zone = |r: usize| match piece.color {
            Color::Sente => r < 3,
            Color::Gote => r >= 6,
        };
        in_zone(from_rank) || in_zone(to_rank)
    }

    /// 二歩チェック。原本 `is_nifu()`。
    pub fn is_nifu(&self, color: Color, file: usize) -> bool {
        self.board.iter().any(|row| match row[file] {
            Some(p) => p.color == color && p.piece_type == PieceType::Pawn && !p.promoted,
            None => false,
        })
    }

    /// 現在の手番が piece_type を打てるマス。原本 `get_drop_squares()`。
    pub fn get_drop_squares(&self, piece_type: PieceType) -> Vec<Pos> {
        let mut squares = Vec::new();
        for r in 0..9 {
            for f in 0..9 {
                if self.board[r][f].is_some() {
                    continue;
                }
                match piece_type {
                    PieceType::Pawn => {
                        if self.is_nifu(self.turn, f) {
                            continue;
                        }
                        if (self.turn == Color::Sente && r == 0)
                            || (self.turn == Color::Gote && r == 8)
                        {
                            continue;
                        }
                    }
                    PieceType::Lance => {
                        if (self.turn == Color::Sente && r == 0)
                            || (self.turn == Color::Gote && r == 8)
                        {
                            continue;
                        }
                    }
                    PieceType::Knight => {
                        if self.turn == Color::Sente && r <= 1 {
                            continue;
                        }
                        if self.turn == Color::Gote && r >= 7 {
                            continue;
                        }
                    }
                    _ => {}
                }
                squares.push((r, f));
            }
        }
        squares
    }

    fn apply_move_unchecked(
        &mut self,
        from_pos: Option<Pos>,
        to_pos: Pos,
        promote: bool,
        drop_type: Option<PieceType>,
    ) {
        let (tr, tf) = to_pos;
        if let Some(drop) = drop_type {
            self.board[tr][tf] = Some(Piece::new(drop, self.turn));
            self.hands[self.turn.index()][drop.index()] -= 1;
        } else {
            let (fr, ff) = from_pos.unwrap();
            let mut piece = self.board[fr][ff].unwrap();
            if let Some(captured) = self.board[tr][tf] {
                self.hands[self.turn.index()][captured.piece_type.index()] += 1;
            }
            self.board[tr][tf] = Some(piece);
            self.board[fr][ff] = None;
            let force = !piece.promoted
                && match piece.piece_type {
                    PieceType::Pawn | PieceType::Lance => {
                        (piece.color == Color::Sente && tr == 0)
                            || (piece.color == Color::Gote && tr == 8)
                    }
                    PieceType::Knight => {
                        (piece.color == Color::Sente && tr <= 1)
                            || (piece.color == Color::Gote && tr >= 7)
                    }
                    _ => false,
                };
            if force || (promote && self.can_promote(piece, fr, tr)) {
                piece.promoted = true;
                self.board[tr][tf] = Some(piece);
            }
        }
        self.turn = self.turn.opponent();
    }

    fn move_is_legal(
        &self,
        from_pos: Option<Pos>,
        to_pos: Pos,
        promote: bool,
        drop_type: Option<PieceType>,
        validate_uchifuzume: bool,
    ) -> bool {
        let (tr, tf) = to_pos;
        if tr >= 9 || tf >= 9 {
            return false;
        }
        if let Some(drop) = drop_type {
            if self.hand_count(self.turn, drop) == 0 {
                return false;
            }
            if self.board[tr][tf].is_some() || !self.get_drop_squares(drop).contains(&to_pos) {
                return false;
            }
        } else {
            let (fr, ff) = match from_pos {
                Some(p) => p,
                None => return false,
            };
            if fr >= 9 || ff >= 9 {
                return false;
            }
            let piece = match self.board[fr][ff] {
                Some(p) => p,
                None => return false,
            };
            let target = self.board[tr][tf];
            if piece.color != self.turn || target.map(|t| t.piece_type) == Some(PieceType::King) {
                return false;
            }
            if !self.generate_moves(fr, ff).contains(&to_pos) {
                return false;
            }
            if promote && !self.can_promote(piece, fr, tr) {
                return false;
            }
        }
        let mover = self.turn;
        let mut trial = self.clone();
        trial.apply_move_unchecked(from_pos, to_pos, promote, drop_type);
        if trial.is_in_check(mover) {
            return false;
        }
        // 打ち歩詰め: 歩を打って即詰みにする手は禁止
        if drop_type == Some(PieceType::Pawn)
            && validate_uchifuzume
            && trial.is_in_check(trial.turn)
            && trial.is_checkmate_inner(trial.turn, false)
        {
            return false;
        }
        true
    }

    /// 合法手なら実行する。from_pos が None なら打ち込み。原本 `make_move()`。
    pub fn make_move(
        &mut self,
        from_pos: Option<Pos>,
        to_pos: Pos,
        promote: bool,
        drop_type: Option<PieceType>,
    ) -> bool {
        if !self.move_is_legal(from_pos, to_pos, promote, drop_type, true) {
            return false;
        }
        self.apply_move_unchecked(from_pos, to_pos, promote, drop_type);
        true
    }

    /// マスが by_color に利いているか。原本 `is_square_attacked()`。
    pub fn is_square_attacked(&self, position: Pos, by_color: Color) -> bool {
        for r in 0..9 {
            for f in 0..9 {
                if let Some(piece) = self.board[r][f] {
                    if piece.color == by_color && self.generate_moves(r, f).contains(&position) {
                        return true;
                    }
                }
            }
        }
        false
    }

    /// 王手がかかっているか。原本 `is_in_check()`。
    pub fn is_in_check(&self, color: Color) -> bool {
        let mut king = None;
        for (r, row) in self.board.iter().enumerate() {
            for (f, cell) in row.iter().enumerate() {
                if let Some(p) = cell {
                    if p.color == color && p.piece_type == PieceType::King {
                        king = Some((r, f));
                    }
                }
            }
        }
        match king {
            None => false,
            Some(pos) => self.is_square_attacked(pos, color.opponent()),
        }
    }

    fn has_legal_move_inner(&mut self, color: Color, validate_uchifuzume: bool) -> bool {
        let original_turn = self.turn;
        self.turn = color;
        let mut found = false;
        'outer: {
            for r in 0..9 {
                for f in 0..9 {
                    let piece = match self.board[r][f] {
                        Some(p) if p.color == color => p,
                        _ => continue,
                    };
                    for dest in self.generate_moves(r, f) {
                        if self.move_is_legal(Some((r, f)), dest, false, None, validate_uchifuzume)
                        {
                            found = true;
                            break 'outer;
                        }
                        if self.can_promote(piece, r, dest.0)
                            && self.move_is_legal(
                                Some((r, f)),
                                dest,
                                true,
                                None,
                                validate_uchifuzume,
                            )
                        {
                            found = true;
                            break 'outer;
                        }
                    }
                }
            }
            if !found {
                for pt in self.get_hand_pieces() {
                    for dest in self.get_drop_squares(pt) {
                        if self.move_is_legal(None, dest, false, Some(pt), validate_uchifuzume) {
                            found = true;
                            break 'outer;
                        }
                    }
                }
            }
        }
        self.turn = original_turn;
        found
    }

    /// 合法手が残っているか。原本 `has_legal_move()`。
    pub fn has_legal_move(&mut self, color: Option<Color>) -> bool {
        let color = color.unwrap_or(self.turn);
        self.has_legal_move_inner(color, true)
    }

    fn is_checkmate_inner(&mut self, color: Color, validate_uchifuzume: bool) -> bool {
        self.is_in_check(color) && !self.has_legal_move_inner(color, validate_uchifuzume)
    }

    /// 詰んでいるか。原本 `is_checkmate()`。
    pub fn is_checkmate(&mut self, color: Option<Color>) -> bool {
        let color = color.unwrap_or(self.turn);
        self.is_checkmate_inner(color, true)
    }

    /// (rank, file) の駒の合法な移動先。原本 `legal_destinations()`。
    pub fn legal_destinations(&self, rank: usize, file: usize) -> Vec<Pos> {
        if rank >= 9 || file >= 9 {
            return Vec::new();
        }
        let piece = match self.board[rank][file] {
            Some(p) if p.color == self.turn => p,
            _ => return Vec::new(),
        };
        let mut destinations = Vec::new();
        for dest in self.generate_moves(rank, file) {
            let legal = self.move_is_legal(Some((rank, file)), dest, false, None, true)
                || (self.can_promote(piece, rank, dest.0)
                    && self.move_is_legal(Some((rank, file)), dest, true, None, true));
            if legal {
                destinations.push(dest);
            }
        }
        destinations
    }

    /// 疑似合法手を持つ自駒の位置。原本 `get_selectable_pieces()`。
    pub fn get_selectable_pieces(&self) -> Vec<Pos> {
        let mut positions = Vec::new();
        for r in 0..9 {
            for f in 0..9 {
                if let Some(p) = self.board[r][f] {
                    if p.color == self.turn && !self.generate_moves(r, f).is_empty() {
                        positions.push((r, f));
                    }
                }
            }
        }
        positions
    }

    /// 合法手を持つ自駒の位置。原本 `get_legal_selectable_pieces()`。
    pub fn get_legal_selectable_pieces(&self) -> Vec<Pos> {
        let mut positions = Vec::new();
        for r in 0..9 {
            for f in 0..9 {
                if let Some(p) = self.board[r][f] {
                    if p.color == self.turn && !self.legal_destinations(r, f).is_empty() {
                        positions.push((r, f));
                    }
                }
            }
        }
        positions
    }

    /// 現在の手番の持ち駒種別。原本 `get_hand_pieces()`。
    pub fn get_hand_pieces(&self) -> Vec<PieceType> {
        PieceType::ALL
            .iter()
            .cloned()
            .filter(|&pt| self.hand_count(self.turn, pt) > 0)
            .collect()
    }

    /// 持ち駒を加える（局面組み立て・テスト用。Python 側の hands 辞書への代入に対応）。
    pub fn add_hand_piece(&mut self, color: Color, pt: PieceType, count: u32) {
        self.hands[color.index()][pt.index()] += count;
    }
}

// ---------------------------------------------------------------------------
// CPU（cog.py 側）
// ---------------------------------------------------------------------------

/// 駒の評価値。原本 SHOGI_VALUES。
pub fn piece_value(pt: PieceType) -> f64 {
    match pt {
        PieceType::Pawn => 100.0,
        PieceType::Lance => 300.0,
        PieceType::Knight => 350.0,
        PieceType::Silver => 500.0,
        PieceType::Gold => 600.0,
        PieceType::Bishop => 800.0,
        PieceType::Rook => 1000.0,
        PieceType::King => 20000.0,
    }
}

/// そのマスへの移動で強制的に成るかどうか。原本 `_is_forced_promotion()`。
pub fn is_forced_promotion(piece: Option<Piece>, to_rank: usize) -> bool {
    let piece = match piece {
        Some(p) if !p.promoted => p,
        _ => return false,
    };
    match piece.piece_type {
        PieceType::Pawn | PieceType::Lance => {
            if piece.color == Color::Sente {
                to_rank == 0
            } else {
                to_rank == 8
            }
        }
        PieceType::Knight => {
            if piece.color == Color::Sente {
                to_rank <= 1
            } else {
                to_rank >= 7
            }
        }
        _ => false,
    }
}

/// AI の候補手。原本 `_shogi_candidates()` のタプル
/// (移動元, 移動先, 成るか, 打ち駒種別) に対応する。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub from: Option<Pos>,
    pub to: Pos,
    pub promote: bool,
    pub drop: Option<PieceType>,
}

/// 現在の手番の全候補手（成り/不成の両方を含む）。原本 `_shogi_candidates()`。
pub fn shogi_candidates(game: &ShogiGame) -> Vec<Candidate> {
    let mut candidates = Vec::new();
    for source in game.get_legal_selectable_pieces() {
        let piece = game.board[source.0][source.1].unwrap();
        for dest in game.legal_destinations(source.0, source.1) {
            if game.can_promote(piece, source.0, dest.0)
                && !is_forced_promotion(Some(piece), dest.0)
            {
                candidates.push(Candidate {
                    from: Some(source),
                    to: dest,
                    promote: false,
                    drop: None,
                });
                candidates.push(Candidate {
                    from: Some(source),
                    to: dest,
                    promote: true,
                    drop: None,
                });
            } else if game.can_promote(piece, source.0, dest.0) {
                candidates.push(Candidate {
                    from: Some(source),
                    to: dest,
                    promote: true,
                    drop: None,
                });
            } else {
                candidates.push(Candidate {
                    from: Some(source),
                    to: dest,
                    promote: false,
                    drop: None,
                });
            }
        }
    }
    for pt in game.get_hand_pieces() {
        for dest in game.get_drop_squares(pt) {
            if game.move_is_legal(None, dest, false, Some(pt), true) {
                candidates.push(Candidate {
                    from: None,
                    to: dest,
                    promote: false,
                    drop: Some(pt),
                });
            }
        }
    }
    candidates
}

/// 局面評価（side 視点）。原本 `_shogi_eval()`。
pub fn shogi_eval(game: &ShogiGame, side: Color) -> f64 {
    let mut score = 0.0;
    for row in &game.board {
        for piece in row.iter().flatten() {
            let value = piece_value(piece.piece_type) * if piece.promoted { 1.15 } else { 1.0 };
            if piece.color == side {
                score += value;
            } else {
                score -= value;
            }
        }
    }
    for (color, sign) in [(side, 1.0), (side.opponent(), -1.0)] {
        let sum: f64 = PieceType::ALL
            .iter()
            .map(|&pt| piece_value(pt) * game.hand_count(color, pt) as f64 / 4.0)
            .sum();
        score += sign * sum;
    }
    score
}

/// 将棋のCPU手。難易度1〜10。原本 cog.py の `choose_ai_move()`。
/// 難易度が低いほどランダム性が強く、高いほど取る手・成る手を優先する
/// （読みの深さではなく1手評価＋ノイズという原本仕様のまま）。
pub fn choose_ai_move<R: Rng>(game: &ShogiGame, difficulty: i64, rng: &mut R) -> Option<Candidate> {
    let difficulty = difficulty.clamp(1, 10);
    let candidates = shogi_candidates(game);
    if candidates.is_empty() {
        return None;
    }
    if difficulty <= 2 {
        return Some(candidates[rng.gen_range(0..candidates.len())]);
    }
    let side = game.turn;
    let mut best: Option<(f64, Candidate)> = None;
    for candidate in &candidates {
        let mut trial = game.clone();
        if !trial.make_move(
            candidate.from,
            candidate.to,
            candidate.promote,
            candidate.drop,
        ) {
            continue;
        }
        let mut score = shogi_eval(&trial, side);
        if candidate.from.is_some() && game.board[candidate.to.0][candidate.to.1].is_some() {
            score += 180.0 * difficulty as f64;
        }
        if candidate.promote {
            score += 40.0 * difficulty as f64;
        }
        score += rng.gen_range(-120.0..=120.0) * (10 - difficulty).max(0) as f64 / 10.0;
        if best.map(|(s, _)| score > s).unwrap_or(true) {
            best = Some((score, *candidate));
        }
    }
    match best {
        Some((_, candidate)) => Some(candidate),
        None => Some(candidates[rng.gen_range(0..candidates.len())]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    // 期待値は Python 原本 (core/game/shogi/shogi_engine.py) を実行して取得したオラクル。
    #[test]
    fn initial_position_oracle() {
        let g = ShogiGame::new();
        let sente_count = g
            .board
            .iter()
            .flatten()
            .filter(|p| p.map(|x| x.color) == Some(Color::Sente))
            .count();
        assert_eq!(sente_count, 20);
        assert_eq!(g.get_selectable_pieces().len(), 17);
        assert_eq!(g.get_legal_selectable_pieces().len(), 17);
        let total: usize = g
            .get_legal_selectable_pieces()
            .iter()
            .map(|&(r, f)| g.legal_destinations(r, f).len())
            .sum();
        assert_eq!(total, 30);
        assert!(!g.is_in_check(Color::Sente));
        assert!(!g.is_in_check(Color::Gote));
        assert_eq!(g.legal_destinations(6, 0), vec![(5, 0)]);
        assert!(g.legal_destinations(7, 1).is_empty()); // 角は初期配置では動けない
        assert_eq!(
            g.legal_destinations(7, 7),
            vec![(7, 8), (7, 6), (7, 5), (7, 4), (7, 3), (7, 2)]
        );
        assert_eq!(g.legal_destinations(8, 4), vec![(7, 3), (7, 4), (7, 5)]);
        assert_eq!(g.legal_destinations(8, 0), vec![(7, 0)]);
        assert!(g.legal_destinations(8, 1).is_empty()); // 桂も動けない
        assert_eq!(g.legal_destinations(8, 2), vec![(7, 2), (7, 3)]);
        assert_eq!(g.legal_destinations(8, 3), vec![(7, 3), (7, 2), (7, 4)]);
    }

    #[test]
    fn first_move_and_reply_count() {
        let mut g = ShogiGame::new();
        assert!(g.make_move(Some((6, 4)), (5, 4), false, None));
        assert_eq!(g.turn, Color::Gote);
        let total: usize = g
            .get_legal_selectable_pieces()
            .iter()
            .map(|&(r, f)| g.legal_destinations(r, f).len())
            .sum();
        assert_eq!(total, 30);
        // 相手の駒は動かせない
        assert!(!g.make_move(Some((6, 0)), (5, 0), false, None));
        // 存在しない手は不可
        assert!(!g.make_move(Some((2, 0)), (5, 0), false, None));
    }

    #[test]
    fn nifu_and_drop_squares_oracle() {
        let mut g = ShogiGame::new();
        assert!(g.is_nifu(Color::Sente, 0));
        g.add_hand_piece(Color::Sente, PieceType::Pawn, 1);
        // 全筋に自歩があるため歩はどこにも打てない（原本オラクル: 0マス）
        assert_eq!(g.get_drop_squares(PieceType::Pawn).len(), 0);
        let mut g = ShogiGame::new();
        g.add_hand_piece(Color::Sente, PieceType::Knight, 1);
        // 桂の打てるマスは原本オラクルで34
        assert_eq!(g.get_drop_squares(PieceType::Knight).len(), 34);
        // 持っていない駒は打てない
        assert!(!g.make_move(None, (4, 4), false, Some(PieceType::Rook)));
        // 持っている桂は空きマスに打てる
        assert!(g.make_move(None, (4, 4), false, Some(PieceType::Knight)));
    }

    #[test]
    fn forced_promotion_and_capture_oracle() {
        let mut g = ShogiGame::new();
        // 先手歩を (1,0) に置き、(0,0) の後手香を取る手（原本オラクル）
        g.board[1][0] = Some(Piece::new(PieceType::Pawn, Color::Sente));
        g.board[6][0] = None;
        assert_eq!(g.legal_destinations(1, 0), vec![(0, 0)]);
        assert!(g.make_move(Some((1, 0)), (0, 0), false, None));
        let placed = g.board[0][0].unwrap();
        assert_eq!(placed.piece_type, PieceType::Pawn);
        assert!(placed.promoted); // 強制的に成る
        assert_eq!(placed.display(), "と");
        // 取った香は持ち駒になる（成りは戻る）
        assert_eq!(g.hand_count(Color::Sente, PieceType::Lance), 1);
    }

    #[test]
    fn optional_promotion() {
        let mut g = ShogiGame::empty();
        g.board[8][4] = Some(Piece::new(PieceType::King, Color::Sente));
        g.board[0][4] = Some(Piece::new(PieceType::King, Color::Gote));
        g.board[3][0] = Some(Piece::new(PieceType::Silver, Color::Sente));
        // 銀が敵陣 (rank 2) へ入る手は成り/不成を選べる
        assert!(g.make_move(Some((3, 0)), (2, 1), false, None));
        assert!(!g.board[2][1].unwrap().promoted);
        let mut g2 = ShogiGame::empty();
        g2.board[8][4] = Some(Piece::new(PieceType::King, Color::Sente));
        g2.board[0][4] = Some(Piece::new(PieceType::King, Color::Gote));
        g2.board[3][0] = Some(Piece::new(PieceType::Silver, Color::Sente));
        assert!(g2.make_move(Some((3, 0)), (2, 1), true, None));
        assert!(g2.board[2][1].unwrap().promoted);
        assert_eq!(g2.board[2][1].unwrap().display(), "成銀");
        // 敵陣と無関係な手では成れない
        let mut g3 = ShogiGame::empty();
        g3.board[8][4] = Some(Piece::new(PieceType::King, Color::Sente));
        g3.board[0][4] = Some(Piece::new(PieceType::King, Color::Gote));
        g3.board[5][0] = Some(Piece::new(PieceType::Silver, Color::Sente));
        assert!(!g3.make_move(Some((5, 0)), (4, 1), true, None));
    }

    fn mate_position(with_gold_defender: bool) -> ShogiGame {
        // 後手玉 (0,0)。先手飛 (3,1) が 1筋を、先手金 (2,0) が (1,0)/(1,1) を押さえる。
        let mut g = ShogiGame::empty();
        g.board[0][0] = Some(Piece::new(PieceType::King, Color::Gote));
        g.board[8][8] = Some(Piece::new(PieceType::King, Color::Sente));
        g.board[3][1] = Some(Piece::new(PieceType::Rook, Color::Sente));
        if with_gold_defender {
            g.board[2][0] = Some(Piece::new(PieceType::Gold, Color::Sente));
        }
        g.add_hand_piece(Color::Sente, PieceType::Pawn, 1);
        g
    }

    #[test]
    fn check_and_checkmate() {
        let mut g = mate_position(true);
        assert!(!g.is_in_check(Color::Gote));
        assert!(!g.is_checkmate(Some(Color::Gote)));
        // 金がいない局面では (1,0) への歩打ちは王手だが、玉が歩を取れるので詰みではない
        let mut g2 = mate_position(false);
        assert!(g2.make_move(None, (1, 0), false, Some(PieceType::Pawn)));
        assert!(g2.is_in_check(Color::Gote));
        assert!(!g2.is_checkmate(Some(Color::Gote)));
        // 玉が歩を取る手は合法
        assert!(g2.make_move(Some((0, 0)), (1, 0), false, None));
    }

    #[test]
    fn uchifuzume_is_illegal() {
        // 金に守られた歩を (1,0) に打つと詰みになるため、打ち歩詰めとして禁止
        let mut g = mate_position(true);
        assert!(!g.make_move(None, (1, 0), false, Some(PieceType::Pawn)));
        // 歩でない駒（香）なら同じマスに打って詰ませてよい
        g.add_hand_piece(Color::Sente, PieceType::Lance, 1);
        assert!(g.make_move(None, (1, 0), false, Some(PieceType::Lance)));
        assert!(g.is_checkmate(Some(Color::Gote)));
    }

    #[test]
    fn ai_eval_and_move() {
        let g = ShogiGame::new();
        assert_eq!(shogi_eval(&g, Color::Sente), 0.0);
        assert_eq!(shogi_eval(&g, Color::Gote), 0.0);
        let mut rng = StdRng::seed_from_u64(11);
        let mv = choose_ai_move(&g, 5, &mut rng).expect("initial position has moves");
        let mut trial = g.clone();
        assert!(trial.make_move(mv.from, mv.to, mv.promote, mv.drop));
        // 候補手の総数は合法手（成り分岐込み）以上
        assert!(!shogi_candidates(&g).is_empty());
        // 難易度1-2はランダムだが合法手から選ばれる
        let mv = choose_ai_move(&g, 1, &mut rng).unwrap();
        let mut trial = g.clone();
        assert!(trial.make_move(mv.from, mv.to, mv.promote, mv.drop));
    }

    #[test]
    fn piece_display() {
        assert_eq!(Piece::new(PieceType::Bishop, Color::Sente).display(), "角");
        let mut horse = Piece::new(PieceType::Bishop, Color::Sente);
        horse.promoted = true;
        assert_eq!(horse.display(), "馬");
        let mut gold = Piece::new(PieceType::Gold, Color::Sente);
        gold.promoted = true;
        assert_eq!(gold.display(), "金"); // 金は成り表示を持たない
        assert!(Piece::new(PieceType::Pawn, Color::Sente).is_promotable());
        assert!(!Piece::new(PieceType::King, Color::Sente).is_promotable());
    }
}
