//! 「うそ答えクイズ」（Fibbage 系）の純ロジックと問題バンク。元: core/game/liequiz/liequiz.py
//!
//! - お題（本当の答えのあるトリビア）に各自が嘘の答えを書く。
//! - 本物＋全員の嘘をシャッフルして提示し、全員が「本物だと思うもの」に投票。
//! - 得点: 本物を選ぶと +2点、自分の嘘が1人に選ばれるごとに +1点。
//! - 嘘が本物と一致した場合は提出を認めない（書き直し扱い）。
//!
//! 問題・答えは一般知識ベースの自作バンク。

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use std::collections::HashMap;

pub const QUESTIONS: &[(&str, &str)] = &[
    ("日本で一番高い山は富士山ですが、二番目に高い山は？", "北岳"),
    ("パンダの主食として有名な植物は？", "竹"),
    ("東京スカイツリーの高さは何メートル？", "634"),
    ("人間の体で一番大きな臓器は？", "皮膚"),
    ("寿司のシャリを漢字で書くと？", "舎利"),
    ("将棋の駒で、成ると「と」になる駒は？", "歩"),
    ("日本最古の貨幣とされる硬貨の名前は？", "和同開珎"),
    ("月までの距離はおよそ何万キロメートル？", "38万キロ"),
    ("カレーの辛さを示す単位として知られるのは？", "スコヴィル"),
    ("世界で一番大きな砂漠は？", "南極大陸"),
    ("ピアノの鍵盤は全部で何鍵？", "88"),
    ("トランプのジョーカーを除いた枚数は？", "52"),
    ("日本の都道府県で一番面積が小さいのは？", "香川県"),
    ("金魚の祖先とされる魚は？", "フナ"),
    ("富士山が最後に噴火したのは何年？", "1707年"),
    ("英語で「ありがとう」を表す“thank”の語源となった言葉の意味は？", "考える"),
    ("蜂が一度に運べる花の蜜は、体の重さのおよそ何倍まで？", "半分ほど"),
    ("オリンピックの五輪の色に含まれない色は？", "紫"),
    ("日本で初めて地下鉄が開通した都市は？", "東京"),
    ("サッカーボールの面の数は全部でいくつ？", "32"),
    ("人間の味覚で、舌の先端が特に感じやすいとされた味は？", "甘味"),
    ("カタツムリの歯はおよそ何本あると言われる？", "1万本以上"),
    ("世界一深い湖の名前は？", "バイカル湖"),
    ("漢字の「鬱」は全部で何画？", "29画"),
    ("日本最長の川は？", "信濃川"),
    ("飛行機のブラックボックスの実際の色は？", "オレンジ色"),
    ("チョコレートの原料であるカカオの原産地は？", "中南米"),
    ("月に初めて降り立った宇宙飛行士は？", "ニール・アームストロング"),
    ("パリのエッフェル塔は夏と冬で高さが変わる。その差はおよそ何センチ？", "15センチ"),
    ("タコの心臓はいくつある？", "3つ"),
    ("世界で一番売れた小説シリーズとされるのは？", "ハリー・ポッター"),
    ("寿司ネタの「玉子」は何の卵？", "鶏の卵"),
    ("日本の硬貨で、真ん中に穴が開いているのは五円玉と何円玉？", "五十円玉"),
    ("バイオリンの弦は全部で何本？", "4本"),
    ("太陽の表面温度はおよそ何度？", "6000度"),
    ("カメレオンが色を変える主な理由は？", "体温調節と感情表現"),
    ("世界一小さい鳥の名前は？", "マメハチドリ"),
    ("囲碁の碁盤は縦横何路？", "19路"),
    ("日本で一番古い木造建築とされる建物は？", "法隆寺の五重塔"),
    ("マグロの英語名は？", "ツナ"),
    ("人間の指紋は一人ひとり違うが、同じだとされる動物の鼻の紋がある。その動物は？", "犬"),
    ("富士山の山頂にある施設は郵便局と何？", "神社"),
    ("世界の海で一番面積が大きいのは？", "太平洋"),
    ("アルファベットで一番使用頻度が高い文字は？", "E"),
    ("将棋で最初に動かせる駒の手数は何通り？", "30通り"),
    ("日本の国歌「君が代」の歌詞が載っている最古の歌集は？", "古今和歌集"),
    ("カレーライスが日本に伝わったのはどこの国の料理経由？", "イギリス"),
    ("ペンギンが住んでいない大陸は？", "北アメリカ大陸"),
    ("エレベーターが落ちたとき一番安全とされる姿勢は？", "床に寝そべる"),
    ("世界一長い万里の長城の長さはおよそ何キロ？", "2万キロ以上"),
    ("日本で一番降水量が多いとされる地域の県は？", "屋久島のある鹿児島県"),
    ("ハチミツが腐りにくい主な理由は？", "水分が少なく糖度が高いから"),
    ("オリンピックのマラソンの距離はおよそ何キロ？", "42キロ"),
    ("トランプのキングに髭がないのは何のキング？", "ハートのキング"),
    ("月は地球から毎年およそ何センチ離れている？", "3.8センチ"),
    ("日本最古の温泉とされる3つの温泉「日本三古湯」の一つ、兵庫県にある温泉は？", "有馬温泉"),
    ("サメの骨はほとんど何でできている？", "軟骨"),
    ("世界一高いビル「ブルジュ・ハリファ」の高さはおよそ何メートル？", "828メートル"),
    ("カレーの「ナン」は何語で「パン」という意味？", "ペルシア語"),
    ("人間の体で一番硬い部分は？", "歯のエナメル質"),
    ("日本の信号機の「進め」の色は緑ではなく何色と法律で定められている？", "青色"),
    ("コアラが起きている時間は1日およそ何時間？", "4時間ほど"),
    ("最初のビデオゲームとされる「スペースウォー!」が作られたのは何年？", "1962年"),
    ("富士山の高さ3,776メートルは、覚え方で「ミナナロウ」と読むが、実際の標高に最も近い言い換えは？", "3,775.51メートル"),
];

