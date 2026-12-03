//! Vosk 音声認識モデルの利用可否判定（vosk_model）。
//!
//! 元: `core/vc/vosk_model.py`（ensure_model）。
//!
//! 対象外: モデルの実際の読み込み（vosk ライブラリの呼び出し）。
//! 判定の順序とメッセージだけを移植する。FAILED は
//! core/support/emojis.py の実値（カスタム絵文字）。

/// FAILED カスタム絵文字。
pub const FAILED_EMOJI: &str = "<:failed:1490986584676368535>";

/// モデルフォルダが無いときのメッセージ。
pub const MODEL_MISSING_MESSAGE: &str = "<:failed:1490986584676368535> 音声認識モデルが入っていません。Bot のフォルダに Vosk の日本語モデル（`model` フォルダ）を置いてから、もう一度試してください。";
/// vosk ライブラリが無いときのメッセージ。
pub const VOSK_MISSING_MESSAGE: &str =
    "<:failed:1490986584676368535> 音声認識ライブラリ（vosk）が入っていません。";
/// モデルの読み込みに失敗したときのメッセージ。
pub const MODEL_LOAD_FAILED_MESSAGE: &str =
    "<:failed:1490986584676368535> 音声認識モデルを読み込めませんでした。`model` フォルダの中身を確認してください。";

/// モデル読み込みの試行結果（配線側が渡す）。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadOutcome {
    /// まだ読み込んでいない（読み込みを試すべき）。
    NotTried,
    /// 読み込み済み、または今回成功した。
    Loaded,
    /// 今回試して失敗した。
    Failed,
}

/// ensure_model の判定。使える場合は None、使えない場合は
/// 返信用メッセージを返す。判定順序は原本どおり:
/// フォルダ無し → 読み込み済み → ライブラリ無し → 読み込み失敗。
pub fn ensure_model_message(
    model_dir_exists: bool,
    already_loaded: bool,
    library_available: bool,
    load_outcome: LoadOutcome,
) -> Option<&'static str> {
    if !model_dir_exists {
        return Some(MODEL_MISSING_MESSAGE);
    }
    if already_loaded {
        return None;
    }
    if !library_available {
        return Some(VOSK_MISSING_MESSAGE);
    }
    match load_outcome {
        LoadOutcome::Failed => Some(MODEL_LOAD_FAILED_MESSAGE),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ensure_cases() {
        // Python 原本の判定順序（メッセージは FAILED の実値で構成）
        assert_eq!(
            ensure_model_message(false, false, false, LoadOutcome::NotTried),
            Some(MODEL_MISSING_MESSAGE)
        );
        assert_eq!(
            ensure_model_message(true, true, false, LoadOutcome::NotTried),
            None
        );
        assert_eq!(
            ensure_model_message(true, false, false, LoadOutcome::NotTried),
            Some(VOSK_MISSING_MESSAGE)
        );
        assert_eq!(
            ensure_model_message(true, false, true, LoadOutcome::Loaded),
            None
        );
        assert_eq!(
            ensure_model_message(true, false, true, LoadOutcome::Failed),
            Some(MODEL_LOAD_FAILED_MESSAGE)
        );
        // フォルダが無ければ他の状態より優先
        assert_eq!(
            ensure_model_message(false, true, true, LoadOutcome::Loaded),
            Some(MODEL_MISSING_MESSAGE)
        );
        assert!(MODEL_MISSING_MESSAGE.starts_with(FAILED_EMOJI));
        assert!(MODEL_MISSING_MESSAGE.contains("音声認識モデルが入っていません"));
        assert!(VOSK_MISSING_MESSAGE.contains("音声認識ライブラリ（vosk）が入っていません"));
        assert!(MODEL_LOAD_FAILED_MESSAGE.contains("音声認識モデルを読み込めませんでした"));
    }
}
