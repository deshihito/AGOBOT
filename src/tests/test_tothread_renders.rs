//! asyncio.to_thread 化（2026-11-14）の検証。
//!
//! 重い PIL 描画がイベントループ上ではなくワーカースレッドで実行されること、
//! および事前描画（prepare_png / load_async / _prepare_files）の後は同期側の
//! アクセサがキャッシュを返すだけになることを、代表経路で確認する。

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:8:0)

// UNIMPLEMENTED: import tempfile (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:10:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:11:0)

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:12:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:14:0)

// UNIMPLEMENTED: import unittest.mock (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:15:0)

// UNIMPLEMENTED: class _ThreadRecorder: field `result` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:22:0)

// UNIMPLEMENTED: class ItemsPreparePngTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:38:0)

// UNIMPLEMENTED: class GardenLoadAsyncTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:54:0)

// UNIMPLEMENTED: class MinesweeperRefreshTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:71:0)

// UNIMPLEMENTED: class Story54ThreadTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:89:0)

// UNIMPLEMENTED: class BlackjackPrepareTest: inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_tothread_renders.py:104:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
