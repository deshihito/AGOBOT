# 変換カバレッジとビルド到達点（実測 2026-12-14）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `cf80073`（PR #49 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：26.5 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-14 / PR #49） | 前回（2026-12-13 / PR #47） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 350,084 | 349,347 |
| 変換済みノード | 336,128（96.01%） | 335,164（95.94%） |
| うち full | 316,783 | 316,441 |
| うち partial | 19,345 | 18,723 |
| 未対応ノード | 13,956（3.99%） | 14,183（4.06%） |
| LLM が埋めた箇所 | 0 | 0 |

PR #49（batch34）でプロジェクト跨ぎ Pass-2 不動点型伝播（`fn_sigs`/`method_rets`/`struct_fields`/`global_types`/`const_types`）・修飾名 `crate::...::Class` 解決と `item_origins` 再エクスポート追跡・unittest assert 証明拡大（`Option<T>` の `assertIsNone`/`assertIsNotNone`、`Vec<T>` の `assertTrue`/`assertFalse`/`assertEqual([], v)`/`assertNotEqual([], v)`、静的シンボル同一性 `assertIs`、`__XlateMock` の `serde::Serialize`）・標準ライブラリ型推論と Rust 生成コード修正（`__XlateDatetime`/`__XlateDeque` 等の `pub` 化、`&PathBuf` 属性参照・`AsRef<Path>`、`HashMap.get`/`dict(x)` の `&` 除去、`str.replace` の `AsRef::<str>::as_ref` 適正化、キャスト括弧保護、ローカル `HashMap` 複合代入、`Copy` 定数の値返し）を追加。PR #47 比で総ノード +737・変換済み +964 は従来停止点背後でスキップされていた関数 8 件・クラス 1 件の本体露出計上分であり、露出増を含めても未対応は -227（14,183 → 13,956）純減し、**変換率 96.01%（96% 突破）**に到達した。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 5,435 |
| MethodCall | 2,679 |
| Function | 2,549 |
| Import | 1,377 |
| Class | 563 |
| Assign | 406 |
| With | 363 |
| Try | 133 |
| Slice | 92 |
| Decorator | 74 |
| AsyncWith | 60 |
| Attribute | 37 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 2,165 | argument type cannot be proven for assertion comparison |
| 527 | keyword arguments are not supported |
| 224 | method `get` has no rule |
| 209 | isinstance target/class is not statically known |
| 172 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 157 | unknown function `getattr` (no rule; not defined in this module) |
| 129 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 114 | method `assert_awaited_once` has no rule |
| 106 | assignment target is unsupported |
| 99 | function `callback` has unannotated parameter(s): interaction |
| 90 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 83 | import `numpy` has no Rust mapping |
| 79 | unittest.mock.patch `with` is unsupported (patching a module attribute or statically-dispatched method cannot be redirected) |
| 77 | assignment to discord UI .callback attribute is unsupported |
| 77 | inheritance from discord.ui.View is not supported in v1 |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。

## 3. ビルド到達点（cargo check / rustc シャード計測）

- 結果：失敗。フル cargo check はVM資源制約で完走不可。
- 同一条件 K=16 シャード（leaf `.rs` を `i % 16` 分割し `rustc --emit=metadata` 実行、較正比 1.169）での PR #47 との直接比較：
  - PR #47（`fb445c0`）：生合計 10,433、較正推定 8,925、エラー密度 3.11%（10,433 / 335,164）
  - PR #49（`cf80073`）：**生合計 9,312（-1,121、-10.74%）**、較正推定 **7,966**、エラー密度 **2.77%（-0.34pp）**
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde / serde_json / unicode-normalization / zip。

### エラーの切り分け（K=16 シャード `rustc` エラーコード別、PR #47 → PR #49）

| コード | 件数 | PR #47 比 | 内容 |
|---|---:|---:|---|
| E0432 | 2,662 | +132 | 未解決の import（シャード起因・露出増含む） |
| E0308 | 1,875 | -234 | 型不一致 |
| E0599 | 1,763 | -10 | メソッドなし |
| E0609 | 920 | -300 | フィールドなし |
| E0433 | 558 | +1 | 未解決のモジュール/クレート |
| E0277 | 556 | -520 | トレイト未実装 |
| E0434 | 162 | 0 | 動的環境キャプチャ |
| E0382 | 108 | -16 | ムーブ後使用 |
| E0608 | 94 | +2 | 添字不可 |
| E0061 | 57 | -1 | 引数個数不一致 |
| E0615 | 56 | -22 | フィールドへの呼び出し |
| E0067 | 49 | -17 | 不正な代入左辺 |
| E0507 | 46 | +1 | 参照からのムーブ |
| E0271 | 44 | +1 | 関連型不一致 |
| E0368 | 41 | 0 | 複合代入トレイト未実装 |

※ `E0616`（非公開フィールド、PR #47 時 80 件）および `E0624`（非公開メソッド、同 56 件）は上位圏外へ激減。

## 4. 前回からの構成差分

- 変換方式：エンジンのプロジェクト変換（`convert-project`）を継続（src は 929 ファイル）。
- Python 以外の複写は 2,876 件で不変。
