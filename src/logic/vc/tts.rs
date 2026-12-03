//! TTS（読み上げ）のテキスト処理と設定ロジック。
//!
//! 元: `core/vc/tts.py`（全文）。
//!
//! 対象外: 音声合成 API の呼び出し（VOICEVOX / Sarashina）、FFmpeg 実行、
//! Discord への接続と送信、設定ファイルの読み書きそのもの（ここでは
//! 読み込んだ dict の解釈・検証まで）。
//! 声の一覧（VOICES）は既存移植
//! `crate::logic::general::ai::sarashina::VOICES` を正とする。
//! 注意: テキスト分割は Python の文字数（コードポイント数）で数える。

use crate::logic::general::ai::sarashina::VOICES;

/// 1 メッセージの読み上げ対象にする最大文字数。
pub const MAX_TEXT_LENGTH: usize = 300;
/// 合成 1 回あたりの最大文字数。
pub const MAX_CHUNK_LENGTH: usize = 100;
/// 読み上げキューの最大長。
pub const MAX_QUEUE_LENGTH: usize = 10;
/// 読み上げをしない接頭辞（コマンドなど）。
pub const IGNORE_PREFIXES: [&str; 3] = ["/", ";", "；"];

/// メッセージが読み上げ対象外の接頭辞で始まるか。
pub fn is_ignored_message(content: &str) -> bool {
    IGNORE_PREFIXES.iter().any(|p| content.starts_with(p))
}

/// Sarashina の既定の声。
pub const DEFAULT_SARASHINA_VOICE: &str = "aiku";

/// TTS エンジンの種別。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TtsEngine {
    Voicevox,
    Sarashina,
}

impl TtsEngine {
    pub fn as_str(&self) -> &'static str {
        match self {
            TtsEngine::Voicevox => "voicevox",
            TtsEngine::Sarashina => "sarashina",
        }
    }
}

/// ユーザーごとの TTS 設定（tts.py の TTSSettings）。
#[derive(Debug, Clone, PartialEq)]
pub struct TtsSettings {
    pub speaker_id: i64,
    pub pitch: f64,
    pub speed: f64,
    pub engine: TtsEngine,
    pub sarashina_voice: String,
}

impl Default for TtsSettings {
    fn default() -> Self {
        TtsSettings {
            speaker_id: 3,
            pitch: 0.0,
            speed: 1.0,
            engine: TtsEngine::Voicevox,
            sarashina_voice: DEFAULT_SARASHINA_VOICE.to_string(),
        }
    }
}

/// 保存済み設定 dict の解釈。元: TTSCog._load_settings の 1 ユーザー分。
/// 数値化できない値があると Python では例外で読み込み全体が止まるため、
/// その場合は None を返す（呼び出し側が中断を再現する）。
/// engine の不正値と VOICES 外の声だけは既定値に落とす（原本の規則）。
pub fn settings_from_config(
    speaker_id: Option<&ConfigValue>,
    pitch: Option<&ConfigValue>,
    speed: Option<&ConfigValue>,
    engine: Option<&str>,
    sarashina_voice: Option<&str>,
) -> Option<TtsSettings> {
    let mut settings = TtsSettings::default();
    if let Some(v) = speaker_id {
        settings.speaker_id = v.as_int()?;
    }
    if let Some(v) = pitch {
        settings.pitch = v.as_float()?;
    }
    if let Some(v) = speed {
        settings.speed = v.as_float()?;
    }
    settings.engine = match engine {
        Some("sarashina") => TtsEngine::Sarashina,
        _ => TtsEngine::Voicevox,
    };
    let voice = sarashina_voice.unwrap_or(DEFAULT_SARASHINA_VOICE);
    settings.sarashina_voice = if VOICES.contains(&voice) {
        voice.to_string()
    } else {
        DEFAULT_SARASHINA_VOICE.to_string()
    };
    Some(settings)
}

/// 設定ファイルの値（数値・文字列のどちらでも来る）。
#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    Int(i64),
    Float(f64),
    Str(String),
    Bool(bool),
}

