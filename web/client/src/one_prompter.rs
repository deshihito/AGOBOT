//! One Prompter の操作 UI（原本: web/app/one-prompter/OnePrompterClient.tsx）。
//!
//! やりたいこと → 二択質問（1問ずつ）→（LLM 経路のみ）深掘り → 完成
//! プロンプト。質問生成と合成は POST /api/one-prompter、失敗時は
//! ルールベース（prompter_core.rs）へその場で切り替える。
//!
//! サーバー描画済みの入力フェーズは DOM をそのまま引き継ぎ（入力中の
//! テキストを失わないため）、以降のフェーズはこのモジュールが描く。

use std::cell::RefCell;
use std::rc::Rc;

use js_sys::Array;
use serde_json::{json, Value};
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{spawn_local, JsFuture};
use web_sys::{
    Blob, BlobPropertyBag, Element, Event, HtmlAnchorElement, HtmlButtonElement,
    HtmlTextAreaElement, Url,
};

use crate::prompter_core::{
    both_answer_text, build_prompt, build_prompt_download, generate_questions,
    parse_followup_questions, parse_llm_questions, pending_answer_text, PromptAnswer,
    DEFAULT_PROMPT_LANG, DEFAULT_QUESTION_COUNT, DEFERRED_ANSWER_TEXT, MAX_ANSWER_CHARS,
    MAX_REVISE_INSTRUCTION_CHARS, MAX_ROUGH_LENGTH, QUESTION_COUNT_OPTIONS,
};
use crate::util::{closest_act, document, esc_html, fetch_json, query, window};

#[derive(Clone)]
struct UiOption {
    label: String,
    instruction: Option<String>,
}

#[derive(Clone)]
struct UiQuestion {
    slot: Option<String>,
    question: String,
    options: [UiOption; 2],
}

#[derive(Clone)]
struct UiAnswer {
    // 原本 UiAnswer の slot（合成では instruction だけを使うが型に合わせて保持）。
    #[allow(dead_code)]
    slot: Option<String>,
    question: String,
    label: String,
    instruction: String,
}

#[derive(Clone, Copy, PartialEq)]
enum Source {
    Llm,
    Rule,
}

#[derive(Clone)]
enum Phase {
    Input,
    LoadingQuestions,
    Questions {
        source: Source,
        category: String,
        round: u8,
        questions: Vec<UiQuestion>,
        index: usize,
        answers: Vec<UiAnswer>,
    },
    LoadingFollowups {
        // 原本 Phase 型に合わせて保持（表示には使わない）。
        #[allow(dead_code)]
        answers: Vec<UiAnswer>,
    },
    LoadingResult {
        #[allow(dead_code)]
        answers: Vec<UiAnswer>,
    },
    Result {
        answers: Vec<UiAnswer>,
        prompt: String,
        original_prompt: String,
    },
}

#[derive(Clone)]
struct OpState {
    rough: String,
    phase: Phase,
    copied: bool,
    question_count: usize,
    prompt_lang: String,
    think: bool,
    free_open: bool,
    free_draft: String,
    revise_draft: String,
    revising: bool,
    revise_note: String,
}

impl Default for OpState {
    fn default() -> Self {
        OpState {
            rough: String::new(),
            phase: Phase::Input,
            copied: false,
            question_count: DEFAULT_QUESTION_COUNT,
            prompt_lang: DEFAULT_PROMPT_LANG.to_string(),
            think: false,
            free_open: false,
            free_draft: String::new(),
            revise_draft: String::new(),
            revising: false,
            revise_note: String::new(),
        }
    }
}

/// JS の文字列長（UTF-16 コードユニット数）。原本の .length 表示用。
fn js_len(s: &str) -> usize {
    s.encode_utf16().count()
}

/// POST /api/one-prompter（原本 postOnePrompter）。失敗・非 2xx は None。
async fn post_one_prompter(payload: &Value) -> Option<Value> {
    match fetch_json("POST", "/api/one-prompter", Some(payload)).await {
        Ok((true, _, data)) => Some(data),
        _ => None,
    }
}

// ------------------------------------------------------------
// 描画
// ------------------------------------------------------------

