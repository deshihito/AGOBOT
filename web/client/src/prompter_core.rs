//! One Prompter のルールベース中核ロジック（原本:
//! web/lib/one-prompter/one-prompter.ts）と、LLM 応答の検証・補助文
//! （one-prompter-llm.ts のクライアント側で使う部分）、保存整形
//! （one-prompter-download.ts）。サーバー側 weblib/one_prompter.rs と
//! 同じ規則だが、クライアントクレートは独立のためこちらにも持つ。

use serde_json::Value;

pub const MAX_ROUGH_LENGTH: usize = 500;
pub const DEFAULT_QUESTION_COUNT: usize = 5;
pub const MAX_ANSWER_CHARS: usize = 200;
pub const MAX_REVISE_INSTRUCTION_CHARS: usize = 200;
pub const DEFAULT_PROMPT_LANG: &str = "hybrid";
pub const QUESTION_COUNT_OPTIONS: [usize; 3] = [3, 5, 8];

/// 「どちらも」の回答文（原本 bothAnswerText）。
pub fn both_answer_text(a: &str, b: &str) -> String {
    format!("どちらも（「{a}」と「{b}」の両方）")
}

/// 「検討中」の回答文（原本 pendingAnswerText）。
pub fn pending_answer_text(a: &str, b: &str) -> String {
    format!("検討中（「{a}」と「{b}」で迷っている）")
}

/// 「保留」の回答文（原本 DEFERRED_ANSWER_TEXT）。
pub const DEFERRED_ANSWER_TEXT: &str = "保留（今は決めない）";

// ------------------------------------------------------------
// カテゴリ判定と質問生成（ルールベース）
// ------------------------------------------------------------

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinaryOption {
    pub label: &'static str,
    pub instruction: &'static str,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BinaryQuestion {
    pub slot: &'static str,
    pub question: &'static str,
    pub options: [BinaryOption; 2],
}

const fn opt(label: &'static str, instruction: &'static str) -> BinaryOption {
    BinaryOption { label, instruction }
}

const fn que(
    slot: &'static str,
    question: &'static str,
    a: BinaryOption,
    b: BinaryOption,
) -> BinaryQuestion {
    BinaryQuestion {
        slot,
        question,
        options: [a, b],
    }
}

const CATEGORY_KEYWORDS: [(&str, &[&str]); 7] = [
    (
        "sns",
        &[
            "インスタ",
            "instagram",
            "sns",
            "ツイート",
            "ポスト",
            "投稿",
            "tiktok",
            "youtube",
            "動画の台本",
            "ショート動画",
        ],
    ),
    (
        "job",
        &[
            "転職",
            "就活",
            "自己pr",
            "志望動機",
            "面接",
            "履歴書",
            "職務経歴",
            "エントリーシート",
        ],
    ),
    (
        "code",
        &[
            "コード",
            "プログラム",
            "アプリ",
            "サイトを作",
            "webサイト",
            "エラー",
            "バグ",
            "関数",
            "python",
            "javascript",
            "typescript",
            "sql",
            "実装",
        ],
    ),
    (
        "image",
        &[
            "画像",
            "イラスト",
            "写真",
            "アイコン",
            "ロゴ",
            "バナー",
            "壁紙",
            "絵を描",
            "サムネイル",
        ],
    ),
    (
        "business",
        &[
            "メール",
            "ビジネス",
            "提案",
            "報告書",
            "企画書",
            "謝罪",
            "お詫び",
            "依頼文",
            "議事録",
            "プレゼン",
        ],
    ),
    (
        "study",
        &[
            "説明",
            "教えて",
            "とは",
            "仕組み",
            "勉強",
            "学習",
            "要約",
            "まとめ",
            "解説",
        ],
    ),
    (
        "blog",
        &[
            "ブログ",
            "記事",
            "文章",
            "コラム",
            "note",
            "執筆",
            "原稿",
            "文章を書",
        ],
    ),
];

/// 原本 categorizeInput（キーワード一致数が最大のカテゴリ、同点は先勝ち）。
pub fn categorize_input(input: &str) -> &'static str {
    let text = input.to_lowercase();
    let mut best = "generic";
    let mut best_score = 0usize;
    for (category, keywords) in CATEGORY_KEYWORDS {
        let score = keywords.iter().filter(|kw| text.contains(*kw)).count();
        if score > best_score {
            best = category;
            best_score = score;
        }
    }
    best
}

