# 変換カバレッジとビルド到達点（実測 2026-12-13）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `fb445c0`（PR #47 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：35.3 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-13） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 349,347 | 76,737 |
| 変換済みノード | 335,164（95.94%） | 57,646（75.12%） |
| うち full | 316,441 | 51,489 |
| うち partial | 18,723 | 6,157 |
| 未対応ノード | 14,183（4.06%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #47（batch33）で型伝播・パラメータ推論（`self`/`cls` 保持、`with TemporaryDirectory` 伝播）・標準ライブラリ/式意味論（`datetime`/`date` f-string、`int`/`float(Value)`、`Value is None`、`&PathBuf / str`、`Counter` メソッド、`bytes` ascii/strip、`str.index` 括弧保護）・プロジェクト跨ぎ解決（`@dataclass` `param_specs` 合成、PEP 562 遅延再エクスポート、モジュール跨ぎ例外階層、JSON `Union` → `Value`）を追加。PR #46 比で総ノード +11,009・変換済み +11,423 は従来停止点背後でスキップされていた関数・メソッド・クラス本体の露出計上分であり、露出増を含めても未対応は -414（14,597 → 14,183）純減した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 5,582 |
| MethodCall | 2,732 |
| Function | 2,557 |
| Import | 1,379 |
| Class | 564 |
| Assign | 420 |
| With | 363 |
| Try | 134 |
| Slice | 92 |
| Decorator | 74 |
| AsyncWith | 60 |
| Attribute | 37 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 2,295 | argument type cannot be proven for assertion comparison |
| 543 | keyword arguments are not supported |
| 233 | method `get` has no rule |
| 216 | isinstance target/class is not statically known |
| 172 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 157 | unknown function `getattr` (no rule; not defined in this module) |
| 129 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 120 | assignment target is unsupported |
| 114 | method `assert_awaited_once` has no rule |
| 99 | function `callback` has unannotated parameter(s): interaction |
| 90 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 83 | import `numpy` has no Rust mapping |
| 79 | unittest.mock.patch `with` is unsupported (patching a module attribute or statically-dispatched method cannot be redirected) |
| 77 | assignment to discord UI .callback attribute is unsupported |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check / rustc シャード計測）

- 結果：失敗。フル cargo check はVM資源制約で完走不可。
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #46 との直接比較：
  - PR #46（`3556472`）：生合計 10,836、較正推定 9,269、エラー密度 3.35%（10,836 / 323,741）
  - PR #47（`fb445c0`）：**生合計 10,433（-403、-3.72%）**、較正推定 **8,925**、エラー密度 **3.11%（-0.23pp）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #46 → PR #47）

| コード | 件数 | PR #46 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,530 | +63 | 未解決の import（シャード起因・露出増含む） |
| E0308 | 2,109 | +107 | 型不一致（露出増含む） |
| E0599 | 1,773 | -235 | メソッドなし |
| E0609 | 1,220 | -63 | フィールドなし |
| E0277 | 1,076 | +49 | トレイト未実装 |
| E0433 | 557 | +76 | 未解決のモジュール/クレート |
| E0434 | 162 | +4 | 動的環境キャプチャ |
| E0382 | 124 | +14 | ムーブ後使用 |
| E0608 | 92 | +5 | 添字不可 |
| E0616 | 80 | -20 | 非公開フィールド |
| E0615 | 78 | +17 | フィールドへの呼び出し |
| E0061 | 58 | -8 | 引数個数不一致 |
| E0606 | 43 | -106 | 不正キャスト |
| E0605 | 28 | -204 | 非プリミティブキャスト |
| E0369 | 16 | -120 | 二項演算未実装 |

## 4. 前回からの構成差分

- 変換方式：ファイル単体変換（`convert_source`）+ 外部配線スクリプトから、
  エンジンのプロジェクト変換（`convert-project`）へ変更。プロジェクト内
  import が `use crate::...` へ解決され、配線ファイルは 130 本から
  エンジン生成分のみになった（src は 1,052 → 929 ファイル）。
- `module-name-map.json` は廃止（改名はエンジン内部で完結）。
- Python 以外の複写は 2,875 → 2,876 件（web の tact-ai 追加分を含む）。
