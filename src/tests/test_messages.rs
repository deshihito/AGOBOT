//! 共通文の単一化（監査 #8）のテスト。
//!
//! - core/support/messages.py 等の定数が、従来各 cog にコピペされていたリテラルと
//!   1文字も違わず一致すること
//! - 置換した使用箇所が、従来どおりの文字列を組み立てること
//! を固定する。文言の内容は core/locales の翻訳キーそのものなので、
//! ここがずれると翻訳も追随しなくなる。

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_messages.py:11:0)

// UNIMPLEMENTED: import types (/home/hatch/workspace/BOT-xlate-src/tests/test_messages.py:13:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/tests/test_messages.py:19:0)

// UNIMPLEMENTED: import core.general.ai (/home/hatch/workspace/BOT-xlate-src/tests/test_messages.py:20:0)

// UNIMPLEMENTED: import core.support.emojis (/home/hatch/workspace/BOT-xlate-src/tests/test_messages.py:21:0)

// UNIMPLEMENTED: class SharedMessageValuesTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_messages.py:24:0)

// UNIMPLEMENTED: class UnifiedCallSitesTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_messages.py:82:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    unittest::main();
}
