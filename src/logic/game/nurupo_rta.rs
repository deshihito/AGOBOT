//! ぬるぽRTAの判定・ペアリング・集計ロジック。
//! 元: core/game/nurupo_rta/cog.py（モジュールレベルの純関数群と PendingNurupo）
//!
//! Discord 配線（メッセージリスナー・ボード描画）と保存は対象外。
//! 記録はコンビ（ぬるぽ側 × ｶﾞｯ側の順序付きペア）単位で持ち、
//! 全実行からペアごとの最速/最遅を都度導出する。
//! 時刻はエポック秒（f64）で受け取る（Python 版は datetime）。

use std::collections::{HashMap, VecDeque};
use unicode_normalization::UnicodeNormalization;

pub const SECTION: &str = "nurupo_rta";
pub const BOARD_FILENAME: &str = "nurupo_leaderboard.png";
/// ボードのアクセント色 (RGB)。
pub const ACCENT: (u8, u8, u8) = (14, 165, 233);
/// ぬるぽが失効するまでの窓（秒）。
pub const WINDOW_SECONDS: f64 = 60.0;
/// ｶﾞｯ 候補の最大文字数（NFKC 正規化後）。
pub const GA_MAX_CHARS: usize = 5;
pub const GA_CHARS: [char; 4] = ['ガ', 'カ', 'が', 'か'];
pub const NURUPO_PHRASES: [&str; 2] = ["ぬるぽ", "ヌルポ"];
/// 保持する記録の最大件数。
pub const RECORDS_CAP: usize = 1000;

/// 判定用に NFKC 正規化して前後空白を除く（半角 ｶﾞｯ → ガッ）。
pub fn normalize(content: &str) -> String {
    let normalized: String = content.nfkc().collect();
    normalized.trim().to_string()
}

/// 「ぬるぽ」を含む発言か。長文の一部でもよく、文字数制限はない。
pub fn is_nurupo(content: &str) -> bool {
    let text = normalize(content);
    NURUPO_PHRASES.iter().any(|phrase| text.contains(phrase))
}

/// ｶﾞｯ 候補か: 正規化後 5 文字以内で、ガ/カ/が/か のいずれかを含む。
pub fn is_ga(content: &str) -> bool {
    let text = normalize(content);
    let len = text.chars().count();
    len > 0 && len <= GA_MAX_CHARS && GA_CHARS.iter().any(|c| text.contains(*c))
}

/// ミリ秒を「X.XX秒」表記にする（_fmt_time）。
pub fn fmt_time(elapsed_ms: i64) -> String {
    format!("{:.2}秒", elapsed_ms as f64 / 1000.0)
}

/// チャンネルごとの未確定ぬるぽを FIFO で保持し、ｶﾞｯ と付ける。
///
/// ぬるぽは発言から WINDOW_SECONDS を過ぎたら失効する。ｶﾞｯ は最も古い
/// 未確定ぬるぽとペアになるが、自分のぬるぽは飛ばす（自作自演の防止）。
/// 状態はインメモリのみ（窓が60秒なので再起動で消えてよい）。
#[derive(Debug, Clone)]
pub struct PendingNurupo {
    window: f64,
    queues: HashMap<u64, VecDeque<(u64, f64)>>,
}

impl Default for PendingNurupo {
    fn default() -> Self {
        Self::new()
    }
}

impl PendingNurupo {
    pub fn new() -> Self {
        Self::with_window(WINDOW_SECONDS)
    }

    pub fn with_window(window_seconds: f64) -> Self {
        PendingNurupo {
            window: window_seconds,
            queues: HashMap::new(),
        }
    }

