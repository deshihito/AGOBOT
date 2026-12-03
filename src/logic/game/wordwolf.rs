//! ワードウルフの純粋ロジックとお題プール。元: core/game/wordwolf/cog.py の
//! WordWolfSession（begin / execute_challenge）と CustomWordWolf.word_pools、
//! Cog.end_game の勝者計算
//!
//! 1人だけ違うお題を持つ「ウルフ」を、会話から見つけ出すゲーム。
//! 指名（チャレンジ）は全体で3回まで。ウルフを当てれば村人の勝ち、
//! ウルフが村人を指名したら自爆で村人の勝ち、外すと指名した人が脱落し、
//! チャレンジを使い切るか生存者が2人になるとウルフの勝ち。
//! 募集・タイマー・ミュートロール付与・ランキング記録は配線層の責務。

use rand::seq::SliceRandom;
use rand::Rng;

pub const RECRUIT_SECONDS: u64 = 60;
/// 本編の長さ（分）。タイマーが1分ごとに経過報告を出す
pub const CHAT_MINUTES: u64 = 5;
/// チャレンジの総回数
pub const INITIAL_CHALLENGES: i64 = 3;
/// ゲーム開始に必要な人数
pub const MIN_PLAYERS: usize = 3;

/// ワードリストの表示名。未知のキーは「標準」。
pub fn list_name(wordlist: &str) -> &'static str {
    match wordlist {
        "standard" => "標準",
        "starail" => "崩壊：スターレイル",
        "genshin" => "原神",
        _ => "標準",
    }
}

pub const STANDARD_POOL: &[&str] = &[
    "リンゴ",
    "ナシ",
    "バナナ",
    "イチゴ",
    "ブドウ",
    "メロン",
    "スイカ",
    "桃",
    "焼肉",
    "すき焼き",
    "寿司",
    "ラーメン",
    "カレー",
    "ハンバーグ",
    "パスタ",
    "牛丼",
    "学校",
    "塾",
    "会社",
    "公園",
    "図書館",
    "病院",
    "駅",
    "空港",
    "スマホ",
    "パソコン",
    "テレビ",
    "電子レンジ",
    "冷蔵庫",
    "洗濯機",
    "掃除機",
    "ドライヤー",
    "海",
    "プール",
    "山",
    "川",
    "砂漠",
    "森林",
    "湖",
    "滝",
    "ディズニーランド",
    "ユニバ",
    "富士急",
    "映画館",
    "水族館",
    "動物園",
    "美術館",
    "カラオケ",
    "シャンプー",
    "リンス",
    "石鹸",
    "洗剤",
    "歯磨き粉",
    "タオル",
    "ハンカチ",
    "ティッシュ",
    "犬",
    "猫",
    "うさぎ",
    "ハムスター",
    "ライオン",
    "ゾウ",
    "キリン",
    "ペンギン",
    "野球",
    "サッカー",
    "テニス",
    "バスケ",
    "バレー",
    "卓球",
    "水泳",
    "柔道",
    "数学",
    "英語",
    "国語",
    "理科",
    "社会",
    "音楽",
    "体育",
    "図工",
    "ピアノ",
    "ギター",
    "ドラム",
    "バイオリン",
    "フルート",
    "トランペット",
    "琴",
    "三味線",
    "教科書",
    "ノート",
    "鉛筆",
    "消しゴム",
    "定規",
    "コンパス",
    "筆箱",
    "ハサミ",
    "東京",
    "大阪",
    "名古屋",
    "福岡",
    "札幌",
    "沖縄",
    "京都",
    "横浜",
    "パン",
    "ごはん",
    "うどん",
    "そば",
    "餅",
    "ピザ",
    "サンドイッチ",
    "おにぎり",
];

