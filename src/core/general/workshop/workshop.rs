//! 工房（加工機・委託加工・連続稼働ストリーク）の単一の置き場。
//!
//! パンBot 資産移植 Phase 3（構成案 第3.5層）。原典の焼き釜が持っていた
//! 「時間で進む定期タスク」を、パンのテーマを外して AGO の合成素材の
//! 供給源として組み直したもの。
//!
//! 形: コインで加工機を買う → 時間経過で合成素材が生産される →
//! claim で受け取る（lazy 決済。ユーザー別常駐タスクも経過通知も無し）。
//! 生産物はコインではなく素材に限定する（コインを直接湧かせない）。
//! 加工機は原典の焼き釜と同じ使い捨てで、寿命（決済サイクル数）を
//! 使い切ると消える。価格は寿命までの総生産 EV のおよそ半分に置き、
//! 回し切れば元が取れて利益が残るようにしてある。
//!
//! 保存は core/general/items/items.py と同じ流儀: 専用 JSON（既定 data/workshop.json、
//! 環境変数 WORKSHOP_DATA_PATH で変更可）にメモリ主体＋バッチフラッシュ
//! ＋原子差し替え。アイテムの実増減は ItemStore 経由でのみ行う。
//! コインの実移動（加工機の購入）は呼び出し側（cogs/workshop.py）が
//! wallet の安全な経路で行う。

use std::collections::HashMap;

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:21:0)

// UNIMPLEMENTED: import copy (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:23:0)

// UNIMPLEMENTED: import logging (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:25:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:27:0)

// UNIMPLEMENTED: import threading (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:28:0)

// UNIMPLEMENTED: import time (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:29:0)

// UNIMPLEMENTED: import datetime (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:30:0)

// UNIMPLEMENTED: import typing (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:32:0)

// UNIMPLEMENTED: import core.general.workshop (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:34:0)

// UNIMPLEMENTED: import core.general.items.items (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:35:0)

// UNIMPLEMENTED: import core.store_flush (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:36:0)

fn __data_MACHINE_TIERS() -> &'static HashMap<String, HashMap<String, Any>> {
    static DATA: std::sync::OnceLock<HashMap<String, HashMap<String, Any>>> =
        std::sync::OnceLock::new();
    DATA.get_or_init(|| {
        HashMap::from([
            (
                "small",
                HashMap::from([
                    ("name", "小型加工機"),
                    ("price", 1400),
                    ("cycle_hours", 4),
                    ("storage_hours", 8),
                    ("lifespan_cycles", 36),
                    ("production", (("scrap", 70), ("metal_piece", 30))),
                    ("rare_item", "reinforced_alloy"),
                    ("rare_rate", 0.0),
                    ("commission_slots", 1),
                ]),
            ),
            (
                "auto",
                HashMap::from([
                    ("name", "自動加工機"),
                    ("price", 5200),
                    ("cycle_hours", 6),
                    ("storage_hours", 12),
                    ("lifespan_cycles", 40),
                    (
                        "production",
                        (("scrap", 55), ("metal_piece", 30), ("circuit_piece", 10)),
                    ),
                    ("rare_item", "reinforced_alloy"),
                    ("rare_rate", 0.05),
                    ("commission_slots", 1),
                ]),
            ),
            (
                "large",
                HashMap::from([
                    ("name", "大型加工機"),
                    ("price", 9400),
                    ("cycle_hours", 8),
                    ("storage_hours", 24),
                    ("lifespan_cycles", 42),
                    (
                        "production",
                        (("scrap", 45), ("metal_piece", 30), ("circuit_piece", 13)),
                    ),
                    ("rare_item", "reinforced_alloy"),
                    ("rare_rate", 0.12),
                    ("commission_slots", 2),
                ]),
            ),
        ])
    })
}

const COMMISSION_HOURS: f64 = 2.0;

const COMMISSION_RARE_BOOST: f64 = 2.0;

const STREAK_BONUS_PER_DAY: f64 = 0.05;

const STREAK_BONUS_CAP: f64 = 0.25;

const STREAK_GRACE_DAYS: i64 = 1;

const FLUSH_EVERY_EVENTS: i64 = 20;

const FLUSH_INTERVAL_SECONDS: f64 = 60.0;

fn _material_value(item_id: String) -> f64 {
    let mut definition = ITEM_DEFS[(item_id) as usize];
    (definition["sell_price"] as f64)
}

fn production_expected_value(tier_id: String) -> f64 {
    "1サイクルあたりの生産 EV（AGO 換算、アイテムの想定価値ベース）。";
    let mut tier = __data_MACHINE_TIERS()[(tier_id) as usize];
    let mut total_weight = tier["production"]
        .iter()
        .map(|(_item, weight)| weight)
        .sum::<i64>();
    let mut normal_ev = tier["production"]
        .iter()
        .map(|(item_id, weight)| weight / total_weight * _material_value(item_id))
        .sum::<i64>();
    let mut rare_rate = (tier["rare_rate"] as f64);
    1.0 - rare_rate * (normal_ev as f64) + rare_rate * _material_value(tier["rare_item"])
}

