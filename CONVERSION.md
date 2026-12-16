# 変換カバレッジとビルド到達点（実測 2026-12-16）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `f93a1b7`（PR #59・PR #60 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`

## 1. カバレッジ

| 項目 | 今回（2026-12-16 / PR #60） | 前回（2026-12-15 / PR #58） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 353,951 | 353,790 |
| 変換済みノード | 341,045（96.35%） | 340,811（96.33%） |
| うち full | 320,347 | 320,118 |
| うち partial | 20,698 | 20,693 |
| 未対応ノード | 12,906（3.65%） | 12,979（3.67%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #59（batch44）でローカルクラスによる `typing` 識別子シャドーイング、裸コンテナ型 dataclass フィールドの定数推論と `frozenset` 不変既定値、`Vec<T>` 文脈での `TupleLit` 変換、`PartialEq` 型の `unittest` アサーションを追加し、PR #60（batch45）で所有イテレータの `set()`/`frozenset()`・`any()`/`all()`/`sum()` deref 深度修正、`str`/`bytes` の `startswith`/`endswith` タプル引数、`Path.joinpath(*parts)`、参照型 `dict()`/`bytes.decode` を追加した。PR #58 比で未対応 **-73 純減**（12,979 → 12,906、**変換率 96.35% / +0.02pp**）。K=16 cargo は生合計 **8,117（-166）**、較正推定 **6,944（-142、7,000 割れ）**、エラー密度 **2.38%（2.3800%、-0.0504pp 改善）** へ大幅改善した。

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
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #58 との直接比較：
  - PR #58（`bbafd00`）：生合計 8,283、較正推定 7,086、エラー密度 2.43%（2.4304%）
  - PR #60（`f93a1b7`）：**生合計 8,117（-166）**、較正推定 **6,944（-142）**、エラー密度 **2.38%（2.3800%）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #58 → PR #60）

| コード | 件数 | PR #58 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,683 | +0 | 未解決の import（シャード起因・露出増含む） |
| E0599 | 1,547 | -32 | メソッドなし |
| E0308 | 1,462 | -73 | 型不一致 |
| E0609 | 606 | -6 | フィールドなし |
| E0433 | 581 | +0 | 未解決のモジュール/クレート |
| E0277 | 422 | -18 | トレイト未実装 |
| E0382 | 140 | +5 | ムーブ後使用 |
| E0434 | 110 | +0 | 動的環境キャプチャ |
| E0507 | 56 | +4 | 参照からのムーブ |
| E0061 | 54 | +1 | 引数個数不一致 |
| E0615 | 54 | +0 | フィールドへの呼び出し |
| E0067 | 51 | +0 | 不正な代入左辺 |
| E0368 | 44 | +0 | 複合代入トレイト未実装 |
| E0596 | 31 | +0 | 不変束縛の可変借用 |
| E0600 | 30 | +0 |  |
| E0282 | 29 | +0 | 型注釈不足 |
| E0689 | 29 | +0 |  |
| E0606 | 28 | +28 |  |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
