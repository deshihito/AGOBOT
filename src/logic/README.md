# src/logic — 純粋ロジック層

Discord に触らない計算だけの層。人間が読んで元の Python と見比べられるよう、
配置ルールを固定する。

## 配置ルール

- パスは Python 版と 1:1: `core/game/dice/cog.py` → `src/logic/game/dice.rs`
- カテゴリは元のまま: `game` / `general` / `support` / `vc` / `help`
- 1機能 = 1ファイル。ファイル冒頭に元の Python パスをコメントで書く
- テストは同じファイル末尾の `#[cfg(test)]` に置く（Python版の挙動がオラクル）
- Discord 配線（コマンド・View・イベント）は `src/features/` 側に置き、ここには混ぜない
- カテゴリをまたぐ共通部品は `src/shared/` へ

## 現在のカテゴリ

- `game/` — ゲームの純粋ロジック（判定・デッキ・集計など）
