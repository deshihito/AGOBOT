//! 自動リアクション設定の絵文字解釈と保存計画。
//! 元: core/support/autoreact.py（AutoReactSettingsView の save / embed）
//!     core/support/binjou.py（normalize_binjou_emoji / binjou_emoji_key）
//!
//! 設定の保存・パネル配線は対象外。入力テキストの解釈、絵文字の
//! 正規化、設定行の組み立てだけを移植する。なお server_assist 側の
//! autoreact（自動リアクション機能本体の設定正規化）とは別物で、
//! こちらは support パネル側の入力解釈が正。

/// チャンネル設定のセクション名（原本 AUTO_REACT_SECTION の参照名）。
pub const AUTO_REACT_SECTION: &str = "auto_react";
/// 1チャンネルあたりの絵文字上限（原本の検証値）。
pub const MAX_EMOJIS_PER_CHANNEL: usize = 20;
/// 上限超過の文言。
pub const TOO_MANY_MESSAGE: &str = "絵文字は1チャンネルにつき20個までです。";
/// 絵文字として解釈できない入力への文言（binjou の ValueError）。
pub const INVALID_EMOJI_MESSAGE: &str = "絵文字またはカスタム絵文字IDを入力してください。";

/// 正規化された絵文字（discord.PartialEmoji 相当）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NormalizedEmoji {
    /// Unicode 絵文字（そのままの文字列）。
    Unicode(String),
    /// カスタム絵文字。ID のみの入力は name="emoji" になる（原本どおり）。
    Custom {
        name: String,
        id: u64,
        animated: bool,
    },
}

impl NormalizedEmoji {
    /// discord.PartialEmoji の文字列表現。
    pub fn to_display(&self) -> String {
        match self {
            NormalizedEmoji::Unicode(text) => text.clone(),
            NormalizedEmoji::Custom { name, id, animated } => {
                if *animated {
                    format!("<a:{name}:{id}>")
                } else {
                    format!("<:{name}:{id}>")
                }
            }
        }
    }
}

fn is_decimal(text: &str) -> bool {
    // Python の str.isdecimal + int() の再現（ASCII 数字のみ対象。
    // アラビア数字等の Unicode 10進数は対象外という既知の差分あり）。
    !text.is_empty() && text.chars().all(|c| c.is_ascii_digit())
}

/// `<a?:名前:ID>` 形式のカスタム絵文字表記を解釈する。
/// 解釈できなければ None（discord.PartialEmoji.from_str が id を
/// 持たない結果になるケース）。
fn parse_custom_markup(text: &str) -> Option<(String, u64, bool)> {
    let inner = text.strip_prefix('<')?.strip_suffix('>')?;
    let (animated, rest) = match inner.strip_prefix("a:") {
        Some(rest) => (true, rest),
        None => (false, inner.strip_prefix(':')?),
    };
    let (name, id_text) = rest.rsplit_once(':')?;
    if name.is_empty()
        || !name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        || !is_decimal(id_text)
    {
        return None;
    }
    id_text
        .parse::<u64>()
        .ok()
        .map(|id| (name.to_string(), id, animated))
}

/// Unicode 絵文字、カスタム絵文字表記または ID をリアクション用に
/// 変換する（Python 版 normalize_binjou_emoji）。
/// 戻り値の Err は原本の ValueError の文言。
pub fn normalize_binjou_emoji(value: &str) -> Result<NormalizedEmoji, &'static str> {
    let value = value.trim();
    if is_decimal(value) {
        return Ok(NormalizedEmoji::Custom {
            name: "emoji".to_string(),
            id: value.parse::<u64>().map_err(|_| INVALID_EMOJI_MESSAGE)?,
            animated: false,
        });
    }
    if value.starts_with('<') && value.ends_with('>') {
        if let Some((name, id, animated)) = parse_custom_markup(value) {
            return Ok(NormalizedEmoji::Custom { name, id, animated });
        }
    }
    if value.is_empty() || value.chars().count() > 32 {
        return Err(INVALID_EMOJI_MESSAGE);
    }
    Ok(NormalizedEmoji::Unicode(value.to_string()))
}

/// 便乗の同一判定キー（Python 版 binjou_emoji_key）。
/// ID で指定された絵文字は "id:{ID}"、それ以外は文字列そのまま。
pub fn binjou_emoji_key(value: &str) -> String {
    let value = value.trim();
    if is_decimal(value) {
        return format!("id:{value}");
    }
    if value.starts_with('<') {
        if let Some((_, id, _)) = parse_custom_markup(value) {
            return format!("id:{id}");
        }
    }
    value.to_string()
}

/// モーダル入力を行ごとに分割する（Python 版 save の raw_emojis）。
/// 改行をカンマに置換してカンマで割り、前後空白を落とし、空要素を除く。
pub fn parse_emoji_text(text: &str) -> Vec<String> {
    text.replace('\n', ",")
        .split(',')
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
        .collect()
}