fn render(panel: &Element, st: &OpState) {
    match &st.phase {
        Phase::Input => {
            let _ = panel.remove_attribute("aria-live");
            panel.set_inner_html(&input_html(st));
            // 再開始時は原本の autoFocus と同様にテキストエリアへ寄せる。
            if let Some(ta) = query(panel, "#op-input") {
                let ta: HtmlTextAreaElement = ta.dyn_into().expect("textarea");
                let _ = ta.focus();
            }
        }
        Phase::LoadingQuestions | Phase::LoadingFollowups { .. } => {
            let _ = panel.set_attribute("aria-live", "polite");
            panel.set_inner_html(&loading_html("質問を考えています…"));
        }
        Phase::LoadingResult { .. } => {
            let _ = panel.set_attribute("aria-live", "polite");
            panel.set_inner_html(&loading_html("プロンプトを仕上げています…"));
        }
        Phase::Questions {
            questions,
            index,
            round,
            ..
        } => {
            let _ = panel.remove_attribute("aria-live");
            panel.set_inner_html(&questions_html(st, questions, *index, *round));
            if st.free_open {
                if let Some(ta) = query(panel, ".op-freeform textarea") {
                    let ta: HtmlTextAreaElement = ta.dyn_into().expect("textarea");
                    let _ = ta.focus();
                }
            }
        }
        Phase::Result { .. } => {
            let _ = panel.remove_attribute("aria-live");
            panel.set_inner_html(&result_html(st));
        }
    }
}

fn loading_html(text: &str) -> String {
    format!(
        "<div class=\"op-dots op-loading\" aria-hidden=\"true\">\
<span class=\"op-dot current\"></span><span class=\"op-dot current\"></span><span class=\"op-dot current\"></span></div>\
<p class=\"op-count\">{text}</p>"
    )
}

fn input_html(st: &OpState) -> String {
    let mut counts = String::new();
    for n in QUESTION_COUNT_OPTIONS {
        let class = if n == st.question_count {
            "op-suboption selected"
        } else {
            "op-suboption"
        };
        counts.push_str(&format!(
            "<button type=\"button\" class=\"{class}\" data-act=\"set-count\" data-value=\"{n}\">{n}問</button>"
        ));
    }
    let mut langs = String::new();
    for (value, label) in [
        ("ja", "日本語"),
        ("en", "英語"),
        ("hybrid", "AI向け（英語フレーム）"),
    ] {
        let class = if value == st.prompt_lang {
            "op-suboption selected"
        } else {
            "op-suboption"
        };
        langs.push_str(&format!(
            "<button type=\"button\" class=\"{class}\" data-act=\"set-lang\" data-value=\"{value}\">{label}</button>"
        ));
    }
    let think_class = if st.think {
        "op-suboption selected"
    } else {
        "op-suboption"
    };
    format!(
        "<label class=\"op-label\" for=\"op-input\">やりたいこと</label>\
<p class=\"op-count\">漠然としていて大丈夫です。思いついたままの言葉で書いてください。あとは二択の質問で細かく詰めていきます。</p>\
<textarea id=\"op-input\" placeholder=\"例：転職の自己PRを書きたい\" rows=\"3\" maxlength=\"{MAX_ROUGH_LENGTH}\">{}</textarea>\
<div class=\"op-settings\" role=\"group\" aria-label=\"設定\">\
<span class=\"op-settings-label\">設定</span>\
<div class=\"op-countrow\"><span class=\"op-countlabel\">質問の数</span>{counts}</div>\
<div class=\"op-countrow\"><span class=\"op-countlabel\">プロンプトの言語</span>{langs}</div>\
<div class=\"op-countrow\"><span class=\"op-countlabel\">思考</span>\
<button type=\"button\" class=\"{think_class}\" data-act=\"toggle-think\" aria-pressed=\"{}\">より考える</button></div>\
</div>\
<div class=\"op-actions\"><button type=\"button\" class=\"op-primary\" data-act=\"start\"{}>質問に答える</button></div>",
        esc_html(&st.rough),
        st.think,
        if st.rough.trim().is_empty() {
            " disabled"
        } else {
            ""
        }
    )
}

