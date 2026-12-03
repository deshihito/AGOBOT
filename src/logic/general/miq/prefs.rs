//! MIQ のユーザー設定 (prefs) の解釈・保存規則と、設定パネルの文言。
//!
//! 元: core/general/miq/miq.py の MIQ_DEFAULT_PREFS / miq_get_prefs /
//!     miq_save_prefs の整形規則 / miq_is_refusing / miq_render_options /
//!     is_miq_trigger / MiqMixin._miq_cooldown_ok、
//!     core/general/miq/miq_ui.py の MIQ_TOGGLES / MIQ_OUTPUT_TIMEOUT /
//!     MiqSettingsView.embed / MiqRefuseView.embed の文面。
//! ファイル保存そのもの (JSON の読み書き・原子差し替え) は対象外で、
//! ここでは保存内容の整形と「保存するか/消すか」の決定までを扱う。

use std::collections::HashMap;

use super::formats::{format_known, format_label, theme_known, theme_label, MIQ_COOLDOWN};
use super::json::{py_strip, Json};

/// 設定パネルのトグル項目 (miq_ui.py MIQ_TOGGLES)。(フィールド, ラベル)
pub const MIQ_TOGGLES: &[(&str, &str)] = &[
    ("grayscale", "モノクロ"),
    ("color_text", "文字色連動"),
    ("flip", "左右反転"),
    ("bold", "太字"),
    ("full", "全面レイアウト"),
];

/// 生成メッセージの操作 View が有効な秒数 (miq_ui.py MIQ_OUTPUT_TIMEOUT)。
pub const MIQ_OUTPUT_TIMEOUT: i64 = 3600;

/// MIQ のユーザー設定 (MIQ_DEFAULT_PREFS の型付き表現)。
/// フィールド順は Python の dict の定義順に合わせる。
#[derive(Debug, Clone, PartialEq)]
pub struct MiqPrefs {
    pub grayscale: bool,
    pub color_text: bool,
    pub flip: bool,
    pub bold: bool,
    pub full: bool,
    pub gif: bool,
    pub font: Option<String>,
    pub theme: String,
    pub format: String,
    pub refuse: bool,
}

impl Default for MiqPrefs {
    fn default() -> Self {
        MiqPrefs {
            grayscale: true,
            color_text: false,
            flip: false,
            bold: false,
            full: false,
            gif: false,
            font: None,
            theme: "bw".to_string(),
            format: "random".to_string(),
            refuse: false,
        }
    }
}

/// 既定設定の JSON 表現 (MIQ_DEFAULT_PREFS)。
pub fn default_prefs_json() -> Json {
    Json::Obj(vec![
        ("grayscale".into(), Json::Bool(true)),
        ("color_text".into(), Json::Bool(false)),
        ("flip".into(), Json::Bool(false)),
        ("bold".into(), Json::Bool(false)),
        ("full".into(), Json::Bool(false)),
        ("gif".into(), Json::Bool(false)),
        ("font".into(), Json::Null),
        ("theme".into(), Json::Str("bw".into())),
        ("format".into(), Json::Str("random".into())),
        ("refuse".into(), Json::Bool(false)),
    ])
}

/// ユーザーの MIQ 設定を返す (miq_get_prefs)。
/// 未設定の項目は既定値、壊れた値は無視する。
/// users は保存データの "users" オブジェクト ({str(user_id): raw})。
pub fn get_prefs(users: &Json, user_id: i64) -> MiqPrefs {
    let mut prefs = MiqPrefs::default();
    let raw = users.get(&user_id.to_string());
    let raw = match raw {
        Some(obj @ Json::Obj(_)) => obj,
        _ => return prefs,
    };
    for (key, slot) in [
        ("grayscale", &mut prefs.grayscale),
        ("color_text", &mut prefs.color_text),
        ("flip", &mut prefs.flip),
        ("bold", &mut prefs.bold),
        ("full", &mut prefs.full),
        ("gif", &mut prefs.gif),
        ("refuse", &mut prefs.refuse),
    ] {
        if let Some(Json::Bool(b)) = raw.get(key) {
            *slot = *b;
        }
    }
    if let Some(s) = raw.get("theme").and_then(|v| v.as_str()) {
        if theme_known(s) {
            prefs.theme = s.to_string();
        }
    }
    if let Some(s) = raw.get("format").and_then(|v| v.as_str()) {
        if format_known(s) {
            prefs.format = s.to_string();
        }
    }
    if let Some(s) = raw.get("font").and_then(|v| v.as_str()) {
        prefs.font = Some(s.to_string());
    }
    prefs
}