/// 入力テキストから保存用絵文字リストを作る（Python 版 save の検証部）。
/// 正規化して文字列化し、重複を除く（順序は保持）。
pub fn build_channel_emojis(text: &str) -> Result<Vec<String>, String> {
    let raw = parse_emoji_text(text);
    if raw.len() > MAX_EMOJIS_PER_CHANNEL {
        return Err(TOO_MANY_MESSAGE.to_string());
    }
    let mut emojis: Vec<String> = Vec::new();
    for value in &raw {
        let normalized = normalize_binjou_emoji(value).map_err(str::to_string)?;
        let text = normalized.to_display();
        if !emojis.contains(&text) {
            emojis.push(text);
        }
    }
    Ok(emojis)
}

/// 設定行への適用計画（Python 版 save の rows 更新）。
/// 絵文字があればチャンネル行を設定し、空なら行を取り除く。
pub fn apply_channel_emojis(
    channels: &[(String, Vec<String>)],
    channel_id: i64,
    emojis: &[String],
) -> Vec<(String, Vec<String>)> {
    let key = channel_id.to_string();
    let mut rows: Vec<(String, Vec<String>)> = channels.to_vec();
    if emojis.is_empty() {
        rows.retain(|(id, _)| id != &key);
    } else if let Some((_, slot)) = rows.iter_mut().find(|(id, _)| id == &key) {
        *slot = emojis.to_vec();
    } else {
        rows.push((key, emojis.to_vec()));
    }
    rows
}

/// 設定 embed の説明文（Python 版 AutoReactSettingsView.embed）。
pub fn settings_description(channels: &[(String, Vec<String>)]) -> String {
    let lines: Vec<String> = channels
        .iter()
        .map(|(channel_id, emojis)| format!("<#{channel_id}>: {}", emojis.join(" ")))
        .collect();
    let body = if lines.is_empty() {
        "設定済みチャンネルはありません。".to_string()
    } else {
        lines.join("\n")
    };
    format!(
        "メッセージ受信時に自動で付ける絵文字をチャンネルごとに設定します。\n複数の絵文字は改行またはカンマで区切ってください。空欄で選択チャンネルの設定を解除します。\n\n{body}"
    )
}

/// 設定 embed のタイトルと色。
pub const SETTINGS_TITLE: &str = "Auto react設定";
pub const SETTINGS_COLOR: u32 = 0xFFFFFF;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalize_matches_python_oracle() {
        // オラクル（原本を AST 抽出して実行）で採取した9ケース。
        let ok_cases: [(&str, &str, &str); 7] = [
            ("🎉", "🎉", "🎉"),
            ("123456789", "<:emoji:123456789>", "id:123456789"),
            (
                "<:custom:123456789012345678>",
                "<:custom:123456789012345678>",
                "id:123456789012345678",
            ),
            ("<a:anim:987>", "<a:anim:987>", "id:987"),
            ("  🎉  ", "🎉", "🎉"),
            ("<:no_id:>", "<:no_id:>", "<:no_id:>"),
            ("12a3", "12a3", "12a3"),
        ];
        for (input, display, key) in ok_cases {
            let normalized = normalize_binjou_emoji(input).expect(input);
            assert_eq!(normalized.to_display(), display, "input={input}");
            assert_eq!(binjou_emoji_key(input), key, "input={input}");
        }
        for input in ["", "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxxx"] {
            assert_eq!(
                normalize_binjou_emoji(input),
                Err("絵文字またはカスタム絵文字IDを入力してください。")
            );
        }
    }

    #[test]
    fn parse_and_build_channel_emojis() {
        assert_eq!(
            parse_emoji_text("🎉, <:custom:123>\n🔥,, "),
            vec![
                "🎉".to_string(),
                "<:custom:123>".to_string(),
                "🔥".to_string()
            ]
        );
        assert_eq!(parse_emoji_text(""), Vec::<String>::new());
        // 重複は除かれ、ID 入力はマークアップ化される。
        assert_eq!(
            build_channel_emojis("🎉\n🎉, 123").unwrap(),
            vec!["🎉".to_string(), "<:emoji:123>".to_string()]
        );
        // 空欄は解除（空リスト）。
        assert_eq!(build_channel_emojis("  ").unwrap(), Vec::<String>::new());
        // 21個は上限超過。
        let many = (0..21).map(|_| "🎉").collect::<Vec<_>>().join(",");
        assert_eq!(
            build_channel_emojis(&many),
            Err(TOO_MANY_MESSAGE.to_string())
        );
        // 解釈できない絵文字は binjou の文言で落ちる。
        let long = "x".repeat(33);
        assert_eq!(
            build_channel_emojis(&long),
            Err("絵文字またはカスタム絵文字IDを入力してください。".to_string())
        );
    }

    #[test]
    fn apply_and_description() {
        let channels = vec![("111".to_string(), vec!["🎉".to_string()])];
        // 設定の追加・更新・解除。
        let rows = apply_channel_emojis(&channels, 222, &["🔥".to_string()]);
        assert_eq!(rows.len(), 2);
        let rows = apply_channel_emojis(&rows, 111, &["✨".to_string()]);
        assert_eq!(rows[0].1, vec!["✨".to_string()]);
        let rows = apply_channel_emojis(&rows, 111, &[]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, "222");
        // 説明文。
        let desc = settings_description(&channels);
        assert!(desc.contains("<#111>: 🎉"));
        assert!(settings_description(&[]).contains("設定済みチャンネルはありません。"));
        assert_eq!(SETTINGS_TITLE, "Auto react設定");
    }
}
