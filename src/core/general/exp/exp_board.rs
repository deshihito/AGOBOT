//! EXPランキングの集計と盤面/カード画像の描画。
//!
//! 集計（軸別ソート・全体合算・ページング・ライバル計算）は純関数として
//! 切り出し、盤面の描画は共通リーダーボード基盤 core.leaderboard_image
//! （白基調テーマ）に寄せる。個人ランクカードも同じ白基調で描く。
//! 再描画は board_image.render_cached の LRU で抑える（Pi 負荷対策）。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:9:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:11:0)

// UNIMPLEMENTED: import PIL (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:13:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:15:0)

// UNIMPLEMENTED: import core.leaderboard_image (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:16:0)

// UNIMPLEMENTED: import core.leaderboard_image (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:20:0)

// UNIMPLEMENTED: import common (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:22:0)

// UNIMPLEMENTED: import exp (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:23:0)

const PAGE_SIZE: i64 = 10;

const AXES: (&str, &str, &str) = ("general", "chat", "vc");

const AXIS_LABELS: &[(&str, &str)] = &[("general", "総合"), ("chat", "チャット"), ("vc", "VC")];

const AXIS_ACCENTS: &[(&str, (i64, i64, i64))] = &[
    ("general", (169, 112, 220)),
    ("chat", (88, 150, 255)),
    ("vc", (72, 199, 142)),
];

const RANK_GOLD: (i64, i64, i64) = (184, 134, 11);

// UNIMPLEMENTED: function _row_from: parameter `user_id` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:42:0)

// UNIMPLEMENTED: function build_rows: parameter `data` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:72:0)

// UNIMPLEMENTED: function paginate: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:121:0)

// UNIMPLEMENTED: function find_rank: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:129:0)

// UNIMPLEMENTED: function rival_info: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:141:0)

// UNIMPLEMENTED: function top_clan: parameter `clans` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:159:0)

// UNIMPLEMENTED: function render_board_png: parameter `rows` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:173:0)

// UNIMPLEMENTED: function render_card_png: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:209:0)

// UNIMPLEMENTED: function _render_card: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_board.py:220:0)

fn main() {
    (CARD_W, CARD_H) = (1000, 400);
}
