//! UNO の盤面・手札画像レンダラー (core/game/uno/board.py) のテスト。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:2:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:4:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:5:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:7:0)

// UNIMPLEMENTED: import core.game.uno (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:9:0)

fn _png_size(data: Vec<u8>) -> (i64, i64) {
    let mut img = Image.open(io::BytesIO(data));
    // UNIMPLEMENTED: statement Assert is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:14:8)
    return img.size;
}

// UNIMPLEMENTED: class ParseCardTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:18:0)

// UNIMPLEMENTED: class RenderBoardTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:30:0)

// UNIMPLEMENTED: class RenderHandTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:62:0)

// UNIMPLEMENTED: class DrawCardTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_uno_board.py:84:0)

fn main() {
    unittest::main();
}