fn questions_html(st: &OpState, questions: &[UiQuestion], index: usize, round: u8) -> String {
    let q = &questions[index];
    let mut dots = String::from("<div class=\"op-dots\" aria-hidden=\"true\">");
    for i in 0..questions.len() {
        let class = if i < index {
            "op-dot done"
        } else if i == index {
            "op-dot current"
        } else {
            "op-dot"
        };
        dots.push_str(&format!("<span class=\"{class}\"></span>"));
    }
    dots.push_str("</div>");
    let mut out = format!(
        "{dots}<p class=\"op-count\">{}{} / {}</p>\
<h2 class=\"op-question\">{}</h2>\
<div class=\"op-options\">\
<button type=\"button\" class=\"op-option\" data-act=\"answer\" data-idx=\"0\">{}</button>\
<button type=\"button\" class=\"op-option\" data-act=\"answer\" data-idx=\"1\">{}</button>\
</div>\
<div class=\"op-suboptions\">\
<button type=\"button\" class=\"op-suboption\" data-act=\"both\">どちらも</button>\
<button type=\"button\" class=\"op-suboption\" data-act=\"free-toggle\">自分で入力する</button>\
<button type=\"button\" class=\"op-suboption\" data-act=\"pending\">検討中</button>\
<button type=\"button\" class=\"op-suboption\" data-act=\"deferred\">保留</button>\
</div>",
        if round == 2 { "深掘り " } else { "" },
        index + 1,
        questions.len(),
        esc_html(&q.question),
        esc_html(&q.options[0].label),
        esc_html(&q.options[1].label),
    );
    if st.free_open {
        out.push_str(&format!(
            "<div class=\"op-freeform\">\
<textarea placeholder=\"自分の指定を入力（200字まで）\" rows=\"2\" maxlength=\"{MAX_ANSWER_CHARS}\">{}</textarea>\
<button type=\"button\" class=\"op-primary op-small\" data-act=\"free-submit\"{}>この内容で決定</button></div>",
            esc_html(&st.free_draft),
            if st.free_draft.trim().is_empty() {
                " disabled"
            } else {
                ""
            }
        ));
    }
    if index > 0 {
        out.push_str(
            "<button type=\"button\" class=\"op-back\" data-act=\"back\">← もどる</button>",
        );
    }
    if round == 2 {
        out.push_str(
            "<button type=\"button\" class=\"op-back\" data-act=\"skip\">このまま合成する</button>",
        );
    }
    out
}

fn result_html(st: &OpState) -> String {
    let Phase::Result {
        answers,
        prompt,
        original_prompt,
    } = &st.phase
    else {
        return String::new();
    };
    let mut out = String::from("<h2 class=\"op-question\">完成プロンプト</h2>");
    if !answers.is_empty() {
        out.push_str("<ul class=\"op-summary\">");
        for a in answers {
            out.push_str(&format!(
                "<li><span>{}</span>{}</li>",
                esc_html(&a.question),
                esc_html(&a.label)
            ));
        }
        out.push_str("</ul>");
    }
    out.push_str(&format!(
        "<textarea class=\"op-edit\" rows=\"14\" aria-label=\"完成プロンプト（編集できます）\">{}</textarea>",
        esc_html(prompt)
    ));
    // 文字数と「戻す」ボタン（入力中にその場で差し替える領域）。
    out.push_str(&format!(
        "<p class=\"op-count\" id=\"op-prompt-count\">{}</p>",
        count_html(prompt, original_prompt)
    ));
    let revise_disabled =
        if st.revising || st.revise_draft.trim().is_empty() || prompt.trim().is_empty() {
            " disabled"
        } else {
            ""
        };
    out.push_str(&format!(
        "<div class=\"op-freeform\">\
<label class=\"op-label\" for=\"op-revise-input\">AIで直す</label>\
<textarea id=\"op-revise-input\" placeholder=\"直したいところ（例：もっと短く、敬語を強めに）\" rows=\"2\" maxlength=\"{MAX_REVISE_INSTRUCTION_CHARS}\">{}</textarea>\
<button type=\"button\" class=\"op-primary op-small\" data-act=\"revise\"{revise_disabled}>{}</button>{}\
</div>\
<div class=\"op-actions\">\
<button type=\"button\" class=\"op-primary\" data-act=\"copy\">{}</button>\
<button type=\"button\" class=\"op-secondary\" data-act=\"download\" data-format=\"txt\">.txt で保存</button>\
<button type=\"button\" class=\"op-secondary\" data-act=\"download\" data-format=\"md\">.md で保存</button>\
<button type=\"button\" class=\"op-secondary\" data-act=\"restart\">最初からやり直す</button>\
</div>\
<p class=\"quiet-note\">コピーして、ChatGPT・Claude など好きなAIに貼って使ってください。</p>",
        esc_html(&st.revise_draft),
        if st.revising { "直しています…" } else { "AIで直す" },
        if st.revise_note.is_empty() {
            String::new()
        } else {
            format!(
                "<p class=\"quiet-note\">{}</p>",
                esc_html(&st.revise_note)
            )
        },
        if st.copied {
            "コピーしました"
        } else {
            "プロンプトをコピー"
        }
    ));
    out
}

fn count_html(prompt: &str, original_prompt: &str) -> String {
    let mut out = format!("{} 字", js_len(prompt));
    if prompt != original_prompt {
        out.push_str(
            "<button type=\"button\" class=\"op-back\" data-act=\"reset-prompt\">生成直後の内容に戻す</button>",
        );
    }
    out
}

// ------------------------------------------------------------
// フロー（原本の start / finish / proceedAfterRound1 等）
// ------------------------------------------------------------

