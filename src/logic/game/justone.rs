//! 「ひとことヒント」（Just One 系の協力ワードゲーム）の純ロジックとお題バンク。元: core/game/justone/justone.py
//!
//! ルール（AGO版）:
//! - 回答者1人以外がお題を見て、1単語だけのヒントを出す。
//! - 完全に一致したヒント（正規化後に同値）は回答者に見せる前に消える。
//! - 残ったヒントだけで回答者が当てれば成功。ラウンド数ぶん繰り返し成功数を競う。
//!
//! お題・ヒントのデータは全て自作バンク（商業作品のお題は使わない）。

pub const WORDS: &[&str] = &[
    "りんご",
    "バナナ",
    "みかん",
    "ぶどう",
    "もも",
    "すいか",
    "メロン",
    "いちご",
    "レモン",
    "さくらんぼ",
    "ねこ",
    "いぬ",
    "うさぎ",
    "パンダ",
    "ペンギン",
    "ライオン",
    "ぞう",
    "きりん",
    "さる",
    "くま",
    "とり",
    "さかな",
    "かめ",
    "へび",
    "かえる",
    "ちょう",
    "とんぼ",
    "あり",
    "はち",
    "くも",
    "がっこう",
    "びょういん",
    "えき",
    "くうこう",
    "としょかん",
    "こうえん",
    "うみ",
    "やま",
    "かわ",
    "もり",
    "たいよう",
    "つき",
    "ほし",
    "ゆき",
    "あめ",
    "そら",
    "かぜ",
    "なみ",
    "ひかり",
    "かげ",
    "ピアノ",
    "ギター",
    "たいこ",
    "フルート",
    "バイオリン",
    "トランペット",
    "ハーモニカ",
    "タンバリン",
    "カスタネット",
    "木琴",
    "サッカー",
    "野球",
    "テニス",
    "水泳",
    "スキー",
    "ボクシング",
    "柔道",
    "剣道",
    "マラソン",
    "卓球",
    "カレー",
    "ラーメン",
    "すし",
    "ピザ",
    "ハンバーガー",
    "パンケーキ",
    "プリン",
    "アイス",
    "チョコ",
    "クッキー",
    "コーヒー",
    "お茶",
    "ジュース",
    "ミルク",
    "ワイン",
    "ビール",
    "水",
    "ソーダ",
    "スープ",
    "みそ汁",
    "傘",
    "時計",
    "眼鏡",
    "帽子",
    "靴",
    "鞄",
    "鍵",
    "本",
    "鉛筆",
    "消しゴム",
    "車",
    "電車",
    "飛行機",
    "船",
    "自転車",
    "バス",
    "バイク",
    "ロケット",
    "気球",
    "ヘリコプター",
    "春",
    "夏",
    "秋",
    "冬",
    "朝",
    "夜",
    "夢",
    "歌",
    "映画",
    "写真",
    "医者",
    "先生",
    "警察",
    "消防士",
    "料理人",
    "歌手",
    "画家",
    "農家",
    "漁師",
    "大工",
    "東京",
    "大阪",
    "京都",
    "北海道",
    "沖縄",
    "富士山",
    "桜",
    "紅葉",
    "雪だるま",
    "花火",
    "誕生日",
    "結婚",
    "卒業",
    "旅行",
    "祭り",
    "運動会",
    "試験",
    "仕事",
    "休日",
    "約束",
    "笑顔",
    "涙",
    "怒り",
    "驚き",
    "眠気",
    "空腹",
    "勇気",
    "優しさ",
    "秘密",
    "宝物",
];

pub const ROUNDS_DEFAULT: usize = 5;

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

/// {user_id: ヒント}（提出順）から、重複したヒントを消した残りと消えたヒント一覧を返す。
///
/// 重複判定は normalize 後の完全一致のみ（同義語は消えない）。
/// 戻り値: (残った (user_id, ヒント), 消えたヒント（重複グループごとに先頭の人の表記）)
pub fn eliminate_duplicates(hints: &[(u64, String)]) -> (Vec<(u64, String)>, Vec<String>) {
    // 正規化キー -> 提出者リスト（初出順）
    let mut groups: Vec<(String, Vec<u64>)> = Vec::new();
    for (uid, hint) in hints {
        let key = normalize(hint);
        match groups.iter_mut().find(|(k, _)| *k == key) {
            Some((_, uids)) => uids.push(*uid),
            None => groups.push((key, vec![*uid])),
        }
    }
    let kept: Vec<(u64, String)> = hints
        .iter()
        .filter(|(_, hint)| {
            let key = normalize(hint);
            groups
                .iter()
                .find(|(k, _)| *k == key)
                .map(|(_, uids)| uids.len() == 1)
                .unwrap_or(false)
        })
        .cloned()
        .collect();
    let removed: Vec<String> = groups
        .iter()
        .filter(|(_, uids)| uids.len() > 1)
        .map(|(_, uids)| {
            hints
                .iter()
                .find(|(uid, _)| *uid == uids[0])
                .expect("group member exists")
                .1
                .clone()
        })
        .collect();
    (kept, removed)
}

/// 1セッション（複数ラウンド）の進行状態。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JustOneSession {
    pub players: Vec<u64>,
    pub words: Vec<String>,
    pub round_index: i64,
    pub successes: u32,
    /// 提出されたヒント（提出順。Python版の dict 順序に相当）
    pub hints: Vec<(u64, String)>,
    pub guess: Option<String>,
}

impl JustOneSession {
    pub fn new(players: &[u64], words: Vec<String>) -> Result<Self, String> {
        if players.len() < 3 {
            return Err("3人以上必要です".to_string());
        }
        Ok(Self {
            players: players.to_vec(),
            words,
            round_index: -1,
            successes: 0,
            hints: Vec::new(),
            guess: None,
        })
    }

