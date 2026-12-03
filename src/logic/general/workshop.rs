//! 工房（加工機・委託加工・連続稼働ストリーク）の計算と合成レシピ。
//! 元: core/general/workshop/workshop.py
//!     core/general/workshop/craft.py（合成レシピは craft モジュール）
//!
//! 状態の保存（WorkshopStore の JSON 入出力）と、ItemStore を介した
//! 素材の実増減・コインの実移動は対象外。ここに置くのは宣言的テーブル、
//! 生産 EV、サイクル数の遅延計算、ストリーク計算、生産抽選だけ。

use rand::Rng;

/// 合成（クラフト）のレシピ定義と実行ロジック。
/// 元: core/general/workshop/craft.py
pub mod craft {
    use rand::Rng;

    /// レシピ1件（入力ペアは順序なし、結果は重み付きテーブル）。
    #[derive(Debug, Clone, Copy, PartialEq)]
    pub struct Recipe {
        pub inputs: &'static [&'static str],
        pub hidden: bool,
        /// (結果アイテムID, 個数, 重み, レアか)
        pub outcomes: &'static [(&'static str, i64, i64, bool)],
    }

    /// レシピ定義テーブル（Python 版 RECIPES、宣言順）。
    pub const RECIPES: &[Recipe] = &[
        Recipe {
            inputs: &["scrap", "scrap"],
            hidden: false,
            outcomes: &[
                ("gold_scrap", 1, 15, true),
                ("metal_piece", 1, 25, false),
                ("scrap", 1, 60, false),
            ],
        },
        Recipe {
            inputs: &["scrap", "metal_piece"],
            hidden: false,
            outcomes: &[
                ("circuit_piece", 1, 35, false),
                ("metal_piece", 1, 35, false),
                ("scrap", 1, 25, false),
                ("gold_scrap", 1, 5, true),
            ],
        },
        Recipe {
            inputs: &["scrap", "circuit_piece"],
            hidden: false,
            outcomes: &[
                ("circuit_piece", 1, 45, false),
                ("metal_piece", 1, 30, false),
                ("scrap", 1, 15, false),
                ("precision_parts", 1, 10, true),
            ],
        },
        Recipe {
            inputs: &["scrap", "gold_scrap"],
            hidden: false,
            outcomes: &[
                ("metal_piece", 1, 60, false),
                ("scrap", 1, 30, false),
                ("gold_scrap", 1, 10, true),
            ],
        },
        Recipe {
            inputs: &["metal_piece", "metal_piece"],
            hidden: false,
            outcomes: &[
                ("circuit_piece", 1, 65, false),
                ("alloy_plate", 1, 5, true),
                ("scrap", 1, 30, false),
            ],
        },
        Recipe {
            inputs: &["circuit_piece", "circuit_piece"],
            hidden: false,
            outcomes: &[
                ("circuit_board", 1, 65, false),
                ("precision_parts", 1, 5, true),
                ("scrap", 1, 30, false),
            ],
        },
        Recipe {
            inputs: &["alloy_plate", "alloy_plate"],
            hidden: false,
            outcomes: &[
                ("reinforced_frame", 1, 65, false),
                ("reinforced_alloy", 1, 5, true),
                ("scrap", 1, 30, false),
            ],
        },
        Recipe {
            inputs: &["circuit_board", "circuit_board"],
            hidden: false,
            outcomes: &[
                ("precision_parts", 1, 65, false),
                ("reinforced_alloy", 1, 5, true),
                ("scrap", 1, 30, false),
            ],
        },
        Recipe {
            inputs: &["reinforced_alloy", "reinforced_alloy"],
            hidden: false,
            outcomes: &[
                ("reinforced_frame", 1, 65, false),
                ("mystery_crystal", 1, 5, true),
                ("scrap", 1, 30, false),
            ],
        },
        Recipe {
            inputs: &["precision_parts", "precision_parts"],
            hidden: false,
            outcomes: &[
                ("mystery_crystal", 1, 10, true),
                ("precision_parts", 1, 40, false),
                ("scrap", 1, 50, false),
            ],
        },
        Recipe {
            inputs: &["reinforced_frame", "reinforced_frame"],
            hidden: false,
            outcomes: &[
                ("ago_core", 1, 25, true),
                ("reinforced_frame", 1, 45, false),
                ("scrap", 1, 30, false),
            ],
        },
        Recipe {
            inputs: &["metal_piece", "circuit_piece"],
            hidden: false,
            outcomes: &[
                ("circuit_board", 1, 40, false),
                ("circuit_piece", 1, 30, false),
                ("alloy_plate", 1, 15, true),
                ("scrap", 1, 15, false),
            ],
        },
        Recipe {
            inputs: &["metal_piece", "gold_scrap"],
            hidden: false,
            outcomes: &[
                ("circuit_piece", 1, 40, false),
                ("metal_piece", 1, 40, false),
                ("gold_scrap", 1, 20, true),
            ],
        },
        Recipe {
            inputs: &["alloy_plate", "metal_piece"],
            hidden: false,
            outcomes: &[
                ("reinforced_frame", 1, 40, false),
                ("alloy_plate", 1, 35, false),
                ("reinforced_alloy", 1, 25, true),
            ],
        },
        Recipe {
            inputs: &["alloy_plate", "circuit_board"],
            hidden: false,
            outcomes: &[
                ("reinforced_frame", 1, 35, false),
                ("precision_parts", 1, 30, false),
                ("reinforced_alloy", 1, 20, true),
                ("scrap", 1, 15, false),
            ],
        },
        Recipe {
            inputs: &["circuit_board", "circuit_piece"],
            hidden: false,
            outcomes: &[
                ("precision_parts", 1, 40, false),
                ("circuit_board", 1, 30, false),
                ("reinforced_alloy", 1, 20, true),
                ("scrap", 1, 10, false),
            ],
        },
        Recipe {
            inputs: &["precision_parts", "circuit_board"],
            hidden: false,
            outcomes: &[
                ("computing_unit", 1, 45, false),
                ("precision_parts", 1, 30, false),
                ("circuit_board", 1, 15, false),
                ("mystery_crystal", 1, 10, true),
            ],
        },
        Recipe {
            inputs: &["reinforced_alloy", "metal_piece"],
            hidden: false,
            outcomes: &[
                ("reinforced_frame", 1, 45, false),
                ("reinforced_alloy", 1, 25, false),
                ("alloy_plate", 1, 15, false),
                ("mystery_crystal", 1, 5, true),
                ("scrap", 1, 10, false),
            ],
        },
        Recipe {
            inputs: &["reinforced_alloy", "circuit_piece"],
            hidden: false,
            outcomes: &[
                ("precision_parts", 1, 30, false),
                ("reinforced_alloy", 1, 35, false),
                ("reinforced_frame", 1, 20, false),
                ("mystery_crystal", 1, 5, true),
                ("scrap", 1, 10, false),
            ],
        },
        Recipe {
            inputs: &["reinforced_frame", "precision_parts"],
            hidden: true,
            outcomes: &[
                ("ago_core", 1, 15, true),
                ("reinforced_frame", 1, 45, false),
                ("precision_parts", 1, 40, false),
            ],
        },
        Recipe {
            inputs: &["reinforced_frame", "reinforced_alloy"],
            hidden: false,
            outcomes: &[
                ("ago_core", 1, 25, true),
                ("reinforced_frame", 1, 40, false),
                ("reinforced_alloy", 1, 35, false),
            ],
        },
        Recipe {
            inputs: &["mystery_crystal", "reinforced_alloy"],
            hidden: true,
            outcomes: &[
                ("ago_core", 1, 30, true),
                ("reinforced_alloy", 1, 50, false),
                ("mystery_crystal", 1, 20, false),
            ],
        },
        Recipe {
            inputs: &["mystery_crystal", "precision_parts"],
            hidden: true,
            outcomes: &[
                ("ago_core", 1, 10, true),
                ("precision_parts", 1, 65, false),
                ("mystery_crystal", 1, 25, false),
            ],
        },
        Recipe {
            inputs: &["gold_scrap", "gold_scrap"],
            hidden: true,
            outcomes: &[
                ("platinum_scrap", 1, 3, true),
                ("gold_scrap", 1, 17, false),
                ("mystery_crystal", 1, 10, true),
                ("scrap", 1, 50, false),
            ],
        },
        Recipe {
            inputs: &["mystery_crystal", "mystery_crystal"],
            hidden: true,
            outcomes: &[
                ("ago_core", 1, 5, true),
                ("mystery_crystal", 1, 15, false),
                ("scrap", 1, 80, false),
            ],
        },
        Recipe {
            inputs: &["computing_unit", "ago_core"],
            hidden: true,
            outcomes: &[
                ("enhanced_ago_core", 1, 20, true),
                ("ago_core", 1, 50, false),
                ("computing_unit", 1, 30, false),
            ],
        },
    ];

    /// 入力ペアの正規化キー（順序なし）。
    pub fn recipe_key<'a>(item_a: &'a str, item_b: &'a str) -> (&'a str, &'a str) {
        if item_a <= item_b {
            (item_a, item_b)
        } else {
            (item_b, item_a)
        }
    }

    /// 素材2種からレシピを引く。無ければ None（隠しレシピも対象）。
    pub fn find_recipe(item_a: &str, item_b: &str) -> Option<&'static Recipe> {
        let key = recipe_key(item_a, item_b);
        RECIPES
            .iter()
            .find(|r| recipe_key(r.inputs[0], r.inputs[1]) == key)
    }

    /// 隠しでないレシピの一覧（内部分類用）。
    pub fn public_recipes() -> Vec<&'static Recipe> {
        RECIPES.iter().filter(|r| !r.hidden).collect()
    }

    /// 隠しレシピの一覧。
    pub fn hidden_recipes() -> Vec<&'static Recipe> {
        RECIPES.iter().filter(|r| r.hidden).collect()
    }

    /// いずれかのレシピの入力に使えるアイテムIDの集合。
    pub fn craftable_item_ids() -> Vec<&'static str> {
        let mut ids: Vec<&'static str> = Vec::new();
        for recipe in RECIPES {
            for id in recipe.inputs {
                if !ids.contains(id) {
                    ids.push(id);
                }
            }
        }
        ids
    }

    /// レア重み倍率の合計上限。委託加工（×2.0）と合成触媒（×1.5）が
    /// 重なっても、この倍率を超えてレア結果は出やすくならない。
    pub const RARE_BOOST_CAP: f64 = 3.0;

    /// レア重み倍率を乗算し、RARE_BOOST_CAP でキャップした実効値を返す。
    pub fn combine_rare_boost(factors: &[f64]) -> f64 {
        let mut boost = 1.0;
        for factor in factors {
            boost *= factor;
        }
        boost.min(RARE_BOOST_CAP)
    }

    /// 結果テーブルの実効重み。rare_boost はレア結果の重み倍率（委託加工用）。
    pub fn outcome_weights(recipe: &Recipe, rare_boost: f64) -> Vec<f64> {
        recipe
            .outcomes
            .iter()
            .map(|&(_item, _count, weight, rare)| {
                weight as f64 * if rare { rare_boost } else { 1.0 }
            })
            .collect()
    }

    /// 結果テーブルを1回引く。(アイテムID, 個数) を返す（状態は変えない）。
    pub fn roll_outcome<R: Rng>(
        recipe: &Recipe,
        rng: &mut R,
        rare_boost: f64,
    ) -> (&'static str, i64) {
        let weights = outcome_weights(recipe, rare_boost);
        let total: f64 = weights.iter().sum();
        let pick = rng.gen::<f64>() * total;
        let mut cumulative = 0.0;
        for (outcome, effective) in recipe.outcomes.iter().zip(weights.iter()) {
            cumulative += effective;
            if pick < cumulative {
                return (outcome.0, outcome.1);
            }
        }
        let last = recipe.outcomes[recipe.outcomes.len() - 1];
        (last.0, last.1)
    }

    /// 結果アイテムがそのレシピで「レア結果」かどうか。
    pub fn is_rare_outcome(recipe: &Recipe, item_id: &str) -> bool {
        recipe
            .outcomes
            .iter()
            .any(|&(item, _c, _w, rare)| item == item_id && rare)
    }
}

