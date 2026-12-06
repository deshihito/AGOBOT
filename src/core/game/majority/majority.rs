//! マジョリティ連想ゲームのお題バンクと集計ロジック（Discord 非依存）。
//!
//! お題に対して全員が答えを出し、同じ答えを書いた人数が多いほど得点。
//! 表記ゆれの吸収は v1 では「前後の空白を取り、英字を小文字にそろえる」
//! まで（曖昧なマッチはしない）。得点は同じ答えの人数（自分を含む）で、
//! 1人だけの答えは 0 点。

// UNIMPLEMENTED: import unicodedata (/home/hatch/workspace/BOT-xlate-src/core/game/majority/majority.py:9:0)

const TOPICS: &[&str] = &[
    "赤い食べ物といえば？",
    "コンビニで買う飲み物といえば？",
    "動物園で一番人気の動物といえば？",
    "冬に食べたい鍋の具材といえば？",
    "学校の教科といえば？",
    "丸いものといえば？",
    "日本の都道府県といえば？",
    "誕生日ケーキに乗っているものといえば？",
    "雨の日に必要なものといえば？",
    "楽器といえば？",
    "スポーツといえば？",
    "黄色い果物といえば？",
    "朝ごはんの定番といえば？",
    "海の生き物といえば？",
    "四季の中で一番人気の季節は？",
    "カレーの辛さの好みは？",
    "文房具といえば？",
    "乗り物といえば？",
    "花といえば？",
    "甘いお菓子といえば？",
    "休みの日にすることといえば？",
    "色といえば？",
    "犬の名前で多そうなのは？",
    "魔法で使ってみたい能力といえば？",
    "寿司のネタといえば？",
];

fn normalize_answer(text: String) -> String {
    "表記ゆれの正規化（NFKC＋前後空白除去＋小文字化）。";
    unicodedata::normalize("NFKC", (text.to_string()))
        .strip()
        .lower()
}

// UNIMPLEMENTED: class MajoritySession: field `topics` has no usable type annotation (from the __init__ parameter) (/home/hatch/workspace/BOT-xlate-src/core/game/majority/majority.py:45:0)

fn main() {}