impl ConfigValue {
    /// Python の int(value)（失敗時は None）。
    pub fn as_int(&self) -> Option<i64> {
        match self {
            ConfigValue::Int(n) => Some(*n),
            ConfigValue::Float(f) => Some(*f as i64),
            ConfigValue::Bool(b) => Some(*b as i64),
            // Python の int("7.0") は ValueError なので整数表記のみ通す
            ConfigValue::Str(s) => s.trim().parse::<i64>().ok(),
        }
    }
    /// Python の float(value)（失敗時は None）。
    pub fn as_float(&self) -> Option<f64> {
        match self {
            ConfigValue::Int(n) => Some(*n as f64),
            ConfigValue::Float(f) => Some(*f),
            ConfigValue::Bool(b) => Some(*b as i64 as f64),
            ConfigValue::Str(s) => s.trim().parse::<f64>().ok(),
        }
    }
}

/// 話者の検証（_apply_config の speaker 検証部）。
/// `speakers` は話者一覧の「その位置に話者がいるか」の並び。
/// 一覧が空/未取得なら範囲チェックはせず、負数のみを弾く。
pub fn validate_speaker(speaker: i64, speakers: Option<&[bool]>) -> Result<(), String> {
    if let Some(list) = speakers {
        if !list.is_empty() {
            let ok = speaker >= 0 && (speaker as usize) < list.len() && list[speaker as usize];
            if !ok {
                return Err(format!(
                    "話者ID {speaker} は使えません。設定画面では名前の一部（例: ずんだ）でも指定できます。"
                ));
            }
        }
    }
    if speaker < 0 {
        return Err("話者IDは0以上で指定してください。".to_string());
    }
    Ok(())
}

/// エンジン名の検証（_apply_config の engine 検証部）。
pub fn validate_engine(engine: &str) -> Result<TtsEngine, String> {
    match engine.trim().to_lowercase().as_str() {
        "voicevox" => Ok(TtsEngine::Voicevox),
        "sarashina" => Ok(TtsEngine::Sarashina),
        _ => Err("エンジンは voicevox か sarashina で指定してください。".to_string()),
    }
}

/// ピッチの検証（-12 〜 12 半音）。
pub fn validate_pitch(pitch: f64) -> Result<f64, String> {
    if (-12.0..=12.0).contains(&pitch) {
        Ok(pitch)
    } else {
        Err("ピッチは -12〜12（半音）で指定してください。".to_string())
    }
}

/// 話速の検証（0.5 〜 2）。
pub fn validate_speed(speed: f64) -> Result<f64, String> {
    if (0.5..=2.0).contains(&speed) {
        Ok(speed)
    } else {
        Err("話速は 0.5〜2 で指定してください。".to_string())
    }
}

/// Sarashina の声名を解決する（resolve_sarashina_voice）。
/// 完全一致（大小無視）を優先し、無ければ部分一致が 1 件だけのときに採用。
/// エラー文は原本のまま返す。
pub fn resolve_sarashina_voice(query: &str) -> Result<String, String> {
    let q = query.trim().to_lowercase();
    if q.is_empty() {
        return Err("Sarashina の声の名前を入力してください。".to_string());
    }
    if let Some(v) = VOICES.iter().find(|v| **v == q) {
        return Ok(v.to_string());
    }
    let partial: Vec<&str> = VOICES
        .iter()
        .filter(|v| v.contains(q.as_str()))
        .copied()
        .collect();
    match partial.len() {
        1 => Ok(partial[0].to_string()),
        0 => Err(format!("「{q}」に当てはまる Sarashina の声がありません。")),
        n => {
            let shown: Vec<String> = partial[..partial.len().min(25)]
                .iter()
                .map(|v| format!("`{v}`"))
                .collect();
            let mut list = shown.join(", ");
            if n > 25 {
                list += &format!(" …ほか {} 件", n - 25);
            }
            Err(format!(
                "「{q}」は {n} 件あります。声の名前を正確に入力してください。\n{list}"
            ))
        }
    }
}