use crate::logic::general::items::item_def;

/// 加工機ティア（使い捨てモデル）。lifespan_cycles が寿命で、生産サイクルが
/// 決済されるたびに1ずつ減り、0になった加工機は消える（買い直し前提）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MachineTier {
    pub id: &'static str,
    pub name: &'static str,
    pub price: i64,
    pub cycle_hours: i64,
    pub storage_hours: i64,
    pub lifespan_cycles: i64,
    /// 通常素材の重みテーブル (アイテムID, 重み)。
    pub production: &'static [(&'static str, i64)],
    pub rare_item: &'static str,
    pub rare_rate: f64,
    pub commission_slots: i64,
}

/// 加工機ティア定義（Python 版 MACHINE_TIERS）。
pub const MACHINE_TIERS: &[MachineTier] = &[
    MachineTier {
        id: "small",
        name: "小型加工機",
        price: 1400,
        cycle_hours: 4,
        storage_hours: 8,
        lifespan_cycles: 36,
        production: &[("scrap", 70), ("metal_piece", 30)],
        rare_item: "reinforced_alloy",
        rare_rate: 0.0,
        commission_slots: 1,
    },
    MachineTier {
        id: "auto",
        name: "自動加工機",
        price: 5200,
        cycle_hours: 6,
        storage_hours: 12,
        lifespan_cycles: 40,
        production: &[("scrap", 55), ("metal_piece", 30), ("circuit_piece", 10)],
        rare_item: "reinforced_alloy",
        rare_rate: 0.05,
        commission_slots: 1,
    },
    MachineTier {
        id: "large",
        name: "大型加工機",
        price: 9400,
        cycle_hours: 8,
        storage_hours: 24,
        lifespan_cycles: 42,
        production: &[("scrap", 45), ("metal_piece", 30), ("circuit_piece", 13)],
        rare_item: "reinforced_alloy",
        rare_rate: 0.12,
        commission_slots: 2,
    },
];