/// そのユーザーが「自分のメッセージの引用を拒否」しているか
/// (miq_is_refusing)。
pub fn is_refusing(users: &Json, user_id: Option<i64>) -> bool {
    match user_id {
        None => false,
        Some(id) => get_prefs(users, id).refuse,
    }
}

/// miq_save_prefs の保存前整形: MIQ_DEFAULT_PREFS のキーだけを残し、
/// 不正な format は既定 ("random") に戻す。型の検証はしない
/// (Python 版も prefs.get(key, default) の素通し)。
pub fn clean_prefs_for_save(input: &Json) -> Json {
    let mut pairs: Vec<(String, Json)> = Vec::new();
    if let Json::Obj(defaults) = default_prefs_json() {
        for (key, default) in defaults {
            let value = input.get(&key).cloned().unwrap_or(default);
            pairs.push((key, value));
        }
    }
    let mut clean = Json::Obj(pairs);
    let format_ok = matches!(clean.get("format"), Some(Json::Str(s)) if format_known(s));
    if !format_ok {
        if let Json::Obj(pairs) = &mut clean {
            for (k, v) in pairs.iter_mut() {
                if k == "format" {
                    *v = Json::Str("random".into());
                }
            }
        }
    }
    clean
}

/// 整形済み prefs を保存すべきか。既定値と完全一致する場合は
/// 保存せず既存エントリを消す (miq_save_prefs の規則)。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SaveAction {
    /// users にエントリを保存する。
    Store,
    /// 既定値どおりなのでエントリを残さない (あれば消す)。
    Remove,
}

/// clean_prefs_for_save の結果に対する保存判断。
pub fn save_action(clean: &Json) -> SaveAction {
    if *clean == default_prefs_json() {
        SaveAction::Remove
    } else {
        SaveAction::Store
    }
}

// ------------------------------------------------------------
// フォント選択肢と描画引数 (miq_render_options)
// ------------------------------------------------------------

/// 利用可能なフォント1件 (key, label, path)。
#[derive(Debug, Clone, PartialEq)]
pub struct FontOption {
    pub key: String,
    pub label: String,
    pub path: Option<String>,
}

/// 設定パネルでの現在のフォントキー (MiqSettingsView.current_font_key)。
/// 保存値が選択肢に無ければ先頭のフォントに倒す。
pub fn current_font_key(font: Option<&str>, fonts: &[FontOption]) -> Option<String> {
    if let Some(f) = font {
        if fonts.iter().any(|o| o.key == f) {
            return Some(f.to_string());
        }
    }
    fonts.first().map(|o| o.key.clone())
}

/// render_miq_* に渡す描画引数 (miq_render_options の戻り値)。
#[derive(Debug, Clone, PartialEq)]
pub struct RenderOptions {
    pub watermark: String,
    pub grayscale: bool,
    pub color_text: bool,
    pub flip: bool,
    pub bold: bool,
    pub full: bool,
    pub font_path: Option<String>,
    pub theme: String,
    pub format: String,
}

