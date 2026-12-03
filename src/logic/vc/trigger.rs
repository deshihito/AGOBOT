//! 音声トリガーの単語検証・一致判定・音声添付の判定の純粋ロジック。
//! 元: core/vc/trigger.py の定数 / VoiceTriggerCog.register の検証 /
//! on_message の一致判定 / _AUDIO_EXTS と _scan_recent_audios の
//! 添付判定 / VoiceTriggerPickAudioSelect の表示値
//!
//! 対象外: EnCodec の圧縮・展開、ffmpeg 変換、meta.json の保存、
//! 再生そのもの（音声実行は配線側）。
//!
//! Python 版との差分:
//! - 登録可否は「検証だけ」を行い、ファイル保存は呼び出し側の責務。
//! - 単語の長さは Python の len と同じく文字数で数える。

pub const VOICE_TRIGGER_MAX_SECONDS: f64 = 5.0;
pub const VOICE_TRIGGER_MAX_PER_GUILD: usize = 10;
pub const VOICE_TRIGGER_SAMPLE_RATE: u32 = 24000;
pub const VOICE_TRIGGER_BANDWIDTH: f64 = 6.0;

/// 音声ファイルとみなす拡張子。
pub const AUDIO_EXTS: &[&str] = &[
    ".mp3", ".wav", ".m4a", ".ogg", ".flac", ".aac", ".opus", ".webm",
];

/// 添付が音声かどうか（content_type が audio/* か、拡張子が音声用か）。
pub fn is_audio_attachment(content_type: Option<&str>, filename: &str) -> bool {
    let ct = content_type.unwrap_or("").to_lowercase();
    if ct.starts_with("audio/") {
        return true;
    }
    let name = filename.to_lowercase();
    AUDIO_EXTS.iter().any(|ext| name.ends_with(ext))
}

/// トリガー単語を検証し、正規化済み（strip 済み）の単語を返す。
/// エラー文は Python の VoiceTriggerError の文言そのまま。
///
/// `existing_count` はそのギルドの現在の登録数、`is_new` は新規単語か
/// （既存単語の上書きは上限チェックの対象外）。
pub fn validate_word(
    raw_word: &str,
    existing_count: usize,
    is_new: bool,
) -> Result<String, String> {
    let word = raw_word.trim();
    if word.is_empty() {
        return Err("トリガー単語を入力してください。".to_string());
    }
    if word.chars().count() > 50 {
        return Err("トリガー単語は 50 文字以内にしてください。".to_string());
    }
    if word.contains('/')
        || word.contains('\\')
        || word.contains('\0')
        || word == "."
        || word == ".."
    {
        return Err("トリガー単語に / や \\ は使えません。".to_string());
    }
    if is_new && existing_count >= VOICE_TRIGGER_MAX_PER_GUILD {
        return Err(format!(
            "登録できるのはギルドあたり {VOICE_TRIGGER_MAX_PER_GUILD} 個までです。"
        ));
    }
    Ok(word.to_string())
}

/// メッセージ本文に一致するトリガー単語を返す。
///
/// Python の on_message: 単語を長さの降順（安定ソート）で試し、最初に
/// 本文へ含まれた単語が勝つ。`words` は登録順。
pub fn match_trigger<'a>(words: &[&'a str], content: &str) -> Option<&'a str> {
    let mut sorted: Vec<&str> = words.to_vec();
    // Vec::sort_by は安定ソート。Python の sorted(key=len, reverse=True) と同じ。
    sorted.sort_by_key(|a| std::cmp::Reverse(a.chars().count()));
    sorted.into_iter().find(|word| content.contains(word))
}

/// 選択肢の説明に出すサイズ表記（KB、最小 1）。
pub fn size_kb(size_bytes: u64) -> u64 {
    (size_bytes / 1024).max(1)
}

/// 選択肢の値 "{channel_id}:{message_id}:{attachment_id}" を組み立てる。
pub fn pick_value(channel_id: i64, message_id: i64, attachment_id: i64) -> String {
    format!("{channel_id}:{message_id}:{attachment_id}")
}

/// 選択肢の値を分解する。
pub fn parse_pick_value(value: &str) -> Option<(i64, i64, i64)> {
    let mut parts = value.split(':');
    let channel = parts.next()?.parse().ok()?;
    let message = parts.next()?.parse().ok()?;
    let attachment = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((channel, message, attachment))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn word_validation() {
        assert_eq!(
            validate_word("  あいさつ  ", 0, true).as_deref(),
            Ok("あいさつ")
        );
        assert_eq!(
            validate_word("   ", 0, true),
            Err("トリガー単語を入力してください。".to_string())
        );
        assert_eq!(
            validate_word(&"あ".repeat(51), 0, true),
            Err("トリガー単語は 50 文字以内にしてください。".to_string())
        );
        assert!(validate_word(&"あ".repeat(50), 0, true).is_ok());
        for bad in ["a/b", "a\\b", ".", "..", "a\0b"] {
            assert_eq!(
                validate_word(bad, 0, true),
                Err("トリガー単語に / や \\ は使えません。".to_string()),
                "{bad:?}"
            );
        }
        // 上限: 新規だけが対象で、上書きは通る。
        assert_eq!(
            validate_word("新語", 10, true),
            Err("登録できるのはギルドあたり 10 個までです。".to_string())
        );
        assert!(validate_word("既存語", 10, false).is_ok());
        assert!(validate_word("新語", 9, true).is_ok());
    }

    #[test]
    fn trigger_matching_longest_first() {
        let words = ["あい", "あいう", "テスト"];
        // 長い単語が優先される。
        assert_eq!(match_trigger(&words, "あいうえお"), Some("あいう"));
        assert_eq!(match_trigger(&words, "これはテストです"), Some("テスト"));
        assert_eq!(match_trigger(&words, "関係ない文"), None);
        // 同じ長さなら登録順（安定ソート）。
        let words = ["ねこ", "いぬ"];
        assert_eq!(match_trigger(&words, "いぬとねこ"), Some("ねこ"));
    }

    #[test]
    fn audio_attachment_detection() {
        assert!(is_audio_attachment(Some("audio/mpeg"), "x.bin"));
        assert!(is_audio_attachment(Some("Audio/OGG"), "x.bin"));
        assert!(is_audio_attachment(None, "voice.MP3"));
        assert!(is_audio_attachment(Some("image/png"), "a.flac"));
        assert!(!is_audio_attachment(Some("image/png"), "a.png"));
        assert!(!is_audio_attachment(None, "a.txt"));
    }

    #[test]
    fn pick_value_roundtrip_and_size() {
        assert_eq!(pick_value(1, 2, 3), "1:2:3");
        assert_eq!(parse_pick_value("1:2:3"), Some((1, 2, 3)));
        assert_eq!(parse_pick_value("1:2"), None);
        assert_eq!(parse_pick_value("a:b:c"), None);
        assert_eq!(size_kb(0), 1);
        assert_eq!(size_kb(1023), 1);
        assert_eq!(size_kb(2048), 2);
    }
}
