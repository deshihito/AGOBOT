//! 導線最適化ラウンド4の回帰テスト＋経済導線整理B（ジャンル分割）の固定。
//!
//! R4-1: ジャンルが Discord のセレクト上限25件を超えた場合に備え、
//! GeneralPanel のアクションセレクトはページング化されている。
//! 経済導線整理B（2026-11-14）で旧 money 36件を money / trade_craft /
//! play の3ジャンルへ分割し、全ジャンルが1ページに収まるようになった。
//! ページング機構そのものは合成ジャンルで固定し、実ジャンル側は
//! 「全ジャンル25件以下・1ページ」を固定する。

use std::collections::HashSet;

// UNIMPLEMENTED: import `unittest` has no Rust mapping (tests/test_nav_opt_round4_paging.py:11:0)

pub use crate::core::general::common::GENERAL_ACTIONS;
pub use crate::core::general::common::GENERAL_GENRES;

// UNIMPLEMENTED: project import `core.general.panel` has unresolved symbol(s): GeneralActionSelect, GeneralPanel, general_action_pages (tests/test_nav_opt_round4_paging.py:14:0)

// UNIMPLEMENTED: function `_action_select` has unannotated parameter(s): panel (tests/test_nav_opt_round4_paging.py:21:0)

// UNIMPLEMENTED: function `_buttons` has unannotated parameter(s): panel (tests/test_nav_opt_round4_paging.py:25:0)

pub fn __data__OLD_MONEY_VALUES() -> &'static HashSet<String> {
    static DATA: std::sync::OnceLock<HashSet<String>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        std::collections::HashSet::from([
            "money_panel".to_string(),
            "daily_report".to_string(),
            "status".to_string(),
            "pay".to_string(),
            "market".to_string(),
            "token_buy".to_string(),
            "token_sell".to_string(),
            "items".to_string(),
            "item_buy".to_string(),
            "item_use".to_string(),
            "box_open".to_string(),
            "workshop".to_string(),
            "machine_buy".to_string(),
            "workshop_claim".to_string(),
            "craft".to_string(),
            "mining".to_string(),
            "lottery".to_string(),
            "lottery_buy".to_string(),
            "steal".to_string(),
            "slot".to_string(),
            "double".to_string(),
            "blackjack".to_string(),
            "bj_duel".to_string(),
            "dice".to_string(),
            "coin_leaderboard".to_string(),
            "role_shop".to_string(),
            "gacha".to_string(),
            "clan".to_string(),
            "starter_claim".to_string(),
            "daily_bonus_claim".to_string(),
            "jailbreak".to_string(),
            "item_sell".to_string(),
            "role_shop_manage".to_string(),
            "craft_commission".to_string(),
            "gacha_party".to_string(),
            "clan_manage".to_string(),
        ])
    })
}

pub const _ECONOMY_GENRES: (&str, &str, &str) = ("money", "trade_craft", "play");

// UNIMPLEMENTED: class EconomyGenreSplitTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nav_opt_round4_paging.py:43:0)

// UNIMPLEMENTED: class PagingMachineryTest: inheritance from unittest.TestCase is not supported in v1 (tests/test_nav_opt_round4_paging.py:102:0)

pub fn main() {
    unittest.main();
}
