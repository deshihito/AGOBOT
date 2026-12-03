//! ログ表示コマンド（!logs）のフィルタと整形。
//! 元: core/support/log_viewer/cog.py
//!
//! ログバッファの保持と送信は対象外。重要度フィルタ・末尾抽出・
//! エスケープ・本文/ファイルの振り分けと文面だけを移植する。
//! 許可ユーザー一覧の正は terminal 側（原本もそこから import する）。

use crate::logic::support::emojis::FAILED;
use crate::logic::support::terminal::is_allowed_user;

/// 有効なログレベル（原本 VALID_LEVELS）。
pub const VALID_LEVELS: [&str; 5] = ["DEBUG", "INFO", "WARNING", "ERROR", "CRITICAL"];

/// 既定の表示行数（原本の line_count 既定値）。
pub const DEFAULT_LINE_COUNT: i64 = 30;
/// 本文として送れる上限（Discord のメッセージ上限、原本の `<= 2000`）。
pub const INLINE_LIMIT: usize = 2000;

/// ログ表示が許可されたユーザーか（Python 版 is_log_allowed）。
pub fn is_log_allowed(user_id: u64) -> bool {
    is_allowed_user(user_id)
}

/// logs コマンドの出力計画。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LogPlan {
    /// そのまま送る単文メッセージ（エラー・該当なし）。
    Message(String),
    /// 本文（コードブロック）＋全ログファイル添付。
    Inline {
        content: String,
        all_filename: String,
        all_text: String,
    },
    /// 長すぎるため全ログファイルのみ添付。
    AllFileOnly {
        message: String,
        all_filename: String,
        all_text: String,
    },
    /// 指定分と全ログの両ファイルを添付。
    BothFiles {
        message: String,
        all_filename: String,
        all_text: String,
        requested_filename: String,
        requested_text: String,
    },
}

/// Python 版 logs コマンドの整形部。
/// lines は保持ログ全行、timestamp はファイル名用の "%Y%m%d_%H%M%S"。
/// 判定順は原本どおり: 空 → 行数 → 重要度の検証 → フィルタ → 整形。
pub fn plan_log_view(
    lines: &[String],
    line_count: i64,
    level: Option<&str>,
    timestamp: &str,
) -> LogPlan {
    if lines.is_empty() {
        return LogPlan::Message("📭 現在、取得できるログはありません。".to_string());
    }
    if line_count <= 0 {
        return LogPlan::Message(format!("{FAILED} 行数は 1 以上で指定してください。"));
    }
    let mut filter_level: Option<String> = None;
    let filtered: Vec<&String> = match level {
        Some(raw) if !raw.is_empty() => {
            let upper = raw.to_uppercase();
            if !VALID_LEVELS.contains(&upper.as_str()) {
                return LogPlan::Message(format!(
                    "{FAILED} 無効な重要度です: `{raw}`\n使用可能な重要度: `DEBUG`, `INFO`, `WARNING`, `ERROR`, `CRITICAL`"
                ));
            }
            let tag = format!("[{upper}]");
            filter_level = Some(upper);
            lines.iter().filter(|line| line.contains(&tag)).collect()
        }
        _ => lines.iter().collect(),
    };
    if filtered.is_empty() {
        return LogPlan::Message(format!(
            "📭 重要度 `{}` のログは見つかりませんでした。",
            filter_level.as_deref().unwrap_or_default()
        ));
    }
    let take = (line_count as usize).min(filtered.len());
    let requested: Vec<&String> = filtered[filtered.len() - take..].to_vec();
    let requested_text = requested
        .iter()
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let all_text = filtered
        .iter()
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let prefix = filter_level
        .as_ref()
        .map(|l| format!("{l}_"))
        .unwrap_or_default();
    let all_filename = format!("{prefix}all_logs_{timestamp}.txt");
    let level_info = filter_level
        .as_ref()
        .map(|l| format!(" (重要度: {l})"))
        .unwrap_or_default();
    // コードブロックを壊しにくいようにエスケープ（``` → 全角）。
    let safe_requested_text = requested_text.replace("```", "｀｀｀");
    let content = format!(
        "📜 ログ{level_info}（最新 {} 件 / 保持 {} 件）\n```log\n{safe_requested_text}\n```",
        requested.len(),
        filtered.len()
    );
    if content.chars().count() <= INLINE_LIMIT {
        return LogPlan::Inline {
            content,
            all_filename,
            all_text,
        };
    }
    if requested_text == all_text {
        return LogPlan::AllFileOnly {
            message: format!(
                "📜 ログが長いため、全ログファイルを添付します。{level_info}（保持 {} 件）",
                filtered.len()
            ),
            all_filename,
            all_text,
        };
    }
    LogPlan::BothFiles {
        message: format!(
            "📜 ログが長いため、指定分と全ログをファイルで添付します。\n{level_info}（指定 {} 件 / 保持 {} 件）",
            requested.len(),
            filtered.len()
        ),
        all_filename,
        all_text,
        requested_filename: format!("{prefix}requested_logs_{timestamp}.txt"),
        requested_text,
    }
}

