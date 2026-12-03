//! 投票の純粋ロジック。
//! 元: core/support/server_assist/features/polls.py
//!
//! 設定の正規化、選択肢のパース、保存形式（votes）の正規化、集計表示の
//! 部品（バー・フィールド・フッタ）、投票の適用（単一/複数選択の遷移）を
//! 移植する。投票メッセージの送受信・永続ビュー・KV 保存は対象外。
//!
//! Python 版との差分:
//! - 選択肢の分割は Python の `str.splitlines()` ではなく Rust の `lines()`
//!   （分割境界の細部が異なる。通常の改行入力では一致）。
//! - 選択値のパースは Python の `int()` ではなく10進パース（空白の
//!   前後と符号は許すが、アンダースコア区切り等は受けない）。

use super::{py_round, py_str, setting_bool, truncate_chars, Json};
use std::collections::BTreeSet;

pub const KEY: &str = "polls";
pub const LABEL: &str = "投票";
pub const DESCRIPTION: &str = "質問と選択肢から投票を作り、結果をその場で集計します。";
pub const ORDER: u32 = 70;

pub const MAX_OPTIONS: usize = 10;
pub const MAX_VOTERS_PER_OPTION: usize = 2000;
pub const CREATE_COOLDOWN: f64 = 60.0;
pub const VOTE_COOLDOWN: f64 = 2.0;
pub const REFRESH_COOLDOWN: f64 = 2.0;

/// 投票の設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollSettings {
    pub enabled: bool,
    pub channel_id: Option<i64>,
    pub multiple: bool,
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
/// channel_id は bool を除く整数だけを通す（Python 版どおり）。
pub fn settings(raw: &Json) -> PollSettings {
    PollSettings {
        enabled: setting_bool(raw, "enabled"),
        channel_id: raw.get("channel_id").and_then(|v| v.as_int()),
        multiple: setting_bool(raw, "multiple"),
    }
}

/// 作成モーダルの選択肢パース: 1行1つ、前後の空白を落とし、80文字に
/// 切り捨て、重複を除く（元の順序を保持）。
pub fn parse_options(text: &str) -> Vec<String> {
    let mut options: Vec<String> = Vec::new();
    for line in text.lines() {
        let label = truncate_chars(line.trim(), 80);
        if !label.is_empty() && !options.contains(&label) {
            options.push(label);
        }
    }
    options
}

/// 選択肢の件数検証（モーダル送信時のエラーメッセージ）。
pub fn validate_options(options: &[String]) -> Result<(), String> {
    if options.len() < 2 {
        return Err("選択肢を2つ以上入力してください。".to_string());
    }
    if options.len() > MAX_OPTIONS {
        return Err(format!("選択肢は{}個までです。", MAX_OPTIONS));
    }
    Ok(())
}

/// 質問文の正規化（モーダル送信時）: 空なら「投票」、200文字まで。
pub fn normalize_question(text: &str) -> String {
    let question = if text.is_empty() { "投票" } else { text };
    truncate_chars(question, 200)
}

/// `_normalized_votes`: 保存形式の votes を選択肢数に合わせて整える。
/// 要素は int だけを残す（Python の `isinstance(user, int)` は bool も
/// 通すため、`True` は 1 として残る。float は落ちる）。
pub fn normalized_votes(raw_votes: Option<&Json>, count: usize) -> Vec<Vec<i64>> {
    let raw_list = match raw_votes {
        Some(Json::Arr(items)) => Some(items),
        _ => None,
    };
    (0..count)
        .map(|index| {
            let mut users = Vec::new();
            if let Some(items) = raw_list {
                if let Some(Json::Arr(entries)) = items.get(index) {
                    for entry in entries {
                        if let Some(user) = entry.as_int_loose() {
                            users.push(user);
                        }
                    }
                }
            }
            users
        })
        .collect()
}

/// `_bar`: 割合バー（10マス）。最大値が 0 以下なら空文字列。
/// 埋めマス数は Python の `round()`（銀行丸め）で決まる。
pub fn bar(count: usize, maximum: usize) -> String {
    if maximum == 0 {
        return String::new();
    }
    let filled = if count > 0 {
        py_round(count as f64 / maximum as f64 * 10.0)
    } else {
        0
    };
    let filled = filled.clamp(0, 10) as usize;
    "█".repeat(filled) + &"░".repeat(10 - filled)
}

