//! システム＆Bot総合ステータスの表示整形（純粋ロジック部分）。
//! 元: core/support/allstats/cog.py の _limit_field_value /
//! _get_py_file_tree / Cog 一覧の切り詰め / 稼働時間の整形
//!
//! 対象外: psutil・subprocess・platform からの実測値取得と Embed 構築
//! （all_stats コマンド本体の配線）。許可リスト ALLOWED_USER_IDS は
//! terminal 側が正。

pub const FIELD_VALUE_LIMIT: usize = 1024;

/// Embed フィールド値が上限文字数に収まるよう切り詰める。
pub fn limit_field_value(value: &str, limit: usize) -> String {
    if value.chars().count() <= limit {
        return value.to_string();
    }
    let keep = limit.saturating_sub(1);
    format!("{}…", value.chars().take(keep).collect::<String>())
}

/// ファイルツリーのノード（_get_py_file_tree の入力モデル）。
#[derive(Debug, Clone, PartialEq, Default)]
pub struct TreeEntry {
    pub name: String,
    pub is_dir: bool,
    pub children: Vec<TreeEntry>,
}

const IGNORE_DIRS: [&str; 6] = [
    ".git",
    ".venv",
    "venv",
    "__pycache__",
    ".pytest_cache",
    "env",
];

fn is_py_file(name: &str) -> bool {
    // Path(name).suffix == ".py"
    match name.rfind('.') {
        Some(pos) => pos > 0 && &name[pos..] == ".py",
        None => false,
    }
}

fn has_py_descendant(entry: &TreeEntry) -> bool {
    if !entry.is_dir {
        return is_py_file(&entry.name);
    }
    entry.children.iter().any(has_py_descendant)
}

fn build_tree(entries: &[TreeEntry], prefix: &str, lines: &mut Vec<String>) {
    let mut visible: Vec<&TreeEntry> = entries
        .iter()
        .filter(|e| !IGNORE_DIRS.contains(&e.name.as_str()) && !e.name.starts_with('.'))
        .collect();
    // sorted(key=(not is_dir, name)): ディレクトリが先、名前順
    visible.sort_by(|a, b| (!a.is_dir, a.name.as_str()).cmp(&(!b.is_dir, b.name.as_str())));
    let filtered: Vec<&TreeEntry> = visible
        .into_iter()
        .filter(|e| {
            if e.is_dir {
                has_py_descendant(e)
            } else {
                is_py_file(&e.name)
            }
        })
        .collect();
    let count = filtered.len();
    for (idx, entry) in filtered.iter().enumerate() {
        let is_last = idx == count - 1;
        let connector = if is_last { "└── " } else { "├── " };
        if entry.is_dir {
            lines.push(format!("{prefix}{connector}{}/", entry.name));
            let new_prefix = format!("{prefix}{}", if is_last { "    " } else { "│   " });
            build_tree(&entry.children, &new_prefix, lines);
        } else {
            lines.push(format!("{prefix}{connector}{}", entry.name));
        }
    }
}

/// プロジェクトの .py ファイル構成ツリー（コードブロック付き）。
pub fn py_file_tree(root_entries: &[TreeEntry]) -> String {
    let mut lines = Vec::new();
    build_tree(root_entries, "", &mut lines);
    let mut tree_text = lines.join("\n");
    if tree_text.chars().count() > 950 {
        tree_text = format!(
            "{}\n... (省略されました)",
            tree_text.chars().take(900).collect::<String>()
        );
    }
    if !tree_text.is_empty() {
        format!("```\n{tree_text}\n```")
    } else {
        "`.py` ファイルが見つかりません".to_string()
    }
}

