# Architecture

- 単一バイナリ。Discord は poise (serenity) 経由。トークンは環境変数 `DISCORD_TOKEN`。
- ビルドは GitHub Actions（aarch64 ネイティブランナー）で行い、Raspberry Pi ではコンパイルしない。Pi は成果物バイナリを受け取って起動するだけ。
- 移植単位は元の `core/<category>/<feature>`。純粋ロジックは `src/logic/` に切り出し、単体テストで Python 版との挙動一致を固定してから Discord 配線を付ける。
- 永続化は元の BOT と同じ置き場所（Postgres / bot_kv）へ寄せる。形式を変えない。
- 移植の進捗と難易度は `PORTING.md` が正。
