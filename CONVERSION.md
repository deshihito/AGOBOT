# 変換カバレッジとビルド到達点（実測 2026-12-15）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `bbafd00`（PR #57・PR #58 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`

## 1. カバレッジ

| 項目 | 今回（2026-12-15 / PR #58） | 前回（2026-12-14 / PR #56） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 353,790 | 353,725 |
| 変換済みノード | 340,811（96.33%） | 340,682（96.31%） |
| うち full | 320,118 | 319,997 |
| うち partial | 20,693 | 20,685 |
| 未対応ノード | 12,979（3.67%） | 13,043（3.69%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #57（batch42）で `re.sub`/`Pattern.sub` のラムダ置換・`count` 引数、3引数 `str.replace`、`Path.is_relative_to`、モジュール単一代入定数/`BinOp` 既定引数展開を追加し、PR #58（batch43）で `re.finditer`/`Pattern.finditer`、名前付きキャプチャ `m.group("name")` / `m.groupdict()`、`re.Match`/`re.Pattern` 型注釈、`re.sub` 名前付き置換関数を追加した。PR #56 比で変換済み +129・総ノード +65・未対応 **-64 純減**（13,043 → 12,979、13,000 割れ、**変換率 96.33% / +0.02pp**）。K=16 cargo は生合計 **8,283（-6）**、較正推定 **7,086（-5）**、エラー密度 **2.43%** へ改善した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---:|
| Call | 4,803 |
| Function | 2,515 |
| MethodCall | 2,475 |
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
| 1,683 | argument type cannot be proven for assertion comparison |
| 521 | keyword arguments are not supported |
| 207 | isinstance target/class is not statically known |
| 187 | method `get` has no rule |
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
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #56 との直接比較：
  - PR #56（`41be096`）：生合計 8,289、較正推定 7,091、エラー密度 2.43%（2.4331%）
  - PR #58（`bbafd00`）：**生合計 8,283（-6）**、較正推定 **7,086（-5）**、エラー密度 **2.43%（2.4304%）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #56 → PR #58）

| コード | 件数 | PR #56 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,683 | +0 | 未解決の import（シャード起因・露出増含む） |
| E0599 | 1,579 | -6 | メソッドなし |
| E0308 | 1,535 | +1 | 型不一致 |
| E0609 | 612 | +0 | フィールドなし |
| E0433 | 581 | +0 | 未解決のモジュール/クレート |
| E0277 | 440 | +2 | トレイト未実装 |
| E0382 | 135 | +2 | ムーブ後使用 |
| E0434 | 110 | +0 | 動的環境キャプチャ |
| E0615 | 54 | +0 | フィールドへの呼び出し |
| E0061 | 53 | -1 | 引数個数不一致 |
| E0507 | 52 | +0 | 参照からのムーブ |
| E0067 | 51 | +0 | 不正な代入左辺 |
| E0271 | 45 | +0 | 関連型不一致 |
| E0368 | 44 | +0 | 複合代入トレイト未実装 |
| E0596 | 31 | +0 | 不変束縛の可変借用 |
| E0600 | 30 | +0 |  |
| E0282 | 29 | -3 | 型注釈不足 |
| E0689 | 29 | +0 |  |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
