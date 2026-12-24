//! Turns what the board shows into moves. No USB and no timing here.

use crate::moves::{Board, Move};
use crate::protocol::Position;

#[derive(Debug, PartialEq)]
pub enum Event {
    Played(Move),
    /// The last move turned out to be only a stop on the way to this one.
    Corrected(Move),
    TakenBack,
}

pub struct Tracker {
    current: Board,
    previous: Option<Board>,
}

impl Tracker {
    pub fn new(start: Board) -> Tracker {
        Tracker { current: start, previous: None }
    }

    /// The position after the last move we recognised.
    pub fn expected(&self) -> Position {
        self.current.placement()
    }

    /// The squares to light because no legal move, correction or takeback leads through
    /// this position. Empty if all is well.
    pub fn impossible_squares(&self, seen: &Position) -> Vec<usize> {
        let boards = [Some(self.current), self.previous];
        if boards.iter().flatten().any(|board| is_on_the_way(board, seen)) {
            return Vec::new();
        }
        wrong_squares(seen, &self.expected())
    }

    /// What a settled board means. `None` if nothing changed or a move is still under way.
    ///
    /// Castling needs no special case. The king moves first, and a king on g1 with the
    /// rook still on h1 is no legal move, so we wait until the rook is on f1.
    pub fn observe(&mut self, seen: &Position) -> Option<Event> {
        if *seen == self.current.placement() {
            return None;
        }
        if let Some((m, next)) = find_move(&self.current, seen) {
            self.previous = Some(self.current);
            self.current = next;
            return Some(Event::Played(m));
        }
        let previous = self.previous?;
        if *seen == previous.placement() {
            self.current = previous;
            self.previous = None;
            return Some(Event::TakenBack);
        }
        let (m, next) = find_move(&previous, seen)?;
        self.current = next;
        Some(Event::Corrected(m))
    }
}

/// Whether some legal move could pass through this position while it is being played.
/// Every changed square must be emptied, or already hold the piece it ends up with.
fn is_on_the_way(board: &Board, seen: &Position) -> bool {
    let before = board.placement();
    let list = board.moves();
    let mut results = list.as_slice().iter().filter_map(|&m| Some(board.play(m)?.placement()));
    results.any(|after| {
        (0..64).all(|square| {
            let changes = before[square] != after[square];
            seen[square] == before[square]
                || (changes && (seen[square] == '.' || seen[square] == after[square]))
        })
    })
}

fn find_move(board: &Board, seen: &Position) -> Option<(Move, Board)> {
    let list = board.moves();
    let mut played = list.as_slice().iter().filter_map(|&m| Some((m, board.play(m)?)));
    played.find(|(_, next)| next.placement() == *seen)
}

