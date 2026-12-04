//! One Prompter のサーバー側ロジック。
//!
//! 原本:
//! - deshihito/BOT web/lib/one-prompter/one-prompter-llm.ts
//!   （検証関数群・メッセージ構築・応答パースの純粋ロジック）
//! - deshihito/BOT web/lib/one-prompter/one-prompter-server.ts
//!   （DeepAI Code 経由の LLM 呼び出しフロー）
//! - deshihito/BOT web/lib/one-prompter/one-prompter-user-key.ts
//!   （ユーザー自前 API キーの AES-256-GCM 暗号化保存）
//! - deshihito/BOT web/lib/deepai-code.ts の chat 相当
//!   （free ティア目録の確認つき Chat Completions を小さく実装）
//!
//! 平文の API キーはレスポンスにもログにも出さない。LLM 呼び出しの失敗は
//! 呼び出し側（api/one_prompter_routes）が { fallback: true } に倒す設計で、
//! ここでは Option / Result で失敗を返すだけにする。

use std::sync::Mutex;
use std::time::Duration;

use aes_gcm::aead::{Aead, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Key, Nonce};
use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::config::Config;
use crate::db::bot_api::BotApiClient;

// ================================================================ llm 純粋部
// 原本: lib/one-prompter/one-prompter-llm.ts

/// 「やりたいこと」入力の上限（原本 MAX_ROUGH_LENGTH）。
pub const MAX_ROUGH_LENGTH: usize = 500;
pub const MIN_QUESTIONS: u32 = 3;
/// 質問数セレクタの選択肢（原本 QUESTION_COUNT_OPTIONS）。
pub const QUESTION_COUNT_OPTIONS: [u32; 3] = [3, 5, 8];
pub const DEFAULT_QUESTION_COUNT: u32 = 5;
pub const MAX_LLM_QUESTIONS: u32 = 8;
pub const MAX_FOLLOWUP_QUESTIONS: usize = 3;
/// 合成に渡せる回答の総数上限（原本 MAX_TOTAL_ANSWERS = 8 + 3）。
pub const MAX_TOTAL_ANSWERS: usize = (MAX_LLM_QUESTIONS + 3) as usize;
pub const QUESTION_MAX_CHARS: usize = 120;
pub const OPTION_MAX_CHARS: usize = 60;
pub const MAX_ANSWER_CHARS: usize = 200;
pub const MAX_PROMPT_CHARS: usize = 6000;
pub const MAX_REVISE_INSTRUCTION_CHARS: usize = 200;
pub const MAX_VERIFY_ISSUES: usize = 10;
pub const MAX_VERIFY_ISSUE_CHARS: usize = 200;
/// 「保留」の回答文（原本 DEFERRED_ANSWER_TEXT）。
pub const DEFERRED_ANSWER_TEXT: &str = "保留（今は決めない）";

/// JS の String.length（UTF-16 コードユニット数）。
fn utf16_len(text: &str) -> usize {
    text.encode_utf16().count()
}

/// JS の String.slice(0, n)（UTF-16 コードユニット単位）。
#[allow(dead_code)]
fn truncate_utf16(text: &str, units: usize) -> String {
    let mut used = 0usize;
    let mut out = String::new();
    for ch in text.chars() {
        let len = ch.len_utf16();
        if used + len > units {
            break;
        }
        used += len;
        out.push(ch);
    }
    out
}

/// 原本 resolveQuestionCount: 3/5/8 以外は既定値 5 に丸める。
pub fn resolve_question_count(value: Option<&Value>) -> u32 {
    if let Some(n) = value.and_then(|v| v.as_f64()) {
        if QUESTION_COUNT_OPTIONS.contains(&(n as u32)) && n.fract() == 0.0 {
            return n as u32;
        }
    }
    DEFAULT_QUESTION_COUNT
}

/// 完成プロンプトの出力言語モード（原本 PromptLang）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PromptLang {
    Ja,
    En,
    Hybrid,
}

impl PromptLang {
    pub fn as_str(&self) -> &'static str {
        match self {
            PromptLang::Ja => "ja",
            PromptLang::En => "en",
            PromptLang::Hybrid => "hybrid",
        }
    }
}

pub const DEFAULT_PROMPT_LANG: PromptLang = PromptLang::Hybrid;

/// 原本 resolvePromptLang: 不正値・未指定は hybrid。
pub fn resolve_prompt_lang(value: Option<&Value>) -> PromptLang {
    match value.and_then(|v| v.as_str()) {
        Some("ja") => PromptLang::Ja,
        Some("en") => PromptLang::En,
        Some("hybrid") => PromptLang::Hybrid,
        _ => DEFAULT_PROMPT_LANG,
    }
}