const UNIVERSAL_QUESTIONS: [BinaryQuestion; 5] = [
que("purpose", "欲しいのはどっち？",
opt("完成形そのもの", "成果物としてそのまま使える完成形を出力すること。中間の説明や過程は不要。"),
opt("アイデア・選択肢", "完成形ではなく、方向性の違う案を複数出し、それぞれの違いが分かるようにすること。")),
que("audience", "誰が読む・見る？",
opt("自分用メモ", "読み手は依頼者本人。前提知識の説明は省き、実用性だけを優先すること。"),
opt("他人に見せる", "読み手は第三者。初めて読む人にも伝わるよう、前提を補って書くこと。")),
que("format", "出力の形は？",
opt("文章で流れる形", "出力は自然な文章で。見出しや箇条書きは最小限にすること。"),
opt("箇条書きで整理", "出力は項目ごとの箇条書きで整理し、一目で比較・選択できる形にすること。")),
que("tone", "トーンは？",
opt("丁寧・きちんと", "丁寧で落ち着いた文体にすること。砕けた表現や絵文字は使わない。"),
opt("フランク・親しみやすく", "親しみやすい口調にすること。堅い言い回しは避け、話し言葉に寄せる。")),
que("length", "分量は？",
opt("短く締める", "分量は短く。要点だけに絞り、冗長な前置きや繰り返しを入れないこと。"),
opt("しっかり詳しく", "分量は十分に取り、具体例や理由まで含めて詳しく書くこと。ただし水増しの一般論は入れない。")),
];

fn category_questions(category: &str) -> &'static [BinaryQuestion] {
    match category {
        "sns" => &SNS_QUESTIONS,
        "blog" => &BLOG_QUESTIONS,
        "job" => &JOB_QUESTIONS,
        "business" => &BUSINESS_QUESTIONS,
        "code" => &CODE_QUESTIONS,
        "image" => &IMAGE_QUESTIONS,
        "study" => &STUDY_QUESTIONS,
        _ => &[],
    }
}

const SNS_QUESTIONS: [BinaryQuestion; 4] = [
que("purpose", "投稿の狙いは？",
opt("来店・購入につなげる", "目的は読み手の来店・購入などの行動につなげること。具体的な行動（予約、購入、来店）を最後に明示すること。"),
opt("共感・ファンを増やす", "目的は共感とファン化。売り込みはせず、読み手が『自分のことだ』と感じる具体的な場面から入ること。")),
que("format", "ハッシュタグは？",
opt("付ける（5個まで）", "本文の後にハッシュタグを最大5個付けること。一般的すぎるタグではなく内容に固有のタグを選ぶ。"),
opt("付けない", "ハッシュタグは付けず、投稿文だけで完結させること。")),
que("tone", "口調は？",
opt("タメ口寄りで近い距離", "友人に話すような近い口調にすること。宣伝文句らしい言い回しは使わない。"),
opt("丁寧で上品", "丁寧で上品な口調にすること。感嘆符の多用や過剰な絵文字は避ける。")),
que("length", "長さは？",
opt("100字以内で一撃", "本文は100字以内。最初の1文で読み手をつかむこと。"),
opt("200字前後で伝える", "本文は200字前後。具体的な情報（日時、価格、場所など分かっている範囲）を盛り込むこと。")),
];

const BLOG_QUESTIONS: [BinaryQuestion; 4] = [
que("format", "欲しいのは？",
opt("記事本文そのもの", "記事本文を完成形で出力すること。構成案やメタな説明は不要。"),
opt("構成案＋見出し", "本文ではなく、見出し構成と各見出しで書く内容の要点を出力すること。")),
que("audience", "読み手は？",
opt("その分野の初心者", "読み手は初心者。専門用語は使うたびに短く言い換え、具体例を先に置くこと。"),
opt("経験者・同業者", "読み手は経験者。入門的な説明は省き、実務で差がつく具体論に踏み込むこと。")),
que("angle", "切り口は？",
opt("体験・実例ベース", "一般論ではなく、具体的な体験・事例・数字を軸に書くこと。体験談として書けない部分は『一般的には』とごまかさず、事実ベースで書く。"),
opt("ノウハウ・手順ベース", "読み手がそのまま再現できる手順・ノウハウとして書くこと。手順は順番通りに、飛ばさず書く。")),
que("tone", "文体は？",
opt("です・ますで整える", "文体は『です・ます』調で統一すること。"),
opt("だ・であるで言い切る", "文体は『だ・である』調で統一し、短い文で言い切ること。")),
];

