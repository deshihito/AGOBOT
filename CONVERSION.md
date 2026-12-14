# 変換カバレッジとビルド到達点（実測 2026-12-14）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `7c17c9f`（PR #54 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：27.2 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-14 / PR #54） | 前回（2026-12-14 / PR #53） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 352,738 | 352,738 |
| 変換済みノード | 339,486（96.24%） | 339,476（96.24%） |
| うち full | 318,869 | 318,869 |
| うち partial | 20,617 | 20,607 |
| 未対応ノード | 13,252（3.76%） | 13,262（3.76%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #54（batch39）でネストコンテナリテラルの二重強制防止（`expr_list_lit` / `expr_tuple_lit` / `expr_dict_lit` に `!literal_already_expected` ガード追加）、`Option<...>` / `&Vec<T>` / `&HashMap<K, V>` の添字読み出し展開、再代入・破壊される `&Value` / `&PathBuf` 引数の所有シャドウ（`let mut p = p.clone();`）と `&Value` ローカル変数の所有化、`BoolOp` フォールバック形式の括弧補完を追加。PR #53 比で総ノード ±0（分母増ゼロ）・変換済み +10・未対応 **-10 純減**（13,262 → 13,252、`setdefault` 17 → 11、`pop` 22 → 18）、**変換率 96.24%** を維持しつつ K=16 cargo エラー密度を **2.46%** へ削減した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 4,976 |
| Function | 2,532 |
| MethodCall | 2,527 |
| Import | 1,376 |
| Class | 561 |
| Assign | 374 |
| With | 362 |
| Try | 124 |
| Slice | 91 |
| Decorator | 74 |
| AsyncWith | 60 |
| Attribute | 37 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 1,740 | argument type cannot be proven for assertion comparison |
| 521 | keyword arguments are not supported |
| 207 | isinstance target/class is not statically known |
| 188 | method `get` has no rule |
| 173 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 136 | unknown function `getattr` (no rule; not defined in this module) |
| 129 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 114 | method `assert_awaited_once` has no rule |
| 99 | function `callback` has unannotated parameter(s): interaction |
| 88 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 83 | import `numpy` has no Rust mapping |
| 79 | unittest.mock.patch `with` is unsupported (patching a module attribute or statically-dispatched method cannot be redirected) |
| 77 | assignment to discord UI .callback attribute is unsupported |
| 77 | inheritance from discord.ui.View is not supported in v1 |
| 77 | assignment to discord UI ._value attribute is unsupported |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。

## 3. ビルド到達点（cargo check / rustc シャード計測）

- 結果：失敗。フル cargo check はVM資源制約で完走不可。
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #53 との直接比較：
  - PR #53（`b7e1484`）：生合計 8,451、較正推定 7,229、エラー密度 2.49%（8,451 / 339,476）
  - PR #54（`7c17c9f`）：**生合計 8,335（-116、-1.37%）**、較正推定 **7,130**、エラー密度 **2.46%（-0.03pp）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #53 → PR #54）

| コード | 件数 | PR #53 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,662 | +0 | 未解決の import（シャード起因・露出増含む） |
| E0308 | 1,607 | -23 | 型不一致 |
| E0599 | 1,586 | -13 | メソッドなし |
| E0609 | 610 | +0 | フィールドなし |
| E0433 | 559 | +0 | 未解決のモジュール/クレート |
| E0277 | 439 | +1 | トレイト未実装 |
| E0382 | 130 | +1 | ムーブ後使用 |
| E0434 | 110 | +0 | 動的環境キャプチャ |
| E0615 | 56 | +0 | フィールドへの呼び出し |
| E0061 | 55 | +0 | 引数個数不一致 |
| E0067 | 51 | +2 | 不正な代入左辺 |
| E0507 | 50 | +2 | 参照からのムーブ |
| E0271 | 45 | +0 | 関連型不一致 |
| E0368 | 44 | +2 | 複合代入トレイト未実装 |
| E0594 | 31 | +0 | 不変参照への代入 |
| E0282 | 31 | -2 | 型注釈不足 |
| E0608 | 23 | -80 | 添字不可 |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
