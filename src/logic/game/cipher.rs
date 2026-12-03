//! 暗号バトルの純ロジック（Discord 非依存）。元: core/game/cipher/cipher.py
//!
//! Decrypto 系のチーム対抗ワードゲーム:
//! - 2チーム対抗。各チームは自分たちだけが知る4つの合言葉（番号1〜4）を持つ。
//! - 毎ラウンド、暗号担当が3つの数字のコード（1〜4から重複なし）を引き、
//!   各数字の合言葉を連想させるヒントを3つ出す。
//! - 相手チームはヒントの履歴からコードの傍受を試みる（初ラウンドは傍受なし）。
//! - 自チームの解読失敗が2回、または相手に2回傍受されると負け。
//! - 8ラウンドで決着しない場合は「傍受トークン−失敗トークン」の多い方の勝ち。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::BTreeMap;

/// 合言葉バンク（Python版 WORDS から機械抽出。全て自作）。
pub const WORDS: &[&str] = &[
    "りんご",
    "バナナ",
    "みかん",
    "ぶどう",
    "もも",
    "すいか",
    "メロン",
    "いちご",
    "レモン",
    "パイナップル",
    "ねこ",
    "いぬ",
    "うさぎ",
    "パンダ",
    "ペンギン",
    "ライオン",
    "ぞう",
    "きりん",
    "さる",
    "くま",
    "とり",
    "さかな",
    "かめ",
    "へび",
    "かえる",
    "ちょう",
    "とんぼ",
    "あり",
    "はち",
    "いるか",
    "がっこう",
    "びょういん",
    "えき",
    "くうこう",
    "としょかん",
    "こうえん",
    "うみ",
    "やま",
    "かわ",
    "もり",
    "たいよう",
    "つき",
    "ほし",
    "ゆき",
    "あめ",
    "そら",
    "かぜ",
    "なみ",
    "ひかり",
    "ゆめ",
    "ピアノ",
    "ギター",
    "たいこ",
    "フルート",
    "バイオリン",
    "トランペット",
    "ハーモニカ",
    "タンバリン",
    "オルガン",
    "木琴",
    "サッカー",
    "野球",
    "テニス",
    "水泳",
    "スキー",
    "ボクシング",
    "柔道",
    "剣道",
    "マラソン",
    "卓球",
    "カレー",
    "ラーメン",
    "すし",
    "ピザ",
    "ハンバーガー",
    "パンケーキ",
    "プリン",
    "アイス",
    "チョコ",
    "クッキー",
    "コーヒー",
    "お茶",
    "ジュース",
    "ミルク",
    "ワイン",
    "ビール",
    "スープ",
    "みそ汁",
    "サラダ",
    "オムライス",
    "傘",
    "時計",
    "眼鏡",
    "帽子",
    "靴",
    "鞄",
    "鍵",
    "本",
    "鉛筆",
    "消しゴム",
    "車",
    "電車",
    "飛行機",
    "船",
    "自転車",
    "バス",
    "バイク",
    "ロケット",
    "気球",
    "ヘリコプター",
    "春",
    "夏",
    "秋",
    "冬",
    "朝",
    "夜",
    "歌",
    "映画",
    "写真",
    "手紙",
    "医者",
    "先生",
    "警察",
    "消防士",
    "料理人",
    "歌手",
    "画家",
    "農家",
    "漁師",
    "大工",
    "東京",
    "大阪",
    "京都",
    "北海道",
    "沖縄",
    "富士山",
    "桜",
    "紅葉",
    "雪だるま",
    "花火",
    "誕生日",
    "結婚",
    "卒業",
    "旅行",
    "祭り",
    "運動会",
    "試験",
    "仕事",
    "休日",
    "約束",
    "笑顔",
    "涙",
    "怒り",
    "驚き",
    "眠気",
    "空腹",
    "勇気",
    "優しさ",
    "秘密",
    "宝物",
];

pub const MAX_ROUNDS: i32 = 8;
pub const LOSE_TOKENS: i32 = 2;

/// 1〜4から重複なしで3つ並べた全コード（24通り。Python版 ALL_CODES）。
pub fn all_codes() -> Vec<(u8, u8, u8)> {
    let mut out = Vec::new();
    for a in 1..=4u8 {
        for b in 1..=4u8 {
            for c in 1..=4u8 {
                if a != b && b != c && a != c {
                    out.push((a, b, c));
                }
            }
        }
    }
    out
}

pub fn code_label(code: (u8, u8, u8)) -> String {
    format!("{}-{}-{}", code.0, code.1, code.2)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Hints,
    Guesses,
    Resolved,
    Done,
}