const JOB_QUESTIONS: [BinaryQuestion; 4] = [
que("purpose", "使い道は？",
opt("書類選考を通す", "目的は書類選考の通過。採用担当が数十秒で読む前提で、強みと実績を最初に置くこと。"),
opt("面接で話す準備", "目的は面接対策。想定質問と、それへの回答の骨子をセットで出すこと。")),
que("angle", "押すのはどっち？",
opt("実績・数字", "強みは実績と数字で示すこと。『頑張りました』『成長しました』等の定型表現でごまかさない。数字が無い部分は規模や頻度など測れる形で書く。"),
opt("人柄・姿勢", "強みは人柄と仕事への姿勢で示すこと。抽象的な美点の列挙ではなく、それが伝わる具体的な行動エピソードで書く。")),
que("tone", "トーンは？",
opt("自信強め", "自信のある言い切りで書くこと。『と思います』『させていただきます』の多用で弱めない。"),
opt("誠実・控えめ", "誠実で控えめなトーンにすること。誇張や盛った表現は使わない。")),
que("length", "分量は？",
opt("200字で締める", "全体で200字以内に収めること。"),
opt("400字でしっかり", "全体で400字程度。エピソードを1つ具体的に含めること。")),
];

const BUSINESS_QUESTIONS: [BinaryQuestion; 4] = [
que("audience", "相手は？",
opt("社外・取引先", "宛先は社外。ビジネス敬語を正確に使い、失礼のない定型を押さえた上で要件を明確にすること。"),
opt("社内", "宛先は社内。過度な敬語は省き、要件と期限を明確に、簡潔に書くこと。")),
que("format", "形は？",
opt("そのまま送れる文面", "件名・宛名・署名の位置まで含め、そのまま送れる完成文面で出力すること。"),
opt("要点の箇条書き", "文面ではなく、伝えるべき要点を箇条書きで整理して出力すること。")),
que("tone", "トーンは？",
opt("しっかり丁寧", "クッション言葉を使い、丁寧に書くこと。ただし前置きが長くなりすぎず、要件は早めに示す。"),
opt("簡潔に要件のみ", "挨拶や前置きは最小限にし、要件・期限・依頼事項を端的に書くこと。")),
que("length", "分量は？",
opt("短く（スクロール不要）", "スマホでスクロールせず読める分量に収めること。"),
opt("必要なだけ詳しく", "分量制限は設けない。背景や経緯も含め、読み手が追加で質問しなくて済むように書くこと。")),
];

const CODE_QUESTIONS: [BinaryQuestion; 4] = [
que("format", "出力は？",
opt("コードのみ", "出力は動作するコードのみ。解説は付けない。コードは省略せず全体を出すこと。"),
opt("コード＋短い解説", "コード全体に加えて、設計の要点だけを短く解説すること。行ごとの逐次解説は不要。")),
que("angle", "方針は？",
opt("最小実装で確実に動く", "方針は最小実装。余分な抽象化や将来への備えは入れず、要求された動作を確実に満たすこと。外部ライブラリは標準で使えるもの優先。"),
opt("拡張しやすく作る", "方針は拡張性重視。役割ごとに分割し、後から機能を足しやすい構造にすること。ただし過剰な設計パターンは持ち込まない。")),
que("audience", "書く相手（環境）は？",
opt("既存コードに合わせる", "既存コードベースの流儀（命名、構成、使用ライブラリ）に合わせること。不明な点は勝手に決めず、コード内のコメントではなく前提として最初に明示する。"),
opt("新規プロジェクト", "新規プロジェクトとして、一般的なベストプラクティスに沿って自由に構成してよい。")),
que("length", "完成度は？",
opt("動く試作（プロトタイプ）", "目的は動く試作。エラー処理やエッジケースは最小限でよく、まず動作確認できる形を優先すること。"),
opt("そのまま使える本番品質", "目的は本番利用。エラー処理、入力検証、エッジケースまで含めること。")),
];

