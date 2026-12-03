//! ソロゲーム（フラッシュ暗算・数字当て等）と協力ゲームの個人記録。
//! 元: core/game/hub/game_records.py
//!
//! 「自分の記録」だけを持つ軽量ストア（ランキングは持たない）。
//! ここが持つのは読み込み時の clean・記録の集計・表示行の整形まで。
//! JSON 保存（一定件数/時間ごとのバッチフラッシュ、旧保存先からの
//! 移行読み取り）と `*_safely` ラッパ（例外を飲む配線側の都合）は対象外。

use std::collections::HashMap;

use super::{fmt_g, fmt_signed_thousands, fmt_thousands, py_bool, py_float_opt, py_int, Json};

/// フラッシュ暗算の設定を 1 つのキーにする（個数・桁数・間隔）。
pub fn flash_setting_key(count: i64, digits: i64, interval: f64) -> String {
    format!("{}:{}:{}", count, digits, fmt_g(interval))
}

// ---------------------------------------------------------------------
// エントリ型
// ---------------------------------------------------------------------

/// フラッシュ暗算: 設定ごとの記録。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct FlashEntry {
    pub plays: i64,
    pub correct: i64,
    pub best_streak: i64,
    pub streak: i64,
}

/// 数字当て: 通算成績。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct GuessEntry {
    pub plays: i64,
    pub wins: i64,
    pub total_bet: i64,
    pub net: i64,
}

/// タイム記録（マインスイーパー/数独/ノノグラム共通）。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TimedEntry {
    pub plays: i64,
    pub clears: i64,
    pub best_seconds: Option<f64>,
}

/// Wordle デイリー: 1 日分の結果。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct WordleDailyEntry {
    pub guild_id: i64,
    pub attempts: i64,
    pub won: bool,
    pub winning_guess: bool,
}

/// ハイ＆ロー。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HighlowEntry {
    pub plays: i64,
    pub best_streak: i64,
    pub total_correct: i64,
}

/// 2048。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct G2048Entry {
    pub plays: i64,
    pub best_score: i64,
    pub best_tile: i64,
    pub clears: i64,
}

/// 究極の二択。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct TwochoiceEntry {
    pub sessions: i64,
    pub votes: i64,
    pub minority: i64,
}

/// ひとことヒント（justone）。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct JustoneEntry {
    pub plays: i64,
    pub best_successes: i64,
    pub total_successes: i64,
}

/// クリア数だけの協力記録（ito / wirecut）。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ClearsEntry {
    pub plays: i64,
    pub clears: i64,
}

/// スコア系の協力記録（hanabi / yotsuba）。
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct ScoreEntry {
    pub plays: i64,
    pub best_score: i64,
    pub total_score: i64,
}

/// 記録結果（更新後のエントリ＋自己ベスト更新フラグ）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Recorded<T> {
    pub entry: T,
    pub best_updated: bool,
}

// ---------------------------------------------------------------------
// clean（保存 JSON の正規化。Python の _clean_* 群）
// ---------------------------------------------------------------------

fn int_field(entry: &Json, key: &str) -> i64 {
    py_int(entry.get(key), 0)
}

type UserSettings<T> = HashMap<String, HashMap<String, T>>;

/// Python の `_clean_flash`。
pub fn clean_flash(raw: Option<&Json>) -> UserSettings<FlashEntry> {
    let mut out = HashMap::new();
    let Some(users) = raw.and_then(|r| r.as_obj()) else {
        return out;
    };
    for (user_id, settings) in users {
        let Some(settings) = settings.as_obj() else {
            continue;
        };
        let mut cleaned = HashMap::new();
        for (key, entry) in settings {
            if entry.as_obj().is_some() {
                cleaned.insert(
                    key.clone(),
                    FlashEntry {
                        plays: int_field(entry, "plays"),
                        correct: int_field(entry, "correct"),
                        best_streak: int_field(entry, "best_streak"),
                        streak: int_field(entry, "streak"),
                    },
                );
            }
        }
        out.insert(user_id.clone(), cleaned);
    }
    out
}

/// Python の `_clean_sweeper` / `_clean_sudoku`（同一形）。
/// best_seconds は `float(best) if best else None`（0 は None になる）。
pub fn clean_timed(raw: Option<&Json>) -> UserSettings<TimedEntry> {
    let mut out = HashMap::new();
    let Some(users) = raw.and_then(|r| r.as_obj()) else {
        return out;
    };
    for (user_id, difficulties) in users {
        let Some(difficulties) = difficulties.as_obj() else {
            continue;
        };
        let mut cleaned = HashMap::new();
        for (key, entry) in difficulties {
            if entry.as_obj().is_some() {
                cleaned.insert(
                    key.clone(),
                    TimedEntry {
                        plays: int_field(entry, "plays"),
                        clears: int_field(entry, "clears"),
                        best_seconds: py_float_opt(entry.get("best_seconds")),
                    },
                );
            }
        }
        out.insert(user_id.clone(), cleaned);
    }
    out
}

