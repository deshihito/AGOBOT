//! クイズ大会の進行ロジックと問題バンク。元: core/game/quiz/quiz_game.py ＋ core/game/quiz/quiz_bank.py
//!
//! スコア: 正解で 100 点 ＋ 速度ボーナス（制限時間の残り割合 × 50 を切り捨て）
//! ＋ 連続正解ボーナス（連続正解数 × 10、上限 50）。不正解で連続はリセット。
//! 途中参加は、次の問題からそのまま回答に参加できる。

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

pub const BASE_POINTS: i64 = 100;
pub const SPEED_BONUS_MAX: i64 = 50;
pub const STREAK_BONUS_PER: i64 = 10;
pub const STREAK_BONUS_MAX: i64 = 50;

/// 1問分の得点。Python版 `points_for` の移植。
/// `remaining_ratio` は 0.0〜1.0 に丸めてから使う（範囲外も原文どおり丸める）。
pub fn points_for(is_correct: bool, remaining_ratio: f64, streak_after: i64) -> i64 {
    if !is_correct {
        return 0;
    }
    let speed = (remaining_ratio.clamp(0.0, 1.0) * SPEED_BONUS_MAX as f64) as i64;
    let streak_bonus = STREAK_BONUS_MAX.min(0.max(streak_after - 1) * STREAK_BONUS_PER);
    BASE_POINTS + speed + streak_bonus
}

