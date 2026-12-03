//! コードネーム型チーム連想ゲームの純粋ロジックと単語バンク。
//! 元: core/game/codenames/codenames.py ＋ 状態テキストは core/game/codenames/cog.py
//!
//! 25単語の盤面に、赤9・青8（先手チームが1枚多い）・中立7・暗殺者1 を割り付ける。
//! リーダーは「ヒント単語＋個数」を出し、味方はその数＋1回まで単語を選べる。
//! 盤面画像とパネル配線は配線層の責務。

use rand::seq::SliceRandom;
use rand::Rng;

/// cog 側の定数（core/game/codenames/cog.py）。
pub const GAME_ID: &str = "codenames";
pub const RECRUIT_SECONDS: u64 = 45;
pub const COLOR: u32 = 0xFFFFFF;

/// 単語バンク（一般名詞のみの自作リスト、250語）。Python版 `WORD_BANK`。
pub const WORD_BANK: [&str; 250] = [
    "りんご",
    "みかん",
    "バナナ",
    "ぶどう",
    "もも",
    "すいか",
    "メロン",
    "レモン",
    "いちご",
    "さくらんぼ",
    "犬",
    "猫",
    "うさぎ",
    "馬",
    "牛",
    "豚",
    "鳥",
    "魚",
    "亀",
    "蛇",
    "象",
    "ライオン",
    "熊",
    "狐",
    "狸",
    "猿",
    "鹿",
    "狼",
    "蝶",
    "蜂",
    "海",
    "山",
    "川",
    "森",
    "島",
    "湖",
    "砂漠",
    "谷",
    "滝",
    "洞窟",
    "太陽",
    "月",
    "星",
    "雲",
    "雨",
    "雪",
    "雷",
    "虹",
    "風",
    "霧",
    "桜",
    "梅",
    "松",
    "竹",
    "菊",
    "紅葉",
    "薔薇",
    "向日葵",
    "朝顔",
    "たんぽぽ",
    "学校",
    "病院",
    "駅",
    "空港",
    "港",
    "城",
    "寺",
    "神社",
    "図書館",
    "美術館",
    "橋",
    "塔",
    "公園",
    "市場",
    "劇場",
    "ホテル",
    "レストラン",
    "パン屋",
    "温泉",
    "牧場",
    "電車",
    "バス",
    "飛行機",
    "船",
    "自転車",
    "バイク",
    "トラック",
    "タクシー",
    "ロケット",
    "気球",
    "傘",
    "眼鏡",
    "時計",
    "鍵",
    "椅子",
    "机",
    "ベッド",
    "鏡",
    "はさみ",
    "包丁",
    "本",
    "新聞",
    "手紙",
    "写真",
    "地図",
    "辞書",
    "ノート",
    "鉛筆",
    "消しゴム",
    "定規",
    "ギター",
    "ピアノ",
    "太鼓",
    "笛",
    "バイオリン",
    "トランペット",
    "鈴",
    "ハープ",
    "三味線",
    "琴",
    "剣",
    "盾",
    "槍",
    "弓",
    "冠",
    "指輪",
    "宝石",
    "金貨",
    "宝箱",
    "鍵穴",
    "王様",
    "女王",
    "騎士",
    "魔法使い",
    "勇者",
    "海賊",
    "忍者",
    "侍",
    "農民",
    "商人",
    "医師",
    "看護師",
    "先生",
    "警察官",
    "消防士",
    "大工",
    "漁師",
    "画家",
    "歌手",
    "選手",
    "春",
    "夏",
    "秋",
    "冬",
    "朝",
    "昼",
    "夜",
    "昨日",
    "今日",
    "明日",
    "水",
    "火",
    "土",
    "金",
    "木",
    "石",
    "鉄",
    "ガラス",
    "氷",
    "炎",
    "赤",
    "青",
    "黄",
    "緑",
    "紫",
    "黒",
    "白",
    "金色",
    "銀色",
    "桃色",
    "頭",
    "目",
    "耳",
    "鼻",
    "口",
    "手",
    "足",
    "心臓",
    "翼",
    "尻尾",
    "卵",
    "牛乳",
    "チーズ",
    "バター",
    "塩",
    "砂糖",
    "醤油",
    "味噌",
    "米",
    "麦",
    "寿司",
    "ラーメン",
    "カレー",
    "パン",
    "ケーキ",
    "クッキー",
    "飴",
    "餅",
    "蕎麦",
    "うどん",
    "東京",
    "大阪",
    "京都",
    "北海道",
    "沖縄",
    "富士山",
    "日本",
    "地球",
    "宇宙",
    "月面",
    "夢",
    "愛",
    "力",
    "光",
    "影",
    "声",
    "歌",
    "踊り",
    "涙",
    "笑顔",
    "時",
    "運命",
    "秘密",
    "約束",
    "希望",
    "勇気",
    "知恵",
    "真実",
    "嘘",
    "奇跡",
    "鐘",
    "太鼓橋",
    "旗",
    "船出",
    "収穫",
    "祭り",
    "花火",
    "雪だるま",
    "凧",
    "独楽",
];