/// Python の `_clean_wordle_daily`。
pub fn clean_wordle_daily(raw: Option<&Json>) -> UserSettings<WordleDailyEntry> {
    let mut out = HashMap::new();
    let Some(days) = raw.and_then(|r| r.as_obj()) else {
        return out;
    };
    for (date_key, users) in days {
        let Some(users) = users.as_obj() else {
            continue;
        };
        let mut cleaned = HashMap::new();
        for (user_id, entry) in users {
            if entry.as_obj().is_some() {
                cleaned.insert(
                    user_id.clone(),
                    WordleDailyEntry {
                        guild_id: int_field(entry, "guild_id"),
                        attempts: int_field(entry, "attempts"),
                        won: py_bool(entry.get("won")),
                        winning_guess: py_bool(entry.get("winning_guess")),
                    },
                );
            }
        }
        out.insert(date_key.clone(), cleaned);
    }
    out
}

/// Python の `_clean_guess`。
pub fn clean_guess(raw: Option<&Json>) -> HashMap<String, GuessEntry> {
    let mut out = HashMap::new();
    if let Some(users) = raw.and_then(|r| r.as_obj()) {
        for (user_id, entry) in users {
            if entry.as_obj().is_some() {
                out.insert(
                    user_id.clone(),
                    GuessEntry {
                        plays: int_field(entry, "plays"),
                        wins: int_field(entry, "wins"),
                        total_bet: int_field(entry, "total_bet"),
                        net: int_field(entry, "net"),
                    },
                );
            }
        }
    }
    out
}

/// Python の `_clean_highlow`。
pub fn clean_highlow(raw: Option<&Json>) -> HashMap<String, HighlowEntry> {
    let mut out = HashMap::new();
    if let Some(users) = raw.and_then(|r| r.as_obj()) {
        for (user_id, entry) in users {
            if entry.as_obj().is_some() {
                out.insert(
                    user_id.clone(),
                    HighlowEntry {
                        plays: int_field(entry, "plays"),
                        best_streak: int_field(entry, "best_streak"),
                        total_correct: int_field(entry, "total_correct"),
                    },
                );
            }
        }
    }
    out
}

/// Python の `_clean_g2048`。
pub fn clean_g2048(raw: Option<&Json>) -> HashMap<String, G2048Entry> {
    let mut out = HashMap::new();
    if let Some(users) = raw.and_then(|r| r.as_obj()) {
        for (user_id, entry) in users {
            if entry.as_obj().is_some() {
                out.insert(
                    user_id.clone(),
                    G2048Entry {
                        plays: int_field(entry, "plays"),
                        best_score: int_field(entry, "best_score"),
                        best_tile: int_field(entry, "best_tile"),
                        clears: int_field(entry, "clears"),
                    },
                );
            }
        }
    }
    out
}

/// Python の `_clean_twochoice`。
pub fn clean_twochoice(raw: Option<&Json>) -> HashMap<String, TwochoiceEntry> {
    let mut out = HashMap::new();
    if let Some(users) = raw.and_then(|r| r.as_obj()) {
        for (user_id, entry) in users {
            if entry.as_obj().is_some() {
                out.insert(
                    user_id.clone(),
                    TwochoiceEntry {
                        sessions: int_field(entry, "sessions"),
                        votes: int_field(entry, "votes"),
                        minority: int_field(entry, "minority"),
                    },
                );
            }
        }
    }
    out
}

/// Python の `_clean_coop`: 指定フィールドだけを int で拾う。
pub fn clean_coop(raw: Option<&Json>, fields: &[&str]) -> HashMap<String, HashMap<String, i64>> {
    let mut out = HashMap::new();
    if let Some(users) = raw.and_then(|r| r.as_obj()) {
        for (user_id, entry) in users {
            if entry.as_obj().is_some() {
                out.insert(
                    user_id.clone(),
                    fields
                        .iter()
                        .map(|f| (f.to_string(), int_field(entry, f)))
                        .collect(),
                );
            }
        }
    }
    out
}

fn coop_get(map: &HashMap<String, HashMap<String, i64>>, user: &str, field: &str) -> i64 {
    map.get(user)
        .and_then(|e| e.get(field))
        .copied()
        .unwrap_or(0)
}

// ---------------------------------------------------------------------
// ストア
// ---------------------------------------------------------------------

/// 全セクションの記録データ。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct RecordsData {
    pub flash: UserSettings<FlashEntry>,
    pub guess: HashMap<String, GuessEntry>,
    pub sweeper: UserSettings<TimedEntry>,
    pub wordle_daily: UserSettings<WordleDailyEntry>,
    pub highlow: HashMap<String, HighlowEntry>,
    pub g2048: HashMap<String, G2048Entry>,
    pub sudoku: UserSettings<TimedEntry>,
    pub nonogram: UserSettings<TimedEntry>,
    pub twochoice: HashMap<String, TwochoiceEntry>,
    pub justone: HashMap<String, JustoneEntry>,
    pub ito: HashMap<String, ClearsEntry>,
    pub hanabi: HashMap<String, ScoreEntry>,
    pub wirecut: HashMap<String, ClearsEntry>,
    pub yotsuba: HashMap<String, ScoreEntry>,
}

/// ソロ/協力ゲーム記録のメモリストア（Python の GameRecordsStore）。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct GameRecordsStore {
    pub data: RecordsData,
}