/// IDから加工機ティアを引く。
pub fn machine_tier(tier_id: &str) -> Option<&'static MachineTier> {
    MACHINE_TIERS.iter().find(|t| t.id == tier_id)
}

/// 委託加工にかかる時間（時間）。
pub const COMMISSION_HOURS: f64 = 2.0;

/// 委託加工のレア結果の重み倍率（通常合成よりレアが出やすい）。
pub const COMMISSION_RARE_BOOST: f64 = 2.0;

/// 連続稼働ストリーク: claim 日が続くごとに生産ボーナス +5%（最大 +25%）。
pub const STREAK_BONUS_PER_DAY: f64 = 0.05;
pub const STREAK_BONUS_CAP: f64 = 0.25;
/// 1日 claim が空いても（猶予1日）ストリークは続く。
pub const STREAK_GRACE_DAYS: i64 = 1;

/// 生産物の実現価値（売却額ベース）。
fn material_value(item_id: &str) -> f64 {
    item_def(item_id)
        .map(|d| d.sell_price() as f64)
        .unwrap_or(0.0)
}

/// 1サイクルあたりの生産 EV（AGO 換算）。
pub fn production_expected_value(tier_id: &str) -> Option<f64> {
    let tier = machine_tier(tier_id)?;
    let total_weight: i64 = tier.production.iter().map(|&(_, w)| w).sum();
    let normal_ev: f64 = tier
        .production
        .iter()
        .map(|&(item_id, weight)| weight as f64 / total_weight as f64 * material_value(item_id))
        .sum();
    Some((1.0 - tier.rare_rate) * normal_ev + tier.rare_rate * material_value(tier.rare_item))
}