fn start_with_rule_based(state: &Rc<RefCell<OpState>>) {
    let mut st = state.borrow_mut();
    let (category, questions) = generate_questions(&st.rough, st.question_count);
    st.phase = Phase::Questions {
        source: Source::Rule,
        category: category.to_string(),
        round: 1,
        questions: questions
            .iter()
            .map(|q| UiQuestion {
                slot: Some(q.slot.to_string()),
                question: q.question.to_string(),
                options: [
                    UiOption {
                        label: q.options[0].label.to_string(),
                        instruction: Some(q.options[0].instruction.to_string()),
                    },
                    UiOption {
                        label: q.options[1].label.to_string(),
                        instruction: Some(q.options[1].instruction.to_string()),
                    },
                ],
            })
            .collect(),
        index: 0,
        answers: Vec::new(),
    };
}

fn finish_with_rule_based(state: &Rc<RefCell<OpState>>, answers: Vec<UiAnswer>) {
    let mut st = state.borrow_mut();
    let prompt_answers: Vec<PromptAnswer> = answers
        .iter()
        .map(|a| PromptAnswer {
            instruction: a.instruction.clone(),
        })
        .collect();
    let prompt = build_prompt(&st.rough, &prompt_answers);
    st.phase = Phase::Result {
        answers,
        prompt: prompt.clone(),
        original_prompt: prompt,
    };
}

fn llm_questions_phase(
    questions: Vec<(String, [String; 2])>,
    round: u8,
    answers: Vec<UiAnswer>,
) -> Phase {
    Phase::Questions {
        source: Source::Llm,
        category: "generic".to_string(),
        round,
        questions: questions
            .into_iter()
            .map(|(question, options)| UiQuestion {
                slot: None,
                question,
                options: [
                    UiOption {
                        label: options[0].clone(),
                        instruction: None,
                    },
                    UiOption {
                        label: options[1].clone(),
                        instruction: None,
                    },
                ],
            })
            .collect(),
        index: 0,
        answers,
    }
}

async fn start_flow(state: Rc<RefCell<OpState>>, panel: Element) {
    let (rough, count, think) = {
        let mut st = state.borrow_mut();
        st.copied = false;
        st.free_open = false;
        st.free_draft = String::new();
        st.revise_note = String::new();
        st.phase = Phase::LoadingQuestions;
        (st.rough.trim().to_string(), st.question_count, st.think)
    };
    render(&panel, &state.borrow());
    let data = post_one_prompter(&json!({
        "action": "questions", "rough": rough, "count": count, "think": think
    }))
    .await;
    let parsed = data
        .as_ref()
        .and_then(|d| d.get("questions"))
        .and_then(|q| parse_llm_questions(q, count));
    match parsed {
        Some(questions) => {
            state.borrow_mut().phase = llm_questions_phase(questions, 1, Vec::new());
        }
        None => start_with_rule_based(&state),
    }
    render(&panel, &state.borrow());
}

async fn finish_flow(
    state: Rc<RefCell<OpState>>,
    panel: Element,
    source: Source,
    // 原本 buildPrompt の category 引数（本体では未使用）と同じく受けだけする。
    _category: String,
    answers: Vec<UiAnswer>,
) {
    if source == Source::Rule {
        finish_with_rule_based(&state, answers);
        render(&panel, &state.borrow());
        return;
    }
    let (rough, lang, think) = {
        let st = state.borrow();
        (
            st.rough.trim().to_string(),
            st.prompt_lang.clone(),
            st.think,
        )
    };
    state.borrow_mut().phase = Phase::LoadingResult {
        answers: answers.clone(),
    };
    render(&panel, &state.borrow());
    let payload_answers: Vec<Value> = answers
        .iter()
        .map(|a| json!({ "question": a.question, "answer": a.label }))
        .collect();
    let data = post_one_prompter(&json!({
        "action": "synthesize", "rough": rough, "answers": payload_answers,
        "lang": lang, "think": think
    }))
    .await;
    let prompt = data
        .as_ref()
        .and_then(|d| d.get("prompt"))
        .and_then(|p| p.as_str())
        .filter(|p| !p.trim().is_empty())
        .map(|p| p.to_string());
    match prompt {
        Some(prompt) => {
            state.borrow_mut().phase = Phase::Result {
                answers,
                prompt: prompt.clone(),
                original_prompt: prompt,
            };
        }
        None => finish_with_rule_based(&state, answers),
    }
    render(&panel, &state.borrow());
}

