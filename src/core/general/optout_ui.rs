//! オプトアウト設定パネル（general:optout_settings の着地先）。
//!
//! 自分の発言を「対象にしない」ための個人設定を1画面に集約する:
//! - コメントガチャで掘り返さない（core/general/optout.py）
//! - 今北産業の要約に使わない（同上）
//! - MIQで引用しない（保存先は既存の MIQ 設定 prefs の refuse が正。
//!   このパネルは同じ値を読み書きするだけで、二重管理しない）
//!
//! 操作は開いた本人のみ。保存先の失敗は followup で知らせる。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/optout_ui.py:12:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/optout_ui.py:14:0)

// UNIMPLEMENTED: import discord (/home/hatch/workspace/BOT-xlate-src/core/general/optout_ui.py:16:0)

// UNIMPLEMENTED: import core.general (/home/hatch/workspace/BOT-xlate-src/core/general/optout_ui.py:18:0)

// UNIMPLEMENTED: import core.general.miq.miq (/home/hatch/workspace/BOT-xlate-src/core/general/optout_ui.py:19:0)

// UNIMPLEMENTED: import core.support.panel_v2 (/home/hatch/workspace/BOT-xlate-src/core/general/optout_ui.py:20:0)

const MIQ_KEY: &str = "miq";

// UNIMPLEMENTED: class _OptOutToggleButton: inheritance from discord.ui.Button is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/optout_ui.py:32:0)

// UNIMPLEMENTED: class OptOutSettingsView: inheritance from discord.ui.View is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/optout_ui.py:51:0)

fn main() {
    let mut logger = logging::getLogger("cogs.general");
    let mut TOGGLES = (
        (optout.FEATURE_COMMENTGACHA, "コメントガチャで掘り返さない"),
        (optout.FEATURE_IMAKITA, "今北産業の要約に使わない"),
        (MIQ_KEY, "MIQで引用しない"),
    );
}