/// 投票エントリ（保存 dict のうち表示と集計に使う部分を型にしたもの）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollEntry {
    pub question: String,
    pub options: Vec<String>,
    pub votes: Vec<Vec<i64>>,
    pub multiple: bool,
    pub closed: bool,
    pub author_name: Option<String>,
}

impl PollEntry {
    /// 保存 dict から表示用エントリを組み立てる（`build_embed` の入力部）。
    pub fn from_json(entry: &Json) -> PollEntry {
        let options: Vec<String> = match entry.get("options") {
            Some(Json::Arr(items)) => items.iter().map(py_str).collect(),
            _ => Vec::new(),
        };
        let votes = normalized_votes(entry.get("votes"), options.len());
        let question = match entry.get("question") {
            Some(value) if value.truthy() => py_str(value),
            _ => String::new(),
        };
        let author_name = match entry.get("author_name") {
            Some(value) if value.truthy() => Some(py_str(value)),
            _ => None,
        };
        PollEntry {
            question,
            options,
            votes,
            multiple: entry.get("multiple").map(|v| v.truthy()).unwrap_or(false),
            closed: entry.get("status").and_then(|v| v.as_str()) == Some("closed"),
            author_name,
        }
    }

    /// 選択肢ごとの票数と、投票者数（重複を除いた総数）。
    pub fn tally(&self) -> (Vec<usize>, usize) {
        let counts: Vec<usize> = self.votes.iter().map(|users| users.len()).collect();
        let mut unique = BTreeSet::new();
        for users in &self.votes {
            for user in users {
                unique.insert(*user);
            }
        }
        (counts, unique.len())
    }

    /// Embed の質問文（4000文字まで）。
    pub fn question_text(&self) -> String {
        truncate_chars(&self.question, 4000)
    }

    /// Embed フィールド名（`"{n}. {option}"`、256文字まで）。
    pub fn field_name(index: usize, option: &str) -> String {
        truncate_chars(&format!("{}. {}", index + 1, option), 256)
    }

    /// Embed フィールド値（`"{count}票 {bar}"`、前後の空白を落として1024文字まで）。
    pub fn field_value(count: usize, maximum: usize) -> String {
        let text = format!("{}票 {}", count, bar(count, maximum));
        truncate_chars(text.trim(), 1024)
    }

    /// Embed フッタ（状態 / 選択方式 / 投票者数 / 作成者、2048文字まで）。
    pub fn footer_text(&self, total_voters: usize) -> String {
        let state = if self.closed {
            "締め切り"
        } else {
            "受付中"
        };
        let mode = if self.multiple {
            "複数選択"
        } else {
            "1つ選択"
        };
        let author = self.author_name.as_deref().unwrap_or("メンバー");
        truncate_chars(
            &format!(
                "{} / {} / 投票者 {}人 / 作成: {}",
                state, mode, total_voters, author
            ),
            2048,
        )
    }
}

/// 選択セレクトの値（文字列）から選ばれた選択肢の添字集合を作る。
/// 数値化できない値と範囲外は読み飛ばす（`handle_vote` の解釈部）。
pub fn parse_chosen(values: &[&str], option_count: usize) -> BTreeSet<usize> {
    let mut chosen = BTreeSet::new();
    for value in values {
        if let Ok(index) = value.trim().parse::<i64>() {
            if index >= 0 && (index as usize) < option_count {
                chosen.insert(index as usize);
            }
        }
    }
    chosen
}

/// 投票の適用に失敗する理由。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoteError {
    /// 選択肢の票数が上限（MAX_VOTERS_PER_OPTION）に達している。
    VoterCap,
}

