# 変換カバレッジとビルド到達点（実測 2026-12-11）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `c4a57f0`（PR #42 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：48.7 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-11） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 315,659 | 76,737 |
| 変換済みノード | 300,645（95.24%） | 57,646（75.12%） |
| うち full | 283,648 | 51,489 |
| うち partial | 16,997 | 6,157 |
| 未対応ノード | 15,014（4.76%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #42 でawait-in-try（poll毎catch_unwind）とdiscord.ui isinstance/getattrを追加。総ノード増（+2,667）は従来try stubで未計上だった内側ノードの露出・計上分（変換済みも同数増）。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 5,612 |
| Function | 3,065 |
| Import | 1,693 |
| MethodCall | 2,509 |
| Class | 585 |
| Try | 184 |
| With | 376 |
| Assign | 379 |
| Slice | 110 |
| JoinedStr | 64 |
| Decorator | 74 |
| AnnAssign | 54 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 2,481 | argument type cannot be proven for assertion comparison |
| 491 | keyword arguments are not supported |
| 221 | method `get` has no rule |
| 184 | isinstance target/class is not statically known |
| 161 | unittest.mock.patch.object `with` is unsupported except on a mock target (patching a module attribute or statically-dispatched method cannot be redirected) |
| 142 | unknown function `getattr` (no rule; not defined in this module) |
| 114 | method `assert_awaited_once` has no rule |
| 108 | slice of a value whose type is not statically known (list/str/bytes/Value) is unsupported |
| 108 | PIL ImageDraw.text is unsupported (font rendering is the appearance itself and is not proven pixel-identical) |
| 105 | assignment target is unsupported |
| 94 | function `callback` has unannotated parameter(s): interaction |
| 86 | inheritance from discord.ui.View is not supported in v1 |
| 83 | import `numpy` has no Rust mapping |
| 77 | unittest.mock.patch `with` is unsupported (patching a module attribute or statically-dispatched method cannot be redirected) |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check）

- 結果：失敗。フル cargo check はVMで完走不可。シャード指数（K=16、batch13較正比1.169）21,250、較正推定 約18,200件、エラー密度7.07%。
- エラーのあるファイルはシャード計測で 779 本（シャード起因の未解決参照を含む指数計測のため絶対数ではない）。
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde_json / zip。

### エラーの切り分け（エラーコード別）

| コード | 件数 | 内容 |
|---|---|---|
| E0425 | 9,662 | 未解決の名前（未対応 import・未変換項目の参照、シャード起因含む） |
| E0432 | 2,666 | 未解決の import（シャード起因含む） |
| E0599 | 1,978 | メソッドなし |
| E0308 | 1,747 | 型不一致 |
| E0277 | 1,045 | トレイト未実装 |
| E0609 | 1,174 | フィールドなし |
| E0433 | 1,506 | 未解決のモジュール/クレート |
| その他 | 472 | E0369 / E0606 / E0605 / E0061 / E0608 等 |

## 4. 前回からの構成差分

- 変換方式：ファイル単体変換（`convert_source`）+ 外部配線スクリプトから、
  エンジンのプロジェクト変換（`convert-project`）へ変更。プロジェクト内
  import が `use crate::...` へ解決され、配線ファイルは 130 本から
  エンジン生成分のみになった（src は 1,052 → 929 ファイル）。
- `module-name-map.json` は廃止（改名はエンジン内部で完結）。
- Python 以外の複写は 2,875 → 2,876 件（web の tact-ai 追加分を含む）。