/// チーム名。Python版 `TEAMS`。
pub const TEAMS: [&str; 2] = ["red", "blue"];
/// 盤面の単語数。
pub const BOARD_SIZE: usize = 25;

/// チームの表示名（Python版 `TEAM_LABEL`）。red/blue 以外は None。
pub fn team_label(team: &str) -> Option<&'static str> {
    match team {
        "red" => Some("🔴 赤チーム"),
        "blue" => Some("🔵 青チーム"),
        _ => None,
    }
}

/// 相手チーム。Python版は "red" 以外を渡すと "red" を返す。
pub fn other_team(team: &str) -> &'static str {
    if team == "red" {
        "blue"
    } else {
        "red"
    }
}

/// 盤面マスの正体。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeyKind {
    Red,
    Blue,
    Neutral,
    Assassin,
}

impl KeyKind {
    /// Python版の文字列表現。
    pub fn as_str(&self) -> &'static str {
        match self {
            KeyKind::Red => "red",
            KeyKind::Blue => "blue",
            KeyKind::Neutral => "neutral",
            KeyKind::Assassin => "assassin",
        }
    }

    /// cog.py の `KIND_MARK`。
    pub fn mark(&self) -> &'static str {
        match self {
            KeyKind::Red => "🔴",
            KeyKind::Blue => "🔵",
            KeyKind::Neutral => "⚪",
            KeyKind::Assassin => "💀",
        }
    }

    fn is_team(&self, team: &str) -> bool {
        matches!(
            (self, team),
            (KeyKind::Red, "red") | (KeyKind::Blue, "blue")
        )
    }
}

/// ゲームの段階。Python版の文字列 "hint" / "guess" / "done" に対応。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Hint,
    Guess,
    Done,
}

/// 単語を選んだ結果。Python版 `guess` の戻り値 dict に対応。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GuessEvent {
    pub index: usize,
    pub word: String,
    pub kind: KeyKind,
    pub turn_end: bool,
    pub winner: Option<String>,
}

#[derive(Debug, Clone)]
pub struct CodenamesGame {
    pub words: Vec<String>,
    /// index → 正体。
    pub key: Vec<KeyKind>,
    pub revealed: Vec<bool>,
    /// ヒントを出すチーム。
    pub turn: String,
    pub phase: Phase,
    pub guesses_left: i64,
    pub winner: Option<String>,
    pub loser_reason: String,
    pub last_hint: Option<(String, i64)>,
}

impl CodenamesGame {
    pub fn new<R: Rng>(first_team: &str, rng: &mut R) -> Self {
        let words: Vec<String> = WORD_BANK
            .choose_multiple(rng, BOARD_SIZE)
            .map(|w| w.to_string())
            .collect();
        let second = other_team(first_team);
        let first_kind = if first_team == "red" {
            KeyKind::Red
        } else {
            KeyKind::Blue
        };
        let second_kind = if second == "red" {
            KeyKind::Red
        } else {
            KeyKind::Blue
        };
        let mut key: Vec<KeyKind> = Vec::with_capacity(BOARD_SIZE);
        key.extend(std::iter::repeat_n(first_kind, 9));
        key.extend(std::iter::repeat_n(second_kind, 8));
        key.extend(std::iter::repeat_n(KeyKind::Neutral, 7));
        key.push(KeyKind::Assassin);
        key.shuffle(rng);
        CodenamesGame {
            words,
            key,
            revealed: vec![false; BOARD_SIZE],
            turn: first_team.to_string(),
            phase: Phase::Hint,
            guesses_left: 0,
            winner: None,
            loser_reason: String::new(),
            last_hint: None,
        }
    }

