//! パーティーゲームのサーバーごとの勝利数ランキング。
//! 元: core/game/hub/party_ranking.py
//!
//! ここが持つのはメモリ上の集計（ゲーム別・月次シーズン）と、
//! リモート（自前 API）無効化の状態遷移まで。API 通信そのもの
//! （RPC 呼び出し・ビュー読み込み）は対象外で、配線側が
//! `RemoteState` を見てメモリ集計へフォールバックする。
//!
//! Python 版との差分:
//! - `record_win` の月次キーは Python 版が内部で現在時刻から作るが、
//!   ここでは呼び出し側が `month_key` で作って渡す（時刻の出所を
//!   配線側に寄せるため）。
//! - リモート読み込み成功時の並びはビューの ORDER BY（wins 降順）
//!   依存のため再現しない。メモリ集計は Python 版のフォールバック
//!   と同じく (-wins, user_id) 順。

use std::collections::{HashMap, HashSet};

/// 関数・ビューが無いと分かったときのリモート無効化は恒久にしない。
/// この間隔の後に 1 回だけ再試行を許可する（秒）。
pub const DISABLED_RETRY_SECONDS: f64 = 300.0;

/// ランキング対象として知っているゲーム（33 件）。
pub const KNOWN_GAMES: [&str; 33] = [
    "ngword",
    "shiritori",
    "wordwolf",
    "jinrou",
    "uno",
    "doubt",
    "janken",
    "wordle",
    "shinkei",
    "babanuki",
    "daifugo",
    "othello",
    "shogi",
    "chess",
    "poker",
    "quiz",
    "bingo",
    "majority",
    "onenight",
    "loveletter",
    "codenames",
    "thirtyone",
    "koikoi",
    "gomoku",
    "connect4",
    "insider",
    "hoshi",
    "liequiz",
    "gauge",
    "ruins",
    "cipher",
    "liardice",
    "mendou",
];

/// 月次シーズンのキー（YYYY-MM）。
pub fn month_key(year: i64, month: u32) -> String {
    format!("{:04}-{:02}", year, month)
}

/// エラー文に含まれる「関数・ビューが無い」マーカー（Python の `_failed`）。
const MISSING_MARKERS: [&str; 9] = [
    "RPC_NOT_ALLOWED",
    "TABLE_NOT_ALLOWED",
    "TABLE_NOT_FOUND",
    "PGRST202",
    "PGRST205",
    "42883",
    "42P01",
    "does not exist",
    "Could not find",
];

/// エラーが「関数・ビュー不在」系かどうか。
pub fn is_missing_error(error_text: &str) -> bool {
    MISSING_MARKERS.iter().any(|m| error_text.contains(m))
}

/// リモート（自前 API）の有効/無効状態。Python の PartyRanking の
/// remote_disabled / _disabled_at / _warned / _monthly_warned に対応。
/// 時刻は単調時計の秒（Python の time.monotonic）を呼び出し側が渡す。
#[derive(Debug, Default, Clone, Copy, PartialEq)]
pub struct RemoteState {
    /// API クライアントが存在するか（Python の `client is not None`）。
    pub has_client: bool,
    pub disabled: bool,
    pub disabled_at: Option<f64>,
    pub warned: bool,
    pub monthly_warned: bool,
}

impl RemoteState {
    pub fn new(has_client: bool) -> Self {
        RemoteState {
            has_client,
            ..Default::default()
        }
    }

    /// Python の `remote_enabled` プロパティ。無効化から
    /// DISABLED_RETRY_SECONDS 経っていれば 1 回だけ再試行を許可する
    /// （状態を戻す副作用まで再現）。
    pub fn remote_enabled(&mut self, now_mono: f64) -> bool {
        if !self.has_client {
            return false;
        }
        if self.disabled {
            match self.disabled_at {
                Some(at) if now_mono - at >= DISABLED_RETRY_SECONDS => {
                    self.disabled = false;
                    self.disabled_at = None;
                }
                _ => return false,
            }
        }
        true
    }

