# Experiments

Throwaway tests. A finished test is removed unless it is still useful; its result stays here.

| Question | Result | Test |
|---|---|---|
| Can we read the Chessnut Air over USB and light its squares? | Yes, with `hidapi`. It needs the `macos-shared-device` feature, or macOS refuses to open the board. The board once went silent until it was switched off and on. The cause is unknown; stopping the program with Ctrl+C did not trigger it. | Removed, now part of `move-recognition` |
| Can the crate `open-chess-chessnut` recognise moves for us? | Not used. It is new and brings in several more crates. It printed nothing on the real board, but the board may have been stuck at the time. | Removed |
| Can we recognise moves on the Air ourselves? | Yes. Setup lights, moves, a capture and castling worked on a real board. Taking back, en passant, promotion and lighting illegal positions have only passed simulated tests. The board once sent nothing until it was switched off and on; the cause is unknown. | `move-recognition` |
