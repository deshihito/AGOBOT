# 変換カバレッジとビルド到達点（実測 2026-12-11）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `a26f45e`（PR #39 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：72.2 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-11） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 309,541 | 76,737 |
| 変換済みノード | 293,277（94.75%） | 57,646（75.12%） |
| うち full | 277,136 | 51,489 |
| うち partial | 16,141 | 6,157 |
| 未対応ノード | 16,264（5.25%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #39 でunittest.mock（AsyncMock/MagicMock/patch/addCleanup）をモデル化。総ノード増（+861）は証明できるpatchのwith本体とmock構成値の子ノードが新たに列挙される分。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 6,118 |
| Function | 3,095 |
| Import | 2,276 |
| MethodCall | 2,502 |
| Class | 588 |
| Try | 340 |
| With | 375 |
| Assign | 372 |
| Slice | 107 |
| JoinedStr | 68 |
| Decorator | 74 |
| AnnAssign | 54 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 2,903 | argument type cannot be proven for assertion comparison |
| 497 | keyword arguments are not supported |
| 402 | import `discord` has no Rust mapping |
| 269 | import `discord.ext` has no Rust mapping |
| 244 | isinstance target/class is not statically known |
| 223 | method `get` has no rule |
| 161 | unknown function `getattr` (no rule; not defined in this module) |
| 161 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 151 | method `assert_awaited_once` has no rule |
| 130 | `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) |
| 114 | assignment target is unsupported |
| 108 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 105 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 94 | function `callback` has unannotated parameter(s): interaction |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check）

- 結果：失敗。フル cargo check はVMで完走不可。シャード指数（K=16、batch13較正比1.169）21,132、較正推定 約18,100件、エラー密度7.21%。
- エラーのあるファイルはシャード計測で 780 本（シャード起因の未解決参照を含む指数計測のため絶対数ではない）。
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde_json / zip。

### エラーの切り分け（エラーコード別）

| コード | 件数 | 内容 |
|---|---|---|
| E0425 | 9,659 | 未解決の名前（未対応 import・未変換項目の参照、シャード起因含む） |
| E0432 | 2,686 | 未解決の import（シャード起因含む） |
| E0599 | 1,860 | メソッドなし |
| E0308 | 1,821 | 型不一致 |
| E0277 | 1,014 | トレイト未実装 |
| E0609 | 1,176 | フィールドなし |
| E0433 | 1,509 | 未解決のモジュール/クレート |
| その他 | 607 | E0369 / E0606 / E0605 / E0061 / E0608 等 |

## 4. 前回からの構成差分

- 変換方式：ファイル単体変換（`convert_source`）+ 外部配線スクリプトから、
  エンジンのプロジェクト変換（`convert-project`）へ変更。プロジェクト内
  import が `use crate::...` へ解決され、配線ファイルは 130 本から
  エンジン生成分のみになった（src は 1,052 → 929 ファイル）。
- `module-name-map.json` は廃止（改名はエンジン内部で完結）。
- Python 以外の複写は 2,875 → 2,876 件（web の tact-ai 追加分を含む）。
