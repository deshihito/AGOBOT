//! 究極の二択の問題バンクと集計ロジック。元: core/game/twochoice/twochoice.py

use rand::seq::SliceRandom;
use rand::Rng;
use std::collections::HashMap;

pub const QUESTIONS_PER_SESSION: usize = 5;

pub const QUESTIONS: &[(&str, &str)] = &[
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

/// セッション用にお題をランダムに count 件（重複なし）選ぶ。
pub fn pick_questions<R: Rng>(rng: &mut R, count: usize) -> Vec<(&'static str, &'static str)> {
    let n = count.min(QUESTIONS.len());
    QUESTIONS.choose_multiple(rng, n).cloned().collect()
}

/// {user_id: 'A'|'B'} から (Aの数, Bの数) を返す。
pub fn tally(votes: &HashMap<u64, char>) -> (usize, usize) {
    let a = votes.values().filter(|&&v| v == 'A').count();
    (a, votes.len() - a)
}

/// 少数派の側 ('A'|'B')。同数なら None。
pub fn minority_side(votes: &HashMap<u64, char>) -> Option<char> {
    let (a, b) = tally(votes);
    if a == b {
        None
    } else if a < b {
        Some('A')
    } else {
        Some('B')
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rand::rngs::StdRng;
    use rand::SeedableRng;

    #[test]
    fn bank_size() {
        assert_eq!(QUESTIONS.len(), 35);
    }

    #[test]
    fn pick_no_duplicates() {
        let mut rng = StdRng::seed_from_u64(7);
        let picked = pick_questions(&mut rng, QUESTIONS_PER_SESSION);
        assert_eq!(picked.len(), 5);
        let mut sorted = picked.clone();
        sorted.sort();
        sorted.dedup();
        assert_eq!(sorted.len(), 5);
    }

    #[test]
    fn tally_and_minority() {
        let mut votes = HashMap::new();
        votes.insert(1, 'A');
        votes.insert(2, 'A');
        votes.insert(3, 'B');
        assert_eq!(tally(&votes), (2, 1));
        assert_eq!(minority_side(&votes), Some('B'));
        votes.insert(4, 'B');
        assert_eq!(minority_side(&votes), None);
    }
}
