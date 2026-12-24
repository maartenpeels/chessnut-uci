//! A small legal move generator, enough to recognise the moves played on the board.
//!
//! Bitboards: a u64 has one bit per square, a1 = bit 0 and h8 = bit 63.
//! Moves may leave the king in check; `play` returns `None` for those.
//! Bishops, rooks and queens use "hyperbola quintessence":
//! https://www.chessprogramming.org/Hyperbola_Quintessence

use std::fmt;

use crate::protocol::Position;

const PIECE_LETTERS: [char; 6] = ['p', 'n', 'b', 'r', 'q', 'k'];
const PAWN: usize = 0;
const KNIGHT: usize = 1;
const BISHOP: usize = 2;
const ROOK: usize = 3;
const QUEEN: usize = 4;
const KING: usize = 5;

const RANK_1: u64 = 0xff;
const RANK_8: u64 = RANK_1 << 56;

const ROOK_DIRECTIONS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];
const BISHOP_DIRECTIONS: [(i32, i32); 4] = [(1, 1), (-1, -1), (1, -1), (-1, 1)];
const KNIGHT_JUMPS: [(i32, i32); 8] = [
    (1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2),
];
const KING_STEPS: [(i32, i32); 8] = [
    (1, 0), (-1, 0), (0, 1), (0, -1), (1, 1), (-1, -1), (1, -1), (-1, 1),
];

static KNIGHT_ATTACKS: [u64; 64] = steps(&KNIGHT_JUMPS, 1);
static KING_ATTACKS: [u64; 64] = steps(&KING_STEPS, 1);
static PAWN_ATTACKS: [[u64; 64]; 2] =
    [steps(&[(-1, 1), (1, 1)], 1), steps(&[(-1, -1), (1, -1)], 1)];
/// The four lines through each square, without the square itself.
static LINES: [[u64; 64]; 4] = [
    steps(&[ROOK_DIRECTIONS[0], ROOK_DIRECTIONS[1]], 7),
    steps(&[ROOK_DIRECTIONS[2], ROOK_DIRECTIONS[3]], 7),
    steps(&[BISHOP_DIRECTIONS[0], BISHOP_DIRECTIONS[1]], 7),
    steps(&[BISHOP_DIRECTIONS[2], BISHOP_DIRECTIONS[3]], 7),
];

/// For every square, the squares reached by up to `reach` steps in each direction.
const fn steps(directions: &[(i32, i32)], reach: i32) -> [u64; 64] {
    let mut table = [0; 64];
    let mut square = 0;
    while square < 64 {
        let mut i = 0;
        while i < directions.len() {
            let mut n = 1;
            while n <= reach {
                let file = square % 8 + directions[i].0 * n;
                let rank = square / 8 + directions[i].1 * n;
                if file >= 0 && file < 8 && rank >= 0 && rank < 8 {
                    table[square as usize] |= 1 << (rank * 8 + file);
                }
                n += 1;
            }
            i += 1;
        }
        square += 1;
    }
    table
}

/// Squares seen along one line, up to and including the first piece each way.
fn line_attacks(square: usize, occupied: u64, line: u64) -> u64 {
    let piece = 1u64 << square;
    let blockers = occupied & line;
    let up = blockers.wrapping_sub(piece << 1);
    let down = blockers
        .reverse_bits()
        .wrapping_sub(piece.reverse_bits() << 1)
        .reverse_bits();
    (up ^ down) & line
}

fn rook_attacks(square: usize, occupied: u64) -> u64 {
    line_attacks(square, occupied, LINES[0][square])
        | line_attacks(square, occupied, LINES[1][square])
}

fn bishop_attacks(square: usize, occupied: u64) -> u64 {
    line_attacks(square, occupied, LINES[2][square])
        | line_attacks(square, occupied, LINES[3][square])
}

