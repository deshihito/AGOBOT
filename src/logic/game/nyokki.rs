//! にょっきゲームの進行ロジック（Discord 非依存）。元: core/game/nyokki/nyokki.py
//!
//! 順番は決まっておらず、各プレイヤーが自分のタイミングで次の番号を宣言する。
//! - 対象番号への最初の正しい宣言から GRACE_SECONDS 以内に同じ番号をもう1人が
//!   宣言したら「同時宣言（カブり）」で両者とも1アウトを取り、ラウンド終了。
//!   猶予を過ぎれば最初の宣言者が勝ち抜け、対象番号が次へ進む。
//! - 対象でない番号を宣言した人は1アウトを取り、そのラウンドは退場。
//! - 宣言が無いままウィンドウ（WINDOW_SECONDS）が過ぎたら1回だけ延長し、
//!   それでも無ければアウト無しでラウンドを強制終了する。
//! - 未宣言が1人だけ残ったら、その人が1アウトを取ってラウンド終了。
//!   3アウトで脱落。1人だけ残れば優勝、全員同時脱落なら引き分け。
//!   MAX_ROUNDS で決着しなければアウトの少ない人の勝ち（同数なら共同優勝）。
//!
//! 時刻は呼び出し側が単調時計の秒で渡す前提。

use rand::Rng;
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;

pub const MIN_PLAYERS: usize = 2;
pub const MAX_PLAYERS: usize = 8;
pub const MAX_OUTS: i32 = 3;
pub const MAX_ROUNDS: i32 = 10;
pub const WINDOW_SECONDS: f64 = 10.0;
pub const GRACE_SECONDS: f64 = 2.0;

/// CPU が1ウィンドウで宣言を試みる確率と、そのうち番号を間違える割合。
pub const CPU_DECLARE_CHANCE: f64 = 0.8;
pub const CPU_WRONG_CHANCE: f64 = 0.1;

/// 宣言処理で起きた出来事（Python版のイベント dict に対応）。
#[derive(Debug, Clone, PartialEq)]
pub enum NyokkiEvent {
    First {
        user: u64,
        number: i32,
    },
    Collision {
        users: [u64; 2],
        number: i32,
    },
    WrongNumber {
        user: u64,
        number: i32,
        target: i32,
    },
    LastOneOut {
        user: u64,
    },
    Escape {
        user: u64,
        number: i32,
    },
    Extended {
        number: i32,
    },
    ForcedEnd {
        number: i32,
    },
    RoundEnd {
        round: i32,
        eliminated: Vec<u64>,
    },
    MatchEnd {
        champions: Vec<u64>,
        draw: bool,
        /// "last_alive" / "all_out" / "round_limit"。
        reason: &'static str,
    },
}

/// 発言が宣言なら番号を、そうでなければ None を返す。
///
/// 全文一致のみを宣言とみなす。数字は半角/全角どちらでもよく、
/// 「3 ニョッキ」のような空白や語尾の「！」「。」は許容する。
pub fn parse_declaration(text: &str) -> Option<i32> {
    let normalized: String = text.nfkc().collect();
    let s = normalized.trim();
    // ^(\d{1,2})\s*(?:ニョッキ|にょっき)[!。.…ー~]*$
    let bytes = s.as_bytes();
    let mut i = 0;
    let mut digits = String::new();
    while i < bytes.len() && bytes[i].is_ascii_digit() {
        digits.push(bytes[i] as char);
        i += 1;
    }
    if digits.is_empty() || digits.len() > 2 {
        return None;
    }
    let rest = &s[i..];
    let rest = rest.trim_start();
    let rest = rest
        .strip_prefix("ニョッキ")
        .or_else(|| rest.strip_prefix("にょっき"))?;
    if !rest
        .chars()
        .all(|c| matches!(c, '!' | '。' | '.' | '…' | 'ー' | '~'))
    {
        return None;
    }
    digits.parse().ok()
}

