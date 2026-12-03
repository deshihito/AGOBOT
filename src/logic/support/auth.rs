//! 認証フォームの設定解釈・回答検証・Webhook 名のサニタイズ。
//! 元: core/support/auth/cog.py（auth_settings / sanitize_webhook_name /
//! QuestionModal の検証と自己紹介文の組み立て）
//!
//! 対象外: Webhook の取得・作成、ロールの実付与、モーダルの表示。
//!
//! Python 版との差分: 「discord」「clyde」の検出は re.sub の (?i)
//! 相当として ASCII の大文字小文字を区別せずに置換する（原本の
//! 正規表現は Unicode の大文字小文字も対象だが、実入力は ASCII
//! 前提）。文字数（80 文字・あだ名5文字）は Python の len と同じく
//! 文字数で数える。

use super::common::Json;

/// 以前から使っている自己紹介チャンネル（個別設定がない場合の既定値）。
pub const INTRO_CHANNEL_ID: i64 = 1531592567131734056;
pub const WEBHOOK_NAME: &str = "AGOBOT 自己紹介";
/// 旧設定画面から送られたパネル（ロールは設定から読む）。
pub const PANEL_SETTINGS_ID: &str = "verify_button:settings";
pub const VERIFY_BUTTON_PREFIX: &str = "verify_button:";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AuthSettings {
    pub enabled: bool,
    pub role_id: Option<i64>,
    pub intro_channel_id: i64,
}

/// auth_settings: 未設定の項目は以前の動き（フォーム有効・固定の
/// 自己紹介チャンネル）になる。enabled は保存値そのまま（bool で
/// なければ True 扱いではなく、原本は.get("enabled", True) を
/// そのまま返すため、真値判定で受ける）。
pub fn auth_settings(raw: &Json) -> AuthSettings {
    let enabled = match raw.get("enabled") {
        None => true,
        Some(value) => value.truthy(),
    };
    let role_id = match raw.get("role_id") {
        Some(Json::Int(n)) => Some(*n),
        _ => None,
    };
    let intro_channel_id = match raw.get("intro_channel_id") {
        Some(Json::Int(n)) if *n != 0 => *n,
        _ => INTRO_CHANNEL_ID,
    };
    AuthSettings {
        enabled,
        role_id,
        intro_channel_id,
    }
}

/// 禁止語の途中にゼロ幅スペースを挟む（原本の re.sub 置換）。
/// needle は小文字 ASCII。"discord" は4文字目、"clyde" は3文字目の後ろ。
fn insert_zwsp(text: &str, needle: &str, split_at: usize) -> String {
    let chars: Vec<char> = text.chars().collect();
    let lower: Vec<char> = text.to_lowercase().chars().collect();
    let needle_chars: Vec<char> = needle.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut i = 0;
    while i < chars.len() {
        let matched = lower.len() == chars.len()
            && i + needle_chars.len() <= lower.len()
            && lower[i..i + needle_chars.len()] == needle_chars[..];
        if matched {
            for ch in &chars[i..i + split_at] {
                out.push(*ch);
            }
            out.push('\u{200B}');
            for ch in &chars[i + split_at..i + needle_chars.len()] {
                out.push(*ch);
            }
            i += needle_chars.len();
        } else {
            out.push(chars[i]);
            i += 1;
        }
    }
    out
}

/// sanitize_webhook_name: Webhook の表示名に使えない文字列
/// （「discord」「clyde」など）を避けて、1〜80 文字にする。
pub fn sanitize_webhook_name(name: &str) -> String {
    let mut text = name.trim().to_string();
    text = insert_zwsp(&text, "discord", 4);
    text = insert_zwsp(&text, "clyde", 3);
    if text.eq_ignore_ascii_case("everyone") || text.eq_ignore_ascii_case("here") {
        text = format!("{text}さん");
    }
    let truncated: String = text.chars().take(80).collect();
    let truncated = truncated.trim().to_string();
    if truncated.is_empty() {
        "名無し".to_string()
    } else {
        truncated
    }
}

/// 認証フォームの回答検証（QuestionModal.on_submit の判定部）。
/// 問題があれば利用者向け文面、無ければ None。
/// ans4 は大文字化済みの値を受け取る（"Y"/"N"/"Ｙ"/"Ｎ"）。
pub fn validate_answers(ans1: &str, ans3: &str, ans4_upper: &str) -> Option<&'static str> {
    if ans1.is_empty() || ans1.chars().count() > 5 {
        return Some("あだ名は5文字以内で入力してください。");
    }
    if !matches!(ans3, "堅実型" | "発想型") {
        return Some("3つ目の質問は「堅実型」または「発想型」で回答してください。");
    }
    if !matches!(ans4_upper, "Y" | "N" | "Ｙ" | "Ｎ") {
        return Some("4つ目の質問は Y または N で回答してください。");
    }
    None
}

/// 自己紹介の投稿文（原本の content 組み立て）。
pub fn intro_content(ans1: &str, ans2: &str, ans3: &str, ans4: &str) -> String {
    format!("\n{ans1}\n\n\n{ans2}\n\n\n{ans3}\n\n\n{ans4}")
}

