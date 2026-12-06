//! AI TRPG（d100 技能％型、本家 TRPG 寄り）の Discord 層。
//!
//! 進行はセッション専用スレッドで行い、スレッドの発言そのものがプレイ
//! ログになる。プレイヤーは文章で自由に宣言し、「GM進行」でまとめて
//! AI GM が解決する。判定は GM の要求 → 本人がダイスボタン → コードが
//! 成功度を確定 → 次の GM 解決に渡す、という本家の手順で回す。
//! 状態は TrpgSession（コード側）が正を持ち、game_restore にチェック
//! ポイントを保存して再起動から復帰する。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:11:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:13:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:14:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:16:0)

// UNIMPLEMENTED: import discord.ext (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:17:0)

// UNIMPLEMENTED: import core.game.hub (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:19:0)

// UNIMPLEMENTED: import core.game.hub.game_v2 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:20:0)

// UNIMPLEMENTED: import core.game.trpg (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:21:0)

// UNIMPLEMENTED: import core.game.trpg.packs (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:22:0)

// UNIMPLEMENTED: import core.game.trpg.session (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:23:0)

// UNIMPLEMENTED: import core.game.trpg.store (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:24:0)

// UNIMPLEMENTED: import core.support.auto_defer (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:25:0)

const GAME_ID: &str = "trpg";

const GAME_NAME: &str = "AI TRPG";

// UNIMPLEMENTED: class _CharacterNameModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:38:0)

// UNIMPLEMENTED: class _CharacterConfirmView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:51:0)

// UNIMPLEMENTED: class _CharacterCreateView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:81:0)

// UNIMPLEMENTED: class _CharacterEditModal: inheritance from discord.ui.Modal is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:180:0)

// UNIMPLEMENTED: class _CharacterDeleteConfirmView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:198:0)

// UNIMPLEMENTED: class _CharacterManageView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:226:0)

// UNIMPLEMENTED: class TrpgCog: inheritance from commands.Cog is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:301:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/cog.py:581:0)
}