const IMAGE_QUESTIONS: [BinaryQuestion; 4] = [
que("format", "スタイルは？",
opt("写真風・リアル", "スタイルは写真風のリアルな質感。レンズや照明など撮影条件まで具体的に指定すること。"),
opt("イラスト風", "スタイルはイラスト。画風（線の太さ、色数、質感）を具体的に指定すること。")),
que("angle", "雰囲気は？",
opt("明るく爽やか", "全体の雰囲気は明るく爽やかに。彩度と明度を高めに指定すること。"),
opt("落ち着いて高級感", "全体の雰囲気は落ち着いて高級感のある方向に。色数を絞り、余白を活かす指定にすること。")),
que("purpose", "使い道は？",
opt("SNS・スマホ表示", "用途はSNS・スマホ表示。縦長構図で、縮小表示でも主題がはっきり分かるようにすること。"),
opt("バナー・ヘッダー", "用途はバナーやヘッダー。横長構図で、文字を載せる余白を確保すること。")),
que("length", "要素の量は？",
opt("主題ひとつでシンプル", "被写体・要素は主題ひとつに絞り、背景はシンプルにすること。"),
opt("情報量多めでにぎやか", "要素を多めに入れて情報量のある画にすること。ただし主題が埋もれないよう主従を指定する。")),
];

const STUDY_QUESTIONS: [BinaryQuestion; 4] = [
    que(
        "audience",
        "レベルは？",
        opt(
            "中学生でも分かる",
            "中学生でも分かる言葉で説明すること。専門用語を使う場合はその場で言い換える。",
        ),
        opt(
            "専門用語OK",
            "専門用語はそのまま使ってよい。正確さと密度を優先すること。",
        ),
    ),
    que(
        "format",
        "形は？",
        opt(
            "要点まとめ",
            "要点を箇条書きで先に示し、各要点を短く補足する形にすること。",
        ),
        opt(
            "例え話つき解説",
            "日常の具体例や例え話を使って流れで解説すること。例えは正確さを損なわない範囲で使う。",
        ),
    ),
    que(
        "length",
        "分量は？",
        opt(
            "3行で核心だけ",
            "核心だけを3行程度で。周辺知識は入れないこと。",
        ),
        opt(
            "しっかり理解まで",
            "背景・理由・注意点まで含めて、読み終われば人に説明できるレベルまで書くこと。",
        ),
    ),
    que(
        "tone",
        "口調は？",
        opt("先生のように丁寧に", "丁寧に教える口調で書くこと。"),
        opt(
            "友達に教える感じで",
            "友達に教えるような砕けた口調で書くこと。ただし正確さは落とさない。",
        ),
    ),
];

/// 原本 generateQuestions（カテゴリ質問→汎用質問、スロット重複なし、count 件まで）。
pub fn generate_questions(input: &str, count: usize) -> (&'static str, Vec<BinaryQuestion>) {
    let cap = if count == 0 {
        DEFAULT_QUESTION_COUNT
    } else {
        count.max(1)
    };
    let category = categorize_input(input);
    let mut picked: Vec<BinaryQuestion> = Vec::new();
    let mut used_slots: Vec<&str> = Vec::new();
    let mut push = |q: &BinaryQuestion, picked: &mut Vec<BinaryQuestion>| {
        if picked.len() >= cap || used_slots.contains(&q.slot) {
            return;
        }
        used_slots.push(q.slot);
        picked.push(*q);
    };
    if category != "generic" {
        for q in category_questions(category) {
            push(q, &mut picked);
        }
    }
    for q in &UNIVERSAL_QUESTIONS {
        push(q, &mut picked);
    }
    picked.truncate(cap);
    (category, picked)
}

