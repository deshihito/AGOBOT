# 変換カバレッジとビルド到達点（実測 2026-12-11）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `35f1080`（PR #37・#38 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：47.3 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-11） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 308,680 | 76,737 |
| 変換済みノード | 291,281（94.36%） | 57,646（75.12%） |
| うち full | 275,188 | 51,489 |
| うち partial | 16,093 | 6,157 |
| 未対応ノード | 17,399（5.64%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #37・#38 で中間基底クラス継承（unittest flatten・cross-module基底・placeholder完全化）を追加。総ノード増（+41,720）と未対応増は、本体未計上だったUT/View/Cogクラス群のmethod本体が計上対象になった解禁分。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Call | 6,910 |
| Function | 3,104 |
| Import | 2,458 |
| MethodCall | 2,659 |
| Class | 595 |
| Try | 339 |
| With | 375 |
| Assign | 361 |
| Slice | 107 |
| JoinedStr | 68 |
| Decorator | 74 |
| AnnAssign | 54 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 2,951 | argument type cannot be proven for assertion comparison |
| 594 | unittest.mock.AsyncMock is unsupported (mock patching requires indirection the converter does not model) |
| 504 | keyword arguments are not supported |
| 402 | import `discord` has no Rust mapping |
| 318 | `with` context manager is unsupported |
| 269 | import `discord.ext` has no Rust mapping |
| 244 | isinstance target/class is not statically known |
| 223 | method `get` has no rule |
| 201 | method `assert_awaited_once` has no rule |
| 161 | unittest.mock is unsupported (mock patching requires indirection the converter does not model) |
| 161 | unknown function `getattr` (no rule; not defined in this module) |
| 145 | method `assert_not_awaited` has no rule |
| 138 | addCleanup callable form is unsupported |
| 129 | `await` inside `try`/`except` is unsupported (Rust catch_unwind closure cannot be async) |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check）

- 結果：失敗。フル cargo check はVMで完走不可。シャード指数（K=16、batch13較正比1.169）21,150、較正推定 約18,100件、エラー密度7.26%。指数増は本体解禁による変換済み+15.8%の露出増の範囲内で密度は低下。serde依存追加に伴い計測用rustc argvを再キャプチャ済み。
- エラーのあるファイルはシャード計測で 777 本（シャード起因の未解決参照を含む指数計測のため絶対数ではない）。
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde_json / zip。

### エラーの切り分け（エラーコード別）

| コード | 件数 | 内容 |
|---|---|---|
| E0425 | 9,626 | 未解決の名前（未対応 import・未変換項目の参照、シャード起因含む） |
| E0432 | 2,610 | 未解決の import（シャード起因含む） |
| E0599 | 2,170 | メソッドなし |
| E0308 | 1,884 | 型不一致 |
| E0277 | 540 | トレイト未実装 |
| E0609 | 1,258 | フィールドなし |
| E0433 | 1,548 | 未解決のモジュール/クレート |
| その他 | 514 | E0369 / E0606 / E0605 / E0061 / E0608 等 |

## 4. 前回からの構成差分

- 変換方式：ファイル単体変換（`convert_source`）+ 外部配線スクリプトから、
  エンジンのプロジェクト変換（`convert-project`）へ変更。プロジェクト内
  import が `use crate::...` へ解決され、配線ファイルは 130 本から
  エンジン生成分のみになった（src は 1,052 → 929 ファイル）。
- `module-name-map.json` は廃止（改名はエンジン内部で完結）。
- Python 以外の複写は 2,875 → 2,876 件（web の tact-ai 追加分を含む）。
