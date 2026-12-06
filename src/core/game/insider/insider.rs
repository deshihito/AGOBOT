//! 「潜入者」（Insider 系の正体隠匿・質問推理ゲーム）の純ロジックとお題バンク。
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

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/insider/insider.py:14:0)

// UNIMPLEMENTED: import unicodedata (/home/hatch/workspace/BOT-xlate-src/core/game/insider/insider.py:15:0)

const TOPICS: &[&str] = &[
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

const QUESTION_LIMIT: i64 = 40;

fn normalize(text: String) -> String {
    unicodedata::normalize("NFKC", (text || "".to_string()))
        .replace(" ", "")
        .replace("　", "")
        .strip()
        .lower()
}

// UNIMPLEMENTED: class InsiderGame: field `players` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/insider/insider.py:38:0)

fn main() {}