/// `handle_vote` の集計部: 投票者の選択を votes へ反映する。
///
/// 複数選択では選んだ集合がそのまま投票者の票になる。1つ選択では、
/// 今投票している選択肢を再度選ぶ（または空選択）と取り消し、それ以外は
/// 選んだ集合へ付け替える。
/// 上限チェックは変更前に行い、失敗したら votes は変更しない。
pub fn apply_vote(
    votes: &mut [Vec<i64>],
    multiple: bool,
    user_id: i64,
    chosen: &BTreeSet<usize>,
) -> Result<(), VoteError> {
    let selected: BTreeSet<usize> = if multiple {
        chosen.clone()
    } else {
        let current = votes
            .iter()
            .position(|users| users.contains(&user_id))
            .map(|index| index as i64);
        match current {
            Some(index) if chosen.contains(&(index as usize)) => BTreeSet::new(),
            _ => chosen.clone(),
        }
    };
    for (index, users) in votes.iter().enumerate() {
        if selected.contains(&index)
            && !users.contains(&user_id)
            && users.len() >= MAX_VOTERS_PER_OPTION
        {
            return Err(VoteError::VoterCap);
        }
    }
    for (index, users) in votes.iter_mut().enumerate() {
        if selected.contains(&index) {
            if !users.contains(&user_id) {
                users.push(user_id);
            }
        } else {
            users.retain(|user| *user != user_id);
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    fn raw_votes(items: Vec<Json>) -> Json {
        Json::Arr(items)
    }

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("enabled", Json::Int(1)),
            ("channel_id", Json::Int(555)),
            ("multiple", Json::Str("yes".into())),
        ]));
        assert_eq!(
            s,
            PollSettings {
                enabled: true,
                channel_id: Some(555),
                multiple: true
            }
        );
        // channel_id の bool は通らない（polls は not bool チェックあり）
        let s = settings(&obj(vec![
            ("channel_id", Json::Bool(true)),
            ("multiple", Json::Int(0)),
        ]));
        assert_eq!(
            s,
            PollSettings {
                enabled: false,
                channel_id: None,
                multiple: false
            }
        );
        let s = settings(&obj(vec![("channel_id", Json::Num(12.5))]));
        assert_eq!(s.channel_id, None);
        let s = settings(&obj(vec![]));
        assert_eq!(
            s,
            PollSettings {
                enabled: false,
                channel_id: None,
                multiple: false
            }
        );
    }

    #[test]
    fn normalized_votes_matches_oracle() {
        let raw = obj(vec![(
            "votes",
            raw_votes(vec![
                Json::Arr(vec![Json::Int(1), Json::Int(2), Json::Bool(true)]),
                Json::Arr(vec![Json::Int(3)]),
                Json::Str("x".into()),
                Json::Arr(vec![Json::Num(4.5), Json::Int(5)]),
            ]),
        )]);
        assert_eq!(
            normalized_votes(raw.get("votes"), 4),
            vec![vec![1, 2, 1], vec![3], vec![], vec![5]]
        );
        let raw = obj(vec![(
            "votes",
            raw_votes(vec![Json::Arr(vec![Json::Int(1)])]),
        )]);
        assert_eq!(
            normalized_votes(raw.get("votes"), 3),
            vec![vec![1], vec![], vec![]]
        );
        assert_eq!(normalized_votes(None, 2), vec![Vec::<i64>::new(); 2]);
        let raw = obj(vec![("votes", Json::Str("nope".into()))]);
        assert_eq!(
            normalized_votes(raw.get("votes"), 2),
            vec![Vec::<i64>::new(); 2]
        );
    }

    #[test]
    fn bar_matches_oracle() {
        let cases = [
            (0, 10, "░░░░░░░░░░"),
            (10, 10, "██████████"),
            (5, 10, "█████░░░░░"),
            (1, 3, "███░░░░░░░"),
            (2, 3, "███████░░░"),
            (3, 7, "████░░░░░░"),
            (1, 8, "█░░░░░░░░░"),
            (5, 8, "██████░░░░"),
            (0, 0, ""),
            (7, 0, ""),
            (25, 100, "██░░░░░░░░"), // round(2.5) = 2（銀行丸め）
            (35, 100, "████░░░░░░"), // round(3.5) = 4
        ];
        for (count, maximum, expected) in cases {
            assert_eq!(bar(count, maximum), expected, "bar({}, {})", count, maximum);
        }
    }

    #[test]
    fn parse_options_matches_oracle() {
        assert_eq!(
            parse_options("ラーメン\nカレー\n寿司"),
            vec!["ラーメン", "カレー", "寿司"]
        );
        assert_eq!(parse_options(" a \n\na\n b \n"), vec!["a", "b"]);
        assert_eq!(parse_options(&"x".repeat(100)), vec!["x".repeat(80)]);
        assert_eq!(parse_options(""), Vec::<String>::new());
        assert_eq!(parse_options("同じ\n同じ\n違う"), vec!["同じ", "違う"]);
        assert!(validate_options(&parse_options("1つだけ")).is_err());
        assert_eq!(
            validate_options(&vec!["a".to_string(); MAX_OPTIONS + 1]).unwrap_err(),
            "選択肢は10個までです。"
        );
        assert!(validate_options(&parse_options("a\nb")).is_ok());
        assert_eq!(normalize_question(""), "投票");
        assert_eq!(normalize_question(&"q".repeat(250)).chars().count(), 200);
    }

    #[test]
    fn apply_vote_matches_oracle() {
        let run = |votes: Vec<Vec<i64>>, multiple: bool, chosen: &[usize]| {
            let mut votes = votes;
            let chosen: BTreeSet<usize> = chosen.iter().copied().collect();
            apply_vote(&mut votes, multiple, 9, &chosen).map(|_| votes)
        };
        assert_eq!(
            run(vec![vec![1], vec![2], vec![]], false, &[1]),
            Ok(vec![vec![1], vec![2, 9], vec![]])
        );
        // 同じ選択肢を再選択 → 取り消し
        assert_eq!(
            run(vec![vec![9], vec![2], vec![]], false, &[0]),
            Ok(vec![vec![], vec![2], vec![]])
        );
        // 移動
        assert_eq!(
            run(vec![vec![9], vec![2], vec![]], false, &[2]),
            Ok(vec![vec![], vec![2], vec![9]])
        );
        // 空選択 → 取り消し
        assert_eq!(
            run(vec![vec![9], vec![2], vec![]], false, &[]),
            Ok(vec![vec![], vec![2], vec![]])
        );
        // 複数選択
        assert_eq!(
            run(vec![vec![1], vec![2]], true, &[0, 1]),
            Ok(vec![vec![1, 9], vec![2, 9]])
        );
        assert_eq!(
            run(vec![vec![9, 1], vec![9]], true, &[1]),
            Ok(vec![vec![1], vec![9]])
        );
        // 重複票は全て除かれる
        assert_eq!(
            run(vec![vec![1, 9, 9], vec![]], false, &[]),
            Ok(vec![vec![1], vec![]])
        );
    }

    #[test]
    fn apply_vote_cap_leaves_votes_unchanged() {
        let mut votes = vec![vec![1; MAX_VOTERS_PER_OPTION], vec![]];
        let chosen: BTreeSet<usize> = [0].into_iter().collect();
        assert_eq!(
            apply_vote(&mut votes, false, 9, &chosen),
            Err(VoteError::VoterCap)
        );
        assert_eq!(votes[0].len(), MAX_VOTERS_PER_OPTION);
        assert!(votes[1].is_empty());
    }

    #[test]
    fn parse_chosen_skips_invalid() {
        let chosen = parse_chosen(&["0", "2", "x", "-1", "5", " 1 ", "+0"], 3);
        assert_eq!(chosen, [0, 1, 2].into_iter().collect());
    }

    #[test]
    fn entry_tally_and_texts() {
        let entry = PollEntry::from_json(&obj(vec![
            ("question", Json::Str("どれ？".into())),
            (
                "options",
                Json::Arr(vec![Json::Str("A".into()), Json::Str("B".into())]),
            ),
            (
                "votes",
                Json::Arr(vec![
                    Json::Arr(vec![Json::Int(1), Json::Int(2)]),
                    Json::Arr(vec![Json::Int(2), Json::Int(3)]),
                ]),
            ),
            ("multiple", Json::Bool(false)),
            ("status", Json::Str("open".into())),
            ("author_name", Json::Str("作者".into())),
        ]));
        let (counts, total) = entry.tally();
        assert_eq!(counts, vec![2, 2]);
        assert_eq!(total, 3);
        assert_eq!(PollEntry::field_name(0, "A"), "1. A");
        assert_eq!(PollEntry::field_value(2, 2), "2票 ██████████");
        assert_eq!(PollEntry::field_value(0, 0), "0票");
        assert_eq!(
            entry.footer_text(total),
            "受付中 / 1つ選択 / 投票者 3人 / 作成: 作者"
        );
        let closed = PollEntry {
            closed: true,
            multiple: true,
            author_name: None,
            ..entry.clone()
        };
        assert_eq!(
            closed.footer_text(0),
            "締め切り / 複数選択 / 投票者 0人 / 作成: メンバー"
        );
    }
}