/// ピッチと話速から FFmpeg フィルタ文字列を作る（build_tts_filters）。
/// ピッチ変更は asetrate で行い、atempo で速度を戻す。
pub fn build_tts_filters(pitch: f64, speed: f64) -> String {
    let mut filters: Vec<String> = Vec::new();
    let mut tempo = speed;
    if pitch.abs() >= 0.01 {
        let rate = 2f64.powf(pitch / 12.0);
        let new_rate = (48000.0 * rate).round_ties_even() as i64;
        filters.push("aresample=48000".to_string());
        filters.push(format!("asetrate={new_rate}"));
        filters.push("aresample=48000".to_string());
        tempo = speed / rate;
    }
    if (tempo - 1.0).abs() >= 0.001 {
        while tempo > 2.0 {
            filters.push("atempo=2.0".to_string());
            tempo /= 2.0;
        }
        while tempo < 0.5 {
            filters.push("atempo=0.5".to_string());
            tempo /= 0.5;
        }
        filters.push(format!("atempo={tempo:.6}"));
    }
    filters.join(",")
}

/// 読み上げ用にテキストをチャンクへ割る（split_tts_text）。
/// まず MAX_TEXT_LENGTH 文字に切り、句読点・改行の直後で文に割り
/// （区切り文字は前の文に残り、strip で落ちる）、各文を strip してから
/// MAX_CHUNK_LENGTH 以内に収まるよう貪欲に結合/分割する。
pub fn split_tts_text(text: &str) -> Vec<String> {
    let truncated: String = text.chars().take(MAX_TEXT_LENGTH).collect();
    // re.split(r"(?<=[。！？!?\n])", ...) 相当: 区切り文字の直後で割る
    let mut parts: Vec<String> = Vec::new();
    let mut current = String::new();
    for c in truncated.chars() {
        current.push(c);
        if matches!(c, '。' | '！' | '？' | '!' | '?' | '\n') {
            parts.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        parts.push(current);
    }
    let mut chunks: Vec<String> = Vec::new();
    let mut buf: Vec<char> = Vec::new();
    for part in parts {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let mut rest: Vec<char> = part.chars().collect();
        while rest.len() > MAX_CHUNK_LENGTH {
            if !buf.is_empty() {
                chunks.push(buf.drain(..).collect());
            }
            chunks.push(rest.drain(..MAX_CHUNK_LENGTH).collect());
        }
        if buf.len() + rest.len() <= MAX_CHUNK_LENGTH {
            buf.extend(rest);
        } else {
            chunks.push(buf.drain(..).collect());
            buf = rest;
        }
    }
    if !buf.is_empty() {
        chunks.push(buf.into_iter().collect());
    }
    chunks
}

/// メッセージ本文を読み上げ用に整える（clean_message_text）。
/// コードブロック・スポイラー・URL・カスタム絵文字を置換し空白を圧縮する。
/// 添付だけのメッセージは has_attachment で「添付ファイル」になる。
pub fn clean_message_text(content: &str, has_attachment: bool) -> String {
    let text = replace_code_blocks(content);
    let text = replace_spoilers(&text);
    let text = replace_urls(&text);
    let text = strip_custom_emoji(&text);
    let text = collapse_whitespace(&text);
    if text.is_empty() && has_attachment {
        return "添付ファイル".to_string();
    }
    text
}

/// ```...``` を「コード省略」に置換（正規表現 ```.*?``` の DOTALL・非貪欲）。
fn replace_code_blocks(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    loop {
        let Some(start) = rest.find("```") else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..start]);
        let after = &rest[start + 3..];
        match after.find("```") {
            Some(end) => {
                out.push_str("コード省略");
                rest = &after[end + 3..];
            }
            None => {
                out.push_str(&rest[start..]);
                break;
            }
        }
    }
    out
}

/// ||...|| を「ネタバレ」に置換（非貪欲・改行も含む、DOTALL）。
fn replace_spoilers(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    loop {
        let Some(start) = rest.find("||") else {
            out.push_str(rest);
            break;
        };
        let after = &rest[start + 2..];
        match after.find("||") {
            Some(end) => {
                out.push_str(&rest[..start]);
                out.push_str("ネタバレ");
                rest = &after[end + 2..];
            }
            None => {
                out.push_str(rest);
                break;
            }
        }
    }
    out
}