    /// そのチームの未開示の単語数。
    pub fn remaining(&self, team: &str) -> i64 {
        self.key
            .iter()
            .enumerate()
            .filter(|(i, k)| k.is_team(team) && !self.revealed[*i])
            .count() as i64
    }

    pub fn give_hint(&mut self, team: &str, word: &str, count: i64) -> Result<(), &'static str> {
        if self.phase != Phase::Hint || team != self.turn {
            return Err("今はヒントを出せる状態ではありません");
        }
        if word.trim().is_empty() {
            return Err("ヒントの単語を入力してください");
        }
        if self.words.iter().any(|w| w == word.trim()) {
            return Err("盤面にある単語そのものはヒントにできません");
        }
        if !(0..=9).contains(&count) {
            return Err("個数は0〜9です");
        }
        self.phase = Phase::Guess;
        self.guesses_left = count + 1; // ヒントの個数＋1回まで選べる
        self.last_hint = Some((word.trim().to_string(), count));
        Ok(())
    }

    pub fn guess(&mut self, team: &str, index: usize) -> Result<GuessEvent, &'static str> {
        if self.phase != Phase::Guess || team != self.turn {
            return Err("今は選べる状態ではありません");
        }
        if index >= BOARD_SIZE || self.revealed[index] {
            return Err("その単語は選べません");
        }
        self.revealed[index] = true;
        let kind = self.key[index];
        let mut event = GuessEvent {
            index,
            word: self.words[index].clone(),
            kind,
            turn_end: false,
            winner: None,
        };
        if kind == KeyKind::Assassin {
            self.winner = Some(other_team(team).to_string());
            self.loser_reason = "assassin".to_string();
            self.phase = Phase::Done;
            event.winner = self.winner.clone();
            return Ok(event);
        }
        for t in TEAMS {
            if self.remaining(t) == 0 {
                self.winner = Some(t.to_string());
                self.phase = Phase::Done;
                event.winner = self.winner.clone();
                return Ok(event);
            }
        }
        if kind.is_team(team) {
            self.guesses_left -= 1;
            if self.guesses_left <= 0 {
                self.end_turn(&mut event);
            }
        } else {
            self.end_turn(&mut event);
        }
        Ok(event)
    }

    pub fn pass_turn(&mut self, team: &str) -> Result<(), &'static str> {
        if self.phase != Phase::Guess || team != self.turn {
            return Err("今はパスできません");
        }
        let mut event = GuessEvent {
            index: 0,
            word: String::new(),
            kind: KeyKind::Neutral,
            turn_end: false,
            winner: None,
        };
        self.end_turn(&mut event);
        Ok(())
    }

    fn end_turn(&mut self, event: &mut GuessEvent) {
        self.turn = other_team(&self.turn).to_string();
        self.phase = Phase::Hint;
        self.guesses_left = 0;
        event.turn_end = true;
    }
}