/// ラウンド履歴1件（Python版 history の dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HistoryEntry {
    pub code: (u8, u8, u8),
    pub hints: Vec<String>,
    pub intercepted: bool,
    pub decoded: bool,
}

/// `resolve_round` の戻り値（Python版の {team: {intercepted, decoded}} に対応）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolveEvents {
    /// [チーム0, チーム1] の「相手に傍受されたか」。
    pub intercepted: [bool; 2],
    /// [チーム0, チーム1] の「自チームで解読できたか」。
    pub decoded: [bool; 2],
}

/// 2チーム対抗の暗号戦。teams は [チーム0のuid列, チーム1のuid列]。
pub struct CipherGame {
    pub teams: [Vec<u64>; 2],
    pub keywords: [Vec<String>; 2],
    pub round_index: i32,
    pub codes: [Option<(u8, u8, u8)>; 2],
    pub hints: [Option<Vec<String>>; 2],
    pub intercepts: [Option<(u8, u8, u8)>; 2],
    pub decodes: [Option<(u8, u8, u8)>; 2],
    /// そのチームが「奪った」傍受トークン。
    pub intercept_tokens: [i32; 2],
    /// そのチームの解読失敗トークン。
    pub miscom_tokens: [i32; 2],
    pub history: [Vec<HistoryEntry>; 2],
    /// 勝ちチーム番号。引き分けは -1、未決着は None。
    pub winner: Option<i32>,
    pub phase: Phase,
}

impl CipherGame {
    pub fn new(teams: [Vec<u64>; 2], keywords: [Vec<String>; 2]) -> Result<Self, String> {
        if teams.iter().any(|t| t.len() < 2) {
            return Err("2チーム・各2名以上が必要です".to_string());
        }
        Ok(Self {
            teams,
            keywords,
            round_index: -1,
            codes: [None, None],
            hints: [None, None],
            intercepts: [None, None],
            decodes: [None, None],
            intercept_tokens: [0, 0],
            miscom_tokens: [0, 0],
            history: [Vec::new(), Vec::new()],
            winner: None,
            phase: Phase::Hints,
        })
    }

    pub fn team_of(&self, user_id: u64) -> Option<usize> {
        self.teams.iter().position(|t| t.contains(&user_id))
    }

    pub fn finished(&self) -> bool {
        self.winner.is_some()
    }

    pub fn encryptor(&self, team: usize) -> u64 {
        let members = &self.teams[team];
        members[self.round_index.rem_euclid(members.len() as i32) as usize]
    }

    /// 次のラウンドを開始する。開始できなければ false（ゲーム終了済み）。
    pub fn start_round<R: Rng>(&mut self, rng: &mut R) -> bool {
        if self.finished() {
            return false;
        }
        self.round_index += 1;
        if self.round_index >= MAX_ROUNDS {
            self.finish_by_score();
            return false;
        }
        for code in self.codes.iter_mut() {
            let mut digits = [1u8, 2, 3, 4];
            digits.shuffle(rng);
            *code = Some((digits[0], digits[1], digits[2]));
        }
        self.hints = [None, None];
        self.intercepts = [None, None];
        self.decodes = [None, None];
        self.phase = Phase::Hints;
        true
    }

    pub fn submit_hints(&mut self, team: usize, user_id: u64, hints: &[String]) -> bool {
        if self.phase != Phase::Hints || self.hints[team].is_some() {
            return false;
        }
        if user_id != self.encryptor(team) {
            return false;
        }
        let cleaned: Vec<String> = hints.iter().map(|h| h.trim().to_string()).collect();
        if cleaned.len() != 3 || cleaned.iter().any(|h| h.is_empty()) {
            return false;
        }
        self.hints[team] = Some(cleaned);
        if self.hints.iter().all(|h| h.is_some()) {
            self.phase = Phase::Guesses;
        }
        true
    }

    pub fn all_hints_in(&self) -> bool {
        self.hints.iter().all(|h| h.is_some())
    }

    /// team が相手チームのコードを傍受として提出する（初ラウンドは不可）。
    pub fn submit_intercept(&mut self, team: usize, user_id: u64, code: (u8, u8, u8)) -> bool {
        if self.phase != Phase::Guesses || self.round_index <= 0 {
            return false;
        }
        if self.team_of(user_id) != Some(team) || self.intercepts[team].is_some() {
            return false;
        }
        if !all_codes().contains(&code) {
            return false;
        }
        self.intercepts[team] = Some(code);
        true
    }