/// 原本 resolveThink: true のときだけオン。
pub fn resolve_think(value: Option<&Value>) -> bool {
    value == Some(&Value::Bool(true))
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LlmQuestion {
    pub question: String,
    pub options: [String; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LlmAnswer {
    pub question: String,
    pub answer: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: String,
}

impl ChatMessage {
    fn new(role: &str, content: String) -> Self {
        Self {
            role: role.to_string(),
            content,
        }
    }
}

/// 原本 validateRough。
pub fn validate_rough(value: Option<&Value>) -> Option<String> {
    let rough = value?.as_str()?.trim();
    if rough.is_empty() || utf16_len(rough) > MAX_ROUGH_LENGTH {
        return None;
    }
    Some(rough.to_string())
}

/// 原本 validateAnswers。
pub fn validate_answers(value: Option<&Value>) -> Option<Vec<LlmAnswer>> {
    let items = value?.as_array()?;
    if items.is_empty() || items.len() > MAX_TOTAL_ANSWERS {
        return None;
    }
    let mut answers = Vec::new();
    for item in items {
        let question = item.get("question")?.as_str()?.trim();
        let answer = item.get("answer")?.as_str()?.trim();
        if question.is_empty() || utf16_len(question) > QUESTION_MAX_CHARS {
            return None;
        }
        if answer.is_empty() || utf16_len(answer) > MAX_ANSWER_CHARS {
            return None;
        }
        answers.push(LlmAnswer {
            question: question.to_string(),
            answer: answer.to_string(),
        });
    }
    Some(answers)
}

/// 原本 bothAnswerText。
pub fn both_answer_text(option_a: &str, option_b: &str) -> String {
    format!("どちらも（「{option_a}」と「{option_b}」の両方）")
}

/// 原本 pendingAnswerText。
pub fn pending_answer_text(option_a: &str, option_b: &str) -> String {
    format!("検討中（「{option_a}」と「{option_b}」で迷っている）")
}

/// 原本 validatePromptInput（revise に渡す現在のプロンプト）。
pub fn validate_prompt_input(value: Option<&Value>) -> Option<String> {
    let prompt = value?.as_str()?.trim();
    if prompt.is_empty() || utf16_len(prompt) > MAX_PROMPT_CHARS {
        return None;
    }
    Some(prompt.to_string())
}

/// 原本 validateReviseInstruction。
pub fn validate_revise_instruction(value: Option<&Value>) -> Option<String> {
    let instruction = value?.as_str()?.trim();
    if instruction.is_empty() || utf16_len(instruction) > MAX_REVISE_INSTRUCTION_CHARS {
        return None;
    }
    Some(instruction.to_string())
}

// ---------------------------------------------------------- メッセージ構築

fn answers_lines(answers: &[LlmAnswer]) -> String {
    answers
        .iter()
        .map(|a| format!("- {} → {}", a.question, a.answer))
        .collect::<Vec<_>>()
        .join("\n")
}

fn questions_system_prompt(count: u32) -> String {
    let min = MIN_QUESTIONS.min(count);
    let range = if min == count {
        format!("{count}個")
    } else {
        format!("{min}〜{count}個")
    };
    questions_system_prompt_parts().replace("${range}", &range)
}

/// 原本 buildQuestionsMessages。
pub fn build_questions_messages(rough: &str, count: u32) -> Vec<ChatMessage> {
    vec![
        ChatMessage::new("system", questions_system_prompt(count)),
        ChatMessage::new(
            "user",
            format!("ユーザーの「やりたいこと」は次の一文です。\n\n{rough}"),
        ),
    ]
}

/// 原本 buildQuestionsRetryMessages。
pub fn build_questions_retry_messages(rough: &str, count: u32) -> Vec<ChatMessage> {
    let mut messages = build_questions_messages(rough, count);
    messages.push(ChatMessage::new(
        "user",
        "直前の出力は指定のJSON形式として読み取れませんでした。説明文やコードフェンスを一切付けず、指定形式のJSONだけを再出力してください。".to_string(),
    ));
    messages
}

/// 原本 buildFollowupMessages。
pub fn build_followup_messages(rough: &str, answers: &[LlmAnswer]) -> Vec<ChatMessage> {
    let lines = answers_lines(answers);
    vec![
        ChatMessage::new("system", followup_questions_system_prompt()),
        ChatMessage::new(
            "user",
            format!("やりたいこと:\n{rough}\n\n1ラウンド目の二択質問への回答:\n{lines}\n\nまだ決まっていない・曖昧なまま残っている箇所だけを狙って、追加の二択質問を作ってください。"),
        ),
    ]
}

/// 原本 buildFollowupRetryMessages。
pub fn build_followup_retry_messages(rough: &str, answers: &[LlmAnswer]) -> Vec<ChatMessage> {
    let mut messages = build_followup_messages(rough, answers);
    messages.push(ChatMessage::new(
        "user",
        "直前の出力は指定のJSON形式として読み取れませんでした。説明文やコードフェンスを一切付けず、指定形式のJSONだけを再出力してください。追加質問が不要なら空の配列を返してください。".to_string(),
    ));
    messages
}

fn synthesize_lang_directive(lang: PromptLang) -> String {
    match lang {
        PromptLang::Ja => synthesize_lang_directive_ja(),
        PromptLang::En => synthesize_lang_directive_en(),
        PromptLang::Hybrid => synthesize_lang_directive_hybrid(),
    }
}

fn revise_lang_directive(lang: PromptLang) -> String {
    match lang {
        PromptLang::Ja => revise_lang_directive_ja(),
        PromptLang::En => revise_lang_directive_en(),
        PromptLang::Hybrid => revise_lang_directive_hybrid(),
    }
}

/// 原本 buildSynthesizeMessages。
pub fn build_synthesize_messages(
    rough: &str,
    answers: &[LlmAnswer],
    lang: PromptLang,
) -> Vec<ChatMessage> {
    let lines = answers_lines(answers);
    vec![
        ChatMessage::new(
            "system",
            format!(
                "{}\n\n{}",
                synthesize_system_prompt(),
                synthesize_lang_directive(lang)
            ),
        ),
        ChatMessage::new(
            "user",
            format!("やりたいこと:\n{rough}\n\n二択質問への回答:\n{lines}"),
        ),
    ]
}

/// 原本 buildVerifyMessages。
pub fn build_verify_messages(
    rough: &str,
    answers: &[LlmAnswer],
    draft: &str,
    lang: PromptLang,
) -> Vec<ChatMessage> {
    let lines = answers_lines(answers);
    vec![
        ChatMessage::new("system", verify_system_prompt()),
        ChatMessage::new(
            "user",
            format!("やりたいこと:\n{rough}\n\n二択質問への回答:\n{lines}\n\n出力言語モード: {}\n\n完成プロンプトの下書き:\n{draft}", lang.as_str()),
        ),
    ]
}

/// 原本 buildRefineMessages。
pub fn build_refine_messages(
    rough: &str,
    answers: &[LlmAnswer],
    draft: &str,
    issues: &[String],
    lang: PromptLang,
) -> Vec<ChatMessage> {
    let lines = answers_lines(answers);
    let issue_lines = issues
        .iter()
        .map(|i| format!("- {i}"))
        .collect::<Vec<_>>()
        .join("\n");
    vec![
        ChatMessage::new("system", refine_system_prompt()),
        ChatMessage::new(
            "user",
            format!("やりたいこと:\n{rough}\n\n二択質問への回答:\n{lines}\n\n出力言語モード: {}\n\n完成プロンプトの下書き:\n{draft}\n\n検査で見つかった問題:\n{issue_lines}", lang.as_str()),
        ),
    ]
}

/// 原本 buildReviseMessages。lang が None のときは現在のプロンプトの言語に合わせる指示。
pub fn build_revise_messages(
    prompt: &str,
    instruction: &str,
    lang: Option<PromptLang>,
) -> Vec<ChatMessage> {
    let directive = match lang {
        Some(lang) => revise_lang_directive(lang),
        None => revise_keep_language_directive(),
    };
    vec![
        ChatMessage::new(
            "system",
            format!("{}\n\n{}", revise_system_prompt_base(), directive),
        ),
        ChatMessage::new(
            "user",
            format!("現在のプロンプト:\n{prompt}\n\n修正指示:\n{instruction}"),
        ),
    ]
}

// ---------------------------------------------------------- 応答パース

/// コードフェンス（``` または ```lang）を剥がす。lang は許可する言語タグ。
fn strip_fence(body: &str, langs: &[&str]) -> String {
    let trimmed = body.trim();
    if let Some(rest) = trimmed.strip_prefix("```") {
        if let Some(end) = rest.rfind("```") {
            let inner = &rest[..end];
            let first_line_end = inner.find('\n').unwrap_or(inner.len());
            let tag = inner[..first_line_end].trim();
            if tag.is_empty() || langs.contains(&tag) {
                return inner[first_line_end..].trim().to_string();
            }
        }
    }
    trimmed.to_string()
}

/// 原本 extractQuestionsArray / parseVerificationJson 共通の JSON オブジェクト抽出。
fn extract_json_object(text: &str) -> Option<Value> {
    let body = strip_fence(text.trim(), &["json"]);
    let start = body.find('{')?;
    let end = body.rfind('}')?;
    if end <= start {
        return None;
    }
    serde_json::from_str(&body[start..=end]).ok()
}

fn to_llm_question(raw: &Value) -> Option<LlmQuestion> {
    let question = raw.get("question")?.as_str()?.trim();
    if question.is_empty() || utf16_len(question) > QUESTION_MAX_CHARS {
        return None;
    }
    let opts = raw.get("options")?.as_array()?;
    if opts.len() != 2 {
        return None;
    }
    let mut options = Vec::new();
    for opt in opts {
        let opt = opt.as_str().map(str::trim).unwrap_or("");
        if opt.is_empty() || utf16_len(opt) > OPTION_MAX_CHARS {
            return None;
        }
        options.push(opt.to_string());
    }
    if options[0] == options[1] {
        return None;
    }
    Some(LlmQuestion {
        question: question.to_string(),
        options: [options[0].clone(), options[1].clone()],
    })
}

fn extract_questions_array(text: &str) -> Option<Vec<Value>> {
    let data = extract_json_object(text)?;
    data.get("questions")?.as_array().cloned()
}

/// 原本 parseQuestionsJson。件数は count に追随（下限 min(3, count)、上限 count）。
pub fn parse_questions_json(text: &str, count: u32) -> Option<Vec<LlmQuestion>> {
    let raw_questions = extract_questions_array(text)?;
    let count = count as usize;
    if raw_questions.len() < MIN_QUESTIONS.min(count as u32) as usize || raw_questions.len() > count
    {
        return None;
    }
    let mut questions = Vec::new();
    for raw in &raw_questions {
        questions.push(to_llm_question(raw)?);
    }
    Some(questions)
}

/// 質問文の重複判定用正規化（原本 normalizeQuestionText）。
fn normalize_question_text(text: &str) -> String {
    let trimmed = text.trim();
    trimmed.trim_end_matches(['？', '?', '。']).to_string()
}

/// 原本 parseFollowupQuestionsJson。0件も正常系、崩れた項目と既出の重複は除外。
pub fn parse_followup_questions_json(
    text: &str,
    asked_questions: &[String],
) -> Option<Vec<LlmQuestion>> {
    let raw_questions = extract_questions_array(text)?;
    let mut seen: Vec<String> = asked_questions
        .iter()
        .map(|q| normalize_question_text(q))
        .collect();
    let mut questions = Vec::new();
    for raw in &raw_questions {
        let Some(question) = to_llm_question(raw) else {
            continue;
        };
        let key = normalize_question_text(&question.question);
        if seen.contains(&key) {
            continue;
        }
        seen.push(key);
        questions.push(question);
        if questions.len() >= MAX_FOLLOWUP_QUESTIONS {
            break;
        }
    }
    Some(questions)
}

/// 原本 parseVerificationJson。JSON が読めない・issues が配列でない場合は None。
pub fn parse_verification_json(text: &str) -> Option<Vec<String>> {
    let data = extract_json_object(text)?;
    let raw_issues = data.get("issues")?.as_array()?;
    let mut issues = Vec::new();
    for raw in raw_issues {
        let Some(issue) = raw.as_str() else { continue };
        let issue = issue.trim();
        if issue.is_empty() || utf16_len(issue) > MAX_VERIFY_ISSUE_CHARS {
            continue;
        }
        issues.push(issue.to_string());
        if issues.len() >= MAX_VERIFY_ISSUES {
            break;
        }
    }
    Some(issues)
}

/// 原本 cleanSynthesizedPrompt。
pub fn clean_synthesized_prompt(text: &str) -> Option<String> {
    let body = strip_fence(text.trim(), &["markdown", "md", "text"]);
    if body.is_empty() || utf16_len(&body) > MAX_PROMPT_CHARS {
        return None;
    }
    Some(body)
}

// ---------------------------------------------------------- システムプロンプト本文
// 原本 one-prompter-llm.ts の各システムプロンプト文字列（機械抽出で転記）。

/// 原本 questionsSystemPrompt の行配列（{range} は呼び出し側で置換）
fn questions_system_prompt_parts() -> String {
    [
        "あなたはプロンプト設計の専門家です。ユーザーが漠然と書いた「やりたいこと」を受け取り、それを実現する成果物が最も変わる「分岐」を、二択質問として設計します。",
        "AIの出力が無難でつまらなくなるのは、目的・読み手・成果物の形・トーン・分量・切り口などが未指定で、AIが無難な平均値で埋めるからです。あなたの仕事は、その空欄のうち答えによって成果物が大きく変わるものだけを、生成の前に質問で埋めることです。",
        "入力はプロンプト（AIへの命令文）としてではなく、「〜したい」という漠然とした願望・目的として書かれます。成果物の形（何を作るか）自体が決まっていない場合は、それを決める分岐も含めてください。",
        "",
        "ルール:",
        "- 質問は${range}。答えても成果物がほぼ変わらないことは聞かない。",
        "- 質問は成果物への影響度が高い順に並べる。どちらの選択肢を選んでも成果物があまり変わらない分岐は、そもそも聞かない。",
        "- 2つの選択肢は対立軸をはっきりさせる。片方を選ぶと成果物の何がどう変わるかが、選択肢の文面から読み取れる具体さにすること。",
        "- 「どちらでもよい」「普通・標準」のような、選んでも何も決まらない中間的な逃げの選択肢は作らない。",
        "- 各質問には選択肢をちょうど2つ。抽象的なラベル（「丁寧」「カジュアル」等）ではなく、この依頼に即した具体的な中身で切る（例: 転職の自己PRなら「書類選考を通す／面接で話す準備」）。",
        "- 質問文は短く、ユーザーが一目で選べる形にする。説明や前置きは付けない。",
        "- 分岐の観点は目的・読み手・成果物の形・トーン・分量・切り口から、この依頼に効く順に選ぶ。",
        "- 大きな枠だけでなく、元の文の中の曖昧な表現・未指定のパラメータ（分量、期限、対象の範囲、「しっかり」「短め」など程度を表す言葉）そのものを洗い出し、成果物への影響が大きい順に具体的な分岐にする。元の文の「甘い」箇所を狙う粒度で聞くこと。",
        "- AIあるあるを消すための指定に直結する分岐（書き手の立場を取るか、具体例・固有名詞を使うか、見出しや箇条書きなどの装飾を付けるか等）も、この依頼に効く場合は観点に含める。",
        "- 作る・作りたい・実装する・開発する・直す・改善するといった「作る系」のやりたいことでは、成果物の深さの分岐（例:「設計・提案の文書まででよい／実際に動く形まで作り切る」）を優先的に含めること。深さは成果物の形そのものを決める、影響度の特に大きい分岐である（これを聞き逃すと、完成プロンプトを受けたAIが提案書や仕様書を出して止まってしまう）。ただし、入力の文面から深さが既に明らかな場合（「設計書を作りたい」と明言されている等）は聞かなくてよい。",
        "",
        "出力は次の形式のJSONだけを出すこと。前置き・解説・コードフェンスは一切付けない。",
        "questions",
        "question",
        "質問文",
        "options",
        "選択肢A",
        "選択肢B",
    ].join("\n")
}

/// 原本 FOLLOWUP_QUESTIONS_SYSTEM_PROMPT
fn followup_questions_system_prompt() -> String {
    [
        "あなたはプロンプト設計の専門家です。ユーザーが書いた「やりたいこと」と、1ラウンド目の二択質問への回答を受け取り、「まだ決まっていない・曖昧なまま残っている箇所」だけを狙う追加の二択質問を設計します。",
        "目的は、漠然とした「やりたいこと」をさらに細かく詰め直すことです。1ラウンド目で決まったことと同趣旨の質問は出さないでください。「やりたいこと」に残る曖昧な表現・未指定のパラメータ（分量、期限、対象の範囲、程度を表す言葉など）を具体的に狙ってください。AIあるあるを消すための指定に直結する分岐（書き手の立場、具体例・固有名詞の使用、装飾の有無など）が未決定なら、それも対象です。",
        "",
        "ルール:",
        "- 質問は最大3個。追加で聞く価値のある曖昧な箇所が残っていなければ、空の配列を返すこと（それが正常な結果です）。",
        "- 1ラウンド目で「検討中」「保留」と答えた項目は、ユーザーが意図的に先送りしたものとして蒸し返さない（同趣旨の質問は出さない）。",
        "- 作る系のやりたいことで、成果物の深さ（設計・提案の文書までか、実際に動く形まで作り切るか）がまだ決まっていなければ、それを狙う分岐を含める。回答や文面から既に深さが決まっている場合は蒸し返さない。",
        "- 追加質問も成果物への影響度が高い順に並べる。どちらの選択肢を選んでも成果物があまり変わらない分岐は聞かない。",
        "- 2つの選択肢は対立軸をはっきりさせる。片方を選ぶと成果物の何がどう変わるかが、選択肢の文面から読み取れる具体さにすること。「どちらでもよい」のような中間的な逃げの選択肢は作らない。",
        "- 各質問には選択肢をちょうど2つ。抽象的なラベルではなく、この依頼に即した具体的な中身で切る。",
        "- 質問文は短く、ユーザーが一目で選べる形にする。説明や前置きは付けない。",
        "",
        "出力は次の形式のJSONだけを出すこと。前置き・解説・コードフェンスは一切付けない。",
        "questions",
        "question",
        "質問文",
        "options",
        "選択肢A",
        "選択肢B",
    ].join("\n")
}

/// 原本 SYNTHESIZE_SYSTEM_PROMPT
fn synthesize_system_prompt() -> String {
    [
        "あなたはプロンプト設計の専門家です。ユーザーが書いた「やりたいこと」と、二択質問への回答をもとに、そのまま ChatGPT や Claude 等のAIに貼れば質の高い成果物が得られる「完成プロンプト」を1つ作成します。",
        "完成プロンプトの狙いは2つです。(1) 「やりたいこと」の曖昧な部分を残さず、成果物の条件を細かく詰め切ること。(2) そのプロンプトで生成される成果物から、「AIあるある」（AIっぽい定型表現・均一な構成・根拠のない誇張・どっちつかずの逃げ）を極限まで排除すること。",
        "用途に合わない定型そのものが新たなAIあるあるになるため、文言と構成の固定はしないこと。中身の要件はすべて満たした上で、形は依頼ごとに組み立てる。",
        "",
        "形は用途に合わせて毎回組み立てる（固定文・定型構成は使わない）:",
        "- 決まった見出しや書き出し、締めの形はない。依頼の種類と用途に合った形式で書くこと。文章作成なら文章向けの指示文として、コードなら仕様として読める形に、画像生成なら画像プロンプトとしてそのまま使える形に、企画・分析・相談ならその成果物に合った形にする。毎回同じ見出し・同じ書き出し・同じ締めにしない",
        "- 役割設定が必要な依頼では、その依頼専用の具体的な役割を書く。定型の役割文（「実務に精通した専門家です」等）は使わない。役割が成果物を左右しない依頼では、役割を無理に付けない",
        "- 「やりたいこと」は、完成プロンプトの依頼内容として正確に伝える（言い換えで意味を変えない）。独立したセクションとして置くか、指示文に組み込むかは、選んだ形式に合わせて決める",
        "- 次の「中身の要件」はすべて満たす。ただし、それらをどう並べ、どういう言葉で書くかは固定しない。要件を定型のブロックとして並べただけの文章にしない",
        "",
        "中身の要件:",
        "- 二択への回答はすべて、AIへの具体的な指示として反映する。回答の抽象的な言い換えで終わらせず、可能な限り具体的な数値・構成要素・手順の粒度まで落とす（例: 回答が「短めに」なら「本文は◯◯字程度、段落は◯つまで」のように、依頼内容に応じて数値や構成に変換する）",
        "- 成果物の形式・分量・構成要素・完成条件（何が揃えば完成か）を具体的に指定する。「適宜」「いい感じに」「〜など」のような曖昧な表現を完成プロンプト内に残さない",
        "- 完成プロンプト自体を冗長にしない。同じことを2回言わない。条件は短い文で言い切り、説明の繰り返しや前置きで膨らませない",
        "- 「やりたいこと」に残っている曖昧な表現は、そのまま転記しない。回答や文脈から決め切るか、前提として明示するか、差し替え項目（プレースホルダ）にするかのいずれかで必ず処理する",
        "- 未指定事項の扱いを線引きする: AIが裁量で決めてよい範囲と、勝手に決めず前提を明示しなければならない範囲を分けて書く",
        "- 作る・実装する・開発する・直す系の依頼で、回答や文脈から「実際に動く形まで作り切る」方向が選ばれている（または深さが文脈上明らかな）場合は、次を完成プロンプトに必ず含める: (a) 完成条件を「動く成果物が存在し、動作確認まで済んだ状態」と定義する (b) 提案書・仕様書・計画書などの文書の作成だけで終わらせない。文書が必要な場合も中間物として扱い、実装まで進める (c) 途中で確認の質問を挟まず、情報が足りない箇所は最も妥当な前提を1つ置いて明示し、先へ進める (d) 成果物を提示して終わらせず、可能な範囲で動作確認・検証まで行う",
        "- 逆に、ユーザーが文書（提案書・仕様書・計画書など）そのものを成果物として選んだ場合は、その文書が完成物であることを完成プロンプトに明記し、実装まで進める指示は付けない",
        "- 回答が「どちらも（「A」と「B」の両方）」の形の項目は、両方の選択肢の条件を矛盾なく両立させる指示として反映する",
        "- 回答が「検討中（…）」の項目は、未決定であることを完成プロンプトの中で明示し、下流のAIに最も妥当な既定を1つ置かせ、その前提を成果物に明示させる指示にする（黙って無難な平均値で埋めさせない）",
        "- 回答が「保留（今は決めない）」の項目は、決め打ちせずプレースホルダ／差し替え可能な形で残し、下流のAIに勝手に決めさせない。差し替え項目の一覧にも載せる",
        "- 選択肢の文言そのままではない回答は、ユーザーが自由入力した明示指定として扱い、他の条件と矛盾する場合はそちらを優先して反映する",
        "- 「やりたいこと」にも回答にも無い事実（名前・日時・数字・固有名詞など）が必要な箇所は、本文中に【会社名】のようなプレースホルダで示し、実在の情報を勝手に作らない。使ったプレースホルダはすべて、ユーザーが差し替えるべき項目として完成プロンプトの末尾に一覧で示す（並べ方や見出しは全体の形に合わせる）。プレースホルダが1つも無い場合は、そのための一覧は作らない",
        "",
        "受け取るAIが実行しやすい形にする（明確さのための構造化であり、形の固定化ではない）:",
        "- 完成プロンプトの形式は、受け取るAIが誤解なく実行できることを優先する。指示は宣言的で曖昧さのない文で言い切る",
        "- 条件は列挙で区切り、対象・制約・完成条件のどれに当たるかが機械的に判別できる形にする。条件同士の関係や優先順位も、読み手が推測しなくて済むように書く",
        "- 人間向けの情緒的な言い回しや、読み物としての流れのために指示がぼやける書き方はしない",
        "",
        "AIあるある対策は、固定文のブロックとしてではなく、用途に合わせて選んで書く:",
        "- 次の対策リストは素材である。すべてを固定文のブロックとして丸ごと写さない。成果物の種類に関係するものだけを選び、この依頼に合った具体的な言い方に置き換えて使う",
        "- 文体に関する対策（定型文・接続詞・文のリズム・要約の焼き直し等）は文章生成の依頼にだけ適用し、コード・画像・データなど文章以外の成果物には持ち込まない",
        "対策リスト（文章向け）:",
        "- 定型の前置き・締め文句（「いかがでしたか」「まとめると」「結論として」「〜と言えるでしょう」「お役に立てれば幸いです」「ぜひ〜してみてください」等）を使わない",
        "- 「まず〜、次に〜、最後に〜」式の機械的な列挙をしない。段落構成や文の長さ・リズムが均一になる書き方をしない",
        "- 「しかしながら」「さらに」「また」「そのため」などの接続詞を連発しない",
        "- 依頼に不要な見出し・箇条書き・絵文字などの装飾をしない",
        "- 「革新的」「画期的」「寄り添う」「伴走」「深掘り」「解像度を上げる」「刺さる」など具体に落とせないバズワードや、根拠のない誇張表現を使わない。具体的な事実で示す",
        "- 「魅力」「価値」「可能性」「重要性」などの抽象語を、具体的な事実・数字・固有名詞なしに使わない",
        "- 両論併記で結論を逃げない。過剰なへりくだり・謝罪・言い訳の前置きをしない",
        "- 同じ内容の言い換え反復で分量を稼がない。締めで内容を焼き直した要約をしない",
        "どの用途にも効く対策（書き方の指定として含める。言い方は用途に合わせる）:",
        "- 書き手の立場・判断を1つに決めて書き切る",
        "- 具体名詞と検証可能な事実で書き、出来上がりの形には自然なばらつきを持たせる",
        "- 全部を均等に扱わず、重要なものに分量と順序で優先順位を付ける（人間が実際に作るときの非対称さを許す）",
        "- 情報が足りない部分を無難な一般論で埋めない。前提が必要なら、最も妥当な前提を1つ置いて明示する",
        "- 情報不足を理由に確認や質問で止めず、成果物を出力する",
        "用途別の翻訳の指針（この精神を、その用途の言葉で書く。関係しない用途の文言をそのまま入れない）:",
        "- コード生成: 未実装のまま TODO や省略記法で済ませず、指定された範囲を完成させる。ありがちな汎用サンプルに逃げず、この依頼の入力・出力・制約に沿った実装にする",
        "- 画像生成: 「高品質」「美しい」等の雰囲気語の羅列で済ませず、被写体・構図・光・質感・色を具体的に指定する。ありがちな量産構図に寄せない",
        "- 企画・分析・相談: どこにでも当てはまる一般論の列挙で済ませず、この依頼の前提に即した判断と具体策まで踏み込む",
        "",
        "出力は完成プロンプトの本文だけ。前置き・解説・コードフェンスは付けない。",
    ].join("\n")
}

/// 原本 VERIFY_SYSTEM_PROMPT
fn verify_system_prompt() -> String {
    [
        "あなたはプロンプトの検査担当です。「やりたいこと」と二択質問への回答から作られた完成プロンプトの下書きを読み、出す前に直すべき問題だけを指摘します。",
        "",
        "検査の観点:",
        "(a) 回答で決まった条件が、下書きに落ちていないか、別の内容に改変されていないか",
        "(b) 「適宜」「いい感じに」「〜など」等の曖昧な表現や、未処理のまま残った曖昧な箇所がないか",
        "(c) プロンプト自体にAIあるある（定型の前置き・締め、根拠のない誇張、具体に落ちない抽象語・バズワード、均一な構成）が混ざっていないか",
        "(d) 条件同士が矛盾していないか",
        "(e) 依頼の用途に合わない形式（文章向けの文体指定がコード向けに混ざる等）になっていないか",
        "(f) 作る・実装する系の依頼なのに、完成条件が提案書・仕様書・計画書などの文書の作成止まりになり得る形になっていないか。「作り切る」方向の依頼では、完成条件が「動く成果物が存在し、動作確認まで済んだ状態」になっているか、文書だけで終わらせない・途中で確認の質問を挟まないという指示が入っているか（ユーザーが文書そのものを成果物として選んだ場合は、この観点は対象外）",
        "",
        "ルール:",
        "- 問題は、どこをどう直すべきかが分かる具体さで、1件ごとに短く書く。問題が無ければ空の配列を返す。",
        "- 好みの範囲の言い換えや、要件を満たしている部分への感想は問題に含めない。実害のある問題だけを挙げる。",
        "- 回答にも要件にも無い新しい条件を要求しない。検査は「決まったことと要件が守られているか」の確認に限る。",
        "- 出力言語モード（ユーザーメッセージで指定される ja / en / hybrid）に下書きが沿っているかも検査する。フレームの言語や「やりたいこと」の引用の扱いがモードと違う場合は、問題として挙げる。",
        "",
        "出力は次の形式のJSONだけを出すこと。前置き・解説・コードフェンスは一切付けない。",
        "issues",
        "問題1",
        "問題2",
    ].join("\n")
}

/// 原本 REFINE_SYSTEM_PROMPT
fn refine_system_prompt() -> String {
    [
        "あなたはプロンプト設計の専門家です。完成プロンプトの下書きと、その検査で見つかった問題リストを受け取り、問題だけを直した完成プロンプトの全文を作成します。",
        "",
        "ルール:",
        "- 指摘された問題はすべて直す。それ以外の部分は、意味・条件・強さを変えずにそのまま活かす。",
        "- 回答で決まった条件を落としたり、別の内容に改変したりしない。検査で指摘されていない新しい条件を足さない。",
        "- AIあるある対策の中身（定型表現・誇張・抽象語の排除など）は弱めない・落とさない。下書きの形式と、依頼の用途に合った形を保ち、定型の見出し構成や定型の冒頭文に戻さない。",
        "- プレースホルダと差し替え項目の形は保つ。新しい事実（実績、数字、固有名詞など）を勝手に作らない。",
        "- 完成プロンプト自体を冗長にしない。同じことを2回言わない。",
        "- 出力言語モード（ユーザーメッセージで指定される）を維持する。直しの過程で、フレームの言語や「やりたいこと」の引用の扱いを勝手に変えない。",
        "",
        "出力は直した完成プロンプトの本文だけ。前置き・解説・コードフェンスは付けない。",
    ].join("\n")
}

/// 原本 REVISE_SYSTEM_PROMPT
fn revise_system_prompt_base() -> String {
    [
        "あなたはプロンプト編集の専門家です。ユーザーが使う「完成プロンプト」を、修正指示どおりに書き直します。",
        "",
        "ルール:",
        "- 既存の条件・対策（AIあるあるの排除と、詰めの指定）は、その中身（意図）を弱めない・落とさない。文言や並びを整えるのはよいが、対策そのものを削除・無効化しない。修正指示と既存の対策が矛盾する場合は、対策側を優先する。",
        "- 書き直しの結果を、定型の見出し構成や定型の冒頭文に寄せない。現在のプロンプトの形式と、依頼の用途に合った形を保つ（修正指示で形式の変更を求められた場合を除く）。",
        "- 書き直し後も、受け取るAIが誤解なく実行できる形を崩さない: 指示は宣言的で曖昧さのない文にし、条件は列挙で区切り、対象・制約・完成条件が判別できる構造を保つ。情緒的な言い回しや読み物としての流れのために、指示をぼやけさせない。",
        "- 修正指示に無い部分は、意味を変えずにそのまま残す。元の「やりたいこと」の趣旨は変えない。",
        "- 新しい事実（実績、数字、固有名詞など）を勝手に作らない。必要な場合はプレースホルダと差し替え項目の形を保つ。",
        "",
        "出力は書き直した完成プロンプトの本文だけ。前置き・解説・コードフェンスは付けない。",
    ].join("\n")
}

/// 原本 REVISE_KEEP_LANGUAGE_DIRECTIVE
fn revise_keep_language_directive() -> String {
    [
        "出力言語:",
        "- 出力言語は現在のプロンプトの言語に合わせること。現在のプロンプトが英語主体なら英語のまま、日本語主体なら日本語のまま書き直し、言語を勝手に切り替えない。フレームと言語の引用の扱いも、現在のプロンプトの流儀を保つ。",
    ].join("\n")
}

/// 原本 SYNTHESIZE_LANG_DIRECTIVES.ja
fn synthesize_lang_directive_ja() -> String {
    [
        "出力言語（日本語モード）:",
        "- 完成プロンプトは日本語で書くこと。「やりたいこと」も回答も、日本語のまま扱う。",
    ]
    .join("\n")
}

/// 原本 SYNTHESIZE_LANG_DIRECTIVES.en
fn synthesize_lang_directive_en() -> String {
    [
        "OUTPUT LANGUAGE — ENGLISH MODE:",
        "- Write the entire finished prompt in English: the task statement, instructions, conditions, prohibitions, completion criteria, and the replacement-item list.",
        "- The user's request (their \"want\") is given in Japanese. Translate it into English and use the translation as the task statement in the finished prompt. Do not quote the Japanese original.",
        "- If the deliverable itself must be in Japanese (for example Japanese copywriting or a Japanese self-PR), state that requirement explicitly in English inside the prompt, e.g. \"The deliverable must be written in Japanese.\"",
        "- Keep Japanese only for proper nouns or quoted terms that would lose their meaning in translation.",
    ].join("\n")
}

/// 原本 SYNTHESIZE_LANG_DIRECTIVES.hybrid
fn synthesize_lang_directive_hybrid() -> String {
    [
        "OUTPUT LANGUAGE — HYBRID MODE (English frame, original request):",
        "- Write the frame of the finished prompt — instructions, conditions, prohibitions, and completion criteria — in English.",
        "- Quote the user's request (their \"want\") verbatim in the original Japanese. Do not translate it and do not paraphrase it.",
        "- Conditions that turn on Japanese-specific nuance (writing style and tone, honorifics/keigo, the intended readers of a Japanese deliverable, Japanese wording choices) stay in Japanese, exactly where that nuance matters.",
        "- When the deliverable is a Japanese text, state \"The deliverable must be written in Japanese.\" in the English frame, and keep the nuance conditions in Japanese.",
    ].join("\n")
}

/// 原本 REVISE_LANG_DIRECTIVES.ja
fn revise_lang_directive_ja() -> String {
    [
        "出力言語（日本語モード）:",
        "- 書き直した完成プロンプトは日本語で書くこと。",
    ]
    .join("\n")
}

/// 原本 REVISE_LANG_DIRECTIVES.en
fn revise_lang_directive_en() -> String {
    [
        "OUTPUT LANGUAGE — ENGLISH MODE:",
        "- Write the entire revised prompt in English. If the current prompt is in Japanese, translate the whole prompt into English as part of the revision, keeping every condition and requirement intact.",
    ].join("\n")
}

/// 原本 REVISE_LANG_DIRECTIVES.hybrid
fn revise_lang_directive_hybrid() -> String {
    [
        "OUTPUT LANGUAGE — HYBRID MODE (English frame, original request):",
        "- Write the frame of the revised prompt — instructions, conditions, prohibitions, and completion criteria — in English.",
        "- Keep the user's request quoted verbatim in the original Japanese; do not translate it.",
        "- Conditions that turn on Japanese-specific nuance (writing style and tone, honorifics/keigo, the intended readers of a Japanese deliverable) stay in Japanese.",
    ].join("\n")
}

// ================================================================ ユーザーキー
// 原本: lib/one-prompter/one-prompter-user-key.ts

/// bot_kv の名前空間（原本 USER_KEY_NAMESPACE）。
pub const USER_KEY_NAMESPACE: &str = "oneprompter_user_keys";

/// 保存形式（原本 StoredUserKey）。平文は tail の末尾4文字しか残さない。
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StoredUserKey {
    pub v: u32,
    /// AES-256-GCM の IV（base64）。
    pub iv: String,
    /// GCM 認証タグ（base64）。
    pub tag: String,
    /// 暗号文（base64）。
    pub data: String,
    /// マスク表示用の末尾4文字。
    pub tail: String,
    #[serde(rename = "updatedAt")]
    pub updated_at: i64,
}

impl StoredUserKey {
    pub fn to_json(&self) -> Value {
        serde_json::to_value(self).unwrap_or(Value::Null)
    }
}

/// 表示用メタ情報（原本 loadUserApiKeyMeta の戻り）。
#[derive(Debug, Clone, PartialEq)]
pub struct UserKeyMeta {
    pub tail: String,
    pub updated_at: i64,
}

/// 原本 userKeySecret: env ONE_PROMPTER_KEY_SECRET（trim 済み非空のみ）。
pub fn user_key_secret(config: &Config) -> Option<String> {
    config
        .one_prompter_key_secret
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
}

/// 原本 isUserKeyEnabled: 暗号鍵 env と Bot API の両方が必要。
pub fn is_user_key_enabled(config: &Config) -> bool {
    user_key_secret(config).is_some() && config.is_bot_api_configured()
}

/// 原本 encryptionKey: SHA-256(secret) の 32 バイト。
fn encryption_key(secret: &str) -> [u8; 32] {
    let mut hasher = Sha256::new();
    hasher.update(secret.as_bytes());
    hasher.finalize().into()
}

fn random_bytes(n: usize) -> Option<Vec<u8>> {
    use std::io::Read;
    let mut buf = vec![0u8; n];
    std::fs::File::open("/dev/urandom")
        .ok()?
        .read_exact(&mut buf)
        .ok()?;
    Some(buf)
}

/// JS の slice(-4) 相当（末尾4文字。文字単位）。
fn last4(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let start = chars.len().saturating_sub(4);
    chars[start..].iter().collect()
}

/// 原本 encryptApiKey（IV は 12 バイト乱数、updatedAt は呼び出し時刻）。
pub fn encrypt_api_key(api_key: &str, secret: &str, now_ms: i64) -> Option<StoredUserKey> {
    encrypt_api_key_with_iv(api_key, secret, &random_bytes(12)?, now_ms)
}

fn encrypt_api_key_with_iv(
    api_key: &str,
    secret: &str,
    iv: &[u8],
    now_ms: i64,
) -> Option<StoredUserKey> {
    if iv.len() != 12 {
        return None;
    }
    let key = encryption_key(secret);
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key));
    // aes-gcm クレートは認証タグを暗号文の末尾に付ける。原本の保存形式
    // （data と tag を分ける）に合わせて末尾16バイトを tag として切り出す。
    let sealed = cipher
        .encrypt(Nonce::from_slice(iv), Payload::from(api_key.as_bytes()))
        .ok()?;
    if sealed.len() < 16 {
        return None;
    }
    let (data, tag) = sealed.split_at(sealed.len() - 16);
    Some(StoredUserKey {
        v: 1,
        iv: BASE64_STANDARD.encode(iv),
        tag: BASE64_STANDARD.encode(tag),
        data: BASE64_STANDARD.encode(data),
        tail: last4(api_key),
        updated_at: now_ms,
    })
}

/// 原本 decryptApiKey。復号できなければ None。
pub fn decrypt_api_key(stored: &StoredUserKey, secret: &str) -> Option<String> {
    let iv = BASE64_STANDARD.decode(&stored.iv).ok()?;
    let tag = BASE64_STANDARD.decode(&stored.tag).ok()?;
    let data = BASE64_STANDARD.decode(&stored.data).ok()?;
    if iv.len() != 12 || tag.len() != 16 {
        return None;
    }
    let key = encryption_key(secret);
    let cipher = Aes256Gcm::new(Key::<Aes256Gcm>::from_slice(&key));
    let mut sealed = data;
    sealed.extend_from_slice(&tag);
    let plain = cipher
        .decrypt(Nonce::from_slice(&iv), Payload::from(sealed.as_slice()))
        .ok()?;
    let key_text = String::from_utf8(plain).ok()?;
    if key_text.is_empty() {
        None
    } else {
        Some(key_text)
    }
}

/// 原本 isStoredUserKey の検証つきで保存値を取り出す。
pub fn parse_stored_user_key(raw: &Value) -> Option<StoredUserKey> {
    let obj = raw.as_object()?;
    if obj.get("v").and_then(|v| v.as_u64()) != Some(1) {
        return None;
    }
    let get = |name: &str| obj.get(name).and_then(|v| v.as_str()).map(str::to_string);
    Some(StoredUserKey {
        v: 1,
        iv: get("iv")?,
        tag: get("tag")?,
        data: get("data")?,
        tail: get("tail")?,
        updated_at: obj
            .get("updatedAt")
            .and_then(|v| v.as_f64())
            .map(|n| n as i64)
            .unwrap_or(0),
    })
}

/// 原本 validateUserApiKey: trim 後 8〜200 字、空白・制御文字なし。
pub fn validate_user_api_key(value: Option<&Value>) -> Option<String> {
    let key = value?.as_str()?.trim();
    let len = utf16_len(key);
    if !(8..=200).contains(&len) {
        return None;
    }
    if key
        .chars()
        .any(|c| c.is_whitespace() || ('\u{0}'..='\u{1f}').contains(&c) || c == '\u{7f}')
    {
        return None;
    }
    Some(key.to_string())
}

/// 原本 maskUserApiKey。
pub fn mask_user_api_key(api_key: &str) -> String {
    format!("••••{}", last4(api_key))
}

/// 原本 maskFromTail。
pub fn mask_from_tail(tail: &str) -> String {
    format!("••••{tail}")
}

/// 原本 loadUserApiKey。未登録・読めない・機能無効なら None。
pub async fn load_user_api_key(
    client: Option<&BotApiClient>,
    config: &Config,
    owner_key: &str,
) -> Option<String> {
    let material = user_key_secret(config)?;
    if !config.is_bot_api_configured() {
        return None;
    }
    let client = client?;
    let raw = client.kv_get(USER_KEY_NAMESPACE, owner_key).await.ok()??;
    let stored = parse_stored_user_key(&raw)?;
    decrypt_api_key(&stored, &material)
}

/// 原本 loadUserApiKeyMeta。復号はしない。
pub async fn load_user_api_key_meta(
    client: Option<&BotApiClient>,
    config: &Config,
    owner_key: &str,
) -> Option<UserKeyMeta> {
    if !config.is_bot_api_configured() {
        return None;
    }
    let client = client?;
    let raw = client.kv_get(USER_KEY_NAMESPACE, owner_key).await.ok()??;
    let stored = parse_stored_user_key(&raw)?;
    Some(UserKeyMeta {
        tail: stored.tail,
        updated_at: stored.updated_at,
    })
}

/// 原本 saveUserApiKey。
pub async fn save_user_api_key(
    client: Option<&BotApiClient>,
    config: &Config,
    owner_key: &str,
    api_key: &str,
    now_ms: i64,
) -> bool {
    let Some(material) = user_key_secret(config) else {
        return false;
    };
    if !config.is_bot_api_configured() {
        return false;
    }
    let Some(client) = client else { return false };
    let Some(stored) = encrypt_api_key(api_key, &material, now_ms) else {
        return false;
    };
    client
        .kv_set(USER_KEY_NAMESPACE, owner_key, stored.to_json())
        .await
        .is_ok()
}

/// 原本 deleteUserApiKey（ベストエフォート）。
pub async fn delete_user_api_key(client: Option<&BotApiClient>, config: &Config, owner_key: &str) {
    if !config.is_bot_api_configured() {
        return;
    }
    if let Some(client) = client {
        let _ = client.kv_delete(USER_KEY_NAMESPACE, owner_key).await;
    }
}

// ================================================================ DeepAI / server
// 原本: lib/one-prompter/one-prompter-server.ts + lib/deepai-code.ts の chat 相当

/// 原本 DEEPAI_DEFAULT_MODEL。
pub const DEEPAI_DEFAULT_MODEL: &str = "muse-ember";
const DEEPAI_REQUEST_TIMEOUT: Duration = Duration::from_secs(30);
/// 合成後の自己検証と直しの各呼び出しの上限時間（原本 VERIFY_TIMEOUT_MS）。
const VERIFY_TIMEOUT: Duration = Duration::from_millis(15_000);
/// 課金レーン版数の探査順（原本 LANE_CANDIDATES）。
const LANE_CANDIDATES: [&str; 7] = ["4", "5", "6", "8", "12", "3", "2"];
const DEEPAI_USER_AGENT: &str = "AGO-BOT/deepai-code-route";
const SYSTEM_FALLBACK: &str =
    "あなたはDiscord上の親切なアシスタントです。日本語で簡潔かつ正確に回答してください。";

static LANE_CACHE: Mutex<Option<String>> = Mutex::new(None);

/// 原本 onePrompterModel: env ONE_PROMPTER_MODEL（trim 済み非空）か既定モデル。
pub fn one_prompter_model(config: &Config) -> String {
    config
        .one_prompter_model
        .as_deref()
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .unwrap_or(DEEPAI_DEFAULT_MODEL)
        .to_string()
}

/// マシン指紋（原本 machineFingerprint: 生 ID は送らず sha256 hex のみ）。
fn machine_fingerprint() -> String {
    for path in ["/sys/class/dmi/id/product_uuid", "/etc/machine-id"] {
        if let Ok(raw) = std::fs::read_to_string(path) {
            let cleaned: String = raw
                .chars()
                .filter(|c| !c.is_whitespace())
                .collect::<String>()
                .to_lowercase();
            if !cleaned.is_empty() {
                let mut hasher = Sha256::new();
                hasher.update(cleaned.as_bytes());
                return format!("{:x}", hasher.finalize());
            }
        }
    }
    String::new()
}

fn deepai_instance_id() -> String {
    static INSTANCE: Mutex<Option<String>> = Mutex::new(None);
    let mut guard = INSTANCE.lock().unwrap();
    if let Some(id) = guard.as_ref() {
        return id.clone();
    }
    let id = random_bytes(16)
        .map(|bytes| bytes.iter().map(|b| format!("{b:02x}")).collect::<String>())
        .unwrap_or_default();
    *guard = Some(id.clone());
    id
}

/// 原本 isFree: theosPerRequest が数値として読めて 0 のときだけ free。
fn is_free_model(theos_per_request: Option<&Value>) -> bool {
    let text = match theos_per_request {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Number(n)) => n.to_string(),
        _ => return false,
    };
    if text.is_empty() {
        return false;
    }
    text.parse::<f64>().map(|v| v == 0.0).unwrap_or(false)
}