/// 状態テキスト（cog.py の `status_text`）。
/// リーダー名は session 側の表示名を渡す。
pub fn status_text(
    game: &CodenamesGame,
    red_leader: &str,
    blue_leader: &str,
    note: &str,
) -> String {
    let mut text = format!(
        "残り: 🔴 {}枚 ／ 🔵 {}枚\nリーダー: 🔴 {} ／ 🔵 {}\n",
        game.remaining("red"),
        game.remaining("blue"),
        red_leader,
        blue_leader
    );
    match game.phase {
        Phase::Done => {
            let winner = game.winner.as_deref().unwrap_or("");
            text += &format!("🏆 {} の勝ちです。", team_label(winner).unwrap_or(winner));
            if game.loser_reason == "assassin" {
                text += "（暗殺者を選んでしまいました）";
            }
        }
        Phase::Hint => {
            text += &format!(
                "{} のリーダーはヒントを出してください。",
                team_label(&game.turn).unwrap_or(&game.turn)
            );
        }
        Phase::Guess => {
            let (word, count) = game.last_hint.clone().unwrap_or_default();
            text += &format!(
                "{} のヒント: 「{}」 {}個（あと {} 回選べます。パスもできます）",
                team_label(&game.turn).unwrap_or(&game.turn),
                word,
                count,
                game.guesses_left
            );
        }
    }
    if !note.is_empty() {
        text += &format!("\n{}", note);
    }
    text
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    /// オラクルと同じ固定レイアウト（red 9 / blue 8 / neutral 7 / assassin 1、未シャッフル）。
    fn fixed_game() -> CodenamesGame {
        let mut key = vec![KeyKind::Red; 9];
        key.extend(std::iter::repeat_n(KeyKind::Blue, 8));
        key.extend(std::iter::repeat_n(KeyKind::Neutral, 7));
        key.push(KeyKind::Assassin);
        CodenamesGame {
            words: WORD_BANK[..25].iter().map(|w| w.to_string()).collect(),
            key,
            revealed: vec![false; 25],
            turn: "red".to_string(),
            phase: Phase::Hint,
            guesses_left: 0,
            winner: None,
            loser_reason: String::new(),
            last_hint: None,
        }
    }

    #[test]
    fn word_bank_shape() {
        assert_eq!(WORD_BANK.len(), 250);
        assert_eq!(&WORD_BANK[..3], ["りんご", "みかん", "バナナ"]);
        assert_eq!(&WORD_BANK[247..], ["雪だるま", "凧", "独楽"]);
        assert_eq!(other_team("red"), "blue");
        assert_eq!(other_team("blue"), "red");
        assert_eq!(team_label("red"), Some("🔴 赤チーム"));
        assert_eq!(team_label("blue"), Some("🔵 青チーム"));
    }

    #[test]
    fn new_game_distribution() {
        let mut rng = StdRng::seed_from_u64(3);
        let g = CodenamesGame::new("red", &mut rng);
        assert_eq!(g.words.len(), 25);
        let mut sorted = g.words.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 25); // 重複なし
        assert_eq!(g.remaining("red"), 9);
        assert_eq!(g.remaining("blue"), 8);
        assert_eq!(g.key.iter().filter(|k| **k == KeyKind::Neutral).count(), 7);
        assert_eq!(g.key.iter().filter(|k| **k == KeyKind::Assassin).count(), 1);
        // 先手 blue のときは blue が9枚
        let mut rng = StdRng::seed_from_u64(3);
        let g = CodenamesGame::new("blue", &mut rng);
        assert_eq!(g.remaining("blue"), 9);
        assert_eq!(g.remaining("red"), 8);
        assert_eq!(g.turn, "blue");
    }

    #[test]
    fn hint_errors() {
        // 文言はすべて Python 原本の ValueError と同一（オラクル採取）
        let mut g = fixed_game();
        assert_eq!(
            g.give_hint("blue", "x", 1).unwrap_err(),
            "今はヒントを出せる状態ではありません"
        );
        assert_eq!(
            g.give_hint("red", "  ", 1).unwrap_err(),
            "ヒントの単語を入力してください"
        );
        assert_eq!(
            g.give_hint("red", WORD_BANK[0], 1).unwrap_err(),
            "盤面にある単語そのものはヒントにできません"
        );
        assert_eq!(
            g.give_hint("red", "ほげ", 10).unwrap_err(),
            "個数は0〜9です"
        );
        assert_eq!(
            g.give_hint("red", "ほげ", -1).unwrap_err(),
            "個数は0〜9です"
        );
        assert_eq!(
            g.guess("red", 0).unwrap_err(),
            "今は選べる状態ではありません"
        );
        assert_eq!(g.pass_turn("red").unwrap_err(), "今はパスできません");
    }

    #[test]
    fn guess_flow() {
        let mut g = fixed_game();
        g.give_hint("red", " 果物 ", 2).unwrap();
        assert_eq!(g.phase, Phase::Guess);
        assert_eq!(g.guesses_left, 3); // 個数+1
        assert_eq!(g.last_hint, Some(("果物".to_string(), 2)));

        let ev = g.guess("red", 0).unwrap(); // 自チーム
        assert_eq!(
            ev,
            GuessEvent {
                index: 0,
                word: "りんご".to_string(),
                kind: KeyKind::Red,
                turn_end: false,
                winner: None,
            }
        );
        assert_eq!(g.guesses_left, 2);
        assert_eq!(g.remaining("red"), 8);

        let ev = g.guess("red", 17).unwrap(); // 中立 → ターン終了
        assert_eq!(ev.kind, KeyKind::Neutral);
        assert_eq!(ev.word, "魚");
        assert!(ev.turn_end);
        assert_eq!(g.phase, Phase::Hint);
        assert_eq!(g.turn, "blue");
        // 開示済みは選べない（ただし手番・フェーズ違いが先に判定される）
        assert_eq!(
            g.guess("blue", 0).unwrap_err(),
            "今は選べる状態ではありません"
        );

        g.give_hint("blue", "あお", 0).unwrap();
        assert_eq!(g.guesses_left, 1);
        let ev = g.guess("blue", 9).unwrap(); // 自チームだが回数切れでターン終了
        assert_eq!(ev.kind, KeyKind::Blue);
        assert!(ev.turn_end);
        assert_eq!(g.phase, Phase::Hint);
        assert_eq!(g.turn, "red");
    }

    #[test]
    fn pass_flow() {
        let mut g = fixed_game();
        g.give_hint("red", "あか", 3).unwrap();
        g.pass_turn("red").unwrap();
        assert_eq!(g.phase, Phase::Hint);
        assert_eq!(g.turn, "blue");
        assert_eq!(g.guesses_left, 0);
    }

    #[test]
    fn assassin_loses_immediately() {
        let mut g = fixed_game();
        g.give_hint("red", "x", 1).unwrap();
        let ev = g.guess("red", 24).unwrap();
        assert_eq!(ev.kind, KeyKind::Assassin);
        assert_eq!(ev.word, "狸");
        assert_eq!(ev.winner.as_deref(), Some("blue"));
        assert!(!ev.turn_end);
        assert_eq!(g.winner.as_deref(), Some("blue"));
        assert_eq!(g.loser_reason, "assassin");
        assert_eq!(g.phase, Phase::Done);
    }

    #[test]
    fn win_by_completing_opponent() {
        // 相手の最後の1枚を当ててしまうと相手の勝ち（オラクル採取）
        let mut g = fixed_game();
        g.revealed = vec![true; 25];
        g.revealed[0] = false; // red の残り1枚
        g.revealed[9] = false; // blue の残り1枚
        g.give_hint("red", "x", 1).unwrap();
        let ev = g.guess("red", 9).unwrap();
        assert_eq!(ev.kind, KeyKind::Blue);
        assert_eq!(ev.winner.as_deref(), Some("blue"));
        assert_eq!(g.winner.as_deref(), Some("blue"));
        assert_eq!(g.phase, Phase::Done);
    }

    #[test]
    fn status_texts() {
        let mut g = fixed_game();
        assert_eq!(
            status_text(&g, "赤リーダー", "青リーダー", ""),
            "残り: 🔴 9枚 ／ 🔵 8枚\nリーダー: 🔴 赤リーダー ／ 🔵 青リーダー\n\
             🔴 赤チーム のリーダーはヒントを出してください。"
        );
        g.give_hint("red", "くだもの", 2).unwrap();
        g.guess("red", 0).unwrap();
        assert_eq!(
            status_text(&g, "赤リーダー", "青リーダー", "メモ"),
            "残り: 🔴 8枚 ／ 🔵 8枚\nリーダー: 🔴 赤リーダー ／ 🔵 青リーダー\n\
             🔴 赤チーム のヒント: 「くだもの」 2個（あと 2 回選べます。パスもできます）\nメモ"
        );
        // 暗殺者で終了
        let mut g2 = fixed_game();
        g2.give_hint("red", "x", 1).unwrap();
        g2.guess("red", 24).unwrap();
        assert_eq!(
            status_text(&g2, "赤リーダー", "青リーダー", ""),
            "残り: 🔴 9枚 ／ 🔵 8枚\nリーダー: 🔴 赤リーダー ／ 🔵 青リーダー\n\
             🏆 🔵 青チーム の勝ちです。（暗殺者を選んでしまいました）"
        );
    }
}