/// https?://\S+ を「URL」に置換。
fn replace_urls(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    loop {
        let http = rest.find("http://");
        let https = rest.find("https://");
        let start = match (http, https) {
            (Some(a), Some(b)) => a.min(b),
            (Some(a), None) => a,
            (None, Some(b)) => b,
            (None, None) => break,
        };
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        let end = tail.find(|c: char| c.is_whitespace()).unwrap_or(tail.len());
        out.push_str("URL");
        rest = &tail[end..];
    }
    out.push_str(rest);
    out
}

/// <a?:名前:数字> のカスタム絵文字タグを除去する。
fn strip_custom_emoji(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    loop {
        let Some(start) = rest.find('<') else {
            out.push_str(rest);
            break;
        };
        out.push_str(&rest[..start]);
        let tail = &rest[start..];
        match parse_custom_emoji(tail) {
            Some(len) => {
                rest = &tail[len..];
            }
            None => {
                out.push('<');
                rest = &tail[1..];
            }
        }
    }
    out
}

/// `<a?:\w+:\d+>` に一致したらバイト長を返す。
fn parse_custom_emoji(text: &str) -> Option<usize> {
    let inner = text.strip_prefix('<')?;
    let inner = inner.strip_prefix('a').unwrap_or(inner);
    let inner = inner.strip_prefix(':')?;
    let name_end = inner
        .find(|c: char| !(c.is_alphanumeric() || c == '_'))
        .unwrap_or(inner.len());
    if name_end == 0 {
        return None;
    }
    let inner = &inner[name_end..];
    let inner = inner.strip_prefix(':')?;
    let digits: usize = inner.chars().take_while(|c| c.is_ascii_digit()).count();
    if digits == 0 {
        return None;
    }
    let inner = &inner[digits..];
    if !inner.starts_with('>') {
        return None;
    }
    Some(text.len() - inner.len() + 1)
}