/// 寿命（lifespan_cycles）まで回し切った場合の総生産 EV（AGO 換算）。
pub fn lifetime_expected_value(tier_id: &str) -> Option<f64> {
    let tier = machine_tier(tier_id)?;
    Some(production_expected_value(tier_id)? * tier.lifespan_cycles as f64)
}

/// 満稼働（24h 回し続けた場合）で寿命を使い切るまでの日数。
pub fn lifetime_days(tier_id: &str) -> Option<f64> {
    let tier = machine_tier(tier_id)?;
    Some(tier.lifespan_cycles as f64 * tier.cycle_hours as f64 / 24.0)
}

/// ストリーク日数に対する生産ボーナス率（初日0%、+5%/日、上限+25%）。
pub fn streak_bonus_rate(streak_days: i64) -> f64 {
    if streak_days <= 1 {
        return 0.0;
    }
    ((streak_days - 1) as f64 * STREAK_BONUS_PER_DAY).min(STREAK_BONUS_CAP)
}

/// 貯蔵上限までに溜まっている完成サイクル数（lazy 計算、状態は変えない）。
/// Python 版 WorkshopStore.pending_cycles。時刻は UNIX 秒。
/// time_scale は経過時間の倍率（加速オイル）。貯蔵上限自体は変わらない。
pub fn pending_cycles(
    tier: &MachineTier,
    anchor: i64,
    cycles_left: i64,
    now: i64,
    time_scale: f64,
) -> i64 {
    let elapsed = now - anchor;
    if elapsed < 0 {
        return 0;
    }
    let cycle_seconds = tier.cycle_hours * 3600;
    let accrued = (elapsed as f64 * time_scale).min((tier.storage_hours * 3600) as f64);
    let max_cycles = tier.storage_hours / tier.cycle_hours;
    let cycles = max_cycles.min((accrued as i64) / cycle_seconds);
    // 残り寿命を超えては生産できない。
    cycles.min(cycles_left)
}