async fn proceed_after_round1(state: Rc<RefCell<OpState>>, panel: Element, answers: Vec<UiAnswer>) {
    let (rough, think) = {
        let st = state.borrow();
        (st.rough.trim().to_string(), st.think)
    };
    state.borrow_mut().phase = Phase::LoadingFollowups {
        answers: answers.clone(),
    };
    render(&panel, &state.borrow());
    let payload_answers: Vec<Value> = answers
        .iter()
        .map(|a| json!({ "question": a.question, "answer": a.label }))
        .collect();
    let data = post_one_prompter(&json!({
        "action": "questions", "rough": rough, "answers": payload_answers, "think": think
    }))
    .await;
    let followups = data.as_ref().and_then(|d| {
        let questions = d.get("questions")?;
        if questions.as_array().map(|a| !a.is_empty()).unwrap_or(false) {
            parse_followup_questions(questions)
        } else {
            None
        }
    });
    match followups {
        Some(questions) => {
            state.borrow_mut().phase = llm_questions_phase(questions, 2, answers);
            render(&panel, &state.borrow());
        }
        None => {
            finish_flow(state, panel, Source::Llm, "generic".to_string(), answers).await;
        }
    }
}

/// 回答を1件記録して次へ進む（原本 submitAnswer）。
fn submit_answer(state: &Rc<RefCell<OpState>>, panel: &Element, answer: UiAnswer) {
    let next = {
        let mut st = state.borrow_mut();
        st.free_open = false;
        st.free_draft = String::new();
        let Phase::Questions {
            source,
            category,
            round,
            questions,
            index,
            answers,
        } = &mut st.phase
        else {
            return;
        };
        let mut new_answers = answers.clone();
        new_answers.push(answer);
        if *index + 1 >= questions.len() {
            Some((true, *source, category.clone(), *round, new_answers))
        } else {
            *index += 1;
            *answers = new_answers;
            None
        }
    };
    if let Some((_, source, category, round, answers)) = next {
        if source == Source::Llm && round == 1 {
            let state = state.clone();
            let panel = panel.clone();
            spawn_local(async move {
                proceed_after_round1(state, panel, answers).await;
            });
        } else {
            let state = state.clone();
            let panel = panel.clone();
            spawn_local(async move {
                finish_flow(state, panel, source, category, answers).await;
            });
        }
        return;
    }
    render(panel, &state.borrow());
}

// ------------------------------------------------------------
// 初期化
// ------------------------------------------------------------

/// サーバー描画済みの入力フェーズのボタンへ data-act を付け足す
/// （再描画せずに引き継ぐため）。
fn tag_server_dom(panel: &Element) {
    if let Some(rows) = panel.query_selector_all(".op-countrow").ok().map(|list| {
        (0..list.length())
            .filter_map(|i| list.item(i))
            .filter_map(|n| n.dyn_into::<Element>().ok())
            .collect::<Vec<_>>()
    }) {
        for (row_idx, row) in rows.iter().enumerate() {
            let buttons = row
                .query_selector_all("button")
                .ok()
                .map(|list| {
                    (0..list.length())
                        .filter_map(|i| list.item(i))
                        .filter_map(|n| n.dyn_into::<Element>().ok())
                        .collect::<Vec<_>>()
                })
                .unwrap_or_default();
            for btn in buttons {
                let text = btn.text_content().unwrap_or_default();
                match (row_idx, text.as_str()) {
                    (0, t) => {
                        let _ = btn.set_attribute("data-act", "set-count");
                        let _ = btn.set_attribute("data-value", t.trim_end_matches('問'));
                    }
                    (1, "日本語") => {
                        let _ = btn.set_attribute("data-act", "set-lang");
                        let _ = btn.set_attribute("data-value", "ja");
                    }
                    (1, "英語") => {
                        let _ = btn.set_attribute("data-act", "set-lang");
                        let _ = btn.set_attribute("data-value", "en");
                    }
                    (1, "AI向け（英語フレーム）") => {
                        let _ = btn.set_attribute("data-act", "set-lang");
                        let _ = btn.set_attribute("data-value", "hybrid");
                    }
                    (2, _) => {
                        let _ = btn.set_attribute("data-act", "toggle-think");
                    }
                    _ => {}
                }
            }
        }
    }
    if let Some(primary) = query(panel, ".op-actions .op-primary") {
        let _ = primary.set_attribute("data-act", "start");
    }
}

fn refresh_settings(panel: &Element, st: &OpState) {
    // 設定ボタンの selected 表示と aria-pressed をその場で合わせる。
    if let Some(rows) = panel.query_selector_all(".op-countrow").ok().map(|list| {
        (0..list.length())
            .filter_map(|i| list.item(i))
            .filter_map(|n| n.dyn_into::<Element>().ok())
            .collect::<Vec<_>>()
    }) {
        for (row_idx, row) in rows.iter().enumerate() {
            if let Ok(buttons) = row.query_selector_all("button") {
                for i in 0..buttons.length() {
                    let Some(btn) = buttons.item(i).and_then(|n| n.dyn_into::<Element>().ok())
                    else {
                        continue;
                    };
                    let value = btn.get_attribute("data-value").unwrap_or_default();
                    let selected = match row_idx {
                        0 => value == st.question_count.to_string(),
                        1 => value == st.prompt_lang,
                        2 => st.think,
                        _ => false,
                    };
                    let _ = btn.class_list().toggle_with_force("selected", selected);
                    if row_idx == 2 {
                        let _ = btn
                            .set_attribute("aria-pressed", if st.think { "true" } else { "false" });
                    }
                }
            }
        }
    }
}

