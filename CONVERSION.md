# 変換カバレッジとビルド到達点（実測 2026-12-14）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `92d2c4d`（PR #50 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：29.0 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-14 / PR #50） | 前回（2026-12-14 / PR #49） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 351,253 | 350,084 |
| 変換済みノード | 337,672（96.13%） | 336,128（96.01%） |
| うち full | 317,953 | 316,783 |
| うち partial | 19,719 | 19,345 |
| 未対応ノード | 13,581（3.87%） | 13,956（3.99%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #50（batch35）でタプル展開の型伝播・降下（`__XlateCall` / `Option<__XlateCall>` 2 要素展開、`Option<(...)>` 展開、`Vec<T>` / `Value` シーケンス展開）、`Option<T>` / `Option<Value>` 属性読み出し・`@property`・ユーザメソッド呼び出し解決、`assertIsInstance` / `assertNotIsInstance` の静的判定フォールバック、外側ローカル変数を捕捉する非再帰ネスト `def` のクロージャ化を追加。PR #49 比で総ノード +1,169・変換済み +1,544 は 78 ファイルでの解禁に伴う従来スキップサブツリーの露出計上分であり、露出増を含めても未対応は -375（13,956 → 13,581）純減し、**変換率 96.13%** に到達した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 5,276 |
| Function | 2,538 |
| MethodCall | 2,530 |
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
| 2,022 | argument type cannot be proven for assertion comparison |
| 520 | keyword arguments are not supported |
| 206 | isinstance target/class is not statically known |
| 192 | method `get` has no rule |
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
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #49 との直接比較：
  - PR #49（`cf80073`）：生合計 9,312、較正推定 7,966、エラー密度 2.77%（9,312 / 336,128）
  - PR #50（`92d2c4d`）：**生合計 9,139（-173、-1.86%）**、較正推定 **7,818**、エラー密度 **2.71%（-0.06pp）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #49 → PR #50）

| コード | 件数 | PR #49 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,662 | +0 | 未解決の import（シャード起因・露出増含む） |
| E0308 | 1,866 | -9 | 型不一致 |
| E0599 | 1,793 | +30 | メソッドなし |
| E0609 | 743 | -177 | フィールドなし |
| E0277 | 572 | +16 | トレイト未実装 |
| E0433 | 558 | +0 | 未解決のモジュール/クレート |
| E0434 | 110 | -52 | 動的環境キャプチャ |
| E0382 | 109 | +1 | ムーブ後使用 |
| E0608 | 103 | +9 | 添字不可 |
| E0615 | 56 | +0 | フィールドへの呼び出し |
| E0061 | 55 | -2 | 引数個数不一致 |
| E0067 | 49 | +0 | 不正な代入左辺 |
| E0507 | 48 | +2 | 参照からのムーブ |
| E0271 | 44 | +0 | 関連型不一致 |
| E0368 | 42 | +1 | 複合代入トレイト未実装 |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