/// 生産抽選を1回引く（Python 版 WorkshopStore._roll_production）。
pub fn roll_production<R: Rng>(tier: &MachineTier, rng: &mut R) -> &'static str {
    if tier.rare_rate > 0.0 && rng.gen::<f64>() < tier.rare_rate {
        return tier.rare_item;
    }
    let total: i64 = tier.production.iter().map(|&(_, w)| w).sum();
    let pick = rng.gen::<f64>() * total as f64;
    let mut cumulative = 0.0;
    for &(item_id, weight) in tier.production {
        cumulative += weight as f64;
        if pick < cumulative {
            return item_id;
        }
    }
    tier.production[tier.production.len() - 1].0
}

/// 今日時点で生きているストリーク日数（猶予を過ぎていれば0扱い）。
/// Python 版 _streak_days_locked。日付は「日番号」（UNIX日）で渡す。
pub fn streak_days_alive(streak_days: i64, last_claim_day: Option<i64>, today: i64) -> i64 {
    if streak_days == 0 {
        return 0;
    }
    let last = match last_claim_day {
        Some(d) => d,
        None => return 0,
    };
    let gap = today - last;
    if !(0..=STREAK_GRACE_DAYS + 1).contains(&gap) {
        return 0;
    }
    streak_days
}

/// claim 表示用: 現在のストリーク日数と、いま claim した場合に乗るボーナス率。
/// Python 版 streak_status の計算部分。
pub fn streak_status(streak_days: i64, last_claim_day: Option<i64>, today: i64) -> (i64, f64) {
    let days = streak_days_alive(streak_days, last_claim_day, today);
    let claimed_today = last_claim_day == Some(today);
    let effective = if days > 0 && !claimed_today {
        days + 1
    } else {
        days.max(1)
    };
    (days, streak_bonus_rate(effective))
}

