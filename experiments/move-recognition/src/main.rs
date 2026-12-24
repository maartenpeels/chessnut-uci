//! Throwaway test: follows a game on the Chessnut Air, with both sides played by hand.

mod moves;
mod protocol;
mod tracker;

use std::error::Error;
use std::sync::mpsc;
use std::time::{Duration, Instant};
use std::{io, thread};

use hidapi::{HidApi, HidDevice};
use tracker::{Event, Tracker, wrong_squares};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
/// A position must hold this long, so pieces in mid-air don't count.
const SETTLE_TIME: Duration = Duration::from_millis(300);
/// The board needs this pause between commands, according to the SDK.
const COMMAND_PAUSE: Duration = Duration::from_millis(200);
const SILENCE_WARNING: Duration = Duration::from_secs(3);

fn main() -> Result<(), Box<dyn Error>> {
    let mut board = connect()?;
    send(&board, &protocol::REALTIME_MODE)?;
    light(&board, &[])?;
    println!("Set up the starting position. Squares that are wrong light up.");
    println!("Press Enter to stop.");

    let start = moves::Board::from_fen(START).ok_or("bad starting position")?;
    let stop = wait_for_enter();
    let mut game: Option<Tracker> = None;
    let mut buffer = [0; 256];
    let mut latest = None;
    let mut latest_since = Instant::now();
    let mut handled = None;
    let started = Instant::now();
    let mut rescue_attempts = 0;
    let mut lit: Vec<usize> = Vec::new();
    let mut last_other_report = Vec::new();
    let mut reports = 0;
    let mut last_report = started;

    while stop.try_recv() == Err(mpsc::TryRecvError::Empty) {
        let length = board.read_timeout(&mut buffer, 50)?;
        let position = protocol::parse_position(&buffer[..length]);
        if length > 0 {
            reports += 1;
            last_report = Instant::now();
        }
        if position.is_some() && position != latest {
            latest = position;
            latest_since = Instant::now();
        }
        if position.is_none() && length > 0 {
            last_other_report = buffer[..length].to_vec();
        }
        if latest.is_none() && started.elapsed() > SILENCE_WARNING * (rescue_attempts + 1) {
            rescue_attempts += 1;
            match rescue_attempts {
                1 => {
                    println!("The board sends no positions. Asking again.");
                    println!("Last other message from the board: {last_other_report:02x?}");
                    send(&board, &protocol::REALTIME_MODE)?;
                }
                2 => {
                    println!("Still silent. Closing the connection and opening it again.");
                    drop(board);
                    board = connect()?;
                    send(&board, &protocol::REALTIME_MODE)?;
                }
                3 => println!("Still silent. Switch the board off and on, then start again."),
                _ => {}
            }
        }
        let Some(seen) = latest else { continue };
        if handled == latest || latest_since.elapsed() < SETTLE_TIME {
            continue;
        }
        handled = latest;

        if let Some(game) = &mut game {
            match game.observe(&seen) {
                Some(Event::Played(m)) => println!("Move: {m}"),
                Some(Event::Corrected(m)) => println!("Correction, the move was: {m}"),
                Some(Event::TakenBack) => println!("Last move taken back"),
                None => print_waiting(&seen, &game.expected()),
            }
            let wrong = game.impossible_squares(&seen);
            if wrong != lit {
                if !wrong.is_empty() {
                    println!("  Not possible here, so these squares light up.");
                }
                light(&board, &wrong)?;
                lit = wrong;
            }
        } else {
            let wrong = wrong_squares(&seen, &start.placement());
            light(&board, &wrong)?;
            if wrong.is_empty() {
                println!("The setup is right. White to move.");
                game = Some(Tracker::new(start));
            } else {
                let names: Vec<_> = wrong.iter().map(|&s| protocol::square_name(s)).collect();
                println!("Wrong squares: {}", names.join(" "));
            }
        }
    }
    let silence = last_report.elapsed().as_secs_f32();
    println!("Messages from the board: {reports}, the last one {silence:.1} seconds ago.");
    light(&board, &[])
}

/// Shows how a settled board differs from the last known position, such as "e4 empty, f3 p".
fn print_waiting(seen: &protocol::Position, expected: &protocol::Position) {
    let describe = |&square: &usize| {
        let name = protocol::square_name(square);
        match seen[square] {
            '.' => format!("{name} empty"),
            piece => format!("{name} {piece}"),
        }
    };
    let changes: Vec<_> = wrong_squares(seen, expected).iter().map(describe).collect();
    if !changes.is_empty() {
        println!("  No move yet: {}", changes.join(", "));
    }
}

fn connect() -> Result<HidDevice, Box<dyn Error>> {
    let api = HidApi::new()?;
    let board = api
        .device_list()
        .find(|d| d.vendor_id() == 0x2d80 && d.usage_page() == 0xff00)
        .ok_or("No Chessnut board found. Connect it by USB and switch it on.")?;
    Ok(board.open_device(&api)?)
}

fn light(board: &HidDevice, squares: &[usize]) -> Result<(), Box<dyn Error>> {
    send(board, &protocol::light_command(squares))
}

fn send(board: &HidDevice, command: &[u8]) -> Result<(), Box<dyn Error>> {
    board.write(command)?;
    thread::sleep(COMMAND_PAUSE);
    Ok(())
}

/// Waits for Enter on a second thread, so the board is never kept waiting.
fn wait_for_enter() -> mpsc::Receiver<()> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let _ = io::stdin().read_line(&mut String::new());
        let _ = sender.send(());
    });
    receiver
}
