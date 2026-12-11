# 変換カバレッジとビルド到達点（実測 2026-12-11）

変換元：deshihito/BOT main `efb87c4`（Python 922 本。
前回変換元 `0b5528a` との差分は web の tsx 3 件のみで、Python は同一）
エンジン：deshihito/code-xlate main `a41e3e3`（PR #25 マージ済み）、
Rust コア `xlate 4.5.0`、`convert-project --from python --to rust`
変換時間：7.92 秒（922 本）

## 1. カバレッジ

| 項目 | 今回（2026-12-11） | 前回（2026-12-06） |
|---|---|---|
| Python ファイル | 922 | 922 |
| 変換成功 | 922（失敗 0） | 922（失敗 0） |
| 総ノード数 | 84,261 | 76,737 |
| 変換済みノード | 72,336（85.85%） | 57,646（75.12%） |
| うち full | 66,186 | 51,489 |
| うち partial | 6,150 | 6,157 |
| 未対応ノード | 11,925（14.15%） | 19,091（24.88%） |
| LLM が埋めた箇所 | 0 | 0 |

総ノード数の減少はエンジン側の会計統一（code-xlate PR #11）によるもので、
PR #25 でdiscord UI配置パックを追加。

### 未対応ノードの上位カテゴリ（ノード種別）

| ノード | 件数 |
|---|---|
| Import | 3,322 |
| Function | 2,595 |
| Class | 2,288 |
| MethodCall | 1,646 |
| Call | 1,439 |
| Try | 126 |
| AnnAssign | 121 |
| Slice | 70 |
| Assign | 68 |
| JoinedStr | 65 |
| Decorator | 46 |
| With | 44 |

### 未対応の理由 上位

| 件数 | 理由 |
|---|---|
| 712 | inheritance from unittest.TestCase is not supported in v1 |
| 473 | keyword arguments are not supported |
| 389 | import `discord` has no Rust mapping |
| 354 | import `unittest` has no Rust mapping |
| 353 | inheritance from unittest.IsolatedAsyncioTestCase is not supported in v1 |
| 324 | module function `unittest.main` has no rule |
| 266 | import `discord.ext` has no Rust mapping |
| 155 | import `unittest.mock` has no Rust mapping |
| 153 | method `get` has no rule |
| 122 | inheritance from discord.ui.View is not supported in v1 |
| 119 | function `setup` has unannotated parameter(s): bot |
| 109 | inheritance from commands.Cog is not supported in v1 |
| 89 | method `Draw` has no rule |
| 86 | inheritance from discord.ui.Modal is not supported in v1 |

ファイル単位の全内訳は `conversion-reports/` と `conversion-summary.json`。

## 2. 整形（rustfmt、edition 2021）

- 対象 929 ファイル：整形完了 929、失敗 0。
  前回は 1,052 ファイル中 17 件失敗（キーワード逃避漏れ等の構文問題）で、
  その根因はエンジン側で解消済み。

## 3. ビルド到達点（cargo check）

- 結果：失敗。エラー 4,622 件（2026-12-06版 8,853 件、-48%）。
- エラーのあるファイル 645 本、エラー 0 は 284 本（前回 198 本）。
- `cargo test` はビルドが通らないため実行段階に未到達。
- 依存はエンジン生成の `Cargo.toml` 通り：regex / serde_json / zip。

### エラーの切り分け（エラーコード別）

| コード | 件数 | 内容 |
|---|---|---|
| E0425 | 2,508 | 未解決の名前（未対応 import・未変換項目の参照） |
| E0308 | 996 | 型不一致 |
| E0599 | 344 | メソッドなし |
| E0609 | 152 | フィールドなし |
| E0277 | 240 | トレイト未実装 |
| E0606 | 65 | 代入先が不正 |
| その他 | 151 | E0433 / E0369 / E0434 / E0061 等 |

## 4. 前回からの構成差分

- 変換方式：ファイル単体変換（`convert_source`）+ 外部配線スクリプトから、
  エンジンのプロジェクト変換（`convert-project`）へ変更。プロジェクト内
  import が `use crate::...` へ解決され、配線ファイルは 130 本から
  エンジン生成分のみになった（src は 1,052 → 929 ファイル）。
- `module-name-map.json` は廃止（改名はエンジン内部で完結）。
- Python 以外の複写は 2,875 → 2,876 件（web の tact-ai 追加分を含む）。