impl GameRecordsStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 保存 JSON の読み込み（Python の `_load`）。
    pub fn from_json(raw: &Json) -> Self {
        let get = |key: &str| raw.get(key);
        let justone = clean_coop(
            get("justone"),
            &["plays", "best_successes", "total_successes"],
        );
        let ito = clean_coop(get("ito"), &["plays", "clears"]);
        let hanabi = clean_coop(get("hanabi"), &["plays", "best_score", "total_score"]);
        let wirecut = clean_coop(get("wirecut"), &["plays", "clears"]);
        let yotsuba = clean_coop(get("yotsuba"), &["plays", "best_score", "total_score"]);
        GameRecordsStore {
            data: RecordsData {
                flash: clean_flash(get("flash")),
                guess: clean_guess(get("guess")),
                sweeper: clean_timed(get("sweeper")),
                wordle_daily: clean_wordle_daily(get("wordle_daily")),
                highlow: clean_highlow(get("highlow")),
                g2048: clean_g2048(get("g2048")),
                sudoku: clean_timed(get("sudoku")),
                nonogram: clean_timed(get("nonogram")),
                twochoice: clean_twochoice(get("twochoice")),
                justone: justone
                    .keys()
                    .map(|u| {
                        (
                            u.clone(),
                            JustoneEntry {
                                plays: coop_get(&justone, u, "plays"),
                                best_successes: coop_get(&justone, u, "best_successes"),
                                total_successes: coop_get(&justone, u, "total_successes"),
                            },
                        )
                    })
                    .collect(),
                ito: ito
                    .keys()
                    .map(|u| {
                        (
                            u.clone(),
                            ClearsEntry {
                                plays: coop_get(&ito, u, "plays"),
                                clears: coop_get(&ito, u, "clears"),
                            },
                        )
                    })
                    .collect(),
                hanabi: hanabi
                    .keys()
                    .map(|u| {
                        (
                            u.clone(),
                            ScoreEntry {
                                plays: coop_get(&hanabi, u, "plays"),
                                best_score: coop_get(&hanabi, u, "best_score"),
                                total_score: coop_get(&hanabi, u, "total_score"),
                            },
                        )
                    })
                    .collect(),
                wirecut: wirecut
                    .keys()
                    .map(|u| {
                        (
                            u.clone(),
                            ClearsEntry {
                                plays: coop_get(&wirecut, u, "plays"),
                                clears: coop_get(&wirecut, u, "clears"),
                            },
                        )
                    })
                    .collect(),
                yotsuba: yotsuba
                    .keys()
                    .map(|u| {
                        (
                            u.clone(),
                            ScoreEntry {
                                plays: coop_get(&yotsuba, u, "plays"),
                                best_score: coop_get(&yotsuba, u, "best_score"),
                                total_score: coop_get(&yotsuba, u, "total_score"),
                            },
                        )
                    })
                    .collect(),
            },
        }
    }

    // ------------------------------------------------------------ フラッシュ暗算
    /// 1 プレイ分を記録し、更新後の記録（best_updated 付き）を返す。
    pub fn record_flash(
        &mut self,
        user_id: i64,
        count: i64,
        digits: i64,
        interval: f64,
        correct: bool,
    ) -> Recorded<FlashEntry> {
        let key = flash_setting_key(count, digits, interval);
        let entry = self
            .data
            .flash
            .entry(user_id.to_string())
            .or_default()
            .entry(key)
            .or_default();
        entry.plays += 1;
        let mut best_updated = false;
        if correct {
            entry.correct += 1;
            entry.streak += 1;
            if entry.streak > entry.best_streak {
                entry.best_streak = entry.streak;
                best_updated = true;
            }
        } else {
            entry.streak = 0;
        }
        Recorded {
            entry: *entry,
            best_updated,
        }
    }

    pub fn get_flash(
        &self,
        user_id: i64,
        count: i64,
        digits: i64,
        interval: f64,
    ) -> Option<FlashEntry> {
        let key = flash_setting_key(count, digits, interval);
        self.data
            .flash
            .get(&user_id.to_string())
            .and_then(|settings| settings.get(&key))
            .copied()
    }

    // ------------------------------------------------------------ 数字当て
    /// 1 プレイ分を記録し、更新後の通算成績を返す。
    /// delta は残高への実際の増減。
    pub fn record_guess(&mut self, user_id: i64, bet: i64, won: bool, delta: i64) -> GuessEntry {
        let entry = self.data.guess.entry(user_id.to_string()).or_default();
        entry.plays += 1;
        entry.wins += won as i64;
        entry.total_bet += bet;
        entry.net += delta;
        *entry
    }

    pub fn get_guess(&self, user_id: i64) -> Option<GuessEntry> {
        self.data.guess.get(&user_id.to_string()).copied()
    }

    // ------------------------------------------------------------ ハイ＆ロー
    /// 1 プレイ（ゲームオーバーまで）を記録する。streak は連続正解数。
    pub fn record_highlow(&mut self, user_id: i64, streak: i64) -> Recorded<HighlowEntry> {
        let entry = self.data.highlow.entry(user_id.to_string()).or_default();
        entry.plays += 1;
        entry.total_correct += streak;
        let best_updated = streak > entry.best_streak;
        if best_updated {
            entry.best_streak = streak;
        }
        Recorded {
            entry: *entry,
            best_updated,
        }
    }

    pub fn get_highlow(&self, user_id: i64) -> Option<HighlowEntry> {
        self.data.highlow.get(&user_id.to_string()).copied()
    }

    // ------------------------------------------------------------ 2048
    /// 1 プレイの終了を記録する。2048 タイル到達で clears が増える。
    pub fn record_2048(&mut self, user_id: i64, score: i64, max_tile: i64) -> Recorded<G2048Entry> {
        let entry = self.data.g2048.entry(user_id.to_string()).or_default();
        entry.plays += 1;
        if max_tile >= 2048 {
            entry.clears += 1;
        }
        let best_updated = score > entry.best_score;
        if best_updated {
            entry.best_score = score;
        }
        if max_tile > entry.best_tile {
            entry.best_tile = max_tile;
        }
        Recorded {
            entry: *entry,
            best_updated,
        }
    }

    pub fn get_2048(&self, user_id: i64) -> Option<G2048Entry> {
        self.data.g2048.get(&user_id.to_string()).copied()
    }

    // ------------------------------------------------------------ タイム記録
    fn record_timed(
        section: &mut UserSettings<TimedEntry>,
        user_id: i64,
        key: &str,
        cleared: bool,
        seconds: Option<f64>,
    ) -> Recorded<TimedEntry> {
        let entry = section
            .entry(user_id.to_string())
            .or_default()
            .entry(key.to_string())
            .or_default();
        entry.plays += 1;
        let mut best_updated = false;
        if cleared {
            entry.clears += 1;
            if let Some(seconds) = seconds {
                if entry.best_seconds.is_none_or(|best| seconds < best) {
                    entry.best_seconds = Some(seconds);
                    best_updated = true;
                }
            }
        }
        Recorded {
            entry: *entry,
            best_updated,
        }
    }

    fn get_timed(
        section: &UserSettings<TimedEntry>,
        user_id: i64,
        key: &str,
    ) -> Option<TimedEntry> {
        section
            .get(&user_id.to_string())
            .and_then(|difficulties| difficulties.get(key))
            .copied()
    }

    pub fn record_sudoku(
        &mut self,
        user_id: i64,
        difficulty: &str,
        cleared: bool,
        seconds: Option<f64>,
    ) -> Recorded<TimedEntry> {
        Self::record_timed(&mut self.data.sudoku, user_id, difficulty, cleared, seconds)
    }

    pub fn get_sudoku(&self, user_id: i64, difficulty: &str) -> Option<TimedEntry> {
        Self::get_timed(&self.data.sudoku, user_id, difficulty)
    }

    pub fn record_nonogram(
        &mut self,
        user_id: i64,
        size: &str,
        cleared: bool,
        seconds: Option<f64>,
    ) -> Recorded<TimedEntry> {
        Self::record_timed(&mut self.data.nonogram, user_id, size, cleared, seconds)
    }

    pub fn get_nonogram(&self, user_id: i64, size: &str) -> Option<TimedEntry> {
        Self::get_timed(&self.data.nonogram, user_id, size)
    }

    pub fn record_sweeper(
        &mut self,
        user_id: i64,
        difficulty: &str,
        cleared: bool,
        seconds: Option<f64>,
    ) -> Recorded<TimedEntry> {
        Self::record_timed(
            &mut self.data.sweeper,
            user_id,
            difficulty,
            cleared,
            seconds,
        )
    }

    pub fn get_sweeper(&self, user_id: i64, difficulty: &str) -> Option<TimedEntry> {
        Self::get_timed(&self.data.sweeper, user_id, difficulty)
    }

    // ------------------------------------------------------------ 究極の二択
    /// 1 セッションへの参加（投票 votes 回・少数派 minority 回）を記録する。
    pub fn record_twochoice(&mut self, user_id: i64, votes: i64, minority: i64) -> TwochoiceEntry {
        let entry = self.data.twochoice.entry(user_id.to_string()).or_default();
        entry.sessions += 1;
        entry.votes += votes;
        entry.minority += minority;
        *entry
    }

    pub fn get_twochoice(&self, user_id: i64) -> Option<TwochoiceEntry> {
        self.data.twochoice.get(&user_id.to_string()).copied()
    }

    // ------------------------------------------------------------ Wordle デイリー
    /// デイリー記録の優劣: 勝ち > 負け、同条件なら手数が少ない方。
    fn daily_better(new: &WordleDailyEntry, old: &WordleDailyEntry) -> bool {
        if new.won != old.won {
            return new.won;
        }
        new.attempts < old.attempts
    }

    /// その日のデイリー結果を記録する（同じ日は良い方の結果だけ残す）。
    /// 戻り値は残った方の記録。
    pub fn record_wordle_daily(
        &mut self,
        user_id: i64,
        guild_id: i64,
        date_key: &str,
        attempts: i64,
        won: bool,
        winning_guess: bool,
    ) -> WordleDailyEntry {
        let new = WordleDailyEntry {
            guild_id,
            attempts,
            won,
            winning_guess,
        };
        let day = self
            .data
            .wordle_daily
            .entry(date_key.to_string())
            .or_default();
        match day.get(&user_id.to_string()) {
            Some(old) if !Self::daily_better(&new, old) => *old,
            _ => {
                day.insert(user_id.to_string(), new);
                new
            }
        }
    }

    /// その日の記録 [(user_id, entry), ...]（勝ち→手数少ない順）。
    /// guild_id を渡すとそのギルドの記録だけに絞る。
    pub fn wordle_daily_for(
        &self,
        date_key: &str,
        guild_id: Option<i64>,
    ) -> Vec<(i64, WordleDailyEntry)> {
        let mut rows: Vec<(i64, WordleDailyEntry)> = Vec::new();
        if let Some(day) = self.data.wordle_daily.get(date_key) {
            for (uid, entry) in day {
                if guild_id.is_none_or(|g| entry.guild_id == g) {
                    if let Ok(uid) = uid.parse::<i64>() {
                        rows.push((uid, *entry));
                    }
                }
            }
        }
        rows.sort_by(|a, b| {
            b.1.won
                .cmp(&a.1.won)
                .then(a.1.attempts.cmp(&b.1.attempts))
                .then(a.0.cmp(&b.0))
        });
        rows
    }

    // ------------------------------------------------------------ 協力系
    /// ひとことヒント: 1 セッションの成功数を記録（チーム全員に同じ結果）。
    pub fn record_justone(&mut self, user_id: i64, successes: i64) -> Recorded<JustoneEntry> {
        let entry = self.data.justone.entry(user_id.to_string()).or_default();
        entry.plays += 1;
        entry.total_successes += successes;
        let best_updated = successes > entry.best_successes;
        if best_updated {
            entry.best_successes = successes;
        }
        Recorded {
            entry: *entry,
            best_updated,
        }
    }

    pub fn get_justone(&self, user_id: i64) -> Option<JustoneEntry> {
        self.data.justone.get(&user_id.to_string()).copied()
    }

    /// たとえナンバー: テーマ成功数（clears/rounds）を記録。
    /// Python 版どおり rounds は記録に使わない（plays と clears のみ）。
    pub fn record_ito(&mut self, user_id: i64, clears: i64, rounds: i64) -> ClearsEntry {
        let _ = rounds;
        let entry = self.data.ito.entry(user_id.to_string()).or_default();
        entry.plays += 1;
        entry.clears += clears;
        *entry
    }

    pub fn get_ito(&self, user_id: i64) -> Option<ClearsEntry> {
        self.data.ito.get(&user_id.to_string()).copied()
    }

    /// 花火大会: 完成スコアを記録（チーム全員に同じ結果）。
    pub fn record_hanabi(&mut self, user_id: i64, score: i64) -> Recorded<ScoreEntry> {
        let entry = self.data.hanabi.entry(user_id.to_string()).or_default();
        entry.plays += 1;
        entry.total_score += score;
        let best_updated = score > entry.best_score;
        if best_updated {
            entry.best_score = score;
        }
        Recorded {
            entry: *entry,
            best_updated,
        }
    }

    pub fn get_hanabi(&self, user_id: i64) -> Option<ScoreEntry> {
        self.data.hanabi.get(&user_id.to_string()).copied()
    }

    /// 爆弾処理班: 挑戦回数とクリア回数を記録（チーム全員に同じ結果）。
    pub fn record_wirecut(&mut self, user_id: i64, cleared: bool) -> ClearsEntry {
        let entry = self.data.wirecut.entry(user_id.to_string()).or_default();
        entry.plays += 1;
        if cleared {
            entry.clears += 1;
        }
        *entry
    }

    pub fn get_wirecut(&self, user_id: i64) -> Option<ClearsEntry> {
        self.data.wirecut.get(&user_id.to_string()).copied()
    }

    /// よつば合わせ: チームスコアを記録（チーム全員に同じ結果）。
    pub fn record_yotsuba(&mut self, user_id: i64, score: i64) -> Recorded<ScoreEntry> {
        let entry = self.data.yotsuba.entry(user_id.to_string()).or_default();
        entry.plays += 1;
        entry.total_score += score;
        let best_updated = score > entry.best_score;
        if best_updated {
            entry.best_score = score;
        }
        Recorded {
            entry: *entry,
            best_updated,
        }
    }

    pub fn get_yotsuba(&self, user_id: i64) -> Option<ScoreEntry> {
        self.data.yotsuba.get(&user_id.to_string()).copied()
    }
}

