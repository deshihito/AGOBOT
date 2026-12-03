//! 「潜入者」（Insider 系の正体隠匿・質問推理ゲーム）の純ロジックとお題バンク。元: core/game/insider/insider.py
//!
//! ルール（AGO版）:
//! - マスター1人だけがお題を知り、質問への「はい/いいえ/関係ない」に答える。
//! - 参加者のうち1人（潜入者）も密かにお題を知っていて、バレないよう誘導する。
//! - 誰かがお題を当てたら投票フェーズ: 潜入者だと思う人に投票し、
//!   当てれば市民の勝ち、外せば（同票も）潜入者の勝ち。
//! - 制限は時間ではなく「マスターの回答回数」制（Discord向け適応。既定40回）。
//!   回答を使い切ってもお題が出なければ潜入者の勝ち。
//!
//! お題は全て自作バンク。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

pub const TOPICS: &[&str] = &[
    "りんご",
    "自転車",
    "飛行機",
    "図書館",
    "花火大会",
    "雪だるま",
    "ラーメン",
    "サッカー",
    "ピアノ",
    "猫",
    "温泉",
    "キャンプ",
    "結婚式",
    "誕生日",
    "卒業式",
    "運動会",
    "映画館",
    "遊園地",
    "水族館",
    "動物園",
    "博物館",
    "駅",
    "空港",
    "港",
    "山",
    "海",
    "川",
    "森",
    "砂漠",
    "島",
    "星",
    "月",
    "傘",
    "眼鏡",
    "時計",
    "鍵",
    "椅子",
    "ベッド",
    "冷蔵庫",
    "洗濯機",
    "医者",
    "先生",
    "警察官",
    "消防士",
    "料理人",
    "歌手",
    "画家",
    "農家",
    "桜",
    "紅葉",
    "雪",
    "雨",
    "虹",
    "雷",
    "風",
    "雲",
    "寿司",
    "カレー",
    "パン",
    "ケーキ",
    "アイスクリーム",
    "チョコレート",
    "コーヒー",
    "お茶",
    "野球",
    "テニス",
    "水泳",
    "スキー",
    "ボードゲーム",
    "将棋",
    "ギター",
    "ダンス",
    "東京タワー",
    "富士山",
    "桜島",
    "沖縄",
    "北海道",
    "京都",
    "大阪",
    "名古屋",
    "電車",
    "バス",
    "船",
    "ロケット",
    "気球",
    "エレベーター",
    "階段",
    "橋",
];

pub const QUESTION_LIMIT: u32 = 40;

/// お題当て判定用正規化（Python版 `normalize` の移植）。
///
/// Python版は unicodedata の NFKC。本実装は NFKC のうち実用上効く範囲
/// （全角英数→半角、半角カナ→全角カナ、濁点・半濁点の合成）を再現し、
/// 空白（半角・全角）除去＋前後 trim＋小文字化まで Python 版と同じ順序で行う。
/// ㌀等の互換文字や一部の分解は未対応（既知の差分）。
pub fn normalize(text: &str) -> String {
    let transformed = nfkc_approx(text);
    let no_spaces: String = transformed
        .chars()
        .filter(|&c| c != ' ' && c != '\u{3000}')
        .collect();
    no_spaces.trim().to_lowercase()
}

/// NFKC の近似変換（全角英数・半角カナまわり）。
fn nfkc_approx(text: &str) -> String {
    const HALFWIDTH_KANA: &str = "ヲァィゥェォャュョッーアイウエオカキクケコサシスセソタチツテトナニヌネノハヒフヘホマミムメモヤユヨラリルレロワン";
    let kana: Vec<char> = HALFWIDTH_KANA.chars().collect();
    let mut out: Vec<char> = Vec::new();
    for c in text.chars() {
        match c {
            // 全角英数記号 → 半角
            '\u{FF01}'..='\u{FF5E}' => out.push(char::from_u32(c as u32 - 0xFEE0).unwrap()),
            // 半角カナ句読点
            '\u{FF61}' => out.push('。'),
            '\u{FF62}' => out.push('「'),
            '\u{FF63}' => out.push('」'),
            '\u{FF64}' => out.push('、'),
            '\u{FF65}' => out.push('・'),
            // 半角カナ → 全角カナ
            '\u{FF66}'..='\u{FF9D}' => out.push(kana[(c as u32 - 0xFF66) as usize]),
            // 濁点・半濁点は直前のカナと合成
            '\u{FF9E}' | '\u{FF9F}' => {
                let voiced = out.last().and_then(|&prev| voiced_kana(prev, c));
                match voiced {
                    Some(v) => {
                        let last = out.len() - 1;
                        out[last] = v;
                    }
                    None => out.push(if c == '\u{FF9E}' {
                        '\u{309B}'
                    } else {
                        '\u{309C}'
                    }),
                }
            }
            _ => out.push(c),
        }
    }
    out.into_iter().collect()
}

