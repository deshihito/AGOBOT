# 変換カバレッジとビルド到達点（実測 2026-12-14）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `298dcb3`（PR #51 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：28.5 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-14 / PR #51） | 前回（2026-12-14 / PR #50） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 351,651 | 351,253 |
| 変換済みノード | 338,177（96.17%） | 337,672（96.13%） |
| うち full | 318,392 | 317,953 |
| うち partial | 19,785 | 19,719 |
| 未対応ノード | 13,474（3.83%） | 13,581（3.87%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #51（batch36）で 1 引数 `HashMap.get(k)` および `Option<Value>` / `Option<HashMap<K, V>>` の読み取り辞書メソッド（`get`/`keys`/`values`/`items`/`copy`）、`GeneratorExp` への `.iter()`/`.iter().cloned()` 二重付与修正と `next(gen, None/default)` の型整合化、内包表記変数の `Option`/`Namespace` 属性および `.get()` 型伝播、`__XlateMock`/`__XlateAllowedMentions` の `serde::Serialize` 導出伝播を追加。PR #50 比で総ノード +398・変換済み +505 は 43 ファイルでの解禁に伴う従来スキップサブツリーの露出計上分であり、露出増を含めても未対応は -107（13,581 → 13,474）純減（`assert` 引数型未証明は 2,022 → 1,937 で初の 2,000 割れ）、**変換率 96.17%** に到達した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 5,191 |
| Function | 2,538 |
| MethodCall | 2,511 |
| Import | 1,377 |
| Class | 563 |
| Assign | 392 |
| With | 361 |
| Try | 124 |
| Slice | 88 |
| Decorator | 74 |
| AsyncWith | 60 |
| Attribute | 37 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 1,937 | argument type cannot be proven for assertion comparison |
| 520 | keyword arguments are not supported |
| 206 | isinstance target/class is not statically known |
| 191 | method `get` has no rule |
| 172 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 156 | unknown function `getattr` (no rule; not defined in this module) |
| 129 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 114 | method `assert_awaited_once` has no rule |
| 99 | function `callback` has unannotated parameter(s): interaction |
| 92 | assignment target is unsupported |
| 86 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 83 | import `numpy` has no Rust mapping |
| 79 | unittest.mock.patch `with` is unsupported (patching a module attribute or statically-dispatched method cannot be redirected) |
| 77 | assignment to discord UI .callback attribute is unsupported |
| 77 | inheritance from discord.ui.View is not supported in v1 |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。

## 3. ビルド到達点（cargo check / rustc シャード計測）

- 結果：失敗。フル cargo check はVM資源制約で完走不可。
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #50 との直接比較：
  - PR #50（`92d2c4d`）：生合計 9,139、較正推定 7,818、エラー密度 2.71%（9,139 / 337,672）
  - PR #51（`298dcb3`）：**生合計 8,988（-151、-1.65%、初の 9,000 割れ）**、較正推定 **7,689**、エラー密度 **2.66%（-0.05pp）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #50 → PR #51）

| コード | 件数 | PR #50 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,662 | +0 | 未解決の import（シャード起因・露出増含む） |
| E0308 | 1,873 | +7 | 型不一致 |
| E0599 | 1,743 | -50 | メソッドなし |
| E0609 | 744 | +1 | フィールドなし |
| E0433 | 558 | +0 | 未解決のモジュール/クレート |
| E0277 | 452 | -120 | トレイト未実装 |
| E0382 | 124 | +15 | ムーブ後使用 |
| E0434 | 110 | +0 | 動的環境キャプチャ |
| E0608 | 103 | +0 | 添字不可 |
| E0615 | 56 | +0 | フィールドへの呼び出し |
| E0061 | 55 | +0 | 引数個数不一致 |
| E0067 | 49 | +0 | 不正な代入左辺 |
| E0507 | 48 | +0 | 参照からのムーブ |
| E0271 | 45 | +1 | 関連型不一致 |
| E0368 | 42 | +0 | 複合代入トレイト未実装 |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
