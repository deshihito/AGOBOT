//! core/game/jinrou/common.py の HELP_ROLES から、サイトの役職図鑑用データ web/lib/games/jinrou-roles.ts を作る。
//!
//! 使い方: python scripts/export_jinrou_roles.py        # 書き出す
//!         python scripts/export_jinrou_roles.py --check # 差分があれば終了コード 1
//!
//! 役職 ID は、core/game/jinrou/jinrou_guide.py の ROLE_URL_USE_SLUG が True で役職データに英語の `id` があればそれを、
//! それ以外は日本語の役職名を使う。
//! 役職一覧は ast で読み、勝ち方の文は core/game/jinrou/jinrou_guide.py の win_condition() を使う
//! （Bot の「？」ボタンと同じ文になる）。discord.py が要るので venv で実行する。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/scripts/export_jinrou_roles.py:11:0)

// UNIMPLEMENTED: import ast (/home/hatch/workspace/BOT-xlate-src/scripts/export_jinrou_roles.py:13:0)

// UNIMPLEMENTED: import shutil (/home/hatch/workspace/BOT-xlate-src/scripts/export_jinrou_roles.py:15:0)

// UNIMPLEMENTED: import core.game.jinrou (/home/hatch/workspace/BOT-xlate-src/scripts/export_jinrou_roles.py:20:0)

const TEAMS: &[(&str, &str)] = &[
    ("村人陣営", "village"),
    ("人狼陣営", "wolf"),
    ("第三者陣営", "third"),
];

// UNIMPLEMENTED: function load_help_roles: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/scripts/export_jinrou_roles.py:31:0)

fn load_use_slug(path: Path) -> bool {
    "core/game/jinrou/jinrou_guide.py の ROLE_URL_USE_SLUG（Bot のリンクとサイトの URL を同じ切り替えでそろえる）。";
    for node in ast::parse(path.read_text()).body {
        if isinstance(node, ast.Assign)
            && node
                .targets
                .iter()
                .any(|t| isinstance(*t, ast.Name) && (*t).id == "ROLE_URL_USE_SLUG")
        {
            return bool(ast::literal_eval(node.value));
        }
    }
    true
}

// UNIMPLEMENTED: function normalize: parameter `entry` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/scripts/export_jinrou_roles.py:55:0)

// UNIMPLEMENTED: function build_roles: return type annotation has no Rust equivalent in v1 (/home/hatch/workspace/BOT-xlate-src/scripts/export_jinrou_roles.py:76:0)

// UNIMPLEMENTED: function render_ts: parameter `roles` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/scripts/export_jinrou_roles.py:89:0)

fn main() {
    sys.path.insert(
        0,
        (std::env::current_exe()
            .unwrap()
            .parent()
            .unwrap()
            .to_path_buf()
            .parent()
            .unwrap()
            .to_path_buf()
            .to_string()),
    );
    let mut ROOT = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
        .parent()
        .unwrap()
        .to_path_buf();
    let mut COG = ROOT
        .join("core")
        .join("game")
        .join("jinrou")
        .join("common.py");
    let mut ASSETS = ROOT.join("Assets");
    let mut OUT_TS = ROOT
        .join("web")
        .join("lib")
        .join("games")
        .join("jinrou-roles.ts");
    let mut IMG_DIR = ROOT.join("web").join("public").join("img").join("jinrou");
    let mut USE_SLUG = load_use_slug();
    let mut roles = build_roles();
    let mut ts = render_ts(roles);
    if argv.contains(&"--check") {
        let mut current = if OUT_TS.exists() {
            std::fs::read_to_string(&OUT_TS).unwrap()
        } else {
            ""
        };
        if current != ts {
            println!("{}", "web/lib/games/jinrou-roles.ts が古いです。scripts/export_jinrou_roles.py を実行してください。");
            return 1;
        }
        return 0;
    }
    IMG_DIR.mkdir();
    for r in roles {
        if r["image"] {
            shutil::copyfile(
                r["_src"],
                IMG_DIR.join(std::path::PathBuf::from(r["image"]).name),
            );
        }
    }
    std::fs::write(&OUT_TS, ts).unwrap();
    let mut missing = roles
        .iter()
        .filter(|r| !**r["image"])
        .map(|r| *r["name"])
        .collect();
    println!(
        "{} 役職を書き出しました。絵がない役職: {}",
        (roles.len() as i64),
        missing || "なし"
    );
    return 0;
    sys::exit(main(sys.argv[unimplemented!()]));
}