pub fn init() {
    let Some(panel) = document().query_selector(".op-panel").ok().flatten() else {
        return;
    };
    tag_server_dom(&panel);
    let state = Rc::new(RefCell::new(OpState::default()));

    // クリック委譲。
    {
        let state = state.clone();
        let panel_ev = panel.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            let acts = [
                "set-count",
                "set-lang",
                "toggle-think",
                "start",
                "answer",
                "both",
                "free-toggle",
                "pending",
                "deferred",
                "free-submit",
                "back",
                "skip",
                "copy",
                "download",
                "restart",
                "reset-prompt",
                "revise",
            ];
            let mut found: Option<(String, Element)> = None;
            for act in acts {
                if let Some(el) = closest_act(&target, act) {
                    found = Some((act.to_string(), el));
                    break;
                }
            }
            let Some((act, el)) = found else { return };
            handle_click(&state, &panel_ev, &act, &el);
        }) as Box<dyn FnMut(Event)>);
        let _ = panel.add_event_listener_with_callback("click", cb.as_ref().unchecked_ref());
        cb.forget();
    }

    // 入力委譲（再描画せず状態と活性だけ合わせる）。
    {
        let state = state.clone();
        let panel_ev = panel.clone();
        let cb = Closure::wrap(Box::new(move |ev: Event| {
            let Some(target) = ev.target().and_then(|t| t.dyn_into::<Element>().ok()) else {
                return;
            };
            let Ok(ta) = target.clone().dyn_into::<HtmlTextAreaElement>() else {
                return;
            };
            let value = ta.value();
            if target.id() == "op-input" {
                state.borrow_mut().rough = value;
                if let Some(btn) = query(&panel_ev, "[data-act=\"start\"]") {
                    let btn: HtmlButtonElement = btn.dyn_into().expect("button");
                    btn.set_disabled(state.borrow().rough.trim().is_empty());
                }
            } else if target.class_list().contains("op-edit") {
                let updated = {
                    let mut st = state.borrow_mut();
                    st.copied = false;
                    match &mut st.phase {
                        Phase::Result {
                            prompt,
                            original_prompt,
                            ..
                        } => {
                            *prompt = value;
                            Some((prompt.clone(), original_prompt.clone()))
                        }
                        _ => None,
                    }
                };
                if let Some((prompt_now, original)) = updated {
                    if let Some(count) = query(&panel_ev, "#op-prompt-count") {
                        count.set_inner_html(&count_html(&prompt_now, &original));
                    }
                    if let Some(btn) = query(&panel_ev, "[data-act=\"copy\"]") {
                        btn.set_text_content(Some("プロンプトをコピー"));
                    }
                }
            } else if target.id() == "op-revise-input" {
                state.borrow_mut().revise_draft = value;
                refresh_revise_button(&panel_ev, &state.borrow());
            } else if let Some(free) = query(&panel_ev, ".op-freeform textarea") {
                if free == target {
                    state.borrow_mut().free_draft = ta.value();
                    if let Some(btn) = query(&panel_ev, "[data-act=\"free-submit\"]") {
                        let btn: HtmlButtonElement = btn.dyn_into().expect("button");
                        btn.set_disabled(state.borrow().free_draft.trim().is_empty());
                    }
                }
            }
        }) as Box<dyn FnMut(Event)>);
        let _ = panel.add_event_listener_with_callback("input", cb.as_ref().unchecked_ref());
        cb.forget();
    }
}

fn refresh_revise_button(panel: &Element, st: &OpState) {
    if let Some(btn) = query(panel, "[data-act=\"revise\"]") {
        let btn: HtmlButtonElement = btn.dyn_into().expect("button");
        let prompt_empty = match &st.phase {
            Phase::Result { prompt, .. } => prompt.trim().is_empty(),
            _ => true,
        };
        btn.set_disabled(st.revising || st.revise_draft.trim().is_empty() || prompt_empty);
    }
}

fn current_question(st: &OpState) -> Option<(UiQuestion, Source)> {
    if let Phase::Questions {
        source,
        questions,
        index,
        ..
    } = &st.phase
    {
        questions.get(*index).cloned().map(|q| (q, *source))
    } else {
        None
    }
}