/// にょっきゲーム1対戦分の状態機械。
pub struct NyokkiSession {
    pub players: Vec<u64>,
    pub cpu_ids: HashSet<u64>,
    pub outs: HashMap<u64, i32>,
    pub eliminated: HashSet<u64>,
    pub round_no: i32,
    pub finished: bool,
    pub champions: Vec<u64>,
    pub draw: bool,
    // ラウンド内状態
    pub active: Vec<u64>,
    pub escaped: HashSet<u64>,
    pub round_out: HashSet<u64>,
    pub target: i32,
    /// (user_id, deadline) 最初の宣言の保留。
    pub pending: Option<(u64, f64)>,
    pub window_start: f64,
    pub extended: bool,
    pub round_over: bool,
    /// user_id -> 宣言予定時刻（計画順を保持）。
    cpu_plans: Vec<(u64, f64)>,
}

impl NyokkiSession {
    pub fn new(player_ids: &[u64], cpu_ids: &[u64]) -> Self {
        Self {
            players: player_ids.to_vec(),
            cpu_ids: cpu_ids.iter().cloned().collect(),
            outs: player_ids.iter().map(|&uid| (uid, 0)).collect(),
            eliminated: HashSet::new(),
            round_no: 0,
            finished: false,
            champions: Vec::new(),
            draw: false,
            active: Vec::new(),
            escaped: HashSet::new(),
            round_out: HashSet::new(),
            target: 1,
            pending: None,
            window_start: 0.0,
            extended: false,
            round_over: true,
            cpu_plans: Vec::new(),
        }
    }

    /// このラウンドでまだ宣言でき、勝ち抜けも退場もしていない人。
    pub fn remaining(&self) -> Vec<u64> {
        self.active
            .iter()
            .filter(|uid| !self.escaped.contains(uid) && !self.round_out.contains(uid))
            .cloned()
            .collect()
    }

    pub fn is_cpu(&self, user_id: u64) -> bool {
        self.cpu_ids.contains(&user_id)
    }

    /// 最終結果表示用: (user_id, アウト数, 脱落したか) を成績順に。
    pub fn result_rows(&self) -> Vec<(u64, i32, bool)> {
        let mut rows: Vec<(u64, i32, bool)> = self
            .players
            .iter()
            .map(|&uid| (uid, self.outs[&uid], self.eliminated.contains(&uid)))
            .collect();
        rows.sort_by_key(|(uid, outs, elim)| {
            (
                *elim,
                *outs,
                self.players.iter().position(|p| p == uid).unwrap(),
            )
        });
        rows
    }

    pub fn start_round<R: Rng>(&mut self, now: f64, rng: &mut R) {
        if self.finished {
            return;
        }
        self.round_no += 1;
        self.active = self
            .players
            .iter()
            .filter(|uid| !self.eliminated.contains(uid))
            .cloned()
            .collect();
        self.escaped = HashSet::new();
        self.round_out = HashSet::new();
        self.target = 1;
        self.pending = None;
        self.window_start = now;
        self.extended = false;
        self.round_over = false;
        self.plan_cpu(now, rng);
    }

    /// 宣言を処理し、起きた出来事の列を返す。
    pub fn declare<R: Rng>(
        &mut self,
        user_id: u64,
        number: i32,
        now: f64,
        rng: &mut R,
    ) -> Vec<NyokkiEvent> {
        let mut events = Vec::new();
        if self.finished || self.round_over {
            return events;
        }
        // 猶予を過ぎた保留は先に確定させる（過ぎた後の同番号は番号違いになる）。
        if let Some((_, deadline)) = self.pending {
            if now >= deadline {
                events.extend(self.confirm_escape(now, rng));
                if self.round_over || self.finished {
                    return events;
                }
            }
        }
        if !self.active.contains(&user_id)
            || self.escaped.contains(&user_id)
            || self.round_out.contains(&user_id)
        {
            return events;
        }
        if let Some((first_user, _)) = self.pending {
            if first_user == user_id {
                return events; // 最初の宣言者本人の二重宣言は無視
            }
        }
        if number != self.target {
            events.extend(self.wrong_number(user_id, number));
            return events;
        }
        if self.pending.is_none() {
            self.pending = Some((user_id, now + GRACE_SECONDS));
            events.push(NyokkiEvent::First {
                user: user_id,
                number,
            });
            return events;
        }
        // 猶予内にもう1人の正しい宣言 → カブり。両者アウトでラウンド終了。
        let first_user = self.pending.unwrap().0;
        self.pending = None;
        for uid in [first_user, user_id] {
            *self.outs.get_mut(&uid).unwrap() += 1;
            self.round_out.insert(uid);
        }
        events.push(NyokkiEvent::Collision {
            users: [first_user, user_id],
            number,
        });
        events.extend(self.finish_round());
        events
    }

