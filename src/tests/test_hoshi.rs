use std::collections::HashMap;

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_hoshi.py:2:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_hoshi.py:3:0)

// UNIMPLEMENTED: import core.game.hoshi.hoshi (/home/hatch/workspace/BOT-xlate-src/tests/test_hoshi.py:5:0)

fn place_all(game: HoshiGame, kinds: HashMap<i64, String>) {
    "全員が1枚ずつ置く（手番順に）。";
    for _ in game.players {
        let mut uid = game.current;
        game.place(uid, kinds[(uid) as usize]);
    }
}

// UNIMPLEMENTED: class HoshiFlowTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_hoshi.py:15:0)

fn main() {
    unittest::main();
}
