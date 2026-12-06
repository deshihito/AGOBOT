//! レベルアップカードのテーマと、ユーザーごとのカード設定。
//!
//! テーマは render_levelup_card (cogs/general.py) の配色パレット。
//! ユーザー設定は ai_preferences と同じ KVStore 方式で永続化する。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup_card.py:6:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup_card.py:8:0)

// UNIMPLEMENTED: import core.support.storage (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup_card.py:10:0)

fn __data_THEMES() -> &'static HashMap<String, HashMap<String, Any>> {
    static DATA: std::sync::OnceLock<HashMap<String, HashMap<String, Any>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "default",
                HashMap::from([
                    ("label", "デフォルト"),
                    ("bg", (255, 255, 255)),
                    ("ink", (44, 52, 74)),
                    ("mute", (150, 156, 170)),
                    ("line", (228, 232, 240)),
                    ("accent", (59, 91, 255)),
                    ("ring", (127, 178, 201)),
                ]),
            ),
            (
                "ocean",
                HashMap::from([
                    ("label", "オーシャン"),
                    ("bg", (233, 240, 255)),
                    ("ink", (35, 48, 84)),
                    ("mute", (120, 134, 168)),
                    ("line", (203, 219, 250)),
                    ("accent", (37, 99, 235)),
                    ("ring", (96, 165, 250)),
                ]),
            ),
            (
                "sakura",
                HashMap::from([
                    ("label", "サクラ"),
                    ("bg", (255, 241, 246)),
                    ("ink", (84, 40, 62)),
                    ("mute", (178, 130, 152)),
                    ("line", (251, 207, 232)),
                    ("accent", (236, 72, 153)),
                    ("ring", (249, 168, 212)),
                ]),
            ),
            (
                "forest",
                HashMap::from([
                    ("label", "フォレスト"),
                    ("bg", (238, 250, 242)),
                    ("ink", (36, 64, 48)),
                    ("mute", (128, 160, 140)),
                    ("line", (204, 238, 216)),
                    ("accent", (22, 163, 74)),
                    ("ring", (134, 239, 172)),
                ]),
            ),
            (
                "sunset",
                HashMap::from([
                    ("label", "サンセット"),
                    ("bg", (255, 246, 232)),
                    ("ink", (84, 52, 32)),
                    ("mute", (176, 142, 110)),
                    ("line", (250, 224, 186)),
                    ("accent", (234, 88, 12)),
                    ("ring", (253, 186, 116)),
                ]),
            ),
            (
                "midnight",
                HashMap::from([
                    ("label", "ミッドナイト"),
                    ("bg", (32, 36, 48)),
                    ("ink", (238, 241, 248)),
                    ("mute", (150, 158, 176)),
                    ("line", (62, 70, 90)),
                    ("accent", (129, 160, 255)),
                    ("ring", (96, 118, 178)),
                ]),
            ),
        ])
    })
}

const DEFAULT_THEME: &str = "default";

fn palette(theme: Option<String>) -> HashMap<String, Any> {
    __data_THEMES().get(&theme || "").cloned() || __data_THEMES()[(DEFAULT_THEME) as usize]
}

fn theme_label(theme: Option<String>) -> String {
    palette(theme)["label"]
}

fn next_theme(current: Option<String>) -> String {
    let mut keys = list(__data_THEMES());
    if !keys.contains(&current) {
        return if (keys.len() as i64) > 1 {
            keys[1]
        } else {
            DEFAULT_THEME.to_string()
        };
    }
    keys[(keys.index(current) + 1 % (keys.len() as i64)) as usize]
}

fn get_theme(user_id: i64) -> String {
    let mut value = _store.load_local().get((user_id.to_string()));
    if isinstance(value, dict) {
        let mut theme = value.get("theme");
        if __data_THEMES().contains_key(&theme) {
            return theme;
        }
    }
    DEFAULT_THEME.to_string()
}

// UNIMPLEMENTED: function set_store_for_tests: parameter `store` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup_card.py:84:0)

fn main() {
    let mut _store = KVStore("levelup_card_prefs");
    // UNIMPLEMENTED: async functions are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/exp/levelup_card.py:74:0)
}