/// クイズの問題（バンクの1件）。
#[derive(Debug, Clone, PartialEq)]
pub struct Question {
    pub category: &'static str,
    pub q: &'static str,
    pub choices: [&'static str; 4],
    /// 正解のインデックス
    pub answer: usize,
}

/// 同梱バンク（全40問。原本から機械抽出）。
pub const QUESTIONS: &[Question] = &[
    Question {
        category: "一般常識",
        q: "日本の首都はどこでしょう？",
        choices: ["大阪", "東京", "京都", "名古屋"],
        answer: 1,
    },
    Question {
        category: "一般常識",
        q: "1年は何日あるでしょう（うるう年でない年）？",
        choices: ["360日", "365日", "366日", "364日"],
        answer: 1,
    },
    Question {
        category: "一般常識",
        q: "日本の紙幣で、千円札の肖像は誰でしょう（2024年からの新紙幣）？",
        choices: ["北里柴三郎", "津田梅子", "渋沢栄一", "夏目漱石"],
        answer: 0,
    },
    Question {
        category: "一般常識",
        q: "水の化学式はどれでしょう？",
        choices: ["CO2", "O2", "H2O", "NaCl"],
        answer: 2,
    },
    Question {
        category: "一般常識",
        q: "電話の緊急通報（警察）は何番でしょう？",
        choices: ["110番", "119番", "104番", "117番"],
        answer: 0,
    },
    Question {
        category: "一般常識",
        q: "1ダースは何個でしょう？",
        choices: ["10個", "12個", "20個", "24個"],
        answer: 1,
    },
    Question {
        category: "一般常識",
        q: "将棋の駒で、最初から2枚あるのはどれでしょう？",
        choices: ["飛車", "角行", "金将", "王将"],
        answer: 2,
    },
    Question {
        category: "一般常識",
        q: "日本の国鳥はどれでしょう？",
        choices: ["ツル", "キジ", "トキ", "ハト"],
        answer: 1,
    },
    Question {
        category: "科学",
        q: "地球から一番近い恒星はどれでしょう？",
        choices: ["シリウス", "太陽", "北極星", "ベガ"],
        answer: 1,
    },
    Question {
        category: "科学",
        q: "光の速さはおよそ秒速何kmでしょう？",
        choices: ["約300km", "約3,000km", "約30,000km", "約300,000km"],
        answer: 3,
    },
    Question {
        category: "科学",
        q: "人間の体で、骨の数は成人でおよそいくつでしょう？",
        choices: ["約100個", "約200個", "約400個", "約600個"],
        answer: 1,
    },
    Question {
        category: "科学",
        q: "元素記号「Fe」は何の元素でしょう？",
        choices: ["金", "銀", "鉄", "銅"],
        answer: 2,
    },
    Question {
        category: "科学",
        q: "絶対零度は摂氏でおよそ何度でしょう？",
        choices: ["-100度", "-173度", "-273度", "-373度"],
        answer: 2,
    },
    Question {
        category: "科学",
        q: "植物が光合成で吸収する気体はどれでしょう？",
        choices: ["酸素", "窒素", "二酸化炭素", "水素"],
        answer: 2,
    },
    Question {
        category: "科学",
        q: "月が地球を1周する周期はおよそ何日でしょう？",
        choices: ["約7日", "約14日", "約27日", "約60日"],
        answer: 2,
    },
    Question {
        category: "科学",
        q: "音が伝わらないのはどんな場所でしょう？",
        choices: ["水中", "真空中", "鉄の中", "空気中"],
        answer: 1,
    },
    Question {
        category: "歴史・地理",
        q: "日本で一番高い山はどれでしょう？",
        choices: ["北岳", "富士山", "槍ヶ岳", "白馬岳"],
        answer: 1,
    },
    Question {
        category: "歴史・地理",
        q: "江戸幕府を開いたのは誰でしょう？",
        choices: ["織田信長", "豊臣秀吉", "徳川家康", "源頼朝"],
        answer: 2,
    },
    Question {
        category: "歴史・地理",
        q: "世界で一番大きい大陸はどれでしょう？",
        choices: [
            "アフリカ大陸",
            "ユーラシア大陸",
            "北アメリカ大陸",
            "南アメリカ大陸",
        ],
        answer: 1,
    },
    Question {
        category: "歴史・地理",
        q: "鎌倉幕府が成立したのは何年とされるでしょう（現在の通説）？",
        choices: ["1192年", "1185年", "1333年", "1603年"],
        answer: 1,
    },
    Question {
        category: "歴史・地理",
        q: "エジプトのピラミッドで有名な川はどれでしょう？",
        choices: ["ナイル川", "アマゾン川", "ドナウ川", "黄河"],
        answer: 0,
    },
    Question {
        category: "歴史・地理",
        q: "日本の都道府県で一番面積が大きいのはどこでしょう？",
        choices: ["岩手県", "北海道", "長野県", "福島県"],
        answer: 1,
    },
    Question {
        category: "歴史・地理",
        q: "第二次世界大戦が終わった年はどれでしょう？",
        choices: ["1943年", "1944年", "1945年", "1946年"],
        answer: 2,
    },
    Question {
        category: "歴史・地理",
        q: "オーストラリアの首都はどこでしょう？",
        choices: ["シドニー", "メルボルン", "キャンベラ", "パース"],
        answer: 2,
    },
    Question {
        category: "言葉・文化",
        q: "「犬も歩けば棒に当たる」の意味として近いのはどれでしょう？",
        choices: [
            "何かすれば災いや幸運に遭う",
            "散歩は危険である",
            "犬は棒が好きである",
            "歩くと疲れる",
        ],
        answer: 0,
    },
    Question {
        category: "言葉・文化",
        q: "英語で「ありがとう」を意味するのはどれでしょう？",
        choices: ["Hello", "Thank you", "Sorry", "Please"],
        answer: 1,
    },
    Question {
        category: "言葉・文化",
        q: "『源氏物語』の作者は誰でしょう？",
        choices: ["清少納言", "紫式部", "小野小町", "和泉式部"],
        answer: 1,
    },
    Question {
        category: "言葉・文化",
        q: "俳句の基本の音数はどれでしょう？",
        choices: ["5・7・5", "7・7・5", "5・5・7", "7・5・7"],
        answer: 0,
    },
    Question {
        category: "言葉・文化",
        q: "「蛙の子は蛙」は何のたとえでしょう？",
        choices: ["努力は実る", "子は親に似る", "自然は美しい", "成長は早い"],
        answer: 1,
    },
    Question {
        category: "言葉・文化",
        q: "フランス語で「こんにちは」はどれでしょう？",
        choices: ["Gracias", "Bonjour", "Ciao", "Danke"],
        answer: 1,
    },
    Question {
        category: "言葉・文化",
        q: "日本の国歌の題名はどれでしょう？",
        choices: ["君が代", "ふるさと", "さくら", "荒城の月"],
        answer: 0,
    },
    Question {
        category: "言葉・文化",
        q: "竹取物語で、竹の中から生まれた姫の名前はどれでしょう？",
        choices: ["かぐや姫", "乙姫", "織姫", "雪女"],
        answer: 0,
    },
    Question {
        category: "スポーツ・芸能",
        q: "サッカーの試合で、1チームがフィールドに出す選手は何人でしょう？",
        choices: ["9人", "10人", "11人", "12人"],
        answer: 2,
    },
    Question {
        category: "スポーツ・芸能",
        q: "オリンピックの五輪マークの輪は何色あるでしょう？",
        choices: ["4色", "5色", "6色", "7色"],
        answer: 1,
    },
    Question {
        category: "スポーツ・芸能",
        q: "野球で満塁ホームランを打つと何点入るでしょう？",
        choices: ["2点", "3点", "4点", "5点"],
        answer: 2,
    },
    Question {
        category: "スポーツ・芸能",
        q: "マラソンの距離はおよそ何kmでしょう？",
        choices: ["約32km", "約37km", "約42km", "約47km"],
        answer: 2,
    },
    Question {
        category: "スポーツ・芸能",
        q: "将棋と並ぶ代表的なボードゲームで、白と黒の石を使うのはどれでしょう？",
        choices: ["囲碁", "チェス", "オセロ", "麻雀"],
        answer: 0,
    },
    Question {
        category: "スポーツ・芸能",
        q: "テニスの試合で、ゲームを取るのに必要なポイントの最小数はどれでしょう（デュースなし）？",
        choices: ["2ポイント", "3ポイント", "4ポイント", "5ポイント"],
        answer: 2,
    },
    Question {
        category: "スポーツ・芸能",
        q: "相撲の最高位はどれでしょう？",
        choices: ["大関", "横綱", "関脇", "小結"],
        answer: 1,
    },
    Question {
        category: "スポーツ・芸能",
        q: "バレーボールで、1セット取るのに必要な点数は通常何点でしょう（最終セット除く）？",
        choices: ["15点", "21点", "25点", "30点"],
        answer: 2,
    },
];

/// バンクに含まれるカテゴリの一覧（ソート済み・重複なし）。
pub fn categories() -> Vec<&'static str> {
    let mut cats: Vec<&'static str> = QUESTIONS.iter().map(|q| q.category).collect();
    cats.sort();
    cats.dedup();
    cats
}

