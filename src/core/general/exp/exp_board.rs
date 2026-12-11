//! EXPランキングの集計と盤面/カード画像の描画。
//!
//! 集計（軸別ソート・全体合算・ページング・ライバル計算）は純関数として
//! 切り出し、盤面の描画は共通リーダーボード基盤 core.leaderboard_image
//! （白基調テーマ）に寄せる。個人ランクカードも同じ白基調で描く。
//! 再描画は board_image.render_cached の LRU で抑える（Pi 負荷対策）。

// from __future__ import annotations (compile-time only)

// import io (mapped)

// UNIMPLEMENTED: import `PIL` has no Rust mapping (core/general/exp/exp_board.py:13:0)

// UNIMPLEMENTED: project import `core.game.hub.board_image` has unresolved symbol(s): render_cached (core/general/exp/exp_board.py:15:0)

pub use crate::core::leaderboard_image::BoardRow;
pub use crate::core::leaderboard_image::BG;
pub use crate::core::leaderboard_image::BOARD_W;
pub use crate::core::leaderboard_image::HEADER_H;
pub use crate::core::leaderboard_image::INK;
pub use crate::core::leaderboard_image::MUTE;
pub use crate::core::leaderboard_image::PODIUM_H;
pub use crate::core::leaderboard_image::ROW_H;
// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): circle_avatar, draw_bar, fit_text, render_leaderboard_png (core/general/exp/exp_board.py:16:0)

// UNIMPLEMENTED: project import `core.leaderboard_image` has unresolved symbol(s): _font, _text_w (core/general/exp/exp_board.py:20:0)

pub use crate::core::general::common::CHAT_EXP_BASE;
pub use crate::core::general::common::CHAT_EXP_RATIO;
pub use crate::core::general::common::VC_EXP_BASE;
pub use crate::core::general::common::VC_EXP_RATIO;

pub use crate::core::general::exp::exp::general_level;
pub use crate::core::general::exp::exp::level_from_exp;
// UNIMPLEMENTED: project import `exp` has unresolved symbol(s): _as_int (core/general/exp/exp_board.py:23:0)

pub const PAGE_SIZE: i64 = 10;

pub const AXES: (&str, &str, &str) = ("general", "chat", "vc");

pub const AXIS_LABELS: &[(&str, &str)] = &[("general", "総合"), ("chat", "チャット"), ("vc", "VC")];

pub const AXIS_ACCENTS: &[(&str, (i64, i64, i64))] = &[
    ("general", (169, 112, 220)),
    ("chat", (88, 150, 255)),
    ("vc", (72, 199, 142)),
];

pub const RANK_GOLD: (i64, i64, i64) = (184, 134, 11);

// UNIMPLEMENTED: function `_row_from` has unannotated parameter(s): user_id (core/general/exp/exp_board.py:42:0)

// UNIMPLEMENTED: function `build_rows` has unannotated parameter(s): data, guild_id (core/general/exp/exp_board.py:72:0)

// UNIMPLEMENTED: function `paginate` has unannotated parameter(s): rows (core/general/exp/exp_board.py:121:0)

// UNIMPLEMENTED: function `find_rank` has unannotated parameter(s): rows, user_id (core/general/exp/exp_board.py:129:0)

// UNIMPLEMENTED: function `rival_info` has unannotated parameter(s): rows, user_id (core/general/exp/exp_board.py:141:0)

// UNIMPLEMENTED: function `top_clan` has unannotated parameter(s): clans (core/general/exp/exp_board.py:159:0)

// UNIMPLEMENTED: function `render_board_png` has unannotated parameter(s): rows, names, avatars, highlight_user_id (core/general/exp/exp_board.py:173:0)

pub fn render_card_png(
    user_id: i64,
    name: String,
    avatar_bytes: Option<Vec<u8>>,
    chat_exp: i64,
    vc_exp: i64,
    server_rank: Option<i64>,
    global_rank: Option<i64>,
) -> Vec<u8> {
    let mut key = (
        "exp-card",
        user_id,
        name,
        chat_exp,
        vc_exp,
        server_rank,
        global_rank,
    );
    render_cached(key, || {
        _render_card(
            user_id,
            name,
            avatar_bytes,
            chat_exp,
            vc_exp,
            server_rank,
            global_rank,
        )
    })
}

// UNIMPLEMENTED: function `_render_card` has unannotated parameter(s): user_id, name, avatar_bytes, chat_exp, vc_exp, server_rank, global_rank (core/general/exp/exp_board.py:220:0)

pub fn main() {
    let (mut CARD_W, mut CARD_H) = (1000, 400);
}
