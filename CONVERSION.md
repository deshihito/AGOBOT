# 変換カバレッジとビルド到達点（実測 2026-12-11）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `d48425b`（PR #28 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：9.76 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-11） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 244,445 | 76,737 |
| 変換済みノード | 221,087（90.44%） | 57,646（75.12%） |
| うち full | 208,260 | 51,489 |
| うち partial | 12,827 | 6,157 |
| 未対応ノード | 23,358（9.56%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #28 でassert引数型の型伝播拡大を追加（総ノード増は関数本体解錠による、会計水増しなし）。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 9,824 |
| MethodCall | 5,308 |
| Function | 2,965 |
| Import | 2,812 |
| Class | 887 |
| With | 433 |
| Try | 277 |
| Assign | 272 |
| Slice | 124 |
| AnnAssign | 101 |
| JoinedStr | 72 |
| Decorator | 49 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 5,432 | argument type cannot be proven for assertion comparison |
| 1,423 | keyword arguments are not supported |
| 398 | import `discord` has no Rust mapping |
| 394 | method `get` has no rule |
| 376 | `with` context manager is unsupported |
| 322 | unittest.mock.AsyncMock is unsupported (mock patching requires indirection the converter does not model) |
| 283 | isinstance target/class is not statically known |
| 268 | import `discord.ext` has no Rust mapping |
| 228 | assignment target is unsupported |
| 160 | unittest.mock is unsupported (mock patching requires indirection the converter does not model) |
| 133 | unknown function `getattr` (no rule; not defined in this module) |
| 131 | default argument requires non-literal expression or unsupported parameter signature |
| 124 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 119 | function `setup` has unannotated parameter(s): bot |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check）

- 結果：失敗。フル cargo check はVMで完走不可（名前解決だけで1時間級）。シャード指数（K=16、batch13較正比1.169）19,632、較正推定 約16,800件。前回指数16,872からの増加は変換済みノード+21.5%の露出分で、エラー密度は9.27%→8.88%。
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
