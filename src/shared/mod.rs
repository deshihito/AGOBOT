//! 横断基盤（保存層・画像描画）。純粋ロジック（logic）と Discord
//! 配線（features）のどちらにも属さない共通部品を置く。
//!
//! - `cv2`: Components V2 送信基盤（core/support/panel_v2.py と
//!   core/game/hub/game_v2.py の変換規則で Embed＋部品を V2 化する）
//! - `http`: 汎用 HTTP クライアント基盤（aiohttp の置き換え、差し替え可能）
//! - `bot_api`: BOT 自前 API クライアントと KV の遠隔バックエンド
//!   （core/support/api_client.py）
//! - `kv`: bot_kv 相当の KV ストア（core/support/storage.py）
//! - `json_store`: JSON ファイル＋DirtyFlush の共通保存基盤
//!   （core/store_flush.py と各ストアの flush）
//! - `image`: フォント・テキスト・角丸パネル等の描画基盤
//!   （core/game/hub/board_image.py / core/leaderboard_image.py）
//! - `leaderboard`: 白基調リーダーボード画像（core/leaderboard_image.py）
//! - `economy_image`: 経済系パネル/チャート画像（core/economy_image.py）

pub mod analytics_image;
pub mod bot_api;
pub mod cv2;
pub mod economy_image;
pub mod http;
pub mod image;
pub mod json_store;
pub mod kv;
pub mod leaderboard;
