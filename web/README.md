# agobot-web

AGO BOT Web サーバーの Rust（Axum）移植。原本は deshihito/BOT の `web/`（Next.js）。
移植台帳はリポ直下の `PORTING-WEB.md`。このクレートはルートの Bot 本体とは
独立した Cargo パッケージ（独自の `Cargo.lock` を持つ）。

## 起動

```sh
cargo run --release
# 既定: http://127.0.0.1:3000
```

## 環境変数

| 変数 | 既定値 | 意味 |
|---|---|---|
| `HOST` | `127.0.0.1` | 待ち受けアドレス |
| `PORT` | `3000` | 待ち受けポート（Next 版の公開側ポートに合わせた） |
| `AGOBOT_WEB_STATIC_DIR` | `public` | 静的資産の配信元（原本 `web/public` 相当） |
| `AGOBOT_BUILD_STATUS_PATH` | `/srv/supabase-data/agobot-web/build-status.json` | `/api/build-status` が読む状態ファイル（原本と同じ） |
| `RUST_LOG` | `agobot_web=info,tower_http=info` | ログフィルタ |

## 実装済み

- 静的配信（`public/`、見つからなければ HTML の 404）
- `GET /api/health` → `{ "status": "ok" }`
- `GET /api/build-status` → 原本 `web/app/api/build-status/route.ts` と同形式
- 未移植の `/api/*` → `404 { "error": "not_found" }`

API のレスポンス慣習（成功は素の JSON、エラーは `{ "error": msg }`、
動的 API は `Cache-Control: no-store`）は `src/api/respond.rs` に集約してある。
