//! 表示モダン化 §4.2-9 ＋ 人狼 V2 移行: 人狼のフェーズ区切り結果のパネル集約。
//!
//! 追放結果（肩代わり/追放/道連れ）は個別の実況ラインではなく
//! 1枚の「追放結果」V2 パネルで送られ、勝敗確定も V2 パネルになること。
//! 実況ライン（投票なし等）は従来どおりプレーンのまま。

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_jinrou_phase_summary.py:7:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_jinrou_phase_summary.py:8:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_jinrou_phase_summary.py:9:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_jinrou_phase_summary.py:11:0)

// UNIMPLEMENTED: project import `core.game.jinrou.common` has unresolved symbol(s): phase_summary_view (tests/test_jinrou_phase_summary.py:13:0)

pub use crate::core::game::jinrou::gameloop::GameLoopMixin;

pub use crate::core::game::jinrou::results::ResultsMixin;

// UNIMPLEMENTED: function `member` has unannotated parameter(s): uid, name (tests/test_jinrou_phase_summary.py:18:0)

// UNIMPLEMENTED: class FakeChannel: field `sent` has no usable type annotation (from the __init__ parameter) (tests/test_jinrou_phase_summary.py:22:0)

// UNIMPLEMENTED: function `make_game` has unannotated parameter(s): channel, players, roles (tests/test_jinrou_phase_summary.py:47:0)

// UNIMPLEMENTED: class PhaseSummaryViewTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_jinrou_phase_summary.py:61:0)

// UNIMPLEMENTED: class ExileSummaryTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_jinrou_phase_summary.py:72:0)

// UNIMPLEMENTED: class VictorySummaryTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_jinrou_phase_summary.py:113:0)

pub fn main() {
    unittest.main();
}
