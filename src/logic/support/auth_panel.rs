//! 認証パネルの設定整形・質問の正規化・送信前検証・設定サマリ文の純粋ロジック。
//! 元: core/support/auth_panel.py（設定の正規化は core/support/common.py の
//! get_auth_settings / normalize_auth_questions）
//!
//! 対象外: パネル/モーダルの Discord 配線（View・Modal・送信処理）、
//! 設定の保存そのもの。
//!
//! Python 版との差分:
//! - int() の解釈は ASCII／全角数字と符号のみ（アンダースコア区切りは
//!   数字の間にある場合だけ読み飛ばす）。

// ---------------------------------------------------------------------
// 最小限の JSON 値とパーサ（FxTwitter 応答・設定の解釈用）
// ---------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Int(i64),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn get(&self, key: &str) -> Option<&Json> {
        match self {
            Json::Obj(pairs) => pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    pub fn as_arr(&self) -> Option<&Vec<Json>> {
        match self {
            Json::Arr(items) => Some(items),
            _ => None,
        }
    }

    pub fn as_str(&self) -> Option<&str> {
        match self {
            Json::Str(s) => Some(s),
            _ => None,
        }
    }

    /// Python の真値判定（None/False/0/0.0/""/[]/{} は False）。
    pub fn truthy(&self) -> bool {
        match self {
            Json::Null => false,
            Json::Bool(b) => *b,
            Json::Int(n) => *n != 0,
            Json::Num(n) => *n != 0.0,
            Json::Str(s) => !s.is_empty(),
            Json::Arr(items) => !items.is_empty(),
            Json::Obj(pairs) => !pairs.is_empty(),
        }
    }
}

/// JSON テキストをパースする（失敗は None）。
pub fn parse_json(text: &str) -> Option<Json> {
    let mut parser = JsonParser {
        chars: text.chars().collect(),
        pos: 0,
    };
    parser.skip_ws();
    let value = parser.parse_value()?;
    parser.skip_ws();
    if parser.pos != parser.chars.len() {
        return None;
    }
    Some(value)
}

struct JsonParser {
    chars: Vec<char>,
    pos: usize,
}

impl JsonParser {
    fn skip_ws(&mut self) {
        while self.pos < self.chars.len()
            && matches!(self.chars[self.pos], ' ' | '\t' | '\n' | '\r')
        {
            self.pos += 1;
        }
    }

    fn peek(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    fn parse_value(&mut self) -> Option<Json> {
        match self.peek()? {
            '{' => {
                self.pos += 1;
                let mut pairs = Vec::new();
                self.skip_ws();
                if self.peek() == Some('}') {
                    self.pos += 1;
                    return Some(Json::Obj(pairs));
                }
                loop {
                    self.skip_ws();
                    let key = match self.parse_value()? {
                        Json::Str(s) => s,
                        _ => return None,
                    };
                    self.skip_ws();
                    if self.peek() != Some(':') {
                        return None;
                    }
                    self.pos += 1;
                    self.skip_ws();
                    let value = self.parse_value()?;
                    pairs.push((key, value));
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        '}' => {
                            self.pos += 1;
                            return Some(Json::Obj(pairs));
                        }
                        _ => return None,
                    }
                }
            }
            '[' => {
                self.pos += 1;
                let mut items = Vec::new();
                self.skip_ws();
                if self.peek() == Some(']') {
                    self.pos += 1;
                    return Some(Json::Arr(items));
                }
                loop {
                    self.skip_ws();
                    items.push(self.parse_value()?);
                    self.skip_ws();
                    match self.peek()? {
                        ',' => self.pos += 1,
                        ']' => {
                            self.pos += 1;
                            return Some(Json::Arr(items));
                        }
                        _ => return None,
                    }
                }
            }
            '"' => self.parse_string(),
            't' => self.parse_lit("true", Json::Bool(true)),
            'f' => self.parse_lit("false", Json::Bool(false)),
            'n' => self.parse_lit("null", Json::Null),
            _ => self.parse_number(),
        }
    }

    fn parse_lit(&mut self, lit: &str, value: Json) -> Option<Json> {
        for expected in lit.chars() {
            if self.peek() != Some(expected) {
                return None;
            }
            self.pos += 1;
        }
        Some(value)
    }

