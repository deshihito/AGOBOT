//! asyncio.to_thread 化（2026-11-14）の検証。
//!
//! 重い PIL 描画がイベントループ上ではなくワーカースレッドで実行されること、
//! および事前描画（prepare_png / load_async / _prepare_files）の後は同期側の
//! アクセサがキャッシュを返すだけになることを、代表経路で確認する。

// import random (mapped)

// import sys (mapped)

// import tempfile (mapped)

// import threading (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_tothread_renders.py:12:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_tothread_renders.py:14:0)

// UNIMPLEMENTED: import `unittest.mock` has no Rust mapping (tests/test_tothread_renders.py:15:0)

// UNIMPLEMENTED: class _ThreadRecorder: field `result` has no usable type annotation (from the __init__ parameter) (tests/test_tothread_renders.py:22:0)

// UNIMPLEMENTED: class ItemsPreparePngTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_tothread_renders.py:38:0)

// UNIMPLEMENTED: class GardenLoadAsyncTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_tothread_renders.py:54:0)

// UNIMPLEMENTED: class MinesweeperRefreshTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_tothread_renders.py:71:0)

// UNIMPLEMENTED: class Story54ThreadTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_tothread_renders.py:89:0)

// UNIMPLEMENTED: class BlackjackPrepareTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (tests/test_tothread_renders.py:104:0)

pub fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1 as usize];
    if !sys.path.contains(&format!("{}", ROOT)) {
        {
            let _ = 0;
            let _ = format!("{}", ROOT);
        };
    }
    unittest.main();
}
