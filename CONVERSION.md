# 変換カバレッジとビルド到達点（実測 2026-12-11）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `736c1dc`（PR #44 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：43.6 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-11） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 336,097 | 76,737 |
| 変換済みノード | 321,244（95.58%） | 57,646（75.12%） |
| うち full | 303,663 | 51,489 |
| うち partial | 17,581 | 6,157 |
| 未対応ノード | 14,853（4.42%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #44 で注釈完全性（typing別名・object・前方参照）・パラメータ証拠join・try内break/continue・dict unpacking/starredを追加。総ノード増（+3,894）は停止点の先でスキップされていた本体の発行・計上分（converted +4,050）。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 5,653 |
| Function | 2,782 |
| Import | 1,633 |
| MethodCall | 2,673 |
| Class | 566 |
| Try | 162 |
| With | 382 |
| Assign | 412 |
| Slice | 109 |
| JoinedStr | 71 |
| Decorator | 74 |
| AnnAssign | 54 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 2,434 | argument type cannot be proven for assertion comparison |
| 520 | keyword arguments are not supported |
| 225 | method `get` has no rule |
| 196 | isinstance target/class is not statically known |
| 161 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 155 | unknown function `getattr` (no rule; not defined in this module) |
| 121 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 117 | assignment target is unsupported |
| 114 | method `assert_awaited_once` has no rule |
| 107 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 99 | function `callback` has unannotated parameter(s): interaction |
| 83 | import `numpy` has no Rust mapping |
| 79 | assignment to discord UI .callback attribute is unsupported |
| 78 | inheritance from discord.ui.View is not supported in v1 |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check）

- 結果：失敗。フル cargo check はVMで完走不可。シャード指数（K=16、batch13較正比1.169）22,196、較正推定 約19,000件、エラー密度6.91%。
- エラーのあるファイルはシャード計測で 785 本（シャード起因の未解決参照を含む指数計測のため絶対数ではない）。
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde_json / zip。

### エラーの切り分け（エラーコード別）

| コード | 件数 | 内容 |
|---|---|---|
| E0425 | 9,690 | 未解決の名前（未対応 import・未変換項目の参照、シャード起因含む） |
| E0432 | 2,875 | 未解決の import（シャード起因含む） |
| E0599 | 2,090 | メソッドなし |
| E0308 | 2,030 | 型不一致 |
| E0277 | 1,134 | トレイト未実装 |
| E0609 | 1,234 | フィールドなし |
| E0433 | 1,519 | 未解決のモジュール/クレート |
| その他 | 724 | E0369 / E0606 / E0605 / E0061 / E0608 等 |

## 4. 前回からの構成差分

- 変換方式：ファイル単体変換（`convert_source`）+ 外部配線スクリプトから、
  エンジンのプロジェクト変換（`convert-project`）へ変更。プロジェクト内
  import が `use crate::...` へ解決され、配線ファイルは 130 本から
  エンジン生成分のみになった（src は 1,052 → 929 ファイル）。
- `module-name-map.json` は廃止（改名はエンジン内部で完結）。
- Python 以外の複写は 2,875 → 2,876 件（web の tact-ai 追加分を含む）。