fn squares(mut set: u64) -> impl Iterator<Item = usize> {
    std::iter::from_fn(move || {
        let square = (set != 0).then(|| set.trailing_zeros() as usize);
        set &= set.wrapping_sub(1);
        square
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Move {
    from: u8,
    to: u8,
    /// The new piece for a promotion, otherwise PAWN.
    promotion: u8,
}

impl fmt::Display for Move {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for square in [self.from, self.to] {
            write!(f, "{}{}", (b'a' + square % 8) as char, square / 8 + 1)?;
        }
        match self.promotion as usize {
            PAWN => Ok(()),
            piece => write!(f, "{}", PIECE_LETTERS[piece]),
        }
    }
}

pub struct MoveList {
    moves: [Move; 256],
    len: usize,
}

impl MoveList {
    fn push(&mut self, from: usize, to: usize, promotion: usize) {
        self.moves[self.len] = Move { from: from as u8, to: to as u8, promotion: promotion as u8 };
        self.len += 1;
    }

    pub fn as_slice(&self) -> &[Move] {
        &self.moves[..self.len]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Board {
    pieces: [u64; 6],
    colors: [u64; 2],
    side: usize,
    /// Home squares of kings and rooks that can still castle.
    castling: u64,
    /// The square behind a pawn that just moved two squares, as a bit.
    en_passant: u64,
}

impl Board {
    pub fn from_fen(fen: &str) -> Option<Board> {
        let mut fields = fen.split_whitespace();
        let mut board =
            Board { pieces: [0; 6], colors: [0; 2], side: 0, castling: 0, en_passant: 0 };
        for (row, text) in fields.next()?.split('/').enumerate() {
            let mut file = 0;
            for c in text.chars() {
                if let Some(empty) = c.to_digit(10) {
                    file += empty as usize;
                    continue;
                }
                let bit = 1 << ((7 - row) * 8 + file);
                board.pieces["pnbrqk".find(c.to_ascii_lowercase())?] |= bit;
                board.colors[usize::from(c.is_ascii_lowercase())] |= bit;
                file += 1;
            }
        }
        board.side = usize::from(fields.next()? == "b");
        for c in fields.next()?.chars() {
            board.castling |= match c {
                'K' => 1 << 4 | 1 << 7,
                'Q' => 1 << 4 | 1 << 0,
                'k' => 1 << 60 | 1 << 63,
                'q' => 1 << 60 | 1 << 56,
                _ => 0,
            };
        }
        if let [file, rank] = fields.next()?.as_bytes() {
            board.en_passant = 1 << ((rank - b'1') * 8 + (file - b'a'));
        }
        Some(board)
    }

    /// The pieces in the order the board reports them: a8 first, h1 last.
    pub fn placement(&self) -> Position {
        let mut placement = ['.'; 64];
        for (piece, letter) in PIECE_LETTERS.iter().enumerate() {
            for square in squares(self.pieces[piece]) {
                let white = self.colors[0] & 1 << square != 0;
                placement[square ^ 56] = if white { letter.to_ascii_uppercase() } else { *letter };
            }
        }
        placement
    }

    fn attacked(&self, square: usize, by: usize) -> bool {
        let occupied = self.colors[0] | self.colors[1];
        let straight = self.pieces[ROOK] | self.pieces[QUEEN];
        let diagonal = self.pieces[BISHOP] | self.pieces[QUEEN];
        let attackers = PAWN_ATTACKS[by ^ 1][square] & self.pieces[PAWN]
            | KNIGHT_ATTACKS[square] & self.pieces[KNIGHT]
            | KING_ATTACKS[square] & self.pieces[KING]
            | rook_attacks(square, occupied) & straight
            | bishop_attacks(square, occupied) & diagonal;
        attackers & self.colors[by] != 0
    }

    pub fn moves(&self) -> MoveList {
        let mut list = MoveList { moves: [Move { from: 0, to: 0, promotion: 0 }; 256], len: 0 };
        let own = self.colors[self.side];
        let enemy = self.colors[self.side ^ 1];
        let occupied = own | enemy;

        self.pawn_moves(&mut list, own, enemy, occupied);
        for piece in KNIGHT..=KING {
            for from in squares(self.pieces[piece] & own) {
                let attacks = match piece {
                    KNIGHT => KNIGHT_ATTACKS[from],
                    BISHOP => bishop_attacks(from, occupied),
                    ROOK => rook_attacks(from, occupied),
                    QUEEN => rook_attacks(from, occupied) | bishop_attacks(from, occupied),
                    _ => KING_ATTACKS[from],
                };
                for to in squares(attacks & !own) {
                    list.push(from, to, PAWN);
                }
            }
        }
        self.castling_moves(&mut list, occupied);
        list
    }

    fn pawn_moves(&self, list: &mut MoveList, own: u64, enemy: u64, occupied: u64) {
        let white = self.side == 0;
        let forward = |set: u64| if white { set << 8 } else { set >> 8 };
        let start_rank = if white { RANK_1 << 8 } else { RANK_8 >> 8 };
        for from in squares(self.pieces[PAWN] & own) {
            let pawn = 1 << from;
            let one = forward(pawn) & !occupied;
            let two = if pawn & start_rank != 0 { forward(one) & !occupied } else { 0 };
            let captures = PAWN_ATTACKS[self.side][from] & (enemy | self.en_passant);
            for to in squares(one | two | captures) {
                if 1 << to & (RANK_1 | RANK_8) != 0 {
                    for promotion in KNIGHT..=QUEEN {
                        list.push(from, to, promotion);
                    }
                } else {
                    list.push(from, to, PAWN);
                }
            }
        }
    }

    fn castling_moves(&self, list: &mut MoveList, occupied: u64) {
        let king = 4 + 56 * self.side;
        let enemy = self.side ^ 1;
        // Rook's distance from the king, squares that must be empty, the king's path and target.
        for (rook, empty, path, target) in
            [(king + 3, 0b11 << (king + 1), king + 1, king + 2), (king - 4, 0b111 << (king - 3), king - 1, king - 2)]
        {
            let needed = 1 << king | 1 << rook;
            if self.castling & needed == needed
                && occupied & empty == 0
                && !self.attacked(king, enemy)
                && !self.attacked(path, enemy)
            {
                list.push(king, target, PAWN);
            }
        }
    }

    /// The position after a move, or `None` if it leaves the own king in check.
    pub fn play(&self, m: Move) -> Option<Board> {
        let mut next = *self;
        let (from, to) = (1u64 << m.from, 1u64 << m.to);
        let piece = (PAWN..=KING).find(|&p| self.pieces[p] & from != 0)?;

        for set in &mut next.pieces {
            *set &= !to;
        }
        next.colors[self.side ^ 1] &= !to;
        next.pieces[piece] ^= from | to;
        next.colors[self.side] ^= from | to;
        next.en_passant = 0;
        next.castling &= !(from | to);

        if piece == PAWN {
            if to == self.en_passant {
                let captured = if self.side == 0 { to >> 8 } else { to << 8 };
                next.pieces[PAWN] ^= captured;
                next.colors[self.side ^ 1] ^= captured;
            } else if m.from.abs_diff(m.to) == 16 {
                next.en_passant = 1 << ((m.from + m.to) / 2);
            } else if m.promotion != PAWN as u8 {
                next.pieces[PAWN] ^= to;
                next.pieces[m.promotion as usize] ^= to;
            }
        } else if piece == KING && m.from.abs_diff(m.to) == 2 {
            let rook = if to > from { to >> 1 | to << 1 } else { to << 1 | to >> 2 };
            next.pieces[ROOK] ^= rook;
            next.colors[self.side] ^= rook;
        }

        let king = (next.pieces[KING] & next.colors[self.side]).trailing_zeros() as usize;
        next.side ^= 1;
        (!next.attacked(king, next.side)).then_some(next)
    }
}