/// Cog 一覧入りのフィールド値。入りきらない場合は収まる分だけ並べて
/// 残りを件数で示し、それも無理なら末尾を省略する。
pub fn cog_list_value(scale_head: &str, cog_names: &[String]) -> String {
    let loaded = if cog_names.is_empty() {
        "なし".to_string()
    } else {
        cog_names
            .iter()
            .map(|c| format!("`{c}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let scale_value = format!("{scale_head}{loaded}");
    if scale_value.chars().count() > FIELD_VALUE_LIMIT && !cog_names.is_empty() {
        let mut shown: Vec<&String> = Vec::new();
        let mut best: Option<String> = None;
        for name in cog_names {
            shown.push(name);
            let remaining = cog_names.len() - shown.len();
            let suffix = if remaining > 0 {
                format!(" …他{remaining}件")
            } else {
                String::new()
            };
            let candidate = format!(
                "{}{}{}",
                scale_head,
                shown
                    .iter()
                    .map(|n| format!("`{n}`"))
                    .collect::<Vec<_>>()
                    .join(", "),
                suffix
            );
            if candidate.chars().count() > FIELD_VALUE_LIMIT {
                break;
            }
            best = Some(candidate);
        }
        return best.unwrap_or_else(|| limit_field_value(&scale_value, FIELD_VALUE_LIMIT));
    }
    scale_value
}

/// 稼働時間の表示（all_stats の uptime 整形）。
pub fn format_uptime(total_seconds: i64) -> String {
    let (hours, remainder) = (total_seconds / 3600, total_seconds % 3600);
    let (minutes, seconds) = (remainder / 60, remainder % 60);
    let (days, hours) = (hours / 24, hours % 24);
    format!("{days}日 {hours}時間 {minutes}分 {seconds}秒")
}

// ---------------------------------------------------------------------
// テスト（期待値は Python 原本を AST 抽出して実行したオラクル）
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limit_cases() {
        // オラクル: 長さ [5, 1024, 1025, 2000] の文字列は全て1024以下になる
        for len in [5usize, 1024, 1025, 2000] {
            let value = "あ".repeat(len);
            let out = limit_field_value(&value, FIELD_VALUE_LIMIT);
            assert!(out.chars().count() <= 1024);
            if len <= 1024 {
                assert_eq!(out, value);
            } else {
                assert!(out.ends_with('…'));
                assert_eq!(out.chars().count(), 1024);
            }
        }
    }

    #[test]
    fn tree_cases() {
        let file = |name: &str| TreeEntry {
            name: name.into(),
            is_dir: false,
            children: vec![],
        };
        let root = vec![
            TreeEntry {
                name: "core".into(),
                is_dir: true,
                children: vec![file("a.py"), file("b.txt")],
            },
            TreeEntry {
                name: "empty".into(),
                is_dir: true,
                children: vec![file("c.txt")],
            },
            file("main.py"),
            file("README.md"),
            TreeEntry {
                name: ".git".into(),
                is_dir: true,
                children: vec![file("x.py")],
            },
        ];
        assert_eq!(
            py_file_tree(&root),
            "```\n├── core/\n│   └── a.py\n└── main.py\n```"
        );
        assert_eq!(py_file_tree(&[]), "`.py` ファイルが見つかりません");
        assert_eq!(
            py_file_tree(&[file("a.txt")]),
            "`.py` ファイルが見つかりません"
        );
    }

    #[test]
    fn cog_list_cases() {
        assert_eq!(cog_list_value("HEAD:", &[]), "HEAD:なし");
        let names = vec!["Alpha".to_string(), "Beta".to_string()];
        assert_eq!(cog_list_value("HEAD:", &names), "HEAD:`Alpha`, `Beta`");
        // 長い一覧は収まる分＋残り件数
        let names: Vec<String> = (0..100).map(|i| format!("CogNumber{i:03}")).collect();
        let value = cog_list_value("**読み込み済Cog (100件):** ", &names);
        assert!(value.chars().count() <= FIELD_VALUE_LIMIT);
        assert!(value.contains("件"));
    }

    #[test]
    fn uptime_cases() {
        assert_eq!(format_uptime(0), "0日 0時間 0分 0秒");
        assert_eq!(format_uptime(90061), "1日 1時間 1分 1秒");
        assert_eq!(format_uptime(3599), "0日 0時間 59分 59秒");
    }
}
