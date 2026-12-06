//! リポジトリ配置の基底: パス解決の唯一の入口。
//!
//! 各モジュールが ``Path(__file__).resolve().parents[N]`` でリポジトリ
//! ルートやアセットを個別に計算するのをやめ、ここに集約する。モジュール
//! を別の階層へ移しても参照がずれないよう、ルートは「同梱フォント
//! (font.ttf) と assets/fonts/ の両方を持つ最下位の祖先」で解決する
//! (旧 core/support/data_paths.py / exp / miq / welcome に複製されていた
//! 解決ロジックの統合先)。見つからない場合だけ、このファイルの配置
//! (core/ 直下) を前提にフォールバックする。
//!
//! 既定:
//! - 実行時データの保存先は ``data_path()`` (``<repo>/data/<name>``) だけ。
//!   旧保存先 (stray) の移行読み取りは core/support/data_paths.py が担う。
//! - 新規コードで ``parents[N]`` によるルート計算を書かない。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/paths.py:17:0)

fn repo_root() -> Path {
    "リポジトリルートを返す (パス解決の正)。";
    let mut here = std::env::current_exe().unwrap();
    for anc in here.parents {
        if anc / "font.ttf".is_file() && anc / "assets" / "fonts".is_dir() {
            return anc;
        }
    }
    here.parents[1]
}

fn data_path(filename: String) -> Path {
    "正規の保存先 ``<repo>/data/<filename>`` を返す。";
    DATA_DIR / filename
}

// UNIMPLEMENTED: function asset_path: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/paths.py:54:0)

// UNIMPLEMENTED: function shared_asset_path: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/paths.py:59:0)

fn font_path(filename: String) -> Path {
    "``assets/fonts/<filename>`` の同梱フォントパスを返す。";
    FONTS_DIR / filename
}

fn main() {
    let mut REPO_ROOT = repo_root();
    let mut DATA_DIR = REPO_ROOT / "data";
    let mut ASSETS_DIR = REPO_ROOT / "Assets";
    let mut SHARED_ASSETS_DIR = REPO_ROOT / "assets";
    let mut FONTS_DIR = SHARED_ASSETS_DIR / "fonts";
    let mut DEFAULT_FONT_PATH = REPO_ROOT / "font.ttf";
}