// ---------------------------------------------------------------------
// 表示ヘルパ
// ---------------------------------------------------------------------

/// フラッシュ暗算の結果に付ける、自分の記録の 1 行。
pub fn format_flash_line(
    entry: &FlashEntry,
    best_updated: bool,
    count: i64,
    digits: i64,
    interval: f64,
) -> String {
    let rate = if entry.plays != 0 {
        entry.correct as f64 * 100.0 / entry.plays as f64
    } else {
        0.0
    };
    let mut line = format!(
        "📊 この設定（{}個・{}桁・{}秒）の記録: {}回中{}回正解（正答率 {:.0}%）／連続正解ベスト {}回",
        count,
        digits,
        fmt_g(interval),
        entry.plays,
        entry.correct,
        rate,
        entry.best_streak
    );
    if best_updated {
        line += " 🎉 連続正解の自己ベスト更新！";
    }
    line
}

/// 数字当ての結果に付ける、自分の通算成績の 1 行。
pub fn format_guess_stats(entry: &GuessEntry) -> String {
    let rate = if entry.plays != 0 {
        entry.wins as f64 * 100.0 / entry.plays as f64
    } else {
        0.0
    };
    format!(
        "{}回中{}勝（勝率 {:.0}%）／総収支 {} ago／総賭け額 {} ago",
        entry.plays,
        entry.wins,
        rate,
        fmt_signed_thousands(entry.net),
        fmt_thousands(entry.total_bet)
    )
}

