//! 原本 web/lib/worldbox/ の純粋ロジック移植（グループ g1）。
//!
//! - save: save.ts（セーブ変換）
//! - spawn: spawn.ts（初期スポーン）
//! - presence: presence.ts（プレゼンス検証・移動連続性）
//! - mapgen: mapgen.ts のうち spawn / presence が依存する範囲（地形・境界）
//! - chat: chat.ts（チャット整形・可視判定）
//! - metrics: metrics.ts（日次指標・ファネル・継続率）
//! - ops: ops.ts（タイルジャーナル・通報）＋ tiles.ts の parseTileKey 複製
//! - events: events.ts（季節イベント）
//! - realtime_token: realtime-token.ts（中継トークン発行）
//! - rng: rng.ts（シード付き乱数）
//! - nations: nations.ts の parseNationsState のうち chat / metrics が
//!   必要とする範囲（所属の解決）
//! - discord_directory: discord-directory.ts のうち chat が必要とする範囲
//!
//! KV アクセス（原本 *-online.ts 相当）は api/worldbox/g1.rs 側に置く。

pub mod chat;
pub mod discord_directory;
pub mod events;
pub mod mapgen;
pub mod metrics;
pub mod nations;
pub mod ops;
pub mod presence;
pub mod realtime_token;
pub mod rng;
pub mod save;
pub mod spawn;