/// 保存済み設定を render_miq_* に渡す引数へ変換する (miq_render_options)。
/// prefs は dict 相当の Json。fonts は _miq_available_fonts の結果で、
/// 常に1件以上ある前提 (空の場合は font_path が None になる)。
pub fn render_options(prefs: &Json, fonts: &[FontOption], bot_user: Option<&str>) -> RenderOptions {
    let font_key = prefs.get("font").and_then(|v| v.as_str());
    let font_path = fonts
        .iter()
        .find(|f| Some(f.key.as_str()) == font_key)
        .map(|f| f.path.clone())
        .unwrap_or_else(|| fonts.first().and_then(|f| f.path.clone()));
    let theme = prefs
        .get("theme")
        .and_then(|v| v.as_str())
        .filter(|s| theme_known(s))
        .unwrap_or("bw")
        .to_string();
    let format = prefs
        .get("format")
        .and_then(|v| v.as_str())
        .filter(|s| format_known(s))
        .unwrap_or("quote")
        .to_string();
    let truthy = |key: &str| prefs.get(key).map(|v| v.py_truthy()).unwrap_or(false);
    RenderOptions {
        watermark: bot_user.unwrap_or("").to_string(),
        grayscale: truthy("grayscale"),
        color_text: truthy("color_text"),
        flip: truthy("flip"),
        bold: truthy("bold"),
        full: truthy("full"),
        font_path,
        theme,
        format,
    }
}

// ------------------------------------------------------------
// クールダウン (MiqMixin._miq_cooldown_ok)
// ------------------------------------------------------------

/// MIQ 生成クールダウンの状態。now は単調時計の秒 (time.monotonic 相当)。
#[derive(Debug, Default)]
pub struct MiqCooldown {
    last: HashMap<i64, f64>,
}

impl MiqCooldown {
    pub fn new() -> Self {
        Self::default()
    }

    /// クールダウンを通過できるか。通過時は最終生成時刻を記録し、
    /// 記録が 500 件を超えたら 60 秒以上前のものを捨てる。
    pub fn check(&mut self, user_id: i64, now: f64) -> bool {
        let prev = self.last.get(&user_id).copied().unwrap_or(0.0);
        if now - prev < MIQ_COOLDOWN {
            return false;
        }
        self.last.insert(user_id, now);
        if self.last.len() > 500 {
            self.last.retain(|_, v| now - *v < 60.0);
        }
        true
    }
}

// ------------------------------------------------------------
// トリガー判定 (is_miq_trigger)
// ------------------------------------------------------------

/// メンション `<@id>` / `<@!id>` をすべて取り除く
/// (re.sub(r"<@!?\d+>", "", content) 相当)。
fn strip_mentions(content: &str) -> String {
    let chars: Vec<char> = content.chars().collect();
    let n = chars.len();
    let mut out = String::new();
    let mut i = 0;
    while i < n {
        if chars[i] == '<' && chars.get(i + 1) == Some(&'@') {
            let mut j = i + 2;
            if chars.get(j) == Some(&'!') {
                j += 1;
            }
            let digit_start = j;
            while j < n && chars[j].is_numeric() {
                j += 1;
            }
            if j > digit_start && chars.get(j) == Some(&'>') {
                i = j + 1;
                continue;
            }
        }
        out.push(chars[i]);
        i += 1;
    }
    out
}

/// 「引用したいメッセージに返信して `@BOT miq`」と送られたメッセージか。
pub fn is_miq_trigger(content: &str, has_reference: bool, bot_id: Option<i64>) -> bool {
    let bot_id = match bot_id {
        Some(id) => id,
        None => return false,
    };
    if !has_reference {
        return false;
    }
    if !content.contains(&format!("<@{bot_id}>")) && !content.contains(&format!("<@!{bot_id}>")) {
        return false;
    }
    py_strip(&strip_mentions(content)).to_lowercase() == "miq"
}

// ------------------------------------------------------------
// 設定パネルの文面 (miq_ui.py の embed)
// ------------------------------------------------------------

fn onoff(value: bool) -> &'static str {
    if value {
        "ON"
    } else {
        "OFF"
    }
}

