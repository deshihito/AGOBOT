//! AI TRPG のコアシステム（d100 技能％型、Discord 非依存の純ロジック）。
//!
//! 作法は d100 汎用 TRPG の範囲（技能値以下で成功）に留め、特定システムの
//! 固有名・固有データは使わない。能力値・技能・成功度はすべて AGO 独自の
//! 設計値。ダイスと成功度はコードが確定し、GM（LLM）は覆せない。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:8:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:10:0)

const ABILITIES: (&str, &str, &str, &str, &str, &str) =
    ("筋力", "敏捷", "体力", "知力", "精神", "魅力");

fn __data_CORE_SKILLS() -> &'static HashMap<String, (String, i64)> {
    static DATA: std::sync::OnceLock<HashMap<String, (String, i64)>> = std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            ("観察", ("知覚", 25)),
            ("聞き耳", ("知覚", 20)),
            ("追跡", ("知覚", 10)),
            ("第六感", ("知覚", 10)),
            ("説得", ("対人", 10)),
            ("交渉", ("対人", 5)),
            ("威圧", ("対人", 15)),
            ("嘘を見抜く", ("対人", 5)),
            ("変装", ("対人", 5)),
            ("医学", ("知識・技術", 5)),
            ("応急手当", ("知識・技術", 30)),
            ("機械修理", ("知識・技術", 10)),
            ("電子機器", ("知識・技術", 5)),
            ("運転", ("知識・技術", 20)),
            ("学問", ("知識・技術", 5)),
            ("運動", ("身体・戦闘", 20)),
            ("隠れる", ("身体・戦闘", 20)),
            ("鍵開け", ("知識・技術", 5)),
            ("近接戦闘", ("身体・戦闘", 25)),
            ("射撃", ("身体・戦闘", 20)),
            ("水泳", ("身体・戦闘", 20)),
        ])
    })
}

const OCCUPATION_BONUS: i64 = 30;

const INTEREST_BONUS: i64 = 20;

const SKILL_CAP: i64 = 85;

const MAX_REROLLS: i64 = 1;

const LEVEL_LABELS: &[(&str, &str)] = &[
    ("critical", "決定的成功"),
    ("hard", "難しい成功"),
    ("success", "成功"),
    ("failure", "失敗"),
    ("fumble", "決定的失敗"),
];

const SUCCESS_LEVELS: (&str, &str, &str) = ("critical", "hard", "success");

// UNIMPLEMENTED: function roll_d100: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:60:0)

// UNIMPLEMENTED: function roll_dice: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:64:0)

// UNIMPLEMENTED: function success_level: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:69:0)

fn is_success(level: String) -> bool {
    SUCCESS_LEVELS.contains(&level)
}

// UNIMPLEMENTED: function roll_abilities: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:90:0)

fn max_hp_for(abilities: HashMap<String, i64>) -> i64 {
    (abilities.get(&"体力").cloned().unwrap_or(50) as i64) / 5 + 10
}

fn dodge_for(abilities: HashMap<String, i64>) -> i64 {
    (abilities.get(&"敏捷").cloned().unwrap_or(50) as i64) / 2
}

// UNIMPLEMENTED: function skill_table_for_pack: parameter `pack` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:104:0)

// UNIMPLEMENTED: function create_character: variadic parameters (*args/**kwargs) are not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:114:0)

// UNIMPLEMENTED: function abilities_text: parameter `abilities` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:155:0)

// UNIMPLEMENTED: function full_sheet_text: parameter `character` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:160:0)

// UNIMPLEMENTED: function sheet_text: parameter `character` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/trpg/system.py:190:0)

fn main() {}