    fn wrong_number(&mut self, user_id: u64, number: i32) -> Vec<NyokkiEvent> {
        let mut events = vec![NyokkiEvent::WrongNumber {
            user: user_id,
            number,
            target: self.target,
        }];
        *self.outs.get_mut(&user_id).unwrap() += 1;
        self.round_out.insert(user_id);
        if self.pending.is_none() {
            events.extend(self.last_one_check());
        }
        // 保留がある場合は、勝ち抜け確定時に残り1人かどうかを判定する。
        events
    }

    /// 未宣言が1人だけ残っていたら、その人にアウトを付けてラウンドを終える。
    fn last_one_check(&mut self) -> Vec<NyokkiEvent> {
        let rem = self.remaining();
        if rem.len() != 1 {
            return Vec::new();
        }
        let last = rem[0];
        *self.outs.get_mut(&last).unwrap() += 1;
        self.round_out.insert(last);
        let mut events = vec![NyokkiEvent::LastOneOut { user: last }];
        events.extend(self.finish_round());
        events
    }

    /// 保留中の最初の宣言者を勝ち抜けにし、対象番号を進める。
    fn confirm_escape<R: Rng>(&mut self, now: f64, rng: &mut R) -> Vec<NyokkiEvent> {
        let user_id = self.pending.unwrap().0;
        let number = self.target;
        self.pending = None;
        self.escaped.insert(user_id);
        let mut events = vec![NyokkiEvent::Escape {
            user: user_id,
            number,
        }];
        self.target += 1;
        self.window_start = now;
        self.extended = false;
        if self.remaining().len() == 1 {
            events.extend(self.last_one_check());
        } else if self.remaining().is_empty() {
            events.extend(self.finish_round());
        } else {
            self.plan_cpu(now, rng);
        }
        events
    }

    /// 猶予の確定とウィンドウのタイムアウトを処理する。
    pub fn tick<R: Rng>(&mut self, now: f64, rng: &mut R) -> Vec<NyokkiEvent> {
        let mut events = Vec::new();
        if self.finished || self.round_over {
            return events;
        }
        if self.pending.is_some() {
            if now >= self.pending.unwrap().1 {
                events.extend(self.confirm_escape(now, rng));
            }
            return events;
        }
        if now - self.window_start >= WINDOW_SECONDS {
            if !self.extended {
                self.extended = true;
                self.window_start = now;
                events.push(NyokkiEvent::Extended {
                    number: self.target,
                });
            } else {
                events.push(NyokkiEvent::ForcedEnd {
                    number: self.target,
                });
                events.extend(self.finish_round());
            }
        }
        events
    }