/// claim 後にストリークが何日になるか（Python 版 _advance_streak_locked）。
/// 今日 claim 済みなら現状維持、生きていれば +1、切れていれば 1。
pub fn streak_days_after_claim(streak_days: i64, last_claim_day: Option<i64>, today: i64) -> i64 {
    if last_claim_day == Some(today) {
        return streak_days;
    }
    let alive = streak_days_alive(streak_days, last_claim_day, today);
    if alive > 0 {
        alive + 1
    } else {
        1
    }
}

/// 委託加工の並行上限（所有する最上位ティアで決まる。未所有は0）。
pub fn commission_slots(tier_ids: &[&str]) -> i64 {
    tier_ids
        .iter()
        .filter_map(|id| machine_tier(id))
        .map(|t| t.commission_slots)
        .max()
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::craft::*;
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn machine_ev_matches_python() {
        // Python 実測: small 77.5 / auto 258.75 / large 449.25。
        assert!((production_expected_value("small").unwrap() - 77.5).abs() < 1e-9);
        assert!((production_expected_value("auto").unwrap() - 258.75).abs() < 1e-9);
        assert!((production_expected_value("large").unwrap() - 449.25).abs() < 1e-9);
        // 寿命まで回し切った総 EV と日数。
        assert!((lifetime_expected_value("small").unwrap() - 2790.0).abs() < 1e-9);
        assert!((lifetime_expected_value("auto").unwrap() - 10350.0).abs() < 1e-9);
        assert!((lifetime_expected_value("large").unwrap() - 18868.5).abs() < 1e-9);
        assert_eq!(lifetime_days("small"), Some(6.0));
        assert_eq!(lifetime_days("auto"), Some(10.0));
        assert_eq!(lifetime_days("large"), Some(14.0));
        assert_eq!(production_expected_value("nope"), None);
    }

    #[test]
    fn streak_bonus_curve() {
        // Python 実測: [0,0,.05,.1,.15,.2,.25,.25,.25]（day 0..=8）。
        let expected = [0.0, 0.0, 0.05, 0.1, 0.15, 0.2, 0.25, 0.25, 0.25];
        for (day, want) in expected.iter().enumerate() {
            assert!(
                (streak_bonus_rate(day as i64) - want).abs() < 1e-9,
                "day {day}"
            );
        }
    }

    #[test]
    fn pending_cycles_caps() {
        let small = machine_tier("small").unwrap(); // 4h周期・貯蔵8h = 最大2
                                                    // 3時間: まだ0。
        assert_eq!(pending_cycles(small, 0, 36, 3 * 3600, 1.0), 0);
        // 8時間: 2サイクル（貯蔵上限）。
        assert_eq!(pending_cycles(small, 0, 36, 8 * 3600, 1.0), 2);
        // 100時間でも貯蔵上限で止まる。
        assert_eq!(pending_cycles(small, 0, 36, 100 * 3600, 1.0), 2);
        // 加速オイル ×2: 実時間4時間で2サイクル。
        assert_eq!(pending_cycles(small, 0, 36, 4 * 3600, 2.0), 2);
        // 寿命が先に尽きる場合は cycles_left で止まる。
        assert_eq!(pending_cycles(small, 0, 1, 8 * 3600, 1.0), 1);
        // 未来のアンカーは0。
        assert_eq!(pending_cycles(small, 100, 36, 50, 1.0), 0);
    }

    #[test]
    fn streak_alive_and_advance() {
        // 最終claimが一昨日（gap=2 = 猶予1日+1）までは生きている。
        assert_eq!(streak_days_alive(5, Some(10), 12), 5);
        // gap=3 で切れる。
        assert_eq!(streak_days_alive(5, Some(10), 13), 0);
        // 記録なしは0。
        assert_eq!(streak_days_alive(0, Some(10), 10), 0);
        assert_eq!(streak_days_alive(5, None, 10), 0);
        // claim: 生きていれば+1、切れていれば1、今日済みは維持。
        assert_eq!(streak_days_after_claim(5, Some(10), 11), 6);
        assert_eq!(streak_days_after_claim(5, Some(10), 13), 1);
        assert_eq!(streak_days_after_claim(5, Some(11), 11), 5);
        // status: 未claim日は「今日claimした場合」の日数でボーナスを見る。
        let (days, rate) = streak_status(3, Some(10), 11);
        assert_eq!(days, 3);
        assert!((rate - 0.15).abs() < 1e-9); // effective 4日目 = +15%
        let (days, rate) = streak_status(0, None, 11);
        assert_eq!(days, 0);
        assert_eq!(rate, 0.0); // effective は最低1日目 = 0%
    }

    #[test]
    fn commission_slots_from_best_tier() {
        assert_eq!(commission_slots(&[]), 0);
        assert_eq!(commission_slots(&["small"]), 1);
        assert_eq!(commission_slots(&["small", "large"]), 2);
        assert_eq!(commission_slots(&["nope"]), 0);
    }

    #[test]
    fn roll_production_respects_rare_rate_zero() {
        let small = machine_tier("small").unwrap(); // rare_rate 0.0
        let mut rng = StdRng::seed_from_u64(3);
        for _ in 0..500 {
            let item = roll_production(small, &mut rng);
            assert!(item == "scrap" || item == "metal_piece");
        }
    }

    #[test]
    fn recipes_table_shape() {
        // Python 実測: 全26件・公開20件・隠し6件・入力に使えるIDは12種。
        assert_eq!(RECIPES.len(), 26);
        assert_eq!(public_recipes().len(), 20);
        assert_eq!(hidden_recipes().len(), 6);
        assert_eq!(craftable_item_ids().len(), 12);
    }

    #[test]
    fn find_recipe_is_unordered() {
        assert!(find_recipe("scrap", "metal_piece").is_some());
        assert!(find_recipe("metal_piece", "scrap").is_some());
        assert!(find_recipe("scrap", "scrap").is_some());
        // 隠しレシピも引ける。
        let hidden = find_recipe("mystery_crystal", "mystery_crystal").unwrap();
        assert!(hidden.hidden);
        assert!(find_recipe("scrap", "ago_core").is_none());
        assert_eq!(recipe_key("b", "a"), ("a", "b"));
    }

    #[test]
    fn outcome_weights_and_boost_cap() {
        let r = find_recipe("scrap", "scrap").unwrap();
        // Python 実測: 通常 [15,25,60]、×2.0 でレア行のみ [30,25,60]。
        assert_eq!(outcome_weights(r, 1.0), vec![15.0, 25.0, 60.0]);
        assert_eq!(outcome_weights(r, 2.0), vec![30.0, 25.0, 60.0]);
        // 倍率は乗算して上限3.0でキャップ。
        assert_eq!(combine_rare_boost(&[2.0, 1.5]), 3.0);
        assert_eq!(combine_rare_boost(&[2.0, 2.0]), 3.0);
        assert_eq!(combine_rare_boost(&[]), 1.0);
        assert_eq!(combine_rare_boost(&[1.5]), 1.5);
    }

    #[test]
    fn roll_outcome_within_table() {
        let r = find_recipe("metal_piece", "metal_piece").unwrap();
        let mut rng = StdRng::seed_from_u64(9);
        let mut seen = std::collections::BTreeSet::new();
        for _ in 0..2000 {
            let (item, count) = roll_outcome(r, &mut rng, 1.0);
            assert_eq!(count, 1);
            seen.insert(item);
        }
        // 重みのある3種がすべて出る。
        assert_eq!(seen.len(), 3);
        assert!(is_rare_outcome(r, "alloy_plate"));
        assert!(!is_rare_outcome(r, "circuit_piece"));
    }
}