pub const STARAIL_POOL: &[&str] = &[
    "雪衣",
    "霊砂",
    "椒丘",
    "トパーズ",
    "愉悦",
    "調和",
    "ペラ",
    "ルカ",
    "青雀",
    "昼夜の狭間を駆ける鷹",
    "成り上がりチャンピオン",
    "星の如く輝く天才",
    "泥の如き眠り",
    "存護",
    "均衡",
    "貪欲",
    "壊滅",
    "姫子",
    "ジェパード",
    "ゴーナウス",
    "これがウチだよ！",
    "防衛",
    "彼女が観ると決めた時",
    "きらびやかな世界",
    "繁殖",
    "記憶",
    "タケタケ冒険記",
    "ルアン・メェイ",
    "停雲",
    "帰忘の流離人",
    "乱破",
    "アルジェンティ",
    "2度目の生に向かって",
    "フォローして！",
    "論剣",
    "夜の帷の中で",
    "燃え盛る黎明のように",
    "フレイムスティーラー",
    "フォフォ",
    "Dr.レイシオ",
    "獲物の視線",
    "彼女の炎を忘れずに",
    "待つのみ",
    "だが戦争は終わらない",
    "ヘルタ",
    "マダムヘルタ",
    "その一刻、目に焼き付けて",
    "ブートヒル",
    "初めてのクエストの前に",
    "星海巡行",
    "銀河鉄道の夜",
    "折れた竜骨",
    "天体階差機関",
    "ウェンワーク",
    "サルソット",
    "爻光",
    "セイバー",
    "サフェル",
    "アーチャー",
    "アーラン",
    "雲璃",
    "丹恒",
    "丹恒飲月",
    "丹恒騰荒",
    "刃",
    "銀狼",
    "開拓者",
    "羅刹",
    "サンポ",
    "アグライア",
    "黄泉",
    "カカワーシャ",
    "景元",
    "モゼ",
    "虚照",
    "花火",
    "火花",
    "フェルマータ",
    "輪形",
    "アベンチュリン",
    "トリビー",
    "ホタル",
    "ダリア",
    "空の虹が消えぬように",
    "生命、消滅すべし",
    "ダンスダンスダンス",
    "ライコス",
    "鉄墓",
    "ケリュドラ",
    "セイレンス",
    "ロビン",
    "ブラックスワン",
    "カフカ",
    "アキヴィリ",
    "薬師",
    "アッハ",
    "白露",
    "ゼーレ",
    "フック",
    "エリシア",
    "キュレネ",
    "長夜月",
    "三月なのか",
    "ヴェルト",
    "鏡流",
    "不死途",
    "飛霄",
    "ヒアンシー",
    "ファイノン",
    "キャストリス",
    "クラーラ",
    "彦",
];

pub const GENSHIN_POOL: &[&str] = &[
    "パイモン",
    "空",
    "蛍",
    "ダインスレイヴ",
    "ジン",
    "アンバー",
    "リサ",
    "ガイア",
    "バーバラ",
    "ディルック",
    "レザー",
    "ウェンティ",
    "クレー",
    "ベネット",
    "ノエル",
    "フィッシュル",
    "スクロース",
    "モナ",
    "刻晴",
    "七七",
    "甘雨",
    "鍾離",
    "タルタリヤ",
    "胡桃",
    "魈",
    "神里綾華",
    "宵宮",
    "雷電将軍",
    "珊瑚宮心海",
    "荒瀧一斗",
    "八重神子",
    "夜蘭",
    "ニィロウ",
    "ナヒーダ",
    "セノ",
    "放浪者",
    "アルハイゼン",
    "ディシア",
    "フリーナ",
    "ヌヴィレット",
    "ナヴィア",
    "閑雲",
    "クロリンデ",
    "エミリエ",
    "ムアラニ",
    "キィニチ",
    "シロネン",
    "チャスカ",
    "モンド",
    "璃月",
    "稲妻",
    "スメール",
    "フォンテーヌ",
    "ナタ",
    "至冬",
    "カーンルイア",
    "セシリアの花",
    "清心",
    "鳴草",
    "サウマラクサ蓮",
    "ルエトワール",
    "火素",
    "燃晶の欠片",
    "夜魂の加護",
    "風龍廃墟",
    "望舒旅館",
    "鳴神大社",
    "オルモス港",
    "メロピデ要塞",
    "聖火競技場",
    "ドラゴンスパイン",
    "層岩巨淵",
    "風の翼",
    "神の目",
    "邪眼",
    "失われた瞳",
    "脆弱樹脂",
    "濃縮樹脂",
    "原石",
    "創世結晶",
    "翠緑の影",
    "燃え盛る緋炎の魔女",
    "旧貴族のしつけ",
    "絶縁の旗印",
    "深林の記憶",
    "黄金の劇団",
    "黒曜の典",
    "絵巻",
    "アビスの魔術師",
    "遺跡守衛",
    "ヒルチャール",
    "ファデュイ",
    "宝盗団",
    "野伏衆",
    "エルマイト旅団",
    "深罪の浸礼者",
    "天理の調停者",
    "執行官",
    "七神",
    "眷属",
    "降臨者",
    "元素反応",
    "蒸発",
    "溶解",
    "過負荷",
    "感電",
    "超電導",
    "開花",
    "激化",
    "結晶",
    "拡散",
    "凍結",
];

/// ワードリストのプール。未知のキーは standard にフォールバックする。
pub fn word_pool(wordlist: &str) -> &'static [&'static str] {
    match wordlist {
        "starail" => STARAIL_POOL,
        "genshin" => GENSHIN_POOL,
        _ => STANDARD_POOL,
    }
}

/// ゲームの勝敗結果。Python版 end_game の引数文字列に対応。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GameResult {
    VillagerWin,
    WolfWin,
}

