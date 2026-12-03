//! フラッシュ暗算の出題ロジック。
//! 元: core/game/flash/cog.py（FlashMentalArithmetic.play の計算部）
//!
//! Discord 配線（モーダル・表示・回答待ち・記録保存）は対象外。
//! ここでは入力の解釈と検証、出題する数字列の生成、正誤判定だけを移植する。

use rand::Rng;

/// 数字の個数の範囲（モーダルの案内どおり）。
pub const MIN_COUNT: i64 = 1;
pub const MAX_COUNT: i64 = 20;
/// 桁数の範囲。
pub const MIN_DIGITS: i64 = 1;
pub const MAX_DIGITS: i64 = 6;
/// 表示間隔の下限（秒）。これ未満は 1.0 に切り上げる。
pub const MIN_INTERVAL: f64 = 1.0;
/// 回答の制限時間（秒）。
pub const ANSWER_TIMEOUT_SECONDS: f64 = 30.0;
/// 出題開始までの待ち時間（秒）。
pub const START_DELAY_SECONDS: f64 = 2.0;

/// モーダル入力の解釈結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlashParams {
    pub count: i64,
    pub interval: f64,
    pub digits: i64,
}

/// モーダルの文字列入力を解釈する。数値化できなければ None
/// （Python 版は ValueError で「半角の数字で入力してください。」を返す）。
pub fn parse_params(count: &str, interval: &str, digits: &str) -> Option<FlashParams> {
    Some(FlashParams {
        count: count.trim().parse::<i64>().ok()?,
        interval: parse_python_float(interval.trim())?,
        digits: digits.trim().parse::<i64>().ok()?,
    })
}

/// Python の float() に近い解釈（"1e2" や "inf" も float() は受け付ける）。
fn parse_python_float(text: &str) -> Option<f64> {
    match text.to_ascii_lowercase().as_str() {
        "inf" | "+inf" | "infinity" | "+infinity" => return Some(f64::INFINITY),
        "-inf" | "-infinity" => return Some(f64::NEG_INFINITY),
        "nan" => return Some(f64::NAN),
        _ => {}
    }
    text.parse::<f64>().ok()
}

/// パラメータの検証（play の冒頭）。
/// 間隔は検証前に MIN_INTERVAL へ切り上げられる（Python 版の順序どおり）。
/// 戻り値は (切り上げ後のパラメータ, 有効か)。
pub fn validate(params: FlashParams) -> (FlashParams, bool) {
    let mut p = params;
    if p.interval < MIN_INTERVAL {
        p.interval = MIN_INTERVAL;
    }
    let valid = !(p.count < MIN_COUNT
        || p.digits < MIN_DIGITS
        || p.count > MAX_COUNT
        || p.digits > MAX_DIGITS);
    (p, valid)
}

/// 検証エラーの文面。
pub const INVALID_PARAMS_MESSAGE: &str =
    "引数の値が不正です。個数は1〜20、桁数は1〜6で指定してください。";
/// 入力解釈エラーの文面。
pub const PARSE_ERROR_MESSAGE: &str = "半角の数字で入力してください。";

/// digits 桁の数の範囲 [最小, 最大]（Python 版の min_val と min_val+val_range-1）。
pub fn value_range(digits: i64) -> (i64, i64) {
    let min_val = 10i64.pow((digits - 1) as u32);
    let max_val = 10i64.pow(digits as u32) - 1;
    (min_val, max_val)
}

/// 出題する数字列とその合計を生成する。
pub fn generate<R: Rng>(params: &FlashParams, rng: &mut R) -> (Vec<i64>, i64) {
    let (min_val, max_val) = value_range(params.digits);
    let numbers: Vec<i64> = (0..params.count)
        .map(|_| rng.gen_range(min_val..=max_val))
        .collect();
    let total: i64 = numbers.iter().sum();
    (numbers, total)
}

/// 回答チェック（check）: チャットに送られた数字文字列かどうか。
/// Python 版は str.isdigit() で判定する（全角数字も True になる）。
pub fn is_answer_text(content: &str) -> bool {
    !content.is_empty() && content.chars().all(|c| c.is_numeric())
}

/// 回答の正誤。Python 版は int(content) と合計を比べる。
/// Python の int() は全角数字も受け付けるため、半角・全角の数字列を解釈する。
/// それ以外の isdigit 文字（例: 上付き数字）は Python 版では ValueError に
/// なるため、ここでは None（判定不能）として区別する。
pub fn judge_answer(content: &str, total: i64) -> Option<bool> {
    let mut value: i64 = 0;
    let mut any = false;
    for c in content.chars() {
        let digit = match c {
            '0'..='9' => c as i64 - '0' as i64,
            '０'..='９' => c as i64 - '０' as i64,
            _ => return None,
        };
        value = value.checked_mul(10)?.checked_add(digit)?;
        any = true;
    }
    if !any {
        return None;
    }
    Some(value == total)
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn parse_and_validate() {
        let p = parse_params("5", "1.0", "1").unwrap();
        assert_eq!(
            p,
            FlashParams {
                count: 5,
                interval: 1.0,
                digits: 1
            }
        );
        let (p, valid) = validate(p);
        assert!(valid);
        assert_eq!(p.interval, 1.0);
        // 数値化できない入力は None
        assert_eq!(parse_params("５", "1.0", "1"), None);
        assert_eq!(parse_params("5", "abc", "1"), None);
        assert_eq!(parse_params("5", "1.0", "1.5"), None);
        // 間隔 0.5 は 1.0 に切り上げられたうえで有効
        let (p, valid) = validate(parse_params("5", "0.5", "1").unwrap());
        assert!(valid);
        assert_eq!(p.interval, 1.0);
        // 範囲外は無効
        for (c, d) in [(0, 1), (21, 1), (5, 0), (5, 7)] {
            let (_, valid) = validate(FlashParams {
                count: c,
                interval: 1.0,
                digits: d,
            });
            assert!(!valid, "count={c} digits={d}");
        }
        let (_, valid) = validate(FlashParams {
            count: 20,
            interval: 2.0,
            digits: 6,
        });
        assert!(valid);
    }

    #[test]
    fn value_range_oracle() {
        // Python 実測: digits ごとの [min, max]
        assert_eq!(value_range(1), (1, 9));
        assert_eq!(value_range(2), (10, 99));
        assert_eq!(value_range(3), (100, 999));
        assert_eq!(value_range(4), (1000, 9999));
        assert_eq!(value_range(5), (10000, 99999));
        assert_eq!(value_range(6), (100000, 999999));
    }

    #[test]
    fn generate_within_range_and_sum() {
        let mut rng = StdRng::seed_from_u64(9);
        let params = FlashParams {
            count: 20,
            interval: 1.0,
            digits: 3,
        };
        let (numbers, total) = generate(&params, &mut rng);
        assert_eq!(numbers.len(), 20);
        assert!(numbers.iter().all(|n| (100..=999).contains(n)));
        assert_eq!(total, numbers.iter().sum::<i64>());
    }

    #[test]
    fn answer_judgement() {
        assert!(is_answer_text("123"));
        assert!(is_answer_text("１２３")); // Python の isdigit は全角も True
        assert!(!is_answer_text("12a"));
        assert!(!is_answer_text(""));
        assert_eq!(judge_answer("123", 123), Some(true));
        assert_eq!(judge_answer("124", 123), Some(false));
        assert_eq!(judge_answer("１２３", 123), Some(true)); // Python の int() は全角も受ける
        assert_eq!(judge_answer("", 0), None);
    }
}
