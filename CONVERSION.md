# 変換カバレッジとビルド到達点（実測 2026-12-16）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `3a29893`（PR #63・PR #64 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`

## 1. カバレッジ

| 項目 | 今回（2026-12-16 / PR #64） | 前回（2026-12-16 / PR #62） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 355,429 | 353,951 |
| 変換済みノード | 342,636（96.40%） | 341,045（96.35%） |
| うち full | 321,862 | 320,310 |
| うち partial | 20,774 | 20,735 |
| 未対応ノード | 12,793（3.60%） | 12,906（3.65%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #63（batch48）で 2 階層 `datetime.datetime.*` / `datetime.date.*` 型推論・変換、`@classmethod` の `cls(...)` コンストラクタ化、多重ジェネレータ式の消費組込関数（`any`/`all`/`next`/`sum`/`list`/`tuple`/`set`/`frozenset`）展開を追加し、PR #64（batch49）で `serde_json::Value` 添字代入キー変換、継承 `__init__` 引数型同期、`unittest` `setUp` ローカル型追跡、`self` 借用競合回避、`&HashMap` 辞書リテラルを追加した。変換率は **96.40%**（`342,636 / 355,429`、`unsupported=12,793`、PR #62 比 **-113 未対応 / +1,591 変換ノード**）へ上昇しつつ、K=16 cargo は PR #62 比で生合計 **7,856（-48）**、較正推定 **6,720（-41）**、エラー密度 **2.29%（2.2928%、-0.0248pp 改善）** へ低下した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---:|
| Call | 4,673 |
| Function | 2,497 |
| MethodCall | 2,449 |
| Import | 1,372 |
| Class | 559 |
| Assign | 363 |
| With | 361 |
| Try | 125 |
| Decorator | 78 |
| Slice | 73 |
| AsyncWith | 61 |
| Attribute | 37 |

### 未対応ノードの上位理由

| 件数 | 理由 |
|---:|---|
| 1,571 | argument type cannot be proven for assertion comparison |
| 518 | keyword arguments are not supported |
| 200 | isinstance target/class is not statically known |
| 186 | method `get` has no rule |
| 173 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 138 | unknown function `getattr` (no rule; not defined in this module) |
| 129 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 112 | method `assert_awaited_once` has no rule |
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
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #62 との直接比較：
  - PR #62（`99d7413`）：生合計 7,904、較正推定 6,761、エラー密度 2.32%（2.3176%）
  - PR #64（`3a29893`）：**生合計 7,856（-48）**、較正推定 **6,720（-41）**、エラー密度 **2.29%（2.2928%）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #62 → PR #64）

| コード | 件数 | PR #62 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,683 | +0 | 未解決の import（シャード起因・露出増含む） |
| E0599 | 1,532 | -18 | メソッドなし |
| E0308 | 1,243 | -7 | 型不一致 |
| E0609 | 614 | +8 | フィールドなし |
| E0433 | 582 | +1 | 未解決のモジュール/クレート |
| E0277 | 380 | -35 | トレイト未実装 |
| E0382 | 145 | +0 | ムーブ後使用 |
| E0434 | 110 | +0 | 動的環境キャプチャ |
| E0507 | 59 | +1 | 参照からのムーブ |
| E0615 | 56 | +2 | フィールドへの呼び出し |
| E0061 | 53 | -1 | 引数個数不一致 |
| E0067 | 51 | +0 | 不正な代入左辺 |
| E0368 | 38 | +0 | 複合代入トレイト未実装 |
| E0596 | 34 | +3 | 不変束縛の可変借用 |
| E0282 | 29 | +0 | 型注釈不足 |
| E0600 | 29 | -1 |  |
| E0689 | 29 | +0 |  |
| E0606 | 28 | +0 |  |

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