/// \s+ を 1 つの空白に圧縮して前後を trim する。
fn collapse_whitespace(text: &str) -> String {
    let mut out = String::new();
    let mut last_space = true; // 先頭の空白を落とす
    for c in text.chars() {
        if c.is_whitespace() {
            if !last_space {
                out.push(' ');
                last_space = true;
            }
        } else {
            out.push(c);
            last_space = false;
        }
    }
    out.trim_end().to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_cases() {
        // Python 原本のオラクル
        let cases = [
            ((0.0, 1.0), ""),
            (
                (12.0, 1.0),
                "aresample=48000,asetrate=96000,aresample=48000,atempo=0.500000",
            ),
            (
                (-12.0, 1.0),
                "aresample=48000,asetrate=24000,aresample=48000,atempo=2.000000",
            ),
            ((0.0, 2.0), "atempo=2.000000"),
            ((0.0, 0.5), "atempo=0.500000"),
            (
                (6.0, 1.5),
                "aresample=48000,asetrate=67882,aresample=48000,atempo=1.060660",
            ),
            ((0.005, 1.0), ""),
            ((0.0, 8.0), "atempo=2.0,atempo=2.0,atempo=2.000000"),
            (
                (0.0, 0.1),
                "atempo=0.5,atempo=0.5,atempo=0.5,atempo=0.800000",
            ),
            (
                (3.0, 0.75),
                "aresample=48000,asetrate=57082,aresample=48000,atempo=0.630672",
            ),
        ];
        for ((pitch, speed), want) in cases {
            assert_eq!(build_tts_filters(pitch, speed), want, "{pitch},{speed}");
        }
    }

    #[test]
    fn split_cases() {
        assert_eq!(
            split_tts_text("こんにちは。元気ですか？はい！"),
            ["こんにちは。元気ですか？はい！"]
        );
        let long = "あ".repeat(250);
        let chunks = split_tts_text(&long);
        let lens: Vec<usize> = chunks.iter().map(|c| c.chars().count()).collect();
        assert_eq!(lens, [100, 100, 50]);
        assert_eq!(split_tts_text("短い。文です"), ["短い。文です"]);
        assert_eq!(
            split_tts_text("改行\nテスト。次の行"),
            ["改行テスト。次の行"]
        );
        // 300 文字で切ってから 100 字ずつに割る
        let xs = "x".repeat(400);
        let chunks = split_tts_text(&xs);
        assert_eq!(chunks.len(), 3);
        assert!(chunks.iter().all(|c| c.chars().count() == 100));
        assert_eq!(split_tts_text(""), Vec::<String>::new());
        assert_eq!(split_tts_text("   "), Vec::<String>::new());
    }

    #[test]
    fn clean_cases() {
        // Python 原本のオラクル
        assert_eq!(
            clean_message_text("```py\nprint(1)\n``` あと", false),
            "コード省略 あと"
        );
        assert_eq!(clean_message_text("||秘密|| です", false), "ネタバレ です");
        assert_eq!(
            clean_message_text("見て https://example.com/x これ", false),
            "見て URL これ"
        );
        assert_eq!(clean_message_text("<:wave:123456>テスト", false), "テスト");
        assert_eq!(
            clean_message_text("複数   空白\n改行", false),
            "複数 空白 改行"
        );
        assert_eq!(clean_message_text("", false), "");
        assert_eq!(clean_message_text("", true), "添付ファイル");
        assert_eq!(clean_message_text("<a:anim:999>", false), "");
    }

    #[test]
    fn voice_resolution() {
        assert_eq!(resolve_sarashina_voice("aiku"), Ok("aiku".to_string()));
        assert_eq!(resolve_sarashina_voice("AIKU"), Ok("aiku".to_string()));
        assert_eq!(resolve_sarashina_voice("yuk"), Ok("yuki".to_string()));
        assert_eq!(resolve_sarashina_voice("  ren "), Ok("ren".to_string()));
        assert_eq!(
            resolve_sarashina_voice(""),
            Err("Sarashina の声の名前を入力してください。".to_string())
        );
        let err = resolve_sarashina_voice("na").unwrap_err();
        assert_eq!(
            err,
            "「na」は 9 件あります。声の名前を正確に入力してください。\n`mana`, `nagi`, `nanami`, `nana`, `naoki`, `nao`, `natsumi`, `rina`, `yuna`"
        );
        assert!(resolve_sarashina_voice("zzzz").is_err());
    }

    #[test]
    fn settings_normalization() {
        let s = settings_from_config(
            Some(&ConfigValue::Str("7".into())),
            Some(&ConfigValue::Float(1.5)),
            Some(&ConfigValue::Float(1.25)),
            Some("weird"),
            Some("not-a-voice"),
        )
        .expect("valid config");
        assert_eq!(s.speaker_id, 7);
        assert_eq!(s.pitch, 1.5);
        assert_eq!(s.speed, 1.25);
        assert_eq!(s.engine, TtsEngine::Voicevox);
        assert_eq!(s.sarashina_voice, "aiku");
        // 数値化できない値があると読み込みは失敗する（原本は例外で中断）
        assert!(settings_from_config(
            None,
            None,
            Some(&ConfigValue::Str("bad".into())),
            None,
            None,
        )
        .is_none());
        let s2 = settings_from_config(None, None, None, Some("sarashina"), Some("yuki"))
            .expect("valid config");
        assert_eq!(s2.engine, TtsEngine::Sarashina);
        assert_eq!(s2.sarashina_voice, "yuki");
        assert!(validate_speaker(1, Some(&[true, true, false])).is_ok());
        assert_eq!(
            validate_speaker(2, Some(&[true, true, false])),
            Err(
                "話者ID 2 は使えません。設定画面では名前の一部（例: ずんだ）でも指定できます。"
                    .to_string()
            )
        );
        assert_eq!(
            validate_speaker(-1, None),
            Err("話者IDは0以上で指定してください。".to_string())
        );
        assert!(validate_speaker(99, Some(&[])).is_ok());
        assert_eq!(validate_engine(" SARASHINA "), Ok(TtsEngine::Sarashina));
        assert!(validate_engine("other").is_err());
        assert!(validate_pitch(12.0).is_ok());
        assert_eq!(
            validate_pitch(12.5),
            Err("ピッチは -12〜12（半音）で指定してください。".to_string())
        );
        assert!(validate_speed(0.5).is_ok());
        assert_eq!(
            validate_speed(0.4),
            Err("話速は 0.5〜2 で指定してください。".to_string())
        );
        assert!(is_ignored_message("/skip"));
        assert!(is_ignored_message("；次"));
        assert!(!is_ignored_message("こんにちは"));
    }
}
