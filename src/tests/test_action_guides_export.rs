//! Web コマンド解説の生成データ（tools/export_action_guides）の整合性テスト。
//!
//! - 生成結果がレジストリ全件と一致すること（ID・件数・ルート別内訳）
//! - リポジトリにコミットされた web/data/action-guides.json が生成結果と
//!   完全一致すること（ズレていたら、エクスポートの再実行が必要だと分かる）
//! を確かめる。Web 側の解説はこの JSON を正として描画するので、ここが
//! 「手書きリストが古くなる」再発防止の固定点になる。

// UNIMPLEMENTED: import unittest (/home/hatch/workspace/BOT-xlate-src/tests/test_action_guides_export.py:12:0)

// UNIMPLEMENTED: import core.general.action_registry (/home/hatch/workspace/BOT-xlate-src/tests/test_action_guides_export.py:19:0)

// UNIMPLEMENTED: import tools.export_action_guides (/home/hatch/workspace/BOT-xlate-src/tests/test_action_guides_export.py:20:0)

// UNIMPLEMENTED: class ActionGuidesExportTest: inheritance from unittest.TestCase is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/tests/test_action_guides_export.py:25:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    let mut COMMITTED = ROOT / "web" / "data" / "action-guides.json";
    unittest::main();
}
