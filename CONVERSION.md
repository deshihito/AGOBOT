# 変換カバレッジとビルド到達点（実測 2026-12-16）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `53e4bf5`（PR #65・PR #66 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`

## 1. カバレッジ

| 項目 | 今回（2026-12-16 / PR #66） | 前回（2026-12-16 / PR #64） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 355,004 | 355,429 |
| 変換済みノード | 342,413（96.45%） | 342,636（96.40%） |
| うち full | 321,531 | 321,862 |
| うち partial | 20,882 | 20,774 |
| 未対応ノード | 12,591（3.55%） | 12,793（3.60%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #65（batch50）で `global` 宣言された定数リテラルの `mutable_globals` 昇格、モジュール定数の先行登録、`serde_json::Value` 添字複合代入、`__init__` 内タプルアンパック（`self.a, self.b = ...`）、未知型 `x or "default"` の短絡文字列化（`__XlateOrStr`）を追加し、PR #66（batch51）で異種値辞書定数の `data_globals` 化・`Value::Object` 変換、非サイズスライス引数の正規化、`Option<T>` の `len()`・反復展開、`f64::min/max` 化、`__classvar_*` の `'static` ライフタイム付与、未知基底負添字 `E0600` 回避を追加した。変換率は **96.45%**（`342,413 / 355,004`、`unsupported=12,591`、PR #64 比 **-202 未対応**）へ上昇しつつ、K=16 cargo は PR #64 比で生合計 **7,279（-577）**、較正推定 **6,227（-493）**、エラー密度 **2.13%（2.1258%、-0.1670pp 改善）** へ大幅に低下した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---:|
| Call | 4,601 |
| Function | 2,451 |
| MethodCall | 2,415 |
| Import | 1,380 |
| Class | 578 |
| With | 361 |
| Assign | 305 |
| Try | 125 |
| Decorator | 78 |
| Slice | 63 |
| AsyncWith | 62 |
| Attribute | 37 |

### 未対応ノードの上位理由

| 件数 | 理由 |
|---:|---|
| 1,518 | argument type cannot be proven for assertion comparison |
| 516 | keyword arguments are not supported |
| 199 | isinstance target/class is not statically known |
| 179 | method `get` has no rule |
| 173 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 140 | unknown function `getattr` (no rule; not defined in this module) |
| 129 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 112 | method `assert_awaited_once` has no rule |
| 89 | function `callback` has unannotated parameter(s): interaction |
| 83 | inheritance from discord.ui.View is not supported in v1 |
| 83 | import `numpy` has no Rust mapping |
| 79 | unittest.mock.patch `with` is unsupported (patching a module attribute or statically-dispatched method cannot be redirected) |
| 77 | assignment to discord UI .callback attribute is unsupported |
| 77 | assignment to discord UI ._value attribute is unsupported |
| 74 | `with` context manager is unsupported |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。

## 3. ビルド到達点（cargo check / rustc シャード計測）

- 結果：失敗。フル cargo check はVM資源制約で完走不可。
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #64 との直接比較：
  - PR #64（`3a29893`）：生合計 7,856、較正推定 6,720、エラー密度 2.29%（2.2928%）
  - PR #66（`53e4bf5`）：**生合計 7,279（-577）**、較正推定 **6,227（-493）**、エラー密度 **2.13%（2.1258%）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #64 → PR #66）

| コード | 件数 | PR #64 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,677 | -6 | 未解決の import（シャード起因・露出増含む） |
| E0599 | 1,534 | +2 | メソッドなし |
| E0308 | 1,099 | -144 | 型不一致 |
| E0433 | 575 | -7 | 未解決のモジュール/クレート |
| E0277 | 375 | -5 | トレイト未実装 |
| E0609 | 270 | -344 | フィールドなし |
| E0382 | 162 | +17 | ムーブ後使用 |
| E0434 | 113 | +3 | 動的環境キャプチャ |
| E0507 | 77 | +18 | 参照からのムーブ |
| E0615 | 59 | +3 | フィールドへの呼び出し |
| E0061 | 53 | +0 | 引数個数不一致 |
| E0596 | 41 | +7 | 不変束縛の可変借用 |
| E0282 | 30 | +1 | 型注釈不足 |
| E0605 | 25 | +25 | 不正なキャスト |
| E0606 | 24 | -4 | 不正なプリミティブキャスト |
| E0608 | 21 | +21 |  |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