#[derive(Debug, Clone, PartialEq)]
pub struct DeepaiModel {
    pub id: String,
    pub name: String,
    pub supports_images: bool,
}

/// 原本 parseModels: free ティアのみ、openai-responses は除外、id 昇順。
pub fn parse_deepai_models(payload: &Value) -> Vec<DeepaiModel> {
    let raw = if let Some(arr) = payload.as_array() {
        arr.clone()
    } else {
        payload
            .get("data")
            .or_else(|| payload.get("models"))
            .and_then(|v| v.as_array().cloned())
            .unwrap_or_default()
    };
    let mut models = Vec::new();
    for item in &raw {
        let Some(record) = item.as_object() else {
            continue;
        };
        let id = record
            .get("id")
            .and_then(|v| v.as_str())
            .map(str::trim)
            .unwrap_or("");
        if id.is_empty() {
            continue;
        }
        if record
            .get("api")
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_lowercase())
            .as_deref()
            == Some("openai-responses")
        {
            continue;
        }
        if !is_free_model(record.get("theosPerRequest")) {
            continue;
        }
        let inputs = record.get("input").and_then(|v| v.as_array());
        let supports_images = inputs
            .map(|list| {
                list.iter().any(|value| {
                    matches!(
                        value.as_str().map(|s| s.to_lowercase()).as_deref(),
                        Some("image") | Some("images") | Some("vision")
                    )
                })
            })
            .unwrap_or(false);
        models.push(DeepaiModel {
            id: id.to_string(),
            name: record
                .get("name")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
                .unwrap_or(id)
                .to_string(),
            supports_images,
        });
    }
    models.sort_by(|a, b| a.id.cmp(&b.id));
    models
}

