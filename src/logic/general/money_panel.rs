//! マネーパネルのデイリーボーナスとスターターの金額・判定。
//! 元: core/general/money_panel/daily_bonus.py
//!     core/general/money_panel/starter.py
//!
//! 受け取り状態の保存（各 Store の JSON 入出力）と、コイン・アイテムの
//! 実付与は対象外。ここに置くのは金額定数と、日次受け取り可否・
//! 宝箱抽選・導線表示の判定だけ。

use rand::Rng;

// ---------------------------------------------------------------------------
// デイリーボーナス（daily_bonus.py）
// ---------------------------------------------------------------------------

/// デイリーボーナスの額（AGO）。
pub const DAILY_BONUS_COINS: i64 = 300;

/// 宝箱が付く確率。
pub const BOX_CHANCE: f64 = 0.20;

/// 宝箱が付いたときのアイテムID。
pub const BOX_ITEM_ID: &str = "treasure_box";

/// デイリーボーナスの transaction_history 理由コード。
pub const DAILY_BONUS_HISTORY_REASON: &str = "daily_bonus";

/// 今日（JST日付キー）分を受け取り済みか。
/// last_claimed_day は保存済みの最終受け取り日（"YYYY-MM-DD"）。
pub fn daily_claimed_today(last_claimed_day: Option<&str>, today: &str) -> bool {
    last_claimed_day == Some(today)
}

/// デイリーボーナスの宝箱抽選（当たれば宝箱が1個付く）。
pub fn roll_daily_box<R: Rng>(rng: &mut R) -> bool {
    rng.gen::<f64>() < BOX_CHANCE
}

// ---------------------------------------------------------------------------
// スターター（starter.py）
// ---------------------------------------------------------------------------

/// スターターのコイン量。
pub const STARTER_COINS: i64 = 3000;

/// スターターのスクラップ個数とアイテムID。
pub const STARTER_SCRAPS: i64 = 3;
pub const STARTER_SCRAP_ITEM: &str = "scrap";

/// 残高がこの額未満のユーザーにだけ、概要へ短い導線を1行出す。
pub const GUIDE_BALANCE_THRESHOLD: i64 = 1000;

/// スターター導線を出す残高かどうか。
pub fn guide_shows_for_balance(balance: i64) -> bool {
    balance < GUIDE_BALANCE_THRESHOLD
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn daily_claimed_compares_day_key() {
        assert!(daily_claimed_today(Some("2026-12-04"), "2026-12-04"));
        assert!(!daily_claimed_today(Some("2026-12-03"), "2026-12-04"));
        assert!(!daily_claimed_today(None, "2026-12-04"));
    }

    #[test]
    fn starter_amounts() {
        // スターター一式: 3000 AGO + スクラップ3個。
        assert_eq!(STARTER_COINS, 3000);
        assert_eq!(STARTER_SCRAPS, 3);
        assert_eq!(STARTER_SCRAP_ITEM, "scrap");
        assert_eq!(DAILY_BONUS_COINS, 300);
        assert_eq!(BOX_ITEM_ID, "treasure_box");
    }

    #[test]
    fn guide_threshold_is_strictly_below() {
        assert!(guide_shows_for_balance(0));
        assert!(guide_shows_for_balance(999));
        assert!(!guide_shows_for_balance(1000));
        assert!(!guide_shows_for_balance(5000));
    }

    #[test]
    fn daily_box_roll_eventually_hits_and_misses() {
        let mut rng = StdRng::seed_from_u64(42);
        let mut hits = 0;
        for _ in 0..1000 {
            if roll_daily_box(&mut rng) {
                hits += 1;
            }
        }
        // 確率0.20前後（乱数列は Python と一致しないため分布のみ確認）。
        assert!((100..=300).contains(&hits), "hits {hits}");
    }
}