/// MIQ設定パネルの説明文 (MiqSettingsView.embed の description)。
pub fn settings_summary(prefs: &MiqPrefs, fonts: &[FontOption]) -> String {
    let font_key = current_font_key(prefs.font.as_deref(), fonts);
    let font_label = font_key
        .as_ref()
        .and_then(|k| fonts.iter().find(|f| &f.key == k).map(|f| f.label.clone()))
        .unwrap_or_else(|| font_key.clone().unwrap_or_default());
    let theme_label = theme_label(&prefs.theme)
        .unwrap_or_else(|| theme_label("bw").unwrap())
        .to_string();
    let format_label = format_label(&prefs.format)
        .unwrap_or_else(|| format_label("random").unwrap())
        .to_string();
    let lines = [
        "**作り方**".to_string(),
        "・メッセージを右クリック(スマホは長押し) → アプリ → **引用画像にする**".to_string(),
        "・引用したいメッセージに返信して、`@BOT miq` と送信".to_string(),
        "".to_string(),
        "**見た目**（あなたがMIQを作る時に使われます）".to_string(),
        format!("フォーマット: `{format_label}`"),
        format!(
            "モノクロ: `{}`　文字色連動: `{}`　左右反転: `{}`",
            onoff(prefs.grayscale),
            onoff(prefs.color_text),
            onoff(prefs.flip)
        ),
        format!(
            "太字: `{}`　全面レイアウト: `{}`　GIF出力: `{}`",
            onoff(prefs.bold),
            onoff(prefs.full),
            onoff(prefs.gif)
        ),
        format!("フォント: `{font_label}`　配色: `{theme_label}`"),
        "".to_string(),
        "**引用の拒否**".to_string(),
        format!("あなたのメッセージの引用を拒否: `{}`", onoff(prefs.refuse)),
        "ONにすると、他の人はあなたのメッセージをMIQにできません（自分の引用は可能）。".to_string(),
    ];
    lines.join("\n")
}