    fn finish_round(&mut self) -> Vec<NyokkiEvent> {
        self.round_over = true;
        self.pending = None;
        self.cpu_plans.clear();
        let newly: Vec<u64> = self
            .active
            .iter()
            .filter(|uid| self.outs[uid] >= MAX_OUTS && !self.eliminated.contains(uid))
            .cloned()
            .collect();
        self.eliminated.extend(newly.iter().cloned());
        let mut events = vec![NyokkiEvent::RoundEnd {
            round: self.round_no,
            eliminated: newly,
        }];
        let alive: Vec<u64> = self
            .players
            .iter()
            .filter(|uid| !self.eliminated.contains(uid))
            .cloned()
            .collect();
        if alive.len() == 1 {
            self.finished = true;
            self.champions = alive.clone();
            events.push(NyokkiEvent::MatchEnd {
                champions: alive,
                draw: false,
                reason: "last_alive",
            });
        } else if alive.is_empty() {
            self.finished = true;
            self.draw = true;
            self.champions = Vec::new();
            events.push(NyokkiEvent::MatchEnd {
                champions: Vec::new(),
                draw: true,
                reason: "all_out",
            });
        } else if self.round_no >= MAX_ROUNDS {
            self.finished = true;
            let fewest = alive.iter().map(|uid| self.outs[uid]).min().unwrap();
            self.champions = alive
                .iter()
                .filter(|uid| self.outs[uid] == fewest)
                .cloned()
                .collect();
            events.push(NyokkiEvent::MatchEnd {
                champions: self.champions.clone(),
                draw: false,
                reason: "round_limit",
            });
        }
        events
    }

    /// 現在の対象番号のウィンドウについて、CPU の宣言予定を作る。
    fn plan_cpu<R: Rng>(&mut self, now: f64, rng: &mut R) {
        self.cpu_plans.clear();
        for uid in self.remaining() {
            if !self.cpu_ids.contains(&uid) {
                continue;
            }
            if rng.gen::<f64>() < CPU_DECLARE_CHANCE {
                self.cpu_plans
                    .push((uid, now + rng.gen_range(0.4..WINDOW_SECONDS - 1.0)));
            }
        }
    }

    /// 宣言予定時刻を過ぎた CPU を返し、その予定を消す。
    pub fn due_cpu(&mut self, now: f64) -> Vec<u64> {
        if self.finished || self.round_over {
            return Vec::new();
        }
        let due: Vec<u64> = self
            .cpu_plans
            .iter()
            .filter(|(_, at)| *at <= now)
            .map(|(uid, _)| *uid)
            .collect();
        self.cpu_plans.retain(|(uid, _)| !due.contains(uid));
        let remaining = self.remaining();
        due.iter()
            .filter(|uid| remaining.contains(uid))
            .cloned()
            .collect()
    }

