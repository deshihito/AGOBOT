//! EXP ステータス/ランキングの UI。元 cogs/general.py から分割。
//!
//! ランキングは対話型ボード（軸タブ・範囲切替・ページング・表彰台つき
//! 盤面画像）、ステータスは個人ランクカード画像、加えて各軸の王者を
//! 並べるサーバー活動ボードを提供する。盤面/カードの描画と集計は
//! exp_board.py の純関数に寄せ、ここは View と非同期の名前/アバター
//! 解決・他機能からの集計だけを持つ。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:10:0)

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:12:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:13:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:14:0)

// UNIMPLEMENTED: import common (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:16:0)

// UNIMPLEMENTED: import exp (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:17:0)

// UNIMPLEMENTED: import exp_board (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:20:0)

// UNIMPLEMENTED: import core.support (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:24:0)

// UNIMPLEMENTED: import core.general.user_names (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:25:0)

// UNIMPLEMENTED: import core.leaderboard_image (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:26:0)

const BOARD_FILENAME: &str = "exp_board.png";

const CARD_FILENAME: &str = "exp_card.png";

// UNIMPLEMENTED: class ExpStatusView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:34:0)

// UNIMPLEMENTED: class ExpRankingView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:121:0)

// UNIMPLEMENTED: class ActivityBoardView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/exp_ui.py:303:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
}
