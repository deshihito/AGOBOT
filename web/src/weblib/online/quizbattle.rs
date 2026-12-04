//! クイズバトル（オンライン対戦）のルールモジュール。
//!
//! 原本: deshihito/BOT web/lib/online/games/quizbattle.ts
//! 流れ: question（15秒・全員回答か時間切れで締切）→ reveal（4秒・開示）
//! → 次の問題。全8問。得点: 正解で 100 + 残り秒数（切り捨て）×2。
//! 回答内容は締切まで秘匿し、viewFor では「回答済みかどうか」だけを公開する。
//! 問題集（全98問）は原本 QUIZ_BATTLE_QUESTIONS をそのまま埋め込んだもの。
//! 状態: { players, leftSeats, questions, index, phase, questionEndsAt,
//!         revealEndsAt, answers, scores, history }

use serde_json::{json, Map, Value};
use std::time::{SystemTime, UNIX_EPOCH};

use super::{OnlineGame, Rng, SeatInfo};

pub struct QuizBattle;
pub static QUIZBATTLE: QuizBattle = QuizBattle;

pub const QB_TOTAL_QUESTIONS: i64 = 8;
pub const QB_TIME_LIMIT_MS: i64 = 15000;
pub const QB_REVEAL_MS: i64 = 4000;
pub const QB_BASE_SCORE: i64 = 100;
pub const QB_SPEED_BONUS_PER_SEC: i64 = 2;

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 正解時の得点。残り時間（ms）から秒を切り捨ててボーナスを加える。
pub fn qb_score_for(remaining_ms: i64) -> i64 {
    let sec = (remaining_ms / 1000).max(0);
    QB_BASE_SCORE + sec * QB_SPEED_BONUS_PER_SEC
}

fn shuffled(mut arr: Vec<Value>, rng: Rng) -> Vec<Value> {
    if arr.len() > 1 {
        for i in (1..arr.len()).rev() {
            let j = (rng() * (i + 1) as f64).floor() as usize;
            arr.swap(i, j);
        }
    }
    arr
}

fn build_deck(rng: Rng) -> Vec<Value> {
    let picked: Vec<Value> = shuffled(quiz_bank(), rng)
        .into_iter()
        .take(QB_TOTAL_QUESTIONS as usize)
        .collect();
    picked
        .iter()
        .map(|q| {
            let choices: Vec<Value> = q["choices"].as_array().cloned().unwrap_or_default();
            let order: Vec<i64> = shuffled(
                choices
                    .iter()
                    .enumerate()
                    .map(|(i, _)| json!(i as i64))
                    .collect(),
                rng,
            )
            .iter()
            .map(|v| v.as_i64().unwrap_or(0))
            .collect();
            let orig_answer = q["answer"].as_i64().unwrap_or(0);
            let new_answer = order.iter().position(|&i| i == orig_answer).unwrap_or(0) as i64;
            json!({
                "category": q["category"],
                "question": q["question"],
                "choices": order.iter().map(|&i| choices[i as usize].clone()).collect::<Vec<_>>(),
                "answer": new_answer,
            })
        })
        .collect()
}

