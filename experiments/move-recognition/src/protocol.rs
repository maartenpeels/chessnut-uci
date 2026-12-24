//! The bytes the board sends and expects, without any USB code.
//!
//! Source: Chessnut's own SDK, https://github.com/chessnutech/EasyLinkSDK

/// Asks the board to keep sending its position.
pub const REALTIME_MODE: [u8; 3] = [0x21, 0x01, 0x00];

/// Reports that start with this byte hold a position.
const POSITION_REPORT: u8 = 0x01;

/// The board's number for each piece is its index here. 0 is an empty square.
const PIECES: [char; 13] = [
    '.', 'q', 'k', 'b', 'p', 'n', 'R', 'P', 'r', 'B', 'N', 'Q', 'K',
];

/// The pieces as we read a diagram: a8 first, h1 last. White is uppercase.
pub type Position = [char; 64];

/// Reads a position report. Returns `None` for any other or damaged report.
///
/// After a two-byte header, each byte holds two squares, low half first.
/// The board counts from h8 to a8, then h7 to a7, and so on down to a1.
pub fn parse_position(report: &[u8]) -> Option<Position> {
    if report.first() != Some(&POSITION_REPORT) {
        return None;
    }
    let squares = report.get(2..34)?;
    let mut position = ['.'; 64];
    for (i, square) in position.iter_mut().enumerate() {
        let board_index = i ^ 7; // same row, but counted from the h-file
        let byte = squares[board_index / 2];
        let piece = if board_index % 2 == 0 {
            byte & 0x0f
        } else {
            byte >> 4
        };
        *square = *PIECES.get(piece as usize)?;
    }
    Some(position)
}

/// Turns an index into [`Position`] into a name such as "e4".
pub fn square_name(square: usize) -> String {
    format!("{}{}", char::from(b'a' + (square % 8) as u8), 8 - square / 8)
}

/// The command that lights exactly these squares and turns the others off.
/// One byte per row from rank 8 down, with the a-file in the highest bit.
pub fn light_command(squares: &[usize]) -> [u8; 10] {
    let mut command = [0x0a, 0x08, 0, 0, 0, 0, 0, 0, 0, 0];
    for square in squares {
        command[2 + square / 8] |= 0x80 >> (square % 8);
    }
    command
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starting_report() -> Vec<u8> {
        let mut report = vec![0x01, 0x24];
        report.extend([0x58, 0x23, 0x31, 0x85]); // h8 g8, f8 e8, d8 c8, b8 a8
        report.extend([0x44; 4]); // black pawns
        report.extend([0x00; 16]); // empty rows
        report.extend([0x77; 4]); // white pawns
        report.extend([0xa6, 0xc9, 0x9b, 0x6a]); // h1 g1, f1 e1, d1 c1, b1 a1
        report.extend([0x00; 4]); // extra bytes that we ignore
        report
    }

    #[test]
    fn reads_the_starting_position() {
        let position = parse_position(&starting_report()).unwrap();
        let text: String = position.iter().collect();
        let empty = ".".repeat(32);
        assert_eq!(text, format!("rnbqkbnrpppppppp{empty}PPPPPPPPRNBQKBNR"));
    }

    #[test]
    fn rejects_other_and_damaged_reports() {
        assert_eq!(parse_position(&[]), None);
        assert_eq!(parse_position(&[0x2a, 0x02, 0x4d, 0x01]), None); // battery
        assert_eq!(parse_position(&starting_report()[..33]), None); // too short
        let mut unknown_piece = starting_report();
        unknown_piece[2] = 0x5f;
        assert_eq!(parse_position(&unknown_piece), None);
    }

    #[test]
    fn names_squares() {
        assert_eq!([0, 36, 63].map(square_name), ["a8", "e4", "h1"]);
    }

    #[test]
    fn lights_the_right_bits() {
        let corners = light_command(&[0, 63]); // a8 and h1
        assert_eq!(corners, [0x0a, 0x08, 0x80, 0, 0, 0, 0, 0, 0, 0x01]);
        assert_eq!(light_command(&[])[2..], [0; 8]);
    }
}
