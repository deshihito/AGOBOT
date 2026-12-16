# 変換カバレッジとビルド到達点（実測 2026-12-16）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `99d7413`（PR #61・PR #62 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`

## 1. カバレッジ

| 項目 | 今回（2026-12-16 / PR #62） | 前回（2026-12-16 / PR #60） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 353,951 | 353,951 |
| 変換済みノード | 341,045（96.35%） | 341,045（96.35%） |
| うち full | 320,310 | 320,347 |
| うち partial | 20,735 | 20,698 |
| 未対応ノード | 12,906（3.65%） | 12,906（3.65%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #61（batch46）でキーワード専用引数 `*` 区切り整合、Discord UI アイテムの `__XlateUiItem` 変換、`Vec::append` の汎用型整合、ロガー/f-string の `Path`/`bytes`/`Value` 整形を修正し、PR #62（batch47）で継承メソッド・コンストラクタの引数型推論伝播、`Value` 期待位置での `ListLit`/`TupleLit`、HashMap 添字代入の値型ヒント、再代入される `&str` 初期化ローカルの `String` 昇格を追加した。変換率は **96.35%**（`341,045 / 353,951`、`unsupported=12,906`）を維持しつつ、K=16 cargo は PR #60 比で生合計 **7,904（-213）**、較正推定 **6,761（-183）**、エラー密度 **2.32%（2.3176%、-0.0624pp 改善）** へ大幅改善した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---:|
| Call | 4,739 |
| Function | 2,513 |
| MethodCall | 2,472 |
| Import | 1,373 |
| Class | 561 |
| Assign | 362 |
| With | 361 |
| Try | 124 |
| Slice | 75 |
| Decorator | 74 |
| AsyncWith | 60 |
| Attribute | 37 |

### 未対応ノードの上位理由

| 件数 | 理由 |
|---:|---|
| 1,633 | argument type cannot be proven for assertion comparison |
| 522 | keyword arguments are not supported |
| 199 | isinstance target/class is not statically known |
| 186 | method `get` has no rule |
| 173 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 136 | unknown function `getattr` (no rule; not defined in this module) |
| 129 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 114 | method `assert_awaited_once` has no rule |
| 99 | function `callback` has unannotated parameter(s): interaction |
| 83 | import `numpy` has no Rust mapping |
| 79 | unittest.mock.patch `with` is unsupported (patching a module attribute or statically-dispatched method cannot be redirected) |
| 77 | assignment to discord UI .callback attribute is unsupported |
| 77 | inheritance from discord.ui.View is not supported in v1 |
| 77 | assignment to discord UI ._value attribute is unsupported |
| 74 | `with` context manager is unsupported |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。

## 3. ビルド到達点（cargo check / rustc シャード計測）

- 結果：失敗。フル cargo check はVM資源制約で完走不可。
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #60 との直接比較：
  - PR #60（`f93a1b7`）：生合計 8,117、較正推定 6,944、エラー密度 2.38%（2.3800%）
  - PR #62（`99d7413`）：**生合計 7,904（-213）**、較正推定 **6,761（-183）**、エラー密度 **2.32%（2.3176%）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #60 → PR #62）

| コード | 件数 | PR #60 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,683 | +0 | 未解決の import（シャード起因・露出増含む） |
| E0599 | 1,550 | +3 | メソッドなし |
| E0308 | 1,250 | -212 | 型不一致 |
| E0609 | 606 | +0 | フィールドなし |
| E0433 | 581 | +0 | 未解決のモジュール/クレート |
| E0277 | 415 | -7 | トレイト未実装 |
| E0382 | 145 | +5 | ムーブ後使用 |
| E0434 | 110 | +0 | 動的環境キャプチャ |
| E0507 | 58 | +2 | 参照からのムーブ |
| E0061 | 54 | +0 | 引数個数不一致 |
| E0615 | 54 | +0 | フィールドへの呼び出し |
| E0067 | 51 | +0 | 不正な代入左辺 |
| E0368 | 38 | -6 | 複合代入トレイト未実装 |
| E0596 | 31 | +0 | 不変束縛の可変借用 |
| E0600 | 30 | +0 |  |
| E0282 | 29 | +0 | 型注釈不足 |
| E0689 | 29 | +0 |  |
| E0606 | 28 | +0 |  |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