impl GameResult {
    pub fn as_str(&self) -> &'static str {
        match self {
            GameResult::VillagerWin => "villager_win",
            GameResult::WolfWin => "wolf_win",
        }
    }
}

/// チャレンジの結果。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeOutcome {
    /// ウルフの自爆（ウルフが村人を指名）→ 村人の勝ち
    WolfSelfDestruct,
    /// ウルフを当てた → 村人の勝ち
    WolfCaught,
    /// 外した。指名した人が脱落して続行
    MissContinue,
    /// 外してチャレンジを使い切った → ウルフの勝ち
    MissChallengesExhausted,
    /// 外して生存者が2人になった → ウルフの勝ち
    MissFewAlive,
}

impl ChallengeOutcome {
    /// ゲームが終わる場合はその結果。続行なら None。
    pub fn game_result(&self) -> Option<GameResult> {
        match self {
            ChallengeOutcome::WolfSelfDestruct | ChallengeOutcome::WolfCaught => {
                Some(GameResult::VillagerWin)
            }
            ChallengeOutcome::MissChallengesExhausted | ChallengeOutcome::MissFewAlive => {
                Some(GameResult::WolfWin)
            }
            ChallengeOutcome::MissContinue => None,
        }
    }
}

/// ワードウルフ1チャンネル分の状態と進行。Python版 `WordWolfSession` の移植。
#[derive(Debug)]
pub struct WordWolfSession {
    pub wordlist: String,
    pub game_running: bool,
    /// 参加者全員（参加順）
    pub players: Vec<u64>,
    /// 生存している参加者
    pub alive_players: Vec<u64>,
    pub wolf: Option<u64>,
    /// user_id -> 配られたワード
    pub player_words: Vec<(u64, String)>,
    pub remaining_challenges: i64,
}

impl WordWolfSession {
    pub fn new(wordlist: &str) -> Self {
        Self {
            wordlist: wordlist.to_string(),
            game_running: false,
            players: Vec::new(),
            alive_players: Vec::new(),
            wolf: None,
            player_words: Vec::new(),
            remaining_challenges: INITIAL_CHALLENGES,
        }
    }

