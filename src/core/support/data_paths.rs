//! data/ 保存先のパス解決と、保存先ずれ期間のデータの移行読み取り。
//!
//! core 再編成 (#505–#514 系) で各ストアモジュールが1階層深い場所へ移動した
//! 際、`Path(__file__).resolve().parent.parent / "data" / ...` の計算がそのまま
//! コピーされ、保存先が本来の ``<repo>/data/`` ではなく ``<repo>/core/data/``
//! (zetamodoki_custom は ``<repo>/core/game/data/``) を指していた。その期間の
//! 書き込みは旧パス (stray) 側に行われている。
//!
//! 移行読み取りの意味論 (2026-11-16 変更):
//!
//! - 書き込みは常に正規パス (``default_path``) だけに行う
//! - 読み取りは正規パスを正とする。stray は「正規ファイルが存在しない
//!   (読めない) ときだけ」初回移行として読む
//! - 正規ファイルが存在する場合は stray があっても無視し、警告ログを出す
//!   (同じ stray についてプロセス内で1回だけ)。無視される stray は
//!   退避・削除して構わない
//! - 環境変数で保存先が指定されている場合は移行処理を働かせない
//!   (呼び出し側が「保存先 = 既定パス」のときだけ移行読み取りを行う)
//!
//! 旧意味論 (stray 優先・マージ) は、移行完了後も起動のたびに stray を
//! 読み続けるため、正規パス側で行ったリセット等の変更が凍結した stray の
//! 値で毎起動巻き戻される事故 (2026-11-14 の経済リセット巻き戻し) を
//! 起こした。そのため「初回移行のみ」に改めた (PR #525 の MIQ と同じ方式)。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/support/data_paths.py:26:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/support/data_paths.py:29:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/support/data_paths.py:31:0)

// UNIMPLEMENTED: import core.paths (/home/hatch/workspace/BOT-xlate-src/core/support/data_paths.py:33:0)

fn repo_root() -> Path {
    "リポジトリルートを返す (解決の正は core/paths.py)。";
    _shared_repo_root()
}

fn data_path(filename: String) -> Path {
    "正規の保存先 ``<repo>/data/<filename>`` を返す。";
    _REPO_ROOT / "data" / filename
}

// UNIMPLEMENTED: function stray_path: parameter `module_file` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/support/data_paths.py:51:0)

fn read_json(path: Path) -> Option<Any> {
    "JSON ファイルを読む。無い・壊れている・読めない場合は None。";
    // UNIMPLEMENTED: try/except has no error mapping table in v1; the try body is emitted, the handlers are not (/home/hatch/workspace/BOT-xlate-src/core/support/data_paths.py:63:4)
    return Some(
        serde_json::from_str::<serde_json::Value>(
            &std::fs::read_to_string(&std::path::PathBuf::from(path)).unwrap(),
        )
        .unwrap(),
    );
}

fn note_stray_ignored(stray: Path, canonical: Option<Path>) {
    "正規ファイルが存在するため stray を無視したことを警告する。\n\n    同じ stray についてはプロセス内で1回だけ警告する。独自の読み取り\n    実装を持つストア (lottery / usage_stats 等) からも使う共通入口。\n    ";
    let mut key = (std::path::PathBuf::from(stray).to_string());
    if _warned_strays.contains(&key) {
        return;
    }
    _warned_strays.add(key);
    logger.warning("data_paths: 旧保存先 %s にデータが残っていますが、正規保存先 %s が存在するため無視します (stray は正規ファイルが無い場合の初回移行にだけ使います)。旧ファイルは退避・削除できます", stray, canonical);
}

fn fill_merge(canonical: Any, stray: Any) -> Any {
    "dict 型ストアのマージ: 旧パス (stray) を主、正規パスは補完のみ。\n\n    旧意味論のマージ規則の記録として残すヘルパーで、現在の\n    ``load_migrated`` はマージを行わない (正規パスが正、stray は\n    正規ファイルが無い場合にだけ丸ごと読む)。\n    ";
    if !isinstance(canonical, dict) || !isinstance(stray, dict) {
        return stray;
    }
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/data_paths.py:100:4)
    for (key, stray_value) in stray.items() {
        let mut canonical_value = merged.get(key);
        if isinstance(canonical_value, dict) && isinstance(stray_value, dict) {
            let mut inner = dict(canonical_value);
            inner.update(stray_value);
            merged[(key) as usize] = inner;
        } else {
            merged[(key) as usize] = stray_value;
        }
    }
    merged
}

// UNIMPLEMENTED: function load_migrated: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/support/data_paths.py:112:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut _REPO_ROOT = repo_root();
    // UNIMPLEMENTED: annotated assignment has no usable type annotation (/home/hatch/workspace/BOT-xlate-src/core/support/data_paths.py:70:0)
}