fn lifetime_expected_value(tier_id: String) -> f64 {
    "寿命（lifespan_cycles）まで回し切った場合の総生産 EV（AGO 換算）。";
    let mut tier = __data_MACHINE_TIERS()[(tier_id) as usize];
    production_expected_value(tier_id) * ((tier["lifespan_cycles"] as i64) as f64)
}

fn lifetime_days(tier_id: String) -> f64 {
    "満稼働（24h 回し続けた場合）で寿命を使い切るまでの日数。";
    let mut tier = __data_MACHINE_TIERS()[(tier_id) as usize];
    ((((tier["lifespan_cycles"] as i64) as f64) * (tier["cycle_hours"] as f64) as f64)
        / 24.0 as f64)
}

fn streak_bonus_rate(streak_days: i64) -> f64 {
    "ストリーク日数に対する生産ボーナス率（初日0%、+5%/日、上限+25%）。";
    if streak_days <= 1 {
        return 0.0;
    }
    std::cmp::min(
        (streak_days - 1 as f64) * STREAK_BONUS_PER_DAY,
        STREAK_BONUS_CAP,
    )
}

fn _empty_state() -> HashMap<String, Any> {
    HashMap::from([("users", HashMap::new())])
}

fn _clean_state(raw: Any) -> HashMap<String, Any> {
    let mut state = _empty_state();
    if !isinstance(raw, dict) {
        return state;
    }
    let mut users = raw.get("users");
    if !isinstance(users, dict) {
        return state;
    }
    for (uid, entry) in users.items() {
        if !isinstance(entry, dict) {
            continue;
        }
        let mut machines = vec![];
        for machine in entry.get("machines") || vec![] {
            if !isinstance(machine, dict) {
                continue;
            }
            let mut tier = machine.get("tier");
            let mut anchor = machine.get("anchor");
            if __data_MACHINE_TIERS().contains_key(&tier) && isinstance(anchor, str) {
                let mut lifespan =
                    (__data_MACHINE_TIERS()[(tier) as usize]["lifespan_cycles"] as i64);
                let mut raw_left = machine.get("cycles_left");
                if isinstance(raw_left, int) && !isinstance(raw_left, bool) {
                    let mut cycles_left = std::cmp::min(std::cmp::max(raw_left, 0), lifespan);
                } else {
                    cycles_left = lifespan;
                }
                if cycles_left > 0 {
                    machines.push(HashMap::from([
                        ("tier", tier),
                        ("anchor", anchor),
                        ("cycles_left", cycles_left),
                    ]));
                }
            }
        }
        let mut commissions = vec![];
        for job in entry.get("commissions") || vec![] {
            if !isinstance(job, dict) {
                continue;
            }
            (a, b, ready_at) = (job.get("a"), job.get("b"), job.get("ready_at"));
            if isinstance(a, str)
                && isinstance(b, str)
                && ITEM_DEFS.contains(&a)
                && ITEM_DEFS.contains(&b)
                && isinstance(ready_at, str)
                && craft_core.find_recipe(a, b) != ()
            {
                commissions.push(HashMap::from([("a", a), ("b", b), ("ready_at", ready_at)]));
            }
        }
        let mut streak_raw = entry.get("streak") || HashMap::new();
        let mut streak = HashMap::from([("days", 0), ("last", ())]);
        if isinstance(streak_raw, dict) {
            let mut days = streak_raw.get("days");
            let mut last = streak_raw.get("last");
            if isinstance(days, int) && days > 0 && isinstance(last, str) {
                streak = HashMap::from([("days", days), ("last", last)]);
            }
        }
        if !machines.is_empty() || !commissions.is_empty() || streak["days"] {
            state["users"][(uid.to_string()) as usize] = HashMap::from([
                ("machines", machines),
                ("commissions", commissions),
                ("streak", streak),
            ]);
        }
    }
    state
}

fn default_path() -> Path {
    std::path::PathBuf::from(os.environ.get("WORKSHOP_DATA_PATH") || _DEFAULT_PATH)
}

// UNIMPLEMENTED: class WorkshopStore: inheritance from DirtyFlushMixin is not supported in v1 (/home/hatch/workspace/BOT-xlate-src/core/general/workshop/workshop.py:209:0)

fn main() {
    let mut logger = logging::getLogger(__name__);
    let mut _DEFAULT_PATH = std::env::current_exe()
        .unwrap()
        .parent()
        .unwrap()
        .to_path_buf()
        .parent()
        .unwrap()
        .to_path_buf()
        .parent()
        .unwrap()
        .to_path_buf()
        .join("data")
        .join("workshop.json");
}
