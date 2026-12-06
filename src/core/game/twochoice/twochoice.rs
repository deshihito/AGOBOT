//! 究極の二択の問題バンクと集計ロジック。
//!
//! 勝敗のない投票ゲーム。お題は同梱バンクのみ（ユーザー投稿はモデレーション
//! 前提のため v1 では無し）。1 セッション 5 題、参加者の少数派回数などを
//! core/game/hub/game_records.py の twochoice 区分に残す。

// UNIMPLEMENTED: import __future__ (/home/hatch/workspace/BOT-xlate-src/core/game/twochoice/twochoice.py:8:0)

// UNIMPLEMENTED: import random (/home/hatch/workspace/BOT-xlate-src/core/game/twochoice/twochoice.py:10:0)

const QUESTIONS_PER_SESSION: i64 = 5;

const QUESTIONS: &[(&str, &str)] = &[
    ("一生ゲームし放題", "一生美味しいもの食べ放題"),
    ("空を飛べる", "透明人間になれる"),
    ("過去に戻れる", "未来に行ける"),
    ("海辺の家に住む", "山の家に住む"),
    ("ずっと夏", "ずっと冬"),
    ("犬派", "猫派"),
    ("きのこの山", "たけのこの里"),
    ("ごはん派", "パン派"),
    ("インドア派", "アウトドア派"),
    ("早起きが得意", "夜更かしが得意"),
    ("買い物は実店舗", "買い物はネット"),
    ("旅行は計画を立てる", "旅行は行き当たりばったり"),
    ("映画は映画館で見る", "映画は家で見る"),
    ("お金持ちだけど忙しい", "暇だけどお金は普通"),
    ("一生カレー味のごはん", "一生ごはん味のカレー"),
    ("スマホなしで1週間", "ネットなしで1週間"),
    ("幽霊が見える", "人の心が読める"),
    ("暑い日にエアコンの部屋", "寒い日にこたつ"),
    ("ラーメンは細麺", "ラーメンは太麺"),
    ("うどん派", "そば派"),
    ("目覚まし時計で起きる", "自然に目が覚めるまで寝る"),
    ("一人旅", "みんなで旅行"),
    ("新品を買う", "中古で安く買う"),
    ("歌うのが好き", "聴くのが好き"),
    ("雨の日は家でゆっくり", "雨の日こそ外に出る"),
    ("一生同じ服", "一生同じ食事"),
    ("時間を止められる", "時間を早送りできる"),
    ("動物と話せる", "全ての言語が話せる"),
    ("甘いものし放題", "しょっぱいものし放題"),
    ("窓側の席", "通路側の席"),
    ("朝ごはんは和食", "朝ごはんは洋食"),
    ("財布は長財布", "財布は二つ折り"),
    ("寝る前に本を読む", "寝る前にスマホを見る"),
    ("山でキャンプ", "海でキャンプ"),
    ("冬はこたつでみかん", "冬は暖炉でホットミルク"),
];

// UNIMPLEMENTED: function pick_questions: parameter `rng` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/twochoice/twochoice.py:54:0)

// UNIMPLEMENTED: function tally: parameter `votes` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/twochoice/twochoice.py:58:0)

// UNIMPLEMENTED: function minority_side: parameter `votes` has no usable type annotation (type inference is out of scope in v1) (/home/hatch/workspace/BOT-xlate-src/core/game/twochoice/twochoice.py:64:0)

fn main() {}