    /// 回答者。ラウンド開始前は None
    /// （Python版は負インデックスで末尾の人を返す事故があり得るが、ここでは None にする）。
    pub fn guesser(&self) -> Option<u64> {
        if self.round_index < 0 {
            return None;
        }
        Some(self.players[self.round_index as usize % self.players.len()])
    }

    /// 現在のお題。ラウンド開始前・範囲外は None（Python版との差分は guesser と同じ）。
    pub fn word(&self) -> Option<&str> {
        if self.round_index < 0 {
            return None;
        }
        self.words
            .get(self.round_index as usize)
            .map(|s| s.as_str())
    }

    pub fn finished(&self) -> bool {
        self.round_index >= self.words.len() as i64
    }

    /// 次のラウンドへ。お題を返す。終了したら None。
    pub fn next_round(&mut self) -> Option<String> {
        self.round_index += 1;
        self.hints.clear();
        self.guess = None;
        if self.finished() {
            return None;
        }
        self.word().map(|s| s.to_string())
    }

    pub fn submit_hint(&mut self, user_id: u64, hint: &str) -> bool {
        if self.finished() || self.guesser() == Some(user_id) || !self.players.contains(&user_id) {
            return false;
        }
        let hint = hint.trim();
        if hint.is_empty() || self.hints.iter().any(|(uid, _)| *uid == user_id) {
            return false;
        }
        // ヒントは1単語だけ（空白を含むものは受け付けない）
        if hint.chars().any(|c| c.is_whitespace()) {
            return false;
        }
        self.hints.push((user_id, hint.to_string()));
        true
    }

    pub fn all_hints_in(&self) -> bool {
        self.hints.len() >= self.players.len() - 1
    }

    pub fn kept_hints(&self) -> (Vec<(u64, String)>, Vec<String>) {
        eliminate_duplicates(&self.hints)
    }

    /// 回答者の回答を判定し、成功なら successes を増やす。
    pub fn answer(&mut self, text: &str) -> bool {
        self.guess = Some(text.to_string());
        let ok = match self.word() {
            Some(w) => normalize(text) == normalize(w),
            None => false,
        };
        if ok {
            self.successes += 1;
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words() -> Vec<String> {
        vec!["りんご".to_string(), "ねこ".to_string()]
    }

    #[test]
    fn bank_size_and_constants() {
        assert_eq!(WORDS.len(), 160);
        assert_eq!(WORDS[0], "りんご");
        assert_eq!(WORDS[10], "ねこ");
        assert_eq!(WORDS[159], "宝物");
        assert_eq!(ROUNDS_DEFAULT, 5);
    }

    #[test]
    fn normalize_cases() {
        assert_eq!(normalize(" Ｒｉｎｇｏ "), "ringo");
        assert_eq!(normalize("ﾘﾝｺﾞ"), "リンゴ");
        assert_eq!(normalize("りん ご"), "りんご");
    }

    #[test]
    fn new_requires_three_players() {
        assert_eq!(
            JustOneSession::new(&[1, 2], words()).unwrap_err(),
            "3人以上必要です"
        );
    }

    #[test]
    fn eliminate_duplicates_cases() {
        let hints = vec![
            (1, "赤い".to_string()),
            (2, "甘い".to_string()),
            (3, "赤い".to_string()),
            (4, "果物".to_string()),
        ];
        let (kept, removed) = eliminate_duplicates(&hints);
        assert_eq!(kept, vec![(2, "甘い".to_string()), (4, "果物".to_string())]);
        assert_eq!(removed, vec!["赤い".to_string()]);

        // 正規化後に一致するものも重複扱い
        let hints = vec![
            (1, "Ａ".to_string()),
            (2, "a".to_string()),
            (3, "b".to_string()),
        ];
        let (kept, removed) = eliminate_duplicates(&hints);
        assert_eq!(kept, vec![(3, "b".to_string())]);
        assert_eq!(removed, vec!["Ａ".to_string()]);

        // 重複なし
        let hints = vec![(1, "x".to_string()), (2, "y".to_string())];
        let (kept, removed) = eliminate_duplicates(&hints);
        assert_eq!(kept.len(), 2);
        assert!(removed.is_empty());
    }

    #[test]
    fn session_flow() {
        let mut s = JustOneSession::new(&[1, 2, 3], words()).unwrap();
        assert_eq!(s.guesser(), None);
        assert_eq!(s.next_round(), Some("りんご".to_string()));
        assert_eq!(s.guesser(), Some(1));
        // 回答者はヒントを出せない
        assert!(!s.submit_hint(1, "赤い"));
        // 非参加者も不可
        assert!(!s.submit_hint(9, "赤い"));
        // 空白を含むヒントは不可
        assert!(!s.submit_hint(2, "赤い 果物"));
        assert!(s.submit_hint(2, "赤い"));
        // 二重提出不可
        assert!(!s.submit_hint(2, "甘い"));
        assert!(!s.all_hints_in());
        assert!(s.submit_hint(3, "甘い"));
        assert!(s.all_hints_in());
        // 正解（正規化込み）
        assert!(s.answer("りんご"));
        assert_eq!(s.successes, 1);
        assert_eq!(s.guess.as_deref(), Some("りんご"));
        // 2ラウンド目: 回答者は交代
        assert_eq!(s.next_round(), Some("ねこ".to_string()));
        assert_eq!(s.guesser(), Some(2));
        assert!(!s.answer("いぬ"));
        assert_eq!(s.successes, 1);
        // 終了
        assert_eq!(s.next_round(), None);
        assert!(s.finished());
        assert!(!s.submit_hint(1, "x"));
    }
}
