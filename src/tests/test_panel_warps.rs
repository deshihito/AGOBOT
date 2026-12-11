//! ジャンルワープ（core/panel_warps.py）の固定テスト。
//!
//! - 対応表の from/to の root・genre が各ルートの正リストに実在すること
//!   （存在しないジャンルキーを書かないことの固定）
//! - support パネルが対応表を参照してワープボタンを描画すること
//! - support パネルのページングで25件超ジャンルの全件が選べること

// import sys (mapped)

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_panel_warps.py:10:0)

// import pathlib (mapped)

// UNIMPLEMENTED: project import `core.panel_warps` has unresolved symbol(s): PANEL_WARPS, warps_from (tests/test_panel_warps.py:17:0)

// UNIMPLEMENTED: function _genre_keys: return type annotation has no Rust equivalent in v1 (tests/test_panel_warps.py:20:0)

// UNIMPLEMENTED: class WarpTableValidityTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_panel_warps.py:36:0)

// UNIMPLEMENTED: class SupportPanelWarpRenderTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_panel_warps.py:91:0)

// UNIMPLEMENTED: class SupportPanelPagingTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_panel_warps.py:128:0)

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