    fn parse_string(&mut self) -> Option<Json> {
        if self.peek() != Some('"') {
            return None;
        }
        self.pos += 1;
        let mut out = String::new();
        loop {
            let c = self.peek()?;
            self.pos += 1;
            match c {
                '"' => return Some(Json::Str(out)),
                '\\' => {
                    let esc = self.peek()?;
                    self.pos += 1;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{0008}'),
                        'f' => out.push('\u{000C}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let hi = self.parse_hex4()?;
                            if (0xD800..0xDC00).contains(&hi) {
                                if self.peek() == Some('\\') {
                                    self.pos += 1;
                                    if self.peek() == Some('u') {
                                        self.pos += 1;
                                        let lo = self.parse_hex4()?;
                                        let c = 0x10000 + ((hi - 0xD800) << 10) + (lo - 0xDC00);
                                        out.push(char::from_u32(c)?);
                                        continue;
                                    }
                                    return None;
                                }
                                return None;
                            }
                            out.push(char::from_u32(hi)?);
                        }
                        _ => return None,
                    }
                }
                _ => out.push(c),
            }
        }
    }

    fn parse_hex4(&mut self) -> Option<u32> {
        let mut value: u32 = 0;
        for _ in 0..4 {
            let c = self.peek()?;
            self.pos += 1;
            value = value * 16 + c.to_digit(16)?;
        }
        Some(value)
    }

    fn parse_number(&mut self) -> Option<Json> {
        let start = self.pos;
        if self.peek() == Some('-') {
            self.pos += 1;
        }
        let mut is_float = false;
        while let Some(c) = self.peek() {
            match c {
                '0'..='9' => self.pos += 1,
                '.' | 'e' | 'E' | '+' | '-' => {
                    is_float = true;
                    self.pos += 1;
                }
                _ => break,
            }
        }
        if self.pos == start {
            return None;
        }
        let text: String = self.chars[start..self.pos].iter().collect();
        if !is_float {
            if let Ok(v) = text.parse::<i64>() {
                return Some(Json::Int(v));
            }
        }
        text.parse::<f64>().ok().map(Json::Num)
    }
}

// ---------------------------------------------------------------------
// Python 互換の小物
// ---------------------------------------------------------------------

fn py_trim(s: &str) -> &str {
    s.trim_matches(|c: char| c.is_whitespace() || ('\u{001C}'..='\u{001F}').contains(&c))
}