pub const ROUNDS_DEFAULT: usize = 5;
pub const POINTS_TRUTH: i64 = 2;
pub const POINTS_FOOL: i64 = 1;

/// ヒント・回答の同一判定用正規化（Python版 `normalize` の移植）。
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

/// 提示される選択肢。本物は author が None。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Choice {
    pub text: String,
    pub author: Option<u64>,
}

/// `submit_lie` の結果（Python版の文字列コードに対応）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubmitLieResult {
    Ok,
    /// 本物と一致
    IsTruth,
    /// 他人の嘘と一致
    Duplicate,
    Invalid,
}

/// `tally` の結果（Python版の戻り値 dict に対応）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TallyResult {
    pub gained: HashMap<u64, i64>,
    pub fooled_by: HashMap<u64, Vec<u64>>,
}

#[derive(Debug)]
pub struct LieQuizSession<R: Rng = StdRng> {
    pub players: Vec<u64>,
    pub questions: Vec<(String, String)>,
    pub rng: R,
    pub round_index: i64,
    pub scores: HashMap<u64, i64>,
    /// 提出された嘘（提出順を保持。Python版の dict 順序に相当）
    pub lies: Vec<(u64, String)>,
    pub choices: Vec<Choice>,
    /// voter -> choice index
    pub votes: HashMap<u64, usize>,
}

impl LieQuizSession<StdRng> {
    pub fn new(players: &[u64], questions: Vec<(String, String)>) -> Result<Self, String> {
        let rng = StdRng::from_rng(&mut rand::thread_rng()).map_err(|e| e.to_string())?;
        Self::with_rng(players, questions, rng)
    }
}

impl<R: Rng> LieQuizSession<R> {
    pub fn with_rng(
        players: &[u64],
        questions: Vec<(String, String)>,
        rng: R,
    ) -> Result<Self, String> {
        if players.len() < 3 {
            return Err("3人以上必要です".to_string());
        }
        Ok(Self {
            players: players.to_vec(),
            questions,
            rng,
            round_index: -1,
            scores: players.iter().map(|&uid| (uid, 0)).collect(),
            lies: Vec::new(),
            choices: Vec::new(),
            votes: HashMap::new(),
        })
    }

