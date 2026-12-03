//! 参加・退出メッセージの純粋ロジック。
//! 元: core/support/server_assist/features/welcome.py
//!
//! 設定の正規化、画像カードのテーマ表とテーマ切替、カード表示名の
//! サニタイズ、Embed フッタや送信先の解決を移植する。画像カードの
//! 描画そのもの（Pillow）と送信は対象外。
//!
//! Python 版との差分:
//! - welcome/goodbye のチャンネル ID は Python 版が `isinstance(v, int)`
//!   （bool 除外なし）で判定するため、`True` は 1 として通る癖をそのまま
//!   再現する（`as_int_loose`）。float は落ちる。
//! - フォント探索はファイルシステム依存のため対象外。テーマの色定義と
//!   レイアウト定数だけを保持する。

use super::{py_str, setting_bool, truncate_chars, Json};

pub const KEY: &str = "welcome";
pub const LABEL: &str = "参加・退出メッセージ";
pub const DESCRIPTION: &str = "メンバーの参加・退出を、選んだチャンネルへお知らせします。";
pub const ORDER: u32 = 10;

pub const MAX_MESSAGE: usize = 1500;
pub const DEFAULT_WELCOME: &str = "**{user}** さん、{server} へようこそ！";
pub const DEFAULT_GOODBYE: &str = "**{name}** さんが退出しました。";
pub const PLACEHOLDERS: &str = "{user} / {name} / {server} / {count} / {id}";

/// 画像カードのテーマ（色は RGB）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardTheme {
    pub key: &'static str,
    pub label: &'static str,
    pub bg: (u8, u8, u8),
    pub ink: (u8, u8, u8),
    pub mute: (u8, u8, u8),
    pub accent: (u8, u8, u8),
    pub ring: (u8, u8, u8),
    pub line: (u8, u8, u8),
}

/// `CARD_THEMES`（定義順＝テーマ切替ボタンの巡回順）。
pub const CARD_THEMES: [CardTheme; 5] = [
    CardTheme {
        key: "white",
        label: "ホワイト",
        bg: (255, 255, 255),
        ink: (44, 52, 74),
        mute: (150, 156, 170),
        accent: (59, 91, 255),
        ring: (127, 178, 201),
        line: (228, 232, 240),
    },
    CardTheme {
        key: "blue",
        label: "ブルー",
        bg: (233, 240, 255),
        ink: (35, 48, 84),
        mute: (120, 134, 168),
        accent: (37, 99, 235),
        ring: (96, 165, 250),
        line: (203, 219, 250),
    },
    CardTheme {
        key: "pink",
        label: "ピンク",
        bg: (255, 241, 246),
        ink: (84, 40, 62),
        mute: (178, 130, 152),
        accent: (236, 72, 153),
        ring: (249, 168, 212),
        line: (251, 207, 232),
    },
    CardTheme {
        key: "green",
        label: "グリーン",
        bg: (238, 250, 242),
        ink: (36, 64, 48),
        mute: (128, 160, 140),
        accent: (22, 163, 74),
        ring: (134, 239, 172),
        line: (204, 238, 216),
    },
    CardTheme {
        key: "dark",
        label: "ダーク",
        bg: (32, 36, 48),
        ink: (238, 241, 248),
        mute: (150, 158, 176),
        accent: (129, 160, 255),
        ring: (96, 118, 178),
        line: (62, 70, 90),
    },
];

pub const DEFAULT_CARD_THEME: &str = "white";
pub const CARD_W: u32 = 1000;
pub const CARD_H: u32 = 360;

/// テーマを引く（未知のキーは既定テーマに倒す。`CARD_THEMES.get(theme)
/// or CARD_THEMES[DEFAULT]` 相当）。
pub fn card_theme(key: &str) -> &'static CardTheme {
    CARD_THEMES
        .iter()
        .find(|theme| theme.key == key)
        .unwrap_or(&CARD_THEMES[0])
}