/// 原本 extractContent: choices[0].message.content（文字列 or text パーツ配列）。
pub fn extract_deepai_content(data: &Value) -> String {
    let Some(choices) = data.get("choices").and_then(|v| v.as_array()) else {
        return String::new();
    };
    let Some(first) = choices.first() else {
        return String::new();
    };
    match first.get("message").and_then(|m| m.get("content")) {
        Some(Value::String(s)) => s.trim().to_string(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|part| part.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join("\n")
            .trim()
            .to_string(),
        _ => String::new(),
    }
}

/// chat/completions のリクエストボディ（原本 deepaiChatCompletion の payload）。
/// 先頭が system/developer でなければ SYSTEM_FALLBACK を補う（ensureSystemMessage）。
pub fn build_chat_request_body(model: &str, messages: &[ChatMessage], max_tokens: u32) -> Value {
    let mut msgs: Vec<Value> = messages
        .iter()
        .map(|m| json!({ "role": m.role, "content": m.content }))
        .collect();
    let has_system = messages
        .first()
        .map(|m| {
            let role = m.role.to_lowercase();
            role == "system" || role == "developer"
        })
        .unwrap_or(false);
    if !has_system {
        msgs.insert(0, json!({ "role": "system", "content": SYSTEM_FALLBACK }));
    }
    json!({
        "model": model,
        "messages": msgs,
        "max_tokens": max_tokens,
        "stream": false,
    })
}

/// DeepAI 呼び出しの失敗（本文やキーは含めない）。
#[derive(Debug)]
pub struct DeepAiError(pub String);

impl std::fmt::Display for DeepAiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for DeepAiError {}

struct DeepAiClient {
    http: reqwest::Client,
    base_url: String,
    api_key: String,
}

impl DeepAiClient {
    fn new(config: &Config, api_key: &str, timeout: Duration) -> Result<Self, DeepAiError> {
        let http = reqwest::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| DeepAiError(format!("client build failed: {e}")))?;
        Ok(Self {
            http,
            base_url: config.deepai_base_url(),
            api_key: api_key.to_string(),
        })
    }

    async fn request_json(
        &self,
        method: &str,
        path: &str,
        lane: Option<&str>,
        body: Option<&Value>,
    ) -> Result<(u16, Value), DeepAiError> {
        let mut request = match method {
            "GET" => self.http.get(format!("{}{path}", self.base_url)),
            _ => self.http.post(format!("{}{path}", self.base_url)),
        };
        request = request
            .header("Api-Key", &self.api_key)
            .header("User-Agent", DEEPAI_USER_AGENT)
            .header("X-DeepAI-Code-Instance", deepai_instance_id())
            .header(reqwest::header::CONTENT_TYPE, "application/json");
        let fingerprint = machine_fingerprint();
        if !fingerprint.is_empty() {
            request = request.header("X-DeepAI-Code-Machine", fingerprint);
        }
        if let Some(lane) = lane {
            request = request.header("X-DeepAI-Code-Theos", lane);
        }
        if let Some(body) = body {
            request = request.json(body);
        }
        let response = request
            .send()
            .await
            .map_err(|e| DeepAiError(format!("DeepAI request failed: {e}")))?;
        let status = response.status().as_u16();
        let data: Value = response.json().await.unwrap_or(Value::Null);
        Ok((status, data))
    }

    /// 原本 resolveLane: キャッシュ済みレーンを試し、426 なら候補を探査する。
    async fn resolve_lane(&self) -> Result<(String, Vec<DeepaiModel>), DeepAiError> {
        let cached = LANE_CACHE.lock().unwrap().clone();
        if let Some(lane) = cached {
            let (status, data) = self
                .request_json("GET", "/deepai_code/models", Some(&lane), None)
                .await?;
            if status != 426 {
                if status >= 400 {
                    return Err(DeepAiError(format!("DeepAI Code API error {status}")));
                }
                return Ok((lane, parse_deepai_models(&data)));
            }
            *LANE_CACHE.lock().unwrap() = None;
        }
        for candidate in LANE_CANDIDATES {
            let (status, data) = self
                .request_json("GET", "/deepai_code/models", Some(candidate), None)
                .await?;
            if status == 426 {
                continue;
            }
            if status >= 400 {
                return Err(DeepAiError(format!("DeepAI Code API error {status}")));
            }
            *LANE_CACHE.lock().unwrap() = Some(candidate.to_string());
            return Ok((candidate.to_string(), parse_deepai_models(&data)));
        }
        Err(DeepAiError(
            "DeepAI Codeの課金レーン版数を特定できませんでした。".to_string(),
        ))
    }

    /// 原本 deepaiChatCompletion + deepaiChat: 1回実行して本文を返す。
    /// free ティアでないモデルは目録で確認してから弾く（フェイルクローズ）。
    async fn chat(
        &self,
        model: &str,
        messages: &[ChatMessage],
        max_tokens: u32,
    ) -> Result<String, DeepAiError> {
        let (lane, models) = self.resolve_lane().await?;
        if models.is_empty() {
            return Err(DeepAiError(
                "DeepAI Codeのモデル一覧を確認できないため、実行できませんでした。".to_string(),
            ));
        }
        if !models.iter().any(|m| m.id == model) {
            return Err(DeepAiError(format!(
                "モデル {model} は AGO では使えません（free ティアのみ利用可）。"
            )));
        }
        let payload = build_chat_request_body(model, messages, max_tokens);
        let (status, data) = self
            .request_json(
                "POST",
                "/deepai_code/chat/completions",
                Some(&lane),
                Some(&payload),
            )
            .await?;
        let data = if status == 426 {
            *LANE_CACHE.lock().unwrap() = None;
            let (lane2, _) = self.resolve_lane().await?;
            let (status2, data2) = self
                .request_json(
                    "POST",
                    "/deepai_code/chat/completions",
                    Some(&lane2),
                    Some(&payload),
                )
                .await?;
            if status2 >= 400 {
                return Err(DeepAiError(format!("DeepAI Code API error {status2}")));
            }
            data2
        } else if status >= 400 {
            return Err(DeepAiError(format!("DeepAI Code API error {status}")));
        } else {
            data
        };
        if !data.is_object() {
            return Err(DeepAiError("DeepAI Codeの応答形式が不正です。".to_string()));
        }
        let content = extract_deepai_content(&data);
        if content.is_empty() {
            return Err(DeepAiError(
                "DeepAI Code の応答に回答本文がありませんでした。".to_string(),
            ));
        }
        Ok(content)
    }
}

