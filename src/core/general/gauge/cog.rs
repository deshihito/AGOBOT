//! 「価値観ゲージ」（Wavelength 系のチーム対戦）。
//!
//! 盤面表現: 目盛りとターゲット帯は空間情報なので、PIL で描いたゲージ画像
//! （core/board_image.render_gauge）を MediaGallery で見せる。公開タイミングが
//! ラウンドに数回だけなので画像再生成・添付コストは小さい。結果発表は毎回
//! 新しいメッセージで送り、編集時の添付落ち（panel_v2 の既知問題）を避ける。
//! 操作は目盛りボタン（ラベルは 00〜10 のゼロ埋めで幅均一）＋モーダル＋ボタン。

// UNIMPLEMENTED: import asyncio (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:10:0)

// UNIMPLEMENTED: import io (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:11:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:12:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:14:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:15:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:17:0)

// UNIMPLEMENTED: import core.game.hub.board_image (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:18:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:19:0)

// UNIMPLEMENTED: import core.general.gauge.gauge (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:20:0)

const GAME_ID: &str = "gauge";

const RECRUIT_SECONDS: i64 = 60;

const HINT_SECONDS: i64 = 90;

const GUESS_SECONDS: i64 = 90;

const COUNTER_SECONDS: i64 = 20;

const MIN_PLAYERS: i64 = 4;

const MAX_PLAYERS: i64 = 12;

fn gauge_panel(title: String, body: String, png: Vec<u8>, filename: String) -> GamePanelView {
    let mut panel = GamePanelView(title, body);
    panel.add_extra(discord.ui.MediaGallery(discord::MediaGalleryItem(format!(
        "attachment://{}",
        filename
    ))));
    panel
}

// UNIMPLEMENTED: class HintModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:41:0)

// UNIMPLEMENTED: class Gauge: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:57:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    party_ranking.register("gauge");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/gauge/cog.py:269:0)
}