/// 問題供給（同梱バンクからランダムに出題）。Python版 `BankQuizSource` の移植。
#[derive(Debug, Clone)]
pub struct BankQuizSource {
    pub questions: Vec<Question>,
}

impl Default for BankQuizSource {
    fn default() -> Self {
        Self {
            questions: QUESTIONS.to_vec(),
        }
    }
}

impl BankQuizSource {
    pub fn new(questions: Vec<Question>) -> Self {
        Self { questions }
    }

    /// バンクをシャッフルして先頭 `count` 件を取り、各問の選択肢もシャッフルする。
    /// 正解インデックスはシャッフル後の位置に追随する。
    pub fn get_questions<R: Rng>(&self, count: usize, rng: &mut R) -> Vec<Question> {
        let mut pool = self.questions.clone();
        pool.shuffle(rng);
        let n = count.min(pool.len());
        pool.into_iter()
            .take(n)
            .map(|q| {
                let mut order: Vec<usize> = (0..q.choices.len()).collect();
                order.shuffle(rng);
                let answer = order.iter().position(|&i| i == q.answer).unwrap();
                Question {
                    category: q.category,
                    q: q.q,
                    choices: [
                        q.choices[order[0]],
                        q.choices[order[1]],
                        q.choices[order[2]],
                        q.choices[order[3]],
                    ],
                    answer,
                }
            })
            .collect()
    }
}

/// 参加者1人分の成績。
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PlayerEntry {
    pub score: i64,
    pub streak: i64,
    pub correct: u64,
    pub answered: u64,
}

/// クイズ大会のセッション。Python版 `QuizSession` の移植。
#[derive(Debug)]
pub struct QuizSession {
    pub questions: Vec<Question>,
    /// 参加順を保持する (user_id, 成績)
    pub players: Vec<(u64, PlayerEntry)>,
    /// 現在の問題番号（-1 は未開始）
    pub index: i64,
    /// user_id -> (選択肢, 残り割合)
    pub answers: HashMap<u64, (i64, f64)>,
    pub finished: bool,
}