/// テーマ切替ボタンの遷移: 現在のテーマの次を巡回で返す。
/// 空や未指定は既定テーマとして扱い、未知のキーは既定テーマを返す。
pub fn next_card_theme(current: Option<&str>) -> &'static str {
    let current = match current {
        Some(value) if !value.is_empty() => value,
        _ => DEFAULT_CARD_THEME,
    };
    match CARD_THEMES.iter().position(|theme| theme.key == current) {
        Some(index) => CARD_THEMES[(index + 1) % CARD_THEMES.len()].key,
        None => DEFAULT_CARD_THEME,
    }
}

/// 参加・退出メッセージの設定（`settings` の正規化結果）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WelcomeSettings {
    pub welcome_enabled: bool,
    pub goodbye_enabled: bool,
    pub welcome_channel_id: Option<i64>,
    pub goodbye_channel_id: Option<i64>,
    pub welcome_message: String,
    pub goodbye_message: String,
    pub welcome_image_enabled: bool,
    pub welcome_image_theme: String,
}

fn channel_id(raw: &Json, key: &str) -> Option<i64> {
    // Python 版は isinstance(v, int) のみ（bool も通る）。
    raw.get(key).and_then(|v| v.as_int_loose())
}

fn message(raw: &Json, key: &str, default: &str) -> String {
    let text = match raw.get(key) {
        Some(value) if value.truthy() => py_str(value),
        _ => default.to_string(),
    };
    truncate_chars(&text, MAX_MESSAGE)
}

/// `settings(guild_id)`: 生の設定 dict を正規化する。
pub fn settings(raw: &Json) -> WelcomeSettings {
    let theme = match raw.get("welcome_image_theme") {
        Some(Json::Str(value)) if CARD_THEMES.iter().any(|t| t.key == value) => value.clone(),
        _ => DEFAULT_CARD_THEME.to_string(),
    };
    WelcomeSettings {
        welcome_enabled: setting_bool(raw, "welcome_enabled"),
        goodbye_enabled: setting_bool(raw, "goodbye_enabled"),
        welcome_channel_id: channel_id(raw, "welcome_channel_id"),
        goodbye_channel_id: channel_id(raw, "goodbye_channel_id"),
        welcome_message: message(raw, "welcome_message", DEFAULT_WELCOME),
        goodbye_message: message(raw, "goodbye_message", DEFAULT_GOODBYE),
        welcome_image_enabled: setting_bool(raw, "welcome_image_enabled"),
        welcome_image_theme: theme,
    }
}

/// メッセージ種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MessageKind {
    Welcome,
    Goodbye,
}

/// `_send` の送信先と文面の解決。退出は送信先が無ければ参加用に
/// フォールバックする。
pub fn send_target(settings: &WelcomeSettings, kind: MessageKind) -> (Option<i64>, &str) {
    // Python 版は _send でも `or DEFAULT` を掛けるため、空文は既定文に倒す
    // （settings() を通した値では到達しない）。
    match kind {
        MessageKind::Welcome => (
            settings.welcome_channel_id,
            if settings.welcome_message.is_empty() {
                DEFAULT_WELCOME
            } else {
                &settings.welcome_message
            },
        ),
        MessageKind::Goodbye => (
            settings.goodbye_channel_id.or(settings.welcome_channel_id),
            if settings.goodbye_message.is_empty() {
                DEFAULT_GOODBYE
            } else {
                &settings.goodbye_message
            },
        ),
    }
}

/// 参加/退出フックが通知すべきか（Bot は対象外、種別ごとの有効フラグ）。
pub fn should_notify(settings: &WelcomeSettings, kind: MessageKind, is_bot: bool) -> bool {
    if is_bot {
        return false;
    }
    match kind {
        MessageKind::Welcome => settings.welcome_enabled,
        MessageKind::Goodbye => settings.goodbye_enabled,
    }
}

/// `build_embed` のフッタ: `"{サーバー名} • {参加|退出}"` に、
/// メンバー数が 0 以上なら `" • {count}人"` を足す。
pub fn footer_text(
    guild_name: Option<&str>,
    kind: MessageKind,
    member_count: Option<i64>,
) -> String {
    let label = match kind {
        MessageKind::Welcome => "参加",
        MessageKind::Goodbye => "退出",
    };
    let mut footer = format!("{} • {}", guild_name.unwrap_or("サーバー"), label);
    if let Some(count) = member_count {
        if count >= 0 {
            footer += &format!(" • {}人", count);
        }
    }
    footer
}