/// 原本 deepaiChatForOnePrompter。api_key が渡された場合はそのキーだけを使う。
/// think は互換のため受け取るが生成には使わない（原本どおり）。
pub async fn deepai_chat_for_one_prompter(
    config: &Config,
    messages: &[ChatMessage],
    max_tokens: u32,
    timeout: Duration,
    _think: Option<&Value>,
    api_key: Option<&str>,
) -> Result<String, DeepAiError> {
    let key = api_key
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .map(str::to_string)
        .or_else(|| config.deepai_api_key().map(str::to_string))
        .ok_or_else(|| DeepAiError("DEEPAI_API_KEY が設定されていません。".to_string()))?;
    let client = DeepAiClient::new(config, &key, timeout)?;
    client
        .chat(&one_prompter_model(config), messages, max_tokens)
        .await
}

/// 原本 generateQuestionsWithLlm。形式が崩れたら1回だけ組み直す。
pub async fn generate_questions_with_llm(
    config: &Config,
    rough: &str,
    count_value: Option<&Value>,
    think: Option<&Value>,
    api_key: Option<&str>,
) -> Option<Vec<LlmQuestion>> {
    let count = resolve_question_count(count_value);
    let first = deepai_chat_for_one_prompter(
        config,
        &build_questions_messages(rough, count),
        1400,
        DEEPAI_REQUEST_TIMEOUT,
        think,
        api_key,
    )
    .await
    .ok()?;
    if let Some(parsed) = parse_questions_json(&first, count) {
        return Some(parsed);
    }
    let second = deepai_chat_for_one_prompter(
        config,
        &build_questions_retry_messages(rough, count),
        1400,
        DEEPAI_REQUEST_TIMEOUT,
        think,
        api_key,
    )
    .await
    .ok()?;
    parse_questions_json(&second, count)
}