fn quiz_bank() -> Vec<Value> {
    vec![
        json!({"category": "雑学", "question": "日本の首都はどこ？", "choices": ["東京", "京都", "大阪", "札幌"], "answer": 0}),
        json!({"category": "雑学", "question": "1ダースは何個？", "choices": ["12個", "10個", "20個", "6個"], "answer": 0}),
        json!({"category": "雑学", "question": "ことわざ「石の上にも何年」？", "choices": ["三年", "一年", "五年", "十年"], "answer": 0}),
        json!({"category": "雑学", "question": "日本の国花として親しまれている花は？", "choices": ["桜", "梅", "菊", "桃"], "answer": 0}),
        json!({"category": "科学", "question": "地球に一番近い恒星は？", "choices": ["太陽", "シリウス", "ベガ", "北極星"], "answer": 0}),
        json!({"category": "科学", "question": "氷が水に浮く理由は、氷の方が水よりどうだから？", "choices": ["軽い（密度が小さい）", "重い（密度が大きい）", "硬い", "冷たい"], "answer": 0}),
        json!({"category": "科学", "question": "人間の体温は平熱でおよそ何度？", "choices": ["約36度", "約32度", "約40度", "約28度"], "answer": 0}),
        json!({"category": "科学", "question": "電池の＋と−を表す言葉は？", "choices": ["電極（陽極・陰極）", "電圧と電流", "抵抗と絶縁", "磁石のN極とS極"], "answer": 0}),
        json!({"category": "歴史", "question": "平安京に都を移した天皇は？", "choices": ["桓武天皇", "聖武天皇", "天武天皇", "推古天皇"], "answer": 0}),
        json!({"category": "歴史", "question": "大化の改新が始まった年は？", "choices": ["645年", "710年", "794年", "1192年"], "answer": 0}),
        json!({"category": "歴史", "question": "アメリカ独立宣言が出された年は？", "choices": ["1776年", "1492年", "1865年", "1917年"], "answer": 0}),
        json!({"category": "歴史", "question": "日本で鉄道が初めて開通した区間は新橋とどこ？", "choices": ["横浜", "品川", "大宮", "上野"], "answer": 0}),
        json!({"category": "スポーツ", "question": "サッカーのワールドカップは基本的に何年ごとに開催される？", "choices": ["4年", "2年", "3年", "5年"], "answer": 0}),
        json!({"category": "スポーツ", "question": "ゴルフで規定打数より1打少なくホールアウトすることを何という？", "choices": ["バーディ", "イーグル", "ボギー", "パー"], "answer": 0}),
        json!({"category": "スポーツ", "question": "大相撲の本場所は1年に何回ある？", "choices": ["6回", "4回", "12回", "3回"], "answer": 0}),
        json!({"category": "スポーツ", "question": "卓球のラケットに貼られたゴムの面を打つ部分を何という？", "choices": ["ラバー面", "ブレード面", "グリップ面", "コート面"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "『千と千尋の神隠し』で千尋が働くことになる湯屋の名前は？", "choices": ["油屋", "湯屋本舗", "神の湯", "千湯"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "将棋で、相手の王を詰ませる一手を宣言する言葉は？", "choices": ["詰み", "王手", "投了", "千日手"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "RPGでよくある略語「HP」は何の略？", "choices": ["ヒットポイント", "ヒーローポイント", "ハイパワー", "ヒーリングポイント"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "『スーパーマリオブラザーズ』でマリオが踏んで倒せる、キノコのような敵は？", "choices": ["クリボー", "ノコノコ", "パックンフラワー", "クッパ"], "answer": 0}),
        json!({"category": "雑学", "question": "十二支で一番最初の動物は？", "choices": ["ねずみ（子）", "うし（丑）", "とら（寅）", "うさぎ（卯）"], "answer": 0}),
        json!({"category": "雑学", "question": "虹は通常何色とされる？", "choices": ["7色", "5色", "6色", "8色"], "answer": 0}),
        json!({"category": "雑学", "question": "日本で一番面積が小さい都道府県は？", "choices": ["香川県", "大阪府", "東京都", "沖縄県"], "answer": 0}),
        json!({"category": "雑学", "question": "日本の国歌のタイトルは？", "choices": ["君が代", "ふるさと", "日の丸", "日本賛歌"], "answer": 0}),
        json!({"category": "雑学", "question": "「鶴は千年、亀は」何年？", "choices": ["万年", "千年", "百年", "十年"], "answer": 0}),
        json!({"category": "雑学", "question": "日本の都道府県で「府」は大阪府ともう1つ。もう1つは？", "choices": ["京都府", "神奈川県", "愛知県", "福岡県"], "answer": 0}),
        json!({"category": "科学", "question": "昆虫の足は何本？", "choices": ["6本", "8本", "4本", "10本"], "answer": 0}),
        json!({"category": "科学", "question": "地球の周りを回っている天体は？", "choices": ["月", "金星", "火星", "太陽"], "answer": 0}),
        json!({"category": "科学", "question": "1時間は何秒？", "choices": ["3600秒", "360秒", "600秒", "3660秒"], "answer": 0}),
        json!({"category": "科学", "question": "テレビのリモコンが信号を送るのに使う、目に見えない光は？", "choices": ["赤外線", "紫外線", "X線", "可視光"], "answer": 0}),
        json!({"category": "科学", "question": "パソコンの「CPU」の役割は？", "choices": ["計算や処理の中心", "画面の表示専用", "データの保存専用", "通信専用"], "answer": 0}),
        json!({"category": "歴史", "question": "世界で一番高い山は？", "choices": ["エベレスト", "K2", "モンブラン", "富士山"], "answer": 0}),
        json!({"category": "歴史", "question": "姫路城がある都道府県は？", "choices": ["兵庫県", "京都府", "奈良県", "岡山県"], "answer": 0}),
        json!({"category": "スポーツ", "question": "サッカーの試合時間は前後半合わせて通常何分？", "choices": ["90分", "60分", "80分", "100分"], "answer": 0}),
        json!({"category": "スポーツ", "question": "バスケットボールで遠い距離からのシュートが成功すると何点入る？", "choices": ["3点", "2点", "4点", "5点"], "answer": 0}),
        json!({"category": "スポーツ", "question": "チェスで、ゲーム開始時の最初の手だけ2マス進むことができる駒は？", "choices": ["ポーン", "ルーク", "ナイト", "ビショップ"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "ドラえもんの大好物は？", "choices": ["どら焼き", "たい焼き", "今川焼き", "大判焼き"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "ピアノの鍵盤は白鍵と黒鍵合わせて標準で何鍵？", "choices": ["88鍵", "76鍵", "96鍵", "108鍵"], "answer": 0}),
        json!({"category": "雑学", "question": "日本の硬貨のうち、真ん中に穴が開いているのは5円玉ともう1つは？", "choices": ["50円玉", "100円玉", "10円玉", "500円玉"], "answer": 0}),
        json!({"category": "雑学", "question": "1週間は全部で何時間？", "choices": ["168時間", "144時間", "120時間", "200時間"], "answer": 0}),
        json!({"category": "雑学", "question": "2024年に発行された新千円札の肖像は誰？", "choices": ["北里柴三郎", "野口英世", "福沢諭吉", "樋口一葉"], "answer": 0}),
        json!({"category": "科学", "question": "水の化学式は？", "choices": ["H2O", "CO2", "O2", "H2SO4"], "answer": 0}),
        json!({"category": "科学", "question": "空気の約78%を占める気体は？", "choices": ["窒素", "酸素", "二酸化炭素", "アルゴン"], "answer": 0}),
        json!({"category": "科学", "question": "血液の中で酸素を運ぶ赤い色素は？", "choices": ["ヘモグロビン", "メラニン", "クロロフィル", "インスリン"], "answer": 0}),
        json!({"category": "科学", "question": "空気中（気温15度）で音が進む速さはおよそ秒速何メートル？", "choices": ["約340メートル", "約150メートル", "約1000メートル", "約30メートル"], "answer": 0}),
        json!({"category": "歴史", "question": "江戸幕府を開いた人物は？", "choices": ["徳川家康", "織田信長", "豊臣秀吉", "源頼朝"], "answer": 0}),
        json!({"category": "歴史", "question": "人類で初めて月面に着陸した宇宙船は？", "choices": ["アポロ11号", "スプートニク1号", "ボストーク1号", "アポロ13号"], "answer": 0}),
        json!({"category": "歴史", "question": "日本国憲法が施行されたのは何年？", "choices": ["1947年", "1945年", "1889年", "1964年"], "answer": 0}),
        json!({"category": "歴史", "question": "「天下布武」の印を使った戦国武将は？", "choices": ["織田信長", "武田信玄", "上杉謙信", "伊達政宗"], "answer": 0}),
        json!({"category": "スポーツ", "question": "フルマラソンの距離はおよそ何km？", "choices": ["約42km", "約30km", "約50km", "約26km"], "answer": 0}),
        json!({"category": "スポーツ", "question": "テニスで、相手に1点も取らせずにゲームを取ることを何という？", "choices": ["ラブゲーム", "デュース", "タイブレーク", "マッチポイント"], "answer": 0}),
        json!({"category": "スポーツ", "question": "バレーボールで、ネット越しにボールを強く打ち込む攻撃を何という？", "choices": ["スパイク", "サーブ", "レシーブ", "トス"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "『ドラゴンクエスト』でおなじみの、青くてぷるぷるしたモンスターは？", "choices": ["スライム", "ゴブリン", "オーク", "ガーゴイル"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "アニメ『サザエさん』で、主人公サザエの夫の名前は？", "choices": ["マスオ", "カツオ", "タラオ", "ノリスケ"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "ボードゲーム「オセロ（リバーシ）」で、最初に置かれている石は何個？", "choices": ["4個", "2個", "6個", "8個"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "『Minecraft』で、近づくと爆発する緑色のモンスターは？", "choices": ["クリーパー", "エンダーマン", "ゾンビ", "スケルトン"], "answer": 0}),
        json!({"category": "雑学", "question": "日本の元号で、令和の1つ前は？", "choices": ["平成", "昭和", "大正", "明治"], "answer": 0}),
        json!({"category": "雑学", "question": "1円玉の材料は？", "choices": ["アルミニウム", "鉄", "銅", "ニッケル"], "answer": 0}),
        json!({"category": "雑学", "question": "ことわざ「猿も木から」どうする？", "choices": ["落ちる", "滑る", "転ぶ", "降りる"], "answer": 0}),
        json!({"category": "科学", "question": "植物が光合成で吸収する気体は？", "choices": ["二酸化炭素", "酸素", "窒素", "水素"], "answer": 0}),
        json!({"category": "科学", "question": "人間の体の中で一番大きな臓器は？", "choices": ["皮膚", "肝臓", "心臓", "肺"], "answer": 0}),
        json!({"category": "科学", "question": "磁石の同じ極同士（N極とN極）を近づけるとどうなる？", "choices": ["反発する", "引き合う", "くっつく", "回転する"], "answer": 0}),
        json!({"category": "歴史", "question": "鎌倉幕府を開いた人物は？", "choices": ["源頼朝", "源義経", "平清盛", "足利尊氏"], "answer": 0}),
        json!({"category": "歴史", "question": "日本で最初の女性天皇は？", "choices": ["推古天皇", "持統天皇", "光明皇后", "卑弥呼"], "answer": 0}),
        json!({"category": "歴史", "question": "ライト兄弟が初飛行に成功した乗り物は？", "choices": ["飛行機", "気球", "グライダー", "ヘリコプター"], "answer": 0}),
        json!({"category": "スポーツ", "question": "バドミントンで打ち合う、羽のついた球の名前は？", "choices": ["シャトル", "バード", "フェザー", "ウィング"], "answer": 0}),
        json!({"category": "スポーツ", "question": "100m走の世界記録保持者ウサイン・ボルトの出身国は？", "choices": ["ジャマイカ", "アメリカ", "ケニア", "イギリス"], "answer": 0}),
        json!({"category": "スポーツ", "question": "剣道で使う竹製の刀を何という？", "choices": ["竹刀", "木刀", "模擬刀", "竹剣"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "『ポケットモンスター』でピカチュウのタイプは？", "choices": ["でんき", "ほのお", "みず", "くさ"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "トランプ1組は、ジョーカーを除くと何枚？", "choices": ["52枚", "48枚", "54枚", "40枚"], "answer": 0}),
        json!({"category": "雑学", "question": "日本の国鳥は？", "choices": ["キジ", "ハト", "ツル", "コウノトリ"], "answer": 0}),
        json!({"category": "雑学", "question": "「一富士二鷹三茄子」は何の夢のこと？", "choices": ["初夢", "大晦日の夢", "昼寝の夢", "予知夢"], "answer": 0}),
        json!({"category": "雑学", "question": "日本で一番長い川は？", "choices": ["信濃川", "利根川", "石狩川", "淀川"], "answer": 0}),
        json!({"category": "科学", "question": "地球から月までの距離はおよそ何km？", "choices": ["約38万km", "約4万km", "約150万km", "約1000km"], "answer": 0}),
        json!({"category": "科学", "question": "太陽系で一番大きい惑星は？", "choices": ["木星", "土星", "海王星", "地球"], "answer": 0}),
        json!({"category": "科学", "question": "単3形の乾電池の電圧はおよそ何ボルト？", "choices": ["1.5ボルト", "3ボルト", "9ボルト", "100ボルト"], "answer": 0}),
        json!({"category": "歴史", "question": "ペリーが黒船で来航したのは何年？", "choices": ["1853年", "1600年", "1868年", "1945年"], "answer": 0}),
        json!({"category": "歴史", "question": "『解体新書』を翻訳した人物は？", "choices": ["杉田玄白", "福沢諭吉", "新渡戸稲造", "野口英世"], "answer": 0}),
        json!({"category": "歴史", "question": "フランス革命が始まった年は？", "choices": ["1789年", "1776年", "1689年", "1917年"], "answer": 0}),
        json!({"category": "スポーツ", "question": "野球で、塁に出た走者が次の塁を狙って走ることを何という？", "choices": ["盗塁", "犠打", "併殺", "死球"], "answer": 0}),
        json!({"category": "スポーツ", "question": "オリンピックの金メダルの主な材料は？", "choices": ["銀", "金", "銅", "プラチナ"], "answer": 0}),
        json!({"category": "スポーツ", "question": "サッカーで、重大な反則をした選手に出される退場のカードは？", "choices": ["レッドカード", "イエローカード", "グリーンカード", "ブルーカード"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "『ドラゴンボール』で孫悟空が育った山の名前は？", "choices": ["パオズ山", "カリン塔", "神様の神殿", "界王星"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "『テトリス』で一度に4列消すことを何という？", "choices": ["テトリス", "コンボ", "Tスピン", "パーフェクト"], "answer": 0}),
        json!({"category": "雑学", "question": "手紙を送るときに切手を貼るのは、封筒のどの位置？", "choices": ["右上", "左上", "右下", "真ん中"], "answer": 0}),
        json!({"category": "雑学", "question": "祝日と日曜日が重なったときに、翌日が休みになる制度は？", "choices": ["振替休日", "国民の休日", "臨時休日", "代休日"], "answer": 0}),
        json!({"category": "雑学", "question": "日本の郵便ポストの色は一般的に何色？", "choices": ["赤", "青", "緑", "黄色"], "answer": 0}),
        json!({"category": "科学", "question": "人間の成人の骨はおよそ何本？", "choices": ["約206本", "約106本", "約306本", "約406本"], "answer": 0}),
        json!({"category": "科学", "question": "地球が自転で1回転するのにかかる時間はおよそ何時間？", "choices": ["約24時間", "約12時間", "約36時間", "約48時間"], "answer": 0}),
        json!({"category": "科学", "question": "雷で、光が見えてから音が聞こえるまで時間差があるのは、音より光の方がどうだから？", "choices": ["速い", "遅い", "重い", "大きい"], "answer": 0}),
        json!({"category": "歴史", "question": "江戸時代に参勤交代を制度化した将軍は？", "choices": ["徳川家光", "徳川家康", "徳川吉宗", "徳川綱吉"], "answer": 0}),
        json!({"category": "歴史", "question": "「維新の三傑」の一人、西郷隆盛の出身の藩は？", "choices": ["薩摩藩", "長州藩", "土佐藩", "肥前藩"], "answer": 0}),
        json!({"category": "歴史", "question": "第二次世界大戦が終わった年は？", "choices": ["1945年", "1918年", "1939年", "1950年"], "answer": 0}),
        json!({"category": "スポーツ", "question": "野球で、1試合は通常何回まで？", "choices": ["9回", "7回", "10回", "12回"], "answer": 0}),
        json!({"category": "スポーツ", "question": "柔道で、相手を投げる技の総称は？", "choices": ["投げ技", "固め技", "締め技", "寝技"], "answer": 0}),
        json!({"category": "スポーツ", "question": "ボウリングで、1投目で10本全てのピンを倒すことを何という？", "choices": ["ストライク", "スペア", "ガター", "ターキー"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "『名探偵コナン』の主人公・江戸川コナンの本当の姿は？", "choices": ["工藤新一", "服部平次", "怪盗キッド", "毛利小五郎"], "answer": 0}),
        json!({"category": "アニメ・ゲーム", "question": "将棋の駒で、成ると「龍王」になる駒は？", "choices": ["飛車", "角行", "金将", "香車"], "answer": 0}),
    ]
}

fn player_seats(state: &Value) -> Vec<i64> {
    state["players"]
        .as_array()
        .map(|a| a.iter().map(|p| p["seat"].as_i64().unwrap_or(0)).collect())
        .unwrap_or_default()
}

fn player_of(state: &Value, seat: i64) -> bool {
    player_seats(state).contains(&seat)
}

fn left_seats(state: &Value) -> Vec<i64> {
    state["leftSeats"]
        .as_array()
        .map(|a| a.iter().map(|v| v.as_i64().unwrap_or(0)).collect())
        .unwrap_or_default()
}

fn score_of(state: &Value, seat: i64) -> i64 {
    state["scores"][seat.to_string()].as_i64().unwrap_or(0)
}

fn active_seats(state: &Value) -> Vec<i64> {
    let left = left_seats(state);
    player_seats(state)
        .into_iter()
        .filter(|s| !left.contains(s))
        .collect()
}

/// 現在の問題を締め切り、採点して reveal へ移す（draft を破壊的に更新）。
fn close_question(draft: &mut Value, now: i64) {
    let index = draft["index"].as_i64().unwrap_or(0);
    let q = draft["questions"][index as usize].clone();
    if q.is_null() {
        return;
    }
    let ends_at = draft["questionEndsAt"].as_i64().unwrap_or(now);
    let answer = q["answer"].as_i64().unwrap_or(0);
    let left = left_seats(draft);
    let answers = draft["answers"].as_array().cloned().unwrap_or_default();
    let results: Vec<Value> = player_seats(draft)
        .iter()
        .map(|&s| {
            let ans = answers
                .iter()
                .find(|a| a["seat"].as_i64() == Some(s))
                .cloned();
            let choice = ans.as_ref().and_then(|a| a["choice"].as_i64());
            let correct = choice == Some(answer);
            // 脱落したプレイヤーの回答は得点に数えない。
            let gained = if correct && !left.contains(&s) {
                let at = ans.as_ref().and_then(|a| a["atMs"].as_i64()).unwrap_or(now);
                qb_score_for(ends_at - at)
            } else {
                0
            };
            json!({ "seat": s, "choice": choice, "correct": correct, "gained": gained })
        })
        .collect();
    let mut scores = draft["scores"].as_object().cloned().unwrap_or_default();
    for r in &results {
        let s = r["seat"].as_i64().unwrap_or(0);
        let cur = scores
            .get(&s.to_string())
            .and_then(|v| v.as_i64())
            .unwrap_or(0);
        scores.insert(
            s.to_string(),
            json!(cur + r["gained"].as_i64().unwrap_or(0)),
        );
    }
    draft["scores"] = Value::Object(scores);
    let mut history = draft["history"].as_array().cloned().unwrap_or_default();
    history.push(json!({ "questionIndex": index, "correctChoice": answer, "results": results }));
    draft["history"] = Value::Array(history);
    draft["answers"] = json!(Vec::<Value>::new());
    draft["phase"] = json!("reveal");
    draft["questionEndsAt"] = Value::Null;
    draft["revealEndsAt"] = json!(now + QB_REVEAL_MS);
}

/// reveal を終えて次の問題へ進む（draft を破壊的に更新）。
fn advance(draft: &mut Value, now: i64) {
    let next = draft["index"].as_i64().unwrap_or(0) + 1;
    let total = draft["questions"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
    draft["revealEndsAt"] = Value::Null;
    if next >= total {
        draft["index"] = json!(next);
        draft["phase"] = json!("finished");
        return;
    }
    draft["index"] = json!(next);
    draft["phase"] = json!("question");
    draft["questionEndsAt"] = json!(now + QB_TIME_LIMIT_MS);
}

/// 全員（脱落を除く）が回答済みなら即締切する。
fn close_if_all_answered(draft: &mut Value, now: i64) {
    if draft["phase"].as_str() != Some("question") {
        return;
    }
    let active = active_seats(draft);
    if active.is_empty() {
        return;
    }
    let answers = draft["answers"].as_array().cloned().unwrap_or_default();
    if active
        .iter()
        .all(|s| answers.iter().any(|a| a["seat"].as_i64() == Some(*s)))
    {
        close_question(draft, now);
    }
}

impl OnlineGame for QuizBattle {
    fn id(&self) -> &'static str {
        "quizbattle"
    }
    fn title(&self) -> &'static str {
        "クイズバトル"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        4
    }
    fn cpu_supported(&self) -> bool {
        false
    }
    fn chat_enabled(&self) -> bool {
        true
    }

    fn create_state(
        &self,
        players: &[SeatInfo],
        _options: &Value,
        rng: Rng,
    ) -> Result<Value, String> {
        if players.len() < 2 || players.len() > 4 {
            return Err("クイズバトルは2〜4人で遊ぶゲームです".to_string());
        }
        let mut sorted: Vec<SeatInfo> = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut scores = Map::new();
        for p in &sorted {
            scores.insert(p.seat.to_string(), json!(0));
        }
        Ok(json!({
            "players": sorted.iter().map(|p| json!({ "seat": p.seat, "name": p.name })).collect::<Vec<_>>(),
            "leftSeats": Vec::<i64>::new(),
            "questions": build_deck(rng),
            "index": 0,
            "phase": "question",
            "questionEndsAt": now_ms() + QB_TIME_LIMIT_MS,
            "revealEndsAt": Value::Null,
            "answers": Vec::<Value>::new(),
            "scores": Value::Object(scores),
            "history": Vec::<Value>::new(),
        }))
    }

    fn apply_action(
        &self,
        state: &Value,
        seat: i64,
        action: &Value,
        _rng: Rng,
    ) -> Result<Value, String> {
        if !action.is_object() || action["type"].as_str() != Some("answer") {
            return Err("不明なアクションです".to_string());
        }
        if !player_of(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        if state["phase"].as_str() == Some("finished") {
            return Err("ゲームは終了しています".to_string());
        }
        if state["phase"].as_str() != Some("question") {
            return Err("今は回答できません".to_string());
        }
        if left_seats(state).contains(&seat) {
            return Err("退出したプレイヤーは回答できません".to_string());
        }
        let choice = action["choice"].as_i64();
        if choice.is_none() {
            return Err("回答が不正です".to_string());
        }
        let choice = choice.unwrap();
        let index = state["index"].as_i64().unwrap_or(0);
        let q = state["questions"][index as usize].clone();
        if q.is_null() {
            return Err("回答が不正です".to_string());
        }
        let n_choices = q["choices"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
        if choice < 0 || choice >= n_choices {
            return Err("回答が不正です".to_string());
        }
        let answers = state["answers"].as_array().cloned().unwrap_or_default();
        if answers.iter().any(|a| a["seat"].as_i64() == Some(seat)) {
            return Err("すでに回答しています".to_string());
        }
        let now = now_ms();
        if let Some(ends) = state["questionEndsAt"].as_i64() {
            if now > ends {
                return Err("制限時間を過ぎています".to_string());
            }
        }
        let mut draft = state.clone();
        let mut answers2 = draft["answers"].as_array().cloned().unwrap_or_default();
        answers2.push(json!({ "seat": seat, "choice": choice, "atMs": now }));
        draft["answers"] = Value::Array(answers2);
        close_if_all_answered(&mut draft, now);
        Ok(draft)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        if !player_of(state, seat) {
            return Value::Null;
        }
        let finished = state["phase"].as_str() == Some("finished");
        let revealing = state["phase"].as_str() == Some("reveal") || finished;
        let history = state["history"].as_array().cloned().unwrap_or_default();
        let last_history = history.last().cloned().unwrap_or(Value::Null);
        let total = state["questions"].as_array().map(|a| a.len()).unwrap_or(0) as i64;
        let index = state["index"].as_i64().unwrap_or(0);
        let reveal_for_current = revealing
            && !last_history.is_null()
            && last_history["questionIndex"].as_i64()
                == Some(if finished { total - 1 } else { index });
        let answers = state["answers"].as_array().cloned().unwrap_or_default();
        let left = left_seats(state);

        let mut players_view: Vec<Value> = Vec::new();
        for p in state["players"].as_array().cloned().unwrap_or_default() {
            let s = p["seat"].as_i64().unwrap_or(0);
            let answered = answers.iter().any(|a| a["seat"].as_i64() == Some(s))
                || if revealing && !last_history.is_null() {
                    last_history["results"]
                        .as_array()
                        .map(|rs| {
                            rs.iter()
                                .any(|r| r["seat"].as_i64() == Some(s) && !r["choice"].is_null())
                        })
                        .unwrap_or(false)
                } else {
                    false
                };
            let mut entry = Map::new();
            entry.insert("seat".into(), json!(s));
            entry.insert("name".into(), p["name"].clone());
            entry.insert("score".into(), json!(score_of(state, s)));
            entry.insert("left".into(), json!(left.contains(&s)));
            entry.insert("answered".into(), json!(answered));
            if reveal_for_current {
                if let Some(r) = last_history["results"]
                    .as_array()
                    .and_then(|rs| rs.iter().find(|r| r["seat"].as_i64() == Some(s)).cloned())
                {
                    entry.insert("choice".into(), r["choice"].clone());
                    entry.insert("correct".into(), r["correct"].clone());
                    entry.insert("gained".into(), r["gained"].clone());
                }
            }
            players_view.push(Value::Object(entry));
        }

        let q = state["questions"][index as usize].clone();
        let question = if !finished && !q.is_null() {
            json!({
                "category": q["category"],
                "question": q["question"],
                "choices": q["choices"],
            })
        } else {
            Value::Null
        };
        let my_answer = answers
            .iter()
            .find(|a| a["seat"].as_i64() == Some(seat))
            .cloned();
        let mut your_choice: Value = my_answer
            .as_ref()
            .map(|a| a["choice"].clone())
            .unwrap_or(Value::Null);
        if your_choice.is_null() && reveal_for_current {
            if let Some(r) = last_history["results"].as_array().and_then(|rs| {
                rs.iter()
                    .find(|r| r["seat"].as_i64() == Some(seat))
                    .cloned()
            }) {
                your_choice = r["choice"].clone();
            }
        }
        let my_answered = players_view
            .iter()
            .find(|p| p["seat"].as_i64() == Some(seat))
            .map(|p| p["answered"].as_bool().unwrap_or(false))
            .unwrap_or(false);

        let standings = if finished {
            let mut sorted = player_seats(state);
            sorted.sort_by_key(|a| std::cmp::Reverse(score_of(state, *a)));
            let list: Vec<Value> = sorted
                .iter()
                .map(|&s| {
                    let rank = 1 + sorted
                        .iter()
                        .filter(|&&o| score_of(state, o) > score_of(state, s))
                        .count() as i64;
                    json!({ "seat": s, "score": score_of(state, s), "rank": rank })
                })
                .collect();
            Value::Array(list)
        } else {
            Value::Null
        };

        json!({
            "phase": state["phase"],
            "index": index.min(total - 1),
            "totalQuestions": total,
            "questionEndsAt": state["questionEndsAt"],
            "revealEndsAt": state["revealEndsAt"],
            "question": question,
            "correctChoice": if reveal_for_current { last_history["correctChoice"].clone() } else { Value::Null },
            "you": {
                "seat": seat,
                "answered": my_answered,
                "yourChoice": your_choice,
                "left": left.contains(&seat),
            },
            "players": players_view,
            "standings": standings,
        })
    }

    fn parse_action(&self, raw: &Value) -> Option<Value> {
        let obj = raw.as_object()?;
        if obj.get("type")?.as_str()? != "answer" {
            return None;
        }
        let choice = obj.get("choice")?.as_i64()?;
        if !(0..=3).contains(&choice) {
            return None;
        }
        Some(json!({ "type": "answer", "choice": choice }))
    }

    fn phase_of(&self, state: &Value) -> String {
        state["phase"].as_str().unwrap_or("").to_string()
    }

    fn is_finished(&self, state: &Value) -> bool {
        state["phase"].as_str() == Some("finished")
    }

    fn on_player_left(&self, state: &Value, seat: i64) -> Option<Result<Value, String>> {
        if !player_of(state, seat) {
            return Some(Err("プレイヤーが存在しません".to_string()));
        }
        if state["phase"].as_str() == Some("finished") || left_seats(state).contains(&seat) {
            return Some(Ok(state.clone()));
        }
        let mut draft = state.clone();
        let mut left = left_seats(&draft);
        left.push(seat);
        draft["leftSeats"] = json!(left);
        if active_seats(&draft).is_empty() {
            draft["phase"] = json!("finished");
            draft["questionEndsAt"] = Value::Null;
            draft["revealEndsAt"] = Value::Null;
            return Some(Ok(draft));
        }
        close_if_all_answered(&mut draft, now_ms());
        Some(Ok(draft))
    }

    fn tick(&self, state: &Value, now: i64) -> Option<Value> {
        if state["phase"].as_str() == Some("question") {
            if let Some(ends) = state["questionEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    close_question(&mut draft, now);
                    return Some(draft);
                }
            }
        }
        if state["phase"].as_str() == Some("reveal") {
            if let Some(ends) = state["revealEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    advance(&mut draft, now);
                    return Some(draft);
                }
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn players(n: usize) -> Vec<SeatInfo> {
        (0..n)
            .map(|i| SeatInfo {
                seat: i as i64,
                name: format!("P{}", i),
            })
            .collect()
    }

    fn zero_rng() -> impl FnMut() -> f64 {
        || 0.0
    }

    #[test]
    fn bank_has_98_questions_and_deck_has_8() {
        assert_eq!(quiz_bank().len(), 98);
        let mut rng = zero_rng();
        let state = QUIZBATTLE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let deck = state["questions"].as_array().unwrap();
        assert_eq!(deck.len(), 8);
        // 各問の answer はシャッフル後の選択肢位置を指す。
        for q in deck {
            let ans = q["answer"].as_i64().unwrap();
            assert!((0..4).contains(&ans));
            assert_eq!(q["choices"].as_array().unwrap().len(), 4);
        }
        let view = QUIZBATTLE.view_for(&state, 0);
        assert!(view["question"]["question"].is_string());
        assert!(view["question"].get("answer").is_none());
        assert_eq!(view["correctChoice"], Value::Null);
        assert_eq!(qb_score_for(15000), 130);
        assert_eq!(qb_score_for(0), 100);
    }

    #[test]
    fn all_answer_closes_and_scores_correct() {
        let mut rng = zero_rng();
        let state = QUIZBATTLE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let correct = state["questions"][0]["answer"].as_i64().unwrap();
        let wrong = (correct + 1) % 4;
        let s1 = QUIZBATTLE
            .apply_action(
                &state,
                0,
                &json!({"type": "answer", "choice": correct}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(s1["phase"], json!("question"));
        // 回答内容は締切まで秘匿される。
        let hidden = QUIZBATTLE.view_for(&s1, 1);
        assert!(hidden["players"][0].get("choice").is_none());
        assert_eq!(hidden["players"][0]["answered"], json!(true));
        let s2 = QUIZBATTLE
            .apply_action(
                &s1,
                1,
                &json!({"type": "answer", "choice": wrong}),
                &mut rng,
            )
            .unwrap();
        assert_eq!(s2["phase"], json!("reveal"));
        assert!(score_of(&s2, 0) >= 100);
        assert_eq!(score_of(&s2, 1), 0);
        let view = QUIZBATTLE.view_for(&s2, 0);
        assert_eq!(view["correctChoice"], json!(correct));
        assert_eq!(view["players"][1]["correct"], json!(false));
    }

    #[test]
    fn errors_match_original() {
        let mut rng = zero_rng();
        assert_eq!(
            QUIZBATTLE
                .create_state(&players(5), &Value::Null, &mut rng)
                .unwrap_err(),
            "クイズバトルは2〜4人で遊ぶゲームです"
        );
        let state = QUIZBATTLE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(
            QUIZBATTLE
                .apply_action(&state, 0, &json!({"type": "answer", "choice": 4}), &mut rng)
                .unwrap_err(),
            "回答が不正です"
        );
        assert_eq!(
            QUIZBATTLE
                .apply_action(&state, 9, &json!({"type": "answer", "choice": 0}), &mut rng)
                .unwrap_err(),
            "プレイヤーが存在しません"
        );
        let s1 = QUIZBATTLE
            .apply_action(&state, 0, &json!({"type": "answer", "choice": 0}), &mut rng)
            .unwrap();
        assert_eq!(
            QUIZBATTLE
                .apply_action(&s1, 0, &json!({"type": "answer", "choice": 1}), &mut rng)
                .unwrap_err(),
            "すでに回答しています"
        );
        assert_eq!(
            QUIZBATTLE.parse_action(&json!({"type": "answer", "choice": 4})),
            None
        );
        assert_eq!(
            QUIZBATTLE.parse_action(&json!({"type": "answer", "choice": 3})),
            Some(json!({"type": "answer", "choice": 3}))
        );
    }

    #[test]
    fn tick_runs_to_finish() {
        let mut rng = zero_rng();
        let mut state = QUIZBATTLE
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        for _ in 0..8 {
            let ends = state["questionEndsAt"].as_i64().unwrap();
            state = QUIZBATTLE.tick(&state, ends).unwrap();
            assert_eq!(state["phase"], json!("reveal"));
            let rends = state["revealEndsAt"].as_i64().unwrap();
            state = QUIZBATTLE.tick(&state, rends).unwrap();
        }
        assert!(QUIZBATTLE.is_finished(&state));
        let view = QUIZBATTLE.view_for(&state, 0);
        assert!(view["standings"].is_array());
        assert_eq!(view["question"], Value::Null);
    }
}