fn py_truncate(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

/// Python の str(value)（スカラーのみ。再現できない型は空文字）。
fn py_str(value: &Json) -> String {
    match value {
        Json::Str(s) => s.clone(),
        Json::Int(n) => n.to_string(),
        Json::Num(n) => {
            if *n == n.trunc() && n.abs() < 1e16 {
                format!("{n:.1}")
            } else {
                format!("{n}")
            }
        }
        Json::Bool(b) => if *b { "True" } else { "False" }.to_string(),
        Json::Null => "None".to_string(),
        _ => String::new(),
    }
}

/// `str(value or default)` 相当。
fn py_str_or(value: Option<&Json>, default: &str) -> String {
    match value {
        Some(v) if v.truthy() => py_str(v),
        _ => default.to_string(),
    }
}

/// core/support/common.py の _support_int（bool でない int のみ通す）。
fn support_int(value: Option<&Json>) -> Option<i64> {
    match value {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    }
}

/// Python の int(str) の近似（前後空白・符号・全角数字・数字間の _ ）。
fn py_parse_int(text: &str) -> Option<i64> {
    let text = py_trim(text);
    if text.is_empty() {
        return None;
    }
    let (sign, body) = match text.strip_prefix('-') {
        Some(rest) => (-1i64, rest),
        None => (1i64, text.strip_prefix('+').unwrap_or(text)),
    };
    if body.is_empty() || body.starts_with('_') || body.ends_with('_') {
        return None;
    }
    let mut value: i64 = 0;
    let mut prev_underscore = false;
    for c in body.chars() {
        if c == '_' {
            if prev_underscore {
                return None;
            }
            prev_underscore = true;
            continue;
        }
        prev_underscore = false;
        let d = match c {
            '0'..='9' => c as i64 - '0' as i64,
            '０'..='９' => c as i64 - '０' as i64,
            _ => return None,
        };
        value = value.checked_mul(10)?.checked_add(d)?;
    }
    Some(sign * value)
}

// ---------------------------------------------------------------------
// 定数と型
// ---------------------------------------------------------------------

pub const AUTH_SECTION: &str = "auth";
pub const AUTH_MODE_SIMPLE: &str = "simple";
pub const AUTH_MODE_FORM: &str = "form";
pub const AUTH_MAX_QUESTIONS: usize = 5;

#[derive(Debug, Clone, PartialEq)]
pub struct AuthQuestion {
    pub label: String,
    pub placeholder: String,
    pub max_length: i64,
    pub style: String, // "short" | "paragraph"
    pub required: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AuthSettings {
    pub enabled: bool,
    pub mode: String,
    pub role_id: Option<i64>,
    pub intro_channel_id: Option<i64>,
    pub panel_channel_id: Option<i64>,
    pub questions: Vec<AuthQuestion>,
}

/// AUTH_DEFAULT_QUESTIONS を normalize したもの。
pub fn default_questions() -> Vec<AuthQuestion> {
    vec![AuthQuestion {
        label: "あだ名はなんですか？(20文字以内)".to_string(),
        placeholder: "20文字以内で入力".to_string(),
        max_length: 20,
        style: "short".to_string(),
        required: true,
    }]
}

/// 入力形式の解決（normalize_auth_questions とモーダルで共通の規則）。
pub fn question_style(style_raw: &str) -> &'static str {
    let lowered = py_trim(style_raw).to_lowercase();
    if matches!(lowered.as_str(), "paragraph" | "long" | "長い") {
        "paragraph"
    } else {
        "short"
    }
}

pub fn normalize_auth_questions(value: Option<&Json>) -> Vec<AuthQuestion> {
    let mut result = Vec::new();
    let items = match value {
        Some(Json::Arr(items)) => items,
        _ => return result,
    };
    for item in items.iter().take(AUTH_MAX_QUESTIONS) {
        if !matches!(item, Json::Obj(_)) {
            continue;
        }
        let label = py_trim_owned(&py_str_or(item.get("label"), ""));
        if label.is_empty() {
            continue;
        }
        let placeholder = py_trim_owned(&py_str_or(item.get("placeholder"), ""));
        let max_length_raw = support_int(item.get("max_length")).unwrap_or(0);
        let max_length = if max_length_raw == 0 {
            200
        } else {
            max_length_raw
        }
        .clamp(1, 1000);
        let style_raw = py_str_or(item.get("style"), "short");
        let required = match item.get("required") {
            Some(Json::Bool(b)) => *b,
            _ => true,
        };
        result.push(AuthQuestion {
            label: py_truncate(&label, 45),
            placeholder: py_truncate(&placeholder, 100),
            max_length,
            style: question_style(&style_raw).to_string(),
            required,
        });
    }
    result
}

fn py_trim_owned(s: &str) -> String {
    py_trim(s).to_string()
}

/// get_auth_settings: 保存済みセクション（Json）を整形済み設定にする。
pub fn get_auth_settings(raw: Option<&Json>) -> AuthSettings {
    let raw = raw.filter(|r| matches!(r, Json::Obj(_)));
    let get = |key: &str| raw.and_then(|r| r.get(key));
    let enabled = match get("enabled") {
        Some(Json::Bool(b)) => *b,
        _ => true,
    };
    let mode = match get("mode") {
        Some(Json::Str(s)) if s == AUTH_MODE_SIMPLE || s == AUTH_MODE_FORM => s.clone(),
        _ => AUTH_MODE_FORM.to_string(),
    };
    let questions = match get("questions") {
        None | Some(Json::Null) => default_questions(),
        other => normalize_auth_questions(other),
    };
    AuthSettings {
        enabled,
        mode,
        role_id: support_int(get("role_id")),
        intro_channel_id: support_int(get("intro_channel_id")),
        panel_channel_id: support_int(get("panel_channel_id")),
        questions,
    }
}

// ---------------------------------------------------------------------
// モーダル入力の解釈（AuthQuestionAddModal.on_submit の純粋部）
// ---------------------------------------------------------------------

/// 質問追加モーダルの入力を検証して AuthQuestion にする。
/// current_count は既存の質問数（上限チェック用）。
pub fn build_question_from_input(
    label: &str,
    placeholder: &str,
    max_raw: &str,
    style_raw: &str,
    current_count: usize,
) -> Result<AuthQuestion, String> {
    if current_count >= AUTH_MAX_QUESTIONS {
        return Err(format!("質問は最大{AUTH_MAX_QUESTIONS}個までです。"));
    }
    let max_text = if max_raw.is_empty() { "200" } else { max_raw };
    let max_trimmed = py_trim(max_text);
    let max_value = if max_trimmed.is_empty() {
        200
    } else {
        match py_parse_int(max_trimmed) {
            Some(v) => v,
            None => return Err("最大文字数は数値で入力してください。".to_string()),
        }
    };
    let style_text = if style_raw.is_empty() {
        "short"
    } else {
        style_raw
    };
    Ok(AuthQuestion {
        label: py_truncate(py_trim(label), 45),
        placeholder: py_truncate(py_trim(placeholder), 100),
        max_length: max_value.clamp(1, 1000),
        style: question_style(style_text).to_string(),
        required: true,
    })
}

// ---------------------------------------------------------------------
// パネル送信前検証（AuthSendPanelButton.callback の純粋部）
// ---------------------------------------------------------------------

/// 送信できない理由を返す（送信可能なら None）。
/// role_error は assignable_role_error の結果を配線側から渡す。
pub fn panel_send_error(
    settings: &AuthSettings,
    panel_channel_id: Option<i64>,
    channel_found: bool,
    role_error: Option<&str>,
) -> Option<String> {
    if panel_channel_id.is_none() {
        return Some("先に認証パネルを送信するチャンネルを選択してください。".to_string());
    }
    if !channel_found {
        return Some("パネル送信先チャンネルが見つかりません。".to_string());
    }
    if let Some(error) = role_error {
        return Some(error.to_string());
    }
    if settings.mode == AUTH_MODE_FORM {
        if settings.intro_channel_id.is_none() {
            return Some(
                "自己紹介方式の場合は、自己紹介の出力先チャンネルを設定してください。".to_string(),
            );
        }
        if settings.questions.is_empty() {
            return Some("自己紹介方式の場合は、質問を1つ以上設定してください。".to_string());
        }
    }
    None
}

// ---------------------------------------------------------------------
// 設定サマリ文（AuthPanelSettingsView.embed / AuthQuestionSettingsView.embed）
// ---------------------------------------------------------------------

pub fn settings_description(
    settings: &AuthSettings,
    panel_channel_id_override: Option<i64>,
    notice: Option<&str>,
) -> String {
    let mut lines: Vec<String> = Vec::new();
    if let Some(notice) = notice {
        lines.push(notice.to_string());
        lines.push(String::new());
    }
    let mode_label = if settings.mode == AUTH_MODE_SIMPLE {
        "クリックだけ（シンプル）"
    } else {
        "自己紹介フォーム（質問あり）"
    };
    let role_label = settings
        .role_id
        .map(|r| format!("<@&{r}>"))
        .unwrap_or_else(|| "未設定".to_string());
    let intro_label = settings
        .intro_channel_id
        .map(|c| format!("<#{c}>"))
        .unwrap_or_else(|| "未設定".to_string());
    let panel_channel_id = panel_channel_id_override.or(settings.panel_channel_id);
    let panel_label = panel_channel_id
        .map(|c| format!("<#{c}>"))
        .unwrap_or_else(|| "未選択".to_string());
    lines.push(format!(
        "状態: **{}**",
        if settings.enabled { "オン" } else { "オフ" }
    ));
    lines.push(format!("認証モード: **{mode_label}**"));
    lines.push(format!("付与ロール: {role_label}"));
    lines.push(format!("自己紹介出力先: {intro_label}"));
    lines.push(format!("パネル送信先: {panel_label}"));
    if settings.mode == AUTH_MODE_FORM {
        lines.push(format!(
            "質問数: **{} / {}**",
            settings.questions.len(),
            AUTH_MAX_QUESTIONS
        ));
    }
    lines.push(String::new());
    py_truncate(&lines.join("\n"), 4000)
}

pub fn questions_description(settings: &AuthSettings, selected: Option<usize>) -> String {
    let mut lines: Vec<String> = Vec::new();
    let questions = &settings.questions;
    if questions.is_empty() {
        lines.push("質問がまだありません。「質問を追加」から追加してください。".to_string());
    } else {
        for (i, q) in questions.iter().enumerate() {
            let style = if q.style == "paragraph" {
                "長い文章"
            } else {
                "短文"
            };
            lines.push(format!("**Q{}. {}**", i + 1, q.label));
            lines.push(format!(
                "- 形式: {style} / 最大: {}文字 / 必須: {}",
                q.max_length,
                if q.required { "はい" } else { "いいえ" }
            ));
            if !q.placeholder.is_empty() {
                lines.push(format!("- 例: {}", q.placeholder));
            }
            lines.push(String::new());
        }
    }
    if let Some(selected) = selected {
        if selected < questions.len() {
            lines.push(format!("選択中: Q{}", selected + 1));
            lines.push(String::new());
        }
    }
    lines.push(format!(
        "※ DiscordのModal制限により、質問は最大{AUTH_MAX_QUESTIONS}個です。"
    ));
    py_truncate(&lines.join("\n"), 4000)
}

// ---------------------------------------------------------------------
// テスト（期待値は Python 原本を AST 抽出して実行したオラクル）
// ---------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    fn j(text: &str) -> Json {
        parse_json(text).unwrap()
    }

    #[test]
    fn support_int_cases() {
        assert_eq!(support_int(Some(&j("5"))), Some(5));
        assert_eq!(support_int(Some(&j("true"))), None);
        assert_eq!(support_int(Some(&j("\"5\""))), None);
        assert_eq!(support_int(None), None);
        assert_eq!(support_int(Some(&j("0"))), Some(0));
        assert_eq!(support_int(Some(&j("-3"))), Some(-3));
    }

    #[test]
    fn normalize_questions_cases() {
        let v = j(r#"[
            {"label": " 名前 ", "placeholder": " 入力 ", "max_length": 50, "style": "LONG", "required": false},
            {"label": "", "placeholder": "x"},
            {"label": "Q2", "max_length": 0, "style": "長い", "required": "yes"},
            {"label": "Q3", "max_length": 99999, "style": "paragraph"},
            {"label": "LLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLLL", "placeholder": "pppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppppp", "max_length": "30"},
            "junk",
            {"label": "Q6"}, {"label": "Q7"}
        ]"#);
        let qs = normalize_auth_questions(Some(&v));
        // 先頭5件だけが対象（Q6 以降は読まれない）
        assert_eq!(qs.len(), 4);
        assert_eq!(qs[0].label, "名前");
        assert_eq!(qs[0].placeholder, "入力");
        assert_eq!(qs[0].max_length, 50);
        assert_eq!(qs[0].style, "paragraph");
        assert!(!qs[0].required);
        assert_eq!(qs[1].label, "Q2");
        assert_eq!(qs[1].max_length, 200);
        assert_eq!(qs[1].style, "paragraph");
        assert!(qs[1].required);
        assert_eq!(qs[2].max_length, 1000);
        assert_eq!(qs[3].label.chars().count(), 45);
        assert_eq!(qs[3].placeholder.chars().count(), 100);
        assert_eq!(qs[3].max_length, 200);
        assert_eq!(qs[3].style, "short");
        assert!(normalize_auth_questions(Some(&j("{\"a\": 1}"))).is_empty());
        assert!(normalize_auth_questions(None).is_empty());
    }

    #[test]
    fn settings_cases() {
        let raw = j(
            r#"{"enabled": false, "mode": "simple", "role_id": 11, "intro_channel_id": "22", "panel_channel_id": 33, "questions": [{"label": "A"}]}"#,
        );
        let s = get_auth_settings(Some(&raw));
        assert!(!s.enabled);
        assert_eq!(s.mode, "simple");
        assert_eq!(s.role_id, Some(11));
        assert_eq!(s.intro_channel_id, None);
        assert_eq!(s.panel_channel_id, Some(33));
        assert_eq!(s.questions.len(), 1);
        assert_eq!(s.questions[0].max_length, 200);

        let s = get_auth_settings(Some(&j("{}")));
        assert!(s.enabled);
        assert_eq!(s.mode, "form");
        assert_eq!(s.questions, default_questions());
        assert_eq!(s.questions[0].label, "あだ名はなんですか？(20文字以内)");
        assert_eq!(s.questions[0].max_length, 20);

        let s = get_auth_settings(Some(&j(r#"{"mode": "weird", "questions": null}"#)));
        assert_eq!(s.mode, "form");
        assert_eq!(s.questions, default_questions());
    }

    #[test]
    fn modal_input_cases() {
        let q = build_question_from_input(" 質問 ", " 例 ", "300", "long", 0).unwrap();
        assert_eq!(q.label, "質問");
        assert_eq!(q.placeholder, "例");
        assert_eq!(q.max_length, 300);
        assert_eq!(q.style, "paragraph");
        assert!(q.required);
        // 空の最大文字数は 200、範囲は 1..=1000 に丸める
        assert_eq!(
            build_question_from_input("Q", "", "", "", 0)
                .unwrap()
                .max_length,
            200
        );
        assert_eq!(
            build_question_from_input("Q", "", "0", "", 0)
                .unwrap()
                .max_length,
            1
        );
        assert_eq!(
            build_question_from_input("Q", "", "5000", "", 0)
                .unwrap()
                .max_length,
            1000
        );
        assert_eq!(
            build_question_from_input("Q", "", "abc", "", 0).unwrap_err(),
            "最大文字数は数値で入力してください。"
        );
        assert_eq!(
            build_question_from_input("Q", "", "200", "", 5).unwrap_err(),
            "質問は最大5個までです。"
        );
    }

    #[test]
    fn panel_send_error_cases() {
        let mut s = get_auth_settings(Some(&j("{}")));
        assert_eq!(
            panel_send_error(&s, None, false, None).as_deref(),
            Some("先に認証パネルを送信するチャンネルを選択してください。")
        );
        assert_eq!(
            panel_send_error(&s, Some(1), false, None).as_deref(),
            Some("パネル送信先チャンネルが見つかりません。")
        );
        assert_eq!(
            panel_send_error(&s, Some(1), true, Some("ロールエラー")).as_deref(),
            Some("ロールエラー")
        );
        // form 方式: 自己紹介先が未設定
        assert_eq!(
            panel_send_error(&s, Some(1), true, None).as_deref(),
            Some("自己紹介方式の場合は、自己紹介の出力先チャンネルを設定してください。")
        );
        s.intro_channel_id = Some(2);
        s.questions = vec![];
        assert_eq!(
            panel_send_error(&s, Some(1), true, None).as_deref(),
            Some("自己紹介方式の場合は、質問を1つ以上設定してください。")
        );
        s.questions = default_questions();
        assert_eq!(panel_send_error(&s, Some(1), true, None), None);
        // simple 方式では質問・自己紹介先は不要
        s.mode = "simple".to_string();
        s.intro_channel_id = None;
        s.questions = vec![];
        assert_eq!(panel_send_error(&s, Some(1), true, None), None);
    }

    #[test]
    fn description_cases() {
        let s = get_auth_settings(Some(&j("{}")));
        let text = settings_description(&s, None, None);
        assert!(text.contains("状態: **オン**"));
        assert!(text.contains("認証モード: **自己紹介フォーム（質問あり）**"));
        assert!(text.contains("付与ロール: 未設定"));
        assert!(text.contains("パネル送信先: 未選択"));
        assert!(text.contains("質問数: **1 / 5**"));
        let qtext = questions_description(&s, Some(0));
        assert!(qtext.contains("**Q1. あだ名はなんですか？(20文字以内)**"));
        assert!(qtext.contains("- 形式: 短文 / 最大: 20文字 / 必須: はい"));
        assert!(qtext.contains("- 例: 20文字以内で入力"));
        assert!(qtext.contains("選択中: Q1"));
    }
}