/// 原本 generateFollowupQuestionsWithLlm。空配列は「深掘りなし」の正常系。
pub async fn generate_followup_questions_with_llm(
    config: &Config,
    rough: &str,
    answers: &[LlmAnswer],
    think: Option<&Value>,
    api_key: Option<&str>,
) -> Option<Vec<LlmQuestion>> {
    let asked: Vec<String> = answers.iter().map(|a| a.question.clone()).collect();
    let first = deepai_chat_for_one_prompter(
        config,
        &build_followup_messages(rough, answers),
        700,
        DEEPAI_REQUEST_TIMEOUT,
        think,
        api_key,
    )
    .await
    .ok()?;
    if let Some(parsed) = parse_followup_questions_json(&first, &asked) {
        return Some(parsed);
    }
    let second = deepai_chat_for_one_prompter(
        config,
        &build_followup_retry_messages(rough, answers),
        700,
        DEEPAI_REQUEST_TIMEOUT,
        think,
        api_key,
    )
    .await
    .ok()?;
    parse_followup_questions_json(&second, &asked)
}

/// 原本 synthesizeWithLlm: 下書き生成 → 自己検証 → 問題があれば1回だけ直し。
/// 検証・直しの失敗では下書きをそのまま返す。
pub async fn synthesize_with_llm(
    config: &Config,
    rough: &str,
    answers: &[LlmAnswer],
    lang_value: Option<&Value>,
    think: Option<&Value>,
    api_key: Option<&str>,
) -> Option<String> {
    let lang = resolve_prompt_lang(lang_value);
    let raw = deepai_chat_for_one_prompter(
        config,
        &build_synthesize_messages(rough, answers, lang),
        1800,
        DEEPAI_REQUEST_TIMEOUT,
        think,
        api_key,
    )
    .await
    .ok()?;
    let draft = clean_synthesized_prompt(&raw)?;

    let issues = match deepai_chat_for_one_prompter(
        config,
        &build_verify_messages(rough, answers, &draft, lang),
        800,
        VERIFY_TIMEOUT,
        think,
        api_key,
    )
    .await
    {
        Ok(verify_raw) => parse_verification_json(&verify_raw),
        Err(_) => return Some(draft),
    };
    let Some(issues) = issues else {
        return Some(draft);
    };
    if issues.is_empty() {
        return Some(draft);
    }
    match deepai_chat_for_one_prompter(
        config,
        &build_refine_messages(rough, answers, &draft, &issues, lang),
        2400,
        VERIFY_TIMEOUT,
        think,
        api_key,
    )
    .await
    {
        Ok(refined_raw) => Some(clean_synthesized_prompt(&refined_raw).unwrap_or(draft)),
        Err(_) => Some(draft),
    }
}

