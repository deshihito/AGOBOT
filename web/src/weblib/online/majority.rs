//! 多数決ゲーム（オンライン対戦）のルールモジュール。
//! question（20秒・全員回答か時間切れで締切）→ reveal（5秒・得票分布を開示）→ 次のお題。全8問。
//! 採点: 締切時に最多得票の選択肢を選んだ人全員が「最多得票数 × 10点」を得る。
//! 無回答・退出したプレイヤーの回答は得票にも得点にも数えない。
//! 回答内容は締切まで秘匿し、view では「回答済みかどうか」だけを公開する。
//!
//! 原本: deshihito/BOT web/lib/online/games/majority.ts
//! 状態: { players, leftSeats, questions, index, phase, questionEndsAt,
//!         revealEndsAt, answers, scores, history }

use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{json, Map, Value};

use super::{OnlineGame, Rng, SeatInfo};

pub struct Majority;
pub static MAJORITY: Majority = Majority;

pub const MJ_TOTAL_QUESTIONS: i64 = 8;
pub const MJ_TIME_LIMIT_MS: i64 = 20000;
pub const MJ_REVEAL_MS: i64 = 5000;
pub const MJ_POINTS_PER_VOTE: i64 = 10;

/// お題（原本 MAJORITY_QUESTIONS）。
pub const MAJORITY_QUESTIONS: &[(&str, [&str; 4])] = &[
    (
        "朝ごはんといえば？",
        ["ごはん", "パン", "シリアル", "食べない"],
    ),
    ("夏といえば？", ["海", "花火", "かき氷", "お祭り"]),
    ("日本の山といえば？", ["富士山", "立山", "槍ヶ岳", "白馬岳"]),
    ("カレーの辛さといえば？", ["甘口", "中辛", "辛口", "激辛"]),
    ("旅行先といえば？", ["京都", "沖縄", "北海道", "大阪"]),
    (
        "冬の飲み物といえば？",
        ["ココア", "甘酒", "ホットコーヒー", "おしるこ"],
    ),
    (
        "好きな寿司ネタといえば？",
        ["マグロ", "サーモン", "エビ", "イクラ"],
    ),
    (
        "初詣のおみくじで出てほしいのは？",
        ["大吉", "中吉", "小吉", "末吉"],
    ),
    ("ラーメンの味といえば？", ["醤油", "味噌", "塩", "とんこつ"]),
    ("おにぎりの具といえば？", ["梅", "鮭", "ツナマヨ", "昆布"]),
    ("お正月といえば？", ["お年玉", "おせち", "初夢", "書き初め"]),
    ("花見といえば？", ["桜", "団子", "お酒", "写真撮影"]),
    (
        "学校の給食といえば？",
        ["揚げパン", "カレー", "ミルク", "ソフト麺"],
    ),
    (
        "誕生日ケーキといえば？",
        [
            "ショートケーキ",
            "チョコケーキ",
            "チーズケーキ",
            "モンブラン",
        ],
    ),
    ("温泉といえば？", ["露天風呂", "サウナ", "牛乳", "卓球"]),
    (
        "コンビニといえば？",
        ["おにぎり", "唐揚げ", "スイーツ", "ATM"],
    ),
    ("運動会といえば？", ["徒競走", "リレー", "綱引き", "玉入れ"]),
    (
        "クリスマスといえば？",
        ["ケーキ", "チキン", "イルミネーション", "プレゼント"],
    ),
    (
        "犬の種類といえば？",
        ["柴犬", "ゴールデンレトリバー", "チワワ", "プードル"],
    ),
    (
        "休みの日の過ごし方といえば？",
        ["家でごろごろ", "買い物", "スポーツ", "旅行"],
    ),
    (
        "ピザのトッピングといえば？",
        ["サラミ", "シーフード", "野菜", "チーズのみ"],
    ),
    (
        "スマホケースといえば？",
        ["手帳型", "クリアケース", "ハードケース", "付けない"],
    ),
    (
        "雨の日といえば？",
        ["ビニール傘", "折りたたみ傘", "長傘", "傘をささない"],
    ),
    ("花火大会といえば？", ["浴衣", "屋台", "たまや", "線香花火"]),
    (
        "お祭りといえば？",
        ["たこ焼き", "かき氷", "りんご飴", "金魚すくい"],
    ),
    ("冬といえば？", ["雪", "こたつ", "みかん", "鍋"]),
    ("海といえば？", ["水泳", "海の家", "スイカ割り", "釣り"]),
    (
        "ピクニックといえば？",
        ["お弁当", "レジャーシート", "バドミントン", "お昼寝"],
    ),
    ("学校の教室といえば？", ["黒板", "机", "掃除用具", "窓"]),
    (
        "テーマパークといえば？",
        ["ジェットコースター", "観覧車", "パレード", "ポップコーン"],
    ),
    ("駅といえば？", ["改札", "時刻表", "駅弁", "ホーム"]),
    ("猫といえば？", ["肉球", "昼寝", "魚", "鈴"]),
    ("宇宙といえば？", ["星", "月", "ロケット", "宇宙人"]),
    (
        "昔話といえば？",
        ["桃太郎", "浦島太郎", "かぐや姫", "一寸法師"],
    ),
    (
        "雨上がりといえば？",
        ["虹", "水たまり", "カエルの合唱", "傘"],
    ),
    ("お城といえば？", ["姫路城", "大阪城", "熊本城", "松本城"]),
    (
        "野菜といえば？",
        ["トマト", "にんじん", "きゅうり", "じゃがいも"],
    ),
    ("果物といえば？", ["りんご", "バナナ", "みかん", "ぶどう"]),
    ("夜ごはんといえば？", ["味噌汁", "焼き魚", "サラダ", "納豆"]),
    (
        "デザートといえば？",
        ["プリン", "アイス", "ゼリー", "シュークリーム"],
    ),
    (
        "スポーツ観戦といえば？",
        ["応援", "ユニフォーム", "実況", "歓声"],
    ),
    ("山登りといえば？", ["頂上", "おにぎり", "リュック", "地図"]),
    ("朝の飲み物といえば？", ["コーヒー", "紅茶", "牛乳", "白湯"]),
    (
        "電車の座席といえば？",
        ["窓側", "通路側", "ドア付近", "どこでも"],
    ),
    (
        "お弁当のおかずといえば？",
        ["卵焼き", "唐揚げ", "ウインナー", "ブロッコリー"],
    ),
    ("夏の虫といえば？", ["セミ", "カブトムシ", "蚊", "ホタル"]),
    (
        "冬の服装といえば？",
        ["コート", "手袋", "マフラー", "耳あて"],
    ),
    (
        "パンの種類といえば？",
        ["食パン", "クロワッサン", "メロンパン", "あんぱん"],
    ),
    (
        "雨の日の靴といえば？",
        ["長靴", "スニーカー", "サンダル", "革靴"],
    ),
    (
        "お土産といえば？",
        ["まんじゅう", "せんべい", "チョコレート", "キーホルダー"],
    ),
    (
        "部屋の照明といえば？",
        ["明るいライト", "間接照明", "スタンドライト", "自然光"],
    ),
    (
        "休みの朝といえば？",
        ["二度寝", "早起き", "朝食作り", "散歩"],
    ),
    ("公園といえば？", ["ブランコ", "滑り台", "ベンチ", "噴水"]),
    (
        "テレビ番組といえば？",
        ["ニュース", "ドラマ", "バラエティ", "スポーツ中継"],
    ),
    (
        "仕事の休憩といえば？",
        ["コーヒー", "甘いもの", "仮眠", "雑談"],
    ),
    ("川といえば？", ["釣り", "川遊び", "バーベキュー", "水切り"]),
    ("島といえば？", ["沖縄本島", "佐渡島", "淡路島", "屋久島"]),
    ("色といえば？", ["赤", "青", "緑", "黄色"]),
    ("数字といえば？", ["7", "3", "1", "10"]),
    (
        "楽器といえば？",
        ["ピアノ", "ギター", "バイオリン", "ドラム"],
    ),
    (
        "文房具といえば？",
        ["シャープペン", "ボールペン", "消しゴム", "ノート"],
    ),
    ("動物園といえば？", ["パンダ", "ライオン", "ゾウ", "キリン"]),
    (
        "水族館といえば？",
        ["イルカショー", "大水槽", "ペンギン", "クラゲ"],
    ),
    (
        "図書館といえば？",
        ["本棚", "静けさ", "貸出カード", "閲覧席"],
    ),
    (
        "梅雨といえば？",
        ["あじさい", "てるてる坊主", "じめじめ", "洗濯物"],
    ),
    ("春といえば？", ["桜", "新生活", "花粉", "たけのこ"]),
    ("秋といえば？", ["紅葉", "月見", "読書", "食欲"]),
    ("冬の野菜といえば？", ["白菜", "大根", "ねぎ", "ほうれん草"]),
    (
        "野球といえば？",
        ["ホームラン", "ピッチャー", "甲子園", "応援歌"],
    ),
    (
        "学校の行事といえば？",
        ["文化祭", "体育祭", "修学旅行", "合唱コンクール"],
    ),
    (
        "お正月の料理といえば？",
        ["お雑煮", "伊達巻", "栗きんとん", "黒豆"],
    ),
    (
        "遊園地の乗り物といえば？",
        [
            "メリーゴーラウンド",
            "コーヒーカップ",
            "お化け屋敷",
            "ゴーカート",
        ],
    ),
    (
        "朝食のパンといえば？",
        [
            "トースト",
            "サンドイッチ",
            "ホットドッグ",
            "フレンチトースト",
        ],
    ),
    (
        "携帯電話の機能といえば？",
        ["カメラ", "地図", "目覚まし", "電卓"],
    ),
    ("飛行機といえば？", ["機内食", "窓の景色", "離陸", "免税店"]),
    (
        "ハロウィンといえば？",
        ["かぼちゃ", "仮装", "お菓子", "コウモリ"],
    ),
    (
        "バレンタインといえば？",
        ["チョコレート", "手作りチョコ", "義理チョコ", "告白"],
    ),
    ("七夕といえば？", ["短冊", "織姫と彦星", "天の川", "笹"]),
    (
        "ひな祭りといえば？",
        ["ひな人形", "ちらし寿司", "ひなあられ", "桃の花"],
    ),
    (
        "こどもの日といえば？",
        ["こいのぼり", "柏餅", "菖蒲湯", "兜"],
    ),
    (
        "母の日といえば？",
        ["カーネーション", "手紙", "肩たたき券", "プレゼント"],
    ),
    ("スポーツといえば？", ["サッカー", "野球", "テニス", "水泳"]),
    (
        "都会といえば？",
        ["高層ビル", "満員電車", "ネオン", "人混み"],
    ),
    (
        "田舎といえば？",
        ["田んぼ", "星空", "セミの声", "ご近所づきあい"],
    ),
    (
        "朝といえば？",
        ["目覚まし時計", "朝日", "新聞", "ラジオ体操"],
    ),
    ("夜といえば？", ["月", "夜景", "夜更かし", "深夜のコンビニ"]),
    (
        "音楽といえば？",
        ["コンサート", "イヤホン", "楽譜", "カラオケ"],
    ),
    (
        "買い物といえば？",
        ["セール", "エコバッグ", "ポイントカード", "ショーウィンドウ"],
    ),
    (
        "引っ越しといえば？",
        ["段ボール", "引っ越しそば", "新居の鍵", "住所変更"],
    ),
    ("卒業といえば？", ["卒業証書", "桜", "涙", "アルバム"]),
    ("父の日といえば？", ["ネクタイ", "ハンカチ", "お酒", "手紙"]),
    (
        "キャンプといえば？",
        ["テント", "焚き火", "バーベキュー", "星空"],
    ),
    (
        "映画館といえば？",
        ["ポップコーン", "予告編", "指定席", "暗闇"],
    ),
    (
        "道の駅といえば？",
        ["地元の野菜", "ソフトクリーム", "足湯", "スタンプ"],
    ),
    (
        "冬の鍋といえば？",
        ["寄せ鍋", "キムチ鍋", "しゃぶしゃぶ", "すき焼き"],
    ),
    (
        "屋台といえば？",
        ["焼きそば", "わたあめ", "チョコバナナ", "イカ焼き"],
    ),
    (
        "学校の昼休みといえば？",
        ["ドッジボール", "図書室", "おしゃべり", "昼寝"],
    ),
    (
        "スーパーといえば？",
        ["試食", "特売", "買い物かご", "ポイント"],
    ),
    ("秋の味覚といえば？", ["栗", "さつまいも", "さんま", "松茸"]),
    (
        "海水浴といえば？",
        ["浮き輪", "ビーチパラソル", "砂のお城", "クラゲ"],
    ),
];

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

