# 変換カバレッジとビルド到達点（実測 2026-12-11）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `ac6a97b`（PR #30 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：9.76 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-11） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 247,713 | 76,737 |
| 変換済みノード | 225,540（91.05%） | 57,646（75.12%） |
| うち full | 212,952 | 51,489 |
| うち partial | 12,588 | 6,157 |
| 未対応ノード | 22,173（8.95%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #30 で分岐型統一・標準メソッド規則・E0308削減を追加。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 9,079 |
| MethodCall | 4,909 |
| Function | 3,239 |
| Import | 2,673 |
| Class | 772 |
| With | 377 |
| Try | 325 |
| Assign | 236 |
| Slice | 104 |
| JoinedStr | 72 |
| AnnAssign | 70 |
| Decorator | 59 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 4,902 | argument type cannot be proven for assertion comparison |
| 1,392 | keyword arguments are not supported |
| 399 | import `discord` has no Rust mapping |
| 361 | method `get` has no rule |
| 331 | `with` context manager is unsupported |
| 314 | unittest.mock.AsyncMock is unsupported (mock patching requires indirection the converter does not model) |
| 268 | import `discord.ext` has no Rust mapping |
| 236 | isinstance target/class is not statically known |
| 162 | assignment target is unsupported |
| 160 | unittest.mock is unsupported (mock patching requires indirection the converter does not model) |
| 159 | default argument requires non-literal expression or unsupported parameter signature |
| 134 | unknown function `getattr` (no rule; not defined in this module) |
| 104 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 102 | `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check）

- 結果：失敗。フル cargo check はVMで完走不可。シャード指数（K=16、batch13較正比1.169）19,025、較正推定 約16,300件、エラー密度8.44%。
- エラーのあるファイル 664 本、エラー 0 は 265 本（前回 198 本）。
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde_json / zip。

### エラーの切り分け（エラーコード別）

| コード | 件数 | 内容 |
|---|---|---|
| E0425 | 6,580 | 未解決の名前（未対応 import・未変換項目の参照） |
| E0308 | 1,674 | 型不一致 |
| E0599 | 1,694 | メソッドなし |
| E0609 | 812 | フィールドなし |
| E0277 | 1,128 | トレイト未実装 |
| E0606 | 65 | 代入先が不正 |
| その他 | 151 | E0433 / E0369 / E0434 / E0061 等 |

## 4. 前回からの構成差分

- 変換方式：ファイル単体変換（`convert_source`）+ 外部配線スクリプトから、
  エンジンのプロジェクト変換（`convert-project`）へ変更。プロジェクト内
  import が `use crate::...` へ解決され、配線ファイルは 130 本から
  エンジン生成分のみになった（src は 1,052 → 929 ファイル）。
- `module-name-map.json` は廃止（改名はエンジン内部で完結）。
- Python 以外の複写は 2,875 → 2,876 件（web の tact-ai 追加分を含む）。
