//! 数字当て（1〜3から選ぶ賭けゲーム）の純粋ロジック。元: core/game/guess/cog.py
//!
//! 勝ちは賭け額の2.8倍、負けは賭け額の1.5倍を残高へ反映する。
//! 残高の読み書き（DB）と再試行つき更新は配線層の責務で、ここは計算のみ。
//! 倍率を掛けたあとの切り捨ては Python の `int()` と同じく 0 方向への切り捨て
//! （f64 の `as i64` 変換と一致）。

/// 勝利時の倍率。
pub const WIN_MULTIPLIER: f64 = 2.8;
/// 敗北時の倍率。
pub const LOSS_MULTIPLIER: f64 = 1.5;
/// 残高更新の再試行回数（DB反映は配線層。本定数は仕様の記録として置く）。
pub const UPDATE_ATTEMPTS: u32 = 3;

/// 勝敗と残高への増減を返す。勝ちは賭け額の2.8倍、負けは1.5倍。
///
/// Python版は `bet <= 0` と選択肢の範囲外で ValueError を送出する。
/// 文言は原文どおり。
pub fn resolve_guess(bet: i64, selected: i64, answer: i64) -> Result<(bool, i64), &'static str> {
    if bet <= 0 {
        return Err("bet must be positive");
    }
    if !(1..=3).contains(&selected) || !(1..=3).contains(&answer) {
        return Err("choice must be between 1 and 3");
    }
    let won = selected == answer;
    let multiplier = if won {
        WIN_MULTIPLIER
    } else {
        -LOSS_MULTIPLIER
    };
    Ok((won, (bet as f64 * multiplier) as i64))
}

/// 負けたときに引かれる額（resolve_guess の負けと同じ計算）。
pub fn max_loss(bet: i64) -> i64 {
    (bet as f64 * LOSS_MULTIPLIER) as i64
}

/// 負けても残高がマイナスにならない、最大の賭け額。
pub fn max_bet(balance: i64) -> i64 {
    if balance <= 0 {
        return 0;
    }
    let mut bet = (balance as f64 / LOSS_MULTIPLIER).floor() as i64;
    while max_loss(bet + 1) <= balance {
        bet += 1;
    }
    while bet > 0 && max_loss(bet) > balance {
        bet -= 1;
    }
    bet
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resolve_win_and_loss() {
        // Python原本の実行結果（オラクル）
        assert_eq!(resolve_guess(100, 1, 1), Ok((true, 280)));
        assert_eq!(resolve_guess(100, 1, 2), Ok((false, -150)));
        assert_eq!(resolve_guess(7, 3, 3), Ok((true, 19))); // 7*2.8=19.6 → 19
        assert_eq!(resolve_guess(7, 3, 1), Ok((false, -10))); // 7*-1.5=-10.5 → -10（0方向）
        assert_eq!(resolve_guess(1, 2, 2), Ok((true, 2)));
        assert_eq!(resolve_guess(3, 1, 2), Ok((false, -4))); // -4.5 → -4
        assert_eq!(resolve_guess(999, 2, 1), Ok((false, -1498))); // -1498.5 → -1498
    }

    #[test]
    fn resolve_errors() {
        assert_eq!(resolve_guess(0, 1, 1), Err("bet must be positive"));
        assert_eq!(resolve_guess(-5, 1, 1), Err("bet must be positive"));
        assert_eq!(
            resolve_guess(10, 4, 1),
            Err("choice must be between 1 and 3")
        );
        assert_eq!(
            resolve_guess(10, 1, 0),
            Err("choice must be between 1 and 3")
        );
    }

    #[test]
    fn max_loss_values() {
        assert_eq!(max_loss(1), 1);
        assert_eq!(max_loss(2), 3);
        assert_eq!(max_loss(3), 4);
        assert_eq!(max_loss(7), 10);
        assert_eq!(max_loss(100), 150);
        assert_eq!(max_loss(999), 1498);
    }

    #[test]
    fn max_bet_values() {
        // Python原本の実行結果（オラクル）
        let cases = [
            (0, 0),
            (-5, 0),
            (1, 1),
            (2, 1),
            (3, 2),
            (10, 7),
            (100, 67),
            (150, 100),
            (1000, 667),
        ];
        for (balance, want) in cases {
            assert_eq!(max_bet(balance), want, "balance={balance}");
            // 負けても残高がマイナスにならないことの確認
            if balance > 0 {
                assert!(max_loss(want) <= balance);
                assert!(max_loss(want + 1) > balance);
            }
        }
    }
}