    pub fn submit_decode(&mut self, team: usize, user_id: u64, code: (u8, u8, u8)) -> bool {
        if self.phase != Phase::Guesses {
            return false;
        }
        if self.team_of(user_id) != Some(team) || self.decodes[team].is_some() {
            return false;
        }
        if !all_codes().contains(&code) {
            return false;
        }
        self.decodes[team] = Some(code);
        true
    }

    pub fn guesses_complete(&self) -> bool {
        if self.decodes.iter().any(|d| d.is_none()) {
            return false;
        }
        if self.round_index > 0 && self.intercepts.iter().any(|i| i.is_none()) {
            return false;
        }
        true
    }

    /// このラウンドを解決する（未提出は失敗扱い）。guesses 以外では None。
    pub fn resolve_round(&mut self) -> Option<ResolveEvents> {
        if self.phase != Phase::Guesses {
            return None;
        }
        let mut events = ResolveEvents {
            intercepted: [false; 2],
            decoded: [false; 2],
        };
        for team in 0..2 {
            let opp = 1 - team;
            let intercepted = self.round_index > 0 && self.intercepts[opp] == self.codes[team];
            if intercepted {
                self.intercept_tokens[opp] += 1;
            }
            let decoded = self.decodes[team] == self.codes[team];
            if !decoded {
                self.miscom_tokens[team] += 1;
            }
            self.history[team].push(HistoryEntry {
                code: self.codes[team].unwrap(),
                hints: self.hints[team].clone().unwrap_or_default(),
                intercepted,
                decoded,
            });
            events.intercepted[team] = intercepted;
            events.decoded[team] = decoded;
        }
        self.phase = Phase::Resolved;
        self.check_end();
        Some(events)
    }

    fn team_lost(&self, team: usize) -> bool {
        self.miscom_tokens[team] >= LOSE_TOKENS || self.intercept_tokens[1 - team] >= LOSE_TOKENS
    }

    fn check_end(&mut self) {
        let lost = [self.team_lost(0), self.team_lost(1)];
        if lost[0] && lost[1] {
            self.winner = Some(-1);
        } else if lost[0] {
            self.winner = Some(1);
        } else if lost[1] {
            self.winner = Some(0);
        } else if self.round_index >= MAX_ROUNDS - 1 {
            self.finish_by_score();
        }
    }

    fn finish_by_score(&mut self) {
        let scores = [
            self.intercept_tokens[0] - self.miscom_tokens[0],
            self.intercept_tokens[1] - self.miscom_tokens[1],
        ];
        if scores[0] == scores[1] {
            self.winner = Some(-1);
        } else {
            self.winner = Some(if scores[0] > scores[1] { 0 } else { 1 });
        }
        self.phase = Phase::Done;
    }

    /// 公開済みヒントを合言葉の番号ごとに蓄積して返す（推理材料の表示用）。
    pub fn hints_by_slot(&self, team: usize) -> BTreeMap<u8, Vec<String>> {
        let mut slots: BTreeMap<u8, Vec<String>> = (1..=4u8).map(|d| (d, Vec::new())).collect();
        for entry in &self.history[team] {
            for (digit, hint) in entry.code_digits().iter().zip(entry.hints.iter()) {
                slots.get_mut(digit).unwrap().push(hint.clone());
            }
        }
        slots
    }
}

