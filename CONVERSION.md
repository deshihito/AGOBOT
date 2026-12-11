# 変換カバレッジとビルド到達点（実測 2026-12-11）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `8760268`（PR #18 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：8.7 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-11） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 80,120 | 76,737 |
| 変換済みノード | 67,489（84.23%） | 57,646（75.12%） |
| うち full | 62,365 | 51,489 |
| うち partial | 5,124 | 6,157 |
| 未対応ノード | 12,631（15.77%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #17 時点は 83.72% / 未対応 12,877 / cargo 4,928。PR #18 で dataclass kwargs・フィールド型推論・datetime を追加。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Import | 3,388 |
| Function | 2,543 |
| Class | 2,445 |
| MethodCall | 1,886 |
| Call | 1,685 |
| AnnAssign | 147 |
| Try | 120 |
| Slice | 70 |
| Assign | 61 |
| JoinedStr | 55 |
| Global | 55 |
| Decorator | 46 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 720 | keyword arguments are not supported |
| 712 | inheritance from unittest.TestCase is not supported in v1 |
| 389 | import `discord` has no Rust mapping |
| 354 | import `unittest` has no Rust mapping |
| 353 | inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 |
| 324 | module function `unittest.main` has no rule |
| 266 | import `discord.ext` has no Rust mapping |
| 155 | import `unittest.mock` has no Rust mapping |
| 136 | inheritance from discord.ui.View is not supported in v1 |
| 133 | method `get` has no rule |
| 131 | method `Choice` has no rule |
| 119 | function `setup` has unannotated parameter(s): bot |
| 111 | inheritance from discord.ui.Button is not supported in v1 |
| 109 | inheritance from commands.Cog is not supported in v1 |
| 92 | field `id` has no usable type annotation (from the __init__ parameter) |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check）

- 結果：失敗。エラー 4,887 件（2026-12-06版 8,853 件、-55%）。
- エラーのあるファイル 631 本、エラー 0 は 298 本（前回 198 本）。
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde_json / zip。

### エラーの切り分け（エラーコード別）

| コード | 件数 | 内容 |
|---|---|---|
| E0425 | 2,906 | 未解決の名前（未対応 import・未変換項目の参照） |
| E0308 | 960 | 型不一致 |
| E0599 | 316 | メソッドなし |
| E0609 | 130 | フィールドなし |
| E0277 | 233 | トレイト未実装 |
| E0606 | 66 | 代入先が不正 |
| その他 | 276 | E0433 / E0369 / E0658 等 |

## 4. 前回からの構成差分

- 変換方式：ファイル単体変換（`convert_source`）+ 外部配線スクリプトから、
  エンジンのプロジェクト変換（`convert-project`）へ変更。プロジェクト内
  import が `use crate::...` へ解決され、配線ファイルは 130 本から
  エンジン生成分のみになった（src は 1,052 → 929 ファイル）。
- `module-name-map.json` は廃止（改名はエンジン内部で完結）。
- Python 以外の複写は 2,875 → 2,876 件（web の tact-ai 追加分を含む）。
