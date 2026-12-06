// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_game_hub_round5.py:2:0)

// UNIMPLEMENTED: import core.game.hub.cog (/home/hatch/workspace/BOT-xlate-src/tests/test_game_hub_round5.py:5:0)

// UNIMPLEMENTED: import core.game.hub.game_guides (/home/hatch/workspace/BOT-xlate-src/tests/test_game_hub_round5.py:6:0)

// UNIMPLEMENTED: import core.game.hub.party_ranking (/home/hatch/workspace/BOT-xlate-src/tests/test_game_hub_round5.py:7:0)

const ROUND5_GAMES: (&str, &str, &str, &str, &str) =
    ("cipher", "wirecut", "liardice", "mendou", "yotsuba");

const RANKING_GAMES: (&str, &str, &str) = ("cipher", "liardice", "mendou");

// UNIMPLEMENTED: class Round5HubTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_game_hub_round5.py:15:0)

fn main() {
    let mut REPO_ROOT = std::env::current_exe().unwrap().parents[1];
    unittest::main();
}
