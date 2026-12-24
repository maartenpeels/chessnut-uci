# Move recognition

A throwaway test, not the start of the finished program. It answers one question: can we recognise moves on the
Chessnut Air with our own code? You play both sides by hand.

1. Connect the board by USB, switch it on and close the Chessnut app.
2. Run `cargo run` with a few pieces in the wrong place. Those squares should light up,
   and go dark once the starting position is right.
3. Play legal moves. Each should print once, such as `Move: e2e4`.
4. Castle, king first. It should print once, as `Move: e1g1`.
5. Capture something, and take a move back.
6. Move twice with the same colour. The squares should light up until you put it right.
7. Press Enter to stop. All lights should go off.

If the board stays silent, the test asks again, then reopens the connection, and says so.

`cargo test` checks the same without a board, including 300 random games.