    /// CPU が宣言する番号（大抵は対象番号、たまに間違える）。
    pub fn cpu_number<R: Rng>(&self, rng: &mut R) -> i32 {
        if rng.gen::<f64>() < CPU_WRONG_CHANCE {
            let wrong = self.target + [-1, 1][rng.gen_range(0..2)];
            return wrong.max(1);
        }
        self.target
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn rng() -> StdRng {
        StdRng::seed_from_u64(42)
    }

    #[test]
    fn parse_declaration_accepts() {
        assert_eq!(parse_declaration("1ニョッキ"), Some(1));
        assert_eq!(parse_declaration("12ニョッキ！"), Some(12));
        assert_eq!(parse_declaration("３にょっき"), Some(3));
        assert_eq!(parse_declaration("3 ニョッキ。"), Some(3));
        assert_eq!(parse_declaration(" 7ニョッキ～ "), Some(7));
        assert_eq!(parse_declaration("01ニョッキ"), Some(1));
    }

    #[test]
    fn parse_declaration_rejects() {
        assert_eq!(parse_declaration("ニョッキ"), None);
        assert_eq!(parse_declaration("123ニョッキ"), None);
        assert_eq!(parse_declaration("1ニョッキです"), None);
        assert_eq!(parse_declaration("あ1ニョッキ"), None);
        assert_eq!(parse_declaration("1"), None);
        assert_eq!(parse_declaration(""), None);
    }

    #[test]
    fn escape_after_grace_advances_target() {
        let mut r = rng();
        let mut s = NyokkiSession::new(&[1, 2, 3], &[]);
        s.start_round(0.0, &mut r);
        let ev = s.declare(1, 1, 0.5, &mut r);
        assert_eq!(ev, vec![NyokkiEvent::First { user: 1, number: 1 }]);
        // 猶予内は確定しない
        assert!(s.tick(2.4, &mut r).is_empty());
        // 猶予を過ぎたら勝ち抜け確定、対象は2へ。残り1人(3)ではないので継続
        let ev = s.tick(2.5, &mut r);
        assert_eq!(ev, vec![NyokkiEvent::Escape { user: 1, number: 1 }]);
        assert_eq!(s.target, 2);
        assert!(s.escaped.contains(&1));
    }

    #[test]
    fn collision_gives_both_outs_and_ends_round() {
        let mut r = rng();
        let mut s = NyokkiSession::new(&[1, 2, 3], &[]);
        s.start_round(0.0, &mut r);
        s.declare(1, 1, 0.0, &mut r);
        let ev = s.declare(2, 1, 1.0, &mut r); // 猶予内に同番号 → カブり
        assert!(matches!(
            ev[0],
            NyokkiEvent::Collision {
                users: [1, 2],
                number: 1
            }
        ));
        assert!(matches!(ev[1], NyokkiEvent::RoundEnd { .. }));
        assert_eq!(s.outs[&1], 1);
        assert_eq!(s.outs[&2], 1);
        assert!(s.round_over);
    }

    #[test]
    fn wrong_number_outs_and_last_one_rule() {
        let mut r = rng();
        let mut s = NyokkiSession::new(&[1, 2], &[]);
        s.start_round(0.0, &mut r);
        // 2人戦: 1が番号違い → アウト。残り1人(2)もアウトでラウンド終了。
        let ev = s.declare(1, 5, 0.0, &mut r);
        assert!(matches!(
            ev[0],
            NyokkiEvent::WrongNumber {
                user: 1,
                number: 5,
                target: 1
            }
        ));
        assert!(matches!(ev[1], NyokkiEvent::LastOneOut { user: 2 }));
        assert_eq!(s.outs[&1], 1);
        assert_eq!(s.outs[&2], 1);
        assert!(s.round_over);
        assert!(!s.finished);
    }

    #[test]
    fn window_extends_once_then_forced_end() {
        let mut r = rng();
        let mut s = NyokkiSession::new(&[1, 2, 3], &[]);
        s.start_round(0.0, &mut r);
        let ev = s.tick(10.0, &mut r);
        assert_eq!(ev, vec![NyokkiEvent::Extended { number: 1 }]);
        let ev = s.tick(20.0, &mut r);
        assert_eq!(ev[0], NyokkiEvent::ForcedEnd { number: 1 });
        assert!(matches!(ev[1], NyokkiEvent::RoundEnd { .. }));
        assert_eq!(s.outs[&1], 0); // アウト無しで終了
    }

    #[test]
    fn three_outs_eliminates_and_last_alive_wins() {
        let mut r = rng();
        let mut s = NyokkiSession::new(&[1, 2], &[]);
        s.outs.insert(2, MAX_OUTS - 1);
        s.start_round(0.0, &mut r);
        // 2が番号違いで3アウト目 → 脱落。1が優勝。
        let ev = s.declare(2, 9, 0.0, &mut r);
        let end = ev.last().unwrap();
        assert!(
            matches!(end, NyokkiEvent::MatchEnd { champions, draw: false, reason: "last_alive" } if *champions == vec![1])
        );
        assert!(s.finished);
        assert_eq!(s.champions, vec![1]);
        assert!(s.eliminated.contains(&2));
    }

    #[test]
    fn cpu_plans_and_numbers() {
        let mut r = StdRng::seed_from_u64(1);
        let mut s = NyokkiSession::new(&[1, 2], &[2]);
        s.start_round(0.0, &mut r);
        // 予定は 0.4〜9.0 の範囲。十分先なら due になる
        let due = s.due_cpu(100.0);
        assert!(due.is_empty() || due == vec![2]);
        // cpu_number は大抵 target、間違えても1以上
        for _ in 0..50 {
            assert!(s.cpu_number(&mut r) >= 1);
        }
    }
}