    /// 現在のお題と本当の答え。ラウンド開始前・範囲外は None
    /// （Python版は負インデックスで末尾を返す事故があり得るが、ここでは None にする）。
    pub fn current_q(&self) -> Option<&(String, String)> {
        if self.round_index < 0 {
            return None;
        }
        self.questions.get(self.round_index as usize)
    }

    pub fn finished(&self) -> bool {
        self.round_index >= self.questions.len() as i64
    }

    /// 次のラウンドへ。お題文を返す。終了したら None。
    pub fn next_round(&mut self) -> Option<String> {
        self.round_index += 1;
        self.lies.clear();
        self.choices.clear();
        self.votes.clear();
        if self.finished() {
            return None;
        }
        Some(self.current_q().expect("not finished").0.clone())
    }

    pub fn submit_lie(&mut self, user_id: u64, text: &str) -> SubmitLieResult {
        if self.finished() || !self.players.contains(&user_id) {
            return SubmitLieResult::Invalid;
        }
        let text = text.trim();
        if text.is_empty() || self.lies.iter().any(|(uid, _)| *uid == user_id) {
            return SubmitLieResult::Invalid;
        }
        let Some((_, truth)) = self.current_q().cloned() else {
            return SubmitLieResult::Invalid;
        };
        if normalize(text) == normalize(&truth) {
            return SubmitLieResult::IsTruth;
        }
        if self
            .lies
            .iter()
            .any(|(_, t)| normalize(t) == normalize(text))
        {
            return SubmitLieResult::Duplicate;
        }
        self.lies.push((user_id, text.to_string()));
        SubmitLieResult::Ok
    }

    /// 本物＋全員の嘘をシャッフルして選択肢を作る。
    pub fn build_choices(&mut self) -> &[Choice] {
        let truth = self.current_q().expect("round in progress").1.clone();
        let mut choices = vec![Choice {
            text: truth,
            author: None,
        }];
        for (uid, t) in &self.lies {
            choices.push(Choice {
                text: t.clone(),
                author: Some(*uid),
            });
        }
        choices.shuffle(&mut self.rng);
        self.choices = choices;
        &self.choices
    }

    pub fn vote(&mut self, user_id: u64, choice_index: usize) -> bool {
        if !self.players.contains(&user_id) || self.votes.contains_key(&user_id) {
            return false;
        }
        if choice_index >= self.choices.len() {
            return false;
        }
        if self.choices[choice_index].author == Some(user_id) {
            return false; // 自分の嘘には投票できない
        }
        self.votes.insert(user_id, choice_index);
        true
    }

    /// 得点を加算し、内訳を返す。
    pub fn tally(&mut self) -> TallyResult {
        let mut gained: HashMap<u64, i64> = self.players.iter().map(|&uid| (uid, 0)).collect();
        let mut fooled_by: HashMap<u64, Vec<u64>> = HashMap::new();
        for (voter, idx) in &self.votes {
            let choice = &self.choices[*idx];
            match choice.author {
                None => *gained.get_mut(voter).unwrap() += POINTS_TRUTH,
                Some(author) => {
                    *gained.get_mut(&author).unwrap() += POINTS_FOOL;
                    fooled_by.entry(author).or_default().push(*voter);
                }
            }
        }
        for (uid, pts) in &gained {
            *self.scores.get_mut(uid).unwrap() += pts;
        }
        TallyResult { gained, fooled_by }
    }

    pub fn standings(&self) -> Vec<(u64, i64)> {
        let mut rows: Vec<(u64, i64)> = self.scores.iter().map(|(&uid, &s)| (uid, s)).collect();
        rows.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        rows
    }

