//! サーバー対抗ランキングの盤面描画（白基調）。
//!
//! EXPボードと同じ共通レンダラ core.leaderboard_image に寄せる。行の
//! user_id 欄にはギルドIDを入れ、アバター画像の代わりにサーバーアイコン
//! （無ければ頭文字プレースホルダ）を描く。先頭ページは表彰台レイアウト。

// from __future__ import annotations (compile-time only)

pub use crate::core::leaderboard_image::BoardRow;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): render_leaderboard_png (core/general/server_ranking/board.py:10:0)

pub use crate::core::general::server_ranking::scoring::format_vc_compact;
pub use crate::core::general::server_ranking::scoring::PERIOD_LABELS;

pub const ACCENT: (i64, i64, i64) = (32, 145, 178);

// UNIMPLEMENTED: function `render_board_png` has unannotated parameter(s): page_rows, names, icons, highlight_guild_id (core/general/server_ranking/board.py:18:0)

fn main() {}
