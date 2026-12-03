# AGOBOT (Rust)

AGO BOT の Rust 移植版。オリジナルは [deshihito/BOT](https://github.com/deshihito/BOT)（Python / discord.py）。

- 移植台帳: [PORTING.md](PORTING.md)（全184機能の難易度と進捗）
- 設計: [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md)
- ビルドは GitHub Actions（aarch64）で実施し、Raspberry Pi ではコンパイルしない

## 起動

```bash
DISCORD_TOKEN=... ./agobot
```

## 開発

```bash
cargo test
cargo build --release
```

## ディレクトリ構成

```
src/
├── main.rs          エントリポイント（Bot起動・イベント振り分け）
├── logic/           純粋ロジック（Discordに触らない）— Python版 core/ と 1:1 配置
│   ├── game/        ゲームの判定・デッキ・集計
│   ├── general/     （移植に合わせて追加）
│   ├── support/
│   ├── vc/
│   └── help/
├── features/        Discord配線（コマンド / View / イベント）— logic と同じカテゴリ分け
└── shared/          カテゴリをまたぐ共通部品（DB・bot_kv・画像描画の土台）
docs/                設計メモ
PORTING.md           全184機能の移植台帳（難易度・進捗）
```

ルール: 1機能 = 1ファイル、パスは Python 版 `core/<category>/<feature>` と対応させる。
各ファイル冒頭に元の Python パスを書くので、元のコードと見比べながら読める。