    /// Python の `_failed`: 失敗を記録する。戻り値は Python 版が
    /// WARNING ログを出すかどうか（不在系は無効化への遷移時のみ、
    /// その他は初回のみ）。
    pub fn note_failure(&mut self, error_text: &str, now_mono: f64) -> bool {
        if is_missing_error(error_text) {
            let should_log = !self.disabled;
            self.disabled = true;
            self.disabled_at = Some(now_mono);
            self.warned = true;
            should_log
        } else if !self.warned {
            self.warned = true;
            true
        } else {
            false
        }
    }

    /// 月次ビューの読み込み失敗（Python の monthly_top 内）。
    /// 本体の remote_disabled には触らない。戻り値は WARNING を出すか。
    pub fn note_monthly_failure(&mut self) -> bool {
        if self.monthly_warned {
            false
        } else {
            self.monthly_warned = true;
            true
        }
    }

    /// 月次ビューの読み込み成功（次回失敗でまた WARNING を残す）。
    pub fn note_monthly_success(&mut self) {
        self.monthly_warned = false;
    }
}

/// パーティーランキングのメモリ集計（Python の PartyRanking のメモリ部）。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct PartyRanking {
    /// (guild_id, game) -> {user_id: 勝利数}
    pub memory: HashMap<(i64, String), HashMap<i64, i64>>,
    /// (guild_id, "YYYY-MM") -> {user_id: 全ゲーム合計勝利数}
    pub monthly_memory: HashMap<(i64, String), HashMap<i64, i64>>,
    pub remote: RemoteState,
    /// ランキングを記録しているゲーム（各 cog が登録する）。
    pub registered: HashSet<String>,
}

impl PartyRanking {
    pub fn new(has_client: bool) -> Self {
        PartyRanking {
            remote: RemoteState::new(has_client),
            ..Default::default()
        }
    }

    /// 勝利を 1 件記録する（ゲーム別と月次合計の両方へ）。
    /// 対象外のゲーム・ID なしは Python 版どおり無視する。
    /// month は当月の `month_key`。
    pub fn record_win(&mut self, guild_id: i64, user_id: i64, game: &str, month: &str) {
        if !KNOWN_GAMES.contains(&game) || guild_id == 0 || user_id == 0 {
            return;
        }
        *self
            .memory
            .entry((guild_id, game.to_string()))
            .or_default()
            .entry(user_id)
            .or_insert(0) += 1;
        *self
            .monthly_memory
            .entry((guild_id, month.to_string()))
            .or_default()
            .entry(user_id)
            .or_insert(0) += 1;
    }

    /// メモリ集計の上位 [(user_id, 勝利数), ...]（勝利数の多い順、
    /// 同数はユーザー ID 順）。
    pub fn top_memory(&self, guild_id: i64, game: &str, limit: usize) -> Vec<(i64, i64)> {
        let board = self.memory.get(&(guild_id, game.to_string()));
        sort_board(board, limit)
    }

    /// その月の全ゲーム合計勝利数の上位（メモリ集計）。
    pub fn monthly_top_memory(&self, guild_id: i64, month: &str, limit: usize) -> Vec<(i64, i64)> {
        let board = self.monthly_memory.get(&(guild_id, month.to_string()));
        sort_board(board, limit)
    }

    /// ランキング対象ゲームとして登録する（/game のランキングボタン用）。
    pub fn register(&mut self, game: &str) {
        self.registered.insert(game.to_string());
    }

    pub fn is_ranked(&self, game: &str) -> bool {
        self.registered.contains(game)
    }
}

