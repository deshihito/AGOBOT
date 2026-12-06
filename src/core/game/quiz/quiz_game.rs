//! クイズ大会の進行ロジック（Discord 非依存）。
//!
//! スコア: 正解で 100 点 ＋ 速度ボーナス（制限時間の残り割合 × 50 を切り捨て）
//! ＋ 連続正解ボーナス（連続正解数 × 10、上限 50）。不正解で連続はリセット。
//! 途中参加は、次の問題からそのまま回答に参加できる。

const BASE_POINTS: i64 = 100;

const SPEED_BONUS_MAX: i64 = 50;

const STREAK_BONUS_PER: i64 = 10;

const STREAK_BONUS_MAX: i64 = 50;

fn points_for(is_correct: bool, remaining_ratio: f64, streak_after: i64) -> i64 {
    if !is_correct {
        return 0;
    }
    let mut speed =
        (std::cmp::max(0.0, std::cmp::min(1.0, remaining_ratio)) * SPEED_BONUS_MAX as i64);
    let mut streak_bonus = std::cmp::min(
        STREAK_BONUS_MAX,
        std::cmp::max(0, streak_after - 1) * STREAK_BONUS_PER,
    );
    BASE_POINTS + speed + streak_bonus
}

// UNIMPLEMENTED: class QuizSession: field `questions` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/quiz/quiz_game.py:23:0)

fn main() {}