/// 認証ボタンの custom_id から、パネルに書かれたロール指定を取り出す。
/// "verify_button:<...>" のときだけ Some（中身は "settings" か ID 文字列）。
pub fn panel_role_from_custom_id(custom_id: &str) -> Option<&str> {
    custom_id.strip_prefix(VERIFY_BUTTON_PREFIX)
}

/// start_verification のロール解決: パネル指定が数字ならその ID、
/// そうでなければ保存済み設定のロール。
pub fn resolve_role_id(panel_role: &str, settings: &AuthSettings) -> Option<i64> {
    if !panel_role.is_empty() && panel_role.bytes().all(|b| b.is_ascii_digit()) {
        panel_role.parse().ok().or(settings.role_id)
    } else {
        settings.role_id
    }
}

/// ロール付与ボタンの custom_id（ロール未設定なら旧パネル ID）。
pub fn verify_button_custom_id(role_id: Option<i64>) -> String {
    match role_id {
        Some(id) => format!("{VERIFY_BUTTON_PREFIX}{id}"),
        None => PANEL_SETTINGS_ID.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    #[test]
    fn settings_defaults() {
        // オラクル auth_settings_9 / auth_settings_10
        assert_eq!(
            auth_settings(&obj(vec![
                ("enabled", Json::Bool(false)),
                ("role_id", Json::Int(5)),
            ])),
            AuthSettings {
                enabled: false,
                role_id: Some(5),
                intro_channel_id: INTRO_CHANNEL_ID
            }
        );
        assert_eq!(
            auth_settings(&obj(vec![])),
            AuthSettings {
                enabled: true,
                role_id: None,
                intro_channel_id: INTRO_CHANNEL_ID
            }
        );
        // intro_channel_id が 0 のときは既定値に倒れる（原本の or 判定）
        assert_eq!(
            auth_settings(&obj(vec![("intro_channel_id", Json::Int(0))])).intro_channel_id,
            INTRO_CHANNEL_ID
        );
        assert_eq!(
            auth_settings(&obj(vec![("intro_channel_id", Json::Int(777))])).intro_channel_id,
            777
        );
    }

    #[test]
    fn sanitize_cases() {
        // オラクル sanitize（\u{200b} はゼロ幅スペース）
        assert_eq!(sanitize_webhook_name(""), "名無し");
        assert_eq!(sanitize_webhook_name(" "), "名無し");
        assert_eq!(
            sanitize_webhook_name("Discord User"),
            "Disc\u{200B}ord User"
        );
        assert_eq!(sanitize_webhook_name("DISCORD"), "DISC\u{200B}ORD");
        assert_eq!(sanitize_webhook_name("xdiscordx"), "xdisc\u{200B}ordx");
        assert_eq!(sanitize_webhook_name("Clyde"), "Cly\u{200B}de");
        assert_eq!(sanitize_webhook_name("CLYDE!"), "CLY\u{200B}DE!");
        assert_eq!(sanitize_webhook_name("everyone"), "everyoneさん");
        assert_eq!(sanitize_webhook_name("Here"), "Hereさん");
        assert_eq!(sanitize_webhook_name("あ").chars().count(), 1);
        assert_eq!(sanitize_webhook_name(&"あ".repeat(100)).chars().count(), 80);
        assert_eq!(sanitize_webhook_name("dis"), "dis");
        assert_eq!(sanitize_webhook_name("cly"), "cly");
        assert_eq!(
            sanitize_webhook_name("discordclyde"),
            "disc\u{200B}ordcly\u{200B}de"
        );
    }

    #[test]
    fn answers_and_role_resolution() {
        assert_eq!(validate_answers("あだ名", "堅実型", "Y"), None);
        assert_eq!(
            validate_answers("あだ名が長い", "堅実型", "Y"),
            Some("あだ名は5文字以内で入力してください。")
        );
        assert_eq!(
            validate_answers("", "堅実型", "Y"),
            Some("あだ名は5文字以内で入力してください。")
        );
        assert_eq!(
            validate_answers("ok", "中間型", "Y"),
            Some("3つ目の質問は「堅実型」または「発想型」で回答してください。")
        );
        assert_eq!(
            validate_answers("ok", "発想型", "X"),
            Some("4つ目の質問は Y または N で回答してください。")
        );
        assert_eq!(validate_answers("ok", "発想型", "Ｎ"), None);
        assert_eq!(
            intro_content("a", "b", "堅実型", "Y"),
            "\na\n\n\nb\n\n\n堅実型\n\n\nY"
        );
        let settings = AuthSettings {
            enabled: true,
            role_id: Some(42),
            intro_channel_id: INTRO_CHANNEL_ID,
        };
        assert_eq!(resolve_role_id("123", &settings), Some(123));
        assert_eq!(resolve_role_id("settings", &settings), Some(42));
        assert_eq!(panel_role_from_custom_id("verify_button:123"), Some("123"));
        assert_eq!(panel_role_from_custom_id("other:123"), None);
        assert_eq!(verify_button_custom_id(Some(7)), "verify_button:7");
        assert_eq!(verify_button_custom_id(None), PANEL_SETTINGS_ID);
    }
}
