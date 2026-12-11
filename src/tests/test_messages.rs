//! 共通文の単一化（監査 #8）のテスト。
//!
//! - core/support/messages.py 等の定数が、従来各 cog にコピペされていたリテラルと
//!   1文字も違わず一致すること
//! - 置換した使用箇所が、従来どおりの文字列を組み立てること
//! を固定する。文言の内容は core/locales の翻訳キーそのものなので、
//! ここがずれると翻訳も追随しなくなる。

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_messages.py:11:0)

// import pathlib (mapped)

// UNIMPLEMENTED: import `types` has runtime use (SimpleNamespace) and is not erased (tests/test_messages.py:13:0)

// project import `core.support` resolved via crate::

// project import `core.general.ai` resolved via crate::

pub use crate::core::support::emojis::BACK;
pub use crate::core::support::emojis::CROCK;
pub use crate::core::support::emojis::FAILED;
pub use crate::core::support::emojis::MUSIC;
pub use crate::core::support::emojis::SUCCESS;
pub use crate::core::support::emojis::TICKET;

// UNIMPLEMENTED: class SharedMessageValuesTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_messages.py:24:0)

// UNIMPLEMENTED: class UnifiedCallSitesTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_messages.py:82:0)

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