/// The squares where the board differs from what it should show.
pub fn wrong_squares(seen: &Position, wanted: &Position) -> Vec<usize> {
    (0..64).filter(|&square| seen[square] != wanted[square]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const CASTLE: &str = "4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1";

    fn board(fen: &str) -> Board {
        Board::from_fen(fen).unwrap()
    }

    /// Shows the tracker each step as if the player paused there.
    fn follow(fen: &str, steps: &[&str]) -> Vec<String> {
        let mut tracker = Tracker::new(board(fen));
        let see = |step: &&str| {
            Some(match tracker.observe(&board(&format!("{step} w - - 0 1")).placement())? {
                Event::Played(m) => m.to_string(),
                Event::Corrected(m) => format!("corrected {m}"),
                Event::TakenBack => "taken back".to_string(),
            })
        };
        steps.iter().filter_map(see).collect()
    }

    #[test]
    fn castling_waits_for_the_rook() {
        let kingside = ["4k3/8/8/8/8/8/8/R5KR", "4k3/8/8/8/8/8/8/R5K1", "4k3/8/8/8/8/8/8/R4RK1"];
        assert_eq!(follow(CASTLE, &kingside), ["e1g1"]);
        let queenside = ["4k3/8/8/8/8/8/8/R1K4R", "4k3/8/8/8/8/8/8/2K4R", "4k3/8/8/8/8/8/8/2KR3R"];
        assert_eq!(follow(CASTLE, &queenside), ["e1c1"]);
    }

    #[test]
    fn a_king_resting_on_f1_can_still_castle() {
        let steps = ["4k3/8/8/8/8/8/8/R4K1R", "4k3/8/8/8/8/8/8/R5KR", "4k3/8/8/8/8/8/8/R4RK1"];
        assert_eq!(follow(CASTLE, &steps), ["e1f1", "corrected e1g1"]);
    }

    #[test]
    fn captures_in_either_order() {
        let fen = "4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1";
        let done = "4k3/8/8/3P4/8/8/8/4K3";
        assert_eq!(follow(fen, &["4k3/8/8/8/4P3/8/8/4K3", "4k3/8/8/8/8/8/8/4K3", done]), ["e4d5"]);
        assert_eq!(follow(fen, &["4k3/8/8/3p4/8/8/8/4K3", "4k3/8/8/8/8/8/8/4K3", done]), ["e4d5"]);
    }

    #[test]
    fn en_passant_waits_for_the_captured_pawn() {
        let fen = "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1";
        assert_eq!(follow(fen, &["4k3/8/3P4/3p4/8/8/8/4K3", "4k3/8/3P4/8/8/8/8/4K3"]), ["e5d6"]);
    }

    #[test]
    fn promotion_follows_the_piece_put_down() {
        let fen = "8/P3k3/8/8/8/8/8/4K3 w - - 0 1";
        for (piece, name) in [("Q", "a7a8q"), ("N", "a7a8n")] {
            let done = format!("{piece}7/4k3/8/8/8/8/8/4K3");
            assert_eq!(follow(fen, &["P7/4k3/8/8/8/8/8/4K3", "8/4k3/8/8/8/8/8/4K3", &done]), [name]);
        }
    }

    #[test]
    fn a_skipped_turn_lights_up() {
        let mut tracker = Tracker::new(board(START));
        let see = |placement: &str| board(&format!("{placement} w - - 0 1")).placement();
        tracker.observe(&see("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR"));
        // White lifts the bishop although it is Black's turn.
        let lifted = see("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQK1NR");
        assert_eq!(tracker.impossible_squares(&lifted), [61]); // f1
        let played = see("rnbqkbnr/pppppppp/8/8/2B1P3/8/PPPP1PPP/RNBQK1NR");
        assert_eq!(tracker.impossible_squares(&played), [34, 61]); // c4 f1
        // Putting it back, or taking e4 back, is fine.
        let restored = tracker.expected();
        assert!(tracker.impossible_squares(&restored).is_empty());
        let taking_back = see("rnbqkbnr/pppppppp/8/8/8/8/PPPP1PPP/RNBQKBNR");
        assert!(tracker.impossible_squares(&taking_back).is_empty());
    }

    #[test]
    fn a_normal_move_never_lights_up() {
        let tracker = Tracker::new(board(CASTLE));
        for step in ["4k3/8/8/8/8/8/8/R6R", "4k3/8/8/8/8/8/8/R5KR", "4k3/8/8/8/8/8/8/R5K1"] {
            let seen = board(&format!("{step} w - - 0 1")).placement();
            assert!(tracker.impossible_squares(&seen).is_empty(), "{step}");
        }
        let tracker = Tracker::new(board("4k3/8/8/3p4/4P3/8/8/4K3 w - - 0 1"));
        for step in ["4k3/8/8/8/4P3/8/8/4K3", "4k3/8/8/3p4/8/8/8/4K3", "4k3/8/8/8/8/8/8/4K3"] {
            let seen = board(&format!("{step} w - - 0 1")).placement();
            assert!(tracker.impossible_squares(&seen).is_empty(), "{step}");
        }
    }

    #[test]
    fn a_move_can_be_taken_back() {
        let steps = ["4k3/8/8/8/8/8/8/R4K1R", "4k3/8/8/8/8/8/8/R3K2R", "4k3/8/8/8/8/8/8/R2K3R"];
        assert_eq!(follow(CASTLE, &steps), ["e1f1", "taken back", "e1d1"]);
    }

    #[test]
    fn finds_wrongly_placed_pieces() {
        let swapped = board("rnbkqbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w - - 0 1");
        assert_eq!(wrong_squares(&swapped.placement(), &board(START).placement()), [3, 4]); // d8 e8
    }

    #[test]
    fn follows_random_games_without_mistakes() {
        let mut seed = 1u64;
        let mut moves = 0;
        for _ in 0..300 {
            let mut tracker = Tracker::new(board(START));
            for _ in 0..200 {
                let here = tracker.current;
                let list = here.moves();
                let legal: Vec<_> =
                    list.as_slice().iter().filter_map(|&m| Some((m, here.play(m)?))).collect();
                if legal.is_empty() {
                    break;
                }
                seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                let (m, next) = legal[(seed >> 33) as usize % legal.len()];
                assert_eq!(tracker.observe(&next.placement()), Some(Event::Played(m)));
                assert_eq!(tracker.current, next);
                moves += 1;
            }
        }
        assert!(moves > 30_000, "only {moves} moves");
    }
}