const ANTI_SLOP_RULES: [&str; 11] = [
"「いかがでしたか」「まとめると」「結論として」「〜と言えるでしょう」などの定型の締め文句や、「お役に立てれば幸いです」「ぜひ〜してみてください」などの定型の前置きを使わない",
"「まず〜、次に〜、最後に〜」式の機械的な列挙をしない。文の長さとリズムに自然なばらつきを持たせる",
"「しかしながら」「さらに」「また」「そのため」などの接続詞を連発しない",
"依頼に不要な見出し・箇条書き・絵文字で装飾しない",
"「革新的」「画期的」「寄り添う」「伴走」「深掘り」「解像度を上げる」「刺さる」など具体に落とせないバズワードや、根拠のない誇張表現を使わない。具体的な事実で示す",
"「魅力」「価値」「可能性」「重要性」などの抽象語を、具体的な事実・数字・固有名詞なしに使わない",
"両論併記で結論を逃げない。書き手の立場を1つに決めて書き切り、過剰なへりくだり・謝罪をしない",
"全部を均等に扱わず、重要なものに分量と順序で優先順位を付ける",
"前置き・言い訳・自己言及（「以下に示します」等）を入れず、成果物から始める",
"情報が足りない部分は無難な一般論で埋めず、その旨を明示するか、最も妥当な前提を1つ置いて明示する",
"同じ内容の言い換え繰り返しで分量を稼がず、締めで内容を焼き直した要約をしない",
];

/// 合成に渡す回答（原本 PrompterAnswer）。
pub struct PromptAnswer {
    pub instruction: String,
}

/// 原本 buildPrompt。
pub fn build_prompt(input: &str, answers: &[PromptAnswer]) -> String {
    let rough = input.trim();
    let mut lines: Vec<String> = vec![rough.to_string()];
    if !answers.is_empty() {
        lines.push(String::new());
        for a in answers {
            lines.push(format!("- {}", a.instruction));
        }
    }
    lines.push(String::new());
    for rule in ANTI_SLOP_RULES {
        lines.push(format!("- {rule}"));
    }
    lines.push(String::new());
    lines.push("「やりたいこと」にも回答にも無い事実（名前・日時・数字・固有名詞など）が必要な場合は勝手に作らず、のようなプレースホルダで示し、末尾に「差し替え項目」として一覧を付けること。".to_string());
    lines.push("条件同士が矛盾する場合は、より具体的な条件を優先してください。".to_string());
    lines.join("\n")
}

// ------------------------------------------------------------
// LLM 応答の検証（OnePrompterClient の isLlmQuestions 等）
// ------------------------------------------------------------

/// LLM 質問1件の形（question 文字列＋選択肢ちょうど2つの非空文字列）。
fn is_llm_question_item(q: &Value) -> Option<(String, [String; 2])> {
    let question = q.get("question")?.as_str()?;
    let options = q.get("options")?.as_array()?;
    if options.len() != 2 {
        return None;
    }
    let a = options[0].as_str().filter(|s| !s.is_empty())?;
    let b = options[1].as_str().filter(|s| !s.is_empty())?;
    Some((question.to_string(), [a.to_string(), b.to_string()]))
}

/// 1ラウンド目の応答検証（件数は min(3, count) 〜 count）。
pub fn parse_llm_questions(value: &Value, count: usize) -> Option<Vec<(String, [String; 2])>> {
    let arr = value.as_array()?;
    if arr.len() < 3.min(count) || arr.len() > count {
        return None;
    }
    arr.iter().map(is_llm_question_item).collect()
}

/// 深掘り（2ラウンド目）の応答検証（1〜3件）。
pub fn parse_followup_questions(value: &Value) -> Option<Vec<(String, [String; 2])>> {
    let arr = value.as_array()?;
    if arr.is_empty() || arr.len() > 3 {
        return None;
    }
    arr.iter().map(is_llm_question_item).collect()
}

// ------------------------------------------------------------
// 保存（one-prompter-download.ts）
// ------------------------------------------------------------

