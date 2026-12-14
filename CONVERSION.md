# 変換カバレッジとビルド到達点（実測 2026-12-14）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `b7e1484`（PR #53 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：29.8 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-14 / PR #53） | 前回（2026-12-14 / PR #52） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 352,738 | 351,680 |
| 変換済みノード | 339,476（96.24%） | 338,223（96.17%） |
| うち full | 318,869 | 318,438 |
| うち partial | 20,607 | 19,785 |
| 未対応ノード | 13,262（3.76%） | 13,457（3.83%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #53（batch38）で `Value` / `&Value` 属性読み出しの `type_of` 伝播、`getattr(Value / __XlateNamespace, attr, None)` の戻り型推論修正（`()` 誤推論の解消）、`Option<Value>` / `Option<__XlateNamespace>` に対する 2/3 引数 `getattr` および `hasattr` 対応、既宣言ローカル変数へのコンテナリテラル（`dict`/`list`/`set`/`tuple`）再代入時の型強制を追加。PR #52 比で総ノード +1,058・変換済み +1,253（132 ファイルで変化、`Value.attr` および `getattr` 型伝播拡大による従来スキップ分の露出計上）、未対応は **-195 純減**（13,457 → 13,262、`assert` 引数型未証明が 1,937 → 1,740 `-197`、`unknown function getattr` が 156 → 136 `-20`）、**変換率 96.24%** に到達した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 4,976 |
| MethodCall | 2,537 |
| Function | 2,532 |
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
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #52 との直接比較：
  - PR #52（`f089717`）：生合計 8,869、較正推定 7,587、エラー密度 2.62%（8,869 / 338,223）
  - PR #53（`b7e1484`）：**生合計 8,451（-418、-4.71%）**、較正推定 **7,229**、エラー密度 **2.49%（-0.13pp、初の2.5%割れ）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #52 → PR #53）

| コード | 件数 | PR #52 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,662 | +0 | 未解決の import（シャード起因・露出増含む） |
| E0308 | 1,630 | -133 | 型不一致 |
| E0599 | 1,599 | -128 | メソッドなし |
| E0609 | 610 | -134 | フィールドなし |
| E0433 | 559 | +1 | 未解決のモジュール/クレート |
| E0277 | 438 | -18 | トレイト未実装 |
| E0382 | 129 | +2 | ムーブ後使用 |
| E0434 | 110 | +0 | 動的環境キャプチャ |
| E0608 | 103 | +0 | 添字不可 |
| E0615 | 56 | +0 | フィールドへの呼び出し |
| E0061 | 55 | +0 | 引数個数不一致 |
| E0067 | 49 | +0 | 不正な代入左辺 |
| E0507 | 48 | +0 | 参照からのムーブ |
| E0271 | 45 | +0 | 関連型不一致 |
| E0368 | 42 | +0 | 複合代入トレイト未実装 |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
