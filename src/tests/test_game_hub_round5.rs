// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_game_hub_round5.py:2:0)

// import pathlib (mapped)

pub use crate::core::game::hub::cog::GAME_COGS;
// UNIMPLEMENTED: project import `core.game.hub.cog` has unresolved symbol(s): game_select_pages (tests/test_game_hub_round5.py:5:0)

pub use crate::core::game::hub::game_guides::GAME_ORDER;

pub use crate::core::game::hub::party_ranking::KNOWN_GAMES;

pub const ROUND5_GAMES: (&str, &str, &str, &str, &str) =
    ("cipher", "wirecut", "liardice", "mendou", "yotsuba");

pub const RANKING_GAMES: (&str, &str, &str) = ("cipher", "liardice", "mendou");

// UNIMPLEMENTED: class Round5HubTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_game_hub_round5.py:15:0)

pub fn main() {
    let mut REPO_ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    unittest.main();
}