/// logs コマンドのエラーハンドラ文面（Python 版 logs_error）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogCommandError {
    CheckFailure,
    BadArgument,
    Other,
}

pub fn error_message(kind: LogCommandError) -> String {
    match kind {
        LogCommandError::CheckFailure => {
            format!("{FAILED} このコマンドは許可されたユーザーのみ使用できます。")
        }
        LogCommandError::BadArgument => {
            format!("{FAILED} 行数は数字で指定してください。例: `!logs 50 ERROR`")
        }
        LogCommandError::Other => format!("{FAILED} ログ取得中にエラーが発生しました。"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines() -> Vec<String> {
        vec![
            "[INFO] 起動した".to_string(),
            "[ERROR] 失敗した".to_string(),
            "[INFO] 続行".to_string(),
        ]
    }

    #[test]
    fn empty_buffer_message() {
        assert_eq!(
            plan_log_view(&[], 30, None, "20261204_000000"),
            LogPlan::Message("📭 現在、取得できるログはありません。".to_string())
        );
    }

    #[test]
    fn invalid_line_count_and_level() {
        assert_eq!(
            plan_log_view(&lines(), 0, None, "t"),
            LogPlan::Message(format!("{FAILED} 行数は 1 以上で指定してください。"))
        );
        match plan_log_view(&lines(), 30, Some("warn"), "t") {
            LogPlan::Message(m) => {
                assert!(m.contains("無効な重要度です: `warn`"));
                assert!(m.contains("`DEBUG`, `INFO`, `WARNING`, `ERROR`, `CRITICAL`"));
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn level_filter_is_case_insensitive_and_tag_based() {
        match plan_log_view(&lines(), 30, Some("error"), "20261204_010203") {
            LogPlan::Inline {
                content,
                all_filename,
                all_text,
            } => {
                assert!(content.contains("📜 ログ (重要度: ERROR)（最新 1 件 / 保持 1 件）"));
                assert!(content.contains("[ERROR] 失敗した"));
                assert!(!content.contains("起動した"));
                assert_eq!(all_filename, "ERROR_all_logs_20261204_010203.txt");
                assert_eq!(all_text, "[ERROR] 失敗した");
            }
            other => panic!("{other:?}"),
        }
        // 該当なし。
        assert_eq!(
            plan_log_view(&lines(), 30, Some("DEBUG"), "t"),
            LogPlan::Message("📭 重要度 `DEBUG` のログは見つかりませんでした。".to_string())
        );
    }

    #[test]
    fn tail_and_escape() {
        let mut ls = lines();
        ls.push("``` 危険なフェンス".to_string());
        match plan_log_view(&ls, 2, None, "t") {
            LogPlan::Inline {
                content,
                all_filename,
                ..
            } => {
                assert!(content.contains("（最新 2 件 / 保持 4 件）"));
                assert!(content.contains("｀｀｀ 危険なフェンス"));
                assert!(!content.contains("``` 危険"));
                assert_eq!(all_filename, "all_logs_t.txt");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn long_output_goes_to_files() {
        let big: Vec<String> = (0..100)
            .map(|i| format!("[INFO] {}{i}", "x".repeat(900)))
            .collect();
        // 全行が対象で本文に入りきらない → 全ファイルのみ。
        match plan_log_view(&big, 100, None, "t") {
            LogPlan::AllFileOnly { message, .. } => {
                assert!(message.contains("全ログファイルを添付します。（保持 100 件）"));
            }
            other => panic!("{other:?}"),
        }
        // 指定分だけなら両ファイル。
        match plan_log_view(&big, 3, None, "t") {
            LogPlan::BothFiles {
                message,
                requested_filename,
                ..
            } => {
                assert!(message.contains("指定分と全ログをファイルで添付します。"));
                assert!(message.contains("（指定 3 件 / 保持 100 件）"));
                assert_eq!(requested_filename, "requested_logs_t.txt");
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn allowed_and_error_messages() {
        assert!(is_log_allowed(1000302102473613373));
        assert!(!is_log_allowed(1));
        assert!(error_message(LogCommandError::CheckFailure)
            .contains("許可されたユーザーのみ使用できます"));
        assert!(error_message(LogCommandError::BadArgument).contains("!logs 50 ERROR"));
        assert!(error_message(LogCommandError::Other).contains("ログ取得中にエラーが発生しました"));
        assert_eq!(DEFAULT_LINE_COUNT, 30);
    }
}