fn handle_click(state: &Rc<RefCell<OpState>>, panel: &Element, act: &str, el: &Element) {
    match act {
        "set-count" => {
            if let Some(v) = el
                .get_attribute("data-value")
                .and_then(|v| v.parse::<usize>().ok())
            {
                state.borrow_mut().question_count = v;
                refresh_settings(panel, &state.borrow());
            }
        }
        "set-lang" => {
            if let Some(v) = el.get_attribute("data-value") {
                state.borrow_mut().prompt_lang = v;
                refresh_settings(panel, &state.borrow());
            }
        }
        "toggle-think" => {
            let mut st = state.borrow_mut();
            st.think = !st.think;
            drop(st);
            refresh_settings(panel, &state.borrow());
        }
        "start" => {
            if state.borrow().rough.trim().is_empty() {
                return;
            }
            let state = state.clone();
            let panel = panel.clone();
            spawn_local(async move {
                start_flow(state, panel).await;
            });
        }
        "answer" => {
            let idx = el
                .get_attribute("data-idx")
                .and_then(|v| v.parse::<usize>().ok())
                .unwrap_or(0);
            if let Some((q, _source)) = current_question(&state.borrow()) {
                if let Some(opt) = q.options.get(idx) {
                    submit_answer(
                        state,
                        panel,
                        UiAnswer {
                            slot: q.slot.clone(),
                            question: q.question.clone(),
                            label: opt.label.clone(),
                            instruction: opt
                                .instruction
                                .clone()
                                .unwrap_or_else(|| opt.label.clone()),
                        },
                    );
                }
            }
        }
        "both" => {
            if let Some((q, source)) = current_question(&state.borrow()) {
                let (a, b) = (&q.options[0], &q.options[1]);
                let answer = if source == Source::Llm {
                    let text = both_answer_text(&a.label, &b.label);
                    UiAnswer {
                        slot: q.slot.clone(),
                        question: q.question.clone(),
                        label: text.clone(),
                        instruction: text,
                    }
                } else {
                    UiAnswer {
                        slot: q.slot.clone(),
                        question: q.question.clone(),
                        label: "どちらも".to_string(),
                        instruction: format!(
                            "{}\n- {}",
                            a.instruction.clone().unwrap_or_else(|| a.label.clone()),
                            b.instruction.clone().unwrap_or_else(|| b.label.clone())
                        ),
                    }
                };
                submit_answer(state, panel, answer);
            }
        }
        "pending" => {
            if let Some((q, source)) = current_question(&state.borrow()) {
                let (a, b) = (&q.options[0], &q.options[1]);
                let answer = if source == Source::Llm {
                    let text = pending_answer_text(&a.label, &b.label);
                    UiAnswer {
                        slot: q.slot.clone(),
                        question: q.question.clone(),
                        label: text.clone(),
                        instruction: text,
                    }
                } else {
                    UiAnswer {
                        slot: q.slot.clone(),
                        question: q.question.clone(),
                        label: "検討中".to_string(),
                        instruction: format!(
                            "（{}）は検討中。最も妥当な既定を1つ置き、その前提を明示すること",
                            q.question
                        ),
                    }
                };
                submit_answer(state, panel, answer);
            }
        }
        "deferred" => {
            if let Some((q, source)) = current_question(&state.borrow()) {
                let answer = if source == Source::Llm {
                    UiAnswer {
                        slot: q.slot.clone(),
                        question: q.question.clone(),
                        label: DEFERRED_ANSWER_TEXT.to_string(),
                        instruction: DEFERRED_ANSWER_TEXT.to_string(),
                    }
                } else {
                    UiAnswer {
                        slot: q.slot.clone(),
                        question: q.question.clone(),
                        label: "保留".to_string(),
                        instruction: format!(
                            "（{}）は保留。決め打ちせず、差し替え可能な形で残すこと",
                            q.question
                        ),
                    }
                };
                submit_answer(state, panel, answer);
            }
        }
        "free-toggle" => {
            let mut st = state.borrow_mut();
            st.free_open = !st.free_open;
            drop(st);
            render(panel, &state.borrow());
        }
        "free-submit" => {
            let text = state.borrow().free_draft.trim().to_string();
            if text.is_empty() {
                return;
            }
            if let Some((q, _)) = current_question(&state.borrow()) {
                submit_answer(
                    state,
                    panel,
                    UiAnswer {
                        slot: q.slot.clone(),
                        question: q.question.clone(),
                        label: text.clone(),
                        instruction: format!("ユーザーの指定: {text}"),
                    },
                );
            }
        }
        "back" => {
            let mut st = state.borrow_mut();
            st.free_open = false;
            st.free_draft = String::new();
            if let Phase::Questions { index, answers, .. } = &mut st.phase {
                if *index == 0 {
                    return;
                }
                *index -= 1;
                answers.pop();
            }
            drop(st);
            render(panel, &state.borrow());
        }
        "skip" => {
            // 深掘りを打ち切って、ここまでの回答で合成する。
            let extracted = {
                let mut st = state.borrow_mut();
                st.free_open = false;
                st.free_draft = String::new();
                if let Phase::Questions {
                    source,
                    category,
                    round,
                    answers,
                    ..
                } = &st.phase
                {
                    if *round != 2 {
                        return;
                    }
                    Some((*source, category.clone(), answers.clone()))
                } else {
                    None
                }
            };
            if let Some((source, category, answers)) = extracted {
                let state = state.clone();
                let panel = panel.clone();
                spawn_local(async move {
                    finish_flow(state, panel, source, category, answers).await;
                });
            }
        }
        "copy" => {
            let prompt = match &state.borrow().phase {
                Phase::Result { prompt, .. } => prompt.clone(),
                _ => return,
            };
            let state = state.clone();
            let panel = panel.clone();
            spawn_local(async move {
                let clipboard = window().navigator().clipboard();
                let ok = JsFuture::from(clipboard.write_text(&prompt)).await.is_ok();
                state.borrow_mut().copied = ok;
                if let Some(btn) = query(&panel, "[data-act=\"copy\"]") {
                    btn.set_text_content(Some(if ok {
                        "コピーしました"
                    } else {
                        "プロンプトをコピー"
                    }));
                }
            });
        }
        "download" => {
            let format = el
                .get_attribute("data-format")
                .unwrap_or_else(|| "txt".to_string());
            let prompt = match &state.borrow().phase {
                Phase::Result { prompt, .. } => prompt.clone(),
                _ => return,
            };
            let (name, mime, content) = build_prompt_download(&format, &prompt);
            let parts = Array::new();
            parts.push(&wasm_bindgen::JsValue::from_str(&content));
            let opts = BlobPropertyBag::new();
            opts.set_type(&format!("{mime};charset=utf-8"));
            if let Ok(blob) = Blob::new_with_str_sequence_and_options(&parts, &opts) {
                if let Ok(url) = Url::create_object_url_with_blob(&blob) {
                    if let Ok(a) = document().create_element("a") {
                        let a: HtmlAnchorElement = a.dyn_into().expect("a");
                        a.set_href(&url);
                        a.set_download(&name);
                        a.click();
                    }
                    let _ = Url::revoke_object_url(&url);
                }
            }
        }
        "restart" => {
            let mut st = state.borrow_mut();
            st.phase = Phase::Input;
            st.copied = false;
            st.free_open = false;
            st.free_draft = String::new();
            st.revise_draft = String::new();
            st.revise_note = String::new();
            drop(st);
            render(panel, &state.borrow());
        }
        "reset-prompt" => {
            let mut st = state.borrow_mut();
            if let Phase::Result {
                prompt,
                original_prompt,
                ..
            } = &mut st.phase
            {
                *prompt = original_prompt.clone();
            }
            st.copied = false;
            st.revise_note = String::new();
            drop(st);
            render(panel, &state.borrow());
        }
        "revise" => {
            let prepared = {
                let st = state.borrow();
                if st.revising {
                    return;
                }
                let instruction = st.revise_draft.trim().to_string();
                match &st.phase {
                    Phase::Result { prompt, .. }
                        if !instruction.is_empty() && !prompt.trim().is_empty() =>
                    {
                        Some((
                            prompt.clone(),
                            instruction,
                            st.prompt_lang.clone(),
                            st.think,
                        ))
                    }
                    _ => None,
                }
            };
            let Some((prompt, instruction, lang, think)) = prepared else {
                return;
            };
            {
                let mut st = state.borrow_mut();
                st.revising = true;
                st.revise_note = String::new();
            }
            render(panel, &state.borrow());
            let state = state.clone();
            let panel = panel.clone();
            spawn_local(async move {
                let data = post_one_prompter(&json!({
                    "action": "revise", "prompt": prompt, "instruction": instruction,
                    "lang": lang, "think": think
                }))
                .await;
                let new_prompt = data
                    .as_ref()
                    .and_then(|d| d.get("prompt"))
                    .and_then(|p| p.as_str())
                    .filter(|p| !p.trim().is_empty())
                    .map(|p| p.to_string());
                let mut st = state.borrow_mut();
                st.revising = false;
                match new_prompt {
                    Some(new_prompt) => {
                        if let Phase::Result { prompt, .. } = &mut st.phase {
                            *prompt = new_prompt;
                        }
                        st.revise_draft = String::new();
                        st.copied = false;
                    }
                    None => {
                        st.revise_note =
                            "AIでの修正は今使えません。そのまま手で編集できます。".to_string();
                    }
                }
                drop(st);
                render(&panel, &state.borrow());
            });
        }
        _ => {}
    }
}
