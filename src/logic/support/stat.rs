//! インストール済みライブラリ一覧コマンド（Bot の持ち主専用）の整形。
//! 元: core/support/stat/cog.py（check_api）
//!
//! バージョン取得・パッケージ列挙・送信は対象外。許可判定と、
//! 本文／添付ファイルの振り分け・文面だけを移植する。

use crate::logic::support::terminal::is_allowed_user;

/// 本文に一覧を収める上限（Python 版の `len(base) + len(list) < 1900`）。
pub const INLINE_LIMIT: usize = 1900;
/// 添付ファイル名。
pub const PACKAGES_FILENAME: &str = "packages.txt";
/// ファイル添付時の案内文。
pub const FILE_NOTICE: &str = "詳細なパッケージ一覧は添付ファイルを確認してください。";

/// check_api の出力計画。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CheckApiOutput {
    /// 本文のみで送る（コードブロック）。
    Inline(String),
    /// 本文＋パッケージ一覧ファイルで送る。
    WithFile {
        message: String,
        file_content: String,
    },
}

/// Python 版 check_api の整形: パッケージは "名前==バージョン" を
/// ソートして改行でつなぎ、base と合わせて INLINE_LIMIT 未満なら本文、
/// そうでなければファイル添付にする。長さは文字数で数える。
pub fn build_check_api(
    python_version: &str,
    discord_version: &str,
    packages: &[String],
) -> CheckApiOutput {
    let base_message =
        format!("Python Version: {python_version}\ndiscord.py Version: {discord_version}\n\n");
    let mut sorted: Vec<&String> = packages.iter().collect();
    sorted.sort();
    let package_list = sorted
        .iter()
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let total = base_message.chars().count() + package_list.chars().count();
    if total < INLINE_LIMIT {
        CheckApiOutput::Inline(format!("```\n{base_message}{package_list}\n```"))
    } else {
        CheckApiOutput::WithFile {
            message: format!("```\n{base_message}{FILE_NOTICE}\n```"),
            file_content: package_list,
        }
    }
}

/// 実行許可（原本は ALLOWED_USER_IDS に含まれないと無言で戻る）。
pub fn is_check_api_allowed(user_id: u64) -> bool {
    is_allowed_user(user_id)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inline_when_short() {
        let packages = vec![
            "discord.py==2.7.1".to_string(),
            "aiohttp==3.9.0".to_string(),
        ];
        match build_check_api("3.12.3", "2.7.1", &packages) {
            CheckApiOutput::Inline(text) => {
                // ソート済み（aiohttp が先）でコードブロックに包まれる。
                assert_eq!(
                    text,
                    "```\nPython Version: 3.12.3\ndiscord.py Version: 2.7.1\n\naiohttp==3.9.0\ndiscord.py==2.7.1\n```"
                );
            }
            other => panic!("expected Inline, got {other:?}"),
        }
    }

    #[test]
    fn file_when_long() {
        let packages: Vec<String> = (0..200).map(|i| format!("package-{i:03}==1.0.0")).collect();
        match build_check_api("3.12.3", "Unknown", &packages) {
            CheckApiOutput::WithFile {
                message,
                file_content,
            } => {
                assert!(message.contains("詳細なパッケージ一覧は添付ファイルを確認してください。"));
                assert!(message.contains("discord.py Version: Unknown"));
                assert_eq!(file_content.lines().count(), 200);
                assert_eq!(PACKAGES_FILENAME, "packages.txt");
            }
            other => panic!("expected WithFile, got {other:?}"),
        }
    }

    #[test]
    fn threshold_boundary() {
        // base の長さ + 一覧の長さが 1900 未満なら本文、以上ならファイル。
        // base = "Python Version: 3\ndiscord.py Version: 2\n\n" は 41 文字。
        let filler = "a".repeat(1900 - 41 - 1);
        match build_check_api("3", "2", &[filler]) {
            CheckApiOutput::Inline(_) => {}
            other => panic!("expected Inline, got {other:?}"),
        }
        let filler = "a".repeat(1900 - 41);
        match build_check_api("3", "2", &[filler]) {
            CheckApiOutput::WithFile { .. } => {}
            other => panic!("expected WithFile, got {other:?}"),
        }
    }

    #[test]
    fn allowed_users_match_terminal() {
        assert!(is_check_api_allowed(1320705325686587408));
        assert!(!is_check_api_allowed(42));
    }
}
