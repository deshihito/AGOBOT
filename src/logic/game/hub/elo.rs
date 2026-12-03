//! ボードゲーム（将棋・チェス・オセロ等）の汎用 Elo レート。
//! 元: core/game/hub/elo.py
//!
//! 方式は Python 版どおり: 初期レート 1500、K=32、
//! 期待勝率 = 1 / (1 + 10 ** ((相手 - 自分) / 400))。
//! 対象は対人戦のみ。引き分けはスコア 0.5 同士で計算する。
//!
//! ここが持つのは計算とメモリ上のストア集計まで。JSON 保存
//! （原子的な書き出し・旧保存先からの移行読み取り）は対象外。
//! ストアのキーは Python 版どおり "{guild_id}:{game}:{user_id}"。

use std::collections::HashMap;

use super::{py_float, py_int, Json};

/// 初期レート。
pub const STARTING_RATING: f64 = 1500.0;

/// K 係数（人狼側の陣営補正 K=48 はチーム戦専用なので使わない）。
pub const K_FACTOR: f64 = 32.0;

/// レート対象のゲーム。
pub const GAMES: [&str; 5] = ["othello", "shogi", "chess", "gomoku", "connect4"];

/// 期待勝率。
pub fn expected_score(rating_a: f64, rating_b: f64) -> f64 {
    1.0 / (1.0 + 10f64.powf((rating_b - rating_a) / 400.0))
}

/// (勝者の増分, 敗者の増分)。
pub fn match_changes(rating_winner: f64, rating_loser: f64) -> (f64, f64) {
    let change = K_FACTOR * (1.0 - expected_score(rating_winner, rating_loser));
    (change, -change)
}

/// 引き分け時の (a の増分, b の増分)。
pub fn draw_changes(rating_a: f64, rating_b: f64) -> (f64, f64) {
    let change_a = K_FACTOR * (0.5 - expected_score(rating_a, rating_b));
    let change_b = K_FACTOR * (0.5 - expected_score(rating_b, rating_a));
    (change_a, change_b)
}

/// 1 人分のレート記録。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EloEntry {
    pub rating: f64,
    pub wins: i64,
    pub losses: i64,
    pub draws: i64,
}

impl Default for EloEntry {
    fn default() -> Self {
        EloEntry {
            rating: STARTING_RATING,
            wins: 0,
            losses: 0,
            draws: 0,
        }
    }
}

/// Python の `_clean_entry`: dict でなければ初期エントリ。
/// 各値は `int(v or 0)` / `float(v or STARTING_RATING)` の流儀で寄せる。
pub fn clean_entry(raw: Option<&Json>) -> EloEntry {
    match raw {
        Some(obj @ Json::Obj(_)) => EloEntry {
            rating: py_float(obj.get("rating"), STARTING_RATING),
            wins: py_int(obj.get("wins"), 0),
            losses: py_int(obj.get("losses"), 0),
            draws: py_int(obj.get("draws"), 0),
        },
        _ => EloEntry::default(),
    }
}

/// 勝敗記録の結果（更新後の両エントリと増分）。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchResult {
    pub winner: EloEntry,
    pub loser: EloEntry,
    pub winner_delta: f64,
    pub loser_delta: f64,
}

/// 引き分け記録の結果。
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrawResult {
    pub a: EloEntry,
    pub b: EloEntry,
    pub a_delta: f64,
    pub b_delta: f64,
}

/// Elo レートのメモリストア（Python の EloStore のメモリ部）。
#[derive(Debug, Default, Clone, PartialEq)]
pub struct EloStore {
    data: HashMap<String, EloEntry>,
}