/// 保存に必要な一式（原本 buildPromptDownload）。
/// 内容は改行コードを LF にそろえる以外は手を入れない。
pub fn build_prompt_download(format: &str, text: &str) -> (String, String, String) {
    let (name, mime) = if format == "md" {
        ("one-prompter-prompt.md", "text/markdown")
    } else {
        ("one-prompter-prompt.txt", "text/plain")
    };
    let content = text.replace("\r\n", "\n").replace('\r', "\n");
    (name.to_string(), mime.to_string(), content)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn categorize_by_keywords() {
        assert_eq!(categorize_input("転職の自己PRを書きたい"), "job");
        assert_eq!(categorize_input("インスタの投稿文を作りたい"), "sns");
        assert_eq!(categorize_input("Pythonのエラーを直したい"), "code");
        assert_eq!(categorize_input("何かいい感じのもの"), "generic");
        // 同点は先勝ち（sns が job より先）。
        assert_eq!(categorize_input("投稿と転職"), "sns");
    }

    #[test]
    fn generate_fills_from_universal() {
        let (category, questions) = generate_questions("転職の自己PRを書きたい", 5);
        assert_eq!(category, "job");
        assert_eq!(questions.len(), 5);
        // job は purpose/angle/tone/length の4問＋汎用の audience が入る。
        let slots: Vec<&str> = questions.iter().map(|q| q.slot).collect();
        assert_eq!(
            slots,
            vec!["purpose", "angle", "tone", "length", "audience"]
        );
        let (_, questions) = generate_questions("何か作りたい", 3);
        assert_eq!(questions.len(), 3);
        assert_eq!(questions[0].slot, "purpose");
    }

    #[test]
    fn prompt_structure() {
        let prompt = build_prompt(
            " 転職の自己PRを書きたい ",
            &[PromptAnswer {
                instruction: "目的は書類選考の通過。".to_string(),
            }],
        );
        let lines: Vec<&str> = prompt.lines().collect();
        assert_eq!(lines[0], "転職の自己PRを書きたい");
        assert_eq!(lines[1], "");
        assert_eq!(lines[2], "- 目的は書類選考の通過。");
        assert_eq!(lines[3], "");
        assert!(lines[4].starts_with("- 「いかがでしたか」"));
        assert_eq!(lines.len(), 4 + 11 + 1 + 2);
        assert!(lines[lines.len() - 1].contains("より具体的な条件を優先"));
        // 回答なしでは回答ブロックの空行が付かない。
        let prompt = build_prompt("x", &[]);
        assert_eq!(prompt.lines().count(), 1 + 1 + 11 + 1 + 2);
    }

    #[test]
    fn llm_question_validation() {
        let ok = json!([
        { "question": "q1", "options": ["a", "b"]},
        { "question": "q2", "options": ["a", "b"]},
        { "question": "q3", "options": ["a", "b"]}
        ]);
        assert_eq!(parse_llm_questions(&ok, 5).map(|v| v.len()), Some(3));
        assert_eq!(parse_llm_questions(&ok, 8).map(|v| v.len()), Some(3));
        // count=3 では 2件は不足。
        let two = json!([
        { "question": "q1", "options": ["a", "b"]},
        { "question": "q2", "options": ["a", "b"]}
        ]);
        assert!(parse_llm_questions(&two, 3).is_none());
        assert!(parse_llm_questions(&two, 5).is_none());
        // 選択肢が空・3つは不正。
        let bad = json!([
        { "question": "q1", "options": ["a", ""]},
        { "question": "q2", "options": ["a", "b"]},
        { "question": "q3", "options": ["a", "b"]}
        ]);
        assert!(parse_llm_questions(&bad, 5).is_none());
        // 深掘りは1〜3件。
        assert!(parse_followup_questions(&two).is_some());
        assert!(parse_followup_questions(&json!([])).is_none());
    }

    #[test]
    fn download_normalizes_newlines() {
        let (name, mime, content) = build_prompt_download("txt", "a\r\nb\rc");
        assert_eq!(name, "one-prompter-prompt.txt");
        assert_eq!(mime, "text/plain");
        assert_eq!(content, "a\nb\nc");
        let (name, mime, _) = build_prompt_download("md", "x");
        assert_eq!(name, "one-prompter-prompt.md");
        assert_eq!(mime, "text/markdown");
    }

    #[test]
    fn answer_texts() {
        assert_eq!(both_answer_text("A", "B"), "どちらも（「A」と「B」の両方）");
        assert_eq!(
            pending_answer_text("A", "B"),
            "検討中（「A」と「B」で迷っている）"
        );
        assert_eq!(DEFERRED_ANSWER_TEXT, "保留（今は決めない）");
    }
}