impl QuizSession {
    pub fn new(questions: Vec<Question>) -> Self {
        Self {
            questions,
            players: Vec::new(),
            index: -1,
            answers: HashMap::new(),
            finished: false,
        }
    }

    /// 参加登録。既に参加していれば false。
    pub fn add_player(&mut self, user_id: u64) -> bool {
        if self.players.iter().any(|(uid, _)| *uid == user_id) {
            return false;
        }
        self.players.push((user_id, PlayerEntry::default()));
        true
    }

    /// 現在の問題。範囲外なら None。
    pub fn current(&self) -> Option<&Question> {
        if self.index >= 0 {
            self.questions.get(self.index as usize)
        } else {
            None
        }
    }

    /// 次の問題へ進む。もう無ければ finished になり None を返す。
    pub fn next_question(&mut self) -> Option<&Question> {
        self.index += 1;
        self.answers.clear();
        if self.index as usize >= self.questions.len() {
            self.finished = true;
            return None;
        }
        self.current()
    }

    /// 回答を受ける。途中参加もここで自動的に参加扱いになる。
    /// 同じ問題への二重回答・終了後・問題が無いときは false。
    pub fn submit(&mut self, user_id: u64, choice: i64, remaining_ratio: f64) -> bool {
        if self.finished || self.current().is_none() {
            return false;
        }
        if self.answers.contains_key(&user_id) {
            return false;
        }
        self.add_player(user_id);
        self.answers.insert(user_id, (choice, remaining_ratio));
        true
    }

    /// 登録済み全員が回答済みか（参加者が居なければ false）。
    pub fn all_answered(&self) -> bool {
        !self.players.is_empty()
            && self
                .players
                .iter()
                .all(|(uid, _)| self.answers.contains_key(uid))
    }

    /// 現在の問題を締め切り、得点を確定する。(user_id, 獲得点) を参加順に返す。
    pub fn close_question(&mut self) -> Vec<(u64, i64)> {
        let mut gained = Vec::new();
        let Some(q) = self.current() else {
            return gained;
        };
        let answer = q.answer as i64;
        for (uid, entry) in &mut self.players {
            let Some(&(choice, ratio)) = self.answers.get(uid) else {
                entry.streak = 0;
                gained.push((*uid, 0));
                continue;
            };
            let is_correct = choice == answer;
            entry.answered += 1;
            if is_correct {
                entry.streak += 1;
                entry.correct += 1;
            } else {
                entry.streak = 0;
            }
            let pts = points_for(is_correct, ratio, entry.streak);
            entry.score += pts;
            gained.push((*uid, pts));
        }
        gained
    }