    fn prune(queue: &mut VecDeque<(u64, f64)>, now: f64, window: f64) {
        while let Some(&(_, started)) = queue.front() {
            if now - started > window {
                queue.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn add(&mut self, channel_id: u64, user_id: u64, at: f64) {
        let window = self.window;
        let queue = self.queues.entry(channel_id).or_default();
        Self::prune(queue, at, window);
        queue.push_back((user_id, at));
    }

    /// 成立すれば (ぬるぽ側 user_id, 経過ミリ秒)、しなければ None。
    pub fn match_pending(
        &mut self,
        channel_id: u64,
        ga_user_id: u64,
        at: f64,
    ) -> Option<(u64, i64)> {
        let window = self.window;
        let queue = self.queues.get_mut(&channel_id)?;
        if queue.is_empty() {
            return None;
        }
        Self::prune(queue, at, window);
        let mut found: Option<(usize, u64, i64)> = None;
        for (index, &(user_id, started)) in queue.iter().enumerate() {
            if user_id == ga_user_id {
                continue;
            }
            let elapsed_ms = ((at - started) * 1000.0) as i64;
            if elapsed_ms < 0 {
                continue;
            }
            found = Some((index, user_id, elapsed_ms));
            break;
        }
        let (index, user_id, elapsed_ms) = found?;
        queue.remove(index);
        Some((user_id, elapsed_ms))
    }
}

/// 記録1件（保存 JSON の行に対応）。
/// Python 版の緩い解釈に合わせ、壊れた値は None で保持し集計で読み飛ばす。
#[derive(Debug, Clone, PartialEq)]
pub struct PairRecord {
    pub nurupo_user_id: Option<String>,
    pub ga_user_id: Option<String>,
    /// int() 化できなかった行は None。
    pub elapsed_ms: Option<i64>,
}

/// 記録行のペア (ぬるぽ側, ｶﾞｯ側)。壊れた行は None（_pair_of）。
pub fn pair_of(row: &PairRecord) -> Option<(String, String)> {
    match (&row.nurupo_user_id, &row.ga_user_id) {
        (Some(n), Some(g)) => Some((n.clone(), g.clone())),
        _ => None,
    }
}

/// ペアごとの代表記録（最速 or 最遅）。
#[derive(Debug, Clone, PartialEq)]
pub struct PairBest {
    pub nurupo_user_id: String,
    pub ga_user_id: String,
    pub elapsed_ms: i64,
}

/// 全実行からペアごとの代表記録を並べて返す（_pair_records）。
/// ペアは順序付き: Aぬるぽ/Bｶﾞｯ と Bぬるぽ/Aｶﾞｯ は別コンビ。
pub fn pair_records(records: &[PairRecord], slowest: bool) -> Vec<PairBest> {
    let mut best: HashMap<(String, String), i64> = HashMap::new();
    for row in records {
        let (Some(pair), Some(elapsed)) = (pair_of(row), row.elapsed_ms) else {
            continue;
        };
        match best.get(&pair) {
            None => {
                best.insert(pair, elapsed);
            }
            Some(&current) => {
                if (!slowest && elapsed < current) || (slowest && elapsed > current) {
                    best.insert(pair, elapsed);
                }
            }
        }
    }
    let mut rows: Vec<PairBest> = best
        .into_iter()
        .map(|((nurupo_user_id, ga_user_id), elapsed_ms)| PairBest {
            nurupo_user_id,
            ga_user_id,
            elapsed_ms,
        })
        .collect();
    rows.sort_by(|a, b| {
        if slowest {
            b.elapsed_ms.cmp(&a.elapsed_ms)
        } else {
            a.elapsed_ms.cmp(&b.elapsed_ms)
        }
    });
    rows
}

/// 全サーバー分の記録からペアごとの代表記録を集める（_global_pair_records）。
pub fn global_pair_records(
    all_records: &HashMap<String, Vec<PairRecord>>,
    slowest: bool,
) -> Vec<PairBest> {
    let merged: Vec<PairRecord> = all_records
        .values()
        .flat_map(|records| records.iter().cloned())
        .collect();
    pair_records(&merged, slowest)
}

/// そのペアの現時点の最速（ミリ秒）。記録が無ければ None（_pair_best_ms）。
pub fn pair_best_ms(records: &[PairRecord], pair: (&str, &str)) -> Option<i64> {
    let pair = (pair.0.to_string(), pair.1.to_string());
    let mut best: Option<i64> = None;
    for row in records {
        if pair_of(row).as_ref() != Some(&pair) {
            continue;
        }
        if let Some(elapsed) = row.elapsed_ms {
            if best.is_none() || elapsed < best.unwrap() {
                best = Some(elapsed);
            }
        }
    }
    best
}

/// elapsed_ms がペア代表記録 rows の中で占める順位（_rank_of、同タイムは同順位）。
pub fn rank_of(elapsed_ms: i64, rows: &[PairBest], slowest: bool) -> i64 {
    let mut rank = 1i64;
    for row in rows {
        if (!slowest && row.elapsed_ms < elapsed_ms) || (slowest && row.elapsed_ms > elapsed_ms) {
            rank += 1;
        }
    }
    rank
}

/// 新記録かどうか（保存前のペア最速より速ければ true）。
/// Python 版は「既存の最速がある場合にそれを上回ったとき」だけ新記録とする。
pub fn is_new_pair_record(previous_best: Option<i64>, elapsed_ms: i64) -> bool {
    match previous_best {
        Some(best) => elapsed_ms < best,
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_detection_oracle() {
        // Python 実測
        assert!(is_nurupo("ぬるぽ"));
        assert!(is_nurupo("ヌルポです"));
        assert!(!is_nurupo("関係ない"));
        assert!(is_nurupo("ﾇﾙﾎﾟ")); // 半角も NFKC で一致
        assert!(is_ga("ｶﾞｯ"));
        assert!(is_ga("ガッ！"));
        assert!(is_ga("かかか"));
        assert!(!is_ga("あいうえおか")); // 6文字は対象外
        assert!(!is_ga(""));
        assert!(is_ga("  ｶﾞｯ  "));
        assert!(!is_ga("テスト"));
        assert_eq!(normalize("ｶﾞｯ"), "ガッ");
        assert_eq!(normalize("ﾇﾙﾎﾟ"), "ヌルポ");
    }

    #[test]
    fn fmt_time_oracle() {
        // Python 実測
        assert_eq!(fmt_time(1234), "1.23秒");
        assert_eq!(fmt_time(999), "1.00秒");
        assert_eq!(fmt_time(60000), "60.00秒");
        assert_eq!(fmt_time(0), "0.00秒");
    }

    #[test]
    fn pending_match_oracle() {
        // Python 実測: 自分のぬるぽは飛ばして古い他人のぬるぽと付く
        let mut pending = PendingNurupo::new();
        pending.add(1, 100, 1000.0);
        pending.add(1, 200, 1005.0);
        assert_eq!(pending.match_pending(1, 100, 1010.0), Some((200, 5000)));
        // 基本のペアリング
        let mut pending = PendingNurupo::new();
        pending.add(1, 100, 1000.0);
        assert_eq!(pending.match_pending(1, 200, 1002.5), Some((100, 2500)));
        // 60秒を過ぎたら失効
        let mut pending = PendingNurupo::new();
        pending.add(1, 100, 1000.0);
        assert_eq!(pending.match_pending(1, 200, 1061.0), None);
        // チャンネルが違えば付かない
        assert_eq!(pending.match_pending(9, 200, 1000.0), None);
    }

    fn rec(n: Option<&str>, g: Option<&str>, ms: Option<i64>) -> PairRecord {
        PairRecord {
            nurupo_user_id: n.map(|s| s.to_string()),
            ga_user_id: g.map(|s| s.to_string()),
            elapsed_ms: ms,
        }
    }

    fn sample_records() -> Vec<PairRecord> {
        vec![
            rec(Some("1"), Some("2"), Some(500)),
            rec(Some("1"), Some("2"), Some(300)),
            rec(Some("2"), Some("1"), Some(400)),
            rec(Some("1"), Some("2"), None),
            rec(None, None, None),
        ]
    }

    #[test]
    fn pair_records_oracle() {
        // Python 実測
        assert_eq!(
            pair_records(&sample_records(), false),
            vec![
                PairBest {
                    nurupo_user_id: "1".into(),
                    ga_user_id: "2".into(),
                    elapsed_ms: 300
                },
                PairBest {
                    nurupo_user_id: "2".into(),
                    ga_user_id: "1".into(),
                    elapsed_ms: 400
                },
            ]
        );
        assert_eq!(pair_records(&sample_records(), true)[0].elapsed_ms, 500);
        assert_eq!(pair_best_ms(&sample_records(), ("1", "2")), Some(300));
        assert_eq!(pair_best_ms(&sample_records(), ("9", "9")), None);
        let rows = pair_records(&sample_records(), false);
        assert_eq!(rank_of(300, &rows, false), 1);
        assert_eq!(rank_of(400, &rows, true), 1);
        assert_eq!(rank_of(350, &rows, false), 2);
    }

    #[test]
    fn global_pair_records_oracle() {
        // Python 実測
        let all: HashMap<String, Vec<PairRecord>> = HashMap::from([
            ("1".to_string(), sample_records()[..2].to_vec()),
            ("2".to_string(), vec![sample_records()[2].clone()]),
        ]);
        let rows = global_pair_records(&all, false);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].elapsed_ms, 300);
        assert_eq!(rows[1].elapsed_ms, 400);
    }

    #[test]
    fn new_record_flag() {
        assert!(is_new_pair_record(Some(300), 250));
        assert!(!is_new_pair_record(Some(300), 300));
        assert!(!is_new_pair_record(None, 250)); // 初記録は「新記録」扱いしない
    }
}