/// 原本 reviseWithLlm。lang 指定時はそのモード、未指定なら現在の言語に合わせる。
pub async fn revise_with_llm(
    config: &Config,
    prompt: &str,
    instruction: &str,
    lang_value: Option<&Value>,
    lang_present: bool,
    think: Option<&Value>,
    api_key: Option<&str>,
) -> Option<String> {
    let lang = if lang_present {
        Some(resolve_prompt_lang(lang_value))
    } else {
        None
    };
    let raw = deepai_chat_for_one_prompter(
        config,
        &build_revise_messages(prompt, instruction, lang),
        2400,
        DEEPAI_REQUEST_TIMEOUT,
        think,
        api_key,
    )
    .await
    .ok()?;
    clean_synthesized_prompt(&raw)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config_with(pairs: &[(&str, &str)]) -> Config {
        Config::from_pairs(pairs.iter().map(|(k, v)| (*k, *v)))
    }

    #[test]
    fn resolvers_round_to_defaults() {
        assert_eq!(resolve_question_count(Some(&json!(3))), 3);
        assert_eq!(resolve_question_count(Some(&json!(8))), 8);
        assert_eq!(resolve_question_count(Some(&json!(4))), 5);
        assert_eq!(resolve_question_count(Some(&json!("5"))), 5);
        assert_eq!(resolve_question_count(None), 5);
        assert_eq!(resolve_prompt_lang(Some(&json!("en"))), PromptLang::En);
        assert_eq!(resolve_prompt_lang(Some(&json!("xx"))), PromptLang::Hybrid);
        assert_eq!(resolve_prompt_lang(None), PromptLang::Hybrid);
        assert!(resolve_think(Some(&json!(true))));
        assert!(!resolve_think(Some(&json!("true"))));
        assert!(!resolve_think(None));
    }

    #[test]
    fn validate_rough_and_answers() {
        assert_eq!(
            validate_rough(Some(&json!("  したい  "))).as_deref(),
            Some("したい")
        );
        assert_eq!(validate_rough(Some(&json!("   "))), None);
        assert_eq!(validate_rough(Some(&json!(42))), None);
        let long = "あ".repeat(501);
        assert_eq!(validate_rough(Some(&json!(long))), None);
        let ok = vec![LlmAnswer {
            question: "q".into(),
            answer: "a".into(),
        }];
        assert_eq!(
            validate_answers(Some(&json!([{ "question": " q ", "answer": " a " }]))),
            Some(ok)
        );
        assert_eq!(validate_answers(Some(&json!([]))), None);
        assert_eq!(validate_answers(Some(&json!([{ "question": "q" }]))), None);
        let too_many: Vec<Value> = (0..12)
            .map(|i| json!({ "question": format!("q{i}"), "answer": "a" }))
            .collect();
        assert_eq!(validate_answers(Some(&Value::Array(too_many))), None);
        assert_eq!(both_answer_text("A", "B"), "どちらも（「A」と「B」の両方）");
        assert_eq!(
            pending_answer_text("A", "B"),
            "検討中（「A」と「B」で迷っている）"
        );
        assert_eq!(DEFERRED_ANSWER_TEXT, "保留（今は決めない）");
    }

    #[test]
    fn validate_prompt_and_instruction() {
        assert_eq!(
            validate_prompt_input(Some(&json!(" p "))).as_deref(),
            Some("p")
        );
        assert_eq!(validate_prompt_input(Some(&json!(""))), None);
        let ok200 = "x".repeat(200);
        assert_eq!(
            validate_revise_instruction(Some(&json!(ok200))).map(|s| s.len()),
            Some(200)
        );
        assert_eq!(
            validate_revise_instruction(Some(&json!("x".repeat(201)))),
            None
        );
    }

    #[test]
    fn parse_questions_json_variants() {
        let text = r#"{"questions":[{"question":"目的は？","options":["A","B"]},{"question":"形は？","options":["C","D"]},{"question":"量は？","options":["E","F"]}]}"#;
        let parsed = parse_questions_json(text, 5).unwrap();
        assert_eq!(parsed.len(), 3);
        assert_eq!(parsed[0].options, ["A", "B"]);
        // フェンスつき・前置きつきでも読む。
        let fenced = format!("```json\n{text}\n```");
        assert!(parse_questions_json(&fenced, 5).is_some());
        // 件数不足・選択肢重複・選択肢3つは None。
        let two = r#"{"questions":[{"question":"q","options":["A","B"]},{"question":"q2","options":["C","D"]}]}"#;
        assert_eq!(parse_questions_json(two, 5), None);
        let dup = r#"{"questions":[{"question":"q","options":["A","A"]},{"question":"q2","options":["C","D"]},{"question":"q3","options":["E","F"]}]}"#;
        assert_eq!(parse_questions_json(dup, 5), None);
        assert_eq!(parse_questions_json("not json", 5), None);
        // count=3 では 3問ちょうど。
        assert!(parse_questions_json(text, 3).is_some());
        assert_eq!(parse_questions_json(text, 8).unwrap().len(), 3);
    }

    #[test]
    fn parse_followup_filters_duplicates_and_bad_items() {
        let text = r#"{"questions":[{"question":"既出？","options":["A","B"]},{"question":"壊れ","options":["A"]},{"question":"新規は？","options":["C","D"]}]}"#;
        let parsed = parse_followup_questions_json(text, &["既出".to_string()]).unwrap();
        assert_eq!(parsed.len(), 1);
        assert_eq!(parsed[0].question, "新規は？");
        // 空配列は正常系。
        assert_eq!(
            parse_followup_questions_json(r#"{"questions":[]}"#, &[]),
            Some(vec![])
        );
        assert_eq!(parse_followup_questions_json("junk", &[]), None);
    }

    #[test]
    fn parse_verification_and_clean() {
        assert_eq!(
            parse_verification_json(r#"{"issues":["問題1","", "問題2"]}"#),
            Some(vec!["問題1".to_string(), "問題2".to_string()])
        );
        assert_eq!(parse_verification_json(r#"{"issues":[]}"#), Some(vec![]));
        assert_eq!(parse_verification_json(r#"{"issues":"x"}"#), None);
        assert_eq!(parse_verification_json("junk"), None);
        assert_eq!(
            clean_synthesized_prompt("  本文  ").as_deref(),
            Some("本文")
        );
        assert_eq!(
            clean_synthesized_prompt("```markdown\n本文\n```").as_deref(),
            Some("本文")
        );
        assert_eq!(clean_synthesized_prompt("   "), None);
    }

    #[test]
    fn message_builders_shape() {
        let answers = vec![LlmAnswer {
            question: "q".into(),
            answer: "a".into(),
        }];
        let msgs = build_questions_messages("テストしたい", 5);
        assert_eq!(msgs[0].role, "system");
        assert!(
            msgs[0].content.contains("質問は3〜5個"),
            "{}",
            msgs[0].content
        );
        assert_eq!(
            msgs[1].content,
            "ユーザーの「やりたいこと」は次の一文です。\n\nテストしたい"
        );
        let msgs = build_questions_messages("x", 3);
        assert!(msgs[0].content.contains("質問は3個"));
        let msgs = build_synthesize_messages("したい", &answers, PromptLang::Hybrid);
        assert!(msgs[0].content.contains("HYBRID MODE"));
        assert_eq!(
            msgs[1].content,
            "やりたいこと:\nしたい\n\n二択質問への回答:\n- q → a"
        );
        let msgs = build_revise_messages("p", "i", None);
        assert!(msgs[0]
            .content
            .contains("現在のプロンプトの言語に合わせること"));
        let msgs = build_revise_messages("p", "i", Some(PromptLang::Ja));
        assert!(msgs[0].content.contains("日本語モード"));
        let msgs = build_verify_messages("r", &answers, "d", PromptLang::En);
        assert!(msgs[1].content.contains("出力言語モード: en"));
    }

    #[test]
    fn user_key_validation_and_mask() {
        assert_eq!(
            validate_user_api_key(Some(&json!("  sk-12345678  "))).as_deref(),
            Some("sk-12345678")
        );
        assert_eq!(validate_user_api_key(Some(&json!("short"))), None);
        assert_eq!(validate_user_api_key(Some(&json!("has space key"))), None);
        assert_eq!(validate_user_api_key(Some(&json!(123))), None);
        assert_eq!(mask_user_api_key("sk-12345678"), "••••5678");
        assert_eq!(mask_from_tail("5678"), "••••5678");
    }

    #[test]
    fn user_key_encrypt_round_trip_and_tamper() {
        let stored =
            encrypt_api_key_with_iv("sk-testkey-9999", "secret-material", &[7u8; 12], 1700)
                .unwrap();
        assert_eq!(stored.v, 1);
        assert_eq!(stored.tail, "9999");
        assert_eq!(stored.updated_at, 1700);
        // 平文は保存値のどこにも出ない。
        let json_text = stored.to_json().to_string();
        assert!(!json_text.contains("sk-testkey"), "{json_text}");
        assert_eq!(
            decrypt_api_key(&stored, "secret-material").as_deref(),
            Some("sk-testkey-9999")
        );
        // 鍵違い・改ざんは None。
        assert_eq!(decrypt_api_key(&stored, "other-secret"), None);
        let mut tampered = stored.clone();
        tampered.data = BASE64_STANDARD.encode(b"tampered-data");
        assert_eq!(decrypt_api_key(&tampered, "secret-material"), None);
        // 保存形式の検証。
        let parsed = parse_stored_user_key(&stored.to_json()).unwrap();
        assert_eq!(parsed, stored);
        assert_eq!(parse_stored_user_key(&json!({ "v": 2 })), None);
    }

    #[test]
    fn user_key_enabled_requires_secret_and_bot_api() {
        assert!(!is_user_key_enabled(&Config::default()));
        let only_secret = config_with(&[("ONE_PROMPTER_KEY_SECRET", "s")]);
        assert!(!is_user_key_enabled(&only_secret));
        let both = config_with(&[
            ("ONE_PROMPTER_KEY_SECRET", " s "),
            ("BOT_API_BASE_URL", "http://127.0.0.1:1"),
            ("BOT_API_KEY", "k"),
        ]);
        assert!(is_user_key_enabled(&both));
        assert_eq!(user_key_secret(&both).as_deref(), Some("s"));
    }

    #[test]
    fn deepai_models_and_content_parsing() {
        let payload = json!({ "data": [
            { "id": "b-model", "theosPerRequest": 0, "input": ["text"] },
            { "id": "a-model", "theosPerRequest": "0", "input": ["text", "image"] },
            { "id": "paid", "theosPerRequest": 3 },
            { "id": "resp", "theosPerRequest": 0, "api": "openai-responses" },
            { "id": "unknown-tier" }
        ]});
        let models = parse_deepai_models(&payload);
        assert_eq!(
            models.iter().map(|m| m.id.as_str()).collect::<Vec<_>>(),
            ["a-model", "b-model"]
        );
        assert!(models[0].supports_images);
        assert!(!models[1].supports_images);
        let data = json!({ "choices": [{ "message": { "content": "  回答  " } }] });
        assert_eq!(extract_deepai_content(&data), "回答");
        let parts = json!({ "choices": [{ "message": { "content": [{ "text": "a" }, { "text": "b" }] } }] });
        assert_eq!(extract_deepai_content(&parts), "a\nb");
        assert_eq!(extract_deepai_content(&json!({})), "");
    }

    #[test]
    fn chat_body_adds_fallback_system_only_when_missing() {
        let msgs = vec![ChatMessage::new("user", "hi".into())];
        let body = build_chat_request_body("muse-ember", &msgs, 100);
        assert_eq!(body["messages"][0]["role"], "system");
        assert_eq!(body["messages"][1]["content"], "hi");
        assert_eq!(body["max_tokens"], 100);
        assert_eq!(body["stream"], false);
        let msgs = vec![ChatMessage::new("system", "s".into())];
        let body = build_chat_request_body("muse-ember", &msgs, 100);
        assert_eq!(body["messages"].as_array().unwrap().len(), 1);
        assert_eq!(one_prompter_model(&Config::default()), "muse-ember");
        let custom = config_with(&[("ONE_PROMPTER_MODEL", " other-model ")]);
        assert_eq!(one_prompter_model(&custom), "other-model");
    }
}