    /// (user_id, score, correct, answered) をスコア順に返す。
    /// 同点は正解数の多い順、最後は user_id の小さい順（原文のソートキーどおり）。
    pub fn standings(&self) -> Vec<(u64, i64, u64, u64)> {
        let mut rows: Vec<(u64, i64, u64, u64)> = self
            .players
            .iter()
            .map(|(uid, e)| (*uid, e.score, e.correct, e.answered))
            .collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then(b.2.cmp(&a.2)).then(a.0.cmp(&b.0)));
        rows
    }

    /// 最高スコアの user_id 全員。参加者が居なければ空。
    pub fn winners(&self) -> Vec<u64> {
        let rows = self.standings();
        if rows.is_empty() {
            return Vec::new();
        }
        let top = rows[0].1;
        rows.into_iter()
            .filter(|r| r.1 == top)
            .map(|r| r.0)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    fn question(answer: usize) -> Question {
        Question {
            category: "テスト",
            q: "q",
            choices: ["a", "b", "c", "d"],
            answer,
        }
    }

    #[test]
    fn points_table() {
        // Python原本の実行結果（オラクル）
        assert_eq!(points_for(true, 1.0, 1), 150);
        assert_eq!(points_for(true, 0.5, 3), 145);
        assert_eq!(points_for(true, 0.0, 6), 150);
        assert_eq!(points_for(true, 2.0, 10), 200); // 割合は1.0に丸める・連続は上限50
        assert_eq!(points_for(true, -1.0, 2), 110); // 割合は0.0に丸める
        assert_eq!(points_for(false, 1.0, 5), 0);
        assert_eq!(points_for(true, 0.999, 1), 149); // int(0.999*50)=49
    }

    #[test]
    fn bank_size_and_categories() {
        assert_eq!(QUESTIONS.len(), 40);
        assert_eq!(
            categories(),
            vec![
                "スポーツ・芸能",
                "一般常識",
                "歴史・地理",
                "科学",
                "言葉・文化"
            ]
        );
        for q in QUESTIONS {
            assert!(q.answer < 4);
        }
        assert_eq!(QUESTIONS[0].q, "日本の首都はどこでしょう？");
        assert_eq!(QUESTIONS[0].choices[QUESTIONS[0].answer], "東京");
    }

    #[test]
    fn source_shuffles_choices_keeping_answer() {
        let src = BankQuizSource::default();
        let mut rng = StdRng::seed_from_u64(42);
        let picked = src.get_questions(3, &mut rng);
        assert_eq!(picked.len(), 3);
        // 選択肢は元の4つの並べ替えで、正解インデックスが正解の文を指すこと
        for q in &picked {
            let orig = QUESTIONS.iter().find(|o| o.q == q.q).unwrap();
            let mut a: Vec<&str> = q.choices.to_vec();
            let mut b: Vec<&str> = orig.choices.to_vec();
            a.sort();
            b.sort();
            assert_eq!(a, b);
            assert_eq!(q.choices[q.answer], orig.choices[orig.answer]);
        }
        // 件数の上限はバンク件数
        let mut rng = StdRng::seed_from_u64(1);
        assert_eq!(src.get_questions(1000, &mut rng).len(), 40);
        assert_eq!(src.get_questions(0, &mut rng).len(), 0);
    }

    #[test]
    fn session_flow() {
        // Python原本の実行結果（オラクル）を再現する一連の流れ
        let mut s = QuizSession::new(vec![question(1), question(0)]);
        assert!(s.add_player(10));
        assert!(!s.add_player(10)); // 二重登録は false
        assert_eq!(s.next_question().map(|q| q.answer), Some(1));
        assert!(s.submit(10, 1, 0.5));
        assert!(!s.submit(10, 0, 0.5)); // 二重回答は false
        assert!(s.submit(20, 0, 1.0)); // 途中参加は自動登録
        assert!(s.all_answered());
        assert_eq!(s.close_question(), vec![(10, 125), (20, 0)]);
        assert_eq!(s.next_question().map(|q| q.answer), Some(0));
        assert!(s.submit(30, 1, 0.0));
        // 未回答の 10/20 は連続リセットで 0 点、30 は不正解で 0 点
        assert_eq!(s.close_question(), vec![(10, 0), (20, 0), (30, 0)]);
        assert_eq!(
            s.standings(),
            vec![(10, 125, 1, 1), (20, 0, 0, 1), (30, 0, 0, 1)]
        );
        assert_eq!(s.winners(), vec![10]);
        assert!(s.next_question().is_none());
        assert!(s.finished);
        assert!(!s.submit(40, 0, 1.0)); // 終了後は受け付けない
    }

    #[test]
    fn streak_bonus_accumulates() {
        let mut s = QuizSession::new(vec![question(0), question(0), question(0)]);
        s.add_player(1);
        // 1問目: 150（速度最大・連続ボーナスなし）、2問目: 160、3問目: 170
        let wants = [150, 160, 170];
        for want in wants {
            s.next_question();
            assert!(s.submit(1, 0, 1.0));
            assert_eq!(s.close_question(), vec![(1, want)]);
        }
        assert_eq!(s.standings(), vec![(1, 480, 3, 3)]);
    }

    #[test]
    fn winners_tie() {
        let mut s = QuizSession::new(vec![question(2)]);
        s.next_question();
        s.submit(5, 2, 0.0);
        s.submit(3, 2, 0.0);
        s.close_question();
        assert_eq!(s.winners(), vec![3, 5]); // 同点は全員勝ち（standings順）
    }

    #[test]
    fn empty_session() {
        let mut s = QuizSession::new(vec![]);
        assert!(!s.all_answered());
        assert!(s.winners().is_empty());
        assert!(s.next_question().is_none());
        assert!(s.finished);
        assert!(s.close_question().is_empty());
    }
}
