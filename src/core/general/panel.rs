//! 汎用パネル本体の UI（ジャンル/アクション選択など）。元 cogs/general.py から分割。

// from __future__ import annotations (compile-time only)

// UNIMPLEMENTED: project import `common` has unresolved symbol(s): * (core/general/panel.py:5:0)

// UNIMPLEMENTED: project import `core.general.prompt_view` has unresolved symbol(s): OwnerPromptView (core/general/panel.py:6:0)

pub use crate::core::support::messages::feature_not_loaded;
pub use crate::core::support::messages::PAY_MIN_AMOUNT;
pub use crate::core::support::messages::PAY_TO_BOT;
pub use crate::core::support::messages::PAY_TO_SELF;

// UNIMPLEMENTED: class PayConfirmView: inheritance from OwnerPromptView is not supported in v1 (core/general/panel.py:9:0)

// UNIMPLEMENTED: class PayModal: inheritance from discord.ui.Modal is not supported in v1 (core/general/panel.py:58:0)

// UNIMPLEMENTED: class GeneralHistorySelect: inheritance from discord.ui.Select is not supported in v1 (core/general/panel.py:90:0)

// UNIMPLEMENTED: class GeneralGenreSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/panel.py:109:0)

pub const ACTION_PAGE_SIZE: i64 = 25;

pub fn __data_MONEY_PANEL_ENTRIES() -> &'static Vec<(String, String)> {
    static DATA: std::sync::OnceLock<Vec<(String, String)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        (
            ("マネーパネル", "money_panel"),
            ("市場（交換）", "money_panel_market"),
            ("アイテム", "money_panel_items"),
            ("合成・工房（生産）", "money_panel_craft"),
            ("あそぶ", "money_panel_play"),
            ("その他", "money_panel_more"),
        )
    })
}

pub const _MERGED_ECONOMY_GENRES: (&str, &str) = ("trade_craft", "play");

pub fn general_panel_genres(shortcut_mode: bool) -> Vec<String> {
    let mut genres = GENERAL_GENRES.into_iter().collect::<Vec<_>>();
    if shortcut_mode {
        return genres;
    }
    genres
        .into_iter()
        .filter(|g| !_MERGED_ECONOMY_GENRES.contains(&g))
        .map(|g| g)
        .collect::<Vec<_>>()
}

// UNIMPLEMENTED: function general_panel_actions: return type annotation has no Rust equivalent in v1 (core/general/panel.py:170:0)

// UNIMPLEMENTED: function general_action_pages: return type annotation has no Rust equivalent in v1 (core/general/panel.py:181:0)

// UNIMPLEMENTED: class GeneralActionSelect: inheritance from discord.ui.Select is not supported in v1 (core/general/panel.py:195:0)

// UNIMPLEMENTED: class GeneralActionPageButton: inheritance from discord.ui.Button is not supported in v1 (core/general/panel.py:224:0)

// UNIMPLEMENTED: class GeneralPanel: inheritance from discord.ui.View is not supported in v1 (core/general/panel.py:257:0)

// UNIMPLEMENTED: project import `shortcuts` has unresolved symbol(s): RegisterShortcutButton, ShortcutCommitButton (core/general/panel.py:341:0)

fn main() {}