/// `_card_safe_name`: カードに描く名前から絵文字帯・制御文字を落とす。
/// 空になったら「メンバー」。
pub fn card_safe_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .filter(|ch| {
            let o = *ch as u32;
            !(o >= 0x1F000
                || (0x2190..=0x2BFF).contains(&o)
                || matches!(o, 0x200D | 0xFE0F | 0xFE0E)
                || o < 0x20)
        })
        .collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() {
        "メンバー".to_string()
    } else {
        trimmed.to_string()
    }
}

/// 画像カードのサブ行: `"{サーバー名} へようこそ！"` に、メンバー数が
/// 0 以上なら `" • メンバー {count}人"` を足す（`render_welcome_card`）。
pub fn card_sub_text(guild_name: &str, member_count: Option<i64>) -> String {
    let mut sub = format!("{} へようこそ！", card_safe_name(guild_name));
    if let Some(count) = member_count {
        if count >= 0 {
            sub += &format!(" • メンバー {}人", count);
        }
    }
    sub
}

/// 編集モーダル送信時の文面正規化: 空白だけなら既定文に戻し、
/// MAX_MESSAGE 文字に切り捨てる。
pub fn normalize_message_input(text: &str, kind: MessageKind) -> String {
    let trimmed = text.trim();
    let value = if trimmed.is_empty() {
        match kind {
            MessageKind::Welcome => DEFAULT_WELCOME,
            MessageKind::Goodbye => DEFAULT_GOODBYE,
        }
    } else {
        trimmed
    };
    truncate_chars(value, MAX_MESSAGE)
}

#[cfg(test)]
mod tests {
    use super::super::obj;
    use super::*;

    #[test]
    fn card_themes_match_oracle() {
        let keys: Vec<&str> = CARD_THEMES.iter().map(|t| t.key).collect();
        assert_eq!(keys, vec!["white", "blue", "pink", "green", "dark"]);
        let pink = card_theme("pink");
        assert_eq!(pink.label, "ピンク");
        assert_eq!(pink.bg, (255, 241, 246));
        assert_eq!(pink.accent, (236, 72, 153));
        assert_eq!(card_theme("unknown").key, "white");
        assert_eq!(card_theme("dark").line, (62, 70, 90));
    }

    #[test]
    fn next_theme_matches_oracle() {
        let cases = [
            (Some("white"), "blue"),
            (Some("blue"), "pink"),
            (Some("pink"), "green"),
            (Some("green"), "dark"),
            (Some("dark"), "white"),
            (Some("???"), "white"),
            (None, "blue"),
            (Some(""), "blue"),
        ];
        for (current, expected) in cases {
            assert_eq!(next_card_theme(current), expected, "current={:?}", current);
        }
    }

    #[test]
    fn settings_matches_oracle() {
        let s = settings(&obj(vec![
            ("welcome_enabled", Json::Bool(true)),
            ("goodbye_enabled", Json::Int(0)),
            ("welcome_channel_id", Json::Int(111)),
            ("goodbye_channel_id", Json::Str("222".into())),
            ("welcome_message", Json::Str("hi".into())),
            ("goodbye_message", Json::Str(String::new())),
            ("welcome_image_enabled", Json::Int(1)),
            ("welcome_image_theme", Json::Str("pink".into())),
        ]));
        assert_eq!(
            s,
            WelcomeSettings {
                welcome_enabled: true,
                goodbye_enabled: false,
                welcome_channel_id: Some(111),
                goodbye_channel_id: None,
                welcome_message: "hi".into(),
                goodbye_message: DEFAULT_GOODBYE.into(),
                welcome_image_enabled: true,
                welcome_image_theme: "pink".into(),
            }
        );
        // bool のチャンネル ID は Python 版どおり通る（1 になる）
        let s = settings(&obj(vec![
            ("welcome_message", Json::Str("x".repeat(2000))),
            ("welcome_image_theme", Json::Str("unknown".into())),
            ("welcome_channel_id", Json::Bool(true)),
            ("goodbye_channel_id", Json::Num(12.0)),
        ]));
        assert_eq!(s.welcome_channel_id, Some(1));
        assert_eq!(s.goodbye_channel_id, None);
        assert_eq!(s.welcome_message.chars().count(), MAX_MESSAGE);
        assert_eq!(s.welcome_image_theme, "white");
        // 既定値
        let s = settings(&obj(vec![]));
        assert_eq!(s.welcome_message, DEFAULT_WELCOME);
        assert_eq!(s.goodbye_message, DEFAULT_GOODBYE);
        // 数値は str() 化される
        let s = settings(&obj(vec![
            ("welcome_message", Json::Int(123)),
            ("goodbye_message", Json::Null),
        ]));
        assert_eq!(s.welcome_message, "123");
        assert_eq!(s.goodbye_message, DEFAULT_GOODBYE);
    }