impl EloStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// 保存 JSON の読み込み（Python の `_load`）。dict でなければ空。
    pub fn from_json(raw: &Json) -> Self {
        let mut data = HashMap::new();
        if let Some(pairs) = raw.as_obj() {
            for (key, value) in pairs {
                data.insert(key.clone(), clean_entry(Some(value)));
            }
        }
        EloStore { data }
    }

    fn key(guild_id: i64, game: &str, user_id: i64) -> String {
        format!("{}:{}:{}", guild_id, game, user_id)
    }

    /// 未記録なら初期エントリを返す。
    pub fn get(&self, guild_id: i64, game: &str, user_id: i64) -> EloEntry {
        self.data
            .get(&Self::key(guild_id, game, user_id))
            .copied()
            .unwrap_or_default()
    }

    /// 勝敗を記録する。対象外のゲーム・ギルドなし・同一ユーザーは
    /// Python 版が {} を返すのに対応して None。
    pub fn record_match(
        &mut self,
        guild_id: i64,
        game: &str,
        winner_id: i64,
        loser_id: i64,
    ) -> Option<MatchResult> {
        if !GAMES.contains(&game) || guild_id == 0 || winner_id == loser_id {
            return None;
        }
        let wkey = Self::key(guild_id, game, winner_id);
        let lkey = Self::key(guild_id, game, loser_id);
        let mut w = self.data.get(&wkey).copied().unwrap_or_default();
        let mut l = self.data.get(&lkey).copied().unwrap_or_default();
        let (dw, dl) = match_changes(w.rating, l.rating);
        w.rating += dw;
        l.rating += dl;
        w.wins += 1;
        l.losses += 1;
        self.data.insert(wkey, w);
        self.data.insert(lkey, l);
        Some(MatchResult {
            winner: w,
            loser: l,
            winner_delta: dw,
            loser_delta: dl,
        })
    }

    /// 引き分けを記録する。ガード条件は `record_match` と同じ。
    pub fn record_draw(
        &mut self,
        guild_id: i64,
        game: &str,
        user_a: i64,
        user_b: i64,
    ) -> Option<DrawResult> {
        if !GAMES.contains(&game) || guild_id == 0 || user_a == user_b {
            return None;
        }
        let akey = Self::key(guild_id, game, user_a);
        let bkey = Self::key(guild_id, game, user_b);
        let mut a = self.data.get(&akey).copied().unwrap_or_default();
        let mut b = self.data.get(&bkey).copied().unwrap_or_default();
        let (da, db) = draw_changes(a.rating, b.rating);
        a.rating += da;
        b.rating += db;
        a.draws += 1;
        b.draws += 1;
        self.data.insert(akey, a);
        self.data.insert(bkey, b);
        Some(DrawResult {
            a,
            b,
            a_delta: da,
            b_delta: db,
        })
    }

    /// [(user_id, rating, wins, losses, draws), ...] をレート順
    /// （同レートはユーザー ID 順）に返す。
    pub fn top(&self, guild_id: i64, game: &str, limit: usize) -> Vec<(i64, f64, i64, i64, i64)> {
        let prefix = format!("{}:{}:", guild_id, game);
        let mut rows: Vec<(i64, f64, i64, i64, i64)> = Vec::new();
        for (key, entry) in &self.data {
            if key.starts_with(&prefix) {
                if let Ok(uid) = key.rsplit(':').next().unwrap_or("").parse::<i64>() {
                    rows.push((uid, entry.rating, entry.wins, entry.losses, entry.draws));
                }
            }
        }
        rows.sort_by(|a, b| {
            b.1.partial_cmp(&a.1)
                .unwrap_or(std::cmp::Ordering::Equal)
                .then(a.0.cmp(&b.0))
        });
        rows.truncate(limit);
        rows
    }
}

/// 結果表示に付けるレート変動の 1 行。記録できなければ空文字。
/// メンションは Discord の `<@id>` 形式で組み立てる。
pub fn format_match_line(winner_id: i64, loser_id: i64, result: Option<&MatchResult>) -> String {
    match result {
        None => String::new(),
        Some(r) => format!(
            "📈 レート: <@{}> {:.0}（{:+.0}） / <@{}> {:.0}（{:+.0}）",
            winner_id, r.winner.rating, r.winner_delta, loser_id, r.loser.rating, r.loser_delta
        ),
    }
}