    pub fn winners(&self) -> Vec<u64> {
        let rows = self.standings();
        if rows.is_empty() {
            return Vec::new();
        }
        let best = rows[0].1;
        rows.iter()
            .filter(|(_, s)| *s == best)
            .map(|(uid, _)| *uid)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::SeedableRng;

    fn session() -> LieQuizSession {
        let qs = vec![
            ("Q1".to_string(), "本物1".to_string()),
            ("Q2".to_string(), "本物2".to_string()),
        ];
        LieQuizSession::with_rng(&[1, 2, 3], qs, StdRng::seed_from_u64(42)).unwrap()
    }

    #[test]
    fn bank_size_and_constants() {
        assert_eq!(QUESTIONS.len(), 64);
        assert_eq!(
            QUESTIONS[0],
            ("日本で一番高い山は富士山ですが、二番目に高い山は？", "北岳")
        );
        assert_eq!(
            QUESTIONS[2],
            ("東京スカイツリーの高さは何メートル？", "634")
        );
        assert_eq!(ROUNDS_DEFAULT, 5);
        assert_eq!(POINTS_TRUTH, 2);
        assert_eq!(POINTS_FOOL, 1);
    }

    #[test]
    fn normalize_cases() {
        assert_eq!(normalize(" ＡＢＣ　"), "abc");
        assert_eq!(normalize("ｱｲｳ"), "アイウ");
        assert_eq!(normalize("ｶﾞ"), "ガ");
        assert_eq!(normalize("北 岳"), "北岳");
        assert_eq!(normalize(""), "");
    }

    #[test]
    fn new_requires_three_players() {
        let qs = vec![("Q".to_string(), "A".to_string())];
        assert_eq!(
            LieQuizSession::with_rng(&[1, 2], qs, StdRng::seed_from_u64(1)).unwrap_err(),
            "3人以上必要です"
        );
    }

    #[test]
    fn round_flow_and_submit_rules() {
        let mut s = session();
        assert_eq!(s.next_round(), Some("Q1".to_string()));
        assert_eq!(s.submit_lie(9, "嘘"), SubmitLieResult::Invalid); // 非参加者
        assert_eq!(s.submit_lie(1, "  "), SubmitLieResult::Invalid); // 空
        assert_eq!(s.submit_lie(1, "本物1"), SubmitLieResult::IsTruth); // 本物一致
        assert_eq!(s.submit_lie(1, "本物 1"), SubmitLieResult::IsTruth); // 正規化後に一致
        assert_eq!(s.submit_lie(1, "嘘A"), SubmitLieResult::Ok);
        assert_eq!(s.submit_lie(1, "嘘B"), SubmitLieResult::Invalid); // 二重提出
        assert_eq!(s.submit_lie(2, "嘘A"), SubmitLieResult::Duplicate); // 他人の嘘と一致
        assert_eq!(s.submit_lie(2, "嘘B"), SubmitLieResult::Ok);
    }

    #[test]
    fn choices_votes_and_tally() {
        let mut s = session();
        s.next_round();
        s.submit_lie(1, "嘘A");
        s.submit_lie(2, "嘘B");
        let choices = s.build_choices().to_vec();
        assert_eq!(choices.len(), 3);
        assert_eq!(choices.iter().filter(|c| c.author.is_none()).count(), 1);
        let truth_idx = choices.iter().position(|c| c.author.is_none()).unwrap();
        let lie_a_idx = choices.iter().position(|c| c.author == Some(1)).unwrap();
        // 自分の嘘には投票できない
        assert!(!s.vote(1, lie_a_idx));
        // 範囲外
        assert!(!s.vote(1, 99));
        // 3 が本物を選ぶ (+2)、2 が 1 の嘘を選ぶ (1 に +1)
        assert!(s.vote(3, truth_idx));
        assert!(s.vote(2, lie_a_idx));
        // 二重投票不可
        assert!(!s.vote(3, truth_idx));
        let result = s.tally();
        assert_eq!(result.gained[&3], 2);
        assert_eq!(result.gained[&1], 1);
        assert_eq!(result.gained[&2], 0);
        assert_eq!(result.fooled_by[&1], vec![2]);
        assert_eq!(s.scores[&3], 2);
        assert_eq!(s.scores[&1], 1);
        assert_eq!(s.standings()[0], (3, 2));
        assert_eq!(s.winners(), vec![3]);
    }

    #[test]
    fn finishes_after_all_questions() {
        let mut s = session();
        assert!(s.next_round().is_some());
        assert!(s.next_round().is_some());
        assert_eq!(s.next_round(), None);
        assert!(s.finished());
        assert_eq!(s.submit_lie(1, "嘘"), SubmitLieResult::Invalid);
    }
}
