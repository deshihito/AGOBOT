# 変換カバレッジとビルド到達点（実測 2026-12-11）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `e94b1e7`（PR #15 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：7.4 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-11） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 66,745 | 76,737 |
| 変換済みノード | 54,498（81.65%） | 57,646（75.12%） |
| うち full | 49,914 | 51,489 |
| うち partial | 4,584 | 6,157 |
| 未対応ノード | 12,247（18.35%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #14 時点は 80.37% / 未対応 12,536 / cargo 4,375。PR #15 でデコレータ・f-string書式・Path・reパック・組込み関数を追加。総ノード 63,872 → 66,745（+2,873）は Path/set[T]/前方参照注釈で却下されていた関数・クラスの本体が計上対象に入る分母拡大。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Import | 3,648 |
| Function | 2,623 |
| Class | 2,474 |
| MethodCall | 1,363 |
| Call | 1,335 |
| Stmt | 200 |
| AnnAssign | 147 |
| Try | 106 |
| Slice | 63 |
| Global | 53 |
| JoinedStr | 46 |
| Decorator | 44 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 712 | inheritance from unittest.TestCase is not supported in v1 |
| 566 | keyword arguments are not supported |
| 389 | import `discord` has no Rust mapping |
| 388 | variadic parameters (*args/**kwargs) are not supported in v1 |
| 354 | import `unittest` has no Rust mapping |
| 353 | inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 |
| 324 | module function `unittest.main` has no rule |
| 266 | import `discord.ext` has no Rust mapping |
| 200 | class-level statements other than methods are not supported in v1 |
| 155 | import `unittest.mock` has no Rust mapping |
| 153 | import `types` has runtime use (types) and is not erased |
| 136 | inheritance from discord.ui.View is not supported in v1 |
| 131 | method `Choice` has no rule |
| 125 | field `id` has no usable type annotation (from the __init__ parameter) |
| 123 | method `get` has no rule |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check）

- 結果：失敗。エラー 3,987 件（2026-12-06版 8,853 件、-55%）。
- エラーのあるファイル 626 本、エラー 0 は 303 本（前回 198 本）。
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde_json / zip。

### エラーの切り分け（エラーコード別）

| コード | 件数 | 内容 |
|---|---|---|
| E0425 | 2,357 | 未解決の名前（未対応 import・未変換項目の参照） |
| E0308 | 702 | 型不一致 |
| E0599 | 315 | メソッドなし |
| E0609 | 205 | フィールドなし |
| E0277 | 139 | トレイト未実装 |
| E0606 | 61 | 代入先が不正 |
| その他 | 208 | E0433 / E0369 / E0658 等 |

## 4. 前回からの構成差分

- 変換方式：ファイル単体変換（`convert_source`）+ 外部配線スクリプトから、
  エンジンのプロジェクト変換（`convert-project`）へ変更。プロジェクト内
  import が `use crate::...` へ解決され、配線ファイルは 130 本から
  エンジン生成分のみになった（src は 1,052 → 929 ファイル）。
- `module-name-map.json` は廃止（改名はエンジン内部で完結）。
- Python 以外の複写は 2,875 → 2,876 件（web の tact-ai 追加分を含む）。