/// 引き分け結果表示に付けるレート変動の 1 行。
pub fn format_draw_line(player_a: i64, player_b: i64, result: Option<&DrawResult>) -> String {
    match result {
        None => String::new(),
        Some(r) => format!(
            "📈 レート（引き分け）: <@{}> {:.0}（{:+.0}） / <@{}> {:.0}（{:+.0}）",
            player_a, r.a.rating, r.a_delta, player_b, r.b.rating, r.b_delta
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(actual: f64, expected: f64) {
        assert!(
            (actual - expected).abs() < 1e-9,
            "{} != {}",
            actual,
            expected
        );
    }

    #[test]
    fn expected_and_changes_match_python() {
        // Python 実測（elo.py を実行して採取）
        close(expected_score(1500.0, 1500.0), 0.5);
        close(expected_score(1600.0, 1500.0), 0.6400649998028851);
        close(expected_score(1500.0, 1600.0), 0.35993500019711494);
        close(expected_score(2000.0, 1200.0), 0.9900990099009901);
        close(expected_score(1200.0, 2000.0), 0.009900990099009901);
        let (w, l) = match_changes(1500.0, 1500.0);
        close(w, 16.0);
        close(l, -16.0);
        let (w, l) = match_changes(1600.0, 1500.0);
        close(w, 11.517920006307676);
        close(l, -11.517920006307676);
        let (w, l) = match_changes(1200.0, 2000.0);
        close(w, 31.683168316831683);
        close(l, -31.683168316831683);
        let (a, b) = draw_changes(1600.0, 1500.0);
        close(a, -4.482079993692324);
        close(b, 4.482079993692322);
        let (a, b) = draw_changes(1500.0, 1500.0);
        close(a, 0.0);
        close(b, 0.0);
    }

    #[test]
    fn record_match_sequence_matches_python() {
        let mut store = EloStore::new();
        let r1 = store.record_match(111, "othello", 1001, 1002).unwrap();
        close(r1.winner.rating, 1516.0);
        close(r1.loser.rating, 1484.0);
        assert_eq!(r1.winner.wins, 1);
        assert_eq!(r1.loser.losses, 1);
        close(r1.winner_delta, 16.0);
        // 2 戦目: さっきの敗者が勝つ
        let r2 = store.record_match(111, "othello", 1002, 1001).unwrap();
        close(r2.winner.rating, 1501.4695015289756);
        close(r2.loser.rating, 1498.5304984710244);
        close(r2.winner_delta, 17.469501528975478);
        // 引き分け（同レート同士は変動なし）
        let d = store.record_draw(111, "shogi", 1001, 1003).unwrap();
        close(d.a.rating, 1500.0);
        assert_eq!(d.a.draws, 1);
        assert_eq!(d.b.draws, 1);
        // 未記録の get は初期エントリ
        assert_eq!(store.get(999, "chess", 42), EloEntry::default());
    }

    #[test]
    fn record_guards() {
        let mut store = EloStore::new();
        assert!(store.record_match(111, "uno", 1, 2).is_none());
        assert!(store.record_match(111, "othello", 5, 5).is_none());
        assert!(store.record_match(0, "othello", 5, 6).is_none());
        assert!(store.record_draw(111, "uno", 1, 2).is_none());
        assert!(store.record_draw(0, "chess", 1, 2).is_none());
    }

    #[test]
    fn top_ordering_matches_python() {
        let mut store = EloStore::new();
        store.record_match(7, "chess", 30, 10);
        store.record_match(7, "chess", 20, 10);
        let top = store.top(7, "chess", 10);
        assert_eq!(top.len(), 3);
        assert_eq!(top[0].0, 30);
        close(top[0].1, 1516.0);
        assert_eq!(top[1].0, 20);
        close(top[1].1, 1515.263693206478);
        assert_eq!(top[2].0, 10);
        close(top[2].1, 1468.736306793522);
        assert_eq!(top[2].3, 2); // losses
        assert_eq!(store.top(7, "chess", 1).len(), 1);
        // 別ギルド・別ゲームは混ざらない
        assert!(store.top(8, "chess", 10).is_empty());
        assert!(store.top(7, "shogi", 10).is_empty());
    }

    #[test]
    fn clean_entry_matches_python() {
        assert_eq!(clean_entry(None), EloEntry::default());
        assert_eq!(
            clean_entry(Some(&Json::Str("x".into()))),
            EloEntry::default()
        );
        // falsy はすべて既定値へ
        let raw = Json::Obj(vec![
            ("rating".into(), Json::Int(0)),
            ("wins".into(), Json::Num(0.0)),
            ("losses".into(), Json::Str(String::new())),
            ("draws".into(), Json::Null),
        ]);
        assert_eq!(clean_entry(Some(&raw)), EloEntry::default());
        // float は int 化で切り捨て、bool は 1
        let raw = Json::Obj(vec![
            ("rating".into(), Json::Num(1523.75)),
            ("wins".into(), Json::Num(3.9)),
            ("losses".into(), Json::Int(2)),
            ("draws".into(), Json::Int(1)),
        ]);
        let e = clean_entry(Some(&raw));
        close(e.rating, 1523.75);
        assert_eq!(e.wins, 3);
        assert_eq!(e.losses, 2);
        assert_eq!(e.draws, 1);
        let raw = Json::Obj(vec![("wins".into(), Json::Bool(true))]);
        assert_eq!(clean_entry(Some(&raw)).wins, 1);
    }

    #[test]
    fn from_json_loads_cleaned_entries() {
        let raw = Json::Obj(vec![(
            "7:chess:30".into(),
            Json::Obj(vec![
                ("rating".into(), Json::Num(1600.0)),
                ("wins".into(), Json::Int(4)),
            ]),
        )]);
        let store = EloStore::from_json(&raw);
        let e = store.get(7, "chess", 30);
        close(e.rating, 1600.0);
        assert_eq!(e.wins, 4);
        assert_eq!(EloStore::from_json(&Json::Arr(vec![])), EloStore::new());
    }

    #[test]
    fn format_lines_match_python() {
        let result = MatchResult {
            winner: EloEntry {
                rating: 1516.0,
                wins: 1,
                losses: 0,
                draws: 0,
            },
            loser: EloEntry {
                rating: 1484.0,
                wins: 0,
                losses: 1,
                draws: 0,
            },
            winner_delta: 16.0,
            loser_delta: -16.0,
        };
        assert_eq!(
            format_match_line(1001, 1002, Some(&result)),
            "📈 レート: <@1001> 1516（+16） / <@1002> 1484（-16）"
        );
        assert_eq!(format_match_line(1, 2, None), "");
        let draw = DrawResult {
            a: EloEntry {
                rating: 1504.49,
                ..Default::default()
            },
            b: EloEntry {
                rating: 1495.51,
                ..Default::default()
            },
            a_delta: 4.49,
            b_delta: -4.49,
        };
        assert_eq!(
            format_draw_line(1001, 1002, Some(&draw)),
            "📈 レート（引き分け）: <@1001> 1504（+4） / <@1002> 1496（-4）"
        );
        // Python の {:.0f} は銀行丸め: 1500.5→1500, 2.5→+2, 1501.5→1502, 3.5→+4
        let half = MatchResult {
            winner: EloEntry {
                rating: 1500.5,
                ..Default::default()
            },
            loser: EloEntry {
                rating: 1499.5,
                ..Default::default()
            },
            winner_delta: 2.5,
            loser_delta: -2.5,
        };
        assert_eq!(
            format_match_line(1, 2, Some(&half)),
            "📈 レート: <@1> 1500（+2） / <@2> 1500（-2）"
        );
        let half2 = MatchResult {
            winner: EloEntry {
                rating: 1501.5,
                ..Default::default()
            },
            loser: EloEntry {
                rating: 1498.5,
                ..Default::default()
            },
            winner_delta: 3.5,
            loser_delta: -3.5,
        };
        assert_eq!(
            format_match_line(1, 2, Some(&half2)),
            "📈 レート: <@1> 1502（+4） / <@2> 1498（-4）"
        );
    }
}
