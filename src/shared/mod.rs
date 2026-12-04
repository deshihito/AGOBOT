//! 横断基盤（保存層・画像描画）。純粋ロジック（logic）と Discord
//! 配線（features）のどちらにも属さない共通部品を置く。
//!
//! - `http`: 汎用 HTTP クライアント基盤（aiohttp の置き換え、差し替え可能）
//! - `kv`: bot_kv 相当の KV ストア（core/support/storage.py）
//! - `json_store`: JSON ファイル＋DirtyFlush の共通保存基盤
//!   （core/store_flush.py と各ストアの flush）
//! - `image`: フォント・テキスト・角丸パネル等の描画基盤
//!   （core/game/hub/board_image.py / core/leaderboard_image.py）

pub mod http;
pub mod image;
pub mod json_store;
pub mod kv;