fn sort_board(board: Option<&HashMap<i64, i64>>, limit: usize) -> Vec<(i64, i64)> {
    let mut rows: Vec<(i64, i64)> = board
        .map(|b| b.iter().map(|(uid, wins)| (*uid, *wins)).collect())
        .unwrap_or_default();
    rows.sort_by(|a, b| b.1.cmp(&a.1).then(a.0.cmp(&b.0)));
    rows.truncate(limit);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn month_key_format() {
        assert_eq!(month_key(2026, 11), "2026-11");
        assert_eq!(month_key(2026, 1), "2026-01");
    }

    #[test]
    fn record_win_aggregates_memory_and_monthly() {
        let mut ranking = PartyRanking::new(false);
        ranking.record_win(111, 1001, "jinrou", "2026-11");
        ranking.record_win(111, 1001, "uno", "2026-11");
        ranking.record_win(111, 1002, "jinrou", "2026-11");
        ranking.record_win(111, 1001, "jinrou", "2026-12");
        assert_eq!(
            ranking.top_memory(111, "jinrou", 10),
            vec![(1001, 2), (1002, 1)]
        );
        assert_eq!(ranking.top_memory(111, "uno", 10), vec![(1001, 1)]);
        // 月次は全ゲーム合計
        assert_eq!(
            ranking.monthly_top_memory(111, "2026-11", 10),
            vec![(1001, 2), (1002, 1)]
        );
        assert_eq!(
            ranking.monthly_top_memory(111, "2026-12", 10),
            vec![(1001, 1)]
        );
        assert!(ranking.top_memory(999, "jinrou", 10).is_empty());
    }

    #[test]
    fn record_win_guards_and_tie_order() {
        let mut ranking = PartyRanking::new(false);
        ranking.record_win(111, 1001, "unknown_game", "2026-11");
        ranking.record_win(0, 1001, "jinrou", "2026-11");
        ranking.record_win(111, 0, "jinrou", "2026-11");
        assert!(ranking.top_memory(111, "jinrou", 10).is_empty());
        // 同数はユーザー ID 順、limit で切る
        ranking.record_win(111, 1003, "jinrou", "2026-11");
        ranking.record_win(111, 1001, "jinrou", "2026-11");
        ranking.record_win(111, 1002, "jinrou", "2026-11");
        assert_eq!(
            ranking.top_memory(111, "jinrou", 10),
            vec![(1001, 1), (1002, 1), (1003, 1)]
        );
        assert_eq!(
            ranking.top_memory(111, "jinrou", 2),
            vec![(1001, 1), (1002, 1)]
        );
        assert_eq!(KNOWN_GAMES.len(), 33);
    }

    #[test]
    fn register_and_is_ranked() {
        let mut ranking = PartyRanking::new(false);
        assert!(!ranking.is_ranked("jinrou"));
        ranking.register("jinrou");
        assert!(ranking.is_ranked("jinrou"));
        assert!(!ranking.is_ranked("uno"));
    }

    #[test]
    fn remote_retry_after_disable() {
        let mut state = RemoteState::new(true);
        assert!(state.remote_enabled(1000.0));
        // 不在系エラーで無効化（初回は WARNING あり）
        assert!(state.note_failure("42883 function does not exist", 1000.0));
        assert!(state.disabled);
        assert!(!state.remote_enabled(1000.0));
        assert!(!state.remote_enabled(1299.9));
        // 300 秒経てば再試行を許可する
        assert!(state.remote_enabled(1300.0));
        assert!(!state.disabled);
        // 再び不在系で失敗するとまた無効化し、遷移時なので WARNING あり
        assert!(state.note_failure("PGRST202", 1300.0));
        assert!(state.disabled);
    }

    #[test]
    fn remote_other_failure_warns_once() {
        let mut state = RemoteState::new(true);
        assert!(state.note_failure("connection timeout", 0.0));
        assert!(!state.disabled);
        assert!(!state.note_failure("connection timeout", 1.0));
        // クライアントが無ければ常に無効
        let mut no_client = RemoteState::new(false);
        assert!(!no_client.remote_enabled(0.0));
        // 月次警告は成功でリセットされる
        assert!(state.note_monthly_failure());
        assert!(!state.note_monthly_failure());
        state.note_monthly_success();
        assert!(state.note_monthly_failure());
    }

    #[test]
    fn missing_error_markers() {
        assert!(is_missing_error("RPC_NOT_ALLOWED: foo"));
        assert!(is_missing_error("code 42P01 message"));
        assert!(is_missing_error("Could not find the table"));
        assert!(is_missing_error("relation does not exist"));
        assert!(!is_missing_error("network unreachable"));
    }
}
