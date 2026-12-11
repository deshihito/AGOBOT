//! パネル callback と panel_recovery の応答競合（2026-11-06 実機バグ）の回帰テスト。
//!
//! 実機症状: /general の EXP 系アクションで、生存中 callback の応答が
//! recovery の生存判定（RECOVERY_WAIT_SECONDS）より遅れると
//!
//! 1. recovery が死んだパネルと誤判定して新しいパネルを余計に出し、
//! 2. callback 側の応答が InteractionResponded (40060) になり、
//! 3. PanelLayoutView.on_error がそれを「⚠️ 内部エラー」として利用者へ見せる。
//!
//! 対策の検証:
//! - on_error / report_callback_error は InteractionResponded を可視化しない
//! - EXP 系 dispatch は重い処理（表示名解決など）の前に defer で ACK する
//! - 利用履歴の記録は dispatch の応答を待たせない（バックグラウンド記録）
//! - 遅い callback と recovery リスナーを同時に走らせても、結果が1回だけ
//!   届き、余計なパネルも内部エラーも出ない

// import asyncio (mapped)

// UNIMPLEMENTED: import `types` has runtime use (types) and is not erased (tests/test_panel_ack_race.py:19:0)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_panel_ack_race.py:20:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_panel_ack_race.py:21:0)

// UNIMPLEMENTED: import `discord` has no Rust mapping (tests/test_panel_ack_race.py:23:0)

// project import `core.general` resolved via crate::

// UNIMPLEMENTED: project import `core.support.panel_v2` has unresolved symbol(s): PanelLayoutView (tests/test_panel_ack_race.py:26:0)

// UNIMPLEMENTED: class MinimalPanel: inheritance from discord.ui.View is not supported in v1 (tests/test_panel_ack_race.py:33:0)

// UNIMPLEMENTED: variadic parameters (*args/**kwargs) are not supported in v1 (tests/test_panel_ack_race.py:41:0)

pub async fn drain_background_records() {
    let mut tasks = action_usage
        ._background_tasks
        .into_iter()
        .collect::<Vec<_>>();
    if tasks {
        (todo!("UNIMPLEMENTED: `asyncio.gather()` requires an async runtime (tokio/async-std) and is unsupported")).await;
    }
}

// UNIMPLEMENTED: class PanelLayoutViewOnErrorTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_panel_ack_race.py:63:0)

// UNIMPLEMENTED: class ReportCallbackErrorTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_panel_ack_race.py:93:0)

// UNIMPLEMENTED: class BackgroundRecordTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_panel_ack_race.py:119:0)

// UNIMPLEMENTED: class ExpAckOrderTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_panel_ack_race.py:150:0)

// UNIMPLEMENTED: class LotteryAckOrderTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_panel_ack_race.py:200:0)

// UNIMPLEMENTED: class FakeResponse: field `_holder` has no usable type annotation (from the __init__ parameter) (tests/test_panel_ack_race.py:235:0)

// UNIMPLEMENTED: class FakeFollowup: field `sent` has no usable type annotation (from the __init__ parameter) (tests/test_panel_ack_race.py:258:0)

// UNIMPLEMENTED: class SlowCallbackRaceTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_panel_ack_race.py:266:0)

// UNIMPLEMENTED: class RecoveryWaitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_panel_ack_race.py:322:0)

pub fn main() {
    unittest.main();
}
