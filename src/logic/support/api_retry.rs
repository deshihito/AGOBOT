//! SQL 実行前に失敗したことが分かっている API 応答だけをリトライする。
//! 元: core/support/api_retry.py
//!
//! HTTP 実行そのものは対象外。ここでは「リトライ可否の判定」と
//! 「遅延列に沿った再試行の制御」だけを移植する（sleep は注入式）。

use std::collections::HashSet;

/// 一過性（SQL 未実行が保証される）エラーコード（原本 TRANSIENT_CODES）。
pub fn transient_codes() -> HashSet<&'static str> {
    ["API_UNAVAILABLE"].into_iter().collect()
}

/// 既定の遅延列（秒、原本 DEFAULT_DELAYS）。
pub const DEFAULT_DELAYS: [f64; 3] = [0.5, 1.0, 2.0];

/// エラーコードが一過性かどうか（Python 版 is_transient_error）。
/// コードを持たないエラーは一過性ではない。
pub fn is_transient_code(code: Option<&str>) -> bool {
    matches!(code, Some("API_UNAVAILABLE"))
}

/// attempt 回目の失敗後に使う遅延（秒）。遅延列を使い切ったら None。
pub fn retry_delay(attempt: usize, delays: &[f64]) -> Option<f64> {
    delays.get(attempt).copied()
}

/// API エラーがコードを公開するためのトレイト。
pub trait HasErrorCode {
    fn error_code(&self) -> Option<&str>;
}

/// Python 版 run_with_retry: 一過性エラーのときだけ、遅延列の長さまで
/// 再試行する。それ以外のエラーと最終試行の失敗はそのまま送出する。
/// sleep は注入式（テストでは記録だけ行う）。
pub fn run_with_retry<T, E: HasErrorCode>(
    mut operation: impl FnMut() -> Result<T, E>,
    delays: &[f64],
    mut sleep: impl FnMut(f64),
) -> Result<T, E> {
    let mut attempt = 0usize;
    loop {
        match operation() {
            Ok(value) => return Ok(value),
            Err(exc) => {
                if !is_transient_code(exc.error_code()) || attempt == delays.len() {
                    return Err(exc);
                }
                sleep(delays[attempt]);
                attempt += 1;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct FakeErr(Option<&'static str>);
    impl HasErrorCode for FakeErr {
        fn error_code(&self) -> Option<&str> {
            self.0
        }
    }

    #[test]
    fn transient_only_api_unavailable() {
        // オラクル: API_UNAVAILABLE→True / OTHER→False / コード無し→False
        assert!(is_transient_code(Some("API_UNAVAILABLE")));
        assert!(!is_transient_code(Some("OTHER")));
        assert!(!is_transient_code(None));
        assert!(transient_codes().contains("API_UNAVAILABLE"));
    }

    #[test]
    fn delays_match_python() {
        assert_eq!(DEFAULT_DELAYS, [0.5, 1.0, 2.0]);
        assert_eq!(retry_delay(0, &DEFAULT_DELAYS), Some(0.5));
        assert_eq!(retry_delay(2, &DEFAULT_DELAYS), Some(2.0));
        assert_eq!(retry_delay(3, &DEFAULT_DELAYS), None);
    }

    #[test]
    fn retries_transient_until_success() {
        let mut calls = 0;
        let mut slept = Vec::new();
        let result = run_with_retry(
            || {
                calls += 1;
                if calls < 3 {
                    Err(FakeErr(Some("API_UNAVAILABLE")))
                } else {
                    Ok(42)
                }
            },
            &DEFAULT_DELAYS,
            |d| slept.push(d),
        );
        assert_eq!(result.ok(), Some(42));
        assert_eq!(calls, 3);
        assert_eq!(slept, vec![0.5, 1.0]);
    }

    #[test]
    fn non_transient_raises_immediately() {
        let mut calls = 0;
        let result: Result<(), FakeErr> = run_with_retry(
            || {
                calls += 1;
                Err(FakeErr(Some("OTHER")))
            },
            &DEFAULT_DELAYS,
            |_| panic!("sleep しない"),
        );
        assert!(result.is_err());
        assert_eq!(calls, 1);
    }

    #[test]
    fn exhausts_delays_then_raises() {
        let mut calls = 0;
        let mut slept = Vec::new();
        let result: Result<(), FakeErr> = run_with_retry(
            || {
                calls += 1;
                Err(FakeErr(Some("API_UNAVAILABLE")))
            },
            &DEFAULT_DELAYS,
            |d| slept.push(d),
        );
        assert!(result.is_err());
        // 初回 + 遅延3回分 = 4回試行し、sleep は3回。
        assert_eq!(calls, 4);
        assert_eq!(slept, vec![0.5, 1.0, 2.0]);
    }
}