/// 引用拒否パネルの説明文 (MiqRefuseView.embed の description)。
pub fn refuse_summary(refuse: bool) -> String {
    [
        format!("あなたのメッセージの引用を拒否: `{}`", onoff(refuse)),
        "ONにすると、他の人はあなたのメッセージをMIQにできません（自分の引用は可能）。".to_string(),
        "見た目の設定は「MIQ設定（見た目・引用拒否）」から変更できます。".to_string(),
    ]
    .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn users(pairs: Vec<(&str, Json)>) -> Json {
        Json::Obj(pairs.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }

    fn obj(pairs: Vec<(&str, Json)>) -> Json {
        users(pairs)
    }

    #[test]
    fn get_prefs_matches_python() {
        // オラクル: miq_get_prefs の実測
        let d = MiqPrefs::default();
        assert_eq!(get_prefs(&users(vec![]), 12345), d);

        let raw = users(vec![(
            "12345",
            obj(vec![
                ("grayscale", Json::Bool(false)),
                ("theme", Json::Str("navy".into())),
                ("format", Json::Str("manga".into())),
                ("font", Json::Str("mplus".into())),
                ("refuse", Json::Bool(true)),
            ]),
        )]);
        let p = get_prefs(&raw, 12345);
        assert!(!p.grayscale);
        assert_eq!(p.theme, "navy");
        assert_eq!(p.format, "manga");
        assert_eq!(p.font.as_deref(), Some("mplus"));
        assert!(p.refuse);

        // 壊れた値は無視される (bool 以外の bool 項目、未知の theme/format、非文字列 font)
        let raw = users(vec![(
            "12345",
            obj(vec![
                ("grayscale", Json::Str("yes".into())),
                ("theme", Json::Str("unknown".into())),
                ("format", Json::Str("bogus".into())),
                ("font", Json::Int(42)),
                ("bold", Json::Int(1)),
            ]),
        )]);
        assert_eq!(get_prefs(&raw, 12345), d);

        // dict でない raw / 他人のエントリは既定値
        let raw = users(vec![("12345", Json::Str("not-a-dict".into()))]);
        assert_eq!(get_prefs(&raw, 12345), d);
        let raw = users(vec![("999", obj(vec![("grayscale", Json::Bool(false))]))]);
        assert_eq!(get_prefs(&raw, 12345), d);
    }

    #[test]
    fn refusing_matches_python() {
        let raw = users(vec![("12345", obj(vec![("refuse", Json::Bool(true))]))]);
        assert!(!is_refusing(&raw, None));
        assert!(is_refusing(&raw, Some(12345)));
        assert!(!is_refusing(&raw, Some(999)));
    }

    #[test]
    fn save_cleaning_matches_python() {
        // オラクル: miq_save_prefs の実測
        // 既定どおりなら保存しない
        let clean = clean_prefs_for_save(&default_prefs_json());
        assert_eq!(clean, default_prefs_json());
        assert_eq!(save_action(&clean), SaveAction::Remove);

        // theme だけ変更 + 未知キーは落ちる
        let mut input = default_prefs_json();
        if let Json::Obj(pairs) = &mut input {
            for (k, v) in pairs.iter_mut() {
                if k == "theme" {
                    *v = Json::Str("navy".into());
                }
            }
            pairs.push(("bogus_key".into(), Json::Int(1)));
        }
        let clean = clean_prefs_for_save(&input);
        assert_eq!(clean.get("theme").and_then(|v| v.as_str()), Some("navy"));
        assert!(clean.get("bogus_key").is_none());
        assert_eq!(save_action(&clean), SaveAction::Store);

        // 不正な format は "random" に戻され、結果が既定と一致すれば保存しない
        let mut input = default_prefs_json();
        if let Json::Obj(pairs) = &mut input {
            for (k, v) in pairs.iter_mut() {
                if k == "format" {
                    *v = Json::Str("not-a-format".into());
                }
            }
        }
        let clean = clean_prefs_for_save(&input);
        assert_eq!(clean, default_prefs_json());
        assert_eq!(save_action(&clean), SaveAction::Remove);
    }

    #[test]
    fn render_options_matches_python() {
        // オラクル: miq_render_options の実測 (フォント一覧固定)
        let fonts = vec![
            FontOption {
                key: "mplus".into(),
                label: "M PLUS".into(),
                path: Some("/fonts/mplus.ttf".into()),
            },
            FontOption {
                key: "noto".into(),
                label: "Noto".into(),
                path: Some("/fonts/noto.ttf".into()),
            },
        ];
        let prefs = obj(vec![
            ("grayscale", Json::Bool(true)),
            ("color_text", Json::Bool(false)),
            ("flip", Json::Bool(false)),
            ("bold", Json::Bool(true)),
            ("full", Json::Bool(false)),
            ("font", Json::Str("noto".into())),
            ("theme", Json::Str("rose".into())),
            ("format", Json::Str("ticket".into())),
        ]);
        let got = render_options(&prefs, &fonts, Some("botname"));
        assert_eq!(
            got,
            RenderOptions {
                watermark: "botname".into(),
                grayscale: true,
                color_text: false,
                flip: false,
                bold: true,
                full: false,
                font_path: Some("/fonts/noto.ttf".into()),
                theme: "rose".into(),
                format: "ticket".into(),
            }
        );
        // 未知の font/theme/format はフォールバックする
        let prefs = obj(vec![
            ("font", Json::Str("missing".into())),
            ("theme", Json::Str("bogus".into())),
            ("format", Json::Str("bogus".into())),
        ]);
        let got = render_options(&prefs, &fonts, None);
        assert_eq!(got.font_path.as_deref(), Some("/fonts/mplus.ttf"));
        assert_eq!(got.theme, "bw");
        assert_eq!(got.format, "quote");
        assert_eq!(got.watermark, "");
        // 空 dict は全て既定側 (bool は False、font は先頭)
        let got = render_options(&obj(vec![]), &fonts, None);
        assert!(!got.grayscale);
        assert_eq!(got.font_path.as_deref(), Some("/fonts/mplus.ttf"));
    }

    #[test]
    fn cooldown_matches_python() {
        // オラクル: _miq_cooldown_ok の実測 (monotonic 差し替え)
        let mut cd = MiqCooldown::new();
        assert!(cd.check(7, 1000.0));
        assert!(!cd.check(7, 1001.0));
        assert!(cd.check(7, 1003.5));
        assert!(cd.check(8, 1003.6));
        assert!(cd.check(7, 2000.0));
    }

    #[test]
    fn trigger_matches_python() {
        // オラクル: is_miq_trigger の実測
        assert!(is_miq_trigger("<@999> miq", true, Some(999)));
        assert!(is_miq_trigger("<@!999> MIQ", true, Some(999)));
        assert!(!is_miq_trigger("<@999> miq please", true, Some(999)));
        assert!(!is_miq_trigger("miq", true, Some(999)));
        assert!(!is_miq_trigger("<@999> miq", false, Some(999)));
        assert!(!is_miq_trigger("<@999> miq", true, None));
        assert!(!is_miq_trigger("<@123> miq", true, Some(999)));
        assert!(is_miq_trigger("<@999>miq", true, Some(999)));
    }

    #[test]
    fn summaries_match_python() {
        // オラクル: MiqSettingsView.embed / MiqRefuseView.embed の実測
        let fonts = vec![
            FontOption {
                key: "mplus".into(),
                label: "M PLUS Rounded 1c".into(),
                path: Some("/f/mplus.ttf".into()),
            },
            FontOption {
                key: "noto".into(),
                label: "Noto Sans JP".into(),
                path: Some("/f/noto.ttf".into()),
            },
        ];
        let prefs = MiqPrefs {
            grayscale: false,
            color_text: true,
            flip: false,
            bold: true,
            full: false,
            gif: true,
            font: Some("noto".into()),
            theme: "navy".into(),
            format: "manga".into(),
            refuse: true,
        };
        let want = "\
**作り方**
・メッセージを右クリック(スマホは長押し) → アプリ → **引用画像にする**
・引用したいメッセージに返信して、`@BOT miq` と送信

**見た目**（あなたがMIQを作る時に使われます）
フォーマット: `漫画風`
モノクロ: `OFF`　文字色連動: `ON`　左右反転: `OFF`
太字: `ON`　全面レイアウト: `OFF`　GIF出力: `ON`
フォント: `Noto Sans JP`　配色: `Navy/Ice`

**引用の拒否**
あなたのメッセージの引用を拒否: `ON`
ONにすると、他の人はあなたのメッセージをMIQにできません（自分の引用は可能）。";
        assert_eq!(settings_summary(&prefs, &fonts), want);

        let want_default = "\
**作り方**
・メッセージを右クリック(スマホは長押し) → アプリ → **引用画像にする**
・引用したいメッセージに返信して、`@BOT miq` と送信

**見た目**（あなたがMIQを作る時に使われます）
フォーマット: `ランダム`
モノクロ: `ON`　文字色連動: `OFF`　左右反転: `OFF`
太字: `OFF`　全面レイアウト: `OFF`　GIF出力: `OFF`
フォント: `M PLUS Rounded 1c`　配色: `Black/White (default)`

**引用の拒否**
あなたのメッセージの引用を拒否: `OFF`
ONにすると、他の人はあなたのメッセージをMIQにできません（自分の引用は可能）。";
        assert_eq!(settings_summary(&MiqPrefs::default(), &fonts), want_default);

        let want_refuse = "\
あなたのメッセージの引用を拒否: `ON`
ONにすると、他の人はあなたのメッセージをMIQにできません（自分の引用は可能）。
見た目の設定は「MIQ設定（見た目・引用拒否）」から変更できます。";
        assert_eq!(refuse_summary(true), want_refuse);
    }
}
