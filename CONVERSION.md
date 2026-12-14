# 変換カバレッジとビルド到達点（実測 2026-12-14）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `41be096`（PR #56 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`

## 1. カバレッジ

| 項目 | 今回（2026-12-14 / PR #56） | 前回（2026-12-14 / PR #55） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 353,725 | 353,616 |
| 変換済みノード | 340,682（96.31%） | 340,540（96.30%） |
| うち full | 319,997 | 319,860 |
| うち partial | 20,685 | 20,680 |
| 未対応ノード | 13,043（3.69%） | 13,076（3.70%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #56（batch41）で、汎用タプル展開代入（ネストタプル・ワイルドカード `_`・属性/添字ターゲット）と通常クラスメソッドの `&mut self` 自動判定（`E0594` 31→0 全廃）、タプルリテラル既定引数/フィールド型推論・`Mock` フィールド推論、`uuid.uuid4().hex`、型付きコンテナ（`Vec<T>`・`HashMap<K, V>`・`HashSet<T>`）の空比較・真偽 `unittest` アサーションを追加した。PR #55 比で変換済み +142・総ノード +109・未対応 **-33 純減**（13,076 → 13,043、**変換率 96.31% / +0.01pp**）。K=16 cargo は生合計 **8,289（-50）**、較正推定 **7,091（-42）**、エラー密度 **2.43%（-0.02pp）** へ改善した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 4,804 |
| MethodCall | 2,528 |
| Function | 2,517 |
| Import | 1,373 |
| Class | 561 |
| Assign | 362 |
| With | 361 |
| Try | 124 |
| Slice | 83 |
| Decorator | 74 |
| AsyncWith | 60 |
| Attribute | 37 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 1,684 | argument type cannot be proven for assertion comparison |
| 521 | keyword arguments are not supported |
| 207 | isinstance target/class is not statically known |
| 187 | method `get` has no rule |
| 173 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 136 | unknown function `getattr` (no rule; not defined in this module) |
| 129 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 114 | method `assert_awaited_once` has no rule |
| 99 | function `callback` has unannotated parameter(s): interaction |
| 83 | import `numpy` has no Rust mapping |
| 80 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 79 | unittest.mock.patch `with` is unsupported (patching a module attribute or statically-dispatched method cannot be redirected) |
| 77 | assignment to discord UI .callback attribute is unsupported |
| 77 | inheritance from discord.ui.View is not supported in v1 |
| 77 | assignment to discord UI ._value attribute is unsupported |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。

## 3. ビルド到達点（cargo check / rustc シャード計測）

- 結果：失敗。フル cargo check はVM資源制約で完走不可。
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #55 との直接比較：
  - PR #55（`f2f3de3`）：生合計 8,339、較正推定 7,133、エラー密度 2.45%（8,339 / 340,540）
  - PR #56（`41be096`）：**生合計 8,289（-50）**、較正推定 **7,091（-42）**、エラー密度 **2.43%（-0.02pp）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #55 → PR #56）

| コード | 件数 | PR #55 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,683 | +0 | 未解決の import（シャード起因・露出増含む） |
| E0599 | 1,585 | +1 | メソッドなし |
| E0308 | 1,534 | -19 | 型不一致 |
| E0609 | 612 | +2 | フィールドなし |
| E0433 | 581 | +0 | 未解決のモジュール/クレート |
| E0277 | 438 | +0 | トレイト未実装 |
| E0382 | 133 | +2 | ムーブ後使用 |
| E0434 | 110 | +0 | 動的環境キャプチャ |
| E0061 | 54 | -6 | 引数個数不一致 |
| E0615 | 54 | -2 | フィールドへの呼び出し |
| E0507 | 52 | +0 | 参照からのムーブ |
| E0067 | 51 | +0 | 不正な代入左辺 |
| E0271 | 45 | +0 | 関連型不一致 |
| E0368 | 44 | +0 | 複合代入トレイト未実装 |
| E0282 | 32 | +0 | 型注釈不足 |
| E0596 | 31 | +3 | 不変束縛の可変借用 |
| E0600 | 30 | +0 |  |
| E0689 | 29 | +0 |  |
| E0594 | 0 | -31 | 不変参照への代入 |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