/// マインスイーパーの結果に付ける、自分の記録の 1 行。
pub fn format_sweeper_line(
    entry: &TimedEntry,
    best_updated: bool,
    difficulty_label: &str,
) -> String {
    format_timed_line(entry, best_updated, difficulty_label)
}

/// ハイ＆ローの結果に付ける、自分の記録の 1 行。
pub fn format_highlow_line(entry: &HighlowEntry, best_updated: bool, streak: i64) -> String {
    let mut line = format!(
        "📊 今回: 連続{}回正解／通算 {}プレイ・連続正解ベスト {}回",
        streak, entry.plays, entry.best_streak
    );
    if best_updated {
        line += " 🎉 連続正解の自己ベスト更新！";
    }
    line
}

/// 2048 の結果に付ける、自分の記録の 1 行。
pub fn format_2048_line(
    entry: &G2048Entry,
    best_updated: bool,
    score: i64,
    max_tile: i64,
) -> String {
    let mut line = format!(
        "📊 今回: スコア {}・最大タイル {}／ベストスコア {}・最大タイル記録 {}（{}プレイ）",
        score, max_tile, entry.best_score, entry.best_tile, entry.plays
    );
    if best_updated {
        line += " 🎉 スコアの自己ベスト更新！";
    }
    line
}