fn voiced_kana(base: char, mark: char) -> Option<char> {
    if mark == '\u{FF9E}' {
        Some(match base {
            'ウ' => 'ヴ',
            'カ' => 'ガ',
            'キ' => 'ギ',
            'ク' => 'グ',
            'ケ' => 'ゲ',
            'コ' => 'ゴ',
            'サ' => 'ザ',
            'シ' => 'ジ',
            'ス' => 'ズ',
            'セ' => 'ゼ',
            'ソ' => 'ゾ',
            'タ' => 'ダ',
            'チ' => 'ヂ',
            'ツ' => 'ヅ',
            'テ' => 'デ',
            'ト' => 'ド',
            'ハ' => 'バ',
            'ヒ' => 'ビ',
            'フ' => 'ブ',
            'ヘ' => 'ベ',
            'ホ' => 'ボ',
            _ => return None,
        })
    } else {
        Some(match base {
            'ハ' => 'パ',
            'ヒ' => 'ピ',
            'フ' => 'プ',
            'ヘ' => 'ペ',
            'ホ' => 'ポ',
            _ => return None,
        })
    }
}

/// ゲームのフェーズ（Python版の文字列 "question" / "vote" / "done" に対応）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Question,
    Vote,
    Done,
}

/// 勝敗（Python版の文字列 "citizens" / "insider" に対応）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameResult {
    Citizens,
    Insider,
}

impl GameResult {
    pub fn as_str(&self) -> &'static str {
        match self {
            GameResult::Citizens => "citizens",
            GameResult::Insider => "insider",
        }
    }
}

#[derive(Debug)]
pub struct InsiderGame {
    pub players: Vec<u64>,
    pub topic: String,
    pub master: u64,
    pub insider: u64,
    pub question_limit: u32,
    pub answers_used: u32,
    pub phase: Phase,
    pub guesser: Option<u64>,
    /// voter -> suspect
    pub votes: HashMap<u64, u64>,
    pub result: Option<GameResult>,
}

impl InsiderGame {
    /// topic が None ならバンクからランダムに選ぶ。
    /// マスターと潜入者は参加者からランダムに2人（先に引いた方がマスター）。
    pub fn new<R: Rng>(
        players: &[u64],
        topic: Option<String>,
        rng: &mut R,
    ) -> Result<Self, String> {
        Self::with_question_limit(players, topic, rng, QUESTION_LIMIT)
    }

    pub fn with_question_limit<R: Rng>(
        players: &[u64],
        topic: Option<String>,
        rng: &mut R,
        question_limit: u32,
    ) -> Result<Self, String> {
        if players.len() < 4 {
            return Err("4人以上必要です".to_string());
        }
        let topic = match topic {
            Some(t) => t,
            None => TOPICS.choose(rng).expect("TOPICS is non-empty").to_string(),
        };
        let mut shuffled = players.to_vec();
        shuffled.shuffle(rng);
        Ok(Self {
            players: players.to_vec(),
            topic,
            master: shuffled[0],
            insider: shuffled[1],
            question_limit,
            answers_used: 0,
            phase: Phase::Question,
            guesser: None,
            votes: HashMap::new(),
            result: None,
        })
    }

    /// 潜入者以外の全員（マスターを含む。Python版 `citizens` の定義どおり）。
    pub fn citizens(&self) -> Vec<u64> {
        self.players
            .iter()
            .filter(|&&p| p != self.insider)
            .copied()
            .collect()
    }

    /// マスターの回答1回を数える。制限に達したら潜入者の勝ちで終了。
    pub fn answer_question(&mut self) -> bool {
        if self.phase != Phase::Question {
            return false;
        }
        self.answers_used += 1;
        if self.answers_used >= self.question_limit {
            self.phase = Phase::Done;
            self.result = Some(GameResult::Insider);
        }
        true
    }

    /// お題当て。正解なら投票フェーズへ。
    pub fn guess_topic(&mut self, user_id: u64, text: &str) -> bool {
        if self.phase != Phase::Question
            || user_id == self.master
            || !self.players.contains(&user_id)
        {
            return false;
        }
        if normalize(text) == normalize(&self.topic) {
            self.guesser = Some(user_id);
            self.phase = Phase::Vote;
            return true;
        }
        false
    }

    pub fn vote(&mut self, user_id: u64, suspect: u64) -> bool {
        if self.phase != Phase::Vote
            || !self.players.contains(&user_id)
            || !self.players.contains(&suspect)
        {
            return false;
        }
        if suspect == self.master {
            return false; // マスターは潜入者ではない（周知の事実）
        }
        self.votes.insert(user_id, suspect);
        true
    }

    pub fn all_voted(&self) -> bool {
        self.votes.len() >= self.players.len()
    }

