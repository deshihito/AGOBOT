//! Web のコマンド解説（/commands）用の全アクション一覧（JSON）を書き出す。
//!
//!     python -m tools.export_action_guides              # 標準出力へ
//!     python -m tools.export_action_guides -o web/data/action-guides.json
//!
//! Bot 側レジストリ（core/general/action_registry.default_registry）を正として、
//! 全アクションの ID・表示名・所属ジャンルをそのまま書き出す。Web 側は
//! 手書きリストを持たず、この生成 JSON を描画する（＝機能の追加・削除・改名・
//! ジャンル移動がそのままサイトへ追従する）。
//!
//! デプロイ時は deploy/deploy-web.sh がビルド前にこのツールを実行して
//! web/data/action-guides.json を再生成する（tools.export_commands と同じ経路）。
//! リポジトリにコミットされた JSON とレジストリの一致は
//! tests/test_action_guides_export.py が固定する。
//!
//! Discord・DB API・外部サービスには接続しない（export_commands と同じ
//! オフライン環境で読み込む）。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/tools/export_action_guides.py:20:0)

// UNIMPLEMENTED: import argparse (/home/hatch/workspace/BOT-xlate-src/tools/export_action_guides.py:22:0)

fn _genre_meta(root: String) -> HashMap<String, (String, String)> {
    "ルートごとのジャンル定義（key -> (表示名, 説明)）を正リストから取る。";
    if root == "general" {
        // UNIMPLEMENTED: import core.general.entry (/home/hatch/workspace/BOT-xlate-src/tools/export_action_guides.py:34:8)
        return dict(GENERAL_GENRES);
    }
    if root == "support" {
        // UNIMPLEMENTED: import cogs.support (/home/hatch/workspace/BOT-xlate-src/tools/export_action_guides.py:38:8)
        return dict(SUPPORT_GENRES);
    }
    if root == "vc" {
        // UNIMPLEMENTED: import core.vc.common (/home/hatch/workspace/BOT-xlate-src/tools/export_action_guides.py:42:8)
        return dict(VOICE_GENRES);
    }
    if root == "game" {
        return HashMap::from([("games", ("ゲーム一覧", ""))]);
    }
    HashMap::from([("help", ("ヘルプ", ""))])
}

fn _vc_genre_by_value() -> HashMap<String, String> {
    // UNIMPLEMENTED: import core.vc.common (/home/hatch/workspace/BOT-xlate-src/tools/export_action_guides.py:51:4)
    unimplemented!()
}

// UNIMPLEMENTED: function build_action_guides: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/tools/export_action_guides.py:60:0)

// UNIMPLEMENTED: function export_action_guides: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/tools/export_action_guides.py:133:0)

fn main() {
    let mut ROOT = std::env::current_exe().unwrap().parents[1];
    if !sys.path.contains(&(ROOT.to_string())) {
        sys.path.insert(0, (ROOT.to_string()));
    }
    let mut parser = argparse::ArgumentParser();
    parser.add_argument("-o", "--output");
    let mut args = parser.parse_args(argv);
    let mut output = if args.output {
        std::path::PathBuf::from(args.output)
    } else {
        ()
    };
    let mut guides = export_action_guides();
    let mut text = serde_json::to_string(&guides).unwrap() + "\n";
    if output {
        std::fs::write(&output, text).unwrap();
        println!(
            "{} 件のアクションを {} に書き出しました。",
            guides["total"],
            output.display()
        );
    } else {
        sys.stdout.write(text);
    }
    return 0;
    // UNIMPLEMENTED: raise is not supported in v1 (no exception mapping) (/home/hatch/workspace/BOT-xlate-src/tools/export_action_guides.py:157:4)
    panic!("raise");
}