    #[test]
    fn safe_name_matches_oracle() {
        let cases = [
            ("太郎", "太郎"),
            ("a🎉b", "ab"),
            ("→矢印", "矢印"),
            ("a\u{1}b", "ab"),
            ("🎉", "メンバー"),
            ("  前後  ", "前後"),
            ("", "メンバー"),
            ("a\u{200d}b", "ab"),
            ("星⭐", "星"),
            ("①", "メンバー"),
            ("é", "é"),
        ];
        for (input, expected) in cases {
            assert_eq!(card_safe_name(input), expected, "input={:?}", input);
        }
    }

    #[test]
    fn send_target_matches_oracle() {
        let full = WelcomeSettings {
            welcome_enabled: true,
            goodbye_enabled: true,
            welcome_channel_id: Some(1),
            goodbye_channel_id: Some(2),
            welcome_message: "W".into(),
            goodbye_message: "G".into(),
            welcome_image_enabled: false,
            welcome_image_theme: "white".into(),
        };
        assert_eq!(send_target(&full, MessageKind::Welcome), (Some(1), "W"));
        assert_eq!(send_target(&full, MessageKind::Goodbye), (Some(2), "G"));
        let partial = WelcomeSettings {
            goodbye_channel_id: None,
            goodbye_message: DEFAULT_GOODBYE.into(),
            welcome_message: String::new(),
            ..full.clone()
        };
        assert_eq!(
            send_target(&partial, MessageKind::Goodbye),
            (Some(1), DEFAULT_GOODBYE)
        );
        let empty = WelcomeSettings {
            welcome_channel_id: None,
            welcome_message: DEFAULT_WELCOME.into(),
            ..partial
        };
        assert_eq!(
            send_target(&empty, MessageKind::Welcome),
            (None, DEFAULT_WELCOME)
        );
    }

    #[test]
    fn footer_matches_oracle() {
        assert_eq!(
            footer_text(Some("鯖"), MessageKind::Welcome, Some(5)),
            "鯖 • 参加 • 5人"
        );
        assert_eq!(
            footer_text(Some("鯖"), MessageKind::Goodbye, Some(0)),
            "鯖 • 退出 • 0人"
        );
        assert_eq!(
            footer_text(Some("鯖"), MessageKind::Welcome, None),
            "鯖 • 参加"
        );
        assert_eq!(
            footer_text(Some("鯖"), MessageKind::Welcome, Some(-1)),
            "鯖 • 参加"
        );
        assert_eq!(
            footer_text(None, MessageKind::Welcome, None),
            "サーバー • 参加"
        );
    }

    #[test]
    fn notify_gate_and_card_sub() {
        let s = settings(&obj(vec![("welcome_enabled", Json::Bool(true))]));
        assert!(should_notify(&s, MessageKind::Welcome, false));
        assert!(!should_notify(&s, MessageKind::Welcome, true));
        assert!(!should_notify(&s, MessageKind::Goodbye, false));
        assert_eq!(
            card_sub_text("鯖🎉", Some(3)),
            "鯖 へようこそ！ • メンバー 3人"
        );
        assert_eq!(card_sub_text("鯖", None), "鯖 へようこそ！");
        assert_eq!(card_sub_text("鯖", Some(-1)), "鯖 へようこそ！");
    }

    #[test]
    fn normalize_message_input_defaults() {
        assert_eq!(
            normalize_message_input("  ", MessageKind::Welcome),
            DEFAULT_WELCOME
        );
        assert_eq!(
            normalize_message_input(" やあ ", MessageKind::Goodbye),
            "やあ"
        );
    }
}