    pub fn list_name(&self) -> &'static str {
        list_name(&self.wordlist)
    }

    /// 本編を開始する（Session.begin の状態遷移部分）。
    /// プールから2語を引き、片方をウルフ専用にする。ウルフは参加者から1人引く。
    pub fn begin<R: Rng>(&mut self, players: Vec<u64>, rng: &mut R) {
        let pool = word_pool(&self.wordlist);
        let selected: Vec<&str> = pool.choose_multiple(rng, 2).copied().collect();
        let (common_word, wolf_word) = (selected[0], selected[1]);
        self.wolf = players.choose(rng).copied();
        self.alive_players = players.clone();
        self.players = players;
        self.player_words = self
            .players
            .iter()
            .map(|&uid| {
                let word = if Some(uid) == self.wolf {
                    wolf_word
                } else {
                    common_word
                };
                (uid, word.to_string())
            })
            .collect();
        self.game_running = true;
    }

    /// 指定 user_id のワード。参加者でなければ None。
    pub fn word_of(&self, user_id: u64) -> Option<&str> {
        self.player_words
            .iter()
            .find(|(uid, _)| *uid == user_id)
            .map(|(_, w)| w.as_str())
    }

    /// チャレンジ（メンションでの指名）を実行する（Session.execute_challenge の状態遷移部分）。
    /// ゲームが終わる場合は game_running を false にする。
    pub fn execute_challenge(&mut self, challenger: u64, target: u64) -> ChallengeOutcome {
        self.remaining_challenges -= 1;
        let outcome = if Some(challenger) == self.wolf {
            ChallengeOutcome::WolfSelfDestruct
        } else if Some(target) == self.wolf {
            ChallengeOutcome::WolfCaught
        } else {
            self.alive_players.retain(|&uid| uid != challenger);
            if self.remaining_challenges <= 0 {
                ChallengeOutcome::MissChallengesExhausted
            } else if self.alive_players.len() <= 2 {
                ChallengeOutcome::MissFewAlive
            } else {
                ChallengeOutcome::MissContinue
            }
        };
        if outcome.game_result().is_some() {
            self.game_running = false;
        }
        outcome
    }

    /// 結果に対する勝者（Cog.end_game のランキング記録用計算）。
    /// 村人の勝ち → ウルフ以外の参加者全員（脱落した人も含む）、ウルフの勝ち → ウルフ1人。
    pub fn winners(&self, result: GameResult) -> Vec<u64> {
        match result {
            GameResult::VillagerWin => self
                .players
                .iter()
                .filter(|&&uid| Some(uid) != self.wolf)
                .copied()
                .collect(),
            GameResult::WolfWin => self.wolf.into_iter().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn pools_sizes_and_fallback() {
        // Python原本の実行結果（オラクル）: 各リスト112語
        assert_eq!(STANDARD_POOL.len(), 112);
        assert_eq!(STARAIL_POOL.len(), 112);
        assert_eq!(GENSHIN_POOL.len(), 112);
        assert_eq!(STANDARD_POOL[0], "リンゴ");
        assert_eq!(GENSHIN_POOL[0], "パイモン");
        assert_eq!(word_pool("standard"), STANDARD_POOL);
        assert_eq!(word_pool("unknown"), STANDARD_POOL);
        assert_eq!(list_name("starail"), "崩壊：スターレイル");
        assert_eq!(list_name("genshin"), "原神");
        assert_eq!(list_name("unknown"), "標準");
    }

    #[test]
    fn begin_assigns_one_wolf_word() {
        let mut rng = StdRng::seed_from_u64(42);
        let mut s = WordWolfSession::new("standard");
        s.begin(vec![1, 2, 3, 4], &mut rng);
        assert!(s.game_running);
        assert_eq!(s.alive_players, vec![1, 2, 3, 4]);
        let wolf = s.wolf.unwrap();
        assert!(s.players.contains(&wolf));
        // ウルフだけ違うワードで、残りは同じワード
        let wolf_word = s.word_of(wolf).unwrap().to_string();
        let others: Vec<&str> = s
            .players
            .iter()
            .filter(|&&uid| uid != wolf)
            .map(|&uid| s.word_of(uid).unwrap())
            .collect();
        assert!(others.iter().all(|w| *w == others[0]));
        assert_ne!(wolf_word, others[0]);
        assert_eq!(s.word_of(999), None);
    }

    fn session(players: &[u64], wolf: u64) -> WordWolfSession {
        let mut s = WordWolfSession::new("standard");
        s.players = players.to_vec();
        s.alive_players = players.to_vec();
        s.wolf = Some(wolf);
        s.game_running = true;
        s
    }

    #[test]
    fn challenge_flow() {
        // Python原本の実行結果（オラクル）を再現
        let mut s = session(&[1, 2, 3, 4], 4);
        // 外し: 指名した1が脱落、チャレンジは残り2回、続行
        assert_eq!(s.execute_challenge(1, 2), ChallengeOutcome::MissContinue);
        assert_eq!(s.alive_players, vec![2, 3, 4]);
        assert_eq!(s.remaining_challenges, 2);
        assert!(s.game_running);
        // 当て: ウルフを指名して村人の勝ち
        assert_eq!(s.execute_challenge(2, 4), ChallengeOutcome::WolfCaught);
        assert!(!s.game_running);
        assert_eq!(
            ChallengeOutcome::WolfCaught.game_result(),
            Some(GameResult::VillagerWin)
        );
    }

    #[test]
    fn challenge_wolf_self_destruct() {
        let mut s = session(&[1, 2, 3], 1);
        assert_eq!(
            s.execute_challenge(1, 2),
            ChallengeOutcome::WolfSelfDestruct
        );
        assert_eq!(
            ChallengeOutcome::WolfSelfDestruct.game_result(),
            Some(GameResult::VillagerWin)
        );
        assert!(!s.game_running);
    }

    #[test]
    fn challenge_exhaustion_and_few_alive() {
        // 5人で外し続けるとチャレンジ切れでウルフの勝ち（オラクル）
        let mut s = session(&[1, 2, 3, 4, 5], 5);
        assert_eq!(s.execute_challenge(1, 2), ChallengeOutcome::MissContinue);
        assert_eq!(s.execute_challenge(2, 3), ChallengeOutcome::MissContinue);
        assert_eq!(s.alive_players, vec![3, 4, 5]);
        assert_eq!(s.remaining_challenges, 1);
        assert_eq!(
            s.execute_challenge(3, 4),
            ChallengeOutcome::MissChallengesExhausted
        );
        assert!(!s.game_running);
        // 3人で1回外すと生存者2人でウルフの勝ち
        let mut s2 = session(&[1, 2, 3], 3);
        assert_eq!(s2.execute_challenge(1, 2), ChallengeOutcome::MissFewAlive);
        assert_eq!(
            ChallengeOutcome::MissFewAlive.game_result(),
            Some(GameResult::WolfWin)
        );
    }

    #[test]
    fn winners_by_result() {
        let s = session(&[1, 2, 3], 3);
        assert_eq!(s.winners(GameResult::VillagerWin), vec![1, 2]);
        assert_eq!(s.winners(GameResult::WolfWin), vec![3]);
        assert_eq!(GameResult::VillagerWin.as_str(), "villager_win");
        assert_eq!(GameResult::WolfWin.as_str(), "wolf_win");
    }
}