/// 数独・ノノグラム（とマインスイーパー）の結果に付ける、自分の記録の 1 行。
pub fn format_timed_line(entry: &TimedEntry, best_updated: bool, label: &str) -> String {
    // Python 版は `f"{best:.1f}秒" if best else "―"`（0.0 は falsy で ―）
    let best_text = match entry.best_seconds {
        Some(best) if best != 0.0 => format!("{:.1}秒", best),
        _ => "―".to_string(),
    };
    let mut line = format!(
        "📊 {}の記録: {}回中{}回クリア／ベストタイム {}",
        label, entry.plays, entry.clears, best_text
    );
    if best_updated {
        line += " 🎉 ベストタイム更新！";
    }
    line
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn setting_key_matches_python() {
        assert_eq!(flash_setting_key(5, 2, 0.5), "5:2:0.5");
        assert_eq!(flash_setting_key(10, 3, 1.0), "10:3:1");
        assert_eq!(flash_setting_key(3, 1, 1.5), "3:1:1.5");
        assert_eq!(flash_setting_key(3, 1, 0.25), "3:1:0.25");
        assert_eq!(flash_setting_key(3, 1, 2.0), "3:1:2");
    }

    #[test]
    fn flash_records_match_python() {
        let mut store = GameRecordsStore::new();
        let r = store.record_flash(100, 5, 2, 0.5, true);
        assert_eq!(
            r,
            Recorded {
                entry: FlashEntry {
                    plays: 1,
                    correct: 1,
                    best_streak: 1,
                    streak: 1
                },
                best_updated: true,
            }
        );
        let r = store.record_flash(100, 5, 2, 0.5, true);
        assert_eq!(r.entry.best_streak, 2);
        assert!(r.best_updated);
        let r = store.record_flash(100, 5, 2, 0.5, false);
        assert_eq!(
            r.entry,
            FlashEntry {
                plays: 3,
                correct: 2,
                best_streak: 2,
                streak: 0
            }
        );
        assert!(!r.best_updated);
        assert_eq!(store.get_flash(100, 5, 2, 0.5), Some(r.entry));
        assert_eq!(store.get_flash(100, 5, 2, 1.0), None);
    }

    #[test]
    fn guess_and_formats_match_python() {
        let mut store = GameRecordsStore::new();
        store.record_guess(100, 500, true, 900);
        let e = store.record_guess(100, 300, false, -300);
        assert_eq!(
            e,
            GuessEntry {
                plays: 2,
                wins: 1,
                total_bet: 800,
                net: 600
            }
        );
        assert_eq!(
            format_guess_stats(&e),
            "2回中1勝（勝率 50%）／総収支 +600 ago／総賭け額 800 ago"
        );
        assert_eq!(
            format_guess_stats(&GuessEntry {
                plays: 4,
                wins: 1,
                total_bet: 2000000,
                net: -1234567
            }),
            "4回中1勝（勝率 25%）／総収支 -1,234,567 ago／総賭け額 2,000,000 ago"
        );
        assert_eq!(
            format_guess_stats(&GuessEntry::default()),
            "0回中0勝（勝率 0%）／総収支 +0 ago／総賭け額 0 ago"
        );
    }

    #[test]
    fn highlow_and_2048_match_python() {
        let mut store = GameRecordsStore::new();
        let r = store.record_highlow(100, 7);
        assert_eq!(
            r,
            Recorded {
                entry: HighlowEntry {
                    plays: 1,
                    best_streak: 7,
                    total_correct: 7
                },
                best_updated: true,
            }
        );
        let r = store.record_highlow(100, 3);
        assert_eq!(r.entry.total_correct, 10);
        assert!(!r.best_updated);
        assert_eq!(
            format_highlow_line(&r.entry, false, 3),
            "📊 今回: 連続3回正解／通算 2プレイ・連続正解ベスト 7回"
        );
        let r = store.record_2048(100, 12000, 1024);
        assert_eq!(r.entry.clears, 0);
        assert!(r.best_updated);
        let r = store.record_2048(100, 9000, 2048);
        assert_eq!(
            r.entry,
            G2048Entry {
                plays: 2,
                best_score: 12000,
                best_tile: 2048,
                clears: 1
            }
        );
        assert!(!r.best_updated);
        assert_eq!(
            format_2048_line(&r.entry, true, 9000, 2048),
            "📊 今回: スコア 9000・最大タイル 2048／ベストスコア 12000・最大タイル記録 2048（2プレイ） 🎉 スコアの自己ベスト更新！"
        );
    }

    #[test]
    fn timed_records_match_python() {
        let mut store = GameRecordsStore::new();
        let r = store.record_sudoku(100, "normal", true, Some(95.25));
        assert_eq!(
            r,
            Recorded {
                entry: TimedEntry {
                    plays: 1,
                    clears: 1,
                    best_seconds: Some(95.25)
                },
                best_updated: true,
            }
        );
        let r = store.record_sudoku(100, "normal", true, Some(120.0));
        assert!(!r.best_updated);
        assert_eq!(r.entry.best_seconds, Some(95.25));
        let r = store.record_sudoku(100, "normal", false, None);
        assert_eq!(r.entry.plays, 3);
        assert_eq!(r.entry.clears, 2);
        assert_eq!(
            format_timed_line(&r.entry, false, "数独（ふつう）"),
            "📊 数独（ふつう）の記録: 3回中2回クリア／ベストタイム 95.2秒"
        );
        let r = store.record_sweeper(100, "easy", true, Some(45.5));
        assert!(r.best_updated);
        let r = store.record_sweeper(100, "easy", false, None);
        assert_eq!(
            format_sweeper_line(&r.entry, true, "初級"),
            "📊 初級の記録: 2回中1回クリア／ベストタイム 45.5秒 🎉 ベストタイム更新！"
        );
        assert_eq!(
            format_sweeper_line(
                &TimedEntry {
                    plays: 2,
                    clears: 0,
                    best_seconds: None
                },
                false,
                "上級"
            ),
            "📊 上級の記録: 2回中0回クリア／ベストタイム ―"
        );
        let r = store.record_nonogram(100, "10x10", true, Some(61.5));
        assert_eq!(r.entry.best_seconds, Some(61.5));
        assert_eq!(store.get_nonogram(100, "10x10"), Some(r.entry));
    }

    #[test]
    fn coop_records_match_python() {
        let mut store = GameRecordsStore::new();
        assert_eq!(
            store.record_twochoice(100, 8, 3),
            TwochoiceEntry {
                sessions: 1,
                votes: 8,
                minority: 3
            }
        );
        let r = store.record_justone(100, 5);
        assert_eq!(
            r,
            Recorded {
                entry: JustoneEntry {
                    plays: 1,
                    best_successes: 5,
                    total_successes: 5
                },
                best_updated: true,
            }
        );
        let r = store.record_justone(100, 2);
        assert_eq!(r.entry.total_successes, 7);
        assert!(!r.best_updated);
        assert_eq!(
            store.record_ito(100, 3, 5),
            ClearsEntry {
                plays: 1,
                clears: 3
            }
        );
        let r = store.record_hanabi(100, 21);
        assert_eq!(
            r.entry,
            ScoreEntry {
                plays: 1,
                best_score: 21,
                total_score: 21
            }
        );
        assert!(r.best_updated);
        assert_eq!(
            store.record_wirecut(100, true),
            ClearsEntry {
                plays: 1,
                clears: 1
            }
        );
        let r = store.record_yotsuba(100, 17);
        assert_eq!(r.entry.best_score, 17);
        assert!(r.best_updated);
    }

    #[test]
    fn wordle_daily_keeps_better_result() {
        let mut store = GameRecordsStore::new();
        let e = store.record_wordle_daily(100, 555, "2026-11-06", 4, true, false);
        assert_eq!(e.attempts, 4);
        // 悪い結果では置き換わらない
        let e = store.record_wordle_daily(100, 555, "2026-11-06", 5, true, false);
        assert_eq!(e.attempts, 4);
        // 良い結果で置き換わる
        let e = store.record_wordle_daily(100, 555, "2026-11-06", 3, true, false);
        assert_eq!(e.attempts, 3);
        // 負けは勝ちに勝てない
        let e = store.record_wordle_daily(100, 555, "2026-11-06", 1, false, false);
        assert!(e.won);
        store.record_wordle_daily(101, 555, "2026-11-06", 6, false, false);
        store.record_wordle_daily(102, 777, "2026-11-06", 2, true, false);
        let rows = store.wordle_daily_for("2026-11-06", None);
        let ids: Vec<i64> = rows.iter().map(|r| r.0).collect();
        assert_eq!(ids, vec![102, 100, 101]);
        let rows = store.wordle_daily_for("2026-11-06", Some(555));
        let ids: Vec<i64> = rows.iter().map(|r| r.0).collect();
        assert_eq!(ids, vec![100, 101]);
        assert!(store.wordle_daily_for("2026-01-01", None).is_empty());
    }

    #[test]
    fn format_flash_line_matches_python() {
        let entry = FlashEntry {
            plays: 3,
            correct: 2,
            best_streak: 2,
            streak: 0,
        };
        assert_eq!(
            format_flash_line(&entry, true, 5, 2, 0.5),
            "📊 この設定（5個・2桁・0.5秒）の記録: 3回中2回正解（正答率 67%）／連続正解ベスト 2回 🎉 連続正解の自己ベスト更新！"
        );
        assert_eq!(
            format_flash_line(
                &FlashEntry {
                    plays: 3,
                    correct: 1,
                    best_streak: 2,
                    streak: 0
                },
                false,
                10,
                3,
                1.0
            ),
            "📊 この設定（10個・3桁・1秒）の記録: 3回中1回正解（正答率 33%）／連続正解ベスト 2回"
        );
        assert_eq!(
            format_flash_line(&FlashEntry::default(), false, 5, 2, 0.5),
            "📊 この設定（5個・2桁・0.5秒）の記録: 0回中0回正解（正答率 0%）／連続正解ベスト 0回"
        );
    }

    #[test]
    fn cleaners_match_python() {
        // _clean_flash: float は切り捨て、文字列数値も受理、bool は 1。
        // settings が dict でないユーザーは丸ごと落ち、entry が dict で
        // ないキーは落ちるがユーザー自体は残る。
        let raw = obj(vec![
            (
                "u1",
                obj(vec![(
                    "5:2:0.5",
                    obj(vec![
                        ("plays", Json::Num(3.9)),
                        ("correct", Json::Str("2".into())),
                        ("best_streak", Json::Null),
                        ("streak", Json::Bool(true)),
                    ]),
                )]),
            ),
            ("u2", Json::Str("x".into())),
            ("u3", obj(vec![("k", Json::Str("notdict".into()))])),
        ]);
        let cleaned = clean_flash(Some(&raw));
        assert_eq!(cleaned.len(), 2);
        assert_eq!(
            cleaned["u1"]["5:2:0.5"],
            FlashEntry {
                plays: 3,
                correct: 2,
                best_streak: 0,
                streak: 1
            }
        );
        assert!(cleaned["u3"].is_empty());
        // _clean_sweeper: best_seconds の 0 は None、int は float 化
        let raw = obj(vec![
            (
                "u1",
                obj(vec![(
                    "easy",
                    obj(vec![
                        ("plays", Json::Int(2)),
                        ("clears", Json::Int(1)),
                        ("best_seconds", Json::Int(0)),
                    ]),
                )]),
            ),
            (
                "u2",
                obj(vec![(
                    "easy",
                    obj(vec![
                        ("plays", Json::Int(1)),
                        ("clears", Json::Int(0)),
                        ("best_seconds", Json::Int(45)),
                    ]),
                )]),
            ),
        ]);
        let cleaned = clean_timed(Some(&raw));
        assert_eq!(cleaned["u1"]["easy"].best_seconds, None);
        assert_eq!(cleaned["u2"]["easy"].best_seconds, Some(45.0));
        // _clean_wordle_daily: guild_id の文字列数値、won の truthy 判定
        let raw = obj(vec![(
            "2026-11-06",
            obj(vec![(
                "100",
                obj(vec![
                    ("guild_id", Json::Str("555".into())),
                    ("attempts", Json::Int(4)),
                    ("won", Json::Int(1)),
                    ("winning_guess", Json::Int(0)),
                ]),
            )]),
        )]);
        let cleaned = clean_wordle_daily(Some(&raw));
        assert_eq!(
            cleaned["2026-11-06"]["100"],
            WordleDailyEntry {
                guild_id: 555,
                attempts: 4,
                won: true,
                winning_guess: false
            }
        );
        // _clean_coop: 指定フィールドだけ拾う
        let raw = obj(vec![(
            "u",
            obj(vec![
                ("plays", Json::Int(2)),
                ("clears", Json::Int(1)),
                ("zzz", Json::Int(9)),
            ]),
        )]);
        let cleaned = clean_coop(Some(&raw), &["plays", "clears"]);
        assert_eq!(cleaned["u"].len(), 2);
        assert_eq!(cleaned["u"]["plays"], 2);
        assert_eq!(cleaned["u"]["clears"], 1);
        // from_json: セクションが無ければ空、壊れた最上位でも空
        assert_eq!(
            GameRecordsStore::from_json(&Json::Null),
            GameRecordsStore::new()
        );
        let store = GameRecordsStore::from_json(&obj(vec![(
            "guess",
            obj(vec![(
                "100",
                obj(vec![
                    ("plays", Json::Int(2)),
                    ("wins", Json::Int(1)),
                    ("total_bet", Json::Int(800)),
                    ("net", Json::Int(600)),
                ]),
            )]),
        )]));
        assert_eq!(
            store.get_guess(100),
            Some(GuessEntry {
                plays: 2,
                wins: 1,
                total_bet: 800,
                net: 600
            })
        );
    }
}