impl HistoryEntry {
    fn code_digits(&self) -> [u8; 3] {
        [self.code.0, self.code.1, self.code.2]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn game() -> CipherGame {
        CipherGame::new(
            [vec![10, 11], vec![20, 21]],
            [
                vec!["a".into(), "b".into(), "c".into(), "d".into()],
                vec!["w".into(), "x".into(), "y".into(), "z".into()],
            ],
        )
        .unwrap()
    }

    fn hints() -> Vec<String> {
        vec!["h1".into(), "h2".into(), "h3".into()]
    }

    #[test]
    fn words_bank_size() {
        assert_eq!(WORDS.len(), 160);
        assert_eq!(WORDS[0], "りんご");
        assert_eq!(WORDS[159], "宝物");
    }

    #[test]
    fn all_codes_are_24_permutations() {
        let codes = all_codes();
        assert_eq!(codes.len(), 24);
        assert!(codes.contains(&(1, 2, 3)));
        assert!(!codes.contains(&(1, 1, 2)));
        assert_eq!(code_label((4, 2, 3)), "4-2-3");
    }

    #[test]
    fn new_requires_two_players_per_team() {
        assert!(CipherGame::new([vec![10], vec![20, 21]], [vec![], vec![]]).is_err());
    }

    #[test]
    fn team_of_and_encryptor_rotation() {
        let mut rng = StdRng::seed_from_u64(3);
        let mut g = game();
        assert_eq!(g.team_of(11), Some(0));
        assert_eq!(g.team_of(99), None);
        assert!(g.start_round(&mut rng));
        assert_eq!(g.encryptor(0), 10);
        assert_eq!(g.encryptor(1), 20);
    }

    #[test]
    fn hints_must_come_from_encryptor_and_be_three() {
        let mut rng = StdRng::seed_from_u64(3);
        let mut g = game();
        g.start_round(&mut rng);
        assert!(!g.submit_hints(0, 11, &hints())); // 暗号担当でない
        assert!(!g.submit_hints(0, 10, &["only".into()]));
        assert!(!g.submit_hints(0, 10, &["a".into(), " ".into(), "c".into()]));
        assert!(g.submit_hints(0, 10, &hints()));
        assert!(!g.all_hints_in());
        assert!(g.submit_hints(1, 20, &hints()));
        assert!(g.all_hints_in());
        assert_eq!(g.phase, Phase::Guesses);
    }

    #[test]
    fn first_round_has_no_intercept_and_decode_resolves() {
        let mut rng = StdRng::seed_from_u64(5);
        let mut g = game();
        g.start_round(&mut rng);
        g.submit_hints(0, 10, &hints());
        g.submit_hints(1, 20, &hints());
        let code0 = g.codes[0].unwrap();
        let code1 = g.codes[1].unwrap();
        assert!(!g.submit_intercept(0, 10, code1)); // 初ラウンドは傍受不可
        assert!(g.submit_decode(0, 10, code0));
        assert!(g.submit_decode(1, 20, code1));
        assert!(g.guesses_complete());
        let ev = g.resolve_round().unwrap();
        assert_eq!(ev.decoded, [true, true]);
        assert_eq!(ev.intercepted, [false, false]);
        assert_eq!(g.miscom_tokens, [0, 0]);
        assert_eq!(g.history[0].len(), 1);
        assert_eq!(g.phase, Phase::Resolved);
    }

    #[test]
    fn intercept_and_miscom_tokens_end_game() {
        let mut rng = StdRng::seed_from_u64(7);
        let mut g = game();
        // ラウンド0: 両チーム解読失敗（miscom 1ずつ）
        g.start_round(&mut rng);
        g.submit_hints(0, g.encryptor(0), &hints());
        g.submit_hints(1, g.encryptor(1), &hints());
        let wrong = (1, 2, 3);
        let c0 = g.codes[0].unwrap();
        let c1 = g.codes[1].unwrap();
        let w0 = if wrong == c0 { (1, 2, 4) } else { wrong };
        let w1 = if wrong == c1 { (1, 2, 4) } else { wrong };
        g.submit_decode(0, 10, w0);
        g.submit_decode(1, 20, w1);
        g.resolve_round();
        assert_eq!(g.miscom_tokens, [1, 1]);
        // ラウンド1: チーム1がチーム0のコードを傍受し、チーム0はまた失敗 → チーム0の負け
        assert!(g.start_round(&mut rng));
        g.submit_hints(0, g.encryptor(0), &hints());
        g.submit_hints(1, g.encryptor(1), &hints());
        let c0 = g.codes[0].unwrap();
        let c1 = g.codes[1].unwrap();
        assert!(g.submit_intercept(1, 20, c0));
        assert!(g.submit_intercept(0, 10, (2, 1, 3)));
        g.submit_decode(
            0,
            11,
            if c0 == (1, 2, 3) {
                (1, 2, 4)
            } else {
                (1, 2, 3)
            },
        );
        g.submit_decode(1, 21, c1);
        let ev = g.resolve_round().unwrap();
        assert!(ev.intercepted[0]);
        assert_eq!(g.intercept_tokens[1], 1);
        assert_eq!(g.miscom_tokens[0], 2);
        assert_eq!(g.winner, Some(1));
        assert!(g.finished());
    }

    #[test]
    fn hints_by_slot_accumulates() {
        let mut rng = StdRng::seed_from_u64(11);
        let mut g = game();
        g.start_round(&mut rng);
        let code0 = g.codes[0].unwrap();
        g.submit_hints(0, 10, &hints());
        g.submit_hints(1, 20, &hints());
        g.submit_decode(0, 10, code0);
        g.submit_decode(1, 20, g.codes[1].unwrap());
        g.resolve_round();
        let slots = g.hints_by_slot(0);
        let digits = [code0.0, code0.1, code0.2];
        for (i, d) in digits.iter().enumerate() {
            assert_eq!(slots[d], vec![format!("h{}", i + 1)]);
        }
    }
}
