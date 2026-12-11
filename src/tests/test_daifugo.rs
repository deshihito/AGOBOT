//! 大富豪の基本ルール回帰テスト。

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_daifugo.py:3:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `game_fakes` has no Rust mapping (tests/test_daifugo.py:9:0)

// UNIMPLEMENTED: project import `cogs.game` has unresolved symbol(s): DaifugoGame, label (tests/test_daifugo.py:10:0)

pub use crate::core::game::daifugo::cog::card_label;
pub use crate::core::game::daifugo::cog::JOKER;

// UNIMPLEMENTED: class DaifugoRulesTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_daifugo.py:14:0)

// UNIMPLEMENTED: class DaifugoAutoEndTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_daifugo.py:40:0)

// UNIMPLEMENTED: class DaifugoRuleOptionsTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_daifugo.py:96:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    {
        let _ = 0;
        let _ = format!("{}", ROOT);
    };
    unittest.main();
}