    /// 投票を集計し勝敗を確定する。同票トップは潜入者の勝ち。
    pub fn settle(&mut self) -> GameResult {
        if self.phase != Phase::Vote {
            return self.result.unwrap_or(GameResult::Insider);
        }
        let mut counts: HashMap<u64, u32> = HashMap::new();
        for suspect in self.votes.values() {
            *counts.entry(*suspect).or_insert(0) += 1;
        }
        self.phase = Phase::Done;
        if counts.is_empty() {
            self.result = Some(GameResult::Insider);
            return GameResult::Insider;
        }
        let top = *counts.values().max().unwrap();
        let leaders: Vec<u64> = counts
            .iter()
            .filter(|(_, &c)| c == top)
            .map(|(&uid, _)| uid)
            .collect();
        self.result = Some(if leaders == [self.insider] {
            GameResult::Citizens
        } else {
            GameResult::Insider
        });
        self.result.unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn game() -> InsiderGame {
        let mut rng = StdRng::seed_from_u64(42);
        InsiderGame::new(&[1, 2, 3, 4], Some("りんご".to_string()), &mut rng).unwrap()
    }

    #[test]
    fn bank_size_and_limit() {
        assert_eq!(TOPICS.len(), 88);
        assert_eq!(TOPICS[0], "りんご");
        assert_eq!(TOPICS[87], "橋");
        assert_eq!(QUESTION_LIMIT, 40);
    }

    #[test]
    fn new_requires_four_players() {
        let mut rng = StdRng::seed_from_u64(1);
        assert_eq!(
            InsiderGame::new(&[1, 2, 3], None, &mut rng).unwrap_err(),
            "4人以上必要です"
        );
    }

    #[test]
    fn roles_are_distinct_players() {
        let g = game();
        assert_ne!(g.master, g.insider);
        assert!(g.players.contains(&g.master));
        assert!(g.players.contains(&g.insider));
        assert_eq!(g.topic, "りんご");
        assert_eq!(g.citizens().len(), 3);
        assert!(!g.citizens().contains(&g.insider));
        assert!(g.citizens().contains(&g.master));
    }

    #[test]
    fn answer_limit_gives_insider_win() {
        let mut rng = StdRng::seed_from_u64(3);
        let mut g =
            InsiderGame::with_question_limit(&[1, 2, 3, 4], Some("猫".to_string()), &mut rng, 2)
                .unwrap();
        assert!(g.answer_question());
        assert_eq!(g.phase, Phase::Question);
        assert!(g.answer_question());
        assert_eq!(g.phase, Phase::Done);
        assert_eq!(g.result, Some(GameResult::Insider));
        assert!(!g.answer_question());
    }

    #[test]
    fn guess_and_vote_citizens_win() {
        let mut g = game();
        let citizen = g.citizens().into_iter().find(|&p| p != g.master).unwrap();
        // マスターは当てられない
        assert!(!g.guess_topic(g.master, "りんご"));
        // 外れはフェーズが進まない
        assert!(!g.guess_topic(citizen, "みかん"));
        assert_eq!(g.phase, Phase::Question);
        // 正解（空白・全角の揺れは正規化で吸収）
        assert!(g.guess_topic(citizen, " りんご "));
        assert_eq!(g.phase, Phase::Vote);
        assert_eq!(g.guesser, Some(citizen));
        // マスターへの投票は不可
        assert!(!g.vote(citizen, g.master));
        // 全員が潜入者に投票
        for p in [1, 2, 3, 4] {
            assert!(g.vote(p, g.insider));
        }
        assert!(g.all_voted());
        assert_eq!(g.settle(), GameResult::Citizens);
        assert_eq!(g.phase, Phase::Done);
    }

    #[test]
    fn tied_top_vote_gives_insider_win() {
        let mut g = game();
        let citizen = g.citizens().into_iter().find(|&p| p != g.master).unwrap();
        assert!(g.guess_topic(citizen, "りんご"));
        let others: Vec<u64> = [1, 2, 3, 4]
            .into_iter()
            .filter(|&p| p != g.master && p != g.insider)
            .collect();
        // 潜入者と市民に2票ずつ割れる想定で投票
        assert!(g.vote(1, g.insider));
        assert!(g.vote(2, g.insider));
        assert!(g.vote(3, others[0]));
        assert!(g.vote(4, others[0]));
        assert_eq!(g.settle(), GameResult::Insider);
    }

    #[test]
    fn settle_without_votes_is_insider() {
        let mut g = game();
        let citizen = g.citizens().into_iter().find(|&p| p != g.master).unwrap();
        assert!(g.guess_topic(citizen, "りんご"));
        assert_eq!(g.settle(), GameResult::Insider);
    }

    #[test]
    fn settle_before_vote_returns_default() {
        let mut g = game();
        // question フェーズでは result 未確定 → 既定の insider
        assert_eq!(g.settle(), GameResult::Insider);
        assert_eq!(g.phase, Phase::Question);
    }
}