fn shuffled<T: Clone>(items: &[T], rng: Rng) -> Vec<T> {
    let mut arr: Vec<T> = items.to_vec();
    let mut i = arr.len();
    while i > 1 {
        i -= 1;
        let j = (rng() * (i + 1) as f64).floor() as usize;
        arr.swap(i, j);
    }
    arr
}

fn build_deck(rng: Rng) -> Vec<Value> {
    let questions: Vec<(&str, [&str; 4])> = MAJORITY_QUESTIONS.to_vec();
    let picked = shuffled(&questions, rng);
    picked
        .iter()
        .take(MJ_TOTAL_QUESTIONS as usize)
        .map(|(topic, choices)| {
            let shuffled_choices = shuffled(choices.as_ref(), rng);
            json!({ "topic": topic, "choices": shuffled_choices })
        })
        .collect()
}

fn player_exists(state: &Value, seat: i64) -> bool {
    state["players"]
        .as_array()
        .map(|ps| ps.iter().any(|p| p["seat"].as_i64() == Some(seat)))
        .unwrap_or(false)
}

fn active_seats(state: &Value) -> Vec<i64> {
    let left: Vec<i64> = state["leftSeats"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    state["players"]
        .as_array()
        .map(|ps| {
            ps.iter()
                .filter_map(|p| p["seat"].as_i64())
                .filter(|s| !left.contains(s))
                .collect()
        })
        .unwrap_or_default()
}

fn score_of(state: &Value, seat: i64) -> i64 {
    state["scores"]
        .get(seat.to_string())
        .and_then(|v| v.as_i64())
        .unwrap_or(0)
}

/// 得点ルール: 最多得票の選択肢を選んだ人は「最多得票数 × 10点」。それ以外は 0。
fn mj_score_for(choice_votes: i64, top_votes: i64) -> i64 {
    if top_votes <= 0 {
        return 0;
    }
    if choice_votes == top_votes {
        top_votes * MJ_POINTS_PER_VOTE
    } else {
        0
    }
}

/// 現在のお題を締め切り、集計して reveal へ移す。
fn close_question(draft: &mut Value, now: i64) {
    let index = draft["index"].as_i64().unwrap_or(0);
    let Some(q) = draft["questions"].get(index as usize).cloned() else {
        return;
    };
    let choices_len = q["choices"].as_array().map(|a| a.len()).unwrap_or(0);
    let left: Vec<i64> = draft["leftSeats"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
        .unwrap_or_default();
    let answers: Vec<Value> = draft["answers"].as_array().cloned().unwrap_or_default();
    let mut tally = vec![0i64; choices_len];
    for ans in &answers {
        let seat = ans["seat"].as_i64().unwrap_or(-1);
        if left.contains(&seat) {
            continue;
        }
        let choice = ans["choice"].as_i64().unwrap_or(-1);
        if choice >= 0 && (choice as usize) < tally.len() {
            tally[choice as usize] += 1;
        }
    }
    let top_votes = tally.iter().copied().max().unwrap_or(0);
    let players: Vec<Value> = draft["players"].as_array().cloned().unwrap_or_default();
    let mut results: Vec<Value> = Vec::new();
    for p in &players {
        let seat = p["seat"].as_i64().unwrap_or(0);
        let ans = answers.iter().find(|a| a["seat"].as_i64() == Some(seat));
        let choice: Value = match ans {
            Some(a) if !left.contains(&seat) => a["choice"].clone(),
            _ => Value::Null,
        };
        let gained = match choice.as_i64() {
            Some(c) => mj_score_for(tally[c as usize], top_votes),
            None => 0,
        };
        results.push(json!({ "seat": seat, "choice": choice, "gained": gained }));
    }
    for r in &results {
        let seat = r["seat"].as_i64().unwrap_or(0);
        let gained = r["gained"].as_i64().unwrap_or(0);
        let cur = score_of(draft, seat);
        draft["scores"][seat.to_string()] = json!(cur + gained);
    }
    draft["history"].as_array_mut().unwrap().push(json!({
        "questionIndex": index,
        "tally": tally,
        "topVotes": top_votes,
        "results": results,
    }));
    draft["answers"] = json!([]);
    draft["phase"] = json!("reveal");
    draft["questionEndsAt"] = Value::Null;
    draft["revealEndsAt"] = json!(now + MJ_REVEAL_MS);
}

/// reveal を終えて次のお題へ進む。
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
    draft["questionEndsAt"] = json!(now + MJ_TIME_LIMIT_MS);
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
    let answers: Vec<i64> = draft["answers"]
        .as_array()
        .map(|a| a.iter().filter_map(|v| v["seat"].as_i64()).collect())
        .unwrap_or_default();
    if active.iter().all(|s| answers.contains(s)) {
        close_question(draft, now);
    }
}

impl OnlineGame for Majority {
    fn id(&self) -> &'static str {
        "majority"
    }
    fn title(&self) -> &'static str {
        "多数決ゲーム"
    }
    fn min_players(&self) -> usize {
        2
    }
    fn max_players(&self) -> usize {
        8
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
        if players.len() < 2 || players.len() > 8 {
            return Err("多数決ゲームは2〜8人で遊ぶゲームです".to_string());
        }
        let mut sorted: Vec<SeatInfo> = players.to_vec();
        sorted.sort_by_key(|p| p.seat);
        let mut scores = Map::new();
        for p in &sorted {
            scores.insert(p.seat.to_string(), json!(0));
        }
        Ok(json!({
            "players": serde_json::to_value(&sorted).unwrap(),
            "leftSeats": [],
            "questions": build_deck(rng),
            "index": 0,
            "phase": "question",
            "questionEndsAt": now_ms() + MJ_TIME_LIMIT_MS,
            "revealEndsAt": null,
            "answers": [],
            "scores": scores,
            "history": [],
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
        if !player_exists(state, seat) {
            return Err("プレイヤーが存在しません".to_string());
        }
        let phase = state["phase"].as_str().unwrap_or("");
        if phase == "finished" {
            return Err("ゲームは終了しています".to_string());
        }
        if phase != "question" {
            return Err("今は回答できません".to_string());
        }
        let left: Vec<i64> = state["leftSeats"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();
        if left.contains(&seat) {
            return Err("退出したプレイヤーは回答できません".to_string());
        }
        let Some(choice) = action["choice"].as_i64() else {
            return Err("回答が不正です".to_string());
        };
        let index = state["index"].as_i64().unwrap_or(0);
        let choices_len = state["questions"]
            .get(index as usize)
            .and_then(|q| q["choices"].as_array())
            .map(|a| a.len() as i64);
        match choices_len {
            Some(len) if choice >= 0 && choice < len => {}
            _ => return Err("回答が不正です".to_string()),
        }
        let already = state["answers"]
            .as_array()
            .map(|a| a.iter().any(|v| v["seat"].as_i64() == Some(seat)))
            .unwrap_or(false);
        if already {
            return Err("すでに回答しています".to_string());
        }
        let now = now_ms();
        if let Some(ends) = state["questionEndsAt"].as_i64() {
            if now > ends {
                return Err("制限時間を過ぎています".to_string());
            }
        }
        let mut draft = state.clone();
        draft["answers"]
            .as_array_mut()
            .unwrap()
            .push(json!({ "seat": seat, "choice": choice }));
        close_if_all_answered(&mut draft, now);
        Ok(draft)
    }

    fn view_for(&self, state: &Value, seat: i64) -> Value {
        let phase = state["phase"].as_str().unwrap_or("");
        let finished = phase == "finished";
        let revealing = phase == "reveal" || finished;
        let questions: Vec<Value> = state["questions"].as_array().cloned().unwrap_or_default();
        let total = questions.len() as i64;
        let index = state["index"].as_i64().unwrap_or(0);
        let history: Vec<Value> = state["history"].as_array().cloned().unwrap_or_default();
        let last_history = history.last().cloned();
        let reveal_for_current = revealing
            && last_history.as_ref().map(|h| {
                h["questionIndex"].as_i64() == Some(if finished { total - 1 } else { index })
            }) == Some(true);
        let left: Vec<i64> = state["leftSeats"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();
        let answers: Vec<Value> = state["answers"].as_array().cloned().unwrap_or_default();

        let mut view_players: Vec<Value> = Vec::new();
        if let Some(players) = state["players"].as_array() {
            for p in players {
                let pseat = p["seat"].as_i64().unwrap_or(0);
                let answered_now = answers.iter().any(|a| a["seat"].as_i64() == Some(pseat));
                let answered_reveal = if revealing {
                    match &last_history {
                        Some(h) => h["results"]
                            .as_array()
                            .map(|rs| {
                                rs.iter().any(|r| {
                                    r["seat"].as_i64() == Some(pseat) && !r["choice"].is_null()
                                })
                            })
                            .unwrap_or(false),
                        None => false,
                    }
                } else {
                    false
                };
                let mut entry = json!({
                    "seat": pseat,
                    "name": p["name"],
                    "score": score_of(state, pseat),
                    "left": left.contains(&pseat),
                    "answered": answered_now || answered_reveal,
                });
                if reveal_for_current {
                    if let Some(h) = &last_history {
                        if let Some(rs) = h["results"].as_array() {
                            if let Some(r) = rs.iter().find(|r| r["seat"].as_i64() == Some(pseat)) {
                                entry["choice"] = r["choice"].clone();
                                entry["gained"] = r["gained"].clone();
                            }
                        }
                    }
                }
                view_players.push(entry);
            }
        }

        let question: Value = if finished {
            Value::Null
        } else {
            match questions.get(index as usize) {
                Some(q) => json!({ "topic": q["topic"], "choices": q["choices"] }),
                None => Value::Null,
            }
        };
        let my_answer = answers.iter().find(|a| a["seat"].as_i64() == Some(seat));
        let mut your_choice: Value = match my_answer {
            Some(a) => a["choice"].clone(),
            None => Value::Null,
        };
        if your_choice.is_null() && reveal_for_current {
            if let Some(h) = &last_history {
                if let Some(rs) = h["results"].as_array() {
                    if let Some(r) = rs.iter().find(|r| r["seat"].as_i64() == Some(seat)) {
                        your_choice = r["choice"].clone();
                    }
                }
            }
        }
        let my_answered = view_players
            .iter()
            .find(|p| p["seat"].as_i64() == Some(seat))
            .and_then(|p| p["answered"].as_bool())
            .unwrap_or(false);

        let standings: Value = if finished {
            let mut sorted: Vec<Value> = state["players"].as_array().cloned().unwrap_or_default();
            sorted.sort_by(|a, b| {
                score_of(state, b["seat"].as_i64().unwrap_or(0))
                    .cmp(&score_of(state, a["seat"].as_i64().unwrap_or(0)))
            });
            let list: Vec<Value> = sorted
                .iter()
                .map(|p| {
                    let pseat = p["seat"].as_i64().unwrap_or(0);
                    let score = score_of(state, pseat);
                    let rank = 1 + sorted
                        .iter()
                        .filter(|o| score_of(state, o["seat"].as_i64().unwrap_or(0)) > score)
                        .count() as i64;
                    json!({ "seat": pseat, "score": score, "rank": rank })
                })
                .collect();
            json!(list)
        } else {
            Value::Null
        };

        json!({
            "phase": phase,
            "index": index.min(total - 1),
            "totalQuestions": total,
            "questionEndsAt": state["questionEndsAt"],
            "revealEndsAt": state["revealEndsAt"],
            "question": question,
            "tally": if reveal_for_current { last_history.as_ref().map(|h| h["tally"].clone()).unwrap_or(Value::Null) } else { Value::Null },
            "topVotes": if reveal_for_current { last_history.as_ref().map(|h| h["topVotes"].clone()).unwrap_or(Value::Null) } else { Value::Null },
            "you": {
                "seat": seat,
                "answered": my_answered,
                "yourChoice": your_choice,
                "left": left.contains(&seat),
            },
            "players": view_players,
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
        if !player_exists(state, seat) {
            return Some(Err("プレイヤーが存在しません".to_string()));
        }
        let left: Vec<i64> = state["leftSeats"]
            .as_array()
            .map(|a| a.iter().filter_map(|v| v.as_i64()).collect())
            .unwrap_or_default();
        if state["phase"].as_str() == Some("finished") || left.contains(&seat) {
            return Some(Ok(state.clone()));
        }
        let mut draft = state.clone();
        draft["leftSeats"].as_array_mut().unwrap().push(json!(seat));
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
        let phase = state["phase"].as_str().unwrap_or("");
        if phase == "question" {
            if let Some(ends) = state["questionEndsAt"].as_i64() {
                if now >= ends {
                    let mut draft = state.clone();
                    close_question(&mut draft, now);
                    return Some(draft);
                }
            }
        }
        if phase == "reveal" {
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
    fn initial_state_and_deck() {
        let mut rng = zero_rng();
        let state = MAJORITY
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("question"));
        assert_eq!(state["index"], json!(0));
        assert_eq!(state["questions"].as_array().unwrap().len(), 8);
        assert!(state["questionEndsAt"].as_i64().unwrap() > 0);
        let view = MAJORITY.view_for(&state, 0);
        assert_eq!(view["totalQuestions"], json!(8));
        assert!(view["question"]["topic"].is_string());
        assert_eq!(view["tally"], Value::Null);
        assert_eq!(view["standings"], Value::Null);
    }

    #[test]
    fn player_count_error() {
        let mut rng = zero_rng();
        assert_eq!(
            MAJORITY
                .create_state(&players(1), &Value::Null, &mut rng)
                .unwrap_err(),
            "多数決ゲームは2〜8人で遊ぶゲームです"
        );
    }

    #[test]
    fn all_answer_closes_and_scores_majority() {
        let mut rng = zero_rng();
        let mut state = MAJORITY
            .create_state(&players(3), &Value::Null, &mut rng)
            .unwrap();
        // 締切を未来へずらして時間切れを防ぐ。
        state["questionEndsAt"] = json!(now_ms() + 60000);
        state = MAJORITY
            .apply_action(&state, 0, &json!({"type": "answer", "choice": 1}), &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("question"));
        state = MAJORITY
            .apply_action(&state, 1, &json!({"type": "answer", "choice": 1}), &mut rng)
            .unwrap();
        state = MAJORITY
            .apply_action(&state, 2, &json!({"type": "answer", "choice": 0}), &mut rng)
            .unwrap();
        assert_eq!(state["phase"], json!("reveal"));
        // 最多は choice=1 の2票 → 20点。
        assert_eq!(score_of(&state, 0), 20);
        assert_eq!(score_of(&state, 1), 20);
        assert_eq!(score_of(&state, 2), 0);
        let view = MAJORITY.view_for(&state, 0);
        assert_eq!(view["tally"], json!([1, 2, 0, 0]));
        assert_eq!(view["topVotes"], json!(2));
        assert_eq!(view["players"][0]["gained"], json!(20));
    }

    #[test]
    fn errors_match_original() {
        let mut rng = zero_rng();
        let mut state = MAJORITY
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        state["questionEndsAt"] = json!(now_ms() + 60000);
        assert_eq!(
            MAJORITY
                .apply_action(&state, 0, &json!({"type": "answer", "choice": 9}), &mut rng)
                .unwrap_err(),
            "回答が不正です"
        );
        let state = MAJORITY
            .apply_action(&state, 0, &json!({"type": "answer", "choice": 0}), &mut rng)
            .unwrap();
        assert_eq!(
            MAJORITY
                .apply_action(&state, 0, &json!({"type": "answer", "choice": 0}), &mut rng)
                .unwrap_err(),
            "すでに回答しています"
        );
        assert_eq!(
            MAJORITY
                .apply_action(&state, 9, &json!({"type": "answer", "choice": 0}), &mut rng)
                .unwrap_err(),
            "プレイヤーが存在しません"
        );
    }

    #[test]
    fn tick_closes_question_and_reveal_advances() {
        let mut rng = zero_rng();
        let state = MAJORITY
            .create_state(&players(2), &Value::Null, &mut rng)
            .unwrap();
        let ends = state["questionEndsAt"].as_i64().unwrap();
        assert!(MAJORITY.tick(&state, ends - 1).is_none());
        let revealed = MAJORITY.tick(&state, ends).unwrap();
        assert_eq!(revealed["phase"], json!("reveal"));
        let rends = revealed["revealEndsAt"].as_i64().unwrap();
        let next = MAJORITY.tick(&revealed, rends).unwrap();
        assert_eq!(next["phase"], json!("question"));
        assert_eq!(next["index"], json!(1));
    }

    #[test]
    fn parse_action_bounds() {
        assert_eq!(
            MAJORITY.parse_action(&json!({"type": "answer", "choice": 3})),
            Some(json!({"type": "answer", "choice": 3}))
        );
        assert_eq!(
            MAJORITY.parse_action(&json!({"type": "answer", "choice": 4})),
            None
        );
        assert_eq!(MAJORITY.parse_action(&json!({"type": "x"})), None);
    }
}
