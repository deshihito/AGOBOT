//! 擬似ターミナル（対話実行）のコマンド組み立てとサーバー一覧整形。
//! 元: core/support/terminal/cog.py
//!
//! 対象外: pty / サブプロセスの実行、スレッド作成、メッセージ送受信
//! （Discord・OS 配線）。ここでは実行コマンドの組み立て、スレッド名、
//! 出力の切り詰め、cancel 判定、サーバー一覧メッセージの分割を移植する。

/// ターミナルを使えるユーザー ID（原本 ALLOWED_USER_IDS）。
pub const ALLOWED_USER_IDS: &[u64] = &[1320705325686587408, 1000302102473613373];

/// 出力 1 回分の最大文字数（原本の 1900）。
pub const OUTPUT_LIMIT: usize = 1900;

/// ターミナル実行を許可されたユーザーか。
pub fn is_allowed_user(user_id: u64) -> bool {
    ALLOWED_USER_IDS.contains(&user_id)
}

/// 実行コマンドの組み立て（ノーマルモードは事前処理なし、それ以外は
/// cd & venv を自動適用）。
pub fn build_full_command(target_dir: &str, cmd: &str, normal_mode: bool) -> String {
    if normal_mode {
        cmd.to_string()
    } else {
        format!("cd {target_dir} && source venv/bin/activate && {cmd}")
    }
}

/// モード名の表示。
pub fn mode_name(normal_mode: bool) -> &'static str {
    if normal_mode {
        "ノーマルモード"
    } else {
        "仮想環境モード (自動cd & venv)"
    }
}

/// 実行開始メッセージ。
pub fn start_message(cmd: &str, normal_mode: bool) -> String {
    format!(
        "実行開始 [{}]: `{cmd}`\nキャンセルする場合は `cancel` と送信してください。",
        mode_name(normal_mode)
    )
}

/// スレッド名（コマンド先頭 15 文字、空白はハイフンに置換）。
pub fn thread_name(cmd: &str, normal_mode: bool) -> String {
    let prefix = if normal_mode { "norm" } else { "venv" };
    let head: String = cmd.chars().take(15).collect();
    format!("{prefix}-{head}").replace(' ', "-")
}

/// 送信前の出力切り詰め（上限を超えたら末尾だけ残す）。
pub fn truncate_output(text: &str) -> String {
    let count = text.chars().count();
    if count > OUTPUT_LIMIT {
        text.chars().skip(count - OUTPUT_LIMIT).collect()
    } else {
        text.to_string()
    }
}

/// 出力をコードブロックで送る形にする。
pub fn output_block(text: &str) -> String {
    format!("```bash\n{}\n```", truncate_output(text))
}

/// 入力がキャンセル指定か（リスナー側で strip 済みの前提で lower 比較）。
pub fn is_cancel_input(text: &str) -> bool {
    text.to_lowercase() == "cancel"
}

/// サーバー一覧の 1 件分（guild_list_messages の入力）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuildInfo {
    pub name: String,
    pub member_count: Option<i64>,
    pub id: u64,
}

/// Bot が入っているサーバーの一覧を、Discord の 1 メッセージの文字数制限に
/// 収まるように分けて返す（Python 版 guild_list_messages）。
pub fn guild_list_messages(guilds: &[GuildInfo], limit: usize) -> Vec<String> {
    let mut sorted: Vec<&GuildInfo> = guilds.iter().collect();
    sorted.sort_by(|a, b| {
        let count_a = a.member_count.unwrap_or(0);
        let count_b = b.member_count.unwrap_or(0);
        count_b.cmp(&count_a).then_with(|| a.name.cmp(&b.name))
    });
    let lines: Vec<String> = sorted
        .iter()
        .enumerate()
        .map(|(i, g)| {
            format!(
                "{}. {}（{} 人 / ID {}）",
                i + 1,
                g.name,
                g.member_count.unwrap_or(0),
                g.id
            )
        })
        .collect();
    let mut chunks: Vec<String> = Vec::new();
    let mut cur = format!("導入サーバー: {} 件", guilds.len());
    for line in &lines {
        if cur.chars().count() + 1 + line.chars().count() > limit {
            chunks.push(cur);
            cur = line.clone();
        } else {
            cur.push('\n');
            cur.push_str(line);
        }
    }
    chunks.push(cur);
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    fn guild(name: &str, count: Option<i64>, id: u64) -> GuildInfo {
        GuildInfo {
            name: name.to_string(),
            member_count: count,
            id,
        }
    }

    #[test]
    fn allowed_users_match_python() {
        assert!(is_allowed_user(1320705325686587408));
        assert!(is_allowed_user(1000302102473613373));
        assert!(!is_allowed_user(42));
    }

    #[test]
    fn full_command_matches_python() {
        assert_eq!(
            build_full_command("/home/x/BOT", "python main.py", false),
            "cd /home/x/BOT && source venv/bin/activate && python main.py"
        );
        assert_eq!(build_full_command("/home/x/BOT", "ls", true), "ls");
        assert_eq!(mode_name(true), "ノーマルモード");
        assert_eq!(mode_name(false), "仮想環境モード (自動cd & venv)");
        assert_eq!(
            start_message("ls", true),
            "実行開始 [ノーマルモード]: `ls`\nキャンセルする場合は `cancel` と送信してください。"
        );
    }

    #[test]
    fn thread_name_matches_python() {
        assert_eq!(
            thread_name("python main.py --x", false),
            "venv-python-main.py-"
        );
        assert_eq!(
            thread_name("sudo apt update now", true),
            "norm-sudo-apt-update"
        );
        assert_eq!(thread_name("ls", false), "venv-ls");
    }

    #[test]
    fn output_truncation_and_cancel() {
        let long = "a".repeat(2000);
        let truncated = truncate_output(&long);
        assert_eq!(truncated.chars().count(), 1900);
        assert_eq!(truncate_output("short"), "short");
        assert_eq!(output_block("ls"), "```bash\nls\n```");
        assert!(is_cancel_input("cancel"));
        assert!(is_cancel_input("CANCEL"));
        assert!(is_cancel_input("Cancel"));
        assert!(!is_cancel_input("cancel please"));
        assert!(!is_cancel_input(""));
    }

    #[test]
    fn guild_list_messages_match_python() {
        let messages = guild_list_messages(
            &[
                guild("Beta", Some(10), 2),
                guild("Alpha", Some(30), 1),
                guild("Gamma", None, 3),
            ],
            1900,
        );
        assert_eq!(
            messages,
            vec!["導入サーバー: 3 件\n1. Alpha（30 人 / ID 1）\n2. Beta（10 人 / ID 2）\n3. Gamma（0 人 / ID 3）".to_string()]
        );
        assert_eq!(
            guild_list_messages(&[], 1900),
            vec!["導入サーバー: 0 件".to_string()]
        );
        // 同人数は名前順
        let messages =
            guild_list_messages(&[guild("b鯖", Some(5), 2), guild("a鯖", Some(5), 1)], 1900);
        assert!(messages[0].contains("1. a鯖"));
        // 分割: limit=100 で 30 件
        let guilds: Vec<GuildInfo> = (0..30)
            .map(|i| guild(&"あ".repeat(30), Some(5), i))
            .collect();
        let chunks = guild_list_messages(&guilds, 100);
        assert_eq!(
            chunks[0],
            "導入サーバー: 30 件\n1. ああああああああああああああああああああああああああああああ（5 人 / ID 0）"
        );
        assert!(chunks.len() > 10);
        for chunk in &chunks {
            assert!(chunk.chars().count() <= 100 || !chunk.contains('\n'));
        }
    }
}
